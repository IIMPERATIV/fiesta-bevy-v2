---
id: SCRIPT-001
title: Host API completion audit
category: game
status: done
priority: p3
closed: 2026-12-09
depends_on: []
evidence:
  - crates/fiesta-script/src/host.rs
  - crates/fiesta-script/src/lib.rs
  - crates/fiesta-script/src/vm.rs
  - crates/fiesta-runtime/src/script_bridge.rs
  - crates/fiesta-server/src/ai.rs
  - game/src/menu/message.rs
  - docs/research/lua-api.md
  - docs/tasks/game/Done/F4-script-bridge.md
  - docs/tasks/game/Done/F4-script-state.md
  - docs/tasks/game/Done/F4-tutorial.md
  - docs/tasks/game/ToDo/GAME-007-npc-placement-and-dialog.md
  - docs/tasks/game/ToDo/GAME-008-tutorial-handoff-and-first-quest.md
  - docs/tasks/game/ToDo/GAME-011-offline-world-loop.md
acceptance:
  - every measured c* call is classified as implemented, stubbed or out of scope
  - every query has a ScriptWorld source or a typed error
  - the next script slices are written as tasks
  - the audit does not add a fallback or a silent no-op
---

# SCRIPT-001 Host API completion audit

## 1. Measured basis

The client surface is `EngineFn::ALL` in `crates/fiesta-script/src/host.rs`:
**98 distinct `c*` names**, asserted by `engine_fn_surface_covers_all_measured_names`
in `crates/fiesta-script/src/lib.rs`. The names come from the union of the seven
shipped client chunks, the older COMPACT build and the server-AI scripts, as
recorded in `docs/research/lua-api.md`.

| Measurement | Value | Source |
|---|---:|---|
| Client `c*` names | 98 | `crates/fiesta-script/src/host.rs` |
| Client commands (`apply_engine_call`) | 72 | `crates/fiesta-runtime/src/script_bridge.rs` |
| Client queries (`cGet*`, `cIs*`) | 26 | `crates/fiesta-runtime/src/script_bridge.rs` |
| Shipped client chunks | 7 | `docs/research/lua-api.md` |
| Client chunk functions | 82 | `docs/research/lua-api.md`, `crates/fiesta-script/src/lib.rs` |
| Client chunk instructions | 3,790 | `docs/research/lua-api.md`, `crates/fiesta-script/src/lib.rs` |
| Client VM opcodes | 21 measured, 40 known | `crates/fiesta-script/src/chunk.rs` |
| Client chunk version | Lua 5.2.2 (`0x52`) | `docs/research/lua-api.md` |
| Server AI `c*` names | 30 | `crates/fiesta-server/src/ai.rs` |
| Server AI twins | Lua 5.1 (`0x51`) | `crates/fiesta-server/src/ai.rs` |

The seven chunks are `common.script`, `TutorialData.script`, `Tutorial.script`,
`TutorialFunc.script`, `NewbieData.script`, `NewbieFunc.script` and
`NewbieImprove.script`. F4 closed in three steps:

- `F4-S0-S3` (`F4-script-bridge.md`): chunk reader, VM, typed host, camera/menu
  bridge. S3 installed `CameraControl`, `WindowState` and the request queue.
- `F4-S4A` (`F4-script-state.md`): typed `WindowId`/`MenuId`/`LockId`,
  `ScriptWorld`, `MissingWorldState`, and typed handling for all 98 names
  through `apply_engine_call` plus `answer_query`.
- `F4-S4B` (`F4-tutorial.md`): tutorial step machine, multi-value `cGetWin`,
  30 server AI names as read-only data, `.luac` twins proven to be 5.1.

The classification below is static: every `EngineFn` variant was matched against
its `apply_engine_call` arm or its `answer_query` arm. The task rules forbid
`cargo` in this audit, so no new capture or corpus run was made. The F4 documents
supply the measured runtime behaviour; this audit only cross-checks the source.

State vocabulary used in the tables:

- **implemented** — `apply_engine_call` writes typed bridge state.
- **query** — `answer_query` answers from `ScriptWorld`.
- **request** — stored in `ScriptRequests` or `PlayerMotion`; no consumer yet.
- **missing** — `ScriptError::MissingWorldState`.
- **stub** — none. There is no stub arm and no empty match arm.
- **out of scope** — server-only semantics or no client consumer; still stored
  or typed, never dropped.

