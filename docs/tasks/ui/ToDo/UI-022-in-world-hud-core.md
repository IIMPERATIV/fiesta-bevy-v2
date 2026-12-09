---
id: UI-022
title: In-world HUD core
category: ui
status: todo
priority: p2
depends_on: [UI-001, GAME-007]
evidence:
  - docs/generated/UI_WINDOW_INVENTORY-2015.md
  - crates/fiesta-runtime/src/script_bridge.rs
  - docs/tasks/game/Done/SCRIPT-001-host-api-audit.md
acceptance:
  - MainGauge, Menu, TargetWin, TargetOppositeWin, MiniMap, MiniMapFull, Money, ActionWin, SystemWin/SystemMessage, HelpWin, Calculator, CastingBar, BuffDeBuffWin and the time/guide windows compose from the 2015 resmenu/game NIFs
  - the WindowId flags BasicInfo, Interface, HpBar, NpcName and MiniMapSide and the open/close calls drive the authored HUD surfaces
  - the HUD is visible only in gameplay, not in the menu or character screens
  - a typed HUD asset registry replaces per-screen literal NIF paths
  - a fixed capture shows the HUD at 1024x768 and tools/verify is green
---

# UI-022 In-world HUD core

## Context

`UI-001` inventories the 2015 HUD and names the core windows. The port has no
in-world HUD: `game/src/menu/` owns the account screen and the startup splash,
and no scene tags a `ScriptWindow` yet. `SCRIPT-001` already maps the `c*`
open/close/flag calls to typed `WindowState` values, so the missing part is the
authored composition and the runtime consumer.

## Scope

- Compose the authored `resmenu/game` HUD core:
  `MainGauge.nif`, `Menu.nif`, `TargetWin.nif`, `TargetOppositeWin.nif`,
  `MiniMap.nif`, `MiniMapFull.nif`, `worldmap.nif`, `Money.nif`,
  `ActionWin.nif`, `ActionWin_Premium.nif`, `SystemWin.nif`,
  `SystemMessage.nif`, `HelpWin.nif`, `Calculator.nif`, `CastingBar.nif`,
  `BuffDeBuffWin.nif`, `PrisonTime.nif`, `Timeserver.nif`,
  `PlayGuideMin.nif`, `RevivalMenu.nif`, `RunButton.nif`.
- The `cShowAnnounceWin` token has no standalone 2015 identifier; bind it to
  the authored `SystemMessage.nif` surface instead of inventing a window.
- Add a typed HUD asset registry. Do not put a literal NIF path in a screen
  system.
- Bind the authored surfaces to `ScriptWindow(WindowId)` and the HUD flags.
- Hide the HUD in the menu, startup and character screens; show it only when a
  map/gameplay scene is active.
- Add a fixed 1024x768 capture and tests for the show/hide rules.

## Out of scope

- Inventory, skills, quests, shops and trade. They are `UI-023` to `UI-026`.
- Chat, party, friend, guild, wedding and mini-house windows. `UI-001` marks
  them not in scope for the offline single-player build.
- World/interaction cursors. They are `GAME-013`.
- Combat text and damage numbers. They belong to the combat slice.

## Acceptance

- The core HUD composes from the authored NIFs and follows the 2015 layout.
- The script window state and HUD flags change the visible surfaces.
- The HUD never appears in the menu or character screens.
- A missing authored asset is a typed error or a marked fallback.
- `tools/verify` is green.
