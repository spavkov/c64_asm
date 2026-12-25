# Demo framework

One single .prg. All parts are crunched and stay in RAM; the framework unpacks one part at a time, calls it,
and unpacks the next when it returns. PAL only (63 cycles x 312 lines, 19656 cycles per frame).

## Memory
| | |
|---|---|
| `$02-$0f` | framework zero page (the interrupt does not use it; `fw_depack`, `fw_sprtext`, `fw_caption` do) |
| `$10-$1f` | music zero page |
| `$20-$ff` | **yours** |
| `$0200-$07ff` | **yours** (contents undefined; the very first part finds the BASIC screen at $0400) |
| `$0800-$1fff` | resident: code, `fw_sin` ($0c00), music ($0d00), depacker ($1c00), `fw_font` ($1e00). Never write here |
| `$2000-limit` | **yours**. The packed later parts sit above your limit, up to $ffef. Going over it destroys them |
| `$fffa-$ffff` | vectors. You may change $fffe/$ffff (IRQ) |

- Declare `part_memend = <highest RAM address you use at run time + 1>`. The build fails when it is above the limit.
- The framework depacker needs about 40 cycles per unpacked byte (10000 bytes = 20 frames of your gap).
- What you *assemble* must fit between $2000 and the start of your own packed data (the build checks it);
  tables, speedcode and buffers created at run time may use everything up to the limit.
- `$01` is $35 (RAM everywhere, I/O visible). You may switch to $34 for RAM under I/O; the framework IRQ copes with that,
  your own IRQs must save/restore $01 if you do. There is no KERNAL and no BASIC. Char ROM: $01=$33 with interrupts off.
- VIC banks 1 ($4000) and 3 ($c000) have no character ROM shadow; banks 0 and 2 do at +$1000.

The build tool also hides pieces of the last part in the unused gaps of the resident area (it prints a `gap` line for each),
so every other part gets that much more room. A segment list may therefore end in a jump: `1,0,address`.

## Life of a part
1. Framework: display off ($d011=$0b), sprites off, $d016=$08, sprite expansion, multicolour, priority and x MSBs cleared, default interrupt running.
   Sprite positions, colours and pointers are NOT cleared: set all the ones you use.
   The border keeps the colour the previous part left (must be black).
2. Your segments are unpacked, then `part_main` is called with jsr.
3. Prepare everything while the screen is blank (the time for unpacking + preparing is `gap` frames, 48 by default; may be raised to 96 in the cfg if generation takes longer).
4. `jsr fw_wait_start` returns when `fw_t` = 0: that is **the downbeat** of your section. Show your first picture then.
5. Run. All your timing must come from `fw_t` / `fw_beat` / `fw_bfrm`, never from counting loops.
**Your slot is shorter than bars*96.** The next part needs its `gap` (normally 48 frames, half a bar) for unpacking and preparing, so
   `fw_left` reaches 0 at `bars*96 - 48` frames after your downbeat (12 bars: frame 1104, 16 bars: frame 1488). Everything has to be
   black by then. Derive the exit from `fw_left`. Coming back late makes the next part miss its downbeat.
6. When `fw_left` gets small do your exit transition. When `jsr fw_over` returns Z=1 (fw_left = 0) the screen must already be
   black (display off or everything black, border black, sprites off) and you must `rts` at once with the stack balanced.
   If you installed your own IRQ just return; the framework reinstalls its own.

## The line of light
While a part is unpacked and prepared (`fw_t` < 0) the display is off. In that time the default interrupt draws a line across
the whole screen, two raster lines high. It glides from the height where the old picture closed to the height where the new
one opens, and lights up on every beat. The heights are in `gaptab` in `src/fw/fw_core.inc`: two raster lines for every part,
in the order of `demo.cfg`, 0,0 = no line. In the pictures of the tool (first row = 16) the line is 2 rows higher than these
numbers, and the glide stops up to 4 lines before its target. If a part opens or closes at another height, change `gaptab`.

What a part with such a line has to know:
- Your hook is not called before `fw_t` = -3. From then on there is no line any more.
- If you install your own interrupt during the preparation, set `$d012` as well, all with the interrupt off: it may stand on the
  height of the line. Without this your interrupt comes a second time in that frame, and the tune runs ahead by one frame.
- Loops that count cycles need `sei`. Start them right after `fw_wait_frame`: the next interrupt is 80 raster lines away then.
- The line leaves the border black in every frame.

