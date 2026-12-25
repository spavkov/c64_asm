; ONE MEGAHERTZ - finale: sunset without borders
;
; No character graphics at all: the display enable bit is off on line $30, so there are no bad lines, and every
; border is open. The picture is built from the background colour and 12 rows of multiplexed sprites. The raster
; program (made by mkspeed from data/speed.asm, which gen.rs writes) runs from line 20 to 277 without a single spare moment of its own:
; 48 cycles per line with 7 sprites, 46 with 8. The idle cycles between its register writes shift the scroll text.
; Music and all housekeeping happen in the 50 lines around the vertical blank.
.include "../fw/c64.inc"
.include "data/const.asm"

bank    = $4000
sky     = $a100                 ; sky colours for lines 21-167 from here + skyx
flt     = $a700                 ; 84 lines x 32: floor colour for each of 24 phases
sunt    = $b200                 ; 21 pages, 4 lines each: sun colour for 24 + 16 phases, see mksun
mapd    = $c800                 ; colour maps: day, night
mapn    = $c900
flz     = $ca00                 ; distance of every floor line in grid cells (fraction)
sunidx  = $ca54                 ; index into sunt: 24 phases of the sun opening, 24 of its moving bands
part_memend = $ca84
.assert part_memend <= $e8f0,"too much memory"

T_SHOW  = 48                    ; two beats after the downbeat the borders open
LOOPAT  = 384                   ; the show repeats from here, after 32 bars like the music
DLY     = 10                    ; cycles from the second interrupt to the edge of the raster line

.virtual $20
; ---- read by the raster program
sunph:  .byte 0                 ; index into sunt; also written to $d016, therefore bit 3 = 1 and bit 4 = 0
skyx:   .byte 0                 ; sky offset: 0 = night at the start, SKYF = final position
horiz:  .byte 0                 ; colour of line 168
zero:   .byte 0
fv:     .res 4                  ; floor sprite colours per row: the lines,
fg:     .res 4                  ; the glitter in the two middle columns,
fm:     .res 4                  ; the same from the middle of the row on,
fh:     .res 4                  ; and in the columns beside it
; ---- the rest
p1:     .word 0
p2:     .word 0
t0:     .byte 0
t1:     .byte 0
t2:     .byte 0
t3:     .byte 0
t4:     .byte 0
t5:     .byte 0
t6:     .byte 0
t7:     .byte 0
txn:    .byte 0                 ; pixels left of the current glyph, 0 = scroller is off
frm:    .byte 0                 ; own frame counter
evp:    .byte 0                 ; next script event
suni:   .byte 0                 ; phase of the sun: 0 = not there, 0-23 = opening, 24-47 = the bands move
sund:   .byte 0                 ; not 0: it closes
glf:    .byte 0                 ; glitter frame
glon:   .byte 0                 ; reflection: 0 = off, 1 = bright, 2 = dim
letn:   .byte 0                 ; letter counter of THE END
rml:    .byte 0                 ; recolouring: raster line (0 = off),
rms:    .byte 0                 ; half of the line,
rme:    .byte 0                 ; last line,
rmd:    .byte 0                 ; direction
rmp:    .byte 0                 ; palette 0 = day, 16 = night
envp:   .byte 0                 ; the same for the horizon
colb:   .res 24                 ; glitter generator: addresses of 12 byte columns
rowc    = colb                  ; mkspeed: number of the sprite row
tcol_   = colb+1                ; column of the scroller
met:    .byte 0                 ; shooting star: step (0 = none),
metx:   .byte 0                 ; where it starts
; ---- intro (runs in the interrupt while the main program uses t0-t7)
lh:     .byte 0                 ; half the length of the line
gt:     .byte 0
istep:  .byte 0
gfr:    .byte 0                 ; glitter generator: frame,
gph:    .byte 0                 ; phase of the frame (256/12 per frame)
lcol:   .res 8
feed:   .res 16                 ; bytes shifted into the scroller
; ---- these have start values, see zpi in init.asm (same order)
zpv:
tcol:   .res 16                 ; colours of the sky sprites in 16 bands from top to bottom
flph:   .byte 0                 ; 0-23, frame within the beat
swp:    .byte 0                 ; highlight running through the letters
starb:  .byte 0                 ; number of bands with stars
beat:   .byte 0                 ; own beat counter: the next beat, jumps back to LOOPAT
rseed:  .byte 0                 ; random numbers
skyr:   .byte 0                 ; the first lines of the sky appear one by one: next one
txp:    .word 0                 ; scroll text pointer
gln:    .byte 0                 ; glitter generator: line,
grow_:  .byte 0                 ; sprite row
p0:     .word 0                 ; pointer, first the place of the raster program
tp:     .word 0                 ; mkspeed: next token,
txrow:  .byte 0                 ; row of the scroller * 3,
txfeed: .byte 0                 ; address of the byte that feeds it
gdist:  .word 0                 ; mkgrid: distance of two lines
sunp:   .word 0                 ; mksun: pointer,
sund2:  .word 0                 ; speed of the parabola,
sunpos: .byte 0                 ; position of the dark bands,
suntl:  .byte 0                 ; their thickness
sunth:  .byte 0
flp:    .word 0                 ; mkfloor: pointer
zpend:
.endv
.assert zpend <= $100,"zero page full"

