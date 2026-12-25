; ONE MEGAHERTZ - music player and tune, assembled at $0d00
;   mus_init  once, interrupts off: detects the SID type silently and prepares row 0
;   mus_play  once per frame (50 Hz). mus_done = its last instruction (for profiling)
; 6 frames per row, 16 rows per bar. The tune data (data/tune.inc) is compiled from the score in gen.rs.
;
; The work of a row is spread over its 6 frames ("ticks"):
;   tick 0      start the prepared notes
;   tick 1,2,3  read the next event of voice 1, 2, 3 (one row ahead)
;   tick 4      soft restart: gate off and release exactly as fast as the coming attack. No click, and the envelope
;               counter can never miss the attack
;   tick 5      advance the chord track, so the voices can play "tone n of the chord"
; All voices go through the low-pass filter all the time. No sync, no ring modulation.
;
; Test options: -D MUS_SKIP=n  start n frames into the tune (silent until then), 96 frames per bar

mz_ptr  = $10           ; pattern pointer
mz_t    = $12
mz_leg  = $13
mz_tick = $14
mz_cnt  = $18           ; (init only)

MUS_VOL = 10
SID     = $d400

mus_init:
        ldx #$18                ; silence
        lda #0
-       sta SID,x
        dex
        bpl -
        ; SID type: the first saw value of oscillator 3 after its test bit is released
        lda #$ff
-       cmp $d012               ; (line 255: no bad line can disturb the timing)
        bne -
        sta $d40e
        sta $d40f
        ldx #$08
        stx $d412
        ldx #$20
        stx $d412
        lda $d41b               ; 6581: 3    8580: 2
        ldx #0
        stx $d412
        stx $d40e
        stx $d40f
        ldy #0
        cmp #3
        bne +                   ; (anything unknown gets the 8580 values: darker on a 6581, never brighter)
        iny
+
        ; clear all variables, then read the first events
        txa
        ldx #m_end-m_vars-1
-       sta m_vars,x
        dex
        bpl -
        sty m_old               ; 1 = 6581
        sta mz_tick
        ldy #3
        ldx #21
-       lda ord_start,y
        sta v_ord,x
        lda #1
        sta v_dur,x
        jsr m_prevx
        dey
        bpl -
        ldx #21
        jsr fetch               ; chord of row 0
        ldx #14
-       jsr fetch
        jsr m_prevx
        bpl -
        ldx #21
        jsr fetch               ; the chord track runs one row ahead
.if defined(MUS_SKIP)
        lda #<(MUS_SKIP)
        sta mz_cnt
        lda #>(MUS_SKIP)
        sta mz_cnt+1
@skip:  lda mz_cnt
        ora mz_cnt+1
        beq @run
        lda #$0f                ; (silent)
        sta m_vol
        jsr mus_play
        lda mz_cnt
        bne @lo
        dec mz_cnt+1
@lo:    dec mz_cnt
        jmp @skip
@run:
.endif
        ; The 6581 has a DC offset: switching the volume on in one go would click. So it rises in ten small steps,
        ; 73 per second - what remains of them is a very quiet D, the note the tune starts with.
        lda #$17
        sta $d417
        ldy #$10
@ramp:  iny
        sty $d418
        lda #11                 ; 11 * 1284 = 14100 cycles
        sta mz_cnt
        ldx #0
-       dex
        bne -
        dec mz_cnt
        bne -
        cpy #$10+MUS_VOL
        bne @ramp
        sty m_vol
        rts

m_prevx: txa                    ; X = previous voice
        sec
        sbc #7
        tax
        rts

; ================================================================ once per frame
mus_play:
        lda #$17                ; resonance 1, all voices filtered
        sta $d417

        ; ---- filter: base value glides to the target, plus a slow sine (2 bars), minus the pump of the kick drum.
        lda f_cur+1
        cmp f_tgt
        beq @fsame
        bcs @fdown
        lda f_cur
        adc f_spd               ; C=0
        sta f_cur
        bcc @fsame
        inc f_cur+1
        bcs @fsame
@fdown: lda f_cur               ; C=1
        sbc f_spd
        sta f_cur
        bcs @fsame
        dec f_cur+1
