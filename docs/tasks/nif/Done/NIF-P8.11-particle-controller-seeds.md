---
id: NIF-P8.11
title: Particle controller and seed completeness
category: nif
status: done
priority: p6
depends_on: [NIF-P3.3]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
acceptance:
  - authored PSysData rotation/rotation-angle seeds initialize ParticleState
  - NiPSysInitialRotAngleCtlr and NiPSysInitialRotSpeedCtlr drive the rotation modifier
  - modifier active tracks gate drag, bomb and collider modifiers
  - NiPSysResetOnLoopCtlr resets the particle clock on loop
  - the affected types move to full
---

# NIF-P8.11 Particle controller and seed completeness

## Context

`PSysData.rotations` and `rotation_angles` were parsed but ignored.
`NiPSysInitialRotAngleCtlr` (1) and `NiPSysInitialRotSpeedCtlr` (5) were not
sampled. `NiPSysModifierActiveCtlr` (1,568) only gated emitter and gravity.
`NiPSysResetOnLoopCtlr` (47) was aliased to `NiPSysUpdateCtlr` and did not
reset the particle clock.

## Corpus scan

| Value | COMPACT | LEGACY |
|---|---:|---:|
| `particle.data.rotations` (quaternion array) | 37 | 37 |
| `particle.data.rotation_angles` | 5,447 | 5,390 |
| `particle.data.rotation_axes` | 2,058 | 2,039 |
| `particle.data.rotation_speeds` | 5,447 | 5,390 |
| `NiPSysInitialRotAngleCtlr` | 1 | 1 |
| `NiPSysInitialRotSpeedCtlr` | 5 | 3 |
| `NiPSysModifierActiveCtlr` | 1,568 | 1,566 |
| `NiPSysResetOnLoopCtlr` | 47 | 46 |

## Implementation

- `ParticleSeed` carries `rotation_axis`, `rotation_angle` and
  `rotation_speed`. Axis/angle and speed arrays are read directly; a packed
  quaternion converts to axis-angle. Missing fields fall back to the rotation
  modifier.
- `rotation_at` applies `NiPSysInitialRotAngleCtlr` and
  `NiPSysInitialRotSpeedCtlr` float tracks to the authored rotation modifier.
  Seed particles apply the tracks at scene time 0 and then override with the
  authored seed rotation; emitted particles sample at the particle clock.
- `PSysData.rotation_axes` / `rotation_angles` now initialize
  `ParticleState` directly. The rotation modifier is no longer the only
  source for the initial pose.
- `NiPSysModifierActiveCtlr` now resolves modifier names for rotation, drag,
  bomb and collider-manager tracks in addition to emitter and gravity. The
  game samples each track at the particle clock and skips the corresponding
  modifier when inactive.
- `NiPSysResetOnLoopCtlr` has its own `Block` variant instead of being aliased
  to `NiPSysUpdateCtlr`. `LoopReset` stores the controller cycle; a wrap clears
  every particle age and the birth accumulator.

## Tests

- `psys_data_seed_rotation_and_speed_are_consumed` checks the axis/angle/speed
  arrays reach `ParticleSeed`.
- `psys_data_quaternion_seed_rotation_is_converted` checks the packed
  quaternion path (`w,x,y,z`) produces the expected axis and angle.
- `initial_rotation_controllers_drive_the_rotation_modifier` checks both float
  tracks override the modifier's base angle and speed.
- `modifier_active_tracks_gate_drag_bomb_and_colliders` builds a drag, bomb and
  collider manager with named active tracks and checks they sample on/off.
- `reset_on_loop_is_typed_and_wraps` checks the typed controller and the cycle
  wrap boundary.

## Limits

- The loop reset clears particle ages and the birth accumulator. It does not
  re-seed positions or velocities; that matches the acceptance and preserves
  the live simulation.
- Active tracks are matched by authored modifier name. A controller whose
  modifier name does not match any system modifier is ignored rather than
  applied to an arbitrary modifier.

## Manifest

`NiParticleSystem`, `NiPSysData`, `NiPSysRotationModifier`,
`NiPSysModifierActiveCtlr`, `NiPSysInitialRotAngleCtlr`,
`NiPSysInitialRotSpeedCtlr` and `NiPSysResetOnLoopCtlr` are full in
`crates/fiesta-nif/src/manifest.rs`.

