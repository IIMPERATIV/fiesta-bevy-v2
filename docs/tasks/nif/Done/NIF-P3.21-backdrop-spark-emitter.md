---
id: NIF-P3.21
title: Backdrop spark emitter never visible
category: nif
status: done
priority: p2
depends_on: [NIF-P3.20]
evidence:
  - docs/tasks/nif/Done/NIF-P3.20-spark-lifetime-and-grow-fade.md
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

## Result (2026-12-08)

- The visibility-window theory was wrong. The emitter controllers carry
  `NiTimeController` flags `0x0008`; `cycle_controller_time` treats them as
  loop (no clamp bit `0x0004`, no ping-pong bit `0x0002`). The trace shows
  87 live particles per loop system at scene time 10 s, so births never
  stopped.
- The missing backdrop sparks were the systems without a grow/fade
  modifier: 1908 (`shape=Point`, `life=6.667±3.333`) and 1976
  (`shape=Box`, `life=3.333`, `speed=30`). Their `NiPSysColorModifier` ends
  at alpha 0, but the old `fade` helper forced alpha 0 for the whole life.
  The P3.20 fix restores them.
- Evidence (`MENU_TRACE_PARTICLES`, 1009x745, camera `(0,-137,448)`, scene
  time 10 s): 1908 `96 alive, 82 inside the viewport`, 1976 `96 alive, 75
  inside`. The fixed frame shows the orange sparks at the authored lower
  backdrop; crop `screenshots/` is user-owned.
- The 1183..1309 loop emitters are a separate group. Their authored world
  positions (render-space x 302..702 at z 414..784) lie outside the fixed
  camera frustum; that is authored placement, not a missing emitter, and
  the port spawns all of them. No per-asset or per-scene branch was added.
- Note: the original task text assumed a clamped visibility window; that
  assumption is superseded by this result.

## Out of scope

- Sparks that are visible but fade too early (`NIF-P3.20`).
- Leaf motion (`NIF-P3.19`).
