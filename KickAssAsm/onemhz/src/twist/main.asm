; "twist" - per-scanline twisting columns
;
; A badline is forced on each of 192 raster lines ($d011), so every line shows row 0 of the same
; character row, and $d018 picks one of 128 pre-rotated cross sections (16 screens x 8 charsets)
; for that line. 20 CPU cycles are left per line; every second line there is also room for the
; background+border colour and for one more register: $d016 (sway) or $d022 (light on the column).
; The cross sections are drawn by the C64 at start-up. d018 = 8 bit rotation phase, 256 = half a turn;
; adding $80 (a quarter turn) inverts the chequers, that is how the tiles get their rows.
; All motion comes from delay lines: each frame puts new samples of angle / sway / glow into ring
; buffers, a raster line shows the sample that is DM[line] steps old, so the twist runs along the
; column like a wave through rubber.
; The angle ring exists four times (plain, other dither, and both a quarter turn further), so the
; tiles and the dither only select the page a line reads from.
; Outside the 192 lines, raster interrupts draw two or four colour lines that fly to the top and
; bottom of the opened border; they interrupt the music and the once-per-frame work.
; (Outside the display code everything is written for a small packed size.)

.include "../fw/c64.inc"

F0    = 52                      ; first raster line of the effect (F0 & 7 = 4)
NL    = 192                     ; lines
NP    = 96                      ; line pairs

H     = $0200                   ; angle ring, 2 pages: plain, +$200 other dither,
HX    = $80                     ; page ^ HX: the same two a quarter turn further ($8200-$85ff)
THL   = $0600                   ; edge positions while drawing the cross sections
THH   = $0700
LL    = $3140                   ; line -> address of its patch code; from NL on: the patches of the sway
LH    = $3240
PAL   = $3400                   ; pair -> address of its display code; from NP on: q -> its patch of the
PAH   = $3500                   ; background
G     = $3600                   ; ring buffer of the glow, 2 pages
REV   = $3a00                   ; mirrored bytes
CPTR  = $3bf8
CAP1  = $3c00                   ; caption sprites (bank 0), 2 x 512 bytes

bank  = $4000
Q     = $8000                   ; ring buffer of the sway, 2 pages
BUF0  = $8600                   ; cross sections, 8 pages of characters (row 0 only)
PB    = $8e00                   ; generated: patches 192 x $d018      6 bytes per line
QB    = PB+NL*6+1               ; generated: patches 48 x $d016       6 bytes per 2 pairs
GB    = QB+NP*3+1               ; generated: patches 96 x background  9 bytes per 2 pairs
FPP   = GB+NP/2*9+1             ; generated: the display code, 33 bytes per pair
SY    = 1                       ; fine position of the raster synchronisation
LW    = 50                      ; the same for the flying lines
part_memend = FPP+33*NP+3
.assert part_memend <= $af00, "memory limit"

; offsets from PAL/PAH
oCOL = 1
oSLV = 3                        ; slot value
oSLR = 5                        ; slot register
oA18 = 8
oA11 = 13
oB18 = 24
oB11 = 29

.virtual $20
sA:     .res 1
sX:     .res 1
sY:     .res 1
sB:     .res 1
sC:     .res 1
busy:   .res 1                  ; the once-per-frame work is running
tb:     .res 1                  ; copy of fw_beat / fw_bfrm / fw_t
tf:     .res 1
tt:     .res 1
cb:     .res 1                  ; beat inside this look (negative: too early)
gp:     .res 2
p2:     .res 2
cnt:    .res 1
tmp:    .res 1
; signals
head:   .res 1
pos:    .res 2                  ; angle 8.8
vel:    .res 2                  ; speed 8.8
dlt:    .res 2
swp:    .res 2
; tiles
h:      .res 1                  ; half height in pairs, 0-48
T:      .res 2                  ; tile height 8.8
acc:    .res 2
squ:    .res 1
capt:   .res 1                  ; caption brightness 0-5
yb:     .res 11
state:  .res 1
phase:  .res 1
age:    .res 1                  ; frames since the first picture, up to 4
barc:   .res 1
; flying lines
al1:    .res 1                  ; $ff: the inner / outer pair of lines is alive
al2:    .res 1
crE:    .res 1                  ; $d011, $d018, bank below the effect
memE:   .res 1
bankE:  .res 1
r3c:    .res 1                  ; for irq3: $d011, next raster line, next interrupt
r3l:    .res 1
r3v:    .res 1
evi:    .res 1                  ; next line 3..0
evc:    .res 4                  ; its colour, and that of a second raster line (0: none)
evt:    .res 4
evy:    .res 4                  ; raster interrupt after it
; drawing
n:      .res 1
ang:    .res 1
k:      .res 1
j:      .res 1
sl:     .res 1
sr:     .res 1
x0:     .res 1
x16:    .res 1
x1:     .res 1                  ; (high byte of x16)
d16:    .res 2
lit:    .res 1
msk:    .res 1
b1:     .res 1
back:   .res 1
gstepi: .res 1
glit:   .res 1
gsty:   .res 1
gstepf: .res 1
mat:    .res 1
mat2:   .res 1
ofs:    .res 1
dp:     .res 2
dq:     .res 2
dt:     .res 1
da:     .res 1
buf0:   .res 16                 ; one row of pixels: nobody looks at this one
buf:    .res 16                 ; section n
buf2:   .res 16                 ; section n+64
        .res 16                 ; nobody
.endv

* = $2000
; ---------------------------------------------------------------- interrupts
.samepage
irq1:   sta sA                  ; raster 49
        stx sX
        sty sY
        lda #<irq2
        sta $fffe
        lda #50
        sta VIC_RASTER
        lda #1
        sta VIC_IRQ
        tsx
        cli
        .rept 20
        nop
        .endr
