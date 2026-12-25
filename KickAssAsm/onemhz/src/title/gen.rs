// Generator for the ONE MEGAHERTZ title logo: own letter shapes -> bevelled multicolour characters.
//   title_gen            writes src/title/data/logo1.bin, logo2.bin (column-major 7-row strips) and chrome.inc
//   title_gen preview    also writes out/title_logo.png
// Bit pairs: 00 raster bars, 01 = $d022 (sky / lower bevel), 10 = $d023 (ground / upper bevel), 11 = colour RAM (outline)
use std::fs;

type P = (f64, f64);

fn poly(p: P, v: &[P]) -> bool {
    let mut c = false;
    let mut j = v.len() - 1;
    for i in 0..v.len() {
        let (a, b) = (v[i], v[j]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
        j = i;
    }
    c
}

// rectangle with cut corners: tl, tr, br, bl
fn cut(p: P, x0: f64, y0: f64, x1: f64, y1: f64, c: [f64; 4]) -> bool {
    let k = 1.0; // slope of the cut in pixels (square)
    poly(p, &[(x0 + c[0] * k, y0), (x1 - c[1] * k, y0), (x1, y0 + c[1]), (x1, y1 - c[2]), (x1 - c[2] * k, y1), (x0 + c[3] * k, y1), (x0, y1 - c[3]), (x0, y0 + c[0])])
}
fn rect(p: P, x0: f64, y0: f64, x1: f64, y1: f64) -> bool {
    p.0 >= x0 && p.0 < x1 && p.1 >= y0 && p.1 < y1
}

struct St {
    sx: f64, // stem width
    sy: f64, // bar height
    c: f64,  // outer cut
}

fn letter(ch: char, x: f64, y: f64, w: f64, h: f64, s: &St) -> bool {
    let p = (x, y);
    let (sx, sy, c) = (s.sx, s.sy, s.c);
    let ci = (c - sx.min(sy) * 0.55).max(1.5);
    let m0 = (h - sy) / 2.0; // middle bar
    let m1 = m0 + sy;
    let ring = |c: [f64; 4]| cut(p, 0.0, 0.0, w, h, c) && !cut(p, sx, sy, w - sx, h - sy, [ci; 4]);
    match ch {
        'O' => ring([c; 4]),
        'N' => {
            rect(p, 0.0, 0.0, sx, h) || rect(p, w - sx, 0.0, w, h) || poly(p, &[(0.0, 0.0), (sx * 1.15, 0.0), (w, h), (w - sx * 1.15, h)])
        }
        'E' => {
            cut(p, 0.0, 0.0, w, h, [c, 0.0, 0.0, c])
                && !cut(p, sx, sy, w + 9.0, m0, [ci, 0.0, 0.0, 1.5])
                && !cut(p, sx, m1, w + 9.0, h - sy, [1.5, 0.0, 0.0, ci])
                && !rect(p, w - sx * 0.45, sy, w + 9.0, h - sy)
        }
        'M' => {
            let v = h * 0.62;
            rect(p, 0.0, 0.0, sx, h)
                || rect(p, w - sx, 0.0, w, h)
                || poly(p, &[(0.0, 0.0), (sx * 1.1, 0.0), (w / 2.0, v - sy * 1.45), (w - sx * 1.1, 0.0), (w, 0.0), (w, sy * 0.6), (w / 2.0, v + sy * 0.5), (0.0, sy * 0.6)])
        }
        'G' => (ring([c; 4]) && !rect(p, w * 0.5, sy + 0.01, w + 9.0, m0 + 1.0)) || (ring([c; 4]) && rect(p, w * 0.5, 0.0, w, sy * 1.35)) || rect(p, w * 0.48, m0 + 1.0, w, m1),
        'A' => {
            let k = c * 1.9;
            (cut(p, 0.0, 0.0, w, h, [k, k, 0.0, 0.0]) && !cut(p, sx, sy, w - sx, h + 9.0, [k * 0.62, k * 0.62, 0.0, 0.0])) || rect(p, sx * 0.5, h * 0.60, w - sx * 0.5, h * 0.60 + sy)
        }
        'H' => rect(p, 0.0, 0.0, sx, h) || rect(p, w - sx, 0.0, w, h) || rect(p, 0.0, m0, w, m1),
        'R' => {
            let b = h * 0.60;
            rect(p, 0.0, 0.0, sx, h)
                || (cut(p, 0.0, 0.0, w, b, [0.0, c, c, 0.0]) && !cut(p, sx, sy, w - sx, b - sy, [1.0, ci, ci, 1.0]))
                || poly(p, &[(w * 0.36, b - 1.0), (w * 0.36 + sx * 1.15, b - 1.0), (w, h), (w - sx * 1.2, h)])
        }
        'T' => rect(p, 0.0, 0.0, w, sy) || rect(p, (w - sx) / 2.0, 0.0, (w + sx) / 2.0, h),
        'Z' => rect(p, 0.0, 0.0, w, sy) || rect(p, 0.0, h - sy, w, h) || poly(p, &[(w - sx * 1.35, sy * 0.9), (w, sy * 0.9), (w, sy * 1.2), (sx * 1.35, h - sy * 0.9), (0.0, h - sy * 0.9), (0.0, h - sy * 1.2)]),
        _ => false,
    }
}

const OS: usize = 4; // oversampling per hires pixel

// shapes(x,y) in hires pixels -> 140 x 56 bit pairs
fn render(f: &dyn Fn(f64, f64) -> bool, bev: f64, hor: &dyn Fn(f64) -> f64) -> Vec<Vec<u8>> {
    let (w, h) = (280usize, 56usize);
    let pad = 8usize;
    let (gw, gh) = ((w + 2 * pad) * OS / 2, (h + 2 * pad) * OS / 2); // half-pixel grid
    let q = OS as f64 / 2.0;
    let mut g = vec![false; gw * gh];
    for j in 0..gh {
        for i in 0..gw {
            g[j * gw + i] = f((i as f64 + 0.5) / q - pad as f64, (j as f64 + 0.5) / q - pad as f64);
        }
    }
    // signed distance at a point, in hires pixels, brute force in a small window
    let r = 7i32;
    let at = |i: i32, j: i32| i >= 0 && j >= 0 && (i as usize) < gw && (j as usize) < gh && g[j as usize * gw + i as usize];
    let sd = |x: f64, y: f64| -> f64 {
        let (ci, cj) = (((x + pad as f64) * q) as i32, ((y + pad as f64) * q) as i32);
        let me = at(ci, cj);
        let mut best = 99.0f64;
        for j in cj - r * 2..=cj + r * 2 {
            for i in ci - r * 2..=ci + r * 2 {
                if at(i, j) != me {
                    let d = ((((i as f64 + 0.5) / q - pad as f64) - x).powi(2) + (((j as f64 + 0.5) / q - pad as f64) - y).powi(2)).sqrt();
                    best = best.min(d);
                }
            }
        }
        if me { best } else { -best }
    };
    let mut out = vec![vec![0u8; w / 2]; h];
    for y in 0..h {
        for x in 0..w / 2 {
            let (cx, cy) = (x as f64 * 2.0 + 1.0, y as f64 + 0.5);
            // coverage
            let mut n = 0;
            for a in 0..4 {
                for b in 0..4 {
                    n += f(x as f64 * 2.0 + 0.25 + 0.5 * a as f64, y as f64 + 0.125 + 0.25 * b as f64) as i32;
                }
            }
            let d = sd(cx, cy);
            let lower = cy > hor(cx);
            let (face, light) = if lower { (2u8, 1u8) } else { (1u8, 2u8) };
            out[y][x] = if n >= 8 {
                let e = 1.0;
                let (gx, gy) = (sd(cx + e, cy) - sd(cx - e, cy), sd(cx, cy + e) - sd(cx, cy - e));
                let l = (gx * gx + gy * gy).sqrt().max(1e-6);
                let v = (gx * 0.62 + gy * 0.78) / l; // >0: edge facing the light (top left)
                if d < bev {
                    if v > 0.30 {
                        light
                    } else if v < -0.30 {
                        if d < bev * 0.75 { 3 } else { face }
                    } else {
                        face
                    }
                } else {
                    face
                }
            } else {
                // outline, thicker towards the lower right (hard shadow)
                let ds = sd(cx - 2.0, cy - 2.0).max(sd(cx - 1.0, cy - 1.0));
                if d > -2.1 || ds > -0.4 { 3 } else { 0 }
            };
        }
    }
    out
}

// columns 1-32: four per page (28 characters), columns 33, 34, 0: in the 4 characters left over in every page
fn chars(b: &[Vec<u8>]) -> Vec<u8> {
    let mut o = vec![0; 252 * 8];
    for c in 0..35 {
        for y in 0..56 {
            let r = &b[y][c * 4..c * 4 + 4];
            let n = (c + 2) % 35 * 7 + y / 8; // 33, 34, 0: 0-20
            let ch = if (1..33).contains(&c) { (c - 1) / 4 * 32 + (c - 1) % 4 * 7 + y / 8 } else { n / 4 * 32 + 28 + n % 4 };
            o[ch * 8 + y % 8] = r[0] << 6 | r[1] << 4 | r[2] << 2 | r[3];
        }
    }
    o
}

fn hx(s: &str) -> Vec<u8> {
    s.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_digit(16).unwrap() as u8).collect()
}

