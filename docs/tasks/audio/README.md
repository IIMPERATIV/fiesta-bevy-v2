# Audio category

## Current state

- `crates/fiesta-audio` parses WAV, MP3 and Miles PE containers.
- Every audio file in the corpus is accounted. The only rejected file is
  `Sample Music.wav`, which is not a RIFF container.
- BGM, ambience and damage planners exist (`bgm.rs`, `ambience.rs`,
  `damage.rs`) and are exercised by `sounddump`.
- `AUDIO-002` added the BGM consumer: the menu plays `title01.mp3`, and
  `FIESTA_BGM_MAP=<map>` starts an authored `MapViewInfo` playlist.
- Ambience, damage and UI playback have no runtime consumer yet.
- `AUDIO-001` audited the families and consumers. The measured numbers and
  binary evidence are in the task file.

## Open

- `AUDIO-003`: UI and event-driven sound playback, blocked by `AUDIO-005`.
- `AUDIO-004`: world SFX and ambience playback, blocked by `AUDIO-005`.
- `AUDIO-006`: title and account intro sounds (`EFX_Total_master.mp3`,
  `Title02.mp3`, `s_title.wav`), depends on `AUDIO-002`.
- `AUDIO-005`: audio semantics measurement, **blocked** on runtime observation.
  Static evidence is in `docs/research/audio-semantics.md`; the UI registry is
  in `docs/generated/AUDIO_UI_SOUNDS.md`.
- `OptionSound.mco` stays with `MCO-001`; it is not an SHN table.

## Rules

- Audio semantics are marked fallbacks until a client measurement exists.
- No scene-specific audio hacks.
- A missing file is a typed error or a marked fallback.
