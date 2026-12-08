---
id: NIF-P9.4
title: Texture effects
category: nif
status: done
priority: p3
depends_on: [NIF-P9.0]
evidence:
  - crates/fiesta-runtime/src/texture_effect.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/texture.rs
  - crates/fiesta-nif/src/manifest.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
acceptance:
  - NiTextureEffect applies the authored effect type, texture, sampler modes and projection for the supported sphere-map cases
  - projected light, shadow and fog types are either implemented or recorded as stable unsupported entries
  - non-empty affected-node lists are applied or documented; invalid 0x30000000 blocks are typed, not fatal
  - cube-map references are routed to the image/texture path and are not silently sampled as 2D
  - a deterministic texture-effect trace covers the supported and unsupported cases
  - tools/verify is green
---

# NIF-P9.4 Texture effects

## Context

`NiTextureEffect` has 6,266 instances and is partial. The audit note says:

- sphere-map environment effects, the authored sampler modes,
  world-parallel/perspective projection and the clipping plane are consumed
- projected light/shadow/fog types, cube maps, non-empty affected-node lists
  and the two invalid `0x30000000` blocks remain gaps

`NiPalette` and `NiSourceCubeMap` are handled by `IMAGE-001`, not this task.
This task covers the effect block and its routing, not the image decoder.

## Scope

- Add a typed texture-effect trace: effect type, texture, projection, sampler
  mode, clipping plane and affected-node mask.
- Apply the supported sphere-map/environment cases.
- For projected light/shadow/fog, either implement the effect or record a
  stable unsupported reason and ensure the scene still renders.
- Handle non-empty affected-node lists generically.
- Treat invalid `0x30000000` blocks as typed data, never a panic.
- Route cube-map references to `IMAGE-001`; do not sample them as 2D.
- Add a synthetic and a real-NIF case.

## Acceptance

- The effect trace matches the authored values.
- Every effect type is either applied or a documented unsupported case.
- Invalid blocks do not crash or silently disappear.
- Cube maps are routed, not mis-sampled.
- `tools/verify` is green.

## Out of scope

- Palette and cube-map decode (`IMAGE-001`).
- Texture slots and UV transforms (P9.1).
- General lighting (P9.3).

## Result (2026-12-08)

- `classify_texture_effect` is the single classifier: a supported effect is
  an environment map with world-parallel, world-perspective or sphere
  coordinate generation and an empty affected-node list. Everything else
  returns a stable reason.
- `texture_effect_trace` records coord gen, texture type, filter, clamp,
  clipping plane/enable, affected-node count, supported flag and reason for
  every `NiTextureEffect`; `NIF_TRACE_TEXTURE_EFFECTS=1` prints it. Invalid
  `0x30000000` coordinate generations are typed data, never a panic.
- Cube-map coordinate generation is classified as `IMAGE-001` and is never
  loaded through the 2D effect path; projected light/shadow/fog types and
  non-empty affected-node lists are named unsupported cases.
- `load_texture_effect` now uses the same classifier, so the applied path and
  the trace cannot disagree.
- Tests: a synthetic supported environment effect (including the traced
  plane/sampler values), the four unsupported classes, and a real map NIF
  (`resmap/field/Adl/adl_town.nif`) whose effects are all either supported
  with the environment-map contract or carry a non-empty reason.
- No per-asset effect override was added.
