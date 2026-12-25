; ================================================================ everything prepared while the intro runs
; First the things that the intro shows as well: variables, empty sprite blocks, stars
clear:  lda #0
        ldx #$20
-       sta 0,x                 ; all variables
        inx
        bne -
-       .rept 14,i              ; clear the floor, the stars and the pointers of the rows with the sun
        sta bank+B_FLOOR*64+i*256,x
        .endr
        sta ptr+(PS+1)*$400-248,x
        sta ptr+(PS+2)*$400-248,x
        sta ptr+(PS+3)*$400-248,x
        sta bank+B_SCROLL*64,x
        sta bank+B_SCROLL*64+$100,x
        inx
        bne -
        sta bank+$3fff
        ldx #B_FOOT             ; the lowest part of the palms
        stx ptr+(PS+3)*$400
        inx
        stx ptr+(PS+3)*$400+1
        inx
        stx ptr+(PS+3)*$400+6
        ldx #zpend-zpv-1
-       lda zpi,x
        sta zpv,x
        dex
        bpl -
        jmp stars
zpi:    .fill 16,LGREY          ; start values of the variables from zpv on
        .byte 23,23             ; (17 or more: off)
        .byte 16,T_SHOW/24
        .byte STARS             ; the same stars every time, see STARS
        .byte 146
        .word text
        .byte 3,3
        .word speedat
        .word speedt
        .byte ROWTXT*3-4,feed-1
        .word GSTEP*11
        .word sunt
        .word 6212
        .byte 187               ; (256 = one band): a parabola that never hits 0 (phase 0 is all covered)
        .byte 156,20
        .word flt
.assert *-zpi == zpend-zpv,"zpi"

; pointers of the floor and the scroll text: consecutive blocks, but sprite 7 sits left of sprite 6
setflo: ldx #7
-       txa
        cpx #6
        bcc +
        eor #1
        clc
+       adc #B_FLOOR
        sta ptr+PF*$400,x
        adc #16
        sta ptr+(PF+1)*$400,x
        adc #16
        sta ptr+(PF+2)*$400,x
        adc #16
        sta ptr+(PF+3)*$400,x
        ora #B_SCROLL
        sta ptr+PSC*$400,x
        dex
        bpl -
        rts

setup:  ; colour maps
        ldx #0
-       txa
        lsr a
        lsr a
        lsr a
        lsr a
        tay
        txa
        and #$f0
        ora pal,y
        sta mapd,x
        txa
        and #$f0
        ora pal+16,y
        sta mapn,x
        inx
        bne -
        jsr mkspeed
        jsr mkart
        jsr mkgrid
        jsr mksun
        jsr mkfloor
        jmp mkglit

; ---------------------------------------------------------------- write the raster program from its tokens (see gen.rs)
mkspd:
@kind:  tax                     ; an instruction with a running operand (C=0)
        lda khi-5-$30,x
        sta t1
        lda klo-1-$30,x
        sta t0
        adc kstep-1-$30,x
        bcc +
        inc khi-5-$30,x
+       cpx #K_SUN+$30          ; four lines per page
        bne +
        and #31
        bne +
        inc khi-5-$30,x
+       sta klo-1-$30,x
        cpx #K_SCRN+$30
        bne +
        inc rowc
        lda klo-1+K_NEXTY
        clc
        adc #21
        sta klo-1+K_NEXTY
+       lda kop-1-$30,x
        beq @done               ; K_END
        ldx t1
        jmp @put
@done:  rts

mkspeed = *
        ldy #0                  ; p0 + Y: place of the next byte
@loop:  ldx #0
        lda (tp,x)
        inc tp
        bne +
        inc tp+1
+       cmp #$30
        beq @txt
        bcs @op
        sta t0                  ; sta $d0xx
        ldx #$d0
        lda #$8d
        bne @put
@op:    cmp #$40
        bcc @kind
        pha                     ; any opcode
        and #$1c
        cmp #$0c
        lda #$16                ; three bytes: $d016
        bcs @abs
        lda (tp,x)              ; two: the operand is relative to the sprite row
        inc tp
        bne +
        inc tp+1
+       adc rowc
@abs:   sta t0
        ldx #$d0
        pla
        bne @put
@txt:   dec tcol_               ; the next byte of the scroller, right to left
        bpl @rol
        ldx #24                 ; next row: first the byte that feeds it
        stx tcol_
        lda txrow
        adc #2                  ; (C=1)
        sta txrow
        inc txfeed
        lda txfeed
        sta t0
        ldx #0
        lda #$0e                ; asl
        bne @put
