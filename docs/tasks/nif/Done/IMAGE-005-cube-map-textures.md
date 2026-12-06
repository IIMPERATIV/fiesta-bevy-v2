---
id: IMAGE-005
title: Cube-map texture sampling
category: nif
status: done
priority: p3
depends_on: [IMAGE-001]
evidence:
  - crates/fiesta-nif/src/blocks.rs
  - crates/fiesta-runtime/src/texture.rs
  - crates/fiesta-runtime/src/texture_effect.rs
  - docs/generated/TEXTURE_AUDIT.md
  - docs/research/texture-reference.md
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

## Result (2026-12-06)

- `TextureRef::Cube` is the typed six-face carrier. `pixel_data_to_image`
  rejects any face count other than 1 or 6 and builds a six-layer cube view
  with all authored mips when it sees six faces.
- `load_cube_texture` applies the authored clamp/filter sampler and returns the
  cube image. `real_cube_map_uploads_all_six_faces_and_mips` loads
  `resmap/field/UrgSwa01/UrgSwa_swamp.nif` (DXT1, 512x512, 10 mips) and checks
  the cube view, six layers, full data length, distinct face data and linear
  sampler.
- 2D material slots keep face 0 as a marked fallback with
  `TEXTURE_CUBE_CONSUMER`; `load_texture` logs it. The texture-effect shader
  still lacks a cube sampler, so the consumer gap is explicit and covered by
  the existing `CG_SPECULAR_CUBE_MAP` unsupported test.
- `tools/verify` green.
