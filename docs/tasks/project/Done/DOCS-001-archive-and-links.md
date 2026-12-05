---
id: DOCS-001
title: Archive obsolete docs and fix stale links
category: project
status: done
closed: 2026-12-04
priority: p1
evidence:
  - docs/specs/README.md
  - docs/tasks/README.md
  - tools/verify
acceptance:
  - every active doc links to an existing file
  - obsolete docs are in docs/archive with a reason
  - no active doc points to reference/STATUS.md, reference/TODO.md or reference/docs/
  - no active doc points to docs/specs/
---

# DOCS-001 Archive obsolete docs and fix stale links

## Context

Several documents still point to a `reference/` tree that no longer exists.
The Commander and Worker commands were built around it. Closed specs still sit
in the active path if a link is followed.

## Scope

- Find every reference to `reference/STATUS.md`, `reference/TODO.md`,
  `reference/docs/`, `docs/specs/` and missing generated files.
- Rewrite the Commander and Worker commands around the task board.
- Move truly obsolete documents to `docs/archive/` with a reason.
- Keep history. Do not delete.

## Closed 2026-12-04

- `docs/specs/` is closed and contains only a signpost.
- Closed specs moved to `docs/tasks/<category>/Done/`.
- Scene contract moved to `docs/architecture/scene-runtime.md`.

## Update 2026-12-05

`AGENTS.md` became local-only in `DOCS-002`. The public task rules are
`docs/tasks/README.md`; the stale evidence path was removed so the CI task
board check no longer depends on a local file.
- Binary evidence moved to `docs/research/binary-evidence.md`.
- Commander and Worker commands rewritten around `docs/tasks/`.
- All `docs/specs/`, `reference/STATUS.md`, `reference/TODO.md` and
  `reference/docs/` paths in active docs, code and generators are fixed.
- Link check: markdown links and repo-relative paths resolve. The only missing
  artifact is the planned W12f host API map, tracked by `RESEARCH-001`.
- Archive decision: `reference/` holds only `shn-rescue`. The v1 documents are
  in the git history under the tag `reference/v1`. No working-tree document
  was obsolete enough to archive; closed specs stay in `Done/`.

## Acceptance

- A link check across `README.md`, `docs/`, `.opencode/` and the commands finds
  no missing target.
- The task board is the only active work queue.
- The archive index lists what moved and why.
