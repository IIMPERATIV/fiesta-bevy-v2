---
id: MAP-001
title: Map runtime audit
category: game
status: done
priority: p3
evidence:
  - docs/formats/map.md
  - docs/generated/FORMAT_COVERAGE.md
  - crates/fiesta-map/src/lib.rs
  - crates/fiesta-map/src/manifest.rs
  - crates/fiesta-map/src/walkable.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/map_scene.rs
  - crates/fiesta-runtime/src/collision.rs
  - crates/fiesta-runtime/src/scene_camera.rs
  - crates/fiesta-runtime/src/scene_light.rs
  - crates/fiesta-runtime/src/map_animation.rs
  - crates/fiesta-runtime/src/nif_query.rs
  - crates/fiesta-links/src/map.rs
  - crates/fiesta-shn/src/values.rs
  - tools/mapreport/src/main.rs
  - tools/verify
  - game/Cargo.toml
  - game/src/main.rs
  - docs/tasks/game/Done/GAME-001-gameplay-rebuild-audit.md
  - docs/tasks/game/ToDo/GAME-005-map-scene-composition.md
  - docs/tasks/game/ToDo/GAME-006-player-on-the-map.md
  - docs/tasks/game/ToDo/GAME-007-npc-placement-and-dialog.md
  - docs/tasks/game/ToDo/GAME-011-offline-world-loop.md
  - docs/tasks/game/ToDo/GAME-013-world-and-item-cursors.md
  - docs/tasks/game/Done/SHN-001-runtime-consumer-audit.md
  - docs/tasks/audio/ToDo/AUDIO-004-world-sfx-and-ambience.md
  - docs/tasks/ui/ToDo/UI-003-loading-screen.md
acceptance:
  - every map input is classified as consumed or missing
  - the lost map layer from the 2026-12-03 reset is inventoried
  - the next map slices are written as tasks
  - tools/mapreport exits 0 for the eld, rou, urg and adl fixtures
---

# MAP-001 Map runtime audit

This audit classifies every map input, separates what the 2026-12-03 reset
deleted from what was never built, and writes the next map slices. It does not
rebuild the map layer and does not change the game crate.

## 1. Measured basis

### 1.1 Source roots

- `crates/fiesta-map/src/lib.rs`, `manifest.rs`, `walkable.rs` - SHMD, INI,
  HTD, SHBD, walkable ground and manifest parsing.
- `crates/fiesta-runtime/src/scene_build.rs`, `map_scene.rs`, `collision.rs`,
  `scene_camera.rs`, `scene_light.rs`, `map_animation.rs`, `nif_query.rs` -
  scene composition, map animation, collision, camera, light and room graph.
- `crates/fiesta-links/src/map.rs`, `crates/fiesta-shn/src/values.rs` -
  typed `MapInfo`, `TownPortal`, `MapLinkPoint` and the proven spawn point.
- `tools/mapreport/src/main.rs`, `tools/verify` - the four-map report and the
  gate that runs it.
- `docs/formats/map.md`, `docs/generated/FORMAT_COVERAGE.md` - format contract
  and the committed sweep baseline.
- `game/Cargo.toml`, `game/src/main.rs`, `game/src/menu/` - the current game
  layer.

### 1.2 The four mapreport fixtures

The runs used the prebuilt binary
`target\debug\mapreport.exe <map> --client C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Client --manifest C:\AI\Fiesta-v2\maps\manifest.ini`.
The client root is the COMPACT 2008 install. The manifest is the local,
git-ignored `maps/manifest.ini`; it is not an evidence path because it is not
tracked. All four runs exited `0` and printed no `missing` or `broken` section.

