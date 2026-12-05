---
id: NIF-P3.6
title: Particle update order and bounds
category: nif
status: todo
priority: p2
depends_on: [NIF-P3.0, NIF-P2.1]
evidence:
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
  - crates/fiesta-runtime/tests/particle_golden.rs
  - docs/research/particle-reference.md
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - tools/nifaudit/src/specs.rs
acceptance:
  - NiPSysUpdateCtlr, NiPSysPositionModifier and NiPSysBoundUpdateModifier have an apply stage backed by code and tests
  - the runtime applies the authored update order: spawn, modifiers, position and bounds, on the particle clock
  - LoginBackground systems 830, 981, 1183, 1364, 1908 and 1976 produce deterministic position/lifetime traces over 0..63.333 s
  - the sky/backdrop systems 1908 and 1976 produce live particles and are not culled by stale bounds
  - no scene-specific constants, manual positions or per-asset overrides are added
  - tools/nifaudit/src/specs.rs and docs/generated/NIF_TRANSLATION_AUDIT.md are updated; tools/verify is green
---

# NIF-P3.6 Particle update order and bounds

## Context

The audit still reports `NiPSysUpdateCtlr`, `NiPSysPositionModifier` and
`NiPSysBoundUpdateModifier` as `eval=input apply=none`. The runtime has a
custom particle loop, but it is not proven to apply the authored update order.
The visible result is wrong position, lifetime and missing sky/backdrop
particles.

`LoginBackground.nif` contains the concrete evidence:

- Block 830 `NiMeshParticleSystem`: update controller 832, position modifier
  846, bound update 856.
- Blocks 981, 1183, 1201, 1219, 1237, 1255, 1273, 1291, 1309: each has a
  `NiPSysUpdateCtlr`, a `NiPSysPositionModifier` and a
  `NiPSysBoundUpdateModifier`.
- Block 1364 feathers: update controller 1366, position modifier 1382, bound
  update 1383.
- Block 1908 sky/backdrop mesh emitter: update controller 1910, position
  modifier 1924, bound update 1925.
- Block 1976: update controller 1979, position modifier 1994, bound update
  1995.

The audit stage must reflect what the runtime actually does. A stage claim
without a code path is a defect.

## Scope

- Read the authored update order from the NIF and Gamebryo semantics: age,
  spawn, modifier list, position integration, bounds.
- Compare it with `game/src/menu/particles.rs::animate_clouds` and
  `crates/fiesta-runtime/src/nif_particles.rs`.
- Make the three block types real consumers instead of `apply=none` where the
  code path exists; mark remaining fields as partial with a reason.
- Add deterministic traces for the six named systems: position, velocity,
  age, life and live-particle count at fixed times.
- Verify the sky/backdrop systems 1908 and 1976 spawn live particles and update
  their bounds. A stale bound that culls them is a defect.
- Keep the particle clock separate from the scene clock and record the
  controller start/stop/frequency/phase used for each trace.

## Acceptance

- `NiPSysUpdateCtlr`, `NiPSysPositionModifier` and
  `NiPSysBoundUpdateModifier` are `partial` or `full` in the audit with a code
  path and a test.
- The traces for 830, 981, 1183, 1364, 1908 and 1976 are deterministic and
  match the authored controller time window.
- The sky/backdrop systems have a non-zero live count and their bounds cover
  the sampled positions.
- No manual particle placement, scene-specific constants or per-asset
  overrides are added.
- `tools/verify` is green.

## Out of scope

- Planar collision and rolling (NIF-P3.7).
- Mesh-particle alpha and material state (NIF-P3.8).
- Emitter lifecycle and parent transforms (NIF-P3.9).
- Visual sign-off (NIF-P3.5, user-owned).
