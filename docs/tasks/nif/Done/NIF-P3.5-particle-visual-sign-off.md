---
id: NIF-P3.5
title: Particle visual sign-off
category: nif
status: done
priority: p3
depends_on: [NIF-P3.4]
evidence:
  - docs/tasks/nif/Done/NIF-P3.4-particle-regression-matrix.md
  - docs/tasks/nif/Done/NIF-P8.13-account-particle-system.md
acceptance:
  - a short client capture and a Rust capture at the same fixed times are compared
  - the comparison is recorded as visual sign-off, not behavior proof
  - any visible difference is traced back to a failed trace test or a new task
---

# NIF-P3.5 Particle visual sign-off

## Context

The trace matrix proves the behavior. This task checks the overall look
against the original client. A screenshot or a short video is the right tool
here, but only after the trace matrix is green. It is not a substitute for the
trace.

## Scope

- Capture the original 2015 client and the Rust port at the same fixed times.
- Use the account screen and at least one effect scene.
- Compare the overall particle look: density, colour, size, motion and timing.
- Record the captures and the differences.
- If a difference is visible, trace it back to a failed matrix row or create a
  new behavior task.

## Acceptance

- The captures and the comparison are recorded.
- The result is marked as visual sign-off, not as behavior proof.
- No constant is tuned to match a screenshot without a trace test or a marked
  fallback.

## Findings 2026-12-06

The user supplied a matching client/port pair for the purple login
(`Login Purple Original.png`, `Login Purple Bevy.png`). The overall look
matches, but three particle differences remain. They are filed as behavior
tasks, not fixed here:

- `NIF-P3.19`: the leaves race left to right and never touch the ground.
  The trace shows system 830 is world-space and carries `turbulence=1`
  with `GRAVITY_TURBULENCE_SCALE=500` as a per-axis acceleration, which
  dwarfs the 432 units/s² gravity.
- `NIF-P3.20`: the logo/backdrop sparks fade too fast. Systems 981 and
  1183-1309 emit at 15/s with life 1.0/0.5 s, and 1183-1309 carry
  `NiPSysGrowFade fade=0.333/0`; the fade time unit is unproven.
- `NIF-P3.21`: the yellow rising backdrop sparks are missing entirely.
  The emitter visibility windows are `[0=1, 1.0=0]` and `[0=1, 0.5=0]`;
  the port gates births on `active_fraction`, so a clamped window at
  scene time 10 s produces zero births.

The particle paths themselves match: the same emitters run, the leaves
follow the same authored trajectories, and the logo billboard faces the
camera. The remaining differences are motion, lifetime and visibility,
not the emitter set.

## Out of scope

- Behavior fixes. They belong to `NIF-P3.19` to `NIF-P3.21`.
- Other scenes that are not part of the particle reference set.
