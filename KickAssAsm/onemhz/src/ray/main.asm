; RAY - mirror balls over an endless moving floor, 50 frames per second.
;
; Camera and balls stand still, only the floor moves. gen.rs has traced the rays once: every 4x4
; pixel sample of the live part knows which floor texel it sees (directly or in a ball) and through
; which filter. From that the C64 builds one long piece of code per scene:
;       lda shade+texel,y  ora ..  ora ..  ora ..  sta screen+n      (about 530 characters)
; and runs it every frame with Y = position of the floor. The texture itself is live, too: the C64
; computes its blurred versions for the distance and rewrites the tables while they are on the screen.
; The upper rows are ordinary multicolour characters, black x-expanded sprites smooth the balls.
.include "../fw/c64.inc"

CIA1_TA  = $dc04
CIA1_CRA = $dc0e
tnear   = $0200                 ; floor texture, 256 texels of 2 bits
ts4     = $0300                 ; sums of four texels one behind the other
bufi    = $0401                 ; generator: texel numbers of 2x80 samples (low byte 1: see mirror)
bufc    = $0500                 ; and their classes
sqt     = $0500                 ; ball overlay: squares
bcol    = $0600                 ; border colour from every raster interrupt on
bank    = $4000
live    = $4000                 ; characters: all 2x2 blocks of the 4 levels
art_a   = $4800
art_b   = $5000
idx     = $5000                 ; differences of the texel numbers that are stored
zigzag  = $3f00                 ; floor tile made at the start
sbuf    = $5600
screen  = $5800
capspr  = $5c00
ovl_a   = $5e00                 ; 9 sprites
ovl_b   = $6040                 ; 14 sprites
rowl    = $66e0                 ; start of the generated code of every row (scene b from 14 on)
rowh    = $6700
adrl    = $6720                 ; screen address of every row
adrh    = $6740
tabs    = $6800                 ; 4 shades * 4 positions * 512: near, shadow, blurred, far
mtab    = $8800                 ; 5 pairs * 2 lines * 512: two neighbours at once
code    = $9c00                 ; generated code of both scenes, 12K

D018_LIVE = ((screen-bank)/64) | ((live-bank)/1024)
FXP     = (fx-bank)/64          ; 12 sprites: shooting star, 4 birds, 4 glints, 2 with stars, highlight
HORROW  = 10                    ; character row below the horizon
.include "data/b.inc"           ; (addresses, from gen.rs)

.virtual $20
srcp:   .res 2                  ; --- parameters of the scene being prepared (order as in params)
cp:     .res 2
clsp:   .res 2
c1:     .res 2
c2:     .res 2
ypix:   .res 1
nart:   .res 1
nlive:  .res 1
ballc:  .res 1
rowi:   .res 1
turn:   .res 1
nxt:    .res 1
ixp:    .res 1
prev:   .res 1
par     = srcp                  ; (the parameters of a ball take the place of the last ones)
PAR     = 19
bptr    = par+PAR-10
bstr    = bptr+2
bcol_   = bptr+4
blin    = bptr+5
boy     = bptr+6
box     = bptr+7
bs      = bptr+8
bo      = bptr+9
dp:     .res 2                  ; --- main thread
dst:    .res 2
num:    .res 2
u:      .res 2
du:     .res 2
w:      .res 2
dw:     .res 2
sky:    .res 1
cx:     .res 1
acc:    .res 1
step:   .res 1
step2:  .res 1
hi:     .res 1
val:    .res 1
tmp:    .res 1
ti:     .res 1
yofs:   .res 1                  ; --- interrupt (cleared at the start from here on)
parx:   .res 1                  ; next parameters
t8:     .res 1                  ; fw_t / 8
sti:    .res 1                  ; next job of the main thread
glow:   .res 1                  ; colour of the dark floor tiles
irqi:   .res 1
pend:   .res 1
exm:    .res 1                  ; extra sprites in use
rlim:   .res 1                  ; number of rows to compute
sepf:   .res 1                  ; 1: new number, valid from the next picture on
cur:    .res 1                  ; open rows on each side of the horizon
curd:   .res 1
cr1:    .res 1
capcol: .res 1
caplev: .res 1
capdir: .res 1
evi:    .res 1
xp:     .res 2                  ; camera
ip:     .res 2
iq:     .res 2
it:     .res 1

dirq:   .res 1                  ; --- parameters of the scene on display (order as in shows)
dart:   .res 1
dfirst: .res 1
dlive:  .res 1
drow:   .res 1
dl2:    .res 1
doy:    .res 1
dmask:  .res 1
dbg1:   .res 1
dbg2:   .res 1
dxe:    .res 1
dptr:   .res 8
.endv

.macro emit
        sta (dst),y
        iny
.endm

* = $2000
part_main:
        lda #0
        sta VIC_BG0
        tax
-       sta bcol,x
        cpx #yofs
        bcc +
        sta $00,x               ; interrupt variables
+       inx
        bne -
        lda #2
        sta CIA2_PRA
        ; a timer counts the cycles of every line. To start it always at the same place read the line number twice, 62
        ; cycles apart, until it is the same: then this was the first and the last cycle of a line (screen is off)
        jsr fw_wait_frame       ; (the next music is far away then)
        sei
        stx CIA1_CRA            ; (X = 0)
        stx CIA1_TA+1
        ldy #$11
