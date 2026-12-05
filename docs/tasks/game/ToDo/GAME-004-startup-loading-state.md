---
id: GAME-004
title: Startup loading state and async scene build
category: game
status: todo
priority: p2
depends_on: []
evidence:
  - game/src/main.rs
  - game/src/menu/mod.rs
  - game/src/window_shell.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/nif_loader.rs
acceptance:
  - the first presented frame is the splash, or the window stays hidden until the splash frame is ready; no gray asset-loading window
  - no blocking read_nif, texture decode or scene::spawn call remains in Startup or in a single Update stage
  - the account scene is built through a state machine with progress events and is applied on the main thread only after the splash frame
  - a fixed trace shows frame 1 splash, progress stages and the AccountReady transition
  - a missing or unreadable asset produces a visible error state, not a gray or frozen window
  - BGM and UI sounds are not started by this task; they wait for the AccountReady event
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# GAME-004 Startup loading state and async scene build

## Context

The startup splash exists in the current startup path: `NowLoading.tga`,
`ProgressBar.tga`, an own camera layer and a `frames_visible` gate. The window
still stays gray while the account scene is prepared because the heavy work is
synchronous:

- `game/src/menu/mod.rs::build_account` runs `read_nif` on the 21 MB
  `LoginBackground.nif`, then `scene::spawn` with geometry, materials and
  textures, then the panels and decor.
- The stages run in `Update` and block the main thread, so the window cannot
  present a new frame.
- The `Startup` schedule already builds the splash, but any synchronous texture
  decode there delays the first presented frame.
- `BgmPlugin` currently starts BGM in `Startup`; that is `AUDIO-007`, not this
  task.

This is an app-shell/startup problem, not a Bevy limitation. Bevy can present a
splash; the current composition blocks the frame loop.

## Scope

- Introduce a startup lifecycle, using Bevy `States` or an equivalent typed
  resource:
  - `StartupSplash`
  - `AccountLoading`
  - `AccountReady`
  - `StartupError`
- Keep `Startup`/`PreStartup` minimal: spawn the splash camera, black backdrop
  and a fallback splash frame without parsing the account NIFs.
- Hide the primary window until the first splash frame is ready, or show it
  with a guaranteed black/splash clear. Do not expose the OS gray frame.
- Move the account preparation off the main thread:
  - read and parse the NIFs, decode textures and build the typed scene data in
    `IoTaskPool`/`AsyncComputeTaskPool`
  - apply the result on the main thread (`Commands`, `Assets`, entity spawn)
  - report progress through a channel/atomic to the splash bar
- Do not call blocking `read_nif`, `load_image` or `scene::spawn` from a single
  `Update` stage. If the runtime needs a pure `BuiltScene`/`ScenePlan` split,
  add it in `fiesta-runtime`, not in `game/`.
- Keep the splash visible while the task runs; a task error shows a readable
  error state and does not hang.
- Expose a typed `AccountReady` event/resource that the audio layer can consume.
- Add a deterministic trace:
  - frame 1: splash
  - loading stages and progress
  - account visible only after ready
- Test a missing asset and a slow task.

## Acceptance

- Debug start shows the splash, not a gray window, before the account appears.
- The main thread never blocks on the full account NIF/scene build.
- Progress changes at the authored startup checkpoints or the measured task
  stages.
- The account screen becomes interactive only in `AccountReady`.
- A task failure produces a visible error state.
- `AUDIO-007` can subscribe to `AccountReady`; this task does not start audio.
- `tools/verify` is green.

## Out of scope

- Splash artwork, layout and progress-bar visuals (`UI-010`).
- Audio lifecycle (`AUDIO-007`) and title/account intro sounds (`AUDIO-006`).
- New account-screen content.
- NIF block semantics.
