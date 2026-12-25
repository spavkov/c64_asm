// mp4 - turns captured C64 pictures and a sound recording into an MP4 (H.264 + AAC) with the encoders of Windows itself.
// No crates, Windows 10/11 only. Not needed to build the demo.
//   rustc -O --edition 2021 tools/mp4.rs -o out/mp4.exe
//   mp4 make out.mp4 pics.raw first in.wav sync from:count[,from:count...] musicfrom [fade frames] [Mbit]
//        fade: pictures at the end that go to black, 0 when left out; Mbit: 30 when left out
//        environment variable MP4_SOFTWARE set to anything: use the encoder of Windows instead of the one of the graphics card
//   mp4 pack pics.raw dir:from:to[:shift],...                    packs dir/a_N.png (c64tool shot -single) of the frames from..to, N = frame - shift
//   mp4 check out.mp4 pics.raw first from:count[,...] [step]      decodes the film and compares it with the pictures
//        (leave the faded pictures at the end out of the list: they differ on purpose)
//   mp4 sound out.mp4 out.wav                                     takes the sound out of the film again
// pics.raw: 384x272 pictures, two 4 bit colour numbers a byte, the first one is frame number `first`; pics.raw.pal: 16 RGB values
// sync: seconds into the recording at which picture 0 would start. musicfrom: number of the picture whose sound comes first.
use std::ffi::c_void;
use std::io::{Read, Seek, SeekFrom, Write};
type P = *mut c_void;
type H = i32;
#[repr(C)]
#[derive(Clone, Copy)]
struct Guid(u32, u16, u16, [u8; 8]);
#[link(name = "mfplat")]
extern "system" {
    fn MFStartup(v: u32, f: u32) -> H;
    fn MFShutdown() -> H;
    fn MFCreateAttributes(p: *mut P, n: u32) -> H;
    fn MFCreateMediaType(p: *mut P) -> H;
    fn MFCreateSample(p: *mut P) -> H;
    fn MFCreateMemoryBuffer(n: u32, p: *mut P) -> H;
}
#[link(name = "mfreadwrite")]
extern "system" {
    fn MFCreateSinkWriterFromURL(u: *const u16, s: P, a: P, p: *mut P) -> H;
    fn MFCreateSourceReaderFromURL(u: *const u16, a: P, p: *mut P) -> H;
}
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(r: P, f: u32) -> H;
}
const W: usize = 384;
const HT: usize = 272;
const SC: usize = 5; // one C64 pixel = 5x5
const VW: usize = 2560;
const VH: usize = 1440;
const X0: usize = (VW - W * SC) / 2;
const Y0: usize = (VH - HT * SC) / 2;
const FPS: f64 = 50.0; // the film; a PAL C64 makes 985248/19656 pictures a second, the sound is stretched to match (0.25 %)
const C64: f64 = 985248.0 / 19656.0;
const RATE: usize = 48000;

fn g(s: &str) -> Guid {
    let h: String = s.chars().filter(|c| *c != '-').collect();
    let n = |a: usize, b: usize| u64::from_str_radix(&h[a..b], 16).unwrap();
    let mut t = [0u8; 8];
    for i in 0..8 {
        t[i] = n(16 + 2 * i, 18 + 2 * i) as u8;
    }
    Guid(n(0, 8) as u32, n(8, 12) as u16, n(12, 16) as u16, t)
}
fn ok(h: H, what: &str) {
    if h < 0 {
        eprintln!("error: {} (0x{:08x})", what, h);
        std::process::exit(1);
    }
}
macro_rules! com { ($o:expr, $i:expr, ($($t:ty),*) $(, $a:expr)*) => {{
    let o: P = $o; let f: unsafe extern "system" fn(P $(, $t)*) -> H = std::mem::transmute(*(*(o as *mut *mut usize)).add($i)); f(o $(, $a)*) }} }
