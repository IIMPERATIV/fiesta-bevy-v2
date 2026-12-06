---
id: NIF-P3.18
title: Particle binary semantics audit
category: nif
status: done
priority: p2
depends_on: []
evidence:
  - docs/research/client-binaries.md
  - docs/research/particle-reference.md
  - crates/fiesta-runtime/src/nif_particles.rs
  - docs/tasks/nif/Done/NIF-P3.12-sub-particle-birth-budget.md
acceptance:
  - the Gamebryo particle update functions for mesh update, grow/fade, gravity and particle data are located in the client binary
  - every finding records an address, the surrounding call/field evidence and whether it is confirmed or still unproven
  - the audit answers whether initial_radius is a radius or a size, how force_type is applied, and what fill_pools_on_load/num_active mean
  - findings are written into docs/research/particle-reference.md and either resolve or sharpen NIF-P3.14 through P3.17
  - no game code or assets are copied; tools/verify is green
---

# NIF-P3.18 Particle binary semantics audit

## Context

The client binary contains the Gamebryo `NiPSys*` class names, but a string
scan exposes no numeric particle update constants:

- `NiPSysMeshUpdateModifier`
- `NiPSysGrowFadeModifier`
- `NiPSysGravityModifier`
- `NiPSysData`
- the related controllers and colliders

The unresolved questions are field semantics, not missing parser coverage:

- Is `NiPSysEmitter.initial_radius` a radius or a particle size?
- How is `NiPSysGravityModifier.force_type` applied?
- What do `NiPSysData.num_active`, `num_added_particles` and
  `added_particles_base` mean at runtime?
- Does `NiMeshParticleSystem.fill_pools_on_load` seed the pool, and with what
  initial state?

The current static evidence is in `docs/research/particle-reference.md`.
`AUDIO-005` and `NIF-P8.14` show the method: PE mapping, absolute string/RTTI
xrefs, and targeted disassembly at the class methods.

## Scope

- Locate the update/vtable functions for the classes above.
- Trace the fields through the update function and record the arithmetic.
- Distinguish a confirmed formula from a schema-consistent assumption.
- Record the result as a table with address, function, field and status.
- Feed confirmed values into the implementation tasks; do not patch the runtime
  from this audit alone.

## Acceptance

- A table names the function addresses and the fields they consume.
- The three questions above have a confirmed answer or an explicit unproven
  marker with the missing evidence.
- The findings are linked from `particle-reference.md`.
- No code or asset is copied.
- `tools/verify` is green.

## Out of scope

- Runtime implementation; that stays in P3.14 through P3.17.
- Web references as Fiesta evidence.
- New NIF block types.

## Result (2026-12-06)

- The audit table and answers are in
  `docs/research/particle-reference.md#client-binary-semantics-audit-2026-12-06-nif-p318`
  and linked from `docs/research/client-binaries.md`.
- Located: gravity factory `0x8450d0`, update `0x8451f0`; emitter size write
  `0x84f1bd`/`0x84f1d2`; mesh update `0x840e60`; grow/fade `0x844470`;
  `NiPSysData` factory `0x848530`; `NiMeshPSysData` factory `0x84df60` and
  add/remove helpers `0x8484b0`/`0x848450`.
- Answers: `initial_radius` is written directly into `sizes` (no 2x); force
  type 0/1 formula confirmed with no force for other values; `num_active` is
  the saved live count, the added-particle counters are spawn bookkeeping,
  and `fill_pools_on_load` has no located consumer and is not a live seed.
- No game code or assets were copied. `tools/verify` green.
