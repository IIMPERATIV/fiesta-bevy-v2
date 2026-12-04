---
id: NIF-P8.3
title: Opaque shader and toon extra data
category: nif
status: done
closed: 2026-12-04
priority: p6
depends_on: [NIF-P6]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/research/binary-evidence.md
  - crates/fiesta-nif/src/blocks.rs
  - crates/fiesta-runtime/src/nif_extras.rs
  - crates/fiesta-runtime/src/scene_build.rs
acceptance:
  - the 61-byte NPTR_ISShader_v2 payload has a typed decode for its two strings and 40-byte constant struct
  - NsPgToonExtraData is classified as a typed zero-length marker
  - the shader pair and marker set the material toon flag
  - the numeric shader constants are explicitly marked unsupported
  - the three authored fixtures parse and render without a regression
  - both types are updated in the manifest
---

# NIF-P8.3 Opaque shader and toon extra data

## Context

`NPTR_ISShader_v2` (19 blocks, 61 bytes each) and `NsPgToonExtraData` (19
blocks, zero bytes) occur together in three COMPACT files, attached as
extra-data blocks on shapes next to `NiMaterialProperty` and
`NiTexturingProperty`.

## Scope

- Decode the shader payload from the corpus and Gamebryo/Fiesta evidence.
- Determine whether it selects a shader or carries parameters already present
  in material, texture or render-state blocks.
- Add typed blocks only for fields that are proven.
- Consume the shader pair and marker as the material toon flag; keep the
  numeric constant struct typed and explicitly unsupported.
- Use the three real fixtures and a synthetic block; update both manifest
  entries.

## Acceptance

- The 61-byte payload has the measured two-string plus 40-byte constant layout.
- The zero-length marker is a typed block.
- The shader pair and marker set the material toon flag.
- The real fixtures parse and render without a regression.
- Both manifest entries are updated and the audit is regenerated.

## Progress

- `fiesta-nif::ShaderExtra` decodes the length-prefixed library/shader pair
  (`NPTR_IS` / `PTSEV2`) and the measured 40-byte constant struct with
  positional fields.
- `fiesta-nif::ToonExtra` replaces the zero-length opaque block.
- `nif_extras::shader_extra`, `has_toon_marker` and `is_toon_shader` read the
  extra-data references; `scene_build` sets the `MapDetailParams` toon flag.
- Real tests cover all 19 shader blocks and 19 toon markers in the three
  fixtures, plus the shape attachment and the material flag.
- The numeric shader constants remain explicit unsupported: their per-field
  client semantics are not proven and the client shader program is out of
  scope.

## Closed 2026-12-04

`NPTR_ISShader_v2` is a typed `partial` block: the library/shader pair and the
40-byte constant struct are decoded, and the pair sets the toon material flag.
`NsPgToonExtraData` is `full` as a zero-length marker. The real three fixtures
cover 19 shader blocks and 19 markers. `tools/verify` is green.

## Out of scope

A general custom shader language or new shader compilation.
