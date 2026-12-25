; ---------------------------------------------------------------- phase 1: boot hijack
F_FALL  = 240                   ; the letters start to fall
F_OFF   = 336                   ; the tube is switched off

boot_hijack:
        lda #3
        sta CIA2_PRA
        lda #$15
        sta VIC_MEM
        lda #$1b
        sta VIC_CR1
        lda #LBLUE
        sta VIC_BORDER
        lda #BLUE
        sta VIC_BG0
        ldx #0                  ; old KERNALs leave empty cells blue
        lda #LBLUE
-       sta COLRAM,x
        sta COLRAM+$100,x
        sta COLRAM+$200,x
        sta COLRAM+$300,x
        inx
        bne -
        ; ---- find the last used line; keep room for the message
        lda #<($0400+24*40)
        sta p0
        lda #>($0400+24*40)
        sta p0+1
        ldx #24
@row:   ldy #39
@cell:  lda (p0),y
        and #$3f
        cmp #$20
        bne @found
        dey
        bpl @cell
        lda p0
        sec
        sbc #40
        sta p0
        bcs +
        dec p0+1
+       dex
        bne @row
@found: cpx #12                 ; X = last used line (enough for LOAD"*",8,1 and its messages)
        bcc @fits
        ; scroll up one line
        ldy #0
        sty p0
        lda #>$0400
        sta p0+1
        sta p1+1
        lda #40
        sta p1
        ldx #4
-       lda (p1),y
        sta (p0),y
        iny
        bne -
        inc p0+1
        inc p1+1
        dex
        bne -
        ldx #39
        lda #$20
-       sta $07c0,x
        dex
        bpl -
        jmp boot_hijack
@fits:  lda p0                  ; "READY." two lines below
        clc
        adc #80
        sta p0
        bcc +
        inc p0+1
+       ldy #5
-       lda ready,y
        sta (p0),y
        dey
        bpl -
        lda p0
        clc
        adc #40
        sta cptr
        sta lptr
        lda p0+1
        adc #0
        sta cptr+1
        sta lptr+1
        lda #0
        sta tsp
        sta tnext
        lda #<typist
        ldx #>typist
        jsr fw_sethook

        ; ---- the machine types; meanwhile prepare the lists and tables
        lda #0
        sta p0
        lda #>lists             ; lists, second screen, character set
        sta p0+1
        ldy #36
        lda #0
        jsr fillp
        jsr early               ; tables of the title that do not collide with phase 1
        ldx #224
        ldy #0
        jsr wait_t
        jsr mklist
        ldx #F_FALL
        ldy #0
        jsr wait_t
        lda #$8c                ; the same picture made of our own characters (we are in the lower border)
        sta VIC_MEM
        lda #2
        sta CIA2_PRA
        jmp falling

fillp:                          ; A -> Y pages at p0; X = Y = 0 on exit
        pha
        tya
        tax
        ldy #0
        pla
-       sta (p0),y
        iny
        bne -
        inc p0+1
        dex
        bne -
        rts

; wait for the first frame with fw_t >= X + 256*Y
wait_t: stx tmp
        sty tmp2
-       jsr fw_wait_frame
        lda fw_t
        cmp tmp
        lda fw_t+1
        sbc tmp2
        bcc -
        rts

ready:  .scr "READY."

; ---- the typist, called every frame
typist: lda fw_t+1
        bne @done
        lda fw_t
        cmp #236
        bcc +
@done:  lda fw_t+1
        bne @rts
        lda #$20
        bne @cur
+       cmp tnext
        bcc @blink
        ldx tsp
        lda script,x
        inc tsp
        cmp #$ff
        beq @nl
        cmp #$80
        bcs @wait
        ldy #0
        sta (cptr),y
        inc cptr
        bne +
        inc cptr+1
+       lda tnext
        clc
        adc #2
        sta tnext
@on:    lda #$a0
@cur:   ldy #0
        sta (cptr),y
@rts:   rts
@wait:  and #$7f                ; wait until frame n*4
        asl a
        asl a
        sta tnext
@blink: lda fw_t
        and #16
        beq @on
        lda #$20
        bne @cur
@nl:    ldy #0
        lda #$20
        sta (cptr),y
        lda lptr
        clc
        adc #40
        sta cptr
        lda lptr+1
        adc #0
        sta cptr+1
        bne @on

