# Audio category

## Current state

- `crates/fiesta-audio` parses WAV, MP3 and Miles PE containers.
- Every audio file in the corpus is accounted. The only rejected file is
  `Sample Music.wav`, which is not a RIFF container.
- The old menu audio modules were removed with the game-crate reset. There is
  no active playback path in the menu right now.

## Open

- Runtime playback for BGM, effects and UI sounds.
- BGM volume, delay and loop semantics.
- 3D or positional audio for map effects.
- Audio events from scripts and map data.
- The map audio layer (ambience and BGM) that was lost in the reset.

## Rules

- Audio semantics are marked fallbacks until a client measurement exists.
- No scene-specific audio hacks.
- A missing file is a typed error or a marked fallback.
