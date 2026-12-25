; Preparation. This memory is not used when the scene runs.
DEEP    = 16
hh      = $a800                 ; heights, 4 steps per level, + DEEP; 16 pages (row -1 and row 16 are copies)
q8      = $c900                 ; h/8, used while shading only
shtab   = $ca00
lvtab   = $cb00

* = $7000                       ; (the ray code goes there later)
ctl:    .incbin "data/ctl.bin"

* = sprs
        .incbin "data/spr.bin"

* = $9000
masks:  .incbin "data/masks.bin"

; variables of the preparation (the interrupt may run meanwhile)
dz      = evE0                  ; distance in 1/16 units
dp      = dz+2                  ; scale * distance
thr     = dz+4                  ; distance * 32 where the next level starts
sq      = dz+6                  ; scale
lev     = dz+7
pinc    = dz+8                  ; pixels per height level * 32
oinc    = dz+10                 ; map columns per 8 pixels * 32
r0      = dz+12
r1      = dz+13

init:   ldx #0                  ; blank pictures
        txa
-       .rept 12,i
        sta scr0+i*256,x
        .endr
        sta vars,x
        inx
        bne -
-       lda #8                  ; black, multicolour
        .rept 4,i
        sta COLRAM+i*250,x
        .endr
        inx
        cpx #250
        bne -
        ldx #7                  ; first character: sky or water
        lda #0
-       sta chhi,x
        sta chlo,x
        dex
        bpl -
        jsr mk_map
        jsr mk_dist
        jsr mk_proj
        jsr mk_small
        jsr mk_code
        jsr irq_on
        jmp mk_chars

irq_on: ldx #camend-camu-1
-       lda camini,x
        sta camu,x
        dex
        bpl -
        lda #$f8
        sta sptr
        lda #$43
        sta sptr+1
        lda #$ff
        sta newscr
        lda #$18
        sta VIC_CR2
        lda #$0f                ; clouds only, still off, light grey
        sta skex
        sta ccol
        jsr build_schedule
        ldx #0
        jsr start_sweep
        jsr fw_wait_frame
        sei
        lda #4
        sta VIC_RASTER
        lda #<irq_top
        sta $fffe
        lda #>irq_page
        sta $ffff
        lda #$ff
        sta VIC_IRQ
        cli
        rts

; ---------------------------------------------------------------- landscape: 64 x 16 control points -> 128 x 16 cells
; stored as 4 bit steps against a planar prediction
mk_map: ldx #0
-       lda #DEEP               ; there is depth below the water: heights are stored + DEEP
        sta hh+$0f00,x
        txa                     ; tables
        lsr a
        lsr a
        lsr a
        sta q8,x
        txa
        sec
        sbc #DEEP
        lsr a
        lsr a
        sta lvtab,x
        txa                     ; slope -> shade << 5
        eor #$80
        ldy #$20
        cmp #$80-24
        bcc +
        ldy #$40
        cmp #$80-8
        bcc +
        ldy #$60
        cmp #$80+9
        bcc +
        ldy #$80
        cmp #$80+24
        bcc +
        ldy #$a0
+       tya
        sta shtab,x
        inx
        bne -
        lda #16
        sta t1
@row:   lda #0
        sta t0                  ; sum of the steps
        tax
@pt:
@s:     lda ctl
        pha
        and #15
        jsr @step
        pla
        lsr a
        lsr a
        lsr a
        lsr a
        jsr @step
        inc @s+1
        bne +
        inc @s+2
+       cpx #128
        bne @pt
        ldx #0                  ; cells in between
@i1:    lda hh,x
        clc
@i2:    adc hh+2,x
        ror a
@o1:    sta hh+1,x
@o2:    sta hh+129,x
        inx
        inx
        bpl @i1
        lda @w+2
        sta @u+2
        inc @w+2
        inc @w2+2
        inc @i1+2
        inc @i2+2
        inc @o1+2
        inc @o2+2
        dec t1
        bne @row
        ldx #0
