---
id: NIF-P8.6
title: Light photometry calibration
category: nif
status: todo
priority: p6
depends_on: [NIF-P5]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/Done/NIF-P5-lights.md
  - crates/fiesta-runtime/src/scene_light.rs
acceptance:
  - the dimmer-to-renderer intensity mapping has measured or client-calibrated evidence
  - the marked NO_AUTHORED_UNIT fallback is removed
  - point/spot attenuation is evaluated against the authored curve with a documented error bound
  - a fixed login/map frame is compared against the client
  - the four light types move to full
---

# NIF-P8.6 Light photometry calibration

## Context

`scene_light::LIGHT_LUX_PER_DIMMER` is a marked `NO_AUTHORED_UNIT` fallback of
1000.0. Bevy points use inverse-square falloff inside a range, so the authored
constant/linear/quadratic attenuation curve remains approximate.

## Scope

- Establish the client dimmer scale from binary evidence or a calibrated
  fixed-frame comparison.
- Replace the lux fallback with the measured/calibrated mapping.
- Implement the authored attenuation curve in the custom shader path, or
  document a measured error bound and remove the open visual signoff.
- Test the mapping and attenuation at multiple distances; update the manifest
  notes for ambient, directional, point and spot.

## Acceptance

- The mapping has a measured or client-calibrated source.
- The `NO_AUTHORED_UNIT` fallback is gone.
- The attenuation error is bounded and tested.
- A fixed frame is compared against the client.
- All four light types are full in the manifest and the audit is regenerated.

## Out of scope

Per-light specular and affected-node lists.
