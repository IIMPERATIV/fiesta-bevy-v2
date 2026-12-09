---
id: SHADER-003
title: Skinning and shadow shader
category: nif
status: done
priority: p3
depends_on: [SHADER-001, NIF-P9.6]
evidence:
  - crates/fiesta-runtime/src/skin.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/map_scene.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/render_state.rs
  - crates/fiesta-runtime/examples/skin_shadow.rs
  - docs/formats/shader-library.md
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

## Result (2026-12-09)

- The runtime has one skinning path: `SkinPart` built from
  `NiSkinPartition`/`NiSkinData`, applied by `skin_positions` in
  `map_scene.rs`/the menu scene. `MapMaterial`/`StandardMaterial` and
  Bevy's shadow pass consume that mesh. No WGSL bone matrix code and no
  second skinning implementation were added.
- The `Skinning.fx` material family maps to the existing `MapMaterial`
  slots: base, dark, detail, decal, gloss and reflection, with the
  authored render state. `FxSkinning_Shadow.fx` maps to Bevy's shadow
  pass with the same mesh and material alpha state. The `g_fSoftSkin`,
  `g_fHairSkin` and `g_fLambSkin` globals have no authored NIF link; the
  standard linear-blend skin path is the runtime default.
- The existing partition proof
  `real_character_partition_matches_the_global_skin_weights` (EglackMad)
  stays green: partition weights match the global `NiSkinData`, with no
  uncovered vertices.
- `NIF_TRACE_SKIN` on `AdlGuardNell.nif` reports two skinned shapes:
  941 and 397 partition vertices, **0 fallback vertices**, 44 and 22
  bones. `NIF_SKIN_CHECK` reports the bind identity for both.
- Added `crates/fiesta-runtime/examples/skin_shadow.rs`: it renders a
  skinned character over a ground plane with a shadow-casting point light
  and captures the same camera with `--no-shadows` for the before state.
  `screenshots/shader-003/` holds `AdlGuardNell` and `WindyWitch`
  pairs; the diffs change 2.71 % and 1.21 % of the frame. The shield and
  body shadow are visible in the captures.
- The current menu lights still keep `shadow_maps_enabled: false` as a
  deliberate menu setting; the generic material/shadow path is proven by
  the example, not by a per-character branch.
- `tools/verify` is green.
