# The assembler in c64tool

Multi-pass 6502/6510 assembler. One source file per output; use `.include`.

## Lines
- `label:` global label. `@name:` local label, valid until the next global label in the same scope.
  **Any global label starts a new local scope**, so do not put a global label between `@x:` and its use.
- `+` / `-` anonymous labels at line start; refer to them with `bne -`, `beq +`, `bcs ++` (second next `+`).
  The label itself is always a single `+` or `-`.
- `name = expr` constant. `name := expr` re-assignable variable (assigns the visible outer variable if there is one).
- `* = expr` sets the program counter. Comments: `;` or `//`.
- Mnemonics are lower or upper case. Illegal opcodes: slo rla sre rra sax lax dcp isc anc alr arr sbx las, nop with operand.
- Zero page addressing is chosen automatically when the symbol is **already defined above**; force with `lda.b x` (zp) or `lda.w x` (absolute).
  Define zero page variables before the code that uses them.
- A label inside a macro or `.rept` body is private to that expansion. `label::` (double colon) makes it global.

## Expressions
Floating point. Truncated (floor) when written to a byte/word. Numbers: `$ff %1010 12 1.5 'a'`.
Operators (C-like, but `& ^ |` bind tighter than comparisons): `|| && == != < > <= >= | ^ & << >> + - * / % ~ ! -`, `c ? a : b`.
`<expr` low byte, `>expr` high byte, both apply to the **whole** rest of the expression: `<label+1` = `<(label+1)`.
`/` is real division (use `floor(a/b)` when you need an integer inside a longer expression). `*` alone = program counter.
Functions: sin cos tan atan2(y,x) sqrt exp log pow abs floor ceil round min(a,b) max(a,b) pi() rnd(n) (repeatable, 0..n-1) defined(sym) cyc().
`.byte` accepts -128..255.

## Directives
| | |
|---|---|
| `.byte .word .text "ascii" .scr "SCREEN CODES"` | data; `.scr` converts to screen codes (upper case) |
| `.fill n[,v]` `.align n[,v]` `.res n` | `.res` reserves without output |
| `.incbin "file"[,offset[,length]]` `.include "file"` | paths relative to the source file |
| `.rept n[,i]` … `.endr` | i counts from 0 |
| `.if e` `.elseif e` `.else` `.endif` | |
| `.macro name a,b=5` … `.endm` | call: `name 1,2`; expression arguments only; define before use |
| `.virtual [addr]` … `.endv` | labels without output (variables, buffers) |
| `.logical addr` … `.here` | assemble for another address (code to be copied) |
| `.assert e,"text"` `.print "text",e` | |
| `.samepage` … `.endsamepage` | error if code or a branch crosses a page |
| `.cycstart`, `cyc()`, `.wait n` | cycle counting: `.cycstart` clears a counter, `cyc()` is the sum of the base cycles since then (branches count 2 = not taken, page crossings not counted), `.wait n` emits n cycles (n≠1) of nop/bit $ea without changing registers. Typical: `.wait 63-cyc()` |

The listing (`out/x.lst`) shows address, bytes and cycles for every instruction.