| Fixture | Exit | Scene: sky/water/ground/props/refs/unique NIFs | Terrain | Collision (SHBD) | Versions | Triangles: unique/instanced | Features: transform/uv/morph/particles/managers/multi_target |
|---|---:|---|---|---|---:|---:|---|
| `eld` | 0 | 1/2/6/569/578/42 | none, 0 INI layers | 512x4096 cells, 15,673,851 blocked, 1,103,365 walkable bits | 10.2.0.0=11, 20.0.0.4=31 | 204,586 / 561,316 | 219/7/1/25/0/0 |
| `rou` | 0 | 1/2/10/1580/1593/83 | 257x257 blocks, 66,049 samples, 50.00x50.00, 4 layers | 256x2048 cells, 3,432,831 blocked, 761,473 walkable bits | 10.2.0.0=10, 20.0.0.4=73 | 156,817 / 592,571 | 161/8/2/29/0/0 |
| `urg` | 0 | 1/1/7/2243/2252/51 | 257x257 blocks, 66,049 samples, 50.00x50.00, 9 layers | 256x2048 cells, 2,684,548 blocked, 1,509,756 walkable bits | 10.2.0.0=6, 20.0.0.4=45 | 281,423 / 1,251,118 | 22/5/0/26/0/0 |
| `adl` | 0 | 1/1/5/1321/1328/76 | 951x476 blocks, 452,676 samples, 50.00x50.00, 10 layers | 950x7600 cells, 57,373,008 blocked, 386,992 walkable bits | 10.2.0.0=6, 20.0.0.4=70 | 352,349 / 1,248,395 | 194/6/6/6/0/0 |

Eld is the NIF-only case: no INI layers and no HTD, but an SHBD and six
ground NIFs. Rou, Urg and Adl have HTD terrain and an SHBD. All four have
one sky NIF. The old map layer skipped player spawn when the terrain sampler
was absent, so Eld had no player in that layer. `GAME-006` must decide and
state how a NIF-only map gets a standing surface or is excluded; it cannot
fall through silently.

Supporting run, not one of the four gate fixtures:
`EldPriDn01.shmd` also exits 0 with 0 sky, 2 water, 5 ground, 501 props,
508 refs, 12 unique NIFs, an empty INI (mapreport reports no terrain), an
SHBD of 256x2048 cells and 1,767,155 unique triangles. It is the room-bearing
fixture used by `MAP-003`.

### 1.3 Reset and reference evidence

- Reset commit `0f07d91` (`checkpoint: fresh menu layer before the
  game-crate rebuild`, 2026-12-03) changed 29 files with 2,633 insertions and
  17,495 deletions. It removed `game/src/ambience.rs`, `bgm.rs`, `fonts.rs`,
  `login.rs`, `particles.rs`, `scene_actor.rs`, `ui.rs` and most of
  `game/src/main.rs`, and added the first `game/src/menu/` files.
- `reference/v1:README.md` records the state before the reset: M3.1-M3.7
  (SHMD/INI/HTD, terrain bake, props, textures/light/sky, map animation,
  collision, walkable ground) done; M3.8 porting in progress and M3.9 visual
  polish open; M4.1-M4.3 (capsule/orbit/jump, collision controller, size)
  done; M4.4 real actor in progress; M4.5 click-to-move and M4.6 interiors
  open; M8.1-M8.3 audio done; M9.1 HUD done.
- `reference/v1:game/src/main.rs` has `setup_map` at line 2768,
  `spawn_player` at 3558, `player_move` at 4165, `orbit_camera` at 4293 and
  `spawn_nif_instance` at 4858. `setup_map` parsed the SHMD, set the clear
  colour from `BackGroundColor`, built ambient light from `GlobalLight`,
  parsed the INI, loaded the HTD, built and baked the terrain, loaded the
  SHBD, spawned ground/sky/water and every prop, collected authored
  `NiCollisionData` volumes plus an AABB fallback, baked walkable ground from
  the ground NIF triangles, searched the SHBD for a walkable spawn, spawned
  the player actor, created the sky camera and applied `DistanceFog`.
