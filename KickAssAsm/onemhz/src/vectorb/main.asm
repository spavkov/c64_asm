; VECTORB - big solid and glass objects over the sea.   PAL, 6569 and 8565
;
; 144x128 multicolour canvas (18 character columns) with a mirror image of half its height below it, double buffered.
; Edges are XORed into an off-screen toggle buffer L, unrolled EOR chains turn L into filled areas and write
; the mirror image on the way. Sky, sea and the shades of the objects are raster events over the full width;
; soft edges alternate the colours of sky and object line by line (a CIA timer keeps the lines punctual).
; Day, sunset, night: a box, a cut diamond (glass: all faces are drawn), a star.  A cloud, a flock of birds.
.include "../fw/c64.inc"

; ---------------------------------------------------------------- memory
; $0200-$07ff  i*i/4 for i = -384..383: low bytes, then high bytes
L       = $3400                 ; toggles: six page pairs with three columns of 127 rows each
GAP     = L+382                 ; 130 free bytes behind each of them
CHARS   = $4000                 ; four charsets, six character rows each; buffer A/B interleaved every 6 characters
SCRA    = $6000
SCRB    = $6400
SPRITES = $6800                 ; colour tables of the skies, sun (4), spray
SUNSP   = SPRITES+$200
SPRAY   = SPRITES+$300
BIRDS   = SPRITES+$380          ; two pictures of a flock
BPTR    = (BIRDS-CHARS)/64
CLOUD   = 40+2                  ; place of the cloud on the screen
CHN     = $6c00                 ; six fill chains, 961 bytes in 1K each
CGAP    = CHN+$3c1              ; 63 free bytes behind each of them
PLOT    = $8400                 ; line plotter, then the eraser
ROW0    = 48                    ; raster line of canvas row 0
WL      = ROW0+128              ; the water line
CIA1_TA = $dc04
CIA1_CRA = $dc0e
GTHR    = 24                    ; timer value 24 cycles before the end of a line
SUNY    = 56                    ; sun and moon at their highest: clear of the colour edge at raster 98
NC      = 18                    ; canvas columns
SC0     = 11                    ; first screen column of the canvas
CTEXT   = 216                   ; characters of the caption
CXM     = 68                    ; middle of the canvas (= middle of the screen)

; arrays behind the chains: edges, vectors of the object
EV1     = CGAP
EV2     = CGAP+$400
EF1     = CGAP+$800
EF2     = CGAP+$c00
BAX     = CGAP+$1000            ; ($7fff must stay 0)
BCO     = CGAP+$1000+20
SCO     = CGAP+$1000+40
topx    = CGAP+$1400            ; spray: positions and speeds
pyl     = topx+8
pyh     = topx+12
vyl     = topx+16
vyh     = topx+20
wavei   = topx+24
; arrays behind the toggle buffers
rl      = GAP                   ; 65536/dx
M       = GAP+73                ; rotation matrix, values + 127.5; M+9: negative
LV      = M+18                   ; light along the axes of the object
cbh     = LV+3                  ; per column: page of the chain, index into L, offset in the charset
cly     = cbh+18
rh      = GAP+$200
cdx     = GAP+$200+73
RX0     = GAP+$400              ; lines that are in L now (the box only)
RX1     = RX0+32
RY0     = RX0+64
RSL     = RX0+96
RSH     = GAP+$800
RFR     = RSH+32
SX      = GAP+$600                ; projected vertices
VY      = SX+32
OT      = GAP+$a20                ; rows (pairs) in use: first and last+1, for both buffers
OB      = OT+36
; behind the eraser
SUMS    = $8d20                 ; generated code: sums of vectors
plo     = $8ec8                 ; entry points of plotter and eraser
phi     = plo+73
elo     = phi+73
ehi     = elo+73
plr     = ehi+73                ; i*15
phr     = plr+65
PAT     = phr+65                ; colour code of every face
qtab    = $9100                 ; 65535/(256+i)
; raster events (up to 40): line, handler, colours of sky and object (no page may be crossed)
ELN     = $9200
EH      = ELN+40
EBG     = ELN+80
EC1     = ELN+120
EC2     = ELN+160
E1F     = $9300                 ; soft edges: colours 1 and 2 of the object in the first and in the second line
E2F     = E1F+40
E1S     = E1F+80
E2S     = E1F+120
wtab    = $9400                 ; horizontal shift of a wave (register $d016)
        .assert PAT+33 <= qtab,"tables"

; ---------------------------------------------------------------- zero page
.virtual $20
iA:     .res 1                  ; ---- interrupt
iX:     .res 1
ev:     .res 1
scr:    .res 1                  ; screen bits of $d018 for the visible picture
flip:   .res 1                  ; 1 = a new picture is ready
bsrc:   .res 2
bgn:    .res 1
sl:     .res 1                  ; raster line where the new sky ends and the old one begins
skyn:   .res 1                  ; new and old sky
sy:     .res 1                  ; sun
capc:   .res 1                  ; caption: step of the fade
back:   .res 1                  ; ---- main program.  back buffer: 0 or 48
m0:     .res 4                  ; pixel masks of the edge
m1      = m0+1
m2      = m0+2
m3      = m0+3
slo:    .res 1                  ; slope, rows per column
shi:    .res 1
gfl:    .res 2                  ; multiplier pointers
gfh:    .res 2
ggl:    .res 2
ggh:    .res 2
ufl:    .res 2
ufh:    .res 2
ugl:    .res 2
ugh:    .res 2
ep:     .res 2
gd:     .res 2                  ; writer
gc:     .res 1
os:     .res 2                  ; object data
tmp:    .res 1
t0:     .res 1
t1:     .res 1
dx:     .res 1
sgn:    .res 1
x0:     .res 1
x1:     .res 1
y0:     .res 1
y1:     .res 1
fr0:    .res 1
wet:    .res 1                  ; bit 7: the object touches the water
nl:     .res 1
ymin:   .res 1                  ; rows of the object
ymax:   .res 1
params:                         ; ---- parameters of the object
nb:     .res 1                  ; base vectors
nv:     .res 1                  ; last vertex
VF:     .res 1                  ; first vertex
ne:     .res 1                  ; edges - 1
gn:     .res 1                  ; edges in a group, groups
gs:     .res 1
kind:   .res 1                  ; 0 = box, 1 = solid ring, $80 = glass ring
np:     .res 1                  ; ring: mirrored pairs
rk:     .res 1                  ; ring: its axis, second axis of its plane
rv:     .res 1
thr:    .res 1                  ; 128 - visibility limit
c3:     .res 1                  ; colour 3: object, mirror image
c3m:    .res 1
NPAR    = *-params
ei:     .res 1
col:    .res 1
w:      .res 1
p1:     .res 1
q1:     .res 1
p2:     .res 1
q2:     .res 1
an:     .res 3                  ; angles
ax      = an
ay      = an+1
az      = an+2
zoom:   .res 1
ozoom:  .res 1
tmin:   .res NC+1                 ; per canvas column: first/last row touched
tmax:   .res NC+1
S       = tmin                  ; sums of angles (only inside matrix)
C       = tmin+10
        .assert * <= $a0,"zero page"
.endv
PX      = $a0                   ; vectors
PY      = $c0
PZ      = $e0
.virtual PX+26                 ; (no object has more than 26 vectors)
cx:     .res 1
cy:     .res 1
T:      .res 1                  ; the time of the picture that is made now
bf:     .res 1
obj:    .res 1
.endv
.virtual PY+26
rot:    .res 2                  ; main rotation
kick:   .res 1                  ; frame inside the beat
pt:     .res 2                  ; time inside the phase
.endv

; ================================================================ resident code
* = $2000
; ---------------------------------------------------------------- raster interrupts (all in one page)
.macro pro                      ; X = event; prepare the next one
        sta iA
        stx iX
        ldx ev
        lda ELN+1,x
        sta VIC_RASTER
        lda EH+1,x
        sta $fffe
        asl VIC_IRQ
        inc ev
.endm

h_s:    pro                     ; new colours from the next line on
        lda EC1,x
        sta VIC_BG1
        lda EBG,x
        sta VIC_BORDER
        sta VIC_BG0
        lda EC2,x
        sta VIC_BG2
        ldx iX
        lda iA
        rti

h_m:    sta iA                  ; next charset (line before a bad line; colours never change here)
        stx iX
        ldx ev
        lda ELN+1,x
        sta VIC_RASTER
        lda EH+1,x
        sta $fffe
        nop
        nop
        lda EBG,x
        ora scr
        sta VIC_MEM             ; cycle 48-55: the canvas is through, 18 cycles of sprites do no harm
        inc ev
        asl VIC_IRQ
        ldx iX
        lda iA
        rti

h_w:    pro                     ; a wave: colour and horizontal shift
        lda EC1,x
        sta VIC_CR2
        lda EBG,x
        sta VIC_BORDER
        sta VIC_BG0
        ldx iX
        lda iA
        rti

h_g:    pro                     ; part of a soft edge: one line of a colour, one of another, then (bit 7 clear) the first again
        lda E1F,x
        sta VIC_BG1
        lda EBG,x
        sta VIC_BORDER
        sta VIC_BG0
        lda E2F,x
        sta VIC_BG2
        lda #GTHR               ; the timer follows the raster line: the next line has to be as punctual as an interrupt
