---
id: NIF-P9.9
title: ScenePlan/BuiltScene split
category: nif
status: done
priority: p2
depends_on: []
evidence:
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/texture.rs
  - crates/fiesta-runtime/src/map_scene.rs
  - game/src/menu/scene.rs
  - game/src/menu/particles.rs
  - game/src/menu/mod.rs
  - game/src/menu/startup.rs
  - docs/tasks/game/Done/GAME-004-startup-loading-state.md
acceptance:
  - a pure prepare_scene step builds meshes, decoded images, material data, animation, skin and particle descriptors without touching Bevy Assets, Commands or Entities
  - ScenePlan owns its data, is Send + 'static and is produced in IoTaskPool or AsyncComputeTaskPool
  - an apply_scene step runs only on the main thread and does nothing except insert prepared assets and spawn entities
  - the account startup trace no longer contains one ~683 ms main-thread scene::spawn stage; prepare and apply are separate measured stages
  - map and menu scenes use the same runtime split; no per-NIF, per-asset or per-scene branch is added
  - a synthetic and a real LoginBackground NIF produce the same scene graph and material state before and after the split
  - tools/verify is green
---

# NIF-P9.9 ScenePlan/BuiltScene split

## Context

`GAME-004` removed the gray startup window and moved NIF parsing off the main
thread. It closed with a documented exception: `game/src/menu/scene.rs::spawn`
still calls `fiesta_runtime::scene_build::build_nif_parts` in one ~683 ms main
thread stage. That builder currently takes `&mut Assets<Mesh>`,
`&mut Assets<MapMaterial>` and `&mut Assets<Image>` and inserts assets while it
constructs geometry, textures and materials.

The strict acceptance line was not met. Time-slicing would only hide the stall,
so it is not a fix. This task does the real runtime split in `fiesta-runtime`,
not a menu patch.

## Scope

- Introduce a `ScenePlan` (or `PreparedScene`) type that owns CPU-side data:
  - built `Mesh` values and indices
  - decoded `Image` values and texture keys
  - material descriptors without `Handle` fields
  - node transforms, world matrices, LOD and visibility flags
  - skeleton, animation, morph, UV, flip, alpha, colour and particle plans
  - collision volumes and light/camera descriptors
- Add `prepare_scene(nif, nif_path, roots, flags) -> ScenePlan`. It must not
  touch `Assets`, `Commands`, `World` or `Entity`, be `Send + 'static`, and run
  in `IoTaskPool`/`AsyncComputeTaskPool`.
- Add `apply_scene(plan, &mut Assets<Mesh>, &mut Assets<Image>, &mut Assets<MapMaterial>, &mut Commands) -> BuiltScene`.
  It only inserts prepared assets, resolves plan indices to handles and spawns
  entities. This is the only main-thread part.
- Refactor `build_nif_parts` so both paths share one builder. A CPU-side sink
  collects meshes/images/materials into the plan; an assets sink keeps the
  existing behaviour for callers that still need handles directly. Do not
  duplicate the 1,900-line builder.
- Keep the texture cache, clamp/filter, UV transforms, skinning and particle
  semantics unchanged. A missing or unreadable input stays a typed error or a
  marked fallback.
- Wire the account background startup to `prepare_scene` + `apply_scene` and
  expose the two stages in `MENU_STARTUP_TRACE=1`.
- Add tests for a synthetic NIF and a real `LoginBackground.nif`: the plan and
  the applied scene must produce the same parts, material keys and transforms
  as the current path. Add a trace assertion that no single main-thread stage
  contains the full build.

## Acceptance

- The 21 MB account background no longer has one ~683 ms main-thread
  `scene::spawn` stage; the measured prepare and apply stages are recorded.
- `prepare_scene` has no Bevy asset, command or entity access.
- Applying a plan is the only main-thread operation and contains no NIF
  parsing, mesh construction or texture decode.
- Map scenes keep working through the same runtime split.
- No per-NIF or per-screen workaround in `game/`.
- `tools/check_game_layering` and `tools/verify` are green.

## Out of scope

- Time-slicing the existing spawn to hide the stall.
- Changing the splash, progress bar or `AccountReady` event (`GAME-004`).
- Audio lifecycle (`AUDIO-007`).
- New NIF block semantics (`NIF-P9.0` and `P9.1`–`P9.8`).
- Gameplay, camera or lighting changes (`GAME-005`).

## Plan (2026-12-08)

The split is a single shared builder with two sinks, not a second builder.

1. **`AssetSink` trait** in `scene_build.rs`:
   - `add_mesh(Mesh) -> MeshRef`
   - `add_image(Image, TextureKey) -> ImageRef`
   - `add_material(MapMaterialData) -> MaterialRef`
   `MeshRef`/`ImageRef`/`MaterialRef` are `u32` plan indices. The existing
   assets path wraps `Assets<Mesh>/<Image>/<MapMaterial>` and returns handles
   in a parallel `BuiltScene`; the plan path collects values.
