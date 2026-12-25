// Generator for the "ray" part: traces the two fixed scenes once and writes compact tables.
// The C64 looks the moving floor texture up through these tables 50 times per second.
//   rustc -O --edition 2021 src/ray/gen.rs -o ray_gen.exe ; ray_gen a:1:40 b:3:0   (run in the project directory)
// Writes src/ray/data/* and the preview out/ray_pv.png (arguments: scene:tile:floor position).

const PAL: [[f64; 3]; 16] = [
    [0., 0., 0.], [255., 255., 255.], [175., 60., 88.], [126., 243., 214.], [170., 64., 245.], [98., 213., 50.], [44., 61., 236.], [255., 255., 70.],
    [183., 99., 30.], [119., 83., 0.], [238., 123., 149.], [98., 98., 98.], [148., 148., 148.], [183., 255., 134.], [115., 133., 255.], [205., 205., 205.],
];

#[path = "../../tools/zx0.rs"]
#[allow(dead_code)]
mod zx0;

type V = [f64; 3];
fn dot(a: V, b: V) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn add(a: V, b: V) -> V { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn mul(a: V, k: f64) -> V { [a[0] * k, a[1] * k, a[2] * k] }
fn norm(a: V) -> V { mul(a, 1.0 / dot(a, a).sqrt()) }
fn mix(a: V, b: V, t: f64) -> V { add(mul(a, 1.0 - t), mul(b, t)) }
fn lum(c: V) -> f64 { 0.3 * c[0] + 0.55 * c[1] + 0.15 * c[2] }

#[derive(Clone)]
struct Sph { c: V, r: f64, cx: f64, cy: f64, rs: f64 }
struct Scene {
    name: &'static str,
    h: f64,                 // eye height in texels
    f: f64,                 // focal length in pixels
    th: f64,                // rotation of the floor grid
    sph: Vec<Sph>,
    light: V,
    night: bool,
    split: usize,           // first pixel row of the live part
    lev: [usize; 3],        // colours of the levels 0-2 in the live part
    cram: [u8; 2],          // level 3: floor, ball
    pal: fn(usize) -> [usize; 3], // $d021-$d023 of the static rows
}
const OUT: f64 = 1.6;               // the outline of a ball ends that far outside its radius
const RIM2: f64 = 0.5;
const HOR: f64 = 80.0;
const SAME: usize = 50000;          // characters of the static part may differ that much
struct Hit { floor: bool, p: V, d: V, shadow: bool, n: usize, ball: usize, cosi: f64, cos2: f64, first: V }

impl Scene {
    fn ray(&self, x: f64, y: f64) -> V { norm([(x - 160.0) / self.f, (HOR - y) / self.f, 1.0]) }
    fn isect(&self, o: V, d: V, skip: usize) -> Option<(f64, usize)> {
        let mut best: Option<(f64, usize)> = None;
        for (i, s) in self.sph.iter().enumerate() {
            if i == skip { continue; }
            let oc = add(o, mul(s.c, -1.0));
            let b = dot(oc, d);
            let q = b * b - dot(oc, oc) + s.r * s.r;
            if q > 0.0 {
                let t = -b - q.sqrt();
                if t > 1e-6 && best.map_or(true, |x| t < x.0) { best = Some((t, i)); }
            }
        }
        best
    }
    fn trace(&self, x: f64, y: f64) -> Hit {
        let (mut o, mut d) = ([0.0, self.h, 0.0], self.ray(x, y));
        let (mut n, mut ball, mut cosi, mut cos2, mut skip, mut first) = (0, 99, 1.0, 1.0, 99, [0.0; 3]);
        while n < 5 {
            if let Some((t, i)) = self.isect(o, d, skip) {
                o = add(o, mul(d, t));
                let nn = norm(add(o, mul(self.sph[i].c, -1.0)));
                let c = dot(d, nn);
                if n == 0 { ball = i; cosi = -c; first = nn; } else if n == 1 { cos2 = -c; }
                d = add(d, mul(nn, -2.0 * c));
                skip = i;
                n += 1;
            } else { break; }
        }
        if d[1] < -1e-6 {
            let p = add(o, mul(d, o[1] / -d[1]));
            let shadow = self.isect(p, self.light, 99).is_some();
            Hit { floor: true, p, d, shadow, n, ball, cosi, cos2, first }
        } else { Hit { floor: false, p: o, d, shadow: false, n, ball, cosi, cos2, first } }
    }
    fn tex(&self, p: V) -> (f64, f64) {
        let (s, c) = self.th.sin_cos();
        (p[0] * c - p[2] * s, p[0] * s + p[2] * c)
    }
    // distant floor in the static part: only haze is left of the pattern
    fn haze(&self, k: f64, back: bool) -> V {
        let c: [V; 3] = match (self.night, back) {
            (true, false) => [[190., 255., 245.], [115., 133., 255.], [80., 95., 245.]],
            (true, true) => [[115., 133., 255.], [70., 90., 240.], [44., 61., 236.]],
            (false, false) => [[255., 250., 80.], [238., 123., 149.], [215., 100., 185.]],
            (false, true) => [[250., 150., 140.], [225., 110., 170.], [170., 64., 245.]],
        };
        let k = k.clamp(0.0, 1.0);
        if k < 0.6 { mix(c[0], c[1], k / 0.6) } else { mix(c[1], c[2], (k - 0.6) / 0.4) }
    }
    fn sky(&self, d: V) -> V {
        let back = d[2] < 0.0;
        let e = if !back { d[1].max(0.0) / (d[1] * d[1] + d[2] * d[2]).sqrt() } else { d[1].max(0.0) };
        let keys: &[(f64, V)] = match (self.night, back) {
            (true, false) => &[(0.0, [150., 255., 240.]), (0.05, [115., 190., 250.]), (0.12, [100., 120., 250.]), (0.22, [50., 70., 230.]), (0.36, [10., 14., 90.]), (0.7, [0., 0., 0.]), (1.0, [0., 0., 0.])],
            (true, true) => &[(0.0, [110., 130., 250.]), (0.10, [80., 95., 245.]), (0.25, [44., 61., 236.]), (0.60, [10., 14., 90.]), (0.95, [0., 0., 0.]), (1.0, [0., 0., 0.])],
            (false, false) => &[(0.0, [255., 250., 90.]), (0.045, [252., 200., 100.]), (0.10, [238., 123., 149.]), (0.18, [180., 70., 215.]), (0.26, [50., 60., 225.]), (0.36, [14., 20., 110.]), (0.75, [6., 8., 60.]), (0.95, [0., 0., 0.]), (1.0, [0., 0., 0.])],
            (false, true) => &[(0.0, [250., 150., 140.]), (0.10, [225., 100., 170.]), (0.22, [165., 64., 240.]), (0.40, [44., 61., 236.]), (0.70, [12., 16., 100.]), (0.95, [0., 0., 0.]), (1.0, [0., 0., 0.])],
        };
        let mut c = keys[keys.len() - 1].1;
        for w in keys.windows(2) {
            if e <= w[1].0 { c = mix(w[0].1, w[1].1, (e - w[0].0) / (w[1].0 - w[0].0)); break; }
        }
        // sun or moon
        let (s, a1, a2, rim, glow) = if self.night {
            (norm([0.57, 0.28, 1.0]), 0.084, 0.09, [160., 180., 255.], [115., 133., 255.])
        } else {
            (norm([-0.52, 0.16, 1.0]), 0.10, 0.108, [250., 190., 200.], [245., 150., 150.])
        };
        let a = dot(d, s).clamp(-1.0, 1.0).acos();
        if a < a1 { return [255., 255., 255.]; }
        if a < a2 { return rim; }
        let g = (1.0 - (a - a2) / 0.16).clamp(0.0, 1.0);
        mix(c, glow, g * 0.6)
    }
}

// ---------------------------------------------------------------- floor texture
// 256 texels on a 16x16 tile: idx = u + 16*w where w comes in 1/16 steps, so that adding any
// constant to idx moves the seamless pattern. (u - w, w) in 8.8 -> nearest texel, exactly like the C64 does it.
fn texel_index(uw: i32, w: i32) -> u8 { ((w >> 8) + (((uw >> 8) + 8) & 15) - 8) as u8 }
const CHECKS: [&str; 16] = [ // top line = far edge of the tile; . : + # = level 0-3
    "::::::::++++++++", ":......:+######+", ":......:+######+", ":......:+######+", ":......:+######+", ":......:+######+", ":......:+######+", "::::::::++++++++",
    "++++++++::::::::", "+######+:......:", "+######+:......:", "+######+:......:", "+######+:......:", "+######+:......:", "+######+:......:", "++++++++::::::::",
];
fn base_tex(kind: usize) -> [u8; 256] {
    let mut t = [0u8; 256];
    for i in 0..256usize {
        let (x, y) = ((i % 16) as f64 - 7.5, (i / 16) as f64 - 7.5);
        let r = (x * x + y * y).sqrt();
        let band = |d: f64, a: f64| if d < a { 3 } else if d < a + 1.0 { 2 } else if d < a + 2.0 { 1 } else { 0 }; // white with a soft edge
        t[i] = match kind {
            0 => ".:+#".find(CHECKS[15 - i / 16].as_bytes()[i % 16] as char).unwrap() as u8,
            1 => band(((y - x.abs()).rem_euclid(16.0) - 8.0).abs(), 3.0),                       // zigzag
            2 => if r < 5.6 { 3 } else if r < 6.8 { 2 } else if r < 9.0 { 0 } else { 1 },       // discs
            _ => band(((x + y).rem_euclid(16.0) - 8.0).abs(), 3.0),                             // stripes
        };
    }
    t
}
// sample classes: 0-3 constant level, 4.. = texture seen through a filter
const NEAR: u8 = 4;
const SHADOW: u8 = 5;
const BLUR: u8 = 6;
const FAR: u8 = 7;
const XPL: u8 = 8; // +4: same shades, but the texel index is stored explicitly (seen in a ball)
// The filters give quarter levels (0-12), the four samples of a character turn them into levels with four
// different thresholds. step = distance of two texels one behind the other: averages run along that line.
const THR: [u8; 4] = [0, 2, 3, 1];
fn quarter(t: &[u8; 256], c: u8, i: u8, step: u8) -> u8 {
    let sum = |a: i32, n: i32| (a..a + n).map(|k| t[i.wrapping_add((k as u8).wrapping_mul(step)) as usize]).sum::<u8>();
    match (c - 4) % 4 {
        0 => t[i as usize] * 4,
        1 => t[i as usize] / 2 * 4,
        2 => sum(-2, 4),
        _ => 5 + sum(-4, 8) / 8,
    }
}
fn texval(t: &[u8; 256], c: u8, i: u8, step: u8, pos: usize) -> u8 { (quarter(t, c, i, step) + THR[pos]) / 4 }

const BAYER: [[f64; 4]; 4] = [[0., 8., 2., 10.], [12., 4., 14., 6.], [3., 11., 1., 9.], [15., 7., 13., 5.]];
fn bay(x: usize, y: usize) -> f64 { (BAYER[y & 3][x & 3] + 0.5) / 16.0 }

fn dist(a: V, b: V) -> f64 {
    let d = [(a[0] - b[0]), (a[1] - b[1]), (a[2] - b[2])];
    let l = lum(a) - lum(b);
    0.3 * d[0] * d[0] + 0.55 * d[1] * d[1] + 0.25 * d[2] * d[2] + l * l
}

// ---------------------------------------------------------------- live part
// floor coordinates of a line y pixels below the horizon at the left edge and their steps per sample:
// u - w, d(u - w), w, dw (8.8 fixed point; w in 1/16 texels)
fn floor_row(s: &Scene, y: i32) -> [i32; 4] {
    let (d, q) = if s.night { (7241 / y, 22627 / y) } else { (10240 / y, 32000 / y) };
    let (uc, wc, dw) = if s.night { (-(q << 4), q << 8, d << 4) } else { (0, q << 8, 0) };
    [uc - wc - 40 * (d - dw), d - dw, wc - 40 * dw, dw]
}
// The explicit texel numbers are stored as differences. Each may be off by one texel sideways (or, where the picture
// is blurred, one behind the other) if that makes the list more regular: dynamic programming over the two last offsets.
fn smooth(ix: &[(u8, bool)]) -> Vec<u8> {
    let off = |b: bool| -> Vec<i32> { if b { vec![0, 1, -1, 16, -16, 17, -17] } else { vec![0, 1, -1] } };
    let at = |i: usize, k: usize| ix[i].0.wrapping_add(off(ix[i].1)[k] as u8);
    let n = ix.len();
    let mut cost = vec![vec![vec![1e9f64; 7]; 7]; n];
    let mut from = vec![vec![vec![0usize; 7]; 7]; n];
    let pen = |i: usize, k: usize| if k == 0 { 0.0 } else if ix[i].1 { 0.1 } else { 0.25 };
    for a in 0..off(ix[0].1).len() { for b in 0..off(ix[1].1).len() { cost[1][a][b] = pen(0, a) + pen(1, b); } }
    let usual = [0, 1, 2, 0x10, 0x11, 0x12, 0x20, 0x21, 0x22, 0xf1, 0xf2, 0x0f, 0x1f, 0x2f];
    for i in 2..n { for a in 0..off(ix[i - 2].1).len() { for b in 0..off(ix[i - 1].1).len() {
        let c0 = cost[i - 1][a][b];
        if c0 > 1e8 { continue; }
        let d0 = at(i - 1, b).wrapping_sub(at(i - 2, a));
        for c in 0..off(ix[i].1).len() {
            let d = at(i, c).wrapping_sub(at(i - 1, b));
            let e = c0 + pen(i, c) + if d == d0 { 0.0 } else if usual.contains(&d) { 1.0 } else { 1.6 };
            if e < cost[i][b][c] { cost[i][b][c] = e; from[i][b][c] = a; }
        }
    } } }
    let (mut a, mut b) = (0, 0);
    for x in 0..7 { for y in 0..7 { if cost[n - 1][x][y] < cost[n - 1][a][b] { a = x; b = y; } } }
    let mut o = vec![at(n - 1, b)];
    for i in (1..n).rev() { o.push(at(i - 1, a)); let p = from[i][a][b]; b = a; a = p; }
    o.reverse();
    o
}
struct Low { cls: Vec<u8>, idx: Vec<u8>, ball: Vec<bool>, rows: Vec<[i32; 4]> }

fn sky_level(s: &Scene, c: V) -> usize {
    // darkest level that is not darker than the wanted colour; the overlay sprites do the rest
    let l = lum(c);
    (0..3).find(|i| lum(PAL[s.lev[*i]]) >= l * 0.8).unwrap_or(3)
}

fn lower(s: &Scene) -> Low {
    let mut o = Low { cls: vec![], idx: vec![], ball: vec![], rows: vec![] };
    for sy in 0..(200 - s.split) / 4 {
        let y = (s.split + sy * 4) as f64 + 2.0;
        let r = floor_row(s, s.split as i32 + sy as i32 * 4 + 2 - HOR as i32);
        o.rows.push(r);
        for sx in 0..80 {
            let x = sx as f64 * 4.0 + 2.0;
            let mut h = s.trace(x, y);
            let mut rim = false;
            for q in &s.sph {
                // the outline (black sprites) is a circle: a sample that reaches past it shows the floor there, or is
                // black if its other end can be seen inside
                let (a, b) = ((x - q.cx).signum() * 2.0, (y - q.cy).signum() * 2.0);
                if (x - q.cx).hypot(y - q.cy) > q.rs + 3.0 { continue; }
                if (x + a - q.cx).hypot(y + b - q.cy) < q.rs + OUT { rim |= h.n == 0; continue; }
                if (x - a - q.cx).hypot(y - b - q.cy) < q.rs * 0.965 { rim = true; continue; }
                let k = s.trace(x + a * 1.3, y + b * 1.3);
                if h.n > 0 && k.n == 0 { h = k; }
            }
            let b = bay(sx, sy);
            let (mut c, mut i) = (0u8, 0u8);
            if h.floor {
                let mut foot = 0.0f64; // size of the sample in texels
                for (dx, dy) in [(2.0, 0.0), (0.0, 1.9)] {
                    let (a, c) = (s.trace(x - dx, y - dy), s.trace(x + dx, y + dy));
                    if a.floor && c.floor && a.n == h.n && c.n == h.n {
                        let (p, q) = (s.tex(a.p), s.tex(c.p));
                        foot = foot.max(((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt());
                    } else { foot = foot.max(3.0); }
                }
                let below = y - HOR;
                c = if h.n == 0 {
                    if below < 15.0 { 2 }
                    else if h.shadow { SHADOW }
                    else if below < 33.0 { FAR } else if below < 52.0 { BLUR } else { NEAR }
                } else if foot > 7.5 { if h.d[2] < 0.0 { 1 } else { 2 } }
                else if h.shadow { XPL + 1 } else if foot > 3.0 { XPL + 2 } else { XPL };
                if c >= 4 {
                    i = if h.n > 0 { let (u, w) = s.tex(h.p); let w = (w * 4096.0).floor() as i32; texel_index((u.floor() as i32 * 256) - (w & !255), w) }
                    else { texel_index(r[0] + r[1] * sx as i32, r[2] + r[3] * sx as i32) };
                }
            } else { c = sky_level(s, s.sky(h.d)) as u8; }
            if rim { c = 0; }
            o.cls.push(c);
            if !s.night && h.n > 0 && c >= 4 && sx >= 40 {
                // the ball of scene a is symmetric: the C64 mirrors the left half
                let m = o.idx.len() - (sx - 40) * 2 - 1;
                assert!(o.cls[m] >= XPL);
                i = o.idx[m] ^ 15;
            }
            o.idx.push(i);
            o.ball.push(h.n > 0);
        }
    }
    // the brightest level has the colour of the ball only in characters that show nothing else: elsewhere avoid it
    let mixed: Vec<usize> = (0..o.cls.len()).filter(|i| o.ball[*i] && !cram_ball(&o, i % 80 / 2, i / 160)).collect();
    for i in mixed { o.cls[i] = if o.cls[i] >= XPL { 1 } else { o.cls[i].min(2) }; }
    o
}

// ---------------------------------------------------------------- static part: multicolour characters
struct Up { rows: usize, cram: Vec<u8>, code: Vec<u8>, chars: Vec<[u8; 8]>, px: Vec<u8> }

fn upper(s: &Scene) -> Up {
    let y0 = s.split;
    let rows = y0 / 8;
    let mut img = vec![[0.0; 3]; 160 * y0];
    for y in 0..y0 { for x in 0..160 {
        let mut c = [0.0; 3];
        for k in 0..9 {
            let (px, py) = (x as f64 * 2.0 + 0.33 + (k % 3) as f64 * 0.67, y as f64 + 0.17 + (k / 3) as f64 * 0.33);
            let h = s.trace(px, py);
            let mut e = if h.floor { s.haze(if h.n == 0 { (py - HOR) / 16.0 } else { -h.d[1] / 0.42 }, h.d[2] < 0.0) } else { s.sky(h.d) };
            if h.n > 0 {
                // metal: darker towards the rim, plus the highlight of a lamp
                e = mul(e, 1.0 - 0.85 * (1.0 - h.cosi).powi(3));
                if h.n > 1 { e = mul(e, 1.0 - 0.85 * (1.0 - h.cos2).powi(2)); }
                if h.cosi < 0.33 || h.cos2 < RIM2 { e = [0.0; 3]; }
                let hv = norm(add(s.light, [0.0, 0.0, -1.0]));
                let a = dot(h.first, hv).clamp(-1.0, 1.0).acos();
                e = mix(e, [255., 255., 255.], (1.0 - (a - 0.10) / 0.22).clamp(0.0, 1.0));
            }
            c = add(c, mul(e, 1.0 / 9.0));
        }
        img[y * 160 + x] = c;
    } }
    let mut u = Up { rows, cram: vec![], code: vec![], chars: vec![], px: vec![0; 160 * y0] };
    let mut cells: Vec<([usize; 4], [u8; 8])> = vec![];
    for r in 0..rows {
        let sh = (s.pal)(r);
        for cx in 0..40 {
            let glow = r >= if !s.night { 5 } else if (28..32).contains(&cx) { 8 } else { 7 }; // its colour only near the horizon, not in the highlights
            let mut best = (f64::MAX, 0, vec![]);
            for cr in if !glow { vec![0, 1] } else if s.night { vec![0, 1, 3] } else { vec![0, 1, 7] } {
                let set = [sh[0], sh[1], sh[2], cr];
                let mut err = 0.0;
                let mut v = vec![];
                for y in 0..8 { for x in 0..4 {
                    let (gx, gy) = (cx * 4 + x, r * 8 + y);
                    let c = img[gy * 160 + gx];
                    let mut bp = (f64::MAX, 0, 0, 0.0); // best pair with ordered dithering
                    for i in 0..4 { for j in 0..4 {
                        let (a, b) = (PAL[set[i]], PAL[set[j]]);
                        if lum(a) > lum(b) { continue; }
                        let ab = add(b, mul(a, -1.0));
                        let q = dot(ab, ab);
                        let t = if q < 1.0 { 0.0 } else { (dot(add(c, mul(a, -1.0)), ab) / q).clamp(0.0, 1.0) };
                        let e = dist(c, mix(a, b, t)) + 0.24 * dist(a, b) * t * (1.0 - t);
                        if e < bp.0 { bp = (e, i, j, t); }
                    } }
                    err += bp.0;
                    v.push(if bp.3 > bay(gx, gy) { bp.2 } else { bp.1 } as u8);
                } }
                if err < best.0 - 1.0 { best = (err, cr, v); }
            }
            if !best.2.contains(&3) { best.1 = if cx > 0 { u.cram[r * 40 + cx - 1] as usize } else { 0 }; }
            u.cram.push(best.1 as u8);
            let mut ch = [0u8; 8];
            for y in 0..8 { for x in 0..4 {
                let p = best.2[y * 4 + x];
                ch[y] |= p << (6 - 2 * x);
            } }
            cells.push(([sh[0], sh[1], sh[2], best.1], ch));
        }
    }
    // the character set: frequent ones first, a rare one that differs in few pixels from another is replaced by that
    let mut kinds: Vec<([u8; 8], usize)> = vec![];
    for c in &cells { match kinds.iter_mut().find(|k| k.0 == c.1) { Some(k) => k.1 += 1, None => kinds.push((c.1, 1)) } }
    kinds.sort_by_key(|k| std::cmp::Reverse(k.1));
    let diff = |set: &[usize; 4], a: &[u8; 8], b: &[u8; 8]| (0..32).map(|i| { let v = |c: &[u8; 8]| PAL[set[(c[i / 4] >> (6 - i % 4 * 2) & 3) as usize]]; dist(v(a), v(b)) }).sum::<f64>() as usize;
    let mut code = vec![0; cells.len()];
    for (ch, _) in &kinds {
        let me: Vec<usize> = (0..cells.len()).filter(|i| cells[*i].1 == *ch).collect();
        let near = u.chars.iter().enumerate().map(|(k, c)| (me.iter().map(|i| diff(&cells[*i].0, c, ch)).max().unwrap(), k)).min().filter(|x| x.0 <= SAME);
        let k = near.map(|x| x.1).unwrap_or_else(|| { u.chars.push(*ch); u.chars.len() - 1 });
        for i in me { code[i] = k as u8; }
    }
    for (i, k) in code.iter().enumerate() {
        for y in 0..8 { for x in 0..4 { u.px[(i / 40 * 8 + y) * 160 + i % 40 * 4 + x] = u.chars[*k as usize][y] >> (6 - 2 * x) & 3; } }
    }
    u.code = code;
    u
}

// ---------------------------------------------------------------- preview
struct Img { w: usize, h: usize, px: Vec<u8> }
fn png(path: &str, im: &Img) {
    let crc = |d: &[u8]| { let mut c = !0u32; for b in d { c ^= *b as u32; for _ in 0..8 { c = if c & 1 != 0 { 0xedb88320 ^ (c >> 1) } else { c >> 1 }; } } !c };
    let mut o: Vec<u8> = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |t: &[u8], d: &[u8]| { o.extend((d.len() as u32).to_be_bytes()); let mut v = t.to_vec(); v.extend(d); o.extend(&v); o.extend(crc(&v).to_be_bytes()); };
    let mut h = vec![]; h.extend((im.w as u32).to_be_bytes()); h.extend((im.h as u32).to_be_bytes()); h.extend([8, 3, 0, 0, 0]);
    chunk(b"IHDR", &h);
    let p: Vec<u8> = PAL.iter().flat_map(|c| c.iter().map(|x| *x as u8)).collect();
    chunk(b"PLTE", &p);
    let mut raw = vec![];
    for y in 0..im.h { raw.push(0); raw.extend(&im.px[y * im.w..(y + 1) * im.w]); }
    let mut z = vec![0x78, 1];
    let n = raw.chunks(65535).count();
    for (i, c) in raw.chunks(65535).enumerate() { z.push((i + 1 == n) as u8); z.extend((c.len() as u16).to_le_bytes()); z.extend((!(c.len() as u16)).to_le_bytes()); z.extend(c); }
    let (mut a, mut b) = (1u32, 0u32);
    for x in &raw { a = (a + *x as u32) % 65521; b = (b + a) % 65521; }
    z.extend((b << 16 | a).to_be_bytes());
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    std::fs::write(path, o).unwrap();
}

fn cram_ball(lo: &Low, cx: usize, cy: usize) -> bool {
    [0, 1, 80, 81].iter().filter(|k| lo.ball[cy * 160 + cx * 2 + *k]).count() == 4
}
fn compose(s: &Scene, up: &Up, lo: &Low, tex: &[u8; 256], yy: u8) -> Img {
    let (w, h) = (384, 272);
    let mut px = vec![0u8; w * h];
    for y in 0..200 { for x in 0..320 {
        let c = if y < s.split {
            let v = up.px[y * 160 + x / 2] as usize;
            if v < 3 { (s.pal)(y / 8)[v] } else { up.cram[y / 8 * 40 + x / 8] as usize }
        } else {
            let i = (y - s.split) / 4 * 80 + x / 4;
            let c = lo.cls[i];
            let v = if c < 4 { c } else { texval(tex, c, lo.idx[i].wrapping_add(yy), if s.night { 15 } else { 16 }, (y - s.split) / 4 % 2 * 2 + x / 4 % 2) } as usize;
            if v < 3 { s.lev[v] } else { s.cram[cram_ball(lo, x / 8, (y - s.split) / 8) as usize] as usize }
        };
        px[(y + 35) * w + x + 32] = c as u8;
    } }
    Img { w, h, px }
}
fn stack(v: Vec<Img>, cols: usize) -> Img {
    let (w, h) = (v[0].w, v[0].h);
    let rows = (v.len() + cols - 1) / cols;
    let mut px = vec![11u8; w * cols * h * rows];
    for (i, m) in v.iter().enumerate() {
        for y in 0..h { for x in 0..w { px[((i / cols) * h + y) * w * cols + (i % cols) * w + x] = m.px[y * w + x]; } }
    }
    Img { w: w * cols, h: h * rows, px }
}

// a ball given by its position and radius on the screen and its distance
fn ball(cx: f64, cy: f64, rs: f64, d: f64) -> Sph {
    let (f, h) = (200.0, 10.0);
    let (ox, oy) = (cx - 160.0, cy - HOR);
    let l = ox.hypot(oy);
    let (a1, a2) = (((l - rs) / f).atan(), ((l + rs) / f).atan()); // outline touches the circle at its nearest and farthest point
    let k = if l > 0.0 { f * ((a1 + a2) / 2.0).tan() / l } else { 1.0 };
    let (x, y) = (ox * k / f * d, h - oy * k / f * d);
    let dd = (x * x + (y - h) * (y - h) + d * d).sqrt();
    Sph { c: [x, y, d], r: dd * ((a2 - a1) / 2.0).sin(), cx, cy, rs }
}
fn scenes() -> Vec<Scene> {
    let (f, h) = (200.0, 10.0);
    vec![
        Scene {
            name: "a", h, f, th: 0.0, sph: vec![ball(160.0, 80.0, 71.0, 22.0)], light: norm([-0.35, 1.0, -0.25]), night: false, split: 96,
            lev: [0, 4, 10], cram: [1, 7], pal: |r| if r < 3 { [0, 6, 4] } else { [10, 6, 4] },
        },
        Scene {
            name: "b", h, f, th: std::f64::consts::FRAC_PI_4, sph: vec![ball(112.0, 78.0, 46.0, 24.0), ball(226.0, 90.0, 38.0, 19.0), ball(184.0, 162.0, 30.0, 13.0)],
            light: norm([0.0, 1.0, -0.2]), night: true, split: 88,
            lev: [0, 6, 14], cram: [1, 3], pal: |_| [14, 0, 6],
        },
    ]
}

// ---------------------------------------------------------------- small sprites
fn fx() -> Vec<u8> {
    let mut s = vec![vec![0u8; 64]; 12];
    let mut dot = |n: usize, x: i32, y: i32| s[n][y as usize * 3 + x as usize / 8] |= 128 >> (x & 7);
    // 0: shooting star, flies to the left
    for x in 0..24 { if x < 12 || x < 18 && x & 1 == 0 || x & 3 == 0 { dot(0, x, 5 - x / 5); } }
    for (x, y) in [(1, 4), (2, 6), (1, 6)] { dot(0, x, y); }
    // 1-4: three birds, four positions of the wings
    let wings = [["#.......#", ".#.....#.", "..##.##..", "....#...."], [".........", ".##...##.", "#..###..#", "....#...."], ["....#....", "..#####..", ".#.....#.", "#.......#"], [".........", ".##...##.", "#..###..#", "....#...."]];
    for n in 0..4 { for (k, (bx, by)) in [(12, 2), (2, 8), (15, 13)].iter().enumerate() {
        for (y, r) in wings[(n + k) & 3].iter().enumerate() { for (x, c) in r.bytes().enumerate() { if c == b'#' { dot(n + 1, bx + x as i32, by + y as i32); } } }
    } }
    // 5-8: glint
    for (n, w) in [&[2, 0, 0][..], &[4, 1, 0, 0, 0], &[7, 1, 1, 0, 0, 0, 0, 0], &[10, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0]].iter().enumerate() {
        for (y, w) in w.iter().enumerate() { for x in -w..=*w { for q in [10 - y as i32, 10 + y as i32] { dot(5 + n, 12 + x, q); } } }
    }
    // 9, 10: stars
    for (n, p) in [[(1, 3), (7, 14), (13, 1), (17, 9), (22, 17)], [(0, 11), (5, 2), (11, 16), (16, 6), (23, 12)]].iter().enumerate() { for (x, y) in p { dot(9 + n, *x, *y); } }
    // 11: highlight of the ball in front, soft edge
    for y in 0..21 { for x in 0..24 { let r = (x as f64 * 2.0 - 23.0).hypot((y as f64 - 15.0) * 1.2); if r < 4.7 || r < 7.6 && (x + y) & 1 == 0 { dot(11, x, y); } } }
    s.concat()
}

// places in the memory of the C64
const CODE: usize = 0x9c00;         // generated code
const A_CLS: usize = 0xb360;        // classes of scene a, read while the code grows towards them
const FX: usize = 0x48c0;           // small sprites, then the characters of scene a up to $5000
const BASE_A: usize = 120;          // first character code of the art
const BASE_B: usize = 27;           // (behind the texel numbers of scene b, which start at $5000)

fn main() {
    let dir = "src/ray/data/";
    let put = |n: &str, d: &[u8]| std::fs::write(format!("{}{}.bin", dir, n), d).unwrap();
    let mut mem = vec![0x100u16; 65536]; // what the packed data of scene b may copy from (above 255: unknown)
    let mut v = vec![];
    let mut z = vec![];
    let mut inc = String::new();
    let mut end = 0; // code bytes
    for s in scenes() {
        let (mut lo, up) = (lower(&s), upper(&s));
        let own: Vec<usize> = (0..lo.cls.len()).filter(|i| lo.cls[*i] >= XPL && (s.night || i % 80 < 40)).collect();
        let sm = smooth(&own.iter().map(|i| (lo.idx[*i], lo.cls[*i] == XPL + 2)).collect::<Vec<_>>());
        for (i, v) in own.iter().zip(sm) { lo.idx[*i] = v; if !s.night && lo.cls[i / 80 * 80 + 79 - i % 80] >= XPL { lo.idx[i / 80 * 80 + 79 - i % 80] = v ^ 15; } }
        // art: characters numbered down the columns from right to left, 0 = next new one, else its code
        let base = if s.night { BASE_B } else { BASE_A };
        let mut order: Vec<u8> = vec![];
        let mut scr = vec![];
        for cx in (0..40).rev() { for r in 0..up.rows {
            let c = up.code[r * 40 + cx];
            match order.iter().position(|k| *k == c) { Some(k) => scr.push((base + k) as u8), None => { order.push(c); scr.push(0); } }
        } }
        let chr: Vec<u8> = order.iter().flat_map(|c| up.chars[*c as usize]).collect();
        let col: Vec<u8> = up.cram.iter().map(|c| c | 8).collect();
        // live part, one byte per sample: bit 7 = constant, bit 6 = its texel number is stored, bit 5 = seen in a ball, 1-0 = level or shade
        let cls: Vec<u8> = (0..lo.cls.len()).map(|i| { let c = lo.cls[i]; let b = lo.ball[i] as u8 * 0x20; if c < 4 { 0x80 | b | c } else { b * 3 | (c - 4) % 4 } }).collect();
        let ix: Vec<u8> = own.iter().map(|i| lo.idx[*i]).collect();
        let mut p = 0; // stored as differences
        let idx: Vec<u8> = ix.iter().map(|i| { let d = i.wrapping_sub(p); p = *i; d }).collect();
        assert!(idx.len() <= 256);

        // size and speed of the code that the C64 generates (two neighbours need only one lookup when the
        // second texel is 0, 1, 16 or 17 after the first one; in the shadow only when it is the same)
        let (mut bytes, mut cyc, mut look, mut texels, mut dynamic) = (0, 0.0, 0, 0, 0);
        // it grows over its own input, which must have been read before
        let start = CODE + end;
        let mut top = 0; // end of the classes of scene b
        for r in 0..lo.rows.len() / 2 {
            for c in 0..40 {
                let (mut l, mut con) = (0, 0);
                for i in [r * 160 + c * 2, r * 160 + c * 2 + 80] {
                    let k = [lo.cls[i], lo.cls[i + 1]];
                    let n = k.iter().filter(|x| **x >= 4).count();
                    texels += n;
                    l += if n == 2 && k[0] == k[1] && { let d = lo.idx[i + 1].wrapping_sub(lo.idx[i]); let c = (k[0] - 4) % 4; c == 0 && [0, 1, 16, 17].contains(&d) || c == 1 && d == 0 } { 1 } else { n };
                    con += k.iter().map(|x| if *x < 4 { *x as usize } else { 0 }).sum::<usize>();
                }
                let im = con > 0 || l == 0;
                dynamic += (l > 0) as usize;
                look += l;
                bytes += 3 * l + 3 + 2 * im as usize;
                cyc += 4.5 * l as f64 + 4.0 + 2.0 * im as usize as f64;
            }
            bytes += 1;
            let next = r * 160 + 160; // first class not read yet (a row is copied before its code is made)
            if s.night { top = top.max(start + bytes - next + cls.len()); } else { assert!(start + bytes < A_CLS + next, "code meets classes"); }
        }
        end += bytes;
        println!("{}: {} characters, {} explicit texels, {} live characters of {}", s.name, up.chars.len(), ix.len(), dynamic, lo.cls.len() / 4);
        println!("   code {} bytes, {} cycles, {} lookups for {} texels per frame = {} per second", bytes, cyc, look, texels, texels * 50);
        let mut set = |a: usize, d: &[u8]| for (i, b) in d.iter().enumerate() { mem[a + i] = *b as u16; };
        if !s.night {
            // fx, characters, $ff up to $5000 (the last one is the solid character of the closed rows), texel numbers
            let mut art = fx();
            art.resize(0x4800 + base * 8 - FX, 0);
            art.extend(&chr);
            assert!(art.len() + 8 <= 0x5000 - FX, "too many characters");
            art.resize(0x5000 - FX, 0xff);
            set(FX, &art);
            art.extend(&idx);
            put("art", &art);
            put("sc", &[&col[..], &scr].concat());
            put("cls", &cls);
            set(A_CLS, &cls);
            let e = start + bytes;
            mem[CODE..e].fill(0x100);
        } else {
            // scene b stays packed until it is needed; its data may copy from what lies in memory below it
            top = top.max(CODE + end);
            assert!(idx.len() <= base * 8, "texel numbers meet characters");
            let mut art = idx.clone();
            art.resize(base * 8, 0);
            art.extend(&chr);
            for (n, a, d) in [("colours, codes", 0, [&col[..], &scr].concat()), ("texel numbers, characters", 0x5000, art), ("classes", top - cls.len(), cls.clone())] {
                let p = zx0::compress_after(&mem[..a], &d);
                println!("   {}: {} -> {}", n, d.len(), p.len());
                z.extend(p);
            }
            inc += &format!("b_cls = {}\nB_TOP = {}\n", top - cls.len(), top);
        }
        for a in std::env::args().skip(1) {
            let p: Vec<&str> = a.split(':').collect();
            if p[0] == s.name { v.push(compose(&s, &up, &lo, &base_tex(p[1].parse().unwrap()), p[2].parse().unwrap())); }
        }
    }
    // the zigzag is made from the stripes by the C64: right half mirrored
    let (zig, str) = (base_tex(1), base_tex(3));
    assert!((0..256).all(|i| zig[i] == str[if i & 8 > 0 { i ^ 15 } else { i }]));
    put("tiles", &[0, 2, 3].iter().flat_map(|k| base_tex(*k)).collect::<Vec<u8>>());
    std::fs::write(format!("{}b.zx0", dir), z).unwrap();
    inc += &format!("a_cls = {}\nfx = {}\nBASE_A = {}\nBASE_B = {}\n", A_CLS, FX, BASE_A, BASE_B);
    std::fs::write(format!("{}b.inc", dir), inc).unwrap();
    if v.len() > 0 { png("out/ray_pv.png", &stack(v, 4)); }
}
