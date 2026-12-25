; ---------------------------------------------------------------- phase 2: the title

; tables that do not collide with the memory of phase 1
early:  ; ---- shaded tubes: 6 palettes x 8 depths x 32 lines, two palettes interleaved
        lda #0
        sta col
@pal:   lda col
        and #1
        sta p0
        lda col
        and #6
        ora #>ramps
        sta p0+1
        lda col
        asl a
        asl a
        asl a
        asl a
        sta tmp
        ldx #0
@sh:    lda shade,x
        ora tmp
        tay
        lda pals,y
        ldy #0
        sta (p0),y
        lda p0
        clc
        adc #2
        sta p0
        bcc +
        inc p0+1
+       inx
        bne @sh
        inc col
        lda col
        cmp #6
        bne @pal
        ; ---- glint: 7 tables that swap the two colours of the letters in a part of a byte
        ldx #0
        stx p0
        ldy #0
@tab:   lda gtpage,x
        sta p0+1
@swap:  tya
        lsr a
        sta tmp
        tya
        eor tmp
        and #$55
        sta tmp                 ; 1 = pixel pair 01 or 10
        asl a
        ora tmp
        and gtmask,x
        sta tmp
        tya
        eor tmp
        sta (p0),y
        iny
        bne @swap
        inx
        cpx #7
        bne @tab
        ; ---- screen: the two words are numbered column by column
        ldx #0
        lda #$ff
-       sta scr,x
        sta scr+$100,x
        sta scr+$200,x
        sta scr+$300,x
        inx
        bne -
        stx tmp                 ; (four columns = 28 characters per page, so that no column crosses a page)
        lda #3
        sta col
@col:   jsr @column
        lda tmp
        and #31
        cmp #28
        bne +
        lda tmp
        adc #3                  ; (C=1)
        sta tmp
+       lda col
        cmp #35
        bne @col
        lda #28                 ; the three outer columns are made of the characters that are left
        sta tmp
        jsr @column
        jsr @column
        lda #2
        sta col
@column:
        lda #<(scr+R1*40)
        sta p0
        lda #>(scr+R1*40)
        sta p0+1
        ldx #7
@cell:  ldy col
        lda tmp
        sta (p0),y
        lda p0+1
        pha
        lda p0
        pha
        clc                     ; same column, second word
        adc #<((R2-R1)*40)
        sta p0
        lda p0+1
        adc #>((R2-R1)*40)
        sta p0+1
        lda tmp
        sta (p0),y
        inc tmp
        lda tmp
        and #31
        bne +
        lda tmp
        ora #28
        sta tmp
+       pla
        clc
        adc #40
        sta p0
        pla
        adc #0
        sta p0+1
        dex
        bne @cell
        inc col
        rts

; A = position (0-239) -> A = HALF + HALF*sin, X kept
drum:   cmp #192
        bcc +
        sbc #192
+       cmp #96
        php
        bcc +
        sbc #96
+       cmp #49
        bcc +
        eor #$ff
        adc #96
+       tay
        plp
        bcs @up
        lda quart,y
        adc #HALF
        rts
@up:    lda #HALF
        sbc quart,y
        rts
quart:  .rept 49,i
        .byte round(HALF*sin(i*pi()/96))
        .endr

; depth A (0-7) for position X
setdep: pha
        and #3
        tay
        lda d64,y
        sta depl,x
        pla
        lsr a
        lsr a
        ora #>ramps
        sta deph,x
        rts
d64:    .byte 0,64,128,192
;       pixel pairs 0, 0-1, 0-2, all, 1-3, 2-3, 3
gtmask: .byte $c0,$f0,$fc,$ff,$3f,$0f,$03
gtpage: .byte $02,$03,$35,$36,$37,$3e,$3f

; everything else, while the screen is black
title:  ; ---- drum positions 0-191: line and depth
        ldx #0
