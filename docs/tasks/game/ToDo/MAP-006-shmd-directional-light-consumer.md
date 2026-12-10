---
id: MAP-006
title: SHMD directional light consumer
category: game
status: todo
priority: p2
depends_on: [MAP-002, GAME-005]
evidence:
  - docs/tasks/game/ToDo/MAP-002-shmd-ini-line-coverage.md
  - docs/tasks/game/Done/GAME-005-map-scene-composition.md
  - crates/fiesta-map/src/lib.rs
  - crates/fiesta-runtime/src/scene_light.rs
  - crates/fiesta-runtime/src/map_scene.rs
  - game/src/map.rs
  - docs/research/camera-light-fog.md
acceptance:
  - the typed DirectionLightAmbient and DirectionLightDiffuse fields from MAP-002 feed one generic lighting plan in fiesta-runtime; game/ only spawns the plan and has no map-name branch
  - GlobalLight remains the scene ambient; the directional diffuse colour is the sun colour; the directional ambient term is applied or explicitly documented as unsupported with a stable reason
  - the sun direction and illuminance are measured from client evidence or marked ValueSource fallbacks with stable FallbackReason values documented in docs/specs/F2.md
  - a deterministic trace names every input, the selected mapping and every fallback; at least two authored maps (Rou and one other) use the same generic path with their own authored colours
  - fixed captures at the authored cameras show the lit map; tools/verify is green
---

# MAP-006 SHMD directional light consumer

## Context

`GAME-005` composes the first map and applies the authored `GlobalLight`
ambient, fog and frustum. `Rou.shmd` also carries
`DirectionLightDiffuse 1.0 0.976 0.902` and `DirectionLightAmbient 0 0 0`.
`MAP-002` types those lines but deliberately adds no renderer. Until the
consumer exists, `GAME-005` uses a marked diagnostic sun, otherwise the map
looks unlit.

The old map layer never consumed the two lines, and the SHMD format carries no
sun direction. The direction and the lux conversion therefore need client
evidence or a marked fallback; they must not be invented per map.
`scene_light` already owns the authored NIF light path and the measured
`LIGHT_LUX_PER_DIMMER = 1000.0` calibration. This task adds the SHMD map light
to the same generic runtime, not a second lighting system.

## Scope

- Read the typed `DirectionLightAmbient`/`DirectionLightDiffuse` values from
  `fiesta-map` in `fiesta-runtime`.
- Build one map-lighting plan: `GlobalLight` ambient plus the directional
  diffuse colour; map the directional ambient term or name the exact engine
  limitation.
- Carry the sun direction and illuminance as a measured value or a
  `ValueSource` fallback with a stable `FallbackReason`.
- Spawn the plan from the map composition path for every manifest entry; no
  map-name branch.
- Add a deterministic trace and fixed captures for two maps.

## Data

- `fiesta_map::Shmd` (after `MAP-002`).
- `fiesta_runtime::scene_light` for the measurement and conversion precedent.
- `fiesta_runtime::map_scene` for the map composition hook.
- `game/src/map.rs` for the composition-only spawn.
- `docs/research/camera-light-fog.md` for the recorded camera/light/fog rules.

## Rules

- Authored colour wins. A missing direction or unit is a marked fallback, not a
  per-map literal.
- Do not modify the fiesta-map parser; `MAP-002` owns the typed fields.
- Do not add a second sun path or change NIF light behaviour.
- Do not apply SHMD lighting to the menu or to non-map scenes.
- A map without `DirectionLight*` lines keeps the current ambient-only
  behaviour and records the missing-input reason.

## Out of scope

- SHMD line parsing. It is `MAP-002`.
- Fog, frustum and post-process. They stay with `GAME-005` and `GAME-014`.
- NIF `NiDirectionalLight` blocks. `scene_light` already covers them.
- Per-map lighting overrides and time-of-day.

## Observable step

A documented headless run of `Rou` and one second manifest map prints the
typed ambient/diffuse inputs, the selected sun direction and illuminance, and
every fallback. Both captures show a lit scene; the second map uses its own
authored colours through the same code path.

## Acceptance

- The two authored colour lines reach a generic runtime plan.
- No map-name branch exists in `game/` or `fiesta-runtime`.
- Direction and illuminance are measured or marked; no invented calibration.
- Two maps render with their own authored light; missing input is typed.
- `tools/verify` is green.
