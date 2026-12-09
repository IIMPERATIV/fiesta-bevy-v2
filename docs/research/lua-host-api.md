# Lua host API map (W12f)

Measured static map of the client `c*` host API. The typed side is
`crates/fiesta-script::EngineFn` plus `fiesta-runtime::script_bridge`;
the binary side is the 2015 DE `Fiesta.bin` string block.

## Evidence

- binary: `Legacy/Fiesta Online 2015/Fiesta Online DE/Fiesta.bin`
- sha256: `0E6BC55E8AE4145BACA49F61888EE4D4FF8CF33DF5E92035DB8FC9950DB7DA3A`
- API string block: `0x548e74..0x549830`
- method: ASCII `c[A-Z][A-Za-z0-9_]+` scan, restricted to the block;
  candidates elsewhere in the binary are C++/engine identifiers, not Lua names.
- typed status source: `docs/tasks/game/Done/SCRIPT-001-host-api-audit.md`, section 2.

## Coverage

| Class | Count |
|---|---:|
| typed names (`EngineFn::ALL`) | 98 |
| binary-only names in the API block | 18 |
| total distinct names | 116 |

The older `111 c* names` count in `binary-evidence.md` is superseded by this
measurement: the typed surface has 98 names and the API string block adds
18 names that no shipped script chunk calls. The total is 116.

## Typed names (98)

| Name | Host status |
|---|---|
| `cGetCameraCtrl` | query |
| `cSetCameraCtrl` | implemented |
| `cMoveCamera` | implemented |
| `cResetCamera` | implemented |
| `cSetEnableInput` | implemented |
| `cSetOpenCharWin` | implemented |
| `cSetOpenInvenWin` | implemented |
| `cSetOpenQuestWin` | implemented |
| `cSetOpenSkillWin` | implemented |
| `cOpenFreeStat` | implemented |
| `cOpenPlayGuide` | implemented |
| `cOpenQuestConditionWin` | implemented |
| `cShowCharWin` | implemented |
| `cShowInvenWin` | implemented |
| `cShowSkillWin` | implemented |
| `cShowHelpWin` | implemented |
| `cShowAnnounceWin` | implemented |
| `cShowQuestNewsWin` | implemented |
| `cShowMiniMapSideWin` | implemented |
| `cCloseNPCDialog` | implemented |
| `cCloseBoxAnnounceWin` | implemented |
| `cCloseQuestConditionWin` | implemented |
| `cCloseTextBoxMsgWin` | implemented |
| `cCloseShopWin` | implemented |
| `cShowBasicInfo` | implemented |
| `cShowInterface` | implemented |
| `cShowHPBar` | implemented |
| `cShowNPCName` | implemented |
| `cEnablePlayGuide` | implemented |
| `cTutorialEnable` | implemented |
| `cHideNewbieToolTip` | implemented |
| `cBlinkMainMenu` | implemented |
| `cBlinkEffect` | implemented |
| `cBlinkFreeStat` | implemented |
| `cBlinkInven` | implemented |
| `cBlinkItemShop` | implemented |
| `cBlinkQuestAccept` | implemented |
| `cBlinkShortCut` | implemented |
| `cBlinkSkill` | implemented |
| `cBlinkSkillShop` | implemented |
| `cBlinkStoneShop` | implemented |
| `cRemoveBlinkEffect` | implemented |
| `cRemoveBlinkMainMenu` | implemented |
| `cRemoveQuestBlinkEffect` | implemented |
| `cSetLockItemSell` | implemented |
| `cSetLockItemShop` | implemented |
| `cSetLockItemShopTab` | implemented |
| `cLockItemShopInv` | implemented |
| `cSetLockSkillShop` | implemented |
| `cSetLockSkillShopTab` | implemented |
| `cLockSkillShopInv` | implemented |
| `cSetLockStoneShop` | implemented |
| `cSetLockStoneShopTab` | implemented |
| `cLockStoneShopInv` | implemented |
| `cSetHideQuestGiveUp` | implemented |
| `cSetItemShopTab` | implemented |
| `cSetRegistSkill` | implemented |
| `cSetServantFlag` | implemented |
| `cShowGroundObject` | implemented |
| `cShowTutorialMark` | implemented |
| `cStartTextScreenEffect` | implemented |
| `cStopTextScreenEffect` | implemented |
| `cScriptMsg` | implemented |
| `cMoveMainChar` | request |
| `cLoadChar` | request |
| `cDeleteChar` | request |
| `cActChar` | request |
| `cActSkill` | request |
| `cLoadEffect` | request |
| `cAIScriptSet` | request |
| `cStaticDamage_smo` | request |
| `cAckMainStep` | request |
| `cExecCheck` | request |
| `cGetCharMode` | query |
| `cGetCharPos` | missing |
| `cGetClass` | query |
| `cGetCurTime` | query |
| `cGetMainCharHandle` | query |
| `cGetQuestStatus` | missing |
| `cGetRemainStatPoint` | missing |
| `cGetShowWin` | query |
| `cGetWin` | query |
| `cIsAttack` | query |
| `cIsBuyStone` | missing |
| `cIsDuringMove` | query |
| `cIsEndTextScreenEffect` | query |
| `cIsEndWar` | missing |
| `cIsEquipItem` | missing |
| `cIsHaveItem` | missing |
| `cIsLearnSkill` | missing |
| `cIsOpenCharWin` | query |
| `cIsOpenInvenWin` | query |
| `cIsOpenItemShop` | query |
| `cIsOpenQuestWin` | query |
| `cIsOpenSkillShop` | query |
| `cIsOpenSkillWin` | query |
| `cIsRegistSkill` | missing |
| `cIsSelectSkill` | missing |

