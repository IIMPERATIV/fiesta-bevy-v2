---
id: F4-S0-S3
title: Script bridge and camera/menu command layer
category: script
status: done
closed: 2026-12-02
evidence:
  - crates/fiesta-script/src/vm.rs
  - crates/fiesta-runtime/src/script_bridge.rs
---
# F4 — Script bridge and camera/menu command layer

**Design, 2026-12-02.** This is the bridge between the original client's Lua
contract and the Rust port. It follows `docs/PLAN.md` and the rules in
`docs/tasks/project/Done/F2-authored-link-layer.md`: one typed carrier for values, no invented constants, no
silent fallbacks, `tools/verify` stays the gate.

## 0. Decisions

1. **Do not embed a general Lua 5.4 crate.** The original client ships Lua
   5.2.2 bytecode. `rlua`/`mlua` would need source decompilation and would not
   run the shipped chunks. Implement a small, typed Lua 5.2 VM in a new pure
   crate instead.
2. **The VM is data-driven, not hardcoded tutorial code.** The seven client
   scripts stay in the user's installation. They are loaded through `AssetRoot`
   like every other game file and are never committed here.
3. **One host trait is the whole engine contract.** Every `c*` name measured in
   `docs/research/lua-api.md` gets a typed `EngineCall` variant. An unmapped
   call is a typed error (`SCRIPT_UNKNOWN_HOST_CALL`), never a no-op.
4. **Bevy owns the effects.** The script crate has no Bevy dependency. It
   produces typed commands; `fiesta-runtime`/`game` apply them to resources and
   systems. This keeps the F2/F3 split intact.
5. **No new calibrated constants.** Camera thresholds, menu state names and
   timing come from script constants or NIF data. A missing required engine
   argument is `ScriptError::MissingArgument`, never a zero or `true` default.
   The one 60-frame transition not authored by the script is
   `ValueSource::Fallback { ScriptTransitionDefault }` and therefore visible.
6. **Decompilation is verification, not the runtime path.** Full Lua source is
   useful to confirm semantics and for plain `.lua` AI scripts on the server
   root; it is not required to execute the seven shipped chunks.

## 1. Measured basis

From `docs/research/client-binaries.md` and `docs/research/lua-api.md`:

- 7 `.script` chunks in `Fiesta Gamigo 2015\Fiesta Online DE\LuaScript`, all
  Lua 5.2.2 (`1B 4C 75 61 52 00 01 04 04 04 08 00 19 93 0D 0A 1A 0A`).
- 82 functions, 3,790 instructions, **21 distinct opcodes**:
  `SETTABLE 785, GETTABLE 627, GETTABUP 556, JMP 319, RETURN 296, EQ 268,
  CALL 231, NEWTABLE 220, LOADBOOL 90, LOADK 83, SETTABUP 81, CLOSURE 75,
  SETLIST 48, MOVE 30, FORPREP 15, ADD 15, FORLOOP 15, LEN 14, LT 13,
  SUB 5, LOADNIL 4`.
- Constants: 1,089 strings, 134 numbers, 106 booleans, 74 nil.
- The engine bridge is the `c*` global family: camera (`cGetCameraCtrl`,
  `cSetCameraCtrl`, `cMoveCamera`, `cResetCamera`), menus/windows
  (`cGetWin`, `cSetOpenInvenWin`, `cBlinkMainMenu`, …), input/flags, player and
  item queries, effects, and tutorial step helpers.
- Plain `.lua` on the COMPACT server defines `ObjectType` and `ReturnAI` enums
  plus AI calls (`cExecCheck`, `cAIScriptSet`, `cStaticDamage_smo`).

## 2. Crate layout

New workspace member in `Cargo.toml`, no Bevy dependency:

```
crates/fiesta-script/
  src/lib.rs        re-exports, ScriptError
  src/chunk.rs      Lua 5.2.2 chunk reader, pure &[u8] in
  src/value.rs      Value, TableId, TableStore
  src/vm.rs         interpreter for the measured 21 opcodes
  src/host.rs       EngineCall + ScriptHost trait
  src/registry.rs   load scripts via fiesta_links::AssetRoot, `require`
```

