# Menu scenes: data links and reuse

This is the reference for adding another `resmenu` NIF scene. Everything here
is read from the NIF/SHN, not calibrated per scene.

## Pipeline

1. Parse the NIF with `fiesta_nif::parse` (all blocks, no per-scene skip).
2. `build_nif_parts` builds `CachedPart`s (geometry, embedded/external
   textures, materials, morph/UV controllers) plus a `NodeAnimation`.
3. Spawn one entity per part with `parent_world` (NIF z-up -> Bevy via
   `rot_z_up`).
4. `NodeAnimation.worlds(t)` drives rigid parts and the camera rig.
5. `MapAnimations` drives morph and UV tracks; the same `animate_menu_objects`
   path is used by maps, so future scenes do not need a second animation
   implementation.
6. `NiBillboardNode` descendants are tagged, turned toward the camera each
   frame and alpha-blended.
7. UI is a separate `Camera2d` overlay with `clear_color: None`.

## Camera rigs

- `LOGIN_BG_1_C` (2016: block 25) carries `NiCamera` (310).
- Its `NiTransformController` (26) uses a `NiLookAtInterpolator` (27):
  - `trans_i` -> `NiPoint3Interpolator` -> `NiPosData` = the rail
    (304 keys, 0..10.1 s).
  - `look_at` -> `LOGIN_BG_1_C.Target` (311), itself animated 0..10.1 s.
  - `roll_i = -1`: there is no authored roll track. Do not invent one.
- Controller flags `0x000c` = active + **CLAMP**. `cycle_controller_time`
  honours 0x4 (clamp), 0x2 (reverse), default (loop). This is why the intro
  ends at the temple instead of repeating the sway.
- Camera basis: `orient * RotY(180)` (Gamebryo forward -Y), measured against
  the stationary 2008 `LOGIN_BG_1_C`. `MENU_CAM_AXIS` exposes alternatives.

## Textures

- `NiPixelData` formats 0-3 are uncompressed (1 = RGBA 32-bit); 4/5/6 are
  DXT1/DXT3/DXT5. Format 1 was previously skipped and lost clouds/foliage.
- External names resolve through `resolve_texture_roots` (NIF dir, client,
  resmap/resmenu roots, prefix/extension variants, `reschar` index).
- `NiAlphaProperty` decides Mask/Blend/Opaque; billboards are forced to Blend
  because their cards rely on texture alpha.

## Object animation

- `NiTransformController` node tracks: `NodeAnimation`, 151 tracks in the
  2016 login file; flags decide loop/reverse/clamp.
- `NiGeomMorpherController`: `MapAnimations.morphs`.
- `NiTextureTransformController`: `MapAnimations.uvs`.
- `NiVisController` / `NiBoolData`: KF visibility (used for blink elsewhere).
- Still open for menus: `NiAlphaController`, `NiFlipController` and particle
  systems (`NiParticleSystem`, `NiMeshParticleSystem`). They parse but are not
  drawn yet.

## Test hooks

- `MENU_BG=<path>` loads another scene (the 2008 reference is calibration).
- `MENU_CAM_AXIS=py|ny|pz|nz` tests the camera basis; default `ny`.
- `MENU_SCENE_TIME=<s>` freezes the intro clock.
- `MENU_SCENE=0` shows the clean panel.
- `NIF_TRACE_PARTS`, `NIF_TRACE_SKIP_PARTS`, `NIF_TRACE_RIG`,
  `NIF_TRACE_ANIM`: block/track diagnostics through `nifdump`.

## Adding a scene

No constants: put the NIF path in `MenuConfig` / `MENU_BG`, then let the
pipeline read its camera, target, billboard modes, textures and controller
flags. If a block type is unsupported, add it to the parser and `nifdump`
prints instead of hardcoding a transform.

## Mode states (one process)

`AppMode` is a Bevy state: `Menu`, `Loading`, `Map`, `Character`.

- Menu interactions set `PendingSelection` (map name or class) and switch to
  `Loading`, which shows a full-screen "Loading..." overlay for three frames.
- `OnEnter(Map)` runs `prepare_map` (resolve the manifest SHMD) then
  `setup_map`; `OnEnter(Character)` runs `prepare_character` then `setup`.
- `OnExit` despawns the old scene's meshes, cameras, lights and UI panels and
  resets `MapAnimations` / `MenuScene` / `KfmPlayback`.
- All map, character and menu systems are state-scoped with `run_if(in_state(..))`.
- `F1` switches from Map/Character back to `Loading -> Menu` in the same process.
- `MENU_AUTO_MAP=<name>`, `MENU_AUTO_START=1`, `MENU_AUTO_F1=1` are headless
  test hooks that emit the same commands/keys as the UI.
- No `std::process::Command` relaunch remains.

## Remaining scene features

Audit of the 46 `resmenu` NIFs (account 8, charselect 6, charcreate 26,
Common 2, shop 4; 9,570 blocks total, all parse). Status:

| Feature | Blocks | Status |
|---|---|---|
| `NiTransformController` node tracks | 270 | done (`NodeAnimation`, cycle flags) |
| `NiGeomMorpherController` | 16 | done (`MapAnimations.morphs`) |
| `NiTextureTransformController` | 99 | done (`MapAnimations.uvs`) |
| `NiAlphaController` | 104 | done (`MapAnimations.alphas`) |
| `NiBillboardNode` | 146 | done (camera-facing, alpha) |
| `NiLookAtInterpolator` camera rig | 1 | done (generic, any target) |
| `NiParticleSystem` / `NiMeshParticleSystem` | 77 + 50 | pipeline done (`particles.rs`), modifiers partial |
| `NiPSys*` emitters/modifiers | 127 | box emitter, gravity, grow/fade, colour; spawn rate, mesh emitter, drag, collider, life-span controllers open |
| `NiAlphaController` material animation | 104 | done |
| `NiFlipController` | 2 | open |
| `NiMultiTargetTransformController` | 2 | open |
| `NiBoolTimelineInterpolator` | 1 | open |
| `NiPathInterpolator` | 5 | open (Select\* effects) |
| `NiCamera` | 7 | done (any scene) |
| `NiDirectionalLight` / `NiAmbientLight` / `NiSpotLight` | 15/8/1 | menu uses fixed ambient+directional; databinding the NIF lights is open |
| `NiSkinInstance` in menus | 2 | open (skinned meshes in LoginBackground/class_stat) |
| UI NIFs (panels, buttons) | 31 | open: screen-space placement and hit regions |

### Scene flow

Fiesta runs `account -> charselect -> charcreate` (plus `shop` for hair).
Each has its own background NIF, camera NIF and KFM animation set:

- `account/`: `LoginBackground.nif` (camera rig + particles), `LogIn.nif`,
  `LoginInputPanel.nif`, `LoginServerList.nif`, `Option.nif`.
- `charselect/`: `selectBack.nif`, `SelectPanel.nif`, `SelectCam_16_9/4_3.nif`,
  `CharSelectAni/*.kfm` (per class-sex).
- `charcreate/`: `CreatBack.nif`, `CreatPanel.nif`, `CreatCharClass.nif`,
  `CreatCharInfo.nif`, `CreatCam_16_9/4_3.nif`, `CharCreateAni/*.kfm`,
  `Effects/*.nif` (class selection effects).

The scene loader (`spawn_menu_background`) is generic: pass the NIF path and it
reads camera, target, billboards, particles, morphs, UVs and alpha. To add
`charselect`/`charcreate`, add their background NIF and camera to
`PendingSelection` and reuse the same pipeline. UI NIFs and KFM playback of
the class models are the remaining pieces.
