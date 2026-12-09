# UI window inventory, 2015 client

Hand-checked audit for `UI-001`. Source identifier list:
`docs/generated/UI_WINDOW_XREFS-2015.md` (260 identifiers from the
2015 DE `Fiesta.bin`). Composition evidence: the 2015 `resmenu` tree
and the NIF node names extracted with `nifdump --parse`.

The identifier list is not a one-to-one file list. `resmenu` contains
263 NIFs, many of them components or multi-window compositions. The
tables below therefore group windows by slice and name the authored
composition candidate; the exact runtime binding is the slice's job.

## Summary

| Status | Count |
|---|---:|
| bridge implemented | 29 |
| implemented | 8 |
| missing | 113 |
| not in scope | 110 |
| **total** | **260** |

| Area | Count |
|---|---:|
| character/create | 5 |
| character/hair shop | 3 |
| character/info | 6 |
| character/select | 3 |
| community/service | 91 |
| component | 18 |
| in-world HUD | 87 |
| menu/login | 9 |
| options | 9 |
| script API | 29 |

## Authored NIF roots (2015 DE)

Counted on 2026-12-09 from the 2015 DE install. The file count is larger
than the identifier count because many NIFs are components or one
multi-window composition.

| Directory | NIFs |
|---|---:|
| `resmenu/account` | 6 |
| `resmenu/charselect` | 6 |
| `resmenu/charcreate` | 27 |
| `resmenu/game` | 218 |
| `resmenu/shop` | 4 |
| `resmenu/Common` | 2 |
| **total** | **263** |

## Implemented

| Area | Task | Windows | Composition | Note |
|---|---|---|---|---|
| menu/login | UI-002, UI-008, UI-011, UI-017, UI-018 | `BoxAnnounceWin`, `SpawnAppsWin`, `InputPanel`, `AccountWin`, `WorldSelectWin`, `WorldSelectExitWin`, `TextPanel`, `MsgBoxAskUseItemWin` | Account/LoginBackground.nif, LoginInputPanel.nif, LoginServerList.nif, Exit.nif, SpawnAppsButton.nif; Common/MessageWin.nif | account screen, server book, exit, spawn-apps gate and the typed prompt queue |

## Missing, in scope

