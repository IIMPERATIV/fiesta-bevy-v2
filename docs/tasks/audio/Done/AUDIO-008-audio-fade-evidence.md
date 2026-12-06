---
id: AUDIO-008
title: Audio fade-in and fade-out evidence
category: audio
status: done
priority: p3
depends_on: []
evidence:
  - docs/research/audio-semantics.md
  - docs/tasks/audio/Done/AUDIO-005-audio-semantics-measurement.md
  - crates/fiesta-runtime/src/bgm.rs
  - crates/fiesta-audio/src/bgm.rs
acceptance:
  - both client binaries are scanned for audio fade APIs, strings and volume call sites
  - the finding is recorded with addresses and the limits of static analysis
  - no fade implementation is added without authored or runtime evidence
  - a future runtime observation must become a new task with a measured duration and curve
  - tools/verify is green
---

# AUDIO-008 Audio fade-in and fade-out evidence

## Context

The port currently starts and stops BGM/one-shots directly through typed
requests. `AUDIO-007` allows "stop or fade" on scene exit; this task checks
whether the original client actually has an authored audio or music fade.

## Method

Static scan of:

- `Legacy/Fiesta Online 2015/Fiesta Online DE/Fiesta.bin`
  (sha256 `0E6BC55E8AE4145BACA49F61888EE4D4FF8CF33DF5E92035DB8FC9950DB7DA3A`)
- `COMPACT/Client/ressystem/Fiesta.bin`

Steps:

1. ASCII and UTF-16LE string extraction, filtered for `fade`, `fadein`,
   `fadeout`, `crossfade`, `volume`, `bgm`, `music`, `stream`, `sample`,
   `AIL_`.
2. PE import table filtered for volume/fade APIs.
3. Raw `FF 15 <imm32>` scan for indirect calls to each volume import.
4. Disassembly of the volume setter and the BGM wrapper.

## Finding

No audio fade-in or fade-out implementation was found in either binary.

- No audio fade string exists. The only `Fade` strings are visual or particle
  data: `MobNoFadeIn.shn`, `NiPSysGrowFadeModifier`, `Fade Generation`,
  `Fade Time`, `NsFadeNode`.
- No `AIL_*fade*` import exists. The Miles imports are only:
  `_AIL_set_sample_volume_levels`, `_AIL_set_stream_volume_levels`,
  `_AIL_set_3D_sample_volume`, `AIL_sample_volume_levels`,
  `AIL_stream_volume_levels`, `AIL_3D_sample_volume`.
- Each volume setter import has exactly one indirect call site, and all three
  are inside the engine volume setter at `0x835980` (file offsets `0x434e02`,
  `0x434e39`, `0x434e59`). That setter clamps the input to `[0.0, 1.0]` and
  forwards it immediately; it has no time parameter and no ramp.
- The BGM wrapper at `0x67C240` stores the argument volume at `[object+0x80]`
  and starts the stream. `0x67D1D0` passes `1.0` for `Title01.mp3`.
- No direct `E8` call to `0x835980` exists; the address appears once as a
  vtable slot. Static analysis cannot fully exclude a virtual call that ramps
  volume over time, but no fade-named code, duration constant or curve was
  found.

## Decision

Do **not** implement BGM or one-shot fade in/out as a fidelity feature. It
would invent an authored rule that the binaries do not support. Keep the
current direct volume and start/stop path in `fiesta-runtime::bgm`.

`AUDIO-007` may still choose a stop for scene exit and loading; "fade" is not
required by the original evidence.

If a future runtime observation of the real client shows a fade, write a new
task with the measured duration, curve and trigger. Until then any fade stays
an undocumented fallback, which the project rules forbid.

## Limits

This is static evidence only. The original client cannot be run with a local
server in this environment, so a runtime fade remains unproven but not
observed.
