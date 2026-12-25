// Score compiler for tune.asm:  gen.rs -> data/tune.inc   (run from the project directory)
//
// Score language: tokens separated by blanks, NAME.ROWS (16 rows = 1 bar)
//   D4.6   note            ~D4.6  same without a new attack (legato)      r.4 rest     -.4 hold on
//   b f    bass root / second bass tone of the current chord    o0 root one octave up
//   c2-c7  chord tones, low to high                              o2-o7 one octave up
//   @XX    instrument       %n  filter program       |  bar line (checked)
// Options:  gen score = print the readable score    gen check = harmony report
use std::collections::HashMap;
use std::fmt::Write;

const BASE: i32 = 28; // MIDI note of table entry 0 (E1 = 41.2 Hz)
const TOP: i32 = 72; // C5 = 523 Hz, the absolute upper limit

fn midi(s: &str) -> Option<i32> {
    let b = s.as_bytes();
    let base = match b.first()? {
        b'C' => 0, b'D' => 2, b'E' => 4, b'F' => 5, b'G' => 7, b'A' => 9, b'B' => 11,
        _ => return None,
    };
    let (acc, r) = match b.get(1)? { b'#' => (1, &s[2..]), b'b' => (-1, &s[2..]), _ => (0, &s[1..]) };
    Some(base + acc + 12 * (r.parse::<i32>().ok()? + 1))
}
fn name(m: i32) -> String {
    let n = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
    format!("{}{}", n[(m % 12) as usize], m / 12 - 1)
}

