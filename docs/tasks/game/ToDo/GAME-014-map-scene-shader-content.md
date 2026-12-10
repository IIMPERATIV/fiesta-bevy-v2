---
id: GAME-014
title: Map-scene shader content and post-process integration
category: game
status: todo
priority: p2
depends_on: [GAME-005, SHADER-008, SHADER-004, SHADER-006, MAP-006]
evidence:
  - docs/tasks/game/Done/GAME-005-map-scene-composition.md
  - crates/fiesta-map/src/lib.rs
  - crates/fiesta-map/src/manifest.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/examples/shader_showcase.rs
  - docs/tasks/nif/Done/SHADER-004-terrain-shader.md
  - docs/tasks/nif/Done/SHADER-006-glass.md
  - docs/tasks/nif/ToDo/SHADER-008-in-game-post-process-stack.md
  - docs/tasks/game/ToDo/MAP-006-shmd-directional-light-consumer.md
acceptance:
  - GAME-005's map scene composes PgTerrain and PgTerrain_NL through fiesta-map and the runtime terrain material
  - authored glass props select ComplexGlassT with the six-face cube and rainbow map
  - authored toon and line props select the toon ramp and the outline hull; no per-map branch
  - authored GlobalLight, fog and screen-effect roles from the map data reach the map scene
  - the authored SHMD directional-light consumer from MAP-006 replaces GAME-005's diagnostic sun; GlobalLight stays the scene ambient
  - the SHADER-008 preset is selected through the typed preset, not a map-name branch
  - fixed captures show terrain, glass, toon/outline and fog at the authored camera; a missing input is a typed error or a marked fallback
  - tools/verify is green
---

# GAME-014 Map-scene shader content and post-process integration

## Context

`GAME-005` composes the first authored map scene. The shader runtime already
has the material paths, but the menu has no content that selects them. The
menu NIFs contain no `PgTerrain`, `ComplexGlassT`, `NPToon` or `PgLine`
names. The map scene is the first real consumer of the authored shader work.

The showcase proves the paths in isolation:

- `terrain` and `terrain-map` use `PgTerrain`/`PgTerrain_NL` and the SHMD
  layers.
- `glass` uses `UrgSwa_swamp.nif` with the six-face cube and rainbow map.
- `toon` and `line` use `KingdomC00.nif` and `Back_DiveSpear01.nif`.

This task moves that evidence into the map scene, without copying the
showcase's per-fixture setup into `game/`.

## Scope

- Compose terrain through `fiesta_map::{parse_ini, load_htd, build_terrain,
  bake_terrain}` and the runtime `MapMaterial` terrain modes.
- Select `PgTerrain` and `PgTerrain_NL` from the authored shader name and the
  authored slots; no map-name condition.
- Route authored glass props through `ComplexGlassT`, including the embedded
  cube map and `Rainbow.tga`.
- Route authored toon and line props through the toon ramp and the
  `OutlineMaterial` hull.
- Apply the authored `GlobalLight`, fog, frustum and any authored
  screen-effect role from the map data. Replace `GAME-005`'s diagnostic sun
  with the `MAP-006` SHMD directional-light plan; `GlobalLight` remains the
  scene ambient.
- Consume the `SHADER-008` preset for Bloom, ColorGrading and the rest of the
  post-process stack. The preset is a typed resource; the map does not own a
  second copy.
- Add a deterministic trace for the selected shader role per part, the
  skipped parts and the fallback reasons.
- Add fixed captures at the authored map camera and one post-process A/B.

## Data

- `crates/fiesta-map`: SHMD, INI, HTD, terrain bake and the map manifest.
- `crates/fiesta-runtime`: `scene_build`, `material`, `scene_light`,
  `map_animation` and `map_scene`.
- `SHADER-004` terrain result, `SHADER-005` toon/outline result and
  `SHADER-006` glass result.
- `SHADER-008` graphics preset.

## Rules

- `game/` composes. It never reads NIF, SHMD or INI blocks.
- The shader role comes from the authored name, not the file path or the map
  name.
- A missing terrain layer, cube map or toon ramp is a typed error or a marked
  fallback.
- The post-process preset is shared with the menu; no map-specific grading.
- No per-map shader `if`.
- Do not add a calibrated terrain scale or prop offset.
- Room/portal culling and the minimap stay with `MAP-003`/`MAP-005`.

## Out of scope

- The first map composition itself. It is `GAME-005`.
- The player, NPCs and gameplay. They are `GAME-006` and later.
- New shader code or new NIF block parsing. The paths are `SHADER-004` to
  `SHADER-008`.
- Map audio and the loading screen.

## Observable step

A documented headless run selects the authored `Rou` map and a capture frame.
The frame shows the terrain layers, at least one authored glass prop, a
toon/outlined prop and the authored fog/light. The trace names every selected
shader role and every fallback. The same run with the `SHADER-008` preset off
and on shows the post-process delta.

## Acceptance

- Terrain, glass, toon/outline and fog are visible from authored map data.
- Every shader selection is typed and traced; no map-name branch exists.
- The `SHADER-008` preset is consumed, not duplicated.
- Fixed captures and the trace are attached to the task.
- `tools/verify` is green.
