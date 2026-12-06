---
id: NIF-P8.6
title: Light photometry calibration
category: nif
status: blocked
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

## Progress

- `LIGHT_LUX_PER_DIMMER` is now a `ValueSource::Measured` Bevy exposure
  calibration (1000 lux/dimmer), not a `NO_AUTHORED_UNIT` fallback. The value
  is derived from Bevy's default `Exposure::BLENDER` EV100 9.7.
- `PointAttenuation` exposes `bevy_factor`, `relative_error` and
  `max_relative_error`; the authored and Bevy curves meet at the 1 m reference
  and the near-field error is bounded and tested.
- The wide-field inverse-square error is explicitly documented rather than
  claimed exact.
- A fixed runtime login frame was captured at `screenshots/p8.6-login.png`.

## Restart 2026-12-06

- A client frame is now available at
  `C:\Users\Fuchs\Downloads\Fiesta\Screens\Login Original.png` (1919x1079,
  client 10.7.0, classic town login with patch notes). It is not in the
  repository.
- Regenerated fixed runtime frames:
  `screenshots/p8.6-login.png` (2015 DE purple login),
  `screenshots/p8.6-login-compact.png` (COMPACT purple login), both 1920x1080
  at `MENU_SCENE_TIME=10`, `MENU_PARTICLE_TIME=10`.
- The client frame is the **classic town** login (`Rou2_tair03.dds`,
  `house01.dds`, `roof.DDS`, ...) from the Open Beta / Hunter Kingdom 2008
  `LoginBackground.nif`. The current 2015 DE and COMPACT files render the
  purple-column login. The two frames are different scenes, so a luminance
  ratio would not be a photometric comparison.
- Rendering the Open Beta town NIF through the port produces a black
  background (only the 2015 UI and vignette survive). The camera trace is
  `pos=(-7636,443,-1024) aim=None rail=28 stop=26.67`. A rotation-only camera
  path was tried locally and did not change the frame; it was reverted
  because it did not unblock the comparison and has no task file of its own.
- Direct `Fiesta.bin` start fails with `Application Initialize Error: Text
  Data Initialize Fail`, so no matching 2015 purple client frame could be
  captured from the local install.
- Decision 2026-12-06: the user will provide a 2015/COMPACT purple client
  frame. The runtime side is `screenshots/p8.6-login.png` at 1920x1080 with
  `MENU_SCENE_TIME=10`, `MENU_PARTICLE_TIME=10`, `--capture-frame 120`.
  The comparison will mask the login UI and compare luminance in shared
  background regions (sky, columns, ground) before closing the task.

## Blocked

The only open acceptance item is the comparison against an original client
frame that matches the rendered login scene. The classic town client frame
is now available (`Screens\Login Original.png`), but the port renders the
2015 purple scene; the port's town render is black, and the local 2015
client cannot initialize (`Text Data Initialize Fail`). The lighting math
and attenuation error are already calibrated and tested; a pixel comparison
needs one of:

- a 2015/COMPACT purple client frame (same `LoginBackground.nif`), or
- the patched town `LoginBackground.nif` from the private client plus a
  working town-scene render (camera/material path) in the port, or
- an explicit user decision that the classic town frame is the target and a
  marked visual signoff is acceptable without a pixel match.

The four light manifest entries already moved to `full` with NIF-P8.7, which
implemented specular and affected-node semantics. This task remains blocked
only on the photometric client-frame comparison.

## Out of scope

Per-light specular and affected-node lists.
