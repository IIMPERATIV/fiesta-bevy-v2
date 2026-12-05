---
id: GAME-007
title: NPC placement and scripted dialog
category: game
status: todo
priority: p3
depends_on: [GAME-006, SHN-001, SCRIPT-001]
evidence:
  - crates/fiesta-shn
  - crates/fiesta-links/src/character.rs
  - crates/fiesta-runtime/src/script_bridge.rs
  - crates/fiesta-script/src/host.rs
  - docs/tasks/game/Done/F4-tutorial.md
  - docs/formats/quest.md
acceptance:
  - NPCs spawn at the authored placement source named by SHN-001; no NPC is hand-placed
  - each NPC loads its authored model and idle animation through the shared runtime
  - one interaction range triggers the authored dialog and script path; the trace names the NPC, the window and the emitted lines
  - a missing NPC row, model, dialog source or window identifier is a typed error or a marked fallback, never empty text
  - a capture shows an NPC at its authored position; the tutorial reaches its first OpenNPCDialog wait
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# GAME-007 NPC placement and scripted dialog

## Context

The old game could resolve `NPCViewInfo` and `MobViewInfo` rows and load an
actor folder, but it never placed an NPC or ran a dialog as gameplay. The
tutorial step machine from F4/S4b is already implemented and waits at its
first `OpenNPCDialog`. This task provides the world side of that wait.

The dialog text and quest scripts are authored. `fiesta-script` executes the
client chunks; `fiesta-runtime::script_bridge` turns the measured `c*` calls
into typed state. `fiesta-server` reads the server AI scripts as data, not as
executed gameplay.

## Scope

- Read the authored NPC placement source that `SHN-001` names.
- Spawn the NPC actor and its idle animation through the shared runtime.
- Add one interaction path: range check, target selection and the authored
  dialog/script dispatch.
- Bind the dialog to the typed `WindowState` and `ScriptRunner` path.
- Trace the dialog lines and window identifiers so the slice is observable
  without the final dialog window art.

## Data

- `fiesta-shn` `NPCViewInfo` and `MobViewInfo`; the placement table and
  columns come from `SHN-001`.
- `fiesta-links::character` for actor path and appearance links.
- `fiesta-script` host calls and `fiesta-runtime::script_bridge`.
- `docs/formats/quest.md` for the `QuestData` container.
- `docs/tasks/game/Done/F4-tutorial.md` for the measured `OpenNPCDialog`
  behavior.

## Rules

- Do not place an NPC at a guessed coordinate or reuse a player spawn as an
  NPC point.
- Do not invent dialog text. A missing line is a typed error or a marked
  fallback that names the missing source.
- Do not build the authored dialog window in this task. `UI-001` owns the
  window inventory; this task owns the state and the script path.
- Do not execute server AI or invent NPC movement. Server rules are
  `GAME-011`.

## Observable step

A fixed headless run enters the map, walks into one authored NPC's interaction
range and opens the dialog. The trace names the NPC row, the model, the
window identifier and the dialog lines. A capture shows the NPC standing at
its authored position. The tutorial's first `OpenNPCDialog` wait is reached
without a missing-window error.

## Out of scope

- Quest acceptance, objectives and rewards (`GAME-008`).
- Combat and mob AI (`GAME-009`, `GAME-011`).
- The authored dialog window, HUD and quest tracker (`UI-001`).
- NPC pathing, schedules and server-side behavior.
- Multi-map travel.

## Acceptance

- The NPC placement source is named and consumed; no hand-placed NPC exists.
- The NPC model and idle animation play through the runtime.
- One dialog opens through the script bridge and emits authored lines.
- Missing data is a typed error or a marked fallback.
- The capture and trace prove the slice.
- `tools/check_game_layering` and `tools/verify` are green.