-       nop
        lda VIC_RASTER
        ldx #11
@d:     dex
        bne @d
        nop
        cmp VIC_RASTER
        bne -
        lda #62
        sta CIA1_TA
        nop                     ; (phase of the timer: see irqm)
        sty CIA1_CRA
        cli
        ; black picture: solid characters in colour 0
-       lda #$ff
        sta art_b+$700,x        ; (the last one is solid)
        sta screen,x
        sta screen+$100,x
        sta screen+$200,x
        sta screen+$2f0,x
        lda #0
        sta COLRAM,x
        sta COLRAM+$100,x
        sta COLRAM+$200,x
        sta COLRAM+$2e8,x
        .rept 6,i
        sta ovl_a+min(i*$100,$4c0),x
        .endr
        txa                     ; zigzag tile = stripes, right half mirrored
        tay
        and #8
        beq +
        txa
        eor #15
        tay
+       lda stripes,y
        sta zigzag,x
        inx
        bne -
        ; row addresses
        lda #<screen
        ldy #>screen
-       sta adrl,x
        pha
        tya
        sta adrh,x
        pla
        clc
        adc #40
        bcc +
        iny
+       inx
        cpx #25
        bne -
        ; live characters: level 0 = $d022, 1 = $d023, 2 = $d021, 3 = colour ram
        ldy #<live
        sty dp
        sty cx
        lda #>live
        sta dp+1
@chr:   lda cx
        lsr a
        lsr a
        lsr a
        lsr a
        jsr @half
        lda cx
        and #15
        jsr @half
        inc cx
        bne @chr
        lda #<code
        sta dst
        lda #>code
        sta dst+1
        lda #>tiles
        jsr morph
        lda #<cap1
        jsr caption
        jsr ball
        jsr getart
        ; video
        lda #$18
        sta VIC_CR2
        jsr fw_caption          ; x of all sprites: 88, 112 .. 256 (3, 5 and 7 stay there; y and colours follow in h_bot)
        lda #<takeover          ; the raster interrupts start as late as possible: they cost a quarter of the time
        ldx #>takeover
        jsr fw_sethook

        ; ---------------- background work and slow events; the picture runs in the interrupt
        jsr getlive
-       lda cur                 ; wait until the first scene is open: its buffers are free then
        cmp #16
        bne -
        lda #<b_packed
        sta fw_src
        lda #>b_packed
        sta fw_src+1
        lda #<cbuf
        ldy #>cbuf
        jsr unpack
        lda #<idx
        ldy #>idx
        jsr unpack
        lda #<b_cls
        ldy #>b_cls
        jsr unpack
        jsr ball
        jsr ball
        jsr ball
        jsr getart
        jsr getlive
-       jsr poll
        jsr fw_over
        bne -
        rts                     ; (the framework switches everything off)

@half:  tax                     ; four lines of a character from two levels
        lda pat2,x
        .rept 4
        sta (dp),y
        iny
        .endr
        bne +
        inc dp+1
+       rts
pat2:   .byte $55,$5a,$50,$5f, $a5,$aa,$a0,$af, $05,$0a,$00,$0f, $f5,$fa,$f0,$ff

poll:   ldx sti                 ; list of times and jobs: from $80 on = caption text, else new floor tile
        lda t8
        cmp #200
        bcs pollx
        cmp stt,x
        bcc pollx
        inc sti
        lda sta_,x
        bpl morph
caption: ; A = low byte of the text
        sta fw_src
        lda #>caps
        sta fw_src+1
        ldx #0
        txa
-       sta capspr,x
        sta capspr+$100,x
        inx
        bne -
        tay                     ; (A = 0)
        ldx #>capspr
        jmp fw_sprtext
unpack: sta fw_dst
        sty fw_dst+1
        jmp fw_depack
pollx:  rts

; ---------------------------------------------------------------- floor texture
.macro put4 t                   ; quarter level Y, texel X: all four sample positions, stored twice
        lda dith,y
        sta t,x
        sta t+$100,x
        lda dith+13,y
        sta t+$400,x
        sta t+$500,x
        lda dith+26,y
        sta t+$200,x
        sta t+$300,x
        lda dith+39,y
        sta t+$600,x
        sta t+$700,x
.endm
.macro put2 t                   ; two neighbours (levels in bits 3-0 of A), upper and lower line
        sta t+$200,x
        sta t+$300,x
        asl a
        asl a
        asl a
        asl a
        sta t,x
        sta t+$100,x
.endm

; The dissolves run in the background, so every frame of them depends on the exact time that everything else takes. This is
; why some places (marked "time") must keep their number of cycles.
dith:   .rept 4,p               ; quarter level -> bits of a sample, ordered dithering 2x2
        .rept 13,v
        .byte floor((v+(p==0?0:p==1?2:p==2?3:1))/4)*pow(4,3-p)
        .endr
        .endr

morph:  ; the floor changes to the tile in page A (bit 6: seen in scene b, whose floor is turned by 45 degrees)
        ldy #16                 ; distance of two texels one behind the other
        cmp #$40
        and #$3f
        bcc +
        dey
+       sty step
        nop                     ; (time)
        nop
        sta dp+1
        lda #0
        sta dp
        tya
        asl a
        sta step2
        ldy #0