-       cmp CIA1_TA
        bcc -
        lda E1S,x
        sta VIC_BG1
        lda E2S,x
        sta VIC_BG2
        lda EC1,x
        sta VIC_BORDER
        sta VIC_BG0
        lda EC2,x
        bmi +
        lda #GTHR
-       cmp CIA1_TA
        bcc -
        lda E1F,x
        sta VIC_BG1
        lda E2F,x
        sta VIC_BG2
        lda EBG,x
        sta VIC_BORDER
        sta VIC_BG0
+       ldx iX
        lda iA
        rti

h_b:    pha                     ; below the picture: music, everything at 50 Hz
        txa
        pha
        tya
        pha
        .assert * < $2100,"handlers must share a page"
        ldx #0
        stx ev
        lda ELN
        sta VIC_RASTER
        lda EH
        sta $fffe
        asl VIC_IRQ
        cli
        lda #$1c
        sta VIC_CR2
        jsr fw_tick
        jsr frame
        pla
        tay
        pla
        tax
        pla
hb_x:        rti

; ---------------------------------------------------------------- once per frame, after the music
frame:  lda flip                ; show the new picture
        beq +
        lda #0
        sta flip
        lda scr
        eor #$10
        sta scr
+       jsr sunstep             ; (before sl moves on)
        lda fw_t
        and #3
        bne +
        lda sl                  ; the next sky comes down
        cmp #230
        bcs +
        adc #23
        sta sl
        jsr build
        lda sl                  ; the cloud takes part in it, the birds have gone
        cmp #69
        bne @nc
        ldy skyn
        lda cloudc,y
        ldx #7
-       sta COLRAM+CLOUD,x
        sta COLRAM+CLOUD+40,x
        dex
        bpl -
        stx birds
@nc:
        lda fw_t
        eor #1
        jsr waves
+       lda fw_t
        jsr waves
        ldy skyn
        lda sunc,y
        .rept 4,i
        sta VIC_SCOL+i
        .endr
        ; ---- spray
        lda birds
        bmi @nb
        lda fw_t+1              ; the flock: one pixel in four frames, wings up and down
        lsr a
        lda fw_t
        ror a
        lsr a
        sta VIC_SPR+12
        clc
        adc #21
        sta VIC_SPR+14
        lda fw_t
        and #127
        tax
        lda fw_sin,x
        lsr a
        lsr a
        lsr a
        lsr a
        lsr a
        clc
        adc #67                 ; (between two colour edges: 57-66 and 105-114)
        sta VIC_SPR+15
        eor #255
        sec
        adc #145
        sta VIC_SPR+13
        lda fw_t
        and #8
        lsr a
        lsr a
        lsr a
        adc #BPTR
        sta SCRA+$3fe
        sta SCRB+$3fe
        eor #1
        sta SCRA+$3ff
        sta SCRB+$3ff
@nb:    lda #$0f
        ldx spl
        beq @ns
        dec spl
        ldx #1
@s:     txa
        asl a
        tay
        lda topx,x
        clc
        adc svx,x
        sta topx,x
        sta VIC_SPR+8,y
        lda pyl,x
        clc
        adc vyl,x
        sta pyl,x
        lda pyh,x
        adc vyh,x
        sta pyh,x
        sta VIC_SPR+9,y
        lda vyl,x
        adc #66                 ; (it stays below raster line 91: soft edge beside the moon)
        sta vyl,x
        bcc +
        inc vyh,x
+       dex
        bpl @s
        lda #$3f
        ldx spl
        cpx #24                 ; (in its first six frames it would hold up the colours of the horizon)
        bcc @ns
        lda #$0f
@ns:    bit birds
        bmi +
        ora #$c0
+       sta VIC_SPREN
        rts
cloudc: .byte WHITE,RED,BLACK,BLACK
sunc:   .byte YELLOW,YELLOW,LGREY,LGREY
svx:    .byte -2,2

; every second wave (A = 0, 1)
waves:
        lsr a
        ldx #NWAVE-1
        lda #(NWAVE-1)*32
        bcc +
        dex
        lda #(NWAVE-2)*32
        clc
+       adc fw_t                ; phase: 32*wave + 3*time
        adc fw_t
        adc fw_t
        sta wph
-       tay
        lda wtab,y              ; $18 + sine/32
        cpx #3
        bcs +
        ldy spl
        bne +
        and #7
        lsr a
        adc #$1a
+       ldy wavei,x
        sta EC1,y
        lda wph
        sec
        sbc #64
        sta wph
        dex
        dex
        bpl -
        rts

; ---------------------------------------------------------------- the sun: one line down (or up: the moon) when it is time
sunpos: lda sy                  ; sprites 0, 1: lower half, 2, 3: upper half, 4, 5: spray (fewest delays for the colours)
        sta VIC_SPR+5
        sta VIC_SPR+7
        clc
        adc #20
        cmp #WL                 ; (no sprite cycles in the lines of the water)
        bcc +
        lda #240
+       sta VIC_SPR+1
        sta VIC_SPR+3
        rts
sunstep:
        ldy skyn
        cpy #3
        beq @end
        lda fw_t                ; down at 262, to the horizon from 384 on, up again at 790
        cmp sunl,y
        lda fw_t+1
        sbc sunh,y
        bcc @r
        lda sy
        cmp sung,y
        beq @r
        lda #$ff
        bcs @up
        cpy #1
        bne +
        lda fw_t
        and #15
        bne @r
+       inc sy
        inc sy
        lda #0
@up:    dec sy
        sta son
        jsr sunpos
        lda #WL-2
        sec
        sbc sy
        jmp sunrow
@r:     rts
@end:   lda sl                  ; the end: it fades
        lsr a
        lsr a
        lsr a
        lsr a
        lsr a
        tax
        lda @fadet,x
        sta VIC_SMC1
        sta VIC_SCOL+4
        sta VIC_SCOL+5
        lda @fadet+1,x
        sta sunc+3
        ldx sl                  ; stars and glitter go out
        ldy #23
        lda #240
-       sta SCRA,x
        sta SCRB,x
        sta SCRA+640,x
        sta SCRB+640,x
        inx
        dey
        bpl -
@x:     rts
@fadet: .byte WHITE,LGREY,GREY,DGREY,0,0,0,0,0
sunl:   .byte <(262+SUNY-63),<0,<790
sunh:   .byte >(262+SUNY-63),>0,>790
sung:   .byte WL-1,WL-1,SUNY
; row A of the disc: clear or set
sunrow: cmp #42
        bcs @x
        sta ft
        lsr a                   ; and one row of light on the water for four rows of the disc
        bcs @d
        lsr a
        bcs @d
        cmp #6
        bcs @d
        asl a
        asl a
        asl a
        tay
        sta fq
        asl a
        asl a
        adc fq
        adc #34
        tax
-       lda glmap,y
        and son
        ora #240
        sta SCRA+640,x
        sta SCRB+640,x
        lda glc
        sta COLRAM+640,x
        inx
        iny
        tya
        and #7
        bne -
@d:     lda ft
        ldx #0
        cmp #21
        bcc +
        sbc #21
        ldx #128
+       stx fq
        jsr @t3
        adc fq
        tax
        lda ft                  ; the lower half is the upper one upside down
        cmp #21
        bcc +
        lda #41
        sbc ft
+       jsr @t3
        tay
        lda #3
        sta fq
-       lda sunm,y
        and son
        sta SUNSP,x
        lda sunm+63,y
        and son
        sta SUNSP+64,x
        inx
        iny
        dec fq
        bne -
@x:     rts
@t3:    sta bgn
        asl a
        adc bgn
        rts

; colours 1 and 2 of the object at raster line A: a pair for every 16 lines
; (box and diamond sink into the next sky already, where some of their pairs would hide faces:
;  then the pair in row altm is used from row altr on)
shades: clc
        adc #2
        lsr a
        lsr a
        lsr a
        lsr a
        ldy obj
        cpy skyn
        bcs +
        cmp altr,y
        bcc +
        cmp altm,y
        bcs +
        lda altm,y
+       clc
        adc obj8,y
        tay
        lda objcol,y
        rts
obj8:   .byte 0,12,24
altr:   .byte 5,7               ; (star: reads altm, 0 = never)
altm:   .byte 7,11,0
lsr4:   lsr a
        lsr a
        lsr a
        lsr a
        rts

; ---------------------------------------------------------------- raster events: the new look above line sl, the old one below
build:  ldy skyn
        jsr @look
        ldx #0
        stx bk
        inx
        stx bnew
        dex
        lda sl
        sta lm
@l:     ldy #0
        lda (bsrc),y
        ldy bnew
        beq @old
        cmp sl
        bcc @take
        ldy #0
        sty bnew
        ldy skyo
        jsr @look
        jmp @l
@old:   cmp lm
        bcc @adv
@take:  sta ELN,x
        jsr shades              ; the object's own colours
        sta EC2,x               ; (the VIC takes the low halves)
        jsr lsr4
        sta EC1,x
        ldy ln
        lda (bsrc),y
        sta EBG,x
        lsr a
        lsr a
        lsr a
        lsr a
        tay
        lda types,y
        sta EH,x
        cpy #4
        beq @soft
        dey
        dey
        bmi @sky
        bne @end
        ldy bk
        txa
        sta wavei,y
        inc bk
        bne +
@sky:   lda EBG,x               ; (a charset does not count)
        cmp #$10
        bcc +
        sta pc
        lda EC2,x
        sta pp
