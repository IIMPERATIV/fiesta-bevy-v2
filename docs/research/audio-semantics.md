# Audio semantics: static evidence (2026-12-05)

Read-only static analysis for `AUDIO-005`. This is evidence, not code to copy.

- binary: `Legacy/Fiesta Online 2015/Fiesta Online DE/Fiesta.bin`
- sha256: `0E6BC55E8AE4145BACA49F61888EE4D4FF8CF33DF5E92035DB8FC9950DB7DA3A`
- image base: `0x400000`
- method: PE import map, absolute string xrefs, `capstone` disassembly around
  the Miles `AIL_*` call sites and the sound registry table.

The original client has no local server in this environment. A value is only
marked **measured** when a runtime observation exists; otherwise it stays a
marked fallback, as `docs/research/binary-evidence.md` requires.

## Evidence

| # | Item | Anchor | Snippet / observation | Status |
|---:|---|---|---|---|
| 1 | Volume domain | `0x835980` | Setter clamps the input to `[0.0, 1.0]` against `0x949B38` (`0.0`) and `0x948DE8` (`1.0`), then calls `AIL_set_3D_sample_volume`, `AIL_set_sample_volume_levels` or `AIL_set_stream_volume_levels` at `0x835A02`, `0x835A39`, `0x835A59`. | Static, confirmed |
| 2 | Loop-count storage | `0x837B05` | Audio object constructor writes `[object+0xC0] = 1`. Wrappers at `0x8357D0`/`0x8357EC` pass that field to `AIL_set_stream_loop_count`/`AIL_set_sample_loop_count`. | Static, semantics unresolved |
| 3 | Playback-position unit | `0x83632B` | `fld [arg]; fmul qword ptr [0x94E688]` with `1000.0`, then `AIL_set_stream_ms_position`/`AIL_set_sample_ms_position`. Engine position is seconds; Miles takes milliseconds. | Static, confirmed |
| 4 | 3D distance setter | `0x8358D0` | Wrapper forwards two floats to `AIL_set_3D_sample_distances` at `0x835921`; getter at `0x835930` calls `AIL_3D_sample_distances`. | Static, API confirmed |
| 5 | 3D minimum-distance check | `0x830897` | Squared distance in `[ebp-0x3C]` is compared with `0.001f` at `0x94776C`. The branch direction is not interpreted here. | Static, rule unresolved |
| 6 | 3D coordinate sign | `0x8374DE`..`0x8374FC` | Three position components are multiplied by `-1.0` (`0x960FC8`) before `AIL_set_3D_position` at `0x83751E`. | Static, axis mapping unresolved |
| 7 | UI sound registry | `0x67B14D`..`0x67B4A8` | 66 registrations of `(string, id)` through `0x6788C0`; IDs 0..66, ID 10 absent. Full table: `docs/generated/AUDIO_UI_SOUNDS.md`. | Static, confirmed |
| 8 | UI state names | `0x585EEB`, `0x585EFD`, `0x585F0F` | `SoundNor` (`0x97995C`), `SoundClick` (`0x979968`), `SoundOver` (`0x979974`) are passed to a lookup/format helper at `0x89D9E0`. This is a UI state lookup, not yet an event-to-ID map. | Static, partial |
| 9 | Voice sex selection | `0x67D796`..`0x67D8AB` | `cmp byte ptr [object+0x58], 0` selects `FemaleVoice\%s.wav` (`0x992040`) or `MaleVoice\%s.wav` (`0x992054`). | Static, confirmed |
| 10 | Numbered effect variants | `0x67D720` | Formats `%s\%s%02d.wav` (`0x992014`) with an incrementing index and probes files until one is missing; returns the count. | Static, confirmed |
| 11 | Default run sound | `0x67AED9` | Registers `run_nor.wav` (`0x991E38`) as sound ID 0 through `0x6788C0`. | Static, confirmed |
| 12 | Menu title music | `0x45F320` | Pushes `Title01.mp3` (`0x954574`) to `0x67D1D0`, which calls `0x67C240` with volume `1.0`. | Static, confirmed |

`BGMVol` and `BGMDlyTime` do not exist as strings in the binary. `MapViewInfo.shn`
is loaded at `0x44FA27`, but the column access and any conversion are not
proven from the static data.

## Account / title scene

| Asset | Anchor | Observation |
|---|---|---|
| `EFX_Total_master.mp3` | `0x45F26C` | Loaded in the account initialization function via the `%s%s` ResSound path (`0x95456C`) and a virtual sound call. |
| `Title01.mp3` | `0x45F320` | Pushed to `0x67D1D0` in the same function, which calls `0x67C240` with volume `1.0`. |
| `Title02.mp3` | `0x40774B`, `0x46062A` | Played through the same BGM wrapper when no BGM is active; user observation 2026-12-06 places it after `Title01.mp3`. |
| `s_title.wav` | `0x40C82F` | Short title sound passed to a virtual call; the exact trigger is not proven. |

