; ONE MEGAHERTZ - part "voxelc": real-time landscape flight, character mode, full width
;
; Picture: 40 x 16 characters of terrain under 9 rows of static sky. Every character blends the brightness of its
; left and its right edge with a fine dither (6 x 6 combinations), 184 more characters draw ridge lines at any slope.
; Renderer: 41 rays (the character boundaries), front to back over world-fixed map rows, a horizon per ray.
; A ray leaves XOR marks where its brightness changes; the character code is the XOR of the marks of both rays,
; summed up from the bottom. Afterwards the ridges (occlusion edges, shores, sky line) are drawn into the characters
; where both rays report one. Three screen buffers.
.include "../fw/c64.inc"

NS      = 9                     ; most map rows per picture
NR      = 16                    ; rows of terrain
BIAS    = 64                    ; heights on the screen: pixels above the bottom + BIAS
SPLIT   = 13                    ; first character row of the near zone
SHIFT   = 32                    ; h(u, v+64) = h(u+SHIFT, v): the world repeats after 256 units only
TOL     = 20                    ; ridge points of neighbour rays belong together up to this distance

; ---------------------------------------------------------------- memory
rowof   = $0200                 ; height -> first free row
comb    = $0400                 ; generated: 3 buffers x 2 parities (894 bytes)
scr0    = $4000                 ; three screens
dummy   = $4f00                 ; ridges above the terrain rows go here
chlo    = $5000                 ; near zone characters
chhi    = $5800                 ; far zone characters
s8      = $6000                 ; distance index -> 16 * F/z
levpage = $6100                 ;                -> page of its height table
hazetab = $6200                 ;                -> page of its brightness table
prod    = $6300                 ; f<<5 | d -> d*f/7
rlo     = $6400                 ; height -> screen address of its row, low byte
rhi     = $6500                 ; high byte, for the first buffer
sprs    = $6800
capt    = $6e00                 ; caption sprites
map     = $8000                 ; 16 rows x 256 (the 128 cells twice): shade<<5 | height, water: depth
patch   = $a000                 ; generated: operand patcher per map row
proj    = $a800                 ; 34 distance levels: height tables ($00-$bf), ray offsets ($c0-$e8); then 6 flatter ones
fmt     = $e000                 ; haze x parity: map byte -> brightness code
IDLE    = $7fff

SV      = 58                    ; bytes per map row: land in view / land hidden behind something / water in view
SH      = 31
SW      = 41
chV0    = $7000                 ; generated ray code, for even and for odd rays
chV1    = chV0+NS*SV+3
chH0    = $7600
chH1    = chH0+NS*SH+3
chW0    = $7a00
chW1    = chW0+NS*SW+3
.assert chV1+NS*SV+3 <= chH0 && chH1+NS*SH+3 <= chW0 && chW1+NS*SW+3 <= IDLE, "ray code"

; ---------------------------------------------------------------- zero page
.virtual $20
c:      .res 1                  ; ray
e:      .res 1                  ; its horizon
prev:   .res 1                  ; its brightness code
code:   .res 1
dd:     .res 1                  ; change of the brightness code
en:     .res 1                  ; new height at a shore
wd:     .res 1                  ; map byte (depth) of the last water
tpage:  .res 1                  ; operands for one map row (keep these below $4c: see @expand)
hpage:  .res 1
tlo:    .res 1
thi:    .res 1
tbase:  .res 1
tfmt:   .res 1
nev0:   .res 1
nev1:   .res 1
col:    .res 1
sp:     .res 2
sbuf:   .res 1                  ; buffer * 4
pp:     .res 1                  ; ridge kind
dl:     .res 1
dr:     .res 1
ei:     .res 1
ej:     .res 1
arr0:   .res NR+1               ; marks of the even / odd ray
arr1:   .res NR+1
evE0:   .res NS+1               ; ridges of both rays: height, kind
evP0:   .res NS+1
evE1:   .res NS+1
evP1:   .res NS+1
; per picture
z8:     .res 2
v8:     .res 2
wrow:   .res 1
slot:   .res 1
uu:     .res 2
h2:     .res 2
h4:     .res 2
h8:     .res 2
h16:    .res 2
vi:     .res 1
buf:    .res 1                  ; buffer being drawn
newscr: .res 1                  ; finished buffer waiting for the next frame ($ff none)
t0:     .res 1
t1:     .res 1
p0:     .res 2
p1:     .res 2
p2:     .res 2
; interrupt
ia:     .res 1                  ; (from here on cleared at the start)
ix:     .res 1
iy:     .res 1
six:    .res 1
shown:  .res 1                  ; screen bits of $d018
q0:     .res 1
q1:     .res 4
sptr:   .res 2                  ; sprite pointers of the screen that is shown
frames: .res 1
scr:    .res 2                  ; scrolling of the sky, 8.8 double pixels
skmsb:  .res 1
skm:    .res 1
skex:   .res 1
sken:   .res 1
skmode: .res 1                  ; night: moon with craters, no clouds
skn:    .res 1                  ; sprites to be switched on together with their new places
discn:  .res 1                  ; new sun or moon, waiting
dcol:   .res 1
ccol:   .res 1
rgcol:  .res 1
rgmsb:  .res 1
capcol: .res 1
capclk: .res 1
dcn:    .res 1                  ; colour steps of sun and moon
dy:     .res 1
swrow:  .res 1                  ; new palette: next row, direction, frames per row
swdir:  .res 1
swpal:  .res 2
nstars: .res 1
chrow:  .res 1                  ; row + 1 that needs new characters or colours
starn:  .res 1
evn:    .res 1
ending: .res 1
going:  .res 1                  ; the first picture of the terrain is there
q2:     .res 2
; camera
camu:   .res 2                  ; 8.8 cells
camv:   .res 2                  ; 8.8 units
camuf:  .res 1
camdu:  .res 2
speed:  .res 1                  ; units per frame / 256
camh:   .res 2                  ; heading: cells per 2 units, 8.8 signed
cala:   .res 2                  ; altitude in 1/16 units, 8.8
cam1:   .res 2                  ; low pass stages: altitude, heading
cam2:   .res 2
cam3:   .res 2
tgt:    .res 2
camend:
zend:
.endv
.assert zend <= $0100, "zero page"

