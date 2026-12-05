---
id: NIF-P9.4
title: Texture effects
category: nif
status: todo
priority: p3
depends_on: [NIF-P9.0]
evidence:
  - crates/fiesta-runtime/src/texture_effect.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/texture.rs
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
