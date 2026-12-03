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
| `nif` | NIF, KF and KFM parsing and runtime |
| `shn` | SHN tables and their consumers |
| `audio` | WAV, MP3, Miles containers and playback |
| `image` | DDS, TGA, BMP and `NiPixelData` |
| `font` | TTF, font INI and text rendering |
| `map` | SHMD, INI, SHBD and the map layer |
| `mco` | MCO container and payload |
| `script` | Lua bridge, host API and tutorial |
| `ui` | menus, HUD and authored windows |
| `runtime` | shared scene pipeline and audit gate |
| `game` | the playable offline game |
| `tools` | corpus, audit and verify |
| `docs` | documentation and archive |
| `project` | closed project-level slices |
| `research` | binary evidence |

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
3. For a NIF task, `tools/nifaudit/src/specs.rs` is updated for the affected
   block types.
4. For a NIF task, `docs/generated/NIF_TRANSLATION_AUDIT.md` is regenerated.
5. `tools/verify` is green.
6. The taskboard check is green and `docs/tasks/ROADMAP.md` is regenerated.
7. The task is moved to `Done/` and the evidence paths are in the frontmatter.

A parser success is not done. A screenshot alone is not done. A stage claim
without code evidence is not done.

## Execution order

The order is by dependency and visible impact, not by how easy a task is.

| Step | Work | Why now |
|---|---|---|
| 0 | `RUNTIME-001`, `TOOLS-001`, `DOCS-001` (done) | audit honesty and board mechanics |
| 1 | `NIF-P1.3` render state | first open implementation slice |
| 2 | `NIF-P1.2` texture slots, `NIF-P1.4` texture effects, `NIF-P5` lights | materials and lighting |
| 3 | `NIF-P2.1` interpolation, `NIF-P2.2` sequences, `NIF-P2.3` BSpline | animation correctness |
| 4 | `NIF-P2.4` look-at, path and bone LOD | animation and culling |
| 5 | `NIF-P3.1` emitter controllers, `NIF-P3.2` mesh emitters, `NIF-P3.3` modifiers | particles |
| 6 | `NIF-P4.1` LOD and billboards, `NIF-P4.2` rooms and portals, `NIF-P4.3` collision | scene structure and gameplay handoff |
| 7 | `NIF-P6` extras | remaining fidelity |
| 8 | Research, map, game, audio, script and UI tasks | after the engine baseline is honest |

The gate is in place. No NIF stage may move to `full` without a manifest entry
and a code path.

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

## Where the old documents went

- Closed specs: `docs/tasks/<category>/Done/`.
- NIF backlog source: `docs/tasks/nif/BACKLOG.md`.
- Scene runtime contract: `docs/architecture/scene-runtime.md`.
- Binary evidence: `docs/research/binary-evidence.md`.
- Format references: `docs/formats/`.
- Generated reports: `docs/generated/`.
- Historical archive: `reference/` and `docs/archive/`.

`docs/specs/` is kept as a signpost only. Do not add files there.
