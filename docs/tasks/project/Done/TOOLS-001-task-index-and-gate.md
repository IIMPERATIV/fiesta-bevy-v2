---
id: TOOLS-001
title: Task index, roadmap and verify gate
category: project
status: done
closed: 2026-12-04
priority: p0
evidence:
  - tools/taskboard
  - tools/verify
  - docs/tasks/ROADMAP.md
acceptance:
  - the task index and roadmap are generated from frontmatter
  - duplicate or missing task IDs fail the gate
  - a task with a missing evidence path fails the gate
  - tools/verify runs the check
---

# TOOLS-001 Task index, roadmap and verify gate

## Context

The task board is now the work queue. Without a generator and a gate it will
drift like the old spec folder.

## Scope

- Read every `docs/tasks/**/*.md` with frontmatter.
- Generate `docs/tasks/ROADMAP.md` sorted by priority and dependency.
- Fail on a duplicate ID, an invalid status, a missing category or a missing
  evidence path.
- Add the check to `tools/verify`.

## Acceptance

- `cargo run -p taskboard` or a shell step generates the roadmap.
- The gate exits non-zero on a broken task.
- The generated roadmap is stable across runs.
- The check runs in `tools/verify`.

## Closed 2026-12-04

- `tools/taskboard` validates id, status, category, Done/ToDo placement,
  evidence paths and dependencies.
- `--write` regenerates `docs/tasks/ROADMAP.md`; `--check` fails when the
  roadmap is stale.
- `tools/verify` runs `cargo run -q -p taskboard -- --check` in both light and
  full mode.
- 38 tasks checked at closure.

## Out of scope

Editing existing task content. The generator only reads.
