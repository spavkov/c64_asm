BasicUpstart2(start)

// Raster bars and a one-character-high smooth scroller.
// PAL timing: the three IRQs restore the normal screen, enable the scrolling
// window after the upper bar, then restore the screen after the lower bar.

// https://www.youtube.com/watch?v=MVsJ7_Hrwi8

.const SCREEN = $0400
.const COLOR_RAM = $d800
.const SCROLL_ROW = 13
.const SCROLL_SCREEN = SCREEN + SCROLL_ROW * 40
.const SCROLL_COLOR = COLOR_RAM + SCROLL_ROW * 40

.const VIC_CONTROL_1 = $d011
.const VIC_RASTER = $d012
.const VIC_CONTROL_2 = $d016
.const VIC_IRQ_STATUS = $d019
.const VIC_IRQ_ENABLE = $d01a
.const BORDER_COLOR = $d020
.const BACKGROUND_COLOR = $d021

.const IRQ_VECTOR_LO = $fffe
.const IRQ_VECTOR_HI = $ffff
.const CIA1_IRQ = $dc0d
.const CIA2_IRQ = $dd0d

.const BLACK = $00
.const WHITE = $01
.const SPACE = $20

.const D011_TEXT_MODE = $1b
.const D016_40_COLUMNS = $c8
.const D016_38_COLUMNS = $c0

.const TOP_IRQ_LINE = $30
.const UPPER_BAR_PRE_LINE = $84
.const LOWER_BAR_PRE_LINE = $ac
.const BAR_COLOR_COUNT = 5
.const FADE_COLOR_COUNT = 8

.const SCROLL_POINTER = $fb
.const SCROLL_POINTER_HI = SCROLL_POINTER + 1

* = $4000 "Raster Bars and Smooth Scroller"

start:
	sei

	lda #$35
	sta $01                     // RAM vectors, I/O visible

	lda #BLACK
	sta BORDER_COLOR
	sta BACKGROUND_COLOR

	lda #D011_TEXT_MODE
	sta VIC_CONTROL_1
	lda #D016_40_COLUMNS
	sta VIC_CONTROL_2

	jsr clearScreen
	jsr resetScrollPointer
	jsr fillScrollRow

	lda #7
	sta fineScroll
	lda #0
	sta fadeDelay
	sta fadeIndex

	lda #<irqTop
	sta IRQ_VECTOR_LO
	lda #>irqTop
	sta IRQ_VECTOR_HI
	lda #TOP_IRQ_LINE
	sta VIC_RASTER

	lda #$7f
	sta CIA1_IRQ
	sta CIA2_IRQ
	lda CIA1_IRQ
	lda CIA2_IRQ

	lda #$ff
	sta VIC_IRQ_STATUS
	lda #$01
	sta VIC_IRQ_ENABLE

	cli

mainLoop:
	jmp mainLoop

// Keep the upper part of the display in its normal, stationary mode.
irqTop:
	pha
	txa
	pha
	tya
	pha

	lda #$01
	sta VIC_IRQ_STATUS

	lda #D016_40_COLUMNS
	sta VIC_CONTROL_2

	lda #<irqUpperBar
	sta IRQ_VECTOR_LO
	lda #>irqUpperBar
	sta IRQ_VECTOR_HI
	lda #UPPER_BAR_PRE_LINE
	sta VIC_RASTER

	pla
	tay
	pla
	tax
	pla
	rti

// Draw the upper bar, then enable 38-column fine scrolling.
irqUpperBar:
	pha
	txa
	pha
	tya
	pha

	lda #$01
	sta VIC_IRQ_STATUS

	ldx #0
!bar:
	jsr waitForNextRasterLine
	lda upperBarColors,x
	sta BORDER_COLOR
	sta BACKGROUND_COLOR
	inx
	cpx #BAR_COLOR_COUNT
	bne !bar-

	lda fineScroll
	ora #D016_38_COLUMNS
	sta VIC_CONTROL_2

	lda #<irqLowerBar
	sta IRQ_VECTOR_LO
	lda #>irqLowerBar
	sta IRQ_VECTOR_HI
	lda #LOWER_BAR_PRE_LINE
	sta VIC_RASTER

	pla
	tay
	pla
	tax
	pla
	rti

// Draw the lower bar, restore 40 columns, and prepare the next scroll frame.
irqLowerBar:
	pha
	txa
	pha
	tya
	pha

	lda #$01
	sta VIC_IRQ_STATUS

	ldx #0