script: .byte $80+72/4
        .scr "1 MEGAHERTZ. "
        .byte $80+108/4
        .scr "64 KILOBYTES. "
        .byte $80+144/4
        .scr "16 COLOURS."
        .byte $80+176/4, $ff, $80+180/4
        .scr "THAT IS ALL WE NEED."
        .byte $80+248/4

NS      = 80                    ; letters in the air at the same time

; ---- copy the text to two screens made of our own characters and count the letters
; every letter gets 7 characters: whole, 3 upper parts (moved down by 2, 4, 6 lines), 3 lower parts
mklist: ldy #0
        sty gp
        sty gu
        sty gt
        sty rate
        sty rate+1
        iny
        sty ngl                 ; character 0 is empty
        lda #>($0400+999)       ; from the last cell to the first: if somebody left more than 36 different
        sta gp+1                ; characters on the screen, the new lines get theirs first
        lda #>(scr1+999)
        sta gu+1
        lda #>(scr2+999)
        sta gt+1
        ldy #<999
@cell:  sty col
        lda (gp),y
        tay
        and #$3f
        cmp #$20
        beq @next
        lda gmap,y
        bne @have
        lda ngl                 ; first time we see this letter
        cmp #1+36*7
        bcs @next
        sta gmap,y
        jsr mkchar
        lda ngl
        adc #7                  ; (C=0)
        sta ngl
        sbc #6
@have:  ldy col
        sta (gu),y
        sta (gt),y
        lda rate                ; letters per frame = number of letters / 64
        clc
        adc #4
        sta rate
        bcc @next
        inc rate+1
@next:  ldy col
        dey
        cpy #$ff
        bne @cell
        dec gu+1
        dec gt+1
        dec gp+1
        lda gp+1
        cmp #>$0400
        bcs @cell
        rts

; the 7 characters from number A on, letter Y
mkchar: ldx #>(chs/8)
        stx p2+1
        ldx #$d0/8
        stx p1+1
        ldx #3
-       asl a
        rol p2+1
        dex
        bne -
        sta p2
        tya
        ldx #3
-       asl a
        rol p1+1
        dex
        bne -
        sta p1
        sei
        lda #$33                ; character ROM
        sta $01
        ldy #7
-       lda (p1),y
        sta font8,y
        dey
        bpl -
        lda #$35
        sta $01
        cli
        stx tmp                 ; X = 0
@shift: ldy tmp
        ldx #0
@byte:  lda font8,x
        sta (p2),y
        iny
        tya
        and #7
        bne +
        tya                     ; the rest belongs to the lower part, 3 characters further
        clc
        adc #16
        tay
+       inx
        cpx #8
        bne @byte
        lda tmp
        clc
        adc #10
        sta tmp
        cmp #40
        bcc @shift
        clc
        rts

; ---- gravity: the letters move on the screen that is not shown, so the beam never meets a half-drawn one.
; The order looks accidental, but there are always the same number of letters in the air, and in a column
; the lowest one goes first
falling:
        ldx #39
-       txa
        ora #<(scr1+24*40)
        sta clo,x
        lda #>(scr1+24*40)
        sta chi,x
        dex
        bpl -
        inx
        stx ft
        stx bh
        stx slot
        stx dacc
        stx dacc+1
@frame: jsr fw_wait_frame       ; (we are in the lower border)
        lda bh                  ; show the finished screen, draw on the other one
        eor #>(scr2-scr1)
        sta bh
        asl a
        asl a
        eor #$ac
        sta VIC_MEM
        lda fw_t
        sec
        sbc #F_FALL             ; (fits in a byte)
        cmp #F_OFF-F_FALL-1
        bcc +
        jmp tube_off
+       inc ft
        ; ---- wipe the letters where this screen has them: at the place of two frames ago
        ldx #NS
@wipe:  ldy age-1,x
        beq @w1
        jsr place
        beq +
        lda #0                  ; that was below the picture: gone from both screens
        sta age-1,x
        beq @w1
+       tay
        sta (p2),y
        ldy #40
        sta (p2),y
@w1:    dex
        bne @wipe
        ; ---- let go of some more
        lda dacc
        clc
        adc rate
        sta dacc
        lda dacc+1
        adc rate+1
        sta dacc+1
