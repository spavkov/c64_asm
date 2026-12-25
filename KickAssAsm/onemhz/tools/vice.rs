// Drives VICE (x64sc) through its binary monitor: frame-exact screenshots, memory peeks,
// cycle profiling. Every run is headless (-console) and in warp mode.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

pub type R<T> = Result<T, String>;

pub struct Vice {
    s: TcpStream,
    child: Child,
    id: u32,
    clean: Option<std::path::PathBuf>,
}

pub struct Shot {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

fn e<E: std::fmt::Display>(x: E) -> String {
    x.to_string()
}

pub fn vice_exe() -> R<String> {
    if let Ok(v) = std::env::var("VICE") {
        return Ok(v);
    }
    let me = std::env::current_exe().map_err(e)?;
    let p = me.parent().unwrap().join("vice.txt");
    std::fs::read_to_string(&p).map(|s| s.trim().to_string()).map_err(|_| "set VICE=path/to/x64sc.exe (or put the path in vice.txt next to c64tool)".to_string())
}

impl Vice {
    pub fn start(prg: &str, extra: &[String]) -> R<Vice> {
        let port = {
            let l = TcpListener::bind("127.0.0.1:0").map_err(e)?;
            l.local_addr().map_err(e)?.port()
        };
        // copy the program to a short temp path
        let ext = std::path::Path::new(prg).extension().map_or("prg".into(), |x| x.to_string_lossy().to_string());
        let tmp = std::env::temp_dir().join(format!("c64t{}_{}", std::process::id(), port));
        std::fs::create_dir_all(&tmp).map_err(e)?;
        let f = tmp.join(format!("demo.{}", ext));
        std::fs::copy(prg, &f).map_err(|x| format!("{}: {}", prg, x))?;
        let mut c = Command::new(vice_exe()?);
        c.args(["-default", "-console", "-warp", "-silent", "-binarymonitor", "-binarymonitoraddress"]);
        c.arg(format!("ip4://127.0.0.1:{}", port));
        c.args(["-autostartprgmode", "1", "-pal", "-VICIIborders", "1", "+sound"]);
        c.args(extra);
        c.current_dir(&tmp);
        let child = c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|x| format!("cannot start VICE: {}", x))?;
        job::adopt(&child);
        let t0 = Instant::now();
        let s = loop {
            match TcpStream::connect(("127.0.0.1", port)) {
                Ok(s) => break s,
                Err(_) if t0.elapsed() < Duration::from_secs(30) => std::thread::sleep(Duration::from_millis(50)),
                Err(x) => return Err(format!("no connection to VICE: {}", x)),
            }
        };
        s.set_nodelay(true).ok();
        s.set_read_timeout(Some(Duration::from_secs(180))).ok();
        let mut v = Vice { s, child, id: 0, clean: Some(tmp) };
        v.cmd(0x81, &[])?;
        v.autostart(&f.to_string_lossy())?;
        Ok(v)
    }

    fn send(&mut self, cmd: u8, body: &[u8]) -> R<u32> {
        self.id += 1;
        let mut m = vec![2u8, 2];
        m.extend((body.len() as u32).to_le_bytes());
        m.extend(self.id.to_le_bytes());
        m.push(cmd);
        m.extend(body);
        self.s.write_all(&m).map_err(e)?;
        if std::env::var("VDBG").is_ok() {
            eprintln!("> {:02x} {:02x?}", cmd, &body[..body.len().min(40)]);
        }
        Ok(self.id)
    }

    // one packet: (type, error, request id, body)
    fn recv(&mut self) -> R<(u8, u8, u32, Vec<u8>)> {
        let mut h = [0u8; 12];
        self.s.read_exact(&mut h).map_err(|x| format!("VICE connection: {}", x))?;
        let n = u32::from_le_bytes([h[2], h[3], h[4], h[5]]) as usize;
        let mut b = vec![0u8; n];
        self.s.read_exact(&mut b).map_err(e)?;
        if std::env::var("VDBG").is_ok() {
            eprintln!("  < {:02x} err {:02x} id {:x} len {} {:02x?}", h[6], h[7], u32::from_le_bytes([h[8], h[9], h[10], h[11]]), n, &b[..n.min(24)]);
        }
        Ok((h[6], h[7], u32::from_le_bytes([h[8], h[9], h[10], h[11]]), b))
    }

    pub fn cmd(&mut self, cmd: u8, body: &[u8]) -> R<Vec<u8>> {
        let id = self.send(cmd, body)?;
        loop {
            let (_, er, rid, b) = self.recv()?;
            if rid == id {
                if er != 0 {
                    return Err(format!("monitor command {:02x} failed: error {:02x}", cmd, er));
                }
                return Ok(b);
            }
        }
    }

    fn autostart(&mut self, f: &str) -> R<()> {
        let mut b = vec![1u8, 0, 0, f.len() as u8];
        b.extend(f.as_bytes());
        self.cmd(0xdd, &b)?;
        Ok(())
    }

    pub fn checkpoint(&mut self, lo: u16, hi: u16, op: u8, cond: Option<&str>) -> R<u32> {
        let mut b = vec![];
        b.extend(lo.to_le_bytes());
        b.extend(hi.to_le_bytes());
        b.extend([1, 1, op, 0]);
        let r = self.cmd(0x12, &b)?;
        let n = u32::from_le_bytes([r[0], r[1], r[2], r[3]]);
        if let Some(c) = cond {
            self.condition(n, c)?;
        }
        Ok(n)
    }

    pub fn condition(&mut self, n: u32, c: &str) -> R<()> {
        let mut b = n.to_le_bytes().to_vec();
        b.push(c.len() as u8);
        b.extend(c.as_bytes());
        self.cmd(0x22, &b).map(|_| ())
    }

