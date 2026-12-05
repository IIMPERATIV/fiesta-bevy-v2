---
id: GAME-002
title: F11 fullscreen toggle
category: game
status: todo
priority: p2
depends_on: []
evidence:
  - game/src/main.rs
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
