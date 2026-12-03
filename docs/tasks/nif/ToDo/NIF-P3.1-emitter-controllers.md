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

## Implementation

- `fiesta-nif` keeps the concrete controller type in `PSysCtlrKind` instead of
  collapsing every variant to `NiPSysEmitterCtlr`. `Block::type_name` now
  reports the authored type, so the audit no longer records false aliases.
- `nif_particles::particle_recipe` resolves controllers by target system and
  `modifier_name`, matching the emitter or gravity modifier.
- `NiPSysEmitterCtlr.interpolator` is a full `FloatTrack`, sampled with the
  authored key mode and controller cycle flags.
- `visibility_interpolator` becomes a `BoolTrack`; `NiPSysModifierActiveCtlr`
  on the emitter or gravity modifier becomes a second `BoolTrack`. Both gate
  emission/gravity at the particle clock.
- Speed, initial radius, life span, declination variation, planar-angle
  variation and gravity strength controllers become `FloatTrack`s and override
  the static emitter/gravity values per frame.
- The game cloud evaluates those tracks at `particle_time` and uses the
  resulting emitter parameters for new particles and respawns.

## Verification

- `synthetic_emitter_controller_samples_the_full_birth_curve` builds a NIF with
  a two-key birth curve, a speed curve, visibility, life span, gravity strength
  and emitter/gravity active tracks, then checks each sampled value.
- `real_emitter_parameter_controllers_update_the_recipe` reads
  `SuccubusHeal_ground.nif` when `FIESTA_CLIENT_DIR` is set and checks the
  birth, speed, radius, declination and visibility curves at 1.15 s.
- Existing login-background colour and out-of-range tests stay green.
- `tools/verify` is the acceptance gate.

## Out of scope

Mesh emitters and volume emitters. They are NIF-P3.2.
