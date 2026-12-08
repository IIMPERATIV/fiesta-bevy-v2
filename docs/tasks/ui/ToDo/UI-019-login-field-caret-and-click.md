---
id: UI-019
title: Login field caret and click responsiveness
category: ui
status: todo
priority: p1
depends_on: [UI-014]
evidence:
  - game/src/menu/account.rs
  - game/src/menu/panels.rs
  - game/src/menu/layout.rs
acceptance:
  - clicking the ID or Password region focuses the field on the first click; the reported "sometimes not recognised" delay is gone
  - a blinking caret bar is rendered in the focused field so the player sees typing is active
  - the caret blinks on a fixed authored cadence and stops when the field loses focus
  - Tab and Shift-Tab cycling is unchanged; clicking a button still wins over the field hit region
  - the caret uses the existing text path and authored field bounds; no new font constant is invented
  - tools/verify is green
---

# UI-019 Login field caret and click responsiveness

## Context

The login fields now focus on click (`UI-014`), but the reported behaviour is
that a click on the ID or Password region is **sometimes not recognised
immediately**, and there is no visual cue that the field accepts typing. The
original client shows a blinking caret in the focused field.

The focus hit region is the authored `ID` / `Password` shape on
`LoginInputPanel.nif`; the caret must use the same authored field bounds and
the existing text path.

## Scope

- Investigate the click path for the reported intermittency: pointer press
  versus release, the topmost-shape hit test, and the hit-only shape handling
  added in `UI-014`. Make the focus resolve on the first click.
- Render a blinking caret bar in the focused field using the existing text
  path and the authored field bounds.
- Blink on a fixed cadence; stop the blink and hide the caret when the field
  loses focus. The cadence is a marked fallback if no authored unit exists.
- Keep Tab / Shift-Tab cycling and the button-over-field precedence unchanged.
- Test the first-click focus, the caret blink cadence and the focus-loss
  transition without a real window.

## Acceptance

- A single click on ID or Password focuses the field; typing works without
  Tab and without a second click.
- A caret is visible and blinking in the focused field.
- The caret disappears when focus is lost.
- Tab / Shift-Tab and button precedence are unchanged.
- No per-field or per-screen coordinate literal is added.
- `tools/verify` is green.

## Out of scope

- Text selection, clipboard or IME.
- The authored font rendering (`FONT-002`, `FONT-003`).
- Character create / world select fields.
- The visual style of the focused field beyond the caret (`UI-008`).