-       txa                     ; copies of the last and first row
        sec                     ; (the world is twisted: SHIFT cells to the side per round)
        sbc #SHIFT
        tay
        lda hh+$0f00,y
        sta hh-$100,x
        txa
        clc
        adc #SHIFT
        tay
        lda hh,y
        sta hh+$1000,x
        inx
        bne -
        ; light from the left
        lda #16
        sta t1
        sec
@sr:    ldx #128
@sc:
@d:     ldy hh+$100,x           ; the row behind
        lda q8,y
@r:     adc hh+2,x              ; (C=1)
@n:     ldy hh-$100,x           ; the row in front
        sbc q8,y                ; (C=0)
        sec
@l:     sbc hh-2,x
        tay
        lda shtab,y
@h:     ldy hh,x
        cpy #2+DEEP
        bcc @wat
        ora lvtab,y
@m1:    sta map,x
@m2:    sta map-128,x
        inx
        bne @sc
        inc @d+2
        inc @r+2
        inc @n+2
        inc @l+2
        inc @h+2
        inc @m1+2
        inc @m2+2
        dec t1
        bne @sr
        rts
@wat:   sty t0                  ; depth
        lda #3+DEEP
        sbc t0
        bcs @m1
@step:  tay
        lda @dt,y
        clc
        adc t0
        sta t0
        clc
@u:     adc hh+$0f00,x
@w:     sta hh,x
@w2:    sta hh+128,x
        inx
        inx
        rts
@dt:    .byte 0,2,<(-2),4,<(-4),6,<(-6),10,<(-10),16,<(-16),24,<(-24),36,<(-36),52

; ---------------------------------------------------------------- distance index -> scale, tables to use
mk_dist:
        ldx #11
-       lda @ini,x
        sta dz,x
        dex
        bpl -
        inx
@i:     lda thr+1               ; next distance level? (each 1.047 times farther)
        sta r1
        lda thr
        jsr shr5
        cmp dz
        lda r1
        sbc dz+1
        bcs +
        txa
        pha
        ldx #thr
        jsr grow
        pla
        tax
        inc lev
+       lda lev
        sta levpage,x
        lda sq
        sta s8,x
        lda #>fmt               ; haze
        cpx #156
        bcc +
        lda #(>fmt)+2
        cpx #210
        bcc +
        lda #(>fmt)+4
+       sta hazetab,x
        ldy #1                  ; steps of 2, 4, 8 sixteenth units
        cpx #128
        bcc +
        iny
        cpx #192
        bcc +
        iny
+       lda #1
        sta t0
        lda #0
        sta t1
        lda sq
-       asl a
        rol t1
        asl t0
        dey
        bne -
        adc dp
        sta dp
        lda t1
        adc dp+1
        sta dp+1
        lda dz
        clc
        adc t0
        sta dz
        bcc @q
        inc dz+1
@q:     lda dp+1
        cmp #>46080             ; = 16 * 180 * 16
        bcc +
        lda dp
        sbc dz
        sta dp
        lda dp+1
        sbc dz+1
        sta dp+1
        dec sq
        bne @q
+       inx
        beq +
        jmp @i
+       rts
@ini:   .word 177,177*255,7504
        .byte 255,>proj
        .word floor(HSTEP*F*(256*32)/(14*1.0234)),floor(8*14*1.0234*(256*32)/F)
F       = 180                   ; focal length in pixels
HSTEP   = 0.34                  ; units per height level

grow:   lda 1,x                 ; (X) += (X)/32 + (X)/64
        sta r1
        lda 0,x
        jsr shr5
        jsr @add
        lsr r1
        lda r0
        ror a
@add:   sta r0
        clc
        adc 0,x
        sta 0,x
        lda r1
        adc 1,x
        sta 1,x
        rts