; sprite pointers of the 12 sprite rows: T0-T2 stars and letters, S0-S3 sun and palms, F0-F3 floor, SC scroll text
ptr     = bank+SCR0*$400+$3f8
PT      = 0
PS      = 3
PF      = 7
PSC     = 11

* = $2000
part_main:
        lda #BLACK
        sta VIC_BORDER
        sta VIC_BG0
        lda #2
        sta CIA2_PRA
.if defined(LATE)               ; test: start some frames late
        ldx #LATE
-       jsr fw_wait_frame
        dex
        bne -
.endif
        jsr clear
        jsr intro               ; runs in the interrupts from now on
        jsr setup               ; about 50 frames
setupd:
-       jsr glit                ; the time that is left: glitter, line by line
        lda fw_t
        cmp #T_SHOW-1
        lda fw_t+1
        sbc #0
        bmi -
        lda fw_bfrm             ; the last frame of a beat (much later only if the part was called late)
        cmp #23
        bne -
        sei
        lda #<fw_nohook
        ldx #>fw_nohook
        jsr fw_sethook
        cli
-       lda fw_bfrm
        bne -
        ; the beat, below the picture: take the machine over
        sei
        lda #0
        sta VIC_IRQEN
        ldx #11                 ; turn the line into the frame above and below the scroll text
-       ldy linea,x
        lda #0
        sta bank+B_SCROLL*64+LINEROW*3,y
        sta bank+(B_SCROLL+4)*64+LINEROW*3,y
        lda #$ff
        sta bank+B_SCROLL*64,y
        sta bank+B_SCROLL*64+57,y
        sta bank+(B_SCROLL+4)*64,y
        sta bank+(B_SCROLL+4)*64+57,y
        dex
        bpl -
        jmp frame

; ================================================================ the first two beats: a line of light grows out of a spark
; Seven sprites in front of an invalid (black) graphics mode: three rows with stars, one with the line.
; The display enable bit is on for one frame only: no bad lines, more time for the generators.
B_LINE  = B_SCROLL              ; in the blocks of the scroller
LINEROW = 10
.assert (B_LINE&15) == 0,"line blocks"
intro:  ldx #6
-       txa
        ora #B_LINE
        sta ptr+PSC*$400,x
        dex
        bpl -
        jsr setspr
        lda #<grow
        ldx #>grow
        jmp fw_sethook

grow:   lda fw_t+1
        bpl +
        rts
+       ldy #$7b
        lda fw_cr1
        beq +
        ldy #$6b
