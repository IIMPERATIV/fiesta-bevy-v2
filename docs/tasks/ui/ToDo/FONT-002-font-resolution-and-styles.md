---
id: FONT-002
title: Font resolution and authored styles
category: ui
status: todo
priority: p4
depends_on: [FONT-001]
evidence:
  - crates/fiesta-links/src/font.rs
  - crates/fiesta-font/src/lib.rs
  - docs/formats/font.md
  - game/src/menu/assets.rs
acceptance:
  - FontSet.shn rows become typed styles and resolve to an installed font file
  - font.ini is parsed as measured (`%s %d`, `#` becomes a space); its integer flag stays marked unproven
  - resolution order is client roots, OS fonts, then the documented rod.ttf fallback
  - a missing style or font is a typed error or marked fallback, never a panic
  - unit tests cover family matching, root order and the fallback reason
  - cargo test, taskboard check and tools/verify are green
---

# FONT-002 Font resolution and authored styles

## Context

`FontSet.shn` is already parsed by `fiesta-links::font::styles`, but no game
code consumes it. `fiesta-font` only reads TTF family names. The account screen
uses Bevy's default font and hardcoded pixel sizes.

The audit in `FONT-001` records two authored styles:

- `FS_NamePanel`: `verdana`, size 25 in both 2015 profiles.
- `FS_GM`: `Lucida Sans Demibold Italic`, size 18 in COMPACT and 16 in the
  Legacy 2015 DE profile.

`font.ini` is a two-line `%s %d` file. The binary parser at `0x404030` reads it
and converts `#` to a space before font lookup. The integer flag is stored in a
global bool; its meaning is not proven.

## Scope

- Load `FontSet.shn` through the active profile and expose the authored styles.
- Parse `font.ini` with the measured `%s %d` form and `#` -> space conversion.
  Keep the integer flag as a marked unproven value, not a guessed bold/italic
  switch.
- Resolve a family through the menu client roots, then installed OS fonts, then
  the documented `ressystem\rod.ttf` fallback.
- Add client font files to `MenuAssetId`/`MenuAssetMap` instead of building
  paths in a new module.
- Return a typed style result with the resolved file, family, source and any
  fallback reason.
- Do not render text or change UI layout in this task.

## Out of scope

- Text rendering and layout (`FONT-003`).
- Character-name validation and SHN rule changes.
- Shine-era encrypted font files (`shinefontfileencrypt`).
- Per-profile font switching UI.