`fiesta-runtime` gets `src/script_bridge.rs` (Bevy resources/systems applying
`EngineCall` results). `game/src` gets a small `setup_script_app` next to
`setup_menu_app` (`main.rs:6376`) that registers the plugin and the
`ScriptEvent` message.

## 3. Pure types (fiesta-script)

```rust
// chunk.rs — mirrors the Lua 5.2.2 dump order exactly:
// header; function = linedefined, lastlinedefined, numparams,
// is_vararg, maxstacksize, code, constants, protos, upvalues, debug.
#[derive(Clone, Debug)]
pub struct Chunk {
    pub root: Proto,
}

impl Chunk {
    /// All prototypes in preorder, root first.
    pub fn functions(&self) -> impl Iterator<Item = &Proto>;
}

#[derive(Clone, Debug)]
pub struct Proto {
    pub linedefined: i32,
    pub lastlinedefined: i32,
    pub numparams: u8,
    pub is_vararg: bool,
    pub maxstacksize: u8,
    pub code: Vec<u32>,
    pub constants: Vec<Constant>,
    pub protos: Vec<Proto>,
    pub upvalues: Vec<UpvalueDesc>,
    pub locals: Vec<Local>,
}

pub fn parse_chunk(bytes: &[u8]) -> Result<Chunk, ScriptError>;
```

`ScriptError` is exhaustive: `BadHeader`, `Truncated`, `UnknownConstantTag`,
`UnknownOpcode(u8)`, `UnknownHostCall(&'static str)`, `BadTableKey`,
`CallArity`, `ScriptNotFound`. Unknown bytes are an error, never skipped.

```rust
// value.rs
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    Nil,
    Bool(bool),
    Number(OrderedFloat),   // f32 bits via total_cmp; no external crate
    Str(String),
    Table(TableId),
    Native(NativeFn),       // host function id
    Function(usize),        // Proto index in the loaded registry
}
```

```rust
// host.rs — the measured engine contract, grouped as in lua-api.md
#[derive(Clone, Debug)]
pub enum EngineCall {
    // camera
    GetCameraCtrl,
    SetCameraCtrl(CameraMode),
    MoveCamera { target: Vec3Data, duration: f32 },
    ResetCamera,
    IsAngleChanged(f32),
    IsZoomChanged(f32),
    // windows / menus
    GetWin(WindowId),
    GetShowWin(WindowId),
    SetOpenWindow { window: WindowId, open: bool },
    ShowWindow(WindowId),
    BlinkMenu { menu: MenuId, on: bool },
    RemoveBlinkMenu(MenuId),
    // input / flags / effects
    SetInputEnabled(bool),
    SetHideQuestGiveUp(bool),
    ShowTutorialMark(bool),
    StartTextScreenEffect(EffectId),
    StopTextScreenEffect(EffectId),
    IsEndTextScreenEffect(EffectId),
    // player / combat / items / quests
    GetMainCharHandle,
    GetCharPos,
    GetCharMode,
    GetClass,
    IsAttack,
    IsDuringMove,
    IsEquipItem(ItemId),
    IsHaveItem(ItemId),
    GetQuestStatus(QuestId),
    AckMainStep(u32),
    ScriptMsg(String),
}

pub trait ScriptHost {
    fn call(&mut self, call: EngineCall) -> Result<Value, ScriptError>;
    fn module(&self, name: &str) -> Option<&Chunk>;
}
```

The exact argument shapes above are the *first* implementation target; any Lua
call whose arity/order differs is found by the VM's `CallArity` error and fixed
against the bytecode, not guessed. `docs/research/lua-api.md` remains the
authoritative name list.

Supporting types are plain Rust enums/newtypes in `host.rs`, not new constants:

```rust
pub struct Vec3Data { pub x: f32, pub y: f32, pub z: f32 }
pub enum CameraMode { Orbit, Preview, Menu, Authored }  // matches existing 3 cameras
pub struct WindowId(pub &'static str);   // e.g. "InvenWin", "SkillWin"
pub struct MenuId(pub &'static str);     // e.g. "MainMenu", "QuestAccept"
pub struct ItemId(pub u32);
pub struct QuestId(pub u32);
pub struct EffectId(pub &'static str);
pub struct Transition { pub duration: f32, pub easing: &'static str }
```

