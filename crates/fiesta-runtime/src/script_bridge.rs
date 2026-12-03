//! Bevy side of the script bridge (F4/S3, state binding F4/S4a).
//!
//! The pure `fiesta-script` crate decodes the shipped Lua chunks and emits
//! typed `EngineCall`s. Here they become typed state: camera control, the
//! window/menu state and a request queue for scenes that do not exist yet.
//! Nothing changes unless a script actually emits an event, so every existing
//! headless capture stays byte-for-byte stable without `--script`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use bevy::prelude::*;
use fiesta_links::{FallbackReason, ValueSource};
use fiesta_script::{EngineCall, EngineFn, ScriptError, ScriptHost, ScriptRegistry, Value, Vm};

/// Blink half-period. The client cadence is C++ code, not data (`U3` in
/// `docs/tasks/project/Done/F2-authored-link-layer.md`), so it stays a marked fallback instead of a hidden
/// constant.
pub const SCRIPT_BLINK_HALF_PERIOD: ValueSource<f32> = ValueSource::Fallback {
    value: 0.5,
    reason: FallbackReason::NoAuthoredUnit,
};

/// Window tokens used by the shipped scripts and the `c*` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WindowId {
    CharWin,
    InvenWin,
    QuestWin,
    SkillWin,
    ShopWin,
    ItemShop,
    SkillShop,
    StoneShop,
    NpcDialog,
    QuestConditionWin,
    BoxAnnounceWin,
    TextBoxMsgWin,
    HelpWin,
    AnnounceWin,
    QuestNewsWin,
    MiniMapSideWin,
    BasicInfo,
    Interface,
    HpBar,
    NpcName,
    PlayGuide,
    FreeStat,
    FullMap,
    MiniHouseMenu,
    CharInfoView,
    ShortCut,
}

impl WindowId {
    /// The script token. `cGetShowWin` passes these as strings; the other
    /// calls carry them in their name. Matching is case-insensitive.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CharWin => "CharWin",
            Self::InvenWin => "InvenWin",
            Self::QuestWin => "QuestWin",
            Self::SkillWin => "SkillWin",
            Self::ShopWin => "ShopWin",
            Self::ItemShop => "ItemShop",
            Self::SkillShop => "SkillShop",
            Self::StoneShop => "StoneShop",
            Self::NpcDialog => "NPCDIALOG",
            Self::QuestConditionWin => "QuestConditionWin",
            Self::BoxAnnounceWin => "BoxAnnounceWin",
            Self::TextBoxMsgWin => "TextBoxMsgWin",
            Self::HelpWin => "HelpWin",
            Self::AnnounceWin => "AnnounceWin",
            Self::QuestNewsWin => "QuestNewsWin",
            Self::MiniMapSideWin => "MiniMapSideWin",
            Self::BasicInfo => "BasicInfo",
            Self::Interface => "Interface",
            Self::HpBar => "HPBar",
            Self::NpcName => "NPCName",
            Self::PlayGuide => "PlayGuide",
            Self::FreeStat => "FREESTATVIEW",
            Self::FullMap => "FULLMAP",
            Self::MiniHouseMenu => "MINIHOUSEMENU",
            Self::CharInfoView => "CHARINFOWIN",
            Self::ShortCut => "ShortCut",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let lower = name.to_ascii_lowercase();
        Some(match lower.as_str() {
            "charwin" => Self::CharWin,
            "invenwin" => Self::InvenWin,
            "questwin" => Self::QuestWin,
            "skillwin" => Self::SkillWin,
            "shopwin" => Self::ShopWin,
            "itemshop" => Self::ItemShop,
            "skillshop" => Self::SkillShop,
            "stoneshop" => Self::StoneShop,
            "npcdialog" | "npcdialogwin" => Self::NpcDialog,
            "questconditionwin" => Self::QuestConditionWin,
            "boxannouncewin" => Self::BoxAnnounceWin,
            "textboxmsgwin" => Self::TextBoxMsgWin,
            "helpwin" => Self::HelpWin,
            "announcewin" => Self::AnnounceWin,
            "questnewswin" => Self::QuestNewsWin,
            "minimapsidewin" => Self::MiniMapSideWin,
            "basicinfo" => Self::BasicInfo,
            "interface" => Self::Interface,
            "hpbar" => Self::HpBar,
            "npcname" => Self::NpcName,
            "playguide" => Self::PlayGuide,
            "freestatview" | "freestat" => Self::FreeStat,
            "fullmap" | "fullmapwin" => Self::FullMap,
            "minihousemenu" | "minihousemenuwin" => Self::MiniHouseMenu,
            "charinfowin" | "charinfoview" => Self::CharInfoView,
            "shortcut" => Self::ShortCut,
            _ => return None,
        })
    }

    /// Authored HUD NIF for the windows that ship one under `resmenu/game`.
    /// The name match is literal; windows without an authored file return
    /// `None` instead of a guessed path.
    pub const fn hud_nif(self) -> Option<&'static str> {
        match self {
            Self::QuestWin => Some("QuestWin.nif"),
            Self::QuestNewsWin => Some("QuestNewsWin.nif"),
            Self::NpcDialog => Some("NPCDialog.nif"),
            Self::MiniHouseMenu => Some("MiniHouseMenu.nif"),
            Self::ItemShop | Self::ShopWin => Some("Shop/ShopPanel.nif"),
            _ => None,
        }
    }
}

