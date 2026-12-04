---
id: NIF-P8.4
title: Blend interpolators
category: nif
status: done
closed: 2026-12-04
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

## Progress

- `fiesta-nif` decodes the full `NiBlendInterpolator` base (flags, array size,
  weight threshold, item list and single interpolator) and the concrete
  float, bool and 58-float accum-transform payloads.
- `map_animation` exposes normalized-weight filtering, weighted float/bool
  blends and transform blending, plus accumulation composition.
- Tests cover normalized float weights, threshold removal, only-highest,
  bool's 0.5 threshold, transform translation/rotation/scale blending and
  accumulation; each blended result differs from every single child.
- Real `Helga.nif` and `EglackMad.nif` fixtures cover the manager-controlled
  serialized form, where the child list is supplied by the controller manager.

## Closed 2026-12-04

All three blend types are `full` in the manifest. The base and concrete
payloads are decoded, normalized weighted blending and accumulation are
tested, and the real manager-controlled fixtures parse without a regression.
`tools/verify` is green.

## Out of scope

Controller-manager multi-sequence priority blending.
