---
id: MAP-003
title: Room and portal culling for map scenes
category: game
status: todo
priority: p3
depends_on: [MAP-001, GAME-005]
evidence:
  - crates/fiesta-runtime/src/nif_query.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-nif/src/manifest.rs
  - crates/fiesta-nif/src/blocks.rs
  - docs/tasks/game/ToDo/GAME-005-map-scene-composition.md
acceptance:
  - a fixed camera trace on one authored room-bearing map NIF prints the visible room, portal and shell sets from fiesta_runtime::nif_query::room_graph at two camera positions
  - the map scene applies the visibility set to spawned parts; no per-map room list or portal literal exists
  - the four mapreport fixtures are documented as having no room or portal blocks; the selected room-bearing fixture and its block counts are named
  - a missing or malformed room or portal reference is a typed error or a marked fallback, not silently visible
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm; tools/verify is green
---

# MAP-003 Room and portal culling for map scenes

## Context

The NIF side of room culling is implemented: `fiesta_nif` parses `NiRoomGroup`,
`NiRoom` and `NiPortal`, and `fiesta_runtime::nif_query` exposes `room_graph`,
`RoomInfo`, `PortalInfo`, `RoomGroupInfo`, `room_contains` and
`RoomGraph::visible`. The visibility query follows authored wall planes,
active portals, portal winding and adjoint links, and returns a shell when a
group has no visible room.

The map layer that would call it does not exist. `GAME-005` composes the map
scene and explicitly leaves room and portal culling to the `MAP-001`
inventory. This task is that consumer. The old map layer never built it:
`reference/v1` records M3.9 visual polish and M4.6 interiors as open.

## Measured input

- The four mapreport fixtures have no room or portal blocks. A byte-string
  scan of their 225 map-directory NIFs (34 Eld, 82 Rou, 26 Urg, 83 Adl)
  found no `NiRoomGroup`, `NiRoom` or `NiPortal` type name.
- The authored room-bearing fixture is
  `resmap/field/EldPriDn01/EldPriDn01.shmd`. It uses
  `resmap/field/EldPriDn01/boss.nif` as one of its five `GroundObject`
  entries. `nifdump --types` reports that NIF as 1 `NiRoomGroup`, 4 `NiRoom`
  and 6 `NiPortal`.
- The same SHMD passes `mapreport`: 0 sky, 2 water, 5 ground, 501 props,
  508 refs, 12 unique NIFs, an empty INI (no terrain), SHBD 256x2048 cells.
- The four fixture directories also contain no `NiCamera` type name. This
  task does not need a camera block; a fixed trace camera drives the query.
  The gameplay camera from `GAME-006` can drive the same query later.
- The local `maps/manifest.ini` may add an `EldPriDn01` entry for the capture.
  That manifest is git-ignored; the task does not depend on a tracked entry.

## Scope

- Build one `RoomGraph` per composed map NIF that contains room blocks.
- Track the last room and call `RoomGraph::visible(camera, last_room)` from
  the map scene camera.
- Apply `RoomVisibility.rooms`, `portals` and `shells` to the spawned scene
  parts. A part outside the visible set is hidden; no part is removed or
  rebuilt.
- Trace the room, portal and shell sets at two camera positions in the
  authored dungeon. The trace names the NIF, the room graph counts and the
  visibility decision.
- Keep the non-room map path unchanged: a map NIF without room blocks draws
  as before.

## Data

- `fiesta_runtime::nif_query::{room_graph, RoomGraph, RoomVisibility}`.
- `fiesta_runtime::scene_build::{prepare_scene, apply_scene}` for the spawned
  part handles and scene order.
- `fiesta_nif` room and portal block types. `game/` does not read them.
- `GAME-005` for the map scene and `GAME-006` for the camera that drives the
  query.

## Rules

- Do not invent a room, a portal, a group or a wall. Every set comes from the
  authored NIF graph.
- Do not add a per-map room list or a portal literal. The graph is parsed per
  NIF.
- Do not cull by distance or by a hand-written frustum. The authored room
  graph is the culling input.
- A group with no visible room uses the authored shell; a group with a
  visible room does not draw the shell.
- `game/` composes the runtime. It contains no `Block::`, no
  `fiesta_nif::parse` and no `parse_kfm`.
- A malformed reference is a typed error or a marked fallback. It must not
  make a hidden room visible.

## Observable step

A fixed headless camera run on `EldPriDn01` starts in one room, prints the
visible room, portal and shell sets, moves through one active portal and
prints the new sets. The trace names the NIF, the 1/4/6 graph counts and the
last room. A capture at each position shows the visible shell and hides the
rooms outside the set. The four mapreport fixtures still exit 0.

## Out of scope

- Click-to-move and interiors as a player feature. They remain later slices.
- Portal travel between maps. `MAP-004` owns the link data contract.
- Occlusion beyond the authored room graph, portal fading and visual polish.
- A second map loader or a second scene builder. `GAME-005` owns composition.

## Acceptance

- The authored room graph drives the visibility set.
- The two-position trace and captures prove the culling.
- The four mapreport fixtures are unchanged.
- `game/` stays free of NIF block reads and `tools/verify` is green.
