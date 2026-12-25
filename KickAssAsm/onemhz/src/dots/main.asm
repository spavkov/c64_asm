; "dots": 384 single dots at 50 frames per second - 255 dots of a rotating body and 129 reflections in the sea -
; and up to 112 more plots that make the big dots of a body two lines high while it is complete.
;
; How it works
;  - A dot sits on one of 12 circular orbits around the vertical axis, seen slightly from above. For every orbit
;    there are tables (built at start) that give, per angle, the byte inside the character row and the bit.
;  - Every dot owns 15 bytes of generated code. The page of its character row is not looked up but fixed in that
;    code. When a dot crosses into another row an event patches it; the events wait in a time wheel (one linked
;    list per frame), so a frame only pays for the few dots that really change their row.
;  - A reflection is the same dot read backwards in time from the same tables, in the mirrored row.
;  - Between two bodies every dot flies on its own: it leaves its orbit, moves in 8.8 bit steps and lands exactly
;    where its new orbit is at that moment (the landing points are worked out in spare time before).
;  - One buffer: erase + plot run behind the beam (sky part first, sea part after the beam has left the sea). The
;    exchange of flights comes last; when it runs over the end of the frame, the next picture just starts a bit later
;    (it has more than 100 lines to spare) and the small decorations are left out once.
;    The erase list also paints the horizon, its cycles are counted.
;  - The moon and the light on the water are characters that no dot can reach; the water glitters in the colour RAM.
;  - The light in the sky is a row of six wide sprites behind the characters. Twice one of their rows covers everything:
;    there $d021 takes over their colour and they get the next one (irq_glow). Below the glow the characters are in
;    front, so the mountains are characters too: cells that no dot ever reaches (a dot that lands leaves the address in
;    its erase list alone until it is drawn, that is why "landing" and "trow" put a harmless one there).
;  - A seventh sprite is the light around the moon. From line 243 on the same sprites are the caption.
;  - The horizon is 15 coloured lines (179-193) painted by the erase list itself.
;  - A picture has to be drawn before irq_sea comes at line 177. With the music the latest one is done at line 175.
;    The silent stand-in player takes more time: there the dots fall behind during the first change of the body.
;  - Planet and heart are symmetric: only one quarter of their dots is stored.
;  - Galaxy and planet show all 129 reflections, the heart 97: its upper dots are so high that their reflections would lie
;    below the picture.
;  - Time: display from the downbeat on; the planet is complete at bar 4 and the heart at bar 8, on the first beat of a
;    phrase (or later: a change starts 24 frames after everything is ready at the earliest). The way out starts when
;    fw_left = EXIT and is black after 45 frames.
.include "../fw/c64.inc"

NM      = 255                   ; dots of the body
NW      = 129                   ; reflections (of the lowest dots)
WO      = NM-NW                 ; reflection k belongs to dot k+WO
T0      = 70                    ; dots T0 ... T0+NT-1 can be two lines high
NT      = 112
NC      = 12                    ; orbits
FP      = 18                    ; dots in flight (multiple of 3: two body dots, one reflection)
FD      = FP/2                  ; flight time in frames: two flights are exchanged in every frame
SEQ     = NW+FP/3               ; a morph takes 3/2*SEQ frames = 202

SLOT    = 15                    ; bytes of code per dot
FLEN    = 55                    ; bytes of code per flight
BIG     = 18                    ; bytes of code per second line

canvas  = $4000                 ; one page per character row: 16 rows sky, 8 rows sea, 2 rows hidden
sprites = canvas+26*256         ; $5a00
screen  = $5c00
slotm   = $6000                 ; code of the dots
slotw   = slotm+$f00
SO      = >(slotw-slotm)
low7    = slotw+NW*SLOT+1       ; erase lists
orbits  = $8000                 ; per orbit: 2 pages byte offset, 2 pages bit
tslots  = orbits+NC*$400        ; $b000: code of the second lines

HIDDEN  = (>canvas)+25          ; a page nobody sees

cs0     = $70                   ; $d018: screen $5c00, characters $4000/$4800/$5000
cs1     = $72
cs2     = $74
capcs   = $64                   ; the same with the sprite pointers of the caption (screen $5800)
halospr = $7f00                 ; light around the moon: one sprite
glowspr = $7f40                 ; sky glow: three sprites (the last byte, $7fff, is 0: it is seen in the open border)
GY      = 136                   ; they start in the line after this one

