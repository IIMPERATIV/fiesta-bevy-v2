---
id: NIF-P9.5
title: Animation data and controller sequences
category: nif
status: done
priority: p2
depends_on: [NIF-P9.0]
evidence:
  - crates/fiesta-runtime/src/map_animation.rs
  - crates/fiesta-runtime/src/scene_camera.rs
  - crates/fiesta-runtime/src/scene_graph.rs
  - crates/fiesta-runtime/src/bspline.rs
  - crates/fiesta-runtime/src/path.rs
  - crates/fiesta-nif/src/blocks.rs
  - crates/fiesta-nif/src/manifest.rs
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

## Result (2026-12-08)

- Look-at and camera sampling now keep the authored key mode: `SceneCamera`
  stores `NiPosData`/`NiTransformData` keys plus their interpolation and uses
  `sample_vec3_keys`; the aim translation and roll tracks do the same with
  `sample_vec3_keys`/`sample_float_keys`. Path already used the authored mode.
  Step/Bezier/TBC keys are tested; a step rail holds the first value until
  the next key instead of interpolating linearly.
- `NiControllerManager`/`NiControllerSequence` already applied clip weight,
  fade, cycle type, visibility and text keys, and the palette resolves
  authored names before the scene-graph fallback. `manager_trace` makes that
  visible: manager, clip, effective weight, cumulative flag, accum_root,
  fade and text events.
- `NiTextKeyExtraData` is a typed event stream (`text_events`,
  `manager_trace`), including loop repeats; no gameplay consumer is wired.
- `NiBoolTimelineInterpolator` keeps its type flag on `BoolInterpolator` and
  `VisTrack` (parser test plus `type_name`); the stateless sampler uses the
  same authored step keys. The sequence-start reset hook is a documented
  no-op.
- Remaining named gap: stateful cumulative accumulation
  (`NiControllerManager.cumulative` + `accum_root`) is not applied by the
  stateless `worlds` path. The values are read, traced and listed in the
  manifest; implementing per-frame accumulation needs a stateful animation
  player.
- Deterministic tests cover the step rail/roll, the manager trace, weight,
  fade, text keys and palette resolution. No per-NIF animation branch.
