; TUNNEL - full width texture mapped tunnel, 50 frames per second, single buffered.
; 40x22 multicolour characters = 80x44 samples. Every frame 424 character pairs are looked up in the texture
; (4 samples each) and stored twice: the picture is point symmetric and the lower half uses a second charset
; in which every character is turned by 180 degrees.
; Textures are made of depth profiles, prefiltered for four distances: large steps from white to dark blue, no detail
; smaller than a sample. The third ink of a cell depends on its depth, the second one on the music phrase.
; Samples with a half texel of depth in their position use X, the others Y as scroll position: this gives twice
; the depth resolution for nothing. The pairs are sorted in rings, every ring has its own X/Y: live twisting.
.include "../fw/c64.inc"

LIMIT   = $a000

; ---------------------------------------------------------------- memory
bank    = $4000
charsA  = bank
charsB  = bank+$0800
screen  = bank+$1000
SCR     = screen+40             ; first picture row
sprites = bank+$1400
SPD     = $5600                 ; generated texture mapper (up to $7530)
NTL     = $7534                 ; (6 x 33) target address of the next pair of a bucket
NTH     = NTL+33
NXL     = NTH+33                ; the same for the list of the code addresses
NXH     = NXL+33
CCNL    = NXH+33                ; colour code address of every bucket of the shape under construction
CCNH    = CCNL+33
CC      = $7600                 ; generated colour code, sorted by depth: 6 bytes for each pair
.assert CCNH+33 <= CC, "tables"
TEX     = $8000                 ; 4 shades x 4 shifts x 512 bytes
TW      = $0200                 ; tables of the shape under construction
G       = $0300
V       = $0400                 ; stepped tables, unpacked at the start: depth of the 256 distances in half texels (+48)
atn     = $0500                 ;   angle
sqg     = $0600                 ;   square: depth offset
sqh     = $0640                 ;           angle (complement)
cl      = $0680                 ;   length of the diagonal (-CLO)
CLO     = 80
HU      = $0780                 ; twist history (64 bytes, stored twice)

NP      = 424                   ; character pairs outside the black centre
NRING   = 20
DELS    = 0.4                   ; how much the far end of the tunnel is ahead of the near end
ORD     = $4000-NP*2            ; address of the code of each pair, sorted by depth
TG      = ORD-NP*5              ; new offsets (4 bytes) + registers and shade for each pair
TBL     = TG-NP/2               ; depth bucket of each left hand pair
XC      = TBL-NP/2              ; column*2 and row*2 (from the middle) of the pairs in the order of the code
XJ      = XC-NP/2
TBR     = XJ-NP/2               ; depth bucket of each right hand pair
HA      = (TBR&$ff00)-256       ; (page aligned: speed)
TLO     = HA-256
CNT     = TLO-33                ; pairs in each depth bucket
CCAL    = CNT-66                ; colour code address of every depth bucket (33)
CCAH    = CCAL+33
.assert floor(CCAL/256) == floor((CCAL+65)/256), "page (timing)"
pgt     = CCAL-39               ; page of each texture: + shift (5 23 32 14) + shade
.assert floor(pgt/256) == floor(CCAL/256), "page (timing)"

MEMA    = $40                   ; $d018: screen +$1000, chars +0
MEMB    = $42                   ;                       chars +$0800
SPLIT   = 150                   ; last line of the upper half

; ---------------------------------------------------------------- zero page
* = $20
.virtual
YR:     .res NRING              ; scroll positions for the 20 rings (contiguous with XR)
XR:     .res NRING
; (this order packs best, found by trying; joined: c0 c1, velt..ampt, m1 exact, logb logs hp)
qx0:    .res 1
bg1:    .res 1
sell:   .res 1
c0:     .res 2
c1:     .res 2
pos:    .res 2                  ; depth position in half texels, 8.8 below
m1:
exact:  .res 1                  ; bit 7: straight square
ip:     .res 2
selr:   .res 1
world:  .res 1                  ; 32 * wn: colour table
ready:  .res 1                  ; main -> irq: a shape is waiting
roll:   .res 2
velt:   .res 2                  ; velt..ampt: set by the events
rollv:  .res 2
phasev: .res 2
ampt:   .res 1
it:     .res 3
half:   .res 1
cnt:    .res 2
qx1:    .res 1
busy:   .res 1
morph:  .res 1                  ; 0 or texture number+1
pl:     .res 1
amp:    .res 1
yp:     .res 1
zpdata:
logb    = *-4                   ; (the first four are never used)
        .res 36
logs:   .res 40
hp:     .res 24
hpend:
rb:     .res 1                  ; bucket the colour restore has reached
smax:   .res 1
capn:   .res 1                  ; caption number wanted, drawn
m1b:    .res 1
m3:     .res 1
qy1:    .res 1
left:   .res 2                  ; pairs left
mcnt:   .res 1
mq:     .res 2
pa:     .res 1
run:    .res 1                  ; 0 until the downbeat
ccp:    .res 2
qy0:    .res 1
mql:    .res 2
phase:  .res 2
tgp:    .res 2
shp:    .res 1
posf:   .res 1
m0:     .res 1
mqr:    .res 2                  ; target of the right and the left pair
iq:     .res 2
m2:     .res 1
capd:   .res 1
mp:     .res 2
sweep:  .res 1                  ; 0 none 1 new shape 2 to black
want:   .res 1                  ; a sweep is due
seg_e:  .res 2
vel:    .res 2                  ; 8.8 half texels per frame
opp:    .res 2                  ; sweep: order / target / colour code pointers
mt:     .res 2
zpend:
.endv
.assert zpend <= $100, "zero page"

