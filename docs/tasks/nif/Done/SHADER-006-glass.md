---
id: SHADER-006
title: Glass shader
category: nif
status: done
priority: p3
depends_on: [SHADER-001, NIF-P9.1, NIF-P9.3, NIF-P9.4]
evidence:
  - crates/fiesta-runtime/src/texture_effect.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/map_detail.wesl
  - crates/fiesta-runtime/src/texture.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/render_state.rs
  - crates/fiesta-runtime/examples/shader_showcase.rs
  - crates/fiesta-nif/src/manifest.rs
  - docs/formats/shader-library.md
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

## Result (2026-12-09)

- The authored `Glass`/`ComplexGlassT` shader name selects the glass path in
  `scene_build`. The shape's extra data supplies every constant:
  `EnvMapIndex`, `RainbowMapIndex`, `baseColor`, `ambient`,
  `refractionScale`, `reflectionScale`, `indexOfRefractionRatio`,
  `rainbowSpread` and `rainbowScale`. No value is a scene literal.
- The authored `NiSourceCubeMap` is decoded as a six-face Bevy cube view
  through `load_cube_texture` and bound as `MapDetail::env_cube_texture`;
  the 2D `Rainbow.tga` is bound as `rainbow_texture`. The existing 2D
  face-0 fallback remains a marked `TEXTURE_CUBE_CONSUMER` for non-glass
  slots.
- `map_detail.wesl` implements the ComplexGlassT model: reflection, Snell
  refraction, the rainbow strip, the authored scales and ambient. The
  authored `UrgSwa_swamp.nif` material has alpha 1.0 and no alpha property, so
  the authored blend state is opaque while the shader is a true glass model;
  there is no StandardMaterial/opaque fallback for the glass shader name.
- Fixed capture (local, `screenshots/` is gitignored):
  `screenshots/shader-006/glass120.png`. The trace reports the embedded
  six-face cube (512x512, 10 mips), the rainbow map, base
  `(0.341, 0.369, 0.031)` and scales `(0.000, 1.000, -200.000, 0.000)`.
- No per-asset shader branch was added; the path is keyed by the authored
  shader name and its extra-data indices.
- `tools/verify` is green.