-       txa
        jsr drum                ; first line of the tube
        asl a
        php
        clc
        adc #<tab
        sta posl,x
        lda #>tab
        adc #0
        plp
        adc #0
        sta posh,x
        txa
        clc
        adc #48                 ; cosine: 0 far - 7 near
        jsr drum
        lsr a
        lsr a
        lsr a
        lsr a
        lsr a
        jsr setdep
        inx
        cpx #192
        bne -
        ldx #0
        lda #>fw_font
        sta p0+1
        lda #>txf
        sta p1+1
        stx p0
        stx p1
        lda #2                  ; 2 x upper halves are at $5400, lower halves at $5600
        sta cnt
@pg:    ldy #0
@gl:    lda (p0),y              ; one row of the font -> two rows
        sta tmp
        tya
        pha
        and #7
        asl a
        sta tmp2                ; 0-14
        tya
        and #$f8
        sta p1
        lda tmp2
        cmp #8
        bcc +
        inc p1+1                ; lower half: +$200, -8
        inc p1+1
        sbc #8
+       tay
        lda tmp
        sta (p1),y
        iny
        sta (p1),y
        cpx #0
        lda tmp2
        cmp #8
        bcc +
        dec p1+1
        dec p1+1
+       pla
        tay
        iny
        bne @gl
        inc p0+1
        inc p1+1
        dec cnt
        bne @pg
        ; ----
        ldx #0
-       txa                     ; X = 0..255
        lda #0
        sta tab,x
        sta tab+$100,x
        sta tab+$10a,x           ; (one more pair: the last line loads the border colour)
        lda #WHITE              ; the logo starts white-hot
        sta c22,x
        lda #8+BLACK
        sta COLRAM,x
        sta COLRAM+$100,x
        sta COLRAM+$1d0,x
        lda #0
        sta COLRAM+RT*40,x
        sta COLRAM+RT*40+24,x
        inx
        bne -
        ldx #63
        lda #0
-       sta gdummy,x
        dex
        bpl -
        ldx #10                 ; the glint is parked outside of the logo
-       lda #<gdummy
        sta gpt,x
        lda #>gdummy
        sta gpt+1,x
        dex
        dex
        bpl -
        stx gpos
        stx obt
        ldx #7
        lda #0
-       sta txf+$3f8,x          ; character 255 of the three sets: blank
        sta chr1+$7f8,x
        sta chr2+$7f8,x
        sta idx,x
        dex
        bpl -
        jsr genk
        ldx #0
        jsr mkwave
genok:  ldx #<(T_HIT-3)
        ldy #>(T_HIT-3)
        jsr wait_t
        lda ck                  ; (the picture tube has to be off)
        cmp #26
        bcc genok
        ; ---- lock a CIA timer to the raster line, right after the music
        sei
        jsr lock
        cli
        ldx #<T_HIT
        ldy #>T_HIT
        jsr wait_t
        sei
        lda #0
        sta VIC_IRQEN
        sta VIC_SPREN
        sta bufx
        sta zero
        sta txm
        sta wph
        sta chofs
        sta chsel
        lda #1
        sta bufy
        lda #>fw_sin
        sta safe
        sta safe+1
        sta safe+2
        lda #63
        sta rva
        lda #127
        sta rvb
        ldx #7                  ; palettes of the first beat
        stx bt                  ; (beat 7 + 1 = the same as beat 0)
-       jsr nextpal
        dex
        bpl -
        lda #2
        sta CIA2_PRA
        lda #$40
        sta VIC_MEM
        lda #$18
        sta VIC_CR2
        lda #$1b
        sta VIC_CR1
        ldx #208                ; the interrupts are off now: once more what a deep stack may have hit
        jsr mkwave
        jsr logic
        jmp p2loop

mkwave: txa                     ; logo wave: x scroll 0-7, 128 steps per period
        asl a
        tay
        lda fw_sin,y
        lsr a
        lsr a
        lsr a
        lsr a
        lsr a
        ora #$18
        sta wave,x
        inx
        cpx #228
        bne mkwave
        rts

; ---- one frame
        .if (* & 255) > 200     ; the delay loop must not cross a page
        .align 256
        .endif
p2loop: lda #K0-2
        jsr rd                  ; wait for the line, get the timer
        bit VIC_CR1
        bmi p2loop              ; line 256+18
        sec                     ; and burn 0-6 cycles
        sbc vmin
        eor #7
        sta @b+1