## Calls and variables (defined for you when assembling a part)
| | |
|---|---|
| `fw_tick` | **must be called exactly once per frame** (music + clocks). The default interrupt does it. Your own interrupt must `jsr fw_tick` once per frame with $01=$35 and A/X/Y saved. Takes up to ~2000 cycles (32 raster lines) including the music |
| `fw_t` (word) | frames since your downbeat, negative before it |
| `fw_left` (word) | frames until you must be finished |
| `fw_bfrm` 0-23, `fw_beat` | frame inside the beat, beats since your downbeat. 125 BPM: 24 frames = 1 beat, 96 frames = 1 bar, music phrases are 4 bars = 384 frames |
| `fw_frame` (word) | frames since the demo started |
| `fw_irq_default` | (re)install the default interrupt: raster line 249, calls fw_tick, then your hook. Before the downbeat it also draws the line of light |
| `fw_sethook` | A/X = address of a routine called every frame from the default interrupt after fw_tick (runs from about line 281) |
| `fw_cr1` | default interrupt only: if not 0, this is your $d011 value and the top/bottom border gets opened every frame. The opened area shows $d021 and the idle byte (last byte of the VIC bank, or $39ff-equivalent in ECM): clear that byte |
| `fw_wait_frame`, `fw_wait_start`, `fw_over` | see above. `fw_wait_frame` keeps X,Y |
| `fw_sprtext` | text to 8 hires sprites (3 chars each, 24 per line): fw_src = text (.scr, $ff ends), A/X = 512 byte sprite block (cleared by you), Y = pixel row |
| `fw_caption` | A = y, X = colour: position those 8 sprites as one centred 192 pixel line. `fw_capcol`: X = colour only |
| `fw_depack` | ZX0 depacker (data made with `c64tool zx0`): fw_src, fw_dst |
| `fw_rnd` | pseudo random A |
| `fw_sin` | 256 bytes, page aligned: 127.5+127.5*sin |
| `fw_font` | 64 characters 8x8 (screen codes 0-63), ASCII `A-Z 0-9 !"#$%&'()*+,-./:;<=>?@` |
| `fw_reset_video` | blank + neutral VIC registers |

`fw_t` and `fw_left` are 16 bit and change inside the interrupt: main-loop code has to read the high byte, the low byte and
the high byte again (or test them with the interrupt off), otherwise it can see a torn value once in a while.

`src/example/main.asm` is a complete minimal part. `src/fw/c64.inc` has the hardware names.

## Tool (always headless, never makes a sound)
`c64tool` = `out/c64tool.exe`, made by `build.ps1`. The commands that run the emulator need the environment
variable `VICE` (path of `x64sc.exe`) or a file `vice.txt` beside the tool
with the path of VICE's `x64sc` in it.
```
c64tool build cfg/NAME.cfg -only NAME -o out/NAME      -> out/NAME.prg .lbl .lst .d64
c64tool shot  out/NAME.prg -f 96,100,200 -cols 3 -o out/NAME_a.png     frame-exact contact sheet (384x272 each, with borders)
c64tool shot  out/NAME.prg -r 96:1:9 ...                               9 consecutive frames
        -model 8565  new VIC;  default is the old 6569;  -single writes separate files
c64tool peek  out/NAME.prg -f 300 -a label -n 64       RAM dump
c64tool prof  out/NAME.prg -f 300 -a labelA -b labelB  cycles between two labels (min/avg/max)
c64tool count out/NAME.prg -f 300 -a label -n 100      hits per second: the real frame rate of a main loop
c64tool scan  out/NAME.prg -r 96:1104 -o out/NAME_s.png    looks at EVERY frame: single odd frames, repeated pictures (dropped frames),
        flashing (WCAG limit), once by cells of 32x34 pixels and once for large parts of the picture together; the sheet shows the suspicious frames with their neighbours
c64tool peek  ... -fire 300,310                        holds the M key line (mute) from frame 300 to 310
c64tool when  out/NAMEj.prg -a entry -n 1             frame (fw_frame, fw_t) at which a label is reached. "entry" = the part is unpacked and will be called;
        put a label of your own where the preparation is finished to see how many gap frames are left. -o ram.bin dumps the 64K
        any of these: -x "vice arguments", for example random power-on RAM:  -x "-raminitrandomchance 2048"
        a .d64 instead of the .prg is loaded with LOAD"*",8,1 through the emulated 1541 (give the labels with -s out/NAME.lbl)
```

Frame numbers are `fw_frame`. Stand-alone builds end your slot 48 frames early like the demo does (cfg option `tail=48`). In a stand-alone build the part's downbeat is frame 96. A picture taken for frame N shows roughly frame N+1..N+2.
In the pictures 1 pixel = 1 hires C64 pixel.

## Data files
The files in `src/*/data` are made by small Rust programs. Run them from the project folder, and make sure the folder `out`
exists. Compile with
```
rustc -O --edition 2021 src/NAME/gen.rs -o out/NAME_gen.exe
```
and start:

| scene | command |
|---|---|
| title, tunnel, dots, end, music | `out/NAME_gen.exe` without arguments |
| ray | `out/ray_gen.exe a:1:40 b:3:0` |
| voxelc | `out/voxelc_gen.exe data` |

The dot scene uses packed files, so afterwards:
```
out/c64tool zx0 src/dots/data/galaxy.bin src/dots/data/galaxy.zx
out/c64tool zx0 src/dots/data/saturn.bin src/dots/data/saturn.zx
out/c64tool zx0 src/dots/data/heart.bin  src/dots/data/heart.zx
```
`twist` and `vectorb` have no generator.
