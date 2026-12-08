---
id: UI-016
title: OptionSet resolution dropdown and selection
category: ui
status: done
priority: p2
closed: 2026-12-08
depends_on: [UI-012, GAME-012]
evidence:
  - game/src/menu/options.rs
  - game/src/menu/panels.rs
  - game/src/window_shell.rs
  - docs/tasks/game/Done/GAME-012-display-settings-api.md
acceptance:
  - the resolution control is an authored dropdown menu, not a single-value cycle field
  - the dropdown lists every valid resolution from the GAME-012 monitor list and shows the pending selection
  - selecting a resolution from the dropdown updates the pending value immediately
  - Apply commits the selection through GAME-012 and the window actually changes resolution
  - Close, Cls and Escape restore the previously applied state
  - no direct Bevy Window write exists in the UI path; tools/verify is green
---

# UI-016 OptionSet resolution dropdown and selection

## Context

`OptionSet.nif` authors `ResolutionNor`, `ResolutionOver`,
`ResolutionClick` and `ResolutionText`. The original client shows a
**dropdown menu** for the resolution: it opens a list of monitor resolutions,
the player picks one, and Apply commits it. The current port implements a
single-value `cycle_resolution` field instead, and the reported behaviour is
that the selection does not work at all.

`game/src/menu/options.rs` already owns the pending resolution state and
routes Apply through `GAME-012` (`DisplaySettings`). The gap is the
interaction model and the un-applied selection.

## Scope

- Replace the single-value cycle interaction with an authored dropdown: the
  `ResolutionNor`/`ResolutionOver`/`ResolutionClick` shapes open and close a
  resolution list.
- Populate the list from `DisplaySettings::available_resolutions()` and show
  the currently pending selection.
- Selecting a row updates `pending_resolution` immediately and closes the
  dropdown.
- Fix the selection-to-apply path: Apply must commit the pending resolution
  through `GAME-012` and the window must actually resize. Investigate the
  current `cycle_resolution`/`apply` chain for the reported non-functional
  selection; keep the GAME-012 sequencing contract.
- Keep Close, `Cls*` and Escape as cancel; they restore the previously
  applied state.
- Test the dropdown open/select/apply/cancel state machine and resolution
  validation without opening a real window.

## Acceptance

- The resolution control behaves as a dropdown, matching the original.
- Selecting and applying a resolution actually changes the window mode.
- Invalid or duplicate resolutions are a typed error or marked fallback.
- No direct `Window` write exists in the UI path.
- `tools/verify` is green.

## Out of scope

- The display backend and same-frame sequencing (`GAME-012`).
- The fullscreen checkbox (`UI-012`).
- Sound, graphics or gameplay options.
- Persisting settings beyond the existing local profile.

## Result

Implemented (2026-12-08). The resolution control is now a real dropdown:

- The authored `Resolution` field keeps its value text and the authored
  right-side arrow icon. Clicking the field (or its arrow) opens the list.
- The list is a single dark-gray UI panel with a silver 1 px border and white
  text rows. It does **not** repeat the `Resolution` field art for every item.
  All rows use the white Tahoma 12 menu font; the pending and hovered rows are
  bold.
- The Exit and Option scrolls stay visible above the open OptionSet window.
- The list is populated from `DisplaySettings::available_resolutions()`. The
  current monitor exposes 26 modes; 28 rows are supported at the authored
  14 px row height, so all 26 are visible at 1024x768.
- Selecting a row updates `pending_resolution` immediately and closes the
  list. Apply commits through GAME-012; the measured check changed the window
  from 1024x768 to 1280x720 and the capture is 1280x720.
- Escape closes the list first; a second Escape cancels the window. `Cls` and
  Close still restore the applied state. The Apply label is hidden while the
  list is open so it cannot bleed through.
- No direct `Window` write exists in the UI path.
- Fullscreen resolution changes are now allowed: `apply_resolution` queues the
  mode, and `drive_display_settings` switches to the matching exclusive
  `VideoMode`. The `MENU_LOGIN_OPTIONS_SELECT_FULLSCREEN=2880x1620` check
  entered fullscreen and produced a 2880x1620 capture (DSR-capable).

## Binary evidence

The original client does not use the monitor list. Its `OptionSet` code at
`0x4DB4B0` finds `Resolution`, `ResolutionNor`, `ResolutionOver` and
`ResolutionClick`, creates a combo/list control (`0x415050` / `0x589090`) and
sets the `Resolution` text. The fixed resolution labels are at
`0x740010..0x7400A8`: `1280x800(wide)`, `1680x1050(wide)`,
`1920x1200(wide)`, `1920x1440`, `1600x900(wide)`, `1600x1200`, `1400x1050`,
`1280x1024`, `1280x960`, `1280x768(wide)`, `1024x768`, `800x600`. The port
keeps the same field -> arrow -> text-list interaction but uses the GAME-012
monitor list as UI-016 requires.

## Verification

- `cargo test -p fiesta-game`: 90 passed. Tests cover dropdown open/close,
  row selection, row hit testing, the apply plan (including an in-place
  fullscreen resolution change) and resolution validation.
- `MENU_LOGIN_OPTIONS_DROPDOWN=1` capture:
  `screenshots/ui016-dropdown-1024x768.png`.
- `MENU_LOGIN_OPTIONS_SELECT=1280x720` changed the window; the capture
  `screenshots/ui016-applied-1280x720.png` is 1280x720.
- `MENU_LOGIN_OPTIONS_SELECT_FULLSCREEN=2880x1620` changed the exclusive
  fullscreen video mode; the capture `screenshots/ui016-dsr-2880x1620.png` is
  2880x1620.
- `tools/verify` is green.
