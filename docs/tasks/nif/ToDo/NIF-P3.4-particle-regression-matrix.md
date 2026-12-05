---
id: NIF-P3.4
title: Particle regression matrix
category: nif
status: todo
priority: p3
depends_on: [NIF-P3.0]
evidence:
  - docs/tasks/nif/ToDo/NIF-P3.0-particle-reference-and-trace-harness.md
  - crates/fiesta-runtime/src/nif_particles.rs
  - docs/tasks/nif/Done/NIF-P3.1-emitter-controllers.md
  - docs/tasks/nif/Done/NIF-P3.2-mesh-emitters.md
  - docs/tasks/nif/Done/NIF-P3.3-modifiers-colliders.md
acceptance:
  - each emitter, modifier, collider and controller family has a synthetic golden trace
  - each test uses a fixed seed and dt and compares per-particle state
  - a corpus smoke test covers at least one real NIF per family
---

# NIF-P3.4 Particle regression matrix

## Context

The P3.0 harness proves that the data path and the reference are complete. This
task turns that harness into a matrix that covers every particle family. A
failure here is a behavior gap, not a visual judgement.

## Matrix

- Box emitter: spawn position, speed, declination, planar angle, radius.
- Sphere and cylinder emitters.
- Mesh emitter and mesh update.
- Lifetime, age and age/death.
- Spawn modifier.
- Rotation modifier.
- Drag modifier.
- Bomb modifier.
- Gravity: axis, strength, decay, turbulence.
- Grow and fade.
- Colour modifier and `NiColorData`.
- Emitter controllers: birth rate curve, speed, life span, radius,
  declination, planar angle, modifier active, reset on loop.
- Colliders: planar, spherical, manager.

Each row needs a synthetic case with a known expected trace and at least one
real NIF from the corpus. The expected trace comes from the P3.0 reference,
not from a screenshot.

## Acceptance

- The matrix is complete. Every row has a synthetic and a real-NIF test.
- Every test fixes seed and dt and compares index, position, velocity, age,
  life, size, colour and rotation with a small tolerance.
- A failing row creates a new task with the failing trace. It does not get
  tuned by eye.
- `tools/verify` is green.

## Out of scope

- New emitter or modifier features that the matrix exposes. They become new
  tasks.
- The final visual comparison. That is `NIF-P3.5`.