@rol:   ldx tcol_
        lda linea,x
        adc txrow               ; (C=1)
        sta t0
        cpx #12
        lda #>(bank+B_SCROLL*64)
        adc #0
        tax
        lda #$2e
@put:   sta (p0),y              ; A, t0, X
        iny
        and #$1c
        cmp #$0c                ; C = three bytes long
        lda t0
        sta (p0),y
        bcc +
        iny
        txa
        sta (p0),y
+       iny
        bpl @loop
        tya
        clc
        adc p0
        sta p0
        bcc +
        inc p0+1
+       jmp mkspeed
; running operands: opcode, first value, step
kop:    .byte $a9,$a5,$a5,$a9,$bd,$bd,$ad,$b9,0
klo:    .byte (SCR0+1)<<4,tcol+1,tcol+1,20+21,<(sky+1),<(flt+32),<(sccol-1),<(sunt+16)
khi:    .byte >(sky+1),>(flt+32),>(sccol-1),>(sunt+16)
kstep:  .byte 16,1,1,0,1,32,1,8
; ---------------------------------------------------------------- the lines of the grid that run to the horizon
; x = k * step(line), mirrored around the middle; every step of a line covers all pixels up to the next line
GSTEP   = 116                   ; 1/256 sprite pixels per line
mkgrid: ldx #60                 ; the left strip of sprite 0 has the floor colour (multicolour pair 10)
-       lda #$aa
        .rept 4,i
        sta bank+(B_FLOOR+i*16)*64,x
        .endr
        dex
        dex
        dex
        bpl -
        ldx #10                 ; floor line
@line:  stx t5
        ldy gdist+1
        sty p1+1                ; p1 = step here, p2 = step in the next line
        lda gdist
        sta p1
        clc
        adc #GSTEP
        sta gdist
        sta p2
        bcc +
        iny
+       sty gdist+1
        sty p2+1
        lda rowof,x             ; row and line of the sprites
        asl a
        asl a
        adc #>(bank+B_FLOOR*64)
        sta t6
        ldy lineof,x            ; stays in Y for @plot
        cpx #15
        bcs +
        asl p1                  ; far away: only every second line
        rol p1+1
        asl p2
        rol p2+1
+       lda #0
        sta colb                ; colb = position here, colb+2 = in the next line
        sta colb+1
        sta colb+2
        sta colb+3
@k:     lda colb+1
        sta t3
@px:    lda t3
        clc
        adc #96
        jsr @plot
        lda #95
        sbc t3                  ; (C=1)
        cmp #95                 ; the middle line is drawn once
        beq +
        jsr @plot
+
        inc t3
        lda t3
        cmp #96
        bcs +
        cmp colb+3
        bcc @px
+       ldx #2
-       lda colb,x
        clc
        adc p1,x
        sta colb,x
        lda colb+1,x
        adc p1+1,x
        sta colb+1,x
        dex
        dex
        bpl -
        cmp #96
        bcc @k
        ldx t5
        inx
        cpx #84
        bcc @line
        rts
@plot:  sta t7                  ; sprite pixel A (0-191) of floor line t5 (keeps Y)
        lsr a
        lsr a
        lsr a
        tax
        lda linea,x
        sta p0
        lda t6
        cpx #12
        adc #0
        sta p0+1
        lda t7
        and #7
        cpx #3
        bcs +
        ora #1                  ; sprite 0 is multicoloured: pair 01
+       tax
        lda (p0),y
        ora bit1,x
        bcs +
        ora bit1-1,x
        eor bit1-1,x
+       sta (p0),y
        rts

; ---------------------------------------------------------------- 21 blocks with a few stars each
stars:  lda #B_FLOOR+8
@blk:   sta t1
        jsr blkadr
        lda #3
        sta t0
@st:    jsr rnd
        and #63
        cmp #60
        bcs @st
        tay
        jsr rnd
        and #7
        tax
        lda (p1),y
        ora bit1,x
        sta (p1),y
        dec t0
        bne @st
        inc t1
        lda t1
        and #15
        cmp #15
        lda t1
        bcc @blk
        adc #8                  ; next row (C=1)
        cmp #B_FLOOR+48
        bcc @blk
        ldx #6
-       txa
        clc
        adc #B_FLOOR+8
        sta ptr+PT*$400,x
        adc #16
        sta ptr+(PT+1)*$400,x
        adc #16
        sta ptr+(PT+2)*$400,x
        dex
        bpl -
        rts
STARS   = $76                   ; best of all start values and polynomials: every star is 6 pixels away from the letters, 4 from the next star
rnd:    lda rseed               ; never 0; keeps X,Y
        asl a
        bcc +
        eor #$71
