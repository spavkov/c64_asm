// Data generator for the scene "dots": writes the orbit list, the three bodies, the moon and the light on the water.
// A body = 128 pairs of dots; the two dots of a pair sit on opposite sides of the axis. A pair = height row (8 pixels
// each), orbit class and angle (0-255). Everything else (orbits, projection, motion, reflections) is computed on the C64.
// Order in a body: 35 small pairs, 28 big pairs, 28 big pairs with reflection, 37 small pairs with reflection.
use std::f64::consts::PI;
use std::fs;

pub const NC: usize = 12;
pub const RAD: [i32; NC] = [6, 10, 14, 21, 30, 37, 43, 47, 55, 77, 94, 110];
pub const TILT: f64 = 0.25; // fixed: the C64 code divides by 4
pub const NP: usize = 128;
pub const NH: usize = NP / 2; // entries of a mirrored body
pub const RP: usize = 63; // pairs from here on have a reflection
pub const T0: usize = 35; // big pairs
pub const T1: usize = 91;
pub const RQ: f64 = 4.0;
pub const LIM: i32 = 48; // a reflected dot must never get higher than this line

#[derive(Clone, Copy, Debug)]
pub struct Dot { pub row: i32, pub c: usize, pub ph: f64, pub t: f64, pub w: f64 } // t: wish to be big, w: wish to be reflected
pub struct Rng(pub u64);
impl Rng {
    pub fn f(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 % 1000003) as f64 / 1000003.0 }
    pub fn g(&mut self) -> f64 { (self.f() + self.f() + self.f() + self.f() - 2.0) / 2.0 * 1.7 }
}
pub fn d(row: i32, c: usize, ph: f64, t: f64, w: f64) -> Dot { Dot { row, c, ph, t, w } }

/// the framework's sine table
pub fn fsin(i: i32) -> i32 { (127.5 + 127.49 * ((i & 255) as f64 * 2.0 * PI / 256.0).sin()).round() as i32 }
/// position of a dot, exactly as the C64 code computes it: x 0-255 and y relative to 8*row
pub fn orbit(c: usize, a: i32) -> (i32, i32) {
    let a = a & 255;
    let vx = |v: i32| 128 + ((v * 2 * RAD[c] + 128) >> 8); // v = 0..127
    let q = if a <= 64 { a } else if a <= 128 { 128 - a } else if a <= 192 { a - 128 } else { 256 - a };
    let xp = vx(fsin(q) - 128);
    let yp = vx(fsin(q + 64) - 128) >> 2;
    let x = if a <= 128 { xp } else { xp ^ 255 };
    let y = if a <= 64 || a > 192 { yp } else { yp ^ 63 };
    (x, y - 32)
}
pub fn top(d: &Dot) -> i32 { d.row * 8 + orbit(d.c, 128).1 }

