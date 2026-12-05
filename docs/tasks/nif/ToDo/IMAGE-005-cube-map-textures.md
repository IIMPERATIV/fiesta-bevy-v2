---
id: IMAGE-005
title: Cube-map texture sampling
category: nif
status: todo
priority: p3
depends_on: [IMAGE-001]
evidence:
  - crates/fiesta-nif/src/blocks.rs
  - crates/fiesta-runtime/src/texture.rs
  - docs/generated/TEXTURE_AUDIT.md
acceptance:
  - a six-face `NiSourceCubeMap` becomes a Bevy cube texture with all faces uploaded
  - the authored filter and clamp modes apply to the cube sampler
  - a real corpus cube map is loaded and sampled by the texture-effect or environment path
  - a non-six-face source stays a typed error, not a panic
  - tools/verify is green
---

# IMAGE-005 Cube-map texture sampling

## Context

`NiSourceCubeMap` is parsed through the `SourceTexture` path and the corpus
has two six-face sources. The runtime still treats them as 2D images: only the
first face reaches the material and the cube view is never created.

## Scope

- Add a typed cube-map carrier or extend `TextureRef` with a cube flag.
- Upload all six faces with `TextureDimension::Cube` and a cube texture view.
- Apply the authored filter/clamp sampler.
- Connect the authored consumer (texture effect or environment map) or record
  the consumer gap with a test.
- Add a real corpus fixture test.

## Out of scope

- PNG decode (`IMAGE-003`).
- Palette lookup (`IMAGE-004`).
- General material changes (`NIF-P9.3`).
