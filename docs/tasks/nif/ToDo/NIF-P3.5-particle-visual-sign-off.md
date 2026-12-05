---
id: NIF-P3.5
title: Particle visual sign-off
category: nif
status: todo
priority: p3
depends_on: [NIF-P3.4]
evidence:
  - docs/tasks/nif/ToDo/NIF-P3.4-particle-regression-matrix.md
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

## Out of scope

- Behavior fixes. They belong to `NIF-P3.4` or a new task.
- Other scenes that are not part of the particle reference set.