* = $2000
; ================================================================ interrupts
irq1:   pha
        txa
        pha
        tya
        pha
        lda #249
        sta VIC_RASTER
        lda #<irq2
        sta $fffe
        lda #$ff
        sta VIC_IRQ
        lda #$1f
        ldx #MEMB
        nop
        nop
        nop
        nop
        bit $ea
        stx VIC_MEM             ; lower half: turned characters (between line 150 cycle 56 and line 151 cycle 11)
        sta VIC_CR1
        cli
        lda run
        beq irqx                ; before the downbeat irq2 does the work
        lda busy                ; (never happens: the last frame took too long)
        bne late
        inc busy
r0:     jsr SPD
r1:     jsr colours             ; first of all, before the beam reaches the picture
        jsr fw_tick
r2:     jsr logic
        dec busy
irqx:
        pla
        tay
        pla
        tax
        pla
        rti
late:   jsr fw_tick
        jmp irqx

irq2:   pha                     ; line 249: open the bottom border, upper charset for the next frame
        lda #$17
        sta VIC_CR1
        lda #MEMA
        sta VIC_MEM
        lda bg1
        sta VIC_BG1
        lda bg2
        sta VIC_BG2
        lda #SPLIT
        sta VIC_RASTER
        lda #<irq1
        sta $fffe
        lda #$ff
        sta VIC_IRQ
        lda run
        bne +
        txa
        pha
        tya
        pha
        jsr fw_tick
        lda fw_bfrm             ; before the downbeat: only the light, switched on by a beat
        bne @l
        lda #BLUE
        sta bg1
        sta VIC_BG1
@l:     lda bg1
        beq @m
        jsr glow
@m:     pla
        tay
        pla
        tax
+       pla
        rti
.assert floor(irq1/256) == floor(irq2/256), "irq page"

; ================================================================ tables
; a texture is 16 rows (around) of 16 texels (along); every row is one of a few depth profiles, turned by an offset
texp:   .incbin "data/texp.bin"  ; profiles: inks of the two far sets, then of the middle + the near set
TEXN    = (*-texp)/2
SPIRALP = 4                     ; profile of the spiral (see gen.rs)
texr:   .incbin "data/texr.bin"  ; rows: profile*16 + offset
cols:   .incbin "data/cols.bin"  ; colour of the third ink in each depth bucket, three worlds

capt:   .scr "TEXTURE MAPPED AT 50 FPS"
        .byte $ff
        .scr " 3392 TEXELS ON DISPLAY "
        .byte $ff
        .scr "THE CODE REWRITES ITSELF"
        .byte $ff

; ================================================================ start: second half of the preparation (resident)
init2:  jsr mkshape             ; first shape
        jsr startsweep
        lda #OPENP              ; the first rings are already there on the downbeat
        sta cnt
-       jsr patch
        dec cnt
        bne -
        lda #1                  ; just behind the locked position. (vel = 1 and 1/256, posf = -1/256: the first call of motion
        sta vel                 ; makes vel 1.0 and the position 2.0 out of this. Without the fraction it would try to
        sta vel+1               ; lock on the beat, depending on the frame in which the preparation ends)
        sta velt+1
        dec posf
.assert ((LOCK+28)&31) == 0, "start position"
        jsr drawcap
        lda #252
        ldx #BLACK
        jsr fw_caption
        jsr motion
prepared:
        jsr fw_wait_start
-       bit VIC_CR1             ; (switch between two ticks, even if the preparation was late)
        bpl -
        inc run                 ; the next interrupt at the middle of the screen starts the show
        lda #$ff
        sta VIC_SPREN
; ---------------------------------------------------------------- background: prepare the next shape
main:   lda capn
        cmp capd
        beq +
        lda caplev
        bne +
        jsr drawcap
+       lda ready
        bne @busy
        lda sweep
        bne @busy
        ldx shp
        cpx #NSHAPE
        beq @busy
        jsr mkshape
@busy:  jsr fw_over
        bne main
        lda #$0b
        sta VIC_CR1
        lda #0
        sta VIC_SPREN
        rts

OPENP   = 40
LOCK    = 4                     ; phase of the rings: the brightest part passes the viewer on the beat

drawcap: ldx capn
        stx capd
        lda captl,x
        sta fw_src
        lda #>capt
        sta fw_src+1
        lda #<sprites
        ldx #>sprites
        ldy #0
        jmp fw_sprtext
captl:  .byte <capt,<(capt+25),<(capt+50),<(capt+50) ; (the number goes up after every caption, also after the last one)
; shapes: type (0 round, 1 petals, 2 square), half the number of petals or $80 = straight square, twist (shift, 6 = none)
shapes: .byte 0,0,6             ; round
        .byte 1,2,3             ; four petals, twisted
        .byte 2,$80,6           ; square
        .byte 2,0,3             ; twisted square
        .byte 1,3,3             ; six petals
        .byte 1,4,2             ; eight petals
NSHAPE  = floor((*-shapes)/3)
.assert NSHAPE*3 == *-shapes, "shapes"

evp:    .byte 0
pon:    .byte 0
capon:  .byte 0
; wait until the beam is at line Y or below
waitline:
        bit VIC_CR1
        bmi +
        cpy VIC_RASTER
        bcs waitline
+       rts

; ================================================================ once per frame (interrupt)
logic:  jsr motion
        jsr script
        jsr glow
        lda sweep
        beq +
        jmp dosweep