Totals: **62 implemented actions**, **10 request-only calls**, **16 answered
queries**, **10 missing-world-state queries**, **0 stubs**, **0 unclassified**.
No measured name falls through to `UnsupportedCall`.

In the three required labels: 88 client calls are implemented at the host
boundary (62 actions, 10 stored requests, 16 answered queries), 0 are stubbed,
and 10 are deliberately typed errors rather than implementations. The 30 server
AI names are out of scope for the client runtime. No call is unclassified.

## 2. Classification table

### Camera

| Call | State | `apply_engine_call` arm / world source | Consumer | Notes |
|---|---|---|---|---|
| `cGetCameraCtrl` | query | `answer_query` `CGetCameraCtrl` → `ScriptWorld.camera_active` | GAME-006, GAME-008 | live from `CameraControl.active`; returns 1/0 |
| `cSetCameraCtrl` | implemented | `CSetCameraCtrl` → `CameraControl.active` | GAME-006, GAME-008 | requires bool; absent → `MissingArgument` |
| `cMoveCamera` | implemented | `CMoveCamera` → `CameraControl.request`, `active`, `transition_frames` | GAME-006, GAME-008 | five measured args; 60-frame transition is `FallbackReason::ScriptTransitionDefault` |
| `cResetCamera` | implemented | `CResetCamera` → clears `CameraControl` | GAME-006, GAME-008 | no args |

### Input

| Call | State | Arm / world source | Consumer | Notes |
|---|---|---|---|---|
| `cSetEnableInput` | implemented | `CSetEnableInput` → `WindowState.input_enabled` | GAME-006, GAME-007 | required bool; no game consumer yet |

### Windows

All rows write `WindowState.open` through `set_open`. A missing identifier is
not possible here because the arm carries the typed `WindowId`; the window
token is only parsed for `cGetWin`/`cGetShowWin`.

| Call | State | Arm | Consumer | Notes |
|---|---|---|---|---|
| `cSetOpenCharWin` | implemented | `CSetOpenCharWin` → `CharWin` | GAME-010, UI-001 | required bool |
| `cSetOpenInvenWin` | implemented | `CSetOpenInvenWin` → `InvenWin` | GAME-010, UI-001 | required bool |
| `cSetOpenQuestWin` | implemented | `CSetOpenQuestWin` → `QuestWin` | GAME-008, UI-001 | required bool |
| `cSetOpenSkillWin` | implemented | `CSetOpenSkillWin` → `SkillWin` | GAME-009, UI-001 | required bool |
| `cOpenFreeStat` | implemented | `COpenFreeStat` → `FreeStat` | GAME-009, UI-001 | no args |
| `cOpenPlayGuide` | implemented | `COpenPlayGuide` → `PlayGuide` | GAME-008 | no args |
| `cOpenQuestConditionWin` | implemented | `COpenQuestConditionWin` → `QuestConditionWin` | GAME-008, UI-001 | no args |
| `cShowCharWin` | implemented | `CShowCharWin` → `CharWin` | GAME-010, UI-001 | `arg_bool(0).unwrap_or(true)`; absent arg shows |
| `cShowInvenWin` | implemented | `CShowInvenWin` → `InvenWin` | GAME-010, UI-001 | `unwrap_or(true)` |
| `cShowSkillWin` | implemented | `CShowSkillWin` → `SkillWin` | GAME-009, UI-001 | `unwrap_or(true)` |
| `cShowHelpWin` | implemented | `CShowHelpWin` → `HelpWin` | UI-001 | `unwrap_or(true)` |
| `cShowAnnounceWin` | implemented | `CShowAnnounceWin` → `AnnounceWin` | UI-001 | `unwrap_or(true)` |
| `cShowQuestNewsWin` | implemented | `CShowQuestNewsWin` → `QuestNewsWin` | GAME-008, UI-001 | `unwrap_or(true)` |
| `cShowMiniMapSideWin` | implemented | `CShowMiniMapSideWin` → `MiniMapSideWin` | UI-001 | `unwrap_or(true)` |
| `cCloseNPCDialog` | implemented | `CCloseNPCDialog` → removes `NpcDialog` | GAME-007 | no args; the external open path is a SCRIPT-003 gap |
| `cCloseBoxAnnounceWin` | implemented | `CCloseBoxAnnounceWin` → removes `BoxAnnounceWin` | GAME-008, UI-001 | no args |
| `cCloseQuestConditionWin` | implemented | `CCloseQuestConditionWin` → removes `QuestConditionWin` | GAME-008 | no args |
| `cCloseTextBoxMsgWin` | implemented | `CCloseTextBoxMsgWin` → removes `TextBoxMsgWin` | GAME-008, UI-001 | no args |
| `cCloseShopWin` | implemented | `CCloseShopWin` → removes `ShopWin` | GAME-010 | no args |

