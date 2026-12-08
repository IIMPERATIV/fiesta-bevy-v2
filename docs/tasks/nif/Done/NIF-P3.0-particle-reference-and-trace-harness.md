---
id: NIF-P3.0
title: Particle reference and trace harness
category: nif
status: done
priority: p3
depends_on: [NIF-P2.1]
evidence:
  - crates/fiesta-runtime/src/nif_particles.rs
  - crates/fiesta-runtime/src/particle_sim.rs
  - crates/fiesta-runtime/examples/particle_probe.rs
  - crates/fiesta-runtime/tests/particle_golden.rs
  - crates/fiesta-runtime/tests/golden/particles/login_981_60.csv
  - crates/fiesta-runtime/tests/golden/particles/prdctsucc_32_10.csv
  - crates/fiesta-nif/src/blocks.rs
  - docs/research/particle-reference.md
  - crates/fiesta-nif/src/manifest.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
acceptance:
  - every authored particle field has a consumer or an explicit status
  - the Gamebryo update formulas and RNG are documented with evidence
  - a headless probe dumps per-particle state for a fixed seed and dt
  - a golden trace for LoginBackground.nif is checked in and compared with a small tolerance
---

# NIF-P3.0 Particle reference and trace harness

## Context

The P3.1 to P3.3 particle slices are code-complete, but the behavior is not
trace-verified. Screenshots cannot prove spawn location, lifetime, velocity,
size, colour or rotation. The current simulation is still an approximation
where a value cannot be read from the NIF or the reference.

This task builds the reference and the measurement harness. It does not
reopen P3.1 to P3.3. It gives them and the later particle work a measurable
ground truth.

## Work

1. **Complete the particle recipe.** `nif_particles::particle_recipe` must
   expose every authored field:
   - `NiPSysData`: seeds, initial positions, initial ages, initial lives,
     initial sizes, active count, allocated count, pool size.
   - Emitters: box extents, sphere and cylinder dimensions, mesh emitter
     surface and axis, speed, life span, birth rate, declination, planar
     angle, initial radius, initial rotation.
   - Controllers: emitter birth-rate and parameter curves, gravity strength,
     modifier active, reset on loop, emitter visibility.
   - Modifiers: spawn, rotation, drag, bomb, gravity, grow/fade, age/death.
   - Colliders: manager, planar, spherical.
   - Colour: `NiPSysColorModifier` and `NiColorData`.
   Every field gets a status: applied, partial, unsupported, or absent.

2. **Document the Gamebryo reference.** Write the update formulas and the RNG
   to `docs/research/particle-reference.md`:
   - `NiParticleSystem::Update`
   - `NiPSysEmitter::SpawnParticle` and each emitter variant
   - each modifier update
   - `NiPSysEmitterCtlr` timing and key modes
   - the random generator and the use of the authored seeds
   Cite Gamebryo source or static client-binary evidence for every formula.
   A formula without evidence is a marked assumption, not a reference.

3. **Build the deterministic probe.** Add a headless `particle_probe` tool or
   example that loads a NIF, fixes seed and dt, steps the simulation and
   writes per-particle state as CSV or JSON:
   index, position, velocity, age, life, size, colour, rotation.

4. **Check in golden traces.** Generate reference traces for
   `resmenu/account/LoginBackground.nif` and at least one effect NIF. Commit
   them as text and add a test that compares the runtime output with a small
   float tolerance. The trace is the proof.

## Acceptance

- The recipe dump has zero unclassified fields for the reference NIFs.
- The reference document has a source or evidence entry for every formula and
  for the RNG.
- The probe is deterministic across runs for the same seed and dt.
- The golden trace test passes.
- A screenshot is not used as behavior evidence.

## Implementation

- `nif_particles::ParticleRecipe` now exposes the saved data summary
  (`active`, `allocated`, `pool`, added counts), the authored emitter base
  active flag and the emitter initial colour. Seeds already carry every
  per-active-particle field.
- `nif_particles::particle_field_statuses` classifies every authored field as
  `Applied`, `Partial`, `Unsupported` or `Absent` for one system. The
  `reference_particle_fields_are_classified` test covers
  `LoginBackground.nif` system 981 and `PrdctSucc.nif` system 8.
- `particle_sim::ParticleSim` is the deterministic reference stepper. It uses
  the existing runtime modifier helpers and the fixed LCG
  `state = state * 1664525 + 1013904223`, `unit = (state >> 8) / 16777216`.
- `examples/particle_probe.rs` writes CSV per-particle state
  (`index, position, velocity, age, life, size, colour, rotation`) and can
  print the recipe or the field report.
- Golden traces are checked in for `LoginBackground.nif` system 981 (60
  steps) and `PrdctSucc.nif` system 32 (10 steps), both at `dt = 1/60` and the
  marked seed `0x9E3779B9`.
- `docs/research/particle-reference.md` records the update formulas, the RNG,
  and each formula's evidence status (runtime, measured or marked assumption).

## Evidence

- Field audit: every field of both reference systems is classified; the test
  rejects duplicate or empty field names and checks the recipe data summary.
- Determinism: two probe runs for the same seed and dt produced the same
  SHA-256 (`4A1B1D97...D03AC10`); `particle_probe_is_deterministic_for_a_fixed_seed`
  asserts equality of the full trace.
- Golden traces: `particle_golden` passes both comparisons with a `1e-4`
  tolerance, including position, velocity, age, life, size, colour and
  rotation.
- Reference formulas with no public Gamebryo source are explicitly marked as
  assumptions in `docs/research/particle-reference.md`; no screenshot is used
  as behaviour evidence.

## Out of scope

- Implementing missing modifier behavior. That is `NIF-P3.4` and any follow-up
  tasks it creates.
- The final visual comparison. That is `NIF-P3.5`.