The shared account/title code loads the master sting and the title BGM. User
observation 2026-12-06: `Title01.mp3` and `EFX_Total_master.mp3` start in
parallel, and `Title02.mp3` follows `Title01.mp3`. `SoundNor`, `SoundOver` and
`SoundClick` are **not** account sounds: their
code region references `SystemWin`, `Theme`, `HelpNor`, `GameClick`,
`KeyRemappingClick` and `LogoutClick`, so they belong to the option/system menu.

## Miles library semantics (reference only)

Web references are used only for the Miles API contract, never as evidence for
Fiesta behavior. Authoring values remain from the client/corpus.

- **Loop count:** `0` = infinite, `1` = once, `N` = N times.
  [openmiles API_STATUS](https://github.com/maci0/openmiles/blob/main/docs/API_STATUS.md),
  [Panda3D Miles stream](https://panda3d.org/reference/cxx/milesAudioStream_8cxx_source.html).
  The client's audio object constructor stores `1` at `[object+0xC0]`.
- **Distances:** `AIL_set_3D_sample_distances(sample, max_dist, min_dist)`;
  the wrapper at `0x8358D0` forwards its two floats in that order.
  [mss.h](https://github.com/TheSuperHackers/GeneralsGameCode/blob/c795f100a1a1c608ef0f8a80ec23b65ff8cf5e3c/Dependencies/Miles/mss/mss.h).
- **Cone:** `AIL_set_3D_sample_cone` takes inner/outer angles in degrees plus
  an outer volume.
  [openmiles API_STATUS](https://github.com/maci0/openmiles/blob/main/docs/API_STATUS.md).
- **Volume levels:** the Miles/Panda3D wrapper clamps to `0.0..1.0`, matching
  the client setter at `0x835980`.
  [Panda3D Miles sample](https://panda3d.org/reference/cxx/milesAudioSample_8cxx_source.html).
- **Occlusion/obstruction:** stored as an `F32`; the header does not state a
  range, so the Fiesta values stay fallbacks.
  [mss.h](https://github.com/TheSuperHackers/GeneralsGameCode/blob/c795f100a1a1c608ef0f8a80ec23b65ff8cf5e3c/Dependencies/Miles/mss/mss.h).

## Runtime observation (port)

Run against the canonical client:

```text
FIESTA_BGM_MAP=Adl cargo run -p fiesta-game -- --client ... --capture-frame 2 --exit-frame 5
bgm: tracks=3 delay=10.000s gain=0.90 unresolved=0
bgm: playing Adl.mp3 gain=0.90

FIESTA_BGM_MAP=E_Hwin ...
bgm: unresolved E_Hwin.mp3
bgm: tracks=3 delay=10.000s gain=0.90 unresolved=1

NO_AUDIO=1, FIESTA_BGM_MAP=Adl ...
(no bgm lines)
```

This confirms the port applies the authored values and respects `NO_AUDIO`.
It does **not** confirm the original unit of `BGMVol`/`BGMDlyTime`.

## Resulting state

| Value | Current result | Reason |
|---|---|---|
| `BGMVol` scale (75/90) | **Fallback T1** | No column-name anchor and no proven `/100` conversion. |
| `BGMDlyTime` unit (1000/10000) | **Fallback T2** | No conversion site found; seconds vs milliseconds is not proven. |
| BGM/ambience/UI loop and restart | **API confirmed, Fiesta value fallback** | Miles loop count `0` = infinite, `1` = once, `N` = N times; the client object stores `1`. The BGM-specific loop setting is not located. |
| 3D attenuation, cone, occlusion | **API confirmed, Fiesta values fallback** | Distance order `(max, min)`, cone angles in degrees and the volume clamp are confirmed from Miles references; the actual Fiesta distance/cone/occlusion values are not located. |
| UI event -> sound ID | **Fallback** | Registry is fully extracted; trigger mapping is not proven. |
| Character/mob action -> base sound name | **Fallback** | Numbered variant probing and voice sex selection are proven; the action-code-to-name link is not. |
| `NO_AUDIO` gate | **Confirmed** | The port starts no BGM when `NO_AUDIO=1`. |
| Volume domain | **Confirmed** | The mixer setter clamps to `0..1`. |
| Playback position unit | **Confirmed** | The engine converts seconds to milliseconds with `1000.0`. |
| UI sound registry | **Confirmed** | 66 entries, generated table committed. |

## Resolution

`AUDIO-005` is closed as a classification task. The client API shape, volume
domain, time unit, loop-count contract and UI registry are recorded. The
original client still needs a live account/server, so `BGMVol`, `BGMDlyTime`,
the BGM-specific loop setting, the UI event-to-ID map and the Fiesta 3D values
stay documented fallbacks with their T1/T2 reasons in `fiesta-audio::bgm`.
`AUDIO-002` provides the runtime observation for the port path and the
`NO_AUDIO` gate; it is not a measurement of the original units. No value is
guessed.
