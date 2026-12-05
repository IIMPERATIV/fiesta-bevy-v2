---
id: GAME-012
title: Display settings API for fullscreen and resolution
category: game
status: todo
priority: p2
depends_on: [GAME-002]
evidence:
  - game/src/window_shell.rs
  - game/src/main.rs
  - docs/tasks/game/Done/GAME-002-f11-fullscreen-toggle.md
acceptance:
  - a typed display-settings resource exposes the current windowed resolution, fullscreen state and the available monitor resolutions
  - changing resolution in windowed mode and toggling borderless fullscreen both work without the Bevy 0.20.1 same-frame crash documented in GAME-002
  - leaving fullscreen restores the saved windowed resolution and position
  - the API is monitor-aware and returns a typed error or marked fallback for an invalid resolution
  - the UI options window consumes this API instead of writing Window fields directly
  - unit tests cover the transition plan and resolution validation; tools/verify is green
---

# GAME-012 Display settings API for fullscreen and resolution

## Context

`GAME-002` added the F11 borderless fullscreen toggle in
`game/src/window_shell.rs`. The account options window (`OptionSet.nif`) also
needs a fullscreen checkbox and a screen-resolution selector. That is the same
window-shell concern, not menu composition.

`GAME-002` recorded a Bevy 0.20.1 constraint: writing the saved resolution in
the same frame as the mode change crashed because the depth target stayed at
monitor size while the color target already had the windowed size. Display
settings must sequence the mode and resolution writes.

## Scope

- Add a typed display-settings resource/API:
  - current windowed logical resolution
  - current mode (windowed/borderless fullscreen)
  - available monitor resolutions
  - `apply_resolution` and `set_fullscreen`
- Reuse the F11 mode decision from `GAME-002`; one fullscreen path, not two.
- Save the windowed resolution before entering fullscreen and restore it on
  exit.
- Handle monitor changes and invalid/duplicate resolutions with a typed error
  or marked fallback.
- Sequence a resolution change and a mode change across frames if the Bevy
  constraint requires it.
- Keep the API independent of `OptionSet.nif`; the UI consumes it.
- Test the pure transition plan and resolution validation without opening a
  real window.

## Acceptance

- The options UI can read the current state and list valid resolutions.
- Windowed resolution changes apply and survive a fullscreen round trip.
- Fullscreen F11 and the options checkbox use the same path.
- The same-frame crash from `GAME-002` is not reintroduced.
- No per-scene or per-menu display branch.
- `tools/verify` is green.

## Out of scope

- `Option.nif` / `OptionSet.nif` composition (`UI-012`).
- Persisting settings to disk beyond the existing local profile work.
- Exclusive fullscreen or refresh-rate selection.
- Graphics quality, sound or gameplay options.