/// Menu surfaces with an authored blink call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MenuId {
    MainMenu,
    Effect,
    FreeStat,
    Inven,
    ItemShop,
    QuestAccept,
    ShortCut,
    Skill,
    SkillShop,
    StoneShop,
}

impl MenuId {
    /// Window a scene can tag for this blink, when the script name has one.
    pub const fn window(self) -> Option<WindowId> {
        match self {
            Self::MainMenu => None,
            Self::Effect => None,
            Self::FreeStat => Some(WindowId::FreeStat),
            Self::Inven => Some(WindowId::InvenWin),
            Self::ItemShop => Some(WindowId::ItemShop),
            Self::QuestAccept => Some(WindowId::QuestWin),
            Self::ShortCut => Some(WindowId::ShortCut),
            Self::Skill => Some(WindowId::SkillWin),
            Self::SkillShop => Some(WindowId::SkillShop),
            Self::StoneShop => Some(WindowId::StoneShop),
        }
    }

    fn blink_call(function: EngineFn) -> Option<Self> {
        Some(match function {
            EngineFn::CBlinkMainMenu => Self::MainMenu,
            EngineFn::CBlinkEffect => Self::Effect,
            EngineFn::CBlinkFreeStat => Self::FreeStat,
            EngineFn::CBlinkInven => Self::Inven,
            EngineFn::CBlinkItemShop => Self::ItemShop,
            EngineFn::CBlinkQuestAccept => Self::QuestAccept,
            EngineFn::CBlinkShortCut => Self::ShortCut,
            EngineFn::CBlinkSkill => Self::Skill,
            EngineFn::CBlinkSkillShop => Self::SkillShop,
            EngineFn::CBlinkStoneShop => Self::StoneShop,
            _ => return None,
        })
    }
}

/// Shop/inventory locks the tutorial sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LockId {
    ItemSell,
    ItemShop,
    ItemShopTab,
    ItemShopInv,
    SkillShop,
    SkillShopTab,
    SkillShopInv,
    StoneShop,
    StoneShopTab,
    StoneShopInv,
    QuestGiveUp,
}

/// Marker for the camera a running script is allowed to move.
#[derive(Component, Debug, Default)]
pub struct ScriptCamera;

/// Binds one authored scene surface to a script window. The scene decides
/// which entity carries it; the bridge only owns the state.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptWindow(pub WindowId);

/// One authored `cMoveCamera(x, y, angle_xz, angle_y, dist)`.
///
/// The script passes the anchor in map units and the view as an azimuth, an
/// elevation and a distance. The map camera is a player orbit, so the anchor
/// is reported to the scene instead of replacing the follow target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraMove {
    pub x: f32,
    pub y: f32,
    pub angle_xz: f32,
    pub angle_y: f32,
    pub dist: f32,
}

#[derive(Resource, Debug, Default)]
pub struct CameraControl {
    pub active: bool,
    /// Set by `cMoveCamera`, consumed once by the scene camera.
    pub request: Option<CameraMove>,
    pub transition_frames: u32,
}

/// `cMoveMainChar(x, y, z)` in map units.
#[derive(Resource, Debug, Default)]
pub struct PlayerMotion {
    pub move_to: Option<Vec3>,
}

#[derive(Resource, Debug)]
pub struct WindowState {
    /// Windows the script opened.
    pub open: BTreeSet<WindowId>,
    /// HUD flags without window geometry (interface, HP bar, NPC names).
    pub flags: BTreeSet<WindowId>,
    pub blinking: BTreeSet<MenuId>,
    /// Authored blink type of `cBlinkMainMenu`. The type table is C++ only.
    pub main_menu_blink: Option<i64>,
    /// Authored blink type of `cBlinkEffect`.
    pub effect_blink: Option<i64>,
    pub locked: BTreeSet<LockId>,
    /// Authored object names from `cShowGroundObject`.
    pub ground_objects: BTreeSet<String>,
    /// `cShowTutorialMark(x, y, size)`; `None` after the no-argument call.
    pub tutorial_mark: Option<[f32; 3]>,
    pub text_effect: bool,
    pub tutorial_enabled: bool,
    pub servant: bool,
    pub item_shop_tab: Option<i64>,
    pub regist_skill: Option<bool>,
    pub input_enabled: bool,
    pub newbie_tooltip_hidden: bool,
    pub messages: Vec<String>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            open: BTreeSet::new(),
            flags: BTreeSet::new(),
            blinking: BTreeSet::new(),
            main_menu_blink: None,
            effect_blink: None,
            locked: BTreeSet::new(),
            ground_objects: BTreeSet::new(),
            tutorial_mark: None,
            text_effect: false,
            tutorial_enabled: false,
            servant: false,
            item_shop_tab: None,
            regist_skill: None,
            input_enabled: true,
            newbie_tooltip_hidden: false,
            messages: Vec::new(),
        }
    }
}

