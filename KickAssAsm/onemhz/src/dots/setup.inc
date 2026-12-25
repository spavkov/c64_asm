
; ================================================================ bodies (main thread)
; the next body: unpack it and make two or four dots out of every entry: on opposite sides, and for the symmetric
; bodies (all but the first) also mirrored
; A = turned by this angle
get_body:
        sta m1
        lda #<half
        sta fw_dst
        lda #>half
        sta fw_dst+1
        jsr fw_depack           ; (fw_src stands behind the last one already)
        ldx #0
        txa
        clc
-       adc half+256,x          ; angles are stored as differences
        sta half+256,x
        clc
        inx
        bpl -
        ldx #0                  ; dot
-       txa
        lsr a
@h:     nop
        tay
        lda half,y
        sta newcls,x
        lda half+128,y
        sta newrow,x
        lda half+256,y
        sta m2
        txa
@m:     and #0
        beq +
        lda #0
        sec
        sbc m2
        sta m2
+       txa
        lsr a
        lda m2
        bcc +
        eor #$80
        clc
+       adc m1
        sta newph,x
        inx
        bne -
        lda #$4a                ; lsr a: planet and heart are symmetric
        sta @h
        lda #2
        sta @m+1
        rts

; work out where every dot will land; mx = angle at the first landing, goes on by one every two steps
; C=1: stopped, the scene is over
landing_points:
        ldx #0
        stx mi
        stx mt
@next:  ldx #MT
        jsr dotnr
        bcs @skip
        sta mk
        tax
        lda mt
        cmp #2
        beq @w
        lda newrow,x
        sta m1
        lda newcls,x
        and #$7f
        tay
        lda newph,x
        clc
        adc mx
        jsr @calc
        sta tx,x
        lda m5
        sta ty,x
        lda m4
        sta tevm,x
        jmp @skip
@w:     lda #0                  ; reflection: mirrored row, mirrored angle, turning backwards
        ldy newcls+WO,x         ; (the deepest ones are drawn last)
        bmi @none
        lda #32
        sbc newrow+WO,x
        sta m1
        lda #128
        sec
        sbc newph+WO,x
        sta tph+TW,x
        sec
        sbc mx
        jsr @calc
        sta tx+TW,x
        lda m5
        sta ty+TW,x
        lda m4
@none:  sta tevw,x
@skip:  lda body                ; (the first body does not turn yet)
        beq +
        lda mi                  ; every second step
        eor mt
        lsr a
        bcc +
        inc mx
+       ldx #MT
        jsr nextd
        bcc @next
        jsr leaving
        bcs @r
        lda mi
        cmp #NW
        bne @next
        clc
@r:     rts

@calc:  sta m2                  ; angle at the landing
        ldx evend,y
-       dex                     ; in which stretch is that
        cmp evth,x
        bcc -
        ldy stm,x               ; (the first one is the same as the last one)
        ldx stw,y
        stx m4
        lda evrow,x
        clc
        adc m1
        asl a
        asl a
        asl a
        sta m5
        lda evpage,x
        sta mq+1
        ldy m2
        lda (mq),y
        sta m3
        and #7
        ora m5
        sta m5                  ; y
        inc mq+1
        inc mq+1
        lda (mq),y
        ldx #$ff
-       inx
        asl a
        bcc -
        stx m2
        lda m3
        and #$f8
        ora m2                  ; x
        ldx mk
        rts

; ================================================================ colours
; row A of the colour RAM: mp
rowadr: asl a
        asl a
        asl a
        sta m1
        ldy #(>COLRAM)/4
        sty mp+1
        asl a
        rol mp+1
        asl a
        rol mp+1
        adc m1
        sta mp
        bcc +
        inc mp+1
+       rts
; ... and Y = last column with changing colours, m3 = first one - 1 (the mountains stay black)
span:   pha
        jsr rowadr
        pla
        tay
        lda #$ff
        sta m3
        cpy #13
        bcc @all
        cpy #16
        bcs @all
        lda mtl-13,y
        sta m3
        lda mtr-13,y
        tay
        rts
@all:   ldy #39
        rts
; row A gets one colour (number X)
wipe:   jsr span
        lda wcol,x
        bne +
        bit m3                  ; rows 13-15: black dots would show up in front of the glow
        bmi +
        lda #PURPLE