@b:     bcs *+2
        cmp #$c9
        cmp #$c9
        cmp #$c9
        cmp $ea
        ldx #KDELAY
-       dex
        bne -
        .wait KTRIM
        tsx
        stx spsv
        ldx wph
        txs
        ldx bufx
        lda tab,x
        jmp kernel
        .assert floor(p2loop/256) == floor(kret/256), "delay loop crosses a page"
kret:   ldx spsv
        txs
        lda bufx
        sta bufy
        eor #1
        sta bufx
        lda #$40
        sta VIC_MEM
        jsr fw_tick
        jsr fw_over
        beq @end
        jsr logic
        jmp p2loop
@end:   sta $dc0e               ; (A=0) everything is black already
        lda #$0b
        sta VIC_CR1
        rts
KDELAY  = 11
KTRIM   = 4

; wait until the raster line is A (lines 0-255), return the timer
rd:     cmp VIC_RASTER
        bne rd
        lda $dc04
        rts

; timer A of CIA 1 counts 63 cycles for ever; vmin = value at the latest possible exit of rd
lock:   lda VIC_RASTER
        clc
        adc #2
        jsr rd
        ldx #5
-       dex
        bne -
        lda #62
        sta $dc04
        stx $dc05
        lda #$11
        sta $dc0e
        stx vmin
        ldx #40                 ; the largest value seen belongs to the earliest exit
@l:     txa
        and #7
        tay
-       dey
        bpl -
        lda VIC_RASTER
        clc
        adc #2
        jsr rd
        cmp vmin
        bcc +
        sta vmin
+       dex
        bne @l
        lda vmin
        sec
        sbc #6
        sta vmin
        rts

; palette of tube X for the next beat
nextpal:
        ldy bt
        iny
        sty tmp
        txa
        cpy #16
        bcc @fwd
        eor tmp
        lsr a
        txa
        bcc @fwd
        adc tmp                 ; (C=1)
        clc
        sbc #0
        jmp @k
@fwd:   sec
        sbc tmp
@k:     and #7
        cpy #16
        bcc +
        ora #8
+       tay
        lda pset,y
        ldy tmp                 ; bright bars this fast would flash too much:
        cpy #15                 ; all tubes are dim while they fold,
        beq @dim
        cpy #16                 ; and only the fire bursts out of the middle
        bne @set
        cmp #2
        beq @set
@dim:   lda #5
@set:   sta npal,x
        rts

; ---------------------------------------------------------------- once per frame, between two pictures
logic:  lda fw_left+1
        bne @run
        lda fw_left
        cmp #T_OUT+1
        bcs @run
        lda #T_OUT+1            ; the last two beats: 28 and 29
        sbc fw_left             ; (C=0)
        ldy #28
        cmp #24
        bcc +
        sbc #24
        iny
+       tax
        jmp @both
@run:   lda fw_beat
        sec
        sbc #T_HIT/24
        tay
        ldx fw_bfrm
@both:  sty bt
        stx r
        ; ---- tube k is 24 positions = 1 beat behind tube k-1: one passes the centre on every beat
        lda motion,y
        bne +
        jmp @steady
+        cmp #2
        beq @fold
        bcs @still
        stx tmp                 ; fan out: the spacing grows from 0 to 24
        lda spread,x
        bcc @sp
@fold:  lda #23                 ; fold: it shrinks again
        sbc r
        tay
        cmp r
        bcc +
        txa
+       lsr a
        sta tmp
        lda spread,y
@sp:    sta sp16+1              ; spacing = A/8
        lda #0
        ldy #3
-       lsr sp16+1
        ror a
        dey
        bne -
        sta sp16
        sty ac16
        lda tmp
        sta ac16+1
        ldx #0                  ; tubes 0-3 to one side
-       lda ac16+1
        sta idx,x
        lda ac16
        clc
        adc sp16
        sta ac16
        lda ac16+1
        adc sp16+1
        sta ac16+1
        inx
        cpx #4
        bne -
        sty ac16
        lda tmp
        sta ac16+1
        ldx #7                  ; tubes 7-4 to the other