* = $2000
part_main:
        lda #0
        sta VIC_BORDER
        sta VIC_BG0
        sta IDLE
        ldx #zend-1             ; variables
-       sta 0,x
        dex
        cpx #buf-1
        bne -
        lda #2
        sta CIA2_PRA
        jsr init                ; (starts the interrupt, too)
        jsr render
        inc going
main:   jsr script
        jsr render
        lda fw_left+1
        bne main
        lda fw_left
        cmp #30
        bcs main
        ldy ending
        bne +
        inc ending
        sty nstars
        ldx #4                  ; everything fades to black
        jsr start_sweep
        inx
        stx discn
        lda #<(s_end-s_time)
        sta evn
+       lda fw_left
        cmp #8
        bcs main
-       jsr fw_over
        bne -
        sei
        lda #$0b
        sta VIC_CR1
        lda #0                  ; (all colours are black by now)
        sta VIC_SPREN
        cli
        rts

; ---------------------------------------------------------------- ridge line in one character column
; pp = kind*21, X/Y = height at the left/right edge
.macro ridge
        lda rlo,x
        cmp rlo,y
        beq @one
        jsr dtwo
        jmp @done
@one:   sta sp
        lda rhi,x
        ora sbuf
        sta sp+1
        lda sub3,x
        adc subq,y              ; (C=1)
        adc pp
        tay
        lda chtab-1,y
        ldy col
        sta (sp),y
@done:
.endm

; ---------------------------------------------------------------- draw the ridge points that two rays have in common
.macro edges lE,lP,ln, rE,rP,rn
        ldx ln
        beq @sky
        ldy rn
        beq @sky
        ldx #0
        ldy #0
@lp:    lda lE,x
        sec
        sbc.w rE,y
        bcc @neg
        cmp #TOL+1
        bcc @match
@high:  iny                     ; the right one has no partner
        cpy rn
        bne @lp
        beq @sky
@neg:   cmp #<(-TOL)
        bcs @match
@low:   inx
        cpx ln
        bne @lp
        beq @sky
@kind:  lda lE,x
        cmp.w rE,y
        bcc @low
        bcs @high
@match: lda lP,x                ; not a shore of the other side, please
        sta pp
        eor.w rP,y
        bmi @kind
        stx ei
        sty ej
        lda lE,x
        ldx ej
        ldy rE,x
        tax
        ridge
        ldx ei
        inx
        ldy ej
        iny
        cpx ln
        beq @sky
        cpy rn
        bne @lp
@sky:   ldx ln                  ; the last one is the sky line
        lda lP,x
        bpl @some
        ldx rn
        lda rP,x
        bmi @done
        ldx ln
@some:  sta pp
        lda lE,x
        ldx rn
        ldy rE,x
        tax
        ridge
@done:
.endm

; ================================================================ one picture
render: jsr setup
        lda #0
        sta c
even_ray:
        lda #BIAS
        sta e
        ldy c
        lda #$80                ; (nothing seen yet; both rays of a column do this in the first row)
        sta prev
        ldx #0
        stx nev0
        sec
go0:    jmp chV0                ; (patched: first map row)
fin0:   ldy e
        ldx rowof,y
        lda arr0,x
        eor prev
        sta arr0,x
        ldx nev0
        sty evE0,x
        ldy prev
        lda pd,y
        sta evP0,x
        ldy c
        bne +
        jmp first
+       dey                     ; odd character column: left ray = arr1, right ray = arr0
        sty col
        ldx #0
        lda #$40
cb0:    jmp comb                ; (patched: buffer) clears arr1, returns to back0
back0:
        edges evE1,evP1,nev1, evE0,evP0,nev0
        lda c
        cmp #40
        bne first
        jmp picture_done
first:  inc c
        lda #BIAS
        sta e
        ldy c
        lda #$80                ; (nothing seen yet; both rays of a column do this in the first row)
        sta prev
        ldx #0
        stx nev1
        sec
go1:    jmp chV1                ; (patched: first map row)
fin1:   ldy e
        ldx rowof,y
        lda arr1,x
        eor prev
        sta arr1,x
        ldx nev1
        sty evE1,x
        ldy prev
        lda pd,y
        sta evP1,x
        ldy c
        dey
        sty col
        ldx #0
        txa
cb1:    jmp comb
back1:
        edges evE0,evP0,nev0, evE1,evP1,nev1
        inc c
        jmp even_ray
picture_done:
        lda #0
        .rept NR+1,i
        sta arr0+i
        .endr
-       bit newscr              ; the last picture is not on the screen yet?
        bpl -
        ldx buf
        stx newscr
        inx
        cpx #3
        bcc +
        ldx #0
+       stx buf
        rts


; ridge line over two or more character rows. A = low byte of the row at the left edge
dtwo:   sta sp
        lda rhi,x
        ora sbuf
        sta sp+1
        sty dr
        cpx dr
        lda subq,x
        bcs dfall
        adc #9                  ; rising to the right: lower piece at the left ray, upper piece at the right one
        adc pp
        tay
        lda chtab,y
        ldy col
        sta (sp),y
        ldx dr
        lda subq,x
        adc #15
        bne dput
dfall:  adc #17                 ; (C=1)
        adc pp
        tay
        lda chtab,y
        ldy col
        sta (sp),y
        ldx dr
        lda subq,x
        adc #12
dput:   adc pp
        tay
        lda rlo,x
        sta sp
        lda rhi,x
        ora sbuf
        sta sp+1
        lda chtab,y
        ldy col
        sta (sp),y
        rts