irq2:   txs                     ; at most one cycle of jitter now
        .cycstart
        ldy #7
-       dey
        bne -                   ; (36 cycles)
        .wait SY+43-36
irqsync:
        lda VIC_RASTER
        cmp VIC_RASTER
        beq +
+
stable: lda #2
        sta CIA2_PRA
        lda #$18
        sta VIC_CR2
        ldy #3
-       dey
        bne -                   ; (16 cycles)
        .wait 28-SY-16
        jmp FPP

fppend: ldx #0
        ldy memE
        lda crE                 ; (halted until cycle 55 of the last line here)
        sta VIC_CR1             ; no more badlines
        sty VIC_MEM
        stx VIC_BORDER
        stx VIC_BG0
        lda bankE
        sta CIA2_PRA
        jmp dispend

irq3:   sta sB                  ; raster 248: open the border
        lda r3c
        sta VIC_CR1
        lda r3l
        sta VIC_RASTER
        lda r3v
        sta $fffe
        lda #1
        sta VIC_IRQ
        lda sB
        rti

irql:   .cycstart               ; one or two raster lines in other colours
        sta sB
        stx sC
        ldx evi
        lda evc,x
        .wait LW-cyc()
        sta VIC_BORDER          ; cycle 63-70, the picture ends in cycle 60
        sta VIC_BG0
        lda evy,x
        sta VIC_RASTER
        lda evh,x
        sta VIC_CR1
        lda evv,x
        sta $fffe
        lda #1
        sta VIC_IRQ
        lda evn,x
        sta evi
        lda evt,x
        .wait LW+63-cyc()
        sta VIC_BORDER
        sta VIC_BG0
        cmp #0
        beq +
        ldx #8
-       dex
        bne -
        .wait LW+126-cyc()-35   ; (the loop takes 35 cycles more than counted)
        stx VIC_BORDER
        stx VIC_BG0
+       lda sB
        ldx sC
        rti
evh:    .byte $14,$14,$14,$94   ; $d011 for the interrupt after line 0-3
evv:    .byte <irq1,<irql,<irql,<irql
evn:    .byte 0,0,1,2           ; next line
.endsamepage

; ---- the last line is done: set up the interrupts of the border, then the work
dispend:
        lda sA
        pha
        lda sX
        pha
        lda sY
        pha
        lda memE                ; (0: there are flying lines)
        bne @off
        ldy fw_bfrm
        lda ln1,y               ; upper inner line: 50-d, d = distance from the effect
        sta evy+1
        eor #$ff                ; lower inner line: 243+d
        clc
        adc #38
        pha
        lda ln2,y
        sta evy+2
        eor #$ff                ; (the lower outer line starts one raster line earlier)
        clc
        adc #37
        sta evy+3
        lda lc1,y
        and al1
        sta evc
        sta evc+3
        lda lc2,y               ; the outer lines are two raster lines thick: head and tail
        and al2
        sta evc+1
        sta evt+2
        lda lc3,y
        and al2
        sta evt+1
        sta evc+2
        ldx #$94                ; order: 3 lower inner, 2 lower outer, 1 upper outer, 0 upper inner
        ldy #2
        lda al2
        bne +
        lda evy+1               ; only the inner ones
        sta evy+3
        ldx #$14
        ldy #0
+       stx evh+3
        sty evn+3
        ldx #<irql
        ldy #3
        lda al1
        bne +
        lda #49                 ; only the outer ones
        sta evy+1
        lda #<irq1
        sta evv+1
        lda #$94
        sta r3c
        dey
        sty evi
        pla
        lda evy+3
        jmp @via
+       stx evv+1
        sty evi
        pla
        cmp #250
        bcs @via
        sta VIC_RASTER          ; before line 250: the line itself opens the border
        txa
        bne @set
@off:   lda #49
        ldx #<irq1
@via:   sta r3l
        stx r3v
        lda #248
        sta VIC_RASTER
        lda #<irq3
@set:   sta $fffe
        lda #1
        sta VIC_IRQ
        cli
        jsr fw_tick             ; music and clocks
        lda busy
        bne wret                ; (the last frame took too long: must never happen)
        inc busy
        lda fw_beat
        sta tb
        lda fw_bfrm
        sta tf
        lda fw_t
        sta tt
        jsr work
workend:
        dec busy
wret:   pla
        tay
        pla
        tax
        pla
        rti

; 50 - distance from the effect, 24 frames; the lines are born every 12 frames
ln1:    .rept 2
        .byte 50-4,50-4,50-5,50-5,50-6,50-6,50-7,50-8,50-9,50-10,50-11,50-12
        .endr
ln2:    .rept 2
        .byte 50-14,50-15,50-17,50-19,50-21,50-23,50-26,50-29,50-32,50-35,50-39,50-43
        .endr
; their colours: born on the beat (bright) or between two beats
lc1:    .byte CYAN,CYAN,CYAN,CYAN,CYAN,CYAN,CYAN,CYAN,CYAN,CYAN,CYAN,CYAN
        .byte LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE
lc2:    .byte LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,BLUE,BLUE,BLUE,BLUE,BLUE,BLUE,BLUE
        .byte CYAN,CYAN,CYAN,CYAN,CYAN,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,LBLUE
lc3:    .byte BLUE,BLUE,BLUE,BLUE,BLUE,BLUE,BLUE,BLUE,BLUE,BLUE,BLUE,BLUE
        .byte LBLUE,LBLUE,LBLUE,LBLUE,LBLUE,BLUE,BLUE,BLUE,BLUE,BLUE,BLUE,BLUE

