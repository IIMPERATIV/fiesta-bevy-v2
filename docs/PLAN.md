# Plan

Stand: 2026-12-04. This is the active plan. The work queue is
`docs/tasks/README.md`; the ordered ToDo list is `docs/tasks/ROADMAP.md`. The
historical rationale lives in the git history under the tag `reference/v1`.

## Direction

This is a complete offline port of Fiesta Online, not a file viewer. The
original is an MMORPG; the target here is the full offline RPG with the same
functions and behavior, simulated locally. F0 through F3 build the foundation
that makes that possible. F4 is where the playable game comes together.

Rebuild the foundation before adding features. Keep the measurements, drop the
bureaucracy. No milestone tables, no duplicate progress sections, no decisions
that exist only in prose.

Two rules that matter more than any phase:

1. **100 % accounting, not 100 % parsing.** Every corpus file and every NIF
   block lands in a typed category. Unknown is an error unless documented with
   a stable reason ID.
2. **One gate.** `tools/verify` decides if work is done. A screenshot alone is
   not proof.
3. **Build toward the game.** Foundation slices are not the product. Every
   phase must make more of the original playable behavior possible. Where no
   authored link exists, mark a fallback instead of inventing gameplay.

## Phases

| Phase | Name | Definition of done |
|---|---|---|
| F0 | Foundation | `fiesta-core` with `Disposition`/`BlockAudit`, NIF audit, SHMD/INI loud, unified `fiestadump --sweep --all`, `tools/verify`, doc contradictions fixed |
| F1 | Formats | One `docs/formats/<fmt>.md` per format, image/font/MCO parsers out of `game/` |
| F2 | Links | Single authored-link layer with `ValueSource<T>`; all marked tweaks resolved or explained. Spec: `docs/tasks/project/Done/F2-authored-link-layer.md` |
| F3 | Runtime | Bevy loaders and ECS in `fiesta-runtime`; `main.rs` no parser code |
| F4 | Full game | Playable offline RPG: combat, inventory, quests, progression, NPCs, UI, audio and locally simulated server rules, all true to the original behavior |

F0 is a gate. No feature work starts before it is green.

## Current state

This section is a historical status log. Active work is in `docs/tasks/`.

- Full history and the old source tree came over from the first repository.
  Tag `reference/v1` points at the last commit of that work.
- Closed docs and specs are in `docs/tasks/<category>/Done/`. The `reference/`
  folder holds only the SHN rescue notes that are still cited.
- The old crates stay in place as the migration baseline. They are moved in
  small slices, never rewritten in one step. Each slice must leave
  `tools/verify` green.
- F2.0 is done: `fiesta-links` owns the single `ValueSource<T>` carrier and
  wraps `fiesta-shn::values::AuthoredU32`. `FallbackReason` has ten stable IDs.
  The crate has no Bevy dependency.
- F2.1 is done: `AssetRoot` resolves relative paths case-insensitively, tries
  extension fallbacks and marks root precedence as `AssetRootPrecedence`.
  `default_client_from_manifest` now uses it.
- F2.2 is done: `CharacterLinks` owns the `ChrBasicEquip`, `ChrCreateEquip`,
  `MobViewInfo`, `FaceInfo`, `HairInfo` and `HairColorInfo` selectors. Fourteen
  `ShnGameData` methods delegate to it and the five shared row helpers were
  removed from `main.rs`. Headless captures for three class/sex combinations
  still resolve their set NIF and KFM.
- F2.3 is done: `MapLinks` exposes typed `MapInfo` values, `TownPortal` rows
  and all `MapLinkPoint` edges. `prop_is_collider` moved out of `main.rs` and
  returns a marked `PropColliderHeuristic` fallback. BGM stays in
  `fiesta-audio` to avoid two readers of `MapViewInfo`.
- F2.4 is done: `ActionLinks`, `ItemLinks` and `FontStyleLink` own the column
  reading for their tables. `FontSet::from_shn` and `ShnGameData::actions`
  delegate to the crate. All remaining `TWEAK` markers are mapped to stable
  fallback IDs in `docs/tasks/project/Done/F2-authored-link-layer.md`; audio and UI code stays in place for F4.
