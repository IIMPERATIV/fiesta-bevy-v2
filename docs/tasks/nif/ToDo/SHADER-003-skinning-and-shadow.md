---
id: SHADER-003
title: Skinning and shadow shader
category: nif
status: todo
priority: p3
depends_on: [SHADER-001, NIF-P9.6]
evidence:
  - crates/fiesta-runtime/src/skin.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/render_state.rs
acceptance:
  - Skinning.fx and FxSkinning_Shadow.fx semantics are implemented in a WGSL material path
  - skinned vertices use the same bone weights as the runtime skin path; no duplicate skinning math
  - shadow rendering uses the authored render state and does not force a per-character shader
  - a fixed-scene capture and a skin trace cover a skinned character and its shadow
  - no per-character or per-NIF shader branch is added
  - tools/verify is green
---

# SHADER-003 Skinning and shadow shader

## Context

The client's `Skinning.fx` and `FxSkinning_Shadow.fx` handle skinned meshes and
their shadow pass. Bevy already skins vertices through `scene_build`/`skin`;
the shader must consume that result, not implement a second skinning path.

The original files are D3D9 Effects and cannot be loaded by Bevy. The port must
reproduce the visible skinning and shadow behaviour in WGSL.

## Scope

- Use the existing `SkinPart`/bone-weight output as the vertex input.
- Implement the material path for skinned meshes and the shadow pass.
- Apply the authored alpha/render state to the shadow material.
- Add a trace: bone weights, partition, skinned position and shadow state for a
  real character.
- Add a fixed-scene capture with a skinned character and its shadow.
- No per-character shader branch; the path is generic for all skinned NIFs.

## Acceptance

- The skinned character and shadow render correctly in a fixed-scene capture.
- The skin trace matches the runtime skinning path.
- No duplicate or divergent skinning math.
- No per-character shader.
- `tools/verify` is green.

## Out of scope

- Skin partition implementation (NIF-P9.6).
- Terrain, toon/line, glass and post-process shaders.
