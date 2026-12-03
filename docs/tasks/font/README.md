# Font category

## Current state

- `crates/fiesta-font` parses TTF.
- The old font modules were removed with the game-crate reset.
- The menu currently has no authored font path.

## Open

- Font INI parsing and the authored font mapping.
- Runtime text rendering and glyph atlas.
- UI text layout with the authored sizes.

## Rules

- Font metrics are authored or marked `FONT_INI_UNPROVEN`.
- No calibrated font size.