-       lda (dp),y
        sta tnear,y
        iny
        bne -
        ldx #0
@sum:   txa
        sec
        sbc step2
        tay
        lda tnear,y
        sta val
        .rept 3
        tya
        clc
        adc step
        tay
        lda tnear,y
        clc
        adc val
        sta val
        .endr
        sta ts4,x
        inx
        bne @sum
.assert ((@sum^*)&$ff00)!=0, "time: this loop must cross a page"
@near:  lda tnear,x             ; first what is close
        asl a
        asl a
        sta val
        tay
        put4 tabs
        lda val                 ; pairs of near texels: the same one twice
        ora tnear,x
        put2 mtab
        txa                     ; side by side
        tay
        iny
        lda tnear,y
        ora val
        put2 mtab+$400
        txa                     ; one behind the other
        clc
        adc #16
        tay
        lda tnear,y
        ora val
        put2 mtab+$800
        iny                     ; diagonal
        lda tnear,y
        ora val
        put2 mtab+$c00
        inx
        beq @far
        jmp @near
@far:   lda tnear,x             ; in the shadow of a ball
        asl a
        and #4
        tay
        put4 tabs+$0800
        lda dith+39,y
        beq +
        lda #5
+       put2 mtab+$1000
        ldy ts4,x               ; four texels blurred
        put4 tabs+$1000
        txa                     ; far away: eight texels, little contrast
        sec
        sbc step2
        tay
        lda ts4,y
        sta val
        txa
        clc
        adc step2
        tay
        lda ts4,y
        clc
        adc val
        lsr a
        lsr a
        lsr a
        clc
        adc #5
        tay
        put4 tabs+$1800
        inx
        beq +
        jmp @far
+       txa
morph_e: rts

; ---------------------------------------------------------------- overlay sprites of one ball
; Black where the outline is and, dithered, where the ball turns away from the viewer. Works with
; the squared distance from the centre (scaled so that the radius is about 100).
getpar: ldx parx                ; the next parameters of the list, Y = distance to the first one
-       lda params,x
        sta par,y
        inx
        iny
        cpy #PAR
        bne -
        stx parx
        rts

ball:   ldy #PAR-10
        jsr getpar
        lda #0
        sta val
        sta hi
        sta du+1
        lda bs
        sta du
        asl bs
        ldx #0
        ldy #96
@sq:    lda hi                  ; sqt+96+-i = i*i*bs/256, clamped
        sta sqt+96,x
        sta sqt,y
        lda val
        clc
        adc du
        sta val
        lda hi
        adc du+1
        cmp #140
        bcc +
        lda #140
+       sta hi
        lda du
        clc
        adc bs
        sta du
        bcc +
        inc du+1
+       inx
        dey
        bne @sq
@line:  ldx boy
        lda sqt,x
        cmp bo
        bcc +
        jmp @skip
+       sta tmp
        lda #97                 ; the upper half mirrors the dark sky
        sbc boy                 ; (carry clear: 96 - line)
        bcs +
        lda #0
+       asl a
        asl a
        sta sky
        txa
        and #3
        asl a
        asl a
        tay
        ldx #3
-       lda shade,y
        sec
        sbc sky
        bcs +
        lda #0
        sec
+       sta acc
        lda bo
        sbc acc
        sta u,x
        lda tmp                 ; (carry is set)
        sbc acc
        sta w,x
        iny
        dex
        bpl -
        lda bptr
        sta dp
        lda bptr+1
        sta dp+1
        lda bcol_
        sta cx
        ldx box
@col:   ldy #0
@byte:  lda #0
        sta acc
        clc
        .rept 8,k               ; (acc is 0: carry stays clear)
        lda sqt+2*k,x
        adc w+(k&3)
        cmp u+(k&3)
        rol acc
        .endr
        txa
        adc #16
        tax
        lda acc
        eor #$ff
        sta (dp),y
        iny
        cpy #3
        bne @byte
        lda dp
        clc
        adc bstr
        sta dp
        lda dp+1
        adc bstr+1
        sta dp+1
        dec cx
        bne @col
@skip:  inc boy
        lda bptr                ; next line, behind the last one of a sprite one byte more
        clc
        adc #3
        tay
        and #63
        cmp #63
        tya
        adc #0
        sta bptr
        bcc +
        inc bptr+1
+       dec blin
        beq +
        jmp @line
+       rts
.macro sh n                     ; ordered dithering 4x4; at most the inner edge of the outline
        .byte min(88, 100*pow(0.62+0.38*sqrt((n+0.5)/14.4),2))
.endm
shade:  sh 0
        sh 8
        sh 2
        sh 10
        sh 12
        sh 4
        sh 14
        sh 6
        sh 3
        sh 11
        sh 1
        sh 9
        sh 15
        sh 7
        sh 13
        sh 5

; ---------------------------------------------------------------- scene preparation
getart: ; character codes of the static rows
        ldy #0
        jsr getpar
        ; stored down the columns from right to left: 0 = next new character
        lda #39
        sta cx
@col:   ldx #0
@row:   lda adrl,x
        sta dp
        lda adrh,x
        eor #>(sbuf^screen)
        sta dp+1
        ldy #0
        lda (srcp),y
        bne +
        lda nxt
        inc nxt
+       ldy cx
        sta (dp),y
        inc srcp
        bne +
        inc srcp+1
