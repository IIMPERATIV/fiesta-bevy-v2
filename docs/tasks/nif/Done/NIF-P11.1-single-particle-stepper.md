---
id: NIF-P11.1
title: Single particle stepper
category: nif
status: done
priority: p2
depends_on: [NIF-P11.0]
evidence:
  - crates/fiesta-runtime/src/particle_sim.rs
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
  - crates/fiesta-runtime/tests/particle_golden.rs
  - crates/fiesta-runtime/tests/particle_matrix.rs
  - crates/fiesta-runtime/tests/particle_update_trace.rs
  - docs/research/particle-reference.md
  - docs/generated/PARTICLE_SWEEP.md
  - docs/tasks/nif/Done/NIF-P3.14-live-particle-fixed-step.md
acceptance:
  - the live menu particle path steps through fiesta-runtime::particle_sim::ParticleSim; game/src/menu/particles.rs contains no second stepping implementation
  - a drift test drives the same recipe through the runtime sim and the live menu path and asserts identical per-particle state; the test fails on any future divergence
  - the P3 golden traces and matrix tests now prove the live path, not only examples and tests
  - every assumed formula (drag, bomb, decay, rolling coupling, visibility combination, birth accumulator epsilon) is either measured from the client binary with an anchor or stays marked Assumption in particle-reference.md
  - NiPSysBoundUpdateModifier either drives render culling or stays Partial with the reason in the manifest; NiPSysUpdateCtlr has a fixture with start != stop or stays Partial with the reason
  - world-space gravity and emitter placement use the NIF-P11.0 frame API; no manual rot_z_up rotation remains in the particle path
  - no behaviour change beyond the documented drift fixes; LoginBackground and selectBack captures match the pre-task visuals within the agreed tolerance
  - tools/verify is green
---

# NIF-P11.1 Single particle stepper

## Context

Particle parsing is not the problem. All 33 `NiPSys*` block types are typed in
the manifest, most at `Full`, the P3.10 sweep covers both gate corpora, and
deterministic golden traces exist. The risk sits on the apply side:

- `fiesta-runtime::particle_sim::ParticleSim` is the verified stepper. The
  golden traces, matrix tests and sweeps exercise it.
- The live game path does not use it. `game/src/menu/particles.rs` carries its
  own stepping implementation (`step_cloud`/`interpolate_cloud`, about 1,500
  lines). `ParticleSim` is referenced only by examples and tests.
- The manifest lists both as consumers (`nif_particles::â€¦; menu::particles`),
  which hides the split: P3.x fixes in the runtime sim must be ported by hand
  into the menu copy, and the goldens do not prove what the player sees.

That is a silent-gap pattern in reverse: the tested path is dead, the live
path is untested. Two smaller open items ride along:

- `NiPSysBoundUpdateModifier` is apply-`Partial`: render culling is not
  connected to the authored bounds.
- `NiPSysUpdateCtlr` is apply-`Partial`: the measured instances author
  `start = stop = 0`, so the timing gate has no observable fixture yet.
- Several formulas are marked assumptions frozen by the goldens (drag, bomb
  and decay factors, rolling coupling at planar contact, the
  `min(visibility, modifier_active)` combination, the birth-accumulator
  epsilon and the spawn rule for sub-one-particle budgets from P3.12). The
  gravity scale was measured from the client (`0x8451f0`); the rest were not.

`NIF-P11.0` lands the frame API first, so the manual gravity/world rotation
in the particle path can move into it instead of being ported. This task then
unifies the stepper.

## Scope

- Measure the drift first: drive one recipe (LoginBackground leaf system 830
  and one smoke system) through `ParticleSim` and through the current menu
  stepper; record the per-particle state difference as a failing test.
- Make `ParticleSim` the live path:
  - `game/src/menu/particles.rs` keeps prepare/apply only (plans, entity
    spawn, material binding, interpolation for rendering);
  - stepping, birth, modifiers, collision and sub-particle spawning run in
    the runtime sim;
  - delete the duplicate stepper. No second implementation remains in
    `game/`.
- Point the golden traces at the live path: the same traces the menu renders
  must satisfy `particle_golden`/`particle_matrix`.
- Replace the manual `rot_z_up` gravity rotation with the `NIF-P11.0` frame
  API.