- F3.1 is done: `fiesta-runtime` owns the detail-map material, its shader and
  `FiestaMaterialPlugin`. The shader file moved with it; `game/src/main.rs`
  only installs `FiestaRuntimePlugin`. Headless Rou capture still renders.
- F3.2 is done: `skin.rs` and `animation.rs` moved into `fiesta-runtime`.
  `game/src` imports the KF loader, skeleton and controller from there. The
  shared key-evaluation helpers became public at the crate boundary. Browser
  and Rou headless captures still resolve their set NIFs and KFMs.
- F3.3 is done: `fiesta-runtime::map_animation` owns `MapAnimations`, the
  morph/UV/alpha/node track types and the controller-cycle evaluation.
  `main.rs` keeps only the Bevy system that drives them. Rou and browser
  captures still render. `main.rs` is down to 9,220 lines.
- F3.4 is done: `fiesta-runtime::scene_kfm` owns avatar/create phases, the KF
  name lookups, `kfm_model_path` and the scene return code. `scene_actor.rs`
  re-exports them and keeps the Bevy spawning systems. Menu charselect and
  charcreate captures still render.
- F3.5 is done: `SceneArgs`, `animate_map_objects` and `transform_from_matrix`
  moved into `fiesta-runtime`. The runtime now drives map morph/UV/alpha/node
  tracks from its own resource and system. Rou capture still renders.
- F3.6 is done: `fiesta-runtime::texture` owns NIF texture resolution, the
  external/internal texture index, samplers, embedded `NiPixelData` decoding
  and detail-material construction. `main.rs` keeps only scene composition;
  Rou and browser captures still render.
- F3.7 is done: `fiesta-runtime::mesh` owns `make_mesh` and `MeshBuilder`
  including geometry, strips, triangles and bounds. `main.rs` composes scenes
  from those Bevy builders instead of assembling raw attributes.
- F3.8 is done: `fiesta-runtime::scene_graph` owns node-graph construction,
  `av_matrix`, `node_parts`, the interpolator sanity guards and
  `build_node_animation`. The scene still composes in `main.rs`; Rou and
  browser captures render unchanged.
- F3.9 is done: `fiesta-runtime::nif_loader` owns root precedence and NIF
  loading. `spawn_nif_instance` no longer calls `fiesta_nif::parse` directly.
- F3.10 is done: `fiesta-runtime::scene_build` owns the cached NIF parts, LOD
  skipping, vertex-colour modes, morph tracks, collision volumes and
  `build_nif_parts`.
- F3.11 is done: `fiesta-runtime::nif_query` owns billboard ancestors,
  attachment link locals, parent-world lookup, authored head/hair texture
  lookup, `has_skinned` and `active_lod_shapes`. The duplicated LOD code in
  preview and player spawn is replaced by helpers.
- F3.12 is done: shared NIF queries moved one level further, so preview, player
  and menu spawn call the runtime instead of matching blocks.
- F3.13 is done: `nif_query` owns the last preview/menu selectors
  (`tri_geometry`, `active_lod_shapes`, `lod_report`, `node_name`,
  `node_children`, `find_node`, `subtree_of_named`, `first_camera`). No
  `Block::` match remains in `game/src/main.rs`.
- F3.14 is done: `fiesta-runtime::scene_anchors` owns `SceneAnchors`,
  `scene_anchors` and `node_worlds`. `game/scene_actor.rs` re-exports them and
  no longer walks blocks.
- F3.15 is done: `fiesta-runtime::nif_particles::particle_recipe` extracts the
  emitter, modifiers, seeds and colours. `game/particles.rs` keeps only the
  simulation and the mesh, and no longer reads blocks.
- F3.16 is done: `nif_loader::{read_nif, read_kfm, try_read_nif,
  try_read_kfm}` own read, parse and reporting. No `fiesta_nif::parse` or
  `parse_kfm` call remains in `game/`.
