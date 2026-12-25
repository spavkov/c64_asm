// Tiny PNG writer (indexed or RGB, fixed-Huffman deflate with run matching) and contact sheets.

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

struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}
impl Bits {
    fn put(&mut self, v: u32, n: u32) {
        self.acc |= v << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    fn code(&mut self, v: u32, n: u32) {
        let mut r = 0;
        for i in 0..n {
            r |= ((v >> i) & 1) << (n - 1 - i);
        }
        self.put(r, n);
    }
    fn sym(&mut self, s: u32) {
        match s {
            0..=143 => self.code(0x30 + s, 8),
            144..=255 => self.code(0x190 + s - 144, 9),
            256..=279 => self.code(s - 256, 7),
            _ => self.code(0xc0 + s - 280, 8),
        }
    }
}

// matches only at distance 1 (runs) and `row` (previous scanline)
fn deflate(d: &[u8], row: usize) -> Vec<u8> {
    let mut b = Bits { out: vec![0x78, 1], acc: 0, n: 0 };
    b.put(1, 1);
    b.put(1, 2);
    const LB: [u32; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const LE: [u32; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
    const DB: [u32; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    const DE: [u32; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
    let mut i = 0;
    while i < d.len() {
        let mut best = (0usize, 0usize);
        for dist in [1usize, 2, row, row * 2, row * 8] {
            if dist <= i && dist <= 32768 {
                let mut l = 0;
                while l < 258 && i + l < d.len() && d[i + l] == d[i + l - dist] {
                    l += 1;
                }
                if l > best.0 {
                    best = (l, dist);
                }
            }
        }
        if best.0 >= 3 {
            let (l, dist) = (best.0 as u32, best.1 as u32);
            let k = (0..29).rev().find(|&k| LB[k] <= l).unwrap();
            b.sym(257 + k as u32);
            b.put(l - LB[k], LE[k]);
            let k = (0..30).rev().find(|&k| DB[k] <= dist).unwrap();
            b.code(k as u32, 5);
            b.put(dist - DB[k], DE[k]);
            i += best.0;
        } else {
            b.sym(d[i] as u32);
            i += 1;
        }
    }
    b.sym(256);
    b.put(0, 7);
    let (mut a, mut c) = (1u32, 0u32);
    for x in d {
        a = (a + *x as u32) % 65521;
        c = (c + a) % 65521;
    }
    b.out.extend(((c << 16) | a).to_be_bytes());
    b.out
}

pub fn png(w: usize, h: usize, px: &[u8], pal: Option<&[[u8; 3]]>) -> Vec<u8> {
    let bpp = if pal.is_some() { 1 } else { 3 };
    let mut raw = Vec::with_capacity((w * bpp + 1) * h);
    for y in 0..h {
        raw.push(0);
        raw.extend_from_slice(&px[y * w * bpp..(y + 1) * w * bpp]);
    }
    let mut out = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let mut chunk = |t: &[u8], d: &[u8]| {
        out.extend((d.len() as u32).to_be_bytes());
        let mut c = t.to_vec();
        c.extend_from_slice(d);
        out.extend_from_slice(&c);
        out.extend(crc(&c).to_be_bytes());
    };
    let mut ih = vec![];
    ih.extend((w as u32).to_be_bytes());
    ih.extend((h as u32).to_be_bytes());
    ih.extend([8, if pal.is_some() { 3 } else { 2 }, 0, 0, 0]);
    chunk(b"IHDR", &ih);
    if let Some(p) = pal {
        let v: Vec<u8> = p.iter().flat_map(|c| c.iter().copied()).collect();
        chunk(b"PLTE", &v);
    }
    chunk(b"IDAT", &deflate(&raw, w * bpp + 1));
    chunk(b"IEND", &[]);
    out
}

const DIGITS: [[u8; 5]; 10] = [[7, 5, 5, 5, 7], [2, 6, 2, 2, 7], [7, 1, 7, 4, 7], [7, 1, 3, 1, 7], [5, 5, 7, 1, 1], [7, 4, 7, 1, 7], [7, 4, 7, 5, 7], [7, 1, 1, 2, 2], [7, 5, 7, 5, 7], [7, 5, 7, 1, 7]];

/// contact sheet with frame numbers above each picture
pub fn sheet(shots: &[(String, crate::vice::Shot)], cols: usize) -> (usize, usize, Vec<u8>) {
    let (sw, sh) = (shots[0].1.w, shots[0].1.h);
    let cols = cols.min(shots.len()).max(1);
    let rows = (shots.len() + cols - 1) / cols;
    let (cw, ch) = (sw + 4, sh + 16);
    let (w, h) = (cw * cols, ch * rows);
    let mut px = vec![11u8; w * h];
    for (i, (name, s)) in shots.iter().enumerate() {
        let (x0, y0) = ((i % cols) * cw + 2, (i / cols) * ch + 14);
        for y in 0..sh {
            px[(y0 + y) * w + x0..(y0 + y) * w + x0 + sw].copy_from_slice(&s.px[y * sw..(y + 1) * sw]);
        }
        let mut x = x0;
        for c in name.bytes() {
            if c.is_ascii_digit() {
                for (r, row) in DIGITS[(c - b'0') as usize].iter().enumerate() {
                    for b in 0..3 {
                        if row >> (2 - b) & 1 == 1 {
                            for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                                px[(y0 - 12 + r * 2 + dy) * w + x + b * 2 + dx] = 1;
                            }
                        }
                    }
                }
            }
            x += 8;
        }
    }
    (w, h, px)
}

/// Animated GIF (at most 16 colours). Frames store only the rectangle that changed.
pub struct Gif {
    out: Vec<u8>,
    w: usize,
    h: usize,
    last: Option<Vec<u8>>,
}
impl Gif {
    pub fn new(w: usize, h: usize, pal: &[[u8; 3]]) -> Gif {
        let mut out = b"GIF89a".to_vec();
        out.extend((w as u16).to_le_bytes());
        out.extend((h as u16).to_le_bytes());
        out.extend([0xb3, 0, 0]); // global table of 16 colours
        for i in 0..16 {
            out.extend(pal.get(i).unwrap_or(&[0; 3]));
        }
        out.extend(b"\x21\xff\x0bNETSCAPE2.0\x03\x01\x00\x00\x00");
        Gif { out, w, h, last: None }
    }
    pub fn frame(&mut self, px: &[u8], delay: u16) {
        let (mut x0, mut y0, mut x1, mut y1) = (0, 0, self.w, self.h);
        if let Some(l) = &self.last {
            let rows: Vec<usize> = (0..self.h).filter(|y| l[y * self.w..(y + 1) * self.w] != px[y * self.w..(y + 1) * self.w]).collect();
            if rows.is_empty() {
                (x1, y1) = (1, 1);
            } else {
                (y0, y1) = (rows[0], rows[rows.len() - 1] + 1);
                let col = |x: &usize| (y0..y1).any(|y| l[y * self.w + *x] != px[y * self.w + *x]);
                x0 = (0..self.w).find(col).unwrap();
                x1 = (0..self.w).rev().find(col).unwrap() + 1;
            }
        }
        self.out.extend([0x21, 0xf9, 4, 4]);
        self.out.extend(delay.to_le_bytes());
        self.out.extend([0, 0, 0x2c]);
        for v in [x0, y0, x1 - x0, y1 - y0] {
            self.out.extend((v as u16).to_le_bytes());
        }
        self.out.extend([0, 4]);
        let mut data = vec![];
        let (mut acc, mut n) = (0u32, 0u32);
        let mut put = |c: u32, w: u32, data: &mut Vec<u8>| {
            acc |= c << n;
            n += w;
            while n >= 8 {
                data.push(acc as u8);
                acc >>= 8;
                n -= 8;
            }
        };
        let mut dict = vec![0u16; 4096 * 16]; // (code, colour) -> code
        let (mut next, mut width) = (18u16, 5u32);
        put(16, width, &mut data);
        let mut cur: Option<u16> = None;
        for y in y0..y1 {
            for x in x0..x1 {
                let c = (px[y * self.w + x] & 15) as u16;
                let Some(k) = cur else {
                    cur = Some(c);
                    continue;
                };
                let e = dict[k as usize * 16 + c as usize];
                if e != 0 {
                    cur = Some(e);
                    continue;
                }
                put(k as u32, width, &mut data);
                if next < 4096 {
                    dict[k as usize * 16 + c as usize] = next;
                    if next == 1 << width {
                        width += 1;
                    }
                    next += 1;
                } else {
                    put(16, width, &mut data);
                    dict.fill(0);
                    next = 18;
                    width = 5;
                }
                cur = Some(c);
            }
        }
        put(cur.unwrap() as u32, width, &mut data);
        if next == 1 << width && width < 12 {
            width += 1;
        }
        put(17, width, &mut data);
        put(0, 7, &mut data);
        for c in data.chunks(255) {
            self.out.push(c.len() as u8);
            self.out.extend(c);
        }
        self.out.push(0);
        self.last = Some(px.to_vec());
    }
    pub fn done(mut self) -> Vec<u8> {
        self.out.push(0x3b);
        self.out
    }
}