+
@nx:    inx
@adv:   inc bsrc
        bne @l
        inc bsrc+1
        bne @l
@end:   rts
; a soft edge from colour A = pc to B:  B AA B A BBB A B..   three events (no write at the end of a bad line)
@soft:  lda ELN,x
        clc
        adc #11
        cmp lm                  ; the old look must not get in between
        bcc +
        sta lm
+       lda ELN,x
        clc
        adc #3
        sta ELN+1,x
        adc #5
        sta ELN+2,x
        lda EBG,x
        sta EC1+2,x
        sta EC2+1,x
        sta EBG+1,x
        ldy pc
        sta pc
        tya
        sta EC1,x
        sta EC1+1,x
        sta EBG+2,x
        lda #$ff
        sta EC2,x
        sta EC2+2,x
        lda #<h_g
        sta EH+1,x
        sta EH+2,x
        lda ELN,x               ; the object changes its colours, too
        jsr shades
        pha
        sta E2F,x
        sta E2F+1,x
        sta E2S+2,x
        jsr lsr4
        sta E1F,x
        sta E1F+1,x
        sta E1S+2,x
        ldy pp
        pla
        sta pp
        tya
        sta E2S,x
        sta E2S+1,x
        sta E2F+2,x
        jsr lsr4
        sta E1S,x
        sta E1S+1,x
        sta E1F+2,x
        inx
        inx
        jmp @nx
@look:  lda lookn,y
        sta ln
        lda lookl,y
        sta bsrc
        lda lookh,y
        sta bsrc+1
@x:     rts
; from the top down: 8- 14- 30- 46- 62- 78- 94- 110- 126- 142- 158- 174- (mirror image)
objcol: .byte RED*16+PINK,RED*16+PINK,RED*16+PINK,RED*16+PINK,RED*16+PINK,RED*16+PINK,PURPLE*16+PINK,BLUE*16+PURPLE,BLUE*16+PURPLE,BLUE*16+PURPLE,BLUE*16+PURPLE,BLUE*16+PURPLE
        .byte LBLUE*16+CYAN,LBLUE*16+CYAN,LBLUE*16+CYAN,LBLUE*16+CYAN,LBLUE*16+CYAN,PURPLE*16+LBLUE,PURPLE*16+LBLUE,BLUE*16+PURPLE,BLUE*16+PURPLE,BLUE*16+PURPLE,BLUE*16+PURPLE,BLUE*16+LBLUE
        .byte RED*16+PINK,RED*16+PINK,RED*16+PINK,RED*16+PINK,RED*16+PINK,RED*16+ORANGE,RED*16+ORANGE,BROWN*16+ORANGE,BROWN*16+ORANGE,BROWN*16+ORANGE,BROWN*16+ORANGE,BROWN*16+ORANGE
types:  .byte <h_m,<h_s,<h_w,<h_b,<h_g

; ---------------------------------------------------------------- entry
part_main:
        jsr init
        jsr clear
        jsr newobj
        jsr build
        jsr locktimer
        jsr fw_wait_start
        sei
-       lda VIC_CR1             ; the default interrupt has just done this frame's tick
        bpl -
        jsr frame               ; sun and birds are there from the first picture on
        lda #0
        sta ev
        lda #$18
        sta VIC_CR1
        lda ELN
        sta VIC_RASTER
        lda EH
        sta $fffe
        lda #>h_s
        sta $ffff
        asl VIC_IRQ
        cli

; ---------------------------------------------------------------- main loop
loop:   jsr motion
c_mat:  jsr matrix
c_sha:  jsr shade
c_vec:  jsr vectors
c_pro:  jsr project
c_edg:  jsr edges
c_wai:
-       lda flip                ; the last picture must be visible before the other buffer is free
        bne -
c_fil:  jsr fill
        lda #1
        sta flip
        lda back
        eor #48
        sta back
c_era:  jsr erase
        lda fw_left+1
        bne loop
        lda fw_left
        cmp #6
        bcs loop
-       jsr fw_over
        bne -
        lda #0
        sta VIC_BORDER
        sta CIA1_CRA
        jmp fw_reset_video

; timer A of CIA 1 counts the 63 cycles of a raster line (blank screen: no cycles are stolen)
locktimer:
        ldx #0
        stx CIA1_CRA
        stx CIA1_TA+1
        lda #62
        sta CIA1_TA
-       bit VIC_CR1             ; (lines 0-199: no interrupt, no overflow of the line number)
        bmi -
        lda VIC_RASTER
        cmp #200
        bcs -
        sei
-       cmp VIC_RASTER
        beq -
        ldx VIC_RASTER
        .wait 3
-       .wait 53                ; look at the line number every 62 cycles until it is the old one
        inx
        cpx VIC_RASTER
        beq -
        .wait 50
        lda #$11
        sta CIA1_CRA
        cli
        rts

clear:  ldy #7                  ; the picture area (and init)
        ldx #0
        txa
@s:     .rept 4,i
        sta CHARS+i*$800,x
        .endr
        inx
        bne @s
        .rept 4,i
        inc @s+2+3*i
        .endr
        dey
        bne @s
        rts

; ---------------------------------------------------------------- fill the back buffer: rows of the new picture and of the one the buffer still shows
fill:   bit wet
        bpl +
        ldx #NC
        lda #127                ; the object goes down to the water line
-       sta tmax,x
        dex
        bpl -
+       ldy #0
        lda back
        beq +
        ldy #NC
+       sty t1
        tya
        clc
        adc #<OT
        sta @o1+1
        sta @o2+1
        sta @o3+1
        adc #<(OB-OT)
        sta @b1+1
        sta @b2+1
        sta @b3+1
        tya
        adc #<cdx
        sta @x1+1
        ldx #NC-1
@c:     lda tmin,x              ; first row pair: (Y-1)/2
        cmp tmin+1,x
        bcc +
        lda tmin+1,x
        clc
+       sbc #0
        lsr a
        cmp #64
        bcs @emp                ; nothing above the water in this column
        sta t0
@o1:    cmp OT,x
        bcc +
@o2:    lda OT,x
+       tay
        lda t0
@o3:    sta OT,x
        lda plr,y
        sta @j+1
        lda phr,y
        ora cbh,x
        sta @j+2
        lda tmax,x              ; last+1: (Y+1)/2
        cmp tmax+1,x
        bcs +
        lda tmax+1,x
+       lsr a
        adc #0
        sta t0
@b1:    cmp OB,x
        bcs +
@b2:    lda OB,x
+       tay
        lda t0
@b3:    sta OB,x
@go:    lda plr,y
        sta ep
        lda phr,y
        ora cbh,x
        sta ep+1
        ldy #0
        lda #$60
        sta (ep),y
        stx col
        ldy cly,x
@x1:    lda cdx,x
        tax
        lda #0
@j:     jsr $ffff
        ldy #0
        lda #$59
        sta (ep),y
        ldx col
@n:     dex
        bpl @c
        rts
@emp:   txa
        clc
        adc t1
        tay
        lda OB,y
        beq @n
        sta t0
        lda #0
        sta OB,y
        lda OT,y
        pha
        lda #127
        sta OT,y
        pla
        tay
        lda plr,y
        sta @j+1
        lda phr,y
        ora cbh,x
        sta @j+2
        ldy t0
        bne @go

; ---------------------------------------------------------------- clean L: line by line, or the rectangle around the object, two rows per turn
erase:  lda kind
        bne eblock
@next:  ldx nl                  ; the box has few lines: remove each of them
        beq @r
        dec nl
        ldy RX1-1,x
        lda elo,y
        sta ep
        lda ehi,y
        sta ep+1
        ldy #0
        lda #$60
        sta (ep),y
        ldy RX0-1,x
        lda elo,y
        sta @j+1
        lda ehi,y
        sta @j+2
        lda RSL-1,x
        sta slo
        lda RSH-1,x
        sta shi
        cmp #$80
        ldy RY0-1,x
        lda RFR-1,x
        tax
        lda #0
@j:     jsr $ffff
        ldy #0
        lda #$99
        sta (ep),y
        bne @next
@r:     rts
eblock: ldx #255                ; first and last column
-       inx
        cpx #NC
        bne +
        rts                     ; (nothing there)
+       lda tmin,x
        bmi -
        txa
        beq +
        bit wet
        bpl +
        dex                     ; (an edge may come out of the water in the column before)
+       jsr @adr
        sta @go+1
        sty @go+2
        ldx #NC
-       dex
        lda tmin,x
        bmi -
        inx
        jsr @adr                ; end of the loop: a jump instead of the store behind the last column
        sta ep
        sty ep+1
        ldy #2
-       lda (ep),y
        pha
        lda @tj,y
        sta (ep),y
        dey
        bpl -
        ldy ymax
        bpl +
        ldy #127
+       lda #0
@go:    jmp $ffff
@tj:    jmp @tail
@row:
        .rept NC,c
        sta L+floor(c/3)*$200+(c%3)*127,y
        sta L+floor(c/3)*$200+(c%3)*127-1,y
        .endr
@tail:  dey
        dey
        bmi @end
        cpy ymin
        bcs @go
@end:   ldy #0
-       pla
        sta (ep),y
        iny
        cpy #3
        bne -
        rts
@adr:   txa                     ; address of the stores for column X
        asl a
        sta t0
        txa
        asl a
        asl a
        clc
        adc t0
        adc #<@row
        ldy #>@row
        bcc +
        iny
+       rts

