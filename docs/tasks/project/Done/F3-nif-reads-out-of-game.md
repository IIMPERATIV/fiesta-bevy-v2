---
id: F3
title: No NIF reading in game/
category: project
status: done
closed: 2026-12-02
evidence:
  - crates/fiesta-runtime/src/nif_loader.rs
  - tools/check_game_layering
---
# F3 closeout: no NIF reading in `game/`

Stand: 2026-12-02.

F3 is "Bevy loaders and ECS in `fiesta-runtime`; `main.rs` no parser code".
Slices F3.1 to F3.12 moved the material, skin, animation, map animation, KFM
phase, scene args, texture, mesh, node graph, NIF loading, cached parts and
shared queries. The remaining gap is measurable, not a judgement call.

## 1. Measured gap

Counted on `main` at `1838737`:

| Location | `Block::` reads |
|---|---|
| `game/src/main.rs` | 23 |
| `game/src/particles.rs` | 8 |
| `game/src/scene_actor.rs` | 8 |
| total | 39 |

Direct parser calls still in `game/`:

| Call | Count |
|---|---|
| `fiesta_nif::parse` | 13 |
| `fiesta_nif::parse_kfm` | 3 |

The read clusters are:

- `build_preview`: `NiBoneLODController` selection, `NiNode` name probe,
  `NiTriShape`/`NiTriStrips` plus their data blocks.
- `spawn_player_actor`: the same tri-shape pair.
- `add_attachment`: `EyeShape` subtree, the same tri-shape pair.
- `spawn_menu_background`: rig trace node 25, probe names, particle filter,
  `Target` node search, `NiCamera`.
- `spawn_menu_scene_parts`: particle filter.
- `spawn_authored_camera`: `NiCamera`.
- `particles.rs`: system, `PSysData`, box emitter, gravity, grow/fade,
  rotation, colour modifier, colour data.
- `scene_actor.rs`: anchor node walk, LOD selection, skin probe, tri-shape
  pair.

Each cluster is a pure query over already-parsed blocks. None of them needs
Bevy.

## 2. Definition of done

1. `game/` contains no `Block::` pattern match.
2. `game/` contains no `fiesta_nif::parse` or `fiesta_nif::parse_kfm` call.
3. Every read above is served by a typed helper in `fiesta-runtime`, or by a
   helper that already exists there and was simply not reused.
4. `tools/verify` fails when rule 1 or 2 is broken again.
5. No capture changes. The menu, browser, map and script captures render and
   exit exactly as before.

## 3. Slices

| Slice | Move | Removes |
|---|---|---|
| F3.13 | Reuse `tri_geometry`, `active_lod_shapes`, `node_name`; add `lod_report`, `first_camera`, `node_children`, `find_node`, `subtree_of_named` | 23 `Block::` in `main.rs` |
| F3.14 | `scene_anchors` and `node_worlds` move to `fiesta-runtime::scene_anchors` | 8 `Block::` in `scene_actor.rs` |
| F3.15 | `nif_particles::particle_recipe` extracts emitters, modifiers, seeds and colours | 8 `Block::` in `particles.rs` |
| F3.16 | `nif_loader::{read_nif, read_kfm, try_read_nif, try_read_kfm}` own read + parse + log | 16 parser calls |
| F3.17 | `tools/check_game_layering` + `tools/verify` gate + PLAN record | none |

## 4. Rules the helpers keep

- A query returns `None` when the block or its data block is absent. The
  caller keeps its current `continue`/skip behaviour. No silent substitution of
  a default geometry, camera or LOD group.
- `lod_report` is diagnostic only. It exposes the authored group names and
  shape indices, so `MENU_TRACE_RIG`/`--debug` output stays identical without
  the game matching blocks.
- `read_nif`/`read_kfm` keep the reason and the file in the message, and the
  call site keeps deciding whether a failure is fatal (`build_preview`,
  `spawn_player_actor`) or a skip (menu, UI set, attachments). The loader does
  not decide policy.
- `particle_recipe` copies the authored values only. The RNG, lifetime respawn
  and billboard math stay in the game, because they are frame behaviour, not
  file reading.

## 5. Guard

`tools/check_game_layering` scans `game/src/*.rs` for `Block::`,
`fiesta_nif::parse(` and `fiesta_nif::parse_kfm(` and exits 1 with the file and
line for each hit. `tools/verify` runs it before the build. The check is
deliberately textual: it is the same measure the plan uses, so the number can
never drift from the rule.
