//! Typed engine bridge.
//!
//! Every `c*` global measured in `docs/research/lua-api.md` has one
//! `EngineFn` variant. Arguments remain Lua values for now: S3 binds them to
//! `CameraControl`/`WindowState` when the Bevy side lands.

use crate::ScriptError;
use crate::value::Value;

macro_rules! engine_fns {
    ($($name:literal => $variant:ident),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum EngineFn {
            $($variant),*
        }

        impl EngineFn {
            /// All measured names with their typed variant.
            pub const ALL: &'static [(&'static str, Self)] = &[
                $(($name, Self::$variant)),*
            ];

            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant)),*,
                    _ => None,
                }
            }

            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $name),*
                }
            }
        }
    };
}

engine_fns! {
    "cAckMainStep" => CAckMainStep,
    "cActChar" => CActChar,
    "cActSkill" => CActSkill,
    "cAIScriptSet" => CAIScriptSet,
    "cBlinkEffect" => CBlinkEffect,
    "cBlinkFreeStat" => CBlinkFreeStat,
    "cBlinkInven" => CBlinkInven,
    "cBlinkItemShop" => CBlinkItemShop,
    "cBlinkMainMenu" => CBlinkMainMenu,
    "cBlinkQuestAccept" => CBlinkQuestAccept,
    "cBlinkShortCut" => CBlinkShortCut,
    "cBlinkSkill" => CBlinkSkill,
    "cBlinkSkillShop" => CBlinkSkillShop,
    "cBlinkStoneShop" => CBlinkStoneShop,
    "cCloseBoxAnnounceWin" => CCloseBoxAnnounceWin,
    "cCloseNPCDialog" => CCloseNPCDialog,
    "cCloseQuestConditionWin" => CCloseQuestConditionWin,
    "cCloseShopWin" => CCloseShopWin,
    "cCloseTextBoxMsgWin" => CCloseTextBoxMsgWin,
    "cDeleteChar" => CDeleteChar,
    "cEnablePlayGuide" => CEnablePlayGuide,
    "cExecCheck" => CExecCheck,
    "cGetCameraCtrl" => CGetCameraCtrl,
    "cGetCharMode" => CGetCharMode,
    "cGetCharPos" => CGetCharPos,
    "cGetClass" => CGetClass,
    "cGetCurTime" => CGetCurTime,
    "cGetMainCharHandle" => CGetMainCharHandle,
    "cGetQuestStatus" => CGetQuestStatus,
    "cGetRemainStatPoint" => CGetRemainStatPoint,
    "cGetShowWin" => CGetShowWin,
    "cGetWin" => CGetWin,
    "cHideNewbieToolTip" => CHideNewbieToolTip,
    "cIsAttack" => CIsAttack,
    "cIsBuyStone" => CIsBuyStone,
    "cIsDuringMove" => CIsDuringMove,
    "cIsEndTextScreenEffect" => CIsEndTextScreenEffect,
    "cIsEndWar" => CIsEndWar,
    "cIsEquipItem" => CIsEquipItem,
    "cIsHaveItem" => CIsHaveItem,
    "cIsLearnSkill" => CIsLearnSkill,
    "cIsOpenCharWin" => CIsOpenCharWin,
    "cIsOpenInvenWin" => CIsOpenInvenWin,
    "cIsOpenItemShop" => CIsOpenItemShop,
    "cIsOpenQuestWin" => CIsOpenQuestWin,
    "cIsOpenSkillShop" => CIsOpenSkillShop,
    "cIsOpenSkillWin" => CIsOpenSkillWin,
    "cIsRegistSkill" => CIsRegistSkill,
    "cIsSelectSkill" => CIsSelectSkill,
    "cLoadChar" => CLoadChar,
    "cLoadEffect" => CLoadEffect,
    "cLockItemShopInv" => CLockItemShopInv,
    "cLockSkillShopInv" => CLockSkillShopInv,
    "cLockStoneShopInv" => CLockStoneShopInv,
    "cMoveCamera" => CMoveCamera,
    "cMoveMainChar" => CMoveMainChar,
    "cOpenFreeStat" => COpenFreeStat,
    "cOpenPlayGuide" => COpenPlayGuide,
    "cOpenQuestConditionWin" => COpenQuestConditionWin,
    "cRemoveBlinkEffect" => CRemoveBlinkEffect,
    "cRemoveBlinkMainMenu" => CRemoveBlinkMainMenu,
    "cRemoveQuestBlinkEffect" => CRemoveQuestBlinkEffect,
    "cResetCamera" => CResetCamera,
    "cScriptMsg" => CScriptMsg,
    "cSetCameraCtrl" => CSetCameraCtrl,
    "cSetEnableInput" => CSetEnableInput,
    "cSetHideQuestGiveUp" => CSetHideQuestGiveUp,
    "cSetItemShopTab" => CSetItemShopTab,
    "cSetLockItemSell" => CSetLockItemSell,
    "cSetLockItemShop" => CSetLockItemShop,
    "cSetLockItemShopTab" => CSetLockItemShopTab,
    "cSetLockSkillShop" => CSetLockSkillShop,
    "cSetLockSkillShopTab" => CSetLockSkillShopTab,
    "cSetLockStoneShop" => CSetLockStoneShop,
    "cSetLockStoneShopTab" => CSetLockStoneShopTab,
    "cSetOpenCharWin" => CSetOpenCharWin,
    "cSetOpenInvenWin" => CSetOpenInvenWin,
    "cSetOpenQuestWin" => CSetOpenQuestWin,
    "cSetOpenSkillWin" => CSetOpenSkillWin,
    "cSetRegistSkill" => CSetRegistSkill,
    "cSetServantFlag" => CSetServantFlag,
    "cTutorialEnable" => CTutorialEnable,
    "cShowAnnounceWin" => CShowAnnounceWin,
    "cShowBasicInfo" => CShowBasicInfo,
    "cShowCharWin" => CShowCharWin,
    "cShowGroundObject" => CShowGroundObject,
    "cShowHelpWin" => CShowHelpWin,
    "cShowHPBar" => CShowHPBar,
    "cShowInterface" => CShowInterface,
    "cShowInvenWin" => CShowInvenWin,
    "cShowMiniMapSideWin" => CShowMiniMapSideWin,
    "cShowNPCName" => CShowNPCName,
    "cShowQuestNewsWin" => CShowQuestNewsWin,
    "cShowSkillWin" => CShowSkillWin,
    "cShowTutorialMark" => CShowTutorialMark,
    "cStartTextScreenEffect" => CStartTextScreenEffect,
    "cStaticDamage_smo" => CStaticDamageSmo,
    "cStopTextScreenEffect" => CStopTextScreenEffect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineCall {
    pub function: EngineFn,
    pub args: Vec<Value>,
}

impl EngineCall {
    pub fn new(function: EngineFn, args: Vec<Value>) -> Self {
        Self { function, args }
    }

    pub fn arg(&self, index: usize) -> Option<&Value> {
        self.args.get(index)
    }

    pub fn arg_number(&self, index: usize) -> Option<f64> {
        self.args.get(index).and_then(Value::as_number)
    }

    pub fn arg_bool(&self, index: usize) -> Option<bool> {
        match self.args.get(index) {
            Some(Value::Bool(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn arg_str(&self, index: usize) -> Option<&str> {
        match self.args.get(index) {
            Some(Value::Str(v)) => Some(v.as_str()),
            _ => None,
        }
    }
}

/// The engine side of the script contract.
///
/// Returns a list because a Lua call can return several values; `cGetWin` is
/// the measured case (`(open, name)`). Single-value calls return one element.
pub trait ScriptHost {
    fn call(&mut self, call: EngineCall) -> Result<Vec<Value>, ScriptError>;
}

/// Records typed engine calls and returns a numeric placeholder so numeric
/// `for` loops stay bounded during structural execution.
#[derive(Clone, Debug, Default)]
pub struct RecordingHost {
    pub calls: Vec<EngineCall>,
}

impl ScriptHost for RecordingHost {
    fn call(&mut self, call: EngineCall) -> Result<Vec<Value>, ScriptError> {
        self.calls.push(call);
        Ok(vec![Value::from(0.0)])
    }
}
