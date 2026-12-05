---
id: NIF-P3.13
title: BillboardUp logo faces the camera
category: nif
status: done
priority: p2
depends_on: [NIF-P8.14]
evidence:
  - crates/fiesta-runtime/src/nif_query.rs
  - game/src/menu/scene.rs
  - docs/generated/IMAGE-002-account-clouds.png
acceptance:
  - mode 1 with a `billboardUp` user property faces the camera in both axes
  - the local +Z axis points at the camera and local +X stays horizontal
  - the logo is not mirrored by the `looking_at` -Z convention
  - a unit test covers the raised-camera case and plain rigid mode 1
  - the user-requested 25% size reduction is a marked visual fallback, not
    authored scale data
  - a fixed account capture matches the original front-facing logo
  - tools/verify is green
---

# NIF-P3.12 BillboardUp logo faces the camera

## Context

`LoginBackground.nif` stores the Fiesta logo under `NiBillboardNode` nodes
`logo01_ori` and `logo01`, both mode 1 with a `billboardUp` user property.
The runtime treated mode 1 as a yaw-only rotation around world Y. When the
login camera is above the logo, the quad stays vertical and is seen at an
angle, while the original client logo faces the camera in both axes.

## Fix

Mode 1 with `billboardUp` now builds the orientation directly from the
camera direction: local +Z points at the camera, local +X stays horizontal and
local +Y is the remaining up axis. `looking_at` is not used because it aims
local -Z and mirrored the logo texture. Plain mode 1 without the property
keeps the yaw-only rigid behaviour.

## Result (2026-12-05)

- `up_facing_rotation` implements the +Z camera-facing basis.
- `billboard_modes_cover_the_authored_set` checks the raised-camera case
  (local +Z dot camera direction > 0.999, local +X vertical component < 1e-5)
  and keeps the plain mode 1 yaw test.
- User visual request 2026-12-05: `LOGIN_LOGO_SCALE` is a
  `ValueSource::Fallback` with value 0.75 and reason `VISUAL_SIGNOFF_OPEN`.
  `billboard_scale` applies it to billboard entities whose authored node name
  contains `logo` and leaves every other billboard at 1.0; the helper is
  unit-tested.
- Fixed capture at `MENU_SCENE_TIME=10.0`, `MENU_PARTICLE_TIME=10.0`,
  `--capture-frame 120`, `--window 1280x720`:
  `docs/generated/IMAGE-002-account-clouds.png`. The logo is front-facing,
  upright, not mirrored and 25% smaller as requested.
- `tools/verify` green.
