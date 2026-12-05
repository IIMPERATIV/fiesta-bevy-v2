---
id: AUDIO-003
title: UI and event-driven sound playback
category: audio
status: todo
priority: p4
depends_on: [AUDIO-001, AUDIO-005]
evidence:
  - docs/tasks/audio/Done/AUDIO-001-runtime-playback-audit.md
  - docs/research/binary-evidence.md
  - crates/fiesta-audio/src/index.rs
acceptance:
  - a table lists each UI event and its authored file
  - one real menu interaction plays the authored file in a test or capture
  - the sound option panel controls the shared UI volume
  - missing or unmapped sounds are typed errors or marked fallbacks
  - tools/verify is green
---

# AUDIO-003 UI and event-driven sound playback

## Context

The 2015 client carries explicit UI sound paths such as
`interface\SFX_CLICK.wav`, `interface\SFX_LVUP.wav` and
`interface\SFX_MoneyGet.wav`, plus the state names `SoundNor`, `SoundOver`,
`SoundClick` and the authored `Game\Option_Sound.nif` panel. The files exist
under `ressound\Interface` (121 WAV, 2 MP3), but no runtime consumer exists.

## Scope

- Record the authored trigger map from the client strings and the sound option
  panel before implementing it.
- Play UI sounds through one shared audio service, not per-menu code.
- Cover hover, click, notify and the authored option volume.
- Keep the existing D5 name resolution; unresolved names stay unresolved.
- Do not add scene-specific sound hacks.

## Acceptance

- A table lists each UI event and its authored file.
- One real menu interaction plays the authored file in a test or capture.
- The sound option panel controls the shared UI volume.
- `tools/verify` is green.

## Out of scope

BGM, map ambience, character/mob effects and 3D positioning.
