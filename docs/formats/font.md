# Fonts: FontSet.shn, font.ini and TTF

`FontSet.shn` supplies authored font styles; `font.ini` is a small local
configuration file. `crates/fiesta-font` reads only what is needed to match
an authored family against an installed font.

## TTF `name` table

`ttf_family_names` scans the table directory for the `name` record, then
reads name IDs 1 and 16 (family). Platform 0 and 3 are UTF-16BE, other
platforms are treated as single-byte. Out-of-range offsets produce no name
instead of a panic. This preserves the measured behaviour of the original
resolver.

The runtime resolver chain is: client folder, OS fonts, then a marked
fallback to `ressystem\rod.ttf` (TWEAK U4, D0087). The fallback is still
marked because the `font.ini` semantics are not proven.

`fiestadump` validates TTF magic `0x00010000`, `OTTO`, `true` and `ttcf`.
