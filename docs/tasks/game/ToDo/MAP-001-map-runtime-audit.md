---
id: MAP-001
title: Map runtime audit
category: game
status: todo
priority: p3
evidence:
  - crates/fiesta-map
  - tools/mapreport
  - docs/formats/map.md
acceptance:
  - every map input is classified as consumed or missing
  - the lost map layer from the game reset is inventoried
  - the next map slices are written as tasks
---

# MAP-001 Map runtime audit

## Context

The map parsers exist. The game layer that used them was removed in the
2026-12-03 reset and has not been rebuilt.

## Scope

- Inventory SHMD, INI, SHBD and the four mapreport fixtures.
- List what the old map layer did and what is missing now.
- Separate rendering, collision, culling, audio and spawns.
- Do not rebuild the map layer in this task.

## Acceptance

- A table lists each map system and its state.
- The missing systems become tasks in `docs/tasks/game/ToDo/`.
- `tools/mapreport` still passes.
