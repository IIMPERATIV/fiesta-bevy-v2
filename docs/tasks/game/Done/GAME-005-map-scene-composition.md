---
id: GAME-005
title: Map scene composition
category: game
status: done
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
  - game/src/map.rs
  - game/Cargo.toml
  - crates/fiesta-runtime/src/scene_args.rs
  - docs/tasks/game/README.md
  - docs/tasks/ROADMAP.md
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

## Result

Implemented (2026-12-10). `--map NAME [--manifest FILE] [--map-time SECONDS]`
adds a dedicated map path to `game/`. `game/src/map.rs` selects the manifest
entry, parses SHMD/INI/HTD through `fiesta-map`, composes terrain, props, sky,
water and map animations through `fiesta-runtime` and keeps no map-name branch.
The menu path is untouched; map mode skips the menu, audio and post-process
plugins.

Measured headless run:

    target/debug/fiesta-game.exe \
      --client C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Client \
      --settings %TEMP%/game005/settings.toml \
      --map rou --manifest maps/manifest.ini \
      --window 640x480 --capture-frame 60 --exit-frame 64 \
      --screenshot %TEMP%/game005/rou_sun60.png

Trace (`%TEMP%/game005/rou_sun60.log`):

- manifest `rou`, SHMD `resmap/field/Rou/Rou.shmd`
- terrain `true`: 257x257 samples, 131072 triangles, 4 layers, 2048x2048
  baked layer texture
- `1 sky, 2 water, 10 ground, 1580 props, 83 unique NIFs, 69 node instances`
- camera target `(6400, 481, -6400)`, distance 12000, far 48000, fog density
  0.570, fog colour `[0.070588, 0.541176, 0.929412]`, background
  `[0.0, 0.501961, 1.0]`, GlobalLight `[0.792157, 0.792157, 0.792157]`
- frame 20 and frame 60 differ, so the authored map animation advances:
  `3B2B55603F4B697C292AFB66ADBB33FFCE67A67B406770DB48A3D2E59AE4657E`
  versus
  `A331CE3B6A6E3F21796A62B96D248F16B13B0FAEE569F3A52458E0FEEE385A62`

Marked fallbacks, each with a stable `FallbackReason`:

- sky dome radius 90k (`VisualSignoffOpen`);
- fog density scale `6.0e-5` (`NoAuthoredUnit`);
- diagnostic camera height ratio 0.50 (`VisualSignoffOpen`);
- diagnostic sun direction and colour (`VisualSignoffOpen`) and illuminance
  6000 (`NoAuthoredUnit`).

The sun is spawned from `MapConfig` for every map; there is no map-name
branch. It exists because `Rou.shmd` writes `DirectionLightDiffuse
1.0 0.976 0.902` and `DirectionLightAmbient 0 0 0`, while `parse_shmd` still
records both lines as unknown (`MAP-002`). Without it the map only had the
GlobalLight ambient and looked unlit. `MAP-002` types the colour fields; a
renderer consumer is still unowned. The proposed follow-up is a separate
SHMD directional-light consumer task (plan in `fiesta-runtime`); until then
the diagnostic sun is the marked fallback.

Layering and gate: `tools/check_game_layering` reports no raw NIF blocks or
parser calls in `game/`; `cargo test -p fiesta-game` passes 110/110 and the
full `tools/verify` gate is green.
