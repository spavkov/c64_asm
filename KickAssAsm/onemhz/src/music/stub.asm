; Silent stand-in for the music while a part is being developed. It burns about the same
; raster time as the real player (worst case), so the timing of the parts stays honest.
mus_init:
        ldx #$18
        lda #0
-       sta $d400,x
        dex
        bpl -
        rts
mus_play:
        ldx #0
-       dex
        bne -                   ; 1279 cycles
        ldx #30
-       dex
        bne -
        rts
