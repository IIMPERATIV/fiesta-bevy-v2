---
id: GAME-001
title: Gameplay rebuild audit
category: game
status: done
priority: p3
evidence:
  - docs/PLAN.md
  - game/src/main.rs
  - docs/tasks/game/README.md
  - crates/fiesta-map
  - crates/fiesta-shn
  - crates/fiesta-script
  - crates/fiesta-server
  - crates/fiesta-runtime
  - crates/fiesta-links
  - docs/formats/map.md
  - docs/formats/quest.md
  - docs/tasks/game/Done/F4-tutorial.md
acceptance:
  - every lost game system is listed with its current state
  - the rebuild order is written as tasks
  - no gameplay code is written in this task
---

# GAME-001 Gameplay rebuild audit

## Result

The 2026-12-03 reset removed the entire game shell but left the engine crates
intact. The rebuild is seven dependent gameplay slices, `GAME-005` through
`GAME-011`. The first playable slice is `GAME-006`: the player stands and moves
on an authored map scene, with the authored map camera where the map supplies
one and SHBD collision, before any combat, quest or inventory content.
`GAME-005` is the map scene that `GAME-006` needs; it is the first visible
slice, not the first playable one.

No gameplay code is written in this task.

## 1. Measured basis

- **Reset:** `docs/PLAN.md`, section `Closed: game crate reset (2026-12-03)`,
  and commit `0f07d91` (2026-12-03, `checkpoint: fresh menu layer before the
  game-crate rebuild`). The commit deleted `game/src/ambience.rs`,
  `bgm.rs`, `fonts.rs`, `login.rs`, `particles.rs`, `scene_actor.rs`, `ui.rs`
  and most of `game/src/main.rs`. The section names the lost systems: map
  rendering, player movement, character viewer, script/tutorial runtime
  integration and map audio.
- **Reference snapshot:** git tag `reference/v1`. Its `README.md` carries the
  M0-M11 progress table and its `game/src/main.rs` carries the old system
  functions: `setup_map`, `register_map_systems`, `setup_map`'s terrain and
  collision helpers, `spawn_player`, `player_move`, `player_locomotion`,
  `orbit_camera`, `spawn_player_actor`, `build_preview`, `browser_input`,
  `select_class`, `apply_animation` and `ShnGameData`. Read with
  `git show reference/v1:README.md` and
  `git show reference/v1:game/src/main.rs`.
- **What the tag does not show:** `reference/v1` predates F4. The immediate
  pre-reset tree (`0f07d91^`) also had `setup_script_app`,
  `bootstrap_scripts`, `drive_script_tutorial`, `apply_script_camera` and
  `apply_script_player`. The reset removed those as well; the script VM and
  bridge survived in `fiesta-script` and `fiesta-runtime::script_bridge`.
- **Current tree:** `game/src/main.rs` and `game/src/menu/` only. The modules
  are `account`, `assets`, `decor`, `layout`, `panels`, `particle_fixture`,
  `particles`, `scene` and `startup`; there is no map, player, combat,
  inventory, quest or NPC module.
- **Method:** the state before the reset is read from `reference/v1` and the
  pre-reset tree; the surviving engine surface is read from the current
  crates. No gameplay was implemented or run for this audit. `cargo` was not
  invoked because another gate run owns the build directory.

## 2. What "survived" means

A parser or a runtime helper is not a gameplay consumer. `fiesta-map` can
parse SHMD, INI, HTD and SHBD; `fiesta-runtime` can build NIF parts, skin
meshes, sample KF/KFM tracks and answer collision queries. None of them
places a player, opens a map, spawns an NPC or runs a rule. The missing layer
is always named in the table below.

Surface that survived:

- `fiesta-map`: SHMD, INI, HTD, SHBD, manifest, `build_terrain`,
  `bake_terrain`, `WalkableGround`.
- `fiesta-shn`: every corpus table, typed values, the `QuestData` container.
- `fiesta-script`: Lua 5.2.2 VM, 98 measured client host calls.
- `fiesta-server`: server AI scripts as data, 30 distinct calls.
- `fiesta-runtime`: scene build, skin, animation, texture, camera, lights,
  collision queries, map animation, script bridge, BGM.
