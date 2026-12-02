# F4/login: the authored account sequence

Stand: 2026-12-02. Replaces the placeholder launcher as the default `--menu`.

## 1. Measured basis

`resmenu/account` ships 18 files. The login sequence uses all of them:

| File | Blocks | Role |
|---|---:|---|
| `LoginBackground.nif` | 1,999 | 3D scene: clouds, temple, particles, camera rig |
| `LogIn.nif` | — | full 1024x768 UI canvas (`Panel`, `Plane01`) |
| `LoginInputPanel.nif` | 37 | name/password fields, OK/Quit, Register, Forgot Password |
| `LoginServerList.nif` | 165 | the server book: 9 authored rows, population icons, Join |
| `Option.nif` | 15 | the option button |
| `OptionSet.nif` | 39 | the options dialog (Apply/Cls/Resolution/WinMode) |
| `Exit.nif` | 15 | the exit dialog |
| `SpawnAppsButton.nif` | 15 | the portal/register button |
| `Login.tga`, `Account_SvList.tga`, `ServerList.TGA`, `Account_Option.tga`, `age12.tga`, `aragon.tga`, `darkround.tga`, `Publisher.tga` | — | authored art |

The block inventory of `LoginBackground.nif` (from `nifdump --blocks`): 254
`NiNode`, 211 `NiTriStrips`(+data), 120 `NiBillboardNode`, 154 transform
controllers, 151 transform tracks, 76 float controllers, 14 alpha controllers,
13 bool/visibility interpolators, 12 particle systems with emitters and
modifiers, 12 morph controllers, 11 texture-transform controllers, 1 camera,
1 look-at, 3 lights (1 ambient, 1 directional, 1 spot), 5 skin instances.

The panel geometry is measured from the files:

- `LoginInputPanel`: `ID` 46..194 x 53..70, `Password` 46..194 x 132..149,
  `Login` 62..94 x 160..199, `Quit` 139..193 x 160..199,
  `Register` 91..154 x 227..242, `ForgotPW` 59..184 x 259..274.
- `LoginServerList`: rows at x 31..299, y `128 + 32 * n`; population icons at
  x 178..289; `Select` (Join) 336..691 x 174..444.
- `LogIn.nif`: the full canvas 0..1024 x 0..768 (D0087).

## 2. What the sequence does

1. `--menu` (default) loads the 3D background with its authored camera rig and
   the three authored lights.
2. The account canvas and panels are placed on the 1024x768 UI camera.
3. `LoginInputPanel` is the first screen. Typing fills the name and password
   (`Tab` switches, `Enter` submits, `Backspace` deletes, `Esc` clears focus).
4. `Login` with a name opens `LoginServerList`. The nine authored rows can be
   selected; the population icons are the authored `Normal` state.
5. `Select` (Join) starts the local character scene through the existing
   `MenuAction::Start`. There is no network and no account validation.
6. `Quit` exits. `Register`, `Forgot Password`, `Option` and `Apply` are
   reported as offline/not ported instead of pretending to work.
7. `MENU_LAUNCHER=1` restores the old Bevy launcher for A/B captures.

Headless hooks: `MENU_LOGIN_SCREEN=server`, `MENU_LOGIN_NAME=<name>`,
`MENU_LOGIN_OPTIONS=1`.

## 3. Placement is a marked fallback

The NIF roots sit at the origin; the original client positions the windows in
C++. Every panel offset is therefore `ValueSource::Fallback {
UiPlacementUnproven }` (U7 in `docs/specs/F2.md`): input panel centred,
server book centred, Option bottom-right, portal button bottom-left, dialogs
over the centre. At 1024x768 the canvas and panels line up exactly.

## 4. Block accounting

`fiesta_runtime::scene_light::audit_scene` counts every block of a loaded
scene as `Rendered`, `Evaluated` or `Documented`. Measured for the login
scene:

```
1999 blocks: 432 rendered, 1376 evaluated, 191 documented
```

Rendered = geometry with a built part, geometry data, particle systems/data,
lights. Evaluated = nodes, controllers, controller data, properties, textures,
camera. Documented = extra data without coordinates (152 `NiStringExtraData`),
particle colliders (not simulated), and `NiSkinPartition` (the static bind
pose does not need the partition map). The three counts always sum to the
block count; `MENU_TRACE_BLOCKS=1` prints the table.

Still open in this file: the five skin instances render in their authored bind
pose (no KF drives them in the login scene), and the mesh-particle system is
counted but not simulated. Both are listed here, not hidden.

## 5. Gate

- `cargo test -p fiesta-runtime`: the audit sums to 1,999; the file has exactly
  one ambient, one directional and one spot light.
- `cargo test -p fiesta-game`: canvas/window mapping is invertible, the U7
  offsets are the documented ones, login requires a name, Join emits
  `MenuAction::Start`, Option/Cancel toggles.
- Headless captures: default login screen, server book, options dialog.
- `MENU_LAUNCHER=1` still starts the old launcher.
- `tools/verify` green.

## 6. Not in this slice

- The client had a real login server; this port is offline, so `Login` only
  opens the server book and `Join` starts the local game. No credentials are
  validated or stored.
- Typed text uses the engine font until the authored `FontSet` is wired for
  the account panels (U4 stays open).
- The server rows 5-8 are authored without a name texture; the book shows
  exactly what the file carries.
- `Exit.nif` is loaded and ready but no in-game control opens it yet.