## Binary-only names (18)

| Name | Offset | Status | Note |
|---|---|---|---|
| `cAddSysMsg` | `0x548e74` | not in shipped scripts | static only; no runtime observation |
| `cGetUser` | `0x548e9c` | not in shipped scripts | static only; no runtime observation |
| `cGetHP` | `0x548ebc` | not in shipped scripts | static only; no runtime observation |
| `cGetMaxHP` | `0x548ec4` | not in shipped scripts | static only; no runtime observation |
| `cMoveChar` | `0x548ee8` | not in shipped scripts | static only; no runtime observation |
| `cLoadKFM` | `0x548f90` | not in shipped scripts | static only; no runtime observation |
| `cShowSPBar` | `0x549058` | not in shipped scripts | static only; no runtime observation |
| `cOpenNPCDialog` | `0x549074` | not in shipped scripts | static only; no runtime observation |
| `cCameraEffect` | `0x5490f8` | not in shipped scripts | static only; no runtime observation |
| `cCreateSprite` | `0x549128` | not in shipped scripts | static only; no runtime observation |
| `cCreateText` | `0x549138` | not in shipped scripts | static only; no runtime observation |
| `cCreateButton` | `0x549144` | not in shipped scripts | static only; no runtime observation |
| `cOpenBoxAnnounceWin` | `0x549564` | not in shipped scripts | static only; no runtime observation |
| `cOpenTextBoxMsgWin` | `0x549590` | not in shipped scripts | static only; no runtime observation |
| `cIsUseStone` | `0x549634` | not in shipped scripts | static only; no runtime observation |
| `cIsOpenNPCDialog` | `0x5496b8` | not in shipped scripts | static only; no runtime observation |
| `cSetBuyStone` | `0x5497e0` | not in shipped scripts | static only; no runtime observation |
| `cSetUseStone` | `0x5497f0` | not in shipped scripts | static only; no runtime observation |

## Result

- All 98 typed names carry a host status: 62 implemented, 16 query,
  10 request-only and 10 missing. No measured name is unclassified.
- 18 additional names exist in the 2015 binary API block but are
  absent from the seven shipped Lua chunks. They are future commands,
  not silent gaps: `cCameraEffect`, `cCreateSprite/Text/Button`, the
  `cOpenBoxAnnounceWin`/`cOpenTextBoxMsgWin` pair, `cOpenNPCDialog`, the
  stone commands and the HP/SP/user queries.
- No behavior is claimed for a binary-only name without a runtime
  observation; they stay `static only` until a call site is measured.