+       lda morph
        beq +
        jmp domorph
+       rts

; A = 0 while there is time left in this frame (before the beam reaches the middle)
.macro timeleft no
        lda VIC_CR1
        bmi +
        lda VIC_RASTER
        cmp #139
        bcs no
+
.endm

; ---------------------------------------------------------------- movement
motion: lda vel                 ; velocity glides to its target
        clc
        adc posf
        sta posf
        ldx #0
        lda vel+1
        bpl +
        dex
+       adc pos
        sta pos
        txa
        adc pos+1
        sta pos+1
        ; beat accent: a push in the first 8 frames. 24 + 8 half texels = exactly one ring per beat at speed 1 or -1
        ldy vel+1
        ldx fw_bfrm
        cpx #8
        bcc @push
        lda vel                 ; at that speed the rings are locked to the beat: after a change of direction or a
        bne @go                 ; late start they go a bit faster until they fit
        txa
        lsr a
        bcc @go
        txa
        cpy #$80
        bcs +
        eor #$ff
        sec
        adc pos
        ldx #LOCK+9
        bne ++
+       clc
        adc pos
        ldx #LOCK+7
+       stx it
        eor it
        and #31
        beq @go
@push:  tya
        eor velt+1              ; (not while the direction changes)
        bmi @go
        tya
        bmi +
        inc pos                 ; (more than this at once would make thin lines flicker)
        bne @go
        inc pos+1
        bne @go
+       lda pos
        bne +
        dec pos+1
+       dec pos
@go:    lda velt
        sec
        sbc vel
        sta it
        lda velt+1
        sbc vel+1
        ldx #3                  ; (target-vel)/8 with sign
-       cmp #$80
        ror a
        ror it
        dex
        bne -
        tax
        ora it
        bne +
        lda velt                ; arrived
        sta vel
        ldx velt+1              ; (never 0)
        bne ++
+       lda it
        clc
        adc vel
        sta vel
        txa
        adc vel+1
        tax
+       stx vel+1
        ; roll + swing
        lda rollv
        clc
        adc roll
        sta roll
        lda rollv+1
        adc roll+1
        sta roll+1
        lda phasev
        clc
        adc phase
        sta phase
        lda phasev+1
        adc phase+1
        sta phase+1
        lda fw_frame
        and #7
        bne @amp
        lda amp
        cmp ampt
        beq @amp
        bcc +
        dec amp
        dec amp
+       inc amp
@amp:   ldx phase+1
        lda fw_sin,x            ; 0..255 * amp/256
        sta it
        lda amp
        sta it+1
        lda #0
        ldx #8
-       lsr it+1
        bcc +
        clc
        adc it
+       ror a
        dex
        bne -
        clc
        adc roll+1
        asl a
        asl a
        asl a
        asl a
        sta it                  ; 16 * angle
        lda fw_t
        and #63
        tay
        lda it
        sta HU,y
        sta HU+64,y
        ; the twist travels along the tunnel: each ring takes an older value
        lda pos+1
        lsr a
        lda pos
        ror a
        sta yp
        lda #0
        rol a
        sta half                ; half texel: X is one ahead
        ; (all blocks are stored like the first one, this packs well; the start-up code sets the numbers)
ring:
.rept NRING
        lda HU+64,y
        clc
        adc yp
        sta YR
        clc
        adc half
        sta XR
.endr
        rts

; ---------------------------------------------------------------- script: one line of events per beat
script: lda fw_left+1           ; the end: the black centre swallows everything
        bne @go
        lda fw_left
        cmp #ENDLEN
        bcs @go
        lda sweep
        cmp #2
        beq +
        jsr startblack
+       lda #0                  ; the caption goes too
        sta capon
        beq @cap
@go:    ldx evp
        lda fw_beat             ; (one event per frame: catches up after a late start)
        cmp events,x
        bcc @cap
        inx
        ldy #0
-       lda events,x            ; velt, rollv, phasev, ampt
        sta velt,y
        inx
        iny
        cpy #7
        bne -
        lda events,x            ; 1 next shape, 2.. texture, $80 caption in, $40 caption out
        inx
        stx evp
        inc it                  ; (5 cycles: the frames with a new shape or texture take as long as in the first version)
        tay
        cmp #$40
        bcs @tx
        dey
        beq @sh
        sty morph
        lda #0
        sta mcnt
        beq @cap
@sh:    inc.w want
        bne @cap
@tx:    sta capon
        asl a
        bcs @cap
        inc capn
@cap:   lda want
        beq +
        jsr startsweep
+       lda fw_bfrm             ; caption fades one step every 4 frames
        and #3
        bne @x
        ldy caplev
        bit capon
        bpl @out
        cpy #4
        bcs @x
        iny
        bne @set
@out:   dey
        bmi @x
@set:   sty caplev
        ldx capcol,y
        jmp fw_capcol
@x:     rts
capcol: .byte BLACK,DGREY,GREY,LGREY,WHITE

; ---------------------------------------------------------------- colour: light pulses
; X = depth bucket, A = colour
seg:    sta @c+1
        lda CCAL+1,x
        sta seg_e
        cmp CCAL,x
        beq @none
        lda CCAH+1,x
        sta seg_e+1
        lda CCAL,x
        sta @j+1
        lda CCAH,x
        sta @j+2
        ldy #0
        lda #$60                ; plant an rts behind the bucket
        sta (seg_e),y
@c:    lda #0
@j:    jsr $ffff
        lda #$8d
        sta (seg_e),y
