---
id: NIF-P3.15
title: Particle size and template scale
category: nif
status: todo
priority: p2
depends_on: [NIF-P3.4]
evidence:
  - game/src/menu/particles.rs
  - crates/fiesta-runtime/src/nif_particles.rs
  - docs/research/particle-reference.md
  - docs/tasks/nif/Done/NIF-P3.4-particle-regression-matrix.md
acceptance:
  - the authored particle size semantics are recorded from Gamebryo/client evidence: whether NiPSysEmitter.initial_radius is a radius or a size, and how NiParticlesData.sizes/radii multiply it
  - a sprite particle renders with the correct diameter/size factor; it is not silently rendered at half the authored size
  - a mesh-particle template applies its authored node transform/scale exactly once; no double scale and no missing template transform
  - a default size is available when NiParticlesData.sizes has entries but there are no saved seed particles
  - the LoginBackground feather system 1364 and leaf system 830 match the original size in a fixed capture
  - no per-asset, per-NIF or per-scene size multiplier is added; tools/verify is green
---

# NIF-P3.15 Particle size and template scale

## Context

The live renderer uses `NiPSysEmitter.initial_radius` as the particle size:

- `sprite_transform` scales the unit sprite quad by `size * radius`.
- `mesh_transform` scales a mesh-particle template by `size * radius`.

The LoginBackground fixture exposes the risk:

- Feather system 1364 has `initial_radius = 3.0 +/- 1.5`, life 1.0 and
  `feather.dds`. Its live sprite is therefore a 3-unit quad.
- Leaf system 830 has `initial_radius = 1.18 +/- 0.35` and a mesh template.
- `NiPSysData.sizes` and `radii` are all 1.0 in both systems, and there are no
  saved seeds. The live birth path therefore uses `seed_size = 1.0`.

The visual report is that feathers are too small. The task must determine
whether the authored field is a radius (requiring a diameter factor), whether
the sprite/quad size is a different authored value, or whether the mesh
template transform is lost. It must not guess a multiplier.

## Scope

- Record the Gamebryo field semantics from the client binary, the NIF schema
  and a real capture.
- Fix the sprite quad size and the mesh-particle template transform in the
  shared runtime.
- Read the per-particle `NiParticlesData.sizes`/`radii` default even when the
  system has no saved active particles.
- Keep seed size, emitter radius variation and grow/fade as separate factors.
- Add tests for the feather system 1364 and the leaf system 830; compare a
  fixed capture against the original.
- Record any unproven factor as a marked fallback, not a hidden constant.

## Acceptance

- Feather and leaf captures match the original size within the agreed visual
  tolerance.
- A radius/diameter or template-scale decision is documented with evidence.
- No per-asset constant exists.
- `tools/verify` is green.

## Out of scope

- Feather path animation (`NIF-P2.4` closed).
- Particle colour/alpha (`NIF-P3.4`).
- Pool fill/activation (`NIF-P3.16`).
- Fixed-step simulation (`NIF-P3.14`).