/// Read-only snapshot the VM's host answers `cGet*`/`cIs*` from.
#[derive(Clone, Debug)]
pub struct ScriptWorld {
    pub open: BTreeSet<WindowId>,
    pub flags: BTreeSet<WindowId>,
    pub ground_objects: BTreeSet<String>,
    pub camera_active: bool,
    pub input_enabled: bool,
    pub tutorial_enabled: bool,
    pub text_effect: bool,
    pub servant: bool,
    /// `cGetCurTime`, milliseconds.
    pub cur_time_ms: u64,
    /// `cGetMainCharHandle`.
    pub main_char_handle: i64,
    /// `cGetClass`.
    pub class: u8,
    /// `cGetCharMode`.
    pub char_mode: i32,
    /// `cIsDuringMove`.
    pub moving: bool,
    /// `cIsAttack`.
    pub attacking: bool,
}

impl Default for ScriptWorld {
    fn default() -> Self {
        Self {
            open: BTreeSet::new(),
            flags: BTreeSet::new(),
            ground_objects: BTreeSet::new(),
            camera_active: false,
            input_enabled: true,
            tutorial_enabled: false,
            text_effect: false,
            servant: false,
            cur_time_ms: 0,
            main_char_handle: 0,
            class: 0,
            char_mode: 0,
            moving: false,
            attacking: false,
        }
    }
}

impl ScriptWorld {
    pub fn from_state(window: &WindowState, camera: &CameraControl) -> Self {
        Self {
            open: window.open.clone(),
            flags: window.flags.clone(),
            ground_objects: window.ground_objects.clone(),
            camera_active: camera.active,
            input_enabled: window.input_enabled,
            tutorial_enabled: window.tutorial_enabled,
            text_effect: window.text_effect,
            servant: window.servant,
            cur_time_ms: 0,
            main_char_handle: 0,
            class: 0,
            char_mode: 0,
            moving: false,
            attacking: false,
        }
    }

    fn visible(&self, id: WindowId) -> bool {
        self.open.contains(&id) || self.flags.contains(&id)
    }
}

/// Typed calls the scenes will consume once they exist. Nothing is dropped.
#[derive(Resource, Debug, Default)]
pub struct ScriptRequests {
    pub calls: Vec<EngineCall>,
}

/// What one call did: changed bridge state, or went to the request queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallOutcome {
    Applied,
    Queued,
}

#[derive(Clone, Debug, Default)]
pub struct EventHost {
    pub calls: Vec<EngineCall>,
    pub world: ScriptWorld,
}

impl ScriptHost for EventHost {
    fn call(&mut self, call: EngineCall) -> Result<Vec<Value>, ScriptError> {
        if is_query(call.function) {
            return answer_query(&self.world, &call);
        }
        self.calls.push(call);
        Ok(vec![Value::Nil])
    }
}

#[derive(Resource, Clone, Debug)]
pub struct ScriptConfig {
    pub enabled: bool,
    /// Prints each accepted `EngineCall` before it is applied. Only for
    /// `--debug`; the capture path stays quiet.
    pub debug: bool,
    pub client: PathBuf,
    pub module: String,
}

#[derive(Resource, Default)]
pub struct ScriptRunner {
    vm: Option<Vm<EventHost>>,
}

impl ScriptRunner {
    pub fn load(&mut self, client: PathBuf, module: &str) -> Result<(), ScriptError> {
        let registry = ScriptRegistry::from_client(client)?;
        let chunk = registry
            .get(module)
            .cloned()
            .ok_or_else(|| ScriptError::MissingModule(module.to_owned()))?;
        let mut vm = Vm::with_registry(&chunk, EventHost::default(), registry);
        vm.run_root()?;
        self.vm = Some(vm);
        Ok(())
    }

    /// Prints every Lua function entry. `--script-trace` only.
    pub fn set_trace(&mut self, trace: bool) {
        if let Some(vm) = self.vm.as_mut() {
            vm.set_trace(trace);
        }
    }

    /// Sets one field of `DataContainer[handle]`. The tutorial keeps its
    /// runtime state in that table; the client owns the fields the script only
    /// reads (`InitStep`, `MainStep`, `SubStep`, ...).
    pub fn set_state_field(&mut self, handle: f64, field: &str, value: Value) -> bool {
        let key = Value::from(handle);
        match self.vm.as_mut() {
            Some(vm) => vm.set_global_field("DataContainer", &key, field, value),
            None => false,
        }
    }

