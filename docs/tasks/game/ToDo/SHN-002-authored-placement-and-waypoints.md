---
id: SHN-002
title: Authored placement areas and waypoints
category: game
status: todo
priority: p3
depends_on: [SHN-001]
evidence:
  - crates/fiesta-shn/src/lib.rs
  - crates/fiesta-shn/src/values.rs
  - crates/fiesta-links/src/map.rs
  - docs/formats/shn.md
  - docs/tasks/game/ToDo/GAME-006-player-on-the-map.md
  - docs/tasks/game/ToDo/GAME-007-npc-placement-and-dialog.md
  - docs/tasks/game/ToDo/GAME-011-offline-world-loop.md
acceptance:
  - `MobCoordinate` and `MapWayPoint` have typed readers that return the authored map key, row identity and raw coordinates; no consumer reads the raw table again
  - `MobCoordinate.Mob_ID` joins `MobInfo.ID`, `MobCoordinate.MapName` joins `MapInfo.MapName`, and `MapWayPoint.MapID` joins `MapInfo.ID`; a missing link is a typed error
  - `CenterX`, `CenterY`, `Width`, `Height`, `RangeDegree` and `X`, `Y` stay `Unit::Open` until a measurement proves the map unit; no conversion or constant is invented
  - `GAME-006`, `GAME-007` and `GAME-011` trace at least one authored placement area and one waypoint from this reader; no hand-placed point exists
  - no parser change; `game/` contains no `Block::`, no `fiesta_nif::parse` and no `parse_kfm`
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# SHN-002 Authored placement areas and waypoints

## Context

`SHN-001` found exactly two measured placement sources in the client root:
`MobCoordinate` (3,523 rows, 8 columns) and `MapWayPoint` (14,886 rows,
4 columns). Neither has a consumer. `NpcSchedule` is empty (0 rows) and cannot
be the placement source.

`GAME-007` needs an authored NPC position and `GAME-009`/`GAME-011` need an
authored mob area. `GAME-006` needs an authored gate/waypoint link. This task
provides the typed data surface; the gameplay tasks own the spawn and movement.

## Scope

- Read `MobCoordinate` by `MapName` and `MapWayPoint` by `MapID`.
- Resolve `Mob_ID` to `MobInfo.ID` and `MapID` to `MapInfo.ID`.
- Carry the raw area (`CenterX`, `CenterY`, `Width`, `Height`,
  `RangeDegree`) and waypoint (`X`, `Y`, `MWP_Gate`) values.
- Expose one typed result that `GAME-006`, `GAME-007` and `GAME-011` can use.

## Rules

- Do not convert `CenterX/Y`, `Width/Height`, `RangeDegree` or `X/Y` to world
  units. Only `MapInfo.RegenX/RegenY` is proven world space (D0061). Keep the
  new values `Unit::Open` or mark the fallback.
- `RangeDegree` is carried verbatim; do not invent a circle-or-ellipse rule.
- `NpcSchedule` has 0 rows and stays out of the placement path.
- Do not place an NPC or mob in this task. The gameplay consumer owns the
  entity; this task owns the typed authored source.

## Observable step

A headless trace reads one authored `MobCoordinate` row and one
`MapWayPoint` row for the `GAME-006` map. It prints the table, row id, map key,
raw area/point and the resolved `MobInfo.ID`/`MapInfo.ID`. A missing join is a
typed error, not a zero point.

## Acceptance

- Both tables have typed readers with the joins above.
- Units stay open and visible.
- `GAME-006`, `GAME-007` and `GAME-011` can name this reader as their
  placement source.
- No parser change and the layering guard is green.
- `tools/verify` is green.