@none:  rts

glow:   ldy wn                  ; every music phrase has its own colours: they are spread by the light pulse
        lda fw_beat             ; of the last beat before the phrase
        cmp chgb+1,y
        bcc +
        iny
        sty wn
        lda world
        adc #31                 ; (carry is set)
        sta world
+       ldx bg2t,y
        lda fw_beat
        cmp chgb,y
        bne +
        ldx bg2t-1,y            ; the second ink (half of the picture) follows on the first beat of the phrase
+       stx bg2
        lda fw_bfrm             ; the light at the end of the tunnel
        lsr a
        lsr a
        clc
        adc glowo,y
        tax
        lda glowc,x
        ldx #3
-       sta COLRAM+40+9*40+18,x
        sta COLRAM+40+10*40+18,x
        sta COLRAM+40+11*40+18,x
        sta COLRAM+40+12*40+18,x
        dex
        bpl -
        lda fw_left+1           ; the end: the inks sink into the dark, the light goes out
        bne +
        lda fw_left
        cmp #24
        bcs +
        lsr a
        lsr a
        tax
        lda endc,x
        sta bg2
        lda fw_left
        cmp #3
        bcs +
        lda #0
        ldx #3
-       sta SCR+9*40+18,x
        sta SCR+10*40+18,x
        sta SCR+11*40+18,x
        sta SCR+12*40+18,x
        dex
        bpl -
+       rts
glowc:  .byte 8+WHITE,8+CYAN,8+CYAN,8+PURPLE,8+PURPLE,8+BLUE
        .byte 8+WHITE,8+CYAN,8+CYAN,8+GREEN,8+GREEN,8+BLUE
        .byte 8+WHITE,8+YELLOW,8+YELLOW,8+RED,8+PURPLE,8+BLUE
glowo:  .byte 0,6,12
chgb:   .byte $ff,15,31,$ff     ; beats at which the colours change
bg2t:   .byte LBLUE,CYAN,PINK   ; second ink: ice, lagoon, sunset
pulsec: .byte 8+CYAN,8+WHITE,8+YELLOW
endc:   .byte BLUE,BLUE,BLUE,BLUE,PURPLE,PURPLE,RED
wn:     .byte 0

; colour memory: the light pulse of the beat, or the restored colours behind a sweep
colours: lda sweep
        beq pulse
        jmp restore
pulse:  ldx fw_bfrm
        bne +
        lda #1
        sta pon
+       lda pon
        beq @x
        lda hp,x                ; head: buckets it enters in this frame
        sta it+1
        txa
        beq @x
        lda hp-1,x
        tax
-       cpx it+1
        bcs @tail
        lda #8+WHITE
        cpx #BN
        bcs +
        ldy wn
        lda pulsec,y
+       jsr seg
        inx
        bne -
@tail:  ldx fw_bfrm
        cpx #6
        bcc @x
        lda hp-5,x
        sta it+1
        lda hp-6,x
        tax
-       cpx it+1
        bcs @x
        jsr base
        jsr seg
        inx
        bne -
@x:     rts

base:   txa                     ; colour of bucket X without a pulse
        ora world
        tay
        lda cols,y
        rts
BN      = 22                    ; from here on: near texture set

; ---------------------------------------------------------------- sweeps: the code is rewritten from the centre outwards
startsweep:
        lda ready
        beq @x
        ldx #65
-       lda CCNL,x
        sta CCAL,x
        dex
        bpl -
        lda #<ORD
        sta opp
        lda #>ORD
        sta opp+1
        lda #<TG
        sta tgp
        lda #>TG
        sta tgp+1
        lda #<CC
        sta ccp
        lda #>CC
        sta ccp+1
        lda #<NP
        sta left
        lda #>NP
        sta left+1
        lda #0
        sta rb
        sta want
        sta ready
        sta pon
        lda #1
        sta sweep
@x:     rts

startblack:
        lda #<ORD
        sta opp
        lda #>ORD
        sta opp+1
        lda #<NP
        sta left
        lda #>NP
        sta left+1
        lda #0
        sta pon
        sta morph
        sta smax
        lda #2
        sta sweep
        rts

dosweep:
        cmp #2
        bne @new
        ; ---- to black, faster and faster
        inc smax
        lda smax
        lsr a
        adc #1
        sta it
@b:     lda left
        ora left+1
        beq @bx
        jsr nextp
        ldy #3
-       lda blackop,y
        sta (ip),y
        dey
        bpl -
        dec it
        bne @b
@bx:    rts
        ; ---- new shape
@new:   lda left
        ora left+1
        beq @done
        timeleft @x
        jsr patch
        bne @new               ; (always)
@done:  lda rb
        cmp #32
        bcc @x
        lda #0
        sta sweep
@x:     rts

; restore the colours behind the bright front
restore: cmp #1
        bne @fade
        lda #2
        sta it+2
@c:     ldx rb
        cpx #32
        bcs @cx
        lda left
        ora left+1
        beq @do
        cpx #30
        bcs @cx
        lda ccp
        cmp CCAL+3,x
        lda ccp+1
        sbc CCAH+3,x
        bcc @cx
@do:    jsr base
        jsr seg
        inc rb
        dec it+2
        bne @c
@cx:    rts
@fade:  lda fw_left             ; the end: every 4 frames the third ink of the near walls gets darker
        cmp #28
        bcs @cx
        lsr a
        bcc @cx
        lsr a
        bcc @cx
        tax
        lda endc,x
        ora #8
        sta it
        ldx #BN
