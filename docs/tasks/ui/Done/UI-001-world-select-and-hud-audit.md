---
id: UI-001
title: Server select, character screens and in-world HUD audit
category: ui
status: done
priority: p3
closed: 2026-12-09
evidence:
  - docs/tasks/ui/Done/F4-login-account-screen.md
  - docs/generated/UI_WINDOW_XREFS-2015.md
  - docs/generated/UI_WINDOW_INVENTORY-2015.md
  - tools/research/ui_window_inventory.py
  - crates/fiesta-runtime/src/script_bridge.rs
acceptance:
  - every authored window in the 2015 menu, character screens and HUD is inventoried
  - each window is classified as implemented, missing or not in scope
  - the next UI slices are written as tasks
---

# UI-001 World select, character screens and in-world HUD audit

## Context

The account screen is done, including the server book. Terminology note
(2026-12-09, user clarification): the in-menu book is the **server select**
(`LoginServerList.nif`), not a "world select" — it already works. The real
"world" is the map entered after login. What is still missing is character
select, character create and the in-world HUD. The script state task already
identified the HUD windows as the first visible `WindowState` consumer.

Gameplay facts from the original (user 2026-12-09), for the slices that
follow: a newly created character starts in **Roumen** (or the tutorial map,
whose server data is not available yet); logging out stores the last
position, and logging back in spawns there.

## Scope

- Inventory `resmenu` windows and the 2015 `c*` window identifiers.
- Include `resmenu/charselect` and `resmenu/charcreate`.
- Map each window to a composition file and a runtime consumer.
- Separate menu windows from in-world HUD windows.
- Record which windows need script state.

## Acceptance

- A generated or hand-checked table lists every window and its state.
- The missing windows become slice tasks in `docs/tasks/ui/ToDo/`.
- No new UI code in this task.

## Out of scope

Implementation of any window. This is an audit task.

## Implementation

Audited 2026-12-09 against the 2015 DE install. The generated table is
`docs/generated/UI_WINDOW_INVENTORY-2015.md`; the classifier is
`tools/research/ui_window_inventory.py`. It reads the 260 identifiers from
`UI_WINDOW_XREFS-2015.md` and asserts that every one is classified exactly
once.

Result:

| Status | Count |
|---|---:|
| implemented | 8 |
| missing, in scope | 113 |
| not in scope | 110 |
| script API token | 29 |

The 2015 `resmenu` tree has 263 NIFs, so the identifier list is not a
one-to-one file list. The account composition is implemented
(`AccountWin`, `InputPanel`, `TextPanel`, `WorldSelectWin`,
`WorldSelectExitWin`, `SpawnAppsWin`, `BoxAnnounceWin`,
`MsgBoxAskUseItemWin`). The options window is a COMPACT fallback and is
missing on the 2015 profile (`UI-027`). The missing core splits into:

- `UI-022` in-world HUD core.
- `UI-023` character information, title and class windows.
- `UI-024` skills and quick slots.
- `UI-025` quests, collecting and NPC dialog.
- `UI-026` items, shops and trade.
- `UI-027` 2015 in-world option tabs.
- `UI-005`/`UI-006`/`UI-007` already cover character select, create and
  preview.

Important findings:

- The 29 `c*` names in the identifier list are script API functions, not
  windows. The bridge state exists in `script_bridge.rs`; the UI consumer is
  the gap recorded per target window.
- The current options window uses COMPACT `Option.nif`/`OptionSet.nif`. The
  2015 profile ships `game/Option_*.nif` instead; that is `UI-027`, not a
  regression of `UI-012`.
- `ScreenWin` and `ServerMenuWin` have no linked authored NIF; `UI-022` and
  `UI-027` own the follow-up.
- Community, cash-shop and event windows are inventoried but not in scope for
  the offline single-player build. They stay in the table so nothing is lost.

No UI code was added in this task.