shr5:   ldy #5                  ; r1:A / 32
shr:    lsr r1
        ror a
        dey
        bne shr
        sta r0
        rts

; ---------------------------------------------------------------- height and ray tables of 34 distances; 6 more height
; tables, each 0.7 times as high as the last one
mk_proj:
        ldx #pinc
        jsr @inc
        lda #$80                ; value .8
        sta uu
        lda #0
        tay
@w0:    sta proj,y              ; water is flat, the same for all 5 shades
        iny
        cpy #32
        bne @w0
        tay
        clc
@h:
@w1:    sta proj+32,y
@w2:    sta proj+64,y
@w3:    sta proj+96,y
@w4:    sta proj+128,y
@w5:    sta proj+160,y
        tax
        lda uu
        adc r0
        sta uu
        txa
        adc r1
        iny
        cpy #32
        bcc @h
        ldx #oinc
        jsr @inc
        asl a                   ; left end: 64.5 - 20 steps
        rol r1
        asl a
        rol r1
        sta r0
        lda #$80
        sta uu
        lda #64
        ldx #5
-       pha
        lda uu
        sec
        sbc r0
        sta uu
        pla
        sbc r1
        dex
        bne -
        pha
        ldx #oinc
        jsr @inc
        pla
        ldy #0
        clc
@w6:    sta proj+192,y
        tax
        lda uu
        adc r0
        sta uu
        txa
        adc r1
        iny
        cpy #41
        bcc @w6
        ldx #oinc
        jsr grow
@flat:  ldx #pinc               ; / 1.047: - 1/32 - 1/64 + 1/512
        jsr @inc
        jsr @sub
        lsr r1
        ror r0
        jsr @sub
        lda r0
        ldy #3
        jsr shr
        clc
        adc pinc
        sta pinc
        bcc +
        inc pinc+1
+       lda @w6+2
        cmp #(>proj)+NLEV-1
        bcc +
        inc lev                 ; (was >proj + 33)
        lda lev
        and #7
        bne @flat
+       ldx #12                 ; next page
-       inc @w1+2,x
        dex
        dex
        dex
        bpl -
        inc @w0+2
        inc @w6+2
        lda @w6+2
        cmp #(>proj)+NLEV+NFLAT
        beq +
        jmp mk_proj
+       rts
@inc:   lda 1,x
        sta r1
        lda 0,x
        jmp shr5
@sub:   lda pinc
        sec
        sbc r0
        sta pinc
        lda pinc+1
        sbc r1
        sta pinc+1
        rts
NLEV    = 34
NFLAT   = 6


; ---------------------------------------------------------------- brightness codes, squares, row tables
mk_small:
        ; byte = shade<<5 | height, haze class 0-2: code for even rays (bits 0-2) and odd rays (bits 3-5)
        lda #0
        tay                     ; haze * 6
@haze:  ldx #0
@b:     lda hazelev,y
@f0:    sta fmt,x
        asl a
        asl a
        asl a
@f1:    sta fmt+$100,x
        inx
        txa
        and #31
        bne @b
        iny
        cpx #192
        bne @b
        inc @f0+2
        inc @f0+2
        inc @f1+2
        inc @f1+2
        cpy #18
        bne @haze
        ; squares: f(x) = x*x/4 for x = 0..511, steps are (x+1)/2
        ldx #0
        stx p0
        stx p0+1
        stx t0                  ; x high
@sq:    lda p0
@q0:    sta sql,x
        lda p0+1
@q1:    sta sqh,x
        inx
        bne +
        inc @q0+2
        inc @q1+2
        inc t0
+       lda t0
        lsr a
        txa
        ror a
        clc
        adc p0
        sta p0
        bcc +
        inc p0+1
+       lda t0
        cmp #2
        bne @sq
        ldx #0                  ; f(x-255) for x = 0..511
        ldy #255
