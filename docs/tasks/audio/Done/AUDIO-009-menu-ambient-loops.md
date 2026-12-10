---
id: AUDIO-009
title: Menu ambient loops for login and charselect
category: audio
status: done
priority: p2
depends_on: [AUDIO-007, UI-005]
evidence:
  - crates/fiesta-runtime/src/sfx.rs
  - crates/fiesta-runtime/src/sfx/menu_ambience.rs
  - game/src/menu/account.rs
  - game/src/menu/charselect.rs
  - crates/fiesta-runtime/src/bgm.rs
  - game/src/main.rs
  - game/src/menu/mod.rs
  - docs/research/audio-semantics.md
  - docs/tasks/audio/Done/AUDIO-007-scene-synchronized-audio.md
  - docs/tasks/ui/Done/UI-005-character-select.md
acceptance:
  - a typed menu-ambience service plays two authored loops simultaneously at the configured gain
  - the login scene plays sfx_Sky wind-02.wav and SFX_EldpPri01.wav, each at 50% linear gain, looping simultaneously
  - the charselect scene plays SFX_RouCosCoast01.wav and sfx_Sky wind-02.wav, each at 50% linear gain, looping simultaneously
  - the ambient layer starts only after the scene is ready and switches or stops on the scene transition
  - the shared NO_AUDIO gate and the UI volume setting are respected
  - resolved tracks come from fiesta_audio::SoundIndex and a typed request, not from a hardcoded path in game/
  - a deterministic trace names scene, track, gain, loop and play/stop; a capture confirms both loops
  - the addition is documented as a user-requested non-vanilla menu extension
  - tools/verify is green
---

# AUDIO-009 Menu ambient loops for login and charselect

## Context

**This is a user-requested non-vanilla menu extension.** The original client's
account menu uses BGM plus the `EFX_Total_master.mp3` sting; it has no ambient
bed. The user finds an ambient layer fitting and wants it in the menu. It is
documented as a deviation so it is never mistaken for a fidelity task.

The authored files exist in both gate corpora under `ressound/`:

| Scene | Tracks | Gain |
|---|---|---:|
| Login / account | `sfx_Sky wind-02.wav` + `SFX_EldpPri01.wav` | 50% each |
| Charselect | `SFX_RouCosCoast01.wav` + `sfx_Sky wind-02.wav` | 50% each |

Both tracks in a scene play **simultaneously** and **loop**. Note the authored
spelling: `sfx_Sky wind-02.wav` has a lowercase `sfx` and a space; keep the
exact file name.

`AUDIO-007` gates BGM and one-shots on `AccountReady`; `SfxPlugin` is
one-shot-only (`PlaybackSettings::DESPAWN`). A separate looping ambient path is
needed. `UI-005` provides the charselect scene and its readiness point.

## Scope

- Add a typed menu-ambience service (for example `MenuAmbience` /
  `AmbientRequest`) in `fiesta-runtime`:
  - a set of tracks with per-track linear gain
  - simultaneous playback and looping
  - play on scene ready, switch on scene change, stop on scene exit
  - respect `NO_AUDIO` and the shared UI volume
- Resolve every track through `fiesta_audio::SoundIndex`; `game/` supplies the
  scene's typed track list, never a hardcoded path.
- Login scene: start both loops after the account scene is ready
  (`AccountReady`).
- Charselect scene: start its pair when the charselect scene is ready, and
  stop the login pair. This half waits for `UI-005`.
- Keep the BGM/intro (`AUDIO-006`) and UI one-shots (`AUDIO-003`) untouched;
  the ambient layer must not start before the scene is ready.
- Add a deterministic trace: scene, track, gain, loop, play/stop, unresolved.
- Add a fixed capture with both loops active.
- Document the non-vanilla provenance in the code comment and the task.

## Acceptance

- Login plays both tracks at 50%, loops and simultaneously.
- Charselect plays its pair at 50%, loops and simultaneously, and the login
  pair stops.