; ---------------------------------------------------------------- edges -> toggles
edges:  ldx ne
@e:     ldy EF1,x
        lda PAT,y
        ldy EF2,x
        eor PAT,y
        beq @n                  ; the same colour on both sides
        stx ei
        tay
        sty m3
        lda x4,y
        sta m2
        lda x16,y
        sta m1
        lda x64,y
        sta m0
        ldy EV1,x
        lda EV2,x
        tax
        lda SX,x
        sec
        sbc SX,y
        beq @n1                 ; covers no column
        bcs @ord
        eor #$ff
        adc #1
        sta dx
        stx t0                  ; left end in Y, right end in X
        tya
        tax
        ldy t0
        bpl @o2
@n1:    ldx ei
@n:     dex
        bpl @e
        rts
@ord:   sta dx
@o2:    lda SX,x
        sta x1
        lda SX,y
        sta x0
        lda VY,y
        sta y0
        lda VY,x
        sta y1
        sec
        sbc y0
        ldx #0
        bcs +
        eor #$ff
        adc #1
        dex
+       stx sgn
        ora #$80                ; slope = |dy| * 65536/dx, 8.8
        sta ufl
        sta ufh
        eor #$ff
        clc
        adc #1
        sta ugl
        sta ugh
        ldy dx
        ldx rl,y
        lda rh,y
        tay
        lda (ufl),y
        sec
        sbc (ugl),y
        sta slo
        lda (ufh),y
        sbc (ugh),y
        sta shi
        txa
        tay
        lda (ufh),y
        sec
        sbc (ugh),y
        clc
        adc slo
        tay
        lda shi
        adc #0
        eor sgn                 ; negative: -s-1, the carry adds the missing one
        sta shi
        tya
        eor sgn
        sta slo
        lda #$80
        sta fr0
        bit wet
        bmi @clip
@set:   lda kind
        bne +
        ldx nl
        inc nl
        lda fr0
        sta RFR,x
        lda x0
        sta RX0,x
        lda x1
        sta RX1,x
        lda y0
        sta RY0,x
        lda slo
        sta RSL,x
        lda shi
        sta RSH,x
+       ldy x1
        lda plo,y
        sta ep
        lda phi,y
        sta ep+1
        ldy #0
        lda #$60
        sta (ep),y
        ldy x0
        lda plo,y
        sta @j+1
        lda phi,y
        sta @j+2
        ldy y0
        ldx fr0
        lda shi
        asl a
@j:     jsr $ffff
        ldy #0
        lda #$b9
        sta (ep),y
        ldx ei
        dex
        bmi +
        jmp @e
+       rts
; an edge that crosses the water line: only the part above it
@clip:  lda y0
        ora y1
        bpl @set
        lda y0
        and y1
        bmi @skip
        ldx fr0
        lda shi
        asl a
        ldy y0
        bmi @up
        lda x0
        sta t0
-       inc t0
        txa
        adc slo
        tax
        tya
        adc shi
        tay
        bmi +
        lda t0
        cmp x1
        bcc -
+       lda t0
        sta x1
        jmp @set
@up:
-       inc x0
        txa
        adc slo
        tax
        tya
        adc shi
        tay
        bpl +
        lda x0
        cmp x1
        bcc -
@skip:  jmp @n1
+       lda x0
        cmp x1
        bcs @skip
        sty y0
        stx fr0
        jmp @set
x4:     .byte 0,4,8,12
x16:    .byte 0,16,32,48
x64:    .byte 0,64,128,192

; ---------------------------------------------------------------- multiplier
; A = b (1-255), then Y = a+128 (signed a):  a*b = (gfl/gfh),y - (ggl/ggh),y
.macro setmul
        sta gfl
        sta gfh
        eor #$ff
        clc
        adc #1
        sta ggl
        sta ggh
.endm
.macro mulr                     ; A = rounded high byte of a*b
        lda (gfl),y
        sec
        sbc (ggl),y
        sta tmp
        lda (gfh),y
        sbc (ggh),y
        asl tmp
        adc #0
.endm

; ---------------------------------------------------------------- object vectors
vectors:
        ldx nb
        lda zoom
        cmp ozoom
        beq @b
        sta ozoom
        setmul
-       lda BCO,x               ; lengths * zoom
        eor #$80
        tay
        lda (gfl),y              ; *2
        sec
        sbc (ggl),y
        sta tmp
        lda (gfh),y
        sbc (ggh),y
        asl tmp
        rol a
        sta SCO,x
        dex
        bne -
        ldx nb
@b:     lda SCO,x
        setmul
        ldy BAX,x
        sty col
        lda M+0,y
        tay
        mulr
        sta PX,x
        ldy col
        lda M+3,y
        tay
        mulr
        sta PY,x
        ldy col
        lda M+6,y
        tay
        mulr
        sta PZ,x
        dex
        bne @b
        jmp SUMS                ; generated:  lda P+i / clc / adc P+j / sta P+n

; ---------------------------------------------------------------- perspective
project:
        ldx #NC
        lda #0
        ldy #$ff
-       sta tmax,x
        sty tmin,x
        dex
        bpl -
        sta wet
        sta ymax
        sty ymin
        ldx nv
@v:     lda PZ,x
        eor #$80
        tay
        lda qtab,y
        setmul
        lda PY,x
        eor #$80
        tay
        lda (gfl),y
        sec
        sbc (ggl),y
        lda (gfh),y
        sbc (ggh),y
        bmi @neg
        clc
        adc cy
        bcc @y
        lda #255
        bne @y
@neg:   clc
        adc cy
        bcc +
        bne @y
+       lda #1
@y:     sta VY,x
        cmp ymin
        bcs +
        sta ymin
+       cmp ymax
        bcc +
        sta ymax
        tay
        bpl +
        sta wet
+
        lda PX,x
        eor #$80
        tay
        lda (gfl),y
        sec
        sbc (ggl),y
        lda (gfh),y
        sbc (ggh),y
        clc
        adc cx
        lsr a
        sta SX,x
        lsr a
        lsr a
        tay                     ; extents of the column
        lda VY,x
        cmp tmin,y
        bcs +
        sta tmin,y
+       cmp tmax,y
        bcc +
        sta tmax,y
+       dex
        cpx VF
        bcs @v
        rts

; ---------------------------------------------------------------- rotation matrix without multiplications (values + 127.5)
.macro avg i,j                  ; A = (sin[i] + sin[j]) / 2
        ldx i
        ldy j
        jsr avgs
.endm
.macro avn i,j                  ; A = (sin[j] - sin[i]) / 2
        ldx i
        ldy j
        jsr avns
.endm
matrix: ldx #0
@a:     ldy angp+1,x            ; sums and differences of the angles
        lda $0000,y
        sta tmp
        ldy angp,x
        lda $0000,y
        clc
        adc tmp
        sta S,x
        clc
        adc #64
        sta C,x
        lda $0000,y
        sec
        sbc tmp
        sta S+1,x
        clc
        adc #64
        sta C+1,x
        inx
        inx
        cpx #10
        bne @a
        avg C+1,C+0
        sta M+0
        avn S+0,S+1
        sta M+1
        ldx ay
        lda fw_sin,x
        sta M+2
        avn S+4,S+5
        sta M+5
        avg C+5,C+4
        sta M+8
        avn C+6,C+9             ; (c6-c5)/2
        sta p1
        avn C+8,C+7             ; (c8-c7)/2
        sta q1
        avn S+9,S+6             ; (s5-s6)/2
        sta p2
        avg S+8,S+7             ; (s7+s8)/2
        eor #$ff
        sta q2
        lda p1                  ; D
        clc
        adc q1
        ror a
        sta w
        avn S+3,S+2
        jsr addw
        sta M+3
        lda q1                  ; H
        eor #$ff
        clc
        adc p1
        ror a
        sta w
        avg S+2,S+3
        jsr addw
        sta M+7
        lda p2                  ; E
        clc
        adc q2
        ror a
        sta w
        avg C+2,C+3
        jsr addw
        sta M+4
        lda p2                  ; G
        eor #$ff
        clc
        adc q2
        ror a
        sta w
        avn C+2,C+3
        jsr addw
        sta M+6
        rts

avns:   lda fw_sin,x
        eor #$ff
        jmp +
avgs:   lda fw_sin,x
+       clc
        adc fw_sin,y
        ror a
        rts
angp:   .byte ay,az, ax,az, ay,ax, S,ax, ax,S+1

addw:   clc                     ; A + w - 127, clamped to 0..255
        adc w
        bcs +
        sbc #126                ; (C=0: subtracts 127)
        bcs @r
        lda #0
        rts
+       adc #128                ; (C=1: adds 129)
        bcc @r
        lda #255
@r:     rts

; ---------------------------------------------------------------- light and visibility: colour code of every face
shade:  ldx #2                  ; light from the right, above and in front
-       lda M+6,x
        eor #$ff
        clc
        adc M+0,x
        ror a
        sta tmp
        lda M+3,x
        eor #$ff
        clc
        adc tmp
        ror a
        sta LV,x
        lda #1
        sta m0,x
        dex
        bpl -
        lda kind
        bne ring
        ; ---- the box: brightest side = colour 3, darkest = colour 1
        lda #0
        ldx #5
-       sta PAT,x
        dex
        bpl -
        ldx #2
@a:     lda M+6,x               ; - : the positive side looks at us
        bmi +
        eor #$ff
        sta t0,x                ; (t0,t1,dx)
        lda LV,x
        jmp ++