-       lda sql,y
        sta sqnl,x
        lda sqh,y
        sta sqnh,x
        dey
        inx
        bne -
-       lda sql+1,x
        sta sqnl+256,x
        lda sqh+1,x
        sta sqnh+256,x
        inx
        bne -
        ; height on the screen -> rows, position in the row
@r:     lda #0
        sta rowof,x
        sta subq,x
        sta sub3,x
        tay
        txa
        sec
        sbc #BIAS
        bcc @adr
        pha
        clc
        adc #4
        lsr a
        lsr a
        lsr a
        cmp #NR+1
        bcc +
        lda #NR
+       sta rowof,x
        pla
        pha
        and #7
        tay
        lda @sub8,y
        sta subq,x
        asl a
        adc subq,x
        sta sub3,x
        pla
        lsr a
        lsr a
        lsr a
        tay
@adr:   lda @rl,y               ; screen address
        sta rlo,x
        lda @rh,y
        sta rhi,x
        inx
        bne @r
        stx t0                  ; prod: f<<5 | d -> d*f/7.  t0 = f*2
@pf:    ldy #0
        lda #7
        sta t1
@pd:    tya
        sta prod,x
        lda t1
        clc
        adc t0
@pm:    cmp #14
        bcc +
        sbc #14
        iny
        bcs @pm
+       sta t1
        inx
        txa
        and #31
        bne @pd
        inc t0
        inc t0
        txa
        bne @pf
        ldx #159
-       lda @tupd,x
        sta tup,x
        dex
        cpx #255
        bne -
        ldx #NR+NR+1            ; empty rays
        lda #0
-       sta arr0,x
        dex
        bpl -
        rts
@sub8:  .byte 0,0,0,1,1,1,2,2
@rl:    .rept 24,i
        .byte i<16 ? <(scr0+(24-i)*40) : 0
        .endr
@rh:    .rept 24,i
        .byte i<16 ? >(scr0+(24-i)*40) : >dummy
        .endr
@tupd:  .rept 160,i             ; depth i>>4, height i&15
        .byte 32*floor(7*(2*(i>>4)+1)/(2*(i>>4)+1+8*(i&15)+4)+0.5)
        .endr
hazelev: .byte 0,1,2,3,4,5, 0,2,3,3,4,5, 0,3,3,3,4,4

; ---------------------------------------------------------------- generated code
.macro vblock ch,cw,arr,hd
@v0:    ldx.w $00c0,y           ; ray -> column of the map row
        ldy.w $0000,x           ; map
        lda.w $0000,y           ; height on the screen
        adc #0                  ; (C=1)
        cmp e
        bcs @ok
        ldy c
        jmp ch+SH
@shore: jsr hd
        jmp cw+SW
@ok:    ldx e
        sta e
        lda.w $0000,y           ; brightness
        eor prev
        beq @same
        sta dd
        eor prev
        beq @shore
        sta prev
        ldy.w rowof,x
        lda dd
        eor.w arr,y
        sta.w arr,y
@same:  ldy c
.assert *-@v0 == SV, "v block"
.endm
.macro hblock cv,cw,hv
@h0:    ldx.w $00c0,y
        ldy.w $0000,x
        lda.w $0000,y
        adc #0                  ; (C=0)
        cmp e
        bcc @no
        ldx.w $0000,y
        jsr hv
        bne @tv
        jmp cw+SW
@tv:    jmp cv+SV
@no:    ldy c
.assert *-@h0 == SH, "h block"
.endm
.macro wblock cv,ch,hu
@w0:    ldx.w $00c0,y
        ldy.w $0000,x
        lda.w $0000,y
        adc #0                  ; (C=1)
        cmp e
        bcs @ok
        ldy c
        jmp ch+SH
@ok:    ldx.w $0000,y
        beq @sm
        sta en
        lda #0                  ; (height of the water here)
        jsr hu
        jmp cv+SV
