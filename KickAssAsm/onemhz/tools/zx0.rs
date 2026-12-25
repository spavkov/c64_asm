// ZX0 optimal LZ compressor: a Rust version of the compressor by Einar Saukas (https://github.com/einar-saukas/ZX0),
// format v2, forward variant, extended by copies from memory in front of the data;
// and a reference decompressor used to verify every packed block at build time.
// The notice of the original source code, which also covers this version of it:
//
// (c) Copyright 2021 by Einar Saukas. All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are met:
//     * Redistributions of source code must retain the above copyright
//       notice, this list of conditions and the following disclaimer.
//     * Redistributions in binary form must reproduce the above copyright
//       notice, this list of conditions and the following disclaimer in the
//       documentation and/or other materials provided with the distribution.
//     * The name of its author may not be used to endorse or promote products
//       derived from this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
// ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
// WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
// DISCLAIMED. IN NO EVENT SHALL <COPYRIGHT HOLDER> BE LIABLE FOR ANY
// DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
// (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
// LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
// ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
// (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
// SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

use std::rc::Rc;

struct Block {
    bits: i32,
    index: i32,
    offset: i32,
    chain: Option<Rc<Block>>,
}

// avoid deep recursive drops on long chains
impl Drop for Block {
    fn drop(&mut self) {
        let mut next = self.chain.take();
        while let Some(rc) = next {
            match Rc::try_unwrap(rc) {
                Ok(mut b) => next = b.chain.take(),
                Err(_) => break,
            }
        }
    }
}

fn egb(v: i32) -> i32 {
    let mut b = 1;
    let mut v = v;
    while v > 1 {
        b += 2;
        v >>= 1;
    }
    b
}

// d = what lies in memory before the data (values above 255: unknown, cannot be used) followed by the data from `skip` on
fn optimize(d: &[u16], skip: usize, limit: usize) -> Rc<Block> {
    let n = d.len();
    let maxo = limit.min(n.max(2) - 1).max(1);
    let mut last_lit: Vec<Option<Rc<Block>>> = vec![None; maxo + 1];
    let mut last_match: Vec<Option<Rc<Block>>> = vec![None; maxo + 1];
    let mut optimal: Vec<Option<Rc<Block>>> = vec![None; n];
    let mut match_len = vec![0i32; maxo + 1];
    let mut best_len = vec![0i32; n + 1];
    if n > 2 {
        best_len[2] = 2;
    }
    last_match[1] = Some(Rc::new(Block { bits: -1, index: skip as i32 - 1, offset: 1, chain: None }));
    for i in skip..n {
        let mut bls = 2i32;
        let mo = i.max(1).min(maxo);
        for o in 1..=mo {
            if i != skip && i >= o && d[i] == d[i - o] {
                if let Some(ll) = &last_lit[o] {
                    let len = i as i32 - ll.index;
                    let bits = ll.bits + 1 + egb(len);
                    let b = Rc::new(Block { bits, index: i as i32, offset: o as i32, chain: Some(ll.clone()) });
                    if optimal[i].as_ref().map_or(true, |x| x.bits > bits) {
                        optimal[i] = Some(b.clone());
                    }
                    last_match[o] = Some(b);
                }
                match_len[o] += 1;
                if match_len[o] > 1 {
                    if bls < match_len[o] {
                        let mut bits = optimal[i - best_len[bls as usize] as usize].as_ref().unwrap().bits + egb(best_len[bls as usize] - 1);
                        while bls < match_len[o] {
                            bls += 1;
                            // the match may not reach back beyond the first literal
                            let k = i as i32 - bls;
                            let b2 = if k >= skip as i32 { optimal[k as usize].as_ref().unwrap().bits + egb(bls - 1) } else { i32::MAX };
                            if b2 <= bits {
                                best_len[bls as usize] = bls;
                                bits = b2;
                            } else {
                                best_len[bls as usize] = best_len[bls as usize - 1];
                            }
                        }
                    }
                    let len = best_len[match_len[o] as usize];
                    let k = (i as i32 - len) as usize;
                    let prev = optimal[k].as_ref().unwrap();
                    let bits = prev.bits + 8 + egb((o as i32 - 1) / 128 + 1) + egb(len - 1);
                    let better = match &last_match[o] {
                        None => true,
                        Some(m) => m.index != i as i32 || m.bits > bits,
                    };
                    if better {
                        let b = Rc::new(Block { bits, index: i as i32, offset: o as i32, chain: Some(prev.clone()) });
                        if optimal[i].as_ref().map_or(true, |x| x.bits > bits) {
                            optimal[i] = Some(b.clone());
                        }
                        last_match[o] = Some(b);
                    }
                }
            } else {
                match_len[o] = 0;
                if let Some(lm) = &last_match[o] {
                    let len = i as i32 - lm.index;
                    let bits = lm.bits + 1 + egb(len) + len * 8;
                    let b = Rc::new(Block { bits, index: i as i32, offset: 0, chain: Some(lm.clone()) });
                    if optimal[i].as_ref().map_or(true, |x| x.bits > bits) {
                        optimal[i] = Some(b.clone());
                    }
                    last_lit[o] = Some(b);
                }
            }
        }
    }
    optimal[n - 1].take().unwrap()
}

