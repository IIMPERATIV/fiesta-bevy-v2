---
id: AUDIO-003
title: UI and event-driven sound playback
category: audio
status: blocked
priority: p4
depends_on: [AUDIO-001, AUDIO-005]
evidence:
  - docs/tasks/audio/Done/AUDIO-001-runtime-playback-audit.md
  - docs/research/binary-evidence.md
  - docs/generated/AUDIO_UI_SOUNDS.md
  - game/src/menu/account.rs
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

## Blocker

The account menu has no `Game\Option_Sound.nif` instance and no typed UI event
bus for hover/notify. `SoundNor`, `SoundOver` and `SoundClick` belong to the
option/system menu (their code region references `SystemWin`, `Theme`,
`GameClick`, `KeyRemappingClick`, `LogoutClick`), not the account panels.

A click-only one-shot would satisfy only part of the acceptance. The shared
volume control and the authored trigger map need UI-side work: an option panel
or an equivalent typed sound-event source plus a volume resource. That belongs
to the UI category; adding it here would be a scene-specific audio hack. The
audio service can be implemented once the UI emits typed events.

## Evidence

- `docs/generated/AUDIO_UI_SOUNDS.md` (66 registered UI files)
- `docs/research/audio-semantics.md` (registry and option/system split)
- `game/src/menu/account.rs` (hover/click hooks, no sound event)

## Out of scope

BGM, map ambience, character/mob effects and 3D positioning.