!bar:
	jsr waitForNextRasterLine
	lda lowerBarColors,x
	sta BORDER_COLOR
	sta BACKGROUND_COLOR
	inx
	cpx #BAR_COLOR_COUNT
	bne !bar-

	lda #D016_40_COLUMNS
	sta VIC_CONTROL_2

	jsr updateScroll
	jsr updateFader

	lda #<irqTop
	sta IRQ_VECTOR_LO
	lda #>irqTop
	sta IRQ_VECTOR_HI
	lda #TOP_IRQ_LINE
	sta VIC_RASTER

	pla
	tay
	pla
	tax
	pla
	rti

// Entered on the line before a bar; this aligns each color to a new scanline.
waitForNextRasterLine:
	lda VIC_RASTER
!wait:
	cmp VIC_RASTER
	beq !wait-
	rts

// Display all eight fine-scroll positions, then move the character row.
updateScroll:
	lda fineScroll
	beq !shift+
	dec fineScroll
	rts
!shift:
	jsr shiftScrollRow
	lda #7
	sta fineScroll
	rts

shiftScrollRow:
	ldx #0
!loop:
	lda SCROLL_SCREEN + 1,x
	sta SCROLL_SCREEN,x
	inx
	cpx #39
	bne !loop-

	jsr nextScrollCharacter
	sta SCROLL_SCREEN + 39
	lda #WHITE
	sta SCROLL_COLOR + 39
	rts

// A 16-bit zero-page pointer allows the message to exceed 256 bytes.
nextScrollCharacter:
	ldy #0
	lda (SCROLL_POINTER),y
	bne !character+
	jsr resetScrollPointer
	lda (SCROLL_POINTER),y
!character:
	pha
	inc SCROLL_POINTER
	bne !pointerAdvanced+
	inc SCROLL_POINTER_HI
!pointerAdvanced:
	pla

	// Convert uppercase PETSCII/ASCII letters to C64 screen codes.
	cmp #$41
	bcc !done+
	cmp #$5b
	bcs !done+
	sec
	sbc #$40
!done:
	rts

resetScrollPointer:
	lda #<scrollText
	sta SCROLL_POINTER
	lda #>scrollText
	sta SCROLL_POINTER_HI
	rts

fillScrollRow:
	ldx #0
!loop:
	jsr nextScrollCharacter
	sta SCROLL_SCREEN,x
	lda #WHITE
	sta SCROLL_COLOR,x
	inx
	cpx #40
	bne !loop-
	rts

// Change the final upper-bar scanline through a blue fade palette.
updateFader:
	inc fadeDelay
	lda fadeDelay
	cmp #6
	bne !done+

	lda #0
	sta fadeDelay
	ldx fadeIndex
	lda fadeColors,x
	sta upperBarFlash
	inx
	cpx #FADE_COLOR_COUNT
	bne !storeIndex+
	ldx #0
!storeIndex:
	stx fadeIndex
!done:
	rts

clearScreen:
	ldx #0
!first768:
	lda #SPACE
	sta SCREEN,x
	sta SCREEN + 256,x
	sta SCREEN + 512,x
	lda #WHITE
	sta COLOR_RAM,x
	sta COLOR_RAM + 256,x
	sta COLOR_RAM + 512,x
	inx
	bne !first768-

	ldx #0
!last232:
	lda #SPACE
	sta SCREEN + 768,x
	lda #WHITE
	sta COLOR_RAM + 768,x
	inx
	cpx #232
	bne !last232-
	rts

upperBarColors:
	.byte 9, 8, 7, WHITE
upperBarFlash:
	.byte BLACK

lowerBarColors:
	.byte WHITE, 7, 8, 9, BLACK

fadeColors:
	.byte 6, 14, 3, WHITE, 3, 14, 6, BLACK

scrollText:
	.text "   WELCOME TO THE RASTER BARS AND SMOOTH SCROLLING DEMO.   "
	.text "THE VIC-II SHIFTS THIS TEXT ONE PIXEL AT A TIME WHILE IRQ-DRIVEN "
	.text "COLOR BARS MARK THE SCROLLING WINDOW.   "
	.byte 0

fineScroll:
	.byte 7
fadeDelay:
	.byte 0
fadeIndex:
	.byte 0
