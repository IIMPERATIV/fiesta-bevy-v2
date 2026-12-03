---
id: F4-S4B
title: Tutorial step machine and server AI data
category: script
status: done
closed: 2026-12-02
evidence:
  - crates/fiesta-script/src/vm.rs
  - crates/fiesta-script/src/host.rs
---
# F4/S4b: tutorial step machine and server AI data

Stand: 2026-12-02. Follows `F4-script-state.md` (S4a) and closes S4.

## 1. Measured basis

Disassembly of the shipped chunks with `tools/research/lua_script_dump.py` and
the raw constants:

- `Tutorial.Main(handle)` (lines 443-450) is the whole driver:
  `GetVar(handle)` → `state.StepControl(state)` → `state.StepFunc(state)`.
- `Tutorial.GetVar` (414-438) creates `DataContainer[handle]` and fills
  `Name`, `Data`, `StepControl`, `StepFunc`, `UpdateStep`, `MainStep`,
  `SubStep`, `WaitStep`, `ChangeStep`.
- `Tutorial.StepControl` (478-518) gates on `state.InitStep ~= nil`. That field
  is **never written by any script**; the client owns it. It then calls
  `Init(state)` once (`InitComplete`), sets
  `StepFunc = FuncSequence[MainStep][SubStep]`, runs it and advances.
- `TutorialFunc.Init` (10-55) emits 22 `c*` calls and reads
  `state.Data.CharInfo.Main.Handle` / `.Class`.
- `TutorialFunc.MoveCamera` (243-272) calls
  `cMoveCamera(x, y, angle_xz, angle_y, dist)` from `Data.CameraInfo`; the
  measured values on the tutorial map are `(6480, 10445, 230, 30, 350)` and
  `(6494, 10259, 230, 30, 250)`.
- `TutorialFunc.MoveMainChar` (304-331) calls `cMoveMainChar(x, y, z)`;
  measured `(6494, 10259, 0)` and `(6491, 10138, 0)`.
- `TutorialFunc.OpenNPCDialog` uses `cGetWin(name)` as a two-value call:
  `(true, name)` until the window exists, then `cGetShowWin(name)`.
- Server AI: `9Data/Shine/AIScript` has 4 plain `.lua` files and 2 `.luac`
  twins. The plain files call **30** distinct `c*` functions. The twins are
  **Lua 5.1** chunks (`0x51`), not 5.2.2.

## 2. Two VM defects this slice had to fix

Both were invisible to the S1 test, which only asserted "no unknown opcode".

1. **Comparison fallthrough.** `EQ`/`LT` are paired with a `JMP`. When the
   comparison says "do not jump", the paired `JMP` must be skipped. The VM
   executed it, which inverted every `if` in every script. Symptom: `GetVar`
   returned `nil` and never created the state table.
2. **Return base.** `OP_RETURN` popped the callee, then wrote results into
   `frames.len() - 2`, i.e. the grand-caller. Symptom: `Main` called `GetVar`,
   got the table, and the table never landed in `Main`'s register.

Both are fixed in `crates/fiesta-script/src/vm.rs`; the tutorial regression
test fails without them.

## 3. What S4b adds

- `fiesta-script`: `ScriptHost::call` returns `Vec<Value>` (multi-return),
  `Vm::global` / `set_global_field` / `global_field`, and an optional
  function-entry trace (`Vm::set_trace`).
- `fiesta-runtime`:
  - `CameraMove` and `CameraControl.request`: the measured five-argument
    camera call, consumed once by the scene camera.
  - `PlayerMotion`: `cMoveMainChar` target in map units.
  - `prime_tutorial(runner, handle, step)`: writes the client-owned
    `InitStep`, `MainStep`, `SubStep`, `UpdateStep`.
  - `ScriptRunner::call_tutorial_main`, `set_state_field`, `state_field`.
  - `cGetCurTime`, `cGetMainCharHandle`, `cGetClass`, `cGetCharMode`,
    `cIsDuringMove`, `cIsAttack`, `cGetWin` answer from `ScriptWorld`.
  - The `ScriptEvent` message path is gone; `apply_pending` is the single
    application path.
- `game`:
  - `drive_script_tutorial` runs only in `AppMode::Map`, starts the tutorial
    clock at map entry and ticks `Main(1)` every frame.
  - `apply_script_camera` maps `(angle_xz, angle_y, dist)` onto `OrbitCamera`
    (degrees). The anchor `(x, y)` is logged but not applied: the map camera
    follows the player, so a fixed world anchor would fight the follow target.
  - `apply_script_player` maps `(x, y, z)` to Bevy `(x, y, -z)`.
- `fiesta-server` (new crate): `AiFn` with the 30 measured calls,
  `parse_ai_script`, `load_ai_scripts`, comment/string stripping, unknown names
  kept in `AiScript::unknown`.

## 4. Unverified units

- `angle_xz` / `angle_y` are treated as **degrees**. The measured values
  (`230`, `30`) only make sense as degrees on the map; there is no authored
  unit. Recorded here, not hidden in code.
- `cGetCurTime` is treated as **milliseconds**. The tutorial's
  `STEP_WAIT_TIME` is 75, which is plausible in ms.

## 5. Gate

- `cargo test -p fiesta-runtime` with `FIESTA_CLIENT_DIR`: the tutorial reaches
  `cMoveCamera(6480, 10445, 230, 30, 350)` and
  `cMoveMainChar(6494, 10259, 0)`.
- `cargo test -p fiesta-server` with `FIESTA_SERVER_DIR`: 30 calls measured,
  no unknown, `.luac` proven to be Lua 5.1.
- Headless: `--map eld --script --debug` logs the camera and player moves and
  captures the authored camera angle; without `--script` every capture is
  unchanged.
- `tools/verify` green.

## 6. Still open after S4

- The tutorial stalls at the first NPC dialog: `NPCDialogWin` has no port yet.
  That is the quest/NPC slice, not a script-bridge gap.
- `cGetCharPos` returns a table and no host can build one yet. The tutorial
  steps that need the character position wait for the gameplay slice.
- `cBlinkMainMenu` fires only after the dialog steps; the visible blink needs
  the in-world HUD NIFs.