+
-       sta (mp),y
        dey
        cpy m3
        bne -
        rts
; next row of the body: 1+3+4+12+4+3+1 cells
paint_row:
        ldy body
        ldx paln,y
        txa
        ldy pr
        cpy #9
        bcc +
        adc #2                  ; (+3)
        cpy #13
        bcc +
        adc #2
        cpy #16
        bcc +
        adc #2
+       tay                     ; colours of the outer cells
        txa
        clc
        adc pr
        tax
        lda pal+12,x            ; colour in the middle
        sta c0
        lda pal,y
        sta c1
        lda pal+1,y
        sta c2
        lda pal+2,y
        sta c3
        lda pr
        jsr span
        cpy #39
        bne +
        ldy #33
        lda #5
        sta m3
+
-       ldx zone-6,y
        lda c0,x
        sta (mp),y
        dey
        cpy m3
        bne -
        inc pr
        rts
; colours of the bodies: 3 outer zones for the rows 0-8, 9-12, 13-15 and 16-23, then the middle of the 24 rows
; (the lower the row, the brighter: it stands in front of the glow; only the tip of the heart gets there)
pal:    .byte LBLUE,LBLUE,PURPLE, CYAN,LBLUE,PINK, WHITE,CYAN,PINK, LBLUE,LBLUE,LBLUE
        .byte LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,CYAN,WHITE,WHITE,WHITE,CYAN,WHITE,WHITE
        .byte WHITE,CYAN,LBLUE,LBLUE,CYAN,CYAN,LBLUE,BLUE
        .byte CYAN,CYAN,LBLUE, CYAN,CYAN,LBLUE, WHITE,CYAN,CYAN, LBLUE,LBLUE,LBLUE
        .byte WHITE,WHITE,WHITE,WHITE,WHITE,YELLOW,YELLOW,YELLOW,YELLOW,PINK,YELLOW,CYAN,CYAN,YELLOW,WHITE,WHITE
        .byte YELLOW,YELLOW,ORANGE,CYAN,LBLUE,LBLUE,LBLUE,BLUE
        .byte PINK,PINK,PINK, PINK,PINK,PINK, PINK,PINK,PINK, PURPLE,PURPLE,PURPLE
        .byte PINK,PINK,PINK,PINK,PINK,PINK,PINK,PINK,PINK,PINK,PINK,PINK,PINK,PINK,PINK,PINK
        .byte WHITE,PINK,PINK,PURPLE,PURPLE,PURPLE,PURPLE,PURPLE
; ================================================================ preparation while the screen is black
vx      = canvas                ; work page
erasem  = low7                  ; erase lists
RLEN    = 12+(glown_end-glown-1)*6+13*2+NM*3+FP/3*2*3+NS2*5+1
erasew  = erasem+RLEN
terase  = erasew+NW*3+FP/3*3+1
rowt    = terase+NT*3+1         ; page of a pixel row
tlo     = rowt+26*8             ; code address of a second line, low byte
evth    = tlo+NT+1              ; start angles of the stretches
        .assert evth+NS <= halospr, "low7"
flyw    = tslots+NT*BIG+1       ; code of the flights of the reflections
evrow   = flyw+FP/3*FLEN+1      ; row (-4) of a stretch
NS2     = starc_end-starc       ; stars inside the picture

setup:  ldx #zpend-$20-1
        lda #0
-       sta $20,x
        dex
        bpl -
        sta $7fff
        lda #3
        sta sgoal
        lda #$7f
        sta halo
        inc birth
        inc spd                 ; (as good as standing still)
        lda #<(COLRAM+17*40+35)
        sta gp
        lda #>(COLRAM+17*40+35)
        sta gp+1
        ; ---- tables for the plots
        lda #$80
        sta m1
        inx                     ; (x was $ff)
-       lda m3                  ; flight speed: distance / FD
        sta mulh,x
        lda m2
        sta mull,x
        lda m1
        clc
        adc #<SP256
        sta m1
        lda m2
        adc #>SP256
        sta m2
        bcc +
        inc m3