; ---------------------------------------------------------------- start
part_main:
        ldx #sA
        lda #0
        sta VIC_BG0
        sta bank+$3fff          ; idle byte
-       sta $00,x
        inx
        bne -
        ; Clear the glow, the tables, the caption sprites and the first character set: it is shown
        ; between the last effect line and the border and has to be empty below row 0.
        ldy #>G
        sty gp+1
        tay
        ldx #>(bank+$800-G)
-       sta (gp),y
        iny
        bne -
        inc gp+1
        dex
        bne -
        ; both captions
        lda #<caps
        sta fw_src
        lda #>caps
        sta fw_src+1
        tya
        ldx #>CAP1
        jsr fw_sprtext
        lda #252
        jsr fw_caption
        ldx #14                 ; (17 characters are half a character off the middle)
-       lda VIC_SPR,x
        ora #4
        sta VIC_SPR,x
        dex
        dex
        bpl -
        lda #49
        sta evy
        ; byte with its 4 pixels in reverse order; no sway
        ldx #0
-       stx tmp
        txa
        lsr a
        lsr a
        tay
        lda REV,y
        lsr tmp
        ror a
        lsr tmp
        ror a
        sta REV,x
        lda #$1c
        sta Q,x
        sta Q+$100,x
        inx
        bne -
        ldy #64
        jsr ring                ; angle 0 everywhere
        ; the first look
        tya
        jsr draw
        jsr gencode
        jsr newphase
        ldx #1                  ; the picture starts as one line in the middle
        jsr seth
        jsr work
        lda #<starter
        ldx #>starter
        jsr fw_sethook
        ; The other cross sections. From the downbeat on this goes on in the background, with the
        ; cycles the interrupts leave over. The change to the next look happens while only the line is
        ; visible.
        lda #$80
mdraw:  jsr draw
mloop:  jsr fw_over
        beq mexit
        lda state
        cmp #3
        bne mloop
        inc phase
        jsr newphase
        lda #0
        sta state
        sta squ
        tax                     ; the second caption (never shown at this moment) is not shifted
        lda #252
        jsr fw_caption
        lda #$55                ; the small columns use the same buffer: as soon as look 2 is copied
        ldx phase               ; they are drawn, for the last two looks
        dex
        beq mdraw
        bne mloop
mexit:  lda VIC_RASTER          ; this frame is counted already: leave when the framework cannot
        cmp #243                ; count it again (its interrupt comes on line 249)
        bcs mexit
        rts

; ---- hook of the framework interrupt: take over on the downbeat (or as soon as we are ready)
starter: lda fw_t+1
        bmi +
        lda #<irq1
        sta $fffe
        lda #>irq1
        sta $ffff
        lda #$7c
        sta VIC_CR1
        lda #49
        sta VIC_RASTER
        lda #1
        sta VIC_IRQ
+       rts

; the four looks
phst:    .byte 0,16,24,32         ; first beat
phcl:    .byte 14,6,6,99          ; closes 16 frames into this beat (the last one: fw_left)
lnbeat:  .byte 8,2,99,1           ; flying lines from this beat on
capend:  .byte 7,0,6,0            ; caption from beat 1 to here
; What is shown below and above the effect: nothing but the caption (mode with only black pixels,
; VIC bank 0), or the background colour for the flying lines (text mode, empty character set).
lmodes: .byte $7b,$e0,3,$74
        .byte $1b,$00,2,$14

; ---------------------------------------------------------------- once per frame
; called by the interrupt that ends the display, itself interruptible
work:   ldx phase
        lda tb
        sec
        sbc phst,x
        sta cb
        lda tf                  ; flying lines: new ones on every beat, at the end every half beat
        beq +
        cmp #12
        bne @same
+       lda al1
        sta al2
        ldy #0
        lda state
        cmp #1
        bne @nonew
        lda capt
        bne @nonew
        lda cb
        cmp lnbeat,x
        bcc @nonew
        lda tf
        beq +
        lda tb
        cmp #40
        bcc @nonew
+       dey
@nonew: sty al1
        ldx #3
        tya
        ora al2
        beq +
        ldx #7
+       ldy #3
-       lda lmodes,x
        sta crE,y
        dex
        dey
        bpl -
@same:  lda state
        cmp #3
        bne +
        rts
+       jsr sequence

; ---------------------------------------------------------------- signals -> delay lines
        ; speed follows the target of this beat
        ldy tb
        lda #0
        sec
        sbc vel
        sta dlt
        lda speeds,y
        sbc vel+1
        ldy #3
-       cmp #$80
        ror a
        ror dlt
        dey
        bne -
        tay
        lda dlt
        clc
        adc vel
        sta vel
        sta dlt
        tya
        adc vel+1
        sta vel+1
        ; a quarter of it four times
        cmp #$80
        ror a
        ror dlt
        cmp #$80
        ror a
        ror dlt
        sta dlt+1
        ldy #1
        jsr ring
        ; sway: two beats per swing
        lda swp
        clc
        adc #85
        sta swp
        lda swp+1
        adc #5
        sta swp+1
        tay
        lda fw_sin,y
        lsr a
        lsr a
        lsr a
        lsr a
        lsr a
        ldy phase
        bne +
        lsr a                   ; first look: half as much
        adc #2
+       ora #$18
        sta Q,x                 ; (its delays are multiples of 4)
        sta Q+$100,x
        ; glow: one pulse per beat runs from the middle to the top and bottom, 2 pairs per frame
        lda phcl,y              ; no new pulse while a look closes or before it opens
        cmp cb
        lda #(glow0-glow)/2
        bcc +
        lda glowr,y
        adc tf                  ; (C=1)
