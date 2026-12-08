---
id: FONT-002
title: Font resolution and authored styles
category: ui
status: done
priority: p4
closed: 2026-12-08
depends_on: [FONT-001]
evidence:
  - crates/fiesta-links/src/font.rs
  - crates/fiesta-font/src/lib.rs
  - game/src/menu/font.rs
  - game/src/menu/assets.rs
  - docs/formats/font.md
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

## Result

Implemented (2026-12-08). `game/src/menu/font.rs` owns the runtime chain:

- `FontSet.shn` is read through `MenuAssetId::FontSet` and
  `fiesta_links::font::styles`; both authored styles are exposed as
  `ResolvedFontStyle`.
- `font.ini` is parsed as `%s %d` with `#` -> space. The integer flag is a
  typed `UnprovenFontFlag` with `FontIniUnproven`; it is never used as a bold,
  italic or file switch.
- `crates/fiesta-font` now also reads name IDs 2/17 and returns
  family/subfamily pairs. The OS scan reads only the table directory and
  `name` table, not the whole font.
- Resolution order is client roots (`ressystem/<family>.ttf` and
  `<family>.ttf`), OS fonts, then `ressystem/rod.ttf`; a missing file is
  `DefaultFont`, all marked `FontIniUnproven`.
- `MenuAssetId` gains `FontSet`, `FontIni`, `FontRod` and `FontWhitrabt`.
  `MenuAssetMap::resolve_font_family` keeps the family path construction in
  the registry.
- The measured client UI descriptor from `0x403C20` is recorded separately:
  `verdanab`, height 14, weight 400. FONT-003 replaces the menu context with
  the user-requested Tahoma 11/white override; the `FontSet` styles remain
  available for HUD/name-tag contexts.
- `FS_Size` is the raw authored value with the marked `FONT_INI_UNPROVEN` unit.
  `FS_Outline` is `Unsupported { reason: VisualSignoffOpen }`.

## Verification

- `cargo test -p fiesta-game`: 90 passed. Tests cover `font.ini` parsing and
  the unproven flag, family/subfamily matching, client root order, OS face
  matching, the rod fallback reason, the default-font fallback, `FS_Size` and
  outline fallbacks, the Tahoma override, and the text-font fields.
- `cargo test -p fiesta-font`: 5 passed for family/subfamily table parsing.
- `MENU_FONT_TRACE=1` on COMPACT reports `FS_NamePanel -> verdana.ttf` (25),
  `FS_GM -> LSANSDI.TTF` (18), and the UI descriptor `Tahoma` (11/400) with
  `ini_flag=1`.
- `tools/verify` is green.
