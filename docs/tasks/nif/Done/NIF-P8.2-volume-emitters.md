---
id: NIF-P8.2
title: Sphere and cylinder particle emitters
category: nif
status: done
closed: 2026-12-04
priority: p6
depends_on: [NIF-P3.2]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-nif/src/blocks.rs
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
acceptance:
  - sphere emission samples positions on the authored sphere radius
  - cylinder emission samples positions within the authored radius and height
  - both use the authored PSysEmitter base parameters
  - a real sphere/cylinder fixture emits deterministic particles
  - NiPSysSphereEmitter and NiPSysCylinderEmitter move to full
---

# NIF-P8.2 Sphere and cylinder particle emitters

## Context

The corpus has 21 / 10 `NiPSysSphereEmitter` and 11 / 9
`NiPSysCylinderEmitter` blocks. The parser reads their radius and height into
discarded locals; the particle recipe only matches box and mesh emitters.

## Scope

- Preserve the authored shape fields in typed `PSysSphereEmitter` and
  `PSysCylinderEmitter` structures.
- Add a typed emitter shape to `ParticleEmitter`/`ParticleRecipe`.
- Implement Gamebryo-compatible volume or surface sampling and combine it with
  the authored speed, declination, planar angle and initial radius.
- Test deterministic samples inside the authored bounds and a real corpus
  fixture; update both manifest entries.

## Acceptance

- Sphere samples use the authored radius.
- Cylinder samples use the authored radius and height.
- The authored base emitter parameters are applied.
- A deterministic fixture produces the expected positions.
- Both types are full in the manifest and the audit is regenerated.

## Progress

- The parser preserves `NiPSysSphereEmitter.radius` and
  `NiPSysCylinderEmitter.radius`/`height` in typed blocks.
- `ParticleShape` carries Point, Box, Sphere and Cylinder through
  `ParticleEmitter`/`ParticleRecipe`; the PSysEmitter base fields feed the
  particle shape and velocity through one shared copy path.
- `sample_emitter_position` implements the Gamebryo formulas: sphere radius
  uniform inside the volume, cylinder radius plus height range `[-H/2, H/2]`,
  and the existing box/fallback behaviour.
- The menu particle simulation calls the shared sampler, so sphere and
  cylinder emitters use the authored volume instead of the box fields.
- Tests cover deterministic sphere/cylinder samples, volume bounds and the
  real `LetterWing.nif` (sphere) and `ItemEffect071.nif` (cylinder) recipes,
  including the authored PSysEmitter base values.

## Closed 2026-12-04

`NiPSysSphereEmitter` and `NiPSysCylinderEmitter` are `full` in the manifest.
The real `LetterWing.nif` and `ItemEffect071.nif` fixtures drive the typed
sphere/cylinder shapes and preserve the authored base parameters.
`tools/verify` is green.

## Out of scope

Mesh emitters, modifiers and colliders.