-       lda ac16
        sec
        sbc sp16
        sta ac16
        lda ac16+1
        sbc sp16+1
        sta ac16+1
        bpl +
        clc
        adc #192
+       sta idx,x
        dex
        cpx #3
        bne -
        beq @moved
@still: ldx #0                  ; the last tube fades into the distance
        lda r
        lsr a
        eor #7
        cmp #8
        bcs +
        jsr setdep
        jmp @moved
+       lda #<gdummy            ; and is gone
        sta depl
        lda #>gdummy
        sta deph
        ldx #7
        lda #0
-       sta palh,x
        dex
        bpl -
        bmi @moved
@steady:
        lda bt
        and #16
        bne @cross
        txa
        ldx #0
        clc
-       sta idx,x
        adc #24
        inx
        cpx #8
        bne -
        beq @moved
@cross: lda bt                  ; formation 2: two drums turning against each other
        and #1
        tax
        beq +
        txa
        lda #24
+       clc                     ; 4 tubes forwards ...
        adc r
        ldy #4
-       sta idx,x
        adc #48
        inx
        inx
        dey
        bne -
        lda bt                  ; ... 4 backwards
        and #1
        eor #1
        tax
        beq +
        lda #24
+       sec
        sbc r
        ldy #4
        bcs +
        adc #192                ; only the first one can be on the other side of 0
        sta idx,x
        sbc #144                ; (C=1) -192 +48
        inx
        inx
        dey
+       clc
-       sta idx,x
        adc #48
        inx
        inx
        dey
        bne -
@moved: 
; ---- palettes change hands on the beat; they are prepared one by one before it
        ldy bt
        cpy obt
        bne @beat
        lda r
        sec
        sbc #15
        bcc @nopal
        cmp #8
        bcs @nopal
        tax
        jsr nextpal
        jmp @nopal
@beat:  sty obt
        cpy #16                 ; formation 2: gold runs in from the middle line
        bne +
        lda #63
        sta rva
        lda #chrome2-chrome22
        sta chsel
+       cpy #29                 ; the last tube keeps its colours
        bcs @nopal
        ldx #7
-       lda npal,x
        and #1
        sta pall,x
        lda npal,x
        and #6
        sta palh,x
        dex
        bpl -
        ; ---- text events
        lda txev,y
        beq +
        sta txm
        lda #0
        sta txp
+       ; ---- the glint runs through ONE in the first half of every bar, through MEGAHERTZ in the second
        tya
        lsr a
        bcs @nopal
        cpy #4
        bcc @nopal
        cpy #28
        bcs @nopal
        lsr a
        ldx #>chr1
        bcc +
        ldx #>chr2
+       stx gnp+1
        lda #0
        sta gnp
        sta gpos
@nopal: .rept 10,i
        lda gpt+2+i
        sta gpt+i
        .endr
        ldx #<gdummy
        ldy #>gdummy
        lda gpos
        cmp #32                 ; (columns 1-32)
        bcs @park
        inc gpos
        ldy gnp+1
        lda gnp
        tax
        adc #56                 ; (C=0)
        cmp #4*56
        bne +
        lda #0
        inc gnp+1
+       sta gnp
@park:  stx gpt+10
        sty gpt+11
        ; ---- logo wave, reflections
        lda fw_t
        and #127
        sta wph
        tax                     ; (the first two lines of the logo have no write of their own)
        lda wave,x
        sta VIC_CR2
        lda r                   ; the reflection jumps on the beat and settles
        lsr a
        eor #7
        cmp #8
        bcc +
        lda #0
+       sta chofs
        ; ---- chrome in / out, from the middle line
        lda bt
        beq @in0
        cmp #28
        bcc @in
        ldx rvb                 ; blank from the outside
        cpx #64
        bcc @text
        ldy #3
-       lda #0
        sta c22,x
        sta c23,x
        txa
        eor #127
        tax
        lda #0
        sta c22,x
        sta c23,x
        txa
        eor #127
        tax
        dex
        dey
        bne -
        stx rvb
        jmp @text
@in0:   lda r
        cmp #4
        bcc @text
@in:    ldx rva
        bmi @text
        ldy #4
        sty cnt
