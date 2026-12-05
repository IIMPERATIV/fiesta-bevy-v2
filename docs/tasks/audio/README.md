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
- `BgmPlugin` starts the menu track in `Startup`, before the account scene is
  visible. `AUDIO-007` adds the scene-ready gate.
- Ambience, damage and UI playback have no runtime consumer yet.
- `AUDIO-001` audited the families and consumers. The measured numbers and
  binary evidence are in the task file.
- `AUDIO-005` closed the semantics classification: volume domain, time unit,
  loop-count contract and UI registry are recorded; `BGMVol`, `BGMDlyTime`, the
  BGM loop setting, the UI event map and the Fiesta 3D values stay marked
  fallbacks in `docs/research/audio-semantics.md`.
- `AUDIO-006` added the account/title intro: `EFX_Total_master.mp3` plays once
  with `PlaybackSettings::DESPAWN`, then `title01.mp3` becomes the BGM.
  `Title02.mp3` is available through `BgmRequest::Track`; `s_title.wav` stays
  a fallback until its trigger is proven.
- MCO: `crates/fiesta-mco` parses the container. The payload is recorded as
  `MCO_UNINTERPRETED_PAYLOAD` in the corpus report. There is no runtime
  consumer.

## Open

- `AUDIO-003`: UI and event-driven sound playback, **blocked** on the UI-owned
  option panel / typed sound-event source.
- `AUDIO-004`: world SFX and ambience playback, **blocked** on the map/world
  runtime (`GAME-001`, `MAP-001`).
- `AUDIO-007`: scene-synchronized audio lifecycle, **blocked** on `GAME-004`
  (`AccountReady`/startup state).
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
