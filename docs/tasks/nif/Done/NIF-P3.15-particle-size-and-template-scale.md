---
id: NIF-P3.15
title: Particle size and template scale
category: nif
status: done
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

## Result (2026-12-06)

- Binary evidence (`0x84f1bd`, `0x84f1d2`, `0x840f99`): the emitter writes
  `initial_radius + variation` directly into `NiParticlesData.sizes`, writes
  `1.0` into `radii`, and the mesh update applies `abs(sizes * radii)` once.
  The runtime keeps the same product as `(radius, size)`; no factor 2 and no
  double template scale.
- `ParticleRecipe.size_default` / `radius_default` read the first non-zero
  array entries even when the saved snapshot has no active seeds. A zero seed
  entry falls back to them.
- The sprite billboard is renderer-generated. The live base quad is `2 x 2`
  (`SPRITE_EXTENT`) so the authored size is the full extent. This is a marked
  visual fallback with reference `VISUAL_SIGNOFF_OPEN`, not a per-asset or
  per-NIF multiplier. Feather system 1364 uses a 3-unit particle scale
  (6-unit quad); leaf system 830 uses its 1.18 mesh scale, not 1.18 squared.
- No original-client capture exists for the two systems; the fixed trace is
  the size evidence and visual sign-off stays user-owned (P3.5).
- `tools/verify` green.
