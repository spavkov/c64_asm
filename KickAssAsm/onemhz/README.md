# ONE MEGAHERTZ

A demo for the Commodore 64 (PAL), in one file. Eight scenes with music. The finale starts after about three minutes
and then keeps running; its text takes almost two minutes. All graphics, music and C64 code were made for this demo
by Claude, an AI by Anthropic. The data is packed with ZX0 by Einar Saukas: `tools/zx0.rs` is a Rust version of his
compressor and stays under his licence (BSD 3-clause, the text is in that file). The random number routine of a few bytes
follows a well-known one by White Flame (Codebase64).

## Run it in an emulator

1. Get VICE (https://vice-emu.sourceforge.io) and start `x64sc`.
2. Turn the volume down first, then bring it up to where it is comfortable.
3. Drag `onemhz.d64` or `onemhz.prg` onto the VICE window. It starts by itself.

Shortcut for Windows: put VICE into a folder named `vice` next to `PLAY.cmd` (so that there is a file
`vice\bin\x64sc.exe`) and double-click `PLAY.cmd`. It starts the demo at a quarter of the full volume and with the softer
of the two C64 sound chips (8580). Close the window to stop.

VICE must be set to a PAL C64 (that is its default). On an NTSC machine the demo only shows a message.

The demo contains fast moving, high-contrast patterns; people sensitive to flicker should be careful.

## Run it on a real C64

- PAL C64, C64C or C128 in C64 mode, no memory expansion needed (European PAL; the South American PAL-N C64
  is not supported).
- Copy `onemhz.d64` to an SD2IEC, Pi1541 or 1541 Ultimate and select it there, or write it to a real disk. Then:

      LOAD"*",8,1
      RUN

  Loading takes about 1 minute 45 seconds from a 1541 without a fast loader. After RUN wait two seconds.
  RUN/STOP and RESTORE are switched off: leave the demo with reset or the power switch.
- It has been tested in the emulator with both video chips (6569 and 8565) and both sound chips
  (6581 and 8580). It has not been run on a real machine.

## Sound

- **M** fades the music out and in again. The fire button of a joystick or mouse in port 1 does the same.
- The music was written to be soft and low: no high lead notes, no screeching, no sudden loud hits.
  This was measured from recordings with VICE's standard settings for both sound chips, not judged by ear.
- Leave the SID filter switched on. An old 6581 with a bright filter can sound sharper, so start very quietly
  on a real machine.

## The scenes

1. **Title.** The start screen looks like the ordinary BASIC screen. Then the letters fall off it, the picture
   switches off like an old TV, and a chrome logo appears between turning coloured tubes. The colour is set again on
   every one of 260 raster lines.
2. **Solid 3D.** A box, a cut-glass diamond and a golden star leap out of a tropical sea. Each one is drawn live
   together with its mirror image in the water, by day, at sunset and at night.
3. **Tunnel.** A textured tunnel, 50 new pictures a second. It turns from round to spiral, square and star shaped.
4. **Twister.** Columns that twist, with a new cross section on every line.
5. **Dots.** Up to 384 dots, reflections included, 50 times a second: a galaxy becomes a ringed planet, then a beating
   heart, over water.
6. **Mirror balls.** Reflecting balls over a moving patterned floor. Where each ray meets the floor was worked out
   beforehand; the floor it sees there, directly or in a ball, is looked up live, 50 times a second.
7. **Landscape.** A flight over hills and lakes in real time, through day, golden hour, dusk and a moonlit night.
8. **Finale.** Sunset, palms and a scroll text, with the picture opened to all four edges of the screen.

## Build it yourself

You need Rust, installed with rustup (https://rustup.rs). On Windows its installer also asks for the Microsoft C++
build tools; they are needed. Open PowerShell in the folder of this file (in Explorer, type `powershell` into the address
bar and press Enter), then:

    powershell -ExecutionPolicy Bypass -File build.ps1

It builds the tool (assembler, packer, disk image writer) and then `out\onemhz.prg` and `out\onemhz.d64`.
On Linux or macOS these two commands should do the same (not tried there):

    mkdir -p out && rustc -O --edition 2021 tools/main.rs -o out/c64tool
    out/c64tool build demo.cfg -o out/onemhz

If rustc says that no default version is set: `rustup default stable`.
`docs` explains the framework, the assembler and the rules the music follows.

## Make a film of it

The films were made on Windows 10 with nothing but this source code and VICE. `tools/mp4.rs` uses the video and sound
encoders of Windows. Example: the mirror balls, after building the demo as described above. The recording of the sound
takes as long as the music plays; it goes to a file and is not heard.

    rustc -O --edition 2021 tools/mp4.rs -o out/mp4.exe
    $env:VICE = 'vice/bin/x64sc.exe'     # where your VICE is
    out/c64tool.exe shot out/onemhz.prg -r 5760:1:1440 -single -o out/pics/a.png
    out/c64tool.exe wav out/onemhz.prg -t 150 -sid 8580 -o out/music.wav
    out/mp4.exe pack out/pics.raw out/pics:5760:7199
    out/mp4.exe make out/film.mp4 out/pics.raw 5760 out/music.wav 1.4497 5760:1440 5760 50 60

1.4497 is the time in seconds from the start of the recording to picture 0, measured with VICE 3.10. A PAL C64 makes
50.12 pictures a second and the film 50, so the film runs 0.25 % slower than the real thing, picture and sound alike.

## Licence

MIT, see `LICENSE.txt`: you may use, change and share the demo and its source code, also commercially, as long as the
copyright line and the licence text stay with it. One exception: `tools/zx0.rs` stays under the BSD 3-clause licence of
Einar Saukas, printed at the top of that file.
