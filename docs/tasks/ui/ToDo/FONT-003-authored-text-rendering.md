---
id: FONT-003
title: Authored text rendering and layout
category: ui
status: todo
priority: p4
depends_on: [FONT-002]
evidence:
  - game/src/menu/account.rs
  - game/src/menu/startup.rs
  - crates/fiesta-links/src/font.rs
  - docs/formats/font.md
acceptance:
  - account and startup text use the resolved authored style instead of Bevy's default font
  - family, size, colour, bold and italic reach the rendered text; outline is applied or explicitly marked unsupported
  - font metrics and line placement are authored, measured or carry a stable fallback
  - no calibrated font size is introduced
  - a missing style or font produces a visible marked fallback, not a blank label or panic
  - captures at 4:3 and a wide window plus cargo test and tools/verify are green
---

# FONT-003 Authored text rendering and layout

## Context

`FONT-002` resolves `FontSet.shn` styles and their font files. The account and
startup text still use Bevy's default font with hardcoded `16`/`18` px sizes.

The authored styles use raw `FS_Size` values. Whether they are pixels or points
is still open (W10/U4); this task may use the raw value only with a marked
`FONT_INI_UNPROVEN` fallback. `FS_Outline` has no equivalent in the current
text path and must be applied explicitly or marked unsupported.

## Scope

- Replace the default font in `account.rs` and `startup.rs` with the resolved
  authored style.
- Apply family, size, colour, bold and italic.
- Apply outline if the renderer supports it; otherwise expose a stable fallback
  reason and document the visual difference.
- Keep line height and label placement authored or marked; no calibrated font
  size and no scene-specific text rules.
- Use known `FS_Index` entries only. An unknown text context is a marked
  fallback, not a guessed style.
- Keep the account layout and hit regions unchanged.

## Out of scope

- Character-name validation and server text rules.
- HUD and in-world window fonts; they arrive with their own UI slices.
- Font INI semantics that remain unproven after FONT-002.
- Multi-profile font switching.