-       txa
        and #63
        ora chsel
        tay
        lda chrome22,y
        sta c22,x
        lda chrome23,y
        sta c23,x
        txa
        eor #127
        tax
        and #63
        ora chsel
        tay
        lda chrome22,y
        sta c22,x
        lda chrome23,y
        sta c23,x
        txa
        eor #127
        tax
        dex
        dec cnt
        bne -
        stx rva
        ; ---- text: columns appear and vanish from left to right with a soft edge
@text:  lda txm
        bne +
        rts
+       lda #2
        sta cnt
@k:     lda txp
        sec
        sbc cnt
        cmp #28
        bcs @nk
        tax
        lda cnt
        ldy txm
        cpy #1
        beq +
        eor #$ff                ; vanish: the same edge backwards, 2-A (C=1)
        adc #2
+       tay
        lda edge1,y
        sta COLRAM+RT*40+TCOL,x
        sta COLRAM+(RT+3)*40+TCOL,x
        lda edge2,y
        sta COLRAM+(RT+1)*40+TCOL,x
        sta COLRAM+(RT+4)*40+TCOL,x
        lda cnt
        bne +
        lda txm
        cmp #1
        bne @nk
        lda bt
        cmp #16
        bcs @setb
        lda txta,x
        ldy txta+28,x
        jmp @put
@setb:  lda txtb,x
        ldy txtb+28,x
        jmp @put
+       cmp #2
        bne @nk
        lda txm
        cmp #2
        bne @nk
        lda #$20
        tay
@put:   ora #$80
        sta scr+RT*40+TCOL,x
        ora #$c0
        sta scr+(RT+1)*40+TCOL,x
        tya
        ora #$80
        sta scr+(RT+3)*40+TCOL,x
        ora #$c0
        sta scr+(RT+4)*40+TCOL,x
@nk:    dec cnt
        bpl @k
        inc txp
        lda txp
        cmp #32
        bcc @out
        lda #0
        sta txm
@out:   rts

npal:   .fill 8,0
txm:    .byte 0                 ; 0 nothing, 1 appear, 2 vanish
txp:    .byte 0
edge1:  .byte BLUE,LBLUE,WHITE
edge2:  .byte BLUE,PURPLE,CYAN
txta:   .scr "    A COMMODORE 64 DEMO     "
        .scr "  985 248 CYCLES A SECOND   "
txtb:   .scr "ALL CODE, GRAPHICS AND MUSIC"
        .scr "       MADE BY CLAUDE       "

;       beat 0       4       8       12        16      20      24      28
motion: .byte 1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,2, 1,0,0,0,0,0,0,0,0,0,0,0,2,3
txev:   .byte 0,0,0,1,0,0,0,0,0,0,0,0,0,2,0,0, 0,1,0,0,0,0,0,0,0,0,2,0,0,0
spread: .rept 24,i
        .byte min(191,round(192*(1-pow(1-i/24,2.4))))
        .endr

; palette of tube k: formation 1, formation 2
pset:   .byte 0,1,0,4,0,1,0,3
        .byte 4,2,1,2,0,2,3,2                                   ; (the even ones turn one way, the fire the other)
pals:   .byte 0,0,6,6,6,14,6,14,14,3,14,3,3,1,3,1               ; 0 blue
        .byte 0,6,6,4,6,4,4,14,4,10,4,10,15,10,15,1             ; 1 purple
        .byte 0,9,9,2,9,2,2,8,2,8,8,7,8,7,7,1                   ; 2 fire
        .byte 0,6,6,4,6,14,4,14,14,15,14,15,3,1,1,1             ; 3 violet
        .byte 0,6,6,14,6,14,14,15,14,15,15,1,15,1,1,1           ; 4 ice
        .byte 0,0,0,6,0,6,6,6,6,6,6,4,6,4,4,4                   ; 5 dim, for the fold and the fan-out after it
        .align 16
dim:    .byte 0,4,9,6,6,6,6,2,9,9,6,6,6,6,6,6                   ; the glass behind the text
shade:  .incbin "data/shade.bin"
.include "data/chrome.inc"
