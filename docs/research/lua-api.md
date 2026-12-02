# Lua script API surface (measured 2026-12-02)

Source: `Legacy\Fiesta Gamigo 2015\Fiesta Online DE\LuaScript\` (7 files) and
`COMPACT\Server\9Data\Shine\LuaScript\` (plain text). Regenerate with:

```bash
python tools/research/lua_script_dump.py --dir "C:\Users\Fuchs\Downloads\Fiesta\Legacy\Fiesta Gamigo 2015\Fiesta Online DE\LuaScript" --brief
```

All seven `.script` files are Lua 5.2.2 chunks. Header (18 bytes):
`1B 4C 75 61 52 00 01 04 04 04 08 00 19 93 0D 0A 1A 0A` → signature,
version `0x52`, format 0, little endian, `int=4`, `size_t=4`, `Instruction=4`,
`lua_Number=8`, integral number 0, LUAC tail.

## Files and sizes

| File | Functions | Globals of interest |
|---|---:|---|
| `common.script` | 1 | table setup only |
| `TutorialData.script` | 1 | `DataContainer`, `TutorialData` |
| `Tutorial.script` | 5 | tutorial step machine, camera/menu conditions |
| `TutorialFunc.script` | 68 | the full `c*` engine bridge + tutorial helpers |
| `NewbieData.script` | 1 | `DataContainer`, `NewBieData` |
| `NewbieFunc.script` | 3 | `cGetMainCharHandle`, `cGetCharPos`, `IsOpenArea` |
| `NewbieImprove.script` | 3 | `GetVar`, `cOpenPlayGuide`, `require` |

## Engine functions the scripts call

These are the exact names baked into the bytecode. Grouped for the Rust port;
they are the contract the original engine exposed to script, i.e. a behavioral
spec for Bevy systems/resources, not source to translate.

**Camera** (highest value for F4)

```
cGetCameraCtrl   cSetCameraCtrl   cMoveCamera   cResetCamera
IsChangeCameraAngle   IsChangeCameraZoom   MoveCamera   ResetCamera
```

**Windows and menus**

```
cGetWin   cGetShowWin   cSetOpenCharWin   cSetOpenInvenWin
cSetOpenQuestWin   cSetOpenSkillWin   cShowCharWin   cShowInvenWin
cShowSkillWin   cShowInterface   cOpenFreeStat   cOpenQuestConditionWin
cCloseShopWin   cCloseBoxAnnounceWin   cCloseNPCDialog
cCloseQuestConditionWin   cCloseTextBoxMsgWin
cBlinkMainMenu   cRemoveBlinkMainMenu   cBlinkInven   cBlinkSkill
cBlinkShortCut   cBlinkItemShop   cBlinkSkillShop   cBlinkStoneShop
cBlinkQuestAccept   cBlinkFreeStat   cBlinkEffect   cRemoveBlinkEffect
cRemoveQuestBlinkEffect   cSetItemShopTab   cSetLockItemShopTab
cSetLockSkillShopTab   cSetLockStoneShopTab
cIsOpenCharWin   cIsOpenInvenWin   cIsOpenItemShop   cIsOpenQuestWin
cIsOpenSkillShop   cIsOpenSkillWin
IsOpenCharWin   IsOpenInvenWin   IsOpenSkillWin   IsOpenFullMapWin
IsOpenQuestWin   IsOpenItemShop   IsOpenSkillShop   BlinkMainMenu
RemoveBlinkMainMenu   EnableOpenInvenWin   EnableOpenQuestWin
```

**Announcements, help, guides, input**

```
cShowAnnounceWin   cShowHelpWin   cShowBasicInfo   cShowQuestNewsWin
cShowMiniMapSideWin   cShowNPCName   cShowTutorialMark   cHideNewbieToolTip
cScriptMsg   cStartTextScreenEffect   cStopTextScreenEffect
cIsEndTextScreenEffect   cSetEnableInput   cSetHideQuestGiveUp   cEnablePlayGuide
cLockItemShopInv   cLockSkillShopInv   cLockStoneShopInv
cSetLockItemSell   cSetLockItemShop   cSetLockSkillShop   cSetLockStoneShop
```

**Player / combat / items / quests**

```
cGetMainCharHandle   cGetCharPos   cGetCharMode   cGetClass
cLoadChar   cDeleteChar   cActChar   cActSkill   cIsAttack   cIsDuringMove
cIsEquipItem   cIsHaveItem   cIsLearnSkill   cIsRegistSkill   cIsSelectSkill
cGetQuestStatus   cGetRemainStatPoint   cIsEndWar   cAckMainStep
cShowHPBar   cShowGroundObject   cLoadEffect   cIsBuyStone
cMoveMainChar   cSetRegistSkill   cTutorialEnable
```

**Script framework**

```
DataContainer   TutorialData   NewBieData   GetVar   require   math   os
cGetCurTime
FuncSequence   StepControl   UpdateStep   FindStepIndex   Dialog   DummyFunc
```

The `c*` surface is **98 distinct names** in the union of the seven client
chunks, the older COMPACT build and the server-AI scripts (which add
`cAIScriptSet`, `cExecCheck`, `cSetServantFlag`, `cStaticDamage_smo`). All 98
are typed variants in `fiesta-script::EngineFn`.

## Tutorial logic (script side)

`TutorialFunc.script` defines 68 nested functions. The names alone describe the
state machine: `Init`, `Terminate`, `InitIntro`, `TerminateIntro`, `InitEnding`,
`TerminateEnding`, `AckMainStep`, `WaitStep`, `FindStepIndex`, `MoveCamera`,
`WaitTime`, `MoveMainChar`, `WaitMainCharDuringMove`, `OpenNPCDialog`,
`CloseNPCDialog`, `RegenTina`, `RegenSlime`, `ActBattle`, `DeleteSlime`,
`DeleteTina`, `ResetCamera`, `WarpEffect`, `OpenBoxAnnounce`,
`OpenTextBoxMsg`, `IsMove`, `IsNear`, `IsAttack`, `IsCompleteQuest`,
`IsBuyEquipment`, `IsEquip`, `IsLearnSkill`, `IsEndWar`, `IsMiniHouseMode`,
`IsNomarMode`, `StartTextScreenEffect`, `IsAceeptQuestWin` (original typo),
`OpenQuestCondition`, `CloseQuestCondition`.

`Tutorial.script` is the step table that references those helpers and
conditions. Together they are enough to reproduce the tutorial flow without
reading C++.

## Plain-text server Lua (COMPACT)

`COMPACT\Server\9Data\Shine\LuaScript\common.lua` defines stable enums:

```
ObjectType.Invalid=-1, Flag=0, DropItem=1, Player=2, MiniHouse=3, NPC=4,
Mob=5, MagicField=6, Door=7, Bandit=8, Effect=9, Servant=10, Mover=11,
Pet=12, Max=13
ReturnAI.END=1, ReturnAI.CPP=2
```

AI scripts use `cExecCheck`, `cAIScriptSet`, `cSetServantFlag` and
`cStaticDamage_smo` (example: `AIScript\BallEgg.lua`). This is the vocabulary
for locally simulated mob behavior in F4.

## Limits

These seven scripts cover tutorial and newbie flow only. Menu layouts come from
NIF data and the UI state machine from C++ (`MainMenuWin`, `CharSelectMenuWin`,
`PopupMenu*`, etc. in `client-binaries.md`). Camera math is split: NIF animation
nodes and `LookAtCamera`/`m_pkLookAt` in C++. The Lua bridge tells you *what*
the engine did, not *how*; implement the behavior in Rust and verify it.
