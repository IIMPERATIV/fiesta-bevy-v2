---
id: NIF-P3.12
title: Sub-particle birth budget semantics
category: nif
status: done
priority: p2
depends_on: [NIF-P3.10]
evidence:
  - docs/generated/PARTICLE_SWEEP.md
  - crates/fiesta-runtime/examples/particle_sweep.rs
  - crates/fiesta-runtime/src/particle_sim.rs
  - crates/fiesta-runtime/src/nif_particles.rs
  - docs/research/particle-reference.md
acceptance:
  - every birth-budget-below-one system in both corpora is listed with NIF, system, birth-rate keys, visibility/active keys, start/stop/cycle and budget
  - the client spawn rule is proven or marked reference; the task records whether a positive rate below one still spawns one particle at activation
  - the runtime uses one generic accumulator/activation rule for all systems; no NIF, block-index or scene branch is added
  - tests cover budgets 0.042, 0.500, 0.986, 1.000 and above one, plus a visibility window of exactly one second
  - the sweep report distinguishes unverified birth-budget skips from verified-no-particle entries
  - tools/verify is green
---

# NIF-P3.12 Sub-particle birth budget semantics

## Context

The P3.10 sweep is honest about 12 systems per corpus with a positive birth
rate whose authored visible budget is below one particle over the 63.333 s clip.
They are reported as `birth-budget-below-one`, not as empty success.

That is a good diagnostic, but it is not yet a proof of correct behaviour.
The COMPACT list contains:

- `reseffect/MesmerizeTarget.nif`: systems 269 and 286, budget 0.500.
  Visibility keys are `0.000=0, 0.133=1, 0.267=0, 1.000=0, 1.733=0`.
- `reseffect/PsyAtkSkill02Target.nif`: systems 392, 420, 482, 506, 549, 611,
  697, 721, 783, budget 0.986. Visibility windows are around half a second.
- `resmap/IDField/AdlFH/AdlFH_Dark.nif`: system 2116, budget 0.042.
  Visibility is `0.000=1, 20.000=0` with a very low birth rate.

A budget of 0.986 is close enough to one that a real-time accumulator, a
different time step, a seeded accumulator or a spawn-on-activation rule may
still produce one particle. A budget of 0.042 more likely means no particle in
one clip. Treating all of them as "no particle" hides a real effect if the
client emits one.

The runtime currently starts the birth accumulator at zero and only spawns when
it reaches one. That is a plausible rule, not a client-proven rule.

## Scope

- List every `birth-budget-below-one` system in both corpora with:
  - NIF path and system index
  - birth-rate keys and interpolation
  - visibility and modifier-active keys
  - controller start, stop, frequency, phase and cycle flags
  - computed budget and the exact window used
- Determine the client spawn rule:
  - does `NiPSysEmitterCtlr` spawn one particle at activation when the rate is
    positive?
  - is the accumulator seeded or reset on visibility edges?
  - is the birth rate per second, per tick or over the authored interval?
  - how are sub-frame visibility windows sampled?
- Compare the 0.500, 0.986 and 0.042 families against the original client when
  a capture is available. If no capture exists, mark the family `reference`
  with the missing evidence, not as a silent success.
- Implement one generic rule. If the client spawns one at activation, do that
  for every positive-rate system; if it does not, keep the accumulator rule.
  Do not special-case a NIF, a block index or an effect name.
- Add tests for budgets 0.042, 0.500, 0.986, 1.000 and above one, plus an exact
  one-second visibility window at 60 Hz and a non-60 Hz step.
- Update the sweep taxonomy:
  - `birth-budget-below-one` = unverified
  - `verified-no-particle` = evidence says the client emits none
  - `spawn-on-activation` = evidence says one particle is emitted
- Regenerate `docs/generated/PARTICLE_SWEEP.md`.

## Acceptance

- Every below-one system has a verified outcome or a typed reference reason.
- The generic accumulator/activation rule is implemented and tested.
- The 0.986 and 0.500 families are explicitly resolved, not assumed.
- No per-NIF, per-block or per-scene branch is added.
- The report no longer presents an unverified skip as a final result.
- `tools/verify` is green.

## Out of scope

- Visual sign-off (NIF-P3.5, user-owned).
- Box-emitter distribution (NIF-P3.11).
- New particle modifiers or emitters.

## Result (2026-12-06)

- `PARTICLE_SWEEP.md` now lists every below-one system with path, system,
  family, budget, probe time and the full birth-rate, visibility,
  modifier-active, start/stop, frequency, phase and cycle tracks. Each entry
  carries `reference=CLIENT_SPAWN_RULE_UNPROVEN`.
- The original-client spawn rule is **reference**, not proven: no client
  capture exists for these effects. The runtime keeps the single accumulator
  rule and does **not** seed or spawn at activation. Mesmerize (budget 0.500),
  PsyAtkSkill02Target (0.986) and AdlFH_Dark (0.042) are therefore recorded as
  reference outcomes; the accumulator predicts zero particles for all three.
- Tests `sub_particle_birth_budgets_follow_one_accumulator_rule` cover 0.042,
  0.500, 0.986, 1.000 and 2.000 at 60 Hz, an exact one-second visibility
  window, 30 Hz and 120 Hz. The 0.500 case stays empty at 30 Hz; the 1.000
  case stays one at all three rates.
- The sweep taxonomy keeps `birth-budget-below-one` as unverified and adds no
  `verified-no-particle` claim. The report header and section title state the
  client rule is unproven.
- `tools/verify` green.