- `fiesta-audio`, `fiesta-image`, `fiesta-font`, `fiesta-mco`, `fiesta-links`.

## 3. System state

The second column records the state before the reset. After the reset every
row is absent from `game/`; the fourth column is the layer that must return.
The owner column says which task owns that return.

| System | State before the reset (or "never built") | Engine crate/data that survived | Missing game layer | Owner task |
|---|---|---|---|---|
| Map scene: terrain, props, sky, water, lights, fog, map animation | Built. M3.1-M3.7 done, M3.8 porting in progress, M3.9 polish open (`reference/v1` README). Deleted in `0f07d91`. | `fiesta-map` (SHMD/INI/HTD/manifest, `build_terrain`, `bake_terrain`); `fiesta-runtime` (`scene_build`, mesh, material, texture, `scene_camera`, `scene_light`, `map_animation`, `map_scene`); `fiesta-links::map`. | `game/` map state that selects a manifest entry, composes terrain and props, applies the authored sky, water, light, fog and map animations. No room or portal culling. | `GAME-005`; input audit `MAP-001` |
| Map collision and walkable ground | Built. M3.6 collision and M3.7 walkable ground done. Deleted. | `fiesta-map` (`load_shbd`, `WalkableGround`, HTD); `fiesta-runtime::collision` (`CollisionWorld`, `CollisionBody`, `SphereMove`) over authored `NiCollisionData`. | `game/` collision world assembled per map and consulted by the player; SHBD precedence over authored volumes and AABB fallback. | `GAME-006` |
| Player movement, camera and actor | Built. M4.1 capsule/orbit/jump, M4.2 collision controller and M4.3 size done; M4.4 real actor in progress; M4.5 click-to-move and M4.6 interiors open. Deleted. | `fiesta-runtime` (`collision`, `scene_build`, `skin`, `animation`, `scene_camera`); `fiesta-links::character`; `fiesta-shn::values::map_values` for the `MapInfo` spawn point; `fiesta_map::manifest::MapEntry::distance` for the authored map camera distance. | `game/` player entity, input, movement controller, orbit controller, camera composition from the authored map camera where present, authored actor assembly, KFM locomotion and spawn from `MapInfo`. | `GAME-006` |
| Character viewer / preview | Built. M2.6 and M2.8-M2.12 done; M2.5 Fighter in M4, M2.7 effects and M2.14 outliers in progress. Deleted. | `fiesta-runtime` (`scene_build`, `skin`, `animation`, `scene_camera`); `fiesta-links::character`; SHN `FaceInfo`, `HairInfo`, `HairColorInfo`. | Character select, create and preview screens plus browser input. This is UI ownership, not a GAME slice. | `UI-005`, `UI-006`, `UI-007`; persistence in `GAME-011` |
| Script and tutorial integration | F4 S0-S4b done before the reset. The VM, host and bridge survived; the game-side bootstrap and map application were deleted. | `fiesta-script` (Lua 5.2.2 VM, 98 host calls); `fiesta-runtime::script_bridge` (`ScriptRunner`, `WindowState`, `CameraControl`, `PlayerMotion`); `fiesta-server::ai` (30 server calls as data). | `game/` bootstrap on map entry, tutorial clock and priming, camera/player/window application, and the world state the host queries. The tutorial waits at `OpenNPCDialog`. | `GAME-007` for dialog, `GAME-008` for tutorial and quest; audit `SCRIPT-001` |
| Map audio and ambience | Built. M8.1-M8.3 done; old `game/src/ambience.rs` and `bgm.rs` deleted. Runtime BGM was added after the reset. | `fiesta-audio` (container scan, ambience and damage planners); `fiesta-runtime::bgm`. | `game/` map zone evaluation, listener/positional path and map BGM/ambience activation. The zone planners have no gameplay consumer. | `AUDIO-004`; input audit `MAP-001` |
| In-world HUD | Built. M9.1 HUD done; deleted with `ui.rs` and `fonts.rs`. The current build has no in-world HUD. | `fiesta-font`, `fiesta-image`, `fiesta-runtime::script_bridge::WindowState`. | HUD composition, window binding, combat text, quest tracker. UI category. | `UI-001` |
| NPC placement and dialog | Never built as gameplay. Only `NPCViewInfo`/`MobViewInfo` lookups and server AI data existed. | `fiesta-shn` (`NPCViewInfo`, `MobViewInfo`); `fiesta-server::ai`; `fiesta-script`; `fiesta-runtime::script_bridge`. | Authored placement, NPC actor spawn and idle, interaction range, dialog state and script dispatch. No dialog window. | `GAME-007`; placement table named by `SHN-001` |
| Combat | Never built. M6.1-M6.5 open. | `fiesta-shn` (`MobInfo`, `MobViewInfo`, `ActiveSkill`); `fiesta-links::action`; `fiesta-runtime` animation and scene. | Targeting, attack/skill execution, damage, death and reaction, XP. No combat HUD. | `GAME-009`; input audits `SHN-001`, `SCRIPT-001` |
| Items, inventory and equipment | Never built. M7.1-M7.4 open. | `fiesta-shn` (`ItemInfo`, `ItemViewInfo`); `fiesta-links::item` (icons and model links); `fiesta-image`. | Item instances, drops, pickup, inventory slots, equipment stats and icon rendering. No item store. | `GAME-010`; window in `UI-001` |
| Quests | Never built. M11.3 open. Only the `QuestData` container parser exists. | `fiesta-shn::quest` (client and server copies with 2,304 records, shader copy with 970; `docs/formats/quest.md`); `fiesta-script`; `fiesta-runtime::script_bridge`. | Quest state machine, accept/progress/complete, objective tracking, rewards, dialog binding and persistence. | `GAME-008`; input audits `SHN-001`, `SCRIPT-001` |
| Progression | Never built. M10.1-M10.4 open. | `fiesta-shn` tables and typed values; no XP or level consumer. | XP award, level curve, attributes, skill unlocks and class paths. No level or stat state. | `GAME-009` for XP and level; attributes and skills need later slices |
| Server rules | Never built. M11.1 spawns, M11.2 drops and M11.4 economy open. AI scripts were read as data only. | `fiesta-server::ai`; server SHN tables; `docs/research/lua-api.md`. | Spawn and regen simulation, drop resolution, server-side quest rules, vendors/economy and AI execution. No server state. | `GAME-011` for spawn/regen and the offline loop; `GAME-010` for drops; `GAME-008` for quest rules |
| Offline loop and persistence | Never built. No character store, save/load or session loop. | `fiesta-links::settings` (app settings only); `fiesta-links::map`; `fiesta-runtime`. | Character store, save file, load, resume map/position/level/inventory/quest state and respawn after restart. No menu-to-world-to-save loop. | `GAME-011` |