| Area | Task | Windows | Composition candidate | Note |
|---|---|---|---|---|
| character/select | UI-005 | `CharInfoPanel`, `CharSelectInfoWin`, `CharSelectMenuWin` | CharSelect/selectBack.nif, SelectCam_4_3.nif, SelectCam_16_9.nif, SelectPanel.nif, CharacterGlowall.nif, fairy.nif | character slot list, camera variants and the authored select panel |
| character/create | UI-006 | `CharCreateClassWin`, `CharCreateDescritWin`, `CharCreateInfoWin`, `CharCreateStatWin`, `CharCreateViewCtrlWin` | CharCreate/CreatBack.nif, CreatCam_4_3.nif, CreatCam_16_9.nif, CreatPanel.nif, CreatCharClass.nif, CreatCharInfo.nif, CreatCharExitButton.nif, CreatCharTurnButton.nif, ClassStat.nif, ClassTree.nif | class, sex, name and appearance composition |
| in-world HUD | UI-022 | `CalculatorWin`, `MinimonAutoItemUseWin`, `SpeechBubbleWin`, `WelcomeMsgWin`, `ActionWin`, `BasicInfoTipWin`, `StatusbuffWin`, `CastingProgressWin`, `FullMapWin`, `HelpWin`, `IDTimeWin`, `MainMenuWin`, `MapLinkGateWin`, `MiniMapWin`, `MoneyWin`, `MoveModeWin`, `PlayGuideMinWin`, `PrisonTimeWin`, `ReviveMenuWin`, `RoarWin`, `ServerMenuWin`, `ServerTimeWin`, `StatusWin`, `SP_Panel`, `HP_Panel`, `SysMsgDisplayWin`, `SystemWin`, `TargetWin`, `TargetOfTheTargetWin`, `LogoutAfterMinutesWin`, `WingStoneMapWin`, `WorldMapWin` | game/MainGauge.nif, Menu.nif, TargetWin.nif, TargetOppositeWin.nif, MiniMap.nif, MiniMapFull.nif, worldmap.nif, Money.nif, ActionWin.nif, ActionWin_Premium.nif, SystemWin.nif, SystemMessage.nif, HelpWin.nif, Calculator.nif, CastingBar.nif, BuffDeBuffWin.nif, PrisonTime.nif, Timeserver.nif, PlayGuideMin.nif, RevivalMenu.nif, GateChannel.nif, MapLinkGate.nif, RunButton.nif | main menu, gauges, target, maps, money, actions, system messages, casting, buffs, time and guide |
| character/info | UI-023 | `ClassChageWin`, `CharInfoWin`, `CharTitleWin`, `CharEditWin`, `RebirthMenuWin`, `StatTitleWin` | game/ChrStatus.nif, CharTitle.nif, StatTitle.nif, ClassChangeWin.nif, RevivalMenu.nif | stats, titles, class change and rebirth/revive windows |
| in-world HUD | UI-024 | `KeyRemappingWin`, `NPCSkillWin`, `ShortCutHorizontalWin`, `ShortCutHorizontalSubWin`, `ShortCutVerticalWin`, `ShortCutVerticalSubWin`, `SkillPowerWin`, `SkillWin` | game/ChrSkill.nif, ChrSkillPwr.nif, NPCSkill.nif, QuickSlot.nif, KeyRemappingWin.nif | skill list, skill power, NPC skills, quick slots and key remapping |
| in-world HUD | UI-025 | `NPCDialogWin`, `CollectCardWin`, `CollectRwChoiceWin`, `TextWin`, `CollectCardChoiceWin`, `CollectWin`, `GatheringWin`, `HolyPromiseAddWin`, `HolyPromisWin`, `HolyRewardMoneyWin`, `RewardWin`, `WeaponTitleWin`, `WeaponTitleDeleteWin`, `WingStoneWin`, `GoddessWingWin`, `DlgQuestListWin`, `NpcQuestWin`, `QuestFinishWin`, `QuestNewsWin`, `QuestStartItemWin`, `QuestWin`, `EpicQuestWin` | game/QuestWin.nif, QuestNewsWin.nif, QuestFinishWin.nif, NPCDialog.nif, NPCKDQuest.nif, QuestList.nif, RewardWin.nif, HolyPromis.nif, HolyPReward.nif, WTitleWin.nif, GoddessWing.nif, Collect_Main.nif, Collect_BCard.nif, Collect_CardChoice.nif, Collect_RwChoice.nif, CollectingBar.nif, QuestTime.nif, MessageWin03.nif | quests, NPC dialog, rewards, collecting and the quest text box |
| character/hair shop | UI-026 | `CHairShopOkCancelWin`, `HairShopViewCtrlWin`, `HairShopWin` | shop/HairShopWin.nif, HairShopBack.nif | appearance shop; grouped with the item/shop slice |
| in-world HUD | UI-026 | `MoverUpgradeWin`, `RandomOptionWin`, `TermExtendWin`, `ShopWin`, `ChargedItemWin`, `EnchantGemToolTipWin`, `EnchantGemDeleteWin`, `FeedMoverWin`, `InvWin`, `ChargedItemInvenWin`, `CompensationInvWin`, `InventoryWin`, `ItemTradeWin`, `ItemUpgradeWin`, `ItemUpgradeMsgWin`, `MakeKarisWin`, `NPCItemWin`, `NPCSoulWin`, `ProductionWin`, `ProductSelectWin`, `RidePetWin`, `ProductInitWin`, `SoulStoneWin`, `StorageWin`, `ItemRepairWin` | game/ChrInv.nif, ComItemWin.nif, NPCBank.nif, ItemUpgrade.nif, ItemUpgradeMsg.nif, ItemTrade.nif, NPCItem.nif, NPCSoul.nif, RandomOptionWin.nif, TermExtendWin.nif, EnchantToolTip.nif, EnchantWin01.nif, SoulPanel.nif, ProductWin.nif, ProductSkillSelect.nif, ProductBar.nif, MoverUpgrade.nif, MakeKaris.nif; shop/ShopPanel.nif | inventory, equipment, storage, upgrades, NPC trade, production, pet/mover and NPC shop |
| options | UI-027 | `ScreenWin`, `OptionBaseWin`, `LongGroundBar`, `LongObjectBar`, `ChrShadowBar`, `ToSdOptBar`, `BaGdOptBar`, `EfSdOptBar`, `EnEfOptBar` | game/Option_Common.nif, Option_Graphic.nif, Option_Sound.nif, Option_System.nif, Option_UISetting.nif | 2015 in-world option tabs and the sound/graphic bars; the login OptionSet is a COMPACT fallback |