`apply_window_state` drives any entity tagged `ScriptWindow(WindowId)`. In the
current tree no game scene tags one, so the bridge consumer exists and the game
consumer is `UI-001`/`GAME-007`.

### HUD flags

| Call | State | Arm / world source | Consumer | Notes |
|---|---|---|---|---|
| `cShowBasicInfo` | implemented | `CShowBasicInfo` → `flags` `BasicInfo` | UI-001 | `unwrap_or(true)` |
| `cShowInterface` | implemented | `CShowInterface` → `flags` `Interface` | UI-001 | `unwrap_or(true)` |
| `cShowHPBar` | implemented | `CShowHPBar` → `flags` `HpBar` | UI-001, GAME-009 | `unwrap_or(true)` |
| `cShowNPCName` | implemented | `CShowNPCName` → `flags` `NpcName` | UI-001, GAME-007 | `unwrap_or(true)` |
| `cEnablePlayGuide` | implemented | `CEnablePlayGuide` → `flags` `PlayGuide` | GAME-008 | required bool |
| `cTutorialEnable` | implemented | `CTutorialEnable` → `WindowState.tutorial_enabled` | GAME-008 | required bool |
| `cHideNewbieToolTip` | implemented | `CHideNewbieToolTip` → `WindowState.newbie_tooltip_hidden = true` | GAME-008 | no args |

### Blink

`MenuId::blink_call` maps the eight window-blink arms to a menu; the three
remove arms clear the matching menu. The cadence is
`SCRIPT_BLINK_HALF_PERIOD = ValueSource::Fallback { 0.5, NoAuthoredUnit }`.

| Call | State | Arm / world source | Consumer | Notes |
|---|---|---|---|---|
| `cBlinkMainMenu` | implemented | `CBlinkMainMenu` → `blinking` `MainMenu`, `main_menu_blink` | UI-001, GAME-007 | optional type argument; absent → `None` |
| `cBlinkEffect` | implemented | `CBlinkEffect` → `blinking` `Effect`, `effect_blink` | UI-001 | optional type argument |
| `cBlinkFreeStat` | implemented | `CBlinkFreeStat` → `blinking` `FreeStat` | GAME-009, UI-001 | `MenuId::blink_call` |
| `cBlinkInven` | implemented | `CBlinkInven` → `blinking` `Inven` | GAME-010, UI-001 | `MenuId::blink_call` |
| `cBlinkItemShop` | implemented | `CBlinkItemShop` → `blinking` `ItemShop` | GAME-010 | `MenuId::blink_call` |
| `cBlinkQuestAccept` | implemented | `CBlinkQuestAccept` → `blinking` `QuestAccept` | GAME-008 | `MenuId::blink_call` |
| `cBlinkShortCut` | implemented | `CBlinkShortCut` → `blinking` `ShortCut` | UI-001 | `MenuId::blink_call` |
| `cBlinkSkill` | implemented | `CBlinkSkill` → `blinking` `Skill` | GAME-009, UI-001 | `MenuId::blink_call` |
| `cBlinkSkillShop` | implemented | `CBlinkSkillShop` → `blinking` `SkillShop` | GAME-009, GAME-010 | `MenuId::blink_call` |
| `cBlinkStoneShop` | implemented | `CBlinkStoneShop` → `blinking` `StoneShop` | GAME-010 | `MenuId::blink_call` |
| `cRemoveBlinkEffect` | implemented | `CRemoveBlinkEffect` → clears `Effect` + `effect_blink` | UI-001 | no args |
| `cRemoveBlinkMainMenu` | implemented | `CRemoveBlinkMainMenu` → clears `MainMenu` + `main_menu_blink` | UI-001, GAME-007 | no args |
| `cRemoveQuestBlinkEffect` | implemented | `CRemoveQuestBlinkEffect` → clears `QuestAccept` | GAME-008 | no args |

### Locks and shop state

`set_lock` writes `WindowState.locked`. `cSetItemShopTab` stores
`item_shop_tab: Option<i64>`, `cSetRegistSkill` stores
`regist_skill: Option<bool>`, `cSetServantFlag` stores `servant: bool`.

