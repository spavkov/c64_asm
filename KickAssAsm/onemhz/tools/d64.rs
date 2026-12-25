// Minimal D64 (35 track) image writer.

fn spt(t: usize) -> usize {
    match t {
        1..=17 => 21,
        18..=24 => 19,
        25..=30 => 18,
        _ => 17,
    }
}
fn ofs(t: usize, s: usize) -> usize {
    (1..t).map(spt).sum::<usize>() * 256 + s * 256
}
/// PETSCII as an unshifted C64 keyboard sends it: letters are $41-$5a ($c1-$da would show as graphics symbols)
fn pet(c: char) -> u8 {
    match c {
        'a'..='z' => c as u8 - 32,
        _ => c as u8,
    }
}
fn padded(s: &str) -> Vec<u8> {
    let mut v: Vec<u8> = s.chars().take(16).map(pet).collect();
    v.resize(16, 0xa0);
    v
}

/// files: (name, data); `art`: extra directory lines shown as 0-block DEL entries
pub fn make(title: &str, id: &str, files: &[(String, Vec<u8>)], art: &[String]) -> Vec<u8> {
    let mut img = vec![0u8; 174848];
    let mut used = vec![vec![false; 21]; 36];
    used[18][0] = true;
    let mut dir: Vec<[u8; 32]> = vec![];
    // file data, interleave 10, starting next to the directory track
    let order: Vec<usize> = (1..=17).rev().chain(19..=35).collect();
    let mut place = |img: &mut Vec<u8>, data: &[u8]| -> (usize, usize, usize) {
        let n = (data.len() + 253) / 254;
        let mut chain = vec![];
        let (mut ti, mut sec) = (0usize, 0usize);
        while chain.len() < n {
            let t = order[ti];
            let free = (0..spt(t)).any(|s| !used[t][s]);
            if !free {
                ti += 1;
                sec = 0;
                continue;
            }
            let mut s = sec % spt(t);
            while used[t][s] {
                s = (s + 1) % spt(t);
            }
            used[t][s] = true;
            chain.push((t, s));
            sec = s + 10;
        }
        for (i, (t, s)) in chain.iter().enumerate() {
            let o = ofs(*t, *s);
            let part = &data[i * 254..data.len().min(i * 254 + 254)];
            img[o + 2..o + 2 + part.len()].copy_from_slice(part);
            if i + 1 < n {
                img[o] = chain[i + 1].0 as u8;
                img[o + 1] = chain[i + 1].1 as u8;
            } else {
                img[o] = 0;
                img[o + 1] = (part.len() + 1) as u8;
            }
        }
        (chain[0].0, chain[0].1, n)
    };
    let mut entries: Vec<(u8, usize, usize, usize, Vec<u8>)> = vec![];
    for (name, data) in files {
        let (t, s, n) = place(&mut img, data);
        entries.push((0x82, t, s, n, padded(name)));
    }
    for a in art {
        entries.push((0x80, 18, 0, 0, padded(a)));
    }
    for (ty, t, s, n, name) in entries {
        let mut e = [0u8; 32];
        e[2] = ty;
        e[3] = t as u8;
        e[4] = s as u8;
        e[5..21].copy_from_slice(&name);
        e[30] = n as u8;
        e[31] = (n >> 8) as u8;
        dir.push(e);
    }
    // directory sectors: 18/1, 18/4, 18/7 ...
    let dsec: Vec<usize> = [1usize, 4, 7, 10, 13, 16, 2, 5, 8, 11, 14, 17, 3, 6, 9, 12, 15, 18].to_vec();
    let nd = ((dir.len() + 7) / 8).max(1);
    for i in 0..nd {
        let o = ofs(18, dsec[i]);
        used[18][dsec[i]] = true;
        for (k, e) in dir.iter().skip(i * 8).take(8).enumerate() {
            img[o + k * 32..o + k * 32 + 32].copy_from_slice(e);
        }
        if i + 1 < nd {
            img[o] = 18;
            img[o + 1] = dsec[i + 1] as u8;
        } else {
            img[o] = 0;
            img[o + 1] = 0xff;
        }
    }
    // BAM
    let b = ofs(18, 0);
    img[b] = 18;
    img[b + 1] = 1;
    img[b + 2] = 0x41;
    for t in 1..=35 {
        let mut bits = 0u32;
        let mut free = 0;
        for s in 0..spt(t) {
            if !used[t][s] {
                bits |= 1 << s;
                free += 1;
            }
        }
        img[b + t * 4] = free as u8;
        img[b + t * 4 + 1] = bits as u8;
        img[b + t * 4 + 2] = (bits >> 8) as u8;
        img[b + t * 4 + 3] = (bits >> 16) as u8;
    }
    img[b + 0x90..b + 0xa0].copy_from_slice(&padded(title));
    for i in 0xa0..0xab {
        img[b + i] = 0xa0;
    }
    let mut idb: Vec<u8> = id.chars().map(pet).collect();
    idb.resize(5, b' '); // (the 1541 would print a closing $a0 as "1")
    img[b + 0xa2..b + 0xa7].copy_from_slice(&idb);
    img
}