+       sta t0,x
        lda LV,x
        eor #$ff
+       sta p1,x                ; brightness (p1,q1,p2)
        dex
        bpl @a
        lda p1
        cmp p1+1
        jsr @rk01
        lda p1
        cmp p1+2
        bcc +
        inc m0
        bcs ++
+       inc m2
+       lda p1+1
        cmp p1+2
        bcc +
        inc m1
        bcs ++
+       inc m2
+       ldx #2
@v:     lda SCO+1,x             ; visible: |n| > distance/3
        lsr a
        lsr a
        lsr a
        sta tmp
        lsr a
        lsr a
        adc tmp
        clc
        adc #128
        cmp t0,x
        bcs +
        ldy sidep,x
        lda M+6,x
        bpl @p
        ldy siden,x
@p:     lda m0,x
        sta PAT,y
+       dex
        bpl @v
        rts
@rk01:  bcc +
        inc m0
        rts
+       inc m1
        rts
sidep:  .byte 3,0,4
siden:  .byte 1,2,5

; ---- star and diamond: two rings of faces around one axis, mirrored pairs share their products
ring:   ldy rv                  ; (negative base vectors)
        jsr @neg
        ldy rk                  ; the axis
        jsr @neg
        lda M+6,y
        jsr half
        sta kz
        eor #$ff
        sta kz+1
        lda LV,y
        jsr half
        sta kl
        eor #$ff
        sta kl+1
        ldx np
        dex
@k:     stx col
        txa
        bit kind
        bpl +
        clc
        adc #5
+       tay
        sty w
        lda rca,y
        setmul
        ldy M+6
        jsr hmul
        sta pz
        bit kind
        bmi +
        ldy LV
        jsr hmul
        sta pl
+       ldy w
        lda rcs,y
        sta sgn
        lda rcb,y
        setmul
        ldx rv
        lda M+6,x
        eor sgn
        tay
        jsr hmul
        sta qz
        bit kind
        bmi +
        lda LV,x
        eor sgn
        tay
        jsr hmul
        sta ql
        clc
        adc pl
        sta rll
+        lda qz
        clc
        adc pz
        ldx col
        jsr facet
        lda ql
        sec
        sbc pl
        sta rll
        lda np
        asl a
        clc
        sbc col
        tax
        lda qz
        sec
        sbc pz
        jsr facet
        ldx col
        dex
        bmi +
        jmp @k
+
        ; the table of the diamond
        ldx #3
        lda M+7
        cmp #128+19
        bcs +
        ldx #1
+       stx PAT+16+16
        rts

@neg:   .rept 3,i
        lda M+i*3,y
        eor #$ff
        sta M+9+i*3,y
        .endr
        rts
half:   eor #$80                ; (A-128)/2
        cmp #$80
        ror a
        rts
hmul:   lda (gfl),y
        sec
        sbc (ggl),y
        lda (gfh),y
        sbc (ggh),y
        rts
; faces X (front ring) and X+16 (back ring): A = depth of the normal, rll = its light, without the axis part
facet:  sta rz
        ldy #1
@f:     lda rz
        clc
        adc kz,y
        eor #$80
        cmp thr
        bcs @hid
        bit kind
        bmi @gl
        lda rll
        clc
        adc kl,y
        eor #$80
        cmp #128+27
        bcs @hi
        cmp #128+6
        lda #1
        adc #0
        bne @st
@hi:    lda #3
        bne @st
@gl:    stx tmp                 ; glass: neighbours differ
        tya
        eor tmp
        and #1
        ora #2
        bne @st
@hid:   lda #0
        bit kind
        bpl @st
        stx tmp
        tya
        eor tmp
        and #1
@st:    sta PAT,x
        txa
        clc
        adc #16
        tax
        dey
        bpl @f
        rts
; |cos|, |sin| * 128 of the five face pairs of the star, then of the diamond
rca:    .byte 0.937*128,0.0436*128,0.6225*128,0.9636*128,0.552*128, 0.5*128,128,0.5*128
rcb:    .byte 0.350*128,0.999*128,0.7826*128,0.267*128,0.834*128, 0.866*128,1,0.866*128
rcs:    .byte $ff,$ff,0,$ff,0, $ff,0,0

; ---------------------------------------------------------------- the script: everything is a function of the picture's time T
motion: ldx #0                  ; two frames per picture, more when we are late, but not faster than the time
@w:     inx                     ; X: spare time, 20 cycles per step
        nop
        nop
        bne +
        dex
+       lda fw_t
        sec
        sbc T
        beq @w
        bmi @w
        tay
        txa                     ; the cube comes as close as the spare time allows
        lsr a
        lsr a
        lsr a
        lsr a
        lsr a
        tax
        lda zb
        clc
        adc dzoom,x
        cmp #ZMIN
        bcs +
        lda #ZMIN
+       cmp #ZMAX
        bcc +
        lda #ZMAX
+       sta zb
        dey
        bne +
        iny
+       iny
c_go:   ldx obj
@step:  inc T
        inc pt
        bne +
        inc pt+1
+       lda rot                 ; the main rotation
        clc
        adc kick
        bcc +
        inc rot+1
        clc
+       adc spd,x
        sta rot
        bcc +
        inc rot+1
+       lda kick
        lsr a
        lsr a
        lsr a
        eor #$ff
        sec
        adc kick
        sta kick
        inc bf
        lda bf
        cmp #24
        bcc +
        lda #220                ; a kick on every beat
        sta kick
        lda #0
        sta bf
+       dey
        bne @step
        ; ---- next object
        lda pt
        cmp #<384
        lda pt+1
        sbc #>384
        bcc +
        lda pt
        sbc #<384
        sta pt
        sty pt+1
        inc obj
        jsr newobj
+       ; ---- frames left for this object
        lda #<384
        sec
        sbc pt
        tax
        lda #>384
        sbc pt+1
        beq +
        ldx #255
+       lda fw_left+1
        bne +
        lda fw_left
        sec
        sbc #46
        bcs @l
        lda #0
@l:     sta tmp
        cpx tmp
        bcc +
        tax
+       stx rem
        ; ---- the next sky
        ldy obj
        txa
        cmp skyr,y
        bcs +
        cpy skyn
        bne +
        sty skyo
        inc skyn
        lda #0
        sta sl
+       ; ---- out of the water, into the water
        lda pt+1
        bne +
        lda pt
        cmp #100
        bcc @in
        sbc #187                ; it dives in the middle of its phase, too, and leaps out again on the beat
        bcs @mid
        eor #$ff
@mid:   sbc #4
        bcs @in
        lda #0
@in:    adc #3
        cmp rem
        bcs +
        tax
+       txa
        cmp #21
        bcc +
        lda #21
        clc
+       sta dep
        sta tmp
        asl a
        adc tmp
        tax
        lda #75
        sec
        sbc fw_sin,x
        sta cy
        lda bf                  ; hops on the beat
        asl a
        asl a
        adc bf
        adc #6
        jsr sin16
        eor #$ff
        sec
        adc cy
        sta cy
        ; ---- spray when it goes through the surface
        ldx #0
        lda dep
        cmp #9
        bcc +
        inx
+       cpx spf
        beq +
        stx spf
        jsr spray
+       ; ---- sideways, size
        lda pt+1
        lsr a
        lda pt
        ror a
        sta w                   ; time/2
        jsr sin16
        cmp #$80
        ror a
        clc
        adc #CXM
        sta cx
        lda pt
        clc
        adc #118
        jsr sin16
        ldy obj
        clc
        adc zb,y
        sta zoom
        ; ---- angles
        dey
        bmi @box
        beq @dia
        lda rot+1
        sta az
        lda pt
        jsr sin16               ; (3/4 of sin32: at 45 degrees the arms would cover each other)
        sta ay
        cmp #$80
        ror a
        clc
        adc ay
        sta ay
        lda w
        jsr sin16
        sta ax
        jmp caption
@dia:   lda rot+1
        sta ay
        lda pt
        jsr sin16
        sec
        sbc #10
        sta ax
        lda w
        jsr sin16
        sta az
        jmp caption
        ; ---- the box changes its shape: first a cube, later all three lengths swing
@box:   lda rot+1
        clc
        adc #200
        sta ay
        lda w
        adc #40
        sta ax
        lsr a
        sta az
        ldy #2
        sty ozoom               ; (never a zoom value: new lengths)
@bx:    lda #0
        ldx w
        cpx #96
        bcc +
        lda boxp,y
        clc
        adc pt
        adc pt
        jsr sin16
        clc
+       adc #54
        sta BCO+1,y
        dey
        bpl @bx
; ---- caption: fades in and out
caption:                        ; min(pt-46, rem-36)
        lda pt+1
        bne +
        lda pt
        sbc #46
        bcs @c
@0:     lda #0
        beq +++
+       lda #255
@c:     sta tmp
        lda rem
        sbc #36
        bcc @0
        cmp tmp
        bcc +
        lda tmp
+       lsr a
        lsr a
        cmp #3
        bcc +
        lda #3
+       cmp capc
        beq @rts
        sta capc
        tay
        ldx #23
-       lda capr,y
        sta COLRAM+24*40+8,x
        txa
        clc
        adc #CTEXT
        cpy #0
        bne +
        lda #240
+       sta SCRA+24*40+8,x
        sta SCRB+24*40+8,x
        dex
        bpl -
