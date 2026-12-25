; ---------------------------------------------------------------- kernel generator
; One line of the kernel runs from cycle 57 of the line before to cycle 56:
;   57 sta $d020   61 sta $d021 (both in the horizontal blanking)
;   logo lines:    2 lda c22,y  6 sta $d022  10 lda c23,y  14 sta $d023 (before column 2)
;                  45 pla  49 sta $d016 (after column 36, valid for the next line)
;   last 4 or 8 cycles: load the colour of the next line
; Lines on which the VIC fetches characters stop the CPU from cycle 12 to 54; the load instruction
; simply straddles that gap. Everything else is filled with units of the work stream (or waits).

LDAX    = $bd
LDAY    = $b9
LDYX    = $bc
STAA    = $8d
STAX    = $9d

genk:   lda #<kernel
        sta gp
        lda #>kernel
        sta gp+1
        lda #<tab
        sta gt
        lda #>tab
        sta gt+1
        lda #<stream
        sta gu
        lda #>stream
        sta gu+1
        ldx #0
        stx gty
        stx gnt
        stx gbad
        stx gdef
        stx gsp
        stx gci
        stx glo
        lda #4
        sta gll
        lda #51-K0              ; upper border
        ldx #8
        stx gtube
        dex
        stx gkey
        ldx #4
        stx gm
        jsr plain
        lda #0
        sta grow
@row:   ldx grow
        lda rowty,x
        sta gty
        sta gnt
        lda #0
        sta gln
@line:  ldx #0
        lda gln
        bne +
        inx                     ; first line of a row: bad line
+       stx gbad
        ldx #0
        cmp #1
        bne +
        ldy grow                ; split registers in the two empty rows
        lda rowsp,y
        tax
        bne @sp
+       cmp #7
        bne @sp
        ldy grow
        lda rowty+1,y
        sta gnt
        cmp #1
        bne @sp
        cmp gty
        beq @sp
        ldx #1                  ; the logo starts below: Y = chrome offset
@sp:    stx gsp
        jsr seg
        inc gln
        lda gln
        cmp #8
        bne @line
        inc grow
        lda grow
        cmp #25
        bne @row
        lda #0
        sta gsp
        sta gty
        sta gnt
        lda #K0+NL-251          ; lower border
        jsr plain
        ; ---- epilogue: the load of the last line fetched black
        jsr outcol
        lda #$4c
        ldx #<kret
        ldy #>kret
        jmp e3

plain:  sta gln
-       jsr seg
        dec gln
        bne -
        rts

outcol: lda #STAA
        ldx #$20
        ldy #$d0
        jsr e3
        lda #STAA
        ldx #$21
        ldy #$d0
        jmp e3

; ---- one line
seg:    jsr outcol
        lda gbad
        beq @normal
        ; ---- bad line: 12 cycles in all
        lda #1
        sta gdef                ; the buffer cell is cleared one line later
        lda gty
        beq @bplain
        cmp #1
        bne @bglass
        jsr chrome1
        jsr load
        jmp @adv
@bplain:
        lda #0
        sta gdef
        lda #$a5                ; lda zero
        jsr eb
        lda #zero
        jsr eb
        jsr clr
        jsr load
        jmp @adv
@bglass:
        jsr load
        lda #4
        jsr pad
        jmp @adv

@normal:
        lda #63-8-4-7           ; minus load, minus clear
        ldx gnt
        cpx #2
        bne +
        lda #63-8-8-7
+       sta bud
        lda gty
        cmp #1
        bne +
        jsr chrome1
        lda #LDAY
        ldx #<c23
        ldy #>c23
        jsr chrome
        lda #STAA
        ldx #$23
        ldy #$d0
        jsr e3
        lda #24
        jsr less
+       lda #$a9                ; lda #0
        jsr eb
        lda #0
        jsr eb
        lda gdef
        beq +
        lda gt                  ; also the cell of the bad line above
        sec
        sbc #2
        tax
        lda gt+1
        sbc #0
        tay
        lda #STAX
        jsr e3
        lda #0
        sta gdef
        lda #5
        jsr less
