---
id: IMAGE-003
title: PNG texture decode
category: nif
status: todo
priority: p3
depends_on: [IMAGE-001]
evidence:
  - Cargo.toml
  - crates/fiesta-runtime/src/texture.rs
  - docs/generated/TEXTURE_AUDIT.md
acceptance:
  - PNG files are decoded by `texture::load_image` and usable as StandardMaterial textures
  - the decoder feature is declared once in the workspace dependency, not per call site
  - a real corpus PNG is loaded in a test with dimensions and alpha preserved
  - a missing or corrupt PNG stays a typed `None`, never a panic
  - tools/verify is green
---

# IMAGE-003 PNG texture decode

## Context

The texture audit finds 2,068 PNG files in COMPACT and 1,855 in Legacy 2015.
The `image` crate is declared with `default-features = false` and only
`tga`, `dds` and `bmp` enabled, so `texture::load_image` returns `None` for a
PNG path. No `TexDesc` names a `.png` file explicitly, but
`resolve_texture_roots` still probes `.png` for extensionless names and the
UI/decor loaders call the same `load_image` function.

## Scope

- Enable the PNG decoder in the workspace `image` dependency.
- Keep the existing TGA/DDS/BMP behaviour and error handling.
- Add a corpus test that loads a real PNG and checks dimensions and alpha.
- Do not add a per-asset or per-screen branch.

## Out of scope

- Palette lookup (`IMAGE-004`).
- Cube maps (`IMAGE-005`).
- New texture slots (`NIF-P9.1`).