unsafe fn release(o: P) {
    com!(o, 2, ());
}
unsafe fn u32s(o: P, k: &str, v: u32) {
    ok(com!(o, 21, (*const Guid, u32), &g(k), v), k);
}
unsafe fn u64s(o: P, k: &str, a: u32, b: u32) {
    ok(com!(o, 22, (*const Guid, u64), &g(k), (a as u64) << 32 | b as u64), k);
}
unsafe fn guids(o: P, k: &str, v: &str) {
    ok(com!(o, 24, (*const Guid, *const Guid), &g(k), &g(v)), k);
}
const MAJOR: &str = "48eba18e-f8c9-4687-bf11-0a74c9f96a8f";
const SUB: &str = "f7e34c9a-42e8-4714-b74b-cb29d72c35e5";
const VIDEO: &str = "73646976-0000-0010-8000-00aa00389b71";
const AUDIO: &str = "73647561-0000-0010-8000-00aa00389b71";
const NV12: &str = "3231564e-0000-0010-8000-00aa00389b71";
const PCM: &str = "00000001-0000-0010-8000-00aa00389b71";
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn video_type(sub: &str) -> P {
    let mut t: P = std::ptr::null_mut();
    ok(MFCreateMediaType(&mut t), "media type");
    guids(t, MAJOR, VIDEO);
    guids(t, SUB, sub);
    u32s(t, "e2724bb8-e676-4806-b4b2-a8d6efb44ccd", 2); // progressive
    u64s(t, "1652c33d-d6b2-4012-b834-72030849a37d", VW as u32, VH as u32);
    u64s(t, "c459a2e8-3d2c-4e44-b132-fee5156c7bb0", FPS as u32, 1);
    u64s(t, "c6376a1e-8d0a-4027-be45-6d9a0ad39bb6", 1, 1);
    u32s(t, "3e23d450-2c75-4d25-a00e-b91670d12327", 1); // BT.709
    u32s(t, "dbfbe4d7-0740-4ee0-8192-850ab0e21935", 2);
    u32s(t, "5fb0fce9-be5c-4935-a811-ec838f8eed93", 5);
    u32s(t, "c21b8ee5-b956-4071-8daf-325edf5cab11", 2); // 16..235
    t
}
unsafe fn audio_type(sub: &str, bytes: u32) -> P {
    let mut t: P = std::ptr::null_mut();
    ok(MFCreateMediaType(&mut t), "media type");
    guids(t, MAJOR, AUDIO);
    guids(t, SUB, sub);
    u32s(t, "5faeeae7-0290-4c31-9e8a-c534f68d9dba", RATE as u32);
    u32s(t, "37e48bf5-645e-4c5b-89de-ada9e29b696a", 2);
    u32s(t, "f2deb57f-40fa-4764-aa33-ed4f2d1ff669", 16);
    u32s(t, "1aab75c8-cfef-451c-ab95-ac034b8e1731", bytes);
    if sub == PCM {
        u32s(t, "322de230-9eeb-43bd-ab7a-ff412251541d", 4);
    }
    t
}
unsafe fn sample(w: P, stream: u32, data: &[u8], time: i64, dur: i64) {
    let (mut b, mut s): (P, P) = (std::ptr::null_mut(), std::ptr::null_mut());
    ok(MFCreateMemoryBuffer(data.len() as u32, &mut b), "buffer");
    let mut p: *mut u8 = std::ptr::null_mut();
    ok(com!(b, 3, (*mut *mut u8, *mut u32, *mut u32), &mut p, std::ptr::null_mut(), std::ptr::null_mut()), "lock");
    std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
    com!(b, 4, ());
    ok(com!(b, 6, (u32), data.len() as u32), "length");
    ok(MFCreateSample(&mut s), "sample");
    ok(com!(s, 42, (P), b), "add buffer");
    ok(com!(s, 36, (i64), time), "time");
    ok(com!(s, 38, (i64), dur), "duration");
    ok(com!(w, 6, (u32, P), stream, s), "write sample");
    release(s);
    release(b);
}
fn yuv(c: &[u8], f: f64) -> [f64; 3] {
    let (r, g, b) = (c[0] as f64 / 255.0 * f, c[1] as f64 / 255.0 * f, c[2] as f64 / 255.0 * f);
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    [16.0 + 219.0 * y, 128.0 + 224.0 * (b - y) / 1.8556, 128.0 + 224.0 * (r - y) / 1.5748]
}
// one picture as NV12, light f (0..1)
fn picture(px: &[u8], pal: &[u8], f: f64, out: &mut Vec<u8>) {
    let t: Vec<[f64; 3]> = (0..16).map(|i| yuv(&pal[i * 3..i * 3 + 3], f)).collect();
    let at = |x: usize, y: usize| (px[(y * W + x) / 2] >> ((x & 1) * 4) & 15) as usize;
    out.clear();
    out.resize(VW * VH, 16);
    out.resize(VW * VH * 3 / 2, 128);
    for y in 0..HT {
        let o = (Y0 + y * SC) * VW;
        for x in 0..W {
            let v = t[at(x, y)][0].round() as u8;
            out[o + X0 + x * SC..o + X0 + x * SC + SC].fill(v);
        }
        for k in 1..SC {
            out.copy_within(o..o + VW, o + k * VW);
        }
    }
    // colour: one value for 2x2 pixels of the film = mean of the C64 pixels in it
    for cy in 0..HT * SC / 2 {
        let (y0, y1) = (cy * 2 / SC, (cy * 2 + 1) / SC);
        let o = VW * VH + (Y0 / 2 + cy) * VW + X0;
        for cx in 0..W * SC / 2 {
            let (x0, x1) = (cx * 2 / SC, (cx * 2 + 1) / SC);
            let (a, b, c, d) = (t[at(x0, y0)], t[at(x1, y0)], t[at(x0, y1)], t[at(x1, y1)]);
            for k in 0..2 {
                out[o + cx * 2 + k] = ((a[k + 1] + b[k + 1] + c[k + 1] + d[k + 1]) / 4.0).round() as u8;
            }
        }
    }
}
fn parts(s: &str) -> Vec<usize> {
    s.split(',').flat_map(|p| { let v: Vec<usize> = p.split(':').map(|x| x.parse().expect("from:count")).collect(); v[0]..v[0] + v[1] }).collect()
}
struct Pics { f: std::fs::File, first: usize, pal: Vec<u8> }
impl Pics {
    fn open(n: &str, first: &str) -> Pics {
        Pics { f: std::fs::File::open(n).expect("pictures"), first: first.parse().unwrap(), pal: { let mut p = std::fs::read(format!("{}.pal", n)).expect("palette"); p.resize(48, 0); p } }
    }
    fn get(&mut self, n: usize) -> Vec<u8> {
        let mut b = vec![0; W * HT / 2];
        self.f.seek(SeekFrom::Start(((n - self.first) * b.len()) as u64)).unwrap();
        self.f.read_exact(&mut b).expect("picture missing");
        b
    }
}
fn wav(n: &str) -> (f64, Vec<f32>) {
    let d = std::fs::read(n).expect("recording");
    let r = u32::from_le_bytes(d[24..28].try_into().unwrap()) as f64;
    let c = u16::from_le_bytes(d[22..24].try_into().unwrap()) as usize;
    (r, d[44..].chunks_exact(2 * c).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).collect())
}

