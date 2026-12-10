---
id: NIF-P11.6
title: Particle update-clock fixture and bound culling
category: nif
status: done
priority: p3
depends_on: [NIF-P11.1, NIF-P11.2, NIF-P11.3]
evidence:
  - docs/tasks/nif/Done/NIF-P11.1-single-particle-stepper.md
  - docs/tasks/nif/Done/NIF-P11.3-partial-block-types-burn-down.md
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-runtime/src/particle_sim.rs
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
acceptance:
  - a fixture with NiPSysUpdateCtlr start != stop proves the timing gate in the live ParticleSim path, or a scan of the gate corpora records that no instance qualifies and the type stays Partial with that measured reason
  - NiPSysBoundUpdateModifier bounds drive render culling in the live path, proven by the NIF-P11.2 visibility counters when a system sits outside the authored bounds or camera, or the type stays Partial with the measured reason
  - culling is conservative: a system whose authored bounds intersect the view is never hidden
  - no visual regression: the login/select particle goldens stay unchanged unless the exercised timing gate explains the delta
  - manifest stages are updated in the same change and docs/generated/NIF_TRANSLATION_AUDIT.md is regenerated; tools/verify is green
---

# NIF-P11.6 Particle update-clock fixture and bound culling

## Context

`NIF-P11.3` closed the partial burn-down at 101 full / 14 partial / 1 none and
assigned every remaining partial an owner. Two particle partials were carried
by `NIF-P11.1`, which closed on the single-stepper unification and the user
visual sign-off without promoting them:

- `NiPSysUpdateCtlr` is apply-`Partial`: the runtime samples the authored
  update clock before the emitter and modifier phase, but the measured
  LoginBackground instances author `start = stop = 0`, so the timing gate has
  no observable fixture yet (audit note, `NIF-P11.1` lines 49-52 and 86-90).
- `NiPSysBoundUpdateModifier` is apply-`Partial`: pool bounds are refreshed
  every authored `update_skip` step in the live `ParticleSim`, but render
  culling is not connected to the authored bounds (audit note).

Both gaps are runtime semantics the port owns; neither needs a Bevy engine
extension nor a shader calibration. This task is the follow-up slice for the
two `NIF-P11.1` carriers. It does not reopen `NIF-P11.1`.

## Scope

- `NiPSysUpdateCtlr` timing gate:
  - scan the gate corpora (and record the scan) for an instance with
    `start != stop`; a qualifying authored instance becomes a behavioral
    fixture against the live `ParticleSim` path;
  - if no gate-corpus instance qualifies, build the fixture from the typed
    authored fields (`PsysUpdate` recipe data) and state in the manifest note
    that the gate is fixture-proven but corpus-unexercised;
  - either way the fixture must fail when the clock sampling is removed, so
    it proves the gate and not just the particle step.
- `NiPSysBoundUpdateModifier` bound culling:
  - connect the authored bounds refreshed by the sim to the render-visibility
    decision in the live apply/interpolate path (`game/src/menu/particles.rs`
    stays prepare/apply only; the culling decision is computed in the
    runtime);
  - the decision must be conservative: only a system whose authored bounds
    are fully disjoint from the view may be hidden;
  - prove the connection with the always-on `NIF-P11.2` counters (a culled
    system increments the visibility/culling count instead of vanishing
    silently) and a fixture that moves the view or the bounds;
  - update the `tools/nifaudit/src/specs.rs` stage claim for both types in
    the same change and regenerate `docs/generated/NIF_TRANSLATION_AUDIT.md`.

## Data

- `crates/fiesta-runtime/src/nif_particles.rs`: `ParticleRecipe` and the
  `PsysUpdate` update-clock data.
- `crates/fiesta-runtime/src/particle_sim.rs`: bound refresh and the clock
  sampling order.
- `game/src/menu/particles.rs`: the live apply/interpolate path that consumes
  sim state.
- `tools/nifaudit/src/specs.rs`: the manifest stage assignments.
- `docs/generated/NIF_TRANSLATION_AUDIT.md`: per-type apply stages and notes.

## Rules

- No invented timing semantics: the gate behavior comes from the authored
  `start`/`stop` fields and an existing typed consumer, never from a guessed
  cadence.
- Culling hides only fully disjoint bounds; an intersecting system renders
  exactly as before.
- A promotion claim needs the fixture in the same commit; if a fixture cannot
  be built, the type stays `Partial` with the measured reason in the manifest
  note â€” a silent promotion is a defect.
- No second stepper and no scene-specific branch in `game/`; the decision
  lives in the runtime sim.

## Out of scope

- `NiMeshPSysData` pool fields stay `Partial` by design: pool sizes are
  capacity/allocation, not live-particle seeds (see `NIF-P11.3`). Consuming
  them as seeds would invent particles.
- `NiPSysEmitterCtlrData` stays apply-`None`: deprecated data, typed and
  validated, with no consumer by design.
- `NiControllerManager` cumulative playback and the `NiBoolTimelineInterpolator`
  reset hook are `NIF-P11.5`.
- Shader-side partials (`SHADER-008`, `SHADER-009`) and per-material fog
  (`GAME-014`/`MAP-006`).

## Observable step

A fixture drives a system whose update clock starts after zero and shows no
particles before the authored start (and none after the authored stop), while
the login/select goldens stay unchanged. A second fixture places the camera
outside a system's authored bounds and shows the culling counter increment
with the system hidden; moving the view back restores the same particles.

## Progress (2026-12-10)

- `NiPSysUpdateCtlr` corpus scan: 8,940 COMPACT / 8,753 LEGACY controllers,
  every one `start = stop = 0`; the new `psys_update.start_ne_stop` audit
  counter is 0 in both corpora. The clamp-gate fixture
  `particle_sim::tests::update_clock_gates_the_particle_time` starts at 1.0
  and proves the live path emits before the uninstrumented 0.75 s birth key.
  The type stays Partial because no corpus instance exercises the gate.
- `NiPSysBoundUpdateModifier` is now apply-Full:
  `particle_sim::bounds_intersect_frustum` builds a conservative world-space
  sphere from the authored AABB and tests it against the camera frustum. The
  live cloud sets `bounds_culled`; `scene.rs` composes it with the authored
  visibility. Only a fully disjoint cloud is hidden. A changed state prints
  the always-on `particle bounds cull` line.
- Fixtures: `authored_bounds_cull_only_when_fully_outside_the_view` and
  `live_cloud_hides_only_when_bounds_leave_the_view` move bounds across the
  frustum in both directions.
- Apply counts moved from 101 full / 14 partial / 1 none to
  102 / 13 / 1. The full gate is green and the audit is regenerated.

