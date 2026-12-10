# Audio category

## Sub-areas

- Audio containers and playback: WAV, MP3, Miles PE, BGM, ambience, damage
  and UI sounds.
- MCO: `fiesta-mco` parses the container; the payload is not interpreted yet.

## Current state

- `crates/fiesta-audio` parses WAV, MP3 and Miles PE containers.
- Every audio file in the corpus is accounted. The only rejected file is
  `Sample Music.wav`, which is not a RIFF container.
- BGM, ambience and damage planners exist (`bgm.rs`, `ambience.rs`,
  `damage.rs`) and are exercised by `sounddump`.
- `AUDIO-002` added the BGM consumer: the menu plays `title01.mp3`, and
  `FIESTA_BGM_MAP=<map>` starts an authored `MapViewInfo` playlist.
- `AUDIO-007` gates BGM, the `AUDIO-006` intro and UI one-shots on the
  `AccountReady` event; `BgmRequest::Stop` handles the account quit path.
- `AUDIO-008` checked both client binaries for audio fade. No fade API,
  string or volume ramp was found; the port keeps direct volume and
  start/stop.
- `AUDIO-009` adds the user-requested, non-vanilla menu ambient bed:
  `MenuAmbiencePlugin` plays two looping tracks at 50% on login, gated on
  `AccountReady`, and accepts a typed charselect switch. `UI-005` is Done, so
  the charselect trigger is now implementable; it needs a ready event at the
  end of the charselect build.
- `SfxPlugin` handles the authored `SFX_CLICK.wav` on button/input clicks.
  PCM16 one-shots are resampled to 48 kHz with a band-limited kernel before
  playback, so rodio's linear mixer does not alias the 22.05 kHz click.
  Hover/notify and the option-panel volume are UI-owned and still blocked in
  `AUDIO-003`.
- World ambience (`ambience.rs`) and damage playback still have no runtime
  consumer. The menu loop bed above is separate from that world path.
- `AUDIO-001` audited the families and consumers. The measured numbers and
  binary evidence are in the task file.
- `AUDIO-005` closed the semantics classification: volume domain, time unit,
  loop-count contract and UI registry are recorded; `BGMVol`, `BGMDlyTime`, the
  BGM loop setting, the UI event map and the Fiesta 3D values stay marked
  fallbacks in `docs/research/audio-semantics.md`.
- `AUDIO-006` added the account/title intro: `EFX_Total_master.mp3` and
  `title01.mp3` start together immediately after `AccountReady`; the sting
  starts 1.0 s into the track to skip the silent lead-in. `title01.mp3` plays
  once, then `title02.mp3` follows and loops. `Title02.mp3` is also available
  through `BgmRequest::Track`; `s_title.wav` stays a fallback until its trigger
  is proven.
- MCO: `crates/fiesta-mco` parses the container. The payload is recorded as
  `MCO_UNINTERPRETED_PAYLOAD` in the corpus report. There is no runtime
  consumer.

## Open

- `AUDIO-003`: click path implemented; **blocked** on the UI-owned option
  panel, hover/notify triggers.
- `AUDIO-004`: world SFX and ambience playback, **blocked** on the map/world
  runtime (`GAME-001`, `MAP-001`).
- `AUDIO-009`: login ambient bed done; charselect pair configured and
  **unblocked** by `UI-005`. The charselect ready-event trigger is the
  remaining implementation. User-requested non-vanilla extension.
- `MCO-001`: payload semantics, runtime need and the decision whether the
  format is needed for the offline port.

## Rules

- Audio semantics are marked fallbacks until a client measurement exists.
- No scene-specific audio hacks.
- A missing file is a typed error or a marked fallback.
- Do not guess the MCO payload layout. Use client evidence.
- If MCO is not needed, mark it out of scope with a reason; do not delete the
  parser.
- Websearch may be used for codec and library references, not as evidence for
  authored audio semantics. Cite the URL; never copy game code or assets.
