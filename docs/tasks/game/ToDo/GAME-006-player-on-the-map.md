---
id: GAME-006
title: Player on the map
category: game
status: todo
priority: p2
depends_on: [GAME-005, SHN-001]
evidence:
  - docs/PLAN.md
  - docs/formats/map.md
  - crates/fiesta-runtime/src/collision.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/skin.rs
  - crates/fiesta-runtime/src/scene_camera.rs
  - crates/fiesta-map/src/walkable.rs
  - crates/fiesta-map/src/manifest.rs
  - crates/fiesta-links/src/character.rs
  - crates/fiesta-shn/src/values.rs
acceptance:
  - the player spawns at the authored MapInfo RegenX/RegenY point; a missing row or column is a typed error, not a guessed spawn
  - keyboard movement works; the camera uses the authored map camera when the map supplies one, otherwise the orbit controller with the authored manifest distance; no camera transform is invented
  - SHBD blocked cells stop the player; walkable ground and authored NiCollisionData support the standing surface; the player does not fall through
  - the authored character set and walk animation are used; no sprite or capsule placeholder is shipped as the final actor
  - a fixed headless trace shows spawn, movement, a blocked cell and the camera; a capture shows the player standing and walking
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# GAME-006 Player on the map

## Context

This is the **first playable slice**. `GAME-005` provides the authored map
scene; this task puts the player on it. The old M4 controller, orbit camera,
actor spawn and collision integration were deleted in the reset. The engine
side survived: `fiesta_runtime::collision` answers authored-volume queries,
`fiesta_map::walkable` indexes walkable ground, `fiesta_runtime::scene_camera`
reads the authored map camera and `fiesta-links::character` resolves the
class, set, hair and face.

The slice is playable when the player stands and moves on the authored map
with the authored camera data and SHBD collision. Combat, NPCs, quests,
inventory and the HUD are not part of this slice.

## Scope

- Spawn one player at the authored `MapInfo.RegenX/RegenY` point.
- Add keyboard movement and camera composition: the authored map camera when
  the map supplies one, otherwise the orbit controller with the authored
  manifest distance.
- Integrate the SHBD blocked grid with the authored `NiCollisionData` volumes
  and the walkable-ground index.
- Assemble the player actor from the authored class, set, hair and face data
  and play the authored walk KFM.
- Keep a documented development entry for map and initial character until
  `UI-005` and `UI-006` provide the shipping screens.

## Research update (2026-12-10, user gameplay evidence)

Reported from years of playing the original Fiesta and checked against the
Hunter Kingdom 2008 character files. Jump is out of scope for this slice;
the notes are guardrails for the movement/animation split it establishes:

- Actor position is never driven by clip root motion. Walking, running and
  jumping move the actor through movement code; clips are in-place visuals
  (in the sampled Archer-f KFs every bone translation is constant over
  time). Never apply KF root translations to the actor transform.
- Walking downhill does not glide: the actor follows the terrain directly.
  The glide-down look happens only with the jump input on a slope
  (user report, same date).
- Jump cannot clear objects in the original: no invented jump height or
  ballistic arc (see Rules). Actor height follows the terrain under the
  actor; downhill jumps use a dedicated clip
  (`Jump_DownHill`, 0.667 s) while the actor height already follows the
  lower terrain, which produces the reported glide down slopes.
- Emote root drift is visual only: some dance clips move the mesh away
  from the actor root, and starting to move snaps it back instantly, with
  no blend. Keep the logical actor anchor and the visual root offset
  separate; do not move the actor for an emote offset.
- Movement is camera-relative WASD: `W` follows the camera yaw, `S` turns
  the character 180 degrees, `A`/`D` move to the left/right of the camera;
  the character faces its movement direction. Steering stays active during
  the jump animation; the direction can change mid-jump.
- Facing changes are instant: the character snaps to the new movement
  direction with no turn smoothing, including the 180-degree `S` turn.
- The orbit camera moves freely around a standing character; the character
  keeps its world facing and does not rotate with the camera.
- Walk speed is roughly a third of run speed (user estimate from playing,
  a plausibility anchor only — the authored client values still have to be
  measured before either speed is set).
- Pose changes on start/stop and state swaps are perceived as hard cuts,
  not half-second blends (user report). Measured in `Archer-f.kfm`
  (Hunter Kingdom 2008): locomotion transitions carry authored durations
  of 0.025–0.2 s (Walk↔Run 0.025 s, Walk→NorStd 0.1 s, Run→NorStd 0.2 s),
  while the NorStd↔CobStd idle-variant swap is kind 5 with no duration —
  an instant cut. Implement the authored per-pair duration, no blanket
  fade.
- `Y` toggles walk/run mode; the slow wedding walk in the supplied clip is
  walk mode, there is no couple hold-hands feature. Clip selection is the
  mode flag, not a speed threshold — the walk/run speeds themselves are
  client values still to measure, never to invent here.
- Equipped and unequipped weapon animations differ visibly while walking
  (the `_Bow`/`_Non` clip variants in the data match the report).
- Slopes do not slow the actor uphill and do not tilt the body while
  walking or running; the downhill pose exists only as the dedicated jump
  clip above.

## Data

- `fiesta_shn::values::map_values` and `fiesta_links::map` for the spawn
  point. `RegenX/RegenY` is the proven world point; `Sight` remains open.
- `fiesta_map::walkable::WalkableGround` and `fiesta_map::load_shbd`.
- `fiesta_map::manifest::MapEntry::distance` for the authored map camera
  distance.
- `fiesta_runtime::collision::{CollisionWorld, CollisionBody, SphereMove}`.
- `fiesta_runtime::scene_build`, `scene_camera`, `skin` and `animation`.
- `fiesta_links::character` for the class and appearance links.

## Rules

- Do not invent a spawn, speed, jump height, capsule radius, foot offset or
  camera transform. Use the authored value (including the manifest camera
  distance) or a named fallback with a stable `FallbackReason`.
- SHBD is authoritative where it blocks. Authored volumes are applied to the
  walkable bits; AABB is a fallback, not a replacement.
- `game/` composes the runtime; no NIF, SHN or KFM parsing in `game/`.
- The actor is the authored set, not a permanent capsule. A capsule may be a
  diagnostic fallback behind a marked reason, not the shipped result.

## Observable step

A fixed headless input trace starts at the authored spawn, walks the player
forward, hits a SHBD blocked cell and stops, then walks along a free cell. The
trace names the spawn source, the collision decision and the camera state; a
capture shows the standing and walking actor. The run is deterministic and
does not need a mouse or a window.

## Out of scope

- Combat, NPCs, quests and inventory (`GAME-009`, `GAME-007`, `GAME-008`,
  `GAME-010`).
- The character select, create and preview screens (`UI-005`, `UI-006`,
  `UI-007`).
- Click-to-move, interiors, room/portal culling and multi-map travel.
- Map audio (`AUDIO-004`) and the HUD (`UI-001`).
- Character persistence; `GAME-011` owns the save.

## Acceptance

- The player stands on the authored map at the `MapInfo` spawn.
- Movement, the camera and the walk animation are visible and deterministic.
- The camera uses the authored map camera data when present or the authored
  manifest distance; it is not a hardcoded view.
- SHBD blocked cells and authored collision volumes stop the player; the
  player does not fall through the terrain or walkable props.
- The actor uses the authored class and set data.
- The headless trace and capture prove the slice.
- `tools/check_game_layering` and `tools/verify` are green.