    /// Refreshes the snapshot the host answers queries from.
    pub fn set_world(&mut self, world: ScriptWorld) {
        if let Some(vm) = self.vm.as_mut() {
            vm.host_mut().world = world;
        }
    }

    /// `Main(handle)` for the tutorial. Keeps `Value` out of the game crate.
    pub fn call_tutorial_main(&mut self, handle: f64) -> Result<Vec<Value>, ScriptError> {
        self.call("Main", vec![Value::from(handle)])
    }

    pub fn call(&mut self, name: &str, args: Vec<Value>) -> Result<Vec<Value>, ScriptError> {
        let vm = self
            .vm
            .as_mut()
            .ok_or_else(|| ScriptError::MissingModule("script runner".to_owned()))?;
        vm.call_global(name, args)
    }

    pub fn take_calls(&mut self) -> Vec<EngineCall> {
        match self.vm.as_mut() {
            Some(vm) => std::mem::take(&mut vm.host_mut().calls),
            None => Vec::new(),
        }
    }

    /// Applies everything the VM queued since the last drain, in order. The
    /// caller uses this between entry calls so a later entry sees the state an
    /// earlier one produced, exactly like the client's immediate `c*` calls.
    pub fn apply_pending(
        &mut self,
        camera: &mut CameraControl,
        player: &mut PlayerMotion,
        window: &mut WindowState,
        requests: &mut ScriptRequests,
        debug: bool,
    ) -> Vec<ScriptError> {
        let mut errors = Vec::new();
        for call in self.take_calls() {
            match apply_engine_call(&call, camera, player, window, requests) {
                Ok(outcome) => {
                    if debug {
                        let verb = match outcome {
                            CallOutcome::Applied => "applied",
                            CallOutcome::Queued => "queued",
                        };
                        eprintln!("script {verb}: {}", call.function.as_str());
                    }
                }
                Err(error) => errors.push(error),
            }
        }
        errors
    }

    pub fn is_running(&self) -> bool {
        self.vm.is_some()
    }
}

/// Fields of `DataContainer[handle]` that the tutorial only reads and the
/// client writes: the start gate and the first step counter. Measured from
/// `Tutorial.StepControl` / `Tutorial.UpdateStep`.
pub fn prime_tutorial(runner: &mut ScriptRunner, handle: f64, step: f64) -> bool {
    ["InitStep", "MainStep", "SubStep", "UpdateStep"]
        .iter()
        .all(|field| runner.set_state_field(handle, field, Value::from(step)))
}

pub struct ScriptBridgePlugin;

impl Plugin for ScriptBridgePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraControl>()
            .init_resource::<PlayerMotion>()
            .init_resource::<WindowState>()
            .init_resource::<ScriptRequests>()
            .init_resource::<ScriptRunner>()
            .add_systems(PostUpdate, apply_window_state);
    }
}

fn is_query(function: EngineFn) -> bool {
    let name = function.as_str();
    name.starts_with("cGet") || name.starts_with("cIs")
}

fn missing_argument(call: &EngineCall, index: usize) -> ScriptError {
    ScriptError::MissingArgument {
        function: call.function.as_str().to_string(),
        index,
    }
}

fn required_number(call: &EngineCall, index: usize) -> Result<f64, ScriptError> {
    call.arg_number(index)
        .ok_or_else(|| missing_argument(call, index))
}

fn required_bool(call: &EngineCall, index: usize) -> Result<bool, ScriptError> {
    call.arg_bool(index)
        .ok_or_else(|| missing_argument(call, index))
}

fn required_str<'a>(call: &'a EngineCall, index: usize) -> Result<&'a str, ScriptError> {
    call.arg_str(index)
        .ok_or_else(|| missing_argument(call, index))
}

fn set_open(window: &mut WindowState, id: WindowId, open: bool) {
    if open {
        window.open.insert(id);
    } else {
        window.open.remove(&id);
    }
}

fn set_flag(window: &mut WindowState, id: WindowId, on: bool) {
    if on {
        window.flags.insert(id);
    } else {
        window.flags.remove(&id);
    }
}

fn set_lock(window: &mut WindowState, lock: LockId, on: bool) {
    if on {
        window.locked.insert(lock);
    } else {
        window.locked.remove(&lock);
    }
}