+       inx
        cpx nart
        bne @row
        dec cx
        bpl @col
        rts

getlive: ; code of the live rows, appended at dst
-       ldx rowi
        lda dst
        sta rowl,x
        lda dst+1
        sta rowh,x
        jsr genrow
        jsr poll
        inc rowi
        dec nlive
        bne -
        rts

; floor coordinates of the next sample line at its left edge: u - w and w, with their steps
setrow: lda c1
        ldy c1+1
        jsr div
        sta du
        sty du+1
        sta dw
        sty dw+1
        lda c2
        ldy c2+1
        jsr div
        sta u
        sty u+1
        sec                     ; w = 16*z in 1/256, 8 less: this way (u - w) & 15 + w is the nearest texel
        sbc #8
        sta w+1
        lda ypix
        clc
        adc #4
        sta ypix
        ldy turn                ; grid turned by 45 degrees: dw = 16*du, u = -z, else both 0 (shifted 16 times)
-       asl dw
        rol dw+1
        asl u
        rol u+1
        dey
        bne -
        sty w
        sec
        tya
        sbc u
        sta u
        tya
        sbc u+1
        sta u+1
        ldx #w-u                ; from the middle to the left edge: u -= 40*du, w -= 40*dw
        jsr @sub
        ldx #0
        jsr @sub
        jsr @min                ; u - w, du - dw
        ldx #du-u
@min:   sec
        lda u,x
        sbc w,x
        sta u,x
        lda u+1,x
        sbc w+1,x
        sta u+1,x
        rts
@sub:   lda du+1,x
        sta num+1
        lda du,x
        jsr @x4                 ; *4 +1 *8 = 40
        clc
        adc du,x
        tay
        lda num+1
        adc du+1,x
        sta num+1
        tya
        asl a
        rol num+1
        jsr @x4
        sta num
        sec
        lda u,x
        sbc num
        sta u,x
        lda u+1,x
        sbc num+1
        sta u+1,x
        rts
@x4:    asl a
        rol num+1
        asl a
        rol num+1
        rts

div:    sta num                 ; Y/A / ypix -> Y/A
        sty num+1
        lda #0
        ldy #16
-       asl num
        rol num+1
        rol a
        cmp ypix
        bcc +
        sbc ypix
        inc num
+       dey
        bne -
        lda num
        ldy num+1
        rts

; one character row: first the texels of 2x80 samples ...
inball: lda turn
        cmp #16
        bne ilist               ; the texel comes from the list ...
        cpx #41                 ; ... or from the left half: scene a is symmetric
        bcs ilist
mirror: lda bufi-1,x            ; (low byte = start of the line)
        eor #15
        bcc itex
ilist:  stx tmp
        ldx ixp
        inc ixp
        lda idx,x
        ldx tmp
        clc
        adc prev
        sta prev
itex:   sta bufi,y
        jmp nxtsmp

genrow: ldy #0
genline: sty mirror+1
        jsr setrow
        ldy mirror+1
        ldx #80
smp:    lda u+1                 ; texel number congruent u (mod 16) and as close to w as possible
        and #15
        clc
        adc w+1
        sta bufi,y
        lda (clsp),y
        sta bufc,y
        asl a
        bmi inball
nxtsmp: clc
        lda u
        adc du
        sta u
        lda u+1
        adc du+1
        sta u+1
        lda dw+1
        beq @inc                ; w does not change along the line
        clc
        lda w
        adc dw
        sta w
        lda w+1
        adc dw+1
        sta w+1
@inc:   iny
        dex
        bne smp
        cpy #160
        bne genline

; ... then the code for 40 characters, X = sample
@chr:   ldy #0
        sty acc
@pair:  lda bufc,x              ; upper or lower two samples: of the same class?
        cmp bufc+1,x
        bne @sep
        and #$83
        beq @near               ; both near: one lookup if the texels are neighbours
        lsr a
        bne @sep
        lda bufi+1,x            ; both in the shadow: only the same one
        cmp bufi,x
        bne @sep
        lda #4
        bne @m
@near:  lda bufi+1,x
        sbc bufi,x
        cmp #2
        bcc @m                  ; the same one, side by side
        sbc #16
        cmp #2
        bcs @sep
        adc #2                  ; one behind the other, diagonal
@m:     cpx #80
        rol a
        asl a
        adc #>mtab
        jsr look
        lda acc
        asl a
        asl a
        asl a
        asl a
        sta acc
        jmp @end
@sep:   jsr one
        inx
        jsr one
        dex
@end:   txa
        clc
        adc #80
        tax
        cmp #160
        bcc @pair
        lda acc                 ; (X = 160 + first sample)
        bne @imm
        tya
        bne @sta
@imm:   lda #$09                ; ora #
        emit
        lda acc
        emit
@sta:   lda #$8d                ; sta screen
        emit
        lda cp
        emit
        lda cp+1
        clc
        adc #>(screen-cbuf)
        emit
        sty tmp
        ldy #0
        lda (dst),y             ; the first instruction loads
        ora #$a0
        sta (dst),y
        lda bufc-160,x          ; colour ram: ball (if there is nothing else in it) or floor
        and bufc-159,x
        and bufc-80,x
        and bufc-79,x
        and #$20
        beq +
        lda ballc
