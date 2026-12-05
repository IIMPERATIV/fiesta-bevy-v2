---
id: NIF-P9.1
title: Texture slots and UV transforms
category: nif
status: todo
priority: p2
depends_on: [NIF-P9.0]
evidence:
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/texture.rs
  - crates/fiesta-runtime/src/map_animation.rs
  - crates/fiesta-runtime/src/material.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
acceptance:
  - NiTexturingProperty applies every authored texture slot, UV set and clamp/filter/transform mode that has a consumer
  - NiTextureTransformController applies slots 0..6, including shader-map targets and UV2 where the authored data uses them
  - UV2 and additional shader stages are either applied or recorded as a stable partial reason; no silent skip
  - a deterministic material/UV trace proves the authored slot and transform values reach the shader for a real NIF
  - no per-asset or per-scene texture override is added
  - tools/verify is green
---

# NIF-P9.1 Texture slots and UV transforms

## Context

`NiTexturingProperty` is the largest partial type: 64,189 instances across both
corpora. The audit note says base, dark, detail, gloss, glow, bump, decals 0..3
and shader slots 0..2 are consumed, but UV2, additional shader stages and exact
toon/bump semantics remain gaps.

`NiTextureTransformController` has 28,812 instances. Slots 0..6 compose onto
the authored per-slot transform; base uses `StandardMaterial.uv_transform`, the
other slots use `MapDetailParams.slot_uv`. Shader-map targets and UV2 remain
excluded.

This is a shared texturing path, not a per-scene fix. A NIF with these blocks
must render the authored slots and UV transforms, or report a precise partial
reason.

## Scope

- Finish the texturing-property composition:
  - all authored slots and their UV set selection
  - clamp, filter and transform method
  - decal and shader slots
  - toon/bump semantics where a consumer exists
- Finish `NiTextureTransformController`:
  - slots 0..6
  - shader-map targets
  - UV2 when the shader path can consume it
- Add a typed per-slot trace: slot index, texture, UV set, transform, clamp and
  filter as they reach the material.
- Add a real-NIF test or golden trace that covers base + at least one extra
  slot + one texture transform; use a synthetic NIF for the otherwise missing
  UV2/shader-map combination.
- Record any remaining shader-stage or UV2 gap in the audit with a stable
  reason; do not leave `partial` without a field list.

## Acceptance

- The per-slot trace matches the authored `NiTexturingProperty` and
  `NiTextureTransformController` values.
- UV2 and shader-map targets are either consumed or listed as a typed partial
  reason.
- A synthetic NIF with these blocks produces the expected material state.
- The audit moves the affected fields to `full` or names the remaining gap.
- No per-asset texture override is added.
- `tools/verify` is green.

## Out of scope

- `NiTextureEffect` (P9.4).
- Palette and cube-map decode (`IMAGE-001`).
- General material/light property work (P9.3).
