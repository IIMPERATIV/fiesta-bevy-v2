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
  - crates/fiesta-audio/src/resample.rs
  - crates/fiesta-runtime/src/sfx.rs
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

## Implementation (2026-12-06)

The click path is implemented:

- `SfxPlugin` owns the shared `SfxRequest::UiClick` resolution through
  `SoundIndex` and plays `SFX_CLICK.wav` with `PlaybackSettings::DESPAWN`.
- `account::pointer` emits one `UiClick` for a hit shape or an input box
  (`ID`/`Password`); `MENU_UI_SOUND_TEST=click` exercises the same path once
  after `AccountReady`.
- `SfxRequest::SetVolume` is the shared 0..1 UI volume control.
- `FIESTA_UI_CLICK=<file>` overrides the click file for an A/B playback check;
  default remains `SFX_CLICK.wav`.
- `fiesta_audio::resample_wav_pcm16` resamples PCM16 one-shots to 48 kHz with a
  band-limited kernel before they reach `AudioSource`.
- Hover/notify remain unmapped; the authored file table lists only the
  confirmed click mapping.

## Playback-rate fix (2026-12-06)

`SFX_CLICK.wav` is 22.05 kHz and its body is an 11.025 kHz tone, exactly at the
source Nyquist frequency. `rodio`'s mixer converts 22.05 kHz to the device rate
with linear interpolation, which turns that tone into a triangle wave and folds
its third harmonic into 15 kHz at 48 kHz. The authored file played through a
band-limited resampler (ffmpeg reference) has no energy in 12-16 kHz; the rodio
path had 4.5% of its energy there, which made the click sound sharper/higher
than the file opened outside the game.

`fiesta_audio::resample_wav_pcm16` now resamples PCM16 one-shots to 48 kHz with
a Hann-windowed sinc kernel before they reach `AudioSource`. The resampled
click matches the ffmpeg reference: 2,412 frames, 50.25 ms, 11 kHz peak, zero
energy in 12-16 kHz. The reader still returns authored values; only the
playback copy is resampled.

## Blocker

The account menu has no `Game\Option_Sound.nif` instance, so the authored sound
option panel cannot drive `SfxRequest::SetVolume` yet. Hover/notify triggers
are also UI-owned and not proven. The audio side is ready; the remaining panel
and trigger wiring belongs to the UI category.

## UI event table

| Authored event | File | State |
|---|---|---|
| Button/input click in the account UI | `interface\SFX_CLICK.wav` | Confirmed, implemented |
| Hover | - | Fallback, trigger not proven |
| Notify | - | Fallback, trigger not proven |

## Evidence

- `docs/generated/AUDIO_UI_SOUNDS.md` (66 registered UI files)
- `docs/research/audio-semantics.md` (registry and option/system split)
- `crates/fiesta-audio/src/resample.rs` (band-limited one-shot resampling)
- `game/src/menu/account.rs` (hover/click hooks, no sound event)

## Out of scope

BGM, map ambience, character/mob effects and 3D positioning.
