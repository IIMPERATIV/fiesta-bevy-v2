---
id: UI-025
title: Quests, collecting and NPC dialog
category: ui
status: todo
priority: p2
depends_on: [UI-001, GAME-007, GAME-008]
evidence:
  - docs/generated/UI_WINDOW_INVENTORY-2015.md
  - crates/fiesta-runtime/src/script_bridge.rs
  - docs/tasks/game/Done/SCRIPT-001-host-api-audit.md
acceptance:
  - QuestWin, QuestNewsWin, QuestFinishWin, NPCDialog, NPCKDQuest, QuestList, RewardWin, HolyPromis/HolyPReward, WTitleWin, GoddessWing, Collect_Main/CollectingBar and QuestTime compose from the 2015 resmenu/game NIFs
  - NpcDialog, QuestWin, QuestNews, QuestCondition and TextBoxMsg script state opens and closes the authored windows
  - the collect and gather progress surfaces bind to their typed state
  - a fixed capture shows the NPC dialog and quest windows and tools/verify is green
---

# UI-025 Quests, collecting and NPC dialog

## Context

`UI-001` inventories the quest and NPC surfaces. `SCRIPT-001` maps the
`cOpenNPCDialog`/`cCloseNPCDialog`, `cShowQuestNewsWin`,
`cOpenQuestConditionWin` and `cOpenTextBoxMsgWin` calls to typed state, but the
authored windows are not composed. The tutorial already waits at
`OpenNPCDialog`, so this slice is the first visible quest consumer.

## Scope

- Compose the authored quest, NPC dialog, reward, collect and gather windows.
- Bind `WindowId::NpcDialog`, `QuestWin`, `QuestNewsWin`,
  `QuestConditionWin` and `TextBoxMsgWin` to the authored surfaces.
- Wire the quest list, news, finish, reward and collect progress.
- Add a fixed capture and tests for the open/close state.

## Out of scope

- Quest rules and server data (`GAME-008`).
- Inventory and item rewards (`UI-026`).
- The in-world HUD core (`UI-022`).
- The tutorial clock and script state (`GAME-008`).

## Acceptance

- The authored quest and NPC dialog windows compose and match the 2015 layout.
- The script state opens and closes the correct window.
- A missing quest, NPC or reward asset is a typed error or a marked fallback.
- `tools/verify` is green.
