---
id: F4-LOGIN
title: Account screen (fresh menu layer)
category: ui
status: done
closed: 2026-12-03
evidence:
  - game/src/menu
  - docs/generated/UI_WINDOW_XREFS-2015.md
---
# F4/login: the account screen (fresh menu layer)

Stand: 2026-12-03. The account screen is a **new implementation** in
`game/src/menu/`. The old menu layer (`ui.rs`, `fonts.rs`, `scene_actor.rs`,
`particles.rs`, `ambience.rs`, `bgm.rs`) was removed as old project code;
nothing here reuses it. The engine crates (`fiesta-nif`,
`fiesta-runtime`) provide parsing and scene building.

## 1. Module map

| File | Role |
|---|---|
| `menu/mod.rs` | plugin, cameras, canvas setup, account composition |
| `menu/layout.rs` | canvas 1024x768, measured/fallback placements, coordinate mapping |
| `menu/panels.rs` | NIF panels -> screen-space shapes with hit regions and state tokens |
| `menu/scene.rs` | `LoginBackground.nif`: geometry, camera, lights, node animation, effect tracks |
| `menu/particles.rs` | NIF particle systems: authored recipes, simulation, soft sprites |
| `menu/decor.rs` | vignette, publisher bar band and corpus bar art |
| `menu/account.rs` | account state machine, typed input, variant visibility, app events |

## 2. Composition (2015 client evidence)

The account screen loads exactly these authored NIFs (the 2015 client
references them by literal path; `Option.nif`, `OptionSet.nif` are
referenced by neither client, and `LogIn.nif` is not part of the 2015
composition):

| File | Role |
|---|---|
| `LoginBackground.nif` | 3D scene: camera rail, temple, clouds, embedded logo |
| `LoginInputPanel.nif` | name/password, OK/Quit, Register, Forgot Password |
| `LoginServerList.nif` | the server book (9 authored rows, population icons, Join) |
| `Exit.nif` | `WorldSelectExitWin`, the world-select exit dialog |
| `SpawnAppsButton.nif` | `SpawnAppsWin`, the sign-up button (loaded, gated) |

Panel geometry is measured from the files (`ID` 46..194 x 53..70 etc.).
The account canvas is the authored 1024x768 design size (the client scales
it; float constant `0x3F47EF9E` = 800/1024).

## 3. Placement

- **Input panel: measured.** The running 2015 client at 1024x768 puts the
  panel at **(731.5, 435.5)**: the `ID`/`Password` boxes sit at
  (775..931, 485..509) and (775..931, 564..588), the NIF centres are
  (120, 61.5)/(120, 140.5), and the 79 px spacing equals the NIF difference
  (1:1). `layout::INPUT_ORIGIN` is `ValueSource::Measured`.
- **Server book, exit dialog, sign-up button: marked U7 fallbacks.** The
  world select needs a login server to observe; the client's own triggers
  are not extractable offline. The book is centred, the exit dialog sits at
  (420, 320), the sign-up button at (16, 730) and is hidden by default (the
  running client does not show it on the account screen).
- The client computes layout at runtime: no engine layout, no NIF offsets,
  no layout file, no position literals (byte scan negative). See
  `docs/research/binary-evidence.md` W1-2015.

## 4. Background scene

- **The look-at rig is part of node animation, not a camera special case.**
  `NiLookAtInterpolator` on `LOGIN_BG_1_C` is evaluated in
  `fiesta_runtime::map_animation` after the transform tracks: the rail
  translation and the aim target produce the node's local rotation, and the
  whole subtree follows (the embedded logo and the bird are children of the
  rig). `scene_camera` still extracts the `NiCamera` frustum and the same rail
  for the render camera; the rig subtree is the single source of its world.
- **Authored node tracks are evaluated for every scene part** each frame;
  `NiBillboardNode` parts are oriented after their animated world (mode 1/4
  yaw only per `billboardUp`, others face fully). Skinned parts carry only the
  NIF -> Bevy orient on the entity; the skeleton deformation already returns
  NIF-space vertices, so adding the node world would transform the bird twice.