## 4. Rebuild order

The order is dependency, not feature count. Audits and the app shell are
prerequisites; the gameplay chain starts at `GAME-005`.

| Step | Task | Observable step | Depends on |
|---|---|---|---|
| 0 | `MAP-001`, `SHN-001`, `SCRIPT-001` | Each input is classified as consumed or missing; no gameplay is implemented. | none |
| 0 | `GAME-004` | The startup splash and async scene build are stable; map entry can use the same build path. | `UI-009` (done) |
| 1 | `GAME-005` | One authored map scene is composed: terrain, props, sky, water, authored light/fog and map animation. No player yet. | `GAME-004`, `MAP-001` |
| 2 | `GAME-006` | **First playable slice:** the player stands and moves on that map with the authored map camera where present, the authored `MapInfo` spawn, SHBD collision and an authored walk animation. No combat or quest. | `GAME-005`, `SHN-001` |
| 3 | `GAME-007` | Authored NPCs stand on the map and one interaction opens the authored dialog path through the script bridge. | `GAME-006`, `SHN-001`, `SCRIPT-001` |
| 4 | `GAME-008` | The tutorial resumes from its first `OpenNPCDialog` wait and one authored quest can be accepted, advanced and completed. | `GAME-007`, `SHN-001`, `SCRIPT-001`, `UI-001` |
| 5 | `GAME-009` | The player targets and kills one authored mob; damage, death and XP use authored values, and the first level-up follows the authored curve. | `GAME-006`, `GAME-007`, `SHN-001` |
| 6 | `GAME-010` | One authored drop is picked up, appears in the inventory and can be equipped; the equipped item changes the authored stat. | `GAME-009`, `SHN-001`, `UI-001` |
| 7 | `GAME-011` | The offline loop closes: authored spawn/regen rules run, the character is saved, and a relaunch restores map, position, level, inventory and quest state. | `GAME-008`, `GAME-009`, `GAME-010`, `SHN-001` |

