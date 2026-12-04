---
id: NIF-P8.2
title: Sphere and cylinder particle emitters
category: nif
status: todo
priority: p6
depends_on: [NIF-P3.2]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-nif/src/blocks.rs
  - crates/fiesta-runtime/src/nif_particles.rs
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

## Out of scope

Mesh emitters, modifiers and colliders.
