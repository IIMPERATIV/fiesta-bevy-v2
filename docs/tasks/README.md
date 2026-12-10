# Task board

This folder is the only active work queue for the Fiesta port. `docs/specs/` is
closed. A task lives in exactly one category and exactly one of `Done/` or
`ToDo/`.

## Folder rules

- `docs/tasks/<category>/ToDo/` holds open work.
- `docs/tasks/<category>/Done/` holds closed work and its evidence.
- `docs/tasks/<category>/README.md` holds the current state of that category.
- The folder is filing, not state. The frontmatter `status` is the state.
- A task is moved to `Done/` only when every acceptance item is met and the
  evidence is linked.
- After moving a task, run `cargo run -p taskboard -- --write` to regenerate
  `docs/tasks/ROADMAP.md`. The gate fails when the roadmap is stale.
- Nothing is deleted. Obsolete documents move to `docs/archive/` with a date
  and a reason in the frontmatter.

## Categories

| Folder | Scope |
|---|---|
| `nif` | NIF, KF/KFM, runtime scene, image and texture decode |
| `audio` | WAV, MP3, Miles, MCO and playback |
| `ui` | menus, HUD, loading screens, font and UI text |
| `game` | map, SHN, script, server rules and gameplay |
| `project` | architecture, docs, research, tools and closed slices |

The folder is the category. The task ID names the sub-area: `NIF-*`,
`IMAGE-*`, `AUDIO-*`, `MCO-*`, `UI-*`, `FONT-*`, `MAP-*`, `SHN-*`,
`SCRIPT-*`, `GAME-*`, `RESEARCH-*`, `DOCS-*`, `TOOLS-*`. Do not create a new
folder for a sub-area.

## Task format

Every task starts with frontmatter:

```yaml
---
id: NIF-P1.3
title: Render state from Ni properties
category: nif
status: todo
priority: p1
depends_on: [NIF-P1.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
acceptance:
  - ZBuffer, Stencil, Dither, Fog, Specular and Shade each have a typed consumer
---
```

Allowed `status` values: `todo`, `done`, `blocked`, `reference`.

## Definition of done

1. The code is in the runtime or game layer, not in a scene-specific branch.
2. A unit or corpus test proves the authored value reaches the observable
   result.
3. For a NIF task, `crates/fiesta-nif/src/manifest.rs` is updated for the affected
   block types.
4. For a NIF task, `docs/generated/NIF_TRANSLATION_AUDIT.md` is regenerated.
5. `tools/verify` is green.
6. The taskboard check is green and `docs/tasks/ROADMAP.md` is regenerated.
7. The task is moved to `Done/` and the evidence paths are in the frontmatter.

A parser success is not done. A screenshot alone is not done. A stage claim
without code evidence is not done.

## Gate modes

- `tools/verify` is the full acceptance gate: layering, task board, build,
  tests, corpus sweeps, NIF/texture/particle audits, map checks and report
  drift.
- `VERIFY_MEDIUM=1 tools/verify` runs build and tests, then skips the corpus
  sweeps and map checks when the source and corpus signatures match the last
  successful run. Committed reports are still checked for local drift. Use it
  between commits; run the full gate before handing off.
- `VERIFY_LIGHT=1 tools/verify` runs only layering, task board, build and tests.

## Execution order

The order is by dependency and visible impact, not by how easy a task is.

| Step | Work | State |
|---|---|---|
| 0 | Gate tasks `RUNTIME-001`, `TOOLS-001`, `DOCS-001` | done |
| 1 | `NIF-P8.6` light photometry, `NIF-P3.0` particle reference | done |
| 2 | `NIF-P3.4` particle matrix, `NIF-P3.5` visual sign-off, `IMAGE-001` texture audit | done |
| 3 | `MAP-001`, `SHN-001`, `SCRIPT-001`, `GAME-001` | done |
| 4 | `UI-001`, `UI-003` to `UI-007`, `FONT-001` | UI-001, UI-005 and FONT-001 done; UI-003, UI-004, UI-006 and UI-007 open |
| 5 | `AUDIO-003` to `AUDIO-009`, `MCO-001` | AUDIO-005/006/007/009 done; AUDIO-003/004 blocked; MCO-001 open |
| 6 | `RESEARCH-001` | done |
| 7 | `GAME-005` map scene, then `GAME-006` to `GAME-011` | next; gameplay rebuild |
| 8 | `SHADER-008`, `GAME-014`, `UI-028` | graphics post-process, map shader content and the OptionSet rows |
| 9 | `FONT-004` | font role matrix and generic resolution |

The roadmap in `docs/tasks/ROADMAP.md` is the authoritative order. This table
is the thematic guide.

## Agent rules

1. Read `AGENTS.md`, this file, and the category `README.md` before touching
   code.
2. A task file is the only work order. Do not implement a topic that has no
   task file.
3. Do not change another task's scope. If a task is wrong, write the conflict
   in the task and stop.
4. Do not invent a value, a unit or a scene-specific rule. A missing authored
   link is a typed error or a marked fallback.
5. Update the evidence and the audit stage in the same change.
6. Move the task to `Done/` only after `tools/verify` is green.
7. Do not delete old documents. Archive them under `docs/archive/`.
8. Binary evidence first. Before implementing any value or behavior, check
   the area research note in `docs/research/` and
   `docs/research/binary-evidence.md`, then the authored corpus data, and
   only then a marked fallback. Use `tools/research/binprobe.py` for string,
   RTTI and import-xref scans. A measured value needs an evidence record
   (binary + SHA256, VA, anchor, snippet, one runtime observation); the
   template is in `docs/research/binary-evidence.md` section 3.1. Profiles
   never mix.
9. Websearch is allowed for engine, library, API and standards references.
   It is not evidence for Fiesta behavior; client/corpus evidence and authored
   data win. Cite the URL and never copy game code or assets.

## Where the old documents went

- Closed specs: `docs/tasks/<category>/Done/`.
- NIF backlog source: `docs/tasks/nif/BACKLOG.md`.
- Scene runtime contract: `docs/architecture/scene-runtime.md`.
- Content profiles and asset IDs: `docs/architecture/content-profiles.md`.
- Binary evidence: `docs/research/binary-evidence.md`.
- Format references: `docs/formats/`.
- Generated reports: `docs/generated/`.
- Historical archive: `docs/archive/` and the `reference/v1` git tag.
- SHN rescue notes: `docs/research/shn-rescue/`.

`docs/specs/` is kept as a signpost only. Do not add files there.

