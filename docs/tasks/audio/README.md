# Audio category

## Current state

- `crates/fiesta-audio` parses WAV, MP3 and Miles PE containers.
- Every audio file in the corpus is accounted. The only rejected file is
  `Sample Music.wav`, which is not a RIFF container.
- BGM, ambience and damage planners exist (`bgm.rs`, `ambience.rs`,
  `damage.rs`) and are exercised by `sounddump`.
- The game crate has no audio consumer. The menu has no playback path; the old
  menu audio modules were removed with the reset.
- `AUDIO-001` audited the families and consumers. The measured numbers and
  binary evidence are in the task file.

## Open

- `AUDIO-002`: BGM runtime playback.
- `AUDIO-003`: UI and event-driven sound playback, blocked by `AUDIO-005`.
- `AUDIO-004`: world SFX and ambience playback, blocked by `AUDIO-005`.
- `AUDIO-005`: audio semantics measurement, **blocked** on runtime observation.
  Static evidence is in `docs/research/audio-semantics.md`; the UI registry is
  in `docs/generated/AUDIO_UI_SOUNDS.md`.
- `OptionSound.mco` stays with `MCO-001`; it is not an SHN table.

## Rules

- Audio semantics are marked fallbacks until a client measurement exists.
- No scene-specific audio hacks.
- A missing file is a typed error or a marked fallback.