- Work the assumption register in `docs/research/particle-reference.md`:
  - measure drag, bomb and decay constants from the client binary where a
    code anchor exists (the gravity measurement at `0x8451f0` is the
    precedent), and mark each formula `Measured` with its anchor or keep it
    `Assumption`;
  - re-derive the goldens only where a measurement changes a formula, and
    record the delta.
- Close or keep explicit the two partials:
  - connect `NiPSysBoundUpdateModifier` bounds to render culling, or leave
    the manifest `Partial` with the performance reason stated;
  - find a corpus fixture with `NiPSysUpdateCtlr` `start != stop` proving the
    timing gate, or leave the manifest `Partial` with the reason stated.
- Keep `NiPSysEmitterCtlrData` at apply-`None`: deprecated, typed and
  validated, with no consumer by design.

## Data

- `crates/fiesta-runtime/src/nif_particles.rs`: recipes and field reports.
- `crates/fiesta-runtime/src/particle_sim.rs`: the verified stepper.
- `game/src/menu/particles.rs`: the live duplicate stepper and the
  prepare/apply layer that stays.
- `crates/fiesta-runtime/tests/particle_*.rs`: golden and matrix traces.
- `docs/research/particle-reference.md`: formula register with anchors.
- `docs/generated/PARTICLE_SWEEP.md`: corpus-wide typed skips.

## Rules

- One stepper. Engine semantics live in `fiesta-runtime`; `game/` composes.
- A golden that freezes an assumption must say so; consistency is not
  correctness.
- No per-scene drift repair. Divergence between sim and live path is a defect
  in the unification, not a scene tuning knob.
- Determinism stays: same seed, same recipe, same trace at 30/60/144 Hz.
- Parser behaviour does not change in this task; block coverage is already
  `Full` where it counts.

## Out of scope

- New particle block parsing or manifest coverage.
- The frame convention itself. It is `NIF-P11.0` and lands first.
- Visual polish beyond matching the pre-task captures.
- Menu layout, slots or UI composition.

## Observable step

One recipe produces one trace: the runtime sim, the live menu path and the
golden file agree per particle. The LoginBackground and selectBack captures
match the pre-task visuals. The drift test fails if a second stepper is
reintroduced.

## Progress (2026-12-10)

- The live menu path now owns a `ParticleSim` per cloud and calls
  `ParticleSim::step_with`. `game/src/menu/particles.rs` has no second
  stepping loop: the host only spawns/despawns entities, mirrors transforms
  and materials, projects mesh births out of colliders and applies the
  template contact support offset.
- `ParticleSim` gained `ParticleHost`, `step_with`, `NoopParticleHost`,
  `with_limit` and an explicit `max_particles`; `step` remains the headless
  wrapper. The menu uses the authored pool size instead of the 96-particle
  probe cap.
- The drift test
  `live_cloud_steps_through_the_runtime_sim` drives the live cloud host and a
  standalone sim and compares per-particle state every step.
- Runtime host tests pin index alignment for births and collision deaths.
  The P3 golden and matrix traces still pass unchanged.
- Collision death now removes the particle instead of spending RNG on an
  immediate respawn. This changes the `PARTICLE_SWEEP` trace hashes for the
  systems with `die_on_collide` and an active birth rate; the regenerated
  report records the new hashes.
- Two live-path corrections are documented in
  `docs/research/particle-reference.md`: live births now apply the authored
  emitter-object matrix, and `NiPSysUpdateCtlr` samples before the
  reset-on-loop check like the runtime trace.
- The full gate is green. Two captures were reviewed:
  `%TEMP%\login_menu.png` (login, frame 420) and
  `%TEMP%\login_menu_1200.png` (selectBack/charcreate, frame 1200). Both
  render the authored backgrounds, foliage and UI normally; no black quads,
  missing particles or layout regressions are visible. The old IMAGE-002
  reference at frame 120 is stale because the UI-010 splash holds moved the
  login scene later. The only visual drifts are the documented emitter-object
  matrix and collision-death fixes.
- User confirmation after advancing the scene: all particles work normally.
  The task is complete.

## Acceptance

- `ParticleSim` is the only stepper; `game/` has no stepping implementation.
- The drift test and the goldens prove the live path.
- Every formula is `Measured` with an anchor or marked `Assumption`.
- The two partials are closed or explicitly carried with reasons.
- `tools/verify` is green.