| Call | State | Arm / world source | Consumer | Notes |
|---|---|---|---|---|
| `cSetLockItemSell` | implemented | `CSetLockItemSell` → `LockId::ItemSell` | GAME-010 | required bool |
| `cSetLockItemShop` | implemented | `CSetLockItemShop` → `LockId::ItemShop` | GAME-010 | required bool |
| `cSetLockItemShopTab` | implemented | `CSetLockItemShopTab` → `LockId::ItemShopTab` | GAME-010 | required bool |
| `cLockItemShopInv` | implemented | `CLockItemShopInv` → `LockId::ItemShopInv` | GAME-010 | required bool |
| `cSetLockSkillShop` | implemented | `CSetLockSkillShop` → `LockId::SkillShop` | GAME-009, GAME-010 | required bool |
| `cSetLockSkillShopTab` | implemented | `CSetLockSkillShopTab` → `LockId::SkillShopTab` | GAME-009, GAME-010 | required bool |
| `cLockSkillShopInv` | implemented | `CLockSkillShopInv` → `LockId::SkillShopInv` | GAME-009, GAME-010 | required bool |
| `cSetLockStoneShop` | implemented | `CSetLockStoneShop` → `LockId::StoneShop` | GAME-010 | required bool |
| `cSetLockStoneShopTab` | implemented | `CSetLockStoneShopTab` → `LockId::StoneShopTab` | GAME-010 | required bool |
| `cLockStoneShopInv` | implemented | `CLockStoneShopInv` → `LockId::StoneShopInv` | GAME-010 | required bool |
| `cSetHideQuestGiveUp` | implemented | `CSetHideQuestGiveUp` → `LockId::QuestGiveUp` | GAME-008 | required bool |
| `cSetItemShopTab` | implemented | `CSetItemShopTab` → `WindowState.item_shop_tab` | GAME-010 | optional number; absent → `None` |
| `cSetRegistSkill` | implemented | `CSetRegistSkill` → `WindowState.regist_skill` | SCRIPT-003 | optional bool; `cIsRegistSkill` is not yet answered from it |
| `cSetServantFlag` | implemented | `CSetServantFlag` → `WindowState.servant` | GAME-011 | required bool; server-scope, no client consumer |

### Ground object and tutorial mark

| Call | State | Arm / world source | Consumer | Notes |
|---|---|---|---|---|
| `cShowGroundObject` | implemented | `CShowGroundObject` → `WindowState.ground_objects` | GAME-008 | requires name + bool; missing → `MissingArgument` |
| `cShowTutorialMark` | implemented | `CShowTutorialMark` → `WindowState.tutorial_mark` | GAME-008 | three numbers set `[x, y, size]`; no args clear; partial numbers clear |

### Text screen effect

| Call | State | Arm / world source | Consumer | Notes |
|---|---|---|---|---|
| `cStartTextScreenEffect` | implemented | `CStartTextScreenEffect` → `text_effect = true` | UI-001, GAME-008 | no args |
| `cStopTextScreenEffect` | implemented | `CStopTextScreenEffect` → `text_effect = false` | UI-001, GAME-008 | no args |

### Message

| Call | State | Arm / world source | Consumer | Notes |
|---|---|---|---|---|
| `cScriptMsg` | implemented | `CScriptMsg` → `WindowState.messages` | UI-011 | requires string; consumer `game/src/menu/message.rs::drain_script` exists, but the resource is optional |

`drain_script` takes `WindowState.messages` and requests a typed
`MessageRequest::notice(...)` with `MessageSource::Script`. It runs in the menu
schedule only when the optional `WindowState` resource is present. The bridge
plugin is not installed in `game/` after the reset, so the system is implemented
and tested but not live in the current schedule.

### Requests and motion

| Call | State | Arm / storage | Consumer | Notes |
|---|---|---|---|---|
| `cMoveMainChar` | request | `CMoveMainChar` → `PlayerMotion.move_to` | GAME-006 | three args; no system reads `PlayerMotion` in `game/` yet |
| `cLoadChar` | request | queued in `ScriptRequests.calls` | GAME-007 | no consumer; queue is never drained |
| `cDeleteChar` | request | queued in `ScriptRequests.calls` | GAME-007 | no consumer |
| `cActChar` | request | queued in `ScriptRequests.calls` | GAME-007, GAME-009 | no consumer |
| `cActSkill` | request | queued in `ScriptRequests.calls` | GAME-009 | no consumer |
| `cLoadEffect` | request | queued in `ScriptRequests.calls` | GAME-009 | no consumer |
| `cAIScriptSet` | request | queued in `ScriptRequests.calls` | GAME-011 | server-scope; no consumer |
| `cStaticDamage_smo` | request | queued in `ScriptRequests.calls` | GAME-009, GAME-011 | server-scope; no consumer |
| `cAckMainStep` | request | queued in `ScriptRequests.calls` | GAME-008 | tutorial acknowledgement; no consumer |
| `cExecCheck` | request | queued in `ScriptRequests.calls` | GAME-011 | server-scope; no consumer |