+       txa
        lsr a
        lsr a
        lsr a
        ora #>canvas
        sta rowt,x              ; (runs into the place of flyw, that is filled later)
        txa
        and #$f8
        sta colt,x
        txa
        and #7
        tay
        lda dotbits+8,y
        sta bitt,x
        lda #$ff
        sta headm,x
        sta headw,x
        inx
        bne -
        ; ---- orbit tables
        inc m4                  ; next free stretch number
        lda #>orbits
        sta m5
@orbit: ldx m6
        lda radii,x
        asl a
        sta m2
        lda #$80
        sta m3
        sta m1
        tay
        ldx #0
        lda m5
-       sta tp+1,x              ; the four pages, and once more for the other half of the circle
        sta tp+9,x
        sty tp+8,x
        adc #1
        inx
        inx
        cpx #8
        bcc -
        sta m5
        clc
        ldx #127                ; x position per sine value
-       lda m1
        sta vx,y
        eor #$ff
        sta vx,x
        lda m3
        adc m2
        sta m3
        bcc +
        inc m1
        clc
+       dex
        iny
        bne -
        lda m4
        sta m7
        ; half of the circle gives the other one, too (y = angle)
@ang:   ldx fw_sin+64,y
        lda vx,x                ; y = 32 + radius/4 * cos
        lsr a
        lsr a
        cmp m1                  ; the dot goes up: a new stretch starts with every row of characters (and at angle 0)
        bcs +
        and #$f8
        sta m1
        lsr a
        lsr a
        lsr a
        sbc #3                  ; (-4)
        ldx m4
        sta evrow,x
        tya
        sta evth,x
        inc m4
        bne @ang
+       ldx fw_sin,y            ; x = 128 + radius * sin
        eor vx,x                ; bits 3-7 of x, bits 0-2 of y
        and #7
        eor vx,x
        sta (tp),y
        sta (tp+2),y
        eor #$ff
        sta (tp+8),y
        sta (tp+10),y
        lda vx,x
        and #7
        cpy #65
        bcs +
        ldx m6
        cpx #3
        bcc +                   ; (not on the three smallest orbits)
        ora #8                  ; in front: three pixels
+       tax
        lda dotbits,x
        sta (tp+4),y
        sta (tp+6),y
        txa
        eor #15
        tax
        lda dotbits,x
        sta (tp+12),y
        sta (tp+14),y
        iny
        bpl @ang
        lda (tp),y              ; angle 128 is an exception: x = 128, not 127
        adc #7                  ; (carry is set)
        sta (tp),y
        sta (tp+2),y
        tya
        sta (tp+4),y
        sta (tp+6),y
        ; ---- stretches of the other half
        ldx m4
        ldy m4
-       dex                     ; the same way back: from 257-angle the row before the change
        cpx m7
        beq +
        lda #1                  ; (carry is set)
        sbc evth,x
        sta evth,y
        lda evrow-1,x
        sta evrow,y
        iny
        bne -
+       sty m4
        ; ---- links between the stretches: next one, row change, angle of the next change
        ldx m7
@links: txa                     ; x = this one, y = next one
        tay
        iny
        cpy m4
        bcc +
        ldy m7
        iny
+       tya
        sta stm,x
        txa
        sta stw,y
        lda evth,y
        sta stm+2*NS,x
        sec
        sbc #1
        sta stw+2*NS,y
        lda evrow,y
        sbc evrow,x
        sta stm+NS,x
        eor #$fe                ; (1 or -1)
        sta stw+NS,y
        lda tp+1
        sta evpage,x
        inx
        cpx m4
        bne @links
        txa
        ldx m6
        sta evend,x
        inx
        stx m6
        cpx #NC
        beq @clear
        jmp @orbit

        ; ---- clear canvas, sprites, screen and colours
@clear: jsr clear
-       sta COLRAM,x
        sta COLRAM+$100,x
        sta COLRAM+$200,x
        sta COLRAM+$2e8,x
        inx
        bne -

        ; ---- screen
        lda #2
        sta CIA2_PRA
        ldx #23                 ; row
@row:   txa
        jsr rowadr
        lda mp+1
        eor #>(COLRAM^screen)
        sta mp+1
        txa                     ; (the columns 0,1,30,31 of the canvas are never used by the bodies)
        asl a
        asl a
        asl a
        asl a
        asl a
        clc                     ; (rows 8-15 leave it set)
        adc #2
        ldy #6