### The first playable slice

`GAME-006` is the first playable slice, and it is unambiguous:

- the map is an authored manifest entry, composed by `GAME-005`;
- the player spawn comes from `MapInfo.RegenX/RegenY`, not a guessed point;
- the camera uses the authored map camera data when the map supplies it;
  otherwise the documented orbit controller uses the authored manifest
  distance;
- movement is stopped by SHBD blocked cells and the authored collision volumes;
- the actor and walk animation come from the authored class, set and KFM data;
- no combat, NPC, quest, inventory or HUD is required.

A documented development entry may select the map and the initial character
until `UI-005` and `UI-006` provide the shipping character screens. The slice
must not wait for the character viewer, map audio or the HUD.

## 5. Follow-up task files

- `docs/tasks/game/ToDo/GAME-005-map-scene-composition.md` - compose one
  authored map scene.
- `docs/tasks/game/ToDo/GAME-006-player-on-the-map.md` - first playable
  slice: player, camera, SHBD collision.
- `docs/tasks/game/ToDo/GAME-007-npc-placement-and-dialog.md` - authored NPCs
  and scripted dialog.
- `docs/tasks/game/ToDo/GAME-008-tutorial-handoff-and-first-quest.md` -
  resume the tutorial and complete one authored quest.
- `docs/tasks/game/ToDo/GAME-009-combat-and-xp.md` - target, damage, death,
  XP and level.
- `docs/tasks/game/ToDo/GAME-010-items-and-inventory.md` - drop, pickup,
  inventory and equipment.
- `docs/tasks/game/ToDo/GAME-011-offline-world-loop.md` - spawn/regen rules,
  character save and relaunch.

## 6. Ownership boundaries

- `MAP-001` owns the map input inventory; `GAME-005` and `GAME-006` consume it.
  `MAP-001` references those slices instead of writing a second map layer.
- `SHN-001` owns the per-table consumer audit; the gameplay tasks use its
  named table and column sources. They do not guess a table.
- `SCRIPT-001` owns the host-call state audit; `GAME-007` and `GAME-008`
  consume it. `SCRIPT-001` references those slices for the world consumer.
- `UI-001` owns world select, character screens and the in-world HUD;
  `GAME-008` and `GAME-010` use its authored window decisions.
- `UI-005`, `UI-006` and `UI-007` own the character select, create and preview
  screens. `GAME-011` owns their persistence side.
- `AUDIO-004` owns map and world audio. `GAME-005` does not start audio.
- `GAME-003`, `GAME-004` and the other app-shell tasks own the window,
  install-root and startup paths. The gameplay tasks use them.
- `game/` composes. It never reads NIF or SHN blocks, and
  `tools/check_game_layering` stays green.

## 7. Identified but not scheduled in this chain

These are real gaps, but they are not required for the first offline loop and
must not be implemented before a task exists:

- click-to-move and interiors (old M4.5 and M4.6);
- room and portal culling for map scenes;
- multi-map travel through `TownPortal` and `MapLinkPoint`;
- attributes, skill unlocks and class paths beyond the first level-up;
- vendors, economy and a full server AI execution path;
- character creation rules beyond the authored class and appearance data.

## 8. Acceptance

- Every system named in the reset section and every never-built gameplay
  system is listed with its state and its missing game layer.
- The seven follow-up task files exist in `docs/tasks/game/ToDo/` with
  frontmatter and dependency order.
- The first playable slice is `GAME-006`, after `GAME-005`, with the authored
  map camera where present and SHBD collision.
- No gameplay code is written in this task.