`OrderedFloat` is a local wrapper storing `f32::to_bits()` with `total_cmp`,
so `Value` can be `Hash + Eq` for table keys without adding a dependency.

## 4. VM execution model

- `Vm::new(host)`, `Vm::load(chunk)` registers protos, `Vm::call_global(name, args)`
  starts a script entry point (`Init`, `Main`, `AckMainStep`, …).
- Registers are `Vec<Value>` per frame, sized by `Proto::maxstacksize`.
- Upvalues follow Lua 5.2 `instack`/`idx`; `_ENV` is upvalue 0 of the root proto.
- `GETTABUP`/`SETTABUP` resolve globals through `_ENV`; `GETTABLE`/`SETTABLE`/
  `NEWTABLE`/`SETLIST` use `TableStore`. This covers the four hottest opcodes.
- Control flow: `JMP` with `sBx`, `EQ`/`LT` comparisons, `FORPREP`/`FORLOOP`
  numeric loops, `CALL`, `CLOSURE`, `RETURN`.
- `require` is implemented by `ScriptHost::module` against the seven installed
  chunks; `math`/`os` are small host tables with only the names actually used.
- Host calls are deterministic and side-effect-free from the VM's point of view;
  they push a `ScriptEvent` into a queue the Bevy side drains each frame.

## 5. Bevy integration

`fiesta-runtime::script_bridge` inserts:

```rust
#[derive(Resource, Default)]
pub struct CameraControl {
    pub mode: CameraMode,
    pub target: Option<Vec3>,
    pub distance: f32,       // ValueSource<f32> values are resolved before this
    pub yaw: f32,
    pub pitch: f32,
    pub transition: Option<Transition>,
}

#[derive(Resource, Default)]
pub struct WindowState {
    pub open: HashSet<WindowId>,
    pub blinking: HashSet<MenuId>,
    pub input_enabled: bool,
}

#[derive(Message, Clone)]
pub struct ScriptEvent(pub EngineCall);
```

Systems, in `PostUpdate` after the existing camera systems:

1. `drain_script_events` — consumes `ScriptEvent`, mutates `CameraControl`
   and `WindowState`, queues player/effect requests for the owning scene.
2. `apply_camera_control` — the single place where `CameraControl` writes
   Bevy camera transforms. It reads/writes the same state that `orbit_camera`
   (`main.rs:3592`), `orbit_preview_camera` (`main.rs:3643`) and the menu rig
   (`main.rs:5245`, `6285`) use today. Those three systems become consumers of
   `CameraControl` instead of owning yaw/pitch/distance directly.
3. `apply_window_state` — drives `ui::UiPanels` (`ui.rs:59`) and the authored
   NIF shape states through `ui::apply_ui_state` (`ui.rs:217`), which today is
   only called under `--debug`.

`game/src/main.rs` keeps scene composition. `setup_script_app` mirrors
`setup_menu_app` at line 6376: `add_message::<ScriptEvent>()`,
`init_resource::<CameraControl>()`, `init_resource::<WindowState>()`, insert
the host, and add the three systems with `run_if(in_state(AppMode::Map).or(...))`.
`despawn_scene` (line 597) resets the new resources alongside `MapAnimations`
and `MenuScene`.

## 6. Migration order and gates

| Slice | Content | Gate |
|---|---|---|
| S0 | `fiesta-script` crate, `chunk.rs`, unit tests against all 7 installed scripts; 21-opcode coverage assertion | `cargo test -p fiesta-script`, no Bevy in `cargo tree -p fiesta-script` |
| S1 | `value.rs`, `TableStore`, `vm.rs`; execute `Tutorial.script` with a stub host | every script runs to `RETURN` with no unknown opcode |
| S2 | `host.rs`, all `EngineCall` variants, `registry.rs` via `AssetRoot`; stub host replaced by typed events | every measured `c*` name resolves; unknown calls error |
| S3 | `fiesta-runtime::script_bridge`, camera/window resources; `game` plugin and scene hooks | existing menu/map captures unchanged; new `--script` run advances a tutorial step |
| S4 | Full tutorial/newbie flow, plain server AI scripts as data | headless capture of a scripted camera move and menu blink; `tools/verify` green |

