---
id: IMAGE-002
title: Texture filtering and mipmaps
category: nif
status: done
priority: p2
depends_on: []
evidence:
  - crates/fiesta-runtime/src/texture.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/map_detail.wesl
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-nif/src/blocks.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/generated/TEXTURE_AUDIT.md
  - docs/generated/IMAGE-002-account-clouds.png
  - docs/research/texture-reference.md
  - docs/tasks/nif/Done/IMAGE-001-texture-runtime-audit.md
  - tools/verify
acceptance:
  - NiTexturingProperty TexFilterMode is carried through TextureRef and applied to the Bevy sampler
  - regular textures never fall back silently to Bevy's nearest default; the authored mag/min/mipmap filters are mapped
  - embedded NiPixelData uses its authored mip chain; external textures get a mip chain or a documented filter fallback
  - tests cover filter modes 0..6, clamp modes and a real cloud/foliage texture
  - a fixed-scene capture shows smooth clouds and foliage comparable to the original
  - no per-asset, per-NIF or per-screen filter override is added
  - tools/verify is green
---

# IMAGE-002 Texture filtering and mipmaps

## Context

The account clouds and foliage look pixelated in the Rust build while the
original client is smooth. This is a texture sampling problem, not a mesh or
lighting problem.

The current path drops the authored filter mode:

- `fiesta_nif::TexDesc` carries `filter_mode`, but `texture_from_desc` stores
  only `clamp_mode` in `TextureRef`.
- `apply_sampler` sets only `address_mode_u/v/w`; it leaves
  `mag_filter`/`min_filter`/`mipmap_filter` at `ImageSamplerDescriptor::default`.
- Bevy's `ImageFilterMode::default()` is `Nearest` (the enum doc says it
  produces a pixelated magnified texture).
- `apply_effect_sampler` already maps Gamebryo `TexFilterMode`, but regular
  `NiTexturingProperty` textures do not use it.
- `load_texture` uses `pixel_data.mipmaps.first()` only. Embedded textures
  carry a mip chain, but only level 0 reaches the image; external TGA/DDS
  images have no generated chain.

The original Gamebryo sampler uses bilinear/trilinear filtering. The current
nearest sampler is why the clouds look blocky.

## Scope

- Extend `TextureRef` to carry `filter_mode` alongside `clamp_mode` for both
  external and embedded textures.
- Factor the Gamebryo `TexFilterMode` mapping into one shared function and use
  it for regular textures and texture effects:
  - 0/3 nearest
  - 1/5 bilinear with nearest mips
  - 2 trilinear
  - 4 nearest magnification with linear mips
  - 6 anisotropic, capped at 8
  - unknown mode: documented fallback, not silent nearest
- Upload the authored `NiPixelData` mip chain when present. For external
  textures, generate a mip chain or mark the min/mipmap filter fallback while
  keeping linear magnification.
- Keep `clamp_mode` handling unchanged.
- Add tests for filter modes 0..6, clamp modes and a real embedded cloud
  texture. Add a fixed-scene capture of the account clouds/foliage.
- Record the result in `IMAGE-001` and the NIF audit note if the texture
  consumer status changes.

## Acceptance

- The cloud/foliage capture is smooth, with no nearest-neighbour blocks.
- The authored filter mode is visible in a sampler trace.
- Embedded mips are used; external textures have a mip/filter fallback with a
  reason if generation is not possible.
- No per-asset filter override.
- `tools/verify` is green.

## Out of scope

- Palette and cube-map decode (`IMAGE-001`).
- Texture effects (`NIF-P9.4`).
- General material or lighting changes.

## Result (2026-12-05)

- `TextureRef` carries `filter_mode` for external and internal sources;
  `texture_ref_from_source` takes the descriptor mode for flip controllers.
- `sampler_filters` is the single Gamebryo mapping: 0/3 nearest, 1/5 bilinear
  with nearest mips, 2 trilinear, 4 nearest magnification with linear mips,
  6 anisotropic capped at 8. Unknown modes fall back to trilinear, never to
  Bevy's nearest descriptor.
- `apply_sampler` sets address modes and all filter fields; regular textures
  and texture effects use the same mapping.
- Embedded `NiPixelData` decodes every authored mip. DXT1 uses
  `fiesta_image`; DXT3/DXT5 decode each mip through a single-mip DDS wrapper.
  A corrupt tail mip truncates the chain; a corrupt base mip is `None`.
- External textures get a deterministic box-filtered mip chain. RGB is
  alpha-weighted; averaging is in stored sRGB space (documented assumption).
- Tests cover filter modes 0..6, unknown fallback, clamp modes 0..3, a
  synthetic embedded chain, a generated external chain, the descriptor
  carrier, and the real embedded `opening_sky00.tga` (format 1, 512x512,
  10 mips, linear sampling).
- Fixed capture: `MENU_SCENE_TIME=10.0 MENU_PARTICLE_TIME=10.0`,
  `--capture-frame 120`, `--window 1280x720` ->
  `docs/generated/IMAGE-002-account-clouds.png`. Clouds and foliage are
  smooth, no nearest blocks.
- `tools/verify` green.