// moves the index (moov) in front of the pictures: a film can start, and be processed, before all of it is loaded
fn front(n: &str) -> std::io::Result<()> {
    let bad = |s: &str| std::io::Error::new(std::io::ErrorKind::Other, s);
    let mut f = std::fs::File::open(n)?;
    let size = f.metadata()?.len();
    let mut boxes = vec![]; // name, start, length
    let mut p = 0;
    while p < size {
        let mut h = [0u8; 16];
        f.seek(SeekFrom::Start(p))?;
        f.read_exact(&mut h[..8])?;
        let mut l = u32::from_be_bytes(h[..4].try_into().unwrap()) as u64;
        if l == 1 {
            f.read_exact(&mut h[8..])?;
            l = u64::from_be_bytes(h[8..].try_into().unwrap());
        }
        if l < 8 || p + l > size {
            return Err(bad("unexpected file structure"));
        }
        boxes.push((h[4..8].to_vec(), p, l));
        p += l;
    }
    let find = |t: &[u8]| boxes.iter().filter(|b| b.0 == t).map(|b| (b.1, b.2)).collect::<Vec<_>>();
    let (mo, md) = (find(b"moov"), find(b"mdat"));
    if mo.len() != 1 || md.len() != 1 || mo[0].0 + mo[0].1 != size {
        return Err(bad("unexpected file structure"));
    }
    let mut m = vec![0; mo[0].1 as usize];
    f.seek(SeekFrom::Start(mo[0].0))?;
    f.read_exact(&mut m)?;
    // everything from mdat on moves up by the length of moov: correct the tables with the places of the data
    fn walk(m: &mut [u8], add: u64) -> Option<()> {
        let mut p = 0;
        while p + 8 <= m.len() {
            let l = u32::from_be_bytes(m[p..p + 4].try_into().unwrap()) as usize;
            if l < 8 || p + l > m.len() {
                return None;
            }
            let w = match &m[p + 4..p + 8] { b"stco" => 4, b"co64" => 8, _ => 0 };
            match &m[p + 4..p + 8] {
                b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" => walk(&mut m[p + 8..p + l], add)?,
                _ if w > 0 => for e in m[p + 16..p + l].chunks_exact_mut(w) {
                    let v = e.iter().fold(0, |a, b| a << 8 | *b as u64) + add;
                    if w == 4 && v > u32::MAX as u64 {
                        return None;
                    }
                    e.copy_from_slice(&v.to_be_bytes()[8 - w..]);
                },
                _ => (),
            }
            p += l;
        }
        Some(())
    }
    walk(&mut m, mo[0].1).ok_or_else(|| bad("the index cannot be changed"))?;
    let tmp = format!("{}.tmp", n);
    let mut o = std::fs::File::create(&tmp)?;
    f.seek(SeekFrom::Start(0))?;
    std::io::copy(&mut (&f).take(md[0].0), &mut o)?;
    o.write_all(&m)?;
    std::io::copy(&mut (&f).take(mo[0].0 - md[0].0), &mut o)?;
    drop((o, f));
    std::fs::rename(&tmp, n)
}