+       sta rseed
        rts
bit1:   .byte 128,64,32,16,8,4,2,1

; address of sprite block A -> p1 (keeps X)
blkadr: ldy #0
        sty p1
        lsr a
        ror p1
        lsr a
        ror p1
        ora #>bank
        sta p1+1
        rts

; ---------------------------------------------------------------- the stored sprites: column by column, right to left, each of them through all blocks
mkart:  lda #2
        sta t0
@col:   lda t0
        sta p0
        lda #>bank
        sta p0+1
@blk:   ldy #60
        ldx #20
@a:     lda artd,x
        sta (p0),y
        dey
        dey
        dey
        dex
        bpl @a
        lda @a+1
        clc
        adc #21
        sta @a+1
        bcc +
        inc @a+2
        clc
+       lda p0
        adc #64
        sta p0
        bcc @blk
        inc p0+1
        lda p0+1
        cmp #>(bank+B_ART*64)
        bcc @blk
        dec t0
        bpl @col
        rts

.samepage
copy:   lda (p2),y
chain:  .rept 12,i
        sta (colb+i*2),y
        .endr
        dey
        bpl copy
        rts
.endsamepage

; ---------------------------------------------------------------- sun colours: 83 lines x (24 + 24) phases
mksun:  ldx #47                 ; sunidx: groups of 8, 32 apart, starting at 8
-       txa
        and #$38
        sta t0
        asl a
        adc t0
        stx t0
        adc t0
        adc #8
        sta sunidx,x
        dex
        bpl -
        ldx #0                  ; line
@line:  lda suncol,x
        sta t2
        lda sky+63+SKYF,x
        sta t3
        lda #0                  ; the bands get thicker: 22 to 104 in 59 lines
        cpx #24
        bcc +
        lda suntl
        adc #99                 ; (C=1)
        sta suntl
        lda sunth
        adc #1
        sta sunth
+       sta t4
        stx t5
        ldx #47
        sec
@ph:    ldy sunidx,x            ; phase x: 256/24 less than the one before
        lda sunpos
        sbc fph-24,x            ; (C=1)
        cmp t4
        lda t2
        bcs +
        lda t3
+       sta (sunp),y
        cpx #24                 ; 23-0: the bands get wider until everything is covered
        bcs @nx
        lda t4
        adc #12
        bcc +
        lda #255
+       sta t4
        sec
@nx:    dex
        bpl @ph
        lda sunp
        clc
        adc #8
        and #31
        sta sunp
        bne +
        inc sunp+1
+       lda colb
        clc
        adc sund2
        sta colb
        lda sunpos
        adc sund2+1
        sta sunpos
        ldx t5
        cpx #24
        bcc +
        lda sund2
        sbc #34
        sta sund2
        bcs +
        dec sund2+1
+       inx
        cpx #83
        beq +
        jmp @line
+       rts

        .fill 24,0
fph:    .rept 24,i               ; i * 256/24
        .byte floor(i*2731/256)
        .endr

; ---------------------------------------------------------------- floor colours: 84 lines x 24 phases
mkfloor:
        ldx #0
@line:  lda #<36557             ; distance of this line in grid cells, * 256: 36557 / (x + 1)
        sta p1
        lda #>36557
        sta p1+1
        stx t4
        inc t4
        lda #0
        ldy #16
-       asl p1
        rol p1+1
        rol a
        cmp t4
        bcc +
        sbc t4
        inc p1
+       dey
        bne -
        lda t5
        sec
        sbc p1
        sta t3                  ; difference to the line before
        lda p1
        sta flz,x
        sta t0
        sta t5
        ldy p1+1                ; thickness of a grid line: (difference + distance / 51) / 2
        sty t6
        asl a
        rol p1+1
        asl a
        rol p1+1
        lda p1+1
        clc
        adc t3
        adc t6
        lsr a
        tay
        cmp #50
        bcc +
        lda #50
+       sta t2
        tya                     ; and with its soft edge: one line more
        clc
        adc t3
        bcs +
        cmp #90
        bcc ++
+       lda #90
+       cpx #14                 ; too far away for lines
        bcs +
        lda #0
        sta t2
+       sta t3
        lda flc0,x
        and #$f0                ; everything is black at first
        sta t1
        ldy #23
@ph:    lda t0
        clc
        adc fph,y
        bpl +
        eor #$ff
+       cmp t3
        bcs @c0
        cmp t2
        lda #$d0
        bcc @put                ; middle of a grid line
        lda #$e0
        cpx #51                 ; its soft edge
        bcs @put
        cpx #37
        bcc @put
        lda #$f0
        bne @put
