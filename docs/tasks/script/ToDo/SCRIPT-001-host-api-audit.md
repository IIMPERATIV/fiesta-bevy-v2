---
id: SCRIPT-001
title: Host API completion audit
category: script
status: todo
priority: p3
evidence:
  - crates/fiesta-script/src/host.rs
  - docs/research/lua-api.md
acceptance:
  - every measured c* call is classified as implemented, stubbed or out of scope
  - every query has a ScriptWorld source or a typed error
  - the next script slices are written as tasks
---

# SCRIPT-001 Host API completion audit

## Context

The bridge and the tutorial path are done. The host enum covers 98 names, but
the full contract and the server-side Lua 5.1 path are not measured against the
runtime.

## Scope

- Compare the host enum with `docs/research/lua-api.md` and the shipped chunks.
- Classify every call: implemented, query-only, missing, or out of scope.
- Record which calls need world state that does not exist yet.
- Do not implement new calls in this task.

## Acceptance

- A table lists every `c*` call and its state.
- The missing calls become tasks in `docs/tasks/script/ToDo/`.
- The audit does not add a fallback or a silent no-op.