/// Answers one `cGet*`/`cIs*` call from the snapshot. A query without backing
/// state is a typed error, never a silent zero.
fn answer_query(world: &ScriptWorld, call: &EngineCall) -> Result<Vec<Value>, ScriptError> {
    let function = call.function;
    let state = match function {
        EngineFn::CGetCameraCtrl => world.camera_active,
        EngineFn::CIsOpenCharWin => world.visible(WindowId::CharWin),
        EngineFn::CIsOpenInvenWin => world.visible(WindowId::InvenWin),
        EngineFn::CIsOpenQuestWin => world.visible(WindowId::QuestWin),
        EngineFn::CIsOpenSkillWin => world.visible(WindowId::SkillWin),
        EngineFn::CIsOpenItemShop => world.visible(WindowId::ItemShop),
        EngineFn::CIsOpenSkillShop => world.visible(WindowId::SkillShop),
        EngineFn::CIsEndTextScreenEffect => !world.text_effect,
        EngineFn::CIsDuringMove => world.moving,
        EngineFn::CIsAttack => world.attacking,
        EngineFn::CGetCurTime => {
            return Ok(vec![Value::from(world.cur_time_ms as f64)]);
        }
        EngineFn::CGetMainCharHandle => {
            return Ok(vec![Value::from(world.main_char_handle as f64)]);
        }
        EngineFn::CGetClass => {
            return Ok(vec![Value::from(world.class as f64)]);
        }
        EngineFn::CGetCharMode => {
            return Ok(vec![Value::from(world.char_mode as f64)]);
        }
        EngineFn::CGetWin => {
            // `cGetWin(name)` returns `(open, name)`: the caller keeps the
            // name until the window exists, then polls `cGetShowWin`.
            let name = required_str(call, 0)?;
            let id = WindowId::from_name(name).ok_or_else(|| {
                ScriptError::MissingWorldState {
                    function: function.as_str().to_string(),
                }
            })?;
            if world.visible(id) {
                return Ok(vec![Value::Bool(false), Value::Nil]);
            }
            return Ok(vec![Value::Bool(true), Value::Str(name.to_owned())]);
        }
        EngineFn::CGetShowWin => {
            let name = required_str(call, 0)?;
            let id = WindowId::from_name(name).ok_or_else(|| {
                ScriptError::MissingWorldState {
                    function: function.as_str().to_string(),
                }
            })?;
            world.visible(id)
        }
        EngineFn::CIsBuyStone
        | EngineFn::CIsEndWar
        | EngineFn::CIsEquipItem
        | EngineFn::CIsHaveItem
        | EngineFn::CIsLearnSkill
        | EngineFn::CIsRegistSkill
        | EngineFn::CIsSelectSkill
        | EngineFn::CGetCharPos
        | EngineFn::CGetQuestStatus
        | EngineFn::CGetRemainStatPoint => {
            return Err(ScriptError::MissingWorldState {
                function: function.as_str().to_string(),
            });
        }
        _ => {
            return Err(ScriptError::UnsupportedCall {
                function: function.as_str().to_string(),
            });
        }
    };
    Ok(vec![Value::from(if state { 1.0 } else { 0.0 })])
}