- F3.17 closes F3: `tools/check_game_layering` fails on any `Block::`,
  `fiesta_nif::parse` or `fiesta_nif::parse_kfm` in `game/`, and `tools/verify`
  runs it before the build. `game/` is now composition only; every parser,
  block reader and loader lives in a crate. Spec: `docs/tasks/project/Done/F3-nif-reads-out-of-game.md`.
- F4/S4a is done: `WindowState` is typed (`WindowId`, `MenuId`, `LockId`), all
  98 measured `c*` calls are classified with no empty arm, queries answer from
  a `ScriptWorld` snapshot or fail loudly, and `ScriptWindow` +
  `apply_window_state` bind a scene surface to the state. Spec:
  `docs/tasks/script/Done/F4-script-state.md`.
- F4/S4b is done: the tutorial step machine runs. `Main(handle)` drives
  `StepControl`, the client primes the state fields the scripts only read, and
  the measured camera and player moves are applied on the map. Two VM defects
  are fixed (comparison fallthrough, return base). The host supports
  multi-value returns. `fiesta-server` reads the plain server AI scripts as
  data: 30 measured calls, unknown names reported, `.luac` twins are Lua 5.1.
  Spec: `docs/tasks/script/Done/F4-tutorial.md`. S4 is closed; the tutorial waits at the
  first NPC dialog, which is the quest slice.
- F4/login is done: the placeholder launcher is replaced by the authored
  account sequence. `LoginBackground.nif` (1,999 blocks: 432 rendered, 1,376
  evaluated, 191 documented) with its camera rig and three authored lights,
  the 1024x768 `LogIn.nif` canvas, the name/password panel with typed input
  and the server book. Offline: `Login` opens the book, `Join` starts the
  local character scene. Spec: `docs/tasks/ui/Done/F4-login-account-screen.md`. `MENU_LAUNCHER=1`
  keeps the old launcher for A/B.
- W1 (binary evidence) applied to the login: the client binary loads exactly
  three `\Account\*.nif` files, so the port no longer shows the Option/Exit/
  SpawnApps panels. The 115 window identifiers are mapped in
  `docs/generated/UI_WINDOW_XREFS.md`; the client creates every window with a
  zero offset and applies its own render transform. The two remaining panel
  offsets stay marked U7. Spec: `docs/research/binary-evidence.md`.

- F4/menu rewrite is done (2026-12-03): the old menu layer (ui.rs,
  onts.rs, scene_actor.rs, particles.rs, mbience.rs, gm.rs,
  login.rs) was deleted and replaced by a fresh game/src/menu/ (layout,
  panels, scene, decor, account, particles). The account screen follows the
  2015 client composition: measured input panel (731.5, 435.5), server book,
  exit dialog, gated sign-up button, vignette and publisher bar. The scene
  drives the authored camera through the fresh
  iesta_runtime::scene_camera (block-table walk: NiCamera, node chain,
  controller on the ancestor, look-at target, roll, frustum FOV), the in-NIF
  node animation, billboards, authored lights, NIF particles (soft sprites,
  no black squares) and the alpha/UV/morph tracks (Korean logo fade-in).
  Old scene modules scene_anchors, scene_kfm and the legacy menu camera
  helper were removed. Headless captures now wait for the screenshot write.
  Spec: docs/tasks/ui/Done/F4-login-account-screen.md. The map audio (ambience/bgm) and map
  particle registration went with the deleted modules; fresh replacements
  are pending.

- F4/scene runtime (2026-12-03): animation is engine-level, not per-scene.
  `NiLookAtInterpolator` is evaluated in `NodeAnimation` (the rig subtree,
  including the embedded logo and bird, follows the rail); skinned entities
  carry only the NIF->Bevy orient (no double transform); APP_CULLED geometry
  is built and hidden instead of discarded; `NiVisController` and
  `NiMultiTargetTransformController` are applied; alpha controllers drive
  opacity only, keeping the authored Blend/Mask mode; billboard front faces
  are -Z (no mirrored logo); particles read their birth rate from
  `NiPSysEmitterCtlr`, emit over time, follow local-space nodes and face the
  camera. The 2015 DE client root supplies the German account panels and the
  publisher bar (`Publisher.tga` + `aragon.tga`). Remaining families
  (sequences, BSpline, material colour, flip, mesh emitters/colliders, bone
  LOD, fog/stencil) are enumerated with corpus counts in
  `docs/architecture/scene-runtime.md`; sequence-aware playback landed in
  P2.2, and BSpline evaluation is the next animation slice.

