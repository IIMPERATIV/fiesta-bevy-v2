---
id: SHADER-004
title: Terrain shader
category: nif
status: done
priority: p3
depends_on: [SHADER-001, NIF-P9.1, NIF-P9.2, MAP-001]
evidence:
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/map_detail.wesl
  - crates/fiesta-runtime/examples/shader_showcase.rs
  - crates/fiesta-nif/src/manifest.rs
  - docs/tasks/game/Done/MAP-001-map-runtime-audit.md
acceptance:
  - PgTerrain and PgTerrain_NL semantics are implemented in a WGSL terrain material
  - terrain layers, texture slots, alpha/lighting and render state come from authored map data, never per-map literals
  - the map layer composes the material; the shader stays in the runtime
  - a fixed map capture and a material trace cover at least one terrain zone
  - no per-map shader branch is added
  - tools/verify is green
---

# SHADER-004 Terrain shader

## Context

`PgTerrain` and `PgTerrain_NL` are the client's terrain shaders. They matter
once maps return. The map layer (`MAP-001`) owns the map data and composition;
the shader primitive belongs to the runtime.

The original `.NSB`/`.NSF` files are Gamebryo shader artefacts and stay local.
The port must implement the terrain material in WGSL using authored texture
layers and render state.

## Scope

- Map the terrain shader inputs: layers, texture slots, UVs, alpha/lighting
  and render state.
- Implement the terrain material in the shared runtime material system.
- Keep map-specific texture assignment in map data, not in the shader.
- Add a material trace for one terrain zone.
- Add a fixed map capture at a known camera/time.
- No per-map shader branch; the path is generic for all terrain.

## Result (2026-12-09)

- `MapDetailParams` carries the two authored terrain modes:
  `TERRAIN_ALPHA` (`PgTerrain`) and `TERRAIN_BASE` (`PgTerrain_NL`).
  `scene_build::shader_blend` selects them from the authored geometry shader
  name, reads `Texture1Index` and `AlphaBlendMapIndex`, validates that the
  referenced shader maps are bound, and falls back to the standard material
  path on a missing slot. There is no per-map branch.
- `map_detail.wesl` implements stage 0 as `Texture1 * vertex colour` and
  stage 1 as the authored alpha multiply by `AlphaBlendMap`. `PgTerrain_NL`
  keeps the same base and omits the alpha stage; lighting stays the authored
  `NiVertexColorProperty` state for both.
- The map-scene harness `crates/fiesta-runtime/examples/shader_showcase.rs`
  composes an authored SHMD/INI/HTD zone through `fiesta_map`
  (`parse_ini`/`load_htd`/`build_terrain`/`bake_terrain`) and feeds the
  runtime `MapMaterial`; the shader never lives in `game/`.
- `NIF_TRACE_SHADER_BLEND` and the map-scene harness expose the selected
  mode, slots and alpha map. The authored `Yak_ground_Pgterrain.nif` trace reports
  `mode=3 texture1=0 alpha_map=1 flags=0x20B00 alpha=Opaque unlit=false`; the
  `PgTerrain_NL` base-only mode is covered by a unit test.
- Fixed captures (local, `screenshots/` is gitignored):
  `screenshots/shader-004/pgterrain120.png` (authored `PgTerrain` fixture) and
  `screenshots/shader-004/terrain-map120.png` (UrgSwa01, 5 authored layers,
  513x513 heights, 2048x2048 bake with mip chain and 16x anisotropy).
- The game map composition remains `GAME-005`; this slice closes the runtime
  terrain material and its map-scene harness, not the game map state.
- `tools/verify` is green.