; (tables for body and reflections have the same low bytes: that packs better)
headm   = $0200                 ; time wheel: first dot of every frame ($ff = none)
headw   = $0300
nextw   = $0400                 ; next dot of the same frame
f_on    = nextw+NW              ; flights
f_k     = f_on+FP
f_cl    = f_k+FP
f_ch    = f_cl+FP
evend   = f_ch+FP               ; end of the stretches of an orbit
evm     = $0500                 ; stretch of the orbit a dot is in
evw     = $0600
evpage  = evw+NW                ; orbit page of a stretch
nextm   = $0700
        .assert evend+NC <= evm, "page 4"

FZ      = $100-4*FP             ; zero page: x,y (8.8) of the flights

.virtual $20
rot:    .res 1                  ; angle for the body, and its negative for the reflections
nrot:   .res 1
spd:    .res 1                  ; turning speed in 1/256, 0 = full
acc:    .res 1
step:   .res 1                  ; the body turns in this frame
spin:   .res 1                  ; 1 speed up, 2 slow down
p:      .res 2
q:      .res 2
ep:     .res 2
pp:     .res 2                  ; plot pointer
fp:     .res 2
kk:     .res 1
t1:     .res 1
t2:     .res 1
x0:     .res 1
y0:     .res 1
ent:    .res 1                  ; next flight to be exchanged, its type (0,1 body, 2 reflection) and number
type:   .res 1
seqi:   .res 1
enx:    .res 1
birth:  .res 1                  ; 1: the first body appears
morph:  .res 1                  ; 1: dots are flying
armed:  .res 1                  ; start the morph when rot = mstart
mstart: .res 1
busy:   .res 1                  ; pictures to do: more than one = late
tn:     .res 1                  ; second lines: number in use, wanted, first dot without
tgoal:  .res 1
tend:   .res 1
treq:   .res 1                  ; switch them on with the next beat
beats:  .res 1                  ; they come and go with the beat
glow1:  .res 1                  ; horizon
halo:   .res 1                  ; sprites that are on in the upper half: with or without the light around the moon
gphase: .res 1                  ; which part of the sky glow comes next
capon:  .res 1                  ; the sprites were used for the caption
glev:                           ; colours for this light level: sprites, background, water
gs:     .res 3
gb:     .res 2
glowb:  .res 1
glow2:  .res 1
glow3:  .res 1
glev_end:
rphase: .res 1
caplev: .res 1
slev:   .res 1                  ; light of moon and horizon: 0 dark ... 3
sgoal:  .res 1                  ; it rises to this; 0: the end has begun
gp:     .res 2                  ; glitter
gc:     .res 1
m1:     .res 1                  ; from here on: main thread only
m2:     .res 1
m3:     .res 1
m4:     .res 1
m5:     .res 1
m6:     .res 1
mp:     .res 2
mq:     .res 2
mk:     .res 1
mt:     .res 1
mi:     .res 1                  ; (landing points of all triples < mi are ready)
m7:     .res 1
mx:     .res 1
body:   .res 1
pr:     .res 1
c0:     .res 1
c1:     .res 1
c2:     .res 1
c3:     .res 1
tp:     .res 16                 ; (preparation) pointers to the pages of an orbit
zpend:
.endv
.assert zpend <= FZ, "zp"

* = $2000
part_main:
        jsr setup
        lda #<hook              ; (from here on: the display must come on with the downbeat)
        ldx #>hook
        jsr fw_sethook
        lda #TURN0
        jsr get_body            ; the first body
-       jsr paint_row
        lda pr
        cmp #24
        bne -
        jsr landing_points      ; its dots appear as soon as they are worked out and the downbeat is there
        bcs @out
@next:  inc body
        ; wait until all dots are in place and the body turns at full speed
-       jsr leaving
        bcs @out
        lda birth
        ora morph
        ora spd
        bne -
        inc treq                ; big dots with the next beat
        ldx body
        cpx #3
        beq @finale
-       ldy rot                 ; turned so that its front is seen when fw_t is a multiple of 256: bar 8
        lda fw_t
        cpy rot
        bne -
        sec
        sbc rot
        jsr get_body            ; (over places that the last body does not need any more)
        ; when does the change start: so that it is complete on the first beat of a phrase, or a bit later if this
        ; scene is late