- NIF translation audit (2026-12-03): `tools/nifaudit` scans both corpus
  profiles and joins exact block counts with an explicit per-type stage
  manifest. Result: 9,236 COMPACT / 8,927 Legacy NIFs, 1,243,172 / 1,212,863
  blocks, 113 serialized types in each; two additional opaque types
  (`NPTR_ISShader_v2`, `NsPgToonExtraData`) are present in both corpora and
  two registered BSpline-comp types have zero instances. The audit corrects
  previous claims: material specular/gloss/emissive, texture slots, render
  states, TBC/tangent keys, sequences/BSpline, most particle modifiers and
  culling/rooms/collision are not applied. Reports:
  `docs/generated/NIF_TRANSLATION_AUDIT.md|json`; staged work:
  `docs/tasks/nif/BACKLOG.md` (P0 gate through P6 extras).

- NIF detail-UV slice (2026-12-03): `FloatData` retains its key mode;
  `FloatTrack` samples linear/Bezier/TBC/step with Gamebryo tangents;
  `NiTextureTransformController` now keeps its target slot, and slot 0
  (base) plus slot 2 (detail) are composed per material. The detail UV is a
  separate uniform applied in `map_detail.wesl`. Reference
  `_C_Cos_Eff_Fire_C.nif` (texturing 408, controller 409, slot 2 op 1,
  0->0.5 over 1.667 s) gives 0.078125 at quarter time versus 0.125 linear.
  Two instances advance independently. Spec:
  `docs/tasks/nif/Done/NIF-detail-uv.md`. Other slots and vec3/quaternion
  interpolation remain open.

- NIF material-colour slice (2026-12-03, closed): all four
  `NiMaterialColorController` fields play through `Point3Track`, with
  `NiPosData` key modes and per-instance material state. A same-instance
  fixed-camera harness measures diffuse (B_Albireo node 30: 79,040 changed
  pixels) and emissive (fire node 398: 12,904) with alpha held at one
  authored time. The corpus sweep is 2,129 / 2,012 controllers; every
  standalone source is `NiPoint3Interpolator` + `NiPosData`, so `NiColorData`
  is corpus-absent for this controller. Client comparison is unverified.
  Spec: `docs/tasks/nif/Done/NIF-material-color.md`.
- P1.1 material channels (2026-12-03, closed): ambient, diffuse, specular,
  emissive, glossiness and alpha map through `AuthoredMaterial` into
  `MapMaterial`/`MapDetailParams`. The legacy shader adds authored ambient,
  texture-modulated emissive and coloured Blinn-Phong specular; the
  `looks_like_metal` heuristic and fixed roughness/reflectance constants are
  gone. Backlog P1.1.
- NiColorData particle colour (2026-12-03, closed): 6,724 / 6,652 instances,
  all linear and all referenced by `NiPSysColorModifier`. `ColorTrack` samples
  RGBA keys with the authored mode; the particle path no longer step-scans.
  Fixed-clock fixture captures at colour age 0.25/0.75: 224,360 changed
  pixels. Backlog P2.1.
- P2.2 sequences (2026-12-03, closed): `NiControllerManager` selects one
  authored clip per manager. Transform and visibility tracks, weight, cycle
  (loop/reverse/clamp), text keys and caller-side fades play through
  `NodeAnimation::worlds_with`/`visible_with`/`text_events`. Loose controllers
  in managed NIFs no longer run; unmanaged NIFs and the KF character path are
  unchanged. EglackMad (COMPACT) exposes 14 clips, defaults to `Stand` and
  defers 344 BSpline sequence interpolators to P2.3. Spec:
  `docs/tasks/nif/Done/NIF-P2.2-sequences.md`.

