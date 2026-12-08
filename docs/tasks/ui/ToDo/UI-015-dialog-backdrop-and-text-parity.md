---
id: UI-015
title: Dialog backdrop and text parity
category: ui
status: todo
priority: p2
depends_on: [UI-011, FONT-003]
evidence:
  - game/src/menu/message.rs
  - game/src/menu/options.rs
  - game/src/menu/layout.rs
  - docs/tasks/ui/ToDo/FONT-003-authored-text-rendering.md
acceptance:
  - the MessageWin and OptionSet dialog backdrops use the authored panel texture and framed layout from the original client
  - the dialog text renders in the authored Fiesta font at the authored size and colour, not the current fallback font
  - a side-by-side capture of the same dialog matches the original in backdrop, border, gradient and text
  - no hand-drawn rectangle or per-dialog font override is added
  - tools/verify is green
---

# UI-015 Dialog backdrop and text parity

## Context

The current dialogs do not match the original client in font or backdrop. The
reported screenshot compares a Rust system prompt and the original
"Benutzername und Passwort falsch." prompt:

- The original backdrop is a dark blue-violet framed panel with a soft inner
  gradient and a thin border. The current backdrop is a lighter red-pink
  gradient.
- The original text is rendered in the authored Fiesta serif/pixel face at the
  authored size and colour. The current text uses the fallback UI font.

`resmenu/Common/MessageWin.nif` and `resmenu/account/OptionSet.nif` already
carry the authored panel shapes (`Panel01`, `Frame`, `Theme`) and the button
state shapes. The composition path exists (`game/src/menu/message.rs`,
`options.rs`); the backdrop/text visual still deviates.

The authored font pipeline is `FONT-003` (authored text rendering) and
`FONT-002` (font resolution and styles). The backdrop/texture side of this
task is independent of the font and can land first.

## Scope

- Compare the composed `MessageWin` and `OptionSet` against a fresh original
  capture and record the concrete deltas (texture region, border, gradient,
  text position).
- Use the authored panel texture and framed layout for the dialog backdrop;
  do not draw a substitute rectangle or gradient.
- Render the dialog text with the authored Fiesta font via `FONT-003` once it
  lands, at the authored size and colour. Until then the fallback font stays a
  marked `FONT_INI_UNPROVEN` fallback, not a hidden constant.
- Keep button state shapes (`BtnNor`, `BtnOver`, `BtnClick`, `Apply`, `Cls`)
  on the authored panel.
- Add a fixed-scene capture of the message prompt and the options window and
  compare against the original.

## Acceptance

- The message prompt and the options window match the original backdrop,
  border, gradient and text within the agreed visual tolerance.
- The dialog text uses the authored font once `FONT-003` lands; the fallback
  state is documented until then.
- No per-dialog or per-asset font/backdrop override exists.
- `tools/verify` is green.

## Out of scope

- The font parser and glyph rendering (`FONT-002`, `FONT-003`).
- Resolution dropdown behaviour (`UI-016`).
- Button anchoring (`UI-017`).
- In-world HUD dialogs (`UI-001`).