+       sty fw_cr1              ; from now on the framework keeps the upper and the lower border open
        sty VIC_CR1
        ldx #$7f
        stx VIC_SPREN
        lda #0
        sta istep
        lda irql
        sta VIC_RASTER
        lda #<irqi
        sta $fffe
        lda #>irqi
        sta $ffff
        ldx #6
@spr:   lda fw_t                ; the stars fade in, one sprite after the other
        sec
        sbc sdel,x
        bcs +
        lda #0
        beq @c
+       lsr a
        lsr a
        cmp #4
        bcc +
        lda #3
+       tay
        lda sfade,y
@c:     sta VIC_SCOL,x
        lda fw_bfrm             ; on every beat a white pulse runs along the line
        sec
        sbc rdel,x
        bcs +
        lda #23
+       lsr a
        tay
        lda lramp,y
        sta lcol,x
        dex
        bpl @spr
        ; ---- the spark in the middle shrinks
        lda fw_t
        cmp #T_SHOW
        bcs @nofl
        lda fw_bfrm
        lsr a
        sta gt
        asl a
        adc gt
        sta gt
        ldx #27
        ldy #33
@fl:    lda #0
        cpx gt
        beq +
        bcc +
        lda #$18
+       sta bank+(B_LINE+3)*64+1,x
        sta bank+(B_LINE+3)*64+1,y
        iny
        iny
        iny
        dex
        dex
        dex
        bne @fl
@nofl:  ; ---- the line grows: fast and slowing down on the first beat, steadily on the second
        lda fw_t
        cmp #24
        lda #2
        bcs @g
        lda #39
        sbc lh
        bcs +
        lda #0
+       lsr a
        lsr a
        lsr a
        bne @g
        lda #1
@g:     sta gt
@more:  lda lh
        cmp #80
        bcs @rx
        adc #84                 ; to the right
        jsr @plot
        lda #83                 ; and to the left
        sbc lh                  ; (C=1)
        jsr @plot
        inc lh
        dec gt
        bne @more
@rx:    rts
@plot:  pha
        and #7
        tay
        lda bit1,y
        tay
        pla
        lsr a
        lsr a
        lsr a
        cmp #12
        tax
        lda linea,x
        tax
        tya
        bcs +
        ora bank+B_LINE*64+LINEROW*3,x
        sta bank+B_LINE*64+LINEROW*3,x
        sec
        rts
+       ora bank+(B_LINE+4)*64+LINEROW*3,x
        sta bank+(B_LINE+4)*64+LINEROW*3,x
        rts
sdel:   .byte 20,6,29,12,0,25,16
rdel:   .byte 9,6,3,0,3,6,9
sfade:  .byte BLUE,DGREY,LBLUE,LGREY
lramp:  .byte WHITE,WHITE,YELLOW,YELLOW,YELLOW,PINK,PINK,PINK,PURPLE,PURPLE,PURPLE,PURPLE

; the interrupts of the intro: place the sprites of the next row
irqi:   pha
irqm:   lda #SCR0<<4            ; its sprite pointers
        sta VIC_MEM
        txa
        pha
        lda #1
        sta VIC_IRQ
        ldx istep
-       lda VIC_RASTER          ; the row before must have started
        cmp irql,x
        beq -
        lda irqy,x
        .rept 7,i
        sta VIC_SPR+1+i*2
        .endr
        inx
        stx istep
        lda irqp,x
        sta irqm+1
        lda irql,x
        bne @next
        ldx #6
-       lda lcol,x
        sta VIC_SCOL,x
        dex
        bpl -
        lda #<fw_irq
        sta $fffe
        lda #>fw_irq
        sta $ffff
        lda #249                ; the next one is the framework's
@next:  sta VIC_RASTER
        pla
        tax
        pla
        rti
irql:   .byte 8,30,41,62,90,0
irqp:   .byte SCR0<<4,SCR0<<4,(SCR0+1)<<4,(SCR0+2)<<4,(SCR0+PSC)<<4,SCR0<<4
irqy:   .byte 20,41,62,62,167-LINEROW
linea:  .rept 24,i
        .byte floor((i%12)/3)*64+i%3
        .endr