fn main() {
    let preview = std::env::args().nth(1).is_some();
    // ---- word 1: wings + ONE
    let big = St { sx: 17.0, sy: 13.0, c: 11.0 };
    let one = |x: f64, y: f64| -> bool {
        let (lw, gap) = (57.0, 6.0);
        let x0 = (280.0 - 3.0 * lw - 2.0 * gap) / 2.0;
        let h = 52.0;
        let y = y - 2.0;
        for (i, ch) in ['O', 'N', 'E'].iter().enumerate() {
            let xx = x - x0 - i as f64 * (lw + gap);
            if xx > -1.0 && xx < lw + 1.0 && letter(*ch, xx, y, lw, h, &big) {
                return true;
            }
        }
        // speed wings: five blades, each one shorter
        let xm = if x < 140.0 { x } else { 280.0 - x };
        for k in 0..5 {
            let (ya, yb) = (k as f64 * 11.0, k as f64 * 11.0 + 8.0);
            if y >= ya && y < yb {
                let l = 3.0 + k as f64 * 6.5 + (y - ya) * 0.8;
                if xm >= l && xm < x0 - 7.0 {
                    return true;
                }
            }
        }
        false
    };
    let hor1 = |x: f64| 30.0 + 2.6 * (x * 0.075).sin();
    let a = render(&one, 4.2, &hor1);
    // ---- word 2: MEGAHERTZ
    let sm = St { sx: 8.0, sy: 9.0, c: 6.0 };
    let word: Vec<char> = "MEGAHERTZ".chars().collect();
    let ws = [36.0, 25.0, 27.0, 28.0, 26.0, 25.0, 27.0, 26.0, 26.0];
    let gap = (272.0 - ws.iter().sum::<f64>()) / 8.0;
    let meg = |x: f64, y: f64| -> bool {
        let mut x0 = 3.0;
        for (i, ch) in word.iter().enumerate() {
            let xx = x - x0;
            if xx > -1.0 && xx < ws[i] + 1.0 && letter(*ch, xx, y - 2.0, ws[i], 51.0, &sm) {
                return true;
            }
            x0 += ws[i] + gap;
        }
        false
    };
    let hor2 = |x: f64| 29.0 + 2.2 * (x * 0.09 + 1.0).sin();
    let b = render(&meg, 2.3, &hor2);
    fs::create_dir_all("src/title/data").unwrap();
    fs::write("src/title/data/logo1.bin", chars(&a)).unwrap();
    fs::write("src/title/data/logo2.bin", chars(&b)).unwrap();

    // ---- chrome: one colour per raster line, 56 lines per word
    //          0123456789012345678901234567890123456789012345678901234 5
    let sky1 = "66666e6e6eeee3e3e3333f3f3f31313111 11111111111111111111 ff".to_string();
    let gnd1 = "11111111111111111111111133 00606066464646444e4e4eeefefefff1f".to_string();
    let s = |t: &str| {
        let mut v = hx(t);
        let l = v[55];
        v.resize(64, l);
        v
    };
    let (d22, d23) = (s(&sky1), s(&gnd1));
    let sky2 = "8888888a8a8aa7a7a77777777171717111 11111111111111111111 ff".to_string();
    let gnd2 = "11111111111111111111111177 00909099292928282888a8a8aaa7a7a717".to_string();
    let (e22, e23) = (s(&sky2), s(&gnd2));
    let mut t = String::from("; generated by gen.rs\n");
    for (n, v) in [("chrome22", &d22), ("chrome23", &d23), ("chrome2", &e22), ("chrome2b", &e23)] {
        t += &format!("{}: .byte {}\n", n, v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","));
    }
    fs::write("src/title/data/chrome.inc", t).unwrap();

    // ---- raster tubes: 8 depths x 32 lines, brightness 0-15 (palettes are applied on the C64)
    let mut sh = vec![];
    for d in 0..8usize {
        let h = 14.0 + d as f64 * 2.4;
        let b = 0.40 + 0.60 * d as f64 / 7.0;
        for j in 0..32 {
            let u = (j as f64 + 0.5 - (32.0 - h) / 2.0) / h;
            let v = if !(0.0..1.0).contains(&u) {
                0.0
            } else {
                let a = (u - 0.5) * std::f64::consts::PI;
                let df = (a + 0.55).cos().max(0.0);
                let rim = (a - 1.15).cos().max(0.0).powi(8);
                let i = 0.10 + 0.62 * df + 0.42 * df.powi(14) + 0.16 * rim;
                (i * b * 14.6 + if j & 1 == 0 { 0.45 } else { -0.1 }).max(2.0) // (2: no black gaps in the dark side)
            };
            sh.push(v.min(15.0) as u8);
        }
    }
    fs::write("src/title/data/shade.bin", &sh).unwrap();

    if preview {
        const PAL: [[u8; 3]; 16] = [[0, 0, 0], [255, 255, 255], [175, 60, 88], [126, 243, 214], [170, 64, 245], [98, 213, 50], [44, 61, 236], [255, 255, 70], [183, 99, 30], [119, 83, 0], [238, 123, 149], [98, 98, 98], [148, 148, 148], [183, 255, 134], [115, 133, 255], [205, 205, 205]];
        let sc = 3usize;
        let (w, h) = (384usize, 160usize);
        let bars = hx("00000006066e6ee3e31311313e3ee6e660600000000000000000000000400404a4aafaf1f1f1afa4a4040000");
        let mut px = vec![0u8; w * h * 3];
        for y in 0..h {
            let bg = bars[y % bars.len()];
            for x in 0..w {
                let mut c = bg;
                for (oy, m) in [(16usize, &a), (88usize, &b)] {
                    if y >= oy && y < oy + 56 && x >= 48 && x < 48 + 280 {
                        let l = y - oy;
                        c = match m[l][(x - 48) / 2] {
                            0 => bg,
                            1 => d22[l],
                            2 => d23[l],
                            _ => 0,
                        };
                    }
                }
                px[(y * w + x) * 3..][..3].copy_from_slice(&PAL[c as usize]);
            }
        }
        let mut big = vec![];
        for y in 0..h * sc {
            big.push(0);
            for x in 0..w * sc {
                let o = (y / sc * w + x / sc) * 3;
                big.extend(&px[o..o + 3]);
            }
        }
        png("out/title_logo.png", w * sc, h * sc, &big);
    }
}

fn png(path: &str, w: usize, h: usize, raw: &[u8]) {
    fn crc(d: &[u8]) -> u32 {
        let mut c = !0u32;
        for b in d {
            c ^= *b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb88320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    let mut z = vec![0x78, 1];
    let n = (raw.len() + 65534) / 65535;
    for (i, c) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == n) as u8);
        z.extend((c.len() as u16).to_le_bytes());
        z.extend((!(c.len() as u16)).to_le_bytes());
        z.extend(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for x in raw {
        a = (a + *x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend((b << 16 | a).to_be_bytes());
    let mut o = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = vec![];
    ihdr.extend((w as u32).to_be_bytes());
    ihdr.extend((h as u32).to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    for (k, d) in [(b"IHDR", &ihdr), (b"IDAT", &z), (b"IEND", &vec![])] {
        o.extend((d.len() as u32).to_be_bytes());
        let mut t = k.to_vec();
        t.extend(d.iter());
        o.extend(&t);
        o.extend(crc(&t).to_be_bytes());
    }
    fs::write(path, o).unwrap();
}