@fsame: lda mz_tick             ; not in tick 0, which has the most work to do
        beq @voices
        lda f_ph
        clc
        adc #$9a                ; 65536 / 160
        sta f_ph
        lda f_ph+1
        adc #$01
        sta f_ph+1
        tax
        lda fw_sin,x
        ldx f_dep
-       lsr a
        dex
        bpl -
        clc
        adc f_cur+1
        ldx f_pump
        beq @fmap
        sec
        sbc f_pump
        bcs +
        lda #0
+       dex
        dex
        stx f_pump
@fmap:  ldx m_old
        beq @f85
        clc                     ; 6581: register 136 + 0..255
        adc #136
        jmp @fset
@f85:   lsr a                   ; 8580: register 44 + 0..112
        sta mz_t
        lsr a
        lsr a
        lsr a
        eor #$ff
        sec
        adc mz_t
        clc
        adc #44
@fset:  tax
        ror a                   ; 9 bit value
        lsr a
        lsr a
        sta $d416
        txa
        and #7
        sta $d415

        ; ---- voices
@voices: ldx #14
@voice: lda v_gate,x            ; automatic gate off
        beq @nogt
        dec v_gate,x
        bne @nogt
        lda v_ctrl,x
        and #$fe
        sta v_ctrl,x
        sta SID+4,x
@nogt:  lda mz_tick
        beq @t0
        cmp #4
        bne @eff1
        ; -- tick 4: soft restart
        lda v_pend,x
        lsr a
        bne @eff1
        bcc @eff1               ; only pend = 1
        lda v_ctrl,x
        and #$fe
        sta v_ctrl,x
        sta SID+4,x
        ldy v_ins,x
        lda ins_ad,y
        lsr a
        lsr a
        lsr a
        lsr a
        sta SID+6,x
        lda #0
        sta v_gate,x
@eff1:  jmp @eff

        ; -- tick 0: start the prepared event
@t0:    ldy v_pend,x
        beq @eff1
        lda #0
        sta v_pend,x
        cpy #3
        bne @note
        lda v_ctrl,x            ; rest
        and #$fe
        sta v_ctrl,x
        sta SID+4,x
        lda #0
        sta v_gate,x
        beq @eff1
@note:  sty mz_t
        ldy v_note,x
        lda fr_lo,y
        sta v_tlo,x
        lda fr_hi,y
        sta v_thi,x
        ldy v_ins,x
        lda ins_vib,y
        sta v_vdel,x
        lda #0
        sta v_vph,x
        lda ins_fx,y
        sta v_fx,x
        bmi @sharp
        lda mz_t
        lsr a
        bcs @exact              ; a new attack starts right on its pitch
        lda v_flo,x             ; legato: glide from where the vibrato is now
        clc
        adc v_olo,x
        sta v_flo,x
        lda v_fhi,x
        adc v_ohi,x
        sta v_fhi,x
        jmp @off0
@exact: lda #0
        beq +
@sharp: lda #3                  ; plain notes are 0.2 Hz sharp: they drift slowly against the lead
+       clc
        adc v_tlo,x
        sta v_flo,x
        lda v_thi,x
        adc #0
        sta v_fhi,x
@off0:  lda #0
        sta v_olo,x
        sta v_ohi,x
        lda mz_t
        cmp #2
        beq @eff                ; legato: the envelope goes on
        lda ins_gate,y
        sta v_gate,x
        lda ins_ad,y
        sta SID+5,x
        lda ins_wave,y
        sta v_ctrl,x
        lda ins_head,y
        sta v_head,x
        beq +
        lda #KICKPUMP
        sta f_pump
        lda #$11                ; (drum attacks start with the triangle)
        bne ++
+       lda v_ctrl,x
+       sta SID+4,x             ; gate on before the sustain/release write: with a slower release rate even for some
        lda ins_sr,y            ; cycles the envelope counter could run past the attack rate and stall for 33 ms
        sta SID+6,x

@eff:   ldy v_head,x
        beq @nohead
        lda hd_wave,y           ; drum attack: list of waveform, pitch
        beq @hend
        sta SID+4,x
        lda hd_freq,y
        sta SID+1,x
        inc v_head,x
        jmp @pulse
