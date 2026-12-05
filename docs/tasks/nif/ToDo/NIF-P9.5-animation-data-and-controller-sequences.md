---
id: NIF-P9.5
title: Animation data and controller sequences
category: nif
status: todo
priority: p2
depends_on: [NIF-P9.0]
evidence:
  - crates/fiesta-runtime/src/map_animation.rs
  - crates/fiesta-runtime/src/scene_graph.rs
  - crates/fiesta-runtime/src/bspline.rs
  - crates/fiesta-runtime/src/path.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
acceptance:
  - NiFloatData and NiPosData consumers use the authored key mode and tangents for path and look-at sampling, not only linear
  - NiControllerManager applies authored multi-sequence priority, accumulation roots and weight blending
  - NiControllerSequence and NiStringPalette resolve controlled blocks and names without a scene-specific table
  - NiDefaultAVObjectPalette resolves manager palettes before the scene-graph name fallback
  - NiBoolTimelineInterpolator and NiTextKeyExtraData expose timeline/event semantics; text events reach a typed consumer or a documented no-op
  - deterministic traces cover each family; tools/verify is green
---

# NIF-P9.5 Animation data and controller sequences

## Context

The animation gaps are all shared semantics:

- `NiFloatData` 43,259 instances and `NiPosData` 4,808: `FloatTrack` and
  `Point3Track` preserve authored key modes/tangents for material colour, but
  path and look-at consumers still sample linearly.
- `NiControllerManager` 5, `NiControllerSequence` 60,
  `NiStringPalette` 60, `NiDefaultAVObjectPalette` 5: one authored clip per
  manager is selected; multi-sequence priority/accumulation and palette
  resolution are partial.
- `NiBoolTimelineInterpolator` 3,034: treated as ordinary boolean keys;
  timeline semantics are missing.
- `NiTextKeyExtraData` 851: keys fire at authored times, but no gameplay event
  consumer is wired.

These types are shared by maps, effects, menus and characters. A per-NIF
animation fix would be the wrong layer.

## Scope

- Unify float/point sampling so every consumer (path, look-at, material,
  particle controller) uses the authored key mode and tangents.
- Apply controller-manager multi-sequence priority and accumulation; keep one
  clip per manager only where the authored data says so.
- Resolve sequence and palette names from the authored palette before falling
  back to scene-graph names.
- Implement `NiBoolTimelineInterpolator` semantics or document the exact
  missing timeline rule.
- Route `NiTextKeyExtraData` events to a typed event stream; no gameplay
  consumer is required, but no silent loss.
- Add deterministic traces for path/look-at, manager sequences, palette
  resolution, timeline and text keys.

## Acceptance

- Path/look-at sampling matches the authored key mode in a trace.
- Multi-sequence tests cover priority, weight and accumulation.
- Palette resolution uses authored names first.
- Timeline/text-key behavior is typed and traced, not silently degraded.
- The audit moves the affected fields to `full` or names the remaining gap.
- `tools/verify` is green.

## Out of scope

- New gameplay event handling beyond the typed stream.
- Particle controller semantics already covered by P3.6 to P3.10.
- BSpline/path decoding itself; this task is consumer behavior.
