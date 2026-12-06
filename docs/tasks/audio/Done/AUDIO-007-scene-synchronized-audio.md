---
id: AUDIO-007
title: Scene-synchronized audio lifecycle
category: audio
status: done
priority: p2
depends_on: [GAME-004]
evidence:
  - docs/tasks/game/Done/GAME-004-startup-loading-state.md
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
  - one-shot sounds use PlaybackSettings::DESPAWN and never loop; the intro and title01 start together
  - scene exit, loading and the exit dialog stop or fade the BGM through typed requests
  - UI and function sounds play only on authored triggers, never on spawn
  - a deterministic audio-state trace covers splash, AccountReady, intro plus title01, title02 loop and exit; the NO_AUDIO gate is respected
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# AUDIO-007 Scene-synchronized audio lifecycle

## Context

`BgmPlugin` currently calls `start_configured_bgm` in `Startup` and starts
the configured menu track (`title01.mp3`) immediately. That is before the startup
splash and the account scene are visible. UI and function sounds can also be
requested while the scene is still loading.

`BgmRequest` already exists, but there is no scene gate. `AUDIO-006` defines the
account intro: `EFX_Total_master.mp3` and `title01.mp3` start together, then
`title02.mp3` follows `title01.mp3` and loops. `AUDIO-003` defines UI/event
sounds. Both need a common scene lifecycle.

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
- Play the `AUDIO-006` master sting as a one-shot on `AccountReady` together
  with `title01.mp3`. The sting must not loop and must not gate the BGM.
- Keep one-shot and UI/function sounds event-driven:
  - authored UI event → typed audio cue
  - no sound at entity spawn
  - `PlaybackSettings::DESPAWN` for one-shots
- Respect `NO_AUDIO` and the `SoundIndex` resolution path.
- Add a deterministic audio-state trace:
  - splash: no BGM
  - AccountReady: intro once plus `title01.mp3`
  - `title01.mp3` end: `title02.mp3` loop
  - exit/loading: BGM stop/fade
- Tests with a synthetic scene event and a synthetic intro/BGM source.

## Acceptance

- No BGM before `AccountReady`.
- The intro plays exactly once together with `title01.mp3`; `title02.mp3`
  follows and loops.
- Exit/loading stops or fades BGM.
- UI/function sounds require an authored trigger.
- `NO_AUDIO` disables the same path.
- `tools/verify` is green.

## Implementation

`GAME-004` now emits `fiesta_runtime::scene_events::AccountReady`. Both audio
plugins use it:

- `BgmPlugin` no longer starts in `Startup`. `start_bgm_on_account_ready`
  waits for the typed event, then the `Start` phase spawns the `AUDIO-006`
  intro and `title01.mp3` in the same frame.
- `SfxPlugin` has a `ready` gate; `mark_ready` consumes the same event. UI
  one-shots are ignored during the splash and account build.
- `BgmRequest::Stop` is written on the account `Quit` action before `AppExit`.
- One-shots use `PlaybackSettings::DESPAWN`; BGM remains `ONCE` with the
  authored `title01.mp3` -> `title02.mp3` playlist and `title02.mp3` looping.
- The `NO_AUDIO` gate disables both plugins.

## Verification

- `MENU_STARTUP_TRACE=1` runtime trace:
  `startup: AccountReady` appears **before**
  `bgm: scene AccountReady`, then `bgm: tracks=2`, then
  `bgm: intro EFX_Total_master.mp3 once`, `bgm: intro start offset 1.00s`
  and `bgm: playing title01.mp3` in the same `Start` phase.
- No `bgm`/`sfx` line appears before `AccountReady`.
- `MENU_UI_SOUND_TEST=click` emits one `SFX_CLICK.wav` request after the gate.
- `cargo test -p fiesta-runtime` and `tools/verify` are green.

## Out of scope

- Startup state/async scene build (`GAME-004`).
- New audio decoding or corpus measurement (`AUDIO-001`/`AUDIO-005`).
- UI layout and splash visuals (`UI-010`).
- Gameplay ambience and world SFX (`AUDIO-004`).