@hend:  sta v_head,x
@nohead: lda v_fx,x
        bmi @plain
        bne @dofx
        jmp @pulse
@plain: lda #0                  ; $80: plain note, write it once
        sta v_fx,x
        jmp @write

        ; -- glide and vibrato
@dofx:  sec
        lda v_tlo,x
        sbc v_flo,x
        sta mz_t
        lda v_thi,x
        sbc v_fhi,x
        cmp #$80                ; half (fx 1) or a quarter (fx 2) of the distance per frame
        ror a
        ror mz_t
        tay
        lda v_fx,x
        lsr a
        bcs +
        tya
        cmp #$80
        ror a
        ror mz_t
        tay
+       tya
        ora mz_t
        beq @vib
        clc
        lda mz_t
        adc v_flo,x
        sta v_flo,x
        tya
        adc v_fhi,x
        sta v_fhi,x
@vib:   lda v_vdel,x
        beq @write
        cmp #1
        beq @vrun
        dec v_vdel,x
        bne @write
@vrun:  ldy v_vph,x
        iny
        cpy #VT_END
        bcc +
        ldy #VT_LOOP
+       tya
        sta v_vph,x
        lda v_thi,x             ; step = frequency / 256, 7 cents
        sta mz_t
        lda vibt-1,y
        lsr a
        bcc +
        lsr mz_t
+       tay
        bne @vdn
        lda v_olo,x
        clc
        adc mz_t
        sta v_olo,x
        bcc @write
        inc v_ohi,x
        jmp @write
@vdn:   lda v_olo,x
        sec
        sbc mz_t
        sta v_olo,x
        bcs @write
        dec v_ohi,x
@write: lda v_flo,x
        clc
        adc v_olo,x
        sta SID,x
        lda v_fhi,x
        adc v_ohi,x
        sta SID+1,x
        lda v_ctrl,x
        sta SID+4,x
        ; -- pulse width: slow sine between 37 % and 50 %, every other frame
@pulse: txa
        eor mz_tick
        lsr a
        bcc @next
        lda v_ctrl,x
        and #$40
        beq @next
        lda v_pwp,x
        clc
        adc #6
        sta v_pwp,x
        tay
        lda fw_sin,y
        asl a
        sta SID+2,x
        lda #3
        rol a
        sta SID+3,x
@next:  txa
        sec
        sbc #7
        bmi @seq
        tax
        jmp @voice

        ; ---- sequencer
@seq:   ldy mz_tick
        iny
        cpy #6
        bcc +
        ldy #0
+       sty mz_tick
        ldx fetchx,y            ; (y = tick + 1)
        bmi +
        jsr fetch
+       ; ---- volume: one step per frame down when the framework mutes the sound, one step per frame up again
        lda m_vol
.if defined(fw_mute)
        ldx fw_mute
        bne @down
.endif
        cmp #$10+MUS_VOL
        bcs @vol
        adc #1                  ; C=0
.if defined(fw_mute)
        bcc @vol
@down:  cmp #$10
        beq @vol
        sbc #1                  ; C=1
.endif
@vol:   sta m_vol
        sta $d418               ; low-pass, volume
mus_done:
        rts
fetchx: .byte 21, $ff, 0, 7, 14, $ff
KICKPUMP = 40

; ================================================================ read events of track X until a note, rest or hold
fetch:  dec v_dur,x
        beq +
        rts
+       lda #1
        sta mz_leg
        ldy v_pat,x
        lda pat_lo,y
        sta mz_ptr
        lda pat_hi,y
        sta mz_ptr+1
        ldy v_pos,x
@next:  lda (mz_ptr),y
        iny
        cmp #0
        bmi @cmd
        cmp #$60
        bcs @spec
        cmp #$40
        bcc @abs
        ; $40-$4f tone of the current chord, bit 3 = one octave up
        sty mz_t
        and #$0f
        cmp #8                  ; C = octave up
        and #7
        php
        clc
        adc m_chord
        tay
        lda chords,y
        plp
        bcc +
        adc #11                 ; C=1
+       ldy mz_t
@abs:   sta v_note,x
        lda mz_leg
