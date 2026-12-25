; ONE MEGAHERTZ - part "title" (the opening)
;   bars 0-4   boot hijack: the BASIC screen types by itself, falls apart, the picture tube collapses
;   bars 4-7   ice chrome logo inside a rotating drum of raster tubes
;   bars 8-11  the chrome turns to gold; a cold and a fire drum turn against each other
;   the last 48 frames of the slot (from frame 1056): the chrome goes black, the tubes fold into one that fades
;
; The title picture is one cycle-exact program ("kernel") that covers raster lines 22-281, border included.
; It is written at run time by genk: every line gets its register writes at fixed cycles, and the cycles that
; are left over are filled with pieces of the work for the next frame (drawing the tubes, the glint).

.include "../fw/c64.inc"

K0      = 22                    ; first raster line of the kernel
NL      = 260                   ; number of raster lines (22-281)
HALF    = (NL-32)/2             ; radius of the drum in lines
T_HIT   = 384                   ; the title appears (frames since the downbeat of the part)
T_OUT   = 48                    ; the exit takes the last 48 frames of the slot (counted with fw_left)

; ---- memory (the glint tables are at $0200-$03ff, $3500-$37ff and $3e00-$3fff, see gtpage)
wave    = $0100                 ; $d016 values up to $01e3, read with PLA (the real stack comes down to about $01e7, see mkwave)
posl    = $0400                 ; position on the drum -> line table address
posh    = $0500
depl    = $0600                 ; position on the drum -> shading table address
deph    = $0700
ramps   = $3800                 ; 8 depths x 32 lines x 6 palettes: full, the glint tables follow at $3e00
bank    = $4000
chr1    = $4000                 ; ONE
chr2    = $4800                 ; MEGAHERTZ
gdummy  = $5a80                 ; 64 zeros: a column where the glint does nothing, a black tube
dotspr  = $5ac0                 ; sprite for the dying picture tube
scr     = $5000
txf     = $5400                 ; double height font: characters 128-255 of the set at $5000
lists   = $5400                 ; phase 1: falling letters, 3 pages
tab     = $5800                 ; 2 x NL colours, the two buffers interleaved
c22     = $5b00                 ; one chrome colour per line
c23     = $5b80
scr1    = $6000                 ; phase 1: two screens and a character set
scr2    = $6800                 ; (letters below the picture may write to $6400 and $6c00)
kernel  = $5c00                 ; ends at $8038
chs     = $7000

gmap    = lists                 ; screen code -> first of its 7 characters
age     = lists+$100            ; a letter in the air: frames, 0 = free entry
slo     = age+80                ; where it came from
shi     = slo+80
sc      = shi+80                ; its character
ct      = sc+80                 ; column: free for the next letter after this frame
clo     = ct+40                 ; where to look for the next one
chi     = clo+40

R1      = 1                     ; first text row of ONE
R2      = 9                     ; first text row of MEGAHERTZ
RT      = 18                    ; text rows 18/19 and 21/22
TCOL    = 6

; ---- zero page
.virtual $20
p0:     .res 2
p1:     .res 2
p2:     .res 2
p3:     .res 2
cnt:    .res 1
col:    .res 1
row:    .res 1
tmp:    .res 1
tmp2:   .res 1
; phase 1
cptr:   .res 2                  ; cursor on the screen
lptr:   .res 2                  ; start of the line with the cursor
tsp:    .res 1
tnext:  .res 1
dacc:   .res 2
rate:   .res 2
ft:     .res 1
bh:     .res 1                  ; hidden screen: 0 or 8
slot:   .res 1
ngl:    .res 1
font8:  .res 8                  ; one letter
ck:     .res 1                  ; collapse step
evi:    .res 1
c1:     .res 1
c2:     .res 1
hh:     .res 1
itm:    .res 1
itm2:   .res 1
; generator
gp:     .res 2
gu:     .res 2
gt:     .res 2
gy:     .res 1
bud:    .res 1
gty:    .res 1
gnt:    .res 1
gbad:   .res 1
gdef:   .res 1
gsp:    .res 1
gci:    .res 1
grow:   .res 1
gln:    .res 1
ulen:   .res 1
gtube:  .res 1
gkey:   .res 1
gm:     .res 1
gll:    .res 1                  ; glint: line, line in Y, operation, table
gly:    .res 1
glo:    .res 1
gls:    .res 1
.endv
.virtual $60
; title
bufx:   .res 1                  ; buffer on screen (0/1)
bufy:   .res 1                  ; the other one
dst:    .res 2
ram:    .res 2
idx:    .res 8                  ; drum position of tube 0-7
pall:   .res 8
palh:   .res 8
gpt:    .res 12                 ; addresses of the 6 character columns around the glint
gnp:    .res 2                  ; the next column
gpos:   .res 1                  ; frames since the glint entered the word
obt:    .res 1                  ; beat of the last frame
chofs:  .res 1
chsel:  .res 1                  ; 0 ice, 128 gold
wph:    .res 1
spsv:   .res 1
vmin:   .res 1
zero:   .res 1
safe:   .res 3
bt:     .res 1                  ; beats since the hit (28 and 29: the exit)
r:      .res 1
sp16:   .res 2
ac16:   .res 2
rva:    .res 1
rvb:    .res 1
tlev:   .res 1
ttgt:   .res 1
twi:    .res 1
form:   .res 1
.endv

* = $2000
part_main:
        jsr fw_wait_start
        jsr boot_hijack
        jmp title

.include "p1.inc"
.include "p2.inc"
.include "genk.inc"

.print "code end", *
.assert * <= $3500, "code too long"

* = chr1
        .incbin "data/logo1.bin"
* = chr2
        .incbin "data/logo2.bin"

part_memend = $8040             ; the generated kernel is the highest (ends at $8038)
.assert part_memend <= $8400, "memory limit"