`ScriptRequests.calls` is appended by `apply_engine_call` and has no reader in
`crates/fiesta-runtime` or `game/`. The calls are stored, not dropped, but the
queue grows without bound and no consumer sees it. SCRIPT-004 owns the drain
contract.

The server-scope names inside the 98 are `cAIScriptSet`, `cExecCheck`,
`cStaticDamage_smo` (stored requests) and `cSetServantFlag` (applied to
`WindowState.servant`). None has a client consumer; GAME-011 owns their server
semantics.

### Queries

The full source check is section 3. This table is the per-call classification.

| Call | State | `answer_query` arm / source | Consumer | Notes |
|---|---|---|---|---|
| `cGetCharMode` | query | `CGetCharMode` → `char_mode` | GAME-006 | 0 from `from_state`; no producer |
| `cGetCharPos` | missing | `CGetCharPos` → `MissingWorldState` | SCRIPT-002 | table return; host cannot allocate a table |
| `cGetClass` | query | `CGetClass` → `class` | GAME-008 | 0 from `from_state`; no producer |
| `cGetCurTime` | query | `CGetCurTime` → `cur_time_ms` | GAME-008 | 0 from `from_state`; caller sets it in tests only |
| `cGetMainCharHandle` | query | `CGetMainCharHandle` → `main_char_handle` | GAME-008 | 0 from `from_state`; caller sets it in tests only |
| `cGetQuestStatus` | missing | `CGetQuestStatus` → `MissingWorldState` | SCRIPT-006, GAME-008 | no quest state yet |
| `cGetRemainStatPoint` | missing | `CGetRemainStatPoint` → `MissingWorldState` | SCRIPT-006, GAME-009 | no stat state yet |
| `cGetShowWin` | query | `CGetShowWin` → `visible(WindowId)` | UI-001, GAME-007 | parses the authored token; unknown token → `MissingWorldState` |
| `cGetWin` | query | `CGetWin` → `visible(WindowId)` | GAME-007, GAME-008 | two values; see section 3 |
| `cIsAttack` | query | `CIsAttack` → `attacking` | GAME-009 | false from `from_state`; no producer |
| `cIsBuyStone` | missing | `CIsBuyStone` → `MissingWorldState` | SCRIPT-006, GAME-010 | no shop state yet |
| `cIsDuringMove` | query | `CIsDuringMove` → `moving` | GAME-006 | false from `from_state`; no producer |
| `cIsEndTextScreenEffect` | query | `CIsEndTextScreenEffect` → `!text_effect` | UI-001, GAME-008 | inverse of the flag |
| `cIsEndWar` | missing | `CIsEndWar` → `MissingWorldState` | SCRIPT-006, GAME-009 | no war state |
| `cIsEquipItem` | missing | `CIsEquipItem` → `MissingWorldState` | SCRIPT-006, GAME-010 | no equipment state |
| `cIsHaveItem` | missing | `CIsHaveItem` → `MissingWorldState` | SCRIPT-006, GAME-010 | no inventory state |
| `cIsLearnSkill` | missing | `CIsLearnSkill` → `MissingWorldState` | SCRIPT-006, GAME-009 | no skill state |
| `cIsOpenCharWin` | query | `CIsOpenCharWin` → `visible(CharWin)` | GAME-010, UI-001 | open or flag |
| `cIsOpenInvenWin` | query | `CIsOpenInvenWin` → `visible(InvenWin)` | GAME-010, UI-001 | open or flag |
| `cIsOpenItemShop` | query | `CIsOpenItemShop` → `visible(ItemShop)` | GAME-010 | open or flag |
| `cIsOpenQuestWin` | query | `CIsOpenQuestWin` → `visible(QuestWin)` | GAME-008, UI-001 | open or flag |
| `cIsOpenSkillShop` | query | `CIsOpenSkillShop` → `visible(SkillShop)` | GAME-009, GAME-010 | open or flag |
| `cIsOpenSkillWin` | query | `CIsOpenSkillWin` → `visible(SkillWin)` | GAME-009, UI-001 | open or flag |
| `cIsRegistSkill` | missing | `CIsRegistSkill` → `MissingWorldState` | SCRIPT-003 | `WindowState.regist_skill` exists but is not mirrored |
| `cIsSelectSkill` | missing | `CIsSelectSkill` → `MissingWorldState` | SCRIPT-006, GAME-009 | no skill state |

