---
id: UI-014
title: Focus login fields by click
category: ui
status: todo
priority: p1
depends_on: [UI-008]
evidence:
  - game/src/menu/account.rs
  - game/src/menu/panels.rs
acceptance:
  - clicking the authored ID region focuses the name field
  - clicking the authored Password region focuses the password field
  - clicking elsewhere in the input panel clears the focus
  - button clicks still win over field hit regions; Tab cycling is unchanged
  - the hidden ID and Password quads do not become hover or pressed actions
  - a test reproduces the current click bug and proves the fix
  - tools/verify is green
---

# UI-014 Focus login fields by click

## Context

Typing only works after pressing Tab. Clicking the ID or Password region does
nothing.

The cause is in the pointer path, not the input path:

- `LoginInputPanel.nif` has `ID` and `Password` shapes but no art; they are
  hidden hit-only regions (`is_hit_only_key`).
- `Panels::hit()` tests every shape and returns the topmost one. A click on
  `ID` therefore returns `Some("ID")`.
- `account::pointer()` only tries the `key_rect("ID")` / `key_rect("Password")`
  focus branch when `hit` is `None`. With `hit = Some("ID")`, `act("ID")`
  returns `None` and the focus assignment never runs.
- Tab works because `keyboard()` sets `Account.focus` directly.

## Scope

- Treat `ID` and `Password` as typed focus actions in the pointer path:
  `ID` selects `Field::Name`, `Password` selects `Field::Password`.
- Keep the focus bounds from `Panel::key_rect`; do not add screen coordinates.
- When the click is inside the input panel but on no action, clear the focus.
  Clicking a button must still run the button action and must not also move
  the focus.
- Prevent hit-only shapes from becoming the reported hover or pressed action.
  They may still participate in the field lookup, but not as a button.
- Keep the Tab and Shift-Tab cycle and the 16-character limit unchanged.
- Add a unit test with an `ID` shape above the panel background that fails on
  the current code and passes after the fix. Cover a button click that is
  geometrically over a field region.

## Acceptance

- A real click in the ID or Password box focuses that field; typing works
  without Tab.
- Clicking a button still activates it.
- Clicking empty panel space clears the focus.
- Tab and Shift-Tab behave as before.
- No per-screen coordinate literal and no NIF read in `game/`.
- `tools/verify` is green.

## Out of scope

- Text selection, caret movement, clipboard or IME.
- Account, world-select or character-create fields.
- The visual style of the focus state (`UI-008`).
