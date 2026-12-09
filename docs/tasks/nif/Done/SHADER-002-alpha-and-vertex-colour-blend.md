---
id: SHADER-002
title: Alpha and vertex-colour blend shader
category: nif
status: done
priority: p2
depends_on: [SHADER-001, NIF-P9.1, NIF-P9.2]
evidence:
  - crates/fiesta-runtime/src/render_state.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/map_detail.wesl
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/examples/map_render_state.rs
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
  - docs/formats/shader-library.md
acceptance:
  - the AlphaTextureBlender and VCAIphaTextureBlender semantics are implemented in WGSL or the existing MapMaterial extension
  - alpha test, alpha blend, vertex colour and texture alpha reach the shader from the authored NIF properties
  - leaf and foliage particles no longer show opaque square borders
  - no per-asset, per-NIF or per-screen shader branch is added
  - a fixed-scene capture and a material-state trace cover the before/after case
  - tools/verify is green
---

# SHADER-002 Alpha and vertex-colour blend shader

## Context

`AlphaTextureBlender`, `AlphaTextureBlender11` and
`VCAIphaTextureBlender` are the client's alpha/vertex-colour blending family.
They matter for foliage, particles, decals and UI elements.

The port must not import the original `.NSB`/`.NSF`/`.fx` files. It must
reproduce the observable behaviour from the authored NIF properties and the
shader reference, using the existing `MapMaterial`/`map_detail.wesl` path.

The leaf-particle squares are a concrete repro: `NiAlphaProperty` 851 on the
leaf template uses an alpha test, but the current material path only knows
blend/opaque. `NIF-P3.8` fixes the data carrier; this task owns the shader
behaviour.

## Scope

- Implement alpha test, alpha blend and vertex-colour blending in the shared
  material path.
- Support the authored texture alpha and vertex colour modes.
- Use the original shader files only as behavioural reference; no code copy.
- Add a material-state trace: alpha mode, test function/threshold, blend
  factors, vertex colour mode.
- Add a fixed-scene capture of the leaf/foliage case.
- Ensure the same path serves particles, scene geometry and UI decals without
  per-screen branches.
- Add a typed fallback for an unsupported alpha function; do not silently
  switch to opaque.

## Acceptance

- Leaf particles render with the authored alpha, not opaque quads.
- A fixed-scene capture shows the corrected result.
- The material trace matches the authored alpha and vertex-colour state.
- No per-asset shader branch.
- `tools/verify` is green.

## Out of scope

- Skinning, terrain, toon/line, glass and post-process shaders.
- A general material rewrite outside alpha/vertex colour.

## Result (2026-12-09)

- `MapDetailParams` now carries `blend_mode` and the authored shader-map
  indices. `scene_build` reads the geometry shader name and the
  `Texture1Index`/`Texture2Index`/`AlphaBlendMapIndex`/`DetailIndex`
  `NiIntegerExtraData` values, and maps them to shader-map slots 0..2.
- `AlphaTextureBlender`/`AlphaTextureBlender11` use mode 1: mix
  `Texture1`/`Texture2` by `AlphaBlendMap` alpha. `VCAlphaTextureBlender`
  uses mode 2: mix by vertex-colour alpha and apply the authored detail
  map. Missing or out-of-range slots fall back to the standard path
  (typed fallback, no per-asset shader).
- `map_detail.wesl` implements both modes on the shared `MapMaterial` path.
  The standard detail/dark/shader-map stages are suppressed for the blend
  modes so they do not double-apply.
- `RenderState::trace` now records the authored alpha test function and
  reference, the blend source/destination factors and operation, and the
  explicit `alpha_blend_gap`; vertex mode/lighting was already present.
- Corpus checks: `BFGate01.nif` material carries mode 1
  (0/1/2); `SirenStatue.nif` carries mode 2 (0/1/2). The leaf alpha-test
  state (flags `0x1AEC`, threshold 150) traces as
  `alpha_test function=6 reference=0.588`.
- Fixed-scene captures (local, `screenshots/` is gitignored):
  `screenshots/shader-002/{bfgate,siren}_{before,after}120.png` and the
  amplified diffs. `SirenStatue` changes 118,305 px (12.84 %, mean |rgb|
  6.22, max 164); `BFGate01` changes 7,196 px (0.78 %, mean 0.41, max 158).
  The command is `map_render_state ... --disable-blend` for before and the
  same NIF without the flag for after. The existing
  `screenshots/p3.19-leaves-1009x745.png` remains the leaf/foliage alpha
  capture; the alpha test is also covered by the unit test.
- No per-asset, per-NIF or per-screen branch was added; `--disable-blend`
  exists only in the evidence example. `tools/verify` is green.