; ================================================================ once per frame, after the last visible line
vblank: sty VIC_CR2
        lda #0
        sta VIC_SPREN
        jsr fw_tick
.if defined(SLOW)                ; test: longer music
        ldx #SLOW
-       dex
        bne -
.endif
.if PART_SOLO
        jsr fw_over
        bne frame
        lda #$0b
        sta VIC_CR1
        rts
.endif
frame:  jsr script
        jsr scroll
        bcs +                   ; a new glyph was loaded: enough work for this frame
        jsr remap
+       jsr anim
-       lda VIC_CR1             ; the time that is left, up to line 303 (only until everything is ready)
        bpl ready
        lda VIC_RASTER
        cmp #<304
        bcs ready
        jsr glit
        bcc -
ready:  jsr setspr              ; everything the raster program needs before line 20 (the sprites are off)
        ldx #6
        lda tcol
-       sta VIC_SCOL,x
        dex
        bpl -
        ; ---- wait for line 18 with a double interrupt, exact to the cycle
        lda #<irq1
        sta $fffe
        lda #>irq1
        sta $ffff
        lda #$0b
        sta VIC_CR1
        lda #16
        sta VIC_RASTER
        lda #1
        sta VIC_IRQ
        sta VIC_IRQEN
        cli
idle:   jmp idle

.samepage
irq1:   lda #<irq2
        sta $fffe
.assert floor(irq1/256) == floor(irq2/256),"irq page"
        inc VIC_RASTER
        lda #1
        sta VIC_IRQ
        cli
        .rept 20
        nop
        .endr
irq2:   ; line 17, one cycle of jitter left
        pla
        pla
        pla
        pla
        pla
        pla
        lda #0
        sta VIC_IRQEN
        lda #1
        sta VIC_IRQ
        .wait DLY
        lda VIC_RASTER
        cmp VIC_RASTER
        beq stable
.endsamepage
stable: ; ---- line 18, cycle 4: sprites of the first row
.cycstart
        lda #SCR0<<4            ; row T0
        sta VIC_MEM
        ldx #$ff
        stx VIC_SPREN
        ldy #$c8
        sty VIC_CR2
        ldx.b skyx
        .wait 173-7-cyc()
        lda sky,x
        jmp speedat             ; line 20, cycle 51

; positions of the sprites in the first row; sprite 7 joins at the floor
setspr: ldx #16
-       lda sprtab,x
        sta VIC_SPR,x
        dex
        bpl -
        stx VIC_SPRXE
        rts
sprtab: .byte 16,20,64,20,112,20,160,20,208,20,0,20,48,20,24,167,$e0

; ================================================================ the show: what happens at which frame
; (the sun opens and closes in two beats and its bands need two beats for one step: ev_sun and ev_set on even beats only)
.macro evh handler
        .assert floor((handler-1)/256) == floor((ev_loop-1)/256),"handlers in one page"
        .byte <(handler-1)
.endm
.macro ev time,handler
        .assert time%24 == 0,"events happen on the beat"
        .byte time/24
.endm
script: lda flph                ; the last frame before a beat?
        cmp #23
        bne @out
        ldx evp
        lda events,x
        cmp beat
        bne @out
        inc evp
        lda #>(ev_loop-1)
        pha
        lda evhand,x
        pha
@out:   rts                     ; jumps to the handler

ev_loop:
        lda #LOOPAT/24
        sta beat
        lda #evloop-events
        sta evp
        rts
ev_start:                       ; the floor draws itself from the horizon to the viewer
        lda #168
        ldy #251
        bne ev_rday
ev_day: lda #255                ; first light: from the floor up into the sky
        ldy #21
ev_rday:
        ldx #0
        beq rmstart
ev_night:                       ; darkness falls from the top; the highlight recolours the letters
        lda #0
        sta swp
        lda #21
        ldy #255
        ldx #16
rmstart:                        ; recolour lines A..Y with palette X
        sta rml
        sty rme
        stx rmp
        cpy rml
        ldy #1
        bcs +
        ldy #$ff
