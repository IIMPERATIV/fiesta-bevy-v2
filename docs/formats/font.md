# Fonts: FontSet.shn, font.ini and TTF

`FontSet.shn` supplies authored font styles; `font.ini` is a small local
configuration file. `crates/fiesta-font` reads only what is needed to match an
authored family against an installed font; `game/src/menu/font.rs` owns the
runtime resolution chain.

## TTF `name` table

`ttf_family_names` scans the table directory for the `name` record, then reads
name IDs 1 and 16 (family). Platform 0 and 3 are UTF-16BE, other platforms are
treated as single-byte. Out-of-range offsets produce no name instead of a
panic. This preserves the measured behaviour of the original resolver.

`ttf_face_names` adds name IDs 2 and 17 (subfamily) and pairs the records per
`(platform, encoding, language)`. That is what matches an authored
`Lucida Sans Demibold Italic` to the installed `Lucida Sans` face with the
subfamily `Demibold Italic`. The OS scan reads only the table directory and
the `name` table, not the whole font file.

## font.ini

The measured form is `%s %d` per line. `#` is replaced with a space before the
family lookup (client converter `0x403C80`). The integer flag is stored as a
typed `UnprovenFontFlag`; its meaning is **not proven** and it is never used as
a bold, italic or file switch. The first non-zero flag is recorded on the
client UI font descriptor, but the selection is marked `FONT_INI_UNPROVEN`.

## Runtime chain

The chain is: client roots (`ressystem\<family>.ttf` and
`<family>.ttf`), installed OS fonts, then the documented `ressystem\rod.ttf`
fallback. `rod.ttf` and the Bevy default font are marked
`FallbackReason::FontIniUnproven`; a missing family is never a panic or a blank
label.

`FS_Size` is the raw authored value. The client passes it as the `CreateFontA`
height (`0x58232C`), but whether the value is pixels, points or a cell height
in a scaled UI is still open. The renderer uses the raw value with the marked
`FONT_INI_UNPROVEN` unit fallback.

`FS_Outline` has no equivalent in the Bevy text path. A requested outline is
`OutlineSupport::Unsupported { reason: VisualSignoffOpen }`.

## Menu UI font

The client default descriptor at `0x403C20` is `verdanab`, height 14, weight
400. The user requested on 2026-12-08 that the menu use **Tahoma 11 px** and
**pure white** for all text, even where the authored `FontSet` colour is black.
The runtime uses that user-authored override (`UI_FONT_SIZE` is
`ValueSource::Authored`); the measured client descriptor stays recorded here
for reference. The `FS_NamePanel` and `FS_GM` styles remain resolved for the
HUD and name-tag contexts.

The login caret bar is not text; it stays black so it remains visible on the
light input field.

`fiestadump` validates TTF magic `0x00010000`, `OTTO`, `true` and `ttcf`.