+       asl a
        tay
        lda glow,y              ; leading pair
        sta G+2,x
        sta G+$102,x
        lda glow+1,y
        sta G,x
        sta G+$100,x
        jsr tiles

; ---------------------------------------------------------------- run the patch code
        ldx head
        lda h
        cmp #48
        bcc +
        jsr PB
        bcs @runbg              ; (C=1)
+       asl a                   ; only the visible lines: 96-2h .. 96+2h
        sta tmp
        adc #NL/2
        tay
        lda LL,y
        sta p2
        lda LH,y
        sta p2+1
        lda #NL/2
        sec
        sbc tmp
        tay
        lda LL,y
        sta gp
        lda LH,y
        sta gp+1
        ldy #0
        lda #$60                ; an rts behind the last one
        sta (p2),y
        jsr go
        lda #$bd
        sta (p2),y
@runbg:
        ldy state
        dey
        cpy #2
        bcs @noq
        jsr light               ; open and closing
        ldy state
        dey
        bne @noq
        ldx head
        lda tt                  ; the sway is slow: half of it per frame
        lsr a
        lda #$60                ; (an rts in the middle, or the lda that belongs there)
        bcc +
        lda #$bd
+       sta QB+NP/4*6
        bcs @low
        jsr QB
        bcc @noq
@low:   jsr QB+NP/4*6
@noq:   ldx h                   ; background: pairs q = h-1 .. 0
        lda PAL+NP-1,x
        sta gp
        lda PAH+NP-1,x
        sta gp+1
        ldx head
        jsr go
        ldx h                   ; the bright line at both ends
        dex
        stx cnt
        lda #47
        sec
        sbc cnt
        jsr bar
        lda #48
        clc
        adc cnt
        jsr bar

; ---------------------------------------------------------------- captions
        lda tf                  ; one step of brightness every 4 frames
        and #3
        bne workx
        ldx capt
        lda state
        cmp #1
        bne @dn
        ldy phase
        lda cb
        beq @dn
        cmp capend,y
        bcs @dn
        cpx #5
        bcs workx
        inx
        bne @set
@dn:    dex
        bmi workx
@set:   stx capt
        lda capcol,x
        tax
        beq @en
        lda #$ff
@en:    sta VIC_SPREN
        jmp fw_capcol

bar:    tax
        lda PAL,x
        sta gp
        lda PAH,x
        sta gp+1
        ldy #oCOL
        lda barc
        sta (gp),y
workx:  rts

capcol: .byte BLACK,DGREY,GREY,LGREY,WHITE,WHITE

go:     jmp (gp)

; the next 4*Y samples of the angle
ring:   ldx head
-       .rept 4
        dex
        lda pos
        clc
        adc dlt
        sta pos
        lda pos+1
        adc dlt+1
        sta pos+1
        sta H,x                 ; plain, other dither, both a quarter turn further
        sta H+$100,x
        eor #2
        sta H+$200,x
        sta H+$300,x
        eor #$80
        sta H+HX*256+$200,x
        sta H+HX*256+$300,x
        eor #2
        sta H+HX*256,x
        sta H+HX*256+$100,x
        .endr
        dey
        beq +
        jmp -
+       stx head
        rts

; ---------------------------------------------------------------- choreography
; state 0: line, waiting   1: open   2: closing   3: waiting for the next look   4: the end
sclose: lda #48
        sec
        sbc h
        lsr a
        lsr a
        ldy phase               ; the last look takes its time
        cpy #3
        bne +
        lsr a
+       cmp #5
        bcc +
        lda #5
+       sta tmp
        lda h
        clc
        sbc tmp
        bcc @shut
        cmp #2
        bcc @shut
        tax
        jmp seth
@shut:  ldx #1
        jsr seth
        inc state
        ldy phase
        cpy #3
        bne linepens
        inc state
        bne linepens

sequence:
        ldx state
        lda fw_left+1           ; the last 48 frames belong to the exit
        bne +
        lda fw_left
        cmp #49
        bcs +
        cpx #1
        bne +
        inc state
        inx
+       txa
        beq sline
        cmp #2
        bcc sopen
        beq sclose
        lda fw_left             ; ---- the end: the line fades away
        lsr a
        lsr a
        bpl sfade
sline:  lda cb                  ; every look opens on its first beat, or late if we are late
        bmi linepens
        lda age
        cmp #4
        bcs sgo
        inc age
        ora #4
sfade:  tax
        lda fade,x
        .byte $2c
; ---- every pen in the colour of the line: the column is invisible in front of it
linepens:
        lda #WHITE
        sta barc
        sta VIC_BG1
        sta FPP+33*(NP/2-1)+oSLV ; dark pen of the middle lines
        sta FPP+33*(NP/2+1)+oSLV
        sta VIC_BG2
        ora #8
        ldx #39
-       sta COLRAM,x
        dex
        bpl -
        rts

; ---- the real pens of this look
sgo:    ldx phase
        lda ph_c1,x
        sta VIC_BG1
        sta FPP+33*(NP/2-1)+oSLV
        sta FPP+33*(NP/2+1)+oSLV
        lda ph_c2,x
        sta VIC_BG2
        ldy #39
-       tya
        cmp ph_lo,x
        bcc @a
        cmp ph_hi,x
        lda ph_c4,x
        bcc +
@a:     lda ph_c3,x
+       ora #8
        sta COLRAM,y
        dey
        bpl -
        inc state
        ; fall into open
sopen:  lda squ
        bne @sq
        lda h
        cmp #48
        bcs @full
        eor #$ff
        adc #49                 ; 48-h
        lsr a
        lsr a
        lsr a
        lsr a
        cmp #1
        adc #1
        clc
        adc h
        bne @set
