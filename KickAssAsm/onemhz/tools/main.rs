// c64tool - everything needed to build and test the demo, no dependencies.
//   c64tool asm in.asm -o out.prg [-l out.lst] [-s out.lbl] [-D name=val]...
//   c64tool build demo.cfg -o out/name [-only part,part]
//   c64tool shot|peek|prof|wav ...          (need VICE, see usage)

/// println that survives a closed pipe (c64tool ... | head)
#[macro_export]
macro_rules! say {
    ($($a:tt)*) => {{ use std::io::Write as _; let _ = writeln!(std::io::stdout(), $($a)*); }};
}

mod asm;
mod d64;
mod img;
mod scan;
mod spec;
mod vice;
mod zx0;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use vice::{Vice, R};

const USAGE: &str = "c64tool commands
  asm in.asm -o out.prg [-l listing] [-s labels] [-D name=value]
  build demo.cfg -o out/name [-only a,b]        assemble + crunch + link: name.prg name.d64 name.lbl
  shot x.prg -f 100,200 | -r start:step:count  -o sheet.png [-cols 3] [-single] [-model 8565] [-x \"vice args\"]
        frame-exact screenshots; frame = fw_frame (frames since the demo started)
  gif x.prg -r start:count[,start:count...] -o film.gif [-step 2] [-scale 1]   moving picture (step 2 = 25 pictures per second)
  peek x.prg -f frame -a label|$addr -n len [-fire on,off]   hex dump of RAM at that frame (-fire: M key line held down from frame on to off)
  prof x.prg -f frame -a labelA -b labelB [-n samples]   cycles from A to B (min/avg/max), raster position of A
  count x.prg -f frame -a label -n frames       how many times label is executed during n frames
  scan x.prg -r start:count [-o sheet.png] [-w 48]   look at every frame: glitches, stutter, flashing (sheet = suspicious frames)
  when x.prg -a label [-n hits] [-o ram.bin]    frame (fw_frame, fw_t) at which a label is reached: when is a part unpacked / ready?
  wav x.prg -t seconds -o out.wav [-sid 6581|8580]
  spec x.wav [-w seconds]                       loudness + harshness report, fails when the sound is not gentle
  zx0 in out                                    crunch a file";

struct Args {
    pos: Vec<String>,
    opt: HashMap<String, Vec<String>>,
}
fn args(a: &[String]) -> Args {
    let flags = ["single"];
    let mut r = Args { pos: vec![], opt: HashMap::new() };
    let mut i = 0;
    while i < a.len() {
        if a[i].starts_with('-') && a[i].len() > 1 {
            let k = a[i][1..].to_string();
            if flags.contains(&k.as_str()) {
                r.opt.entry(k).or_default().push(String::new());
            } else {
                i += 1;
                r.opt.entry(k).or_default().push(a.get(i).cloned().unwrap_or_default());
            }
        } else {
            r.pos.push(a[i].clone());
        }
        i += 1;
    }
    r
}
impl Args {
    fn get(&self, k: &str) -> Option<&str> {
        self.opt.get(k).and_then(|v| v.last()).map(|s| s.as_str())
    }
    fn need(&self, k: &str) -> R<&str> {
        self.get(k).ok_or(format!("missing -{}", k))
    }
    fn p(&self, i: usize) -> R<&str> {
        self.pos.get(i).map(|s| s.as_str()).ok_or(USAGE.to_string())
    }
}

fn num(s: &str) -> R<f64> {
    if let Some(h) = s.strip_prefix('$') {
        return u32::from_str_radix(h, 16).map(|v| v as f64).map_err(|_| format!("bad number {}", s));
    }
    s.parse().map_err(|_| format!("bad number {}", s))
}

fn write(p: &str, d: &[u8]) -> R<()> {
    if let Some(d) = Path::new(p).parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(p, d).map_err(|x| format!("{}: {}", p, x))
}

fn span(o: &asm::Output) -> R<(usize, usize)> {
    let lo = o.used.iter().position(|u| *u).ok_or("no output")?;
    let hi = o.used.iter().rposition(|u| *u).unwrap();
    Ok((lo, hi + 1))
}

fn labels(o: &asm::Output, pre: &str) -> String {
    o.symbols.iter().filter(|(k, v)| !k.starts_with("__") && *v >= 0.0 && v.fract() == 0.0).map(|(k, v)| format!("{}{} {:04x}\n", pre, k, *v as u64)).collect()
}

fn do_asm(a: &Args) -> R<()> {
    let src = a.p(0)?;
    let mut defs = vec![];
    for d in a.opt.get("D").cloned().unwrap_or_default() {
        let (n, v) = d.split_once('=').ok_or("bad -D")?;
        defs.push((n.to_string(), num(v)?));
    }
    let o = asm::assemble(Path::new(src), &defs)?;
    for p in &o.prints {
        say!("{}", p);
    }
    let (lo, hi) = span(&o)?;
    let mut out = vec![lo as u8, (lo >> 8) as u8];
    out.extend_from_slice(&o.mem[lo..hi]);
    write(a.need("o")?, &out)?;
    if let Some(l) = a.get("l") {
        write(l, o.listing.as_bytes())?;
    }
    if let Some(l) = a.get("s") {
        write(l, labels(&o, "").as_bytes())?;
    }
    say!("${:04x}-${:04x} ({} bytes)", lo, hi, hi - lo);
    Ok(())
}

const STORE_END: usize = 0xfff0;

struct Part {
    name: String,
    src: PathBuf,
    bars: usize,
    gap: usize,
    tail: usize, // stand-alone builds: frames kept free at the end, as the following part needs them in the demo
}

/// `known`: what is certain to be in memory when the list is unpacked (above 255 = unknown); the packed data may copy from it.
/// segment list: address, ZX0 stream, ... end mark. Returns it with (offset, address, length) of every segment
fn pack(known: &[u16], mem: &[u8], segs: &[(usize, usize)], end: &[u8]) -> (Vec<u8>, Vec<(usize, usize, usize)>) {
    let mut known = known.to_vec();
    let mut b = vec![];
    let mut info = vec![];
    for (s, n) in segs {
        info.push((b.len(), *s, *n));
        b.push(*s as u8);
        b.push((*s >> 8) as u8);
        b.extend(zx0::compress_after(&known[..*s], &mem[*s..*s + *n]));
        for i in *s..*s + *n {
            known[i] = mem[i] as u16;
        }
    }
    b.extend(end);
    (b, info)
}

/// Moves pieces of the last part into the unused gaps of the resident area, so that all the other parts get more room.
fn fill_gaps(known: &[u16], fmem: &mut [u8], used: &[bool], pmem: &[u8], segs: &[(usize, usize)]) -> (Vec<u8>, Vec<(usize, usize, usize)>) {
    let mut gaps = vec![];
    let mut i = 0x0800;
    while i < 0x2000 {
        let s = i;
        while i < 0x2000 && !used[i] {
            i += 1;
        }
        if i - s >= 80 {
            gaps.push((s, i - s));
        }
        i = i.max(s + 1);
    }
    gaps.sort_by_key(|g| std::cmp::Reverse(g.1));
    let mut segs = segs.to_vec();
    let mut chain: Vec<(usize, Vec<u8>)> = vec![]; // (address, packed piece without end mark)
    for (at, room) in gaps {
        let room = room - 4;
        let mut best: Option<(usize, usize, Vec<u8>, usize)> = None; // (saved, segment, piece, length)
        for (k, (s, n)) in segs.iter().enumerate() {
            // longest tail of this segment that fits
            let (mut lo, mut hi) = (0, (*n).saturating_sub(16).min(4000));
            while lo < hi {
                let m = (lo + hi + 1) / 2;
                if zx0::compress(&pmem[s + n - m..s + n]).len() + 2 <= room { lo = m } else { hi = m - 1 }
            }
            if lo < 32 {
                continue;
            }
            let whole = zx0::compress(&pmem[*s..s + n]).len();
            let rest = zx0::compress(&pmem[*s..s + n - lo]).len();
            let saved = whole.saturating_sub(rest);
            if best.as_ref().map_or(true, |b| saved > b.0) {
                let a = s + n - lo;
                let mut piece = vec![a as u8, (a >> 8) as u8];
                piece.extend(zx0::compress(&pmem[a..s + n]));
                best = Some((saved, k, piece, lo));
            }
        }
        if let Some((saved, k, piece, l)) = best {
            if saved > 40 {
                say!("gap ${:04x}: {} bytes of the last part, saves {}", at, piece.len(), saved);
                segs[k].1 -= l;
                chain.push((at, piece));
            }
        }
    }
    let jump = |i: usize, chain: &Vec<(usize, Vec<u8>)>| -> Vec<u8> {
        match chain.get(i) {
            Some((a, _)) => vec![1, 0, *a as u8, (*a >> 8) as u8],
            None => vec![0, 0],
        }
    };
    let mut known2 = known.to_vec();
    for (s, n) in &segs {
        for i in *s..s + n {
            known2[i] = pmem[i] as u16;
        }
    }
    for (_, p) in chain.iter_mut() {
        let s = p[0] as usize | (p[1] as usize) << 8;
        let n = zx0::decompress(&p[2..]).0.len();
        let q = zx0::compress_after(&known2[..s], &pmem[s..s + n]);
        p.truncate(2);
        p.extend(q);
        for i in s..s + n {
            known2[i] = pmem[i] as u16;
        }
    }
    for i in 0..chain.len() {
        let (a, p) = &chain[i];
        fmem[*a..a + p.len()].copy_from_slice(p);
        let j = jump(i + 1, &chain);
        fmem[a + p.len()..a + p.len() + j.len()].copy_from_slice(&j);
    }
    pack(known, pmem, &segs, &jump(0, &chain))
}

fn do_build(a: &Args) -> R<()> {
    let cfgp = a.p(0)?;
    let cfg = std::fs::read_to_string(cfgp).map_err(|x| format!("{}: {}", cfgp, x))?;
    let base = Path::new(cfgp).parent().unwrap_or(Path::new("")).to_path_buf();
    let out = a.need("o")?.trim_end_matches(".prg").to_string();
    let (mut fw, mut boot, mut title, mut id, mut file) = (PathBuf::new(), PathBuf::new(), String::new(), "2A".to_string(), String::new());
    let mut art = vec![];
    let mut parts: Vec<Part> = vec![];
    let mut defs: Vec<(String, f64)> = vec![];
    for l in cfg.lines() {
        let l = l.split('#').next().unwrap().trim_end();
        let mut w = l.trim().splitn(2, ' ');
        let k = w.next().unwrap_or("");
        let v = w.next().unwrap_or("").trim();
        match k {
            "" => {}
            "fw" => fw = base.join(v),
            "boot" => boot = base.join(v),
            "title" => title = v.to_string(),
            "id" => id = v.to_string(),
            "file" => file = v.to_string(),
            "dir" => art.push(v.trim_matches('"').to_string()),
            "define" => {
                let (n, x) = v.split_once('=').ok_or("bad define")?;
                defs.push((n.trim().to_string(), num(x.trim())?));
            }
            "part" => {
                let f: Vec<&str> = v.split_whitespace().collect();
                let mut p = Part { name: f[0].to_string(), src: base.join(f[1]), bars: 0, gap: 48, tail: 48 };
                for x in &f[2..] {
                    let (n, v) = x.split_once('=').ok_or("bad part option")?;
                    match n {
                        "bars" => p.bars = v.parse().map_err(|_| "bad bars")?,
                        "gap" => p.gap = v.parse().map_err(|_| "bad gap")?,
                        "tail" => p.tail = v.parse().map_err(|_| "bad tail")?,
                        _ => return Err(format!("unknown part option {}", n)),
                    }
                }
                parts.push(p);
            }
            _ => return Err(format!("unknown config line: {}", l)),
        }
    }
    for d in a.opt.get("D").cloned().unwrap_or_default() {
        let (n, v) = d.split_once('=').ok_or("bad -D")?;
        defs.push((n.to_string(), num(v)?));
    }
    let solo = a.get("only").is_some();
    if let Some(o) = a.get("only") {
        let want: Vec<&str> = o.split(',').collect();
        for w in &want {
            if !parts.iter().any(|p| p.name == *w) {
                return Err(format!("no part named {}", w));
            }
        }
        parts.retain(|p| want.contains(&p.name.as_str()));
    }
    defs.push(("NPARTS".into(), parts.len() as f64));
    let mut lbl = String::new();
    let mut listing = String::new();
    // framework
    let fwo = asm::assemble(&fw, &defs)?;
    for p in &fwo.prints {
        say!("fw: {}", p);
    }
    lbl += &labels(&fwo, "");
    listing += &fwo.listing;
    let fsym: HashMap<&str, f64> = fwo.symbols.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let mut pdefs = defs.clone();
    for (k, v) in &fwo.symbols {
        if k.starts_with("fw_") || k.starts_with("mus_") {
            pdefs.push((k.clone(), *v));
        }
    }
    // parts
    // tables of the resident area that nobody ever changes
    let mut known = vec![0x100u16; 0x10000];
    for l in ["fw_sin", "fw_font"] {
        if let Some(a) = fwo.symbols.iter().find(|s| s.0 == l).map(|s| s.1 as usize) {
            for i in a..a + if l == "fw_sin" { 256 } else { 512 } {
                known[i] = fwo.mem[i] as u16;
            }
        }
    }
    let mut blobs = vec![]; // (packed bytes, segment list, entry, memend)
    let mut pmems = vec![];
    let mut join = vec![];
    for (i, p) in parts.iter().enumerate() {
        let mut d = pdefs.clone();
        d.push(("PART_INDEX".into(), i as f64));
        d.push(("PART_BARS".into(), p.bars as f64));
        d.push(("PART_SOLO".into(), solo as i32 as f64));
        let src = p.src.clone();
        let known = known.clone();
        join.push(std::thread::Builder::new().stack_size(256 << 20).spawn(move || -> R<_> {
            let o = asm::assemble(&src, &d)?;
            let mut segs: Vec<(usize, usize)> = vec![];
            let mut i = 0;
            while i < 65536 {
                if o.used[i] {
                    let s = i;
                    while i < 65536 && o.used[i] {
                        i += 1;
                    }
                    match segs.last_mut() {
                        Some(l) if s - (l.0 + l.1) <= 4 => l.1 = i - l.0,
                        _ => segs.push((s, i - s)),
                    }
                } else {
                    i += 1;
                }
            }
            let (b, info) = pack(&known, &o.mem, &segs, &[0, 0]);
            Ok((b, info, o))
        }).unwrap());
    }
    for (p, j) in parts.iter().zip(join) {
        let (b, info, o) = j.join().map_err(|_| "assembler thread crashed")??;
        for x in &o.prints {
            say!("{}: {}", p.name, x);
        }
        let get = |n: &str| o.symbols.iter().find(|s| s.0 == n).map(|s| s.1 as usize);
        let entry = get("part_main").ok_or(format!("{}: part_main label missing", p.name))?;
        let memend = get("part_memend").unwrap_or_else(|| info.iter().map(|x| x.1 + x.2).max().unwrap());
        lbl += &labels(&o, &format!("{}.", p.name)).lines().filter(|l| !l.contains(".fw_") && !l.contains(".mus_")).map(|l| format!("{}\n", l)).collect::<String>();
        listing += &format!("\n;================ {} ================\n{}", p.name, o.listing);
        blobs.push((b, info, entry, memend));
        pmems.push(o.mem);
    }
    let mut fmem = fwo.mem.clone();
    if !solo && parts.len() > 2 {
        // (label seg_next: the framework knows the jump mark)
        let mut j = blobs.pop().unwrap();
        let segs: Vec<(usize, usize)> = j.1.iter().map(|x: &(usize, usize, usize)| (x.1, x.2)).collect();
        (j.0, j.1) = fill_gaps(&known, &mut fmem, &fwo.used, &pmems.pop().unwrap(), &segs);
        blobs.push(j);
    }
    // layout
    let total: usize = blobs.iter().map(|b| b.0.len()).sum();
    let store = STORE_END - total;
    let mut at = store;
    let mut table = vec![];
    let mut bar = 0usize;
    let mut starts = vec![];
    for p in &parts {
        starts.push(bar * 96 + if solo { 96 } else { 0 });
        bar += p.bars;
    }
    say!("part       store       packed  unpacked  runtime top   limit   frames");
    let mut errs = vec![];
    for (i, (p, b)) in parts.iter().zip(&blobs).enumerate() {
        let end = if i + 1 < parts.len() { starts[i + 1] - parts[i + 1].gap } else if solo && p.bars > 0 { starts[i] + p.bars * 96 - p.tail } else { 0xffff };
        let next = at + b.0.len();
        let limit = if i + 1 < parts.len() { next } else { STORE_END };
        let raw: usize = b.1.iter().map(|x| x.2).sum();
        say!("{:<10} {:04x}-{:04x}  {:6}  {:8}  {:04x}          {:04x}    {}-{}", p.name, at, next, b.0.len(), raw, b.3, limit, starts[i], end);
        for (o, s, n) in &b.1 {
            say!("             seg {:04x}-{:04x}", s, s + n);
            if s + n > at + o && *s < STORE_END.max(s + 1) {
                errs.push(format!("{}: segment ${:04x}-${:04x} would overwrite packed data still at ${:04x}", p.name, s, s + n, at + o));
            }
            if *s < 0x2000 && s + n > 0x0800 {
                errs.push(format!("{}: segment ${:04x}-${:04x} hits the resident area $0800-$1fff", p.name, s, s + n));
            }
        }
        if b.3 > limit {
            errs.push(format!("{}: part_memend ${:04x} is above its limit ${:04x}", p.name, b.3, limit));
        }
        for v in [at, b.2, starts[i], end] {
            table.push(v as u8);
            table.push((v >> 8) as u8);
        }
        at = next;
    }
    if !errs.is_empty() {
        return Err(errs.join("\n"));
    }
    // resident image
    let tab = *fsym.get("fw_parts").ok_or("fw_parts missing")? as usize;
    fmem[tab..tab + table.len()].copy_from_slice(&table);
    let (lo, hi) = span(&fwo)?;
    let res = zx0::compress(&fmem[lo..hi]);
    let mut blob = res.clone();
    for b in &blobs {
        blob.extend(&b.0);
    }
    let mut bd = defs.clone();
    bd.push(("RES_DEST".into(), lo as f64));
    bd.push(("RES_START".into(), fsym["fw_start"]));
    bd.push(("BLOB_LEN".into(), blob.len() as f64));
    bd.push(("BLOB_AT".into(), (STORE_END - blob.len()) as f64));
    let bo = asm::assemble(&boot, &bd)?;
    let (blo, bhi) = span(&bo)?;
    let mut prg = vec![blo as u8, (blo >> 8) as u8];
    prg.extend(&bo.mem[blo..bhi]);
    prg.extend(&blob);
    let top = blo + prg.len() - 2;
    say!("resident ${:04x}-${:04x} packed {}   PRG ${:04x}-${:04x}  {} bytes, {} blocks", lo, hi, res.len(), blo, top, prg.len(), (prg.len() + 253) / 254);
    if top > 0xd000 {
        return Err("PRG does not fit below $D000".into());
    }
    write(&format!("{}.prg", out), &prg)?;
    write(&format!("{}.lbl", out), lbl.as_bytes())?;
    write(&format!("{}.lst", out), listing.as_bytes())?;
    let fname = if file.is_empty() { title.clone() } else { file };
    write(&format!("{}.d64", out), &d64::make(&title, &id, &[(fname, prg)], &art))?;
    Ok(())
}

// ------------------------------------------------------------ VICE based commands

struct Run {
    v: Vice,
    lbl: HashMap<String, u16>,
    tick: u16,
    frame: u16,
}

fn start(a: &Args) -> R<Run> {
    let prg = a.p(0)?;
    let lf = a.get("s").map(|s| s.to_string()).unwrap_or_else(|| Path::new(prg).with_extension("lbl").to_string_lossy().to_string());
    let t = std::fs::read_to_string(&lf).map_err(|x| format!("{}: {}", lf, x))?;
    let mut lbl = HashMap::new();
    for l in t.lines() {
        if let Some((n, v)) = l.split_once(' ') {
            lbl.insert(n.to_string(), u32::from_str_radix(v, 16).unwrap_or(0) as u16);
        }
    }
    let mut extra: Vec<String> = vec![];
    extra.push("-VICIImodel".into());
    extra.push(a.get("model").unwrap_or("6569").into());
    if a.get("fire").is_some() {
        extra.extend(["-controlport1device".to_string(), "37".to_string()]);
    }
    if let Some(x) = a.get("x") {
        extra.extend(x.split_whitespace().map(|s| s.to_string()));
    }
    let tick = *lbl.get("fw_tick").ok_or("label fw_tick not found")?;
    let frame = *lbl.get("fw_frame").ok_or("label fw_frame not found")?;
    let v = Vice::start(prg, &extra)?;
    Ok(Run { v, lbl, tick, frame })
}

impl Run {
    fn addr(&self, s: &str) -> R<u16> {
        if s.starts_with('$') {
            return num(s).map(|v| v as u16);
        }
        if let Some(v) = self.lbl.get(s) {
            return Ok(*v);
        }
        let hits: Vec<_> = self.lbl.iter().filter(|(k, _)| k.ends_with(&format!(".{}", s))).collect();
        match hits.len() {
            1 => Ok(*hits[0].1),
            0 => Err(format!("unknown label {}", s)),
            _ => Err(format!("ambiguous label {}", s)),
        }
    }
    /// run until fw_tick has been called for frame n (stops at fw_tick entry with fw_frame == n)
    fn to_frame(&mut self, n: usize) -> R<()> {
        let c = format!("(@ram:${:04x} == ${:02x}) && (@ram:${:04x} == ${:02x})", self.frame, n & 255, self.frame + 1, n >> 8);
        let k = self.v.checkpoint(self.tick, self.tick, 4, Some(&c))?;
        self.v.go()?;
        self.v.delete(k)
    }
    /// continue to the end of the visible picture so the frame buffer holds one whole frame
    fn to_line(&mut self, line: u16) -> R<()> {
        let k = self.v.checkpoint(0, 0xffff, 4, Some(&format!("RL == ${:x}", line)))?;
        self.v.go()?;
        self.v.delete(k)
    }
}

fn frames(a: &Args) -> R<Vec<usize>> {
    let mut v = vec![];
    if let Some(f) = a.get("f") {
        for x in f.split(',') {
            v.push(num(x)? as usize);
        }
    }
    if let Some(r) = a.get("r") {
        let p: Vec<usize> = r.split(':').map(|x| x.parse().unwrap_or(0)).collect();
        if p.len() != 3 {
            return Err("-r start:step:count".into());
        }
        for i in 0..p[2] {
            v.push(p[0] + i * p[1]);
        }
    }
    if v.is_empty() {
        return Err("need -f or -r".into());
    }
    v.sort();
    v.dedup();
    Ok(v)
}

fn do_shot(a: &Args) -> R<()> {
    let out = a.need("o")?.to_string();
    if let Some(n) = a.get("raw") {
        // picture after n video frames, for machines on which the demo refuses to start
        let mut r = start(a)?;
        for _ in 0..num(n)? as usize {
            r.to_line(0x10)?;
            r.to_line(0xf8)?;
        }
        let (pal, s) = (r.v.palette()?, r.v.screen()?);
        return write(&out, &img::png(s.w, s.h, &s.px, Some(&pal)));
    }
    let fr = frames(a)?;
    if fr.windows(2).any(|w| w[1] <= w[0]) {
        return Err("frame numbers have to rise".into());
    }
    let mut r = start(a)?;
    let mut shots = vec![];
    let mut pal = vec![];
    let mut last = usize::MAX;
    for f in fr {
        // after a picture the machine already is at the bottom of the next frame
        if last != usize::MAX && f > last && f <= last + 4 {
            // too close for a frame number breakpoint: the counter may already have passed it
            for _ in last + 1..f {
                r.to_line(0x10)?;
                r.to_line(0x12c)?;
            }
        } else {
            r.to_frame(f)?;
            r.to_line(0x12c)?; // bottom of this frame
        }
        last = f;
        r.to_line(0x10)?;
        r.to_line(0x12c)?;
        if pal.is_empty() {
            pal = r.v.palette()?;
        }
        shots.push((f.to_string(), r.v.screen()?));
    }
    drop(r);
    if a.get("single").is_some() {
        for (n, s) in &shots {
            write(&format!("{}_{}.png", out.trim_end_matches(".png"), n), &img::png(s.w, s.h, &s.px, Some(&pal)))?;
        }
    } else {
        let cols = a.get("cols").and_then(|c| c.parse().ok()).unwrap_or(3);
        let (w, h, px) = img::sheet(&shots, cols);
        write(&out, &img::png(w, h, &px, Some(&pal)))?;
    }
    say!("{} frame(s) -> {}", shots.len(), out);
    Ok(())
}

fn do_gif(a: &Args) -> R<()> {
    let step: usize = a.get("step").and_then(|v| v.parse().ok()).unwrap_or(2);
    let sc: usize = a.get("scale").and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut g: Option<img::Gif> = None;
    let mut n = 0;
    let mut r = start(a)?;
    let bottom = r.v.checkpoint(0, 0xffff, 4, Some("RL == $12c"))?;
    let top = r.v.checkpoint(0, 0xffff, 4, Some("RL == $10"))?;
    for part in a.need("r")?.split(',') {
        let p: Vec<usize> = part.split(':').map(|x| x.parse().unwrap_or(0)).collect();
        r.v.toggle(bottom, false)?;
        r.v.toggle(top, false)?;
        r.to_frame(p[0])?;
        for i in 0..p[1] {
            r.v.toggle(bottom, false)?;
            r.v.toggle(top, true)?;
            r.v.go()?;
            r.v.toggle(top, false)?;
            r.v.toggle(bottom, true)?;
            r.v.go()?;
            if i % step == 0 {
                let s = r.v.screen()?;
                if g.is_none() {
                    g = Some(img::Gif::new(s.w * sc, s.h * sc, &r.v.palette()?));
                }
                let px = if sc == 1 { s.px } else { (0..s.h * sc).flat_map(|y| (0..s.w * sc).map(move |x| (y / sc, x / sc))).map(|(y, x)| s.px[y * s.w + x]).collect() };
                g.as_mut().unwrap().frame(&px, 2 * step as u16);
                n += 1;
            }
        }
    }
    drop(r);
    let d = g.ok_or("no frames")?.done();
    let o = a.need("o")?;
    say!("{} pictures, {} KB -> {}", n, d.len() / 1024, o);
    write(o, &d)
}

fn do_scan(a: &Args) -> R<()> {
    let p: Vec<usize> = a.need("r")?.split(':').map(|x| x.parse().unwrap_or(0)).collect();
    if p.len() != 2 || p[1] < 4 {
        return Err("-r start:count".into());
    }
    let mut r = start(a)?;
    r.to_frame(p[0])?;
    let bottom = r.v.checkpoint(0, 0xffff, 4, Some("RL == $12c"))?;
    let top = r.v.checkpoint(0, 0xffff, 4, Some("RL == $10"))?;
    r.v.toggle(top, false)?;
    r.v.go()?;
    let pal = r.v.palette()?;
    let lt = scan::lum_table(&pal);
    let mut recs = vec![];
    let mut whole = scan::Whole::default();
    let (mut p1, mut p2): (Option<vice::Shot>, Option<vice::Shot>) = (None, None);
    for i in 0..p[1] {
        r.v.toggle(bottom, false)?;
        r.v.toggle(top, true)?;
        r.v.go()?;
        r.v.toggle(top, false)?;
        r.v.toggle(bottom, true)?;
        r.v.go()?;
        let s = r.v.screen()?;
        recs.push(scan::measure(p[0] + i, &s, p1.as_ref(), p2.as_ref(), &lt));
        whole.add(&s, &lt);
        p2 = p1.take();
        p1 = Some(s);
    }
    drop(r);
    let w = a.get("w").and_then(|v| v.parse().ok()).unwrap_or(48);
    let sus = scan::report(&recs, &whole, w);
    if let (Some(o), false) = (a.get("o"), sus.is_empty()) {
        // show each suspicious frame with its neighbours
        let mut f: Vec<String> = vec![];
        for s in sus.iter().take(8) {
            f.extend([s - 1, *s, s + 1].iter().map(|x| x.to_string()));
        }
        let mut b = Args { pos: a.pos.clone(), opt: a.opt.clone() };
        b.opt.insert("f".into(), vec![f.join(",")]);
        b.opt.remove("r");
        b.opt.insert("o".into(), vec![o.to_string()]);
        do_shot(&b)?;
    }
    Ok(())
}

fn do_peek(a: &Args) -> R<()> {
    let f = frames(a)?;
    let n = num(a.get("n").unwrap_or("16"))? as usize;
    let mut r = start(a)?;
    let ad = r.addr(a.need("a")?)?;
    let mut fire: Vec<(usize, u8)> = vec![];
    if let Some(x) = a.get("fire") {
        let q: Vec<usize> = x.split(',').map(|x| x.parse().unwrap_or(0)).collect();
        fire = q.iter().enumerate().map(|(i, f)| (*f, if i % 2 == 0 { 0xef } else { 0xff })).collect();
    }
    for f in f {
        while !fire.is_empty() && fire[0].0 <= f {
            let (t, v) = fire.remove(0);
            r.to_frame(t)?;
            r.v.joyport(0, v)?;
        }
        r.to_frame(f)?;
        let m = r.v.mem(ad, n)?;
        say!("frame {}", f);
        for (i, c) in m.chunks(16).enumerate() {
            say!("{:04x}  {}", ad as usize + i * 16, c.iter().map(|b| format!("{:02x} ", b)).collect::<String>());
        }
    }
    Ok(())
}

fn do_prof(a: &Args) -> R<()> {
    let f = frames(a)?;
    let n = num(a.get("n").unwrap_or("20"))? as usize;
    let mut r = start(a)?;
    let (x, y) = (r.addr(a.need("a")?)?, r.addr(a.need("b")?)?);
    for f in f {
        r.to_frame(f)?;
        let ka = r.v.checkpoint(x, x, 4, None)?;
        let kb = r.v.checkpoint(y, y, 4, None)?;
        let mut v: Vec<i64> = vec![];
        let mut lines = vec![];
        let mut t0: Option<i64> = None;
        let mut guard = 0;
        while v.len() < n && guard < n * 20 {
            guard += 1;
            let pc = r.v.go()?;
            let g = r.v.regs()?;
            let fr = r.v.mem(r.frame, 2)?;
            let fr = fr[0] as i64 + 256 * fr[1] as i64;
            let _ = fr;
            let t = g["LIN"] as i64 * 63 + g["CYC"] as i64;
            if pc == x {
                t0 = Some(t);
                lines.push(g["LIN"]);
            }
            if pc == y {
                if let Some(s) = t0.take() {
                    v.push((t - s).rem_euclid(19656));
                }
            }
        }
        r.v.delete(ka)?;
        r.v.delete(kb)?;
        if v.is_empty() {
            say!("frame {}: no samples", f);
            continue;
        }
        say!(
            "frame {}: {} samples  min {} avg {} max {} cycles (modulo one frame = 19656)   A at raster lines {}..{}",
            f,
            v.len(),
            v.iter().min().unwrap(),
            v.iter().sum::<i64>() / v.len() as i64,
            v.iter().max().unwrap(),
            lines.iter().min().unwrap(),
            lines.iter().max().unwrap()
        );
    }
    Ok(())
}

fn do_count(a: &Args) -> R<()> {
    let f = frames(a)?;
    let n = num(a.get("n").unwrap_or("100"))? as usize;
    let mut r = start(a)?;
    let x = r.addr(a.need("a")?)?;
    for f in f {
        r.to_frame(f)?;
        let ka = r.v.checkpoint(x, x, 4, None)?;
        let c = format!("(@ram:${:04x} == ${:02x}) && (@ram:${:04x} == ${:02x})", r.frame, (f + n) & 255, r.frame + 1, (f + n) >> 8);
        let kb = r.v.checkpoint(r.tick, r.tick, 4, Some(&c))?;
        let mut hits = 0;
        loop {
            let pc = r.v.go()?;
            if pc == r.tick && x != r.tick {
                break;
            }
            hits += 1;
            if hits > n * 400 {
                break;
            }
        }
        r.v.delete(ka)?;
        r.v.delete(kb)?;
        say!("frames {}..{}: {} hits = {:.2} per second", f, f + n, hits, hits as f64 * 50.12 / n as f64);
    }
    Ok(())
}

fn do_when(a: &Args) -> R<()> {
    let n = num(a.get("n").unwrap_or("1"))? as usize;
    let mut r = start(a)?;
    let x = r.addr(a.need("a")?)?;
    let t = r.addr("fw_t")?;
    r.to_frame(2)?; // the framework is running
    r.v.checkpoint(x, x, 4, None)?;
    for _ in 0..n {
        r.v.go()?;
        let f = r.v.mem(r.frame, 2)?;
        let q = r.v.mem(t, 2)?;
        let g = r.v.regs()?;
        say!("fw_frame {}   fw_t {}   raster line {}", f[0] as usize + 256 * f[1] as usize, i16::from_le_bytes([q[0], q[1]]), g["LIN"]);
        if let Some(o) = a.get("o") {
            write(o, &r.v.mem_bank(0, 0x10000, 1)?)?; // RAM at this moment
        }
    }
    Ok(())
}

fn do_wav(a: &Args) -> R<()> {
    let prg = a.p(0)?;
    let secs = num(a.need("t")?)?;
    let out = std::env::current_dir().unwrap().join(a.need("o")?);
    let tmp = std::env::temp_dir().join(format!("c64w{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|x| x.to_string())?;
    let p = tmp.join("demo.prg");
    std::fs::copy(prg, &p).map_err(|x| x.to_string())?;
    let w = tmp.join("o.wav");
    let sid = if a.get("sid") == Some("8580") { "257" } else { "256" };
    let _ = std::process::Command::new(vice::vice_exe()?)
        // "wav" is a file-only device: nothing is ever played on the speakers. It only records at 100% speed.
        .args(["-default", "-console", "-silent", "-pal", "-sound", "-soundrate", "44100", "-soundoutput", "1", "-sounddev", "wav", "-soundarg"])
        .arg(&w)
        .args(["-sidenginemodel", sid, "+autostart-delay-random", "-autostartprgmode", "1", "-limitcycles", &format!("{}", ((secs + 3.0) * 985248.0) as u64)])
        .arg(&p)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|x| x.to_string())?;
    let d = std::fs::read(&w).map_err(|x| format!("no recording produced: {}", x))?;
    write(&out.to_string_lossy(), &d)?;
    let _ = std::fs::remove_dir_all(&tmp);
    say!("{} bytes -> {}", d.len(), out.display());
    Ok(())
}

fn real_main() -> R<()> {
    let av: Vec<String> = std::env::args().skip(1).collect();
    if av.is_empty() {
        return Err(USAGE.into());
    }
    let a = args(&av[1..]);
    match av[0].as_str() {
        "asm" => do_asm(&a),
        "build" => do_build(&a),
        "shot" => do_shot(&a),
        "peek" => do_peek(&a),
        "scan" => do_scan(&a),
        "gif" => do_gif(&a),
        "when" => do_when(&a),
        "prof" => do_prof(&a),
        "count" => do_count(&a),
        "wav" => do_wav(&a),
        "spec" => spec::report(a.p(0)?, a.get("w").and_then(|v| v.parse().ok()).unwrap_or(4.0)),
        "zx0" => {
            let d = std::fs::read(a.p(0)?).map_err(|x| x.to_string())?;
            let c = zx0::compress(&d);
            say!("{} -> {}", d.len(), c.len());
            write(a.p(1)?, &c)
        }
        _ => Err(USAGE.into()),
    }
}

fn main() {
    let h = std::thread::Builder::new().stack_size(512 << 20).spawn(real_main).unwrap();
    match h.join() {
        Ok(Ok(())) => {}
        Ok(Err(m)) => {
            eprintln!("error: {}", m);
            std::process::exit(1);
        }
        Err(_) => std::process::exit(2),
    }
}
