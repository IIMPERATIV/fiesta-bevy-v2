---
id: SHN-003
title: NPC, mob view and dialog data
category: game
status: todo
priority: p3
depends_on: [SHN-001, SHN-002]
evidence:
  - crates/fiesta-shn/src/lib.rs
  - crates/fiesta-shn/src/values.rs
  - crates/fiesta-links/src/character.rs
  - docs/formats/shn.md
  - docs/tasks/game/ToDo/GAME-007-npc-placement-and-dialog.md
  - docs/tasks/game/ToDo/GAME-008-tutorial-handoff-and-first-quest.md
  - docs/tasks/game/ToDo/GAME-009-combat-and-xp.md
acceptance:
  - `MobViewInfo.NpcViewIndex` resolves `NPCViewInfo.TypeIndex`; one NPC row yields the authored class, face, hair, colour and equipment fields
  - `NpcDialogData.MobIDX` resolves a `MobInfo.InxName`; one authored dialog line is returned with its face-cut source
  - `NpcDialogData.Dialog` and `QuestDialog.Dialog` type-26 text pools either yield authored text with a documented row association or return a typed `TextPoolUnresolved` error; no text is invented and no first-byte placeholder is returned as a line
  - `MobSpecies`, `QuestSpecies`, `MobRandomIdleAni` and `MobNoFadeIn` have typed readers for `GAME-007`/`GAME-008`/`GAME-009`; missing rows or columns are typed errors
  - `GAME-007` resolves one NPC appearance and one dialog source through this surface; `GAME-008` resolves one quest dialog source; no hand-written dialog text exists
  - no parser change; `game/` contains no `Block::`, no `fiesta_nif::parse` and no `parse_kfm`
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# SHN-003 NPC, mob view and dialog data

## Context

`SHN-001` found the NPC and dialog tables parsed but unconsumed:
`NPCViewInfo` (565 rows, 29 columns), `NpcDialogData` (223 rows, 3 columns),
`QuestDialog` (9,286 rows, 2 columns), `QuestSpecies` (2,842 rows, 6 columns),
`MobSpecies` (2,842 rows, 5 columns), `MobRandomIdleAni` (6 rows, 2 columns)
and `MobNoFadeIn` (52 rows, 1 column). `MobViewInfo` has 15 unconsumed columns,
including `NpcViewIndex`.

`NpcDialogData.Dialog` and `QuestDialog.Dialog` are type-26 text pools. The
parser stores one byte in the row and the authored text in `ShnTable.tail`.
Returning that first byte as a dialog line would be false data.

## Scope

- Add the typed `MobViewInfo.NpcViewIndex` -> `NPCViewInfo.TypeIndex` link.
- Resolve one NPC's appearance and equipment fields.
- Resolve `NpcDialogData.MobIDX` -> `MobInfo.InxName` and one dialog source.
- Implement or explicitly block the type-26 row-to-tail text association for
  the two dialog tables.
- Expose `MobSpecies`, `QuestSpecies`, `MobRandomIdleAni` and `MobNoFadeIn`
  for `GAME-007`, `GAME-008` and `GAME-009`.

## Rules

- Do not invent dialog text, a face-cut file or an NPC appearance.
- A type-26 text pool without a proven row association is a typed
  `TextPoolUnresolved`, never a guessed split.
- Do not change the SHN parser. The text-pool limitation is documented in
  `docs/formats/shn.md`; a decoder belongs in the consumer/link layer.
- Do not implement the dialog window. `UI-001` owns the window art.
- Do not execute server AI.

## Observable step

A headless trace reads one authored NPC row, prints the resolved appearance and
equipment fields, reads one `NpcDialogData` row and prints the authored dialog
line or the typed `TextPoolUnresolved` reason. `GAME-007` uses the same reader
for its first interaction; `GAME-008` uses the quest dialog source.

## Acceptance

- One NPC appearance and one dialog source resolve without a hand-written
  value.
- The type-26 text pool is either decoded with evidence or reported as a typed
  blocker.
- Missing rows, columns and joins are typed errors.
- No parser change and the layering guard is green.
- `tools/verify` is green.