@time:  ldx rot
        ldy body
        lda startl-1,y
        sec
        sbc fw_t
        sta m1                  ; frames until then
        lda starth-1,y
        sbc fw_t+1
        bcc @soon
        lda m1
        cmp #24
        bcs +
@soon:  lda #24
+       cpx rot                 ; (the body has turned in between)
        bne @time
        clc
        adc rot
        sta mstart
        clc
        adc #FD
        sta mx
        inc armed               ; (the landing points are worked out several times faster than they are used)
        jsr landing_points
@out:   bcs @fade
        ; the new colours come down row by row while the dots fly
        lda #0
        sta pr
@sweep: jsr leaving
        bcs @fade
        lda armed
        bne @sweep
        lda pr
        asl a
        asl a
        adc pr
        adc #8
        cmp seqi
        bcc +
        lda morph
        bne @sweep
+       jsr paint_row
        lda pr
        cmp #24
        bne @sweep
        beq @next

@finale: stx beats              ; the heart beats. It faces the viewer when it is complete, makes half a turn ...
-       jsr leaving
        bcs @fade
        lda fw_t+1              ; (in this order: it may change in between)
        cmp #>SLOW
        bcc -
        lda fw_t
        cmp #<SLOW
        bcc -
        lda #2                  ; ... and gets slower to face him again
        sta spin
-       jsr leaving
        bcc -

        ; the end: darkness closes in from above and from below (20 steps in 30 frames: every row of characters gets
        ; light blue, blue, black), the horizon goes out last
@fade:  lda #$3f
        sta halo
        lda #0
        sta sgoal               ; (nobody else changes colours now)
        sta m6
@step:  lda m6
        sta m5
        ldx #2
@k:     lda m5                  ; row of the sky
        cmp #16
        bcs @skip
        jsr wipe
        lda m5
        lsr a
        bcc @skip
        eor #23                 ; row of the sea
        jsr wipe
@skip:  dec m5
        dec m5
        dex
        bpl @k
        jsr fw_wait_frame
        lda m6
        lsr a
        bcc +
        jsr fw_wait_frame
+       inc m6
        lda m6
        cmp #20
        bne @step
        lda #$60                ; no more dots: they would be black spots in the glow
        sta slotm
        sta slotw
        sta tslots
        sta flym
        sta flyw
        jsr fw_wait_frame       ; (the light changes below the picture)
@off:   lsr slev                ; 3, 1, 0
        jsr setlev
        ldx #5
-       jsr fw_wait_frame
        dex
        bne -
        lda slev
        bne @off
        sta VIC_SPREN
-       jsr fw_over
        bne -
        rts

leaving:                        ; C=1: time to go
        lda #0
        cmp fw_left+1
        bcc +
        lda #EXIT
        cmp fw_left
+       rts
EXIT    = 56
TURNT   = 52                    ; the first body starts to turn at this time
CAPEND  = 208                   ; the caption goes: soon some reflections of the next body lie below the picture
TURN0   = -5                    ; (any angle will do for the first body)
SLOW    = 843


; ================================================================ interrupts
hook:   lda #20
        sta VIC_RASTER
        lda #<irq_top
        sta $fffe
        lda #>irq_top
        sta $ffff
        lda #$08
        sta VIC_CR2
        lda fw_t
        asl a
        sta rphase
        ldx fw_t+1
        bmi @dark               ; not yet
        ldx #$1b                ; display on (from the downbeat)
        stx VIC_CR1
        stx fw_cr1
        ; light level
        and #7
        bne +
        lda slev
        cmp sgoal
        bcs +
        inc slev
        jsr setlev
        ldx slev                ; the moon and the snow (here: below the picture)
        lda capcol,x
        ldy #5
-       sta COLRAM+11*40,y
        sta COLRAM+12*40,y
        sta COLRAM+12*40+34,y
        dey
        bpl -
        ldy #3
-       sta COLRAM+1*40+35,y
        sta COLRAM+2*40+35,y
        sta COLRAM+3*40+35,y
        sta COLRAM+4*40+35,y
        dey
        bpl -

+       ; speed
        lda spin
        beq @spun
        lsr a
        lda spd
        bcc @slow
        adc #31                 ; (+32)
        bcc @spd
        lsr a                   ; 1: full speed
        bcs @stop
@slow:  sbc #3                  ; (-4)
        cmp #72
        bcs @spd
@stop:  ldx #0
        stx spin
