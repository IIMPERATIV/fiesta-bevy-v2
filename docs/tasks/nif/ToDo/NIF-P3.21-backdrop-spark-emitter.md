---
id: NIF-P3.21
title: Backdrop spark emitter never visible
category: nif
status: todo
priority: p2
depends_on: [NIF-P3.20]
evidence:
  - docs/tasks/nif/ToDo/NIF-P3.20-spark-lifetime-and-grow-fade.md
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
acceptance:
  - the emitter controller cycle semantics are proven from the client binary or marked as a fallback
  - the authored rising sparks appear in the fixed login frame at the authored screen region
  - the cause is a generic rule, not a per-asset or per-scene branch
  - tools/verify is green
---

# NIF-P3.21 Backdrop spark emitter never visible

## Context

The client login frame shows yellow sparks rising from the bottom of the
backdrop. The port frame shows none of them. The systems exist and are
spawned by the port: the trace lists 981 and the eight systems 1183 to 1309
with `rate=15/s` and their authored world positions.

The likely cause is the emitter visibility window. Every spark emitter
carries a `NiPSysEmitterCtlr` with a short visibility interpolator:

| Block | Controller window | Visibility keys |
|---|---|---|
| 982 | 0.000 .. 1.000 | `[0.000=1 1.000=0]` |
| 1184 | 0.000 .. 0.500 | `[0.000=1 0.500=0]` |

The port gates births on `emitter_visibility.active_fraction(...)`. If the
controller is clamped at scene time 10 s, the sampled visibility is false
and the birth rate becomes zero, even though the NIF data is correct. A
looping controller would replay the window and keep emitting. The
`NiBoolInterp` uses constant interpolation (`value=2`).

## Scope

- Determine the emitter controller cycle type and how the client treats a
  visibility window that ends before the scene does.
- Check whether the window restarts at scene load or loops with the clip.
- Verify the world transform of one 1183 system against the camera frustum
  and the authored screen position.
- Check the sprite size, colour keys and alpha for the same system.
- Record the fixed-frame comparison for the backdrop region.

## Acceptance

- The cycle semantics are proven from the binary or are a marked fallback.
- The sparks are visible in the fixed login frame at the authored region.
- The fix is a generic rule, not a per-asset branch.
- `tools/verify` is green.

## Out of scope

- Sparks that are visible but fade too early (`NIF-P3.20`).
- Leaf motion (`NIF-P3.19`).