; ---------------------------------------------------------------- a ray sees something again after a gap
; A = height, X = brightness code, Y = map byte. Returns A = code
.macro newview arr,nev,evE,evP,SIG
        sty wd
        ldy e
        sta e
        cpx prev
        beq @same
        stx code
        lda prev
        beq @first              ; nothing in view yet, or water
        bmi @first
        cpx #0
        beq @ridge              ; there is water behind the ridge
        eor code
        sta dd
        cmp #SIG
        bne @mark               ; hardly any contrast
        cpx prev
        lda #63
        bcs @ev
        lda #84
        bne @ev
@ridge: sta dd
        tax
        lda pd,x
@ev:    ldx nev
        sta evP,x
        sty evE,x
        inc nev
@mark:  ldx rowof,y
        lda dd
        eor arr,x
        sta arr,x
        lda code
        sta prev
@same:  ldy c
        sec
        lda prev
        rts
@first: eor code
        sta dd
        jmp @mark
.endm
hv0:    newview arr0,nev0,evE0,evP0,4
hv1:    newview arr1,nev1,evE1,evP1,$20

; land -> water: the shore is somewhere between both map rows. X = old height, Y = map byte (depth), A = 0
.macro shoredown arr,nev,evE,evP
        stx t0
        sty wd
        ldx prev
        bmi @first
        lda e
        sec
        sbc t0
        cmp #32
        bcc +
        lda #31
+       ora tdn,y
        tax
        lda prod,x
        clc
        adc t0
        ldx prev
        ldy pd,x
        ldx nev
        sty evP,x
        sta evE,x
        inc nev
        tay
        ldx rowof,y
        lda arr,x
        eor prev
        sta arr,x
        lda #0
        sta prev
        ldy c
        sec
        rts
@first: stx arr                 ; the first thing in view is water
        lda #0
        sta prev
        ldy c
        sec
        rts
.endm
hd0:    shoredown arr0,nev0,evE0,evP0
hd1:    shoredown arr1,nev1,evE1,evP1

; water -> land: A = height of the water in this map row, X = code, Y = map byte, en = height of the land
.macro shoreup arr,nev,evE,evP
        stx prev
        ldx nev
        inc nev
        sec
        sbc e
        bcs +
        lda #0
+       cmp #32
        bcc +
        lda #31
+       sta t0
        tya
        and #31
        lsr a
        ldy wd
        ora dhi,y
        tay
        lda tup,y
        ora t0
        tay
        lda prod,y
        clc
        adc e
        cmp en
        bcc +
        lda en
+       sta evE,x
        ldy prev
        lda pu,y
        sta evP,x
        ldy evE,x
        ldx rowof,y
        lda arr,x
        eor prev
        sta arr,x
        lda en
        sta e
        ldy c
        sec
        rts
.endm
hu0:    shoreup arr0,nev0,evE0,evP0
hu1:    shoreup arr1,nev1,evE1,evP1

; ================================================================ per picture: distances, heights, operands
N2      = 24*8
N3      = 40*8
ZFAR    = 64
HOR     = 112                   ; horizon, pixels above the bottom
ZNEAR   = 15*8                  ; nearest map row
setup:  ldx frames              ; snapshot of the camera; again if the interrupt has moved it meanwhile (no sei here:
                                ; the raster splits must not wait)
        lda camu
        sta uu
        lda camu+1
        sta uu+1
        lda camh
        sta h2
        lda camh+1
        sta h2+1
        lda camv+1
        sta vi
        lda camv
        cpx frames
        bne setup
        lsr a                   ; 1/8 units
        lsr a
        lsr a
        lsr a
        lsr a
        sta t0
        lda vi                  ; farthest row: up to 64 units away, multiple of 16
        clc
        adc #ZFAR
        and #$f0
        sta wrow
        sec
        sbc vi
        ldy #0
        sty z8+1
        asl a
        asl a
        rol z8+1
        asl a
        rol z8+1
        sec
        sbc t0
        sta z8                  ; distance in 1/8 units
        bcs +
        dec z8+1
        ; heading steps: h2 = cells per 2 units
+       lda h2
        asl a
        sta h4
        lda h2+1
        rol a
        sta h4+1
        lda h4
        asl a
        sta h8
        sta h16
        lda h4+1
        rol a
        sta h8+1
        asl h16
        rol a
        sta h16+1
        ldy h16                 ; uu = u - 64 + h2 * z8/16; z8 = 512 - (0..127)
        sty p0
        asl p0
        rol a
        asl p0
        rol a
        tay
        lda uu
        clc
        adc p0
        sta uu
        tya
        adc uu+1
        sec
        sbc #64
        sta uu+1
        lda h8                  ; - h2 * (0..127)/16
        sta p0
        lda h8+1
        sta p0+1
        lda #0
        sec
        sbc z8
        asl a
        beq @m0
@m:     asl a
        tay
        bcc +
        lda uu
        sbc p0
        sta uu
        lda uu+1
        sbc p0+1
        sta uu+1
+       lda p0+1
        cmp #$80
        ror p0+1
        ror p0
        tya
        bne @m
@m0:
        lda cala+1              ; altitude
        sta m1+1
        sta m2+1
        eor #$ff
        sta m3+1
        sta m4+1
        ldx #NS-1
s_row:  stx slot
        lda z8+1                ; distance index
        bne s_hi
        lda z8
        cmp #216
        bcs s_mid
        sbc #87                 ; (C=0) -88
        jmp s_zi
s_hi:   lsr a
        bne s_f1                ; 512 and more
        lda z8
        cmp #<344
        bcs s_far
s_mid:  sec                     ; 128 + (z8-216)/2
        sbc #216
        lsr a
        ora #$80
        bne s_zi
s_f1:   lda z8
s_far:  sec                     ; 192 + (z8-344)/4
        sbc #<344
        lsr a
        lsr a
        ora #$c0
s_zi:   tax
        lda levpage,x
        sta tpage
        lda hazetab,x
        sta tfmt
        ldy s8,x                ; altitude * scale
m1:     lda sqh,y               ; (a+b)^2/4 - (a-b)^2/4, high bytes
        sta t0
m2:     lda sql,y
m3:     cmp sqnl,y
        lda t0
