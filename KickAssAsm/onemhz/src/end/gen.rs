// Data generator for the finale ("end").
//   rustc -O --edition 2021 src/end/gen.rs -o out/end_gen.exe ; run from the project directory
// Writes src/end/data/: speed.asm (tokens of the cycle exact raster program, 63 cycles per line, all borders open; mkspeed in init.asm expands them),
// art.bin (all sprites, column by column), tab.asm (sprite pointers of the letters and the sun), const.asm, ramp.asm, sky.bin (colours),
// font.bin/fontw.bin (scroller font), text.bin (scroll text as glyph numbers), and out/speed_chk.asm (the same program in plain assembler, for comparing).
use std::fmt::Write as _;

// ---------------------------------------------------------------- geometry (raster lines)
const T0: i32 = 21; // three rows of sky sprites
const S0: i32 = 84; // four rows: sun and palms
const F0: i32 = 168; // four rows: floor
const SC: i32 = 257; // scroller row
const SUNY: f64 = 158.0; // centre of the sun, picture x 192
const SUNR: f64 = 72.0;

// ---------------------------------------------------------------- memory shared with main.asm
const BANK: i32 = 0x4000;
const B_SCROLL: i32 = 0xf0; // 8 blocks
const B_FLOOR: usize = 64; // 4 rows of 8, 16 apart; the 7 blocks behind each of the first three rows hold stars
const ROWTXT: i32 = 2; // first sprite row of the text
const ROWS: i32 = 16;

// ---------------------------------------------------------------- the raster program
// It is not stored: mkspeed (init.asm) writes it from one token per instruction.
//   $00-$2f        sta $d0xx
//   $30 + n        an instruction with a running operand, n = one of the constants below (END: the program is complete)
//   anything else  opcode; two byte instructions are followed by their operand (minus the number of the sprite row, see rc)
//                  absolute instructions mean $d016
const TXT: u8 = 0; // asl/rol of the next byte of the scroller, right to left
const SCRN: u8 = 1; // lda #screen of the next sprite row
const TCA: u8 = 2; // lda tcol+1, +2 ... for sprites 0-3
const TCB: u8 = 3; // the same for sprites 4-6
const NEXTY: u8 = 4; // lda #y position of the next sprite row
const SKY: u8 = 5; // lda sky+1,x +2 ...
const FLT: u8 = 6; // lda flt+32,x +64 ...
const SCC: u8 = 7; // lda sccol-1 (0), sccol, +1 ...
const SUN: u8 = 8; // lda sunt,y line 2 ...
const END: u8 = 9;

struct Gen {
    out: String, // tokens
    chk: String, // the same program in plain assembler, for the comparison in the test
    rol: Vec<String>,
    ri: usize,
    limit: usize,
    ops: Vec<(String, i32, String)>,
    rc: i32, // sprite row the interpreter is in: counts the SCRN tokens
    n: [i32; 10],
    len: usize, // of the program in bytes
}
impl Gen {
    fn op(&mut self, s: &str, c: i32, tok: String) {
        self.ops.push((s.to_string(), c, tok));
    }
    fn st(&mut self, r: &str) {
        self.op(&format!("sta {}", r), 4, format!("${}", &r[3..]));
    }
    // absolute instruction on $d016
    fn cr2(&mut self, m: &str) {
        let (t, c) = match m {
            "sty" => ("$8c", 4),
            "dec" => ("$ce", 6),
            "lsr" => ("$4e", 6),
            _ => ("$ad", 4),
        };
        self.op(&format!("{} $d016", m), c, t.to_string());
    }
    fn imm(&mut self, m: &str, v: i32) {
        let t = match m {
            "lda" => "$a9",
            "ldx" => "$a2",
            _ => "$a0",
        };
        self.op(&format!("{} #{}", m, v & 255), 2, format!("{},{}", t, (v - self.rc) & 255));
    }
    fn zp(&mut self, m: &str, a: &str) {
        let t = match m {
            "lda" => "$a5",
            "ldx" => "$a6",
            _ => "$a4",
        };
        self.op(&format!("{}.b {}", m, a), 3, format!("{},{}-{}", t, a, self.rc));
    }
    fn kind(&mut self, k: u8) {
        let i = self.n[k as usize];
        self.n[k as usize] += 1;
        let (s, c) = match k {
            SCRN => (format!("lda #${:02x}", (SCR0 + 1 + i) << 4), 2),
            TCA | TCB => (format!("lda.b tcol+{}", i + 1), 3),
            NEXTY => (format!("lda #{}", row_y(T0 + 21 * (self.rc + 1))), 2),
            SKY => (format!("lda sky+{},x", i + 1), 4),
            FLT => (format!("lda flt+{},x", 32 * (i + 1)), 4),
            SCC => (format!("lda.w sccol+{}", i - 1), 4),
            SUN => (format!("lda sunt+{},y", (i + 2) / 4 * 256 + (i + 2) % 4 * 8), 4),
            _ => unreachable!(),
        };
        self.op(&s, c, format!("${:02x}", 0x30 + k));
        if k == SCRN {
            self.rc += 1;
        }
    }
    fn sti(&mut self, v: i32, regs: &[&str]) {
        self.imm("lda", v);
        for r in regs {
            self.st(r);
        }
    }
    fn used(&self) -> i32 {
        self.ops.iter().map(|o| o.1).sum()
    }
    // A may change
    fn wait(&mut self, mut n: i32) {
        assert!(n != 1 && n >= 0, "cannot wait {}", n);
        while n >= 6 && n != 7 {
            for _ in 0..2 {
                self.op(&format!("lda.b {}", 0xa5 + self.rc), 3, "$a5,$a5".to_string()); // (never lda (zp,x): it would read I/O registers)
            }
            n -= 6;
        }
        if n == 4 || n == 7 {
            self.cr2("lda");
            n -= 4;
        }
        if n & 1 == 1 {
            self.op(&format!("lda.b {}", 0xa5 + self.rc), 3, "$a5,$a5".to_string());
            n -= 3;
        }
        if n == 2 {
            self.op(&format!("lda #{}", 0xa9 + self.rc), 2, "$a9,$a9".to_string());
        }
    }
    // fill n cycles with scroller shifts, then wait
    fn fill(&mut self, mut n: i32) {
        while n >= 6 && n != 7 && self.ri < self.limit {
            let r = self.rol[self.ri].clone();
            self.op(&r, 6, "$30".to_string());
            self.ri += 1;
            n -= 6;
        }
        self.wait(n);
    }
    fn end(&mut self, line: i32, budget: i32) {
        assert_eq!(self.used(), budget, "line {}", line);
        writeln!(self.out, "\t.byte {} ; {}", self.ops.iter().map(|o| o.2.clone()).collect::<Vec<_>>().join(","), line).unwrap();
        writeln!(self.chk, "; {}", line).unwrap();
        for (s, _, t) in &self.ops {
            writeln!(self.chk, "\t{}", s).unwrap();
            self.len += if t.contains(',') || [SCRN, TCA, TCB, NEXTY].iter().any(|k| *t == format!("${:02x}", 0x30 + k)) { 2 } else { 3 };
        }
        self.ops.clear();
    }
}