unsafe fn make(a: &[String]) {
    let (out, mut pics) = (&a[0], Pics::open(&a[1], &a[2]));
    let (wr, snd) = wav(&a[3]);
    let (sync, list, mfrom): (f64, Vec<usize>, f64) = (a[4].parse().unwrap(), parts(&a[5]), a[6].parse().unwrap());
    let fade: usize = a.get(7).map_or(0, |v| v.parse().unwrap());
    let mbit: f64 = a.get(8).map_or(30.0, |v| v.parse().unwrap());
    let have = std::fs::metadata(&a[1]).map_or(0, |m| m.len() as usize / (W * HT / 2));
    if let Some(f) = list.iter().find(|f| **f < pics.first || **f >= pics.first + have) {
        eprintln!("error: picture {} is not in {} ({}..{})", f, a[1], pics.first, pics.first + have - 1);
        std::process::exit(1);
    }
    let n = list.len();
    let need = sync + (mfrom + n as f64) / C64;
    if snd.len() as f64 / wr < need {
        eprintln!("error: the recording is too short: {:.1} s, needed {:.1} s", snd.len() as f64 / wr, need);
        std::process::exit(1);
    }
    let mut at: P = std::ptr::null_mut();
    ok(MFCreateAttributes(&mut at, 4), "attributes");
    u32s(at, "a634a91c-822b-41b9-a494-4de4643612b0", std::env::var("MP4_SOFTWARE").is_err() as u32); // encoder of the graphics card
    let mut w: P = std::ptr::null_mut();
    ok(MFCreateSinkWriterFromURL(wide(out).as_ptr(), std::ptr::null_mut(), at, &mut w), "cannot create the file");
    let vo = video_type("34363248-0000-0010-8000-00aa00389b71");
    u32s(vo, "20332624-fb0d-4d9e-bd0d-cbf6786c102e", (mbit * 1e6) as u32);
    u32s(vo, "ad76a80b-2d5c-4e0b-b375-64e520137036", 100); // high profile
    let ao = audio_type("00001610-0000-0010-8000-00aa00389b71", 24000); // AAC, 192 kbit/s
    let (mut sv, mut sa) = (0u32, 0u32);
    ok(com!(w, 3, (P, *mut u32), vo, &mut sv), "video stream");
    ok(com!(w, 3, (P, *mut u32), ao, &mut sa), "sound stream");
    let mut ep: P = std::ptr::null_mut();
    ok(MFCreateAttributes(&mut ep, 4), "attributes");
    u32s(ep, "1c0608e9-370c-4710-8a58-cb6181c42423", 2); // variable bit rate
    u32s(ep, "f7222374-2144-4815-b550-a37f8e12ee52", (mbit * 1e6) as u32);
    u32s(ep, "95f31b26-95a4-41aa-9303-246a7fc6eef1", 50); // a key picture every second
    u32s(ep, "8d390aac-dc5c-4200-b57f-814d04babab2", 0); // no pictures that need later ones: they would shift the start
    ok(com!(w, 4, (u32, P, P), sv, video_type(NV12), ep), "video format");
    ok(com!(w, 4, (u32, P, P), sa, audio_type(PCM, RATE as u32 * 4), std::ptr::null_mut()), "sound format");
    ok(com!(w, 5, ()), "begin");
    let light = |i: usize| if fade == 0 { 1.0 } else { ((n - i) as f64 / fade as f64).min(1.0) };
    let per = RATE / FPS as usize;
    let t = |k: usize| (k as f64 * 1e7 / FPS).round() as i64;
    // sound of picture i, resampled with a windowed sinc
    let sound = |i: usize| {
        let mut s = Vec::with_capacity(per * 4);
        for k in 0..per {
            let pos = (sync + (mfrom + i as f64 + k as f64 / per as f64) / C64) * wr;
            let c = pos.floor() as i64;
            let mut v = 0.0;
            for j in c - 15..=c + 16 {
                if j >= 0 && (j as usize) < snd.len() {
                    let x = pos - j as f64;
                    let y = std::f64::consts::PI * x;
                    v += snd[j as usize] as f64 * if x.abs() < 1e-9 { 1.0 } else { y.sin() / y * (0.5 + 0.5 * (y / 16.0).cos()) };
                }
            }
            let l0 = light(i) - if light(i) < 1.0 { k as f64 / per as f64 / fade as f64 } else { 0.0 };
            let up = ((i * per + k) as f64 / (RATE as f64 * 0.05)).min(1.0); // never starts with a click
            let q = ((v * l0.max(0.0) * up * 32767.0).round() as i16).to_le_bytes();
            s.extend_from_slice(&[q[0], q[1], q[0], q[1]]);
        }
        s
    };
    for c in (0..n).collect::<Vec<_>>().chunks(32) {
        let px: Vec<Vec<u8>> = c.iter().map(|&i| pics.get(list[i])).collect();
        let (px, pal, sound, light) = (&px, &pics.pal, &sound, &light);
        let r: Vec<Vec<(Vec<u8>, Vec<u8>)>> = std::thread::scope(|s| {
            let h: Vec<_> = (0..c.len()).step_by(4).map(|a| s.spawn(move || (a..(a + 4).min(c.len())).map(|k| {
                let mut buf = vec![];
                picture(&px[k], pal, light(c[k]), &mut buf);
                (buf, sound(c[k]))
            }).collect())).collect();
            h.into_iter().map(|h| h.join().unwrap()).collect()
        });
        for (k, (v, s)) in r.iter().flatten().enumerate() {
            let i = c[k];
            sample(w, sv, v, t(i), t(i + 1) - t(i));
            sample(w, sa, s, t(i), t(i + 1) - t(i));
        }
    }
    ok(com!(w, 11, ()), "finish");
    release(w); // closes the file
    if let Err(e) = front(out) {
        eprintln!("the index stays at the end of the film, it plays all the same: {}", e);
    }
    println!("{}: {} pictures, {:.1} s, {:.1} MB", out, n, n as f64 / FPS, std::fs::metadata(out).unwrap().len() as f64 / 1e6);
}

