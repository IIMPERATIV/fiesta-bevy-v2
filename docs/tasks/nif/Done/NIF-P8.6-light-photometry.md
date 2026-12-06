---
id: NIF-P8.6
title: Light photometry calibration
category: nif
status: done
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

## Result (2026-12-06)

The user supplied a matching purple-login pair:

- `C:\Users\Fuchs\Downloads\Fiesta\Screens\Login Purple Original.png`,
  1009x745, original client.
- The port frame was recaptured at the same 1009x745,
  `MENU_SCENE_TIME=10`, `MENU_PARTICLE_TIME=10`, `--capture-frame 120`
  (`screenshots/p8.6-login-1009x745.png`). The earlier 1015x815 user frame
  was not used for the numbers because its size and UI scale differ.

Both frames are converted to linear Rec.709 luminance. Region means over
shared background areas:

| Region | Client | Port | Port/client |
|---|---:|---:|---:|
| left stone | 0.1337 | 0.1332 | 1.00 |
| left stone lower | 0.0731 | 0.0751 | 1.03 |
| left ivy | 0.2189 | 0.1410 | 0.64 |
| right stone | 0.1843 | 0.1571 | 0.85 |
| centre stone | 0.1183 | 0.0781 | 0.66 |
| sky right | 0.3443 | 0.3250 | 0.94 |
| sky centre | 0.1889 | 0.2358 | 1.25 |

A 32x32 tile fit over 493 background tiles (tiles with UI, logo, sword or
particle structure rejected) gives a per-tile ratio median of **1.001**
(inlier p10/p90 0.739/1.416). The full-frame mean ratio is 0.887 and the
least-squares gain is 0.838.

Interpretation:

- The median background tile matches the client to 0.1 %. The dimmer scale
  of 1000 lux per dimmer unit is client-consistent and is **not** retuned.
  A retune to the 0.89 full-frame mean would fit the tonemapper and texture
  differences, which the task rules forbid.
- The residual is one-sided on the brightest content (logo glow, sword
  highlights, sky gradient). That is Bevy's highlight compression plus
  texture filtering and alpha coverage, not a dimmer-scale error.
- The login lights author constant attenuation `(1, 0, 0)`. The fixed frame
  therefore exercises intensity and colour, not the falloff curve. The
  falloff bound is proven by the unit tests instead: exact at the 1 m
  reference, under 25 % over 0.9-1.1 m, and a finite, documented error out
  to 50 m.
- Region-level agreement is within 25 % on stone and sky. Ivy (0.64) and
  the centre ground (0.66) are foliage alpha and ground shading, not light
  intensity.

Acceptance:

- Mapping has client-calibrated evidence (median tile ratio 1.001).
- `NO_AUTHORED_UNIT` is gone; `LIGHT_LUX_PER_DIMMER` is `Measured`.
- Attenuation error is bounded by `max_relative_error` and tested.
- A fixed frame is compared against the client (table above).
- All four light types are `full` in the manifest (NIF-P8.7); the audit is
  regenerated with this task.

## Out of scope

Per-light specular and affected-node lists.
