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
  - crates/fiesta-runtime/src/nif_query.rs
  - crates/fiesta-runtime/src/scene_light.rs
  - crates/fiesta-runtime/src/scene_camera.rs
  - crates/fiesta-runtime/src/texture_effect.rs
  - game/src/menu/particles.rs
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
  pairs. Authored hidden parts are excluded by default: `AdlGuardNell`
  has 2 visible and 5 hidden parts (`Bone`, `Bone@#0`, `Bone@#1`,
  `Bone@#2`, `Biped Object`); `WindyWitch` has 9 visible and 9 hidden.
  The examples also skip non-default LOD levels; `NIF_KEEP_CULLED` is
  the debug escape hatch, matching the game scene. The Nell diff changes
  2.96 % of the frame, the WindyWitch diff 1.72 %; the body shadow is
  visible.
- `hidden_av_objects_keep_their_authored_flag` proves that
  `NiAVObject.flags` bit 0 becomes `CachedPart.culled` for the five
  auxiliary parts and stays clear on the visible body. The test also
  covers inherited hidden state: a visible child under a hidden parent is
  culled through the parent graph.
- Hidden state is now resolved generically for every AV-object type:
  `nif_query::effective_hidden` walks the node graph and `av_object`
  covers nodes, meshes, particle systems, lights, cameras, portals and
  texture effects. Mesh parts and particle clouds use it for
  `Visibility::Hidden`; hidden lights, cameras and texture effects are
  skipped instead of entering the scene. No NIF asset was edited; the
  authored `0x0001` flags stay as NifSkope shows them.
- The hidden flag is not a permanent cull: `NiVisController` tracks can
  re-enable an authored-hidden geometry or particle system. The menu
  scene now uses `NodeAnimation.visible()` per geometry (not
  `!part.culled`) and the particle drive applies the same effective
  visibility per cloud. Geometry, lights, cameras and texture effects
  are leaves in the visibility graph, so controller keys and ancestor
  propagation reach them. `real_hidden_target_vis_controller_shows_the_child_geometry`
  uses `reseffect/Flourish.nif`: hidden node `Plane01` (flags `0x0017`)
  has a `NiVisController` that is off until 0.433 s and on from 0.467 s;
  the child Plane geometry starts hidden and is shown at the visible
  key. A synthetic test also models the hidden sword slash.
- The current menu lights still keep `shadow_maps_enabled: false` as a
  deliberate menu setting; the generic material/shadow path is proven by
  the example, not by a per-character branch.
- `tools/verify` is green.
