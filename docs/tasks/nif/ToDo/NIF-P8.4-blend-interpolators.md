---
id: NIF-P8.4
title: Blend interpolators
category: nif
status: todo
priority: p6
depends_on: [NIF-P2.3]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-nif/src/blocks.rs
  - crates/fiesta-runtime/src/map_animation.rs
acceptance:
  - NiBlendFloatInterpolator evaluates a normalized weighted blend
  - NiBlendBoolInterpolator applies the authored weight threshold
  - NiBlendAccumTransformInterpolator blends and accumulates transforms
  - synthetic tests differ from using any single child interpolator
  - all three types move to full
---

# NIF-P8.4 Blend interpolators

## Context

`NiBlendAccumTransformInterpolator` (2), `NiBlendBoolInterpolator` (1) and
`NiBlendFloatInterpolator` (1) are preserved as opaque bytes with no
interpolation.

## Scope

- Decode the `NiBlendInterpolator` base: array size, interp count, weights,
  priorities, ease spinner, weight threshold and only-highest-weight flag.
- Decode the concrete float, bool and accum-transform payloads.
- Evaluate normalized weights and time; integrate into the existing
  `map_animation`/`scene_graph` controller paths.
- Test weighted float, threshold bool and accum transform against hand
  computed values; update all three manifest entries.

## Acceptance

- A weighted float blend equals the hand-computed normalized result.
- The bool threshold selects the authored child.
- The accum transform applies the authored accumulation semantics.
- Tests prove a blended result differs from every single child.
- All three types are full in the manifest and the audit is regenerated.

## Out of scope

Controller-manager multi-sequence priority blending.
