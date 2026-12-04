---
id: NIF-P8.11
title: Particle controller and seed completeness
category: nif
status: todo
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

`PSysData.rotations` and `rotation_angles` are parsed but ignored.
`NiPSysInitialRotAngleCtlr` (1) and `NiPSysInitialRotSpeedCtlr` (5) are not
sampled. `NiPSysModifierActiveCtlr` (1,568) only gates emitter and gravity.
`NiPSysResetOnLoopCtlr` (47) does not reset the clock.

## Scope

- Extend `ParticleSeed` with the authored rotation axis/angle/speed and
  initialize `ParticleState` from it.
- Add float tracks for the initial rotation angle/speed controllers.
- Apply modifier active tracks to drag, bomb and collider modifiers.
- Reset the particle age and birth clock on the authored loop boundary.
- Test seed rotation, both initial-rotation tracks, each active gate and loop
  reset; update the manifest.

## Acceptance

- A seeded particle starts with its authored rotation.
- Both initial-rotation controllers affect the rotation modifier.
- Drag, bomb and collider modifiers respect their active tracks.
- The loop reset clears age and birth accumulation at the authored boundary.
- The affected types are full in the manifest and the audit is regenerated.

## Out of scope

Mesh particle rendering and sprite selection.