- **Visibility and culling are runtime state.** `NiVisController` keys and
  `NiAVObject.flags & 0x0001` (APP_CULLED) feed `NodeAnimation::visible`;
  APP_CULLED parts are still built and stay hidden until a controller shows
  them (they are no longer silently discarded).
- **Multi-target transform controllers are applied:** the track of the
  controlled bone is copied to every authored extra target (1,123 character
  NIFs use this block in the 2015 corpus).
- **Particles are implemented fresh:** every authored `NiParticleSystem`
  reads its emitter, birth rate (`NiPSysEmitterCtlr`), gravity, fade, colour
  keys and seeds from `fiesta_runtime::nif_particles`. Emitted and seed
  particles are simulated as soft generated sprites, local-space systems
  follow their node, world-space systems stay in world space, and sprites face
  the camera. The old black-square failure mode is gone.
- **Authored lights** are spawned from the NIF (ambient on the camera, one
  directional, one spot).
- **Authored effect tracks are driven:** material alpha, texture-transform
  sweeps and morphs. The alpha controller drives material opacity only; the
  authored `NiAlphaProperty` still selects Blend/Mask/Add, so transparent
  texels (the logo background) do not turn black. This makes the embedded
  Korean Fiesta logo fade in (2.57..10.13 s) with a highlight sweep
  (11..14 s).
- **The big Latin "Fiesta" wordmark is a different asset**
  (`logo01.tga`/`logo02.tga`, absent from every install); it is **not
  substituted**. The login screen uses the embedded Korean calligraphy, which
  is the art the 2015 client shows.

## 5. Decorations

- `darkround.tga` is a 1024x768 vignette (transparent centre, alpha up to
  209): placed full-canvas, deterministic from the texture size.
- The bar band is measured (y 715..768). The 2015 `Publisher.tga` (512x32)
  carries the gamigo mark and the left copyright line; `aragon.tga` (512x32)
  carries the right OnsOn copyright line and mark. They are placed at their
  authored scale, side by side (Publisher x=0, aragon x=512, y=718).
  `age12.tga` is fully transparent in the 2015 install and is not drawn.
- The 2015 client root is the reference corpus for the menu: its
  `LoginInputPanel`/`LoginServerList` NIFs and locale textures produce the
  German labels of the 2015 DE client.

## 6. Flow and hooks

`Login` opens the server book, `Select` emits `menu::LoginEvent::Join` (the
app switches to the character scene), `Quit` exits. `Esc` on the world
select opens the authored exit dialog, `Cancel` closes it.

Headless hooks: `MENU_LOGIN_NAME`, `MENU_LOGIN_SCREEN=server`,
`MENU_LOGIN_EXIT=1`, `MENU_LOGIN_SPAWN_APPS=1`, `MENU_WINDOW=1024x768`,
`MENU_SCENE_TIME=<s>` (pin the scene clock), `MENU_UI_TRACE=1` (panels,
billboards, camera, frustum).

The headless capture path now waits for the screenshot write before
exiting; the previous fixed frame gap raced the render readback.

## 7. Not in this slice

- Server book, exit dialog and sign-up button placement stay U7 until the
  world select can be observed against a real login server.
- The top-centre Latin logo needs the missing `logo01.tga`/`logo02.tga`.
- The 2008 UI profile (previous commit `9348c05`) is parked in git history;
  the in-game UI version switch is a later slice.
- Character selection/creation screens were part of the removed old menu
  layer; they return as a fresh slice.
- Typed text uses Bevy's default font until the authored `FontSet` is
  supported again (U4 stays open).
- Old scene modules were removed as old project code: `scene_anchors`,
  `scene_kfm`, and the legacy menu camera helper (`menu_camera_rig` /
  `MenuCameraRig`). The fresh `scene_camera` replaces the latter.

## 8. Gate

- `cargo test -p fiesta-game`: layout round-trip; measured input origin;
  shape state tokens; hit testing; account flow and row variants;
  population icon default; authored-frustum projection; particle fade and
  colour keys.
- `cargo test -p fiesta-runtime`: scene-camera key sampling and quaternion
  order; texture locale fallback still covered.
- Headless captures at 1024x768: account screen, server book, exit dialog,
  spawn-apps hook, animated scene.
- `tools/verify` green.
