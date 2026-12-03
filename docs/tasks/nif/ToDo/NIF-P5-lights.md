---
id: NIF-P5
title: Light units, attenuation and spot cones
category: nif
status: todo
priority: p5
depends_on: [NIF-P1.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - the dimmer-to-lux mapping has a measured source or a marked fallback
  - point attenuation constants are applied
  - spot inner angle and exponent are applied
  - the light manifests are updated
  - tools/verify is green
---

# NIF-P5 Light units, attenuation and spot cones

## Context

All four authored light types are spawned. Colour and dimmer are used, but the
dimmer has no measured photometric unit. Point attenuation and the spot inner
cone and exponent are ignored.

## Evidence

- `NiAmbientLight`: 72 COMPACT and 79 LEGACY.
- `NiDirectionalLight`: 250 and 266.
- `NiPointLight`: 53 and 53.
- `NiSpotLight`: 1 and 1.
- Current fallback: `1000.0` lux per dimmer, reason `NO_AUTHORED_UNIT`.

## Scope

- Find the client light-unit mapping from binary evidence, or keep the marked
  fallback and document why.
- Apply point attenuation constants.
- Apply the spot inner angle and exponent.
- Keep colour and dimmer behavior unchanged.

## Acceptance

- A synthetic light test maps each authored field.
- A scene capture compares the lit result against the client, or records the
  remaining gap as `VISUAL_SIGNOFF_OPEN`.
- The four light types are updated in the manifest.

## Implementation

`scene_light::PointAttenuation` consumes
`NiPointLight.constant_attenuation`, `linear_attenuation` and
`quadratic_attenuation`:

- `factor(d) = 1 / (c + l*d + q*d^2)` is the authored curve.
- `range()` solves the distance where the factor reaches one percent of the
  constant term. Pure constant attenuation has no finite cutoff, so it uses the
  marked `UNBOUNDED_LIGHT_RANGE = 1000.0` cap.
- `reference_scale()` matches the authored factor at one metre. Bevy points
  have inverse-square falloff inside `range`, so the curve away from one metre
  remains approximate.

`spot_inner_angle()` consumes the authored inner angle when the file carries
one. Fiesta 20.0.0.4 does not serialize it, so the exponent derives the inner
angle instead: exponent 1 keeps the whole cone, higher powers sharpen the core.
`cutoff_angle` maps to the Bevy outer angle, clamped below `PI/2` because Bevy
requires it.

The menu spawner passes `range`, `inner_angle` and `outer_angle` into the Bevy
`PointLight`/`SpotLight` components. Colour and dimmer intensity stay on the
existing path.

## Corpus scan

`cargo run -p nifaudit -- --corpus COMPACT <client> --find-lights
--report screenshots/lights-audit.md --json screenshots/lights-audit.json`

COMPACT counts:

| Field | Count | Disposition |
|---|---:|---|
| total lights | 376 | |
| ambient | 72 | colour/dimmer |
| directional | 250 | colour/dimmer |
| point | 53 | attenuation + range |
| spot | 1 | attenuation + cone |
| attenuation `(1,0,0)` | 54 | constant attenuation, no authored linear/quadratic falloff |
| dimmer `1.000` | 311 | `NO_AUTHORED_UNIT` fallback |
| dimmer `0.490` | 26 | `NO_AUTHORED_UNIT` fallback |
| dimmer `0.350` | 13 | `NO_AUTHORED_UNIT` fallback |
| dimmer `1.155` | 13 | `NO_AUTHORED_UNIT` fallback |
| dimmer `1.404` | 13 | `NO_AUTHORED_UNIT` fallback |
| spot cutoff `0.000` | 1 | outer angle 0.01, effectively a zero cone |
| spot exponent `1.000` | 1 | inner angle 0.0 |
| `switch_state = 1` | 376 | all enabled |
| `affected_nodes = 0` | 376 | all-scene lights |

The `(1,0,0)` attenuation means Gamebryo applies no distance falloff. Bevy
0.20 has no constant/linear attenuation curve, so the runtime uses the marked
range cap and inverse-square falloff. This is recorded as `VISUAL_SIGNOFF_OPEN`.

## Verification

Unit tests:

- `dimmer_to_lux_remains_a_marked_fallback` asserts the value and
  `NO_AUTHORED_UNIT` reason.
- `point_attenuation_maps_constant_linear_and_quadratic_terms` covers the
  three attenuation families, their ranges and reference scaling.
- `spot_inner_angle_uses_exponent_or_authored_inner` covers exponent 1 versus
  4, the authored-inner override and the outer-angle clamp.
- `authored_lights_are_read` still reads the COMPACT login scene as one
  ambient, one directional and one spot.

Scene capture: `screenshots/p5-menu.png` is the COMPACT login scene with the
new range/inner-angle mapping. It is visually unchanged because the login spot
is `(1,0,0)` with cutoff 0 and exponent 1. No original client frame is
available for a pixel comparison, so the remaining light-unit and falloff gap
is `VISUAL_SIGNOFF_OPEN`.

## Out of scope

Light animation tracks. They belong to the controller tasks.