@pend:  sta v_pend,x
        lda v_ldur,x
        sta v_dur,x
        tya
        sta v_pos,x
        cpx #21
        bne +
        lda v_note,x            ; the chord track
        asl a
        asl a
        asl a
        sta m_chord
        lda #0
        sta v_pend,x
+       rts
@spec:  beq @rest
        lsr a
        bcc @legato
        lda #0                  ; $61 hold
        beq @pend
@rest:  lda #3                  ; $60 rest
        bne @pend
@legato: inc mz_leg             ; $62 the next note does not restart the envelope
        bne @next
@cmd:   cmp #$c0
        bcs +
        and #$3f                ; $80-$bf duration 1-64
        adc #1                  ; C=0
        sta v_ldur,x
        bne @next
+       cmp #$e0
        bcs +
        and #$1f                ; $c0-$df instrument
        sta v_ins,x
        bpl @next
+       cmp #$ff
        beq @pend_pat
        sty mz_t                ; $e0-$fe filter program
        and #$1f
        tay
        lda fl_tgt,y
        sta f_tgt
        lda fl_dep,y
        sta f_dep
        lda fl_spd,y
        sta f_spd
        bne +
        lda f_tgt               ; speed 0: at once
        sta f_cur+1
+       ldy mz_t
        jmp @next
@pend_pat:                      ; $ff end of the pattern
        dec v_rep,x
        bpl @again
        lda #0
        sta v_rep,x
        ldy v_ord,x
@order: lda orders,y
        iny
        cmp #0
        bpl @pat
        cmp #$ff
        beq @loop
        and #$3f                ; $80+n: play the next pattern n+1 times
        sta v_rep,x
        bpl @order
@loop:  lda orders,y
        tay
        jmp @order
@pat:   sta v_pat,x
        tya
        sta v_ord,x
        ldy v_pat,x
        lda pat_lo,y
        sta mz_ptr
        lda pat_hi,y
        sta mz_ptr+1
@again: ldy #0
        jmp @next

; ---------------------------------------------------------------- vibrato: bit 0 = half step, bit 1 = down
vibt:   .byte 1,1, 3,3,3,3, 2
vt_l:   .byte 0,0,0,0,0, 2,2,2,2,2
VT_LOOP = vt_l-vibt+1
VT_END  = *-vibt+1

.include "data/tune.inc"

; ---------------------------------------------------------------- variables (cleared by mus_init)
m_vars:
v_dur:  .byte 0                 ; rows left of the current event
v_ldur: .byte 0                 ; last duration command
v_pos:  .byte 0                 ; position in the pattern
v_pat:  .byte 0
v_ord:  .byte 0                 ; position in the order list
v_rep:  .byte 0
v_ins:  .byte 0
        .fill 21,0
v_note: .byte 0
v_pend: .byte 0                 ; prepared event: 0 none, 1 note, 2 legato note, 3 rest
v_gate: .byte 0                 ; frames until the gate closes, 0 = never
v_head: .byte 0                 ; position in the drum attack list
v_ctrl: .byte 0
v_vdel: .byte 0                 ; vibrato delay, 1 = running, 0 = off
v_vph:  .byte 0
        .fill 21,0
v_flo:  .byte 0                 ; current pitch
v_fhi:  .byte 0
v_tlo:  .byte 0                 ; target pitch
v_thi:  .byte 0
v_olo:  .byte 0                 ; vibrato offset
v_ohi:  .byte 0
v_pwp:  .byte 0                 ; pulse width phase
        .fill 21,0
v_fx:   .byte 0                 ; $80 write the pitch once, 1 fast glide, 2 slow glide (and vibrato)
f_cur:  .word 0                 ; (the gaps between the v_fx bytes are used for the global variables)
f_ph:   .word 0
f_tgt:  .byte 0
f_spd:  .byte 0
        .byte 0
f_dep:  .byte 0
f_pump: .byte 0
m_old:  .byte 0
m_chord: .byte 0
m_vol:  .byte 0                 ; $d418: low-pass + volume
        .byte 0
        .byte 0
m_end:
.assert m_end-m_vars <= 128, "variables"