@rts:   rts
sin32:  tax                     ; sine of A, +-32, +-16
        lda fw_sin,x
        eor #$80
        cmp #$80
        ror a
        cmp #$80
        ror a
        rts
sin16:  jsr sin32
        cmp #$80
        ror a
        rts
capr:   .byte 0,BLUE,CYAN,WHITE
skyr:   .byte 34,34,1
boxp:   .byte 0,85,170
zb:     .byte 150,234,239
dzoom:  .byte -8,-3,0,2,2,3,4,4
ZMIN    = 120
ZMAX    = 230
spd:    .byte 150,230,200       ; units (256 = one turn) per frame

spray:  ldx #1
-       lda cx
        clc
        adc #24+SC0*8+4-12
        sta topx,x
        lda #0
        sta pyl,x
        sta vyl,x
        lda #WL-12
        sta pyh,x
        lda svy,x
        sta vyh,x
        dex
        bpl -
        lda #30
        sta spl
        rts
svy:    .byte -6,-5

; ---------------------------------------------------------------- next object
get:    ldy #0
        lda (os),y
        inc os
        bne +
        inc os+1
+       tay                     ; (flags)
        rts
emit:   ldy #0
        sta (gd),y
        inc gd
        bne +
        inc gd+1
+       rts
newobj: ldy obj
        lda objl,y
        sta os
        lda objh,y
        sta os+1
        ldx #256-NPAR
-       jsr get                 ; nb..  see objects
        sta.b (params+NPAR)&255,x
        inx
        bne -
        stx ozoom               ; (never a zoom value)
        inx
-       jsr get
        sta BAX,x
        jsr get
        sta BCO,x
        asl a
        sta SCO,x               ; (about right: the first picture is shaded before they are scaled)
        inx
        cpx nb
        bcc -
        beq -
        stx p2
        ; code for the sums:  lda P+i / clc / adc P+j / sta P+n    or sec / sbc
        lda #<SUMS
        sta gd
        lda #>SUMS
        sta gd+1
@s:     jsr get
        bmi @se
        sta p1                  ; i
        jsr get
        sta q1                  ; j, bit 7 = minus
        lda #PX
@co:    sta gc
        lda #$a5
        jsr emit
        lda p1
        jsr @ad
        lda q1
        cmp #$40
        bne +
        ldx #$fd                ; half:  cmp #$80 / ror
-       lda half+2-$fd,x
        jsr emit
        inx
        bne -
        beq @st
+       asl a
        lda #$18
        bcc +
        lda #$38
+       jsr emit
        lda q1
        asl a
        lda #$65
        bcc +
        lda #$e5
+       jsr emit
        lda q1
        and #$7f
        jsr @ad
@st:    lda #$85
        jsr emit
        lda p2
        jsr @ad
        lda gc
        clc
        adc #32
        bne @co
        inc p2
        bne @s
@ad:    clc
        adc gc
        jmp emit
@se:    lda #$60
        jsr emit
        ; groups of gn edges, four fields each: + index (bit 6) + 1 (bit 7)
        lda #<EV1
        sta gd
        lda #>EV1
        sta gd+1
@g:     ldx #4
@f:     jsr get
        sta t0
        ldy #0
@i:     lda #0
        bit t0
        bvc @c
        tya
        bit t0
        bpl @c
        adc #1                  ; (C=0)
        cmp gn
        bcc @c
        lda #0
@c:     sta t1
        lda t0
        and #$3f
        clc
        adc t1
        sta (gd),y
        iny
        cpy gn
        bne @i
        lda gd+1
        adc #3                  ; (C=1)
        sta gd+1
        dex
        bne @f
        sbc #15                 ; (C=0)
        sta gd+1
        lda gd
        clc
        adc gn
        sta gd
        dec gs
        bne @g
        ; colour 3: canvas and mirror
        lda #<(COLRAM+SC0)
        sta gd
        lda #>(COLRAM+SC0)
        sta gd+1
        ldx #0
@r:     lda c3
        cpx #16
        bcc +
        lda c3m
+       ldy #NC-1
-       sta (gd),y
        dey
        bpl -
        lda gd
        clc
        adc #40
        sta gd
        bcc +
        inc gd+1
+       inx
        cpx #24
        bne @r
        lda obj                 ; the stars come out
        cmp #2
        bne +
        lda #CYAN
        sta glc
        ldx #44
-       ldy rl+20,x             ; (anywhere in the sky, not in the canvas)
        lda SCRA,y
        cmp #240
        bne @ns
        txa
        and #3
        clc
        adc #241
        sta SCRA,y
        sta SCRB,y
        lda #CYAN
        sta COLRAM,y
@ns:    dex
        bpl -
+
        ; caption
        lda #<(CHARS+$1800+CTEXT*8)
        sta gd
        lda #>(CHARS+$1800+CTEXT*8)
        sta gd+1
-       jsr get
        bmi @done
        ldx #>(fw_font/8)
        stx ep+1
        ora #<(fw_font/8)
        asl a
        rol ep+1
        asl a
        rol ep+1
        asl a
        rol ep+1
        sta ep
        ldx #0
        ldy #0
@gl:    lda (ep),y
        sta (gd),y
        iny
        cpy #8
        bne @gl
        lda gd
        clc
        adc #8
        sta gd
        bne -
        inc gd+1
        bne -
@done:  rts

; ================================================================ data
ft:     .byte 0
fq:     .byte 0
spl:    .byte 0                 ; spray: frames to go
son:    .byte 0
rem:    .byte 0                 ; frames until this object has gone
ln:     .byte 0
bk:     .byte 0
bnew:   .byte 0
wph:    .byte 0
birds:  .byte 0                 ; bit 7: they have gone
lm:     .byte 0
pc:     .byte 0
pp:     .byte 0
skyo:   .byte 0
glc:    .byte YELLOW            ; light on the water
spf:    .byte 0
dep:    .byte 0                 ; how far it is out of the water: 0-21
pz:     .byte 0
pl:     .byte 0
qz:     .byte 0
ql:     .byte 0
rz:     .byte 0
rll:    .byte 0
kz:     .byte 0,0
kl:     .byte 0,0
; objects: parameters / base vectors: axis (9+: negative), length / sums i, j (bit 7: minus, $40: i/2), $ff
;          groups of edges: vertex 1, vertex 2, face 1, face 2: base, + index ($40) or + next index ($c0) / caption
objl:   .byte <box,<gem,<star
objh:   .byte >box,>gem,>star

box:    .byte 3,13,6,11,4,3, 0,0,0,0,0, 8+WHITE,8+WHITE
        .byte 0,54,1,54,2,54
        .byte 1,2, 1,$82, 4,3, 3,$85, 3,$84, 5,3, 4,$83, 0,$89, 0,$86, 5,$83, $ff
        ; corners 6-9 +Z, 10-13 -Z; faces 0 +Y  1 -X  2 -Y  3 +X  4 +Z  5 -Z
        .byte $46,$c6,$40,4, $4a,$ca,$40,5, $c6,$ca,$40,$c0
        .scr "   SOLID 3D AT 25 FPS   "
        .byte $ff

GR      = 90                    ; girdle (the table has half the size)
gem:    .byte 5,25,13,23,6,4, $80,3,1,2,128-12, 8+WHITE,8+CYAN
        .byte 2,GR, 0,GR*0.866, 9+1,57, 9+1,20, 1,78
        ; 6-12 directions
        .byte 1,$40, 6,$40, 2,$40, 2,6, 2,$86, 8,7, 8,$87, 5,0
        .byte 3,$86, 3,12, 3,11, 3,6, 3,$8c, 3,$8b
        .byte 4,$81, 4,10, 4,9, 4,1, 4,$8a, 4,$89, $ff
        ; 13 culet, 14-19 table, 20-25 girdle; faces 0-5 crown, 16-21 pavilion, 32 table
        .byte $40+14,$c0+14,32,$40, $c0+14,$c0+20,$40,$c0, $40+20,$c0+20,$40,$50, $c0+20,13,$50,$d0
        .scr "GLASS: 13 FACES AT ONCE "
        .byte $ff

SR      = 95                    ; star: tips, notches
SI      = 40
star:   .byte 11,22,11,29,10,3, 1,5,2,1,128-6, 8+YELLOW,8+YELLOW
        .byte 0,SR*0.951, 0,SR*0.588, 0,SI*0.588, 0,SI*0.951
        .byte 9+1,SR*0.309, 1,SR*0.809, 9+1,SI*0.809, 1,SI*0.309, 9+1,SR, 1,SI, 9+2,33
        .byte 0,$8b, 9,0, 7,3, 5,1, 8,4, 6,2, 10,0, 6,$82, 8,$84, 5,$81, 7,$83, $ff
        ; 11, 12 tips of the axis, 13-22 outline; faces 0-9 front, 16-25 back
        .byte 11,$c0+13,$40,$c0, 12,$c0+13,$50,$d0, $40+13,$c0+13,$40,$50
        .scr "  20 FACETS SHADED LIVE "
        .byte $ff

res_end:
        .print "resident end",res_end
        .assert * <= L,"resident code too long"

; ================================================================ the rest of the data
* = SPRITES
; looks: raster lines (not = 0 mod 8) / $00 + charset, $10 + colour: sky, object, $20 + colour: wave, $30 end,
;   $40 + colour: soft edge, 10 lines, first line = 1 mod 8 (no colour starts right before or after a bad line), not after a charset
; (no colour edge on the lines behind a change of the charset: the bad line would push it out of the blanking)
.macro waterl
        .byte 174,178,180,182,187,191,195,202,211,221,236