struct W {
    out: Vec<u8>,
    bit_index: usize,
    bit_mask: u8,
    backtrack: bool,
}

impl W {
    fn bit(&mut self, b: bool) {
        if self.backtrack {
            if b {
                *self.out.last_mut().unwrap() |= 1;
            }
            self.backtrack = false;
            return;
        }
        if self.bit_mask == 0 {
            self.bit_mask = 128;
            self.bit_index = self.out.len();
            self.out.push(0);
        }
        if b {
            self.out[self.bit_index] |= self.bit_mask;
        }
        self.bit_mask >>= 1;
    }
    // interlaced elias gamma: (continue=0,data)* stop=1
    fn elias(&mut self, v: i32) {
        let mut i = 2;
        while i <= v {
            i <<= 1;
        }
        i >>= 1;
        while i > 1 {
            i >>= 1;
            self.bit(false);
            self.bit(v & i != 0);
        }
        self.bit(true);
    }
}

pub fn compress(d: &[u8]) -> Vec<u8> {
    compress_after(&[], d)
}

/// `before` = the memory just below the address the data is unpacked to; copies may start there (values above 255 = unknown)
pub fn compress_after(before: &[u16], d: &[u8]) -> Vec<u8> {
    assert!(!d.is_empty());
    let before = &before[before.len().saturating_sub(32640)..];
    let skip = before.len();
    let all: Vec<u16> = before.iter().copied().chain(d.iter().map(|b| *b as u16)).collect();
    let mut seq: Vec<(i32, i32)> = vec![]; // (length, offset)  offset 0 = literals
    let mut cur = optimize(&all, skip, 32640);
    while let Some(prev) = cur.chain.clone() {
        seq.push((cur.index - prev.index, cur.offset));
        cur = prev;
    }
    seq.reverse();
    let mut w = W { out: vec![], bit_index: 0, bit_mask: 0, backtrack: false };
    let mut pos = 0usize;
    let mut last = 1i32;
    for (k, (len, off)) in seq.into_iter().enumerate() {
        if off == 0 {
            if k > 0 {
                w.bit(false);
            }
            w.elias(len);
            w.out.extend_from_slice(&d[pos..pos + len as usize]);
        } else if off == last {
            w.bit(false);
            w.elias(len);
        } else {
            w.bit(true);
            w.elias((off - 1) / 128 + 1);
            w.out.push(((127 - (off - 1) % 128) << 1) as u8);
            w.backtrack = true;
            w.elias(len - 1);
            w.backtrack = false;
            last = off;
        }
        pos += len as usize;
    }
    w.bit(true);
    w.elias(256);
    let back = decompress_after(before, &w.out);
    assert!(back.0 == d, "ZX0 round trip failed");
    assert!(back.1 == w.out.len(), "ZX0 length mismatch");
    w.out
}

// returns (data, bytes consumed)
fn decompress_after(before: &[u16], s: &[u8]) -> (Vec<u8>, usize) {
    struct Rd<'a> {
        s: &'a [u8],
        p: usize,
        buf: u8,
        n: u8,
    }
    impl<'a> Rd<'a> {
        fn byte(&mut self) -> u8 {
            self.p += 1;
            self.s[self.p - 1]
        }
        fn bit(&mut self) -> bool {
            if self.n == 0 {
                self.buf = self.byte();
                self.n = 8;
            }
            self.n -= 1;
            (self.buf >> self.n) & 1 == 1
        }
        fn elias(&mut self, first: Option<bool>) -> usize {
            let mut v = 1;
            let mut stop = first.unwrap_or_else(|| self.bit());
            while !stop {
                v = v * 2 + self.bit() as usize;
                stop = self.bit();
            }
            v
        }
    }
    let mut r = Rd { s, p: 0, buf: 0, n: 0 };
    let mut out: Vec<u16> = before.to_vec();
    let mut off = 1usize;
    let mut lit = true;
    loop {
        if lit {
            let n = r.elias(None);
            for _ in 0..n {
                let b = r.byte();
                out.push(b as u16);
            }
            lit = false;
            if !r.bit() {
                let n = r.elias(None);
                for _ in 0..n {
                    out.push(out[out.len() - off]);
                }
                if !r.bit() {
                    lit = true;
                    continue;
                }
            }
        }
        // new offset
        let m = r.elias(None);
        if m == 256 {
            assert!(out[before.len()..].iter().all(|v| *v < 256), "copy from unknown memory");
            return (out[before.len()..].iter().map(|v| *v as u8).collect(), r.p);
        }
        let b = r.byte() as usize;
        off = m * 128 - (b >> 1);
        let n = r.elias(Some(b & 1 == 1)) + 1;
        for _ in 0..n {
            out.push(out[out.len() - off]);
        }
        if !r.bit() {
            lit = true;
        }
    }
}

pub fn decompress(s: &[u8]) -> (Vec<u8>, usize) {
    decompress_after(&[], s)
}
