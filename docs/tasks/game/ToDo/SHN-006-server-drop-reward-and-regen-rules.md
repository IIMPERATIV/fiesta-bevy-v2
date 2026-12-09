---
id: SHN-006
title: Server drop, reward and regen rules
category: game
status: todo
priority: p3
depends_on: [SHN-001, SHN-002]
evidence:
  - crates/fiesta-shn/src/lib.rs
  - crates/fiesta-server/src/ai.rs
  - crates/fiesta-links/src/map.rs
  - docs/formats/shn.md
  - docs/tasks/game/ToDo/GAME-010-items-and-inventory.md
  - docs/tasks/game/ToDo/GAME-011-offline-world-loop.md
acceptance:
  - one server `MobInfoServer` row resolves `MonEXP`, `RegenInterval`, `MaxSP` and the authored resist/rank fields for the `GAME-011` mob
  - one `MobRegenAni` row resolves `RegenTime`, `GroupAbStateIDX` and `IsAggro`; `MobLifeTime.LifeTime` resolves for the same mob or returns a typed `NoLifetime` result
  - one server `ItemInfoServer` row resolves `DropGroupA`, `DropGroupB`, `DropRateKilledByMob` and `DropRateKilledByPlayer`; `ItemPackage` and `ShineReward` resolve the chosen reward or return a typed `NoReward` result
  - `NpcSchedule` has 0 rows and is reported as an empty schedule, never a guessed spawn time
  - `GAME-011` runs one authored respawn rule and `GAME-010` resolves one authored drop through this surface; no timer, count, drop probability or reward is invented
  - the units for `RegenInterval`, `RegenTime`, `LifeTime` and the drop rates stay `Unit::Open` or a marked fallback until a measurement proves them
  - no parser change; `game/` contains no `Block::`, no `fiesta_nif::parse` and no `parse_kfm`
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# SHN-006 Server drop, reward and regen rules

## Context

`SHN-001` found no server SHN consumer. The spawn/regen and drop data exists:
`MobInfoServer` (2,878 rows, 49 columns), `MobRegenAni` (11 rows, 4 columns),
`MobLifeTime` (47 rows, 2 columns), `ItemInfoServer` (14,999 rows, 17 columns),
`ItemPackage` (27 rows, 4 columns), `ShineReward` (435 rows, 16 columns) and
`NpcSchedule` (0 rows, 9 columns).

`GAME-011` needs one authored respawn rule and `GAME-010` needs one authored
drop. `NpcSchedule` is empty; it cannot be the spawn source. The placement
source is `MobCoordinate` from `SHN-002`.

## Scope

- Resolve one server `MobInfoServer` row by `InxName`.
- Resolve `MobRegenAni` and `MobLifeTime` for the same mob.
- Resolve one `ItemInfoServer` row and its `DropGroupA/B` and rates.
- Resolve `ItemPackage` and `ShineReward` for the chosen reward.
- Report `NpcSchedule` as empty, not as a guessed schedule.

## Rules

- Do not invent a respawn timer, a spawn count, a drop probability or a reward.
  Use the authored columns; a unit that is not proven stays `Unit::Open` or a
  marked fallback.
- `NpcSchedule` has 0 rows. An empty schedule is a typed result.
- The client and server copies of `ItemInfo`/`ItemViewInfo`/`MobInfo` are
  separate. This task reads the server tables.
- Do not execute the server AI or add a network path.
- The save and offline loop are `GAME-011`; this task provides the data
  surface, not the character store.

## Observable step

A headless trace reads one `MobInfoServer` row, its `MobRegenAni` and
`MobLifeTime` rows, and one `ItemInfoServer` drop group. It prints the raw
values and units, reports `NpcSchedule` as empty, and hands one respawn rule
and one drop to `GAME-011`/`GAME-010`.

## Acceptance

- One mob's regen/lifetime values and one drop group resolve.
- The empty `NpcSchedule` is not guessed around.
- Units stay visible.
- Client and server tables stay separate.
- No parser change and the layering guard is green.
- `tools/verify` is green.
