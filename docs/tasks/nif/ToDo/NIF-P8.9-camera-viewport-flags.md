---
id: NIF-P8.9
title: Camera viewport and flags
category: nif
status: todo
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

The corpus has 56 `NiCamera` blocks. `SceneCamera` stores the frustum,
orthographic flag and flags, but the viewport, `lod_adjust`, scene reference,
screen polygons and screen textures are ignored. Gamebryo's viewport is a
unit-square rect.

## Scope

- Store and apply the authored viewport, flags, `lod_adjust`, scene reference
  and screen polygons.
- Map the viewport to Bevy `Camera.viewport`; apply flags/orthographic and
  `lod_adjust` to camera projection and LOD selection.
- Test a synthetic camera with a non-default viewport and a real preview
  camera fixture; update the manifest.

## Acceptance

- A non-default viewport changes the rendered rect.
- Flags, orthographic mode, `lod_adjust` and the scene reference have typed
  consumers.
- A synthetic and a real camera fixture pass.
- `NiCamera` is full in the manifest and the audit is regenerated.

## Out of scope

UI layout and menu composition.