@sm:    sta e
        sty wd
        ldy c
.assert *-@w0 == SW, "w block"
.endm
tmpl:   vblock chH0,chW0,arr0,hd0
        vblock chH1,chW1,arr1,hd1
        hblock chV0,chW0,hv0
        hblock chV1,chW1,hv1
        wblock chV0,chH0,hu0
        wblock chV1,chH1,hu1
ptmpl:  lda tpage
        .rept 2,i
        sta chV0+2+i*(chV1-chV0)
        sta chH0+2+i*(chH1-chH0)
        sta chW0+2+i*(chW1-chW0)
        .endr
        lda hpage
        .rept 2,i
        sta chV0+8+i*(chV1-chV0)
        sta chH0+8+i*(chH1-chH0)
        sta chW0+8+i*(chW1-chW0)
        .endr
        lda tlo
        .rept 2,i
        sta chV0+4+i*(chV1-chV0)
        sta chH0+4+i*(chH1-chH0)
        sta chW0+4+i*(chW1-chW0)
        .endr
        lda thi
        .rept 2,i
        sta chV0+5+i*(chV1-chV0)
        sta chH0+5+i*(chH1-chH0)
        sta chW0+5+i*(chW1-chW0)
        .endr
        lda tfmt
        sta chV0+32
        sta chH0+17
        sta chW0+22
        ora #1
        sta chV1+32
        sta chH1+17
        sta chW1+22
        lda tbase
        sta chH0+10
        sta chH1+10
        sec
        sbc #1
        .rept 2,i
        sta chV0+10+i*(chV1-chV0)
        sta chW0+10+i*(chW1-chW0)
        sta chW0+28+i*(chW1-chW0)
        .endr
        rts
.assert *-ptmpl == PSIZE, "patcher size"
.assert (hv0&255)!=$4c && (hv1&255)!=$4c && (hd0&255)!=$4c && (hd1&255)!=$4c && (hu0&255)!=$4c && (hu1&255)!=$4c, "an address looks like a jmp"

mk_code:
        lda #<tmpl
        sta p0
        lda #>tmpl
        sta p0+1
        ldx #0
@ch:    lda @chl,x
        sta p1
        lda @chh,x
        sta p1+1
        lda @len,x
        ldy #$4c
        jsr @expand
        lda #$4c                ; end: jmp fin
        ldy #0
        sta (p1),y
        iny
        lda @finl,x
        sta (p1),y
        iny
        lda @finh,x
        sta (p1),y
        lda p0                  ; next template
        clc
        adc @len,x
        sta p0
        bcc +
        inc p0+1
+       inx
        cpx #6
        bne @ch
        lda #<patch
        sta p1
        lda #>patch
        sta p1+1
        lda #PSIZE
        ldy #$8d
        jsr @expand
        jmp mk_comb
@chl:   .byte <chV0,<chV1,<chH0,<chH1,<chW0,<chW1
@chh:   .byte >chV0,>chV1,>chH0,>chH1,>chW0,>chW1
@len:   .byte SV,SV,SH,SH,SW,SW
@finl:  .byte <fin0,<fin1,<fin0,<fin1,<fin0,<fin1
@finh:  .byte >fin0,>fin1,>fin0,>fin1,>fin0,>fin1

; NS copies of the A bytes at p0 to p1; the address after every opcode Y moves on by one block per copy
@expand:
        sta t0
        sty t1
        lda p0+1
        pha
        lda p0
        pha
        txa
        pha
        ldx #NS
@copy:  ldy #0
@by:    lda (p0),y
        sta (p1),y
        iny
        cmp t1
        bne @nf
        cpx #NS                 ; the first copy stays as it is
        beq @nf
        iny
        lda (p0),y              ; blocks are SV, SH or SW bytes long
        cmp #>chH0
        lda #SV
        bcc +
        lda (p0),y
        cmp #>chW0
        lda #SH
        bcc +
        lda #SW