-       lda it
        jsr seg
        inx
        cpx #32
        bne -
        rts

nextp:  ldy #0                  ; ip = code address of the next pair
        lda (opp),y
        sta ip
        iny
        lda (opp),y
        sta ip+1
        lda opp
        clc
        adc #2
        sta opp
        bcc +
        inc opp+1
+       lda left
        bne +
        dec left+1
+       dec left
        rts

caplev: .byte 0                 ; (here to keep the addresses of the code)
patch:  jsr nextp
        ldy #4
        lda (tgp),y
        sta it                  ; bits 7-4: register of each sample, 1-0: shade
        and #3
        tax
.rept 4,k
        ldy #k
        lda (tgp),y
        ldy #3*k+1
        sta (ip),y
        dey
        asl it
        .if k == 0
        lda #$b9                ; lda abs,y / abs,x
        bcc +
        lda #$bd
+
        .else
        lda #$19                ; ora
        bcc +
        lda #$1d
+
        .endif
        sta (ip),y
        iny
        iny
        lda pgt+(k==0 ? 5 : k==1 ? 23 : k==2 ? 32 : 14),x ; (made by the start-up code)
        sta (ip),y
.endr
.rept 2,k
        ldy #13+3*k             ; colour RAM address = screen address + $9800
        lda (ip),y
        sta c0+2*k
        ldy #1+3*k
        sta (ccp),y
        ldy #14+3*k
        lda (ip),y
        clc
        adc #$d8-floor(screen/256)
        sta c0+1+2*k
        ldy #2+3*k
        sta (ccp),y
.endr
        lda #8+WHITE
        ldy #0
        sta (c0),y
        sta (c1),y
        lda tgp
        clc
        adc #5
        sta tgp
        bcc +
        inc tgp+1
+       lda ccp
        clc
        adc #6
        sta ccp
        bcc +
        inc ccp+1
+       rts
; (main program: here to keep the addresses of the interrupt code)
; ---- mp = mp + A
addmp:  clc
        adc mp
        sta mp
        bcc +
        inc mp+1
+       rts
sumh:   .byte >TG,>ORD,>CC
sumn:   .byte 5,2,6

; ---------------------------------------------------------------- texture
domorph:
        timeleft @x
        jsr texel
        inc mcnt
        bne domorph
        lda #0
        sta morph
@x:     rts

; write one texel into all 4 shades x 4 shifts x 2 copies. mcnt = number, morph = texture+1
; (all sets are stored with the addresses of set 0, the start-up code corrects them)
.macro put
        lda sh6,x
        sta TEX,y
        sta TEX+$100,y
        txa
        and #3
        sta TEX+$600,y
        sta TEX+$700,y
        lda sh4,x
        sta TEX+$200,y
        sta TEX+$300,y
        lda sh2,x
        sta TEX+$400,y
        sta TEX+$500,y
.endm
texel:  lda morph               ; ring by ring
        asl a
        asl a
        asl a
        asl a
        sta it
        lda mcnt
        lsr a
        lsr a
        lsr a
        lsr a
        sta it+1                ; depth
        lda mcnt
        and #15                 ; around
        tay
        ora it
        tax
        tya
        asl a
        asl a
        asl a
        asl a
        ora it+1
        tay
        lda texr-16,x           ; the row: profile and offset
        and #$f0
        sta it
        lda texr-16,x
        clc
        adc it+1
        and #15
        ora it
        sta it
        tax
        lda texp,x
        sta it+1
        and #15                 ; ink of even samples + 4 * ink of odd samples
        tax
put0 = *
        put
        lda it+1
        lsr a
        lsr a
        lsr a
        lsr a
        tax
put1 = *
        put
        ldx it
        lda texp+TEXN,x
        sta it+1
        and #15
        tax
put2 = *
        put
        lda it+1
        lsr a
        lsr a
        lsr a
        lsr a
        tax
put3 = *
        put
        rts
blackop: .byte $a9,0,$f0,8      ; lda #0 / beq to the store
sh6:    .rept 16,i
        .byte (i&3)<<6
        .endr
sh4:    .rept 16,i              ; (character code: samples 0 2 1 3)
        .byte (i>>2)<<2
        .endr
sh2:    .rept 16,i
        .byte (i>>2)<<4
        .endr

; ---------------------------------------------------------------- the show
; beat, speed, roll speed, swing speed (8.8), swing width, command (a caption or a picture, never both)
.macro ev beat,vel,rol,phs,am,cmd
        .byte beat
        .word vel*256,rol*256,phs*256
        .byte am,cmd
.endm
HOOPS   = 2                     ; textures
SPIRAL  = 3
CHECKS  = 4
PANELS  = 5
SHAPE   = 1
IN      = $80                   ; caption
OUT     = $40
events: ev 1 ,     1,   0,    0,     0, IN
        ev 4 ,     1,   0.08, 1.333,10, SPIRAL
        ev 8 ,     1,   0.15, 1.333,16, SHAPE  ; four petals
        ev 12,     1,   0.2,  2.667,16, HOOPS
        ev 14,     1,   0.2,  2.667,16, OUT
        ev 16,     1,  -0.1,  1.333, 8, SHAPE  ; square
        ev 17,     1,  -0.1,  1.333, 8, IN
        ev 20,     1,  -0.1,  1.333,14, CHECKS
        ev 24,    -1,   0.2,  1.333,20, SHAPE  ; twisted square, backwards
        ev 28,     1,   0.2,  1.333,20, PANELS
        ev 30,     1,   0.2,  1.333,12, OUT
        ev 32,     1,  -0.15, 1.333,12, SHAPE  ; six petals
        ev 33,     1,  -0.15, 1.333,12, IN
        ev 36,     1,  -0.3,  2.667,20, HOOPS
        ev 40,     1,   0.3,  1.333,28, SHAPE  ; eight petals
        ev 43, 1.667,   0.4,  2.667,28, PANELS
        ev 44,   2.2,   0.5,  2.667,28, OUT
        .byte $ff
