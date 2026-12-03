---
id: NIF-P3.3
title: Particle modifiers and colliders
category: nif
status: todo
priority: p3
depends_on: [NIF-P3.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - spawn, rotation, drag, bomb, gravity decay and turbulence are applied
  - grow and fade generations are applied
  - the collider hierarchy is applied
  - the manifests are updated
  - tools/verify is green
---

# NIF-P3.3 Particle modifiers and colliders

## Context

The particle runtime applies box emission, seeds, gravity, fade, colour and a
first birth rate. Every other authored modifier is ignored.

## Evidence

| Type | COMPACT | LEGACY |
|---|---:|---:|
| `NiPSysSpawnModifier` | 8,940 | 8,753 |
| `NiPSysRotationModifier` | 5,472 | 5,415 |
| `NiPSysDragModifier` | 1,566 | 1,564 |
| `NiPSysBombModifier` | 2 | 2 |
| `NiPSysColliderManager` | 197 | 201 |
| `NiPSysPlanarCollider` | 233 | 237 |
| `NiPSysSphericalCollider` | 1 | 1 |

`NiPSysAgeDeathModifier` and `NiPSysGrowFadeModifier` are partial. Spawn on
death and grow generations are the open parts.

## Scope

- Implement spawn on death and secondary particles.
- Implement rotation, drag, bomb and gravity decay and turbulence.
- Implement grow and fade generations.
- Implement the collider hierarchy, planar and spherical colliders.
- Use world or local space as authored.

## Acceptance

- A deterministic particle test compares one particle's position, age, colour
  and size against a hand-computed frame for each modifier family.
- A planar-collider fixture stops a particle at the authored plane.
- The modifier and collider types are updated in the manifest.

## Implementation

- `nif_particles` now resolves `NiPSysSpawnModifier`, `NiPSysRotationModifier`,
  `NiPSysDragModifier`, `NiPSysBombModifier`, `NiPSysGravityModifier`,
  `NiPSysGrowFadeModifier`, `NiPSysAgeDeathModifier` and the collider chain into
  runtime data relative to the particle system.
- `spawn_children` honors generation limit, spawn percentage/count, life and
  speed/direction variation. Death particles spawn the next generation.
- `initialize_rotation`/`update_rotation` use the authored axis, angle, speed,
  variation and random flags.
- `apply_drag`, `apply_bomb` and `gravity_acceleration` implement projected
  drag with range/falloff, spherical/planar/cylindrical bombs with decay, and
  gravity decay/turbulence.
- `grow_fade_scale` applies grow and fade per generation.
- `resolve_collision` handles planar and spherical colliders, bounce,
  die-on-collide and spawn-on-collide, in the authored chain order.
- `menu::particles` carries per-particle `ParticleState`, updates it through
  those helpers, applies camera-facing roll and spawns secondary particles.

## Verification

- `rotation_modifier_initialises_and_advances`
- `drag_modifier_removes_the_projected_velocity`
- `bomb_modifier_pushes_away_from_the_origin`
- `gravity_modifier_applies_decay_and_turbulence`
- `grow_fade_scale_uses_generation_and_age`
- `spawn_modifier_creates_the_next_generation`
- `planar_collider_stops_a_particle_at_the_plane`
- `spherical_collider_reflects_a_particle`
- `tools/verify` is the acceptance gate.

## Out of scope

Emitter controllers. They are NIF-P3.1.
