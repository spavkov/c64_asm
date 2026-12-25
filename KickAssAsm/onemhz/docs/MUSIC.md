# Music rules

**The tune is meant to be gentle: no shrill, screeching, high-pitched or suddenly loud sounds. This rule beats every
musical consideration and applies to effects and drums too.**

- Fundamentals: bass 40-130 Hz, chords/arps/lead 110-520 Hz. Never a note above C5 (523 Hz).
- No sync, no ring modulation, no fast octave-hopping arpeggios, no upward sweeps, no rising "risers", no digi samples.
- All melodic voices and the noise go through the SID low-pass filter with resonance 0-2 of 15 and a low cutoff (about 400-1300 Hz).
  Prefer triangle, narrow-moving pulse near 50 %, filtered saw at low pitch.
- Noise only as a very short, soft, low-pitched, filtered brush (no bright hi-hats, no snare crack).
- Soft attacks (attack nibble >= 1, usually 2-6 for chords/lead), no clicks from $d418 or filter jumps, no hard restart pops, moderate volume ($d418 volume 10-11 at most).
  The tune fades in from silence.
- Both SID models must be gentle: detect 6581/8580 and use separate cutoff tables (the 6581 cutoff curve is very different).
- `c64tool spec file.wav` (in its normal 4 second windows) must print PASS for both `-sid 6581` and `-sid 8580`, over the whole tune.