+       sty rmd
        cpx #1                  ; C = night
        lda #>mapd
        adc #0
        sta rmmap+2
        sta rmmap2+2
        lda #0
        sta rms
        sta glon                ; no reflection until the sun or the moon is there
        jmp setflo
ev_sun: ldx #3
-       lda sunptr,x            ; the sprites of the sun replace empty ones
        sta ptr+PS*$400+2,x
        .rept 3,i
        lda sunptr+4+i*4,x
        sta ptr+(PS+1+i)*$400+2,x
        .endr
        dex
        bpl -
        lda #0
        sta suni
        sta sund
        rts
ev_met: lda metx                ; a shooting star, alternately left and right
        eor #10
        sta metx
        inc met
        ldx #9
        lda #WHITE
-       sta tcol,x
        dex
        bpl -
        rts
ev_set: lda #23                 ; the sun closes, its reflection fades
        sta suni
        sta sund
ev_glit:
        inc glon
        ldx #3
-       jsr setrow
        dex
        bpl -
ev_swp: lda #0                  ; the highlight runs through the letters
        sta swp
        rts
ev_text:
        ldx #15
-       lda txcol,x
        sta sccol+2,x
        dex
        bpl -
        lda #2                  ; the first glyph is loaded in the next frame
        sta txn
        rts
ev_let: ldx letn                ; one letter of THE END appears or disappears
        ldy letspr,x
        inx
        cpx #12
        bcc +
        ldx #0
+       stx letn
        dex                     ; 0-5: on, 6-10 and -1: off
        cpx #6
        bcs @off
        lda endptr,y
        sta ptr+(PT+1)*$400,y
        adc #1                  ; (C=0)
        sta ptr+(PT+2)*$400,y
        lda #3
        sta starb
        sta swp
        ldx #12                 ; a soft flash, the highlight then runs down
        lda #WHITE
-       sta tcol+3,x
        dex
        bpl -
        rts
@off:   tya                     ; stars again
        adc #B_FLOOR+8+15       ; (C=1)
        sta ptr+(PT+1)*$400,y
        adc #16
        sta ptr+(PT+2)*$400,y
        inx
        bne ev_swp
        lda #16
        sta starb
        bne ev_swp
letspr: .byte 0,1,2,4,5,6, 0,1,2,4,5,6
events: ev T_SHOW,ev_start
        ev 288,ev_sun
        ev 336,ev_glit
        ev LOOPAT,ev_text
evloop: ev 624,ev_met
        ev 768,ev_let           ; THE
        ev 792,ev_let
        ev 816,ev_let
        ev 864,ev_let           ; END
        ev 888,ev_let
        ev 912,ev_let
        ev 1104,ev_set          ; the sun goes
        ev 1152,ev_night
        ev 1536,ev_sun          ; and comes back as the moon
        ev 1584,ev_glit
        ev 1728,ev_swp
        ev 1920,ev_let
        ev 1944,ev_let
        ev 1968,ev_let
        ev 2016,ev_let
        ev 2040,ev_let
        ev 2064,ev_let
        ev 2160,ev_met
        ev 2304,ev_met
        ev 2424,ev_met
        ev 2544,ev_set
        ev 2592,ev_day
        ev 3072,ev_sun
        ev 3120,ev_glit
        ev 3312,ev_met
        ev LOOPAT+3072,ev_loop

evhand:                         ; the same events: what happens
        evh ev_start
        evh ev_sun
        evh ev_glit
        evh ev_text
        evh ev_met
        evh ev_let
        evh ev_let
        evh ev_let
        evh ev_let
        evh ev_let
        evh ev_let
        evh ev_set
        evh ev_night
        evh ev_sun
        evh ev_glit
        evh ev_swp
        evh ev_let
        evh ev_let
        evh ev_let
        evh ev_let
        evh ev_let
        evh ev_let
        evh ev_met
        evh ev_met
        evh ev_met
        evh ev_set
        evh ev_day
        evh ev_sun
        evh ev_glit
        evh ev_met
        evh ev_loop

