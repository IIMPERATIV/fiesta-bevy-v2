---
id: UI-024
title: Skills and quick slots
category: ui
status: todo
priority: p2
depends_on: [UI-001, GAME-009]
evidence:
  - docs/generated/UI_WINDOW_INVENTORY-2015.md
  - crates/fiesta-runtime/src/script_bridge.rs
  - docs/tasks/game/Done/SCRIPT-001-host-api-audit.md
acceptance:
  - ChrSkill, ChrSkillPwr, NPCSkill, QuickSlot and KeyRemappingWin compose from the 2015 resmenu/game NIFs
  - SkillWin and ShortCut script state opens and closes the authored windows
  - the MenuId blink states for Skill, SkillShop and ShortCut reach the authored surfaces
  - a fixed capture shows the skill and quick-slot windows and tools/verify is green
---

# UI-024 Skills and quick slots

## Context

The 2015 HUD ships separate skill, skill-power, NPC-skill, quick-slot and
key-remapping windows. `SCRIPT-001` already maps `cShowSkillWin`,
`cSetOpenSkillWin`, `cBlinkSkill`, `cBlinkShortCut` and the shop locks to typed
state; no authored surface consumes them yet.

## Scope

- Compose `ChrSkill.nif`, `ChrSkillPwr.nif`, `NPCSkill.nif`, `QuickSlot.nif`
  and `KeyRemappingWin.nif`.
- Bind `WindowId::SkillWin` and `WindowId::ShortCut` to the authored surfaces.
- Wire the skill and shortcut blink states.
- Add a fixed capture and tests for the open/close and blink state.

## Out of scope

- Skill data and combat rules (`GAME-009`).
- The skill shop and stone shop item flows (`UI-026`).
- Action bars and the main menu (`UI-022`).

## Acceptance

- The authored skill and quick-slot windows compose and match the 2015 layout.
- The script open/close and blink state reaches the correct surface.
- A missing skill icon or authored asset is a typed error or a marked fallback.
- `tools/verify` is green.