+       eor #WHITE+8
        sta (cp),y
        inc cp
        bne +
        inc cp+1
+       lda tmp
        clc
        adc dst
        sta dst
        bcc +
        inc dst+1
+       txa
        sec
        sbc #158
        tax
        cmp #80
        beq +
        jmp @chr
+       lda #$60
        sta (dst),y
        inc dst
        bne +
        inc dst+1
+       lda clsp
        clc
        adc #160
        sta clsp
        bcc +
        inc clsp+1
+       rts

one:    asl acc                 ; one sample: constant level or lookup
        asl acc
        txa
        lsr a
        lda bufc,x
        bmi const
        and #3
        rol a                   ; shade * 4 + right * 2 + lower one
        cpx #80
        rol a
        asl a
        adc #>tabs
look:   sta tmp                 ; table page A
        lda #$19                ; ora abs,y
        emit
        lda bufi,x
        emit
        lda tmp
        emit
        rts
const: and #3
        ora acc
        sta acc
        rts

; ---------------------------------------------------------------- interrupts
takeover: ; called once per frame until the downbeat is near
        lda fw_t+1
        bpl +
        lda fw_t
        cmp #-3
        bcc ++
+       lda #<irq
        sta $fffe
        lda #>irq
        sta $ffff
        lda #h_bot_i
        sta irqi
        jmp prep
+       rts

; Every interrupt first sets the border colour, exactly in the invisible gap between two lines. The timer tells how
; late the processor is (up to 7 cycles, more when sprites are read), a slide of cmp #$c9 waits for the rest.
; Sprites may stop the processor in between: the colour still changes before the next line can be seen.
irq:    pha
irqk:   lda #0                  ; (from irqm)
        sec
        sbc CIA1_TA
        and #31
        sta @w+1
.samepage
@w:     bpl @s
@s:     .fill 29,$c9            ; n bytes before the end of this = n+1 cycles
        .byte $c5,$ea
.endsamepage
irqb:   lda #0                  ; (from bcol)
        sta VIC_BORDER
        txa
        pha
        tya
        pha
        ldx irqi
        inc irqi
        lda irqh,x
        sta @j+1
@j:     jmp irq_page            ; (29 cycles after the border)

prep:   ; get ready for the next interrupt
        ldx irqi
        lda #$ff
        sta VIC_IRQ
        lda irql,x
        sta VIC_RASTER
        lda bcol,x
        sta irqb+1
        lda irqm,x
        sta irqk+1
        rts

.align 256
irq_page:                       ; the handlers: their low bytes are in irqh
sety:   sta VIC_SPR+1
        sta VIC_SPR+3
        sta VIC_SPR+5
        sta VIC_SPR+7
        sta VIC_SPR+11
        sta VIC_SPR+15
        rts
h_end:  jmp h_bot

; background colour = level 2 from here on
h_pal:  lda dl2
        jsr hbl
        sta VIC_BG0
irq_x:  jsr prep
irq_y:  pla
        tay
        pla
        tax
        pla
        rti

; live part starts: other characters, then the next picture is computed behind the beam
h_split:
        lda #D018_LIVE
        ldy glow
        jsr hbl
        sta VIC_MEM
        sty VIC_BG1
        jsr prep
        inc pend
        lda pend
        cmp #1
        bne irq_y               ; still busy with the last one: it goes on directly afterwards
        cli
render: lsr sepf
        bcc +
        jsr seps
+       ldy yofs
        lda rlim
        beq +
jrow:   jsr $ffff               ; all open rows in one go
+       dec pend
        bne render
rend_x: beq irq_y

; next band of overlay sprites
h_band: lda irqm,x
        sta VIC_SPREN
        lda irql,x
        clc
        adc #4
        jsr sety
-       cmp VIC_RASTER
        bne -                   ; (all six must be done before the sprites at the end of this line)
        inc screen+$3f8+5
        inc screen+$3f8+3
        inc screen+$3f8+1
        inc screen+$3f8
        inc screen+$3f8+2
        inc screen+$3f8+7
        jmp irq_x

; the sprite with the left stars shows the highlight of the ball in front, too (two bands later its pointer points there)
h_lit:  lda #184
        sta VIC_SPR+2
        lda exm                 ; white, or black on black while the curtain moves
        and #2
        lsr a
        sta VIC_SCOL+1
        jmp irq_x

hbl:    ldx #3                  ; wait for the end of the next line; keeps A,Y
-       dex
        bne -
        rts
.assert * <= irq_page+256, "interrupt handlers must stay in one page"

; end of the picture: caption sprites, open border, music, script
h_bot:  ldx #7
        ldy #14
-       lda #254
        sta VIC_SPR+1,y
        lda capcol
        sta VIC_SCOL,x
        txa
        ora #(capspr-bank)/64
        sta screen+$3f8,x
        dey
        dey
        dex
        bpl -
        lda #88
        sta VIC_SPR
        lda #112
        sta VIC_SPR+2
        lda #136
        sta VIC_SPR+4
        lda #184
        sta VIC_SPR+8
        lda #232
        sta VIC_SPR+12
        ldx #0
        stx VIC_SPRXE
        dex
        stx VIC_SPREN
        lda cr1
        and #$77
        ldx #249
-       cpx VIC_RASTER
        bcs -
        sta VIC_CR1
        ldx #250
