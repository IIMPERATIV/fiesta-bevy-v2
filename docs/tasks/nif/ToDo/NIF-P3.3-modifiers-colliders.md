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

## Out of scope

Emitter controllers. They are NIF-P3.1.
