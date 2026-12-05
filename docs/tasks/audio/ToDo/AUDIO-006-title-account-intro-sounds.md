---
id: AUDIO-006
title: Title and account intro sounds
category: audio
status: todo
priority: p4
depends_on: [AUDIO-002]
evidence:
  - docs/research/audio-semantics.md
  - crates/fiesta-runtime/src/bgm.rs
  - docs/generated/AUDIO_UI_SOUNDS.md
  - docs/tasks/audio/Done/AUDIO-002-bgm-playback.md
acceptance:
  - EFX_Total_master.mp3 plays once on account/title startup
  - Title02.mp3 is available as the alternate authored BGM request
  - s_title.wav is wired to its authored trigger or stays a marked fallback
  - a test proves the master sting does not loop and the title BGM starts after it
  - tools/verify is green
---

# AUDIO-006 Title and account intro sounds

## Context

`AUDIO-002` plays the authored title BGM (`title01.mp3`) from the menu, but the
original account initialization has more than one sound:

- `EFX_Total_master.mp3` is loaded at `0x45F26C` in the login/account init
  function via the `%s%s` ResSound path.
- `Title01.mp3` is pushed to the BGM wrapper at `0x45F320` in the same function.
- `Title02.mp3` is requested from `0x40774B` and `0x46062A` when no BGM is
  active.
- `s_title.wav` is passed to a virtual sound call at `0x40C82F`; its exact
  trigger is not proven.

See `docs/research/audio-semantics.md` (Account / title scene).

## Scope

- Play `EFX_Total_master.mp3` once before the title BGM, then start
  `title01.mp3` as the looping BGM, matching the authored init path.
- Expose `Title02.mp3` as an authored alternate BGM request so the later title
  state machine can select it; do not invent its trigger.
- Add `s_title.wav` only when its authored trigger is proven; otherwise record
  it as a marked fallback.
- Extend the existing `BgmPlugin`/`BgmState` path; no new audio subsystem.
- Respect the existing `NO_AUDIO` gate and `SoundIndex` resolution.

## Acceptance

- The account/title startup plays the master sting exactly once.
- `title01.mp3` starts after the sting and loops as BGM.
- `Title02.mp3` is reachable through a typed BGM request.
- `s_title.wav` has a proven trigger or a stable fallback reason.
- One test proves the one-shot sting does not loop and the BGM follows it.
- `tools/verify` is green.

## Out of scope

General UI click/result sounds (AUDIO-003), character-create sounds, world SFX
and ambience (AUDIO-004), and binary measurement beyond the listed anchors.
