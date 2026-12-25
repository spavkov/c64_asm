// WAV analysis: enforces the "gentle audio" rule of this project (no screeching, no high-pitched
// or sudden loud sounds). See docs/MUSIC.md.

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut b = n >> 1;
        while j & b != 0 {
            j ^= b;
            b >>= 1;
        }
        j ^= b;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let a = -2.0 * std::f64::consts::PI / len as f64;
        for i in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (a * k as f64).sin_cos();
                let (x, y) = (i + k, i + k + len / 2);
                let (tr, ti) = (re[y] * c - im[y] * s, re[y] * s + im[y] * c);
                re[y] = re[x] - tr;
                im[y] = im[x] - ti;
                re[x] += tr;
                im[x] += ti;
            }
        }
        len <<= 1;
    }
}

fn db(x: f64) -> f64 {
    10.0 * x.max(1e-12).log10()
}

pub fn report(path: &str, win: f64) -> Result<(), String> {
    let d = std::fs::read(path).map_err(|e| format!("{}: {}", path, e))?;
    if d.len() < 1000 {
        return Err("empty recording".into());
    }
    let ch = d[22] as usize;
    let rate = u32::from_le_bytes([d[24], d[25], d[26], d[27]]) as f64;
    let s: Vec<f64> = d[44..].chunks_exact(2 * ch).map(|c| i16::from_le_bytes([c[0], c[1]]) as f64 / 32768.0).collect();
    const N: usize = 4096;
    let hop = N / 2;
    let hz = rate / N as f64;
    crate::say!("{:.1} s, {} Hz", s.len() as f64 / rate, rate);
    crate::say!("  time    rms   peak | share of energy (dB)  >1.5k   >3k    >6k | strongest tone above 1 kHz | loudest tones (Hz)");
    let per = ((win * rate) as usize / hop).max(1);
    let mut bad = 0;
    let mut warn = vec![];
    let frames = (s.len().saturating_sub(N)) / hop;
    let mut f = 0;
    let mut prev_db: Option<f64> = None;
    let mut spec_all = vec![0.0; N / 2];
    while f < frames {
        let mut p = vec![0.0; N / 2];
        let (mut e, mut pk, mut cnt) = (0.0, 0.0f64, 0);
        let mut worst3 = -99.0f64;
        for k in f..(f + per).min(frames) {
            let seg = &s[k * hop..k * hop + N];
            let mean = seg.iter().sum::<f64>() / N as f64;
            let mut re: Vec<f64> = seg.iter().enumerate().map(|(i, x)| (x - mean) * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / N as f64).cos())).collect();
            let mut im = vec![0.0; N];
            let en = seg.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / N as f64;
            e += en;
            pk = pk.max(seg.iter().fold(0.0f64, |a, x| a.max((x - mean).abs())));
            fft(&mut re, &mut im);
            let mut hi = 0.0;
            for i in 1..N / 2 {
                let v = re[i] * re[i] + im[i] * im[i];
                p[i] += v;
                if i as f64 * hz > 3000.0 {
                    hi += v;
                }
            }
            let level = db(en);
            // absolute level of everything above 3 kHz (full scale = 0 dB)
            let hi_abs = db(hi / (N as f64 * N as f64) * 2.0 / 0.375);
            worst3 = worst3.max(hi_abs);
            if let Some(pv) = prev_db {
                if level > -20.0 && level - pv > 24.0 {
                    warn.push(format!("{:.1}s sudden loud onset (+{:.0} dB)", k as f64 * hop as f64 / rate, level - pv));
                }
            }
            prev_db = Some(level.max(-60.0));
            cnt += 1;
        }
        let tot: f64 = p.iter().sum::<f64>().max(1e-9);
        let above = |h: f64| db(p.iter().enumerate().filter(|(i, _)| *i as f64 * hz > h).map(|x| x.1).sum::<f64>() / tot);
        let mut peaks: Vec<(f64, f64)> = (2..N / 2 - 1).filter(|&i| p[i] > p[i - 1] && p[i] >= p[i + 1]).map(|i| (p[i] / tot, i as f64 * hz)).collect();
        peaks.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        let hip = peaks.iter().find(|x| x.1 > 1000.0).copied().unwrap_or((1e-12, 0.0));
        let (a15, a3, a6) = (above(1500.0), above(3000.0), above(6000.0));
        let rms = db(e / cnt as f64);
        let quiet = rms < -45.0;
        let mut flags = String::new();
        if !quiet {
            if a15 > -14.0 { flags += " BRIGHT(>1.5k)"; }
            if a3 > -24.0 { flags += " HARSH(>3k)"; }
            if a6 > -34.0 { flags += " HISS(>6k)"; }
            if db(hip.0) > -16.0 { flags += " HIGH-TONE"; }
            if worst3 > -40.0 { flags += " BURST(>3k)"; }
        }
        if !flags.is_empty() {
            bad += 1;
        }
        let top: Vec<String> = peaks.iter().take(5).map(|x| format!("{:.0}", x.1)).collect();
        crate::say!("{:6.1}  {:5.1}  {:5.1} |                 {:6.1} {:6.1} {:6.1} | {:6.0} Hz at {:5.1} dB, >3k burst {:5.1} | {}{}", f as f64 * hop as f64 / rate, rms, 2.0 * db(pk) , a15, a3, a6, hip.1, db(hip.0), worst3, top.join(" "), flags);
        for i in 0..N / 2 {
            spec_all[i] += p[i];
        }
        f += per;
    }
    for w in warn.iter().take(20) {
        crate::say!("  {}", w);
    }
    if bad == 0 && warn.is_empty() {
        crate::say!("GENTLE AUDIO CHECK: PASS");
        Ok(())
    } else {
        Err(format!("GENTLE AUDIO CHECK: FAIL ({} windows, {} onsets)", bad, warn.len()))
    }
}
