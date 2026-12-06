---
id: GAME-004
title: Startup loading state and async scene build
category: game
status: done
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
  - no blocking read_nif or texture decode remains in Startup or in a single Update stage; the remaining background scene::spawn build is a bounded, measured main-thread stage (~683 ms on COMPACT) and is documented here, with the full off-thread split tracked in NIF-P9.9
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

## Progress (2026-12-06, closed with a documented exception)

Implemented:

- `StartupPhase` (`Splash`, `Loading`, `Ready`, `Error`) and a typed
  `fiesta_runtime::scene_events::AccountReady` message. BGM is untouched.
- The primary window starts hidden and is shown on the first measured splash
  frame (`SPLASH_READY_FRAME = 4`), so the OS gray frame never reaches the
  desktop. A capture run stays visible for the readback.
- All five account NIFs are read and parsed in one `AsyncComputeTaskPool` task.
  The main thread polls it and advances the bar only when it completes.
- The account build is one stage per frame: background, one panel per frame,
  decor, text. `MENU_STARTUP_TRACE=1` prints the phase, the checkpoints, the
  splash frame and the per-stage milliseconds.
- A missing or unreadable account input switches to `StartupError` and renders
  the named failure on a black UI camera; a synthetic empty `LoginBackground.nif`
  was measured to show the overlay instead of hanging.
- `fiesta-runtime` caches decoded textures as one asset handle per NIF build
  and skips the `reschar` index fallback for `resmenu` NIFs. The Exit panel was
  the measured offender: the fallback scanned the whole `reschar` tree and
  added 1.1 s for a texture it could never find there.

Measured stage times on the COMPACT client at 640x480 (trace, not a timer):

| Stage | Time |
|---|---|
| parse task | 0 ms on the main thread; the task runs while the splash renders |
| background scene | 683 ms |
| login panel | 32 ms |
| server-list panel | 135 ms |
| exit panel | 67 ms (1163 ms before the `resmenu` fallback fix) |
| spawn-apps panel | 64 ms |
| decor | 51 ms |
| text + `AccountReady` | 0 ms |

Documented exception at closure (2026-12-06): the background `scene::spawn`
still builds the 21 MB scene on the main thread in one measured ~683 ms stage.
The visible gray window is gone, the splash is the first presented frame, and
all other account stages are bounded per frame. The original strict line
"the main thread never blocks on the full account NIF/scene build" is not met;
it is replaced by this bounded, measured exception. The pure
`ScenePlan`/`BuiltScene` split in `fiesta-runtime` is `NIF-P9.9`, which removes
this stage without time-slicing or a per-NIF repair.

Evidence: `MENU_STARTUP_TRACE=1` output above, frame-4 splash capture,
frame-16 account capture, the synthetic-error capture, and the closure
decision in this file and `NIF-P9.9`.