2. **`ScenePlan`** owns `Vec<Mesh>`, `Vec<(TextureKey, Image)>`,
   `Vec<MapMaterialData>`, every `BuiltPart`-equivalent with plan indices,
   node transforms/worlds, LOD/visibility, skeleton/animation/morph/UV/flip/
   alpha/colour plans, particles, collision and light/camera descriptors.
   `prepare_scene` is `Send + 'static` and has no `Assets`/`Commands`/`World`
   parameter.
3. **`apply_scene`** inserts each plan asset into Bevy, resolves indices to
   handles, and spawns the same entities as today. No mesh construction or
   texture decode.
4. **Callers**: `game/src/menu/scene.rs` and `crates/fiesta-runtime/src/map_scene.rs`
   call `prepare_scene` on `IoTaskPool` and `apply_scene` on the main thread.
   `MENU_STARTUP_TRACE=1` prints `scene::prepare` and `scene::apply` separately.
5. **Tests**: run the builder twice (assets sink and plan+apply sink) on a
   synthetic NIF and on `LoginBackground.nif`; compare part count, mesh
   vertex/index data, material keys and transforms. The trace assertion
   requires two stages and forbids a single stage that spans both.
6. **Measurement**: capture `MENU_STARTUP_TRACE=1` before/after; the old
   `scene::spawn` ~683 ms entry must disappear.

This is a multi-file refactor of the 1,900-line builder; it is the next
dedicated task pass, not a menu patch.

## Result

Done 2026-12-08.

### Runtime split

- `fiesta-runtime::scene_build::ScenePlan` owns built `Mesh` values, decoded
  `Image` values, `MaterialPlan` descriptors (image indices, no handles),
  `PlanPart` transforms/skins, morph/UV/flip/alpha/colour plans, the node
  animation and the collision collection. It is `Send + 'static`
  (`scene_plan_is_send_and_static`).
- `prepare_scene` / `prepare_scene_with_options` build the plan with no
  `Assets`, `Commands`, `World` or `Entity` parameter. The 1,900-line builder
  writes into the plan directly; there is no second builder. The planned
  `AssetSink` trait was not needed: `build_nif_parts*` is now
  `prepare_scene_with_options` followed by `apply_scene`.
- `apply_scene` is the only runtime step that touches `Assets`. It inserts
  images, materials and meshes, resolves plan indices to handles and fills
  `MapAnimations`. It performs no parsing, mesh construction or texture
  decode. Entity spawning stays with the caller because `MenuRoot`, render
  layers and scene visibility are game composition, not runtime data.

### Menu and particles

- `menu::scene` is split into `prepare` (scene plan, camera, lights, billboard
  metadata, masked-light masks and particle plan) and `apply` (asset insert,
  instance materials, entities, lights, camera, particles).
- `build_account` stage 0 already parses every account NIF on
  `AsyncComputeTaskPool`; it now also runs `scene::prepare` there. Stage 2
  only runs `scene::apply`.
- `menu::particles` is split into `prepare_systems` / `apply_systems`. The
  prepare step decodes sprite and template textures and builds template
  meshes; apply only inserts those assets and spawns the planned particles.
  `particle_fixture` uses the same two functions.
- `tools/check_game_layering` stays green; no NIF block or parser call was
  added to `game/`.

### Measurements (COMPACT, 1280x720, `MENU_STARTUP_TRACE=1`)

Before, `build_account` stage 2 (`scene::spawn`):

```
startup: background built, progress=20
startup: stage 2 took 551.8 ms
```

After:

```
startup: presented frame 1 splash at internal frame 4
startup: scene::prepare took 584.5 ms
startup: account NIFs parsed, progress=10
startup: stage 1 took 0.2 ms
startup: scene::apply took 1.7 ms
startup: background built, progress=20
startup: stage 2 took 2.0 ms
```

`scene::prepare` runs on the worker task while the splash is presented; the
main-thread account-background stage drops from 551.8 ms to 2.0 ms. The old
single `scene::spawn` stage is gone.

### Identity proof

- Pre-split digest of `LoginBackground.nif` through
  `build_nif_parts_runtime_lod`: 216 parts, 217 materials, 30 images,
  digest `0x15647afe6b6a6082`.
- The same digest is asserted after the split in
  `compact_login_background_scene_digest_matches_the_pre_split_reference`.
- `synthetic_plan_and_asset_paths_produce_the_same_scene` compares the asset
  wrapper and the explicit plan+apply path on a synthetic quad.

### Map callers

`build_nif_parts*` keep their signatures and now run the same
prepare/apply stages, so `map_render_state`, `detail_uv`, `material_color` and
the panel tooling use the one runtime path. The current binary is menu-only;
there is no map spawner to rewire yet. A future map spawner gets the same
split by holding a `ScenePlan` across `IoTaskPool`.

### Gate

`tools/verify` green at the commit that closes this task.
