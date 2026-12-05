---
id: SHN-001
title: Runtime consumer audit
category: game
status: todo
priority: p3
evidence:
  - crates/fiesta-shn
  - crates/fiesta-server
  - docs/formats/shn.md
acceptance:
  - every SHN table is listed with client or server root
  - every column is classified as consumed, missing or out of scope
  - the next SHN slices are written as tasks
---

# SHN-001 Runtime consumer audit

## Context

All SHN files parse. The open question is which tables and columns the runtime
actually reads, and which gameplay systems are still missing their data.

## Scope

- Generate or refresh the SHN inventory with `shndump --inventory`.
- Map each table to the system that should consume it.
- Mark tables with no consumer.
- Do not implement a consumer in this task.

## Acceptance

- A table lists every SHN table, root, row count and consumer state.
- The missing consumers become tasks in `docs/tasks/game/ToDo/`.
- No parser change is made unless the audit finds a measured defect.
