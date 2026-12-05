---
id: AUDIO-002
title: BGM runtime playback
category: audio
status: done
priority: p4
depends_on: [AUDIO-001]
evidence:
  - docs/formats/audio.md
  - crates/fiesta-audio/src/bgm.rs
  - crates/fiesta-runtime/src/bgm.rs
  - game/src/main.rs
  - docs/research/audio-semantics.md
  - docs/tasks/audio/Done/AUDIO-001-runtime-playback-audit.md
acceptance:
  - MapViewInfo playlists drive playback order, loop, delay and gain in the running game
  - unresolved tracks stay unresolved and missing files are typed errors or marked fallbacks
  - a test proves track selection, delay and gain from an authored MapViewInfo row
  - tools/verify is green
---

# AUDIO-002 BGM runtime playback

## Context

`fiesta-audio` already reads `MapViewInfo.shn` and resolves `BGM_Name_01..03`
through the authored sound index. The game has no playback consumer. The
canonical corpus has 138 maps and 165 track fields; 164 resolve and
`E_Hwin.mp3` stays unresolved.

## Scope

- Add the runtime BGM consumer in `fiesta-runtime`/`game`, not a scene-specific
  branch.
- Play the authored order `01`, `02`, `03`; empty fields are skipped.
- Honour `BGMDlyTime` and `BGMVol` through the existing T1/T2 marked rules until
  AUDIO-005 measures them.
- Missing or unresolved tracks stay visible; do not repair a name.
- No UI, effect or positional audio in this task.

## Implementation

- `crates/fiesta-runtime/src/bgm.rs`: `BgmPlugin`, `BgmConfig`, `BgmRequest`,
  `BgmState`. The state machine owns order, skipping, the inter-track delay and
  the whole-playlist wrap; Bevy spawns one `AudioPlayer` per track with
  `PlaybackSettings::ONCE` and `Volume::Linear(track.gain)`.
- `game/src/main.rs`: installs `BgmPlugin` and inserts `BgmConfig`. The menu
  plays the authored `title01.mp3`; `FIESTA_BGM_MAP=<map>` starts a
  `MapViewInfo` playlist, which is the map-entry path until map mode exists.
  `NO_AUDIO=1` disables playback.
- `BgmState::from_playlist` takes `load_bgm`/`plan_bgm` output verbatim; the
  unresolved list is reported, never repaired.

## Verification

- `cargo test -p fiesta-runtime bgm`: authored row selects `A.mp3` then
  `B.wav`, delay 10 s, gain 0.90, and wraps back to `A.mp3`.
- Running game, `FIESTA_BGM_MAP=Adl`:
  `tracks=3 delay=10.000s gain=0.90 unresolved=0`, plays `Adl.mp3`.
- Running game, `FIESTA_BGM_MAP=E_Hwin`:
  `unresolved E_Hwin.mp3`, `unresolved=1`, no track started.
- Running game without a map: `tracks=1 delay=0.000s gain=1.00`, plays
  `title01.mp3`.
- `tools/verify` is green.

## Out of scope

UI sounds, world effects, ambience zones, 3D audio and binary measurement.