.endm
NWAVE   = 8
lookl:  .byte <day,<sunset,<night,<black
lookh:  .byte >day,>sunset,>night,>black
lookn:  .byte (sunset-day)/2,(night-sunset)/2,(black-night)/2,(lookz-black)/2
day:    .byte 4,8,22,57,95,105,129,143,153
        waterl
        .byte 0,$16,$1e,$4e,2,$43,$43,4,$41, $16,$2e,$21,$23,$23,6,$2e,$2e,$2e,$26,$30
sunset: .byte 4,8,20,49,81,95,129,143,153,169
        waterl
        .byte 0,$10,$16,$44,$4a,2,$48,4,$47,$11, $12,$27,$28,$22,$22,6,$24,$24,$26,$20,$30
night:  .byte 4,8,81,95,113,143,153,166
        waterl
        .byte 0,$10,$46,2,$44,4,$4a,$13, $1e,$26,$2e,$26,$26,6,$26,$26,$20,$20,$30
black:  .byte 4,8,95,143
        waterl
        .byte 0,$10,2,4, $10,$20,$20,$20,$20,6,$20,$20,$20,$20,$30
lookz:
; light on the water: rows of eight characters
glmap:  .byte 0,15,15,15,15,0,0,0, 0,0,15,15,0,0,0,0
        .byte 1,2,3,4,5,6,0,0, 0,7,8,9,10,0,0,0, 0,11,12,13,14,0,0,0, 0,0,15,15,0,0,0,0

; upper half of the disc, two multicolour sprites: 10 = rim, 01 = middle
.macro disc sx
        .rept 21,y
        .rept 3,b
v       := 0
        .rept 4,j
r       = pow((sx+b*8+j*2-23)/21,2)+pow((y-20.5)/21,2)
v       := v*4 + (r<0.62 ? 1 : (r<1 ? 2 : 0))
        .endr
        .byte v
        .endr
        .endr
.endm
sunm:   disc 0
        disc 24

.macro gull bx,by,up            ; is the pixel (x,y) part of a bird?
d       = abs(x-bx)
g       := g || (d <= 3.5 && y == by+(up ? 2-floor(d*0.9) : floor(d*0.9)))
.endm
flock:  .rept 2,f
        .rept 21,y
        .rept 3,b
v       := 0
        .rept 8,j
x       = b*8+j
g       := 0
        gull 4,8,f
        gull 13,2,1-f
        gull 19,12,f
v       := v*2+(g ? 1 : 0)
        .endr
        .byte v
        .endr
        .endr
        .byte 0
        .endr

        .assert * <= SUNSP,"data too long"
        .print "data end",*

; ================================================================ init: runs in the picture area
* = CHARS
.virtual gd+3
da:     .res 2
ra:     .res 2
la:     .res 2
va:     .res 2
gk:     .res 2
gx:     .res 1
rc:     .res 1
rd:     .res 1
.endv
init:   lda #0
        sta VIC_BORDER
        sta VIC_BG0
        tax
-       sta $20,x
        inx
        cpx #$e0
        bne -
        lda #2
        sta CIA2_PRA
        lda #0
        sta $7fff
        tax
-       .rept 12,i
        sta L+i*$100,x
        .endr
        .rept 4,i
        sta COLRAM+i*$100,x
        .endr
        sta SUNSP,x
        sta SPRAY,x
        inx
        bne -
-       lda fw_sin,x            ; (X = 0)
        lsr a
        lsr a
        lsr a
        lsr a
        lsr a
        ora #$18
        sta wtab,x
        inx
        bne -
        jsr gensqr
        jsr genchain
        jsr genplot
        jsr gentab
        jsr genq
        jsr genscr
        ldx #$7f                ; characters 240-255 of each charset
-       lda chr0,x
        sta CHARS+$780,x
        sta CHARS+$f80,x
        lda chr2,x
        sta CHARS+$1780,x
        lda chr3,x
        sta CHARS+$1f80,x
        dex
        bpl -
        ldx #26
-       lda drop,x              ; two drops in each of two sprites
        sta SPRAY-1,x
        sta SPRAY+31,x
        sta SPRAY+65,x
        sta SPRAY+93,x
        dex
        bpl -
        ldx #127
-       lda flock,x
        sta BIRDS,x
        dex
        bpl -
        ldx #7                  ; the cloud
-       lda cmap,x
        sta SCRA+CLOUD,x
        sta SCRB+CLOUD,x
        lda cmap+8,x
        sta SCRA+CLOUD+40,x
        sta SCRB+CLOUD+40,x
        lda #WHITE
        sta COLRAM+CLOUD,x
        sta COLRAM+CLOUD+40,x
        dex
        bpl -
        ldx #7
-       lda sprp,x
        sta SCRA+$3f8,x
        sta SCRB+$3f8,x
        dex
        bpl -
        ; constant pointer bytes
        lda #3
        sta gfl+1
        sta ufl+1
        sta ugl+1
        lda #6
        sta gfh+1
        sta ufh+1
        sta ugh+1
        lda #2
        sta ggl+1
        lda #5
        sta ggh+1
        lda #$80
        sta scr
        lda #48
        sta back
        lda #SUNY
        sta sy
        lda #$ff
        sta son
        sta sl
        lda #$0f
        sta VIC_XMSB
        sta VIC_SPRMC
        lda #WHITE
        sta VIC_SMC1
        sta VIC_SCOL+4
        sta VIC_SCOL+5
        lda #BLACK
        sta VIC_SCOL+6
        sta VIC_SCOL+7
        lda #<296
        sta VIC_SPR
        sta VIC_SPR+4
        lda #<320
        sta VIC_SPR+2
        sta VIC_SPR+6
        jsr sunpos
        lda #41                 ; draw the sun
-       pha
        jsr sunrow
        pla
        sec
        sbc #1
        bpl -
        rts
cmap:   .byte 240,245,246,247,248,249,240,240, 250,251,252,252,252,252,253,254
sprp:   .rept 4,i
        .byte (SUNSP-CHARS)/64+(i^2)
        .endr
        .byte (SPRAY-CHARS)/64,(SPRAY-CHARS)/64+1,BPTR,BPTR
drop:   .byte 0,0,0, 0,16,0, 0,16,0, 0,56,0, 0,56,0, 0,124,0, 0,124,0, 0,124,0, 0,56,0
; floor(i*i/4), i = -384..383
gensqr: lda #$02
        sta da+1
        lda #$05
        sta ra+1
        lda #0
        sta da
        sta ra
        sta va
        tay
        lda #$90                ; f(-384) = $9000, f(i+1) = f(i) + (i+1 >> 1)
        sta va+1
        lda #$fe                ; i+1
        sta gk+1
        lda #$81
        sta gk
@l:     lda va
        sta (da),y
        lda va+1
        sta (ra),y
        lda gk+1
        cmp #$80
        ror a
        tax
        lda gk
        ror a
        clc
        adc va
        sta va
        txa
        adc va+1
        sta va+1
        inc gk
        bne +
        inc gk+1
+       iny
        bne @l
        inc da+1
        inc ra+1
        lda da+1
        cmp #5
        bne @l
        rts

.macro op o,p                   ; one instruction with an absolute address
        lda #o
        sta (gd),y
        iny
        lda p
        sta (gd),y
        iny
        lda p+1
        sta (gd),y
        iny
.endm
; six chains:  eor L,y / sta D,x  twice, then  sta mirror,x
genchain:
        ldx #0
@t:     stx gx
        txa
        asl a
        tay
        asl a
        adc #>CHN
        sta gd+1
        lda #0
        sta gd
        tya
        adc #>L
        sta la+1
        lda #1
        sta la
        txa                     ; first column: 288*chain
        asl a
        asl a
        asl a
        asl a
        asl a
        sta da
        clc
        adc #47
        sta ra
        txa
        ora #>CHARS
        sta da+1
        adc #$18
        sta ra+1
        lda #24
        sta rc
        asl a
        sta rd
        lda #64
        sta gc
@p:     ldy #0
        op $59,la
        op $9d,da
        inc la                  ; (1 to 127)
        inc da                  ; (even to odd)
        op $59,la
        op $9d,da
        op $9d,ra
        inc la
        inc da
        bne +
        inc da+1
+       dec rc
        bne +
        lda #24
        sta rc
        lda da
        clc
        adc #<($800-48)
        sta da
        lda da+1
        adc #>($800-48)
        sta da+1
+       lda gd
        clc
        adc #15
        sta gd
        bcc +
        inc gd+1
+       lda ra
        bne +
        dec ra+1
+       dec ra
        dec rd
        bne +
        lda ra
        sec
        sbc #<($800-48)
        sta ra
        lda ra+1
        sbc #>($800-48)
        sta ra+1
+       dec gc
        beq +
        jmp @p
+       lda gd                  ; the last row takes no toggle (it is next to the following column)
        sec
        sbc #9
        sta gd
        bcs +
        dec gd+1
+       lda #$2c
        ldy #0
        sta (gd),y
        ldx gx
        inx
        cpx #6
        beq +
        jmp @t
+       rts

; the plotter and the eraser: one block per pixel column
genplot:
        lda #<PLOT
        sta gd
        lda #>PLOT
        sta gd+1
        ldx #0
