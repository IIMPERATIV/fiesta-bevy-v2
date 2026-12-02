# F4/login: the authored account sequence

Stand: 2026-12-02. Replaces the placeholder launcher as the default `--menu`.
W1 of `docs/specs/binary-evidence.md` applied: the screen is reduced to the
three NIFs the client binary actually loads.

## 1. Measured basis

`resmenu/account` ships 18 files. The client binary references exactly three
`\Account\*.nif` literals, so those (and their art) are the account screen:

| File | Blocks | Role |
|---|---:|---|
| `LoginBackground.nif` | 1,999 | 3D scene: clouds, temple, particles, camera rig |
| `LogIn.nif` | 13 | full 1024x768 UI canvas (`Panel`, `Plane01`) |
| `LoginInputPanel.nif` | 37 | name/password fields, OK/Quit, Register, Forgot Password |
| `LoginServerList.nif` | 165 | the server book: 9 authored rows, population icons, Join |
| `Login.tga`, `Account_SvList.tga`, `ServerList.TGA` | — | authored art used by the NIFs above |

Also in the folder but **not part of the account screen in this client
build** (no string reference and no window identifier, verified with
`tools/research/ui_xrefs.py` and a literal search of the binary):
`Option.nif`, `OptionSet.nif`, `Exit.nif`, `SpawnAppsButton.nif` and their
art (`Account_Option.tga`, `SignUp.tga`, `age12.tga`, `aragon.tga`,
`darkround.tga`, `Publisher.tga`). They are not loaded by `game/src/main.rs`.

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
2. The account canvas and the two authored panels are placed on the 1024x768
   UI camera.
3. `LoginInputPanel` is the first screen. Typing fills the name and password
   (`Tab` switches, `Enter` submits, `Backspace` deletes, `Esc` clears focus).
4. `Login` with a name opens `LoginServerList`. The nine authored rows can be
   selected; the population icons are the authored `Normal` state.
5. `Select` (Join) starts the local character scene through the existing
   `MenuAction::Start`. There is no network and no account validation.
6. `Quit` exits. `Register` and `Forgot Password` are reported as
   offline instead of pretending to work.
7. `MENU_LAUNCHER=1` restores the old Bevy launcher for A/B captures.

Headless hooks: `MENU_LOGIN_SCREEN=server`, `MENU_LOGIN_NAME=<name>`.

## 3. Placement: what the binary says, and the one open fallback

Evidence from `Fiesta.bin` (W1, `docs/specs/binary-evidence.md`):

- Both panels are created through the same chain (`0x58F630` -> `0x58C910` ->
  `0x58D410`, 110 call sites) with **window offset `(0, 0)`** — the same as
  every HUD window (`MiniMapWin`, `InventoryWin`, ...). The client does not
  carry a per-window literal for the account screen.
- The account framework scales the UI from a 1024x768 canvas
  (`0x425B60` -> `0x425420`; float constants `0x3F47EF9E` = 800/1024 and
  `0x3F560419` ~= 0.836).

What is still a marked fallback: the client's `(0, 0)` window offset is
applied by the framework's render transform, which the static analysis did
not resolve. The port therefore keeps `INPUT_OFFSET` and `SERVER_OFFSET` as
`ValueSource::Fallback { UiPlacementUnproven }` (U7 in
`docs/specs/F2.md`), centering both panels on the 1024x768 canvas.

The dynamic check is documented as blocked: the COMPACT client stops at start
with `STATUS_DLL_NOT_FOUND` (`mss32.dll` is not shipped); with the 2008 Miles
DLL from `Legacy\HK 2008` it loads but exits cleanly without a window, so it
likely needs a launcher and its server arguments.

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
- `cargo test -p fiesta-game`: canvas/window mapping is invertible, the two
  remaining U7 offsets are the documented ones, login requires a name, Join
  emits `MenuAction::Start`, and the account set resolves only the three
  authored files.
- `docs/generated/UI_WINDOW_XREFS.md` is the window-identifier xref map
  (115 identifiers, `tools/research/ui_xrefs.py`).
- Headless captures: default login screen, server book.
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
- The two panel offsets stay `UiPlacementUnproven` until the framework's
  render transform is decoded or the original client is measured directly.