// name, attack/decay, sustain/release, waveform, gate frames (0 = whole note), drum head, vibrato delay, glide (1 fast 2 slow)
struct Ins(&'static str, u8, u8, u8, u8, u8, u8, u8);
const INS: &[Ins] = &[
    Ins("DR", 0xCA, 0xAB, 0x21, 0, 0, 0, 0),   // drone
    Ins("SP", 0x68, 0x49, 0x41, 7, 0, 0, 0),   // soft pulse of the intro
    Ins("BS", 0x39, 0x97, 0x41, 0, 0, 0, 0),   // sustained bass
    Ins("BA", 0x28, 0x66, 0x41, 7, 0, 0, 0),   // short bass
    Ins("BK", 0x19, 0x86, 0x41, 14, 1, 0, 0),  // kick drum that turns into a bass note
    Ins("KK", 0x18, 0x36, 0x11, 8, 1, 0, 0),   // kick drum
    Ins("TM", 0x18, 0x07, 0x11, 8, 0, 0, 0),   // low tom
    Ins("AR", 0x37, 0x49, 0x41, 4, 0, 0, 0),   // broken chord
    Ins("AS", 0x57, 0x29, 0x41, 2, 0, 0, 0),   // broken chord, soft
    Ins("AQ", 0x77, 0x28, 0x41, 2, 0, 0, 0),   // broken chord in sixteenths, softest
    Ins("CH", 0x38, 0x77, 0x41, 7, 0, 0, 0),   // chord stab
    Ins("PD", 0xA9, 0x5A, 0x41, 0, 0, 0, 0),   // pad
    Ins("BP", 0x89, 0xAA, 0x21, 0, 0, 0, 0),   // bass pad
    Ins("BR", 0x45, 0x05, 0x81, 1, 0, 0, 0),   // brush
    Ins("LD", 0x4A, 0xA9, 0x41, 0, 0, 16, 1),  // lead
    Ins("LH", 0x4A, 0x79, 0x41, 0, 0, 18, 1),  // second lead
    Ins("LC", 0x6A, 0xA9, 0x41, 0, 0, 18, 2),  // low lead (cello)
    Ins("LV", 0x6A, 0xA9, 0x41, 0, 0, 20, 2),  // long soaring lead
    Ins("LP", 0x38, 0x88, 0x41, 10, 0, 0, 0),   // lead, plucked
    Ins("LS", 0x5A, 0xDA, 0x11, 0, 0, 18, 2),  // soft lead (flute)
    Ins("LE", 0x69, 0x8A, 0x11, 0, 0, 20, 2),  // distant lead
];

// drum attack lists: waveform, pitch (high byte, 15 Hz units); 0 ends
const HEADS: &[(u8, u8)] = &[(0, 0), (0x11, 8), (0x11, 7), (0x11, 5), (0x11, 4), (0x11, 3), (0, 0)];

// filter programs: target, speed (1/256 per frame, 0 = at once), depth of the slow sine (0:127 1:63 2:31 3:15 7:none)
const FILT: &[(u8, u8, u8)] = &[
    (30, 0, 3),    // 0 intro
    (110, 60, 3),  // 1 intro opens
    (150, 90, 2),  // 2 title
    (130, 200, 2), // 3 vectors
    (180, 60, 2),  // 4 opening
    (100, 220, 1), // 5 tunnel
    (165, 180, 2), // 6 twister
    (90, 120, 2),  // 7 dot cloud
    (190, 30, 2),  // 8 slow opening to the climax
    (200, 200, 2), // 9 climax
    (180, 80, 2),  // 10 voxel
    (140, 60, 2),  // 11 finale
];

// chords: bass root, second bass tone, six tones from low to high
const CHORDS: &[(&str, &str)] = &[
    ("Dm7", "D2 A1 A2 D3 F3 A3 C4 F4"),
    ("Bbj", "Bb1 F2 Bb2 D3 F3 A3 D4 F4"),
    ("Bb", "Bb1 F2 Bb2 D3 F3 Bb3 D4 F4"),
    ("Gm7", "G1 D2 Bb2 D3 G3 Bb3 D4 F4"),
    ("Gm9", "G1 D2 Bb2 D3 G3 A3 D4 F4"),
    ("C", "C2 G1 C3 E3 G3 C4 D4 E4"),
    ("C7s", "C2 G1 Bb2 D3 G3 Bb3 C4 F4"),
    ("C7", "C2 G1 Bb2 E3 G3 Bb3 C4 E4"),
    ("F", "F1 C2 C3 F3 G3 A3 C4 F4"),
    ("Fj", "F1 C2 C3 E3 A3 C4 E4 G4"),
    ("F7", "F1 C2 C3 Eb3 F3 A3 C4 Eb4"),
    ("Am7", "A1 E2 C3 E3 G3 A3 C4 E4"),
    ("A7s", "A1 E2 A2 D3 E3 G3 D4 E4"),
    ("A7", "A1 E2 A2 C#3 E3 G3 C#4 E4"),
    ("Ebj", "Eb2 Bb1 Bb2 Eb3 G3 Bb3 D4 G4"),
    ("Cm7", "C2 G1 Bb2 Eb3 G3 Bb3 C4 Eb4"),
    ("D7s", "D2 A1 A2 D3 G3 A3 C4 D4"),
    ("D7", "D2 A1 A2 D3 F#3 A3 C4 D4"),
    ("G7", "G1 D2 B2 D3 F3 B3 D4 F4"),
    ("Em5", "E2 Bb1 Bb2 E3 G3 Bb3 D4 E4"),
];

const PATS: &[(&str, &str)] = &[
    // ------------------------------------------------ chord track
    ("H.in", "%0 Dm7.32 %1 Dm7.24 A7.8"),
    ("H.th", "%2 Dm7.16 Bbj.16 Gm7.16 C.16 F.16 Am7.16 Bbj.16 A7s.8 A7.8"),
    ("H.ve", "%3 Dm7.16 Am7.16 Bbj.16 C.16"),
    ("H.v3", "%4 Gm7.16 Dm7.16 Bbj.16 C.8 D7.8"),
    ("H.tu", "%5 Gm9.32 Ebj.32 Cm7.32 %4 D7s.16 D7.16 Gm9.16 Ebj.16 Em5.16 A7.16"),
    ("H.tw", "%6 Dm7.16 G7.16 C.16 F.16 Bb.16 Em5.16 A7.16 Dm7.16 Gm7.16 C.16 F.16 F7.16"),
    ("H.do", "%7 Bbj.32 Am7.32 Gm7.32 %8 Fj.32 Ebj.32 A7s.16 A7.16"),
    ("H.c1", "%9 Dm7.16 Bbj.16 Gm7.16 C.16 F.16 Am7.16 Bbj.16 A7s.8 A7.8"),
    ("H.c2", "Dm7.16 Bbj.16 Gm7.16 C.16 F.16 Am7.16 Bbj.16 C7s.16"),
    ("H.vx", "%10 Bbj.16 C.16 Am7.16 Dm7.16 Gm7.16 C.16 F.16 A7s.8 A7.8 Bb.16 C.16 Am7.16 Dm7.16 Gm7.16 C.16 F.16 C7s.16"),
    ("H.fa", "%11 F.16 Dm7.16 Bbj.16 C7s.8 C.8 F.16 Am7.16 Gm7.16 C7s.8 C7.8"),
    ("H.fb", "Bbj.16 C.16 Am7.16 Dm7.16 Gm7.16 C7.16 F.16 C7s.8 C7.8"),
    // ------------------------------------------------ voice 1: bass and drums
    ("B.in", "@DR D2.64"),
    ("B.t1", "@BS b.12 @BA f.2 b.2"),
    ("B.t2", "@BK b.6 @BA b.2 @BK b.4 @BA f.2 b.2"),
    ("B.t3", "@BK b.4 @BA b.4 @TM A2.2 G2.2 E2.4"),
    ("B.v1", "@BK b.2 @BA b.2 @KK b.2 @BA b.1 b.1 @BK b.2 @BA b.2 @KK b.2 @BA o0.2"),
    ("B.va", "@BK b.2 @BA b.2 @KK b.2 @BA b.2 @BK b.2 @BA b.1 b.1 @KK b.2 @BA f.1 o0.1"),
    ("B.v2", "@BK b.2 @BA b.2 @KK b.2 @BA b.2 @TM D3.2 C3.2 A2.2 F#2.2"),
    ("B.u1", "@BK b.2 @BA b.1 b.1 @KK b.2 @BA o0.2 @BK b.2 @BA b.1 b.1 @KK b.2 @BA f.2"),
    ("B.u2", "@BK b.2 @BA b.1 b.1 @KK b.2 @BA o0.2 @TM A2.2 G2.2 E2.2 C#2.2"),
    ("B.w1", "@BK b.3 @BA o0.3 b.2 @KK b.3 @BA b.1 o0.2 f.2"),
    ("B.wa", "@BK b.3 @BA o0.3 b.2 @KK f.3 @BA f.3 o0.2"),
    ("B.w2", "@BK b.3 @BA o0.3 b.2 @TM C3.2 A2.2 F2.2 C2.2"),
    ("B.d1", "@BP b.32"),
    ("B.d2", "@BP b.16"),
    ("B.d3", "@BP b.8 @TM A2.4 G2.2 E2.2"),
    ("B.c1", "@BK b.2 @BA b.2 @KK b.2 @BA o0.2 @BK b.2 @BA b.2 @KK b.2 @BA f.2"),
    ("B.c2", "@BK b.2 @BA b.2 @KK b.2 @BA o0.2 @TM A2.2 A2.2 G2.2 E2.2"),
    ("B.c3", "@BK b.2 @BA b.2 @KK b.2 @BA o0.2 @TM C3.2 G2.2 F2.2 C2.2"),
    ("B.x1", "@BK b.2 @BA f.2 o0.2 f.2 @BK b.2 @BA f.2 o0.2 f.2"),
    ("B.x2", "@BK b.2 @BA f.2 o0.2 f.2 @TM C3.4 G2.4"),
    ("B.f1", "@BP b.10 b.2 f.4"),
    ("B.f2", "@BK b.6 @BA b.2 @BK f.4 @BA b.4"),
    // ------------------------------------------------ voice 2: chords
    ("C.in", "@SP r.16 | A2.8 A2.8 | A2.4 D3.4 A2.4 D3.4 | A2.2 D3.2 F3.2 D3.2 A2.2 C#3.2 E3.2 C#3.2"),
    ("C.t1", "@AR c2.2 @AS c4.2 c5.2 c6.2 @AR c7.2 @AS c6.2 c5.2 c4.2"),
    ("C.t2", "@AR c3.2 @AS c5.2 c6.2 c5.2 @AR c4.2 @AS c6.2 c7.2 c6.2"),
    ("C.v1", "r.2 @CH c5.2 @BR C4.2 @CH c5.2 r.2 c6.2 @BR C4.2 @CH c4.2"),
    ("C.va", "r.2 @CH c5.2 @BR C4.2 @CH c5.1 c6.1 r.2 c7.2 @BR C4.2 @CH c6.1 c5.1"),
    ("C.v2", "r.2 @CH c5.2 @BR C4.2 @CH c5.2 r.8"),
    ("C.u1", "@AR c2.1 @AQ c4.1 c3.1 @AR c5.1 @AQ c4.1 c6.1 @AR c3.1 @AQ c5.1 @AR c2.1 @AQ c4.1 c3.1 @AR c6.1 @AQ c4.1 c5.1 @AR c3.1 @AQ c4.1"),
    ("C.u2", "@AR c4.1 @AQ c3.1 c5.1 @AR c4.1 @AQ c6.1 c5.1 @AR c7.1 @AQ c5.1 c6.1 @AR c4.1 @AQ c5.1 c3.1 @AR c6.1 @AQ c4.1 @AR c5.1 @AQ c3.1"),
    ("C.w1", "r.2 @CH c5.2 @BR C4.2 @CH c6.3 c4.1 r.2 @BR C4.2 @CH c5.2"),
    ("C.wa", "r.2 @CH c5.2 @BR C4.2 @CH c6.2 @AR c4.2 c5.2 c6.2 c7.2"),
    ("C.w2", "r.2 @CH c5.2 @BR C4.2 @CH c6.2 r.8"),
    ("C.d1", "@PD c4.16 c6.16 "),
    ("C.d2", "@PD c5.16 c3.16 "),
    ("C.d3", "@PD c5.16 c3.8 @AS c4.2 c5.2 c6.2 c5.2"),
    ("C.c1", "@AR c3.1 @AQ c5.1 c6.1 c5.1 @AR c7.1 @AQ c6.1 c5.1 c6.1 @AR c4.1 @AQ c6.1 c5.1 c6.1 @AR c7.1 @AQ c5.1 c6.1 c4.1"),
    ("C.c2", "@AR c7.1 @AQ c6.1 c5.1 @AR c7.1 @AQ c6.1 c5.1 @AR c6.1 @AQ c5.1 c4.1 @AR c6.1 @AQ c5.1 c4.1 @AR c5.1 @AQ c4.1 c5.1 c6.1"),
    ("C.c3", "@LH F4.6 ~E4.6 ~D4.2 ~E4.2 | ~C4.10 ~A3.2 ~G3.2 ~C4.2 | D4.6 ~F4.6 ~E4.2 ~D4.2 | ~C4.8 ~D4.4 ~Bb3.4"),
    ("C.x1", "@AR c3.3 c5.3 @AS c6.2 @AR c4.3 c6.3 @AS c7.2"),
    ("C.x2", "@LH D3.4 ~F3.4 ~D4.4 ~C4.4 | C4.4 ~E4.4 ~D4.4 ~E4.4 | A3.4 ~C4.4 ~E4.4 ~C4.4 | D4.4 ~C4.4 ~D4.4 ~F4.4 | \
              G4.4 ~F4.4 ~D4.4 ~F4.4 | E4.4 ~D4.4 ~C4.4 ~G3.4 | A3.4 ~C4.4 ~A3.4 ~F3.4 | Bb3.4 ~D4.4 ~Bb3.4 ~G3.4"),
    ("C.f1", "@AR c3.2 @AQ c5.2 c6.2 @AS c7.2 @AQ c6.2 c5.2 @AS c7.2 @AQ c6.2"),
    ("C.f2", "@AR c3.3 c5.3 c6.2 c4.3 c7.3 c6.2"),
    ("C.f4", "@AR c3.2 @AQ c5.2 c6.2 @AS c5.2 c4.2 @AQ c6.2 @AS c7.2 @AQ c6.2"),
    ("C.f3", "@LH F3.8 ~A3.8 | ~G3.16 | ~E3.8 ~C4.8 | ~A3.16 | G3.8 ~Bb3.8 | ~Bb3.8 ~G3.8 | ~F3.16 | ~D3.8 ~E3.8"),
    // ------------------------------------------------ voice 3: melody
    ("M.in", "r.32 | @LE D3.6 ~A3.10 | ~G3.8 ~E3.8"),
    ("M.th", "@LD D4.6 ~A4.8 ~G4.2 | F4.6 ~E4.2 ~D4.6 ~C4.2 | Bb3.6 ~D4.4 ~F4.4 ~G4.2 | ~E4.12 C4.2 ~D4.2 | \
              C4.6 ~G4.8 ~F4.2 | E4.6 ~D4.2 ~C4.6 ~A3.2 | D4.6 ~F4.4 ~A4.4 ~G4.2 | ~E4.4 ~D4.4 ~C#4.8"),
    ("M.v0", "r.2 @CH c7.2 r.2 c7.2 r.2 c7.2 r.2 c6.2"),
    ("M.v1", "r.2 @LD A3.2 ~D4.2 ~F4.4 ~E4.2 ~D4.4 | ~E4.6 ~C4.2 ~A3.4 r.4 | r.2 D4.2 ~F4.2 ~A4.4 ~G4.2 ~F4.4 | ~G4.6 ~E4.2 ~C4.4 r.4"),
    ("M.v2", "r.2 @LD D4.2 ~G4.2 ~Bb4.4 ~A4.2 ~G4.4 | ~A4.6 ~F4.2 ~D4.4 r.4 | r.2 D4.2 ~F4.2 ~A4.4 ~G4.2 ~F4.4 | ~E4.8 ~F#4.8"),
    ("M.u1", "@AS c6.3 c5.3 c7.3 c6.3 c5.2 c4.2"),
    ("M.u2", "@LD Eb4.16 | ~G4.12 ~F4.4 | ~G4.16 | ~F#4.12 ~D4.4 | G4.12 ~D4.4 | ~G4.8 ~F4.8 | ~E4.8 ~D4.4 ~Bb3.4 | ~A3.8 C#4.4 ~E4.4"),
    ("M.w1", "@LP D4.3 F4.3 A4.2 G4.3 F4.3 E4.2 | D4.3 F4.3 D4.2 B3.6 r.2 | C4.3 E4.3 G4.2 F4.3 E4.3 D4.2 | C4.3 A3.3 C4.2 F4.6 r.2 | \
              Bb3.3 D4.3 F4.2 E4.3 D4.3 C4.2 | Bb3.3 D4.3 E4.2 G4.6 r.2 | E4.3 C#4.3 E4.2 A4.4 G4.2 E4.2 | F4.3 D4.3 A3.2 D4.6 r.2 | \
              D4.3 G4.3 F4.2 D4.3 Bb3.3 D4.2 | E4.3 G4.3 E4.2 C4.6 r.2 | A3.3 C4.3 F4.2 A4.6 G4.2 | F4.6 Eb4.2 C4.2 A3.2 @LD C4.4"),
    ("M.d1", "r.8 @LS F4.8 | ~D4.12 @LE D4.4 | r.8 @LS E4.8 | ~C4.12 @LE C4.4 | r.8 @LS D4.8 | ~Bb3.12 @LE Bb3.4 | r.8 @LS C4.4 ~E4.4 | ~A3.12 @LE A3.4 | \
              r.8 @LS Bb3.4 ~D4.4 | ~G4.16 | ~G4.8 ~E4.8 | ~C#4.8 r.4 A3.4"),
    ("M.c2", "D4.6 ~A4.6 ~G4.2 ~A4.2 | F4.6 ~E4.2 ~D4.4 ~F4.4 | G4.6 ~Bb4.6 ~A4.2 ~G4.2 | ~G4.6 ~E4.6 ~C4.2 ~E4.2 | \
              A4.6 ~G4.6 ~F4.2 ~G4.2 | ~E4.10 C4.2 ~D4.2 ~E4.2 | F4.6 ~A4.6 ~G4.2 ~F4.2 | ~G4.8 ~F4.4 ~G4.4"),
    ("M.x1", "@LV A4.12 ~F4.4 | ~G4.12 ~E4.4 | C4.4 ~E4.4 ~G4.8 | ~F4.12 ~D4.4 | Bb3.4 ~D4.4 ~F4.8 | ~E4.8 ~G4.8 | ~A4.16 | G4.8 ~E4.4 ~C#4.4 | \
              D4.4 ~F4.4 ~Bb4.8 | ~G4.12 ~C4.4 | E4.4 ~G4.4 ~A4.8 | ~F4.8 ~A4.8 | ~Bb4.12 ~A4.4 | ~G4.8 ~E4.8 | ~F4.16 | -.8 r.8"),
    ("M.f1", "@LC F3.6 ~C4.8 ~Bb3.2 | ~A3.6 ~G3.2 ~F3.8 | D3.6 ~F3.4 ~A3.4 ~G3.2 | -.12 E3.4 | \
              F3.6 ~C4.8 ~D4.2 | ~E4.6 ~D4.2 ~C4.8 | Bb3.6 ~D4.4 ~C4.4 ~Bb3.2 | ~C4.4 ~Bb3.4 ~G3.8"),
    ("M.f2", "F3.4 A3.2 ~C4.8 ~Bb3.2 | ~A3.6 ~C4.2 ~F4.8 | ~D4.6 ~C4.2 ~A3.4 ~F3.4 | ~G3.12 r.4 | \
              C4.6 ~F4.8 ~G4.2 | ~E4.6 ~D4.2 ~C4.8 | Bb3.6 ~D4.6 ~F4.4 | -.8 ~E4.8"),
    ("M.f4", "@LC A3.6 ~C4.6 ~Bb3.2 ~A3.2 | ~F3.6 ~G3.2 ~A3.8 | D4.6 ~C4.2 ~A3.8 | ~G3.8 ~E3.4 G3.4 | \
              ~A3.6 ~C4.6 ~F4.4 | ~E4.8 ~C4.8 | D4.6 ~C4.2 ~Bb3.8 | ~C4.8 ~Bb3.4 ~G3.4"),
    ("M.f3", "D4.12 ~F4.4 | ~E4.12 ~C4.4 | C4.4 ~E4.4 ~G4.8 | ~F4.12 ~D4.4 | Bb3.4 ~D4.4 ~F4.8 | ~E4.6 ~D4.2 ~C4.8 | ~A3.16 | ~G3.8 r.8"),
];

// order lists; "[" marks the loop point (bar 92)
const TRACKS: [&str; 4] = [
    "B.in B.t1*4 B.t2*3 B.t3 B.v1*3 B.va B.v1*3 B.va B.v1*3 B.v2 B.u1*11 B.u2 B.w1*3 B.wa B.w1*3 B.wa B.w1*3 B.w2 B.d1*5 B.d2 B.d3 B.c1*7 B.c2 B.c1*7 B.c3 B.x1*15 B.x2 \
     [ B.f1*8 B.f2*8 B.f1*8 B.f2*8",
    "C.in C.t1*4 C.t2*4 C.v1*4 C.v1 C.va C.v1 C.va C.v1 C.va C.v1 C.v2 C.u1*8 C.u2*4 C.w1 C.wa C.w1 C.wa C.w1 C.wa C.w1 C.wa C.w1 C.wa C.w1 C.w2 C.d1*2 C.d2*2 C.d1 C.d3 C.c1*8 C.c2*4 C.c3 C.x1*8 C.x2 [ C.f1*8 C.f2*8 C.f3 C.f4*8",
    "M.in M.th M.v0*4 M.v1 M.v2 M.u1*4 M.u2 M.w1 M.d1 M.th M.c2 M.x1 [ M.f1 M.f2 M.f3 M.f4",
    "H.in H.th H.ve*2 H.v3 H.tu H.tw H.do H.c1 H.c2 H.vx [ H.fa*2 H.fb H.fa",
];
const SECTIONS: &[(usize, &str)] = &[(0, "intro"), (4, "title"), (12, "vectors"), (24, "tunnel"), (36, "twister"), (48, "dots"), (60, "ball"), (76, "voxel"), (92, "finale")];
const BARS: usize = 124;

#[derive(Clone)]
struct Ev { row: usize, len: usize, kind: u8, note: i32, ins: usize, leg: bool } // kind 0 note 1 rest 2 hold

fn die(s: String) -> ! {
    eprintln!("gen: {}", s);
    std::process::exit(1)
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    let chords: Vec<Vec<i32>> = CHORDS.iter().map(|(n, t)| {
        let v: Vec<i32> = t.split_whitespace().map(|x| midi(x).unwrap_or_else(|| die(format!("chord {}", n)))).collect();
        if v.len() != 8 || v[0] < BASE || v[0] > 48 || v[1] < BASE || v[1] > 48 || v[2..].windows(2).any(|w| w[0] >= w[1]) || v[2] < 45 || v[7] > 70 {
            die(format!("chord {} out of range", n));
        }
        v
    }).collect();
    let chord_no = |s: &str| CHORDS.iter().position(|c| c.0 == s);
    let ins_no = |s: &str| INS.iter().position(|c| c.0 == s).unwrap_or_else(|| die(format!("instrument {}", s)));
    for f in FILT {
        if f.0 as usize + (255usize >> (f.2 + 1)) > 255 { die(format!("filter program {:?} too high", f)); }
    }

    // ---- patterns -> bytes
    let mut bytes: Vec<Vec<u8>> = vec![vec![0xff]];
    let mut index: HashMap<&str, (usize, usize)> = HashMap::new(); // name -> pattern number, rows
    for (pn, txt) in PATS {
        let mut b = vec![];
        let (mut rows, mut dur) = (0usize, 0usize);
        for t in txt.split_whitespace() {
            if t == "|" {
                if rows % 16 != 0 { die(format!("{}: bar line at row {}", pn, rows)); }
                continue;
            }
            if let Some(i) = t.strip_prefix('@') { b.push(0xc0 + ins_no(i) as u8); continue; }
            if let Some(i) = t.strip_prefix('%') { b.push(0xe0 + i.parse::<u8>().unwrap()); continue; }
            let (n, d) = t.rsplit_once('.').unwrap_or_else(|| die(format!("{}: {}", pn, t)));
            let d: usize = d.parse().unwrap_or_else(|_| die(format!("{}: {}", pn, t)));
            if d == 0 || d > 64 { die(format!("{}: {}", pn, t)); }
            if d != dur { b.push(0x7f + d as u8); dur = d; }
            rows += d;
            let n = if let Some(x) = n.strip_prefix('~') { b.push(0x62); x } else { n };
            b.push(match n {
                "r" => 0x60,
                "-" => 0x61,
                "b" => 0x40,
                "f" => 0x41,
                _ => {
                    let k = &n[1..];
                    if n.starts_with('c') { 0x40 + k.parse::<u8>().unwrap() }
                    else if n.starts_with('o') { 0x48 + k.parse::<u8>().unwrap() }
                    else if let Some(c) = chord_no(n).filter(|_| pn.starts_with("H.")) { c as u8 }
                    else {
                        let m = midi(n).unwrap_or_else(|| die(format!("{}: {}", pn, t)));
                        if m < BASE || m > TOP { die(format!("{}: {} out of range", pn, t)); }
                        (m - BASE) as u8
                    }
                }
            });
        }
        b.push(0xff);
        if b.len() > 255 { die(format!("{} too long", pn)); }
        if rows % 16 != 0 { die(format!("{}: {} rows", pn, rows)); }
        let n = bytes.iter().position(|x| *x == b).unwrap_or_else(|| { bytes.push(b.clone()); bytes.len() - 1 });
        index.insert(pn, (n, rows));
    }
    // ---- order lists
    let mut orders: Vec<u8> = vec![];
    let mut start = vec![];
    let mut used = vec![false; bytes.len()];
    for (t, txt) in TRACKS.iter().enumerate() {
        start.push(orders.len());
        let (mut lp, mut rows) = (None, 0);
        for w in txt.split_whitespace() {
            if w == "[" {
                if rows != 92 * 16 { die(format!("track {}: loop point at bar {}", t, rows as f64 / 16.0)); }
                lp = Some(orders.len());
                continue;
            }
            let (n, c) = w.split_once('*').map_or((w, 1), |(a, b)| (a, b.parse::<usize>().unwrap()));
            let (p, r) = *index.get(n).unwrap_or_else(|| die(format!("no pattern {}", n)));
            used[p] = true;
            if c > 1 { orders.push(0x7f + c as u8); }
            orders.push(p as u8);
            rows += c * r;
        }
        if rows != BARS * 16 { die(format!("track {}: {} bars", t, rows as f64 / 16.0)); }
        orders.push(0xff);
        orders.push(lp.unwrap() as u8);
    }
    if orders.len() > 256 || bytes.len() > 128 { die("too many".into()); }

    // ---- output
    let mut o = String::from("; made by gen.rs - do not edit\n");
    let row = |o: &mut String, l: &str, v: &[u8]| {
        for (i, c) in v.chunks(24).enumerate() {
            let s: Vec<String> = c.iter().map(|x| format!("${:02x}", x)).collect();
            writeln!(o, "{:9}.byte {}", if i == 0 { format!("{}:", l) } else { String::new() }, s.join(",")).unwrap();
        }
    };
    let fr: Vec<u32> = (BASE..=TOP).map(|m| (440.0 * 2f64.powf((m - 69) as f64 / 12.0) * 16777216.0 / 985248.0).round() as u32).collect();
    row(&mut o, "fr_lo", &fr.iter().map(|x| *x as u8).collect::<Vec<_>>());
    row(&mut o, "fr_hi", &fr.iter().map(|x| (*x >> 8) as u8).collect::<Vec<_>>());
    row(&mut o, "ins_ad", &INS.iter().map(|x| x.1).collect::<Vec<_>>());
    row(&mut o, "ins_sr", &INS.iter().map(|x| x.2).collect::<Vec<_>>());
    row(&mut o, "ins_wave", &INS.iter().map(|x| x.3).collect::<Vec<_>>());
    row(&mut o, "ins_gate", &INS.iter().map(|x| x.4).collect::<Vec<_>>());
    row(&mut o, "ins_head", &INS.iter().map(|x| x.5).collect::<Vec<_>>());
    row(&mut o, "ins_vib", &INS.iter().map(|x| x.6).collect::<Vec<_>>());
    row(&mut o, "ins_fx", &INS.iter().map(|x| if x.7 != 0 { x.7 } else { 0x80 }).collect::<Vec<_>>());
    row(&mut o, "hd_wave", &HEADS.iter().map(|x| x.0).collect::<Vec<_>>());
    row(&mut o, "hd_freq", &HEADS.iter().map(|x| x.1).collect::<Vec<_>>());
    row(&mut o, "fl_tgt", &FILT.iter().map(|x| x.0).collect::<Vec<_>>());
    row(&mut o, "fl_spd", &FILT.iter().map(|x| x.1).collect::<Vec<_>>());
    row(&mut o, "fl_dep", &FILT.iter().map(|x| x.2).collect::<Vec<_>>());
    row(&mut o, "chords", &chords.iter().flatten().map(|x| (x - BASE) as u8).collect::<Vec<_>>());
    row(&mut o, "orders", &orders);
    row(&mut o, "ord_start", &start.iter().map(|x| *x as u8).collect::<Vec<_>>());
    let l: Vec<String> = (0..bytes.len()).map(|i| format!("p{}", i)).collect();
    for (n, c) in [("pat_lo", '<'), ("pat_hi", '>')] {
        write!(o, "{}:", n).unwrap();
        for x in l.chunks(24) { writeln!(o, "\t.byte {}", x.iter().map(|x| format!("{}{}", c, x)).collect::<Vec<_>>().join(",")).unwrap(); }
    }
    for (i, b) in bytes.iter().enumerate() { row(&mut o, &format!("p{}", i), b); }
    std::fs::write("src/music/data/tune.inc", &o).unwrap();
    let pb: usize = bytes.iter().map(|x| x.len() + 2).sum();
    println!("{} patterns, {} bytes; orders {} bytes; chords {} bytes", bytes.len(), pb, orders.len(), chords.len() * 8);
    for (n, (p, _)) in &index { if !used[*p] { println!("unused pattern {}", n); } }

    // ---- expand the score
    let mut trk: Vec<Vec<Ev>> = vec![];
    let mut chord_at = vec![0usize; BARS * 16];
    for t in [3usize, 0, 1, 2] {
        let mut ev = vec![];
        let mut r = 0;
        let mut ins = 0;
        for w in TRACKS[t].split_whitespace().filter(|w| *w != "[") {
            let (n, c) = w.split_once('*').map_or((w, 1), |(a, b)| (a, b.parse::<usize>().unwrap()));
            let txt = PATS.iter().find(|p| p.0 == n).unwrap().1;
            for _ in 0..c {
                for tk in txt.split_whitespace() {
                    if tk == "|" || tk.starts_with('%') { continue; }
                    if let Some(i) = tk.strip_prefix('@') { ins = ins_no(i); continue; }
                    let (n, d) = tk.rsplit_once('.').unwrap();
                    let d: usize = d.parse().unwrap();
                    if t == 3 {
                        let c = chord_no(n).unwrap();
                        for i in 0..d { chord_at[r + i] = c; }
                        r += d;
                        continue;
                    }
                    let leg = n.starts_with('~');
                    let n = n.trim_start_matches('~');
                    let ch = &chords[chord_at[r]];
                    let (kind, note) = match n {
                        "r" => (1, 0),
                        "-" => (2, 0),
                        "b" => (0, ch[0]),
                        "f" => (0, ch[1]),
                        _ if n.starts_with('c') => (0, ch[n[1..].parse::<usize>().unwrap()]),
                        _ if n.starts_with('o') => (0, ch[n[1..].parse::<usize>().unwrap()] + 12),
                        _ => (0, midi(n).unwrap()),
                    };
                    ev.push(Ev { row: r, len: d, kind, note, ins, leg });
                    r += d;
                }
            }
        }
        if t != 3 { trk.push(ev); }
    }
    let sec = |bar: usize| SECTIONS.iter().rev().find(|s| s.0 <= bar).unwrap();
    if mode == "score" {
        for bar in 0..BARS {
            if sec(bar).0 == bar { println!("\n===== {} (bar {})", sec(bar).1, bar); }
            let mut cs: Vec<String> = vec![];
            for r in 0..16 { if r == 0 || chord_at[bar * 16 + r] != chord_at[bar * 16 + r - 1] { cs.push(CHORDS[chord_at[bar * 16 + r]].0.into()); } }
            println!("bar {:3}  {}", bar, cs.join(" "));
            for (v, ev) in trk.iter().enumerate() {
                let mut cells = vec!["  . ".to_string(); 16];
                for e in ev.iter().filter(|e| e.row / 16 == bar) {
                    cells[e.row % 16] = match e.kind { 1 => " -- ".into(), 2 => "  . ".into(), _ => format!("{}{:3}", if e.leg { "~" } else { " " }, if INS[e.ins].0 == "BR" { "brs".into() } else { name(e.note) }) };
                }
                println!("   {}  {}", ["bass", "chrd", "lead"][v], cells.join(""));
            }
        }
    }
    // ---- checks: ranges, harmony (what sounds together on every row)
    let mut bad = 0;
    let mut lo = [999; 3];
    let mut hi = [0; 3];
    let mut sound = vec![[None::<(i32, usize, usize)>; 3]; BARS * 16]; // note, row since the attack, length
    for (v, ev) in trk.iter().enumerate() {
        let mut cur: Option<(i32, usize)> = None;
        for e in ev {
            match e.kind {
                0 => {
                    if INS[e.ins].0 == "BR" { cur = None; } else {
                        cur = Some((e.note, e.ins));
                        lo[v] = lo[v].min(e.note);
                        hi[v] = hi[v].max(e.note);
                    }
                }
                1 => cur = None,
                _ => {}
            }
            for r in 0..e.len {
                let g = cur.map_or(0, |c| INS[c.1].4 as usize);
                if let Some(c) = cur { if g == 0 || r * 6 < g + 6 { sound[e.row + r][v] = Some((c.0, r, e.len)); } }
            }
        }
    }
    println!("ranges: bass {}-{}, chords {}-{}, lead {}-{}", name(lo[0]), name(hi[0]), name(lo[1]), name(hi[1]), name(lo[2]), name(hi[2]));
    let mut clashes: HashMap<String, (usize, usize)> = HashMap::new();
    for r in 0..BARS * 16 {
        let ch = &chords[chord_at[r]];
        let c = CHORDS[chord_at[r]].0;
        for a in 0..3 {
            let Some(x) = sound[r][a] else { continue };
            let inch = ch.iter().any(|t| (t - x.0) % 12 == 0);
            if !inch && x.2 > 2 && x.1 == 0 {
                let e = clashes.entry(format!("non-chord tone {:4} on {:4} {} rows ({})", name(x.0), c, x.2, ["bass", "chords", "lead"][a])).or_insert((r, 0));
                e.1 += 1;
            }
            for b in a + 1..3 {
                let Some(y) = sound[r][b] else { continue };
                let d = (x.0 - y.0).abs();
                if d == 1 || d == 13 || d == 11 {
                    let k = format!("{} {:4} against {:4} on {:4}", if d == 1 { "SEMITONE " } else if d == 13 { "minor 9th" } else { "major 7th" }, name(x.0), name(y.0), c);
                    let e = clashes.entry(k).or_insert((r, 0));
                    e.1 += 1;
                    if d != 11 { bad += 1; }
                }
            }
        }
    }
    if mode == "check" {
        let mut v: Vec<_> = clashes.into_iter().collect();
        v.sort_by_key(|x| x.1 .0);
        for (k, (r, n)) in v { println!("  bar {:3} row {:2}  {}  ({} rows)", r / 16, r % 16, k, n); }
    }
    println!("rows with a semitone / minor ninth between two voices: {} of {}", bad, BARS * 16);
}
