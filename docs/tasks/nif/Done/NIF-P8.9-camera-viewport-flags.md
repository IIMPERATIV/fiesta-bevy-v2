---
id: NIF-P8.9
title: Camera viewport and flags
category: nif
status: done
priority: p6
depends_on: []
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-runtime/src/scene_camera.rs
  - game/src/menu/scene.rs
acceptance:
  - the authored NiCamera viewport maps to a Bevy camera viewport
  - camera flags, orthographic mode, lod_adjust and scene reference have typed consumers
  - a synthetic camera with a non-default viewport changes the render rect
  - a real preview camera is covered by a fixture
  - NiCamera moves to full
---

# NIF-P8.9 Camera viewport and flags

## Context

The corpus has 56 `NiCamera` blocks. `SceneCamera` stored the frustum and
orthographic flag, but the viewport, `lod_adjust`, scene reference and the
deprecated screen arrays were not carried into the runtime.

## Corpus scan

`cargo run -p nifaudit -- --corpus COMPACT <client> --corpus LEGACY <legacy>`
on 2026-12-04:

| Field | COMPACT | LEGACY |
|---|---:|---:|
| `camera.total` | 56 | 56 |
| `camera.viewport.0.000,1.000,1.000,0.000` | 56 | 56 |
| `camera.flags.0` | 56 | 56 |
| `camera.orthographic.0` | 56 | 56 |
| `camera.lod_adjust.1.000` | 56 | 56 |
| `camera.scene.none` | 56 | 56 |
| `camera.screen_polygons.0` | 56 | 56 |
| `camera.screen_textures.0` | 56 | 56 |

All authored cameras use the full viewport, zero flags, perspective
projection, `LODAdjust = 1` and no scene reference.

## Implementation

- `CameraFlags` types the obsolete `NiCamera.Camera Flags` field. No renderer
  bit is defined by `nif.xml`; the value is carried on `SceneCamera` and shown
  by the camera trace.
- `CameraViewport` stores the authored `left, right, top, bottom` unit rect.
  The default `0,1,1,0` maps to `None`, so Bevy follows window resizes.
  Non-default rects map to `bevy::camera::Viewport` in physical pixels with the
  bottom-left NIF origin converted to Bevy's top-left origin.
- `fit_background_fov` applies the viewport every frame and uses the viewport
  aspect for the authored 4:3 FOV policy.
- `SceneCamera::lod_distance` multiplies LOD distances by the authored
  `LODAdjust`; the menu's LOD selection uses it.
- `SceneCamera::contains_node` restricts visible parts to the authored
  `NiCamera.Scene` subtree; `None` keeps the whole NIF.
- The orthographic flag continues to select the orthographic projection branch.
- Screen polygons and screen textures are stored on `SceneCamera` for audit
  completeness. `nif.xml` marks both arrays deprecated and always empty on
  write; both corpora contain zero.

## Tests

- `default_viewport_is_the_full_render_target` checks the `None` mapping and
  the full physical rect.
- `non_default_viewport_changes_the_render_rect` maps
  `0.25, 0.75, 0.75, 0.25` to a `250, 200` top-left position and `500, 400`
  size on a 1000x800 target.
- `camera_flags_and_lod_adjust_are_typed` checks the flags newtype and the
  distance multiplier.
- `scene_reference_filters_to_the_authored_subtree` covers the parent-chain
  filter and the whole-NIF default.
- `compact_preview_camera_matches_the_authored_fields` reads
  `resmenu/account/LoginBackground.nif` and asserts the real preview camera's
  viewport, flags, `LODAdjust`, scene reference and empty screen arrays.

## Limits

- Bevy's orthographic projection cannot represent an asymmetric authored
  frustum offset. Both corpora are perspective, so no observed camera is
  affected.
- `Camera Flags` is documented as obsolete; no invented bit effect was added.
- Deprecated screen polygons/textures have no consumer because the format
  writes them as empty arrays.

## Manifest

`NiCamera` is `full | full | unit` in `crates/fiesta-nif/src/manifest.rs`.

