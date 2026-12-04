---
id: NIF-P8.3
title: Opaque shader and toon extra data
category: nif
status: todo
priority: p6
depends_on: [NIF-P6]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/research/binary-evidence.md
  - crates/fiesta-nif/src/blocks.rs
acceptance:
  - the 61-byte NPTR_ISShader_v2 payload has a typed decode or a proven negative result
  - NsPgToonExtraData is classified as a zero-length marker or decoded
  - every authored field is consumed or proven redundant with material/texture data
  - the three authored fixtures parse and render without a regression
  - both types move to full or partial with an explicit reason
---

# NIF-P8.3 Opaque shader and toon extra data

## Context

`NPTR_ISShader_v2` (19 blocks, 61 bytes each) and `NsPgToonExtraData` (19
blocks, zero bytes) occur together in three COMPACT files, attached as shape
properties next to `NiMaterialProperty` and `NiTexturingProperty`.

## Scope

- Decode the shader payload from the corpus and Gamebryo/Fiesta evidence.
- Determine whether it selects a shader or carries parameters already present
  in material, texture or render-state blocks.
- Add typed blocks only for fields that are proven.
- Consume the fields through `MapMaterial`/`MapDetailParams`, or classify the
  block as metadata with a test proving no visible effect.
- Use the three real fixtures and a synthetic block; update both manifest
  entries.

## Acceptance

- The 61-byte payload has a documented layout or a conclusive negative result.
- The zero-length marker is classified explicitly.
- Every authored field is consumed or proven redundant.
- The real fixtures render without a regression.
- Both manifest entries are updated and the audit is regenerated.

## Out of scope

A general custom shader language or new shader compilation.