-       sta (mp),y
        adc #1
        iny
        cpy #34
        bcc -
        sbc #34                 ; behind them the unused characters of the row above: moon and light on the water
        bcc +                   ; (not in the rows 0,8,16: there is the star)
-       iny
        adc #1
        sta (mp),y
        cpy #38
        bcc -
+       dex
        bpl @row
        lda #<side
        sta q
        lda #>side
        sta q+1
        lda #<(canvas+240)
        sta p
        ldx #>canvas
@g:     stx p+1
        ldy #31
-       lda (q),y
        sta (p),y
        dey
        bpl -
        lda q
        clc
        adc #32
        sta q
        bcc +
        inc q+1
+       inx
        cpx #(>canvas)+4
        bne +
        ldx #(>canvas)+16
+       cpx #(>canvas)+23
        bne @g
        jsr art
        ; ---- stars at the edge
        lda #$10
        sta canvas+8+3
        sta canvas+$800+8+3
        ldx #5
-       lda starl+10,x
        sta p
        lda starh+10,x
        eor #>(COLRAM^screen)
        sta p+1
        lda #1
        ldy #0
        sta (p),y
        dex
        bpl -
        ; ---- caption
        lda #<cap
        sta fw_src
        lda #>cap
        sta fw_src+1
        lda #<(sprites+64)
        ldx #>(sprites+64)
        ldy #0
        jsr fw_sprtext
        lda #<b_galaxy          ; the first body lies behind the text
        sta fw_src
        lda #>b_galaxy
        sta fw_src+1
        ; ---- code of the reflections, their flights, and the erase list for both
        lda #<slotw
        sta p
        lda #>slotw
        sta p+1
        lda #<erasew
        sta ep
        lda #>erasew
        sta ep+1
        ldx #0
-       jsr mkdot
        inx
        cpx #NW
        bne -
        jsr @end1
        lda #<flyw
        sta p
        lda #>flyw
        sta p+1
        ldx #2
-       jsr mkfly
        inx
        inx
        inx
        cpx #FP
        bcc -
        jsr @ends
        ; ---- the same for the body; its erase list paints the horizon at the same time
        lda #<slotm
        sta p
        lda #>slotm
        sta p+1
        lda #<erasem
        sta ep
        lda #>erasem
        sta ep+1
        ldx #0
        stx m1                  ; line
-       lda erasetop,x
        jsr mkbyte
        inx
        cpx #erasetop_end-erasetop
        bne -
        ldx #0                  ; dot
@line:  ldy m1
        lda glown,y
        sta m3
-       jsr mkdot
        inx
        dec m3
        bne -
        cpx #NM
        beq @last
        ldy m1
        lda glown,y
        cmp #13                 ; 13 * 4 cycles + 8: 3 more to fill the line
        bne +
        lda #$a6                ; ldx glow3 (the pattern does not need glow1 any more)
        cpy #5
        beq *+4
        lda #$24                ; bit zp
        jsr mkbyte
        lda #glow3
        jsr mkbyte
+       ldy m1
        lda glowc,y
        jsr mkbyte
        pha
        lda #$20
        jsr mkbyte
        lda #$d0
        jsr mkbyte
        pla
        jsr mkbyte
        lda #$21
        jsr mkbyte
        lda #$d0
        jsr mkbyte
        inc m1
        bne @line
@last:  jsr @end1
        lda #<flym
        sta p
        lda #>flym
        sta p+1
        ldx #0
-       jsr mkfly
        inx
        jsr mkfly
        inx
        inx
        cpx #FP
        bcc -
        ldx #NS2-1              ; and the stars inside the picture
-       lda #$a9
        jsr mkbyte
        txa
        and #7
        tay
        lda starb,y             ; (one pixel: smaller than any dot)
        jsr mkbyte
        lda #$8d
        jsr mkbyte
        lda starc,x
        jsr mkbyte
        txa
        and #7
        ora #>canvas
        jsr mkbyte
        dex
        bpl -
        jsr @ends
        ; ---- code for the second lines (over the pictures that are not needed any more)
        lda #<tslots
        sta p
        lda #>tslots
        sta p+1
        lda #<terase
        sta ep
        lda #>terase
        sta ep+1
        ldx #0
