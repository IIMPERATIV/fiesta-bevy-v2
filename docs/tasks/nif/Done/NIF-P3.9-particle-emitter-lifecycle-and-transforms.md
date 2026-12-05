---
id: NIF-P3.9
title: Particle emitter lifecycle and parent transforms
category: nif
status: done
priority: p2
depends_on: [NIF-P3.6, NIF-P3.7]
evidence:
  - crates/fiesta-runtime/src/nif_particles.rs
  - crates/fiesta-runtime/src/particle_sim.rs
  - game/src/menu/particles.rs
  - crates/fiesta-runtime/src/map_animation.rs
  - crates/fiesta-runtime/tests/particle_update_trace.rs
  - crates/fiesta-runtime/tests/particle_matrix.rs
  - docs/research/particle-reference.md
acceptance:
  - NiPSysEmitterCtlr and NiPSysModifierActiveCtlr tracks are sampled on the particle clock and stop or start emission at the authored keys
  - the emitter world follows its animated parent every frame, including path and visibility changes
  - the LoginBackground feather system 1364 emits only between the authored visibility keys and stops new emission at 22.5 s
  - the sky/backdrop emitters 1908 and 1976 use the current parent world and active state; their live particles are not emitted at a stale origin
  - no manual hide, manual placement or per-scene override is added
  - tools/verify is green
---

# NIF-P3.9 Particle emitter lifecycle and parent transforms

## Context

The feather system is block 1364 under `Dummy04` 1357 and
`SuperSpray03-Emitter` 1362:

- `Dummy04` has a path transform controller 1358, active from 22.0 s to 23.0 s.
- `NiPSysEmitterCtlr` 1365 has visibility interpolator 1368 with keys
  `0.000=0`, `22.333=1`, `22.500=0`, `63.333=0`.
- Birth rate 1367 is 90, emitter life 1.0 s, speed 60, texture
  `feather.dds` (1371), alpha property 1373.
- The runtime currently updates `cloud.world` from the node animation, but it
  does not prove that the emitter stops at the authored visibility key or that
  a world-space particle is born at the current parent position.

The user observes feathers still emitting at one spot after the bird has left.
The fix must use the authored controller/parent state, not a manual hide.

The sky/backdrop systems 1908 (`PArray01-Emitter` 1906) and 1976 (`Helix04`
1926) have the same class of question: emitter transform, active state and
birth rate must follow the authored parent.

## Scope

- Apply `NiPSysEmitterCtlr` visibility and `NiPSysModifierActiveCtlr` state on
  the particle clock, including start/stop/frequency/phase.
- Recompute the emitter world from the animated parent every frame. For
  world-space systems, new particles are born at the current world position;
  existing world-space particles keep their world position.
- Inherit the owning node's effective visibility/active state where the
  authored NIF says so; a hidden bird must not keep spawning feathers.
- Trace the feather system at 22.0, 22.4, 22.6 and 23.0 s: no new particles
  after 22.5, existing particles finish their authored life.
- Trace the sky/backdrop systems 1908 and 1976 and verify their live-particle
  origin and active window.
- Add the traces to the particle reference/golden data; no manual placement.

## Acceptance

- The feather trace shows emission only inside the authored visibility window
  and no new particle after 22.5 s.
- Existing feathers finish their 1 s life instead of disappearing instantly.
- The sky/backdrop systems emit from the current parent world and are not
  frozen at their initial origin.
- No manual hide, manual position or per-scene override is added.
- `tools/verify` is green.

## Out of scope

- Update order and bounds (NIF-P3.6).
- Collision and rolling (NIF-P3.7).
- Mesh alpha (NIF-P3.8).
- Visual sign-off (NIF-P3.5, user-owned).

## Result (2026-12-05)

- `BoolTrack::active_fraction(start, end)` integrates the authored step keys
  over one step, including loop wrap and clamp. Emission samples the birth
  curve at the step midpoint and adds `birth_rate * active_fraction * dt`.
  The accumulator accepts `1.0 - 1e-4` so a two-frame 30 Hz window is not lost
  to one float ULP.
- Natural death respawns only while the emitter is active; outside the authored
  window the particle finishes its life and is removed. The menu path despawns
  the entity. `die_on_collide` follows the same active gate.
- `ParticleSim::set_world` and the menu update the emitter world from the
  animated parent every frame. `emitter_lifecycle_follows_the_authored_parent_world`
  traces feather 1364 at 22.4/22.5/22.6/23.0 s: emitted 6/15/15/15, so no new
  particle after 22.5; live particles finish their 1 s life. It also traces
  1976 and 1908 and asserts the 1976 parent world moved.
- `two_frame_birth_window_spawns_one_particle` and
  `bool_track_integrates_sub_frame_visibility_windows` cover the exact
  sub-frame behaviour. The PrdctSucc golden trace gained the authored third
  particle and was regenerated.
- `tools/verify` green.
