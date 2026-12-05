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
| `Title02.mp3` | `0x40774B`, `0x46062A` | Played through the same BGM wrapper when no BGM is active. |
| `s_title.wav` | `0x40C82F` | Short title sound passed to a virtual call; the exact trigger is not proven. |

The shared account/title code loads the master sting and then the looping title
BGM. `SoundNor`, `SoundOver` and `SoundClick` are **not** account sounds: their
code region references `SystemWin`, `Theme`, `HelpNor`, `GameClick`,
`KeyRemappingClick` and `LogoutClick`, so they belong to the option/system menu.

## Resulting state

| Value | Current result | Reason |
|---|---|---|
| `BGMVol` scale (75/90) | **Fallback T1** | No column-name anchor and no proven `/100` conversion. |
| `BGMDlyTime` unit (1000/10000) | **Fallback T2** | No conversion site found; seconds vs milliseconds is not proven. |
| BGM/ambience/UI loop and restart | **Fallback** | Loop count is stored at `[object+0xC0]`, default `1`; 0/1 semantics and restart behavior are not proven. |
| 3D attenuation, cone, occlusion | **Fallback** | APIs and the `0.001` squared-distance check exist; the actual distance/cone/occlusion values are not located. |
| UI event -> sound ID | **Partial** | Registry is fully extracted; trigger mapping is not proven. |
| Character/mob action -> base sound name | **Partial** | Numbered variant probing and voice sex selection are proven; the action-code-to-name link is not. |
| Volume domain | **Confirmed** | The mixer setter clamps to `0..1`. |
| Playback position unit | **Confirmed** | The engine converts seconds to milliseconds with `1000.0`. |
| UI sound registry | **Confirmed** | 66 entries, generated table committed. |

## Blocker for the task

`AUDIO-005` asks for one runtime observation per measured value. The original
client needs a live account/server, and the port has no playback path yet.
The static evidence above therefore resolves the API shape, the volume domain,
the time unit and the UI registry, but the BGM/delay/loop/3D values stay
fallbacks. The task is blocked until either the original client can be observed
or `AUDIO-002`/`AUDIO-003`/`AUDIO-004` provide a runtime to confirm them.