@full:  lda phase               ; looks 2 and 4: from now on the frame bounces on every beat
        lsr a
        bcc +
        inc squ
@sq:    ldy tf
        lda #48
        sec
        sbc squeeze,y
@set:   tax
        jsr seth
+       ldx #CYAN
        lda tf
        cmp #6
        bcs +
        ldx #WHITE
+       stx barc
        ldx tf                  ; the bright column jumps on every beat
        lda tb
        cmp #36
        bcc @nochase
        cmp #40
        bcc +
        cpx #12                 ; and at the end on every half beat
        rol a
        cpx #12
        bcc +
        tay
        txa
        sbc #12
        tax
        tya
+       and #7
        tay
        cpx #5                  ; one column per frame
        bcs @nochase
        txa
        cmp chase,y
        beq +
        lda #C4N|8
        .byte $2c
+       lda #C4A|8
        ldy ph_col,x
        .rept 7,i
        sta COLRAM+i,y
        .endr
@nochase:
        lda cb                  ; close 16 frames into the last beat
        ldy phase
        cmp phcl,y
        bcc @stay
        bne +
        lda tf
        cmp #16
        bcc @stay
+       inc state
@stay:  rts

ph_col:  .byte 0,8,16,24,32       ; first cells of the five columns
chase:   .byte 2,1,0,1,2,3,4,3
; (colours 0-7 only: the third pen of the column comes from the colour RAM)
fade:    .byte BLACK,BLUE,BLUE,BLUE,CYAN,CYAN,WHITE,WHITE,WHITE,WHITE,WHITE,WHITE,WHITE

C4N = YELLOW                    ; bright pen of the five columns, and of the one that stands out
C4A = WHITE
ph_c1:  .byte GREEN,PURPLE,GREEN,RED
ph_c2:  .byte LGREEN,CYAN,CYAN,ORANGE
ph_c3:  .byte WHITE,WHITE,WHITE,C4N
ph_c4:  .byte YELLOW,WHITE,YELLOW,C4A     ; from cell lo to hi
ph_lo:  .byte 19,0,14,16
ph_hi:  .byte 30,0,26,23

; ---------------------------------------------------------------- visible height
; X = new half height in pairs (1-48). Changes the pairs between the old and the new height.
seth:   stx tmp
@more:  ldx h                   ; q = distance of the pair from the middle
        cpx tmp
        beq sdone
        inc h
        bcc +
        dex                     ; smaller
        stx h
+       stx cnt
        lda #47
        sec
        sbc cnt
        jsr flip
        lda #48
        clc
        adc cnt
        jsr flip
        beq @more               ; (Z=1)

; show/hide pair A by switching $d011 between character mode and the invalid mode, which is always
; black
flip:   tax
        lda PAL,x
        sta gp
        lda PAH,x
        sta gp+1
        ldy #oA11
        lda (gp),y
        eor #$60
        sta (gp),y
        ldy #oB11
        lda (gp),y
        eor #$60
        sta (gp),y
        ldy #oCOL               ; (visible pairs get their colour from the patch code)
        lda #0
        sta (gp),y
sdone:  rts

glowr:  .byte 0-1,24-1,48-1,72-1
; 24 frames x 2 pairs, one block for each look: a sharp front, then a long soft tail
glow:   .byte 6,14,14,14,6,14,6,6,6,6,6,6,6,0,6,0,0,0,0,0,0,0,0,0
        .byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0
        .byte 6,14,14,14,14,14,6,14,6,14,6,6,6,6,6,6,6,6,0,6,0,0,0,0
        .byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0
        .byte 6,4,4,10,4,10,10,10,10,4,10,4,4,4,4,6,4,6,6,6,6,6,6,6
        .byte 6,0,6,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0
        .byte 6,14,3,13,13,3,3,3,3,14,3,14,14,14,14,6,14,6,6,6,6,6,6,6
        .byte 6,0,6,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0
glow0:  .byte 0,0

; ---------------------------------------------------------------- tile rows
; The chequer rows are separated by 11 boundaries; crossing one flips bit 7 of the phase. The flip
; bit is the page a line reads its angle from; only lines a boundary has passed are touched.
; Boundary i = middle + (i-5) * tile height, limited to 0..192.
tiles:  lda h
        ldy phase
        clc
        adc tbase,y
        cpy #1
        bne +
        ldy state
        dey
        bne +
        ldy tf
        clc
        adc bounce,y
+       sta tmp
        ldx #2                  ; (the page byte of a patch)
        stx p2
        ldx #0
        stx T                   ; tile height = A / 4
        stx acc
        lsr a
        ror T
        lsr a
        ror T
        sta T+1
        ldy tt
        lda fw_sin,y            ; the middle drifts 32 lines up and down
        lsr a
        ror acc
        lsr a
        ror acc
        lsr a
        ror acc                 ; (C=0)
        adc #81                 ; 5 tiles higher: A + A/4
        sbc tmp                 ; (C=0)
        sta acc+1
        lda acc
        sec
        sbc T
        sta acc
        lda acc+1
        sbc T+1
        sta acc+1
        bpl @in
@up:    lda yb,x                ; above the top
        beq +
        lda #0
        clc
        jsr edge
+       lda acc
        clc
        adc T
        sta acc
        lda acc+1
        adc T+1
        sta acc+1
        inx
        bcc @up
@in:    cmp #NL
        bcc +
        lda #NL
        cmp yb,x                ; at the bottom already: so are all the others
        beq tilex
        sta acc+1
