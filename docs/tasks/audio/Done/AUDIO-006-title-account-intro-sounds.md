---
id: AUDIO-006
title: Title and account intro sounds
category: audio
status: done
priority: p4
depends_on: [AUDIO-002]
evidence:
  - docs/research/audio-semantics.md
  - crates/fiesta-runtime/src/bgm.rs
  - game/src/main.rs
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

## Implementation

- `BgmConfig.intro_track` carries the authored intro; the game sets
  `EFX_Total_master.mp3` with `intro_delay_secs = 0.0` and a 1.0 s
  `intro_start_secs` offset (`FIESTA_BGM_INTRO_START` overrides it). The
  authored file begins with about one second of near-silence, so the offset
  makes the audible intro arrive earlier.
- `BgmState` gained an `IntroDelay`/`Intro` phase and a separate one-shot
  entity. `start_intro` uses `PlaybackSettings::DESPAWN` (never loops) and
  `with_start_position` for the offset; `update_bgm` waits for the live sink,
  then hands over to the `title01.mp3` playlist.
- `Title02.mp3` is reachable through the existing `BgmRequest::Track` path.
- `s_title.wav` stays a documented fallback: its authored trigger is not
  proven, so it is not started.

## Verification

- `cargo test -q -p fiesta-runtime bgm`: the authored row test and the separate
  intro one-shot test pass.
- Running game without a map:
  `bgm: intro EFX_Total_master.mp3 once`, then
  `bgm: intro start offset 1.00s`, then
  `bgm: playing title01.mp3 gain=1.00` once. The intro has no delay after
  `AccountReady` (`tick_intro_delay(0.0)` is immediately true); the 1.0 s
  offset trims the silent lead-in.
- `NO_AUDIO=1` starts neither the intro nor the BGM.
- `tools/verify` is green.

## Out of scope

General UI click/result sounds (AUDIO-003), character-create sounds, world SFX
and ambience (AUDIO-004), and binary measurement beyond the listed anchors.