@col:   lda dacc+1
        beq @draw
        ldy slot
        lda age,y
        bne @draw
        lda ct,x                ; 4 frames between two letters of a column
        cmp ft
        bcs @nx
        jsr fw_rnd
        and #3
        beq @nx
        lda clo,x
        sta p2
        lda chi,x
        sta p2+1
@up:    lda p2+1
        cmp #>scr1
        lda #$ff
        bcc @set                ; nothing left in this column
        ldy #0
        lda (p2),y
        ldy slot
        sta sc,y
        lda p2
        sta slo,y
        sbc #40                 ; (C=1)
        sta p2
        lda p2+1
        sta shi,y
        sbc #0
        sta p2+1
        lda sc,y
        beq @up
        lda p2
        sta clo,x
        lda p2+1
        sta chi,x
        lda #1
        sta age,y
        iny
        cpy #NS
        bcc +
        ldy #0
+       sty slot
        dec dacc+1
        clc
        lda ft
        adc #3
@set:   sta ct,x
@nx:    inx
        cpx #40
        bne @col
        ; ---- draw them all at the new place
@draw:  ldx #NS
@d:     ldy age-1,x
        beq @d1
        inc age-1,x
        iny
        iny
        jsr place
        bne @d1
        lda fph,y
        adc sc-1,x              ; (C=0)
        ldy #0
        sta (p2),y
        cmp sc-1,x
        beq @d1                 ; a whole letter
        adc #2                  ; (C=1) lower part
        ldy #40
        sta (p2),y
@d1:    dex
        bne @d
        jmp @frame

; p2 = where letter X-1 is Y-2 frames after its start, on the hidden screen; Z=0: below the picture, else A=0, C=0
place:  lda flo,y
        clc
        adc slo-1,x
        sta p2
        lda fhi,y
        adc shi-1,x
        ora bh
        sta p2+1
        and #4
        rts

; the fall, 0.6*t*t pixels: address of the row, piece of the letter
flo:    .rept 24,i
        .byte <(40*floor(0.6*max(0,i-2)*max(0,i-2)/8))
        .endr
fhi:    .rept 24,i
        .byte >(40*floor(0.6*max(0,i-2)*max(0,i-2)/8))
        .endr
fph:    .rept 24,i
        .byte floor(0.6*max(0,i-2)*max(0,i-2)/2)&3
        .endr

; ---- the picture tube is switched off: up to six raster splits per frame without bad lines
; (the display is enabled after line $30, so the window opens but no character line is ever fetched)
tube_off:
        sei
        lda #0
        sta $7fff               ; the idle byte
        sta ck
        lda #$40                ; screen at $5000 (sprite pointers)
        sta VIC_MEM
        ldx #63
-       lda #0
        cpx #6
        bcs +
        lda #$ff
+       sta dotspr,x
        dex
        bpl -
        ldx #7
-       lda #(dotspr-bank)/64
        sta scr+$3f8,x
        lda #WHITE
        sta VIC_SCOL,x
        dex
        bpl -
        jsr events
-       lda VIC_RASTER          ; go black where nobody can see it: between the lines 300 and 20
        bit VIC_CR1
        bmi @low
        cmp #20
        bcs -
        bcc @go
@low:   cmp #300-256
        bcc -
@go:    lda #0
        sta VIC_BG0
        sta VIC_BORDER
        lda #<tubeirq
        sta $fffe
        lda #>tubeirq
        sta $ffff
        lda #$ff
        sta VIC_IRQ
        cli
        rts

tubeirq:
        pha                     ; the writes land in the blanking although the start jitters by 7 cycles
        txa
        pha
        tya
        pha
        lda #$ff
        sta VIC_IRQ
        ldx evi
        lda ev20,x
        ldy ev21,x
        inc itm2                ; 20 cycles
        inc itm2
        inc itm2
        nop
        bit itm2
        sta VIC_BORDER
        sty VIC_BG0
        lda evl+1,x
        sta VIC_RASTER
        lda ev11,x
        sta VIC_CR1
        inc evi
        cpx evn
        beq @last
@out:   pla
        tay
        pla
        tax
        pla
        rti
@last:  jsr fw_tick
        inc ck
        lda ck
        cmp #26
        bcc +
        lda #0
        sta VIC_SPREN
        sta VIC_SPRXE
        sta VIC_XMSB
        lda #$0b
        sta VIC_CR1
        jsr fw_irq_default
        jmp @out