S0-S2 are pure Rust and can land without touching `main.rs`. S3 is the only
slice that changes existing camera/UI behavior, so it must preserve every
current headless capture.

**S0 status (2026-12-02): implemented.** `crates/fiesta-script` is a workspace
member with no dependencies. `parse_chunk` validates the 5.2.2 header, walks
all prototypes and rejects bad counts instead of allocating. Four tests pass:
a synthetic minimal chunk, header/truncation rejection, implausible counts, and
the installed-script histogram. The last one is skipped unless
`FIESTA_LUA_SCRIPT_DIR` points at the installed `LuaScript` folder:

```bash
FIESTA_LUA_SCRIPT_DIR=".../Fiesta Online DE/LuaScript" cargo test -p fiesta-script
```

Measured on the 2015 install: 7 files, 82 functions, 3,790 instructions,
21 opcodes, constants 1,089/134/106/74. `cargo test -q --workspace` is green.

**S1 status (2026-12-02): implemented.** `value.rs` has a hashable number
wrapper, `Table`/`TableStore` with 1-based array keys and S1 stub tables;
`vm.rs` implements exactly the 21 measured opcodes with frames, upvalues,
tables, numeric loops and calls. `Vm::run_root` defines the chunk's globals,
`call_global` invokes a callable global, `executed()` reports the opcode
histogram. `StubHost` records host names and returns `0.0` so numeric loops
stay bounded. The test runs all seven installed scripts and their callable
globals: no unknown opcode, all 21 opcodes exercised, `cargo test -q --workspace`
green, `fiesta-script` still has no dependencies.

S1 simplifications to close in S2: upvalues are captured by value instead of
as open stack cells; missing table keys on stub tables answer with a callable
name; `Value::Stub` coerces to `0` for numeric loops. The host boundary in S1
is `fn invoke(&mut self, name: &str, args: &[Value])`; S2 replaces it with the
typed `EngineCall` variants above.

**S2 status (2026-12-02): implemented.** `host.rs` defines `EngineFn` with all
**98** measured `c*` names and `EngineCall { function, args }`; unmapped `c*`
names return `ScriptError::UnknownHostCall` instead of silently succeeding.
`registry.rs` loads the seven shipped scripts through `fiesta_links::AssetRoot`;
`Vm::with_registry` runs `require("common")` etc. in the same `_ENV` and returns
`true`, exactly as these chunks expect. `RecordingHost` replaces `StubHost` and
records typed calls. The test uses `FIESTA_CLIENT_DIR` (client root, not the
`LuaScript` folder) and confirms all 98 names map, all seven modules load,
Tutorial runs with no unknown opcode, and every recorded call has a known
variant. `fiesta-script` still has **no Bevy dependency**; its only dependency
is the pure `fiesta-links` crate. `cargo test -q --workspace` is green both
with and without the environment variables (installed-script tests skip).

S2 simplifications for S3: arguments are still `Vec<Value>` rather than typed
camera/window payloads; `math`/`os` remain stub tables; upvalues are still
captured by value.

**S3 status (2026-12-02): implemented.** `fiesta-runtime::script_bridge` owns
`CameraControl`, `WindowState`, `ScriptEvent`, the `ScriptCamera` marker,
`EventHost`, `ScriptRunner` and `ScriptBridgePlugin` (installed inside
`FiestaRuntimePlugin`). Typed calls map to camera look-at and window/blink
state; `apply_camera_control` runs in `PostUpdate` only while a script has
marked the control active, so every existing capture is unchanged without
`--script`. `game/src/main.rs` adds the `--script` flag, `setup_script_app`,
`bootstrap_scripts` (`Init` then `Main` on the Tutorial module) and
`pump_script_calls`; the map camera carries `ScriptCamera`.