+       dey
        clc
        adc (p0),y
        sta (p1),y
        iny
        lda (p0),y
        adc #0
        sta (p1),y
        iny
@nf:    cpy t0
        bcc @by
        lda p1
        sta p0
        clc
        adc t0
        sta p1
        lda p1+1
        sta p0+1
        adc #0
        sta p1+1
        dex
        bne @copy
        pla
        tax
        pla
        sta p0
        pla
        sta p0+1
        rts

; summing up: 2 x 3 routines of 16 rows   eor old / eor new / sta screen,y / stx old
mk_comb:
        lda #<comb
        sta p1
        lda #>comb
        sta p1+1
        ldx #0                  ; 0-2: clears arr1, 3-5: clears arr0
@r:     stx t0
        txa
        cmp #3
        bcc +
        sbc #3
+       asl a                   ; buffer * 4
        asl a
        ora #>(scr0+24*40)
        sta p2+1
        lda #<(scr0+24*40)
        sta p2
        lda #arr1
        ldy #arr0
        cpx #3
        bcc +
        lda #arr0
        ldy #arr1
+       sta p0
        sty p0+1
        ldx #NR
@row:   ldy #0
        lda #$45
        sta (p1),y
        iny
        lda p0
        sta (p1),y
        iny
        lda #$45
        sta (p1),y
        iny
        lda p0+1
        sta (p1),y
        iny
        lda #$99
        sta (p1),y
        iny
        lda p2
        sta (p1),y
        iny
        lda p2+1
        sta (p1),y
        iny
        lda #$86
        sta (p1),y
        iny
        lda p0
        sta (p1),y
        inc p0
        inc p0+1
        lda p2
        sec
        sbc #40
        sta p2
        bcs +
        dec p2+1
+       lda p1
        clc
        adc #9
        sta p1
        bcc +
        inc p1+1
+       dex
        bne @row
        ldy #0
        lda #$86                ; the mark above the last row
        sta (p1),y
        iny
        lda p0
        sta (p1),y
        iny
        lda #$4c                ; jmp back
        sta (p1),y
        ldx #<back0
        lda #>back0
        ldy t0
        cpy #3
        bcc +
        ldx #<back1
        lda #>back1
+       ldy #4
        sta (p1),y
        dey
        txa
        sta (p1),y
        lda p1
        clc
        adc #5
        sta p1
        bcc +
        inc p1+1
+       ldx t0
        inx
        cpx #6
        beq +
        jmp @r
+       rts


; ---------------------------------------------------------------- characters: 72 blends, 168 ridge pieces, 5 for the sky, 8 stars
; a level (1-5) is the character that blends it with itself, level 0 is the first character: sky or water
mk_chars:
        ldx #103                ; sky
        lda #0
-       sta chhi+SOLID*8,x
        dex
        bpl -
        ldx #31
-       lda masks+176,x
        sta chhi+G0*8,x
        dex
        bpl -
        ldx #7                  ; stars
-       ldy @stl,x
        lda @stp,x
        sta chhi+$7c0,y
        dex
        bpl -
        lda #>chlo
        jsr @zone
        lda #$4a                ; (lsr a: only two colours there)
        sta @half
        lda #<@pfar
        sta @pix+1
        lda #>chhi
@zone:  sta @base+1
        ldx #$2d                ; blends: number = left | right<<3
@sol:   stx slot
        txa
        lsr a
        lsr a
        lsr a
        sta t1                  ; right
        txa
        and #7
        sta t0                  ; left
        tay
        beq @sharp
        lda t1
        bne @blend
@sharp: jsr @levels             ; one side is sky or water: sharp border in the middle
        ldx slot
        lda #<(masks+168)
        jsr @edge
        jmp @odd