## Not in scope

| Area | Windows | Reason |
|---|---|---|
| community/service | `EventRankWin`, `EventTimeWin`, `KDTeamScoreWin`, `PuzzleTimeWin`, `EventFriendCountWin`, `EventFriendWin`, `DiceGameNpcDlgWin`, `mhGuestBookWin`, `mhEditRoomWin`, `PremiumActionWin`, `AttendCheckWin`, `AttendRewardWin`, `BlockListWin`, `FriendCallWin`, `FriendAddWin`, `FriendWin`, `GateChannelWin`, `GuildListWin`, `GuildSelectWin`, `ItemMallMenuWin`, `ItemShopWin`, `KQScoreWin`, `MarketSearchWin`, `MiniHouseInventoryWin`, `MiniHouseMenuWin`, `PartyMemberWin`, `MysteryVaultWin`, `PartyJoinProposeWin`, `PartyLootSetupWin`, `ExpeditionLootSelectWin`, `PkKqRankingWin`, `PkRealTiemRankWin`, `PrivateStoreWin`, `RollingDiceWin`, `RollingDiceMsgWin`, `UserTradeWin`, `VoteWin`, `GuildCombatPropensityChangeWin`, `GuildCreateWin`, `GuildMasterMenuWin`, `GuildMenuWin`, `GuildNameChangeWin`, `GuildNoticeEditorWin`, `GuildNpcMenuWin`, `GuildWarInformWin`, `GuildWarKillCountWin`, `GuildWarStateWin`, `GuildWin`, `GTIFlagWin`, `GTInformWin`, `GTStatusWin`, `GTStatusMiniWin`, `GTTDiceWin`, `GTTSkillWin`, `GTTMiniSkillWin`, `GuildTournamentBaseWin`, `GuildTournamentScheduleWin`, `GuildTournamentStorageWin`, `ChatDisplayWin`, `ChatCommandPanel`, `SpamBlockPanel`, `KingdomQuestWin`, `KQuestTimeWin`, `GMCommandWin`, `KQSpringWin`, `GuildTWin`, `mhEmotionWin`, `mhInfoWin`, `mhInputPassWordWin`, `mhJoinWin`, `mhPortalListWin`, `mhRepairObjWin`, `WeddingProposeInputWin`, `WeddingInfoWin`, `WeddingProposeOutputWin`, `WeddingProposeResultWin`, `GuildAcademyMenuWin`, `GuildAcademyNoticeEditorWin`, `GuildAcademyWin`, `ExpeditionMemberAddWin`, `ExpeditionWin`, `ExpedtionPartyWin`, `ExpeditionRootSelectWin`, `ExpeditionRootOptionWin`, `CoinExchangeWin`, `GambleWin`, `GambleHouseCardWin`, `MHDiceRewardMoneyWin`, `MHDiceExpectMoneyWin`, `SlotMachineWin`, `PgEditWin` | multiplayer, cash-shop or event system; reopen when the server slice lands |
| component | `SlideBar`, `ArrowIcon`, `FS_NamePanel`, `BuffIcon`, `ChargedIcon`, `RwGaugeBar`, `FindSlideBar`, `AlphaOptBar`, `EventPanel`, `GuildQuitPanel`, `Fill_Skill_Panel`, `SelectIcon`, `Title1Icon`, `Title2Icon`, `Title3Icon`, `Title4Icon`, `SpamBlockSlideBar`, `EndDialog` | named UI component, not a top-level window |
| menu/login | `SignUpWin` | registration needs the original portal; the port keeps a text notice |

