---
id: GAME-002
title: F11 fullscreen toggle
category: game
status: done
priority: p2
depends_on: []
evidence:
  - game/src/main.rs
  - game/src/window_shell.rs
  - docs/tasks/game/README.md
acceptance:
  - F11 toggles the primary window between windowed mode and borderless fullscreen on the monitor that currently contains the window
  - a second F11 returns to windowed mode with the pre-fullscreen logical resolution and window position restored, not the monitor-sized resolution
  - the handler is edge-triggered, so holding F11 does not toggle repeatedly
  - the toggle works on the account screen, the server list and while the exit dialog is open; it does not depend on menu focus or text input
  - a unit test covers the windowed -> borderless fullscreen -> windowed decision without opening a real window
  - the manual Windows check records enter, leave, restored size/position and the absence of key-repeat toggles
  - cargo run -p taskboard -- --check and tools/verify are green
---

# GAME-002 F11 fullscreen toggle

## Context

`game/src/main.rs` creates the primary window through `WindowPlugin` with a
fixed `WindowResolution` from `--window` (default 1280x720) and leaves the
window mode at Bevy's default `Windowed`. There is no fullscreen path.

The account screen already consumes `KeyboardInput` for text, Tab and Escape in
`game/src/menu/account.rs`. F11 is not used there. The fullscreen toggle must
be a global window-shell system, not a menu-screen key handler, so it also
works on the server list and while the exit dialog is open.

## Required change

- Add a small `game/` system that reads `ButtonInput<KeyCode>` and reacts once
  to `KeyCode::F11` (`just_pressed`, not `pressed`).
- Toggle between:
  - `WindowMode::Windowed`
  - `WindowMode::BorderlessFullscreen(MonitorSelection::Current)`
- Use borderless fullscreen, not exclusive `WindowMode::Fullscreen`. The
  window keeps its desktop context and the same shortcut leaves it.
- Before entering fullscreen, save the window's logical resolution and
  position. Bevy modifies the physical size of a borderless window to the
  monitor size; without an explicit restore the window would stay at monitor
  size after leaving fullscreen.
- On the return to `Windowed`, restore the saved resolution and position.
- Treat any non-windowed mode as "leave fullscreen", so a future exclusive
  fullscreen path still has a way out.
- Query the primary window (`Query<&mut Window, With<PrimaryWindow>>`) and do
  nothing if it is missing.
- Register the system in the interactive game app. The particle fixture and
  the headless screenshot path are out of scope.

## Verification

- Unit-test the pure mode decision:
  - `Windowed` -> `BorderlessFullscreen(MonitorSelection::Current)`
  - `BorderlessFullscreen(..)` -> `Windowed`
  - `Fullscreen(..)` -> `Windowed`
- Manual Windows check with `run-game.bat`:
  - press F11 once: borderless fullscreen on the current monitor
  - press F11 again: the window returns at the previous size and position
  - hold F11: no repeated toggles
  - open the exit dialog, press F11 twice: the dialog stays open and the
    window still toggles
- Record the result in this task when it moves to Done.

## Non-goals

- No graphics settings screen, resolution picker or persisted preferences.
- No exclusive fullscreen, refresh-rate or monitor-selection UI.
- No changes to gameplay, the menu layout or the particle fixture.
- No new keybind abstraction; this is one explicit desktop shortcut.

## Result

**Implemented (2026-12-05).** `game/src/window_shell.rs` adds
`WindowShellPlugin` and an edge-triggered `ButtonInput<KeyCode>` system.
`plan_toggle` is the pure decision: `Windowed` becomes
`BorderlessFullscreen(MonitorSelection::Current)`, every other mode becomes
`Windowed`. The plugin is registered in the interactive app in
`game/src/main.rs`; the particle fixture is unchanged.

### Measured conflict: explicit size restore

The Required change section asked to save the logical resolution and position
and restore them explicitly on the return to `Windowed`. Measured on Bevy 0.20.1:
setting `Window::resolution` in the same frame as `WindowMode::Windowed` makes
wgpu reject the frame because the depth target still has the monitor extent
while the color target already has the windowed extent:

```
Attachments have differing sizes: the depth attachment's texture view has extent (1920, 1080, 1)
but is followed by the color attachment at index 0's texture view which has (800, 600, 1)
Quitting the application due to Validation RenderError
```

The window backend already saves the placement on entering fullscreen and
restores it on leaving. The toggle therefore sets only the mode; without the
explicit `resolution` write the backend restores the exact windowed size and
position. The measured check below proves the observable acceptance.

### Windows check

Build: `target/debug/fiesta-game.exe`, `--window 800x600`, `NO_AUDIO=1`,
Windows 11 `26300`, monitor `1920x1080 at (0,0)`. Keys were injected with
Win32 `keybd_event` while the game window had foreground; the rectangles are
outer window rectangles, so the authored 800x600 client area appears as
808x637.

| Case | Before F11 | After first F11 | After second F11 |
|---|---|---|---|
| account screen | 808x637 at (150,96) | 1920x1080 at (0,0) | 808x637 at (150,96) |
| server list (`MENU_LOGIN_SCREEN=server`) | 808x637 at (250,160) | 1920x1080 at (0,0) | 808x637 at (250,160) |
| exit dialog (`MENU_LOGIN_EXIT=1`) | 808x637 at (350,224) | 1920x1080 at (0,0) | 808x637 at (350,224) |

- Holding F11 with nine injected key repeats kept the window at
  `1920x1080 at (0,0)`; releasing the key did not toggle either. A further
  single press restored `808x637 at (150,96)`. Key repeat is therefore
  edge-triggered.
- The exit-dialog process stayed alive and took the fullscreen round trip with
  the dialog open; no menu state was touched by the window-shell system.
- Unit tests cover the three decisions without opening a window:
  `Windowed -> BorderlessFullscreen(Current)`, `BorderlessFullscreen(..) ->
  Windowed`, `Fullscreen(..) -> Windowed`.

Gate: `cargo run -p taskboard -- --check` and `tools/verify` green.