-       cpx VIC_RASTER
        bcs -
        lda #0
        sta VIC_BG0
        jsr fw_tick
        lda cr1
-       bit VIC_CR1             ; the caption is over in line 262
        bpl -
        sta VIC_CR1
        ldx #7
-       cpx VIC_RASTER
        bcs -
        jsr script
        lda cr1
        sta VIC_CR1
        ; overlay sprites and colours for the next frame
        lda doy
        jsr sety
        ldx #7
-       lda #0
        sta VIC_SCOL,x
        lda dptr,x
        sta screen+$3f8,x
        dex
        bpl -
        jsr extras
        lda dxe
        sta VIC_SPRXE
        lda dmask
        ora exm
        sta VIC_SPREN
        lda dart
        sta VIC_MEM
        lda dbg1
        sta VIC_BG1
        lda dbg2
        sta VIC_BG2
        ldx dirq
        stx irqi
        jmp irq_x

; ---------------------------------------------------------------- small sprites that make the picture live
extras: lda #0
        sta exm
        lda cur
        cmp #16                 ; not while the curtain moves
        beq +
        rts
+       lda fw_beat             ; third beat of every bar: glint
        and #7
        tay
        and #3
        cmp #2
        bne @noglint
        lda fw_bfrm
        cmp #16
        bcs @noglint
        lsr a
        tax
        lda glint,x
        sta screen+$3f8+4
        lda drow
        beq +
        iny                     ; the two upper balls of scene b in turns
+       lda glx-2,y
        sta VIC_SPR+8
        lda gly-2,y
        sta VIC_SPR+9
        lda #WHITE
        sta VIC_SCOL+4
        lda #$10
        sta exm
@noglint:
        lda t8
        ldx drow
        bne @night
        ; evening: birds pass the sun (sprites 0 and 2 steal their cycles in one piece: good for the border)
        clc
        adc #8
        sta VIC_SPR
        adc #16
        sta VIC_SPR+4
        lda t8
        lsr a
        lsr a
        sta it
        lda #106
        sec
        sbc it
        sta VIC_SPR+1
        sbc #9
        sta VIC_SPR+5
        lda t8
        and #3
        ora #FXP+1
        sta screen+$3f8
        eor #2
        sta screen+$3f8+2
        lda #$05
        bne @on
@night: ; stars
        ldx #44
        stx VIC_SPR+2
        ldx #158
        stx VIC_SPR+12
        ldx #53
        stx VIC_SPR+3
        stx VIC_SPR+13
        and #7
        tax
        lda twink,x
        sta VIC_SCOL+1
        lda twink+3,x
        sta VIC_SCOL+6
        ; now and then a shooting star
        lda t8
        sec
        sbc #120
        cmp #3
        bcc @shoot
        sbc #48
        cmp #3
        lda #$42
        bcs @on
        lda t8
        sbc #168-1
@shoot: asl a
        asl a
        asl a
        sta it
        lda fw_t
        and #7
        ora it
        tax                     ; 0-23
        lsr a
        adc #54
        sta VIC_SPR+9
        txa
        lsr a
        lsr a
        tay
        lda shootc,y
        sta VIC_SCOL+4
        stx it
        txa
        asl a
        asl a
        asl a
        sec
        sbc it
        eor #$ff
        clc
        adc #216
        sta VIC_SPR+8
        lda #FXP
        sta screen+$3f8+4
        lda #$52
@on:    ora exm
        sta exm
        rts
.assert (FXP&3)==3, "birds must start at a multiple of four"
glint:  .byte FXP+5,FXP+6,FXP+7,FXP+8,FXP+8,FXP+7,FXP+6,FXP+5
glx:    .byte 157,114,0,0,157,245 ; (index: beat 2 or 6 of two bars, one more in scene b)
gly:    .byte 66,82,0,0,66,104
twink:  .byte WHITE,LBLUE,WHITE,LGREY,LBLUE,WHITE,LBLUE,BLUE,WHITE,LBLUE,WHITE
shootc: .byte WHITE,WHITE,WHITE,WHITE,LBLUE,BLUE

; ---------------------------------------------------------------- raster interrupts of both scenes
; The colour is valid from the next line on. Bad lines (51+8n) and lines in which a longer handler is busy cannot be used.
b_a:    ;     blue  purple pink yellow    pink purple  black
irql:   .byte 55,73,  81,  98,  116,122,  132,  145,   159,164,185,242
b_b     = *-irql
        ;     black blue l.blue cyan      l.blue     blue black
        .byte 49,   61,  93,    114,122,  133,137,   149, 156,177,198,219,242
irqh:   .byte <irq_x,<h_pal, <irq_x, <irq_x, <irq_x, <irq_x, <irq_x, <h_split, <irq_x, <h_band, <h_band, <h_end
        .byte <h_pal, <irq_x, <irq_x, <irq_x, <irq_x, <irq_x, <h_split, <h_lit, <h_band, <h_band, <h_band, <h_band, <h_end
irqc:   .byte BLUE,BLUE, PURPLE, PINK, YELLOW, YELLOW, PINK, PURPLE, 0,0,0,0
        .byte 0, BLUE, LBLUE, CYAN,CYAN, LBLUE,LBLUE, BLUE, 0,0,0,0,0