; ================================================================ scroll text: feed the next glyph (C=1: did it)
scroll: lda txn
        beq @no
        dec txn
        beq @get
@no:    clc
        rts
@wrap:  lda #<text
        sta txp
        lda #>text
        sta txp+1
@get:   ldy #0
        lda (txp),y
        bmi @wrap
        inc txp
        bne +
        inc txp+1
+       tax
        lda fontw,x
        sta txn
        lda #0
        sta p0+1
        txa
        asl a
        asl a
        asl a
        rol p0+1
        asl a
        rol p0+1
        adc #<font
        sta p0
        lda p0+1
        adc #>font
        sta p0+1
        ldy #15
-       lda (p0),y
        sta feed,y
        dey
        bpl -
        sec
        rts

; ================================================================ change the colours of the picture line by line
; All colour tables hold class * 16 + colour (the VIC ignores the upper half). A map gives the colour of every
; class in the wanted palette. One frame does two sky lines or half a line of the sun or the floor.
remap:  ldx rml
        beq @rts
        cpx #84
        bcs @s
        jsr @sky
        jsr @step
        cpx #84
        bcs @rts
        cpx #21
        bcc @rts
        jsr @sky
@step:  lda #0
        sta rms
        cpx rme
        beq +
        txa
        clc
        adc rmd
+       sta rml
        tax
@rts:   rts
@sky:   ldy sky+87,x
rmmap = *
        lda mapd,y
        sta sky+87,x
        rts
@s:     cpx #168
        bcs @f
        lda rms
        bne +
        jsr @sky
+       cpx #167
        beq @step
        txa                     ; a line of the sun
        sbc #83                 ; (C=0)
        tay
        and #3
        asl a
        asl a
        asl a
        sta p0
        tya
        lsr a
        lsr a
        clc
        adc #>sunt
        sta p0+1
        ldy #8                  ; first the phases of the opening: the sun is closed now, phase 0 has to change with the sky
        lda rms
        beq +
        ldy #104
+       jsr @oct
        jsr @oct
        tya
        clc
        adc #8
        jmp @half
@oct:   tya
        clc
        adc #8
        jsr @run
        tya
        adc #23                 ; (C=1)
        tay
        rts
@t:     txa                     ; the scroll text: four lines of it
        sbc #252                ; (C=1)
        asl a
        asl a
        tay
        ora rmp
        tax
        .rept 4,i
        lda txcol+i,x
        sta sccol+2+i,y
        .endr
        ldx rml
        bne @back
@f:     cpx #252
        bcs @t
        lda rms
        bne @fl
        ldy lineof-168,x        ; the sprites of a row: when half of its lines are done
        cpy #12
        beq @first
        cpy #30
        bne @fl
        lda rowof-168,x
        tax
        jsr setrow
        lda rmp
        lsr a
        sta envp
        ldx rml
        bne @fl
@first: lda beat                ; at the start they appear softly
        cmp #LOOPAT/24
        bcs @fl
        lda rowof-168,x
        tax
        lda #BLUE
        sta fv,x
        sta fg,x
        sta fm,x
        sta fh,x
@fl:    lda rml                 ; a line of the floor
        sec
        sbc #168
        tay
        lsr a
        lsr a
        lsr a
        clc
        adc #>flt
        sta p0+1
        tya
        asl a
        asl a
        asl a
        asl a
        asl a
        sta p0
        ldy #0
        lda #12
        ldx rms
        beq @half
        tay
        lda #24
@half:  jsr @run
        ldx rml
        lda rms
        bne @back
        inc rms
        rts
@back:  jmp @step
@run:   sta @cmp+1
@l:     lax (p0),y
rmmap2 = *
        lda mapd,x
        sta (p0),y
        iny
@cmp:   cpy #0
        bne @l
        rts

