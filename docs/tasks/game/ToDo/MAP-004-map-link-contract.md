---
id: MAP-004
title: Map link data contract
category: game
status: todo
priority: p3
depends_on: [MAP-001, SHN-001]
evidence:
  - crates/fiesta-links/src/map.rs
  - crates/fiesta-shn/src/values.rs
  - docs/tasks/project/Done/F2-authored-link-layer.md
  - docs/tasks/game/ToDo/GAME-011-offline-world-loop.md
  - docs/tasks/game/Done/SHN-001-runtime-consumer-audit.md
acceptance:
  - every TownPortal row of the selected map resolves its MapName to a MapInfo row; a missing row is a typed error that names the source row
  - MapLinkPoint exposes every authored edge with from, to, weight and one_way; no numeric ID is translated to a map name without an authored column
  - a fixed report names the selected map portal rows and the edge count; no travel, pathfinding or teleport is added
  - the four mapreport fixtures are unchanged and the task reads no NIF or SHMD blocks
  - tools/verify is green
---

# MAP-004 Map link data contract

## Context

`fiesta_links::map` already exposes typed map links: `MapLinks::map_values`
returns the `MapInfo` row, `portals` filters `TownPortal` by `MapName` and
`links` returns every `MapLinkPoint` edge. The F2 audit records 16,851
authored navigation edges. No game system consumes any of them.

A measured `TownPortal` dump has 8 rows: `RouN`, `RouVal01`, `Eld`,
`EldGbl02`, `Urg`, `Urg_Alruin`, `Adl` and `Bera`. Eld, Urg, Adl and Bera
appear by manifest name; Rou appears only as `RouN` and `RouVal01`. The
contract report must use the authored names and must surface any name that
has no `MapInfo` row.

`GAME-011` explicitly keeps multi-map travel out of scope. The gap is not a
travel feature; it is the data contract that a later travel slice will need.
This task closes the contract and leaves travel, portal activation and
pathfinding untouched.

## Scope

- Resolve every `TownPortal` row of a selected map to its `MapInfo` row and
  report the resolved destination, minimum level, group and authored point.
- Expose every `MapLinkPoint` edge as a typed record: from, to, weight and
  one-way flag. Do not map a numeric ID to a map name unless an authored
  column supplies the name.
- Report the four mapreport fixtures and the `Bera` manifest entry. The
  report names the map, every authored `TownPortal` row and the edge count.
  Eld, Urg, Adl and Bera have a portal row; Rou has none by its manifest
  name.
- Keep unresolved rows visible as typed errors or marked fallbacks.

## Data

- `fiesta_links::map::{MapLinks, TownPortalLink, MapLinkEdge}`.
- `fiesta_shn::values::{MapValues, MapPoint}` and `ShnRegistry`.
- The F2 audit `docs/tasks/project/Done/F2-authored-link-layer.md` records
  the table roots and the 16,851 edge count.
- `SHN-001` owns the per-table consumer inventory; this task consumes its
  named `TownPortal` and `MapLinkPoint` sources.

## Rules

- Do not invent a map ID to map name mapping. A numeric ID is reported as an
  ID, not as a guessed map.
- Do not add pathfinding, portal activation, a world map UI or a player
  teleport. Those are later tasks.
- Do not read NIF or SHMD blocks. This is SHN data.
- A missing `MapInfo` row, column or table is a typed error that names the
  table, column and row.
- Keep the client and server roots separate. `TownPortal` and
  `MapLinkPoint` are client tables; do not merge a server copy silently.

## Observable step

A fixed report resolves the five selected entries' `TownPortal` rows and
prints every `MapLinkPoint` edge. The trace names the map, the `MapInfo`
destination, the minimum level, the group, the authored point and the total
edge count. Eld, Urg, Adl and Bera resolve one row each; Rou reports no row
named `Rou`; any unresolved name is a typed error, not a skipped row. No
travel is started.

## Out of scope

- Multi-map travel, portals and teleporting. `GAME-011` keeps them out of the
  offline loop.
- Pathfinding and a world-map UI.
- Map audio, loading screens and scene composition.
- A new SHN parser or a second table reader.

## Acceptance

- Every `TownPortal` row of the selected map resolves or fails typed.
- Every `MapLinkPoint` edge is exposed with its authored columns.
- No ID is guessed into a map name.
- The report is deterministic and the four mapreport fixtures are unchanged.
- `tools/verify` is green.