; sprites of the next band, and (mod 32) when to write the colour: 1 = cycle 60, one more = one cycle earlier.
; With $a5 the last read cycle of the sta must be over before the sprites stop the processor: 5 = $a5 mod 32.
; Black over black is written in the middle of the line, where the grey dot of the 8565 is not seen: 8.
irqm:   .byte 1,1,1,1,1,1,1,1,1, $2a,$2a,8
        .byte 1,1,1,1,1,1,1,5, $a5,$2a,$28,$28,8
irq_e:
h_bot_i = b_b-1
.assert irq_e-irql == 4*(irqh-irql), "interrupt tables"

; ---------------------------------------------------------------- once per frame
script: lda fw_t+1
        sta t8
        lda fw_t
        ldx #3
-       lsr t8
        ror a
        dex
        bne -
        sta t8
        ldx evi                 ; timed events
        ldy fw_t+1
        bmi @noev
        cmp evt,x
        bcc @noev
        inc evi
        lda eva,x
        tax
        beq @close
        cmp #$40
        bcc @open
        sbc #$41                ; $40 = caption off, $42 = on
        sta capdir
        jmp @noev
@open:  jsr setshow             ; (X = 1 + show)
        lda #$1b
        sta cr1
        ldx #2
@close: dex
        stx curd
@noev:  ; the end: caption off, the picture closes and leaves a line of light on the horizon
        lda fw_left+1
        bne @noend
        lda fw_left
        cmp #T_CAP
        bcs @noend
        ldx #$ff
        stx capdir
        cmp #T_CLOSE
        bcs @noend
        ldy cur
        beq @noend
        dey
        bne @cl
        cmp #T_LINE
        bcc @cl
        inx
@cl:    stx curd
@noend: ; caption colour
        lda caplev
        clc
        adc capdir
        cmp #20
        bcs +
        sta caplev
+       lda caplev
        lsr a
        lsr a
        tax
        lda greys,x
        sta capcol
        ldx #BLACK              ; the dark tiles light up at the start of every bar
        lda fw_beat
        and #3
        ora curd                ; (not while the curtain moves)
        bne +
        lda fw_bfrm
        cmp #8
        bcs +
        ldx #BLUE
        ldy drow
        beq +
        ldx #DGREY              ; (scene b has blue tiles already)
+       stx glow
        jsr motion

; the picture opens and closes from the horizon, one row up and down per frame
        lda curd
        bne curtain
curt_x: rts

limit:  tya                     ; number of live rows when Y rows are open
        clc
        adc #HORROW
        sec
        sbc dfirst
        bcs +
        lda #0
+       cmp dlive
        bcc +
        lda dlive
+       rts

curtain:
        bmi @cl
        jsr @next
        cmp rlim
        bne @pre
        jsr rows
        inc cur
        jsr bars
        ldy cur
        cpy #16
        bne @pre
        lda #0
        sta curd
@pre:   jsr @next               ; compute the next row in advance, if its code exists already
        tax
        clc
        adc drow
        cmp rowi
        beq +
        bcs curt_x
+       stx rlim                ; (the last picture may still be in the making: it must not get this row)
        lda #1
        sta sepf
        rts
@next:  ldy cur
        iny
        bne limit
@cl:    dec cur
        jsr rows
        jsr bars
        ldy cur
        bne +
        sty curd
+       dey
        jsr limit
        sta rlim
; the code runs through all open rows: the byte behind each of them is nop or rts
seps:   ldx drow
        lda rowl,x
        sta jrow+1
        lda rowh,x
        sta jrow+2
        ldy #1
-       inx
        cpy dlive
        bcs +
        cpx rowi
        bcs +
        lda rowl,x
        sbc #0                  ; (carry is clear: -1)
        sta iq
        lda rowh,x
        sbc #0
        sta iq+1
        lda #$ea
        cpy rlim
        bcc @nop
        lda #$60
@nop:   sty it
        ldy #0
        sta (iq),y
        ldy it
        iny
        bne -
+       rts

bars:   ; the border has the colours of the open part only
        ldx #13                 ; (time)
-       dex
        bne -
        ldx dirq
@next:  lda irql,x              ; distance of its row from the horizon
        sec
        sbc #49+8*HORROW
        bcs +
        eor #$ff
+       lsr a
        lsr a
        lsr a
        cmp cur
        lda #0
        bcs +
        lda irqc,x
+       sta bcol,x
        inx
        lda irqh,x
        cmp #<h_end
        bne @next
        rts

rows:   ; open or close the rows at distance cur from the horizon
        lda cur
        clc
        adc #HORROW
        cmp #25
        bcs +
        jsr onerow
+       lda #HORROW-1
        sec
        sbc cur
        bcs onerow
        rts
onerow: tax
        lda adrl,x
        sta ip
        sta iq
        lda adrh,x
        sta ip+1
        eor #>(COLRAM^screen)
        sta iq+1
        ldy #39
        bit curd
        bmi @close
        eor #>(sbuf^COLRAM)
        sta @s+2
        eor #>(cbuf^sbuf)
        sta @c+2
        lda ip
        sta @s+1
        sta @c+1
        cpx dfirst
        bcs @c                  ; live row: only the colours
@s:     lda $ffff,y
        sta (ip),y
        dey
        bpl @s
        ldy #39
@c:     lda $ffff,y
        sta (iq),y
        dey
        bpl @c
        rts
