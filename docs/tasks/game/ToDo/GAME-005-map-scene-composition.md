---
id: GAME-005
title: Map scene composition
category: game
status: todo
priority: p2
depends_on: [MAP-001]
evidence:
  - docs/PLAN.md
  - docs/formats/map.md
  - crates/fiesta-map
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/scene_camera.rs
  - crates/fiesta-runtime/src/scene_light.rs
  - crates/fiesta-runtime/src/map_scene.rs
  - game/src/main.rs
acceptance:
  - an authored manifest entry composes its SHMD terrain, props, sky and water through fiesta-map and fiesta-runtime
  - the authored GlobalLight, fog and frustum reach the map scene; map animations advance from the authored key tracks
  - a headless run names the map and capture frame and shows the composed scene; a missing map input is a typed error or a marked fallback
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm; tools/check_game_layering is green
  - no player, NPC, audio or gameplay rule is required by this task
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# GAME-005 Map scene composition

## Context

`fiesta-map` parses SHMD, INI, HTD, SHBD and the map manifest. `fiesta-runtime`
builds NIF parts, terrain helpers, materials, lights, cameras and map
animation. The game layer that selected a map, composed the terrain and props

Gameplay note (user 2026-12-09): a newly created character starts in
**Roumen** (the `Rou` field map family — `Rou`, `RouN`, `RouVal*`, `RouCos*`,
`RouTemDn*`, plus `IDField/RouT`). The tutorial map is an alternative start,
but its server data is not available yet. `Rou` is therefore the first map
scene to compose and the natural first target for this slice.
and applied the authored scene settings was deleted in the 2026-12-03 reset.

This task restores the visible world. It does not place a player; that is
`GAME-006`.

`GAME-004` is closed with a documented exception: the startup splash and the
async account build are done. The former ~683 ms background scene stage is
closed by `NIF-P9.9` (worker-thread prepare, 2 ms main-thread apply). It no
longer gates this task; `MAP-001` is the remaining prerequisite.

## Scope

- Select one map through `maps/manifest.ini` and resolve its client path.
- Parse the SHMD, INI and HTD through `fiesta-map`; compose the terrain, props,
  sky and water through the shared scene runtime.
- Apply the authored `GlobalLight`, fog and frustum.
- Build and advance the authored map animations through
  `fiesta_runtime::map_animation` and `animate_map_objects`.
- Keep the map entry reachable from a documented headless command so the
  slice can be captured before the world-select UI exists.

## Data

- `fiesta_map::{parse_shmd, parse_ini, load_htd, build_terrain, bake_terrain}`
  and `fiesta_map::manifest`.
- `fiesta_runtime::scene_build`, `scene_camera`, `scene_light`,
  `map_animation` and `map_scene`.
- `fiesta_links::map` for `MapInfo` values.
- The map inputs are the authored files; `MAP-001` owns their inventory.

## Rules

- `game/` does not read NIF blocks, SHMD text or INI text. It composes the
  runtime.
- Do not add a calibrated terrain scale, prop offset or light value. Use the
  authored value; where a link is missing, use a stable fallback reason.
- Do not start map audio or build the loading screen here. They are
  `AUDIO-004` and `UI-003`.
- Room and portal culling, if needed, follows the `MAP-001` inventory; it is
  not guessed here.

## Observable step

A documented headless run selects one authored map and a capture frame and
produces a frame that shows the authored terrain, props, sky, water and
lighting. The trace names the manifest entry, the parsed inputs, the number of
placed props and every skipped or fallback input.

## Out of scope

- The player, camera controller and collision (`GAME-006`).
- Map audio and ambience (`AUDIO-004`).
- The authored loading screen (`UI-003`).
- Visual polish and room/portal culling.
- Any gameplay rule.

## Acceptance

- `GAME-004` provides the startup/build state; this task uses it rather than
  adding a second blocking scene path.
- One authored map renders from its manifest entry.
- The authored sky, water, GlobalLight, fog and frustum are applied to the
  composed scene.
- Map animations advance from the authored key tracks.
- A missing or unreadable map input is a typed error or a marked fallback.
- `tools/check_game_layering` and `tools/verify` are green.
