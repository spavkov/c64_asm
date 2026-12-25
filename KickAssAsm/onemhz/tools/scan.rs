// c64tool scan: looks at EVERY frame of a stretch of the demo and reports what a human would notice:
//   glitches   one frame that differs strongly from both neighbours, which resemble each other
//   stutter    a frame identical to the one before it in the middle of motion
//   flashing   large areas whose brightness goes up and down more than 3 times a second (WCAG 2.3.1), measured twice:
//              share of the picture made of flashing cells (depends on where the coarse cells lie), and
//              how often a large part of all pixels turns brighter or darker together (needs no cells)

use crate::vice::Shot;

pub struct Rec {
    pub frame: usize,
    pub changed: usize, // pixels that differ from the frame before
    pub blink: usize,   // pixels of the PREVIOUS frame that differ from both neighbours, which agree
    pub lum: f64,
    pub blocks: Vec<f32>,
    pub colours: usize,
}

const BX: usize = 12;
const BY: usize = 8;

fn lin(v: u8) -> f64 {
    let c = v as f64 / 255.0;
    if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn lum_table(pal: &[[u8; 3]]) -> Vec<f64> {
    (0..256).map(|i| pal.get(i).map_or(0.0, |p| 0.2126 * lin(p[0]) + 0.7152 * lin(p[1]) + 0.0722 * lin(p[2]))).collect()
}

pub fn measure(frame: usize, s: &Shot, p1: Option<&Shot>, p2: Option<&Shot>, lt: &[f64]) -> Rec {
    let mut blocks = vec![0f64; BX * BY];
    let mut seen = [false; 256];
    for y in 0..s.h {
        let by = y * BY / s.h;
        for x in 0..s.w {
            let c = s.px[y * s.w + x];
            seen[c as usize] = true;
            blocks[by * BX + x * BX / s.w] += lt[c as usize];
        }
    }
    let n = (s.w * s.h / (BX * BY)) as f64;
    let blocks: Vec<f32> = blocks.iter().map(|b| (b / n) as f32).collect();
    let changed = p1.map_or(0, |p| p.px.iter().zip(&s.px).filter(|(a, b)| a != b).count());
    let blink = match (p1, p2) {
        (Some(a), Some(b)) => (0..s.px.len()).filter(|&i| s.px[i] == b.px[i] && a.px[i] != s.px[i]).count(),
        _ => 0,
    };
    Rec { frame, changed, blink, lum: blocks.iter().map(|b| *b as f64).sum::<f64>() / (BX * BY) as f64, blocks, colours: seen.iter().filter(|x| **x).count() }
}

/// large parts of the picture that turn brighter or darker together, counted pixel by pixel
#[derive(Default)]
pub struct Whole {
    px: Vec<(f32, f32, i8)>, // darkest and brightest value since the last turn, direction (1 up, -1 down, 0 none yet)
    turns: Vec<[usize; 2]>,  // for each frame: pixels that turn up, pixels that turn down
}

impl Whole {
    pub fn add(&mut self, s: &Shot, lt: &[f64]) {
        let mut n = [0; 2];
        if self.px.is_empty() {
            self.px = s.px.iter().map(|c| (lt[*c as usize] as f32, lt[*c as usize] as f32, 0)).collect();
        }
        for ((lo, hi, dir), c) in self.px.iter_mut().zip(&s.px) {
            let v = lt[*c as usize] as f32;
            if *dir <= 0 {
                *lo = lo.min(v);
                if v - *lo >= 0.1 && *lo < 0.8 {
                    n[0] += 1;
                    *dir = 1;
                    *hi = v;
                }
            }
            if *dir >= 0 {
                *hi = hi.max(v);
                if *hi - v >= 0.1 && v < 0.8 {
                    n[1] += 1;
                    *dir = -1;
                    *lo = v;
                }
            }
        }
        self.turns.push(n);
    }

    /// (flashes within one second, index of the first frame): a flash is a pair of opposing changes, each of them
    /// at least a quarter of the picture within 3 frames
    fn worst(&self) -> (usize, usize) {
        let mut seq: Vec<(usize, usize)> = vec![];
        for t in 0..self.turns.len() {
            let sum = |d: usize| self.turns[t..(t + 3).min(self.turns.len())].iter().map(|n| n[d]).sum::<usize>();
            let (up, down) = (sum(0), sum(1));
            if up.max(down) * 4 >= self.px.len() {
                let d = (up <= down) as usize;
                if seq.last().map_or(true, |x| x.1 != d) {
                    seq.push((t, d));
                }
            }
        }
        let mut best = (0, 0);
        for i in 0..seq.len() {
            let n = seq[i..].iter().take_while(|x| x.0 < seq[i].0 + 50).count() / 2;
            if n > best.0 {
                best = (n, seq[i].0);
            }
        }
        best
    }
}

fn median(v: &mut Vec<usize>) -> usize {
    v.sort();
    v[v.len() / 2]
}

/// prints the report, returns the frames worth looking at
pub fn report(r: &[Rec], whole: &Whole, every: usize) -> Vec<usize> {
    let total = 384 * 272;
    let mut sus = vec![];
    crate::say!("frames          changed/frame avg   max   new pictures/s   mean brightness min..max   colours");
    for c in r.chunks(every) {
        let up = c.iter().filter(|x| x.changed > 0).count();
        crate::say!(
            "{:5}-{:5}       {:5.1}%  {:5.1}%      {:5.1}            {:.3}..{:.3}              {}",
            c[0].frame,
            c.last().unwrap().frame,
            100.0 * c.iter().map(|x| x.changed).sum::<usize>() as f64 / (c.len() * total) as f64,
            100.0 * c.iter().map(|x| x.changed).max().unwrap() as f64 / total as f64,
            up as f64 * 50.12 / c.len() as f64,
            c.iter().map(|x| x.lum).fold(9.0, f64::min),
            c.iter().map(|x| x.lum).fold(0.0, f64::max),
            c.iter().map(|x| x.colours).max().unwrap()
        );
    }
    // glitches: blink of frame i-1 is stored in record i
    crate::say!("-- single odd frames (differ from both neighbours, which agree):");
    let mut n = 0;
    for i in 2..r.len() {
        let (a, b) = (i.saturating_sub(8), (i + 9).min(r.len()));
        let mut near: Vec<usize> = (a..b).filter(|&k| k != i && k != i - 1 && k != i + 1).map(|k| r[k].blink).collect();
        if near.is_empty() {
            continue;
        }
        let m = median(&mut near);
        if r[i].blink > total / 200 && r[i].blink > m * 4 + total / 200 {
            n += 1;
            if n <= 40 {
                crate::say!("   frame {}: {:.1}% of the picture blinks (typical around it {:.1}%)", r[i - 1].frame, 100.0 * r[i].blink as f64 / total as f64, 100.0 * m as f64 / total as f64);
            }
            sus.push(r[i - 1].frame);
        }
    }
    crate::say!("   {} found", n);
    // stutter
    crate::say!("-- repeated pictures inside motion that otherwise changes every frame:");
    let mut n = 0;
    for i in 1..r.len() {
        if r[i].changed == 0 {
            let (a, b) = (i.saturating_sub(8).max(1), (i + 9).min(r.len()));
            let moving = (a..b).filter(|&k| k != i && r[k].changed > 0).count();
            if moving >= b - a - 2 {
                n += 1;
                if n <= 40 {
                    crate::say!("   frame {} repeats frame {}", r[i].frame, r[i - 1].frame);
                }
                sus.push(r[i].frame);
            }
        }
    }
    crate::say!("   {} found", n);
    // flashes per block: opposing changes of >= 0.1 relative luminance with the darker state < 0.8
    let mut events: Vec<Vec<usize>> = vec![vec![]; BX * BY];
    for (b, ev) in events.iter_mut().enumerate() {
        let (mut lo, mut hi, mut dir) = (r[0].blocks[b], r[0].blocks[b], 0i32);
        for (i, x) in r.iter().enumerate() {
            let v = x.blocks[b];
            if dir <= 0 {
                lo = lo.min(v);
                if v - lo >= 0.1 && lo < 0.8 {
                    if dir < 0 { ev.push(i); }
                    dir = 1;
                    hi = v;
                }
            }
            if dir >= 0 {
                hi = hi.max(v);
                if hi - v >= 0.1 && v < 0.8 {
                    if dir > 0 { ev.push(i); }
                    dir = -1;
                    lo = v;
                }
            }
        }
    }
    let mut worst = (0usize, 0usize);
    let mut bad = vec![];
    for i in 0..r.len() {
        // a flash is a pair of opposing changes
        let area = events.iter().filter(|ev| ev.iter().filter(|&&e| e >= i && e < i + 50).count() / 2 > 3).count();
        if area > worst.0 {
            worst = (area, r[i].frame);
        }
        if area * 4 >= BX * BY {
            bad.push(r[i].frame);
        }
    }
    crate::say!("-- flashing: at most {:.0}% of the picture (cells of 32x34 pixels) flashes more than 3 times a second (from frame {}); limit 25%: {}", 100.0 * worst.0 as f64 / (BX * BY) as f64, worst.1, if bad.is_empty() { "PASS".to_string() } else { format!("FAIL in {} one-second windows, first from frame {}, last from frame {}", bad.len(), bad[0], bad[bad.len() - 1]) });
    let (n, at) = whole.worst();
    crate::say!(
        "-- whole-area flashes: at most {} in one second (25% of the picture or more brighter or darker together within 3 frames){}; limit 3: {}",
        n,
        if n > 0 { format!(", from frame {}", r[at].frame) } else { String::new() },
        if n > 3 { "FAIL" } else { "PASS" }
    );
    sus.sort();
    sus.dedup();
    sus
}