## Closed slice (2026-12-02): W1-2015 + W12a

- **W1-2015 done.** The account screen follows the 2015 client composition:
  `LoginInputPanel`, `LoginServerList`, `Exit`, `SpawnAppsButton`; no
  `LogIn.nif`, no `Option`/`OptionSet`. Window names: `InputPanel`,
  `AccountWin`, `WorldSelectWin`, `WorldSelectExitWin`, `SpawnAppsWin`.
  260 identifiers mapped in `docs/generated/UI_WINDOW_XREFS-2015.md`.
- **Placement measured, not guessed.** The running 2015 client at 1024x768
  puts the account panel at **(731.5, 435.5)** (`INPUT_OFFSET_2015`,
  `ValueSource::Measured`). The layout is computed by the game framework at
  runtime — no engine layout, no NIF offsets, no layout file, no literals
  (byte scan negative). Server book, exit dialog and spawn button stay
  marked U7 fallbacks (world select needs a login server to observe).
- **`SpawnAppsWin` is loaded but not shown** on the authored account screen
  (verified against the running client); gated behind
  `MENU_LOGIN_SPAWN_APPS=1`. `Exit.nif` belongs to the world select and
  opens with `Esc` there.
- **Missing locale texture handled:** `Exit.nif`'s `Account_SvList_US.tga`
  falls back to the base texture with `FallbackReason::TextureLocaleVariant`.
- **W12a done:** `docs/generated/NI_RUNTIME_REGISTRY.md` — 288 engine
  classes (2015) / 287 (2008), 113 parser types (110 handled, 3 opaque),
  175 engine-only, `NiTexture` the only 2015-only class.
- **UI-version groundwork landed:** `MENU_UI_PROFILE=2008` selects the
  parked 2008 composition; measured and fallback values never mix.
- Next in the order: `RESEARCH-001` (W12f and W12d), tracked in
  `docs/tasks/research/`.

## Closed: game crate reset (2026-12-03)

- **game/src was wiped and rebuilt from scratch.** The old shell (map
  scene, player movement, character viewer, script bootstrap, audio, the
  first menu rewrite) is gone. This build is **menu-only**: main.rs (args,
  window, headless capture that waits for the write), menu/ (layout,
  panels, scene, particles, decor, account).
- **Animation findings that drove the rebuild:** the old scene code never
  posed the **skinned** birds (five NiSkinInstances, 47/11/13 bones, no
  NiControllerManager); their motion lives in the bone node tracks. The
  fresh scene evaluates the skeleton each frame and deforms the meshes
  (skin_positions), animates rigid parts from NodeAnimation::worlds,
  forces texture blending on authored billboards (solid-square bug), drives
  authored lights, NIF particles (soft sprites), material alpha/UV/morph
  tracks, and the camera through the fresh scene_camera (block-table walk,
  authored frustum, clamp/loop flags from the controller).
- **What was lost with the old code and is rebuilt in later slices:** map
  rendering, player movement, character viewer, script/tutorial runtime
  integration, map audio. The engine crates (parsers, scene building, skin,
  script VM host, audio data) remain untouched.
- Reference frames for the login animation are captured from the running
  2015 client (%TEMP%/opencode/reference/client_*.png) to verify camera,
  bird motion and particle behaviour instead of guessing.

## Measured decisions (F0)

- **NIF strings are CP949, not UTF-8.** A strict UTF-8 reader rejected large
  parts of `reschar` (hair and outfit NIFs). The measured decision is to keep
  the bytes with a lossy decode but count every such string in the reader and
  record `string_non_utf8` as a documented field on the owning block. The
  block stays `Evaluated` because its other fields are applied. An invalid
  string is never silently swallowed and never rejects the file.
- **Corpus numbers after the NIF rescue:** 36.800 files accounted, 36.796
  parsed, 3 documented gaps, 1 rejection. All 9.236 NIFs parse and all 477
  SHN files read. The only remaining rejection is
  `ressound/Sample Music.wav`, which is not a RIFF container.