ENDLEN  = 46

; ================================================================ geometry (main program)
shade:  asl a                   ; Y = bucket -> bits 0-1: texture set
        asl a
        asl a
        asl a
        cpy #BS1
        adc #0
        cpy #BS2
        adc #0
        cpy #BN
        adc #0
        ldy #4
        rts

; ---- advance mp to the next pair in the generated code
walk4:  lda #4
        bne +
walk5:  lda #5
+       jsr addmp
walk:   ldy #0
        lda (mp),y
        cmp #$a6                ; ldx/ldy ring registers
        beq walk4
        cmp #$a0                ; ldy #line / jsr
        beq walk5
        rts

; A = bucket, Y = zero page pointer to set up: enter pair mp in the lists
place:  tax
        lda NTL,x
        sta.w 0,y
        clc
        adc #5
        sta NTL,x
        lda NTH,x
        sta.w 1,y
        adc #0
        sta NTH,x
        lda NXL,x
        sta mt
        clc
        adc #2
        sta NXL,x
        lda NXH,x
        sta mt+1
        adc #0
        sta NXH,x
        ldy #0
        lda mp
        sta (mt),y
        iny
        lda mp+1
        sta (mt),y
        lda #18
        jmp addmp

BS1     = 13                    ; depth buckets where the texture sets 1 and 2 begin
BS2     = 18

; ---- quadrant sample X,Y -> X = pl = distance (logarithmic), A = pa = angle (256 = half a turn)
polar:  lda logs,x
        sec
        sbc logs,y
        bcc @neg
        tay
        lda cl,y
        bit exact
        bpl +
        lda #<(-CLO)
+       clc
        adc logb,x
        tax
        stx pl
        lda atn,y
        sta pa
        rts
@neg:   eor #$ff
        adc #1
        tax
        lda cl,x
        bit exact
        bpl +
        lda #<(-CLO)
+       clc
        adc logb,y
        sta pl
        lda atn,x
        eor #127
        sta pa
        ldx pl
        rts

; ---- X = distance, A = angle -> A = depth bucket after the shape was applied, counted; X = mq
bucket: clc
        adc TW,x
        tay
        txa
        clc
        adc G,y
        lsr a
        lsr a
        lsr a
        tax
        inc CNT,x
        ldx mq
        rts

mkshape:
        lda shp                 ; copy the parameters
        asl a
        adc shp
        tax
        lda shapes,x
        sta m0
        lda shapes+1,x          ; the straight square needs no angle for its depth: straight edges without rounding errors
        sta m1
        lda shapes+2,x
        sta m2
        lda #64                 ; ---- 1. tables
        sta cnt                 ; petal phase
        ldx #0
@t:     lda V,x                 ; depth in whole texels
        sec
        sbc #48
        lsr a
        sta TLO,x
        ldy m2
-       lsr a
        dey
        bne -
        sta TW,x
        txa                     ; angular texel
        asl a
        asl a
        and #$f0
        sta HA,x
        lda #0
        ldy m0
        beq @g
        dey
        bne @sq
        ldy cnt                 ; petals
        tya
        clc
        adc m1
        sta cnt
        lda fw_sin,y
        lsr a
        lsr a
        lsr a
        eor #$ff
        bne @g
@sq:    txa                     ; square
        and #$7f
        cmp #$40
        bcc +
        eor #$7f
+       tay
        lda sqh,y
        bcs +
        eor #$ff
+       asl a
        asl a
        asl a
        asl a
        sta HA,x
        lda sqg,y
        bit exact
        bpl @g
        lda #0
@g:     sta G,x
        inx
        bne @t
        txa                     ; ---- 2. how many pairs are in each depth bucket?
        ldx #32
-       sta CNT,x
        dex
        bpl -
        inx
@b:     stx mq
        lda XC,x
        ldy XJ,x
        tax
        jsr polar               ; innermost sample
        jsr bucket
        sta TBR,x
        lda pa
        eor #$ff
        ldx pl
        jsr bucket
        sta TBL,x
        inx
        cpx #NP/2
        bne @b
        ; ---- running sums: target list, order list and colour code address for every bucket
        lda #<TG                ; (the order list follows the target list, the colour code begins with a page: only the high bytes
        sta mt                  ; have to be set)
        ldx #0
        stx m0
@k:     ldy m0
        lda sumh,y
        sta mt+1
        lda sumn,y
        sta m2
        ldy #0
@s:     lda mt+1
        sta NTH,x
        lda m2
        sta m3
        lda mt
        sta NTL,x
-       clc
        adc CNT,y
        bcc +
        inc mt+1
+       dec m3
        bne -
        sta mt
        inx
        iny
        cpy #33
        bne @s
        txa                     ; (carry is set)
        adc #32
        tax
        inc m0
        cpx #6*33
        bne @k
        ; ---- 3. texture offsets of every sample
        lda #<SPD
        sta mp
        lda #>SPD
        sta mp+1
        ldx #0
