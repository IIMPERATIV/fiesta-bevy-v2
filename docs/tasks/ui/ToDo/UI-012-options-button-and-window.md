---
id: UI-012
title: Options button and OptionSet window
category: ui
status: todo
priority: p2
depends_on: [GAME-012, UI-008]
evidence:
  - game/src/menu/assets.rs
  - game/src/menu/account.rs
  - game/src/window_shell.rs
  - docs/tasks/game/ToDo/GAME-012-display-settings-api.md
acceptance:
  - the Option.nif button is composed at the authored top-right anchor on the account and server-list screens
  - clicking it opens the authored OptionSet.nif window as a modal
  - the WinMode control toggles fullscreen through GAME-012, not by writing Bevy Window fields directly
  - the Resolution control lists the monitor resolutions from GAME-012 and applies the pending choice on Apply
  - Close and Escape cancel pending changes and restore the applied state
  - placement is measured or a marked fallback; no per-screen coordinate literal
  - tests cover open/close, toggle, resolution cycling, apply and cancel; tools/verify is green
---

# UI-012 Options button and OptionSet window

## Context

The original menu has an `Option` button at the top-right screen edge. It
opens `OptionSet`, which exposes the window mode and the screen resolution.
The port currently has neither.

The authored files are in `resmenu/account/`:

- `Option.nif`: `OptionNor`, `OptionOver`, `OptionClick`, `Frame`, all on
  `Account_SvList_1.tga`.
- `OptionSet.nif`: `Panel01`, `Panel02`, `Theme`, `WinModeText`,
  `WinModeNor`, `WinModeClick`, `ResolutionText`, `ResolutionNor`,
  `ResolutionOver`, `ResolutionClick`, `Apply*`, `Cls*`, all on
  `Account_Option.tga`.

`GAME-012` provides the typed display-settings API: current windowed
resolution, fullscreen state, monitor resolution list, and the sequenced
apply path. This task is the UI consumer; it does not own the window backend.

## Scope

- Add `MenuAssetId` entries for `Option.nif` and `OptionSet.nif` with the
  logical IDs. Resolve through `MenuAssetMap`.
- Compose the Option button on the account and server-list screens. Measure
  the top-right anchor against the original; use a marked fallback if the
  placement is unproven.
- Use the authored `OptionNor`/`OptionOver`/`OptionClick` states for hover and
  press. Do not draw a replacement button.
- Open `OptionSet` as a modal over the current screen. Use the authored panel,
  close, apply and theme shapes.
- `WinModeNor`/`WinModeClick` toggles the pending fullscreen state. Show the
  current state through the control; do not write `Window` directly.
- `ResolutionNor`/`ResolutionOver`/`ResolutionClick` cycles or opens the
  valid resolution list from `GAME-012`. Show the selected value through the
  existing text path.
- Apply commits the pending state through `GAME-012`; Close, `Cls*` and
  Escape discard it and restore the applied state.
- Block menu input below the modal while it is open.
- Test the state machine without opening a real window: open/close, toggle,
  resolution wrap, apply, cancel, invalid resolution. Add a fixed capture of
  both the button and the open window.

## Acceptance

- The button sits at the measured authored anchor and uses the authored art.
- The open window matches `OptionSet.nif`.
- Fullscreen and resolution changes go through `GAME-012`.
- Cancel restores the previous state.
- No direct `Window` write and no per-screen branch in the UI code.
- `tools/verify` is green.

## Out of scope

- The display backend and the same-frame sequencing (`GAME-012`).
- Sound, graphics quality or gameplay options.
- `Option_Common`, `Option_Graphic` and `Option_Sound` in-world tabs.
- Persisting the profile beyond the existing local settings work.