/// Applies one measured call. Every `EngineFn` is classified here; a new name
/// without a behaviour returns `UnsupportedCall` instead of doing nothing.
fn apply_engine_call(
    call: &EngineCall,
    camera: &mut CameraControl,
    player: &mut PlayerMotion,
    window: &mut WindowState,
    requests: &mut ScriptRequests,
) -> Result<CallOutcome, ScriptError> {
    use EngineFn::*;
    match call.function {
        CMoveCamera => {
            // Measured signature from TutorialFunc.MoveCamera:
            // cMoveCamera(x, y, angle_xz, angle_y, dist).
            let request = CameraMove {
                x: required_number(call, 0)? as f32,
                y: required_number(call, 1)? as f32,
                angle_xz: required_number(call, 2)? as f32,
                angle_y: required_number(call, 3)? as f32,
                dist: required_number(call, 4)? as f32,
            };
            // The transition is not authored by the script. It stays a visible
            // fallback instead of a hidden default.
            camera.request = Some(request);
            camera.active = true;
            camera.transition_frames = ValueSource::Fallback {
                value: 60u32,
                reason: FallbackReason::ScriptTransitionDefault,
            }
            .value();
        }
        CResetCamera => {
            camera.active = false;
            camera.request = None;
            camera.transition_frames = 0;
        }
        CSetCameraCtrl => camera.active = required_bool(call, 0)?,
        CSetEnableInput => window.input_enabled = required_bool(call, 0)?,

        CSetOpenCharWin => set_open(window, WindowId::CharWin, required_bool(call, 0)?),
        CSetOpenInvenWin => set_open(window, WindowId::InvenWin, required_bool(call, 0)?),
        CSetOpenQuestWin => set_open(window, WindowId::QuestWin, required_bool(call, 0)?),
        CSetOpenSkillWin => set_open(window, WindowId::SkillWin, required_bool(call, 0)?),
        COpenFreeStat => set_open(window, WindowId::FreeStat, true),
        COpenPlayGuide => set_open(window, WindowId::PlayGuide, true),
        COpenQuestConditionWin => set_open(window, WindowId::QuestConditionWin, true),

        CShowCharWin => set_open(window, WindowId::CharWin, call.arg_bool(0).unwrap_or(true)),
        CShowInvenWin => set_open(window, WindowId::InvenWin, call.arg_bool(0).unwrap_or(true)),
        CShowSkillWin => set_open(window, WindowId::SkillWin, call.arg_bool(0).unwrap_or(true)),
        CShowHelpWin => set_open(window, WindowId::HelpWin, call.arg_bool(0).unwrap_or(true)),
        CShowAnnounceWin => set_open(window, WindowId::AnnounceWin, call.arg_bool(0).unwrap_or(true)),
        CShowQuestNewsWin => set_open(window, WindowId::QuestNewsWin, call.arg_bool(0).unwrap_or(true)),
        CShowMiniMapSideWin => {
            set_open(window, WindowId::MiniMapSideWin, call.arg_bool(0).unwrap_or(true))
        }

        CCloseNPCDialog => set_open(window, WindowId::NpcDialog, false),
        CCloseBoxAnnounceWin => set_open(window, WindowId::BoxAnnounceWin, false),
        CCloseQuestConditionWin => set_open(window, WindowId::QuestConditionWin, false),
        CCloseTextBoxMsgWin => set_open(window, WindowId::TextBoxMsgWin, false),
        CCloseShopWin => set_open(window, WindowId::ShopWin, false),

        CShowBasicInfo => set_flag(window, WindowId::BasicInfo, call.arg_bool(0).unwrap_or(true)),
        CShowInterface => set_flag(window, WindowId::Interface, call.arg_bool(0).unwrap_or(true)),
        CShowHPBar => set_flag(window, WindowId::HpBar, call.arg_bool(0).unwrap_or(true)),
        CShowNPCName => set_flag(window, WindowId::NpcName, call.arg_bool(0).unwrap_or(true)),
        CEnablePlayGuide => set_flag(window, WindowId::PlayGuide, required_bool(call, 0)?),
        CTutorialEnable => window.tutorial_enabled = required_bool(call, 0)?,
        CHideNewbieToolTip => window.newbie_tooltip_hidden = true,

        CBlinkMainMenu => {
            window.main_menu_blink = call.arg_number(0).map(|value| value as i64);
            window.blinking.insert(MenuId::MainMenu);
        }
        CBlinkEffect => {
            window.effect_blink = call.arg_number(0).map(|value| value as i64);
            window.blinking.insert(MenuId::Effect);
        }
        CBlinkFreeStat
        | CBlinkInven
        | CBlinkItemShop
        | CBlinkQuestAccept
        | CBlinkShortCut
        | CBlinkSkill
        | CBlinkSkillShop
        | CBlinkStoneShop => {
            if let Some(menu) = MenuId::blink_call(call.function) {
                window.blinking.insert(menu);
            }
        }
        CRemoveBlinkEffect => {
            window.blinking.remove(&MenuId::Effect);
            window.effect_blink = None;
        }
        CRemoveBlinkMainMenu => {
            window.blinking.remove(&MenuId::MainMenu);
            window.main_menu_blink = None;
        }
        CRemoveQuestBlinkEffect => {
            window.blinking.remove(&MenuId::QuestAccept);
        }

        CSetLockItemSell => set_lock(window, LockId::ItemSell, required_bool(call, 0)?),
        CSetLockItemShop => set_lock(window, LockId::ItemShop, required_bool(call, 0)?),
        CSetLockItemShopTab => set_lock(window, LockId::ItemShopTab, required_bool(call, 0)?),
        CLockItemShopInv => set_lock(window, LockId::ItemShopInv, required_bool(call, 0)?),
        CSetLockSkillShop => set_lock(window, LockId::SkillShop, required_bool(call, 0)?),
        CSetLockSkillShopTab => set_lock(window, LockId::SkillShopTab, required_bool(call, 0)?),
        CLockSkillShopInv => set_lock(window, LockId::SkillShopInv, required_bool(call, 0)?),
        CSetLockStoneShop => set_lock(window, LockId::StoneShop, required_bool(call, 0)?),
        CSetLockStoneShopTab => set_lock(window, LockId::StoneShopTab, required_bool(call, 0)?),
        CLockStoneShopInv => set_lock(window, LockId::StoneShopInv, required_bool(call, 0)?),
        CSetHideQuestGiveUp => set_lock(window, LockId::QuestGiveUp, required_bool(call, 0)?),
        CSetItemShopTab => window.item_shop_tab = call.arg_number(0).map(|value| value as i64),
        CSetRegistSkill => window.regist_skill = call.arg_bool(0),
        CSetServantFlag => window.servant = required_bool(call, 0)?,

        CShowGroundObject => {
            let name = required_str(call, 0)?.to_owned();
            if required_bool(call, 1)? {
                window.ground_objects.insert(name);
            } else {
                window.ground_objects.remove(&name);
            }
        }
        CShowTutorialMark => {
            window.tutorial_mark =
                match (call.arg_number(0), call.arg_number(1), call.arg_number(2)) {
                    (Some(x), Some(y), Some(size)) => Some([x as f32, y as f32, size as f32]),
                    _ => None,
                };
        }
        CStartTextScreenEffect => window.text_effect = true,
        CStopTextScreenEffect => window.text_effect = false,

        CScriptMsg => window.messages.push(required_str(call, 0)?.to_owned()),

        CMoveMainChar => {
            player.move_to = Some(Vec3::new(
                required_number(call, 0)? as f32,
                required_number(call, 1)? as f32,
                required_number(call, 2)? as f32,
            ));
        }

        CLoadChar
        | CDeleteChar
        | CActChar
        | CActSkill
        | CLoadEffect
        | CAIScriptSet
        | CStaticDamageSmo
        | CAckMainStep
        | CExecCheck => {
            requests.calls.push(call.clone());
            return Ok(CallOutcome::Queued);
        }

        // Queries are answered by the host and never become commands.
        _ => {
            return Err(ScriptError::UnsupportedCall {
                function: call.function.as_str().to_string(),
            });
        }
    }
    Ok(CallOutcome::Applied)
}