m4:     sbc sqnh,y
        eor #$ff
        sec
        adc #HOR+BIAS                ; horizon + BIAS - altitude * scale
        sta tbase
        lda wrow                ; 64 units further = SHIFT cells to the side
        lsr a
        tay
        and #$60
        clc
        adc uu+1
        and #$7f
        sta tlo
        tya
        lsr a
        and #15
        ora #>map
        sta thi
        lda wrow                ; a row that has just come into use grows out of the ground: for a while it gets the
        and #12                 ; height table of a farther (or completely flat) level
        lsr a
        lsr a
        tay
        txa
        sec
        sbc rise,y
        bcs +
        lda #0
+       lsr a
        adc tpage
        sta hpage
        ldx slot
        lda patlo,x
        sta s_j+1
        lda pathi,x
        sta s_j+2
s_j:    jsr $ffff
        ; next nearer row
        lda z8+1
        bne +
        lda z8
        cmp #ZNEAR+32
        bcc s_last
+       lda wrow                ; steps of 4, from N2 on 8, from N3 on 16 units; always multiples of the step
        and #12
        beq s_16
        and #4
        bne s_do4
s_8:    lda z8
        cmp #<(N2+64)
        lda z8+1
        sbc #>(N2+64)
        bcs s_s8
s_do4:  lda wrow
        sec
        sbc #4
        ldy #32
        ldx #h4
        bne s_sub
s_16:   lda z8
        cmp #<(N3+128)
        lda z8+1
        sbc #>(N3+128)
        bcc s_8
        lda wrow
        sbc #16
        ldy #128
        ldx #h16
        bne s_sub
s_s8:   lda wrow
        sbc #8
        ldy #64
        ldx #h8
s_sub:  sta wrow                ; Y = step*8, X = heading step
        sty t0
        sec
        lda z8
        sbc t0
        sta z8
        bcs +
        dec z8+1
        sec
+       lda uu
        sbc 0,x
        sta uu
        lda uu+1
        sbc 1,x
s_nx:   sta uu+1
        ldx slot
        dex
        bmi s_last
        jmp s_row
s_last: ldx slot
        lda gotab_lo,x
        sta go0+1
        clc
        adc #<(chV1-chV0)
        sta go1+1
        lda gotab_hi,x
        sta go0+2
        adc #>(chV1-chV0)
        sta go1+2
        ldx buf
        lda cbl0,x
        sta cb0+1
        lda cbh0,x
        sta cb0+2
        lda cbl1,x
        sta cb1+1
        lda cbh1,x
        sta cb1+2
        txa
        asl a
        asl a
        sta sbuf
        rts
; (sq: f(x) = x*x/4 for x = 0..511; sqn: f(x-255), read at y + (255-a) = f(y-a))

; ================================================================ interrupts
; every handler ends with irq_next: next line + vector from the schedule
irq_top2:                       ; line 4: colours and sprites of the sky
        lda c21
        sta VIC_BG0
        lda c22
        sta VIC_BG1
        lda c23+10              ; (no land above row 9)
        sta VIC_BG2
        lda shown
        ora #6                  ; characters +$1800
        sta VIC_MEM
        ldx #7
-       txa
        tay
        lda skp,x
        sta (sptr),y
        lda skc,x
        sta VIC_SCOL,x
        tya
        asl a
        tay
        lda skx,x
        sta VIC_SPR,y
        lda sky,x
        sta VIC_SPR+1,y
        dex
        bpl -
        inx                     ; in front of the stars
        stx VIC_SPRPR
        lda skmsb
        sta VIC_XMSB
        lda skex
        sta VIC_SPRXE
        lda sken
        sta VIC_SPREN
        jmp irq_next

irq_rng2:                       ; the distant mountains
        .rept 8,i
        ldy #i
        lda rgx+i
        sta VIC_SPR+i*2
        lda rgp+i
        sta (sptr),y
        .endr
        lda #133
        .rept 8,i
        sta VIC_SPR+1+i*2
        .endr
        lda rgmsb
        sta VIC_XMSB
        lda rgcol
        .rept 8,i
        sta VIC_SCOL+i
        .endr
        lda #$ff
        sta VIC_SPRXE
        sta VIC_SPRPR           ; behind the land
        sta VIC_SPREN
        jmp irq_next

irq_cap2:                       ; the mountains are through; caption in the lower border
        lda capcol
        beq @off
        ldx #7
        lda #252
        .rept 8,i
        sta VIC_SPR+1+i*2
        .endr
-       txa
        tay
        ora #(capt&$3fff)/64
        sta (sptr),y
        asl a
        tay
        lda capx,x
        sta VIC_SPR-$70,y       ; (pointers are $b8-$bf: 2 * that = $70-$7e)
        lda capcol
        sta VIC_SCOL,x
        dex
        bpl -
        lda #$80
        sta VIC_XMSB
        lda #$ff
@off:   sta VIC_SPREN
        lda #0
        sta VIC_SPRXE
        jmp irq_next

irq_bot2:                       ; line 250: open the borders, black below the picture
        lda #$13
        sta VIC_CR1
        lda #<irq_top
        sta $fffe
        lda #4
        sta VIC_RASTER
        lda #$ff
        sta VIC_IRQ
        lda #0
        sta six
        pha                     ; (wait for the end of the line)
        pla
        sta VIC_BG0
        jsr fw_tick
        lda #$1b
        sta VIC_CR1
        ldx newscr              ; a new picture?
        bmi +
        lda d018t,x
        sta shown
        lda sptrt,x
        sta sptr+1
        lda #$ff
        sta newscr
+       jsr every_frame
ef_end:
        lda ia                  ; the rest only writes characters and colours: the top of the picture may interrupt it
        pha
        lda ix
        pha
        lda iy
        pha
        cli
        jsr late
        sei
        pla
        tay
        pla
        tax
        pla
        rti

.align 256
irq_page = *
irq_top:
        sta ia
        stx ix
        sty iy
        jmp irq_top2
irq_bot:
        sta ia
        stx ix
        sty iy
        jmp irq_bot2
