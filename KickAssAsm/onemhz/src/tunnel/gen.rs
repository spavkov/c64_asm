// Data generator + still picture simulator for the tunnel part (same integer maps as the C64 code).
//   gen                              writes src/tunnel/data/*
//   gen out.png SHAPES TEXTURES      preview sheet: shapes as 3 digits (type, half petals, twist), one row each; textures one column each
//                                    environment: POS depth, WORLD 0 ice, 1 lagoon, 2 sunset, P2=1 darker palette
use std::f64::consts::PI;
use std::fs;


const PAL: [[u8; 3]; 16] = [
    [0, 0, 0], [255, 255, 255], [171, 60, 101], [135, 240, 203], [178, 61, 239], [94, 214, 56], [58, 49, 255], [255, 255, 59],
    [183, 100, 24], [129, 76, 0], [234, 121, 163], [98, 98, 98], [148, 148, 148], [178, 255, 141], [129, 120, 255], [205, 205, 205],
];
const PAL2: [[u8; 3]; 16] = [
    [0, 0, 0], [255, 255, 255], [0x81, 0x33, 0x38], [0x75, 0xce, 0xc8], [0x8e, 0x3c, 0x97], [0x56, 0xac, 0x4d],
    [0x2e, 0x2c, 0x9b], [0xed, 0xf1, 0x71], [0x8e, 0x50, 0x29], [0x55, 0x38, 0], [0xc4, 0x6c, 0x71], [0x4a, 0x4a, 0x4a],
    [0x7b, 0x7b, 0x7b], [0xa9, 0xff, 0x9f], [0x70, 0x6d, 0xeb], [0xb2, 0xb2, 0xb2],
];