@d:     jsr addrs
        lda gd
        sta plo,x
        lda gd+1
        sta phi,x
        txa
        and #3
        clc
        adc #m0
        sta t_m+1
        lda #t_ext-t_plot
        ldy #0
        jsr copy
        txa
        and #3
        bne +
        lda #t_dda-t_plot
        ldy #t_ext-t_plot
        jsr copy
+       cpx #4*NC-1
        beq @e
        lda #t_end-t_plot
        ldy #t_dda-t_plot
        jsr copy
        inx
        bne @d
@e:     jsr @rts
        sta phi+4*NC
        sty plo+4*NC
        ldx #0
@c:     jsr addrs
        lda gd
        sta elo,x
        lda gd+1
        sta ehi,x
        ldy #t_clr-t_plot
        txa
        and #3
        beq +
        lda #t_clc-t_plot
        bne ++
+       lda #t_cx-t_plot
+       jsr copy
        cpx #4*NC-1
        beq @f
        lda #t_ce-t_plot
        ldy #t_cx-t_plot
        jsr copy
        inx
        bne @c
@f:     jsr @rts
        sta ehi+4*NC
        sty elo+4*NC
        rts
@rts:   lda gd+1
        pha
        lda gd
        pha
        ldy #0
        lda #$60
        jsr emit
        pla
        tay
        pla
        rts
; address of L for pixel column X, per canvas column: tmin, tmax
addrs:  txa
        lsr a
        lsr a
        tay
        clc
        adc #tmin
        sta t_ext+1
        sta t_ext+5
        adc #NC+1
        sta t_ext+7
        sta t_ext+11
        lda #>L
        sta gk+1
        tya
-       cmp #3
        bcc +
        sbc #3
        inc gk+1
        inc gk+1
        bne -
+       tay
        lda #0
-       dey
        bmi +
        clc
        adc #127
        bne -
+       sta t_a1+1
        sta t_a2+1
        sta t_clr+1
        lda gk+1
        sta t_a1+2
        sta t_a2+2
        sta t_clr+2
        rts
copy:   sta gc                  ; template bytes Y to A-1
        sty rd
        lda gd
        sec
        sbc rd
        sta gd
        bcs +
        dec gd+1
+
-       lda t_plot,y
        sta (gd),y
        iny
        cpy gc
        bne -
        tya
        clc
        adc gd
        sta gd
        bcc +
        inc gd+1
+       rts

t_plot:
t_a1:   lda L,y
t_m:    eor.b m0
t_a2:   sta L,y
t_ext:  cpy.b tmin              ; (only in the first of the four columns of a character)
        bcs +
        sty.b tmin
+       cpy.b tmax
        bcc +
        sty.b tmax
        clc
+
t_dda:  txa
        adc.b slo
        tax
        tya
        adc.b shi
        tay
t_end:
t_clr:  sta L,y
t_clc:  clc                     ; (as the plotter does in the first column of a character)
t_cx:   txa
        adc.b slo
        tax
        tya
        adc.b shi
        tay
        lda #0
t_ce:

gentab: ldx #0                  ; per column
        stx gc
@c:     ldy #0
@k:     lda gc
        asl a
        asl a
        clc
        adc #>CHN
        sta cbh,x
        lda m127,y
        sta cly,x
        lda m96,y
        sta cdx,x
        adc #48
        sta cdx+NC,x
        inx
        cpx #NC
        beq +
        iny
        cpy #3
        bne @k
        inc gc
        bne @c
+       ldx #2*NC-1
-       lda #127
        sta OT,x
        lda #0
        sta OB,x
        dex
        bpl -
        ; 65535/dx for the slopes
        ldx #1
@r:     lda #$ff
        sta va
        sta va+1
        lda #0
        ldy #16
@div:   asl va
        rol va+1
        rol a
        stx gx
        cmp gx
        bcc +
        sbc gx
        inc va
+       dey
        bne @div
        lda va+1
        sta rh,x
        lda va
        sta rl,x
        inx
        cpx #4*NC+1
        bne @r
        rts
; perspective: 65535/(256+i)
genq:   ldx #0
        stx va
        lda #$ff
        sta va+1
        sta gx
-       lda gx
        sta qtab,x
        inx
        beq +
        clc
        adc va
        sta va
        bcc -
        inc va+1
        bne -
        txa
        eor #$ff
        sec
        adc va
        sta va
        lda #$fe
        adc #0
        sta va+1
        dec gx
        bne -
+       ldy #0                  ; i*15 (X = 0)
        tya
-       sta plr,x
        pha
        tya
        sta phr,x
        pla
        clc
        adc #15
        bcc +
        iny
+       inx
        cpx #65
        bne -
        rts
m96:    .byte 0,96,192
m127:   .byte 0,127,254

; screens: blank everywhere (character 240), the canvas in the middle
genscr: ldx #0
-       lda #240
        .rept 4,i
        sta SCRA+i*$100,x
        sta SCRB+i*$100,x
        .endr
        inx
        bne -
        lda #<(SCRA+SC0)
        sta da
        sta ra
        lda #>(SCRA+SC0)
        sta da+1
        lda #>(SCRB+SC0)
        sta ra+1
        ldx #0                  ; row 0-23
        stx gc                  ; row in the charset
@r:     lda gc
        ldy #0
@c:     sta (da),y
        clc
        adc #6
        sta (ra),y
        adc #6
        iny
        cpy #NC
        bne @c
        lda da
        clc
        adc #40
        sta da
        sta ra
        bcc +
        inc da+1
        inc ra+1
+       ldy gc
        iny
        cpy #6
        bne +
        ldy #0
+       sty gc
        inx
        cpx #24
        bne @r
        ; the island
        ldx #5
-       .rept 4,i
        lda islmap+i*6,x
        sta SCRA+(12+i)*40+1,x
        sta SCRB+(12+i)*40+1,x
        .endr
        dex
        bpl -
        rts

chr0:   .fill 8,0               ; blank, stars
        .byte 0,0,0,16,0,0,0,0
        .byte 0,2,0,0,0,0,0,0
        .byte 0,0,0,0,0,64,0,0
        .byte 0,0,16,56,16,0,0,0
; the cloud: 64x16 pixels, filled downwards from five arcs
.macro cl cx,cy
        .rept 8,l
y       = cy*8+l
v       := 0
        .rept 8,j
x       = cx*8+j
in      = (y >= 11-5*sqrt(max(0,1-pow((x-11)/10,2))) && abs(x-11)<10) || (y >= 8-6*sqrt(max(0,1-pow((x-21)/9,2))) && abs(x-21)<9) || (y >= 7-7*sqrt(max(0,1-pow((x-34)/11,2))) && abs(x-34)<11) || (y >= 9-5*sqrt(max(0,1-pow((x-46)/8,2))) && abs(x-46)<8) || (y >= 12-4*sqrt(max(0,1-pow((x-54)/8,2))) && abs(x-54)<8) ? 1 : 0
v       := v*2+(y == 15 ? 0 : (y == 14 ? in*((x+1)%2) : in))
        .endr
        .byte v
        .endr
.endm
        cl 1,0
        cl 2,0
        cl 3,0
        cl 4,0
        cl 5,0
        cl 0,1
        cl 1,1
        cl 3,1
        cl 6,1
        cl 7,1
        .fill 8,0
chr2:   .fill 8,0
        .byte $00,$01,$07,$0e,$18,$11,$03,$07
        .byte $00,$f0,$fc,$3e,$1f,$fe,$ff,$1f
        .byte $00,$18,$fc,$ff,$c7,$00,$80,$c0
        .byte $00,$00,$00,$00,$80,$c0,$40,$40
        .byte $0c,$08,$18,$10,$00,$00,$00,$00
        .byte $37,$26,$66,$46,$46,$46,$06,$0e
        .byte $e0,$f0,$70,$30,$10,$10,$00,$00
        .byte $0c,$0c,$0c,$1c,$18,$18,$18,$18
        .byte $00,$00,$01,$0f,$3f,$7f,$ff,$7f
        .byte $38,$38,$ff,$ff,$ff,$ff,$ff,$ff
        .byte $00,$07,$3f,$ff,$ff,$ff,$ff,$ff
        .byte $00,$e0,$fc,$ff,$ff,$ff,$ff,$ff
        .byte $00,$00,$00,$e0,$ff,$ff,$ff,$ff
        .byte $00,$00,$00,$00,$80,$f8,$ff,$fe
        .byte 0,255,255,0,0,255,0,0
; glitter: dashes that get shorter with the distance
chr3:   .fill 8,0
.macro gl row,c0,n
        .rept n,c
        .rept 8,l
q       = row*8+l
wd      = q%4 == 1 || (q%4 == 2 && q<8) ? 20-q*0.55+4*sin(q*5) : 0
of      = 3*sin(q*2.3)
v       := 0
        .rept 8,j
v       := v*2+(abs((c0+c)*8+j-23.5-of) < wd ? 1 : 0)
        .endr
        .byte v
        .endr
        .endr
.endm
        gl 0,0,6
        gl 1,1,4
        gl 2,1,4
        .byte 0,$7e,0,0,0,$3c,0,0
islmap:
        .byte 241,242,243,244,240,240
        .byte 245,246,247,240,240,240
        .byte 240,248,240,240,240,240
        .byte 249,250,251,252,253,254
        .assert * <= CHARS+$700,"init too long"
        .print "init end",*

part_memend = $9500