@spd:   sta spd
@spun:  ; second lines: start with a beat
        lda fw_bfrm
        bne +
        lsr treq
        bcc +
        ldx body                ; (body is one ahead)
        lda bigs-1,x
        sta tgoal
+
@dark:  rts

; moon, stars, water, horizon and caption: a frame that is late leaves them out
deco:   ldy glowb               ; the horizon answers the beat
        beq +
        lda fw_bfrm
        cmp #6
        bcs +
        ldy #YELLOW
+       sty glow1
        lda sgoal
        beq @cap                ; the end
        ; two cells of the glittering water
        jsr glitter
        jsr glitter
        ; one star per frame changes its light
        lda fw_t
        and #15
        tay
        lda starl,y
        sta p
        lda starh,y
        sta p+1
        ldy #0
        jsr fw_rnd
        and #7
        tax
        lda glit,x
        sta (p),y
        ; caption: one step every 8 frames
@cap:   lda fw_t
        and #7
        bne @r
        ldx caplev
        lda fw_t
        cmp #<CAPEND
        lda fw_t+1
        sbc #>CAPEND
        bcs @dn
@up:    cpx #5
        beq @r
        lda seqi                ; not before all dots are there
        cmp #NW
        bcc @r
        inx
        bne @c
@dn:    dex
        bpl @c
@r:     rts
@c:     stx caplev
        rts
; the colours that belong to light level slev
setlev: lda slev
        asl a
        asl a
        asl a
        ora #glev_end-glev-1
        tay
        ldx #glev_end-glev-1
-       lda glowt,y
        sta glev,x
        dey
        dex
        bpl -
        rts
; sprites 0-6: colour A
sprcol: .rept 7,i
        sta VIC_SCOL+i
        .endr
        rts

glitter: ldy gc
        jsr fw_rnd
        and #7
        tax
        lda glit,x
        sta (gp),y
        iny
        cpy #4
        bne @r
        lda gp
        clc
        adc #40
        sta gp
        bcc +
        inc gp+1
+       cmp #<(COLRAM+24*40+35)
        bne +
        lda #<(COLRAM+17*40+35)
        sta gp
        lda #>(COLRAM+17*40+35)
        sta gp+1
+       ldy #0
@r:     sty gc
        rts

irq_top:                        ; line 20: the caption is over
        pha
        lda #cs0
        sta VIC_MEM
        lda halo                ; (the light around the moon goes off in line 114: line 309 would start it again)
        sta VIC_SPREN
        lda gs
        jsr sprcol
        lda capon               ; the sprites are needed for the sky again
        beq @same
        lda #0
        sta capon
        lda #GY
        jsr spry
        lda #40
        sta VIC_SPR+6
        lda #88
        sta VIC_SPR+8
        lda #24
        sta VIC_SPR+10
        lda #$60
        sta VIC_XMSB
        lda #$7f
        sta VIC_SPRYE
        sta VIC_SPRXE
@same:  lda #114
        sta VIC_RASTER
        lda #<irq_mid
        sta $fffe
        lda #>irq_mid
        bne irq_out             ; (always)

irq_mid:
        pha
        jsr wait24
        jsr wait12
        lda #cs1
        sta VIC_MEM
        lda #$3f
        sta VIC_SPREN
        lda #0
        sta gphase
        lda #GY+22
        sta VIC_RASTER
        lda #<irq_glow
        sta $fffe
        lda #>irq_glow
irq_out:
        sta $ffff
        lda #$ff
        sta VIC_IRQ
        pla
        rti
wait24: jsr wait12
wait12: rts

; the sky glow: twice there is a row of the sprites that covers everything and then one that is empty. In the first one
; the background gets the colour of the sprites, in the second one the sprites get a new colour. (Row = 2 lines)
irq_glow:
        pha                     ; line 158 or 168
        txa
        pha
        ldx gphase
        lda gb,x
        sta VIC_BG0
        lda @ras,x
        sta VIC_RASTER          ; (now the sprites stop the processor until the next line)
        inc gphase
        dex
        bne +
        lda #<irq_sea
        sta $fffe
        lda #>irq_sea
        sta $ffff
+       lda gs+2,x
        jsr sprcol
        lda #$ff
        sta VIC_IRQ
        pla
        tax
        pla
        rti
@ras:   .byte GY+32,177

