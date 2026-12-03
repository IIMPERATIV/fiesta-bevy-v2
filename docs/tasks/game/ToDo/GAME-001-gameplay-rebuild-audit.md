---
id: GAME-001
title: Gameplay rebuild audit
category: game
status: todo
priority: p3
evidence:
  - docs/PLAN.md
  - game/src/main.rs
acceptance:
  - every lost game system is listed with its current state
  - the rebuild order is written as tasks
  - no gameplay code is written in this task
---

# GAME-001 Gameplay rebuild audit

## Context

The game crate was wiped and rebuilt as a menu. The engine crates survived.
The next step is to list what must return and in which order.

## Scope

- List map rendering, player, character viewer, script integration, audio,
  combat, items, quests, NPCs, progression and the offline loop.
- For each system, name the engine crate and the missing game layer.
- Order the systems by dependency.
- Do not implement a system in this task.

## Acceptance

- A table lists each system and its state.
- The rebuild order becomes tasks in `docs/tasks/game/ToDo/`.
- The first playable slice is unambiguous.