## 3. Query table

`ScriptWorld` is built by `ScriptWorld::from_state(window, camera)`. It copies
`open`, `flags`, `ground_objects`, `camera_active`, `input_enabled`,
`tutorial_enabled`, `text_effect` and `servant`. It sets `cur_time_ms`,
`main_char_handle`, `class`, `char_mode`, `moving` and `attacking` to zero/false
and has no `regist_skill` field. `ScriptRunner::set_world` is the only way to
change the snapshot; in the current tree no game system calls it.

| Query | `ScriptWorld` source | Return shape | `from_state` population | Status | Follow-up |
|---|---|---|---|---|---|
| `cGetCameraCtrl` | `camera_active` | 1/0 | from `CameraControl.active` | answered | — |
| `cGetCharMode` | `char_mode` | number | 0, no producer | answered, stale | SCRIPT-003 |
| `cGetCharPos` | none | table | — | `MissingWorldState` | SCRIPT-002 |
| `cGetClass` | `class` | number | 0, no producer | answered, stale | SCRIPT-003 |
| `cGetCurTime` | `cur_time_ms` | number | 0, no producer | answered, stale | SCRIPT-003 |
| `cGetMainCharHandle` | `main_char_handle` | number | 0, no producer | answered, stale | SCRIPT-003 |
| `cGetQuestStatus` | none | number | — | `MissingWorldState` | SCRIPT-006 |
| `cGetRemainStatPoint` | none | number | — | `MissingWorldState` | SCRIPT-006 |
| `cGetShowWin` | `open` + `flags` | 1/0 | from `WindowState` | answered | SCRIPT-003 for external opens |
| `cGetWin` | `open` + `flags` | two values | from `WindowState` | answered | SCRIPT-003 for external opens |
| `cIsAttack` | `attacking` | 1/0 | false, no producer | answered, stale | SCRIPT-003 |
| `cIsBuyStone` | none | number | — | `MissingWorldState` | SCRIPT-006 |
| `cIsDuringMove` | `moving` | 1/0 | false, no producer | answered, stale | SCRIPT-003 |
| `cIsEndTextScreenEffect` | `text_effect` | 1/0, inverted | from `WindowState` | answered | — |
| `cIsEndWar` | none | number | — | `MissingWorldState` | SCRIPT-006 |
| `cIsEquipItem` | none | number | — | `MissingWorldState` | SCRIPT-006 |
| `cIsHaveItem` | none | number | — | `MissingWorldState` | SCRIPT-006 |
| `cIsLearnSkill` | none | number | — | `MissingWorldState` | SCRIPT-006 |
| `cIsOpenCharWin` | `open` + `flags` | 1/0 | from `WindowState` | answered | — |
| `cIsOpenInvenWin` | `open` + `flags` | 1/0 | from `WindowState` | answered | — |
| `cIsOpenItemShop` | `open` + `flags` | 1/0 | from `WindowState` | answered | — |
| `cIsOpenQuestWin` | `open` + `flags` | 1/0 | from `WindowState` | answered | — |
| `cIsOpenSkillShop` | `open` + `flags` | 1/0 | from `WindowState` | answered | — |
| `cIsOpenSkillWin` | `open` + `flags` | 1/0 | from `WindowState` | answered | — |
| `cIsRegistSkill` | none (bridge field `regist_skill`) | number | not copied | `MissingWorldState` | SCRIPT-003 |
| `cIsSelectSkill` | none | number | — | `MissingWorldState` | SCRIPT-006 |

Result for the acceptance item: every one of the 26 queries has either a
`ScriptWorld` field or `ScriptError::MissingWorldState`. There is no third path.
The caveat is population: six fields exist but are zeroed by `from_state`, and
`regist_skill` is not in the snapshot at all. Those are SCRIPT-003 work, not
silent answers added here.

### Multi-value `cGetWin`

