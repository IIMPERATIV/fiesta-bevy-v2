---
id: NIF-P4.3
title: Collision data into gameplay
category: nif
status: todo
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

- `scene_build::collision_at` and `collision_sweep` answer point and segment
  queries against the extracted authored AABBs.
- The manifest is full for `NiCollisionData`; gameplay actors still need to
  call the query (menu-only build has no player/prop collider yet).

## Out of scope

Terrain collision from SHBD. It belongs to the map category.
