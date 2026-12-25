; ONE MEGAHERTZ - resident framework ($0800-$1fff), assembled through fw.asm
;   $0800 code    $0c00 sine table    $0d00 music    $1c00 depacker    $1e00 font
; Zero page: $02-$0f framework, $10-$1f music, $20-$ff free for the parts.
; API reference: docs/FRAMEWORK.md

.include "c64.inc"

fw_src   = $02          ; depacker source
fw_dst   = $04          ; depacker destination
len      = $06
off      = $08
bits     = $0a
cs       = $0b
fw_tmp   = $0d          ; scratch for main-loop framework calls

* = $0800
fw_start:
        sei
        cld
        ldx #$ff
        txs
        lda #$35
        sta $01
        lda #$7f
        sta CIA1_ICR
        sta CIA2_ICR
        lda CIA1_ICR
        lda CIA2_ICR
        ; make RESTORE harmless: one CIA2 NMI that is never acknowledged
        lda #<fw_rti
        sta $fffa
        lda #>fw_rti
        sta $fffb
        lda #0
        sta $dd0e
        sta $dd04
        sta $dd05
        lda #$81
        sta CIA2_ICR
        lda #$01
        sta $dd0e
        ldx #vars_end-vars-1
        lda #0
-       sta vars,x
        dex
        bpl -
        jsr mus_init
        jmp first

; ---------------------------------------------------------------- part sequencer
next_part:
        sei
        jsr fw_reset_video
first:  jsr fw_irq_default
        lda part_ofs
        cmp #NPARTS*8
        beq *                   ; no more parts: stay black (the last real part never ends)
        tax
        clc
        adc #8
        sta part_ofs
        lda fw_parts,x
        sta fw_src
        lda fw_parts+1,x
        sta fw_src+1
        lda fw_parts+2,x
        sta entry+1
        lda fw_parts+3,x
        sta entry+2
        txa                     ; the line of light in the gap before this part
        lsr a
        lsr a
        tay
        lda gaptab,y
        sta gapy
        lda gaptab+1,y
        sta gapto
        ; fw_t = frame - start   (negative until the part is due)
        lda fw_frame
        sec
        sbc fw_parts+4,x
        sta fw_t
        lda fw_frame+1
        sbc fw_parts+5,x
        sta fw_t+1
        ; fw_left = end - frame
        lda fw_parts+6,x
        sec
        sbc fw_frame
        sta fw_left
        lda fw_parts+7,x
        sbc fw_frame+1
        sta fw_left+1
        bcs +
        lda #1                  ; late (should never happen): end at once
        sta fw_left
        lda #0
        sta fw_left+1
+       lda #0
        sta fw_beat
        cli
        ; unpack the segments with all RAM visible
        lda #$34
        sta $01
seg_next:
        ldy #0
        lda (fw_src),y
        sta fw_dst
        iny
        lda (fw_src),y
        beq @done
        sta fw_dst+1
        lda fw_src
        clc
        adc #2
        sta fw_src
        bcc +
        inc fw_src+1
+       jsr fw_depack
        jmp seg_next
@done:  jmp fw_chain            ; end of the list, or it goes on somewhere else
        nop
entry:  jsr $ffff
        jmp next_part

; ---------------------------------------------------------------- video + irq
; blank screen, all VIC registers to a sane state (border colour is kept)
fw_reset_video:
        lda #$0b
        sta VIC_CR1
        lda #0
        sta VIC_SPREN
        sta VIC_SPRYE
        sta VIC_SPRPR
        sta VIC_SPRMC
        sta VIC_SPRXE
        sta VIC_XMSB
        lda #$08
        sta VIC_CR2
        rts

; install the default interrupt: one raster IRQ per frame at line 249
fw_irq_default:
        sei
        lda #<fw_nohook
        ldx #>fw_nohook
        jsr fw_sethook
        lda #<fw_irq
        sta $fffe
        lda #>fw_irq
        sta $ffff
        lda VIC_CR1
        and #$7f
        sta VIC_CR1
        lda #0
        sta fw_cr1
        lda #249
        sta VIC_RASTER
        lda #1
        sta VIC_IRQEN
        lda #$ff
        sta VIC_IRQ
        cli