+       cmp yb,x
        beq +
        jsr edge
+       lda acc
        clc
        adc T
        sta acc
        lda acc+1
        adc T+1
        sta acc+1
        inx
        cpx #11
        bne @in
tilex:  rts

; X = boundary, A = its new line, C=1: it moved down. Flips all lines from the upper of the two on.
edge:   ldy yb,x
        sta yb,x
        bcs +
        sta tmp                 ; moved up
        tya
        ldy tmp
+       sty tmp
        sec
        sbc tmp
        stx cnt
        tax
        lda LH,y
        sta p2+1
        lda LL,y
        tay
        clc
-       lda (p2),y
        eor #HX
        sta (p2),y
        tya
        adc #6
        tay
        bcs @inc
@cnt:   dex
        bne -
        ldx cnt
        rts
@inc:   inc p2+1
        clc
        bcc @cnt

tbase:  .byte 64,64,88,88
bounce: .byte -2,-4,-6,-8,-10,-11,-11,-10,-8,-6,-3,0,3,6,8,9,9,8,6,4,3,1,0,-1
squeeze: .byte 1,2,3,4,4,4,3,2,1,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0

; Light on the column: the dark pen of a band that runs along with the glow, one slot (4 lines) per
; frame. Only the slots at both ends of the band change.
light:  ldy phase
        ldx litcol,y
        lda phcl,y
        cmp cb
        bcs +
        ldx ph_c1,y
+       lda tf
        jsr slot
        ldy phase
        ldx ph_c1,y
        lda tf
        sec
        sbc litlen,y
        bcs slot
        adc #24
slot:   stx tmp                 ; A = slot 0-23: pairs 47-2A and 49+2A
        asl a
        sta cnt
        eor #$ff
        adc #48                 ; (C=0, then 1)
        tax
        lda PAL,x
        sta gp
        lda PAH,x
        sta gp+1
        ldy #oSLV
        lda tmp
        sta (gp),y
        lda cnt
        adc #48
        tax
        lda PAL,x
        sta gp
        lda PAH,x
        sta gp+1
        ldy #oSLV
        lda tmp
        sta (gp),y
        rts
litcol: .byte CYAN,PINK,LBLUE,PINK
litlen: .byte 3,5,7,7

; speed target for every beat (units of 1/256 half turn per frame)
speeds: .byte 3,3,3,3, 4,4,-4,-4, 5,5,-5,-5, 6,-6,6,-6
        .byte 4,4,-4,-4, 6,6,-6,-6, 3,3,-6,-6, 7,-7,7,-7
        .byte 8,8,-8,-8, 8,-8,8,-8, 9,9,-9,-9, 11,11,11,11

; ================================================================ preparation
; ---------------------------------------------------------------- switch to the look "phase"
newphase:
        ; ---- cross sections -> row 0 of the characters: 4 pages, 8 times 32 bytes from each
        ldy #0
        ldx #0
        lda #>bank
@page:  sta @d1+2
        ora #$20
        sta @d2+2
        lsr a
        lsr a
        lsr a
        clc
        adc #>(BUF0+$400-$c00)
        sta @s2+2
        sbc #3                  ; (C=0)
        sta @s1+2
@s1:    lda BUF0,y
@d1:    sta bank,x
@s2:    lda BUF0,y
@d2:    sta bank,x
        txa
        sbx #$f8                ; X = X + 8
        iny
        bcc @s1
        lda @d1+2
        adc #0                  ; (C=1)
        cmp #>(bank+$2000)
        bne @page
        ldx phase
        lda capptr,x
        ldx #7
-       sta CPTR,x
        sbc #1                  ; (C=1)
        dex
        bpl -
        ; ---- 16 screens, one row each. The layout is turned on from screen to screen; after 16 steps
        ; it is what it was (looks 1 and 2 share one).
        ldx phase
        lda ph_lay,x
        sta p2
        lda #>layouts
        sta p2+1
        lda #>bank
        sta gp+1
        ldy #0
        sty gp
@scr:   ldy #39
@cell:  lax (p2),y
        sta (gp),y
        cmp #NONE
        beq @empty
        and #$7f                ; next section, 15 characters further: 5-124, then 133-252
        cmp #110
        txa
        bcc +
        adc #7                  ; (C=1)
        clc
+       adc #15
        sta (p2),y
@empty: dey
        bpl @cell
        lda gp+1
        clc
        adc #4
        sta gp+1
        bpl @scr
        ; ---- no light on the column (the middle belongs to the line)
        lda #23
        sta dt
-       ldy phase
        ldx ph_c1,y
        lda dt
        jsr slot
        dec dt
        bne -
        ; ---- delay map
        lda phase
        asl a
        asl a
        tax
        lda #0
        sta acc
        lda ph_dm,x
        sta acc+1
        lda #256-NL
        sta cnt
@dm:    ldy cnt
        lda LL-256+NL,y
        sta gp
        lda LH-256+NL,y
        sta gp+1
        ldy acc+1
        lda fw_sin,y
        eor ph_dm+3,x
        ldy #1
        sta (gp),y
        lda cnt
        lsr a
        bcs @nq
        lsr a                   ; every fourth line
        bcs @nq
        adc #NL-(256-NL)/4      ; (C=0)
        tay
        lda LL,y
        sta p2
        lda LH,y
        sta p2+1
        ldy #1
        lda (gp),y
        and #$fc
        sta (p2),y
@nq:    lda acc
        clc
        adc ph_dm+1,x
        sta acc
        lda acc+1
        adc ph_dm+2,x
        sta acc+1
        inc cnt
        bne @dm
        jmp tiles