@blend: jsr @chadr
        lda t1                  ; brightness * 8 at pixel x: 8*left - 8 + (right-left) * (2x+1)
        sec
        sbc t0
        sta dl
        lda t0
        asl a
        asl a
        asl a                   ; (C=0)
        adc #<(-8)
        clc
        adc dl
        sta dr
        asl dl
        ldx #0
@row:   lda dr
        sta ei
@px:    lda ei
@half:  nop                     ; (patched)
        clc
        adc @bay,x
        lsr a
        lsr a
        lsr a
        lsr a
        tay
@pix:   lda @pnear,y            ; (patched)
        asl code
        asl code
        ora code
        sta code
        lda ei
        clc
        adc dl
        sta ei
        inx
        txa
        and #3
        bne @px
        txa
        lsr a
        lsr a
        adc #3                  ; (C=0)
        tay
        lda code
        sta (p1),y              ; row + 4 and row
        dey
        dey
        dey
        dey
        sta (p1),y
        cpx #16
        bne @row
@odd:   lda p1                  ; the same for odd columns: number = right | left<<3 | $40
        sta uu
        lda p1+1
        sta uu+1
        lda t0
        asl a
        asl a
        asl a
        ora t1
        ora #$40
        tax
        jsr @chadr
        ldy #7
-       lda (uu),y
        sta (p1),y
        dey
        bpl -
        ldx slot
-       dex
        bmi @ridge
        txa
        and #7
        cmp #6
        bcs -
        jmp @sol
@ridge:
        ; ridge pieces
        inx
        stx slot                ; pair*21 + shape
        stx p2                  ; next character
        lda #7
        sta p2+1
@pair:  ldx p2+1
        cpx #2                  ; (the last three have bit 7)
        bne +
        lda #128
        sta slot
+
        lda @la,x
        sta t0
        lda @lb,x
        sta t1
        jsr @levels
        lda #<masks
@shape: pha
        ldx p2
@free:  cpx #$80                ; a number that no blend uses
        bcs @ok
        txa
        and #7
        cmp #6
        bcs @ok
        txa
        and #$3f
        cmp #$30
        bcs @ok
        inx
        bne @free
@ok:    txa
        ldy slot
        sta chtab,y
        inc slot
        inx
        stx p2
        dex
        pla
        pha
        jsr @edge
        pla
        clc
        adc #8
        cmp #<(masks+168)
        bne @shape
        dec p2+1
        bpl @pair
        rts

; character X = level t0 where the mask A is set, level t1 elsewhere
@edge:  sta @ma+1
        jsr @chadr
        ldy #7
@pa:    lda $ffff,y
@pb:    eor $ffff,y
@ma:    and masks,y
@pc:    eor $ffff,y
        sta (p1),y
        dey
        bpl @pa
        rts
@levels:
        lda t0
        jsr @level
        sta @pa+2
        stx @pa+1
        lda t1
        jsr @level
        sta @pb+2
        stx @pb+1
        sta @pc+2
        stx @pc+1
        rts
@level: sta r0                  ; level * 9 = character
        asl a
        asl a
        asl a
        adc r0                  ; (C=0)
        tax
        jsr @chadr
        ldx p1
        rts
@chadr: lda #0                  ; X = character -> p1
        sta p1+1
        txa
        asl a
        rol p1+1
        asl a
        rol p1+1
        asl a
        rol p1+1
        sta p1
        lda p1+1
@base:  adc #0                  ; (C=0)
        sta p1+1
        rts
@la:    .byte 0,0,0,5,1,5,3,1   ; from the last pair to the first
@lb:    .byte 5,3,1,1,5,0,0,0
@bay:   .byte 15,7,13,5, 3,11,1,9, 12,4,14,6, 0,8,2,10
@pnear: .byte 2,3,1
@pfar:  .byte 3,2
@stl:   .byte 1,11,21,28,34,46,53,58
@stp:   .byte $30,$03,$c0,$0c,$30,$c0,$0c,$03
.assert * <= $a000, "init code"