fw_nohook:
        rts

; A/X = routine called every frame by the default interrupt, after fw_tick
fw_sethook:
        sta fw_hook+1
        stx fw_hook+2
        rts

fw_irq: pha
        txa
        pha
        tya
        pha
        lda $01
        pha
        lda #$35
        sta $01
        lda #$ff
        sta VIC_IRQ
        lda fw_cr1              ; non-zero: open the top and bottom border
        beq +
        and #$77
        sta VIC_CR1
+       jsr fw_tick             ; (takes the raster well past line 251)
        lda fw_cr1
        beq gap
-       ldx VIC_RASTER
        cpx #252
        bcc @chk
        bcs @set
@chk:   cpx #249
        bcs -
@set:   sta VIC_CR1
        jmp fw_hook
        ; while a part is unpacked and prepared (display off, fw_t < 0) a line of light glides from where the old
        ; picture closed to where the new one opens, and answers the beat
gap:    lda fw_t+1
        bpl fw_hook
        lda gapy
        beq fw_hook             ; no line before this part
        lda fw_t
        cmp #$fd                ; the last three frames belong to the part: its hook may take over
        bcs fw_hook
        lda gapto
        sec
        sbc gapy                ; 1/8 of the way per frame (stops up to 4 lines early)
        cmp #$80
        ror a
        cmp #$80
        ror a
        cmp #$80
        ror a
        adc gapy
        sta gapy
        sta VIC_RASTER
        lda fw_bfrm
        lsr a
        lsr a
        tay
        lda gapcol,y
        sta gapc+1
        lda #<gapirq
        sta $fffe
        bne gapx                ; (always; the hook has to wait)
fw_hook: jsr fw_nohook
gapx:   pla
        sta $01
        pla
        tay
        pla
        tax
        pla
fw_rti: rti

gapirq: pha
        txa
        pha
        lda $01
        pha
        lda #$35
        sta $01
        ldx #6
-       dex
        bne -
        nop
gapc:   lda #0                  ; two lines, switched in the invisible part of a line
        sta VIC_BORDER
        ldx #23
-       dex
        bne -
        nop
        nop
        nop
        stx VIC_BORDER
        lda #249
        sta VIC_RASTER
        lda #<fw_irq
        sta $fffe
        lda #$ff
        sta VIC_IRQ
        pla
        sta $01
        pla
        tax
        pla
        rti
        .assert floor(gapirq/256) == floor(fw_irq/256) && gapirq % 256 != 0, "gap interrupt: address"
gapcol: .byte 1,3,14,6,6,6      ; six colours a beat
        ; raster line where the old picture closed, line where the new one opens; 0 = no line of light
gaptab: .byte 0,0, 151,177, 174,145, 146,146, 146,182, 179,130, 130,51, 0,0

; ---------------------------------------------------------------- once per frame
fw_tick:
        inc fw_frame
        bne +
        inc fw_frame+1
+       inc fw_t
        bne +
        inc fw_t+1
        bne +
        lda #0                  ; the part is due now: beat counters start here
        sta fw_beat
        lda #$ff
        sta fw_bfrm
+       lda fw_left
        bne +
        lda fw_left+1
        beq ++
        dec fw_left+1
+       dec fw_left
+       ldx fw_bfrm
        inx
        cpx #24
        bcc +
        ldx #0
        inc fw_beat
+       stx fw_bfrm
        ; M key = mute
        lda #$ff
        sta $dc02
        lda #0
        sta $dc03
        lda #%11101111          ; row 4
        sta $dc00
        lda $dc01
        and #%00010000          ; M
        cmp mkey
        beq +
        sta mkey
        cmp #0
        bne +
        lda fw_mute
        eor #$0f
        sta fw_mute
+       lda #$ff
        sta $dc00
        jmp mus_play            ; (fades out and in by itself when fw_mute changes)

