---
id: GAME-012
title: Display settings API for fullscreen and resolution
category: game
status: done
priority: p2
depends_on: [GAME-002]
evidence:
  - game/src/window_shell.rs
  - game/src/main.rs
  - docs/tasks/game/Done/GAME-002-f11-fullscreen-toggle.md
  - docs/tasks/game/README.md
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
- Exclusive fullscreen refresh-rate selection (the resolution path uses the
  matching exclusive video mode, but refresh rate is not exposed).
- Graphics quality, sound or gameplay options.

## Result

Implemented (2026-12-08). `game/src/window_shell.rs` now owns the typed display
API:

- `DisplayResolution` is the logical window size; `DisplayMode` is
  `Windowed` or `BorderlessFullscreen`; `ResolutionSource` marks
  `MonitorVideoModes`, `NativeOnlyFallback` or `MonitorMissing`.
- `DisplaySettings` exposes the current windowed resolution, the mode and the
  monitor list, and the UI-facing `apply_resolution` and `set_fullscreen`
  (plus `toggle_fullscreen` for F11). An invalid, zero or unavailable
  resolution returns `DisplayError::InvalidResolution`,
  `UnavailableResolution` or `MonitorMissing`.
- **UI-016 follow-up (2026-12-08):** changing the resolution while fullscreen
  is no longer an error. `apply_resolution` queues the mode and
  `drive_display_settings` switches to the matching exclusive `VideoMode`
  (`WindowMode::Fullscreen(Current, Specific(mode))`). The
  `FullscreenActive` error was removed. The measured check
  `MENU_LOGIN_OPTIONS_SELECT_FULLSCREEN=2880x1620` produced a 2880x1620
  capture, so DSR modes are selectable in fullscreen. Leaving fullscreen still
  restores the saved windowed resolution and position.
- The monitor list comes from `Monitor.video_modes`, deduped by size,
  converted to logical pixels with the monitor scale factor. Refresh-rate
  variants collapse and the native size is always present. A monitor without
  modes is the marked `NativeOnlyFallback`; a missing monitor relationship is
  `MonitorMissing`.
- `drive_display_settings` runs in `PostUpdate`, syncs the current monitor and
  window state, and applies one queued action per frame. `EnterFullscreen`
  saves the windowed resolution and position, `LeaveFullscreen` switches to
  `WindowMode::Windowed` and queues `RestoreWindowed` for the next frame. The
  restore writes only when winit has not already restored the values, so the
  GAME-002 same-frame mode/resolution race is not reintroduced.
- F11 and the future options UI use the same `plan_toggle` /
  `set_fullscreen` path. `FIESTA_RESOLUTION=WxH` is a developer hook used by
  the fixed-window check; `FIESTA_DISPLAY_TRACE=1` prints monitor, mode,
  resolution and restore transitions.

Measured window check on Windows 11, monitor 1920x1080, `--window 800x600`,
`FIESTA_RESOLUTION=1280x720`, injected F11 events:

| Step | Outer window rectangle | Client size |
|---|---|---|
| after the API resolution change | 1288x757 at (250,160) | 1280x720 |
| F11 enter | 1920x1080 at (0,0) | borderless fullscreen |
| F11 leave | 1288x757 at (250,160) | 1280x720 restored |
| hold F11 with 9 repeats | 1920x1080 at (0,0) | stays fullscreen |
| release + F11 leave | 1288x757 at (250,160) | restored |

The process stayed alive through the resolution change and both fullscreen
round trips; no `depth 1920x1080 / color 800x600` validation error appeared.

Unit tests in `window_shell.rs` cover the F11 mode decision for windowed,
borderless and exclusive modes, the fullscreen transition plan, monitor
dedupe/sort, logical conversion at a non-unit scale factor, the native-only
fallback, invalid/unavailable/valid resolution validation, the fullscreen
resolution error, queued fullscreen transitions and the `WxH` parser (11
tests).

`DisplaySettings` is available to `UI-012` through `crate::window_shell`;
no UI module writes `Window` fields directly. Gate is green.
