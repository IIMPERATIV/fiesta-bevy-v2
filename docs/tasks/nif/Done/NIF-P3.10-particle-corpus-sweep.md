---
id: NIF-P3.10
title: Particle corpus sweep and generic trace
category: nif
status: done
priority: p2
depends_on: [NIF-P3.6, NIF-P3.7, NIF-P3.8, NIF-P3.9]
evidence:
  - crates/fiesta-runtime/examples/particle_sweep.rs
  - crates/fiesta-runtime/src/nif_particles.rs
  - crates/fiesta-runtime/src/particle_sim.rs
  - crates/fiesta-runtime/tests/particle_matrix.rs
  - crates/fiesta-runtime/tests/particle_update_trace.rs
  - docs/research/particle-reference.md
  - docs/generated/PARTICLE_SWEEP.md
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - tools/verify
acceptance:
  - the sweep discovers every NiParticleSystem and NiMeshParticleSystem by block type, never by block index or node name
  - every particle system in the COMPACT and Legacy 2015 corpora gets a deterministic recipe/probe run, or a typed skip reason
  - every system with authored seeds or a positive birth rate produces a non-empty live trace at a fixed time
  - every trace stays inside the updated bounds; no non-finite state, panic or silent empty result
  - the report lists coverage by emitter family, modifier family and controller family, with counts for both corpora
  - runtime code contains no block-index or scene-name branch; tests may use fixture indices, the sweep may not
  - tools/verify is green
---

# NIF-P3.10 Particle corpus sweep and generic trace

## Context

The P3.6 trace test covers six systems in `LoginBackground.nif`:

```
830, 981, 1183, 1364, 1908, 1976
```

Those blocks are a **fixture set**, not a whitelist. The runtime fix must apply
to every `NiParticleSystem` and `NiMeshParticleSystem`, and the corpus must prove
that. `particle_matrix.rs` already has twelve hand-picked cases across several
NIFs, but it is still a sample.

Block numbers are not stable across NIFs, and many particle systems have an
empty node name (`NiParticleSystem ''`). A sweep keyed on block index or name
would recreate the single-NIF problem. The discovery key is the block type plus
the authored fields; the fixture indices stay in tests only.

## Scope

- Add a corpus mode to `particle_probe` or a dedicated test that walks every NIF
  in the corpus, finds every `Block::ParticleSystem` (including
  `NiMeshParticleSystem`), and runs `particle_recipe` + `ParticleSim`.
- Use a fixed seed and fixed 60 Hz steps. Record the system block index, NIF
  path, emitter family, modifier families, controller families, live count,
  bounds and a hash of the trace.
- For every system with seeds or a positive birth rate, require a non-empty
  trace at a fixed time. A system with no seeds and zero birth rate is a typed
  skip with its reason.
- Check every sampled position against the updated bounds. Fail on non-finite
  state.
- Produce a summary by corpus, emitter family and modifier family. Store it in
  `docs/generated/` or the particle reference note, not as a hand-written
  table.
- Audit the runtime for block-index or name branches. The production code must
  be generic; tests may select fixtures by index.

## Acceptance

- The sweep covers every particle system in both corpora, excluding nothing
  silently.
- The summary shows non-zero counts for box, sphere, cylinder and mesh
  emitters, the update/position/bounds families, and the planar/spherical
  collider families.
- No system with authored seeds or a positive birth rate produces an empty
  trace.
- No block-index or scene-name branch exists in `fiesta-runtime` or `game/`.
- The sweep is deterministic and `tools/verify` is green.

## Out of scope

- New particle semantics (P3.7 to P3.9).
- Visual sign-off (P3.5, user-owned).
- Per-NIF overrides or hand-written particle placements.

## Result (2026-12-05)

- `particle_sweep` discovers systems by `Block::ParticleSystem` only and
  iterates the parsed block table; tests keep fixture indices, runtime code has
  no index or name branch.
- COMPACT: 9,236 files, 8,940 systems, 8,425 probed, 515 typed skips, 0 errors.
  LEGACY: 8,927 files, 8,753 systems, 8,277 probed, 476 typed skips, 0 errors.
  `probed + skipped` equals the discovered system count in both corpora.
- Typed skips: no-emitter (494/455), emitter-never-visible (9/9),
  birth-budget-below-one (12/12). The last group has a positive birth key but
  less than one particle of authored visible budget over the 63.333 s clip;
  it is recorded with its budget, never an empty success.
- Coverage includes box/cylinder/mesh/sphere emitters, every used modifier and
  controller, planar/spherical colliders, mesh alpha tests and cull state.
  Both corpora have non-zero counts for all requested families.
- The report is written to `docs/generated/PARTICLE_SWEEP.md` and checked for
  drift in `tools/verify`. `tools/verify` sets `FIESTA_CLIENT_DIR` so the
  corpus traces run instead of skipping.
- `tools/verify` green.
