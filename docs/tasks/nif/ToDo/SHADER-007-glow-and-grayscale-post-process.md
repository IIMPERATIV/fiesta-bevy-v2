---
id: SHADER-007
title: Glow and grayscale post-process
category: nif
status: todo
priority: p3
depends_on: [SHADER-001, NIF-P9.2]
evidence:
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/map_detail.wesl
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/render_state.rs
acceptance:
  - Grayscale, FxGlowScreenEffect and SpectralGlow are implemented as Bevy post-process passes or a documented missing capability
  - the post-process uses authored parameters/render state where available, not a fixed per-scene constant
  - the effect can be enabled/disabled per authored scene data, not per map name
  - a fixed-scene capture covers grayscale, glow and spectral glow
  - no per-map or per-screen post-process branch is added
  - tools/verify is green
---

# SHADER-007 Glow and grayscale post-process

## Context

`Grayscale.fx`, `FxGlowScreenEffect.fx` and `SpectralGlow.fx` are screen-space
effects. Bevy supports post-process pipelines, but the original D3D9 Effects
files cannot be loaded directly.

The runtime must expose a generic post-process path; the scene data selects the
effect and its parameters. A per-map `if` would recreate the single-NIF trap.

## Scope

- Implement grayscale, glow and spectral glow as Bevy post-process passes.
- Define the authored parameters and render state that drive them.
- Allow the scene to enable/disable the effect from data, not from a map name.
- Add a fixed-scene capture for each effect.
- Add a typed missing-capability entry if a pass cannot be reproduced.
- No per-map or per-screen post-process branch.

## Acceptance

- Grayscale, glow and spectral glow render in fixed-scene captures.
- The effect parameters come from authored data or a marked fallback.
- A scene can select the effect generically.
- No per-map branch.
- `tools/verify` is green.

## Out of scope

- New UI screens or map content.
- A full renderer rewrite beyond the post-process node.
- Alpha, skinning, terrain, toon/line and glass shaders.
