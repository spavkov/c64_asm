.assert * <= $1e00, "music too big (limit $1e00)"
* = $1e00
fw_font:
        .include "font.inc"
.assert * == $2000, "font size"