    pub fn delete(&mut self, n: u32) -> R<()> {
        self.cmd(0x13, &n.to_le_bytes()).map(|_| ())
    }

    pub fn toggle(&mut self, n: u32, on: bool) -> R<()> {
        let mut b = n.to_le_bytes().to_vec();
        b.push(on as u8);
        self.cmd(0x15, &b).map(|_| ())
    }

    /// drive the lines of a control port (needs the "Joyport I/O simulation" device)
    pub fn joyport(&mut self, port: u16, v: u8) -> R<()> {
        let mut b = port.to_le_bytes().to_vec();
        b.extend((v as u16).to_le_bytes());
        self.cmd(0xa2, &b).map(|_| ())
    }

    /// resume and wait for the next stop; returns PC
    pub fn go(&mut self) -> R<u16> {
        self.send(0xaa, &[])?;
        let mut resumed = false;
        loop {
            let (ty, _, _, b) = self.recv()?;
            match ty {
                0x63 => resumed = true,
                0x62 if resumed => return Ok(u16::from_le_bytes([b[0], b[1]])),
                0x61 => return Err("CPU JAM - the program crashed".into()),
                _ => {}
            }
        }
    }

    pub fn mem(&mut self, addr: u16, len: usize) -> R<Vec<u8>> {
        self.mem_bank(addr, len, 1)
    }
    pub fn mem_bank(&mut self, addr: u16, len: usize, bank: u16) -> R<Vec<u8>> {
        let end = addr as usize + len - 1;
        let mut b = vec![0u8];
        b.extend(addr.to_le_bytes());
        b.extend((end as u16).to_le_bytes());
        b.push(0);
        b.extend(bank.to_le_bytes());
        let r = self.cmd(0x01, &b)?;
        Ok(r[2..].to_vec())
    }

    pub fn regs(&mut self) -> R<HashMap<String, u16>> {
        let names = self.cmd(0x83, &[0])?;
        let mut m = HashMap::new();
        let mut i = 2;
        let mut ids = HashMap::new();
        while i < names.len() {
            let sz = names[i] as usize;
            let id = names[i + 1];
            let nl = names[i + 3] as usize;
            ids.insert(id, String::from_utf8_lossy(&names[i + 4..i + 4 + nl]).to_string());
            i += sz + 1;
        }
        let r = self.cmd(0x31, &[0])?;
        let mut i = 2;
        while i < r.len() {
            let sz = r[i] as usize;
            let v = u16::from_le_bytes([r[i + 2], r[i + 3]]);
            if let Some(n) = ids.get(&r[i + 1]) {
                m.insert(n.clone(), v);
            }
            i += sz + 1;
        }
        Ok(m)
    }

    pub fn screen(&mut self) -> R<Shot> {
        let r = self.cmd(0x84, &[1, 0])?;
        let g = |i: usize| u16::from_le_bytes([r[i], r[i + 1]]) as usize;
        let _hdr = u32::from_le_bytes([r[0], r[1], r[2], r[3]]) as usize;
        let (dw, ox, oy) = (g(4), g(8).saturating_sub(24), g(10).saturating_sub(35));
        let (iw, ih) = (384, 272); // what a PAL TV shows, including the borders
        let blen = u32::from_le_bytes([r[17], r[18], r[19], r[20]]) as usize;
        let buf = &r[r.len() - blen..];
        let mut px = Vec::with_capacity(iw * ih);
        for y in 0..ih {
            let o = (y + oy) * dw + ox;
            match buf.get(o..o + iw) {
                Some(l) => px.extend_from_slice(l),
                None => px.extend(vec![0; iw]), // NTSC pictures have fewer lines
            }
        }
        Ok(Shot { w: iw, h: ih, px })
    }

    pub fn palette(&mut self) -> R<Vec<[u8; 3]>> {
        let r = self.cmd(0x91, &[1])?;
        let n = u16::from_le_bytes([r[0], r[1]]) as usize;
        let mut v = vec![];
        let mut i = 2;
        for _ in 0..n {
            v.push([r[i + 1], r[i + 2], r[i + 3]]);
            i += r[i] as usize + 1;
        }
        Ok(v)
    }
}

impl Drop for Vice {
    fn drop(&mut self) {
        let _ = self.send(0xbb, &[]);
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(1500) {
            if let Ok(Some(_)) = self.child.try_wait() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(d) = &self.clean {
            let _ = std::fs::remove_dir_all(d);
        }
    }
}

/// If the tool is killed, Windows ends its VICE as well (kill-on-close job object).
#[cfg(windows)]
mod job {
    use std::os::windows::io::AsRawHandle;
    use std::sync::OnceLock;
    type H = *mut std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(sec: H, name: *const u16) -> H;
        fn SetInformationJobObject(job: H, class: i32, info: *const u8, len: u32) -> i32;
        fn AssignProcessToJobObject(job: H, process: H) -> i32;
    }
    static JOB: OnceLock<usize> = OnceLock::new();
    pub fn adopt(c: &std::process::Child) {
        unsafe {
            let j = *JOB.get_or_init(|| {
                let j = CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
                // JOBOBJECT_EXTENDED_LIMIT_INFORMATION (144 bytes on x64), LimitFlags at offset 16 = KILL_ON_JOB_CLOSE
                let mut info = [0u64; 18];
                info[2] = 0x2000;
                SetInformationJobObject(j, 9, info.as_ptr() as *const u8, 144);
                j as usize
            });
            AssignProcessToJobObject(j as H, c.as_raw_handle() as H);
        }
    }
}
#[cfg(not(windows))]
mod job {
    pub fn adopt(_: &std::process::Child) {}
}