fn row_y(line: i32) -> i32 {
    (line - 1) & 255
}
const SPX: [&str; 8] = ["$d000", "$d002", "$d004", "$d006", "$d008", "$d00a", "$d00c", "$d00e"];
const SPY: [&str; 8] = ["$d001", "$d003", "$d005", "$d007", "$d009", "$d00b", "$d00d", "$d00f"];
const SPC: [&str; 8] = ["$d027", "$d028", "$d029", "$d02a", "$d02b", "$d02c", "$d02d", "$d02e"];
// the 12 sprite rows use the sprite pointers of 12 screens in a row; row S1 must be 7: $70 is also the new x position of sprite 2
const SCR0: i32 = 3;

// returns (tokens, plain assembler, length)
fn speed() -> (String, String, usize) {
    let mut rol = vec![];
    for r in 0..ROWS {
        rol.push(format!("asl.w feed+{}", r));
        for c in (0..24).rev() {
            rol.push(format!("rol ${:04x}", BANK + (B_SCROLL + c / 3) * 64 + (ROWTXT + r) * 3 + c % 3));
        }
    }
    let n = rol.len();
    let mut g = Gen { out: String::new(), chk: String::new(), rol, ri: 0, limit: n, ops: vec![], rc: 0, n: [0; 10], len: 0 };
    // ------------------------------------------------ line 20 is finished by the first instruction
    g.cr2("dec");
    g.end(20, 6);
    // T rows: 7 sprites, 48 cycles
    // colour events: from line b on the seven sprites have colour tcol[j]
    let events: Vec<i32> = vec![28, 35, 41, 45, 48, 51, 54, 57, 60, 64, 67, 70, 72, 75, 78];
    assert_eq!(events.len(), 15);
    // whole text rows only, the carry does not survive the sun rows
    let (out0, chk0) = (g.out.clone(), g.chk.clone());
    for pass in 0..2 {
        let trows = if pass == 0 { 99 } else { g.ri / 25 };
        if pass == 1 {
            g.limit = trows * 25;
            g.ri = 0;
            g.rc = 0;
            g.n = [0; 10];
        }
        g.len = 3;
        g.out = out0.clone();
        g.chk = chk0.clone();
        for l in T0..S0 {
            g.st("$d021");
            g.cr2("sty");
            let mut free = 30;
            if events.contains(&l) {
                g.kind(TCB);
                g.st("$d02b");
                g.st("$d02c");
                g.st("$d02d");
                free -= 15;
            }
            if events.contains(&(l + 1)) {
                g.fill(6);
                g.kind(TCA);
                for s in 0..4 {
                    g.st(SPC[s]);
                }
                free -= 25;
            }
            let ny = match l {
                30 => row_y(T0 + 21),
                52 => row_y(T0 + 42),
                73 => row_y(S0),
                _ => 0,
            };
            if ny != 0 {
                g.kind(NEXTY);
                for r in &SPY[0..7] {
                    g.st(r);
                }
                free -= 30;
            }
            if l == 49 {
                g.sti(0x1b, &["$d011"]);
                free -= 6;
            }
            if l == T0 + 20 || l == T0 + 41 || l == S0 - 1 {
                g.kind(SCRN);
                g.st("$d018");
                free -= 6;
            }
            if l == 82 {
                g.sti(136, &[SPX[2]]);
                g.sti(136, &[SPX[3]]);
                g.sti(184, &[SPX[4]]);
                g.sti(208, &[SPX[5]]);
                g.sti(40, &[SPX[1]]);
                free -= 30;
            }
            if l == 83 {
                g.sti(0xf0, &[SPX[0]]);
                g.sti(0x48, &[SPX[6]]);
                g.sti(0xc1, &["$d010"]);
                g.sti(0xdb, &["$d01d"]);
                free -= 24;
            }
            assert!(free >= 0, "line {} over by {}", l, -free);
            g.fill(free);
            g.kind(SKY);
            g.cr2("dec");
            g.end(l, 48);
        }
    }
    println!("text rows shifted in the sky: {}", g.ri / 25);
    g.limit = n;
    // ------------------------------------------------ S rows: sprites 2-5 sun, 0 1 6 silhouettes; 48 cycles
    enum V {
        I(i32),
        Z(String),
        K(u8),
    }
    let mut jobs: Vec<(i32, V, Vec<&str>)> = vec![]; // line, value, registers
    for r in 0..4 {
        let l0 = S0 + r * 21;
        jobs.push((l0 + 5, V::K(NEXTY), vec![SPY[0], SPY[1]]));
        jobs.push((l0 + 6, V::K(NEXTY), vec![SPY[2], SPY[3]]));
        jobs.push((l0 + 7, V::K(NEXTY), vec![SPY[4], SPY[5]]));
        jobs.push((l0 + 8, V::K(NEXTY), vec![SPY[6]]));
    }
    assert_eq!(SCR0 + 4, 7);
    jobs.push((S0 + 20, V::K(SCRN), vec!["$d018", SPX[2]])); // two registers with one value
    jobs.push((S0 + 21, V::I(232), vec![SPX[5]]));
    jobs.push((S0 + 41, V::K(SCRN), vec!["$d018"]));
    jobs.push((S0 + 62, V::K(SCRN), vec!["$d018"]));
    for l in S0..F0 - 1 {
        g.st("$d021");
        if l < S0 + 2 {
            // the sun has not started yet
            g.cr2("sty");
            if l == S0 {
                g.zp("ldy", "sunph");
                g.sti(0, &[SPC[0], SPC[1], SPC[6]]);
                g.wait(30 - 17);
            } else {
                g.wait(30);
            }
        } else {
            g.kind(SUN);
            for s in 2..6 {
                g.st(SPC[s]);
            }
            let mut free = 10;
            for (jl, v, r) in &jobs {
                if *jl == l {
                    match v {
                        V::I(v) => g.imm("lda", *v),
                        V::K(k) => g.kind(*k),
                        V::Z(a) => g.zp("lda", a),
                    }
                    for x in r {
                        g.st(x);
                    }
                    free -= 2 + 4 * r.len() as i32;
                }
            }
            assert!(free >= 0, "line {} over by {}", l, -free);
            g.wait(free);
            g.cr2("sty");
        }
        g.kind(SKY);
        g.cr2("lsr");
        g.end(l, 48);
    }
    // ------------------------------------------------ line 167: horizon, change everything over to the floor
    g.st("$d021");
    g.cr2("sty");
    g.kind(SCRN);
    g.st("$d018");
    g.sti(1, &["$d01c"]);
    g.sti(0xff, &["$d01d"]);
    g.sti(88, &[SPX[2]]);
    g.zp("ldx", "flph");
    g.zp("lda", "horiz");
    g.st("$d027");
    g.cr2("lsr");
    g.end(F0 - 1, 48);
    // ------------------------------------------------ F rows: 8 sprites, 46 cycles.
    // $d021 can only be written at cycle 14 here, the left 16 pixels are therefore covered by sprite 0,
    // whose colour ($d027) is set one line ahead: the colour change is invisible.
    let mut jobs: Vec<(i32, V, Vec<&str>)> = vec![];
    for r in 0..4 {
        let l0 = F0 + r * 21;
        let y = || if r < 3 { V::K(NEXTY) } else { V::I(row_y(SC)) };
        jobs.push((l0 + 4, y(), SPY[0..5].to_vec()));
        jobs.push((l0 + 5, y(), SPY[5..8].to_vec()));
        if r < 3 {
            jobs.push((l0 + 20, V::K(SCRN), vec!["$d018"]));
        }
        // colours: FV = vertical lines, FG = glitter in the middle, FH = beside it
        // (order and position in the line matter: no colour register is written while its sprite is on screen)
        let z = |a: &str| V::Z(format!("{}+{}", a, r));
        if r == 0 {
            jobs.push((l0, z("fv"), vec![SPC[1], SPC[6], SPC[7]]));
            jobs.push((l0 + 1, z("fg"), vec![SPC[3], SPC[4]]));
            jobs.push((l0 + 1, z("fh"), vec![SPC[2], SPC[5]]));
            jobs.push((l0 + 2, z("fv"), vec!["$d025"]));
        } else {
            jobs.push((l0 - 1, z("fv"), vec!["$d025", SPC[1]]));
            jobs.push((l0, z("fg"), vec![SPC[3], SPC[4]]));
            jobs.push((l0, z("fv"), vec![SPC[6], SPC[7]]));
            jobs.push((l0 + 1, z("fh"), vec![SPC[5], SPC[2]]));
        }
        // change the glitter colour in the middle of a row as well
        jobs.push((l0 + 10, z("fm"), vec![SPC[3], SPC[4]]));
        if r == 0 {
            jobs.push((l0 + 9, z("fv"), vec![SPC[5], SPC[2]]));
        }
    }
    jobs.push((249, V::I(3), vec!["$d011"]));
    for l in F0..F0 + 84 {
        g.st("$d021");
        let mut free = 24;
        if l == F0 {
            g.imm("ldy", 0xc8);
            free -= 2;
        }
        g.cr2("sty");
        for (jl, v, r) in &jobs {
            if *jl == l {
                if r[0] == SPC[5] {
                    g.fill(6);
                    free -= 6;
                }
                let c = match v {
                    V::I(v) => {
                        g.imm("lda", *v);
                        2
                    }
                    V::K(k) => {
                        g.kind(*k);
                        2
                    }
                    V::Z(a) => {
                        g.zp("lda", a);
                        3
                    }
                };
                for x in r {
                    g.st(x);
                }
                free -= c + 4 * r.len() as i32;
            }
        }
        assert!(free >= 0, "line {} over by {}", l, -free);
        g.fill(free);
        g.kind(if l == F0 + 83 { SCC } else { FLT });
        g.st("$d027");
        g.cr2("dec");
        g.end(l, 46);
    }
    // ------------------------------------------------ lines 252-256: no sprites, 63 cycles
    for l in 252..257 {
        let v = 0xa2 + g.rc;
        g.op(&format!("ldx #{}", v), 2, "$a2,$a2".to_string()); // (A holds the colour)
        g.st("$d021");
        g.cr2("sty");
        let mut free = 63 - 10 - 6 - 2;
        match l {
            252 => {
                g.sti(0, &["$d01c"]);
                g.kind(SCRN);
                g.st("$d018");
                g.sti(0x0b, &["$d011"]);
                free -= 18;
            }
            256 => {
                free += 2;
                free -= 20;
            }
            _ => {}
        }
        g.fill(free);
        if l == 256 {
            g.kind(SCC);
            for s in 0..4 {
                g.st(SPC[s]);
            }
        } else {
            g.imm("lda", 0);
        }
        g.cr2("dec");
        g.end(l, 63);
    }
    assert!(g.ri == n, "scroller: only {} of {} shifts fit", g.ri, n);
    // ------------------------------------------------ scroller: 8 sprites, a new colour for all of them on every line
    let col = [SPC[0], SPC[1], SPC[2], SPC[3], SPC[4], SPC[5], SPC[7], SPC[6]]; // sprite 7 sits left of sprite 6
    for i in 0..21 {
        for c in 4..8 {
            g.st(col[c]);
        }
        g.kind(SCC);
        for c in 0..4 {
            g.st(col[c]);
        }
        g.cr2("sty");
        g.cr2("dec");
        g.end(SC + i, 46);
    }
    writeln!(g.out, "\t.byte ${:02x}", 0x30 + END).unwrap();
    (g.out, g.chk, g.len)
}