/// sort a body into the order the C64 code expects. A mirrored body has only 64 entries; each makes two pairs: at its
/// angle and at the opposite of its angle.
pub fn arrange(name: &str, v: Vec<Dot>, mirror: bool, order: &str, shift: (i32, i32), big: usize) -> Vec<Dot> {
    let (np, g) = if mirror { (NP / 2, [18, 14, 14, 18]) } else { (NP, [T0, RP - T0, T1 - RP, NP - T1]) };
    assert!(v.len() >= np, "{} has only {} entries", name, v.len());
    let ne = g[2] + g[3];
    let (mut e, mut u): (Vec<Dot>, Vec<Dot>) = v[..np].iter().cloned().partition(|d| top(d) >= LIM);
    eprintln!("{}: {} of {} entries can have a reflection", name, e.len(), np);
    e.sort_by(|a, b| b.w.partial_cmp(&a.w).unwrap());
    if e.len() > ne { u.extend(e.split_off(ne)); }
    while e.len() < ne { u.sort_by_key(|a| top(a)); let x = u.pop().unwrap(); e.push(x); }
    let key = |d: &Dot| -> Vec<i32> { order.chars().map(|c| match c { 'r' => d.row, 'c' => d.c as i32, _ => d.ph.round() as i32 & 127 }).collect() };
    let mut r = vec![];
    for (g, n) in [(&mut u, g[1]), (&mut e, g[2])] {
        g.sort_by(|a, b| b.t.partial_cmp(&a.t).unwrap());
        let mut s = g.split_off(n); let mut t = g.clone();
        s.sort_by_key(|d| (d.row, key(d))); t.sort_by_key(key); // (what is drawn last must be low enough: the beam comes)
        if r.is_empty() { r.extend(s); r.extend(t) } else { r.extend(t); r.extend(s) }
    }
    spread(r, mirror, shift, big, name != "heart")
}
fn full(r: &[Dot], mirror: bool) -> Vec<Dot> {
    if mirror { r.iter().flat_map(|x| [*x, Dot { ph: 256.0 - x.ph, ..*x }]).collect() } else { r.to_vec() }
}
// (all angles are whole numbers in regular steps: that packs best)
pub fn galaxy() -> Vec<Dot> {
    let mut v = vec![];
    for i in 0..6 { v.push(d(10 + i % 3, 0, (i * 21) as f64, 9.0, 0.0)); }
    for i in 0..6 { v.push(d(10 + i % 3, 1, (i * 21 + 7) as f64, 9.0, 0.0)); }
    for i in 0..8 { v.push(d(11, 2, (i * 16) as f64, 9.0, 0.0)); }
    // two arms: logarithmic spirals
    for (c, n, s) in [(3, 9, 6), (4, 8, 6), (5, 8, 6), (6, 9, 5), (7, 10, 4), (8, 12, 3), (9, 15, 3), (10, 18, 2), (11, 19, 2)] { for i in 0..n {
        let a = -(RAD[c] as f64 / 16.0).ln() * 92.0;
        let (t, w) = if c == 3 && i < 5 { (9.0, 0.0) } else if c < 7 || c == 7 && i < 8 { (5.0, 9.0) } else { (0.0, if i % 2 == 0 { 5.0 } else { 1.0 }) };
        v.push(d(11, c, (a - (n - 1) as f64 * s as f64 / 2.0).round() + (i * s) as f64, t, w));
    } }
    v
}
/// mirrored: a globe with twelve meridians (the upper dots are the big ones) and two rings
pub fn saturn() -> Vec<Dot> {
    let mut v = vec![];
    for (i, c) in [2, 4, 5, 6, 7, 7, 7, 7, 7, 6, 5, 4, 2].into_iter().enumerate() { let row = 3 + i as i32;
        for a in if c == 2 { vec![32] } else { vec![11, 32, 53] } { v.push(d(row, c, a as f64, 20.0 - row as f64, 10.0 + row as f64)); } }
    for (c, n, s) in [(10, 13, 5), (11, 16, 4)] { for k in 0..n { v.push(d(9, c, (k * s + s / 2) as f64, 0.0, 40.0)); } }
    v
}
/// mirrored
pub fn heart() -> Vec<Dot> {
    // an inflated heart: the slice at depth z is the outline scaled by sqrt(1-(z/D)^2); dots where an orbit crosses it
    let (sc, dd, mid) = (3.3, 20.0, 53.0);
    let out: Vec<(f64, f64)> = (0..3600).map(|i| { let t = i as f64 * PI / 1800.0;
        (16.0 * t.sin().powi(3) * sc, (13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()) * sc) }).collect();
    let mut rho = vec![0.0f64; 720];
    for p in &out { let k = ((p.0.atan2(p.1) / PI + 1.0) * 360.0) as usize % 720; rho[k] = rho[k].max(p.0.hypot(p.1)); }
    for k in 1..720 { if rho[k] == 0.0 { rho[k] = rho[k - 1] } }
    let inside = |x: f64, h: f64, z: f64| -> bool {
        if z.abs() >= dd { return false }
        let k = ((x.atan2(h) / PI + 1.0) * 360.0) as usize % 720;
        x.hypot(h) / rho[k] < (1.0 - (z / dd).powi(2)).sqrt()
    };
    let mut v = vec![];
    for row in 0..16 { for c in 0..NC {
        let h = mid - (row as f64 * 8.0); let r = RAD[c] as f64;
        let f = |p: f64| { let a = p * PI / 128.0; inside(r * a.sin(), h, r * a.cos()) };
        for i in 0..128 { let p = i as f64 * 0.5 + 0.1;
            if f(p) != f(p + 0.5) { let q = (((p + 0.25) / RQ).floor() + 0.5) * RQ;
                v.push(d(row, c, q, c as f64, 0.0)); } }
    } }
    eprintln!("heart: {} entries", v.len());
    // too many: drop the ones with the closest neighbours
    let pos = |d: &Dot, o: f64| { let a = (d.ph + o) * PI / 128.0; let r = RAD[d.c] as f64; (r * a.sin(), (d.row * 8) as f64, r * a.cos()) };
    let near = |d: &Dot| { let m = Dot { ph: 128.0 - d.ph, ..*d }; [pos(d, 0.0), pos(d, 128.0), pos(&m, 0.0), pos(&m, 128.0)] };
    while v.len() > NH {
        let k = (0..v.len()).min_by(|a, b| { let m = |i: usize| { let p = pos(&v[i], 0.0); (0..v.len()).filter(|j| *j != i).flat_map(|j| near(&v[j])).map(|q| (p.0 - q.0).powi(2) + (p.1 - q.1).powi(2) + (p.2 - q.2).powi(2)).fold(1e9, f64::min) - v[i].t.max(35.0) * 3.0 };
            m(*a).partial_cmp(&m(*b)).unwrap() }).unwrap();
        v.remove(k);
    }
    // too few: fill the holes with dots that are at most 2 pixels off
    let mut cand = vec![];
    for row in 0..16 { for c in 0..NC { for p in (0..16).map(|k| k * 4 + 2) {
        let h = mid - (row as f64 * 8.0); let a = p as f64 * PI / 128.0; let r = RAD[c] as f64;
        let f = |r: f64| inside(r * a.sin(), h, r * a.cos());
        if f(r - 2.0) != f(r + 2.0) { cand.push(d(row, c, p as f64, 0.0, 0.0)); }
    } } }
    while v.len() < NH {
        let b = cand.iter().max_by(|a, b| { let m = |x: &Dot| { let p = pos(x, 0.0); v.iter().flat_map(|q| near(q)).map(|q| (p.0 - q.0).powi(2) + (p.1 - q.1).powi(2) + (p.2 - q.2).powi(2)).fold(1e9, f64::min) };
            m(a).partial_cmp(&m(b)).unwrap() }).unwrap();
        v.push(*b);
    }
    v
}
/// cycles for row changes in each of the 256 frames of a turn; the first "big" dots from number 70 on have a second line
fn load(b: &[Dot], tab: &[Vec<i32>], big: usize) -> Vec<i32> {
    let mut v = vec![0; 256];
    for (i, d) in b.iter().enumerate() { for h in 0..2 {
        if 2 * i + h > 254 { continue }
        let ph = d.ph.round() as i32 + 128 * h as i32;
        for a in &tab[d.c] {
            v[((a - ph) & 255) as usize] += if (2 * T0..2 * T0 + big).contains(&(2 * i + h)) { 225 } else { 130 };
            if i >= RP { v[((a - ph - 1) & 255) as usize] += 130; }
        }
    } }
    v
}
/// turn whole runs of dots (same orbit, and same row unless "shift.0" is 0) a little until the row changes are spread
/// evenly over the frames: that costs no space
fn spread(mut r: Vec<Dot>, mirror: bool, shift: (i32, i32), big: usize, fine: bool) -> Vec<Dot> {
    let tab: Vec<Vec<i32>> = (0..NC).map(|c| (0..256).filter(|a| orbit(c, *a).1 >> 3 != orbit(c, *a - 1).1 >> 3).collect()).collect();
    let key = |d: &Dot| if shift.0 == 0 { d.c as i32 } else { d.c as i32 + 16 * d.row };
    let mut keys: Vec<i32> = r.iter().map(key).collect(); keys.sort(); keys.dedup();
    let score = |r: &[Dot]| load(&full(r, mirror), &tab, big).iter().map(|x| (*x as f64 / 100.0).powi(6)).sum::<f64>();
    let mut best = score(&r);
    for _ in 0..4 { for k in &keys {
        let lo = shift.0.abs(); let mut b = (best, 0);
        for o in -lo.max(shift.1)..=shift.1 { let t: Vec<Dot> = r.iter().map(|d| if key(d) == *k { Dot { ph: d.ph + o as f64, ..*d } } else { *d }).collect();
            if t.iter().any(|d| mirror && (d.ph < 1.0 || d.ph > 127.0)) { continue }
            let s = score(&t); if s < b.0 { b = (s, o) } }
        for d in r.iter_mut() { if key(d) == *k { d.ph += b.1 as f64 } } best = b.0;
    } }
    // then single dots by one step at most
    if fine { let o = r.clone(); for _ in 0..3 { for i in 0..r.len() { let mut b = (best, r[i].ph);
        for s in [-1.0, 0.0, 1.0] { let ph = o[i].ph + s; if mirror && (ph < 1.0 || ph > 127.0) { continue }
            let k = r[i].ph; r[i].ph = ph; let q = score(&r); r[i].ph = k; if q < b.0 { b = (q, ph) } }
        best = b.0; r[i].ph = b.1; } } }
    full(&r, mirror)
}
fn report(name: &str, b: &[Dot], big: usize) {
    let tab: Vec<Vec<i32>> = (0..NC).map(|c| (0..256).filter(|a| orbit(c, *a).1 >> 3 != orbit(c, *a - 1).1 >> 3).collect()).collect();
    let l = load(b, &tab, big);
    eprintln!("{}: row changes cost avg {} max {} cycles", name, l.iter().sum::<i32>() / 256, l.iter().max().unwrap());
}
pub const MIRROR: [bool; 3] = [false, true, true];
pub fn bodies() -> Vec<(&'static str, Vec<Dot>, usize)> {
    let o: Vec<_> = [("galaxy", galaxy(), "cpr", (0, 3), 48), ("saturn", saturn(), "rcp", (1, 1), 56), ("heart", heart(), "crp", (1, 1), 112)].into_iter().zip(MIRROR)
        .map(|((name, v, order, shift, big), m)| (name, arrange(name, v, m, order, shift, big), big)).collect();
    for (name, b, big) in &o { report(name, b, *big); }
    o
}
/// 32x32 pixels, 4 rows of 4 characters
pub fn moon() -> Vec<bool> {
    let mut o = vec![];
    for y in 0..32 { for x in 0..32 {
        let (fx, fy) = ((x as f64 - 15.5) / 15.6, (y as f64 - 15.5) / 15.6);
        let r2 = fx * fx + fy * fy;
        if r2 >= 1.0 { o.push(false); continue }
        let light = fx * 0.75 - fy * 0.35 + (1.0 - r2).sqrt() * 0.55; // from the right
        let sea = [(-0.3, -0.3, 0.35), (0.15, -0.4, 0.25), (0.4, 0.05, 0.22), (-0.1, 0.45, 0.2)].iter().any(|(mx, my, mr)| (fx - *mx as f64).hypot(fy - *my as f64) < *mr);
        o.push(light > 0.15 && !sea || light > -0.1 && (x + y) & 1 == 0);
    } }
    o
}
/// 32x56 pixels, 7 rows of 4 characters: short lines that get wider towards the viewer;
/// the lower rows repeat (the lines never stand still and change their colours)
pub fn path() -> Vec<bool> {
    let mut g = Rng(0x5a19); let mut o = vec![false; 32 * 56]; let mut y = 0;
    while y < 32 {
        let w = 4.0 + y as f64 * 0.32; let a = (g.f() * w * 0.8) as i32; let b = (w * (0.5 + g.f() * 0.5)) as i32; let flip = g.f() >= 0.5;
        for x in 16 - b..17 + a { if y > 0 && x >= 0 && x < 32 { o[y * 32 + if flip { 31 - x } else { x } as usize] = true; } }
        y += 2;
    }
    for i in 32 * 32..56 * 32 { o[i] = o[i - 16 * 32]; }
    o
}
/// height of the mountains above the horizon (in front of the glow; the cells they need are never reached by a dot:
/// more than 24 pixels only at x < 48 and x > 271, more than 16 at x < 56, more than 8 at x < 80 and x > 239)
pub fn ridge(x: i32) -> i32 {
    let p = [(0, 28), (5, 31), (10, 29), (19, 40), (26, 33), (30, 35), (37, 28), (41, 30), (47, 24), (52, 18), (56, 14), (61, 10), (67, 15), (73, 9), (79, 7), (84, 5), (90, 8), (97, 3), (103, 5), (110, 1), (118, 0),
        (203, 0), (212, 3), (218, 1), (226, 6), (231, 4), (239, 8), (244, 6), (251, 13), (256, 10), (263, 16), (268, 12), (276, 21), (281, 17), (289, 24), (294, 20), (301, 27), (305, 25), (312, 37), (317, 30), (320, 32)];
    let k = p.iter().rposition(|q| q.0 <= x).unwrap(); let (a, b) = (p[k], p[k + 1]);
    a.1 + ((b.1 - a.1) as f64 * (x - a.0) as f64 / (b.0 - a.0) as f64).round() as i32
}
/// snow in the moonlight on the parts above 24 pixels: bright on the right hand sides
fn snow(x: i32, h: i32) -> bool {
    let d = ridge(x) - h; let right = ridge((x + 2).min(319)) < ridge((x - 1).max(0)); // d >= 1: below the edge
    if h < 24 || d < 1 { return false }
    let deep = if right { 7 - (x * 5 % 7) / 2 } else { 2 };
    d <= deep && (right || (x + h) & 1 == 0)
}
/// light around the moon: 1 sprite; sky glow: 3 sprites (left end, middle, right end; doubled in both directions, 21 rows) and the mountains
pub fn scenery() -> Vec<u8> {
    let bay = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let mut o = vec![];
    // light around the moon (its centre: 296,24)
    for l in 0..21 { for b in 0..3 { o.push((0..8).fold(0u8, |a, k| { let cx = b * 8 + k; let r = (cx as f64 * 2.0 + 1.0 - 24.0).hypot(l as f64 * 2.0 + 1.0 - 21.0);
        a << 1 | (r > 15.6 && 0.74 - (r - 16.0) * 0.085 > (bay[l & 3][cx & 3] as f64 + 0.5) / 16.0) as u8 })); } }
    o.push(0);
    for (n, x0) in [16, 64, 256].into_iter().enumerate() { for l in 0..21i32 { for b in 0..3 { let mut v = 0u8; for k in 0..8 {
        let cx = b * 8 + k; let x = x0 + cx * 2; let y = 86 + l * 2;
        let e = match n { 0 => (cx as f64 + 6.0) / 30.0, 1 => 1.0, _ => (30.0 - cx as f64) / 30.0 };
        let i = match l { 0..=9 => ((l + 1) as f64 / 11.0).powf(1.7) * e, 10 | 15 => 1.0, 11 | 16 => 0.0, 12..=14 => (l - 11) as f64 / 4.0, _ => (l - 16) as f64 / 5.0 };
        let hole = y < 104 && 127 - y < ridge(x + 1); // (further down the characters are in front)
        v = v << 1 | (!hole && i > (bay[l as usize & 3][cx as usize & 3] as f64 + 0.5) / 16.0) as u8;
    } o.push(v); } } o.push(0); }
    let mut cell = |c: i32, r: i32| for y in 0..8 { let h = 127 - (r * 8 + y); o.push((0..8).fold(0u8, |a, k| { let x = c * 8 + k; a << 1 | if r < 13 { snow(x, h) } else { h < ridge(x) } as u8 })) };
    for (r, c, n) in [(11, 0, 6), (12, 0, 6), (12, 34, 6), (13, 34, 6), (13, 6, 1), (14, 6, 4), (14, 30, 4), (15, 6, 9), (15, 25, 9)] { for k in 0..n { cell(c + k, r) } }
    for x in 0..320 { let h = ridge(x); assert!(h <= if x < 48 { 40 } else if x < 56 { 24 } else if x < 80 { 16 } else if x < 120 { 8 } else if x < 200 { 0 } else if x < 240 { 8 } else if x < 272 { 16 } else { 40 } && (h >= 24 || x >= 48 && x < 304) && (h >= 16 || x >= 48 && x < 272), "ridge {} {}", x, h); }
    o
}
/// row by row, 8 bytes per character
pub fn cells(b: &[bool], w: usize, h: usize) -> Vec<u8> {
    (0..w * h * 8).map(|i| { let (cx, y) = (i / 8 % w, i / (w * 8) * 8 + i % 8); (0..8).fold(0u8, |a, x| a << 1 | b[y * w * 8 + cx * 8 + x] as u8) }).collect()
}
fn main() {
    fs::create_dir_all("src/dots/data").unwrap();
    let s = format!("; generated by gen.rs: orbit radii (pixels)\nradii:  .byte {}\n", RAD.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(","));
    fs::write("src/dots/data/orbits.inc", s).unwrap();
    for ((name, b, _), mirror) in bodies().into_iter().zip(MIRROR) {
        assert_eq!(b.len(), NP, "{}", name);
        let ph: Vec<i32> = b.iter().map(|d| (d.ph.round() as i32).rem_euclid(256)).collect();
        let step = if mirror { 2 } else { 1 };
        let mut o = vec![0u8; 384 - (step - 1) * NH];
        let (mut miss, mut last) = (0, 0);
        for i in (0..NP).step_by(step) { let k = i / step;
            // class, bit 7: too high for a reflection
            o[k] = b[i].c as u8 | if i + step > RP && top(&b[i]) < LIM { miss += step; 0x80 } else { 0 };
            o[128 + k] = b[i].row as u8;
            o[256 + k] = (ph[i] - last).rem_euclid(if mirror { 256 } else { 128 }) as u8; last = ph[i];
        }
        for (i, d) in b.iter().enumerate() {
            let (y0, y1) = (top(d), d.row * 8 + orbit(d.c, 0).1);
            assert!(y0 >= 0 && y1 < 128, "{} pair {} row {} class {}: {}..{}", name, i, d.row, d.c, y0, y1);
        }
        eprintln!("{}: {} dots, {} reflections", name, 2 * NP - 1, 2 * (NP - RP) - 1 - 2 * miss);
        fs::write(format!("src/dots/data/{}.bin", name), &o).unwrap();
    }
    fs::write("src/dots/data/scenery.bin", scenery()).unwrap();
    fs::write("src/dots/data/moon.bin", cells(&moon(), 4, 4)).unwrap();
    fs::write("src/dots/data/path.bin", cells(&path(), 4, 7)).unwrap();
}
