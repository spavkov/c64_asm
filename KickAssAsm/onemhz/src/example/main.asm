; Minimal part: text screen in VIC bank 1, caption in the opened bottom border, fade in/out.
.include "../fw/c64.inc"

bank    = $4000
screen  = bank+$0400
chars   = bank+$0800
sprites = bank+$1000            ; 8 caption sprites = $200 bytes

* = $2000
part_main:
        ; ---- set up while the screen is still blank (display is off, border keeps its colour)
        lda #0
        sta VIC_BORDER
        sta VIC_BG0
        sta bank+$3fff          ; idle byte shown in the opened borders
        lda #2
        sta CIA2_PRA            ; VIC bank $4000
        lda #$12
        sta VIC_MEM             ; screen +$0400, chars +$0800
        ldx #0
-       lda #$20
        sta screen,x
        sta screen+$100,x
        sta screen+$200,x
        sta screen+$2e8,x
        lda #LBLUE
        sta COLRAM,x
        sta COLRAM+$100,x
        sta COLRAM+$200,x
        sta COLRAM+$2e8,x
        lda fw_font,x
        sta chars,x
        lda fw_font+$100,x
        sta chars+$100,x
        lda #0
        sta sprites,x
        sta sprites+$100,x
        inx
        bne -
        ldx #hello_end-hello-1
-       lda hello,x
        sta screen+12*40+10,x
        dex
        bpl -
        ; caption
        lda #<cap
        sta fw_src
        lda #>cap
        sta fw_src+1
        lda #<sprites
        ldx #>sprites
        ldy #0
        jsr fw_sprtext
        ldx #7
-       txa
        clc
        adc #(sprites-bank)/64
        sta screen+$3f8,x
        dex
        bpl -
        lda #<every_frame
        ldx #>every_frame
        jsr fw_sethook          ; called by the interrupt after fw_tick
        ; ---- show it exactly on the downbeat
        jsr fw_wait_start
        lda #$1b
        sta VIC_CR1
        sta fw_cr1              ; also opens the top/bottom border from now on
        lda #$ff
        sta VIC_SPREN
        lda #252                ; standard caption position, inside the opened bottom border
        ldx #GREY
        jsr fw_caption
loop:   jsr fw_wait_frame
        jsr fw_over
        bne loop
        ; ---- leave with a black screen
        lda #0
        sta fw_cr1
        lda #$0b
        sta VIC_CR1
        rts

every_frame:
        lda fw_bfrm
        lsr a
        lsr a
        tax
        lda flash,x
        sta COLRAM+12*40+10
        rts
flash:  .byte WHITE, CYAN, LBLUE, BLUE, BLUE, BLUE
hello:  .scr "HELLO FROM A PART"
hello_end:
cap:    .scr "  24 CHARACTERS CAPTION "
        .byte $ff

part_memend = $5400             ; highest RAM address used at run time, plus one
