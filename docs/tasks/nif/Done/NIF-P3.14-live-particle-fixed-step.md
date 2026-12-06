---
id: NIF-P3.14
title: Live particle fixed-step clock
category: nif
status: done
priority: p2
depends_on: [NIF-P3.6]
evidence:
  - game/src/menu/particles.rs
  - crates/fiesta-runtime/src/particle_sim.rs
  - crates/fiesta-runtime/src/nif_particles.rs
  - docs/research/particle-reference.md
acceptance:
  - the live menu particle simulation advances through a fixed-step accumulator, using 1/60 s or the authored NiPSysUpdateCtlr rate; it never receives the raw render delta
  - birth, RNG draw order, gravity, drag, collision and rolling produce the same state at the same elapsed time at 30, 60 and 144 FPS
  - the leaf system 830 speed and contact timing are stable across frame rates and match its fixed-seed trace
  - render interpolation changes only Transform, not simulation state
  - no per-scene branch is added; tools/verify is green
---

# NIF-P3.14 Live particle fixed-step clock

## Context

Every deterministic particle trace runs at a fixed 1/60 s step, but the live
account scene drives the same state with `time.delta_secs()` in
`game/src/menu/particles.rs::drive_particles`. Birth accumulation, random
draws, drag, gravity, collision and the leaf rolling coupling therefore change
with the render frame rate. The leaf system 830 is the measured victim: it has
gravity 270, a planar collider and a rolling coupling, so its contact speed is
not frame-rate independent.

## Scope

- Add a fixed-step accumulator to the live particle runtime. The step is
  1/60 s unless the authored `NiPSysUpdateCtlr` defines another cadence.
- Keep the simulation in `fiesta-runtime`; `game/` only supplies elapsed time
  and consumes the resulting transforms.
- Interpolate the rendered transform between simulation states. Do not feed the
  interpolation result back into birth, collision or RNG.
- Make the accumulator deterministic for a pinned `MENU_PARTICLE_TIME` capture.
- Add a test that steps the same recipe through 30, 60 and 144 FPS frame
  sequences and compares state at equal elapsed time.
- Add a capture/trace comparison for the LoginBackground leaf system 830.

## Acceptance

- No particle simulation call receives a variable render delta.
- Frame-rate changes do not change particle count, position, velocity or
  rolling speed at the same wall-clock time.
- The leaf trace and capture match.
- `tools/verify` is green.

## Out of scope

- New particle modifiers or block types.
- Render culling (`NIF-P3.6` bounds gap).
- Particle size semantics (`NIF-P3.15`).
- Pool activation seeding (`NIF-P3.16`).

## Result (2026-12-06)

- `particle_sim::FixedStepClock` accumulates the render delta. The live path
  advances 1/60 s steps and `step_cloud` receives only the fixed step; the
  render delta is never passed to the simulation. A hitch cap drops excess
  time instead of creating a catch-up spiral.
- `animate_clouds` keeps the pre-step state per particle and
  `interpolate_cloud` blends position, age, size, radius and angle into the
  `Transform` only. Pinned captures disable interpolation so the rendered
  transform equals the final simulation state.
- `fixed_step_clock_matches_across_render_rates` compares 30, 60 and 144 FPS
  with birth, RNG draws, drag, bomb, gravity and collision.
  `leaf_contact_speed_is_frame_rate_independent` pins the leaf system 830 to
  first contact at step 877 with `vz = 131.17` after the bounce and compares
  the full trace and contact count at 30, 60 and 144 FPS.
- `tools/verify` green.