unsafe fn check(a: &[String]) {
    let (mut pics, list) = (Pics::open(&a[1], &a[2]), parts(&a[3]));
    let step: usize = a.get(4).map_or(1, |v| v.parse().unwrap());
    let mut r: P = std::ptr::null_mut();
    ok(MFCreateSourceReaderFromURL(wide(&a[0]).as_ptr(), std::ptr::null_mut(), &mut r), "cannot open the film");
    ok(com!(r, 7, (u32, *mut u32, P), 0xfffffffc, std::ptr::null_mut(), video_type(NV12)), "decoder");
    let (mut n, mut worst, mut sum, mut cnt, mut gaps, mut last) = (0usize, (0.0f64, 0usize), 0.0, 0usize, 0, -1i64);
    let mut want = vec![];
    loop {
        let (mut idx, mut fl, mut ts, mut s): (u32, u32, i64, P) = (0, 0, 0, std::ptr::null_mut());
        ok(com!(r, 9, (u32, u32, *mut u32, *mut u32, *mut i64, *mut P), 0xfffffffc, 0, &mut idx, &mut fl, &mut ts, &mut s), "read");
        if !s.is_null() {
            let i = (ts as f64 * FPS / 1e7).round() as i64;
            gaps += (i != last + 1) as i32;
            last = i;
            if n % step == 0 && (i as usize) < list.len() {
                let mut b: P = std::ptr::null_mut();
                ok(com!(s, 41, (*mut P), &mut b), "buffer");
                let (mut p, mut len): (*mut u8, u32) = (std::ptr::null_mut(), 0);
                ok(com!(b, 3, (*mut *mut u8, *mut u32, *mut u32), &mut p, std::ptr::null_mut(), &mut len), "lock");
                let d = std::slice::from_raw_parts(p, len as usize);
                let hh = d.len() * 2 / 3 / VW; // the decoder may add rows
                picture(&pics.get(list[i as usize]), &pics.pal, 1.0, &mut want);
                let mut e = 0.0;
                for y in 0..HT {
                    for x in 0..W {
                        let (vx, vy) = (X0 + x * SC + 2, Y0 + y * SC + 2);
                        let dy = d[vy * VW + vx] as f64 - want[vy * VW + vx] as f64;
                        let (cw, cd) = (VW * VH + vy / 2 * VW + (vx & !1), hh * VW + vy / 2 * VW + (vx & !1));
                        let du = d[cd] as f64 - want[cw] as f64;
                        let dv = d[cd + 1] as f64 - want[cw + 1] as f64;
                        e += dy * dy + (du * du + dv * dv) / 2.0;
                    }
                }
                let rms = (e / (W * HT) as f64).sqrt();
                sum += rms;
                cnt += 1;
                if rms > worst.0 {
                    worst = (rms, list[i as usize]);
                }
                com!(b, 4, ());
                release(b);
            }
            n += 1;
            release(s);
        }
        if fl & 2 != 0 {
            break;
        }
    }
    println!("{}: {} pictures of {}, {} gaps, error against the C64 picture: mean {:.2}, worst {:.2} of 255 (frame {})", a[0], n, list.len(), gaps, sum / cnt.max(1) as f64, worst.0, worst.1);
}

