---
id: AUDIO-002
title: BGM runtime playback
category: audio
status: todo
priority: p4
depends_on: [AUDIO-001]
evidence:
  - docs/formats/audio.md
  - crates/fiesta-audio/src/bgm.rs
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

## Acceptance

- A map entry starts its playlist in the running game.
- Loop and delay are observable and tested.
- The unresolved `E_Hwin.mp3` reference is reported, not silently dropped.
- `tools/verify` is green.

## Out of scope

UI sounds, world effects, ambience zones, 3D audio and binary measurement.