irq_sea:
        pha                     ; line 177
        txa
        pha
        tya
        pha
        ldx #<irq_rip
        stx $fffe
        ldx #>irq_rip
        stx $ffff
        ldy #195
        sty VIC_RASTER
        lda #$ff
        sta VIC_IRQ
        cli
        ldx glow1
        ldy glow2
        jsr wait24
        jsr wait12
        lda #cs2
        jsr erasem              ; first the horizon, then clear all body dots
        ldy caplev
        beq +
        sty capon               ; the caption borrows the sprites of the sky
        lda capcol,y
        jsr sprcol
        lda #252
        jsr spry
        lda #112
        sta VIC_SPR+6
        lda #160
        sta VIC_SPR+8
        lda #208
        sta VIC_SPR+10
        lda #0
        sta VIC_XMSB
        sta VIC_SPRYE
        sta VIC_SPRXE
+
        inc busy                ; pictures to do
        lda busy
        cmp #2
        bcs @x                  ; the last one is still in work: this one follows right after it
-       jsr render
        lda busy
        lsr a
        bne +
        jsr deco                ; in time: the small things too
+       dec busy                ; (no sei here: that could delay the horizon)
        bne -
@x:     pla
        tay
        pla
        tax
        pla
        rti

irq_rip:                        ; ripples: another side shift for every row of the sea
        pha
        lda rphase
        clc
        adc #37
        sta rphase
        sta @w+1
@w:     lda fw_sin
        rol a
        rol a
        rol a
        and #3
        ora #8
        sta VIC_CR2
        lda VIC_RASTER
        ora #7
        clc
        adc #4
        cmp #243
        bcc +
        lda #capcs
        sta VIC_MEM
        lda #<fw_irq
        sta $fffe
        lda #>fw_irq
        sta $ffff
        lda #249
+       sta VIC_RASTER
        lda #$ff
        sta VIC_IRQ
        pla
        rti

; ================================================================ one frame
.macro events hd,nx,ev,st,sofs,x
        ldy x
        ldx hd,y
        cpx #$ff
        beq @done
        lda #$ff
        sta hd,y
@next:  lda nx,x                ; (carry is clear here)
        sta enx
        lda slotlo,x
        sta p
        lda slothi,x
        .if sofs != 0
        adc #sofs
        .endif
        sta p+1
        ldy #4                  ; its entry in the erase list
        lda (p),y
        sta ep
        iny
        lda (p),y
        sta ep+1
        ldy ev,x
        lda st+NS,y            ; row change when this stretch ends
        ldy #11
        adc (p),y
        sta (p),y
        ldy #14
        sta (p),y
        ldy #1
        sta (ep),y
        .if sofs == 0
        cpx #T0                 ; the second line too
        bcc @one
        cpx tend
        bcs @one
        sta t1
        jsr tptr
        jsr trow
@one:
        .endif
        ldy ev,x
        lda st,y                ; the stretch that follows
        sta ev,x
        tay
        lda st+2*NS,y           ; the angle where that one ends
        ldy #1
        sec
        sbc (p),y
        tay                     ; the frame of the next event
        lda hd,y
        sta nx,x
        txa
        sta hd,y
        ldx enx
        cpx #$ff
        bne @next
@done:

.endm

render: lda tn                  ; (the second lines of the last frame)
        beq +
        lda #0
        jsr terase
+       ldy #0
        lda spd
        beq @full
        clc
        adc acc
        sta acc
        bcc @still
@full:  inc rot
        dec nrot
        iny
@still: sty step
        tya
        beq pt
pa:     events headm,nextm,evm,stm,0,rot
pt:     lda tn
        beq pb
        cmp tgoal
        bcc +
        beq +
        sbc #16                 ; fewer second lines
        bcs *+4
        lda #0
        sta tn
        jsr tset
+       lda tn
        beq pb
        lda beats
        beq +
        lda fw_bfrm
        cmp #13
        bcs pb
+       ldx rot
        jsr tslots
pb:     lda morph
        beq +
        clc
        jsr flym
+       ldx rot
        clc
        jsr slotm
pc:     ; ---- the beam has left the sea long ago
        lda #0
        jsr erasew
        lda step
        beq pd
        events headw,nextw,evw,stw,SO,nrot
pd:     lda morph
        beq +
        clc
        jsr flyw
+       ldx nrot
        clc
        jsr slotw
wd:     ; ---- the picture is complete; now prepare the next one
        lda tn
        cmp tgoal
        bcs +
        jsr tgrow
