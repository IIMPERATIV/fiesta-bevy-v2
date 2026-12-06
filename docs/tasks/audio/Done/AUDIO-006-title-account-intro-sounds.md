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
  - Title01.mp3 and EFX_Total_master.mp3 start together; Title02.mp3 follows Title01.mp3
  - Title02.mp3 is also reachable through a typed BGM request
  - s_title.wav is wired to its authored trigger or stays a marked fallback
  - a test proves the master sting does not loop, title01 starts in parallel and title02 follows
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
- User observation 2026-12-06: in the original client `Title01.mp3` and
  `EFX_Total_master.mp3` start in parallel; when `Title01.mp3` ends,
  `Title02.mp3` starts.
- `s_title.wav` is passed to a virtual sound call at `0x40C82F`; its exact
  trigger is not proven.

See `docs/research/audio-semantics.md` (Account / title scene).

## Scope

- Start `EFX_Total_master.mp3` once together with `title01.mp3`, matching the
  authored init path. The sting must not gate the BGM.
- Play `title01.mp3` once, then start `title02.mp3` as the looping title BGM.
- Keep `Title02.mp3` reachable through the typed `BgmRequest::Track` path.
- Add `s_title.wav` only when its authored trigger is proven; otherwise record
  it as a marked fallback.
- Extend the existing `BgmPlugin`/`BgmState` path; no new audio subsystem.
- Respect the existing `NO_AUDIO` gate and `SoundIndex` resolution.

## Acceptance

- The account/title startup plays the master sting exactly once.
- `title01.mp3` starts together with the sting; `title02.mp3` follows
  `title01.mp3` and loops.
- `Title02.mp3` is reachable through a typed BGM request.
- `s_title.wav` has a proven trigger or a stable fallback reason.
- One test proves the one-shot sting does not loop, `title01.mp3` starts in
  parallel, and `title02.mp3` follows.
- `tools/verify` is green.

## Implementation

- `BgmConfig.menu_tracks` carries `title01.mp3` then `title02.mp3`.
  `BgmConfig.intro_track` carries `EFX_Total_master.mp3` with a 1.0 s
  `intro_start_secs` offset (`FIESTA_BGM_INTRO_START` overrides it). The
  authored file begins with about one second of near-silence, so the offset
  makes the audible intro arrive earlier.
- `BgmState` gained a `Start` phase that spawns the intro one-shot and the
  first menu track in the same update. `start_intro` uses
  `PlaybackSettings::DESPAWN` (never loops) and `with_start_position` for the
  offset; `update_intro` clears the one-shot independently, so it never gates
  the playlist.
- `BgmState.loop_last` keeps the last menu track (`title02.mp3`) on repeat
  after `title01.mp3` has played once.
- `s_title.wav` stays a documented fallback: its authored trigger is not
  proven, so it is not started.

## Verification

- `cargo test -q -p fiesta-runtime bgm`: the authored row test, the parallel
  intro/title01 test and the title01 -> title02 loop test pass.
- Running game without a map:
  `bgm: tracks=2 delay=0.000s gain=1.00 unresolved=0`, then
  `bgm: intro EFX_Total_master.mp3 once`, `bgm: intro start offset 1.00s` and
  `bgm: playing title01.mp3 gain=1.00` from the same `Start` phase. The 1.0 s
  offset trims the silent lead-in; `title02.mp3` follows after `title01.mp3`.
- `NO_AUDIO=1` starts neither the intro nor the BGM.
- `tools/verify` is green.

## Out of scope

General UI click/result sounds (AUDIO-003), character-create sounds, world SFX
and ambience (AUDIO-004), and binary measurement beyond the listed anchors.