+       jsr events
        jmp @out

; build the list of splits for step ck
events: ldx #0
        stx evi
        ldy ck
        lda tubeh,y
        sta hh
        bne +
        jmp @dot
+        lda tubec,y
        sta c1
        lda tubed,y
        sta c2
        lda #150
        sec
        sbc hh
        cmp #49
        bcs @in
        ldy #$0b                ; the frame starts above the window
        sty itm
        ldy c1
        jsr @add
        lda #49
        ldy #$1b
        sty itm
        ldy c1
        jsr @add
        jmp @win
@in:    pha
        jsr @open
        pla
        ldy c1
        jsr @add
@win:   ldy ck
        lda tubew,y
        beq @end
        eor #$ff
        sec
        adc #150
        ldy c1
        jsr @add
        lda c2
        sta ev21-1,x
        ldy ck
        lda tubew,y
        clc
        adc #150
        ldy c1
        jsr @add
@end:   lda hh
        clc
        adc #150
        php
        ldy #0
        jsr @add
        plp
        bcc @fin
        lda ev11-2,x            ; split below line 255
        ora #$80
        sta ev11-2,x
@fin:   lda #<280
        ldy #$0b
        sty itm
        ldy #0
        jsr @add
        lda ev11-2,x
        ora #$80
        sta ev11-2,x
        dex
        stx evn
        lda evl                 ; first line of the next frame
        sta evl+1,x
        sta VIC_RASTER
        lda VIC_CR1
        and #$7f
        sta VIC_CR1
        rts
@open:  lda #49
        ldy #$1b
        sty itm
        ldy #0
@add:   sta evl,x               ; A = line, Y = colour
        tya
        sta ev20,x
        sta ev21,x
        lda itm
        sta ev11,x
        inx
        rts
        ; ---- the line shrinks to a dot (sprites)
@dot:   jsr @open
        txa
        pha
        ldy ck
        cpy #18
        bcs @one
        lda #$ff
        sta VIC_SPREN
        sta VIC_SPRXE
        lda dotst-13,y
        sta itm2
        lda dotx-13,y
        ldx #0
        stx itm
        stx VIC_XMSB
        ldy #0
-       sta VIC_SPR,y
        pha
        lda itm                 ; ninth bit
        lsr a
        ror VIC_XMSB
        lda #149
        sta VIC_SPR+1,y
        pla
        clc
        adc itm2
        bcc +
        inc itm
+       iny
        iny
        cpy #16
        bne -
        beq @dx
@one:   lda #1
        sta VIC_SPREN
        lda #0
        sta VIC_SPRXE
        sta VIC_XMSB
        lda #172
        sta VIC_SPR
        lda dotcol-18,y
        sta VIC_SCOL
        lda dotm-18,y
        sta dotspr+1
        sta dotspr+4
        lda dots-18,y
        sta dotspr
        sta dotspr+3
        lda dotr-18,y
        sta dotspr+2
        sta dotspr+5
@dx:    pla
        tax
        lda #$1b
        sta itm
        jmp @fin

;               0   1   2   3   4   5   6   7   8   9  10  11  12
tubeh:  .byte 126,112, 95, 77, 59, 43, 30, 20, 12,  7,  4,  2,  1, 0,0,0,0,0, 0,0,0,0,0,0,0,0
tubew:  .byte  92, 82, 70, 56, 43, 31, 21, 13,  7,  0,  0,  0,  0
tubec:  .byte  14, 14, 14, 14, 14, 14, 14, 14,  3,  3,  1,  1,  1
tubed:  .byte   6,  6,  6,  6,  6,  6,  6, 14, 14,  3,  1,  1,  1
;             13 14  15  16  17
dotx:   .byte 34,76,111,135,153
dotst:  .byte 36,24, 14,  7,  2
;              18  19  20  21  22  23  24  25
dots:   .byte $ff,$03,$00,$00,$00,$00,$00,$00
dotm:   .byte $ff,$ff,$7e,$3c,$18,$18,$18,$00
dotr:   .byte $ff,$c0,$00,$00,$00,$00,$00,$00
dotcol: .byte   1,  1,  1,  1, 15, 12, 11,  0
evn:    .byte 0
evl:    .fill 8,0
ev20:   .fill 8,0
ev21:   .fill 8,0
ev11:   .fill 8,0
