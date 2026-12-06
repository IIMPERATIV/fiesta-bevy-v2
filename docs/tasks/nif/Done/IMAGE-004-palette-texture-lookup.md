---
id: IMAGE-004
title: Palette texture lookup
category: nif
status: done
priority: p3
depends_on: [IMAGE-001]
evidence:
  - crates/fiesta-nif/src/blocks.rs
  - crates/fiesta-runtime/src/texture.rs
  - docs/generated/TEXTURE_AUDIT.md
  - docs/research/texture-reference.md
acceptance:
  - `NiPixelData.palette` is resolved through `NiPalette` and applied to indexed pixels
  - indexed 8-bit and 24/32-bit palette entries produce RGBA output
  - a real corpus palette texture is decoded and checked against its palette
  - palette absence or an invalid index is a typed error or a marked fallback, not a panic
  - tools/verify is green
---

# IMAGE-004 Palette texture lookup

## Context

The corpus contains 13 `NiPalette` blocks and 13 embedded `NiPixelData`
palette references in each corpus. The parser stores the palette block ref,
but `texture::pixel_data_to_image` never applies a lookup; indexed formats
return `None` and the material falls back.

## Scope

- Read `NiPalette.palette` (`RGBA`/`RGB` entries) from the block table.
- Decode indexed pixel data to RGBA8 before uploading.
- Keep the existing uncompressed mask path for non-palette data.
- Add a synthetic palette test and a real corpus fixture.
- Record the palette coverage in `docs/generated/TEXTURE_AUDIT.md` and the
  NIF audit note.

## Out of scope

- PNG decode (`IMAGE-003`).
- Cube maps (`IMAGE-005`).
- Palette animation.

## Result (2026-12-06)

- `pixel_data_palette_rgba` resolves `NiPixelData.palette` through the block
  table and maps indexed 8-bit data to the authored RGBA entries. The path
  works per mip and per cube face through the shared base offset.
- `indexed_pixel_data_uses_the_authored_palette` covers a synthetic 2x1 image
  with two entries. `real_indexed_palette_texture_decodes` loads
  `resmap/field/Urg/filddoll.nif` (format 2, 8 bpp, 9 mips) and checks the
  first RGBA texel against its palette entry.
- A missing palette block or an out-of-range index returns `None`; no panic and
  no implicit colour fallback.
- The 13 `NiPalette` refs in each corpus are classified as consumed in
  `docs/generated/TEXTURE_AUDIT.md`.
- `tools/verify` green.