irq_rng:
        sta ia
        stx ix
        sty iy
        jmp irq_rng2
irq_sky:                        ; last line of a mixed row (all in the second colour): new sky colour at once, the
        sta ia                  ; second colour for the next mixed row after the end of the line
        stx ix
        ldx six
        lda sch_a,x
        sta VIC_BG0
        lda sch_line+1,x
        sta VIC_RASTER
        lda sch_vec+1,x
        sta $fffe
        lda #$ff
        sta VIC_IRQ
        inc six
        lda sch_b,x
        sta VIC_BG1
        lda ia
        ldx ix
        rti
irq_split:                      ; line above the near zone
        sta ia
        stx ix
        sty iy
        lda shown
        ora #4
        ldx c22+SPLIT
        ldy c23+SPLIT
        pha
        pla
        pha
        pla
        nop
        sta VIC_MEM
        stx VIC_BG1
        sty VIC_BG2
        nop                     ; (after the end of the next line)
        nop
        lda c21+SPLIT
        sta VIC_BG0
        jmp irq_cap2
irq_low:                        ; line above a change of three colours: all written after the end of the next line
        sta ia
        stx ix
        sty iy
        ldx six
        ldy sch_c,x
        lda sch_b,x
        sta irqt
        lda sch_a,x
        ldx irqt
        pha
        pla
        pha
        pla
        nop
        sta VIC_BG0
        stx VIC_BG1
        sty VIC_BG2
irq_next:
        ldx six
        inx
        stx six
        lda sch_line,x
        sta VIC_RASTER
        lda sch_vec,x
        sta $fffe
        lda #$ff
        sta VIC_IRQ
        lda ia
        ldx ix
        ldy iy
        rti
.assert * <= irq_page+256, "irq page"

; ---------------------------------------------------------------- 50 times per second
; 16 bit low pass: (X) += ((Y) - (X)) / 16
smooth: lda.w 0,y
        sec
        sbc 0,x
        sta q0
        lda.w 1,y
        sbc 1,x
        ldy #4
-       cmp #$80
        ror a
        ror q0
        dey
        bne -
        tay
        clc
        lda q0
        adc 0,x
        sta 0,x
        tya
        adc 1,x
        sta 1,x
        rts

every_frame:
        lda fw_t+1              ; not before the downbeat
        bpl +
        rts
+       clc                     ; forward
        lda camv
        adc speed
        sta camv
        bcc +
        inc camv+1
+       clc                     ; and where the nose points
        lda camuf
        adc camdu
        sta camuf
        lda camdu+1
        bmi @left
        adc camu
        sta camu
        bcc @alt
        inc camu+1
        bne @alt
@left:  adc camu
        sta camu
        bcs @alt
        dec camu+1
@alt:   inc frames              ; four jobs, one per frame
        lda fw_beat
        lsr a
        lsr a
        and #15
        tax
        lda frames
        lsr a
        bcs @odd
        lsr a
        bcs @head
        lda s_alt,x             ; altitude
        sta tgt+1
        ldx #cam1
        ldy #tgt
        jsr smooth
        ldx #cala
        ldy #cam1
        jsr smooth
        jmp @rest
@odd:   lsr a
        bcs +
        jsr sky_sprites
        jmp @rest
+       jsr range_sprites
        jmp @rest
@head:  lda s_head,x            ; heading
        sta tgt+1
        ldx #cam2
        ldy #tgt
        jsr smooth
        ldx #cam3
        ldy #cam2
        jsr smooth
        lda cam3                ; heading = 1/64
        sta camh
        lda cam3+1
        ldx #6
-       cmp #$80
        ror a
        ror camh
        dex
        bne -
        sta camh+1
        sta q1                  ; du = heading * 24/65536 per frame
        lda camh
        sta q0
        jsr @dbl
        jsr @dbl
        jsr @dbl
        sta q0+4
        lda q0
        sta q0+3                ; *8
        jsr @dbl
        clc
        lda q0
        adc q0+3
        sta camdu
        lda q1
        adc q0+4
        sta camdu+1
@rest:  ; caption colour
        lda capclk
        beq @nocap
        dec capclk
        cmp #16
        bcc +
        eor #$ff
        adc #CAPLEN             ; (C=1)
        cmp #16
        bcc +
        lda #15
+       lsr a
        lsr a
        tax
        lda capfade,x
@nocap: sta capcol
        jmp sweep
@dbl:   asl q0
        rol q1
        lda q1
        rts

; ---------------------------------------------------------------- sprites of the sky: 0-3 clouds or craters, 4-7 sun or moon
; scroll = heading: 180 pixels per unit = heading * 45/256 double pixels
sky_sprites:
        ldx discn               ; sun or moon: next four colours?
        beq @same
        cpx #4
        bne +
        stx skmode
        ldy #0
        sty skex
+       txa
        asl a
        asl a
        tay
        ldx #0
        stx discn
        beq @step
@same:  lda frames
        and #4
        bne @places
        lda dcn
        tay
        and #3
        beq @places
@step:  ldx skmode
        beq +
        lda ccols-16,y
        sta ccol
+       lda dcols-4,y
        sta dcol
        cmp #1                  ; black: gone
        lda #$0f
        bcc +
        lda #$ff
+       sta skn
        iny
        sty dcn
@places:                        ; the sun sinks, the moon rises, one line per beat
        lda fw_beat
        ldy skmode
        beq +
        eor #$ff
        sec
        adc #MOONY-SUNY
+       clc
        adc #SUNY
        sta dy
        ldx #3
-       txa                     ; sun or moon
        and #2
        beq +
        lda #21
+       clc
        adc dy
        sta sky+4,x
        cpy #0
        bne +
        lda cly,x
+       sta sky,x
        txa
        ora #(sprs&$3fff)/64+8
        sta skp+4,x
        ora #4                  ; craters
        cpy #0
        bne +
        lda clp,x
+       sta skp,x
        dex
        bpl -
        lda camh                ; scr = -heading*48
        sta q0
        lda camh+1
        sta q1
        ldx #4