`ScriptHost::call` returns `Result<Vec<Value>, ScriptError>`, so multi-value
returns are part of the contract. `cGetWin` is the measured two-value case:

- while the window is not visible: `(true, name)`;
- once visible: `(false, nil)`.

The caller keeps the name until the window exists, then polls `cGetShowWin`.
The return type is `bool` plus `string|nil`. An unknown window token is
`MissingWorldState`, not an empty string.

### Table-returning `cGetCharPos`

`cGetCharPos` is the measured table-returning query. It is
`MissingWorldState` today. The VM owns `TableStore` and allocates table IDs in
`OP_NEWTABLE` and `require`; `ScriptHost::call` can only return `Value`s and has
no handle to allocate a table. A host that invents a `TableId` would address
another script's table or panic, so the gap is a typed error. SCRIPT-002 owns
the protocol change.

### Query value type

All boolean scalar queries return `1.0`/`0.0`, not `true`/`false`
(`answer_query` ends in `Value::from(if state { 1.0 } else { 0.0 })`).
`cGetWin` returns real booleans. This audit did not inspect the chunks for
truthiness-vs-comparison use. Lua treats `0` as true, so the measured type must
be confirmed against the chunk before the bridge can claim parity. SCRIPT-002
owns that measurement. This is an unverified contract, not a silent fallback.

## 4. Server Lua 5.1

`crates/fiesta-server/src/ai.rs` measures **30 distinct `c*` names** in the four
plain `.lua` AI files under `9Data/Shine/AIScript`. The crate reads names only:
`parse_ai_script` strips comments and strings, records measured `AiFn` names and
keeps unknown names in `AiScript::unknown`. `load_ai_scripts` reads `.lua`
files; it never executes them. There is no `AiHost`, no server VM, no world
state (mob, NPC, aggro, abstate, field, target) and no runner.

| Group | Calls |
|---|---|
| Spawn, regen, field, abstate | `cMobRegen_Obj`, `cMobRegen_XY`, `cGroupRegen`, `cEffectRegen_XY`, `cRegenGroupActiv`, `cMagicFieldSpread`, `cVanishAll`, `cNPCVanish`, `cAbstateRestTime`, `cResetAbstate`, `cSetAbstate`, `cSetNPCParam` |
| Aggro, target, combat | `cAggroList`, `cGetTargetList`, `cDamaged`, `cObjectHP`, `cIsObjectDead`, `cSkillBlast`, `cNPCSkillUse`, `cTargetHandle` |
| World query | `cObjectLocate`, `cObjectType`, `cCurSec`, `cCurrentSecond`, `cRandomInt` |
| Chat and log | `cNPCChat`, `cMessage`, `cDebugLog` |
| AI control | `cAIScriptFunc`, `cAIScriptSet` |

Status:

- **Read-only.** The 30 names are data. No call is implemented, executed or
  given a return value.
- **Missing runner and VM.** The client VM is Lua 5.2.2 and executes precompiled
  chunks. The server twins are Lua 5.1 (`0x51`); `parse_chunk` rejects them with
  `BadVersion(0x51)`. The plain `.lua` files are source text and there is no Lua
  source compiler in the workspace.
- **Missing data contract.** Only names are measured. Argument order, return
  shape, object handles and units are not.
- **Out of scope for the client slices.** GAME-006 through GAME-010 do not need
  the server AI to run. GAME-011 needs the runner; the spawn, regen, field,
  abstate, aggro and combat groups carry its rules, while the world-query,
  chat/log and AI-control groups are host support for executing the scripts.
- **Measurement boundary.** `docs/research/lua-api.md` attributes four names to
  server AI: `cAIScriptSet`, `cExecCheck`, `cSetServantFlag` and
  `cStaticDamage_smo`. The 30-name plain-AI set contains only `cAIScriptSet`;
  the other three are typed in `EngineFn` but are not part of the measured 30.
  SCRIPT-005 must measure them before claiming the full server surface.

SCRIPT-005 owns the Lua 5.1 reader, the typed `AiHost` and the runner. This
audit adds no server execution and no guessed server rule.

## 5. Follow-up tasks