// ---------------------------------------------------------------- sprites
struct Art {
    b: Vec<[u8; 64]>,
}
impl Art {
    fn set(&mut self, block: usize, x: i32, y: i32) {
        if (0..24).contains(&x) && (0..21).contains(&y) {
            self.b[block][(y * 3 + x / 8) as usize] |= 0x80 >> (x & 7);
        }
    }
}

fn sun_half(l: i32) -> f64 {
    let d = l as f64 + 0.5 - SUNY;
    let q = SUNR * SUNR - d * d;
    if q > 0.0 {
        q.sqrt()
    } else {
        0.0
    }
}

// a picture in real pixels (oversampled), read out in the 2x1 pixels of an x-expanded sprite
struct Pic {
    w: i32,
    h: i32,
    p: Vec<bool>,
}
const SS: i32 = 4;
impl Pic {
    fn new(w: i32, h: i32) -> Pic {
        Pic { w, h, p: vec![false; (w * h * SS * SS) as usize] }
    }
    fn dot(&mut self, x: f64, y: f64, r: f64) {
        let (x, y, r) = (x * SS as f64, y * SS as f64, r * SS as f64);
        for yy in (y - r).floor() as i32..=(y + r).ceil() as i32 {
            for xx in (x - r).floor() as i32..=(x + r).ceil() as i32 {
                let (dx, dy) = (xx as f64 + 0.5 - x, yy as f64 + 0.5 - y);
                if dx * dx + dy * dy <= r * r && xx >= 0 && yy >= 0 && xx < self.w * SS && yy < self.h * SS {
                    self.p[(yy * self.w * SS + xx) as usize] = true;
                }
            }
        }
    }
    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, r0: f64, r1: f64) {
        let n = (((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt() * 3.0) as i32 + 2;
        for i in 0..=n {
            let t = i as f64 / n as f64;
            self.dot(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, r0 + (r1 - r0) * t);
        }
    }
    fn below(&mut self, f: impl Fn(f64) -> f64) {
        for xx in 0..self.w * SS {
            let y = f((xx as f64 + 0.5) / SS as f64);
            for yy in ((y * SS as f64) as i32).max(0)..self.h * SS {
                self.p[(yy * self.w * SS + xx) as usize] = true;
            }
        }
    }
    fn get(&self, x: i32, y: i32, wide: i32) -> bool {
        let mut n = 0;
        for yy in 0..SS {
            for xx in 0..SS * wide {
                if self.p[((y * SS + yy) * self.w * SS + x * wide * SS + xx) as usize] {
                    n += 1;
                }
            }
        }
        n * 100 >= SS * SS * wide * 42
    }
    fn palm(&mut self, bx: f64, by: f64, cx: f64, cy: f64, size: f64, fronds: &[(f64, f64, f64)]) {
        // trunk: slightly curved, with a thicker foot
        let (mx, my) = (bx + (cx - bx) * 0.25, by + (cy - by) * 0.62);
        let n = 200;
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let x = (1.0 - t) * (1.0 - t) * bx + 2.0 * t * (1.0 - t) * mx + t * t * cx;
            let y = (1.0 - t) * (1.0 - t) * by + 2.0 * t * (1.0 - t) * my + t * t * cy;
            let rings = if (t * 26.0).fract() < 0.35 { 0.35 } else { 0.0 };
            self.dot(x, y, size * (0.056 - 0.022 * t + 0.03 * (1.0 - t).powi(8)) + rings);
        }
        self.dot(cx, cy, size * 0.065);
        for &(a, len, droop) in fronds {
            let a = a.to_radians();
            let l = len * size;
            let n = 60;
            let pt = |t: f64| (cx + l * t * a.cos(), cy - l * t * a.sin() + droop * size * t * t);
            for i in 0..n {
                let t = i as f64 / n as f64;
                let (x, y) = pt(t);
                let (x1, y1) = pt(t + 1.0 / n as f64);
                self.line(x, y, x1, y1, 0.9, 0.7);
                if i % 3 == 0 && i > 3 {
                    // leaflets hang down and outwards
                    let ll = size * 0.20 * (1.0 - (2.0 * t - 0.9).powi(2)).max(0.12);
                    let (dx, dy) = (x1 - x, y1 - y);
                    let m = (dx * dx + dy * dy).sqrt();
                    let (ux, uy) = (dx / m, dy / m);
                    self.line(x, y, x + ux * ll * 0.55, y + uy * ll * 0.55 + ll * 0.85, 0.8, 0.35);
                    self.line(x, y, x + ux * ll * 0.6, y + uy * ll * 0.6 - ll * 0.22, 0.6, 0.3);
                }
            }
        }
    }
}