@p:     stx cnt
        jsr walk                ; code of the right hand pair (the left one follows)
        ldx cnt
        lda XC,x
        sta qx0
        ora #1
        sta qx1
        ldy XJ,x
        sty qy1
        iny
        sty qy0
        lda TBR,x
        ldy #mqr
        jsr place
        ldx cnt
        lda TBL,x
        ldy #mql
        jsr place
        ; samples: top left/right, bottom left/right of the right hand character, the left one is its mirror image
.macro samp qx,qy,k
        ldx qx
        ldy qy
        jsr polar
        clc                     ; apply the shape: X = depth index, A = texture offset
        adc TW,x
        tay
        txa
        clc
        adc G,y
        tax
        lda HA,y
        clc
        adc TLO,x
        ldy #k
        sta (mqr),y
        lda V,x
        lsr a
        rol selr
        lda pa
        eor #$ff
        ldx pl
        clc
        adc TW,x
        tay
        txa
        clc
        adc G,y
        tax
        lda HA,y
        clc
        adc TLO,x
        ldy #k^1
        sta (mql),y
        lda V,x
        lsr a
        rol sell
.endm
        samp qx0,qy0,0
        samp qx1,qy0,1
        samp qx0,qy1,2
        samp qx1,qy1,3
        ldx cnt                 ; register bits + shade
        ldy TBR,x
        lda selr
        jsr shade
        sta (mqr),y
        ldx cnt
        ldy TBL,x
        lda sell                ; k = 0,1,2,3 -> samples 1,0,3,2
        and #5
        asl a
        sta mt
        lda sell
        lsr a
        and #5
        ora mt
        jsr shade
        sta (mql),y
        ldx cnt
        inx
        cpx #NP/2
        beq +
        jmp @p
+       inc shp
        inc ready               ; main -> interrupt
        rts

bg2:    .byte LBLUE

resident_end:
.assert resident_end <= pgt, "resident part too big"
.assert waitline%256 == $32 && patch%256 == $16 && sh6%256 == $e8, "page crossings of the interrupt code (timing)"

; ================================================================ start-up code, overwritten by the tables of the first shape
part_main:  lda #0
        sta VIC_BORDER
        sta VIC_BG0
        lda #$18
        sta VIC_CR2
        lda #2
        sta CIA2_PRA
        lda #MEMA
        sta VIC_MEM
        lda #0
        ldx #zpend-$20
-       sta $1f,x
        dex
        bne -
-       sta screen,x
        sta screen+$100,x
        sta screen+$200,x
        sta screen+$300,x
        sta sprites,x
        sta sprites+$100,x
        sta HU-$80,x
        inx
        bne -
        ldx #15                 ; rows of the spiral, sprite pointers
-       txa
        ora #SPIRALP*16
        sta texr+16,x
        clc
        adc #(sprites-bank)/64-8-SPIRALP*16
        sta screen+$3f0,x
        dex
        bpl -
        ; ---- zero page tables: differences, from the end
        ldx #hpend-zpdata-1
        lda #32
        sec
-       sbc zpsrc,x
        sta zpdata,x
        dex
        bpl -
        ; ---- stepped tables: one bit for each entry, 1 = one less than the one before
        lda #>V
        sta ip+1
        ldy #0
        ldx #174
@by:    lda steps
        inc @by+1
        sec                     ; (marks the end of the byte)
        rol a
        sta m0
@bit:   bcc +
        dex
+       txa
        sta (ip),y
        iny
        bne +
        inc ip+1
+       asl m0
        bne @bit
        lda @by+1
        cmp #<stepsx
        bne @by
        ; ---- character sets: code = s0 s2 s1 s3, 2 bits each
        ldx #0                  ; (low byte of ip is 0)
        lda #>charsA
        sta ip+1
        lda #>charsB
        sta iq+1
@ch:    txa
        lsr a
        lsr a
        jsr hchar               ; s0 s1
        txa
        jsr hchar               ; s2 s3
        inx
        bne @ch
        ldx #3                  ; light in the centre: characters of the upper half, turned ones below
-       lda glow0,x
        sta SCR+9*40+18,x
        lda glow1,x
        sta SCR+10*40+18,x
        txa
        eor #3
        tay
        lda glow0,x
        sta SCR+12*40+18,y
        lda glow1,x
        sta SCR+11*40+18,y
        lda #0                  ; (unlit: the colour memory holds anything)
        sta COLRAM+40+9*40+18,x
        sta COLRAM+40+10*40+18,x
        sta COLRAM+40+11*40+18,x
        sta COLRAM+40+12*40+18,x
        dex
        bpl -
        lda #<irq2              ; from now on our own interrupts: the light is visible
        sei
        sta $fffe
        lda #249
        sta VIC_RASTER
        lda #>irq2
        sta $ffff
        cli
        ; ---- the texture mapper, sorted by groups of rows and rings
        lda #>SPD               ; (ip = end of the first set: low byte 0; m0 and m1b are 0)
        sta ip+1
@grp:   lda #0                  ; (group m0 = 0 at first)
        sta m1                  ; ring
        lda #8
        sta mt                  ; (k+1)^2 / 2, rounded up
@ring:  lda #1
        sta m2                  ; registers not loaded yet
        ldx m0
        lda gfirst,x
        tax                     ; row
@row:   lda colno,x
        cmp #20
        bcs @rowx
        lda nhalf,x
        cmp mt
        bcs @rowx
        lsr m2
        bcc +
        jsr emload