The VM's upvalue cells changed from `Rc<RefCell<_>>` to `Arc<Mutex<_>>` so
`ScriptRunner` can be a Bevy `Resource` (`Send + Sync`).

Verification: `cargo build --workspace` and `cargo test -q --workspace` are
green; a new runtime test loads Tutorial through `FIESTA_CLIENT_DIR` and
asserts engine calls were recorded; a headless
`--script --menu --capture-frame 1 --exit-frame 2` run completed without script
errors. Remaining for S4: typed argument payloads, actual UI visibility from
`WindowState`, server-side AI scripts and the full tutorial step flow.

**S4a status (2026-12-02): implemented.** Spec: `docs/tasks/script/Done/F4-script-state.md`.
`WindowState` now carries typed `WindowId`, `MenuId` and `LockId` sets instead
of script strings. `apply_engine_call` matches by `EngineFn`, covers all **98**
measured calls and returns `ScriptError::UnsupportedCall` for anything
unclassified; there is no empty arm left. Queries (`cGet*`/`cIs*`) are answered
from a `ScriptWorld` snapshot; a query without backing state is
`ScriptError::MissingWorldState`, never `0`. `ScriptRunner::apply_pending`
applies calls between entry points, so `Main` sees what `Init` changed.
`ScriptWindow(WindowId)` plus `apply_window_state` bind one authored scene
surface to the state; blink uses the marked `NoAuthoredUnit` half-period (U3).

Measured headless proof on the installed client (corrected in S4b): the 22
setup calls come from the first **map** tick, when the client has primed the
step state. The resulting state is `open={}` with `flags={NpcName}`,
`locked={ItemSell, ItemShop, SkillShop, StoneShop, QuestGiveUp}`. The earlier
`--menu` measurement was produced by two VM bugs; see `F4-tutorial.md`.

**S4b status (2026-12-02): implemented.** Spec: `docs/tasks/script/Done/F4-tutorial.md`.
The tutorial step machine runs: `Main(handle)` drives `StepControl`, the client
primes `InitStep`/`MainStep`/`SubStep`, and the measured
`cMoveCamera(6480, 10445, 230, 30, 350)` and `cMoveMainChar(6494, 10259, 0)`
are applied on the map. Two VM defects found by running the scripts are fixed:
comparison fallthrough onto the paired `JMP`, and Lua returns writing into the
grand-caller. The host now supports multi-value returns (`cGetWin`). Server AI
scripts are read as data in the new `fiesta-server` crate: 30 measured calls,
comments and strings stripped, unknown names reported, `.luac` twins documented
as Lua 5.1.

Still open after S4: the tutorial waits at the first NPC dialog (quest slice),
`cGetCharPos` needs a table-returning host, and the visible `cBlinkMainMenu`
needs the in-world HUD NIFs.

## 7. Verification

- Parser test: all 7 chunks parse; header version `0x52`; opcode histogram
  equals the measured 21 opcodes; constants count matches 1,089/134/106/74.
- VM test: each script's declared entry point returns; no `UnknownOpcode`;
  table-heavy `TutorialData` round-trips its authored values.
- Host test: all names from `docs/research/lua-api.md` map to `EngineCall`;
  an unknown name produces `SCRIPT_UNKNOWN_HOST_CALL`.
- Bevy test: `--script --capture-frame N --exit-frame M` produces a capture
  where `CameraControl` changed; without `--script`, existing captures stay
  byte-for-byte stable.
- `tools/verify` remains the single gate; the new tests run under
  `cargo test -q --workspace`.

## 8. Why this order, and where decompilation fits

A VM is the shortest path to *running the shipped scripts*, because the opcodes
actually used are a small subset and the bytecode is available. Decompilation
to Lua source is still worth doing **after S1**, for three reasons: it confirms
what each `c*` call means (especially camera and menu argument order), it gives
readable tutorial step tables for review, and it recovers the plain AI scripts
that are only present as `.luac` on the server root. The decompiled output is
verification material and stays out of the repository.

Once S3 is green, "all scripts working" means: the seven client chunks run
unchanged against the typed host, and the server AI scripts run against the
same `EngineCall` surface with locally simulated rules.
