---
id: SHADER-004
title: Terrain shader
category: nif
status: blocked
priority: p3
depends_on: [SHADER-001, NIF-P9.1, NIF-P9.2, MAP-001]
evidence:
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/texture.rs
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

## Acceptance

- A terrain zone renders with the authored layers and state.
- The material trace shows the authored slots and uniforms.
- The map layer only composes; no shader code in `game/`.
- No per-map branch.
- `tools/verify` is green.

## Out of scope

- Map geometry/terrain reconstruction (MAP-001).
- Skinning, toon/line, glass and post-process.

## Blocker (2026-12-09)

`MAP-001` is still `todo` in the **game** category. The game reset left the
map composition path out of `game/`, and there is no authored terrain
zone/capture in the current runtime. `PgTerrain`/`PgTerrain_NL` can be
mapped in `MapMaterial`, but the acceptance items "the map layer composes
the material" and "a fixed map capture covers a terrain zone" cannot be
validated until MAP-001 is closed or a map-scene harness exists. The task
stays blocked; no terrain shader was guessed.