; ---------------------------------------------------------------- helpers for the main loop
fw_wait_frame:                  ; wait for the next frame
        lda fw_frame
-       cmp fw_frame
        beq -
        rts

fw_wait_start:                  ; wait until fw_t = 0 (the musical downbeat of this part)
        lda fw_t+1
        bmi fw_wait_start
        rts

fw_over:                        ; Z=1 when the part has to end
        lda fw_left+1           ; high byte first: the interrupt may count down in between
        ora fw_left
        rts

; 8 bit random numbers after the well-known routine by White Flame (Codebase64)
fw_rnd: lda seed                ; A = pseudo random byte (keeps X,Y)
        beq +
        asl a
        beq ++
        bcc ++
+       eor #$1d
+       sta seed
        rts
seed:   .byte $5a

; ---------------------------------------------------------------- text into sprites
; fw_src = text (font codes = screen codes, $ff ends), A/X = address of the first of 8 hires
; sprites in a row (512 bytes, 64-byte aligned, clear them first), Y = pixel row (0-13).
; Writes 8x8 characters, three per sprite, 24 per line. Uses fw_src, fw_dst, $06-$0e.
fw_sprtext:
        sta cs
        stx cs+1
        tya
        sta off
        asl a
        adc off
        adc cs
        sta cs                  ; first byte = sprite + row*3
        lda #0
        sta len                 ; character index
        sta len+1               ; column in sprite
@next:  ldy len
        lda (fw_src),y
        cmp #$ff
        beq @end
        ldx #0
        stx fw_dst+1
        asl a
        asl a
        rol fw_dst+1
        asl a
        rol fw_dst+1
        sta fw_dst
        lda fw_dst+1
        and #1
        clc
        adc #>fw_font
        sta fw_dst+1
        lda cs
        sta off
        ldx #0
        lda cs+1
        sta off+1
@row:   txa
        tay
        lda (fw_dst),y
        ldy #0
        sta (off),y
        lda off
        clc
        adc #3
        sta off
        inx
        cpx #8
        bne @row
        inc cs
        ldx len+1
        inx
        cpx #3
        bcc +
        lda cs
        clc
        adc #61
        sta cs
        bcc @c
        inc cs+1
@c:     ldx #0
+       stx len+1
        inc len
        bne @next
@end:   rts

; ---------------------------------------------------------------- caption sprites
; place the 8 sprites of a text line side by side, centred: A = y position, X = colour
fw_caption:
        ldy #0
@l:     sta VIC_SPR+1,y
        pha
        tya
        asl a
        asl a
        sta fw_tmp              ; y*4
        asl a                   ; y*8
        adc fw_tmp              ; y*12 = sprite*24
        adc #88
        sta VIC_SPR,y
        pla
        iny
        iny
        cpy #16
        bne @l
        ldy #$80
        sty VIC_XMSB
fw_capcol:                      ; X = colour of all 8 sprites
        ldy #7
-       txa
        sta VIC_SCOL,y
        dey
        bpl -
        rts

; ---------------------------------------------------------------- variables
vars:
fw_frame: .word 0               ; frames since the demo started
fw_t:     .word 0               ; frames since this part was due (negative before)
fw_left:  .word 0               ; frames until this part must end
fw_bfrm:  .byte 0               ; 0-23 frame inside the beat
fw_beat:  .byte 0               ; beats, cleared when a part is loaded
fw_mute:  .byte 0
fw_cr1:   .byte 0               ; your $d011 value: set it to open the top+bottom border
part_ofs: .byte 0
mkey:     .byte 0
gapy:     .byte 0               ; line of light: where it is, where it goes
gapto:    .byte 0
vars_end:

fw_parts: .fill 8*NPARTS,0          ; filled in by the build tool
.assert * <= $0c00, "framework code too big"

* = $0c00
fw_sin: .rept 256,i
        .byte round(127.5+127.49*sin(i*2*pi()/256))
        .endr

* = $1c00                       ; (behind the music, before the font)
; ---------------------------------------------------------------- ZX0 depacker
; fw_src -> fw_dst, both pointers are advanced. $01 is left alone. About 35 cycles per byte.
.macro getbit
        asl bits
        bne +
        jsr refill
