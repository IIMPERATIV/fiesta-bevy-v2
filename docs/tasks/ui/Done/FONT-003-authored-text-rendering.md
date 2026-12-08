---
id: FONT-003
title: Authored text rendering and layout
category: ui
status: done
priority: p4
closed: 2026-12-08
depends_on: [FONT-002]
evidence:
  - game/src/menu/account.rs
  - game/src/menu/startup.rs
  - game/src/menu/font.rs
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

## Result

Implemented (2026-12-08). The account fields, account message line and startup
diagnostic now use a resolved client font instead of Bevy's default:

- The first attempt used `FS_NamePanel` (Verdana 25) for the login fields. The
  user-provided original 1024x768 client capture showed that this is the wrong
  context: the typed name is small, not a 25 px name-tag font.
- The client font descriptor setup at `0x403C20` measures the UI face as
  `verdanab`, height 14, weight 400 when the `font.ini` flag is set. That
  descriptor stays recorded in `docs/formats/font.md`.
- **User override 2026-12-08:** the menu uses **Tahoma 11 px** and **pure
  white** for every text node, including the account fields, message line,
  startup diagnostic, MessageWin body/buttons and OptionSet values. The
  authored `FontSet` colours are overridden by this request. `FS_NamePanel`
  and `FS_GM` remain resolved for the HUD/name-tag slices.
- `FontLibrary::ui_text_font` applies the Tahoma handle and size 11;
  `ui_color` supplies white. `FS_Size` uses the raw authored value with
  `FONT_INI_UNPROVEN`; `FS_Outline` is `Unsupported { reason:
  VisualSignoffOpen }`.
- The login caret bar is not text and stays black so it remains visible on the
  light input field.
- The account text anchors still come from the authored `ID`, `Password` and
  `Register` rectangles; the hit regions and layout are unchanged.

## Verification

- `cargo test -p fiesta-game`: 88 passed. Tests cover the Tahoma 11/white
  override, the UI font fields, the missing-font style fallback and the
  `font.ini` flag selection.
- `MENU_FONT_TRACE=1` on COMPACT reports the UI descriptor as `Tahoma`,
  size 11, weight 400, `ini_flag=1`.
- Captures: `screenshots/font003-login-1024x768.png`,
  `screenshots/font003-login-1280x720.png` and
  `screenshots/ui-fix-account-1920x1080.png`.
- `tools/verify` is green.
