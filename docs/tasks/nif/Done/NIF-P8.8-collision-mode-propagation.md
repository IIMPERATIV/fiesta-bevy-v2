---
id: NIF-P8.8
title: Collision mode and propagation
category: nif
status: done
priority: p6
depends_on: [NIF-P4.3]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-runtime/src/collision.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-nif/src/blocks.rs
acceptance:
  - collision_mode and propagation are typed on every collected volume
  - NOTEST volumes are skipped and USE_ABV/USE_OBB volumes answer the authored query
  - unsupported modes such as USE_TRI are typed errors, not silent AABBs
  - a synthetic volume per observed mode has a test
  - NiCollisionData moves to full for observed modes, partial with an explicit reason otherwise
---

# NIF-P8.8 Collision mode and propagation

## Context

`NiCollisionData` has 26,770 COMPACT / 26,091 LEGACY instances; 7,264 / 7,162
carry a bounding volume. The runtime applied the authored volume but ignored
`collision_mode` and `propagation`.

## Corpus scan

`cargo run -p nifaudit -- --corpus COMPACT <client> --corpus LEGACY <legacy>`
on 2026-12-04:

| Value | COMPACT | LEGACY |
|---|---:|---:|
| `collision.total` | 26,770 | 26,091 |
| mode 0 `USE_OBB` | 17,348 | 16,819 |
| mode 2 `USE_ABV` | 7,264 | 7,162 |
| mode 3 `NOTEST` | 2,158 | 2,110 |
| propagation 2 `PROPAGATE_ALWAYS` | 2,091 | 2,050 |
| propagation 3 `PROPAGATE_NEVER` | 24,679 | 24,041 |
| with a bounding volume | 7,264 | 7,162 |
| with-volume cross-tab | mode 2 / propagation 3: 7,264 | mode 2 / propagation 3: 7,162 |

Modes 1 `USE_TRI` and 4 `USE_NIBOUND` do not occur. Every authored volume in
both corpora is `USE_ABV` with `PROPAGATE_NEVER`. Mode 0 and mode 3 blocks carry
no bounding-volume bytes, so the collector previously skipped them without
ever consulting the mode.

## Implementation

- `fiesta-nif::CollisionMode` and `fiesta-nif::PropagationMode` type the parsed
  values; unknown values stay as `Unknown(u32)` instead of being flattened.
- `CollisionVolume` carries `mode`, `propagation` and an optional `Obb`.
- `collect_collision_volumes` returns a `CollisionCollection` with `volumes`
  and typed `errors`:
  - `NOTEST` is skipped.
  - `USE_ABV` becomes the authored AABB.
  - `USE_OBB` keeps the authored box when the world transform preserves its
    orthogonal axes; the OBB answers point and sweep queries directly.
  - `USE_TRI`, `USE_NIBOUND` and unknown modes produce `CollisionError`
    values; the volume is not collected.
- `CollisionWorld` exposes `errors` and `CollisionHit` carries the authored
  propagation mode. `PropagationMode::propagates(hit)` maps the four authored
  values to the event-bubbling decision.

## Tests

- `observed_collision_modes_answer_the_authored_query` covers the three
  observed modes: an ABV point, a rotated OBB that rejects an AABB corner, and
  a skipped `NOTEST`.
- `unsupported_collision_modes_are_typed_errors` checks `USE_TRI` and
  `USE_NIBOUND` produce `CollisionError`, with no volume.
- `propagation_is_carried_on_the_hit` checks `PROPAGATE_NEVER` reaches
  `CollisionHit` and covers all four propagation results.
- The existing real `CENTER_HALL3.nif` fixture still answers its authored
  bounds through `CollisionWorld`.

## Limits

- `USE_OBB` without an authored bounding volume is skipped: the original
  client derives that box from geometry, which is out of scope here. Both
  corpora contain only such mode-0 blocks (17,348 / 16,819), so no observed
  collision volume is lost.
- `USE_TRI` and `USE_NIBOUND` are typed unsupported; neither occurs in the
  corpus.
- The flat world query has no parent collision object to aggregate into, so
  propagation is exposed on the hit instead of being silently discarded.

## Manifest

`NiCollisionData` is `full | full | unit` in `crates/fiesta-nif/src/manifest.rs`.
The P4.3 reconcile note is updated with the final split.

