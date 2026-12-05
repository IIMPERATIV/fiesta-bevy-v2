---
id: NIF-P3.0
title: Particle reference and trace harness
category: nif
status: todo
priority: p3
depends_on: [NIF-P2.1]
evidence:
  - crates/fiesta-runtime/src/nif_particles.rs
  - crates/fiesta-nif/src/blocks.rs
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

## Out of scope

- Implementing missing modifier behavior. That is `NIF-P3.4` and any follow-up
  tasks it creates.
- The final visual comparison. That is `NIF-P3.5`.