// T H E N D in a box of 23 x 40 sprite pixels
fn letter(n: usize, x: i32, y: i32) -> bool {
    let (w, h, s, b) = (23, 40, 7, 9); // stem and bar thickness
    if x < 0 || x >= w || [19, 24, 29, 30, 34, 35].contains(&y) {
        return false;
    }
    let cut = |dx: i32, dy: i32, r: i32| dx * 3 + dy * 2 < r; // bevelled corner
    match n {
        0 => (y < b && !cut(x, y, 5) && !cut(w - 1 - x, y, 5)) || (x >= 8 && x < 8 + s),
        1 => x < s || x >= w - s || (y >= 15 && y < 15 + b),
        2 => x < s || y < b || y >= h - b || (y >= 15 && y < 15 + b && x < w - 4),
        3 => x < s || x >= w - s || (x * 2 - 6 > y - 6 && x * 2 - 6 < y + 10 && y >= 0),
        _ => {
            let (cx, cy) = (w - 1 - x, y.min(h - 1 - y));
            (x < s || cx < s || cy < b) && !cut(cx, cy, 17) || (cx < s + 4 && cy < b + 6 && cut(cx - s, cy - b, 9) && !cut(cx, cy, 17))
        }
    }
}

// ---------------------------------------------------------------- font: rows as "count pattern"
const FONT: &[(char, &str)] = &[
    (' ', "16 ...."),
    ('A', "1 .#####.|2 #######|4 ##...##|3 #######|6 ##...##"),
    ('B', "1 ######.|2 #######|3 ##...##|3 ######.|4 ##...##|2 #######|1 ######."),
    ('C', "1 .#####.|2 #######|2 ##...##|6 ##.....|2 ##...##|2 #######|1 .#####."),
    ('D', "1 #####..|2 ######.|1 ##..###|8 ##...##|1 ##..###|2 ######.|1 #####.."),
    ('E', "3 #######|4 ##.....|3 ######.|3 ##.....|3 #######"),
    ('F', "3 #######|4 ##.....|3 ######.|6 ##....."),
    ('G', "1 .#####.|2 #######|2 ##...##|2 ##.....|3 ##.####|3 ##...##|2 #######|1 .#####."),
    ('H', "6 ##...##|3 #######|7 ##...##"),
    ('I', "16 ##"),
    ('J', "11 ....##|2 ##..##|2 ######|1 .####."),
    ('K', "5 ##...##|1 ##..###|1 ##.###.|2 #####..|1 ##.###.|1 ##..###|5 ##...##"),
    ('L', "13 ##....|3 ######"),
    ('M', "1 ##....##|2 ###..###|3 ########|4 ##.##.##|6 ##....##"),
    ('N', "2 ##...##|2 ###..##|3 ####.##|3 ##.####|2 ##..###|4 ##...##"),
    ('O', "1 .#####.|2 #######|10 ##...##|2 #######|1 .#####."),
    ('P', "1 ######.|2 #######|5 ##...##|2 #######|1 ######.|5 ##....."),
    ('Q', "1 .#####.|2 #######|7 ##...##|2 ##.####|1 ##..###|2 #######|1 .####.#"),
    ('R', "1 ######.|2 #######|4 ##...##|2 #######|1 ######.|1 ##.###.|5 ##...##"),
    ('S', "1 .#####.|2 #######|1 ##...##|2 ##.....|1 ######.|2 .#####.|1 .######|2 .....##|1 ##...##|2 #######|1 .#####."),
    ('T', "3 ########|13 ...##..."),
    ('U', "13 ##...##|2 #######|1 .#####."),
    ('V', "9 ##...##|2 ###.###|2 .#####.|2 ..###..|1 ...#..."),
    ('W', "6 ##....##|4 ##.##.##|3 ########|2 ###..###|1 ##....##"),
    ('X', "4 ##...##|2 ###.###|1 .#####.|2 ..###..|1 .#####.|2 ###.###|4 ##...##"),
    ('Y', "4 ##....##|2 ###..###|2 .######.|1 ..####..|7 ...##..."),
    ('Z', "3 #######|2 ....###|2 ...###.|2 ..###..|2 .###...|2 ###....|3 #######"),
    ('0', "1 .#####.|2 #######|3 ##...##|4 ##.#.##|3 ##...##|2 #######|1 .#####."),
    ('1', "1 ..##|1 .###|2 ####|12 ..##"),
    ('2', "1 .#####.|2 #######|2 ##...##|2 .....##|1 ....###|1 ...###.|1 ..###..|1 .###...|2 ###....|3 #######"),
    ('3', "1 .#####.|2 #######|1 ##...##|2 .....##|3 ..#####|3 .....##|1 ##...##|2 #######|1 .#####."),
    ('4', "7 ##..##.|3 #######|6 ....##."),
    ('5', "3 #######|2 ##.....|1 ######.|2 #######|4 .....##|1 ##...##|2 #######|1 .#####."),
    ('6', "1 .#####.|2 #######|1 ##...##|2 ##.....|1 ######.|2 #######|4 ##...##|2 #######|1 .#####."),
    ('7', "3 #######|2 .....##|2 ....###|2 ...###.|7 ...##.."),
    ('8', "1 .#####.|2 #######|3 ##...##|1 #######|2 .#####.|1 #######|3 ##...##|2 #######|1 .#####."),
    ('9', "1 .#####.|2 #######|4 ##...##|2 #######|1 .######|2 .....##|1 ##...##|2 #######|1 .#####."),
    ('.', "13 ...|3 ###"),
    (',', "12 ...|2 ###|1 .##|1 ##."),
    ('!', "10 ###|3 ...|3 ###"),
    ('?', "1 .#####.|2 #######|2 ##...##|1 .....##|2 ....###|2 ...###.|1 ...##..|2 .......|3 ...##.."),
    ('\'', "3 ###|1 .##|1 ##.|11 ..."),
    ('-', "7 .....|3 #####|6 ....."),
    ('/', "3 .....##|2 ....###|2 ...###.|2 ..###..|2 .###...|2 ###....|3 ##....."),
    (':', "4 ...|3 ###|3 ...|3 ###|3 ..."),
    ('(', "1 ..##|2 .###|10 ##..|2 .###|1 ..##"),
    (')', "1 ##..|2 ###.|10 ..##|2 ###.|1 ##.."),
    ('*', "3 .......|2 ...#...|1 ..###..|2 #######|1 .#####.|1 ..###..|1 .#####.|1 ###.###|1 ##...##|3 ......."),
];

