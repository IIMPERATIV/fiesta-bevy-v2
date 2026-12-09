#!/usr/bin/env python3
"""Hand-checked UI window inventory for the 2015 Fiesta client.

Reads the generated identifier xref and assigns every identifier to one
inventory row. The row data is hand-checked against the 2015 ``resmenu`` tree
and the runtime bridge in ``crates/fiesta-runtime/src/script_bridge.rs``.

Usage:
    python tools/research/ui_window_inventory.py [--out PATH]
"""

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
XREF = ROOT / "docs" / "generated" / "UI_WINDOW_XREFS-2015.md"

# area, status, task, composition, note, names
ROWS = [
    (
        "menu/login",
        "implemented",
        "UI-002, UI-008, UI-011, UI-017, UI-018",
        "Account/LoginBackground.nif, LoginInputPanel.nif, LoginServerList.nif, Exit.nif, SpawnAppsButton.nif; Common/MessageWin.nif",
        "account screen, server book, exit, spawn-apps gate and the typed prompt queue",
        [
            "AccountWin", "InputPanel", "TextPanel", "WorldSelectWin",
            "WorldSelectExitWin", "SpawnAppsWin", "BoxAnnounceWin",
            "MsgBoxAskUseItemWin",
        ],
    ),
    (
        "character/select",
        "missing",
        "UI-005",
        "CharSelect/selectBack.nif, SelectCam_4_3.nif, SelectCam_16_9.nif, SelectPanel.nif, CharacterGlowall.nif, fairy.nif",
        "character slot list, camera variants and the authored select panel",
        [
            "CharInfoPanel", "CharSelectInfoWin", "CharSelectMenuWin",
        ],
    ),
    (
        "character/create",
        "missing",
        "UI-006",
        "CharCreate/CreatBack.nif, CreatCam_4_3.nif, CreatCam_16_9.nif, CreatPanel.nif, CreatCharClass.nif, CreatCharInfo.nif, CreatCharExitButton.nif, CreatCharTurnButton.nif, ClassStat.nif, ClassTree.nif",
        "class, sex, name and appearance composition",
        [
            "CharCreateClassWin", "CharCreateDescritWin", "CharCreateInfoWin",
            "CharCreateStatWin", "CharCreateViewCtrlWin",
        ],
    ),
    (
        "character/info",
        "missing",
        "UI-023",
        "game/ChrStatus.nif, CharTitle.nif, StatTitle.nif, ClassChangeWin.nif, RevivalMenu.nif",
        "stats, titles, class change and rebirth/revive windows",
        [
            "CharInfoWin", "CharTitleWin", "CharEditWin", "StatTitleWin",
            "ClassChageWin", "RebirthMenuWin",
        ],
    ),
    (
        "character/hair shop",
        "missing",
        "UI-026",
        "shop/HairShopWin.nif, HairShopBack.nif",
        "appearance shop; grouped with the item/shop slice",
        ["HairShopWin", "HairShopViewCtrlWin", "CHairShopOkCancelWin"],
    ),
    (
        "in-world HUD",
        "missing",
        "UI-022",
        "game/MainGauge.nif, Menu.nif, TargetWin.nif, TargetOppositeWin.nif, MiniMap.nif, MiniMapFull.nif, worldmap.nif, Money.nif, ActionWin.nif, ActionWin_Premium.nif, SystemWin.nif, SystemMessage.nif, HelpWin.nif, Calculator.nif, CastingBar.nif, BuffDeBuffWin.nif, PrisonTime.nif, Timeserver.nif, PlayGuideMin.nif, RevivalMenu.nif, GateChannel.nif, MapLinkGate.nif, RunButton.nif",
        "main menu, gauges, target, maps, money, actions, system messages, casting, buffs, time and guide",
        [
            "MainMenuWin", "HP_Panel", "SP_Panel", "StatusWin", "TargetWin",
            "TargetOfTheTargetWin", "MiniMapWin", "FullMapWin",
            "WorldMapWin", "WingStoneMapWin", "MoneyWin",
            "ActionWin", "SpeechBubbleWin", "SysMsgDisplayWin",
            "SystemWin", "HelpWin", "CalculatorWin", "RoarWin",
            "PrisonTimeWin", "LogoutAfterMinutesWin", "ServerTimeWin",
            "IDTimeWin", "MoveModeWin", "MinimonAutoItemUseWin",
            "WelcomeMsgWin", "BasicInfoTipWin", "StatusbuffWin",
            "CastingProgressWin", "PlayGuideMinWin", "ReviveMenuWin",
            "MapLinkGateWin", "ServerMenuWin",
        ],
    ),
    (
        "in-world HUD",
        "missing",
        "UI-024",
        "game/ChrSkill.nif, ChrSkillPwr.nif, NPCSkill.nif, QuickSlot.nif, KeyRemappingWin.nif",
        "skill list, skill power, NPC skills, quick slots and key remapping",
        [
            "SkillWin", "SkillPowerWin", "NPCSkillWin", "ShortCutHorizontalWin",
            "ShortCutHorizontalSubWin", "ShortCutVerticalWin",
            "ShortCutVerticalSubWin", "KeyRemappingWin",
        ],
    ),
    (
        "in-world HUD",
        "missing",
        "UI-025",
        "game/QuestWin.nif, QuestNewsWin.nif, QuestFinishWin.nif, NPCDialog.nif, NPCKDQuest.nif, QuestList.nif, RewardWin.nif, HolyPromis.nif, HolyPReward.nif, WTitleWin.nif, GoddessWing.nif, Collect_Main.nif, Collect_BCard.nif, Collect_CardChoice.nif, Collect_RwChoice.nif, CollectingBar.nif, QuestTime.nif, MessageWin03.nif",
        "quests, NPC dialog, rewards, collecting and the quest text box",
        [
            "QuestWin", "QuestNewsWin", "QuestFinishWin", "QuestStartItemWin",
            "EpicQuestWin", "NPCDialogWin", "NpcQuestWin", "DlgQuestListWin",
            "RewardWin", "HolyPromisWin", "HolyPromiseAddWin",
            "HolyRewardMoneyWin", "WeaponTitleWin", "WeaponTitleDeleteWin",
            "WingStoneWin", "GoddessWingWin", "CollectWin", "CollectCardWin",
            "CollectCardChoiceWin", "CollectRwChoiceWin", "GatheringWin",
            "TextWin",
        ],
    ),
    (
        "in-world HUD",
        "missing",
        "UI-026",
        "game/ChrInv.nif, ComItemWin.nif, NPCBank.nif, ItemUpgrade.nif, ItemUpgradeMsg.nif, ItemTrade.nif, NPCItem.nif, NPCSoul.nif, RandomOptionWin.nif, TermExtendWin.nif, EnchantToolTip.nif, EnchantWin01.nif, SoulPanel.nif, ProductWin.nif, ProductSkillSelect.nif, ProductBar.nif, MoverUpgrade.nif, MakeKaris.nif; shop/ShopPanel.nif",
        "inventory, equipment, storage, upgrades, NPC trade, production, pet/mover and NPC shop",
        [
            "InventoryWin", "InvWin", "ChargedItemWin", "ChargedItemInvenWin",
            "CompensationInvWin", "StorageWin", "ItemUpgradeWin",
            "ItemUpgradeMsgWin", "ItemTradeWin", "NPCItemWin", "NPCSoulWin",
            "RandomOptionWin", "TermExtendWin", "EnchantGemToolTipWin",
            "EnchantGemDeleteWin", "ItemRepairWin", "SoulStoneWin",
            "ProductionWin", "ProductSelectWin", "ProductInitWin", "ShopWin",
            "FeedMoverWin", "RidePetWin", "MakeKarisWin", "MoverUpgradeWin",
        ],
    ),
    (
        "options",
        "missing",
        "UI-027",
        "game/Option_Common.nif, Option_Graphic.nif, Option_Sound.nif, Option_System.nif, Option_UISetting.nif",
        "2015 in-world option tabs and the sound/graphic bars; the login OptionSet is a COMPACT fallback",
        [
            "OptionBaseWin", "LongGroundBar", "LongObjectBar", "ChrShadowBar",
            "ToSdOptBar", "BaGdOptBar", "EfSdOptBar", "EnEfOptBar", "ScreenWin",
        ],
    ),
    (
        "component",
        "not in scope",
        "-",
        "mixed",
        "named UI component, not a top-level window",
        [
            "SlideBar", "ArrowIcon", "BuffIcon", "ChargedIcon", "FindSlideBar",
            "AlphaOptBar", "EventPanel", "GuildQuitPanel", "SelectIcon",
            "Title1Icon", "Title2Icon", "Title3Icon", "Title4Icon",
            "SpamBlockSlideBar", "Fill_Skill_Panel", "RwGaugeBar", "EndDialog",
            "FS_NamePanel",
        ],
    ),
    (
        "community/service",
        "not in scope",
        "-",
        "resmenu/game (deferred)",
        "multiplayer, cash-shop or event system; reopen when the server slice lands",
        [
            "EventRankWin", "EventTimeWin", "KDTeamScoreWin", "PuzzleTimeWin",
            "EventFriendCountWin", "EventFriendWin", "DiceGameNpcDlgWin",
            "mhGuestBookWin", "mhEditRoomWin", "AttendCheckWin",
            "AttendRewardWin", "FriendCallWin", "FriendAddWin", "FriendWin",
            "GuildListWin", "GuildSelectWin", "ItemMallMenuWin", "ItemShopWin",
            "KQScoreWin", "MarketSearchWin", "MiniHouseInventoryWin",
            "MiniHouseMenuWin", "PartyMemberWin", "PartyJoinProposeWin",
            "PartyLootSetupWin", "ExpeditionLootSelectWin", "PkKqRankingWin",
            "PkRealTiemRankWin", "VoteWin", "GuildCombatPropensityChangeWin",
            "GuildCreateWin", "GuildMasterMenuWin", "GuildMenuWin",
            "GuildNameChangeWin", "GuildNoticeEditorWin", "GuildNpcMenuWin",
            "GuildWarInformWin", "GuildWarKillCountWin", "GuildWarStateWin",
            "GuildWin", "GTIFlagWin", "GTInformWin", "GTStatusWin",
            "GTStatusMiniWin", "GTTDiceWin", "GTTSkillWin", "GTTMiniSkillWin",
            "GuildTournamentBaseWin", "GuildTournamentScheduleWin",
            "GuildTournamentStorageWin", "ChatDisplayWin", "ChatCommandPanel",
            "SpamBlockPanel", "KingdomQuestWin", "KQuestTimeWin",
            "GMCommandWin", "KQSpringWin", "GuildTWin", "mhEmotionWin",
            "mhInfoWin", "mhInputPassWordWin", "mhJoinWin", "mhPortalListWin",
            "mhRepairObjWin", "WeddingProposeInputWin", "WeddingInfoWin",
            "WeddingProposeOutputWin", "WeddingProposeResultWin",
            "GuildAcademyMenuWin", "GuildAcademyNoticeEditorWin",
            "GuildAcademyWin", "ExpeditionMemberAddWin", "ExpeditionWin",
            "ExpedtionPartyWin", "ExpeditionRootSelectWin",
            "ExpeditionRootOptionWin", "CoinExchangeWin", "GambleWin",
            "GambleHouseCardWin", "MHDiceRewardMoneyWin",
            "MHDiceExpectMoneyWin", "SlotMachineWin", "PremiumActionWin",
            "MysteryVaultWin", "RollingDiceWin", "RollingDiceMsgWin",
            "PgEditWin", "BlockListWin", "GateChannelWin", "UserTradeWin",
            "PrivateStoreWin",
        ],
    ),
    (
        "menu/login",
        "not in scope",
        "-",
        "-",
        "registration needs the original portal; the port keeps a text notice",
        ["SignUpWin"],
    ),
    (
        "unclassified",
        "missing",
        "-",
        "-",
        "identifier not yet linked to a composition or consumer; follow-up needed",
        [],
    ),
]

