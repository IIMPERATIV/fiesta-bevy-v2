# Audio: WAV, MP3 and Miles containers

Implementation: `crates/fiesta-audio`. Inspection CLI: `tools/sounddump`.
`OptionSound.mco` is a separate format, documented in `mco.md`.

## Corpus

- `ressound`: 3,433 files.
- 3,332 WAV, 101 MP3.
- No sound blocks in any of the 147 SHMD files.
- `DamageSoundInfo.shn` carries damage sound links; `OptionSound.mco` is not
  SHN.

## WAV

RIFF/WAVE chunks with PCM and GSM610 tags. `parse_wav` validates chunk framing
and returns a typed `AudioError` on unknown or broken chunks. `fiestadump`
maps that failure to `AUDIO_UNKNOWN_CHUNK`.

`ressound/Sample Music.wav` is not a RIFF/WAVE container at all: it starts
with `4C 00 00 00` (76), not `RIFF`. Generic unknown-chunk skipping cannot
rescue it. It is `AUDIO_NOT_RIFF`, a named file with non-RIFF content, and
stays a real rejection.

## MP3

Frame-level reader: sync window, MPEG version/layer, bitrate and sample-rate
tables, ID3v2 tag. Codecs were identified from the shipped containers, not
from a decoder library.

## Miles containers

`parse_miles_pe` reads the nine MSS provider kinds from the PE container
(`SERVICE_MARKERS`, `DESCRIPTION_MARKERS`). `.asi`, `.flt` and `.m3d` files
are routed through the same reader by `fiestadump`.

The runtime uses `bevy` audio features `wav` and `mp3`. `bgm.rs` reads
`MapViewInfo.BGM_Name_01/02/03` and `BGMDlyTime`; `ambience.rs` reads the
95 `AmbienceSound` SHN files.