+       jsr clr
        lda gsp
        beq @fill
        cmp #1
        bne @regs
        lda #3
        jsr less
        jmp @fill
@regs:  tax                     ; register writes at the top of an empty row
@reg:   lda split,x
        beq @fill
        pha
        lda #$a9
        jsr eb
        lda split+1,x
        jsr eb
        pla
        stx cnt
        tax
        ldy #$d0
        lda #STAA
        jsr e3
        lda #6
        jsr less
        ldx cnt
        inx
        inx
        bne @reg
@fill:  lda gty
        cmp #1
        bne @unit
        lda #3                  ; logo: Y has to be restored
        jsr less
        ; ---- units of the work stream, as many as fit
@unit:  ldy #0
        lda (gu),y
        beq @full
        bmi @tube
        cmp #GLINT
        bne +
        jsr glint
@full:  jmp @wait
+
        sta tmp
        lda bud
        sec
        sbc tmp
        bcc @full
        cmp #1
        beq @full
        sta bud
        iny
        lda (gu),y
        sta ulen
        ldy #4
-       lda (gu),y
        jsr eb
        iny
        cpy ulen
        bne -
        ldy #2
        lda (gu),y
        sec
        sbc #1
        beq @next
        sta (gu),y
        bne @again
@skip:  lda #1
        bne +
@next:  lda ulen
+       clc                     ; next unit
        adc gu
        sta gu
        bcc @unit
        inc gu+1
        bne @unit
@again: inc u_row+5             ; the same unit again: next line of the tube
        inc u_row+5
        bne @unit
@tube:                          ; the same five units for the next tube, far tubes first: 4 3 5 2 6 1 7 0
        dec gtube
        beq @skip
        lda gkey
        sec
        sbc gm
        sta gm
        lda gkey
        eor #7^8
        sta gkey
        lda gm
        clc
        adc #idx
        sta stream+5
        sta u_hi+5
        sta u_dep+5
        sta u_deh+5
        adc #8
        sta u_dep+10
        adc #8
        sta u_deh+10
        lda #32
        sta u_row+2
        lda #0
        sta u_row+5
        lda #<stream
        sta gu
        lda #>stream
        sta gu+1
        jmp @unit
@wait:  lda bud
        jsr pad
        lda gty
        cmp #1
        bne +
        lda #$a4                ; ldy chofs, pla, sta $d016
        jsr eb
        lda #chofs
        jsr eb
        lda #$68
        jsr eb
        lda #STAA
        ldx #$16
        ldy #$d0
        jsr e3
+       lda gsp
        cmp #1
        bne +
        lda #$a4
        jsr eb
        lda #chofs
        jsr eb
+       jsr load
@adv:   lda gt
        clc
        adc #2
        sta gt
        bcc +
        inc gt+1
+       lda grow
        beq +
        inc gci                 ; line inside the logo area (also counts the gap)
+       rts

; load the colour of the next line
load:   lda gt
        clc
        adc #2
        tax
        lda gt+1
        adc #0
        tay
        lda gnt
        cmp #2
        beq +
        lda #LDAX
        jmp e3
+       lda #LDYX
        jsr e3
        lda #LDAY
        ldx #<dim
        ldy #>dim
        jmp e3

clr:    lda #STAX
        ldx gt
        ldy gt+1
        jmp e3

chrome1:
        lda #LDAY
        ldx #<c22
        ldy #>c22
        jsr chrome
        lda #STAA
        ldx #$22
        ldy #$d0
        jmp e3
chrome: pha                     ; table + line
        txa
        clc
        adc gci
        tax
        pla
        jmp e3

less:   sta tmp
        lda bud
        sec
        sbc tmp
        sta bud
        rts

; ---- glint: a diagonal band, one column wide, in which the letters swap their two colours. From frame to
; frame it moves one column, so in every line the byte behind the old band, the one between and the
; new one change in part, completely and in part. As many of these changes as fit into the line:
glint:  ldy #$ff
        sty gly