| Task | Title | One step |
|---|---|---|
| SCRIPT-002 | Host call protocol and table-returning `cGetCharPos` | Return a VM-owned table for the measured position shape; settle query value types and show-call arity. |
| SCRIPT-003 | `ScriptWorld` snapshot completeness | Fill every query field from live state, including externally opened windows and `regist_skill`; absent sources stay typed errors. |
| SCRIPT-004 | Script request consumers | Drain `ScriptRequests` and `PlayerMotion` through named consumers; no stored call is dropped or silently ignored. |
| SCRIPT-005 | Lua 5.1 server AI runner | Parse and execute one compiled 5.1 AI script against a typed `AiHost` with the measured 30-call surface. |
| SCRIPT-006 | Remaining query sources | Give the eight item/quest/skill/stat queries a typed source or an explicit out-of-scope decision. |

The task files are in `docs/tasks/game/ToDo/`. GAME-007, GAME-008, GAME-009,
GAME-010 and GAME-011 stay the consumers; none of the SCRIPT tasks duplicates
their gameplay scope.

## 6. Result

- **Client:** 98 measured names, all classified.
  - 62 implemented actions write typed `CameraControl` or `WindowState` state.
  - 10 calls are request-only: nine in `ScriptRequests`, `cMoveMainChar` in
    `PlayerMotion`. None has a consumer in the current tree.
  - 16 queries answer from `ScriptWorld`.
  - 10 queries are `MissingWorldState`: `cGetCharPos`, `cGetQuestStatus`,
    `cGetRemainStatPoint`, `cIsBuyStone`, `cIsEndWar`, `cIsEquipItem`,
    `cIsHaveItem`, `cIsLearnSkill`, `cIsRegistSkill`, `cIsSelectSkill`.
  - 0 stubs, 0 silent no-ops, 0 unclassified calls. `UnsupportedCall` remains
    reachable only for a future name.
- **Multi-value:** `cGetWin` returns two values and is supported.
  **Table return:** `cGetCharPos` cannot be represented until the host can
  allocate a VM table.
- **Tutorial:** the step machine runs, primes `InitStep`/`MainStep`/`SubStep`/
  `UpdateStep`, emits the measured `cMoveCamera` and `cMoveMainChar`, and stops
  at the first `OpenNPCDialog` because no NPC dialog window exists. The client
  bootstrap is gone from `game/`; GAME-008 owns its return.
- **Server:** 30 measured AI names, read-only. Lua 5.1 twins are rejected by the
  5.2 reader; there is no server VM, host or runner. All 30 are out of scope for
  the client slices. GAME-011 needs the runner; the spawn/regen/combat groups
  carry its rules, the rest are host support.
- **Consumer implementation:** `cScriptMsg` is the only bridge call with a
  game-side consumer system (`game/src/menu/message.rs::drain_script`), and that
  system is conditional on the optional `WindowState` resource. No script bridge
  plugin is installed in `game/` after the reset, so no bridge field is live in
  the current schedule. Every other applied field has a planned consumer in
  UI-001 or GAME-006 through GAME-011; the bridge state exists before the scenes
  do.
- **No fallback or no-op was added by this audit.** The existing marked fallback
  (`ScriptTransitionDefault`, 60 frames) and the existing blink fallback
  (`NoAuthoredUnit`, 0.5 s) are unchanged and named in the tables.

Findings carried forward:

1. `ScriptWorld::from_state` zeroes `cur_time_ms`, `main_char_handle`, `class`,
   `char_mode`, `moving` and `attacking`, and does not copy `regist_skill`. No
   production system calls `set_world`. A script that reads these today sees
   zero/false. SCRIPT-003.
2. `ScriptRequests` is never drained and `PlayerMotion` is never read. SCRIPT-004.
3. `cGetCharPos` needs a host-allocated table; no such path exists. SCRIPT-002.
4. Boolean queries return `1`/`0`; Lua treats `0` as true. The chunks were not
   inspected for the comparison style, so parity is unproven. SCRIPT-002.
5. Eleven `cShow*` arms substitute `true` when the boolean argument is absent.
   That is a convenience default, not a measured signature; SCRIPT-002 measures
   it. The audit does not add another one.
6. The server surface has names only, no argument or return measurement, and
   three server-attributed names are outside the measured 30. SCRIPT-005.

Assumptions and limits:

- Counts are static source counts from `host.rs`, `script_bridge.rs` and `ai.rs`.
  No cargo command, corpus sweep or decompilation was run for this audit, by
  task rule; the F4 documents carry the earlier runtime measurements.
- "Consumer" names the task that will read the state, not an implemented
  system. Only `cScriptMsg` has a consumer system, and it is conditional on the
  `WindowState` resource the current game does not install.
- The 30 server calls are the plain-`.lua` measured set. The `.luac` twins are
  not counted as additional names.
