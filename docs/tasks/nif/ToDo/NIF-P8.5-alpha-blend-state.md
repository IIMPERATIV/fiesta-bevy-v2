---
id: NIF-P8.5
title: Authored alpha blend state
category: nif
status: todo
priority: p6
depends_on: [NIF-P1.3]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-runtime/src/texture.rs
  - crates/fiesta-runtime/src/material.rs
acceptance:
  - all 12 NiAlphaProperty source/destination blend functions map to a Bevy blend state
  - all 8 alpha test functions map to an observable test/threshold
  - a synthetic property per mode asserts the resulting material state
  - a corpus scan reports zero authored alpha modes silently collapsed
  - NiAlphaProperty moves to full
---

# NIF-P8.5 Authored alpha blend state

## Context

There are 18,347 COMPACT / 17,776 LEGACY `NiAlphaProperty` blocks. The current
path collapses them to Opaque/Blend/Add/Mask; source/destination factors and
the authored test function are ignored.

## Scope

- Decode the authored flags into a typed alpha state: blend enable, source,
  destination, test enable, threshold and test function.
- Extend `MapMaterial`/`MapDetailParams` with a custom blend state and alpha
  test path.
- Map the Gamebryo `ALPHA_*` and `TEST_*` enums to Bevy `BlendState` and
  shader compare modes; keep a typed unsupported path for combinations the
  renderer cannot express.
- Test every authored enum and scan both corpora for unsupported values;
  update the manifest.

## Acceptance

- All 12 blend functions and 8 test functions have a typed mapping or an
  explicit unsupported reason.
- A synthetic property per mode produces the expected material state.
- The corpus scan reports no silently collapsed authored mode.
- `NiAlphaProperty` is full in the manifest and the audit is regenerated.

## Out of scope

Stencil state and texture-slot composition.
