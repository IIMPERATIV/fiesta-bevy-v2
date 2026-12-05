---
id: SHADER-002
title: Alpha and vertex-colour blend shader
category: nif
status: todo
priority: p2
depends_on: [SHADER-001, NIF-P9.1, NIF-P9.2]
evidence:
  - crates/fiesta-runtime/src/render_state.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/map_detail.wesl
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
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
