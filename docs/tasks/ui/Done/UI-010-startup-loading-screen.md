---
id: UI-010
title: Startup loading screen
category: ui
status: done
priority: p3
closed: 2026-12-05
depends_on: [UI-009]
evidence:
  - docs/research/startup-loading.md
  - docs/research/binary-evidence.md
  - game/src/menu/startup.rs
  - game/src/menu/mod.rs
  - game/src/menu/assets.rs
  - docs/architecture/content-profiles.md
  - docs/tasks/ui/README.md
acceptance:
  - docs/research/startup-loading.md records the startup state machine, asset list, text source and progress steps from the client binary and assets
  - the startup screen appears before the account screen and the account scene becomes visible only when the startup steps finish
  - the authored 1024x768 screen is fitted 4:3 with black bars and no distortion; the progress fill is clipped to the measured bar interior
  - progress comes from measured startup steps or the client timeline, never an invented duration
  - the startup splash uses NowLoading.tga and ProgressBar.tga and does not reuse the map-loading NowLoadingTextColor overlay
  - input is blocked while the screen is visible and the transition matches the client or is a marked fallback
  - loading assets resolve through MenuAssetMap and the active ContentProfile; missing assets are typed errors or marked fallbacks
  - a deterministic trace records step and progress, and a fixed-step capture shows the authored screen
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# UI-010 Startup loading screen

## Context

The original client shows a startup loading screen before the account menu: the
open spellbook, a blue circular seal, the horizontal progress bar and the
localized "WIRD GELADEN" / "Now Loading" artwork.

The current port goes straight from `MenuPlugin` startup to the account scene.
`menu::setup` loads the background, panels and decor synchronously; the window
is black until that work finishes. There is no startup screen and no progress
state.

## Asset evidence

Both COMPACT and Legacy 2015 DE ship the screen under
`resmenu/loading/`:

| File | Size | Role |
|---|---|---|
| `NowLoading.tga` | 1024x768 RGBA | full screen: book, seal, bar frame and localized text |
| `ProgressBar.tga` | 512x16 RGBA | progress fill gradient, startup splash only |
| `resmenu/Common/Loading.tga` | 1024x1024 RGB | different generic map/zone loading art (dog and fountain); UI-003 owns it, not this task |

The German `NowLoading.tga` contains "WIRD GELADEN"; the English variant
contains "Now Loading". The text is baked into the localised image, so the
implementation must not render a second text layer unless the client evidence
shows one.

`NowLoadingTextColor.tga` is **not part of the startup splash**. It is the
map-loading text overlay owned by UI-003: a mostly black strip with the
localized "WIRD GELADEN" / "Now Loading" text. The map-loading screen draws the
per-map image, overlays this strip and reveals it left-to-right as progress.
Older Moe Promise uses a bar-shaped 626x14 texture in the same slot. The
startup splash uses `ProgressBar.tga` for its bar instead.

The user capture is 1028x785 with black bars around the 4:3 artwork. The
screen is a screen-space image UI, not a NIF scene.

`resmenu/loading` also contains the per-map loading images. Those belong to
`UI-003`; this task uses only the startup artwork.

## Research first

`docs/research/binary-evidence.md` W12e already records the loading-screen path
rules. This task adds `docs/research/startup-loading.md` with:

- the startup state machine and the order of asset loads, scene build and the
  account transition
- which code increments the progress bar and whether the value is file count,
  byte count, step count or a timed animation
- confirmation that the startup splash draws `NowLoading.tga` and
  `ProgressBar.tga`, and does **not** draw `NowLoadingTextColor.tga`
- confirmation that the startup text is baked into `NowLoading.tga`; no
  separate text layer is rendered
- the measured bar interior from `NowLoading.tga`, including the fill start and
  end pixels
- the fade-in, fade-out and minimum-display behaviour, if any
- the localized text source and the exact profile/locale lookup
- the map-loading `NowLoadingTextColor` variants as a cross-reference for
  UI-003; they are not part of this task's draw path

Search strings and references in `Fiesta.bin` and the client executable for
`NowLoading` and `ProgressBar`, and record whether the startup path references
`NowLoadingTextColor` at all. Record offsets or string references, not guesses.

