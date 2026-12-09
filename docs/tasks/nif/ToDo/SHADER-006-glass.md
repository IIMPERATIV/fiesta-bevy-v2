---
id: SHADER-006
title: Glass shader
category: nif
status: blocked
priority: p3
depends_on: [SHADER-001, NIF-P9.1, NIF-P9.3, NIF-P9.4]
evidence:
  - crates/fiesta-runtime/src/texture_effect.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/texture.rs
  - crates/fiesta-runtime/src/render_state.rs
acceptance:
  - Glass.hsl and Glass.NSB semantics are implemented as a WGSL transparent material
  - authored alpha, texture slots, environment/texture effect and render state feed the glass shader
  - glass does not fall back to opaque or a per-asset material
  - a fixed-scene capture and a material trace cover a glass object
  - no per-asset shader branch is added
  - tools/verify is green
---

# SHADER-006 Glass shader

## Context

`Glass.hsl`/`Glass.NSB` provide the client's glass effect. It combines
transparency, texture and environment/effect state. Bevy can reproduce it with
a transparent WGSL material and the authored render state.

The original shader files are local reference only; no HLSL or NSB is loaded.

## Scope

- Implement a transparent glass material in WGSL.
- Feed alpha, texture slots, environment/texture effect and render state from
  the authored NIF.
- Keep sorting/blend consistent with the render-state path.
- Add a material trace and a fixed-scene capture.
- No per-asset glass branch.

## Acceptance

- A glass object renders with the authored transparency and texture/effect
  state.
- The material trace matches the authored values.
- No opaque fallback and no per-asset branch.
- `tools/verify` is green.

## Out of scope

- New environment maps or texture decode (`IMAGE-001`).
- Toon/line, terrain, skinning and post-process.

## Blocker (2026-12-09)

The two authored Glass references (`resmap/field/UrgSwa01/UrgSwa_swamp.nif`
and `s_UrgSwa_swamp.nif`) use a `NiSourceCubeMap` for `EnvMap` (block 15,
empty file name) and a 2D `Rainbow.tga` for the rainbow map. Cube-map
sampling is not implemented: `texture.rs` notes that `NiSourceCubeMap`
parses but is not sampled, and IMAGE-001 is explicitly out of scope. A 2D
fallback would not reproduce the authored environment state, and the
glass acceptance requires the authored texture/effect state. The task
stays blocked until cube sampling exists or the scope is re-decided.
