---
id: NIF-P3.11
title: Particle box emitter distribution
category: nif
status: todo
priority: p3
depends_on: [NIF-P3.6, NIF-P3.10]
evidence:
  - crates/fiesta-runtime/src/nif_particles.rs
  - crates/fiesta-runtime/src/particle_sim.rs
  - crates/fiesta-runtime/tests/particle_matrix.rs
  - crates/fiesta-runtime/tests/particle_update_trace.rs
  - docs/research/particle-reference.md
acceptance:
  - NiPSysBoxEmitter applies the authored box extents for every axis instead of falling back to a radius when extents are zero
  - the emitter/velocity distribution is applied per the authored fields, including emitter object and axis if present
  - a corpus trace covers every box emitter in COMPACT and Legacy 2015, not only LoginBackground
  - the particle matrix gains a box-family case per distinct distribution
  - no per-NIF or per-particle-system override is added
  - tools/verify is green
---

# NIF-P3.11 Particle box emitter distribution

## Context

`NiPSysBoxEmitter` has 12,325 instances and is partial. Speed, life, angles and
radius are read; box extents are often zero and the emitter/velocity
distribution is approximated.

The box emitter is the most common particle emitter after the mesh emitter. A
per-system fix is not acceptable; the generic emitter sampler must handle the
authored extents and distribution for every box system.

## Scope

- Apply authored box width/height/depth; if all extents are zero, keep the
  documented point/radius fallback and mark it.
- Apply the authored velocity distribution and emitter object/axis fields where
  they exist.
- Extend the corpus probe with a box-emitter family count and a deterministic
  trace for each distinct distribution.
- Add the box cases to `particle_matrix.rs` and the reference note.
- Do not tune per NIF or per scene.

## Acceptance

- The box trace matches the authored extents and distribution.
- Zero-extent boxes use the documented fallback and mark it.
- The corpus probe covers every box emitter in both corpora.
- No per-NIF override.
- `tools/verify` is green.

## Out of scope

- Other emitter shapes.
- Collision/rolling (P3.7), alpha (P3.8), lifecycle (P3.9).
- Visual sign-off (P3.5, user-owned).