@op:    lda gll                 ; the band leans by one pixel pair every 4 lines
        and #$0c
        lsr a
        lsr a
        eor #$ff
        clc
        adc #5
        tax                     ; X = 1-4 pixel pairs in the last byte
        ldy glo
        beq @first
        dey
        bne @tab
        ldx #4
        bne @tab
@first: cpx #4
        beq @next               ; the band starts with a whole byte
        inx
        inx
        inx
        inx
@tab:   stx gls
        ldx #18
        lda gll
        cmp gly
        beq +
        ldx #20
+       stx tmp
        lda bud
        sec
        sbc tmp
        bcc @out
        adc #2                  ; (C=1) the last 3 cycles are needed once
        sta bud
        cpx #20
        bne +
        lda #$a0                ; ldy #line
        jsr eb
        lda gll
        sta gly
        jsr eb
+       lda gll
        lsr a
        lsr a
        lsr a
        lsr a
        eor #3
        clc
        adc glo
        asl a
        adc #gpt
        sta tmp
        lda #$b3                ; lax (column),y
        jsr eb
        lda tmp
        jsr eb
        ldx gls
        ldy gtpage-1,x
        ldx #0
        lda #$bd                ; lda table,x
        jsr e3
        lda #$91                ; sta (column),y
        jsr eb
        lda tmp
        jsr eb
@next:  inc glo
        lda glo
        cmp #3
        bne @op
        lda #0
        sta glo
        ldx gll
        inx
        cpx #26                 ; not at the horizon, it is bright anyway
        bne +
        ldx #30
+       stx gll
        cpx #50
        beq +
        jmp @op
+       inc gu                  ; done
        bne @out
        inc gu+1
@out:   lda gly
        bmi +
        lda #$a6                ; ldx bufx
        jsr eb
        lda #bufx
        jsr eb
        lda #3
        jmp less
+       rts

; wait A cycles (not 1)
pad:    tax
@l:     beq @out
        cpx #6
        beq @six
        cpx #8
        bcc @small
@six:   lda #$c1                ; cmp (safe,x): 6 cycles, 2 bytes
        jsr eb
        lda #safe
        jsr eb
        txa
        sbc #6                  ; (C=1)
        tax
        jmp @l
@small: txa
        lsr a
        bcc @even
        lda #$24                ; bit safe: 3 cycles
        jsr eb
        lda #safe
        jsr eb
        dex
        dex
        dex
        beq @out
@even:  lda #$ea
        jsr eb
        dex
        dex
        bne @even
@out:   rts

e3:     jsr eb                  ; A, X, Y
        txa
        jsr eb
        tya
eb:     sty gy
        ldy #0
        sta (gp),y
        ldy gy
        inc gp
        bne +
        inc gp+1
+       rts

; row types: 0 tubes only, 1 logo, 2 behind the text (darkened)
rowty:  .byte 0, 1,1,1,1,1,1,1, 0, 1,1,1,1,1,1,1, 0, 2,2,2,2,2,2, 0,0, 0
rowsp:  .fill 8,0
        .byte 2                 ; row 8
        .fill 7,0
        .byte 5                 ; row 16
        .fill 8,0
split   = * - 2                 ; register, value
        .byte $18,$42,0
        .byte $18,$44,$16,$08,0

; ---------------------------------------------------------------- the work stream
; cycles, length with this header, repeat, 0, code
stream: .byte 13, u_hi-stream, 1,0
        ldy idx+4
        lda posl,y
        ora bufy
        sta dst
u_hi:   .byte 10, u_dep-u_hi, 1,0
        ldy idx+4
        lda posh,y
        sta dst+1
u_dep:  .byte 13, u_deh-u_dep, 1,0
        ldy idx+4
        lda depl,y
        ora pall+4
        sta ram
u_deh:  .byte 13, u_row-u_deh, 1,0
        ldy idx+4
        lda deph,y
        ora palh+4
        sta ram+1
u_row:  .byte 13, u_rowe-u_row, 32,0
        ldy #0
        lda (ram),y
        sta (dst),y
u_rowe: .byte $ff
GLINT   = $7f
        .byte GLINT,0