-       asl q0
        rol q1
        dex
        bne -
        lda q0
        asl a
        tax
        lda q1
        rol a
        tay
        txa
        clc
        adc q0
        sta q0
        tya
        adc q1
        eor #$ff
        sta scr+1
        tay
        lda q0
        eor #$ff
        sta q0
        sta scr
        sty q1
        lda #0
        sta skm
        lda #DISCX              ; sun or moon: 2 x 2 sprites
        ldx #4
        jsr @conv
        sta skx+6
        lda #DISCX+12
        inx
        jsr @conv
        sta skx+7
        lda skm
        asl a
        asl a
        ora skm
        sta skm
        lda skmode
        beq @cloud
        lda skm                 ; craters: the same place
        lsr a
        lsr a
        lsr a
        lsr a
        ora skm
        sta skm
        ldx #3
-       lda skx+4,x
        sta skx,x
        dex
        bpl -
        bmi @col
@cloud: lda fw_t+1              ; the clouds drift 1/8 pixel per frame
        sta q0+3
        lda fw_t
        ldx #4
-       lsr q0+3
        ror a
        dex
        bne -
        sta q0+3
        lda fw_t
        asl a
        asl a
        asl a
        asl a
        jsr @add
        lda clx
        jsr @conv
        inx
        lda clx+1
        jsr @conv
        lda scr                 ; the small ones are slower
        sta q0
        lda scr+1
        sta q1
        lda q0+4
        lsr q0+3
        ror a
        jsr @add
        inx
        lda clx+2
        jsr @conv
        inx
        lda clx+3
        jsr @conv
@col:   lda skm
        sta skmsb
        lda ccol
        ldx dcol
        .rept 4,i
        sta skc+i
        stx skc+4+i
        .endr
        lda skn
        sta sken
        rts
@add:   sta q0+4                ; q1:q0 += q0+3 : A
        clc
        adc q0
        sta q0
        lda q0+3
        adc q1
        sta q1
        rts
; A = place in double pixels, 24 = left edge, + q1:q0 -> sprite X
@conv:  clc
        adc q1
        cmp #200                ; around: 400 pixels
        bcc +
        sbc #200
+       asl q0
        php                     ; (keep q0)
        ror q0
        plp
        rol a
        ldy #0
        bcc +
        iny
+       sec
        sbc #24
        bcs +
        dey
        bpl +
        sbc #7                  ; left of 0: the line has 504 pixels
        ldy #1
+       sta skx,x
        dey
        bne +
        lda skm
        ora clbit,x
        sta skm
        lda skx,x
+       rts

; ---------------------------------------------------------------- distant mountains: 8 double width sprites, 384 pixels around
range_sprites:
        lda scr
        asl a
        lda scr+1
        rol a                   ; pixels, low 8 bits are enough for |scroll| < 128
        clc
        adc #128
        ldx #0
-       cmp #48
        bcc +
        sbc #48
        inx
        bne -
+       stx q0+3
        ; A = 0..47: position of the second sprite, X = its number from the right
        tay
        sec
        sbc #24
        bcs +
        sbc #7
+       sta rgx
        php
        tya
        adc #24-1
        ldx #1
-       sta rgx,x
        clc
        adc #48
        inx
        cpx #8
        bne -
        plp
        lda #$c0
        cpy #40
        bcc +
        lda #$e0
+       cpy #24
        bcs +
        ora #1
+       sta rgmsb
        ldx #0
        lda #7
        sec
        sbc q0+3
-       and #7
        clc
        adc #(sprs&$3fff)/64
        sta rgp,x
        adc #1
        inx
        cpx #8
        bne -
        rts

; ---------------------------------------------------------------- new palette, one character row at a time
sweep:  ldx swrow
        cpx #25
        bcs @wait
        lda going               ; before the first picture of the land: only the sky, two frames per row
        bne +
        cpx #9
        beq @wait
        lda fw_t
        lsr a
        bcc +
@wait:  rts
+       txa
        tay
-       lda (swpal),y
        sta c21,y
        tya
        clc
        adc #25
        tay
        cmp #100
        bcc -
        inx                     ; its characters: see late
        stx chrow
        dex
        ldy #100                ; the mountains (with the sky behind them: rows 9-12 change together)
        cpx #9
        bne +
        lda (swpal),y
        sta rgcol
+       iny
        cpx #6
        bne +
        lda (swpal),y           ; the clouds
        ldx skmode
        bne +
        sta ccol
        lda skn
        ora #$0f
        sta skn
+       lda swrow
        clc
        adc swdir
        sta swrow
        jmp build_schedule

; ---------------------------------------------------------------- stars twinkle: one per frame gets a new colour
late:   lda nstars
        beq @row
        ldx starn
        inx
        txa
        and #31
        sta starn
        tax
        lda starl,x
        sta q0
        lda starh,x
        sta q1
        lda frames
        lsr a
        lsr a
        lsr a
        eor starn
        and #7
        tax
        lda starcol,x
        ldy #0
        sta (q0),y
@row:   ldx chrow               ; the row of the new palette
        beq @water
        dex
        txa                     ; address of the row
        asl a
        asl a
        asl a
        sta q0
        ldy #0
        sty q1
        sty chrow
        asl a
        rol q1
        asl a
        rol q1
        adc q0
        sta q0
        bcc +
        inc q1
+       ldy #39
        cpx #9
        bcs @colour
        lda q0                  ; sky: a character that blends into the colour of the next row
        sta @f1+1
        sta @f2+1
        sta @f3+1
        lda q1
        adc #>scr0
        sta @f1+2
        adc #4
        sta @f2+2
        adc #4
        sta @f3+2
        lda crow,x
@f1:    sta $ffff,y
@f2:    sta $ffff,y
@f3:    sta $ffff,y
        dey
        bpl @f1
        bmi @water
@colour:
        lda q1
        ora #>COLRAM
        sta q1
        lda crow,x
        ora #8
-       sta (q0),y
        dey
        bpl -