capptr: .byte CAP1/64+7,CAP1/64+7,CAP1/64+15,CAP1/64+15
ph_lay: .byte <layouts,<layouts,<layouts+40,<layouts+80
.assert floor(layouts/256) == floor((layouts+80)/256), "layouts"
ph_dm:  .byte 64,<171,0,0               ; start, step lo, step hi, xor
        .byte 22,<171,0,$ff
        .byte 64,<(1.5*256),>(1.5*256),0
        .byte 64,<(1.5*256),>(1.5*256),0
; The characters of a row on the first screen. A cross section has 15 of them, 5-19; the small columns
; 7: 5-11, or 12-18 (these turn the other way). +15: turned by 1/8 of a quarter turn, +$80: by a whole
; one = opposite colours. So the columns of a row are not at the same angle and a wave runs across.
NONE  = 125                     ; the empty character
.macro small c
        .rept 7,i
        .byte c+i
        .endr
.endm
layouts:
        .fill 12,NONE
        .byte 5,6,7,8,9,10,11,12,13,14,15,16,17,18,19
        .fill 13,NONE

        .fill 4,NONE
        small 12
        .fill 5,NONE
        small 5+3*15
        .fill 5,NONE
        small 12+6*15
        .fill 5,NONE

        small 5
        .byte NONE
        small 12+2*15+$80
        .byte NONE
        small 5+4*15
        .byte NONE
        small 12+6*15+$80
        .byte NONE
        small 5+$80
        .byte NONE              ; (the sway needs the last cell)

caps:   .scr "   TWISTER AT 50 FPS    "
        .scr "192 BADLINES EVERY FRAME"
        .byte $ff

; ---------------------------------------------------------------- write the display + patch code
gencode:
        lda #<FPP
        sta gp
        lda #>FPP
        sta gp+1
        ldx #0
@pair:  lda gp
        sta PAL,x
        lda gp+1
        sta PAH,x
        ldy #35
-       lda template,y
        sta (gp),y
        dey
        bpl -
        txa
        asl a
        adc #F0
        and #7
        ora #$78
        ldy #oA11
        sta (gp),y
        eor #1
        ldy #oB11
        sta (gp),y
        txa                     ; odd pairs: the slot sets the dark pen
        lsr a
        bcc +
        lda #<VIC_BG1
        ldy #oSLR
        sta (gp),y
+       ldy #33
        jsr advance
        inx
        cpx #NP
        bne @pair
        ; ---- lda ring+d,x / sta $d018 operand, then the same for the slot operand
        lda #<PB
        sta gp
        lda #>PB
        sta gp+1
        ldx #0
@line:  stx cnt
        cpx #NL
        bne +
        jsr emrts
        jsr advance
+       lda gp
        sta LL,x
        lda gp+1
        sta LH,x
        txa
        cpx #NL
        bcs @q
        and #1                  ; which ring: the dither alternates from line to line
        asl a
        adc #>H
        cpx #NL/2
        bcc +
        eor #HX
+       sta tmp
        txa
        lsr a
        tax
        lda #oA18
        bcc @e
        lda #oB18
        bcs @e
@q:     cpx #NL+NP/2
        beq @bg
        asl a
        and #$7f
        tax
        lda #>Q
        sta tmp
        lda #oSLV
@e:     jsr ldap
        jsr stap
        jsr advance
        ldx cnt
        inx
        bne @line
        ; ---- lda G+2q,x / sta colour operand (mirrored)
@bg:    lda #>G
        sta tmp
        jsr emrts
        jsr advance
        ldx #47
@g:     stx cnt
        lda gp
        sta PAL+NP,x
        lda gp+1
        sta PAH+NP,x
        jsr ldap
        ldy #1
        txa
        asl a
        sta (gp),y
        ldy #3
        lda #47
        sec
        sbc cnt
        tax
        lda #oCOL
        jsr stap
        lda #48
        clc
        adc cnt
        tax
        lda #oCOL
        jsr stap
        jsr advance
        ldx cnt
        dex
        bpl @g
        ldx #10
        lda #96
-       sta yb,x
        dex
        bpl -
emrts:  ldy #0
        lda #$60
        sta (gp),y
        iny
        rts

ldap:   sta da                  ; lda tmp*256+?,x   (keeps A)
        ldy #0
        lda #$bd
        sta (gp),y
        ldy #2
        lda tmp
        sta (gp),y
        iny
        lda da
        rts
stap:   pha                     ; sta operand A of pair X
        lda #$8d
        sta (gp),y
        iny
        pla
        clc
        adc PAL,x
        sta (gp),y
        iny
        lda PAH,x
        adc #0
        sta (gp),y
        iny
        rts
advance: tya
        clc
        adc gp
        sta gp
        bcc +
        inc gp+1
+       rts

template:
        ldx #0                  ; colour of this pair
        lda #$1c
        sta VIC_CR2             ; slot
        lda #0                  ; line A
        sta VIC_MEM
        lda #0
        sta VIC_CR1
        stx VIC_BORDER
        stx VIC_BG0
        lda #0                  ; line B
        sta VIC_MEM
        lda #0
        sta VIC_CR1
.assert * == template+33, "template"
        jmp fppend              ; (stays behind the last pair)

; ---------------------------------------------------------------- draw 128 cross sections
; A = style: 0 massive, $80 hollow, $55 small. Sections n and n+64 (a quarter turn) have the same
; edges and light but opposite chequers, so both are drawn at once.
draw:   sta gsty
        ldx #20                 ; 60 or 28 pixels wide
        ldy #<(-56-88)          ; light from the front left, or from the front
        and #$7f
        sta gstepf              ; 0, or 1/3 pixel
        beq +
        ldx #9
        ldy #<(-56-64)
