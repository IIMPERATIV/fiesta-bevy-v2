---
id: UI-012
title: Options button and OptionSet window
category: ui
status: done
priority: p2
closed: 2026-12-08
depends_on: [GAME-012, UI-008]
evidence:
  - game/src/menu/assets.rs
  - game/src/menu/options.rs
  - game/src/menu/account.rs
  - game/src/window_shell.rs
  - docs/tasks/game/Done/GAME-012-display-settings-api.md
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

## Result

Implemented (2026-12-08). `game/src/menu/options.rs` owns the button and the
modal state machine:

- `MenuAssetId::AccountOption` and `AccountOptionSet` resolve `Option.nif` and
  `OptionSet.nif`. Both are optional profile assets: the 2015 DE profile does
  not ship them and still starts; COMPACT composes them.
- The Option button sits at the flush top-right edge of the 1024x768 canvas
  (`916,0` with the authored `108x75` bounds). The anchor is a marked
  `UI_PLACEMENT_UNPROVEN` fallback because no client capture shows the exact
  position. `OptionSet` and the prompt are centred with the same marker.
- `Options` snapshots the applied state on open, toggles the pending fullscreen
  checkbox, cycles the pending resolution through
  `DisplaySettings::available_resolutions`, and applies through the `GAME-012`
  API. Cancel/`Cls`/Escape restores the snapshot.
- `apply_plan` orders resolution before entering fullscreen and leaving before
  a resolution change, so the GAME-012 same-frame race is not reintroduced.
- `WinModeNor`/`WinModeClick` show the pending checkbox state; Apply, Cls and
  Resolution use the authored Normal/Over/Click variants. The Apply label and
  the two values use the existing text path.
- While the window is open the account pointer and keyboard return early; the
  prompt hides the options window when it appears on top.

## Verification

- `cargo test -p fiesta-game`: 65 passed. Tests cover the transition plan,
  resolution cycling and wrap, open/cancel snapshots, fullscreen apply commit,
  typed unavailable-resolution failure, and the WinMode checkbox variants.
- Captures: `screenshots/ui012-option-button-1024x768.png` and
  `screenshots/ui012-options-1024x768.png`.
- COMPACT and Legacy 2015 DE both start; the DE profile skips the optional
  Option assets with a typed trace.
- `tools/verify` is green.