- **The F1.5 reason audit was a waypoint, not the end state.** The 180
  rejected KFs were a missing `Phase` field in `NiControllerSequence`; the
  165 others were two BSpline interpolator types. Both became typed readers.
  `NIF_STRING_LENGTH_DESYNC`, `NIF_DESYNC`, `NIF_TRUNCATED` and
  `NIF_UNSUPPORTED_BLOCK` were then resolved by the parallel NIF rescue:
  10.1 conditional fields, version-specific modifier bodies and opaque
  byte-preserving blocks for schemas that are not public. Those reason IDs
  are still defined but no longer appear in the report.
- `SHN_ALTERNATE_CONTAINER`, `SHN_ROW_DATA_SHORT`, `QUEST_CONTAINER` and
  `AUDIO_NOT_RIFF` replaced names that described fields or guesses.
- The unified sweep replaces the old per-format CLI checks as the gate.
  Verified 2026-11-29: 36.800 files accounted, 36.796 parsed, 3 documented
  gaps, 1 honest rejection, all four `mapreport` maps clean, full
  `tools/verify` exit 0.

## Decisions (binary evidence, 2026-12-02)

- **Primary client evidence source = the 2015 binary**
  (`Legacy\Fiesta Online 2015\Fiesta Online DE\Fiesta.bin`, built 2015-04-06,
  SHA256 `0E6BC55E…`). The corpus matches its UI generation: it references
  `\Account\Exit.nif` and `\Account\SpawnAppsButton.nif` (its account screen
  has them), carries 260 window identifiers vs 115 and 111 `c*` host API
  names vs 0 exposed by the 2008 binary.
- **The 2008 W1 work is parked as profile UI 2008, not deleted.** Commit
  `9348c05` (account screen reduced to the 2008 composition) stays as the
  profile-2008 state; W1-2015 restores the 2015 panels on top of it.
- **UI profiles:** a `ui-version` key lands as groundwork (`auto` = 2015;
  `2008`; `2005` = `Legacy\Shine Online 2005\Shine.bin`, built 2005-06-30).
  The in-game UI switch is a later slice by user decision.
- **Engine semantics are profile-stable** (287 vs 288 `Ni*` classes), game
  surface is not: values from different profiles must never mix, so every
  evidence record names its binary (rule 0.3 in
  `docs/research/binary-evidence.md`).
- **Note everything:** whatever the binary yields (values, names, rules,
  paths) lands in generated inventories and evidence tables — the same
  accounting discipline as the block audits.

## Gate

`tools/verify` is the only acceptance command. It runs `cargo build
--workspace`, `cargo test -q --workspace`, `fiestadump --sweep --all` and the
four `mapreport` checks, then fails if the generated coverage report drifted.
The corpus roots come from `FIESTA_CLIENT` and `FIESTA_SERVER` (defaults point
at the canonical COMPACT install). Without those roots the full gate exits 2.

`VERIFY_LIGHT=1 tools/verify` runs build and tests only. The git hook and the
CI workflow use that path because neither has the game assets.

## Workflow

The task board in `docs/tasks/` is the only work queue. Commander writes the
task in `docs/tasks/<category>/ToDo/<id>.md`. Worker implements only that task.
Both read `docs/tasks/README.md` before they start. Active decisions go into
`docs/`, not into a task's prose. No agent pushes; integration does fetch,
rebase and push.

Standing rule: the generated corpus reports are the evidence. Before a task
cites a count, it is checked against the current sweep. For SHN that is
`shndump --inventory <COMPACT> --encoding cp949`, for NIF
`nifdump --sweep-blocks <Client>` or `fiestadump --sweep --all`, for other
formats the matching tool from `docs/formats/`. If a report drifted, fix it
first, then cite it.

## Open decisions

None. Open work lives in `docs/tasks/`. A decision that changes the
architecture gets its own task. A resolved decision is recorded in the closed
task that implemented it.