+
        lda birth
        beq +
        jsr appear
+       lda morph
        bne flying
        lda armed
        beq rdone
        lda mstart
        sec
        sbc rot
        beq @start
        cmp #12
        bcs rdone
        lda #0                  ; soon: back to single lines
        sta tgoal
        beq rdone
@start: ldx mi                  ; the landing points are far behind (only if this scene started late):
        cpx #64                 ; wait for them with the body standing still
        bcs +
        sta acc
        lda #1
        sta spd
rdone:  rts
+       sta spd
        sta armed
        sta seqi                ; (type is 0 again, ent a multiple of 3)
        inc morph
flying: jsr exchange
        lda morph
        beq rdone
        ; and the second one:

; ================================================================ flights
; Two flights are exchanged in every frame: the dot lands, and the next one starts in its place. The types take
; turns: body dot (0-126), body dot (127-254), reflection (128-0).
exchange:
        ldx ent
        lda f_on,x
        beq @go
        lda #0
        sta f_on,x
        lda f_cl,x
        sta fp
        lda f_ch,x
        sta fp+1
        ldy #0
        lda #$90                ; flight code off (bcc over it)
        sta (fp),y
        lda f_k,x
        tax
        jsr land
@go:    ldx #0
        jsr dotnr
        bcs @n
        tax
        jsr launch
@n:     ldx ent
        inx
        cpx #FP
        bcc +
        ldx #0
+       stx ent
        ldx #0
        jsr nextd
        lda seqi
        cmp #SEQ
        bne +
mdone:  dec morph
+       rts

; the types and numbers of the dots in turn: X = 0: (type, seqi), X = MT: (mt, mi)
; A = number of the dot, C=1: there is none
dotnr:  lda seqi,x
        ldy type,x
        beq @a
        dey
        beq @b
        sec                     ; reflection: 128-seqi
        sbc #NW
        eor #$ff
        rts
@b:     cmp #128
        bcs @r
        adc #127
@r:     rts
@a:     cmp #127
        rts
; the next one, C=1: type 0 again
nextd:  inc type,x
        lda type,x
        cmp #3
        bcc @r
        lda #0
        sta type,x
        inc seqi,x
@r:     rts
MT      = mt-type
        .assert seqi-type == mi-mt, "dotnr"

; ================================================================ second lines
; X = dot (number tn): q = code of its second line
tptn:   lda tn
        clc
        adc #T0
        sta tend
        tax
tptr:   lda tlo-T0,x
        sta q
        lda thi-T0,x
        sta q+1
        rts
; row page t1 into the code at q and its erase list entry
trow:   ldy #7
        lda (q),y
        sta ep
        iny
        lda (q),y
        sta ep+1
        lda t1
        ldy #14
        sta (q),y
        ldy #17
        sta (q),y
        ldy #1
        sta (ep),y
        dey
        asl a                   ; (until the line is drawn: any place in this row that is not a mountain)
        sta (ep),y
        rts
; some more
tgrow:  lda #4
        sta t2
@l:     jsr tptn
        lda slotlo,x
        sta p
        lda slothi,x
        sta p+1
        ldy #0
        lda #$bd                ; lda offset,x eor #1 tay sty erase  lda bit,x ora row,y sta row,y
        sta (q),y
        iny
        lda (p),y
        sta (q),y
        ldy #10
        sta (q),y
        ldy #2
        lda (p),y
        sta (q),y
        ldy #11
        ora #2
        sta (q),y
        lda (p),y
        sta t1
        jsr trow
        inc tn
        lda tn
        cmp tgoal
        beq tset
        dec t2
        bne @l
tset:   jsr tptn                ; tn of them are in use now
        ldy #0
        lda #$60                ; the list ends here
        sta (q),y
        rts

; ================================================================ the first body: its dots appear on their orbits
appear: lda fw_t+1
        bmi @r
        lda #6*3
        sta t2
@l:     lda seqi
        cmp #NW
        beq @all
        cmp mi                  ; worked out already?
        bcs @r
        ldx #0
        jsr dotnr
        bcs +
        tax
        jsr land
+       ldx #0
        jsr nextd
        dec t2
        bne @l
@r:     rts
@all:   lda fw_t                ; complete; it always starts to turn in the same frame
        cmp #TURNT
        bcc @r
        dec birth
        inc spin
        rts

