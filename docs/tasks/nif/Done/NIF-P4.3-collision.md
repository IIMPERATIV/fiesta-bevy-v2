---
id: NIF-P4.3
title: Collision data into gameplay
category: nif
status: done
priority: p4
depends_on: [NIF-P4.2]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - authored collision volumes feed the gameplay collision system
  - a map query returns the authored bounds
  - NiCollisionData moves from partial to full in the manifest
  - tools/verify is green
---

# NIF-P4.3 Collision data into gameplay

## Context

`NiCollisionData` volumes are extracted but no gameplay system consumes them.
This is the handoff from NIF scene data to gameplay collision.

## Evidence

- 26,770 COMPACT and 26,091 LEGACY collision blocks.
- 7,264 and 7,162 have a bounding volume.
- 2,339 and 2,241 files.

## Scope

- Define the gameplay collision query that consumes the authored volumes.
- Use the authored bounds, not a heuristic collider.
- Keep the existing collection path and remove duplication.
- Mark unsupported collision shapes explicitly.

## Acceptance

- Collision volumes from a map NIF match the authored bounds in a gameplay
  query.
- A player or prop collides with the authored volume.
- `NiCollisionData` moves to full in the manifest.

## Progress

- `fiesta-runtime::collision::CollisionWorld` builds from the extracted
  authored AABBs and answers point, segment and sphere-sweep queries.
- `CollisionBody::move_by` is the player/prop handoff: it stops at the first
  authored surface and returns the hit volume/normal.
- A real `CENTER_HALL3.nif` fixture checks the map query against its authored
  bounds; synthetic fixtures cover point, sweep and body movement.
- The manifest records `NiCollisionData` as `apply full`, `eval partial`.

## Reconcile 2026-12-04

NIF-P7 confirmed the applied handoff: the authored bounding volume feeds
`CollisionWorld`/`CollisionBody` (`apply full`), while `collision_mode` and
`propagation` remain typed without a consumer (`eval partial`).

## Reconcile 2026-12-04 (NIF-P8.8)

`collision_mode` and `propagation` now have consumers. `NOTEST` is skipped,
`USE_ABV` answers the authored AABB, and `USE_OBB` keeps the authored oriented
box when it survives the transform. `USE_TRI`, `USE_NIBOUND` and unknown modes
produce typed `CollisionError` values instead of AABBs. Propagation is carried
on `CollisionHit`; the flat query has no parent scene-graph aggregation.
`NiCollisionData` is `eval full`, `apply full`.

## Out of scope

Terrain collision from SHBD. It belongs to the map category.