@close: lda #$ff
        sta (ip),y
        lda #0
        sta (iq),y
        dey
        bpl @close
        rts

setshow: ; X = 1 + offset in shows
        ldy #0
-       lda shows-1,x
        sta dirq,y
        inx
        iny
        cpy #19
        bne -
        rts

; camera: steady flight forwards or backwards, swinging gently from side to side. One texel forwards or backwards in every
; frame: each picture differs from the last one, and no tile passes a point of the picture more than about three times a second (calm for the eyes)
motion: lda t8                  ; X = phase
        cmp #200
        bcs mrts
        ldx #$ff
-       inx
        cmp mot_t,x
        bcs -
        lda fw_t                ; x += cos(fw_t) / 8 texels
        adc #64                 ; (carry is clear)
        tay
        lda fw_sin,y
        ldy #0
        eor #$80
        bpl +
        dey
+       cmp #$80
        ror a
        cmp #$80
        ror a
        clc
        adc xp
        sta xp
        tya
        adc xp+1
        tay
        sec
        sbc xp+1                ; whole step to the side
        sty xp+1
        clc
        adc mot_z,x             ; and one forwards or backwards
        clc
        adc yofs                ; texture offset = 16 * z + x
        sta yofs
        ldy #15                 ; (time)
-       dey
        bne -
mrts:   rts

greys:  .byte 0,DGREY,GREY,LGREY,WHITE

T_CAP   = 72                    ; frames before the end: caption off, picture closes, last line of light goes out
T_CLOSE = 33
T_LINE  = 8
evt:    .byte 0,24/8,328/8,416/8,704/8,752/8,768/8,800/8,1088/8,1192/8,255
eva:    .byte 1,$42,$40,$42,$40,0,1+show_b-shows,$42,$40,$42

mot_t:  .byte 384/8,768/8,1248/8,1344/8,255 ; end of the phase
mot_z:  .byte 16,-16,16,-16,-16   ; forwards or backwards

shows:                          ; irq list, $d018, first live row, live rows, code rows, level 2, sprites: y, mask, $d022, $d023, x size, pointers
show_a: .byte 0, ((screen-bank)/64) | ((art_a-bank)/1024), 12, 13, 0, PINK, 147, $2a, BLUE, PURPLE, $aa
        .byte 0, $78, 0, $7b, 0, $7e, 0, 0
show_b: .byte b_b, ((screen-bank)/64) | ((art_b-bank)/1024), 11, 14, 14, LBLUE, 139, $a5, BLACK, BLUE, $ef
        .byte $81, FXP+9, $83, $83, 0, $88, FXP+10, $8d

params:                         ; in the order of their use
;             first sprite, step to the next column, columns, lines, first line - centre + 96, same for x, scale, outer edge
        .word ovl_a, 192
        .byte 3, 63, 113, 25, 5, 100
;             codes of the art, colours of the live rows, classes, floor step and depth constants, first line, art rows, live rows, ball colour, code row, turned?, first character
        .word cbuf+480, cbuf+480, a_cls, 10240, 32000
        .byte 18, 12, 13, (YELLOW+8)^(WHITE+8), 0, 16, BASE_A, 0, 0
        .word ovl_b, 128
        .byte 2, 42, 107, 49, 12, 106
        .word ovl_b+7*64, 320
        .byte 2, 42, 95, 55, 17, 104
        .word ovl_b+4*64, 320
        .byte 2, 63, 65, 49, 28, 109
        .word cbuf+440, cbuf+440, b_cls, 7241, 22627
        .byte 10, 11, 14, (CYAN+8)^(WHITE+8), 14, 4, BASE_B, 0, 0

stt:    .byte 352/8,384/8,576/8,728/8,744/8,1120/8,1152/8,1248/8,1344/8,255
sta_:   .byte <cap2,ZZ,DISC,<cap3,$40+CHECK,<cap4,$40+STRIPE,$40+ZZ,$40+DISC

.fill (156-*) & 255
caps:                           ; (the last 100 bytes of a page)
cap1:   .scr "  MIRROR BALL AT 50 FPS "
        .byte $ff
cap2:   .scr "101800 TEXELS PER SECOND"
        .byte $ff
cap3:   .scr "MORE BALLS, STILL 50 FPS"
        .byte $ff
cap4:   .scr "ANY TEXTURE - SAME SPEED"
        .byte $ff

.align 256
tiles:  .incbin "data/tiles.bin"     ; checks, discs, stripes
stripes = tiles+$200
CHECK   = >tiles                ; (pages below $40)
DISC    = CHECK+1
STRIPE  = CHECK+2
ZZ      = >zigzag
b_packed:                       ; scene b is unpacked while scene a runs
        .incbin "data/b.zx0"
.align 1024
cbuf:                           ; decoded picture: colour ram (1000); behind the colours of the art lie its character codes at first
        .incbin "data/sc.bin"
.assert cbuf+1000 <= zigzag, "main segment too long"

* = fx
        .incbin "data/art.bin"  ; small sprites, characters of scene a, texel numbers

; the classes, input of the generator, sit at the end of the code area: the code grows towards them, but never overtakes
; the reader (checked by gen.rs)
* = a_cls
        .incbin "data/cls.bin"

part_memend = B_TOP
.assert part_memend <= $d000, "limit"