// the PNG files of c64tool: 8 bit colour numbers, no filters, one fixed Huffman block
struct Bits<'a> { d: &'a [u8], p: usize, b: u32, n: u32 }
impl<'a> Bits<'a> {
    fn get(&mut self, k: u32) -> u32 {
        while self.n < k {
            self.b |= (self.d[self.p] as u32) << self.n;
            self.p += 1;
            self.n += 8;
        }
        let v = self.b & ((1 << k) - 1);
        self.b >>= k;
        self.n -= k;
        v
    }
    fn code(&mut self, k: u32, mut v: u32) -> u32 {
        for _ in 0..k {
            v = v * 2 + self.get(1);
        }
        v
    }
}
fn inflate(d: &[u8]) -> Vec<u8> {
    let mut r = Bits { d, p: 2, b: 0, n: 0 };
    let mut o: Vec<u8> = vec![];
    assert!(r.get(3) == 3, "not a picture of c64tool");
    loop {
        let c = r.code(7, 0);
        let s = if c <= 23 { c + 256 } else {
            let c = r.code(1, c);
            match c { 0x30..=0xbf => c - 0x30, 0xc0..=0xc7 => c - 0xc0 + 280, _ => r.code(1, c) - 0x190 + 144 }
        };
        if s == 256 {
            return o;
        }
        if s < 256 {
            o.push(s as u8);
            continue;
        }
        let k = s - 257; // length code, then distance code
        let l = if k < 8 { k + 3 } else if k == 28 { 258 } else { let e = k / 4 - 1; ((4 + k % 4) << e) + 3 + r.get(e) };
        let k = r.code(5, 0);
        let q = if k < 4 { k + 1 } else { let e = k / 2 - 1; ((2 + k % 2) << e) + 1 + r.get(e) } as usize;
        for _ in 0..l {
            o.push(o[o.len() - q]);
        }
    }
}
fn png(n: &str) -> (Vec<u8>, Vec<u8>) {
    let d = std::fs::read(n).unwrap_or_else(|_| panic!("{} is missing", n));
    let be = |p: usize| u32::from_be_bytes(d[p..p + 4].try_into().unwrap()) as usize;
    assert!(be(16) == W && be(20) == HT, "{}: wrong size", n);
    let (mut pal, mut z, mut p) = (vec![], vec![], 8);
    while p < d.len() {
        let l = be(p);
        match &d[p + 4..p + 8] {
            b"PLTE" => pal = d[p + 8..p + 8 + l].to_vec(),
            b"IDAT" => z.extend_from_slice(&d[p + 8..p + 8 + l]),
            _ => (),
        }
        p += l + 12;
    }
    pal.resize(48, 0);
    let o = inflate(&z);
    (pal, (0..HT).flat_map(|y| o[y * (W + 1) + 1..(y + 1) * (W + 1)].chunks(2).map(|c| c[0] | c[1] << 4).collect::<Vec<u8>>()).collect())
}
fn pack(a: &[String]) {
    let mut names = vec![];
    for p in a[1].split(',') {
        let v: Vec<&str> = p.split(':').collect();
        let n = |i: usize| v.get(i).map_or(0, |x| x.parse::<i64>().expect("dir:from:to:shift"));
        names.extend((n(1)..=n(2)).map(|f| format!("{}/a_{}.png", v[0], f - n(3))));
    }
    let pal = png(&names[0]).0;
    std::fs::write(format!("{}.pal", a[0]), &pal).unwrap();
    let mut o = std::io::BufWriter::new(std::fs::File::create(&a[0]).unwrap());
    for c in names.chunks(240) {
        let r: Vec<Vec<u8>> = std::thread::scope(|s| {
            let h: Vec<_> = c.chunks(30).map(|k| s.spawn(|| k.iter().flat_map(|n| { let (p, x) = png(n); assert!(p == pal, "{}: other colours", n); x }).collect())).collect();
            h.into_iter().map(|h| h.join().unwrap()).collect()
        });
        for x in r {
            o.write_all(&x).unwrap();
        }
    }
    println!("{}: {} pictures", a[0], names.len());
}

