---
id: NIF-P3.16
title: Mesh particle pool and activation seeding
category: nif
status: done
priority: p2
depends_on: [NIF-P3.12]
evidence:
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
  - docs/generated/PARTICLE_SWEEP.md
  - docs/research/particle-reference.md
  - docs/tasks/nif/Done/NIF-P3.12-sub-particle-birth-budget.md
acceptance:
  - NiMeshParticleSystem.fill_pools_on_load, default_pool_size and generation_pool_sizes are classified and consumed or given a stable reason
  - NiPSysData.num_active, num_added_particles and added_particles_base are classified as snapshot, pool bookkeeping or emission state; no unsupported field stays silent
  - the LoginBackground leaf system 830 is reproduced at its authored 10 s and 16.667 s visibility window with the correct live count
  - the spawn-on-activation decision follows NIF-P3.12 evidence; no per-file seed is added
  - a corpus sweep reports each pool field status and the affected system count
  - tools/verify is green
---

# NIF-P3.16 Mesh particle pool and activation seeding

## Context

The LoginBackground leaf system 830 is a `NiMeshParticleSystem` with:

- `default_pool_size = 100`, `generation_pool_sizes = [100]`
- `fill_pools_on_load = false`
- `NiPSysData.num_active = 0`, allocated 100
- birth 0.3/s, visibility 0 s..10 s off, 10..16.667 s on, then off
- `opening_reaf.dds` mesh template

The live runtime only emits through the birth accumulator. It does not read
`fill_pools_on_load`, `default_pool_size`, `generation_pool_sizes`,
`num_active`, `num_added_particles` or `added_particles_base`. The sweep calls
the latter two "pool bookkeeping", but their client meaning is not proven. This
is the main candidate for missing or sparse background particles.

`NIF-P3.12` already owns the unproven spawn-on-activation rule for positive
birth rates below one particle per clip. This task owns the mesh pool and the
activation seed that follows from that rule.

## Scope

- Classify every mesh-pool field against the Gamebryo class and the corpus.
- Implement the authored pool fill only when the client evidence supports it.
  `fill_pools_on_load = false` must not be turned into an invented seed.
- Reproduce system 830 at its authored visibility window and compare the live
  count to the original capture.
- Add a deterministic trace for a mesh-particle system with a non-empty pool
  and for one with `fill_pools_on_load = true`.
- Expose the unresolved fields in the particle sweep; do not hide them behind
  a fallback.

## Acceptance

- Every pool field has a status and a corpus count.
- System 830 does not lose its authored leaf window or count.
- No per-file, per-NIF or per-scene seed exists.
- `tools/verify` is green.

## Out of scope

- The fixed-step clock (`NIF-P3.14`).
- Particle size/template scale (`NIF-P3.15`).
- New block types.

## Result (2026-12-06)

- `NiMeshPSysData.default_pool_size`, `generation_pool_sizes` and
  `fill_pools_on_load` are classified `Partial`: capacity, capacity and
  allocation-only. No client consumer for the fill flag was located (P3.18),
  so it is not a live-particle seed. `num_active` is the saved snapshot
  count; `num_added_particles` / `added_particles_base` are runtime spawn
  bookkeeping at `+0x64`/`+0x66` and are reported, not seeded.
- `PARTICLE_SWEEP.md` adds a `Mesh pool and NiPSysData fields (P3.16)` table
  with per-value system counts for both corpora. COMPACT has 2,582 mesh
  systems, all `fill_pools_on_load=false`; 2,460 have a non-zero default pool
  size.
- `leaf_mesh_pool_reproduces_authored_visibility_window` pins system 830 to
  0 leaves at 10.0 s, 1 at 13.333 s, 2 at 16.667 s, 2 at 17.5 s and 1 at
  30.5 s. No per-file seed is added; the generic birth accumulator remains.
- `mesh_pool_seeds_are_snapshot_only_and_fill_flag_does_not_seed` covers a
  non-empty saved pool and a synthetic `fill_pools_on_load=true` system.
- `tools/verify` green.