- `reference/v1:game/src/ambience.rs` was the map ambience lifecycle:
  `AmbienceSound/<map>.shn`, zone entry/exit, `MapCameraTarget` as listener.
  `reference/v1:game/src/bgm.rs` was the map `MapViewInfo` playlist. Both were
  deleted by `0f07d91`.
- The pre-reset tree `0f07d91^:game/src/main.rs` is 6,663 lines and also
  contains `setup_map`, `spawn_player`, `player_move` and the map resources.
  It is the immediate before/after pair for the reset; `reference/v1` is the
  older tagged snapshot with the same systems.

### 1.4 Current game layer

`game/Cargo.toml` depends on `fiesta-links`, `fiesta-runtime`, `fiesta-nif`,
`fiesta-font` and `fiesta-shn`; it has no `fiesta-map` dependency.
`game/src` contains `main.rs`, `window_shell.rs` and `menu/`; there is no map,
player, collision, NPC or audio-world module. A source search finds no
`parse_shmd`, `load_htd`, `load_shbd`, `WalkableGround` or `MapManifest` in
`game/`.

The current game does use runtime map-adjacent types for menus only:
`game/src/menu/mod.rs` initialises `MapAnimations` and builds
`MapMaterial` for menu scenes. `game/src/menu/transition.rs` has
`FadeTarget::StartupToAccount` only; character-select, character-create and
map transitions are explicitly left for later. `game/src/main.rs` installs
`BgmPlugin`; its `BgmConfig.map` is filled only from the `FIESTA_BGM_MAP`
environment variable, not by a map entry.

### 1.5 Supporting measurements

- Committed sweep baseline `docs/generated/FORMAT_COVERAGE.md`: 1,018
  `MAP_UNKNOWN_LINE` and 449 `MAP_UNKNOWN_KEY` notes across the corpus.
- The four fixtures contribute 16 unknown SHMD lines, 15 unknown INI keys and
  26 unknown INI lines. Each SHMD has four unknown lines: the `shmd0_5`
  header line, then `DataObjectLoadingEnd`, `DirectionLightAmbient` and
  `DirectionLightDiffuse` at the end. The non-empty INIs have the unknown keys
  `PGFILE`, `FILE_VER`, `VerTexColorTexture`, `QuadsWide` and `QuadsHigh`;
  each `{` layer opener and the final `#END_FILE` are recorded as unknown
  lines. Eld's INI is empty.
- A byte-string scan of 1,967 NIFs under `resmap` found 18 files with the
  `NiRoomGroup` type name (17 `.nif`, one `.nif2`). `nifdump --types` reports
  `EldPriDn01/boss.nif` as 1 `NiRoomGroup`, 4 `NiRoom` and 6 `NiPortal`.
  The four fixture map directories (225 NIFs: 34 Eld, 82 Rou, 26 Urg, 83 Adl)
  contain no `NiRoomGroup`, `NiRoom`, `NiPortal` or `NiCamera` type name.
- The four manifest distances are authored: Eld 3000, Rou 12000, Urg 6000 and
  Adl 25000. No `NiCamera` exists in the four fixture map directories, so the
  authored map-camera path is not exercised there; under the `GAME-006`
  contract, the orbit controller with the manifest distance is the fallback
  for these maps.

## 2. Input classification

A parser or a runtime helper is not a game consumer. "Consumed" means a
current code path reaches the authored value; "missing" means the parser
exists but no game layer reads it.