@water: lda going               ; ripples on the near water come closer, one line in two frames
        beq @none
        lda frames
        lsr a
        bcc @none              ; (in the frames in which sprites move)
        eor #$ff
        sta q0
        ldy #7
-       tya
        clc
        adc q0
        and #7
        tax
        lda ripple,x
        sta chlo,y
        lda ripple+3,x          ; (water in odd columns is another character)
        sta chlo+$200,y
        dey
        bpl -
@none:  rts

; ---------------------------------------------------------------- list of the raster splits, from the row colours
build_schedule:
        ldy #0                  ; entry
        lda #4
        ldx #<irq_top
        jsr @add
        ldx #1
@row:   lda c21,x
        cmp c21-1,x
        bne @yes
        lda c22,x
        cmp c22-1,x
        bne @yes
        lda c23,x
        cmp c23-1,x
        bne @yes
@next:  inx
        cpx #10
        beq @range
        cpx #25
        bne @row
        lda #250
        ldx #<irq_bot
@add:   sta sch_line,y
        txa
        sta sch_vec,y
        iny
        rts
@yes:   stx q0
        lda c21,x
        sta sch_a,y
        lda c22,x
        sta sch_b,y
        lda c23,x
        sta sch_c,y
        txa
        asl a
        asl a
        asl a
        adc #50                 ; (C=0)
        pha
        lda crow-1,x
        cmp #G3                 ; the last line above is all in the second colour?
        ldx #<irq_low
        bcc +
        ldx #<irq_sky
+       pla
        jsr @add
        ldx q0
        bne @next
@range: lda #126                ; (row 9 may need the lines 122-124); rows 9-12 have the same colours
        ldx #<irq_rng
        jsr @add
        lda #50+8*SPLIT
        ldx #<irq_split
        jsr @add
        ldx #SPLIT
        bne @next

; ================================================================ things that happen, between two pictures
script: ldx evn
        lda fw_t+1              ; time / 8
        bmi no_event
        sta t1
        lda fw_t
        ldy #3
-       lsr t1
        ror a
        dey
        bne -
        cmp s_time,x
        bcc no_event
        inc evn
        lda s_what,x
        pha
        and #$0f
        tax
        pla
        lsr a
        lsr a
        lsr a
        lsr a
        tay
        beq start_sweep
        dey
        beq start_disc
        dey
        beq start_cap
        lda #SPD2               ; 3: stars, faster
        sta speed
        jmp mk_stars
start_disc:
        stx discn
no_event:
        rts
start_sweep:
        lda pal_lo,x
        sta swpal
        lda pal_hi,x
        sta swpal+1
        ldy #0
        lda #1
        cpx #4
        bcc +
        ldy #24
        lda #$ff
+       sta swdir
        sty swrow
        rts
start_cap:
        lda text_lo,x
        sta fw_src
        lda text_hi,x
        sta fw_src+1
        lda #0
        tax
-       sta capt,x
        sta capt+256,x
        inx
        bne -
        ldx #>capt
        ldy #6
        jsr fw_sprtext
        lda #CAPLEN
        sta capclk
        rts

mk_stars:
        ldx #31
@s:     jsr fw_rnd              ; any cell of the sky without a pattern (or almost)
        sta q2
        sta starl,x
        jsr fw_rnd
        and #1
        ora #>COLRAM
        sta starh,x
        and #1
        ora #>scr0
        sta q2+1
        ldy #0
        lda (q2),y
        cmp #SOLID              ; (no land character is that high)
        bcc @s
        cmp #G1
        bcs @s
        txa
        and #7
        ora #$f8
        pha
        clc
        .rept 3,i
        pla
        sta (q2),y
        pha
        lda q2+1
        adc #4
        sta q2+1
        .endr
        pla
        dex
        bpl @s
        inc nstars
        rts

; ================================================================ data for the run time
SPD1    = 41
SPD2    = 56
CAPLEN  = 170
camini: .byte 0,64, 0,240, 0, 0,0, SPD1, 0,0, 0,192, 0,192, 0,0, 0,0, 0,0
s_alt:  .byte 192,192,192,192,140,140,154,182,148,166,166,192,186,140,166,204   ; (found by "gen opt")
s_head: .byte 0,-36,-20,-28,-32,-48,-48,-48,-48,44,0,-36,20,16,16,0
; what happens when (frames after the downbeat / 8): 0x new palette, 1x sun and moon, 2x caption, 3x stars
s_time: .byte 20, 48, 48, 60, 96, 97, 108,138,144,146,147
s_end:  .byte 255
s_what: .byte $20,$01,$11,$21,$02,$12,$22, $13,$03,$30,$14, 0
SUNY    = 34                    ; + beats: 50 to 80
MOONY   = 125                   ; - beats: 76 to 64
DISCX   = 24+80
; 1 sun comes, 2 gets yellow, 3 goes, 4 moon comes, 5 goes
dcols:  .byte 4,10,7,1, 1,7,7,7, 7,10,4,0, 6,14,15,1, 15,14,6,0
ccols:  .byte 6,6,14,15, 14,6,6,0
ripple: .byte 0,$50,0,0,0,0,4,0, 0,$50,0
clx:    .byte 112,136,56,30
cly:    .byte 64,64,81,96
clp:    .byte $b0,$b1,$b2,$b2
clbit:  .byte 1,2,4,8,16,32
capx:   .byte 88,112,136,160,184,208,232,0
capfade: .byte 11,12,15,1
starcol: .byte 9,11,14,9,9,11,14,15
sptrt:  .byte $43,$47,$4b
pal_lo: .byte <p_day,<p_gold,<p_dusk,<p_night,<p_black
pal_hi: .byte >p_day,>p_gold,>p_dusk,>p_night,>p_black
; palettes per character row: $d021 (sky, water), $d022 (rows 0-8: next sky colour below, for the gradient; then: lit land),
; $d023 (lit land, below: dark land), rows 0-8: character of the sky, below: colour RAM (dark land, below: middle);
; colour of the distant mountains, of the clouds
SOLID   = $f3                 ; empty character of the sky
G0      = $f4                 ; sky: from one colour to the next in four rows
G1      = $f5
G2      = $f6
G3      = $f7                 ; (ends in a line of the second colour)
p_day:  .byte 6,6,6,6,14,14,14,14,3,3,3,3,3, 14,14,14,14,14,14,14,14,14,14,14,14
        .byte 14,14,14,14,3,3,3,3,3,3,3,3,3, 13,13,13,13,13,13,13,13,13,13,13,13
        .byte 13,13,13,13,13,13,13,13,13,13,13,13,13, 9,9,9,9,9,9,9,9,9,9,9,9
        .byte G0,G1,G2,G3,G0,G1,G2,G3,SOLID,5,5,5,5, 5,5,5,5,5,5,5,5,5,5,5,5
        .byte 14,1