## Script API tokens

These `c*` names are API functions, not window identifiers. The bridge
state exists in `crates/fiesta-runtime/src/script_bridge.rs`; the UI
consumer is the gap recorded in the task column. Some targets (`CharWin`,
`InvenWin`, `AnnounceWin`, `QuestConditionWin`, `TextBoxMsgWin`) are
script tokens and do not appear as standalone names in the 2015 list.

| Token | Target | Bridge | UI task |
|---|---|---|---|
| `cShowHelpWin` | HelpWin | bridge | UI-022 |
| `cShowCharWin` | CharWin | bridge | UI-023 |
| `cShowInvenWin` | InvenWin | bridge | UI-026 |
| `cShowSkillWin` | SkillWin | bridge | UI-024 |
| `cShowAnnounceWin` | AnnounceWin | bridge | UI-022 |
| `cShowQuestNewsWin` | QuestNewsWin | bridge | UI-025 |
| `cShowMiniMapSideWin` | MiniMapSideWin flag | bridge | UI-022 |
| `cShowHPBar` | HP bar flag | bridge | UI-022 |
| `cShowSPBar` | SP bar flag | bridge | UI-022 |
| `cOpenNPCDialog` | NPCDialog | bridge | UI-025 |
| `cCloseNPCDialog` | NPCDialog | bridge | UI-025 |
| `cCloseShopWin` | ShopWin | bridge | UI-026 |
| `cGetWin` | window query | bridge | - |
| `cGetShowWin` | window query | bridge | - |
| `cOpenQuestConditionWin` | QuestConditionWin | bridge | UI-025 |
| `cCloseQuestConditionWin` | QuestConditionWin | bridge | UI-025 |
| `cOpenBoxAnnounceWin` | BoxAnnounceWin | bridge | UI-011 |
| `cCloseBoxAnnounceWin` | BoxAnnounceWin | bridge | UI-011 |
| `cOpenTextBoxMsgWin` | TextBoxMsgWin | bridge | UI-025 |
| `cCloseTextBoxMsgWin` | TextBoxMsgWin | bridge | UI-025 |
| `cIsOpenCharWin` | CharWin | bridge | UI-023 |
| `cIsOpenInvenWin` | InvenWin | bridge | UI-026 |
| `cIsOpenSkillWin` | SkillWin | bridge | UI-024 |
| `cIsOpenNPCDialog` | NPCDialog | bridge | UI-025 |
| `cIsOpenQuestWin` | QuestWin | bridge | UI-025 |
| `cSetOpenCharWin` | CharWin | bridge | UI-023 |
| `cSetOpenInvenWin` | InvenWin | bridge | UI-026 |
| `cSetOpenSkillWin` | SkillWin | bridge | UI-024 |
| `cSetOpenQuestWin` | QuestWin | bridge | UI-025 |

## Composition gaps

- `ScreenWin` and `ServerMenuWin` are missing but no authored NIF was
  linked; `UI-022` and `UI-027` own the follow-up.
- Community, cash-shop and event windows are inventoried but deferred;
  they are not part of the offline single-player slice.
- Composition names are hand-checked against `resmenu`; the exact
  identifier-to-NIF binding is the slice's job, not a claim of this
  audit.
- The 2015 `OptionBaseWin` is not the COMPACT `OptionSet.nif`; the
  current options window is a documented COMPACT fallback (`UI-027`).