+       ldy m1b                 ; remember the position of this pair
        lda colno,x
        asl a
        sta XC,y
        txa
        asl a
        sta XJ,y
        inc m1b
        lda #20                 ; (carry is clear)
        adc colno,x
        jsr empair
        lda #19
        sec
        sbc colno,x
        jsr empair
        inc colno,x             ; next column, n/2 += c
        lda colno,x
        clc
        adc nhalf,x
        sta nhalf,x
        bcc @row                ; (too large only behind the last column)
@rowx:  inx
        txa
        ldy m0
        cmp gfirst+1,y
        bne @row
        ; next ring: (k+2)^2 = (k+1)^2 + 2k+3,  k = m1+3
        lda m1
        ora #1
        adc #3                  ; (carry is set)
        adc mt
        bcc +
        lda #$ff
+       sta mt
        inc m1
        lda m1
        cmp #NRING
        bne @ring
        inc m0
        ldx m0
        cpx #5
        beq @end
        ldy #0
        lda #$a0                ; wait until the beam has passed these rows
        sta (ip),y
        iny
        lda gline-1,x
        sta (ip),y
        iny
        lda #$20
        sta (ip),y
        iny
        lda #<waitline
        sta (ip),y
        iny
        lda #>waitline
        sta (ip),y
        lda #5
        jsr addip
        jmp @grp
@end:   ldy #0
        lda #$60
        sta (ip),y
        ; ---- colour code: all bytes are sta, the addresses follow with the first shape
        iny
        ldx #11
        lda #$8d
-       sta (ip),y
        iny
        bne -
        inc ip+1
        dex
        bne -
        ; ---- addresses in the code for one texel: every third byte with bit 7 set belongs to the texture
        ldx #35
.assert * > CCAL, "start-up code overwrites itself"
-       lda put0,x
        bpl +
        sta pgt,x
        clc
        adc #8
        sta put1,x
        sta pgt+1,x
        adc #8
        sta put2,x
        sta pgt+2,x
        adc #8
        sta put3,x
        sta pgt+3,x
+       dex
        dex
        dex
        bpl -
        ; ---- the numbers of the rings
        ldy #0
        ldx #0
-       lda ringo,y
        sta ring+1,x
        tya
        clc
        adc #YR
        sta ring+7,x
        adc #NRING
        sta ring+12,x
        txa
        adc #13
        tax
        iny
        cpy #NRING
        bne -
        ; ---- the first texture: the chequers show at once that this is a tube
        lda #CHECKS-1
        sta morph
-       jsr texel
        inc mcnt
        bne -
        lda #0
        sta morph
        jmp init2

; 4 lines of a character (ip) and of the turned one, in the second set and in its other half. A = bits 5-4 and 1-0: two samples
hchar:  and #$33
        sta c0
        asl a
        asl a
        ora c0                  ; all pixels are double
        sta c0
        asl a                   ; turned: nibbles swapped
        adc #$80
        rol a
        asl a
        adc #$80
        rol a
        sta c1
        lda ip
        eor #4
        sta iq
        ldy #3
-       lda c0
        sta (ip),y
        lda c1
        sta (iq),y
        dey
        bpl -
        lda ip
        clc
        adc #4
        sta ip
        bcc +
        inc ip+1
        inc iq+1
+       rts

emload: ldy #0
        lda #$a6
        sta (ip),y
        iny
        lda #XR
        clc
        adc m1
        sta (ip),y
        iny
        lda #$a4
        sta (ip),y
        iny
        lda #YR
        clc
        adc m1
        sta (ip),y
        lda #4
addip:  clc
        adc ip
        sta ip
        bcc +
        inc ip+1
+       rts
; pair at column A in row X (0 = next to the middle)
empair: clc
        adc rowlo,x
        sta c0
        ldy #13
        sta (ip),y
        lda rowhi,x
        adc #0
        sta c0+1
        iny
        sta (ip),y
        ldy #16                 ; the opposite character
        lda #<(2*SCR+879)
        sec
        sbc c0
        sta (ip),y
        iny
        lda #>(2*SCR+879)
        sbc c0+1
        sta (ip),y
        ldy #12
        lda #$8d
        sta (ip),y
        ldy #15
        sta (ip),y
        ldy #3
-       lda blackop,y           ; black
        sta (ip),y
        dey
        bpl -
        lda #18
        bne addip

steps:  .incbin "data/steps.bin"
stepsx:
.assert floor(steps/256) == floor(stepsx/256), "steps"
zpsrc:  .incbin "data/zp.bin"
rowhi:  .rept 11,j
        .byte >(SCR+(10-j)*40)
        .endr
gfirst: .byte 0,1,3,5,8,11
ringo:  .rept NRING,k           ; the twist travels along the tunnel: each ring takes an older value
        .byte <(HU+64-floor((129-900/(2*k+7))*DELS))
        .endr
nhalf:  .byte 6,7,6,6,10,15,21,28,36,45,55 ; n/2, n = c(c+1) + j(j+1)
glow0:  .byte %00010100,%00010101,%01010001,%01000001
glow1:  .byte %00010101,%01111111,%11110111,%01010001
colno:  .byte 3,3,2,0,0,0,0,0,0,0,0 ; next column of every row (without the hole)
rowlo:  .rept 11,j
        .byte <(SCR+(10-j)*40)
        .endr
gline:  .byte SPLIT+1+16+1,SPLIT+1+32+1,SPLIT+1+56+1,SPLIT+1+80+1
.assert * <= XJ, "init code"

part_memend = $a000
.assert part_memend <= LIMIT, "memory limit"
.print "free ",pgt-resident_end