| Map system | Input (SHMD/INI/HTD/SHBD/manifest) | Parser in `fiesta-map` or owning crate | Runtime helper | Current game layer state | Missing consumer / owner task |
|---|---|---|---|---|---|
| Manifest entry | `[section]` `shmd`, `client`, `distance`, `minimap`, `prefer_client`, `terrain_rotate_180`, `sky_scale` | `manifest::MapManifest::parse/load`, `resolve_shmd`, `resolve_client_path` | `tools/mapreport`; the game layer has no manifest reader | Absent in `game/`; `mapreport` consumes the entry; `distance` and `minimap` have no game consumer | `GAME-005` composes from the entry; `GAME-006` uses `distance`; `MAP-005` uses `minimap` |
| SHMD scene graph | `.shmd` `Sky`, `Water`, `GroundObject`, prop blocks | `parse_shmd_audited` into `Shmd` and `Placement` | `scene_build::{prepare_scene, apply_scene}`, `scene_graph`, `mesh`, `material` | Absent; `game/` has no map module and no `fiesta-map` dependency | `GAME-005`; header and directional lines `MAP-002` |
| INI terrain config | `.ini` height/layer keys | `parse_ini_audited` into `TerrainConfig` and `Layer` | `bake_terrain`, `scene_build` material and texture | Absent | `GAME-005`; metadata keys, `{` openers and `#END_FILE` `MAP-002` |
| HTD terrain | `.HTD`, `u32` count and `f32` heights | `load_htd` | `build_terrain` (positions, normals, UVs, indices) plus `scene_build` mesh/material | Absent | `GAME-005`; standing height `GAME-006` |
| SHBD collision | `.shbd`, `i32` x/y sizes and packed bits | `load_shbd` into `Shbd` | No runtime SHBD consumer; `collision::CollisionWorld` handles authored `NiCollisionData` only | Absent | `GAME-006` |
| Walkable ground | `GroundObject` NIF triangles plus HTD/SHBD | `walkable::WalkableGround` | `WalkableGround` type and tests; the triangle feed was deleted with the game layer | Absent | `GAME-006` |
| Props, rendering | SHMD prop block placements | `parse_shmd` into `Placement` | `scene_build`, `map_animation`, `material` | Absent | `GAME-005` |
| Props, collision | SHMD placements plus NIF volumes and AABB | `fiesta-links::classify_prop` (not `fiesta-map`) | `CollisionWorld`, `CollisionVolume`, `Obb`; `CollisionError` for `USE_TRI` and `NiBound` | Absent | `GAME-006` |
| Sky and water | SHMD `Sky`, `Water`; manifest `sky_scale` | `parse_shmd`, `manifest` | `scene_build` with `sky`/`water` flags; the old sky camera and 90k dome scale were game code | Absent | `GAME-005` |
| Lights, fog, background, frustum | SHMD `GlobalLight`, `Fog`, `BackGroundColor`, `Frustum`; `DirectionLightAmbient` and `DirectionLightDiffuse`; NIF lights | `parse_shmd`; the two `DirectionLight*` lines and `shmd0_5` are currently unknown | `scene_light::authored_lights`; Bevy `DistanceFog` and `ClearColor` are game-side | Absent | `GAME-005` for `GlobalLight`, fog, background and frustum; `MAP-002` for the directional lines |
| Map animation | NIF morph, UV, flip, alpha, colour and node controllers | `fiesta-nif` (not `fiesta-map`) | `map_animation::{MapAnimations, ...}`, `map_scene::animate_map_objects` | Absent; menu scenes use `MapAnimations` only | `GAME-005` |
| Rooms and portals | NIF `NiRoomGroup`, `NiRoom`, `NiPortal` | `fiesta-nif` (not `fiesta-map`) | `nif_query::{room_graph, RoomGraph::visible, room_contains}` | Absent | `MAP-003` |
| Map audio | `AmbienceSound/<map>.shn`, `MapViewInfo` BGM, sound references | `fiesta-audio` (not `fiesta-map`) | `fiesta-audio` planners and `fiesta-runtime::bgm` | Menu-only BGM; `BgmConfig.map` only from `FIESTA_BGM_MAP`; no ambience, zone or listener | `AUDIO-004` for ambience and world SFX; map BGM has a runtime path but no map entry |
| Player spawn | `MapInfo.RegenX/RegenY` | `fiesta-shn::values`, `fiesta-links::map` | `MapPoint::bevy_ground/bevy_position`, `Shbd::find_walkable_with` | Absent | `GAME-006` |
| NPC placement | Authored placement table named by `SHN-001` plus `NPCViewInfo`/`MobViewInfo` | `fiesta-shn` (not `fiesta-map`) | No runtime placement helper | Absent | `GAME-007`, with the table source from `SHN-001` |
| Mob spawn and regen | Server spawn/regen source named by `SHN-001` | `fiesta-shn`, `fiesta-server` | No runtime spawn rule | Absent | `GAME-011` |
| Map links | `TownPortal` and `MapLinkPoint` | `fiesta-shn`, `fiesta-links::map` | `MapLinks::{map_values, portals, links}` returns typed records only | Absent | `MAP-004` |
| Camera | Manifest `distance`; map NIF `NiCamera` where present | `manifest::MapEntry::distance`; `fiesta-nif` camera | `scene_camera::{SceneCamera, AimRig, CameraSample}` | Absent | `GAME-006` |
| Minimap | Manifest `minimap` | `manifest::MapEntry::minimap` | `fiesta_runtime::texture::load_image` decode; no map consumer | Absent | `MAP-005` |
| Loading screen | Per-zone `resmenu/loading` image and `NowLoadingTextColor.tga` | No `fiesta-map` parser; UI-owned image and font data | `fiesta-runtime::texture`, `fiesta-font` | Absent; startup splash and account only | `UI-003` |