- The ambient layer is silent during the splash and before scene readiness.
- `NO_AUDIO=1` starts no ambient track.
- A missing file is a typed error or a marked fallback, not a silent skip.
- No hardcoded path and no per-scene branch outside the typed scene track list.
- `tools/verify` is green.

## Implementation (2026-12-10)

The typed service and both scene halves are implemented:

- `fiesta-runtime/src/sfx/menu_ambience.rs` owns `MenuAmbiencePlugin`,
  `MenuAmbienceConfig`, `MenuAmbienceRequest`, `MenuAmbienceScene`,
  `AmbientTrack`, `MenuAmbienceState` and `AmbientGain`.
- `game/src/main.rs` supplies both typed track lists. Login is
  `sfx_Sky wind-02.wav` + `SFX_EldpPri01.wav`, charselect is
  `SFX_RouCosCoast01.wav` + `sfx_Sky wind-02.wav`, each at 0.5 linear gain.
- The service resolves every track through `fiesta_audio::SoundIndex`. A
  missing name is logged, stored in `MenuAmbienceState.unresolved` and
  reported as `menu ambience: unresolved ...`; it is not silently skipped.
- `MenuAmbiencePlugin::mark_ready` consumes `AccountReady`. The game's
  `account::sync_ambience` system sends the visible scene only after that
  readiness point; the service ignores earlier requests.
- `account::sync_ambience` maps `Screen::Account` to the login scene,
  `Screen::CharacterSelect` + `CharSelect.ready` to the charselect scene and
  every other screen to `Stop`. A charselect build in progress keeps the
  current bed until `CharSelect.ready` is set.
- `CharSelect.ready` is the post-build marker at the end of
  `charselect::build`, after every asset and UI node is spawned. The service
  stops the login pair before it starts the charselect pair.
- Both tracks are spawned in the same update with `PlaybackSettings::LOOP`.
  `Stop` is also written on the account `Quit` action.
- The effective gain is `track.gain * SfxState.volume`. `AmbientGain` keeps
  the authored 0.5 on the entity; `sync_menu_ambience_volume` applies later
  shared UI volume changes without restarting the loops.
- The trace is `menu ambience: scene=<Scene> track=<file> gain=0.50
  loop=true play` per track and `menu ambience: scene=<Scene> stop` on a
  switch or exit.
- `NO_AUDIO=1` leaves `MenuAmbienceConfig.enabled` false; no index is built
  and no scene request is sent.

## Verification (2026-12-10)

- `cargo test -q -p fiesta-runtime`: 244 + 3 + 17 + 7 tests pass, including
  the three menu-ambience resolution/gain tests.
- Login trace with `MENU_STARTUP_TRACE=1 AUDIO_TRACE=1` on the COMPACT client:
  `startup: AccountReady`, then
  `menu ambience: scene=Login track=sfx_Sky wind-02.wav gain=0.50 loop=true play`,
  then
  `menu ambience: scene=Login track=SFX_EldpPri01.wav gain=0.50 loop=true play`.
  The BGM intro and `title01.mp3` continue in parallel.
- Charselect trace with `MENU_LOGIN_SCREEN=charselect`: `startup: AccountReady`,
  then
  `menu ambience: scene=CharSelect track=SFX_RouCosCoast01.wav gain=0.50 loop=true play`,
  then
  `menu ambience: scene=CharSelect track=sfx_Sky wind-02.wav gain=0.50 loop=true play`.
  The login pair is not started; on a live switch the service stops it first.
- The traces are the deterministic capture; `audio009-login2.png` and
  `audio009-charselect2.png` are local menu captures (not committed).
- `NO_AUDIO=1` leaves `MenuAmbienceConfig.enabled` false, so no index is built
  and no ambient line is emitted.
- `tools/verify` is green.

## Out of scope

- Map and world ambience (`AUDIO-004`).
- UI click/hover/notify one-shots (`AUDIO-003`).
- The title/account intro and BGM order (`AUDIO-006`, `AUDIO-007`).
- Fades: `AUDIO-008` found no authored fade; direct start/stop stays.
- 3D positional ambience and listener occlusion.
