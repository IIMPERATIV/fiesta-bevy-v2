---
id: AUDIO-001
title: Runtime playback audit
category: audio
status: done
priority: p4
evidence:
  - crates/fiesta-audio
  - docs/formats/audio.md
  - docs/research/binary-evidence.md
  - tools/sounddump
  - docs/tasks/audio/Done/AUDIO-002-bgm-playback.md
  - docs/tasks/audio/ToDo/AUDIO-003-ui-and-event-sounds.md
  - docs/tasks/audio/ToDo/AUDIO-004-world-sfx-and-ambience.md
  - docs/tasks/audio/ToDo/AUDIO-005-audio-semantics-measurement.md
acceptance:
  - every parser output is classified as consumed, missing or out of scope
  - the BGM, effect and UI sound paths are identified
  - the next audio slices are written as tasks
---

# AUDIO-001 Runtime playback audit

## Context

The parsers are complete but the runtime playback path is not. The menu reset
removed the old audio modules without a replacement. `fiesta-audio` still has
the BGM, ambience and damage planners; nothing in `game/` consumes them.

## Audit (2026-12-05)

Canonical client: `COMPACT/Client` (the corpus match). Measurements from
`cargo run -q -p sounddump -- --sweep|--bgm|--ambience|--damage|--refs`.

### Sound families

| Family | Authored source | Measured corpus | Current runtime state |
|---|---|---|---|
| BGM | `ressystem/MapViewInfo.shn`: `BGM_Name_01..03`, `BGMDlyTime`, `BGMVol` | 138 maps, 165 track fields; 164 resolved (160 exact, 4 stem), 1 unresolved (`E_Hwin.mp3`) | **Missing**. Planner only (`load_bgm`, `plan_bgm`). |
| Map ambience | `ressystem/AmbienceSound/<map>.shn` | 94 tables, 2,363 rows, 2,413 refs; 2,402 resolved (1,435 exact, 967 stem), 11 unresolved; 64 rows without a file | **Missing**. Planner only (`load_ambience`, `plan_ambience`). |
| Damage | `ressystem/DamageSoundInfo.shn` | 21 rows x 11 cols, 220 refs; 208 resolved, 12 unresolved special names | **Missing**. Planner only (`load_damage`, `plan_damage`). |
| UI / interface | Engine strings `interface\*.wav`, `SoundNor`, `SoundOver`, `SoundClick`, `Game\Option_Sound.nif` | 123 files in `ressound/Interface` (121 WAV, 2 MP3) | **Missing**. No consumer; only `SoundIndex` resolution exists. |
| Character/mob effects | `ressound` root naming: attack, damage, die, skill, stand, walk, run, voice | 3,308 root files (3,209 WAV, 99 MP3) | **Missing consumer path**. The naming convention is visible; the engine consumer is not yet proven. |
| Title / menu music | `title01.mp3`, `title02.mp3`, `s_title.wav`, `CharCreate_Hero.mp3`, `EFX_Total_master.mp3`, `GB_SlotMachine.mp3` | Subset of the root files | **Missing**. No menu audio path. |
| Voice | `ressound/FemaleVoice`, `ressound/MaleVoice`; engine templates `FemaleVoice\%s.wav`, `MaleVoice\%s.wav` | 2 files, both `19_01.wav` empty | **Missing**. Only index resolution. |
| Miles providers | `miles/*.m3d`, `*.asi`, `*.flt` | 9 providers, all with `_RIB_Main@8` except where noted by sounddump | **Out of scope** for content playback; these are codec/provider plugins. |
| OptionSound | `OptionSound.mco` | MCO container | **Out of scope** here; owned by `MCO-001`. |

### Parser outputs

| Output | Classification | Reason |
|---|---|---|
| `parse_wav` -> `WavFile` | **Consumed** by `scan_ressound`/`sounddump`, **missing** at runtime | No playback consumer; PCM/GSM decode is not wired. |
| `parse_mp3` -> `Mp3File` | **Consumed** by `scan_ressound`/`sounddump`, **missing** at runtime | Frame-level reader only; no decode/playback. |
| `parse_miles_pe` -> `MilesFile` | **Out of scope** for playback | Provider DLL identification, not audio content. |
| `SoundIndex` | **Consumed** by all planners, **missing** at runtime | Resolution only; no service consumes the resolved path. |
| `load_bgm` / `plan_bgm` | **Consumed** by `sounddump --bgm`, **missing** at runtime | No BGM service in `game/`. |
| `load_ambience` / `plan_ambience` | **Consumed** by `sounddump --ambience`, **missing** at runtime | No ambience service in `game/`. |
| `load_damage` / `plan_damage` | **Consumed** by `sounddump --damage`, **missing** at runtime | No combat/audio consumer. |
| `is_shell_link` / `Foreign` classification | **Consumed** by the scan | `Sample Music.wav` is the one foreign file; it is not repaired. |

### Consumer evidence (2015 `Fiesta.bin`)

Read-only strings from the primary client (`docs/research/binary-evidence.md`,
SHA256 `0E6BC55E...0DB7DA3A`):

- Paths: `ResSound\`, `MapViewInfo.shn`, `DamageSoundInfo.shn`,
  `%s\AmbienceSound\%s.shn`, `OptionSound.mco`.
- UI: `interface\SFX_CLICK.wav`, `interface\SFX_LVUP.wav`,
  `interface\SFX_MoneyGet.wav`, `interface\CharCreate*.wav`,
  `SoundNor`, `SoundOver`, `SoundClick`, `Game\Option_Sound.nif`,
  `Panel_Sound`.
- Voice: `FemaleVoice\%s.wav`, `MaleVoice\%s.wav`.
- Menu/title: `Title01.mp3`, `Title02.mp3`, `s_title.wav`,
  `EFX_Total_master.mp3`, `GB_SlotMachine.mp3`.
- Playback API: `mss32` imports `AIL_quick_startup`, `AIL_allocate_file_sample`,
  `AIL_open_stream`, loop-count, volume, 3D position/cone/occlusion calls. This
  confirms Miles playback and positional audio; it does not fix the units.

## Scope

- Inventory the audio files and their consumers in the original client.
- Classify BGM, effect, UI and map audio.
- Record the volume, delay, loop and 3D semantics that are still fallbacks.
- Do not implement playback in this task.

## Acceptance

- A table lists each audio family and its current runtime state.
- The playback slices become tasks in `docs/tasks/audio/ToDo/`.
- No new audio code is written.

## Follow-up tasks

- `AUDIO-002` BGM runtime playback.
- `AUDIO-003` UI and event-driven sound playback.
- `AUDIO-004` World SFX and ambience playback.
- `AUDIO-005` Audio semantics measurement.