### 2.1 Line-level gaps in the four fixtures

| Fixture | SHMD unknown lines | INI unknown keys | INI unknown lines (`{` openers plus `#END_FILE`) |
|---|---:|---:|---:|
| `eld` | 4 | 0 | 0 |
| `rou` | 4 | 5 | 5 |
| `urg` | 4 | 5 | 10 |
| `adl` | 4 | 5 | 11 |
| total | 16 | 15 | 26 |

The SHMD lines are the `shmd0_5` header and the final
`DataObjectLoadingEnd`, `DirectionLightAmbient` and `DirectionLightDiffuse`.
The INI keys are `PGFILE`, `FILE_VER`, `VerTexColorTexture`, `QuadsWide` and
`QuadsHigh`. The `{` opener and `#END_FILE` are parser gaps, not scene
content: the layer body is still read because `#Layer` starts a new layer.
`MAP-002` closes this trace gap without inventing a consumer.

## 3. System state by area

### 3.1 Rendering

The engine can compose a NIF scene: `fiesta_runtime::scene_build` builds
meshes, materials, images, morph/UV/flip/alpha/colour tracks, collision
volumes and animation into a `ScenePlan`, then `apply_scene` inserts it.
`map_animation` evaluates authored tracks and `map_scene::animate_map_objects`
applies them. The menu uses this path, so it is not theoretical. The map
layer that selects a manifest entry, parses the SHMD/INI/HTD, places every
prop and applies sky, water, light, fog, background, frustum and map
animation is gone. `GAME-005` owns that composition. `MAP-002` owns the two
directional-light lines and the header/end markers; it does not own the
scene composition.

### 3.2 Terrain

`fiesta-map` still has the complete terrain path: `parse_ini_audited`,
`load_htd`, `build_terrain` and `bake_terrain`. The four fixtures prove the
inputs are readable: Rou, Urg and Adl report HTD dimensions and layer counts;
Eld reports no terrain and 0 INI layers. The old `setup_map` built the mesh,
baked the texture and spawned it; the reset removed that. `GAME-005` owns the
terrain mesh and texture. `GAME-006` owns the height query, including the
NIF-only Eld case.

### 3.3 Collision

`load_shbd` parses the block grid and `Shbd` provides `blocked_pixel`,
`blocked_world`, `find_walkable` and `find_walkable_with`. `WalkableGround`
indexes authored upward-facing ground triangles and answers
`height_at`/`height_at_below`. `fiesta_runtime::collision` supplies
`CollisionWorld`, `CollisionBody` and `SphereMove` over authored
`NiCollisionData` volumes. The old layer combined all three and added prop
AABB fallbacks through `fiesta_links::classify_prop`; the current game has no
combination. `GAME-006` owns it. SHBD stays authoritative where it blocks;
`USE_TRI` and `NiBound` are typed `CollisionError` values, never silent
AABBs.

