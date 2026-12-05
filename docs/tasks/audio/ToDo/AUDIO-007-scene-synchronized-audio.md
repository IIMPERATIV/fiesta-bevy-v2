---
id: AUDIO-007
title: Scene-synchronized audio lifecycle
category: audio
status: blocked
priority: p2
depends_on: [GAME-004]
evidence:
  - docs/tasks/game/ToDo/GAME-004-startup-loading-state.md
  - crates/fiesta-runtime/src/bgm.rs
  - game/src/main.rs
  - game/src/menu/mod.rs
  - docs/research/audio-semantics.md
  - docs/tasks/audio/Done/AUDIO-002-bgm-playback.md
  - docs/tasks/audio/Done/AUDIO-006-title-account-intro-sounds.md
  - docs/tasks/audio/ToDo/AUDIO-003-ui-and-event-sounds.md
acceptance:
  - BgmPlugin no longer starts a track in Startup; it waits for the scene AccountReady event
  - the account/title intro and BGM start only after the scene is visible; no audio plays during the splash or the account build unless explicitly authored
  - one-shot sounds use PlaybackSettings::DESPAWN and never loop; BGM starts after the intro
  - scene exit, loading and the exit dialog stop or fade the BGM through typed requests
  - UI and function sounds play only on authored triggers, never on spawn
  - a deterministic audio-state trace covers splash, AccountReady, intro, BGM loop and exit; the NO_AUDIO gate is respected
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# AUDIO-007 Scene-synchronized audio lifecycle

## Context

`BgmPlugin` currently calls `start_configured_bgm` in `Startup` and starts
`BgmConfig.menu_track` (`title01.mp3`) immediately. That is before the startup
splash and the account scene are visible. UI and function sounds can also be
requested while the scene is still loading.

`BgmRequest` already exists, but there is no scene gate. `AUDIO-006` defines the
account intro order (`EFX_Total_master.mp3` once, then `title01.mp3`), and
`AUDIO-003` defines UI/event sounds. Both need a common scene lifecycle.

`GAME-004` provides the startup state and the `AccountReady` event. This task
turns that event into the audio contract.

## Scope

- Remove the automatic `Startup` BGM start. `BgmConfig` may carry the desired
  menu track, but `BgmPlugin` must wait for `AccountReady`.
- Define a typed scene audio state:
  - `Splash` (silent unless an authored splash cue exists)
  - `AccountReady`
  - `AccountExit`/`Loading`
- Route BGM through `BgmRequest`:
  - `Track` on `AccountReady`
  - `Stop`/fade on exit or loading
- Play the `AUDIO-006` master sting as a one-shot on `AccountReady`, then start
  the title BGM. The sting must not loop.
- Keep one-shot and UI/function sounds event-driven:
  - authored UI event → typed audio cue
  - no sound at entity spawn
  - `PlaybackSettings::DESPAWN` for one-shots
- Respect `NO_AUDIO` and the `SoundIndex` resolution path.
- Add a deterministic audio-state trace:
  - splash: no BGM
  - AccountReady: intro once
  - intro end: BGM loop
  - exit/loading: BGM stop/fade
- Tests with a synthetic scene event and a synthetic intro/BGM source.

## Acceptance

- No BGM before `AccountReady`.
- The intro plays exactly once; the BGM follows and loops.
- Exit/loading stops or fades BGM.
- UI/function sounds require an authored trigger.
- `NO_AUDIO` disables the same path.
- `tools/verify` is green.

## Blocker

`GAME-004` is still open and does not yet expose `AccountReady` or an
equivalent startup state. The audio layer cannot invent that event name or add
game state without changing the game task's scope. Once `GAME-004` lands, this
task removes the `Startup` BGM launch and gates BGM/intro/UI one-shots on the
typed scene event.

## Out of scope

- Startup state/async scene build (`GAME-004`).
- New audio decoding or corpus measurement (`AUDIO-001`/`AUDIO-005`).
- UI layout and splash visuals (`UI-010`).
- Gameplay ambience and world SFX (`AUDIO-004`).