p_gold: .byte 4,4,4,4,10,10,10,10,7,7,7,7,7, 7,7,7,7,7,7,7,7,7,7,7,7
        .byte 10,10,10,10,7,7,7,7,7,7,7,7,7, 10,10,10,10,10,10,10,10,10,10,10,10
        .byte 10,10,10,10,10,10,10,10,10,10,10,10,10, 9,9,9,9,9,9,9,9,9,9,9,9
        .byte G0,G1,G2,G3,G0,G1,G2,G3,SOLID,2,2,2,2, 2,2,2,2,2,2,2,2,2,2,2,2
        .byte 10,1
p_dusk: .byte 6,6,6,6,4,4,4,4,10,10,10,10,10, 10,10,10,10,10,10,10,10,10,10,10,10
        .byte 4,4,4,4,10,10,10,10,10,10,10,10,10, 4,4,4,4,4,4,4,4,4,4,4,4
        .byte 4,4,4,4,4,4,4,4,4,4,4,4,4, 6,6,6,6,6,6,6,6,6,6,6,6
        .byte G0,G1,G2,G3,G0,G1,G2,G3,SOLID,6,6,6,6, 2,2,2,2,2,2,2,2,2,2,2,2
        .byte 4,10
p_night:.byte 0,0,0,0,0,0,0,6,6,14,14,14,14, 14,14,14,14,14,14,14,14,14,14,14,14
        .byte 6,6,6,6,6,6,6,14,14,14,14,14,14, 3,3,3,3,3,3,3,3,3,3,3,3
        .byte 3,3,3,3,3,3,3,3,3,3,3,3,3, 0,0,0,0,0,0,0,0,0,0,0,0
        .byte SOLID,SOLID,SOLID,G0,G1,G2,G3,G1,G3,6,6,6,6, 6,6,6,6,6,6,6,6,6,6,6,6
        .byte 6,6
p_black: .fill 102,0
c21:    .fill 25,0              ; the colours in use, same order
c22:    .fill 25,0
c23:    .fill 25,0
crow:   .fill 25,0
text_lo: .byte <txt0,<txt1,<txt2
text_hi: .byte >txt0,>txt1,>txt2
txt0:   .scr "   REAL-TIME LANDSCAPE  "
        .byte $ff
txt1:   .scr "    FLIGHT AT 17 FPS    "
        .byte $ff
txt2:   .scr " HEIGHT DATA: 512 BYTES "
        .byte $ff
d018t:  .byte $00,$10,$20
cbl0:   .byte <comb,<(comb+149),<(comb+298)
cbh0:   .byte >comb,>(comb+149),>(comb+298)
cbl1:   .byte <(comb+447),<(comb+596),<(comb+745)
cbh1:   .byte >(comb+447),>(comb+596),>(comb+745)
patlo:  .rept NS,i
        .byte <(patch+i*PSIZE)
        .endr
pathi:  .rept NS,i
        .byte >(patch+i*PSIZE)
        .endr
gotab_lo: .rept NS,i
        .byte <(chV0+i*SV)
        .endr
gotab_hi: .rept NS,i
        .byte >(chV0+i*SV)
        .endr
; ridge kinds: 0, 21, 42: land 1/3/5 before sky or water; 63: dark before light, 84: light before dark; 128, 149, 170: water before land 1/3/5
pd:     .rept 41,i              ; index = brightness code of an even or odd ray
        .byte i==0 ? $ff : ((i<8 ? i : i>>3)==1 ? 0 : ((i<8 ? i : i>>3)==5 ? 42 : 21))
        .endr
pu      = *-1
        .rept 40,i
        .byte 128+((i+1<8 ? i+1 : (i+1)>>3)==1 ? 0 : ((i+1<8 ? i+1 : (i+1)>>3)==5 ? 42 : 21))
        .endr
dhi:    .rept 20,i              ; depth
        .byte (i>>1)*16
        .endr
tdn:    .rept 20,i              ; how far a shore reaches behind the land, /7
        .byte 32*floor(7*8/(8+i)+0.5)
        .endr
PSIZE   = 132
rise:   .byte 222,83,177,83     ; distance index where a row (multiple of 16, 4, 8 units) has its full height

code_end:
.virtual $6600
tup:    .res 160                ; depth, height -> how far a shore reaches, /7
chtab:  .res 192                ; ridge kind, shape -> character
.assert * <= sprs, "tables"
.endv
.virtual $34c0
vars:
irqt:   .res 1
sch_line: .res 32
sch_vec: .res 32
sch_a:  .res 32
sch_b:  .res 32
sch_c:  .res 32
skx:    .res 8                  ; sprites of the sky
sky:    .res 8
skc:    .res 8
skp:    .res 8
rgx:    .res 8                  ; distant mountains
rgp:    .res 8
starl:  .res 32
starh:  .res 32
.align 256
subq:   .res 256                ; height -> 0,1,2 within the character
sub3:   .res 256                ; the same * 3
sql:    .res 512
sqh:    .res 512
sqnl:   .res 512
sqnh:   .res 512
work:
.endv
.assert work <= $4000, "tables"
.assert code_end <= vars, "code runs into the tables"


; ================================================================ preparation
.include "init.asm"
part_memend = $e600
.assert fmt+$600 <= part_memend, "highest table"