@c0:    lda t1
@put:   sta (flp),y
        dey
        bpl @ph
        lda flp
        clc
        adc #32
        sta flp
        bcc +
        inc flp+1
+       inx
        cpx #84
        beq +
        jmp @line
+       rts

; ---------------------------------------------------------------- 12 frames of glitter over the floor sprites
mkglit: ldx #9                  ; the ten blocks in the middle of the floor ...
@blk:   stx t1
        lda glsrc,x
        jsr blkadr
        lda p1
        sta p2
        lda p1+1
        sta p2+1
        ldx #11                 ; ... are copied for all 12 frames at once
@dst:   lda abase,x
        ldy t1
        cpy #4
        bcc +
        lda bbase,x
        sbc #4
        clc
+       adc t1
        jsr blkadr
        txa
        asl a
        tay
        lda p1
        sta colb,y
        lda p1+1
        sta colb+1,y
        dex
        bpl @dst
        ldy #63
        jsr copy
        ldx t1
        dex
        bpl @blk
        rts
glnext: inc gln
        lda gln
        cmp #84
        bcc glrts
        lda #3
        sta gln
        lda gph
        adc #20                 ; (C=1)
        sta gph
        inc gfr
        clc
glrts:  rts
; the streaks, one line per call: they follow the grid lines towards the viewer. C=1: all done
glit:   lda gfr
        cmp #12
        bcs glrts
        ldx gln
        lda rowof,x
        cmp grow_
        beq +
        jsr @cols
        ldx gln
+       lda flz,x               ; three streaks per grid cell
        asl a
        clc
        adc flz,x
        clc
        adc gph
        cmp #150
        bcs glnext
        lsr a
        lsr a
        lsr a
        tay
        lda glw,x
        sec
        sbc lens,y
        bcc glnext
        sta t0                  ; half width
        txa
        asl a
        asl a
        asl a
        clc
        adc gph
        tay
        lda fw_sin,y
        lsr a
        lsr a
        lsr a
        lsr a
        lsr a
        clc
        adc #44
        sta t1                  ; centre
        sec
        sbc t0
        sta t2                  ; from here (0-95, across sprites 2-5)
        lda t1
        sec
        adc t0
        sta t3                  ; to here
        ldy lineof,x
        lsr a
        lsr a
        and #$fe
        sta t1                  ; column of the right end * 2
        tax
        lda colb,x
        sta p0
        lda colb+1,x
        sta p0+1
        lda t3
        and #7
        tax
        lda rmask,x
        sta t0
        lda t2
        lsr a
        lsr a
        and #$fe
        cmp t1
        beq @one
        tax
        adc #<(chain+2)
        sta @in+1
        lda colb,x              ; left end
        sta p2
        lda colb+1,x
        sta p2+1
        lda t2
        and #7
        tax
        lda lmask,x
        ora (p2),y
        sta (p2),y
        ldx t1                  ; in between: jump into the middle of a row of STAs, leave it at a planted RTS
        lda #$60
        sta chain,x
        lda #$ff
@in:    jsr chain
        lda #$91
        sta chain,x
        lda t0                  ; right end
        bne @or
@one:   lda t2
        and #7
        tax
        lda lmask,x
        and t0
@or:    ora (p0),y
        sta (p0),y
        jmp glnext
; addresses of the 12 byte columns of row A
@cols:  sta grow_
        ldx gfr
        asl a
        bne @brow
        lda abase,x
        ldx #0
        ldy #24
        bne @cset
@brow:  adc bbase,x
        sec
        sbc #2
        ldx #6
        ldy #18
@cset:  sty t0
@c1:    pha
        jsr blkadr
        ldy #3
@c2:    lda p1
        sta colb,x
        lda p1+1
        sta colb+1,x
        inc p1
        inx
        inx
        dey
        bne @c2
        pla
        clc
        adc #1
        cpx t0
        bcc @c1
        rts
glsrc:  .byte B_FLOOR+2,B_FLOOR+3,B_FLOOR+4,B_FLOOR+5,B_FLOOR+19,B_FLOOR+20,B_FLOOR+35,B_FLOOR+36,B_FLOOR+51,B_FLOOR+52
lmask:  .byte $ff,$7f,$3f,$1f,$0f,$07,$03,$01
rmask:  .byte $80,$c0,$e0,$f0,$f8,$fc,$fe,$ff
lens:   .byte 12,7,4,3,2,1,1,0,0,0,0,1,1,2,3,4,6,9,13
rowof:  .rept 84,i
        .byte floor(i/21)
        .endr
lineof: .rept 84,i
        .byte (i%21)*3
        .endr