/// Drives every entity a scene tagged with `ScriptWindow`: open/flag decides
/// visibility, a blinking menu toggles it at the marked cadence.
fn apply_window_state(
    time: Res<Time>,
    state: Res<WindowState>,
    mut windows: Query<(&ScriptWindow, &mut Visibility)>,
) {
    if windows.is_empty() {
        return;
    }
    let half = SCRIPT_BLINK_HALF_PERIOD.value().max(0.05);
    let blink_on = (time.elapsed_secs() / half).rem_euclid(2.0) < 1.0;
    for (marker, mut visibility) in &mut windows {
        let blinking = state
            .blinking
            .iter()
            .any(|menu| menu.window() == Some(marker.0));
        let visible = if blinking {
            blink_on
        } else {
            state.open.contains(&marker.0) || state.flags.contains(&marker.0)
        };
        *visibility = if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(name: &str, args: Vec<Value>) -> EngineCall {
        EngineCall::new(EngineFn::from_name(name).expect("measured name"), args)
    }

    fn apply(
        call: &EngineCall,
        camera: &mut CameraControl,
        window: &mut WindowState,
    ) -> Result<(), ScriptError> {
        let mut requests = ScriptRequests::default();
        let mut player = PlayerMotion::default();
        apply_engine_call(call, camera, &mut player, window, &mut requests).map(|_| ())
    }

    #[test]
    fn typed_calls_drive_camera_and_window_state() {
        let mut camera = CameraControl::default();
        let mut window = WindowState::default();

        apply(
            &call(
                "cMoveCamera",
                vec![
                    Value::from(1.0),
                    Value::from(2.0),
                    Value::from(3.0),
                    Value::from(10.0),
                    Value::from(60.0),
                ],
            ),
            &mut camera,
            &mut window,
        )
        .expect("engine call");
        assert!(camera.active);
        assert_eq!(
            camera.request,
            Some(CameraMove {
                x: 1.0,
                y: 2.0,
                angle_xz: 3.0,
                angle_y: 10.0,
                dist: 60.0,
            })
        );
        assert_eq!(camera.transition_frames, 60);

        apply(
            &call("cSetOpenInvenWin", vec![Value::Bool(true)]),
            &mut camera,
            &mut window,
        )
        .expect("engine call");
        assert!(window.open.contains(&WindowId::InvenWin));
        apply(
            &call("cBlinkMainMenu", vec![Value::from(2.0)]),
            &mut camera,
            &mut window,
        )
        .expect("engine call");
        assert!(window.blinking.contains(&MenuId::MainMenu));
        assert_eq!(window.main_menu_blink, Some(2));
        apply(
            &call("cRemoveBlinkMainMenu", vec![]),
            &mut camera,
            &mut window,
        )
        .expect("engine call");
        assert!(!window.blinking.contains(&MenuId::MainMenu));

        apply(&call("cResetCamera", vec![]), &mut camera, &mut window).expect("engine call");
        assert!(!camera.active);
        assert!(camera.request.is_none());
    }

    #[test]
    fn missing_engine_argument_is_a_typed_error() {
        let mut camera = CameraControl::default();
        let mut window = WindowState::default();
        let error = apply(&call("cMoveCamera", vec![]), &mut camera, &mut window)
            .expect_err("missing argument must not become a zero vector");
        assert!(matches!(
            error,
            ScriptError::MissingArgument { index: 0, .. }
        ));
    }

    #[test]
    fn every_measured_call_is_classified() {
        let mut camera = CameraControl::default();
        let mut window = WindowState::default();
        let mut requests = ScriptRequests::default();
        let mut player = PlayerMotion::default();
        for (name, function) in EngineFn::ALL {
            if is_query(*function) {
                continue;
            }
            let outcome = apply_engine_call(
                &EngineCall::new(*function, Vec::new()),
                &mut camera,
                &mut player,
                &mut window,
                &mut requests,
            );
            assert!(
                !matches!(outcome, Err(ScriptError::UnsupportedCall { .. })),
                "{name} has no classified behaviour"
            );
        }
    }

    #[test]
    fn queries_answer_from_the_snapshot() {
        let mut camera = CameraControl::default();
        let mut window = WindowState::default();
        apply(
            &call("cSetOpenInvenWin", vec![Value::Bool(true)]),
            &mut camera,
            &mut window,
        )
        .expect("engine call");
        let world = ScriptWorld::from_state(&window, &camera);
        let host = EventHost {
            calls: Vec::new(),
            world: world.clone(),
        };
        let mut host = host;
        let open = host
            .call(call("cIsOpenInvenWin", vec![]))
            .expect("query answers");
        assert_eq!(open, vec![Value::from(1.0)]);
        let closed = host
            .call(call("cIsOpenQuestWin", vec![]))
            .expect("query answers");
        assert_eq!(closed, vec![Value::from(0.0)]);
        // No backing state yet: the gap is reported, not answered with a lie.
        let error = host
            .call(call("cGetRemainStatPoint", vec![]))
            .expect_err("unbacked query must not answer");
        assert!(matches!(error, ScriptError::MissingWorldState { .. }));
    }

    #[test]
    fn window_state_drives_tagged_visibility() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<WindowState>()
            .add_systems(Update, apply_window_state);
        let entity = app
            .world_mut()
            .spawn((ScriptWindow(WindowId::InvenWin), Visibility::Hidden))
            .id();

        app.update();
        assert_eq!(
            *app.world().entity(entity).get::<Visibility>().unwrap(),
            Visibility::Hidden
        );

        app.world_mut()
            .resource_mut::<WindowState>()
            .open
            .insert(WindowId::InvenWin);
        app.update();
        assert_eq!(
            *app.world().entity(entity).get::<Visibility>().unwrap(),
            Visibility::Inherited
        );
    }

    fn run_tutorial_main(
        runner: &mut ScriptRunner,
        now: u64,
        camera: &mut CameraControl,
        player: &mut PlayerMotion,
        window: &mut WindowState,
        requests: &mut ScriptRequests,
    ) {
        let mut world = ScriptWorld::from_state(window, camera);
        world.main_char_handle = 1;
        world.cur_time_ms = now;
        runner.set_world(world);
        runner
            .call("Main", vec![Value::from(1.0)])
            .expect("Tutorial.Main runs");
        let _ = runner.apply_pending(camera, player, window, requests, false);
    }

    #[test]
    fn tutorial_advances_with_time() {
        let Ok(value) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping tutorial advance test");
            return;
        };
        let mut runner = ScriptRunner::default();
        runner
            .load(std::path::PathBuf::from(value), "Tutorial")
            .expect("Tutorial module loads");
        let mut window = WindowState::default();
        let mut camera = CameraControl::default();
        let mut player = PlayerMotion::default();
        let mut requests = ScriptRequests::default();

        // One Main call creates `DataContainer[handle]`; the client then owns
        // the start gate and the step counters.
        run_tutorial_main(
            &mut runner,
            0,
            &mut camera,
            &mut player,
            &mut window,
            &mut requests,
        );
        assert!(
            prime_tutorial(&mut runner, 1.0, 1.0),
            "tutorial state table is missing"
        );

        let mut camera_move = None;
        let mut player_move = None;
        for step in 0..40u64 {
            run_tutorial_main(
                &mut runner,
                step * 250,
                &mut camera,
                &mut player,
                &mut window,
                &mut requests,
            );
            if camera_move.is_none() {
                camera_move = camera.request;
            }
            if player_move.is_none() {
                player_move = player.move_to;
            }
        }

        let camera_move = camera_move.expect("tutorial emits cMoveCamera");
        assert_eq!(
            camera_move,
            CameraMove {
                x: 6480.0,
                y: 10445.0,
                angle_xz: 230.0,
                angle_y: 30.0,
                dist: 350.0,
            }
        );
        let player_move = player_move.expect("tutorial emits cMoveMainChar");
        assert_eq!(player_move, Vec3::new(6494.0, 10259.0, 0.0));
    }

    #[test]
    fn runner_loads_installed_script_and_emits_calls() {
        let Ok(value) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping runner test");
            return;
        };
        let mut runner = ScriptRunner::default();
        runner
            .load(std::path::PathBuf::from(value), "Tutorial")
            .expect("Tutorial module loads from client root");
        let mut world = ScriptWorld::default();
        world.main_char_handle = 1;
        runner.set_world(world.clone());
        // The client creates the state table, then owns the start gate.
        runner
            .call("Main", vec![Value::from(1.0)])
            .expect("first Main creates the state");
        let _ = runner.take_calls();
        assert!(prime_tutorial(&mut runner, 1.0, 1.0));
        runner.set_world(world);
        runner
            .call("Main", vec![Value::from(1.0)])
            .expect("primed Main runs");
        assert!(runner.is_running());
        assert!(!runner.take_calls().is_empty());
    }
}