@t:     lda p
        sta tlo,x
        lda p+1
        sta thi,x
        cpx #NT
        beq @ends
        ldy #BIG-1
-       lda bigcode,y
        sta (p),y
        dey
        bpl -
        ldy #7
        jsr pat1
        lda #BIG
        jsr addp
        inx
        bne @t
@ends:  lda #$60
        jsr mkbyte
@end1:  lda #$60
        ldy #0
        sta (p),y
        rts

; code of dot X at p and its entry in the erase list
mkdot:  lda p
        sta slotlo,x
        lda p+1
        sta slothi,x
        ldy #0
        lda #$90                ; off: bcc over it (on: ldy offset,x)
        sta (p),y
        iny
        lda #SLOT-2
        sta (p),y
        ldy #3
        lda #$8c                ; sty into the erase list
        sta (p),y
        iny
        jsr pat1
        iny
        lda #$bd                ; lda bit,x
        sta (p),y
        ldy #9
        lda #$19                ; ora canvas,y
        sta (p),y
        ldy #12
        lda #$99                ; sta canvas,y
        sta (p),y
        dey
        dey
        lda #0
        sta (p),y
        ldy #13
        sta (p),y
        lda #SLOT
; p + A, and an entry of the erase list
addp:   clc
        adc p
        sta p
        bcc mkerase
        inc p+1
mkerase:
        ldy #0
        lda #$8d
        sta (ep),y
        iny
        lda #16                 ; (column 2: the unused columns belong to moon and light)
        sta (ep),y
        iny
        lda #HIDDEN
        sta (ep),y
        lda ep
        clc
        adc #3
        sta ep
        bcc +
        inc ep+1
+       rts
; a byte for the erase list
mkbyte: ldy #0
        sta (ep),y
        inc ep
        bne +
        inc ep+1
+       rts
; the address of the next entry of the erase list + 1 (+ A) into the code
pat1:   lda #1
pat:    clc
        adc ep
        sta (p),y
        iny
        lda #0
        adc ep+1
        sta (p),y
        rts

; code of flight X at p, and its erase list entry
mkfly:  txa                     ; zero page addresses of x and y: $e0-$e3 in the pattern
        asl a
        asl a
        adc #FZ-$e1
        sta m1
        ldy #FLEN-1
-       lda flycode,y
        cmp #$e0
        bcc +
        adc m1
+       sta (p),y
        dey
        bpl -
        lda p
        sta f_cl,x
        lda p+1
        sta f_ch,x
        lda #0
        sta f_on,x
        ldy #45                 ; where it notes its position
        jsr pat1
        ldy #35
        lda #2
        jsr pat
        lda #FLEN
        bne addp

