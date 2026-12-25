// A small multi-pass 6502/6510 macro assembler (including the stable illegal opcodes).
// Syntax reference: docs/ASM.md

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

// ---------------------------------------------------------------- expressions

#[derive(Debug, Clone)]
pub enum Ex {
    Num(f64),
    Sym(String),
    Pc,
    Anon(i32), // -1 = previous "-", +1 = next "+"
    Un(char, Box<Ex>),
    Bin(&'static str, Box<Ex>, Box<Ex>),
    Call(String, Vec<Ex>),
    Tern(Box<Ex>, Box<Ex>, Box<Ex>),
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

type R<T> = Result<T, String>;

fn is_id0(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c == b'@'
}
fn is_id(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

const BINOPS: &[(&str, u8)] = &[
    ("||", 1),
    ("&&", 2),
    ("==", 3),
    ("!=", 3),
    ("<=", 4),
    (">=", 4),
    ("<<", 8),
    (">>", 8),
    ("<", 4),
    (">", 4),
    ("|", 5),
    ("^", 6),
    ("&", 7),
    ("+", 9),
    ("-", 9),
    ("*", 10),
    ("/", 10),
    ("%", 10),
];

impl<'a> P<'a> {
    fn new(s: &'a str) -> P<'a> {
        P { s: s.as_bytes(), i: 0 }
    }
    fn ws(&mut self) {
        while self.i < self.s.len() && (self.s[self.i] == b' ' || self.s[self.i] == b'\t') {
            self.i += 1;
        }
    }
    fn peek(&self) -> u8 {
        *self.s.get(self.i).unwrap_or(&0)
    }
    fn at_end(&mut self) -> bool {
        self.ws();
        self.i >= self.s.len()
    }
    // full expression: optional leading < or > (lowest precedence), then ternary
    fn expr(&mut self) -> R<Ex> {
        self.ws();
        match self.peek() {
            b'<' => {
                self.i += 1;
                let e = self.expr()?;
                return Ok(Ex::Un('<', Box::new(e)));
            }
            b'>' => {
                self.i += 1;
                let e = self.expr()?;
                return Ok(Ex::Un('>', Box::new(e)));
            }
            _ => {}
        }
        let c = self.bin(0)?;
        self.ws();
        if self.peek() == b'?' {
            self.i += 1;
            let a = self.expr()?;
            self.ws();
            if self.peek() != b':' {
                return Err("expected ':' in ?: expression".into());
            }
            self.i += 1;
            let b = self.expr()?;
            return Ok(Ex::Tern(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(c)
    }
    fn bin(&mut self, min: u8) -> R<Ex> {
        let mut l = self.unary()?;
        loop {
            self.ws();
            let rest = &self.s[self.i.min(self.s.len())..];
            let mut hit = None;
            for (op, pr) in BINOPS {
                if rest.starts_with(op.as_bytes()) {
                    hit = Some((*op, *pr));
                    break;
                }
            }
            let (op, pr) = match hit {
                Some(x) => x,
                None => return Ok(l),
            };
            if pr <= min {
                return Ok(l);
            }
            self.i += op.len();
            let r = self.bin(pr)?;
            l = Ex::Bin(op, Box::new(l), Box::new(r));
        }
    }
    fn unary(&mut self) -> R<Ex> {
        self.ws();
        let c = self.peek();
        match c {
            b'-' | b'~' | b'!' => {
                // "-" alone (end of operand) = anonymous label reference
                if c == b'-' {
                    let mut j = self.i;
                    while j < self.s.len() && self.s[j] == b'-' {
                        j += 1;
                    }
                    let n = (j - self.i) as i32;
                    let mut k = j;
                    while k < self.s.len() && (self.s[k] == b' ' || self.s[k] == b'\t') {
                        k += 1;
                    }
                    if k >= self.s.len() || self.s[k] == b',' || self.s[k] == b')' {
                        self.i = j;
                        return Ok(Ex::Anon(-n));
                    }
                }
                self.i += 1;
                let e = self.unary()?;
                Ok(Ex::Un(c as char, Box::new(e)))
            }
            b'+' => {
                let mut j = self.i;
                while j < self.s.len() && self.s[j] == b'+' {
                    j += 1;
                }
                let n = (j - self.i) as i32;
                self.i = j;
                Ok(Ex::Anon(n))
            }
            b'(' => {
                self.i += 1;
                let e = self.expr()?;
                self.ws();
                if self.peek() != b')' {
                    return Err("missing ')'".into());
                }
                self.i += 1;
                Ok(e)
            }
            b'*' => {
                self.i += 1;
                Ok(Ex::Pc)
            }
            b'$' => {
                self.i += 1;
                let st = self.i;
                let mut v: u64 = 0;
                while self.peek().is_ascii_hexdigit() {
                    v = v * 16 + (self.peek() as char).to_digit(16).unwrap() as u64;
                    self.i += 1;
                }
                if st == self.i {
                    return Err("bad hex number".into());
                }
                Ok(Ex::Num(v as f64))
            }
            b'%' => {
                self.i += 1;
                let st = self.i;
                let mut v: u64 = 0;
                while matches!(self.peek(), b'0' | b'1' | b'_') {
                    if self.peek() != b'_' {
                        v = v * 2 + (self.peek() - b'0') as u64;
                    }
                    self.i += 1;
                }
                if st == self.i {
                    return Err("bad binary number".into());
                }
                Ok(Ex::Num(v as f64))
            }
            b'\'' => {
                if self.i + 2 < self.s.len() && self.s[self.i + 2] == b'\'' {
                    let v = self.s[self.i + 1];
                    self.i += 3;
                    Ok(Ex::Num(v as f64))
                } else {
                    Err("bad character literal".into())
                }
            }
            b'0'..=b'9' => {
                let st = self.i;
                while self.peek().is_ascii_digit() || (self.peek() == b'.' && self.s.get(self.i + 1).map_or(false, |c| c.is_ascii_digit())) {
                    self.i += 1;
                }
                let t = std::str::from_utf8(&self.s[st..self.i]).unwrap();
                t.parse::<f64>().map(Ex::Num).map_err(|_| format!("bad number '{}'", t))
            }
            _ if is_id0(c) => {
                let st = self.i;
                self.i += 1;
                while is_id(self.peek()) {
                    self.i += 1;
                }
                let name = std::str::from_utf8(&self.s[st..self.i]).unwrap().to_string();
                if self.peek() == b'(' {
                    self.i += 1;
                    let mut args = vec![];
                    self.ws();
                    if self.peek() != b')' {
                        loop {
                            args.push(self.expr()?);
                            self.ws();
                            if self.peek() == b',' {
                                self.i += 1;
                                continue;
                            }
                            break;
                        }
                    }
                    if self.peek() != b')' {
                        return Err("missing ')' in call".into());
                    }
                    self.i += 1;
                    return Ok(Ex::Call(name, args));
                }
                Ok(Ex::Sym(name))
            }
            0 => Err("expression expected".into()),
            _ => Err(format!("unexpected character '{}'", c as char)),
        }
    }
}

fn parse_expr(s: &str) -> R<Ex> {
    let mut p = P::new(s);
    let e = p.expr()?;
    if !p.at_end() {
        return Err(format!("junk after expression: '{}'", &s[p.i..]));
    }
    Ok(e)
}

// ---------------------------------------------------------------- opcodes

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum M {
    Imp,
    Acc,
    Imm,
    Zp,
    Zpx,
    Zpy,
    Abs,
    Abx,
    Aby,
    Ind,
    Izx,
    Izy,
    Rel,
}

// mnemonic, mode, opcode, cycles
#[rustfmt::skip]
const OPS: &[(&str, M, u8, u8)] = &[
    ("adc",M::Imm,0x69,2),("adc",M::Zp,0x65,3),("adc",M::Zpx,0x75,4),("adc",M::Abs,0x6d,4),("adc",M::Abx,0x7d,4),("adc",M::Aby,0x79,4),("adc",M::Izx,0x61,6),("adc",M::Izy,0x71,5),
    ("and",M::Imm,0x29,2),("and",M::Zp,0x25,3),("and",M::Zpx,0x35,4),("and",M::Abs,0x2d,4),("and",M::Abx,0x3d,4),("and",M::Aby,0x39,4),("and",M::Izx,0x21,6),("and",M::Izy,0x31,5),
    ("asl",M::Acc,0x0a,2),("asl",M::Zp,0x06,5),("asl",M::Zpx,0x16,6),("asl",M::Abs,0x0e,6),("asl",M::Abx,0x1e,7),
    ("bcc",M::Rel,0x90,2),("bcs",M::Rel,0xb0,2),("beq",M::Rel,0xf0,2),("bmi",M::Rel,0x30,2),("bne",M::Rel,0xd0,2),("bpl",M::Rel,0x10,2),("bvc",M::Rel,0x50,2),("bvs",M::Rel,0x70,2),
    ("bit",M::Zp,0x24,3),("bit",M::Abs,0x2c,4),("brk",M::Imp,0x00,7),
    ("clc",M::Imp,0x18,2),("cld",M::Imp,0xd8,2),("cli",M::Imp,0x58,2),("clv",M::Imp,0xb8,2),
    ("cmp",M::Imm,0xc9,2),("cmp",M::Zp,0xc5,3),("cmp",M::Zpx,0xd5,4),("cmp",M::Abs,0xcd,4),("cmp",M::Abx,0xdd,4),("cmp",M::Aby,0xd9,4),("cmp",M::Izx,0xc1,6),("cmp",M::Izy,0xd1,5),
    ("cpx",M::Imm,0xe0,2),("cpx",M::Zp,0xe4,3),("cpx",M::Abs,0xec,4),("cpy",M::Imm,0xc0,2),("cpy",M::Zp,0xc4,3),("cpy",M::Abs,0xcc,4),
    ("dec",M::Zp,0xc6,5),("dec",M::Zpx,0xd6,6),("dec",M::Abs,0xce,6),("dec",M::Abx,0xde,7),("dex",M::Imp,0xca,2),("dey",M::Imp,0x88,2),
    ("eor",M::Imm,0x49,2),("eor",M::Zp,0x45,3),("eor",M::Zpx,0x55,4),("eor",M::Abs,0x4d,4),("eor",M::Abx,0x5d,4),("eor",M::Aby,0x59,4),("eor",M::Izx,0x41,6),("eor",M::Izy,0x51,5),
    ("inc",M::Zp,0xe6,5),("inc",M::Zpx,0xf6,6),("inc",M::Abs,0xee,6),("inc",M::Abx,0xfe,7),("inx",M::Imp,0xe8,2),("iny",M::Imp,0xc8,2),
    ("jmp",M::Abs,0x4c,3),("jmp",M::Ind,0x6c,5),("jsr",M::Abs,0x20,6),
    ("lda",M::Imm,0xa9,2),("lda",M::Zp,0xa5,3),("lda",M::Zpx,0xb5,4),("lda",M::Abs,0xad,4),("lda",M::Abx,0xbd,4),("lda",M::Aby,0xb9,4),("lda",M::Izx,0xa1,6),("lda",M::Izy,0xb1,5),
    ("ldx",M::Imm,0xa2,2),("ldx",M::Zp,0xa6,3),("ldx",M::Zpy,0xb6,4),("ldx",M::Abs,0xae,4),("ldx",M::Aby,0xbe,4),
    ("ldy",M::Imm,0xa0,2),("ldy",M::Zp,0xa4,3),("ldy",M::Zpx,0xb4,4),("ldy",M::Abs,0xac,4),("ldy",M::Abx,0xbc,4),
    ("lsr",M::Acc,0x4a,2),("lsr",M::Zp,0x46,5),("lsr",M::Zpx,0x56,6),("lsr",M::Abs,0x4e,6),("lsr",M::Abx,0x5e,7),
    ("nop",M::Imp,0xea,2),("nop",M::Imm,0x80,2),("nop",M::Zp,0x04,3),("nop",M::Zpx,0x14,4),("nop",M::Abs,0x0c,4),("nop",M::Abx,0x1c,4),
    ("ora",M::Imm,0x09,2),("ora",M::Zp,0x05,3),("ora",M::Zpx,0x15,4),("ora",M::Abs,0x0d,4),("ora",M::Abx,0x1d,4),("ora",M::Aby,0x19,4),("ora",M::Izx,0x01,6),("ora",M::Izy,0x11,5),
    ("pha",M::Imp,0x48,3),("php",M::Imp,0x08,3),("pla",M::Imp,0x68,4),("plp",M::Imp,0x28,4),
    ("rol",M::Acc,0x2a,2),("rol",M::Zp,0x26,5),("rol",M::Zpx,0x36,6),("rol",M::Abs,0x2e,6),("rol",M::Abx,0x3e,7),
    ("ror",M::Acc,0x6a,2),("ror",M::Zp,0x66,5),("ror",M::Zpx,0x76,6),("ror",M::Abs,0x6e,6),("ror",M::Abx,0x7e,7),
    ("rti",M::Imp,0x40,6),("rts",M::Imp,0x60,6),
    ("sbc",M::Imm,0xe9,2),("sbc",M::Zp,0xe5,3),("sbc",M::Zpx,0xf5,4),("sbc",M::Abs,0xed,4),("sbc",M::Abx,0xfd,4),("sbc",M::Aby,0xf9,4),("sbc",M::Izx,0xe1,6),("sbc",M::Izy,0xf1,5),
    ("sec",M::Imp,0x38,2),("sed",M::Imp,0xf8,2),("sei",M::Imp,0x78,2),
    ("sta",M::Zp,0x85,3),("sta",M::Zpx,0x95,4),("sta",M::Abs,0x8d,4),("sta",M::Abx,0x9d,5),("sta",M::Aby,0x99,5),("sta",M::Izx,0x81,6),("sta",M::Izy,0x91,6),
    ("stx",M::Zp,0x86,3),("stx",M::Zpy,0x96,4),("stx",M::Abs,0x8e,4),("sty",M::Zp,0x84,3),("sty",M::Zpx,0x94,4),("sty",M::Abs,0x8c,4),
    ("tax",M::Imp,0xaa,2),("tay",M::Imp,0xa8,2),("tsx",M::Imp,0xba,2),("txa",M::Imp,0x8a,2),("txs",M::Imp,0x9a,2),("tya",M::Imp,0x98,2),
    // illegal opcodes
    ("slo",M::Zp,0x07,5),("slo",M::Zpx,0x17,6),("slo",M::Abs,0x0f,6),("slo",M::Abx,0x1f,7),("slo",M::Aby,0x1b,7),("slo",M::Izx,0x03,8),("slo",M::Izy,0x13,8),
    ("rla",M::Zp,0x27,5),("rla",M::Zpx,0x37,6),("rla",M::Abs,0x2f,6),("rla",M::Abx,0x3f,7),("rla",M::Aby,0x3b,7),("rla",M::Izx,0x23,8),("rla",M::Izy,0x33,8),
    ("sre",M::Zp,0x47,5),("sre",M::Zpx,0x57,6),("sre",M::Abs,0x4f,6),("sre",M::Abx,0x5f,7),("sre",M::Aby,0x5b,7),("sre",M::Izx,0x43,8),("sre",M::Izy,0x53,8),
    ("rra",M::Zp,0x67,5),("rra",M::Zpx,0x77,6),("rra",M::Abs,0x6f,6),("rra",M::Abx,0x7f,7),("rra",M::Aby,0x7b,7),("rra",M::Izx,0x63,8),("rra",M::Izy,0x73,8),
    ("sax",M::Zp,0x87,3),("sax",M::Zpy,0x97,4),("sax",M::Abs,0x8f,4),("sax",M::Izx,0x83,6),
    ("lax",M::Zp,0xa7,3),("lax",M::Zpy,0xb7,4),("lax",M::Abs,0xaf,4),("lax",M::Aby,0xbf,4),("lax",M::Izx,0xa3,6),("lax",M::Izy,0xb3,5),
    ("dcp",M::Zp,0xc7,5),("dcp",M::Zpx,0xd7,6),("dcp",M::Abs,0xcf,6),("dcp",M::Abx,0xdf,7),("dcp",M::Aby,0xdb,7),("dcp",M::Izx,0xc3,8),("dcp",M::Izy,0xd3,8),
    ("isc",M::Zp,0xe7,5),("isc",M::Zpx,0xf7,6),("isc",M::Abs,0xef,6),("isc",M::Abx,0xff,7),("isc",M::Aby,0xfb,7),("isc",M::Izx,0xe3,8),("isc",M::Izy,0xf3,8),
    ("anc",M::Imm,0x0b,2),("alr",M::Imm,0x4b,2),("arr",M::Imm,0x6b,2),("sbx",M::Imm,0xcb,2),("axs",M::Imm,0xcb,2),("las",M::Aby,0xbb,4),
];

fn is_branch(mn: &str) -> bool {
    matches!(mn, "bcc" | "bcs" | "beq" | "bmi" | "bne" | "bpl" | "bvc" | "bvs")
}

// ---------------------------------------------------------------- statements

#[derive(Debug, Clone)]
enum Data {
    E(Ex),
    S(Vec<u8>),
}

#[derive(Debug, Clone)]
enum St {
    Label(String, bool),
    Anon(char),
    Assign(String, Ex, bool), // bool: variable (:=)
    Op(&'static str, OpArg, char),
    Org(Ex),
    Byte(Vec<Data>),
    Word(Vec<Ex>),
    Fill(Ex, Option<Ex>),
    Align(Ex, Option<Ex>),
    Res(Ex),
    Incbin(PathBuf, Option<Ex>, Option<Ex>),
    If(Vec<(Option<Ex>, Rc<Vec<Ln>>)>),
    Rept(Ex, Option<String>, Rc<Vec<Ln>>),
    Call(String, Vec<Ex>),
    Assert(Ex, String),
    Print(Vec<PrintArg>),
    SamePage(bool),
    Virtual(Option<Ex>, Rc<Vec<Ln>>),
    CycStart,
    Wait(Ex),
    Logical(Option<Ex>),
}

#[derive(Debug, Clone)]
enum PrintArg {
    S(String),
    E(Ex),
}

#[derive(Debug, Clone)]
enum OpArg {
    None,
    Acc,
    Imm(Ex),
    Mem(Ex),
    MemX(Ex),
    MemY(Ex),
    Ind(Ex),
    IndX(Ex),
    IndY(Ex),
}

#[derive(Debug, Clone)]
struct Ln {
    file: Rc<str>,
    line: usize,
    text: Rc<str>,
    st: St,
}

struct Macro {
    params: Vec<String>,
    body: Rc<Vec<Ln>>,
}

struct Raw {
    file: Rc<str>,
    dir: PathBuf,
    line: usize,
    text: String,
}

fn strip_comment(s: &str) -> &str {
    let b = s.as_bytes();
    let mut i = 0;
    let mut q = false;
    while i < b.len() {
        if q {
            if b[i] == b'"' {
                q = false;
            }
        } else {
            if b[i] == b'"' {
                q = true;
            } else if b[i] == b'\'' && i + 2 < b.len() && b[i + 2] == b'\'' {
                i += 3;
                continue;
            } else if b[i] == b';' || (b[i] == b'/' && i + 1 < b.len() && b[i + 1] == b'/') {
                return &s[..i];
            }
        }
        i += 1;
    }
    s
}

fn split_args(s: &str) -> Vec<String> {
    let b = s.as_bytes();
    let mut out = vec![];
    let (mut depth, mut q, mut st, mut i) = (0, false, 0, 0);
    while i < b.len() {
        let c = b[i];
        if q {
            if c == b'"' {
                q = false;
            }
        } else if c == b'\'' && i + 2 < b.len() && b[i + 2] == b'\'' {
            i += 3;
            continue;
        } else {
            match c {
                b'"' => q = true,
                b'(' => depth += 1,
                b')' => depth -= 1,
                b',' if depth == 0 => {
                    out.push(s[st..i].trim().to_string());
                    st = i + 1;
                }
                _ => {}
            }
        }
        i += 1;
    }
    let last = s[st..].trim();
    if !last.is_empty() || !out.is_empty() {
        out.push(last.to_string());
    }
    out
}

pub fn ascii_to_screen(c: u8) -> u8 {
    match c {
        b'@' => 0,
        b'a'..=b'z' => c - b'a' + 1,
        b'A'..=b'Z' => c - b'A' + 1,
        b'[' => 27,
        b']' => 29,
        b'_' => 100,
        _ => c & 63,
    }
}

fn parse_string(s: &str) -> Option<String> {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        Some(s[1..s.len() - 1].to_string())
    } else {
        None
    }
}

struct Parser {
    lines: Vec<Raw>,
    pos: usize,
    macros: HashMap<String, Rc<Macro>>,
}

fn load(path: &Path, out: &mut Vec<Raw>, depth: usize) -> R<()> {
    if depth > 20 {
        return Err("include nesting too deep".into());
    }
    let txt = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let fname: Rc<str> = path.file_name().unwrap().to_string_lossy().to_string().into();
    let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    for (n, l) in txt.lines().enumerate() {
        let c = strip_comment(l).trim_end();
        let t = c.trim_start();
        if t.starts_with(".include") {
            let f = parse_string(&t[8..]).ok_or(format!("{}:{}: bad .include", fname, n + 1))?;
            load(&dir.join(f), out, depth + 1)?;
            continue;
        }
        out.push(Raw { file: fname.clone(), dir: dir.clone(), line: n + 1, text: c.to_string() });
    }
    Ok(())
}

fn find_mn(w: &str) -> Option<&'static str> {
    OPS.iter().find(|o| o.0 == w).map(|o| o.0)
}

impl Parser {
    fn err(&self, i: usize, m: String) -> String {
        let r = &self.lines[i.min(self.lines.len() - 1)];
        format!("{}:{}: {}\n    {}", r.file, r.line, m, r.text.trim())
    }

    // parses until one of the given terminators (returned), or EOF
    fn block(&mut self, terms: &[&str]) -> R<(Vec<Ln>, String, String)> {
        let mut out = vec![];
        while self.pos < self.lines.len() {
            let i = self.pos;
            self.pos += 1;
            let text = self.lines[i].text.clone();
            let mut t = text.trim().to_string();
            if t.is_empty() {
                continue;
            }
            let file = self.lines[i].file.clone();
            let line = self.lines[i].line;
            let rtext: Rc<str> = text.as_str().into();
            let mk = |st: St| Ln { file: file.clone(), line, text: rtext.clone(), st };
            // labels
            loop {
                let b = t.as_bytes();
                if b.is_empty() {
                    break;
                }
                if (b[0] == b'-' || b[0] == b'+') && (b.len() == 1 || b[1] == b' ' || b[1] == b'\t') {
                    out.push(mk(St::Anon(b[0] as char)));
                    t = t[1..].trim().to_string();
                    continue;
                }
                if is_id0(b[0]) {
                    let mut j = 1;
                    while j < b.len() && is_id(b[j]) {
                        j += 1;
                    }
                    if j < b.len() && b[j] == b':' && !(j + 1 < b.len() && b[j + 1] == b'=') {
                        let name = t[..j].to_string();
                        let glob = j + 1 < b.len() && b[j + 1] == b':';
                        out.push(mk(St::Label(name, glob)));
                        t = t[j + 1 + glob as usize..].trim().to_string();
                        continue;
                    }
                }
                break;
            }
            if t.is_empty() {
                continue;
            }
            // * = expr
            if t.starts_with('*') {
                let r = t[1..].trim_start();
                if r.starts_with('=') {
                    let e = parse_expr(&r[1..]).map_err(|m| self.err(i, m))?;
                    out.push(mk(St::Org(e)));
                    continue;
                }
            }
            // word
            let wl = t.find(|c: char| c == ' ' || c == '\t' || c == '=').unwrap_or(t.len());
            let word = t[..wl].to_string();
            let rest = t[wl..].trim().to_string();
            // assignment
            if is_id0(word.as_bytes()[0]) || word.ends_with(':') {
                if rest.starts_with(":=") || (word.ends_with(':') && rest.starts_with('=')) {
                    let nm = word.trim_end_matches(':').to_string();
                    let e = parse_expr(rest.trim_start_matches(':').trim_start_matches('=')).map_err(|m| self.err(i, m))?;
                    out.push(mk(St::Assign(nm, e, true)));
                    continue;
                }
                if rest.starts_with('=') && !rest.starts_with("==") {
                    let e = parse_expr(&rest[1..]).map_err(|m| self.err(i, m))?;
                    out.push(mk(St::Assign(word, e, false)));
                    continue;
                }
            }
            if word.starts_with('.') {
                let w = word.to_ascii_lowercase();
                if terms.contains(&w.as_str()) {
                    return Ok((out, w, rest));
                }
                let args = split_args(&rest);
                let pe = |s: &str| parse_expr(s).map_err(|m| self.err(i, m));
                let st = match w.as_str() {
                    ".org" => St::Org(pe(&rest)?),
                    ".byte" | ".byt" | ".db" => {
                        let mut v = vec![];
                        for a in &args {
                            if let Some(s) = parse_string(a) {
                                v.push(Data::S(s.into_bytes()));
                            } else {
                                v.push(Data::E(pe(a)?));
                            }
                        }
                        St::Byte(v)
                    }
                    ".text" | ".scr" => {
                        let mut v = vec![];
                        for a in &args {
                            if let Some(s) = parse_string(a) {
                                let by = s.into_bytes();
                                v.push(Data::S(if w == ".scr" { by.iter().map(|&c| ascii_to_screen(c)).collect() } else { by }));
                            } else {
                                v.push(Data::E(pe(a)?));
                            }
                        }
                        St::Byte(v)
                    }
                    ".word" | ".dw" => {
                        let mut v = vec![];
                        for a in &args {
                            v.push(pe(a)?);
                        }
                        St::Word(v)
                    }
                    ".fill" => St::Fill(pe(args.get(0).map_or("", |s| s))?, args.get(1).map(|a| pe(a)).transpose()?),
                    ".align" => St::Align(pe(args.get(0).map_or("", |s| s))?, args.get(1).map(|a| pe(a)).transpose()?),
                    ".res" => St::Res(pe(&rest)?),
                    ".incbin" => {
                        let f = parse_string(args.get(0).map_or("", |s| s)).ok_or_else(|| self.err(i, "bad .incbin".into()))?;
                        St::Incbin(self.lines[i].dir.join(f), args.get(1).map(|a| pe(a)).transpose()?, args.get(2).map(|a| pe(a)).transpose()?)
                    }
                    ".macro" => {
                        let mut it = rest.splitn(2, |c: char| c == ' ' || c == '\t');
                        let name = it.next().unwrap_or("").to_string();
                        let params: Vec<String> = split_args(it.next().unwrap_or(""));
                        if name.is_empty() {
                            return Err(self.err(i, "macro name missing".into()));
                        }
                        let (body, term, _) = self.block(&[".endm", ".endmacro"])?;
                        if term.is_empty() {
                            return Err(self.err(i, "unterminated .macro".into()));
                        }
                        self.macros.insert(name, Rc::new(Macro { params, body: Rc::new(body) }));
                        continue;
                    }
                    ".rept" => {
                        let cnt = pe(args.get(0).map_or("", |s| s))?;
                        let var = args.get(1).cloned();
                        let (body, term, _) = self.block(&[".endr"])?;
                        if term.is_empty() {
                            return Err(self.err(i, "unterminated .rept".into()));
                        }
                        St::Rept(cnt, var, Rc::new(body))
                    }
                    ".virtual" => {
                        let e = if rest.is_empty() { None } else { Some(pe(&rest)?) };
                        let (body, term, _) = self.block(&[".endv"])?;
                        if term.is_empty() {
                            return Err(self.err(i, "unterminated .virtual".into()));
                        }
                        St::Virtual(e, Rc::new(body))
                    }
                    ".if" => {
                        let mut arms = vec![];
                        let mut cond = Some(pe(&rest)?);
                        loop {
                            let (body, term, r) = self.block(&[".elseif", ".else", ".endif"])?;
                            arms.push((cond.take(), Rc::new(body)));
                            match term.as_str() {
                                ".elseif" => cond = Some(parse_expr(&r).map_err(|m| self.err(self.pos - 1, m))?),
                                ".else" => cond = None,
                                ".endif" => break,
                                _ => return Err(self.err(i, "unterminated .if".into())),
                            }
                        }
                        St::If(arms)
                    }
                    ".assert" => St::Assert(pe(args.get(0).map_or("", |s| s))?, args.get(1).and_then(|s| parse_string(s)).unwrap_or("assertion failed".into())),
                    ".print" => {
                        let mut v = vec![];
                        for a in &args {
                            if let Some(s) = parse_string(a) {
                                v.push(PrintArg::S(s));
                            } else {
                                v.push(PrintArg::E(pe(a)?));
                            }
                        }
                        St::Print(v)
                    }
                    ".samepage" => St::SamePage(true),
                    ".endsamepage" => St::SamePage(false),
                    ".cycstart" => St::CycStart,
                    ".logical" => St::Logical(Some(pe(&rest)?)),
                    ".here" => St::Logical(None),
                    ".wait" => St::Wait(pe(&rest)?),
                    _ => return Err(self.err(i, format!("unknown or misplaced directive {}", w))),
                };
                out.push(mk(st));
                continue;
            }
            // mnemonic
            let lw = word.to_ascii_lowercase();
            let (base, suffix) = if lw.ends_with(".b") || lw.ends_with(".w") { (&lw[..lw.len() - 2], lw.as_bytes()[lw.len() - 1] as char) } else { (&lw[..], ' ') };
            if let Some(mn) = find_mn(base) {
                if !self.macros.contains_key(&word) {
                    let arg = self.operand(&rest).map_err(|m| self.err(i, m))?;
                    out.push(mk(St::Op(mn, arg, suffix)));
                    continue;
                }
            }
            // macro call (must be defined before use)
            if self.macros.contains_key(&word) {
                let mut v = vec![];
                for a in split_args(&rest) {
                    v.push(parse_expr(&a).map_err(|m| self.err(i, m))?);
                }
                out.push(mk(St::Call(word, v)));
                continue;
            }
            return Err(self.err(i, format!("unknown instruction, macro or directive '{}'", word)));
        }
        Ok((out, String::new(), String::new()))
    }

    fn operand(&self, s: &str) -> R<OpArg> {
        let s = s.trim();
        if s.is_empty() {
            return Ok(OpArg::None);
        }
        if s.eq_ignore_ascii_case("a") {
            return Ok(OpArg::Acc);
        }
        if s.starts_with('#') {
            return Ok(OpArg::Imm(parse_expr(&s[1..])?));
        }
        let args = split_args(s);
        let idx = |a: &str| a.trim().to_ascii_lowercase();
        if s.starts_with('(') {
            // find matching paren
            let b = s.as_bytes();
            let mut d = 0;
            let mut close = 0;
            for (i, c) in b.iter().enumerate() {
                if *c == b'(' {
                    d += 1;
                }
                if *c == b')' {
                    d -= 1;
                    if d == 0 {
                        close = i;
                        break;
                    }
                }
            }
            if close > 0 {
                let inner = &s[1..close];
                let after = s[close + 1..].trim();
                let ia = split_args(inner);
                if ia.len() == 2 && idx(&ia[1]) == "x" && after.is_empty() {
                    return Ok(OpArg::IndX(parse_expr(&ia[0])?));
                }
                if after.is_empty() {
                    return Ok(OpArg::Ind(parse_expr(inner)?));
                }
                if after.starts_with(',') && idx(&after[1..]) == "y" {
                    return Ok(OpArg::IndY(parse_expr(inner)?));
                }
            }
        }
        if args.len() == 2 {
            match idx(&args[1]).as_str() {
                "x" => return Ok(OpArg::MemX(parse_expr(&args[0])?)),
                "y" => return Ok(OpArg::MemY(parse_expr(&args[0])?)),
                _ => return Err(format!("bad index register '{}'", args[1])),
            }
        }
        Ok(OpArg::Mem(parse_expr(s)?))
    }
}

// ---------------------------------------------------------------- assembler

#[derive(Clone, Copy)]
struct Sym {
    val: f64,
    pass: usize,
    var: bool,
}

struct Scope {
    path: String,
    last: String,
}

pub struct Output {
    pub mem: Vec<u8>,
    pub used: Vec<bool>,
    pub symbols: Vec<(String, f64)>,
    pub listing: String,
    pub prints: Vec<String>,
}

struct Asm {
    syms: HashMap<String, Sym>,
    scopes: Vec<Scope>,
    pass: usize,
    pc: usize,
    mem: Vec<u8>,
    used: Vec<bool>,
    virt: usize,
    off: i64,
    scope_ctr: usize,
    anon_prev: [Vec<f64>; 2],
    anon_cur: [Vec<f64>; 2],
    changed: bool,
    undefined: Option<String>,
    final_pass: bool,
    listing: String,
    prints: Vec<String>,
    optab: HashMap<(&'static str, M), (u8, u8)>,
    macros: HashMap<String, Rc<Macro>>,
    page: Option<usize>,
    cyc: u64,
    rng: u64,
    files: HashMap<PathBuf, Rc<Vec<u8>>>,
    depth: usize,
}

#[derive(Clone, Copy)]
struct V {
    v: f64,
    fwd: bool,
    undef: bool,
}

fn li(v: f64) -> i64 {
    v.floor() as i64
}

impl Asm {
    fn lookup(&self, name: &str) -> Option<(String, Sym)> {
        for s in self.scopes.iter().rev() {
            let full = if name.starts_with('@') { format!("{}{}{}", s.path, s.last, name) } else { format!("{}{}", s.path, name) };
            if let Some(y) = self.syms.get(&full) {
                if y.var && y.pass != self.pass {
                    continue;
                }
                return Some((full, *y));
            }
        }
        None
    }

    fn eval(&mut self, e: &Ex) -> R<V> {
        Ok(match e {
            Ex::Num(v) => V { v: *v, fwd: false, undef: false },
            Ex::Pc => V { v: self.pc as f64, fwd: false, undef: false },
            Ex::Sym(n) => match self.lookup(n) {
                Some((_, y)) => {
                    if self.final_pass && y.pass + 1 < self.pass {
                        return Err(format!("undefined symbol '{}'", n));
                    }
                    V { v: y.val, fwd: y.pass != self.pass, undef: false }
                }
                None => {
                    if self.final_pass {
                        return Err(format!("undefined symbol '{}'", n));
                    }
                    self.undefined = Some(n.clone());
                    V { v: 0.0, fwd: true, undef: true }
                }
            },
            Ex::Anon(n) => {
                if *n < 0 {
                    let l = &self.anon_cur[0];
                    let k = l.len() as i32 + n;
                    if k < 0 {
                        return Err("no matching '-' label".into());
                    }
                    V { v: l[k as usize], fwd: false, undef: false }
                } else {
                    let k = self.anon_cur[1].len() + *n as usize - 1;
                    match self.anon_prev[1].get(k) {
                        Some(v) => V { v: *v, fwd: true, undef: false },
                        None => {
                            if self.final_pass {
                                return Err("no matching '+' label".into());
                            }
                            self.undefined = Some("+".into());
                            V { v: 0.0, fwd: true, undef: true }
                        }
                    }
                }
            }
            Ex::Un(op, a) => {
                let a = self.eval(a)?;
                let v = match op {
                    '-' => -a.v,
                    '~' => !li(a.v) as f64,
                    '!' => (a.v == 0.0) as i32 as f64,
                    '<' => (li(a.v) & 255) as f64,
                    '>' => ((li(a.v) >> 8) & 255) as f64,
                    _ => unreachable!(),
                };
                V { v, ..a }
            }
            Ex::Tern(c, a, b) => {
                let c = self.eval(c)?;
                let r = if c.v != 0.0 { self.eval(a)? } else { self.eval(b)? };
                V { v: r.v, fwd: r.fwd | c.fwd, undef: r.undef | c.undef }
            }
            Ex::Bin(op, a, b) => {
                let a = self.eval(a)?;
                let b = self.eval(b)?;
                let (x, y) = (a.v, b.v);
                let t = |c: bool| c as i32 as f64;
                let v = match *op {
                    "+" => x + y,
                    "-" => x - y,
                    "*" => x * y,
                    "/" => {
                        if y == 0.0 {
                            if self.final_pass {
                                return Err("division by zero".into());
                            }
                            0.0
                        } else {
                            x / y
                        }
                    }
                    "%" => {
                        if li(y) == 0 {
                            if self.final_pass {
                                return Err("modulo by zero".into());
                            }
                            0.0
                        } else {
                            li(x).rem_euclid(li(y)) as f64
                        }
                    }
                    "&" => (li(x) & li(y)) as f64,
                    "|" => (li(x) | li(y)) as f64,
                    "^" => (li(x) ^ li(y)) as f64,
                    "<<" => (li(x) << (li(y) & 63)) as f64,
                    ">>" => (li(x) >> (li(y) & 63)) as f64,
                    "==" => t(x == y),
                    "!=" => t(x != y),
                    "<" => t(x < y),
                    ">" => t(x > y),
                    "<=" => t(x <= y),
                    ">=" => t(x >= y),
                    "&&" => t(x != 0.0 && y != 0.0),
                    "||" => t(x != 0.0 || y != 0.0),
                    _ => unreachable!(),
                };
                V { v, fwd: a.fwd | b.fwd, undef: a.undef | b.undef }
            }
            Ex::Call(f, args) => {
                if f == "defined" {
                    if let Some(Ex::Sym(n)) = args.get(0) {
                        return Ok(V { v: self.lookup(n).is_some() as i32 as f64, fwd: false, undef: false });
                    }
                    return Err("defined() needs a symbol".into());
                }
                let mut v = vec![];
                let (mut fwd, mut undef) = (false, false);
                for a in args {
                    let r = self.eval(a)?;
                    fwd |= r.fwd;
                    undef |= r.undef;
                    v.push(r.v);
                }
                let need = |n: usize| if v.len() != n { Err(format!("{}() takes {} argument(s)", f, n)) } else { Ok(()) };
                let r = match f.as_str() {
                    "sin" => { need(1)?; v[0].sin() }
                    "cos" => { need(1)?; v[0].cos() }
                    "tan" => { need(1)?; v[0].tan() }
                    "atan2" => { need(2)?; v[0].atan2(v[1]) }
                    "sqrt" => { need(1)?; v[0].max(0.0).sqrt() }
                    "exp" => { need(1)?; v[0].exp() }
                    "log" => { need(1)?; v[0].max(1e-300).ln() }
                    "pow" => { need(2)?; v[0].powf(v[1]) }
                    "abs" => { need(1)?; v[0].abs() }
                    "floor" | "int" => { need(1)?; v[0].floor() }
                    "ceil" => { need(1)?; v[0].ceil() }
                    "round" => { need(1)?; v[0].round() }
                    "min" => { need(2)?; v[0].min(v[1]) }
                    "max" => { need(2)?; v[0].max(v[1]) }
                    "pi" => { need(0)?; std::f64::consts::PI }
                    "rnd" => {
                        need(1)?;
                        self.rng ^= self.rng << 13;
                        self.rng ^= self.rng >> 7;
                        self.rng ^= self.rng << 17;
                        ((self.rng >> 11) as f64 / (1u64 << 53) as f64 * v[0]).floor()
                    }
                    "cyc" => { need(0)?; self.cyc as f64 }
                    _ => return Err(format!("unknown function '{}'", f)),
                };
                V { v: r, fwd, undef }
            }
        })
    }

    fn define(&mut self, name: &str, val: f64, var: bool, root: bool) -> R<()> {
        let full = if var {
            // assign to existing visible variable, else create in this scope
            match self.lookup(name) {
                Some((f, y)) if y.var => f,
                _ => format!("{}{}", self.scopes.last().unwrap().path, name),
            }
        } else if root {
            name.to_string()
        } else {
            let s = self.scopes.last().unwrap();
            if name.starts_with('@') {
                format!("{}{}{}", s.path, s.last, name)
            } else {
                format!("{}{}", s.path, name)
            }
        };
        if let Some(old) = self.syms.get(&full) {
            if !var && old.pass == self.pass {
                return Err(format!("symbol '{}' defined twice", name));
            }
            if !var && old.val != val {
                self.changed = true;
            }
        } else if !var {
            self.changed = true;
        }
        self.syms.insert(full, Sym { val, pass: self.pass, var });
        Ok(())
    }

    fn emit(&mut self, b: u8) -> R<()> {
        if self.pc > 0xffff {
            return Err("program counter beyond $FFFF".into());
        }
        if self.virt == 0 {
            let ph = self.pc as i64 + self.off;
            if !(0..65536).contains(&ph) {
                return Err("output beyond 64K".into());
            }
            let ph = ph as usize;
            if self.used[ph] {
                return Err(format!("overlapping output at ${:04x}", ph));
            }
            self.mem[ph] = b;
            self.used[ph] = true;
        }
        self.pc += 1;
        Ok(())
    }

    fn byte_of(&self, v: V, what: &str) -> R<u8> {
        let i = li(v.v);
        if self.final_pass && !(-128..=255).contains(&i) {
            return Err(format!("{} value {} out of byte range", what, i));
        }
        Ok((i & 255) as u8)
    }

    fn run(&mut self, body: &[Ln]) -> R<()> {
        for l in body {
            let start = self.pc;
            if self.depth == 0 || self.final_pass || true {
                self.exec(l, start).map_err(|m| if m.starts_with('\u{1}') { m } else { format!("\u{1}{}:{}: {}\n    {}", l.file, l.line, m, l.text.trim()) })?;
            }
        }
        Ok(())
    }

    fn list(&mut self, l: &Ln, start: usize, cyc: Option<u8>) {
        if !self.final_pass {
            return;
        }
        let n = self.pc.saturating_sub(start).min(8);
        let mut hex = String::new();
        if self.virt == 0 {
            for i in 0..n {
                let ph = ((start + i) as i64 + self.off) as usize;
                hex.push_str(&format!("{:02x} ", self.mem[ph & 0xffff]));
            }
        }
        let c = cyc.map_or("  ".to_string(), |c| format!("{:2}", c));
        self.listing.push_str(&format!("{:04x}  {:<24} {}  {}:{:<5} {}\n", start, hex, c, l.file, l.line, l.text));
    }

    fn exec(&mut self, l: &Ln, start: usize) -> R<()> {
        match &l.st {
            St::Label(n, glob) => {
                let pc = self.pc as f64;
                self.define(n, pc, false, *glob)?;
                if !n.starts_with('@') {
                    self.scopes.last_mut().unwrap().last = n.clone();
                }
                self.list(l, start, None);
            }
            St::Anon(c) => {
                let k = (*c == '+') as usize;
                let pc = self.pc as f64;
                let i = self.anon_cur[k].len();
                if self.anon_prev[k].get(i) != Some(&pc) {
                    self.changed = true;
                }
                self.anon_cur[k].push(pc);
            }
            St::Assign(n, e, var) => {
                let v = self.eval(e)?;
                if v.undef && !self.final_pass {
                    self.changed = true;
                    if *var {
                        self.define(n, 0.0, true, false)?;
                    }
                    return Ok(());
                }
                if n == "*" {
                    return Err("use '* ='".into());
                }
                self.define(n, v.v, *var, false)?;
            }
            St::Org(e) => {
                let v = self.eval(e)?;
                if v.undef {
                    return Err("origin must be defined before use".into());
                }
                self.pc = li(v.v) as usize;
            }
            St::Op(mn, arg, sfx) => {
                let c = self.op(mn, arg, *sfx)?;
                self.cyc += c as u64;
                if let Some(p) = self.page {
                    if self.final_pass && (start >> 8 != p || (self.pc - 1) >> 8 != p) {
                        return Err(".samepage block crosses a page boundary".into());
                    }
                }
                self.list(l, start, Some(c));
            }
            St::Byte(v) => {
                for d in v {
                    match d {
                        Data::S(s) => {
                            for b in s {
                                self.emit(*b)?;
                            }
                        }
                        Data::E(e) => {
                            let v = self.eval(e)?;
                            let b = self.byte_of(v, ".byte")?;
                            self.emit(b)?;
                        }
                    }
                }
                self.list(l, start, None);
            }
            St::Word(v) => {
                for e in v {
                    let v = self.eval(e)?;
                    let i = li(v.v);
                    self.emit((i & 255) as u8)?;
                    self.emit(((i >> 8) & 255) as u8)?;
                }
                self.list(l, start, None);
            }
            St::Fill(n, val) => {
                let n = self.eval(n)?;
                let b = match val {
                    Some(e) => {
                        let v = self.eval(e)?;
                        self.byte_of(v, ".fill")?
                    }
                    None => 0,
                };
                if n.v < 0.0 {
                    return Err("negative .fill".into());
                }
                for _ in 0..li(n.v) {
                    self.emit(b)?;
                }
                self.list(l, start, None);
            }
            St::Align(n, val) => {
                let n = li(self.eval(n)?.v).max(1) as usize;
                let b = match val {
                    Some(e) => {
                        let v = self.eval(e)?;
                        self.byte_of(v, ".align")?
                    }
                    None => 0,
                };
                while self.pc % n != 0 {
                    self.emit(b)?;
                }
            }
            St::Res(n) => {
                let n = li(self.eval(n)?.v) as usize;
                self.pc += n;
            }
            St::Incbin(f, off, len) => {
                if !self.files.contains_key(f) {
                    let d = std::fs::read(f).map_err(|e| format!("{}: {}", f.display(), e))?;
                    self.files.insert(f.clone(), Rc::new(d));
                }
                let d = self.files[f].clone();
                let o = match off {
                    Some(e) => li(self.eval(e)?.v) as usize,
                    None => 0,
                };
                let n = match len {
                    Some(e) => li(self.eval(e)?.v) as usize,
                    None => d.len().saturating_sub(o),
                };
                if o + n > d.len() {
                    return Err(format!(".incbin range exceeds file size {}", d.len()));
                }
                for i in 0..n {
                    self.emit(d[o + i])?;
                }
                self.list(l, start, None);
            }
            St::If(arms) => {
                for (c, body) in arms {
                    let ok = match c {
                        Some(e) => self.eval(e)?.v != 0.0,
                        None => true,
                    };
                    if ok {
                        let b = body.clone();
                        return self.run(&b);
                    }
                }
            }
            St::Rept(n, var, body) => {
                let c = self.eval(n)?;
                if c.undef && self.final_pass {
                    return Err(".rept count undefined".into());
                }
                let n = li(c.v);
                if n > 100000 {
                    return Err(".rept count too large".into());
                }
                for i in 0..n {
                    self.push_scope();
                    if let Some(v) = var {
                        self.define(v, i as f64, false, false)?;
                    }
                    let b = body.clone();
                    self.run(&b)?;
                    self.scopes.pop();
                }
            }
            St::Virtual(e, body) => {
                let save = self.pc;
                if let Some(e) = e {
                    self.pc = li(self.eval(e)?.v) as usize;
                }
                self.virt += 1;
                let b = body.clone();
                self.run(&b)?;
                self.virt -= 1;
                self.pc = save;
            }
            St::Call(name, args) => {
                let m = self.macros[name].clone();
                if args.len() > m.params.len() {
                    return Err(format!("macro '{}' takes {} argument(s), got {}", name, m.params.len(), args.len()));
                }
                let mut vals = vec![];
                for a in args {
                    vals.push(self.eval(a)?);
                }
                if self.depth > 60 {
                    return Err("macro recursion too deep".into());
                }
                self.push_scope();
                self.depth += 1;
                for (i, p) in m.params.iter().enumerate() {
                    // "name=default" parameters
                    let (pn, def) = match p.find('=') {
                        Some(k) => (p[..k].trim(), Some(p[k + 1..].trim())),
                        None => (p.as_str(), None),
                    };
                    match vals.get(i) {
                        Some(v) if !v.undef => self.define(pn, v.v, false, false)?,
                        Some(_) => {}
                        None => match def {
                            Some(d) => {
                                let e = parse_expr(d)?;
                                let v = self.eval(&e)?;
                                self.define(pn, v.v, false, false)?
                            }
                            None => return Err(format!("macro '{}': missing argument '{}'", name, pn)),
                        },
                    }
                }
                self.run(&m.body)?;
                self.depth -= 1;
                self.scopes.pop();
            }
            St::Assert(e, msg) => {
                if self.final_pass {
                    let v = self.eval(e)?;
                    if v.v == 0.0 {
                        return Err(msg.clone());
                    }
                }
            }
            St::Print(args) => {
                if self.final_pass {
                    let mut s = String::new();
                    for a in args {
                        match a {
                            PrintArg::S(t) => s.push_str(t),
                            PrintArg::E(e) => {
                                let v = self.eval(e)?.v;
                                if v.fract() == 0.0 {
                                    s.push_str(&format!("{} (${:x})", v, v as i64));
                                } else {
                                    s.push_str(&format!("{}", v));
                                }
                            }
                        }
                    }
                    self.prints.push(s);
                }
            }
            St::SamePage(on) => {
                self.page = if *on { Some(self.pc >> 8) } else { None };
            }
            St::CycStart => self.cyc = 0,
            St::Logical(e) => {
                let ph = self.pc as i64 + self.off;
                match e {
                    Some(e) => {
                        let v = li(self.eval(e)?.v);
                        self.off = ph - v;
                        self.pc = v as usize;
                    }
                    None => {
                        self.off = 0;
                        self.pc = ph as usize;
                    }
                }
            }
            St::Wait(e) => {
                let mut n = li(self.eval(e)?.v);
                if n < 0 || n == 1 {
                    if self.final_pass {
                        return Err(format!("cannot wait {} cycles", n));
                    }
                    n = 0;
                }
                self.cyc += n as u64;
                if n % 2 == 1 {
                    self.emit(0x24)?; // bit $ea
                    self.emit(0xea)?;
                    n -= 3;
                }
                while n > 0 {
                    self.emit(0xea)?;
                    n -= 2;
                }
                self.list(l, start, None);
            }
        }
        Ok(())
    }

    fn push_scope(&mut self) {
        self.scope_ctr += 1;
        let p = format!("{}#{}#", self.scopes.last().unwrap().path, self.scope_ctr);
        self.scopes.push(Scope { path: p, last: String::new() });
    }

    fn op(&mut self, mn: &'static str, arg: &OpArg, sfx: char) -> R<u8> {
        let get = |s: &Asm, m: M| s.optab.get(&(mn, m)).copied();
        let bad = || Err(format!("addressing mode not available for {}", mn));
        // one-byte / two-byte / three-byte choices
        let (e, zm, am) = match arg {
            OpArg::None => {
                if let Some((o, c)) = get(self, M::Imp).or(get(self, M::Acc)) {
                    self.emit(o)?;
                    return Ok(c);
                }
                return bad();
            }
            OpArg::Acc => {
                if let Some((o, c)) = get(self, M::Acc) {
                    self.emit(o)?;
                    return Ok(c);
                }
                return bad();
            }
            OpArg::Imm(e) => {
                if let Some((o, c)) = get(self, M::Imm) {
                    let v = self.eval(e)?;
                    let b = self.byte_of(v, "immediate")?;
                    self.emit(o)?;
                    self.emit(b)?;
                    return Ok(c);
                }
                return bad();
            }
            OpArg::Mem(e) => {
                if is_branch(mn) {
                    let v = self.eval(e)?;
                    let (o, c) = get(self, M::Rel).unwrap();
                    let d = li(v.v) - (self.pc as i64 + 2);
                    if self.final_pass && !(-128..=127).contains(&d) {
                        return Err(format!("branch out of range ({} bytes)", d));
                    }
                    if self.final_pass && self.page.is_some() && (li(v.v) >> 8) != (self.pc as i64 + 2) >> 8 {
                        return Err("branch crosses a page inside .samepage".into());
                    }
                    self.emit(o)?;
                    self.emit((d & 255) as u8)?;
                    return Ok(c);
                }
                (e, M::Zp, M::Abs)
            }
            OpArg::MemX(e) => (e, M::Zpx, M::Abx),
            OpArg::MemY(e) => (e, M::Zpy, M::Aby),
            OpArg::Ind(e) => {
                if get(self, M::Ind).is_some() {
                    (e, M::Ind, M::Ind)
                } else {
                    (e, M::Zp, M::Abs)
                }
            }
            OpArg::IndX(e) => (e, M::Izx, M::Izx),
            OpArg::IndY(e) => (e, M::Izy, M::Izy),
        };
        let v = self.eval(e)?;
        let i = li(v.v);
        if zm == M::Izx || zm == M::Izy {
            let (o, c) = match get(self, zm) {
                Some(x) => x,
                None => return bad(),
            };
            if self.final_pass && !(0..=255).contains(&i) {
                return Err(format!("indirect operand ${:x} is not in zero page", i));
            }
            self.emit(o)?;
            self.emit((i & 255) as u8)?;
            return Ok(c);
        }
        if self.final_pass && !(-128..=0xffff).contains(&i) {
            return Err(format!("address {} out of range", i));
        }
        let zp = get(self, zm);
        let ab = get(self, am);
        let use_zp = zm != M::Ind
            && zp.is_some()
            && match sfx {
                'b' => true,
                'w' => false,
                _ => ab.is_none() || (!v.fwd && !v.undef && (0..=255).contains(&i)),
            };
        if use_zp {
            let (o, c) = zp.unwrap();
            if self.final_pass && !(0..=255).contains(&i) {
                return Err(format!("operand ${:x} is not in zero page", i));
            }
            self.emit(o)?;
            self.emit((i & 255) as u8)?;
            return Ok(c);
        }
        match ab {
            Some((o, c)) => {
                self.emit(o)?;
                self.emit((i & 255) as u8)?;
                self.emit(((i >> 8) & 255) as u8)?;
                Ok(c)
            }
            None => bad(),
        }
    }
}

pub fn assemble(path: &Path, defs: &[(String, f64)]) -> R<Output> {
    let mut lines = vec![];
    load(path, &mut lines, 0)?;
    if lines.is_empty() {
        return Err("empty source".into());
    }
    let mut ps = Parser { lines, pos: 0, macros: HashMap::new() };
    let (prog, _, _) = ps.block(&[])?;
    let mut optab = HashMap::new();
    for (mn, m, o, c) in OPS {
        optab.insert((*mn, *m), (*o, *c));
    }
    let mut a = Asm {
        syms: HashMap::new(),
        scopes: vec![],
        pass: 0,
        pc: 0,
        mem: vec![0; 65536],
        used: vec![false; 65536],
        virt: 0,
        off: 0,
        scope_ctr: 0,
        anon_prev: [vec![], vec![]],
        anon_cur: [vec![], vec![]],
        changed: true,
        undefined: None,
        final_pass: false,
        listing: String::new(),
        prints: vec![],
        optab,
        macros: ps.macros,
        page: None,
        cyc: 0,
        rng: 0,
        files: HashMap::new(),
        depth: 0,
    };
    let mut stable = false;
    for pass in 1..=40 {
        a.pass = pass;
        a.pc = 0x1000;
        a.mem.iter_mut().for_each(|b| *b = 0);
        a.used.iter_mut().for_each(|b| *b = false);
        a.scope_ctr = 0;
        a.scopes = vec![Scope { path: String::new(), last: String::new() }];
        a.anon_prev = std::mem::take(&mut a.anon_cur);
        a.changed = false;
        a.undefined = None;
        a.listing.clear();
        a.prints.clear();
        a.page = None;
        a.cyc = 0;
        a.rng = 0x9e3779b97f4a7c15;
        a.virt = 0;
        a.off = 0;
        a.depth = 0;
        a.final_pass = stable;
        for (n, v) in defs {
            a.syms.insert(n.clone(), Sym { val: *v, pass, var: false });
        }
        a.run(&prog).map_err(|m| m.trim_start_matches('\u{1}').to_string())?;
        if a.final_pass {
            if a.changed {
                stable = false;
                continue;
            }
            let mut symbols: Vec<(String, f64)> = a.syms.iter().filter(|(k, y)| !k.contains('#') && !y.var && y.pass == pass).map(|(k, y)| (k.clone(), y.val)).collect();
            symbols.sort_by(|x, y| x.1.partial_cmp(&y.1).unwrap().then(x.0.cmp(&y.0)));
            return Ok(Output { mem: a.mem, used: a.used, symbols, listing: a.listing, prints: a.prints });
        }
        if !a.changed || pass > 12 {
            stable = true;
        }
    }
    Err("assembly did not converge".into())
}