+
.endm
fw_depack:
        lda #$ff                ; the first "last offset" is 1
        sta off
        sta off+1
        lda #$80
        sta bits
        ldy #0
@lit:   lda #1                  ; ---- literals: number (interlaced elias gamma) in A
@l1:    getbit
        bcs @lcopy
        getbit
        rol a
        bcc @l1
        jsr big
        jsr lpages
        beq @lend
@lcopy: tax
        clc
        adc fw_src              ; pointers to the end - 256, Y counts up to 0
        sta fw_src
        bcs +
        dec fw_src+1
+       txa
        clc
        adc fw_dst
        sta fw_dst
        bcs +
        dec fw_dst+1
+       txa
        eor #$ff
        tay
        iny
-       lda (fw_src),y
        sta (fw_dst),y
        iny
        bne -
        inc fw_src+1
        inc fw_dst+1
@lend:  getbit
        bcs @new
        lda #1                  ; ---- match, same offset as the last one
@m1:    getbit
        bcs @mcopy
        getbit
        rol a
        bcc @m1
        jsr big
@pages: jsr mpages
        beq @mend
@mcopy: tax
        clc
        adc fw_dst
        sta fw_dst
        bcs +
        dec fw_dst+1
        clc
+       lda fw_dst
        clc
        adc off
        sta cs
        lda fw_dst+1
        adc off+1
        sta cs+1
        txa
        eor #$ff
        tay
        iny
-       lda (cs),y
        sta (fw_dst),y
        iny
        bne -
        inc fw_dst+1
@mend:  getbit
        bcs @new
        jmp @lit
@new:   lda #1                  ; ---- match with a new offset: high byte ...
@o1:    getbit
        bcs @o2
        getbit
        rol a
        bcc @o1
        getbit                  ; 256 = the end (take its last bit, too)
        rts
@o2:    eor #$ff
        clc
        adc #1
        sec
        ror a
        sta off+1
        lda (fw_src),y          ; ... low byte, its bit 0 starts the length
        inc fw_src
        bne +
        inc fw_src+1
+       ror a
        sta off
        lda #1
        bcs @n2
@n1:    getbit
        rol a
        bcs @nbig
        getbit
        bcc @n1
@n2:    adc #0                  ; (C=1) length + 1
        bne @mcopy
        ldx #1
        stx len+1
        jmp @pages
@nbig:  jsr big
        clc
        adc #1
        bne @pj
        inc len+1
@pj:    jmp @pages

refill: tax                     ; C=1 on entry (the sentinel bit); keeps A
        lda (fw_src),y
        inc fw_src
        bne +
        inc fw_src+1
+       rol a
        sta bits
        txa
        rts

big:    ldx #1                  ; numbers of 256 and more: high byte in len+1
        stx len+1
-       getbit
        bcs bigrts
        getbit
        rol a
        rol len+1
        bcc -
bigrts: rts

mpages: pha                     ; copy len+1 pages from the match, Z = (A = 0) on exit
        clc
        lda fw_dst
        adc off
        sta cs
        lda fw_dst+1
        adc off+1
        sta cs+1
-       lda (cs),y
        sta (fw_dst),y
        iny
        bne -
        inc cs+1
        inc fw_dst+1
        dec len+1
        bne -
        pla
        rts
lpages: pha                     ; the same for literals
-       lda (fw_src),y
        sta (fw_dst),y
        iny
        bne -
        inc fw_src+1
        inc fw_dst+1
        dec len+1
        bne -
        pla
        rts

; end mark of a segment list: 0,0 = the part is complete, 1,0,address = more segments there
; (the build tool hides pieces of the last part in the gaps of the resident area)
fw_chain:
        lda fw_dst
        beq +
        iny
        lda (fw_src),y
        tax
        iny
        lda (fw_src),y
        sta fw_src+1
        stx fw_src
        jmp seg_next
+       lda #$35
        sta $01
        jmp entry
.assert * <= $1e00, "depacker too big"