flycode:
        bcc *+FLEN              ; off (on: lda #)
        lda $e0
        adc #0
        sta $e0
        lda $e1
        adc #0
        sta $e1
        tax
        clc
        lda $e2
        adc #0
        sta $e2
        lda $e3
        adc #0
        sta $e3
        tay
        lda rowt,y
        sta pp+1
        sta $1000
        tya
        and #7
        ora colt,x
        tay
        sty $1000
        lda bitt,x
        ora (pp),y
        sta (pp),y
        clc
flycode_end:
        .assert flycode_end-flycode == FLEN, "FLEN"
bigcode:
        lda orbits,x            ; the other line of a pair
        eor #1
        tay
        sty $ffff               ; into the erase list
        lda orbits+$200,x
        ora canvas,y
        sta canvas,y
        .assert *-bigcode == BIG, "BIG"
dotbits: .byte $c0,$60,$30,$18,$0c,$06,$03,$03  ; back: two pixels
        .byte $e0,$70,$38,$1c,$0e,$07,$07,$07   ; front: three
        .include "data/orbits.inc"
starc:  .byte $83,$2e,$d1,$e4,$12,$3d,$e0,$c3,$b6,$ca,$4b,$27,$b2,$cd  ; column * 8 + line; the rows are 0-7,0-7
starc_end:
starb:  .byte $80,$40,$20,$10,$08,$04,$02,$01
side:   .incbin "data/moon.bin"
        .incbin "data/path.bin"
        .fill max(0,setup+512+3*(TW+NW)-*-(setup_end-cap))     ; (room for the tables that replace all this)
cap:    .scr "384 DOTS AT 50 FPS"
        .byte $ff
b_galaxy: .incbin "data/galaxy.zx"
setup_end:
b_saturn: .incbin "data/saturn.zx"
b_heart:  .incbin "data/heart.zx"
code_end:

; ---- memory filled at run time: over the setup code when it is done, and behind the code
newcls  = setup
newrow  = newcls+256
newph   = newrow+256
TW      = 256                   ; (the values of the reflections follow one page behind those of the body)
tph     = newph                 ; start angles of the next body
tx      = tph+TW+NW             ; its landing points
ty      = tx+TW+NW
half    = tx                    ; (unpacked body)
        .assert ty+TW+NW <= setup_end, "overlay"

tevw    = code_end               ; stretch in which a reflection lands (0 = there is none)
vpage   = floor((tevw+NW+255)/256)*256
slothi  = vpage
bitt    = vpage+$100
colt    = vpage+$200
mull    = vpage+$300
mulh    = vpage+$400
NS      = 85                    ; room for stretches (81 are used)
stm     = vpage+$500            ; for the body: next stretch, +NS row change, +2*NS angle of the change
stw     = vpage+$600            ; the same backwards for the reflections
slotlo  = vpage+$700            ; code address of a dot (high byte: slothi)
thi     = vpage+$800
tevm    = thi+NT+1              ; stretch in which a dot lands
flym    = tevm+NM               ; code of the flights
        .assert flym+FP*2/3*FLEN+1 <= canvas, "tables too big"

; ================================================================ scenery
; (this code runs before these tables are filled)
* = thi
FC      = 4                     ; characters of the section in the middle that the canvas does not use
.macro fcode i
        .byte floor((i)/4)*32+((i)&3)+((i)&2)*14
.endm
; two tables that move to places where the VIC sees them but the viewer does not
mv1:
.logical sprites
; light level 0-3: sky glow and horizon
glowt:  .byte 0,0,0, 0,0, 0,0,0
        .byte 0,BLUE,BLUE, 0,BLUE, BLUE,BLUE,0
        .byte BLUE,PURPLE,PURPLE, BLUE,PURPLE, PURPLE,PURPLE,BLUE
        .byte BLUE,PURPLE,PINK, BLUE,PURPLE, PINK,PURPLE,BLUE
        .assert glev_end-glev == 8, "glowt"
zone:   .byte 3,2,2,2,1,1,1,1,0,0,0,0,0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,3
        .assert * <= sprites+64, "mv1"
.here
mv2:
.logical sprites+$1c0
glit:   .byte BLUE,LBLUE,BLUE,CYAN,LBLUE,WHITE,BLUE,LBLUE
capcol: .byte 0,DGREY,GREY,LGREY,WHITE,WHITE
mtl:    .byte 6,9,14
mtr:    .byte 33,29,24
; stars: place in the colour RAM. The first fourteen are inside the picture and drawn again in every frame, the others
; sit at the edge
starl:  .byte <$d814,<$d831,<$d86e,<$d898,<$d8a6,<$d8d3,<$d910,<$d934,<$d81a,<$d845
        .byte <$d851,<$d8f3,<$d803,<$d98c,<$d969,<$d966
starh:  .byte >$d814,>$d831,>$d86e,>$d898,>$d8a6,>$d8d3,>$d910,>$d934,>$d81a,>$d845
        .byte >$d851,>$d8f3,>$d803,>$d98c,>$d969,>$d966
        .assert * <= sprites+$1f8, "mv2"
.here
clear:  ldx #0
        txa
-       .rept 32,i
        sta canvas+$100*i,x
        .endr
        inx
        bne -
        rts
art:    ldx #63
-       lda mv1,x
        sta sprites,x
        lda mv2,x
        sta sprites+$1c0,x
        dex
        bpl -
        inx
-       lda sceno,x
        sta halospr,x
        inx
        bne -
        ; the pictures of the characters
        lda #<(sceno+256)
        sta q
        lda #>(sceno+256)
        sta q+1
@cell:  lda cello,x
        sta p
        lda cellh,x
        sta p+1
        ldy #7
-       lda (q),y
        sta (p),y
        dey
        bpl -
        lda q
        clc
        adc #8
        sta q
        bcc +
        inc q+1
+       inx
        cpx #cellh-cello
        bne @cell
        ; where they are
        ldx #5
-       lda #$ff
        sta canvas+$800+224*8,x
        sta canvas+$800+224*8+2,x
        lda fcodes,x
        sta screen+11*40,x
        lda fcodes+6,x
        sta screen+12*40,x
        lda fcodes+12,x
        sta screen+12*40+34,x
        lda fcodes+18,x
        sta screen+13*40+34,x
        lda #224
        sta screen+13*40,x
        sta screen+14*40,x
        sta screen+14*40+34,x
        sta screen+15*40,x
        sta screen+15*40+34,x
        lda #0
        sta screen+9*40+34,x
        sta screen+10*40+34,x
        sta screen+11*40+34,x
        ; sprites
        lda sprp,x
        sta screen+$3f8,x
        lda capp,x
        sta sprites+$1f8,x
        dex
        bpl -
        lda #$ff
        sta VIC_SPRPR
        lda #296-256
        sta VIC_SPR+12
        lda #53
        sta VIC_SPR+13
        lda #(halospr-canvas)/64
        sta screen+$3f8+6
        lda #1
        sta capon               ; (positions: see hook)
        lda #136
        sta VIC_SPR
        lda #184
        sta VIC_SPR+2
        lda #232
        sta VIC_SPR+4
        rts
CSP     = (sprites-canvas)/64
capp:   .byte CSP+2,CSP+4,CSP+6,CSP+1,CSP+3,CSP+5
GSP     = (glowspr-canvas)/64
sprp:   .byte GSP+1,GSP+1,GSP+1,GSP,GSP+1,GSP+2
fcodes: .rept 24,i
        fcode i+FC
        .endr
cello:  .rept 24,i
        .byte <((floor((i+FC)/4)*32+((i+FC)&3)+((i+FC)&2)*14)*8)
        .endr
        .byte 16
        .rept 4,i
        .byte 16+8*i
        .endr
        .rept 4,i
        .byte 208+8*i
        .endr
        .rept 9,i
        .byte 16+8*i
        .endr
        .rept 9,i
        .byte 168+8*i
        .endr
cellh:  .rept 24,i
        .byte >(canvas+$800+(floor((i+FC)/4)*32+((i+FC)&3)+((i+FC)&2)*14)*8)
        .endr
        .byte (>canvas)+13
        .fill 8,(>canvas)+14
        .fill 18,(>canvas)+15
sceno:  .incbin "data/scenery.bin"
; (from here on nothing is ever written over this page: the tables end below)
        .assert * >= flym+FP*2/3*FLEN+1, "tail"
startl: .byte <(384-205),<(768-205) ; frames at which the bodies start to change: complete at bar 4 and bar 8
starth: .byte >(384-205),>(768-205)
bigs:   .byte 48,56,112         ; number of second lines the time is good for
wcol:   .byte BLACK,BLUE,LBLUE
; the horizon: this code runs at the end of raster line 178, then the erase list goes on with the right number
; of entries per line between the colour changes (lines 179 and 187 have only 20 free cycles)
erasetop:
        sta VIC_MEM             ; (A = cs2; the last line of the sky is through, the first one of the sea not yet read)
        stx VIC_BORDER
        stx VIC_BG0
        lda #0
        nop
erasetop_end:
        .assert erasetop_end-erasetop == 12, "erasetop"
glown:  .byte 2,13,13,13,13,13,13,13,3,13,13,13,13,13,13,NM-174
glown_end:
        ; colours of lines 180-194: $8d black, $8e glow1 (from line 185 on: glow3), $8c glow2
glowc:  .byte $8e,$8c,$8e,$8c,$8c,$8e,$8c,$8e,$8e,$8d,$8e,$8e,$8d,$8e,$8d
paln:   .byte 0,36,72
; sprites 0-5: y = A
spry:   .rept 6,i
        sta VIC_SPR+1+2*i
        .endr
        rts
        .assert * <= canvas, "art"
