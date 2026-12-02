# F4/login: the authored account sequence

Stand: 2026-12-02. Replaces the placeholder launcher as the default `--menu`.
W1-2015 applied: the screen follows the 2015 client composition and the
account panel placement is measured from the running client.

## 1. Measured basis

`resmenu/account` ships 18 files. The **2015** client binary references these
account NIFs (`docs/specs/binary-evidence.md`, W1-2015):

| File | Blocks | Role |
|---|---:|---|
| `LoginBackground.nif` | 1,999 | 3D scene: clouds, temple, particles, camera rig |
| `LoginInputPanel.nif` | 37 | name/password fields, OK/Quit, Register, Forgot Password |
| `LoginServerList.nif` | 165 | the server book: 9 authored rows, population icons, Join |
| `Exit.nif` | 15 | `WorldSelectExitWin`: the world-select exit dialog (scroll) |
| `SpawnAppsButton.nif` | 15 | `SpawnAppsWin`: the sign-up button (loaded, gated) |
| `Login.tga`, `Account_SvList.tga`, `ServerList.TGA`, `SignUp.tga` | — | authored art |

Not part of the account screen in either client: `Option.nif`,
`OptionSet.nif` (no reference in the 2008 or 2015 binary). The 2015 release
does not ship `LogIn.nif`; it is the **2008 profile's** canvas layer.

Panel geometry (measured from the files):

- `LoginInputPanel`: `ID` 46..194 x 53..70, `Password` 46..194 x 132..149,
  `Login` 62..94 x 160..199, `Quit` 139..193 x 160..199,
  `Register` 91..154 x 227..242, `ForgotPW` 59..184 x 259..274.
- `LoginServerList`: rows at x 31..299, y `128 + 32 * n`; population icons at
  x 178..289; `Select` (Join) 336..691 x 174..444.
- `Exit`: dialog 108x75 (scroll art), single `Cancel` button.
- `SpawnAppsButton`: 99x32, `RegisterNor/Over/Click`.

## 2. What the sequence does

1. `--menu` (default) loads the 3D background with its authored camera rig and
   the three authored lights.
2. The account canvas is the authored 1024x768 design size (the 2015 client
   scales that layout; float constant `0x3F47EF9E` = 800/1024).
3. `LoginInputPanel` is the first screen, placed bottom-right as in the client
   (see §3). Typing fills the name and password (`Tab` switches, `Enter`
   submits, `Backspace` deletes, `Esc` clears focus).
4. `Login` with a name opens `LoginServerList`. The nine authored rows can be
   selected; the population icons are the authored `Normal` state.
5. `Select` (Join) starts the local character scene through the existing
   `MenuAction::Start`. There is no network and no account validation.
6. `Quit` exits. `Register` and `Forgot Password` report the offline portal.
7. On the server list, `Esc` opens `Exit.nif` (`WorldSelectExitWin`); its
   `Cancel` closes it. The client's own trigger for that window is not
   extracted (offline world select is unreachable).
8. `MENU_LAUNCHER=1` restores the old Bevy launcher for A/B captures.

Headless hooks: `MENU_UI_PROFILE=2008`, `MENU_LOGIN_SCREEN=server`,
`MENU_LOGIN_NAME=<name>`, `MENU_LOGIN_EXIT=1`, `MENU_LOGIN_SPAWN_APPS=1`,
`MENU_WINDOW=1024x768` (1:1 comparisons), `MENU_UI_TRACE=1` (panel roles and
bounds).

## 3. Placement: measured, not guessed

The client computes layout at runtime — the engine (Ni/Gamebryo) has no
window concept, the NIF roots sit at (0,0), no layout resource exists, and a
byte scan finds no 731.5/435.5 or centering literals. The creation arguments
are child indices, not coordinates (verified by disassembly).

**Measured account panel (2015, 1024x768):** the original client puts
`LoginInputPanel` at **(731.5, 435.5)**. Derivation: the `ID` and `Password`
field boxes sit at client pixels (775..931, 485..509) and (775..931,
564..588); the NIF field centres are (120, 61.5) and (120, 140.5); the 79 px
spacing equals the NIF difference, so the scale is 1:1. This is a
`ValueSource::Measured` value with the screenshot as evidence
(`INPUT_OFFSET_2015`).

Still marked `UiPlacementUnproven` (U7):

- `SERVER_OFFSET` (server book): the world select needs a login server; the
  book stays centered at (166.5, 131.0).
- `EXIT_OFFSET` (108x75 dialog): (420, 320), centered-ish fallback.
- `SPAWN_APPS_OFFSET` (99x32 button): (16, 730); the window is loaded but not
  shown on the account screen (the running client does not show it), so it is
  gated behind `MENU_LOGIN_SPAWN_APPS=1`.

Profile 2008 keeps its own parked fallback `INPUT_OFFSET_2008` (389.5,
244.5); profiles never mix measured and fallback values.

## 4. Texture fallback

`Exit.nif` references `Account_SvList_US.tga`, which is absent from every
install. The base `Account_SvList.tga` carries the dialog art at the same
UVs, so the loader falls back with the documented
`FallbackReason::TextureLocaleVariant` and logs the alias. No white box.

## 5. Block accounting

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

## 6. Gate

- `cargo test -p fiesta-runtime`: the audit sums to 1,999; the light count is
  exactly one ambient, one directional and one spot; the texture locale
  fallback maps `Account_SvList_US.tga` to the base texture and rejects
  non-locale suffixes.
- `cargo test -p fiesta-game`: canvas/window mapping is invertible; the 2015
  input offset is the measured (731.5, 435.5) and the 2008 one the parked
  fallback; login requires a name; Join emits `MenuAction::Start`; the exit
  dialog toggles; `SpawnAppsWin` is loaded but gated; the 2015 profile
  resolves the four authored account files, the 2008 profile its three.
- `docs/generated/UI_WINDOW_XREFS-2015.md`: 260 window identifiers.
- Headless captures at 1024x768: account, server book, exit dialog, spawn
  button hook, 2008 profile.
- `MENU_LAUNCHER=1` still starts the old launcher.
- `tools/verify` green.

## 7. Not in this slice

- The client had a real login server; this port is offline, so `Login` only
  opens the server book and `Join` starts the local game. No credentials are
  validated or stored.
- Typed text uses the engine font until the authored `FontSet` is wired for
  the account panels (U4 stays open).
- The server rows 5-8 are authored without a name texture; the book shows
  exactly what the file carries.
- Server book, exit dialog and spawn button placement stay marked U7 until
  the world select can be observed against a running login server.
- `SpawnAppsNotice.nif` exists only in the full 2015 install, not in the
  COMPACT corpus; the Register action reports the offline message.
