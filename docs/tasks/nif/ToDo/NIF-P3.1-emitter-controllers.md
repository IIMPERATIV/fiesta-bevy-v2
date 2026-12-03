---
id: NIF-P3.1
title: Emitter controllers over time
category: nif
status: todo
priority: p3
depends_on: [NIF-P2.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - the full birth-rate curve is sampled, not just the first value
  - emitter parameter controllers are consumed
  - visibility interpolators are preserved
  - the controller manifests are updated
  - tools/verify is green
---

# NIF-P3.1 Emitter controllers over time

## Context

`NiPSysEmitterCtlr` reads one birth-rate value or key. The interpolation curve
and the visibility interpolator are ignored. The emitter parameter
controllers are parsed as float or bool data and never consumed.

## Evidence

- 8,940 COMPACT and 8,753 LEGACY emitter controllers.
- Speed 87 and 87, initial radius 202 and 202, life span 28 and 28,
  declination variation 3 and 3, planar angle variation 2 and 2.
- `NiPSysModifierActiveCtlr` 1,568 and 1,566, `NiPSysResetOnLoopCtlr` 47 and
  46, `NiPSysGravityStrengthCtlr` 249 and 249.

## Scope

- Sample the full birth-rate curve with the authored key mode.
- Consume the emitter parameter controllers that affect the existing box
  emitter.
- Preserve the visibility interpolator on the emitter controller.
- Keep the existing custom simulation, but feed it authored values instead of
  constants.

## Acceptance

- A synthetic emitter controller with two keys emits different rates at two
  times.
- Each consumed parameter controller has a unit test.
- `NiPSysEmitterCtlr` and the emitter parameter controllers are updated in the
  manifest.

## Out of scope

Mesh emitters and volume emitters. They are NIF-P3.2.