### 3.4 Culling

The old layer had no room or portal culling: M3.9 visual polish and M4.6
interiors are open in `reference/v1`. The runtime now has an authored room
graph (`nif_query::room_graph`, `RoomGraph::visible`, `room_contains`,
portal active flags, adjoint links and shells), but the map layer does not
use it. The four mapreport fixtures have no room/portal blocks; the measured
room-bearing fixture is `EldPriDn01`, whose `boss.nif` has 1 group, 4 rooms
and 6 portals and whose SHMD is a normal authored map. `MAP-003` owns the
culling consumer. The authored `Frustum` value (5000 in all four fixtures)
has no consumer in the old or current game; `GAME-005` owns applying it as
the authored scene setting. Bevy's per-view frustum culling is not the same
thing.

### 3.5 Audio

The old `ambience.rs` and `bgm.rs` were deleted. `fiesta-audio` still has the
ambience, damage and BGM planners, and `fiesta-runtime::bgm` can play a
`MapViewInfo` playlist when `BgmConfig.map` is set. The current game only
sets that field from the `FIESTA_BGM_MAP` environment variable. There is no
map entry, zone evaluation, listener or positional path. `AUDIO-004` owns
map ambience and world SFX and is blocked on the world layer; it names
`MAP-001` as a dependency. Map BGM is not part of `AUDIO-004`'s acceptance
(BGM playlists are explicitly out of scope there); the runtime path is
documented by `AUDIO-002` and only needs the map entry to set the map key.
`GAME-005` does not start audio.

### 3.6 Spawns

`MapInfo.RegenX/RegenY` is the proven world point and is exposed as
`MapValues.regen` and `MapPoint::bevy_ground/bevy_position`. The old game
used it only behind `--shn-spawn`; its default target was the prop centre.
`GAME-006` makes the authored `MapInfo` point the required spawn. NPC
placement was never built as gameplay; `GAME-007` consumes the placement
table named by `SHN-001`. Mob spawn/regen was never built; `GAME-011` owns it
from the server source named by `SHN-001`. The NIF-only Eld case has an SHBD
and ground NIFs but no HTD; `GAME-006` must state whether it gets a standing
surface or is excluded.

### 3.7 Links

`TownPortal` and `MapLinkPoint` are exposed as typed records by
`fiesta-links::map` but have no consumer. `GAME-011` explicitly keeps
multi-map travel out of scope, so `MAP-004` owns the data contract only.
World cursors (`GAME-013`) need the map world and player from `GAME-006`;
they are a consumer, not a map input.

## 4. The lost map layer from the 2026-12-03 reset

### 4.1 Deleted with the reset

| System | State before `0f07d91` | What survives | Rebuild owner |
|---|---|---|---|
| Map scene composition | M3.1-M3.7 done, M3.8 in progress, M3.9 open | `fiesta-map` parsers and terrain helpers; `fiesta-runtime` scene, material and animation | `GAME-005` |
| Terrain and HTD bake | M3.2 done | `parse_ini_audited`, `load_htd`, `build_terrain`, `bake_terrain` | `GAME-005` |
| Props | M3.3 done | `parse_shmd`, `scene_build`, `map_animation`, `classify_prop` | `GAME-005` for render; `GAME-006` for collision |
| Sky, water and sky camera | M3.4 done | `scene_build` sky/water flags; manifest `sky_scale` | `GAME-005` |
| Lights and fog | M3.4 done | `scene_light::authored_lights`; Bevy fog and clear colour | `GAME-005` |
| Map animation | M3.5 done | `map_animation`, `map_scene::animate_map_objects` | `GAME-005` |
| SHBD collision and walkable ground | M3.6 and M3.7 done | `load_shbd`, `Shbd`, `WalkableGround`, `collision::CollisionWorld` | `GAME-006` |
| Player, camera and actor | M4.1-M4.3 done, M4.4 in progress | `scene_camera`, `collision`, `skin`, `animation`, `fiesta-links::character` | `GAME-006` |
| Map audio and ambience | M8.1-M8.3 done | `fiesta-audio` planners, `fiesta-runtime::bgm` | `AUDIO-004`; map BGM has a runtime path |
| In-world HUD | M9.1 done | `fiesta-font`, `fiesta-image`, `WindowState` | `UI-001` |
| Script and tutorial map application | F4 done before the reset | `fiesta-script`, `fiesta-runtime::script_bridge` | `GAME-007`, `GAME-008`, `SCRIPT-001` |
| Map loading screen | Old startup/loading code | `fiesta-image`, `fiesta-font` | `UI-003` |