If the progress/timing evidence needs a larger binary workstream, stop this
task and create `RESEARCH-002` instead of inventing a duration.

## Scope

- Add a startup state/phase that renders the loading screen while the account
  scene assets are prepared.
- Add the startup assets to `MenuAssetMap` with stable IDs such as
  `menu.loading.startup.background` and `menu.loading.startup.progress`.
- Do not draw `NowLoadingTextColor.tga` on the startup splash; that overlay
  belongs to the map-loading task UI-003.
- Fit the authored 1024x768 artwork to the window with a 4:3 aspect and black
  bars, following the measured behaviour.
- Draw the progress fill clipped to the measured bar interior. Do not stretch
  the fill texture outside the frame.
- Drive the progress from the measured startup steps or the client timeline.
  If the authored progress is not observable, use the documented startup steps
  and mark the timing as a fallback with a stable reason.
- Block input during the screen. Match the client's transition to the account
  screen or mark the transition as a fallback.
- Keep the screen in `game/` as composition. Do not read NIF blocks.
- Add a deterministic trace and a fixed-step capture. A screenshot alone is
  not acceptance.

## Implementation

- `docs/research/startup-loading.md` records the COMPACT and Legacy 2015
  string references, the initializer order, the 10/20/70/90/100 checkpoints,
  the localized splash text source and the measured bar interior.
- `MenuAssetId::StartupBackground` and `StartupProgress` resolve
  `resmenu/loading/NowLoading.TGA` and `resmenu/loading/ProgressBar.tga`
  through `MenuAssetMap`.
- `game/src/menu/startup.rs` owns the startup state, the black backdrop, the
  4:3 fit, the progress fill and the deterministic trace.
- The account build waits until at least one startup frame has rendered. It
  then advances through real build stages behind the splash; the bar changes
  only when a stage completes.
  - 10: account background resolved and parsed.
  - 20: scene, lights, camera and UI cameras built.
  - 70: the four account panels built.
  - 90: decor and licence textures built.
  - 100: typed text prepared and the splash removed.
- The fill uses the measured slot, offset four pixels down to
  `(285, 580)..(795, 596)`; it is clipped to the checkpoint percentage and
  never draws outside the frame.
- `MENU_STARTUP_STEP=<percent>` pins the splash for captures;
  `MENU_STARTUP_TRACE=1` prints the checkpoints.
- **User override 2026-12-08:** the splash holds at 0% for 3.0 s before the
  account asset task starts, and at 100% for 3.0 s before the UI-020 fade to
  the account. Both are user-authored `ValueSource::Authored` values, not
  measured client checkpoints. `MENU_STARTUP_HOLD_SECONDS` and
  `MENU_STARTUP_COMPLETE_HOLD_SECONDS` override them; `0` skips a hold for
  captures. `MENU_STARTUP_STEP` pins skip both holds unless the hold env is
  set explicitly. The trace prints both holds.
- The 100% handoff is the UI-020 fade; the bar itself is not timed.

## Verification

- `cargo test -p fiesta-game`: 33 passed, including the startup checkpoint
  values and measured bar interior.
- Fixed-step captures at 1024x768 and 1280x720 show the authored splash,
  black 4:3 bars and the 70% fill inside the bar at the corrected offset.
- A normal run reaches 100, removes the splash and shows the account screen;
  the trace lists 10/20/70/90/100 and `done`, with no timer between them.
- Follow-up 2026-12-08: 94 tests green. Captures show the empty bar during the
  0% hold and the full bar during the 100% hold
  (`MENU_STARTUP_COMPLETE_HOLD_SECONDS=10` for the visual); the account appears
  after the fade.
- `cargo run -p taskboard -- --check` and `tools/verify` are green.

## Out of scope

- The per-zone map loading screen (`UI-003`), its zone image lookup and the
  `NowLoadingTextColor` reveal overlay.
- The account screen composition (`UI-002`, `F4-login-account-screen`).
- Intro movies, publisher logos and BGM.
- The login/server handshake.
- Multi-profile UI or live profile switching.

## Split rule

If the binary evidence reveals a separate startup/login state machine that is
larger than this screen, create a research task and stop. Do not invent
progress values or a timed bar.
