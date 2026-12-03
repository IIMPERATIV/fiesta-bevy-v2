---
id: NIF-P4.2
title: Rooms, portals and sort-adjust
category: nif
status: todo
priority: p4
depends_on: [NIF-P4.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - room and room-group culling is applied
  - portal visibility is applied
  - sort-adjust behavior is applied
  - the manifests are updated
  - tools/verify is green
---

# NIF-P4.2 Rooms, portals and sort-adjust

## Context

Portals, rooms and room groups are parsed and never used. Sort-adjust nodes
are treated as normal nodes.

## Evidence

| Type | COMPACT | LEGACY |
|---|---:|---:|
| `NiPortal` | 226 | 226 |
| `NiRoom` | 95 | 95 |
| `NiRoomGroup` | 17 | 17 |
| `NiSortAdjustNode` | 82 | 77 |

## Scope

- Build the room and portal graph from the authored references.
- Cull rooms and keep attached portals visible.
- Apply the sort-adjust mode.
- Do not invent a scene-specific culling rule.

## Acceptance

- A portal and room fixture culls a room and keeps the attached portal
  visible.
- A sort-adjust fixture keeps the authored draw order.
- `NiPortal`, `NiRoom`, `NiRoomGroup` and `NiSortAdjustNode` are updated in
  the manifest.

## Progress

- `nif_query::room_graph` resolves room walls, in/out portal links and portal
  adjoints; `sort_adjust_mode` exposes the authored sorting mode.
- No room/portal culling or draw-order application is wired yet.

## Out of scope

Collision data. It is NIF-P4.3.
