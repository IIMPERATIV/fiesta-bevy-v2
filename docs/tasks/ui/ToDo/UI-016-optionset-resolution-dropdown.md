---
id: UI-016
title: OptionSet resolution dropdown and selection
category: ui
status: todo
priority: p2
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