### 4.2 Never built

These were not deleted because they never existed in the game layer:

- Room and portal culling (M3.9 and M4.6 open). The runtime room graph is new
  and has no map consumer; `MAP-003`.
- Click-to-move and interiors (M4.5 and M4.6 open).
- NPC placement, interaction range and scripted dialog as gameplay.
  `GAME-007` owns them; only view lookups existed.
- Combat, quests, inventory and progression. `GAME-009`, `GAME-008`,
  `GAME-010`.
- Multi-map travel through `TownPortal` and `MapLinkPoint`. The data is
  exposed; `MAP-004` is the contract only.
- Minimap rendering. The manifest key was parsed and logged only; `MAP-005`.
- `DirectionLightAmbient` and `DirectionLightDiffuse` consumption. The old
  layer used an argument-driven sun and never read these lines; `MAP-002`.
- The `Frustum` consumer. The old camera used a fixed far plane and the
  manifest distance; `GAME-005`.
- The authored per-zone loading screen. `UI-003`.

## 5. Dependency order and follow-up tasks

| Order | Task | Observable or data-contract step | Depends on |
|---:|---|---|---|
| 0 | `MAP-001` | This audit: every input classified, old layer inventoried, next slices written | none |
| 1 | `MAP-002` | SHMD/INI line coverage: typed header, end and directional-light lines, zero unknown lines for the four fixtures | `MAP-001` |
| 2 | `GAME-005` | One authored map scene: terrain, props, sky, water, light, fog, background, frustum and map animation | `MAP-001` |
| 3 | `MAP-003` | Room and portal culling on the authored `EldPriDn01` dungeon | `GAME-005`, `MAP-001` |
| 4 | `GAME-006` | First playable slice: authored `MapInfo` spawn, camera, SHBD collision, walkable ground | `GAME-005`, `SHN-001` |
| 5 | `GAME-007` | NPC placement and dialog from the `SHN-001` source | `GAME-006`, `SHN-001`, `SCRIPT-001` |
| 6 | `MAP-004` | `TownPortal`/`MapLinkPoint` data contract, no travel | `MAP-001`, `SHN-001` |
| 7 | `MAP-005` | Minimap texture contract for every manifest entry | `MAP-001` |
| 8 | `GAME-008` to `GAME-011` | Quest, combat, items and the offline loop | existing `GAME-001` chain |
| 9 | `AUDIO-004` | Map ambience and world SFX after the world layer exists | `MAP-001`, `AUDIO-001`, `AUDIO-005` |
| 10 | `UI-003` | Authored loading screen after map entry exists | `RESEARCH-001`, `MAP-001`, `UI-009` |

The four new task files are:

- `MAP-002` SHMD and INI input line coverage. Types the `shmd0_5` header,
  `DataObjectLoadingEnd`, `DirectionLightAmbient`, `DirectionLightDiffuse`,
  the INI metadata keys and the `{` opener. Observable: the four fixture
  reports show zero unknown lines and keys; the directional-light values are
  carried typed with no invented renderer.