; X = dot: put it on its new orbit
.macro landing hd,nx,ev,st,sofs,o,tv
        lda slotlo,x
        sta p
        lda slothi,x
        clc
        adc #sofs
        sta p+1
        ldy #4
        lda (p),y
        sta ep
        iny
        lda (p),y
        sta ep+1
        ldy tv,x
        lda evpage,y
        ldy #2
        sta (p),y
        ora #2
        ldy #8
        sta (p),y
        dey
        lda tph+o,x
        sta (p),y
        ldy #1
        sta (p),y
        lda ty+o,x
        lsr a
        lsr a
        lsr a
        ora #>canvas
        ldy #11
        sta (p),y
        ldy #14
        sta (p),y
        ldy #1
        sta (ep),y
        dey
        .if sofs == 0
        asl a                   ; (until the dot is drawn: any place in this row that is not a mountain)
        sta (ep),y
        .endif
        lda #$bc                ; dot code on (ldy offset,x)
        sta (p),y
        lda tv,x
        sta ev,x
        tay
        lda st+2*NS,y           ; its first event
        sec
        sbc tph+o,x
        tay
        lda hd,y
        sta nx,x
        txa
        sta hd,y
        rts
.endm
; X = dot: take it off its orbit, start flight "ent"
.macro launch hd,nx,ev,st,sofs,o,ang
        stx kk
        lda slotlo,x
        sta p
        lda slothi,x
        clc
        adc #sofs
        sta p+1
        ldy #1
        lda (p),y
        sta q                   ; its angle and orbit
        iny
        lda (p),y
        sta q+1
        ; out of the time wheel
        ldy ev,x
        lda st+2*NS,y
        sec
        sbc q
        tay
        txa
        cmp hd,y
        bne @walk
        lda nx,x
        sta hd,y
        bcs @out                ; (always)
@walk:  lda hd,y
-       tay
        lda nx,y
        cmp kk
        bne -
        lda nx,x
        sta nx,y
@out:   ; where is it now
        ldy #11
        lda (p),y
        asl a
        asl a
        asl a
        sta y0
        ldy ang
        lda (q),y
        sta t1
        and #7
        ora y0
        sta y0
        inc q+1
        inc q+1
        lda t1
        and #$f8
        sta x0
        lda (q),y
        ldx #$ff
-       inx
        asl a
        bcc -
        txa
        ora x0
        sta x0
        ldy #0
        lda #$90                ; dot code off (bcc +13)
        sta (p),y
        iny
        lda #SLOT-2
        sta (p),y
        ldx kk
        lda ty+o,x
        sta t2
.endm
; type = kind of dot
launch: lda type
        cmp #2
        bcc launchm
        jmp launchw
launchm:
        launch headm,nextm,evm,stm,0,0,rot
        lda tx,x
        jmp lift
launchw:
        launch headw,nextw,evw,stw,SO,TW,nrot
        lda tevw,x
        bne +
        rts                     ; the new body has no such reflection
+       lda tx+TW,x
; A = target x, t2 = target y
lift:   ldx ent
        ldy f_cl,x
        sty fp
        ldy f_ch,x
        sty fp+1
        inc f_on,x
.macro speed ofs
        ; distance (A, C=0: negative) / FD = speed in 8.8 bits, into the flight code
        tay
        ldx mull,y
        lda mulh,y
        bcs +
        txa
        sbc #<(SP256-1)
        tax
        lda mulh,y
        sbc #>(SP256-1)
+       ldy #ofs+6
        sta (fp),y
        ldy #ofs
        txa
        sta (fp),y
.endm
        sec
        sbc x0
        speed 5
        lda t2
        sec
        sbc y0
        speed 19
        ldx ent
        lda kk
        sta f_k,x
        ldy #0
        lda #$a9                ; flight code on (lda # instead of bcc)
        sta (fp),y
        txa
        asl a
        asl a
        adc #FZ
        tax
        lda #$80
        sta 0,x
        sta 2,x
        lda x0
        sta 1,x
        lda y0
        sta 3,x
        rts
SP256   = $1555                 ; 256 * 256 / FD
land:   lda type
        cmp #2
        beq landw
landm:  landing headm,nextm,evm,stm,0,0,tevm
landw:  lda tevw,x
        bne +
        rts
+       landing headw,nextw,evw,stw,SO,TW,tevw

        .include "setup.inc"

part_memend = evrow+NS
        .assert part_memend <= $ba00, "memory limit"