# The 2015 c* tokens are script API names, not window identifiers. Each row is
# (token, target window or flag, bridge state, UI task).
API_ROWS = [
    ("cShowHelpWin", "HelpWin", "bridge", "UI-022"),
    ("cShowCharWin", "CharWin", "bridge", "UI-023"),
    ("cShowInvenWin", "InvenWin", "bridge", "UI-026"),
    ("cShowSkillWin", "SkillWin", "bridge", "UI-024"),
    ("cShowAnnounceWin", "AnnounceWin", "bridge", "UI-022"),
    ("cShowQuestNewsWin", "QuestNewsWin", "bridge", "UI-025"),
    ("cShowMiniMapSideWin", "MiniMapSideWin flag", "bridge", "UI-022"),
    ("cShowHPBar", "HP bar flag", "bridge", "UI-022"),
    ("cShowSPBar", "SP bar flag", "bridge", "UI-022"),
    ("cOpenNPCDialog", "NPCDialog", "bridge", "UI-025"),
    ("cCloseNPCDialog", "NPCDialog", "bridge", "UI-025"),
    ("cCloseShopWin", "ShopWin", "bridge", "UI-026"),
    ("cGetWin", "window query", "bridge", "-"),
    ("cGetShowWin", "window query", "bridge", "-"),
    ("cOpenQuestConditionWin", "QuestConditionWin", "bridge", "UI-025"),
    ("cCloseQuestConditionWin", "QuestConditionWin", "bridge", "UI-025"),
    ("cOpenBoxAnnounceWin", "BoxAnnounceWin", "bridge", "UI-011"),
    ("cCloseBoxAnnounceWin", "BoxAnnounceWin", "bridge", "UI-011"),
    ("cOpenTextBoxMsgWin", "TextBoxMsgWin", "bridge", "UI-025"),
    ("cCloseTextBoxMsgWin", "TextBoxMsgWin", "bridge", "UI-025"),
    ("cIsOpenCharWin", "CharWin", "bridge", "UI-023"),
    ("cIsOpenInvenWin", "InvenWin", "bridge", "UI-026"),
    ("cIsOpenSkillWin", "SkillWin", "bridge", "UI-024"),
    ("cIsOpenNPCDialog", "NPCDialog", "bridge", "UI-025"),
    ("cIsOpenQuestWin", "QuestWin", "bridge", "UI-025"),
    ("cSetOpenCharWin", "CharWin", "bridge", "UI-023"),
    ("cSetOpenInvenWin", "InvenWin", "bridge", "UI-026"),
    ("cSetOpenSkillWin", "SkillWin", "bridge", "UI-024"),
    ("cSetOpenQuestWin", "QuestWin", "bridge", "UI-025"),
]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=None)
    args = parser.parse_args()

    names = []
    for line in XREF.read_text(encoding="utf-8").splitlines():
        m = re.match(r"\| `([^`]+)` \|", line)
        if m:
            names.append(m.group(1))
    if not names:
        raise SystemExit(f"no identifiers in {XREF}")

    api_names = {row[0] for row in API_ROWS}
    assigned = {}
    for area, status, task, composition, note, row_names in ROWS:
        for name in row_names:
            if name in assigned:
                raise SystemExit(f"duplicate classification: {name}")
            assigned[name] = (area, status, task, composition, note)
    for name in api_names:
        if name in assigned:
            raise SystemExit(f"API token also classified as a window: {name}")
        assigned[name] = ("script API", "bridge implemented", "-", "-", "not a window identifier")

    missing = [n for n in names if n not in assigned]
    extra = [n for n in assigned if n not in names]
    if missing or extra:
        print(f"missing ({len(missing)}): {', '.join(missing)}", file=sys.stderr)
        print(f"extra ({len(extra)}): {', '.join(extra)}", file=sys.stderr)
        return 1

    by_group = {}
    for name in names:
        area, status, task, composition, note = assigned[name]
        by_group.setdefault((area, status, task, composition, note), []).append(name)

    status_counts = {}
    area_counts = {}
    for name in names:
        area, status, _, _, _ = assigned[name]
        status_counts[status] = status_counts.get(status, 0) + 1
        area_counts[area] = area_counts.get(area, 0) + 1

    lines = [
        "# UI window inventory, 2015 client",
        "",
        "Hand-checked audit for `UI-001`. Source identifier list:",
        "`docs/generated/UI_WINDOW_XREFS-2015.md` (260 identifiers from the",
        "2015 DE `Fiesta.bin`). Composition evidence: the 2015 `resmenu` tree",
        "and the NIF node names extracted with `nifdump --parse`.",
        "",
        "The identifier list is not a one-to-one file list. `resmenu` contains",
        "263 NIFs, many of them components or multi-window compositions. The",
        "tables below therefore group windows by slice and name the authored",
        "composition candidate; the exact runtime binding is the slice's job.",
        "",
        "## Summary",
        "",
        "| Status | Count |",
        "|---|---:|",
    ]
    for status in sorted(status_counts):
        lines.append(f"| {status} | {status_counts[status]} |")
    lines += [
        f"| **total** | **{len(names)}** |",
        "",
        "| Area | Count |",
        "|---|---:|",
    ]
    for area in sorted(area_counts):
        lines.append(f"| {area} | {area_counts[area]} |")

    lines += [
        "",
        "## Authored NIF roots (2015 DE)",
        "",
        "Counted on 2026-12-09 from the 2015 DE install. The file count is larger",
        "than the identifier count because many NIFs are components or one",
        "multi-window composition.",
        "",
        "| Directory | NIFs |",
        "|---|---:|",
        "| `resmenu/account` | 6 |",
        "| `resmenu/charselect` | 6 |",
        "| `resmenu/charcreate` | 27 |",
        "| `resmenu/game` | 218 |",
        "| `resmenu/shop` | 4 |",
        "| `resmenu/Common` | 2 |",
        "| **total** | **263** |",
        "",
        "## Implemented",
        "",
        "| Area | Task | Windows | Composition | Note |",
        "|---|---|---|---|---|",
    ]
    for (area, status, task, composition, note), group in sorted(
        by_group.items(), key=lambda item: (item[0][0], item[0][2])
    ):
        if status != "implemented":
            continue
        lines.append(
            f"| {area} | {task} | {', '.join(f'`{n}`' for n in group)} | {composition} | {note} |"
        )

    lines += [
        "",
        "## Missing, in scope",
        "",
        "| Area | Task | Windows | Composition candidate | Note |",
        "|---|---|---|---|---|",
    ]
    for (area, status, task, composition, note), group in sorted(
        by_group.items(), key=lambda item: (item[0][2], item[0][0])
    ):
        if status != "missing":
            continue
        lines.append(
            f"| {area} | {task} | {', '.join(f'`{n}`' for n in group)} | {composition} | {note} |"
        )

    lines += [
        "",
        "## Not in scope",
        "",
        "| Area | Windows | Reason |",
        "|---|---|---|",
    ]
    for (area, status, task, composition, note), group in sorted(
        by_group.items(), key=lambda item: (item[0][0], item[0][2])
    ):
        if status != "not in scope":
            continue
        lines.append(f"| {area} | {', '.join(f'`{n}`' for n in group)} | {note} |")

    lines += [
        "",
        "## Script API tokens",
        "",
        "These `c*` names are API functions, not window identifiers. The bridge",
        "state exists in `crates/fiesta-runtime/src/script_bridge.rs`; the UI",
        "consumer is the gap recorded in the task column. Some targets (`CharWin`,",
        "`InvenWin`, `AnnounceWin`, `QuestConditionWin`, `TextBoxMsgWin`) are",
        "script tokens and do not appear as standalone names in the 2015 list.",
        "",
        "| Token | Target | Bridge | UI task |",
        "|---|---|---|---|",
    ]
    for token, target, bridge, task in API_ROWS:
        lines.append(f"| `{token}` | {target} | {bridge} | {task} |")

    lines += [
        "",
        "## Composition gaps",
        "",
        "- `ScreenWin` and `ServerMenuWin` are missing but no authored NIF was",
        "  linked; `UI-022` and `UI-027` own the follow-up.",
        "- Community, cash-shop and event windows are inventoried but deferred;",
        "  they are not part of the offline single-player slice.",
        "- Composition names are hand-checked against `resmenu`; the exact",
        "  identifier-to-NIF binding is the slice's job, not a claim of this",
        "  audit.",
        "- The 2015 `OptionBaseWin` is not the COMPACT `OptionSet.nif`; the",
        "  current options window is a documented COMPACT fallback (`UI-027`).",
        "",
    ]

    text = "\n".join(lines)
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(text, encoding="utf-8")
        print(f"wrote {args.out} ({len(names)} identifiers)")
    else:
        sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
