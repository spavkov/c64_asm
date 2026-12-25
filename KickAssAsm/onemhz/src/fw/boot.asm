; BASIC stub: checks for PAL, moves the packed store to the top of RAM, unpacks the resident
; part and starts it. The BASIC screen is left untouched on purpose - the demo starts on it.

* = $0801
        .word next, 2026
        .byte $9e, "2061", 0
next:   .word 0

        .assert * == 2061, "SYS address"
        ; highest raster line: PAL ends at $137. No interrupts: with a key held (RETURN after RUN) the KERNAL's takes
        ; about 27 lines and could hide the end of the picture
        sei
w0:     lda $d012
w1:     cmp $d012
        beq w1
        bmi w0
        cmp #$20
        bcs pal
        cli
        ldx #0
-       lda msg,x
        beq +
        jsr $ffd2
        inx
        bne -
+       rts

msg:    .byte 13, "SORRY - THIS DEMO NEEDS A PAL C64", 13, 0

pal:    lda #$7f
        sta $dc0d
        sta $dd0d
        ldx #0
-       lda image,x
        sta $0200,x
        lda image+$100,x
        sta $0300,x
        inx
        bne -
        jmp $0200

src  = $02
dst  = $04
len  = $06
off  = $08
bits = $0a
cs   = $0b

image:
.logical $0200
        lda #$34
        sta $01
        lda #<rti_
        sta $fffa
        lda #>rti_
        sta $fffb
        ; move the store upwards, last byte first
        ldx #>BLOB_LEN
        ldy #<BLOB_LEN
        beq @page
-       dey
@p1:    lda blob+(BLOB_LEN & $ff00),y
@p2:    sta BLOB_AT+(BLOB_LEN & $ff00),y
        cpy #0
        bne -
@page:  cpx #0
        beq @go
        dec @q1+2
        dec @q2+2
-       dey
@q1:    lda blob+(BLOB_LEN & $ff00),y
@q2:    sta BLOB_AT+(BLOB_LEN & $ff00),y
        cpy #0
        bne -
        dex
        jmp @page
@go:    lda #<BLOB_AT
        sta src
        lda #>BLOB_AT
        sta src+1
        lda #<RES_DEST
        sta dst
        lda #>RES_DEST
        sta dst+1
        jsr depack
        jmp RES_START
rti_:   rti

depack: lda #$ff
        sta off
        sta off+1
        lda #$80
        sta bits
        ldy #0
@lit:   jsr elias
        lda src
        sta cs
        lda src+1
        sta cs+1
        jsr copy
        lda cs
        sta src
        lda cs+1
        sta src+1
        asl bits
        bne +
        jsr refill
+       bcs @new
        jsr elias
@match: lda dst
        clc
        adc off
        sta cs
        lda dst+1
        adc off+1
        sta cs+1
        jsr copy
        asl bits
        bne +
        jsr refill
+       bcc @lit
@new:   jsr elias
        lda len
        beq @end
        lda #0
        sec
        sbc len
        sec
        ror a
        sta off+1
        lda (src),y
        inc src
        bne +
        inc src+1
+       ror a
        sta off
        lda #1
        sta len
        sty len+1
        bcs +
        jsr elias_more
+       inc len
        bne @match
        inc len+1
        jmp @match
@end:   rts

elias:  lda #1
        sta len
        sty len+1
        asl bits
        bne +
        jsr refill
+       bcs elrts
elias_more:
        asl bits
        bne +
        jsr refill
+       rol len
        rol len+1
        asl bits
        bne +
        jsr refill
+       bcc elias_more
elrts:  rts

refill: lda (src),y
        inc src
        bne +
        inc src+1
+       rol a
        sta bits
        rts

copy:   ldx len+1
        beq @part
@page:  lda (cs),y
        sta (dst),y
        iny
        bne @page
        inc cs+1
        inc dst+1
        dex
        bne @page
@part:  cpy len
        beq @out
-       lda (cs),y
        sta (dst),y
        iny
        cpy len
        bne -
        tya
        clc
        adc cs
        sta cs
        bcc +
        inc cs+1
+       tya
        clc
        adc dst
        sta dst
        bcc +
        inc dst+1
+       ldy #0
@out:   rts
        .assert * < $0400, "boot code too long"
.here
blob:                           ; the build tool appends the store here