; colours of floor row X (keeps X)
setrow: txa
        ora rmp
        tay
        lda fcols,y
        sta fv,x
        sta fg,x                ; without the sun: everything in the colour of the lines
        sta fm,x
        sta fh,x
        lda glon
        lsr a
        bcc +
        lda fcols+4,y
        sta fg,x
        lda fcols+8,y
        sta fm,x
        lda fcols+12,y
        sta fh,x
+       rts

; ================================================================ animation counters
anim:   ldx flph
        inx
        cpx #24
        bcc @nobeat
        inc beat
        lda beat                ; the palms move in the breeze, one step per beat
        and #3
        tay
        ldx palmb,y
        stx ptr+PS*$400         ; sprite 0, three rows
        inx
        stx ptr+(PS+1)*$400
        inx
        stx ptr+(PS+2)*$400
        inx
        stx ptr+PS*$400+1       ; sprite 1
        inx
        stx ptr+(PS+1)*$400+1
        inx
        stx ptr+(PS+2)*$400+1
        inx
        stx ptr+(PS+1)*$400+6   ; sprite 6 (its top is empty)
        inx
        stx ptr+(PS+2)*$400+6
        ldx #0
@nobeat:
        stx flph
        txa                     ; the horizon and the frame of the text glow on the beat
        lsr a
        lsr a
        ora envp                ; 0 or 8
        tax
        lda hcol,x
        sta horiz
        lda txn
        beq +
        lda fcol,x
        sta sccol
        sta sccol+19
+       ; ---- the first glow of the sky appears line by line, then it rises: one line every 2 frames
        ldx skyr
        cpx #131
        bcc +
        ldy sky,x
        lda mapd,y
        sta sky,x
        dec skyr
        bcs ++
+       lda frm
        lsr a
        bcc +
        lda skyx
        cmp #SKYF
        bcs +
        inc skyx
+       ; ---- the sun opens, then its bands move down, one step every 2 frames
        lda frm
        lsr a
        bcs @nogl
        ldx suni
        lda sunidx,x
        sta sunph
        lda sund
        bne @cl
        inx
        cpx #48
        bcc @st
        ldx #25
@cl:    dex                     ; it closes and stays closed
        bmi @sun
@st:    stx suni
@sun:   ; ---- glitter: one step every 2 frames
        lda glon
        beq @nogl
        ldx glf
        inx
        cpx #12
        bcc +
        ldx #0
+       stx glf
        ldy abase,x
        sty ptr+PF*$400+2
        .rept 3,i
        iny
        sty ptr+PF*$400+3+i
        .endr
        ldy bbase,x
        sty ptr+(PF+1)*$400+3
        .rept 5,i
        iny
        sty ptr+(PF+1+floor((i+1)/2))*$400+3+(i+1)%2
        .endr
@nogl:  ; ---- stars twinkle
        lda frm
        and #3
        bne +
        jsr rnd
        and #15
        cmp starb
        bcs +
        tay
        jsr rnd
        lsr a
        lsr a
        lsr a
        and #7
        tax
        lda stcol,x
        sta tcol,y
+       ; ---- highlight in THE END
        ldx swp
        cpx #17
        bcs @noh
        lda #WHITE
        cpx #16
        bcs +
        sta tcol,x
+       cpx #4
        bcc +
        txa
        adc rmp                 ; (C=1)
        tay
        lda endcol-5,y
        sta tcol-1,x
+       inc swp
@noh:   inc frm
        ; ---- shooting star: a row of dashes, the first ones vanish again. EOR brings the stars behind it back
        lda met
        beq @rts
        jsr dash
        lda met
        sec
        sbc #METTAIL
        bcc +
        beq +
        jsr dash
+       inc met
        lda met
        cmp #METLEN+METTAIL+1
        bcc @rts
        lda #0
        sta met
@rts:   rts
METLEN  = 26
METTAIL = 9
METTOP  = 13                    ; it starts in this line of the first sprite row: visible on every screen
dash:   cmp #METLEN+1
        bcs @rts
        tay
        ldx lineof+METTOP,y
        stx t0
        ldx rowof+METTOP,y
        adc metx                ; (C=0)
        lsr a                   ; column, C = right half
        tay
        lda #$f0
        bcc +
        lda #$0f