const TEXT: &str = include_str!("text.txt");

// the sprites in the order in which they lie in the video bank (block 0 is empty)
const ORDER: [&str; 16] = ["capL", "capl", "capr", "capR", "edgeL", "edgeR", "body", "palm0", "foot", "palm1", "palm2", "T", "H", "E", "N", "D"];

fn main() {
    let dir = "src/end/data/";
    std::fs::create_dir_all(dir).unwrap();
    let (tok, chk, len) = speed();
    std::fs::write(format!("{}speed.asm", dir), format!("; generated by gen.rs\n{}", tok)).unwrap();
    std::fs::write("out/speed_chk.asm", chk).unwrap();

    // ------------------------------------------------------------ sprite shapes, as groups of blocks
    let mut group: Vec<(&str, Vec<[u8; 64]>)> = vec![];
    // sun: sprites 2 (left edge), 3 4 (body), 5 (right edge)
    let c0 = 184;
    let mut a = Art { b: vec![[0; 64]; 4] };
    for y in 0..21 {
        let w = sun_half(S0 + y);
        for x in 0..24 {
            if ((136 + x - c0) as f64 + 0.5).abs() < w {
                a.set(0, x, y);
            }
            if ((208 + x - c0) as f64 + 0.5).abs() < w {
                a.set(3, x, y);
            }
            if ((136 + 2 * x - c0) as f64 + 1.0).abs() < w - 0.5 {
                a.set(1, x, y);
            }
            if ((184 + 2 * x - c0) as f64 + 1.0).abs() < w - 0.5 {
                a.set(2, x, y);
            }
        }
    }
    for (i, n) in ["capL", "capl", "capr", "capR"].iter().enumerate() {
        group.push((n, vec![a.b[i]]));
    }
    let mut a = Art { b: vec![[0; 64]; 8] };
    for r in 0..3 {
        for y in 0..21 {
            let l = S0 + 21 + r * 21 + y;
            if l >= F0 - 1 {
                continue;
            }
            let w = sun_half(l);
            for x in 0..24 {
                if ((112 + x - c0) as f64 + 0.5).abs() < w {
                    a.set(r as usize, x, y);
                }
                if ((232 + x - c0) as f64 + 0.5).abs() < w {
                    a.set(r as usize + 3, x, y);
                }
                a.set(if r == 2 { 7 } else { 6 }, x, y);
            }
        }
    }
    group.push(("edgeL", a.b[0..3].to_vec()));
    group.push(("edgeR", a.b[3..6].to_vec()));
    group.push(("body", a.b[6..8].to_vec()));
    // left silhouettes: two palms on a mound (96 x 84 pixels), right: one palm (48 x 84), in three positions of the breeze
    let fr = [(172.0, 0.66, 0.46), (146.0, 0.72, 0.42), (117.0, 0.62, 0.36), (68.0, 0.60, 0.36), (36.0, 0.72, 0.42), (8.0, 0.66, 0.46), (-38.0, 0.36, 0.26), (216.0, 0.36, 0.26)];
    let fr2 = [(170.0, 0.70, 0.44), (140.0, 0.70, 0.36), (104.0, 0.56, 0.30), (54.0, 0.64, 0.34), (20.0, 0.70, 0.42), (-16.0, 0.52, 0.34)];
    let palms = |w: f64| {
        let sway = |f: &[(f64, f64, f64)]| -> Vec<(f64, f64, f64)> { f.iter().enumerate().map(|(i, (a, l, d))| (a - w * (2.0 + 3.5 * (i as f64 * 2.1).sin().abs()), *l, d + 0.02 * w * (i as f64 * 1.3).cos())).collect() };
        let mut l = Pic::new(96, 84);
        l.below(|x| 84.0 - 8.5 * (1.0 - ((x - 18.0) / 74.0).powi(2)).max(0.0).powf(0.8) + 0.4 * (x * 0.9).sin());
        l.palm(24.0, 80.0, 42.0 + 0.9 * w, 30.0, 54.0, &sway(&fr));
        l.palm(32.0, 80.0, 73.0 + 0.7 * w, 54.0, 33.0, &sway(&fr2));
        let mut r = Pic::new(48, 84);
        r.below(|x| 84.0 - 7.0 * (1.0 - ((x - 48.0) / 46.0).powi(2)).max(0.0).powf(0.7));
        r.palm(43.0, 80.0, 27.0 + 0.8 * w, 40.0, 43.0, &sway(&fr));
        let mut v = vec![[0u8; 64]; 12];
        for row in 0..4 {
            for c in 0..3 {
                for y in 0..21 {
                    for x in 0..24 {
                        if if c < 2 { l.get(x + c * 24, y + row * 21, 2) } else { r.get(x, y + row * 21, 2) } {
                            v[(row * 3 + c) as usize][(y * 3 + x / 8) as usize] |= 0x80 >> (x & 7);
                        }
                    }
                }
            }
        }
        v
    };
    // the upper three rows of each position, sprite by sprite (the top of the right palm is empty), and the lowest row, which is always the same
    for (n, w) in [("palm0", 0.0), ("palm1", -1.0), ("palm2", 1.0)] {
        let p = palms(w);
        assert!(p[2].iter().all(|b| *b == 0));
        group.push((n, [0, 3, 6, 1, 4, 7, 5, 8].iter().map(|i| p[*i]).collect()));
        if w == 0.0 {
            group.push(("foot", p[9..12].to_vec()));
        }
    }
    // THE END: sprites of rows T1/T2
    for (n, nm) in ["T", "H", "E", "N", "D"].iter().enumerate() {
        let mut a = Art { b: vec![[0; 64]; 2] };
        for y in 0..40 {
            for x in 0..24 {
                if letter(n, x, y) {
                    a.set(y as usize / 21, x, y % 21);
                }
            }
        }
        group.push((nm, a.b));
    }
    let mut img = vec![[0u8; 64]];
    let mut at: std::collections::HashMap<&str, usize> = Default::default();
    for n in ORDER {
        at.insert(n, img.len());
        img.extend(group.iter().find(|g| g.0 == n).unwrap().1.iter().copied());
    }
    assert_eq!(img.len(), 50);
    img.resize(52, [0; 64]); // (whole pages)
    // stored column by column, right to left, each of them through all blocks
    let mut col = vec![];
    for c in (0..3).rev() {
        for b in &img {
            for y in 0..21 {
                col.push(b[y * 3 + c]);
            }
        }
    }
    std::fs::write(format!("{}art.bin", dir), &col).unwrap();
    let bytes = |v: &[u8]| v.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(",");
    let mut o = String::from("; generated by gen.rs\n");
    writeln!(o, "B_ART = {}\nB_SCROLL = {}\nB_FLOOR = {}\nROWTXT = {}\nSCR0 = {}\nSPEEDLEN = {}", img.len(), B_SCROLL, B_FLOOR, ROWTXT, SCR0, len).unwrap();
    writeln!(o, "B_PALM0 = {}\nB_PALM1 = {}\nB_PALM2 = {}\nB_FOOT = {}", at["palm0"], at["palm1"], at["palm2"], at["foot"]).unwrap();
    for (n, k) in ["TXT", "SCRN", "TCA", "TCB", "NEXTY", "SKY", "FLT", "SCC", "SUN", "END"].iter().enumerate() {
        writeln!(o, "K_{} = {}", k, n).unwrap();
    }
    std::fs::write(format!("{}const.asm", dir), o).unwrap();
    let mut o = String::from("; generated by gen.rs\n");
    // upper halves, the lower ones are the next blocks (sprite 3 is the gap)
    let lp: Vec<u8> = ["T", "H", "E", "T", "E", "N", "D"].iter().map(|n| at[n] as u8).collect();
    writeln!(o, "endptr:\t.byte {}", bytes(&lp)).unwrap();
    let mut sunptr = vec![at["capL"], at["capl"], at["capr"], at["capR"]];
    for r in 0..3 {
        let b = at["body"] + r / 2;
        sunptr.extend([at["edgeL"] + r, b, b, at["edgeR"] + r]);
    }
    writeln!(o, "sunptr:\t.byte {}", bytes(&sunptr.iter().map(|v| *v as u8).collect::<Vec<_>>())).unwrap();
    std::fs::write(format!("{}tab.asm", dir), o).unwrap();

    // ------------------------------------------------------------ colour ramps and motion tables
    // all colours are class * 16 + colour, see pal in main.asm
    // stops: (line, colour); colours in between are mixed line by line
    let ramp = |stops: &[(f64, u8)], n: usize| -> Vec<u8> {
        let thr = [0.125, 0.625, 0.375, 0.875];
        (0..n)
            .map(|i| {
                let x = i as f64;
                let mut c = stops[0].1;
                for w in stops.windows(2) {
                    if x >= w[0].0 && x < w[1].0 {
                        let f = (x - w[0].0) / (w[1].0 - w[0].0);
                        c = if f > thr[i & 3] { w[1].1 } else { w[0].1 };
                    }
                    if x >= w[1].0 {
                        c = w[1].1;
                    }
                }
                c
            })
            .collect()
    };
    // sky: 256 entries; the picture shows 147 of them (lines 21-167), starting at skyx (108 in the end)
    let xf = 108.0;
    let s = |line: f64| line - 21.0 + xf;
    let mut sky = ramp(&[(s(44.0), 0), (s(76.0), 0x16), (s(92.0), 0x16), (s(122.0), 0x24), (s(134.0), 0x24), (s(154.0), 0x3a), (s(160.0), 0x3a), (s(167.0), 0x47)], 256);
    let mut t = String::from("; generated by gen.rs\n");
    let mut put = |n: &str, v: &[u8]| {
        for (i, c) in v.chunks(32).enumerate() {
            writeln!(t, "{}\t.byte {}", if i == 0 { format!("{}:", n) } else { String::new() }, bytes(c)).unwrap();
        }
    };
    // colours of the sun
    put("suncol", &ramp(&[(2.0, 0x51), (9.0, 0x67), (26.0, 0x67), (46.0, 0x7a), (52.0, 0x7a), (68.0, 0x82), (82.0, 0x82)], 83));
    let base = ramp(&[(0.0, 0x97), (1.0, 0xaa), (3.0, 0xaa), (8.0, 0xb4), (12.0, 0xb4), (22.0, 0xc6), (28.0, 0xc6), (46.0, 0)], 84);
    put("flc0", &base);
    // glitter on the floor: half width in sprite pixels
    let gw: Vec<u8> = (0..84).map(|i| {
        let y = i as f64;
        (if y < 10.0 { 35.0 - 1.1 * y } else if y < 21.0 { 21.0 - 0.3 * (y - 10.0) } else { 18.0 - 8.0 * (y - 21.0) / 62.0 }) as u8
    }).collect();
    put("glw", &gw);
    writeln!(t, "SKYF = {}", xf as i32).unwrap();
    // the first glow of the sky appears line by line: black until then
    for c in &mut sky[131..147] {
        *c &= 0xf0;
    }
    std::fs::write(format!("{}sky.bin", dir), &sky).unwrap();
    std::fs::write(format!("{}ramp.asm", dir), t).unwrap();

    // ------------------------------------------------------------ font and text
    let mut used: Vec<char> = vec![];
    let text: String = TEXT.lines().map(|l| l.trim_end_matches('\r')).collect::<Vec<_>>().join(" ");
    for c in text.chars() {
        if !used.contains(&c) {
            used.push(c);
        }
    }
    let mut fb = vec![];
    let mut fw = vec![];
    let mut set: Vec<char> = vec![];
    for (c, d) in FONT {
        if !used.contains(c) {
            continue;
        }
        set.push(*c);
        let mut n = 0;
        let mut w = 0;
        for part in d.split('|') {
            let (k, p) = part.split_once(' ').unwrap();
            let mut v = 0u8;
            for (i, ch) in p.chars().enumerate() {
                if ch == '#' {
                    v |= 0x80 >> i;
                }
            }
            w = w.max(p.len());
            for _ in 0..k.parse::<usize>().unwrap() {
                fb.push(v);
                n += 1;
            }
        }
        assert_eq!(n, 16, "glyph {}", c);
        fw.push(w as u8 + 1);
    }
    for c in &used {
        assert!(set.contains(c), "no glyph for {:?}", c);
    }
    let mut tb: Vec<u8> = text.chars().map(|c| set.iter().position(|x| *x == c).unwrap() as u8).collect();
    tb.push(0xff);
    let px: usize = text.chars().map(|c| fw[set.iter().position(|x| *x == c).unwrap()] as usize).sum();
    println!("text {} characters, {} glyphs, {} frames = {:.0} s", text.len(), set.len(), px, px as f64 / 50.0);
    std::fs::write(format!("{}font.bin", dir), &fb).unwrap();
    std::fs::write(format!("{}fontw.bin", dir), &fw).unwrap();
    std::fs::write(format!("{}text.bin", dir), &tb).unwrap();
}
