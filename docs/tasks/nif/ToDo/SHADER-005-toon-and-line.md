---
id: SHADER-005
title: Toon and line shader
category: nif
status: todo
priority: p3
depends_on: [SHADER-001, NIF-P9.2, NIF-P9.3]
evidence:
  - crates/fiesta-runtime/src/render_state.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/map_detail.wesl
  - crates/fiesta-runtime/src/scene_build.rs
acceptance:
  - NPAniToon, NPToon, NPLine, PgAniLine and PgLine semantics are implemented in WGSL or the MapMaterial extension
  - toon shading and line rendering use authored render state and vertex colour, not per-effect branches
  - animated toon/line cases use the existing animation tracks
  - a fixed-scene capture and a material trace cover one static and one animated case
  - no per-effect or per-character shader branch is added
  - tools/verify is green
---

# SHADER-005 Toon and line shader

## Context

The client's `NPAniToon`, `NPToon`, `NPLine`, `PgAniLine` and `PgLine` shaders
cover toon shading and outline/line rendering. They are used by characters,
effects and UI-like overlays.

Bevy can implement both with custom WGSL materials and the existing render-state
path. The original shader files are local reference only.

## Scope

- Implement toon shading and line rendering in the shared material path.
- Feed authored vertex colour, texture, alpha and render state into the shader.
- Keep animated cases on the existing animation tracks; do not add a second
  sampler.
- Add a material trace for a static and an animated case.
- Add fixed-scene captures.
- No per-effect, per-character or per-UI branch.

## Acceptance

- Static and animated toon/line cases render in the captures.
- The material trace matches the authored state.
- No duplicate animation sampling.
- No per-effect branch.
- `tools/verify` is green.

## Out of scope

- New character animation.
- Skinning, terrain, glass and post-process.