+       sta t1
        txa
        asl a
        asl a
        cpy #12
        adc #>(bank+(B_FLOOR+8)*64)
        sta p0+1
        lda #0
        sta p0
        lda linea,y
        clc
        adc t0
        tay
        lda t1
        eor (p0),y
        sta (p0),y
@rts:   rts

palmb:  .byte B_PALM0,B_PALM2,B_PALM0,B_PALM1
; blocks of the 12 glitter frames: 4 for the first floor row, 6 for the others
abase:  .byte 134,138,150,154,166,170,182,186,198,202,248,252
bbase:  .byte 128,144,160,176,192,208,214,224,230,120,51,57
.assert B_ART <= 52,"glitter frame 10 follows the stored sprites"
; six steps per beat, day and night
hcol:   .byte WHITE,WHITE,YELLOW,YELLOW,YELLOW,YELLOW,0,0
        .byte WHITE,WHITE,LGREY,LGREY,LBLUE,LBLUE
fcol:   .byte YELLOW,PINK,PINK,PURPLE,PURPLE,PURPLE,0,0
        .byte WHITE,LBLUE,LBLUE,BLUE,BLUE,BLUE
stcol:  .byte WHITE,LGREY,LGREY,GREY,LBLUE,DGREY,LGREY,WHITE
endcol: .byte WHITE,YELLOW,YELLOW,YELLOW,YELLOW,PINK,YELLOW,PINK,PINK,PINK,PURPLE,PINK,PURPLE,0,0,0
        .byte WHITE,WHITE,WHITE,LGREY,WHITE,LGREY,LGREY,LBLUE,LGREY,LBLUE,LBLUE,LBLUE,BLUE
; colours per class: black, sky 1-4, sun 5-8, floor 9-12, grid lines 13-15
pal:    .byte 0,BLUE,PURPLE,PINK,YELLOW, WHITE,YELLOW,PINK,RED, YELLOW,PINK,PURPLE,BLUE, PINK,PURPLE,BLUE
        .byte 0,BLACK,BLUE,PURPLE,LBLUE, WHITE,WHITE,LGREY,LBLUE, LBLUE,PURPLE,BLUE,BLACK, LBLUE,BLUE,BLUE
fcols:  .byte PURPLE,PURPLE,PURPLE,PINK, YELLOW,YELLOW,PINK,PINK, YELLOW,PINK,PINK,PINK, YELLOW,PURPLE,PURPLE,PINK
        .byte BLUE,LBLUE,LBLUE,LBLUE, WHITE,WHITE,LGREY,LBLUE, WHITE,LGREY,LBLUE,LBLUE, WHITE,LBLUE,LBLUE,LBLUE
txcol:  .byte WHITE,YELLOW,YELLOW,YELLOW,YELLOW,PINK,YELLOW,PINK,PINK,PINK,ORANGE,PINK,ORANGE,ORANGE,PURPLE,PURPLE
        .byte WHITE,WHITE,WHITE,LGREY,WHITE,LGREY,LGREY,LGREY,LBLUE,LGREY,LBLUE,LBLUE,LBLUE,LBLUE,BLUE,BLUE

font:   .incbin "data/font.bin"
fontw:  .incbin "data/fontw.bin"
text:   .incbin "data/text.bin"
        .byte 0
sccol:  .fill 22,0              ; colour of each line of the scroller; the byte before is 0
.include "init.asm"
.include "data/tab.asm"
.include "data/ramp.asm"
.assert * <= bank,"code too big"

speedat = sky-3-SPEEDLEN        ; mkspeed puts the raster program here
.assert speedat >= bank+$4000,"raster program too long"
* = sky-3
        jmp vblank
        .incbin "data/sky.bin"
; only needed at the start, the tables overwrite it
artd:   .incbin "data/art.bin"
speedt:
.include "data/speed.asm"
.assert * <= $c800