fn png(path: &str, w: usize, h: usize, rgb: &[u8]) {
    let mut raw = Vec::new();
    for y in 0..h { raw.push(0); raw.extend_from_slice(&rgb[y * w * 3..(y + 1) * w * 3]); }
    let mut z = vec![0x78, 1];
    let n = raw.chunks(65535).count();
    for (i, c) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == n) as u8);
        z.extend_from_slice(&(c.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
        z.extend_from_slice(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw { a = (a + x as u32) % 65521; b = (b + a) % 65521; }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let mut chunk = |t: &[u8], d: &[u8]| {
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        let mut c = t.to_vec();
        c.extend_from_slice(d);
        let mut crc = !0u32;
        for &x in &c { crc ^= x as u32; for _ in 0..8 { crc = if crc & 1 != 0 { 0xedb88320 ^ (crc >> 1) } else { crc >> 1 }; } }
        out.extend_from_slice(&c);
        out.extend_from_slice(&(!crc).to_be_bytes());
    };
    let mut ih = Vec::new();
    ih.extend_from_slice(&(w as u32).to_be_bytes());
    ih.extend_from_slice(&(h as u32).to_be_bytes());
    ih.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ih); chunk(b"IDAT", &z); chunk(b"IEND", &[]);
    fs::write(path, out).unwrap();
}

const R0: f64 = 3.0;
// depth in half texels at distance r (samples): A/r as in a real tunnel, but nearer to the centre than RC it goes on in a straight
// line, so that a ring (32 half texels) never gets thinner than W samples: no aliasing, the far rings really move outwards
const A: f64 = 705.84;
fn depth(r: f64) -> f64 {
    let rc = (env("W", 4.0) * A / 32.0).sqrt();
    if r < rc { A / rc + A / rc / rc * (rc - r) } else { A / r }
}
struct Tab { logb: [i32; 40], logs: [i32; 40], atn: [i32; 256], cl: [i32; 256], v: [i32; 256] }
fn tables() -> Tab {
    let mut t = Tab { logb: [0; 40], logs: [0; 40], atn: [0; 256], cl: [0; 256], v: [0; 256] };
    for q in 0..40 {
        let r = q as f64 + 0.5;
        t.logb[q] = (64.0 * (r / R0).log2()).round().max(0.0) as i32;
        t.logs[q] = (40.0 * (2.0 * r).log2()).round() as i32;
    }
    for d in 0..256 {
        let k = 2f64.powf(-(d as f64) / 40.0);
        t.atn[d] = ((k.atan() / (2.0 * PI) * 512.0).floor() as i32).min(63);
        t.cl[d] = (64.0 * 0.5 * (1.0 + k * k).log2()).round() as i32;
        t.v[d] = depth(R0 * 2f64.powf(d as f64 / 64.0)).round() as i32;
    }
    t
}
fn env(n: &str, d: f64) -> f64 { std::env::var(n).map(|s| s.parse().unwrap()).unwrap_or(d) }
fn sinb(i: i32) -> i32 { (127.5 + 127.49 * ((i & 255) as f64 * 2.0 * PI / 256.0).sin()).round() as i32 }

// shape: type, half petals, twist shift -> per sample: t (depth index), u*16+v (texture offset), half
fn shape(t: &Tab, k: (i32, i32, i32), x: usize, y: usize) -> (usize, i32, i32) {
    // upper half only
    let left = x < 40;
    let qx = if left { 39 - x } else { x - 40 };
    let qy = 21 - y;
    let d = t.logs[qx] - t.logs[qy];
    let exact = k.0 == 2 && k.2 == 0;
    let cl = |d: i32| if exact { 0 } else { t.cl[d as usize] };
    let (l, mut a) = if d >= 0 { (t.logb[qx] + cl(d), t.atn[d as usize]) } else { (t.logb[qy] + cl(-d), t.atn[-d as usize] ^ 127) };
    if left { a ^= 255; }
    let tw = if k.2 > 0 { t.v[l as usize] / 2 >> k.2 } else { 0 };
    let a = (a + tw) & 255;
    let (g, h) = match k.0 {
        0 => (0, a >> 2),
        1 => (-((sinb(64 + k.1 * a) >> 3) + 1), a >> 2),
        _ => {
            let th = (a as f64 + 0.5) / 256.0 * PI;
            let (c, n) = (th.cos().abs(), th.sin().abs());
            let g = (64.0 * (c.max(n) * 1.12).log2()).round() as i32 - 11;
            let q = if c > n { n / c * 16.0 } else { 32.0 - c / n * 16.0 };
            (if exact { 0 } else { g.min(0) }, if a < 128 { q.floor() as i32 } else { 63 - q.floor() as i32 })
        }
    };
    let tt = (l + g).clamp(0, 255) as usize;
    (tt, (h * 16 + (t.v[tt] >> 1)) & 255, t.v[tt] & 1)
}

// ---------------------------------------------------------------- textures: hand made profiles along the depth (16 texels, first = nearest)
// inks 0-3, a = 0|1 b = 1|2 c = 2|3 d = 1|3 e = 0|3 (even|odd samples)
const NTEX: usize = 4;
struct Tex { rows: [(usize, usize); 16], p: Vec<[&'static str; 4]> }
fn tex(kind: usize) -> Tex {
    let mut rows = [(0, 0); 16];
    match kind {
        0 => { // hoops
            rows[0] = (1, 0);
            Tex { rows, p: vec![
                ["3333110000000133", "3333111000000111", "2222331100001133", "3333322211001122"],
                ["3333110000000133", "1111111000000111", "3333311100001111", "2222211111001111"]] }
        }
        1 => { // spiral
            for u in 0..16 { rows[u] = (0, u); }
            Tex { rows, p: vec![["3333110000000133", "3333111000000111", "2222331100001133", "3333322211001122"]] }
        }
        2 => { // checks
            for u in 8..16 { rows[u] = (1, 0); } // (rings in the distance)
            Tex { rows, p: vec![["3333110000000133", "1111111110000000", "2222333311111111", "3333322211111111"],
                                ["3333110000000133", "1111111110000000", "1111111122223333", "1111111133333222"]] }
        }
        _ => { // panels
            rows = [(1, 0), (2, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0), (0, 0), (3, 0)];
            Tex { rows, p: vec![
                ["3333110000000133", "3331111111110000", "2222223333311100", "3333222222221100"],
                ["3333110000000133", "0000000000000000", "0000000000000000", "0000000000000000"],
                ["3333110000000133", "3331111111110000", "2222223333311100", "3333333322221100"],
                ["3333110000000133", "0000000000000000", "3333331111111100", "2221111111111100"]] }
        }
    }
}

fn ink(c: u8) -> (u8, u8) {
    match c { b'a' => (0, 1), b'b' => (1, 2), b'c' => (2, 3), b'd' => (1, 3), b'e' => (0, 3), c => (c - 48, c - 48) }
}

struct World { bg1: usize, bg2: usize, col: [usize; 32] }
fn worlds() -> Vec<World> {
    let c = |a: [(usize, usize); 4]| { let mut o = [0; 32]; for (f, k) in a { for b in f..32 { o[b] = k; } } o };
    vec![
        World { bg1: 6, bg2: 14, col: c([(4, 6), (11, 4), (22, 3), (27, 1)]) },
        World { bg1: 6, bg2: 3, col: c([(4, 6), (12, 5), (22, 1), (22, 1)]) },
        World { bg1: 6, bg2: 10, col: c([(4, 6), (11, 4), (22, 7), (28, 1)]) },
    ]
}

fn sets(kind: usize, _w: &World) -> Vec<[(u8, u8); 256]> {
    let tx = tex(kind);
    (0..4).map(|s| {
        let mut o = [(0u8, 0u8); 256];
        for i in 0..256 {
            let (p, f) = tx.rows[i >> 4];
            o[i] = ink(tx.p[p][s].as_bytes()[(i + f) & 15]);
        }
        o
    }).collect()
}

const BS: [usize; 3] = [13, 18, 22];
fn render(t: &Tab, k: (i32, i32, i32), kind: usize, w: &World, pos: i32, roll: i32, out: &mut [u8], ow: usize, ox: usize, oy: usize, pal: &[[u8; 3]; 16]) {
    let st = sets(kind, w);
    for y in 0..22 { for x in 0..80 {
        let ci = if x < 40 { x | 1 } else { x & !1 };
        let cy = y | 1;
        let (b, _, _) = shape(t, k, ci, cy);
        let b = b / 8;
        let s = BS.iter().filter(|&&q| b >= q).count();
        let (_, off, half) = shape(t, k, x, y);
        let (px, py) = ((x & !1) as f64 + 1.0 - 40.0, (y & !1) as f64 + 1.0 - 22.0);
        let ring = ((px * px + py * py).sqrt() / 2.0) as i32;
        let yp = pos >> 1;
        let i = ((off + yp + 16 * roll + if half == 1 { pos & 1 } else { 0 }) & 255) as usize;
        let e = st[s][i];
        let ink = if ring < 3 { 0 } else if (x ^ y) & 1 == 0 { e.0 } else { e.1 } as usize;
        let c = [0, w.bg1, w.bg2, w.col[b]][ink];
        for (xx, yy) in [(x, y), (79 - x, 43 - y)] {
            for dy in 0..4 { for dx in 0..4 {
                let o = ((oy + yy * 4 + dy) * ow + ox + xx * 4 + dx) * 3;
                out[o..o + 3].copy_from_slice(&pal[c]);
            } }
        }
    } }
}

fn gen() {
    let w = |n: &str, d: &[u8]| fs::write(format!("src/tunnel/data/{n}.bin"), d).unwrap();
    let t = tables();
    // stepped tables in the order of the memory: value of the first entry, then one bit for each entry (1 = one less than the one before).
    // Every table continues where the last one ends, so some have an offset: V +48, cl +176, sqh is the complement
    let sq = |a: usize| { let th = (a as f64 + 0.5) / 256.0 * PI; let (c, n) = (th.cos().abs(), th.sin().abs()); (((64.0 * (c.max(n) * 1.12).log2()).round() - 11.0).min(0.0) as i32, (n / c * 16.0).floor() as i32) };
    let mut st: Vec<i32> = t.v.iter().map(|v| v + 48).collect(); // depth of the 256 distances in half texels
    st.extend(&t.atn);
    st.extend((0..64).map(|a| sq(a).0)); // square: depth offset and angular texel for the first eighth of the circle
    st.extend((0..64).map(|a| -33 - sq(a).1));
    st.extend(t.cl.iter().map(|c| c - 80));
    let bits: Vec<u8> = (0..st.len()).map(|i| { let s = if i > 0 { st[i - 1] - st[i] } else { 0 }; assert!(s == 0 || s == 1, "step {i}"); s as u8 }).collect();
    w("steps", &bits.chunks(8).map(|c| c.iter().fold(0, |o, b| o << 1 | b)).collect::<Vec<u8>>());
    println!("steps from {}", st[0]);
    // light pulse: bucket reached after n frames: 3 frames to the end of the far rings (faster than they move, otherwise they would
    // blink), then with constant speed in depth to the viewer in 15 frames
    let hp: Vec<i32> = (0..24).map(|f| {
        let (f, v0, v1) = (f as f64, depth(4.3), 76.0);
        let v = if f < 3.0 { v0 + (v1 - v0) * f / 3.0 } else { v1 + (14.6 - v1) * (f - 3.0) / 15.0 };
        (0..32).find(|&b| t.v[b * 8] as f64 <= v).unwrap_or(32) as i32
    }).collect();
    println!("hp {hp:?}");
    // zero page tables: logb (from 4 on, +80 because of cl), logs, hp as differences, decoded from the end with sbc
    let zp: Vec<i32> = t.logb[4..].iter().map(|v| (v + 80) & 255).chain(t.logs.iter().copied()).chain(hp).collect();
    let (mut a, mut c) = (32, 1);
    let mut z = vec![0u8; zp.len()];
    for i in (0..zp.len()).rev() {
        let d = (a - (1 - c) - zp[i]) & 255;
        c = (a - d - (1 - c) >= 0) as i32;
        a = zp[i];
        z[i] = d as u8;
    }
    w("zp", &z);
    // textures: rows (profile*16 + offset) and profiles (ink of even samples | ink of odd samples * 4 for each of the 4 depth sets)
    let (mut rows, mut pa, mut pb) = (vec![], vec![], vec![]);
    for k in 0..NTEX {
        let x = tex(k);
        let base = pa.len() / 16;
        for (p, f) in x.rows { rows.push(if k == 1 { 0 } else { ((base + p) * 16 + f) as u8 }); } // (the spiral is made by the start-up code)
        for p in x.p {
            for i in 0..16 {
                let n = |s: usize| { let (a, b) = ink(p[s].as_bytes()[i]); a | b << 2 };
                pa.push(n(0) | n(1) << 4);
                pb.push(n(2) | n(3) << 4);
            }
        }
    }
    // order and rotation of the profiles that packs best (found by trying). 6..8 have to stay, because of the page crossings: timing
    let (pos, rot) = ([3, 2, 4, 0, 1, 5, 6, 7, 8], [0, 0, 0, 0, 0, 0, 0, 2, 2]);
    let turn = |a: &[u8]| { let mut o = a.to_vec(); for i in 0..a.len() { o[pos[i / 16] * 16 + (i + rot[i / 16]) % 16] = a[i]; } o };
    for i in 0..64 { rows[i] = if i / 16 == 1 { rows[i - 1] } else { let (p, f) = (rows[i] as usize / 16, rows[i] as usize % 16); (pos[p] * 16 + (f + rot[p]) % 16) as u8 }; }
    w("texr", &rows);
    w("texp", &[turn(&pa), turn(&pb)].concat());
    println!("{} profiles", rows.iter().max().unwrap() / 16 + 1);
    // colours of the 32 depth buckets in the three worlds
    w("cols", &worlds().iter().flat_map(|w| w.col.iter().map(|&c| 8 + c as u8).collect::<Vec<u8>>()).collect::<Vec<u8>>());
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.is_empty() { return gen(); }
    let shapes: Vec<(i32, i32, i32)> = a[1].split(',').map(|s| { let b = s.as_bytes(); ((b[0] - 48) as i32, (b[1] - 48) as i32, (b[2] - 48) as i32) }).collect();
    let tx: Vec<usize> = a[2].split(',').map(|s| s.parse().unwrap()).collect();
    let ws = worlds();
    let w = &ws[env("WORLD", 0.0) as usize];
    let t = tables();
    let (cw, ch) = (328, 184);
    let (iw, ih) = (cw * tx.len(), ch * shapes.len());
    let mut img = vec![20u8; iw * ih * 3];
    let p0 = env("POS", 6.0) as i32;
    for (r, s) in shapes.iter().enumerate() { for (c, &k) in tx.iter().enumerate() {
        render(&t, *s, k, w, p0 + env("DP", 5.0) as i32 * r as i32, 3 + r as i32, &mut img, iw, c * cw + 4, r * ch + 4, if env("P2", 0.0) > 0.0 { &PAL2 } else { &PAL });
    } }
    png(&a[0], iw, ih, &img);
}