+       stx gstepi
        sty glit
        ; TH[s] = s * tile width, 8.8
        lda #0
        sta x16
        sta x16+1
        sta da
        tax
-       lda x16
        sta THL,x
        lda x16+1
        sta THH,x
        lda da
        clc
        adc gstepf
        sta da
        lda x16
        adc gstepi
        sta x16
        bcc +
        inc x16+1
+       inx
        bne -
        stx n
@slice: ldx #15
        lda #0
-       sta buf,x
        sta buf2,x
        dex
        bpl -
        lda n                   ; two neighbours have the same edges and differ in the dither only
        and #$fe
        sta ang
        lda gsty
        bpl +
        jsr faces               ; the inside of the far walls first
+       lda #0
        jsr faces
        ; store
        lda n
        and #7
        clc
        adc #>BUF0
        sta dp+1
        sta dq+1
        lda n
        lsr a
        lsr a
        lsr a
        sta dt
        asl a
        asl a
        asl a
        asl a
        sec
        sbc dt                  ; row*15 + 5
        adc #4                  ; (C=1)
        sta dp
        ora #$80
        sta dq
        ldy #15
-       lda buf,y
        sta (dp),y
        lda buf2,y
        sta (dq),y
        dey
        bpl -
        bit gsty
        bvc @nomir
        ldy #13                 ; small columns: a mirrored copy turns the other way
        ldx #0
-       stx dt
        lda buf,x
        tax
        lda REV,x
        sta (dp),y
        ldx dt
        lda buf2,x
        tax
        lda REV,x
        sta (dq),y
        ldx dt
        inx
        dey
        cpy #6
        bne -
@nomir: inc n
        bit n
        bvc @slice
drawx:  rts

.macro blend b,m
        lda b,x
        eor m
        and msk
        eor b,x
        sta b,x
.endm

; one row of pixels of the prism: 4 faces with 3 tiles each. A = $80: the inside of the far ones
faces:  sta back
        lda #5
        sta k
@next:  dec k
        beq drawx
        lda ang
        clc
        adc #64
        sta ang
        tay
        lda fw_sin,y            ; right edge
        sta sr
        tya
        clc
        adc #64
        tay
        lda fw_sin,y            ; left edge
        sta sl
        bit back
        bpl +
        ldx sr
        sta sr
        stx sl
+       lda sl
        cmp sr
        bcs @next
        tya                     ; light from the front left
        adc glit                ; (C=0)
        sta lit
        ; edges of the tiles
        ldx sl
        ldy sr
        lda THL,y
        sec
        sbc THL,x
        sta d16
        lda THH,y
        sbc THH,x
        sta d16+1
        lda #$80
        sta x16
        lda #0
        sta x16+1
        ldy #3
        sty j
-       lda x16
        clc
        adc THL,x
        sta x16
        lda x16+1
        adc THH,x
        sta x16+1
        dey
        bne -
@tile:  dec j
        bmi @next
        lda x16+1
        sta x0
        lda x16
        clc
        adc d16
        sta x16
        lda x16+1
        adc d16+1
        sta x16+1
        cmp x0
        beq @tile
        lda lit                 ; each tile faces a little more to the side: soft shading
        adc #11                 ; (C=1)
        sta lit
        tay
        lda fw_sin,y
        lsr a
        lsr a
        lsr a
        lsr a
        lsr a
        tay
        lda n                   ; the dither alternates between neighbour sections
        lsr a
        tya
        rol a
        tay
        lda j
        bit gsty
        bvc +
        lda #0                  ; bit 6: the whole face has one colour
+       eor k
        lsr a
        bit gsty                ; bit 7: hollow, dark tiles are holes
        bpl @both
        lda patf,y
        bit back
        bpl +
        lda #$55                ; far walls: the dark pen, flat
+       tax
        ldy #0                  ; section n only
        bcc @c
        ldy #32                 ; section n+64 only
        bcs @c
@both:  lda patd,y
        ldx patl,y
        ldy #16
@c:     sty ofs
        sta mat
        stx mat2
        bcs +
        stx mat
        sta mat2
+       ; ---- fill pixels x0 .. x1-1 with mat, and with mat2 in the next buffer
        lda x1
        lsr a
        lsr a
        ora ofs
        sta b1
        ldy x0
        lda xmask,y
        sta msk
        tya
        lsr a
        lsr a
        ora ofs
        tax
        cpx b1
        beq @last
        blend buf0,mat
        blend buf,mat2
        lda #$ff
        sta msk
        inx
        cpx b1
        beq @last
-       lda mat
        sta buf0,x
        lda mat2
        sta buf,x
        inx
        cpx b1
        bne -
@last:  ldy x1
        lda xmask,y
        eor #$ff
        and msk
        sta msk
        blend buf0,mat
        blend buf,mat2
        jmp @tile

xmask:  .rept 61,i
        .byte $ff>>((i&3)*2)
        .endr

; pen*4 for 8 light levels, as dither patterns for even and odd sections
.macro dith r
        .byte floor(r/4)*$44+floor(min((r+2)/4,3))*$11
        .byte floor(min((r+3)/4,3))*$44+floor(min((r+1)/4,3))*$11
.endm
.macro ramp a,b,c,d,e,f,g,h
        dith a
        dith b
        dith c
        dith d
        dith e
        dith f
        dith g
        dith h
.endm
patl:   ramp 6,6,6,7,8,9,10,12          ; light tiles
patd:   ramp 4,4,4,4,4,4,5,6            ; dark tiles
patf:   ramp 8,8,8,8,9,10,11,12         ; front of the hollow column
.assert * <= LL, "code too long"