- `MAP-003` Room and portal culling for map scenes. Uses
  `fiesta_runtime::nif_query::room_graph` and the authored `EldPriDn01`
  dungeon. Observable: a fixed camera trace prints room, portal and shell
  sets at two positions and the scene hides the rest.
- `MAP-004` Map link data contract. Resolves `TownPortal` rows against
  `MapInfo` and prints every `MapLinkPoint` edge. Observable: a fixed report
  names the selected map's portals and edge count; no travel or pathfinding.
- `MAP-005` Minimap texture contract. Resolves the manifest `minimap` key
  and decodes it through `fiesta_runtime::texture::load_image`; the typed
  path and dimensions are exposed for the later UI. Observable: the four
  fixtures resolve their `.dds` files and print decoded dimensions; no
  minimap HUD is drawn.

## 6. Result

Measured:

- The four `mapreport` fixtures exit 0. Their scene, terrain, collision,
  version, triangle and feature counts are recorded in section 1.2.
- The corpus baseline has 1,018 `MAP_UNKNOWN_LINE` and 449 `MAP_UNKNOWN_KEY`
  notes; the four fixtures contribute 16 SHMD lines, 15 INI keys and 26 INI
  lines.
- 1,967 NIFs under `resmap` were scanned for room blocks; 18 name
  `NiRoomGroup` (17 `.nif`, one `.nif2`). `EldPriDn01/boss.nif` has 1 group,
  4 rooms and 6 portals. The four fixture map directories have no room,
  portal or `NiCamera` type name.
- `game/` has no map layer: no `fiesta-map` dependency, no map module, no
  SHMD/HTD/SHBD/WalkableGround consumer. The menu uses only
  `MapAnimations`/`MapMaterial` for menu scenes.
- The old layer is inventoried in section 4: map render, terrain, props,
  sky/water, lights/fog, animation, collision, walkable ground, player,
  camera, map audio, HUD, script application and loading were deleted with
  `0f07d91`; rooms/portals, click-to-move, interiors, NPC/quest/combat/
  inventory, map links, minimap, directional SHMD lights and the `Frustum`
  consumer were never built.

Written:

- This audit with the input table, the area separation, the reset inventory
  and the dependency order.
- `MAP-002`, `MAP-003`, `MAP-004` and `MAP-005` in
  `docs/tasks/game/ToDo/`, each with frontmatter, one observable or
  data-contract step and explicit non-goals.
- The task was moved from `docs/tasks/game/ToDo/` to
  `docs/tasks/game/Done/` with `status: done`.

Not done in this task:

- No Rust code, scene composition, collision, audio, spawn, link or minimap
  consumer was written.
- No `cargo` command was run. The four mapreport results come from the
  prebuilt `target\debug\mapreport.exe`; the full `tools/verify` gate and the
  taskboard roadmap regeneration are left to the parent consolidation.

## 7. Assumptions and limits

- The four gate fixtures are the names `tools/verify` runs: `eld`, `rou`,
  `urg`, `adl`. The client root is the COMPACT 2008 install named above.
- `maps/manifest.ini` is the local, git-ignored manifest used by the runs. It
  is not cited as evidence because `git ls-files --error-unmatch` does not
  track it.
- `reference/v1` is the tagged pre-reset snapshot used by `GAME-001`; the
  immediate pre-reset tree is `0f07d91^`. The reset commit is `0f07d91`.
- The NIF room/camera scan is a byte-string scan of type names. It proves the
  type name is present, not that every block body parses; `nifdump --types`
  confirms the selected `boss.nif` counts.
- The FORMAT_COVERAGE numbers are the committed baseline. The four-fixture
  line/key notes were also read directly from the fixture files; they are
  consistent with the report.
- The `EldPriDn01` run is a supporting check, not one of the four gate
  fixtures. It uses the same prebuilt binary and client root.
- Priorities in the follow-up tasks are recommendations; the parent owns the
  final roadmap order and the taskboard regeneration.