// the sound of a film as a WAV file, silence added when it starts late
unsafe fn sound(a: &[String]) {
    let mut r: P = std::ptr::null_mut();
    ok(MFCreateSourceReaderFromURL(wide(&a[0]).as_ptr(), std::ptr::null_mut(), &mut r), "cannot open the film");
    ok(com!(r, 7, (u32, *mut u32, P), 0xfffffffd, std::ptr::null_mut(), audio_type(PCM, RATE as u32 * 4)), "decoder");
    let mut o: Vec<u8> = vec![];
    let mut first = -1i64;
    loop {
        let (mut idx, mut fl, mut ts, mut s): (u32, u32, i64, P) = (0, 0, 0, std::ptr::null_mut());
        ok(com!(r, 9, (u32, u32, *mut u32, *mut u32, *mut i64, *mut P), 0xfffffffd, 0, &mut idx, &mut fl, &mut ts, &mut s), "read");
        if !s.is_null() {
            if first < 0 {
                first = ts;
                o.resize((ts.max(0) as usize * RATE / 10_000_000) * 4, 0);
            }
            let mut b: P = std::ptr::null_mut();
            ok(com!(s, 41, (*mut P), &mut b), "buffer");
            let (mut p, mut len): (*mut u8, u32) = (std::ptr::null_mut(), 0);
            ok(com!(b, 3, (*mut *mut u8, *mut u32, *mut u32), &mut p, std::ptr::null_mut(), &mut len), "lock");
            o.extend_from_slice(std::slice::from_raw_parts(p, len as usize));
            com!(b, 4, ());
            release(b);
            release(s);
        }
        if fl & 2 != 0 {
            break;
        }
    }
    let m: Vec<u8> = o.chunks_exact(4).flat_map(|c| [c[0], c[1]]).collect(); // both sides are equal
    let mut h = b"RIFF".to_vec();
    h.extend((36 + m.len() as u32).to_le_bytes());
    h.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    h.extend((RATE as u32).to_le_bytes());
    h.extend((RATE as u32 * 2).to_le_bytes());
    h.extend(b"\x02\0\x10\0data");
    h.extend((m.len() as u32).to_le_bytes());
    h.extend(&m);
    std::fs::write(&a[1], h).unwrap();
    println!("{}: {:.2} s of sound, first time stamp {}", a[1], m.len() as f64 / 2.0 / RATE as f64, first);
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    unsafe {
        CoInitializeEx(std::ptr::null_mut(), 0);
        ok(MFStartup(0x20070, 0), "Media Foundation");
        match a.first().map(|s| s.as_str()) {
            Some("make") if a.len() > 7 => make(&a[1..]),
            Some("sound") if a.len() > 2 => sound(&a[1..]),
            Some("pack") if a.len() > 2 => pack(&a[1..]),
            Some("check") if a.len() > 4 => check(&a[1..]),
            _ => {
                eprintln!("how to use it: see the first lines of tools/mp4.rs");
                std::process::exit(1);
            }
        }
        MFShutdown();
    }
}
