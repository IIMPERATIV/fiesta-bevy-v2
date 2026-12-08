---
id: GAME-013
title: World and item interaction cursors
category: game
status: todo
priority: p3
depends_on: [UI-021, GAME-006]
evidence:
  - crates/fiesta-runtime/src/collision.rs
  - crates/fiesta-runtime/src/nif_query.rs
  - game/src/menu/particles.rs
  - docs/tasks/ui/ToDo/UI-021-cursor-system-and-ui-cursors.md
acceptance:
  - the cursor switches to the authored state for what is under the pointer in the world, matching the Fiesta.bin VCursorState mapping
  - AtkCursor appears over an attackable target, NpcCursor over a talkable NPC and QuestCursor over an NPC with an available quest
  - CollectCursor appears over a collectable object and MiningCursor over an extractable node
  - the item-operation cursors Enchant, RepairCursor and PutOnClear appear over the matching item operation; RecoverCusror resolves its load path or is a documented gap
  - the 3D ItemCursor.nif renders the dragged item at the cursor during drag and drop
  - the trigger mapping is binary evidence from the client, not a guess; no per-asset cursor literal exists
  - a fixed capture shows each world/interaction state; tools/verify is green
---

# GAME-013 World and item interaction cursors

## Context

`UI-021` loads the authored `.cur` set and handles the UI cursors. The world
and item cursors need the game world: what is under the pointer is a monster,
NPC, resource node or an item being dragged.

The client evidence (COMPACT, 2015 DE, Open Beta, Moe Promise, Shine 2007)
names the states and the state machine:

- World cursors: `AtkCursor`, `NpcCursor`, `QuestCursor`, `CollectCursor`,
  `MiningCursor`.
- Item-operation cursors: `Enchant`, `repairCursor`, `PutOnClear`,
  `RecoverCusror` (load string unresolved; a `recover` state exists).
- Item-on-cursor: `Game\ItemCursor.nif` (`ItemCurser`) renders a **3D item**
  at the pointer during drag and drop; `Game\popupCursor` is the popup
  variant.
- The state machine RTTI is `VCursorState` / `AVCursorState`, with the state
  strings `recover`, `Repair`, `Enchant`, `PutOnClear`, `RepairO`.
- Version delta: `Enchant`, `repairCursor` and `PutOnClear` load only in the
  2015 DE and Moe Promise binaries.

The cursors are part of the game/HUD feedback, not the menu, so this task
belongs to `game` and depends on the map/player slice.

## Scope

- Implement a typed world-cursor state driven by what is under the pointer:
  raycast or picking against monsters, NPCs, resource nodes and items. Use
  the existing collision/query layer; no per-asset literal.
- Map each world state to its authored cursor ID from `UI-021`'s registry:
  Atk (attackable target), Npc (talkable NPC), Quest (NPC with quest),
  Collect (collectable), Mining (extractable node).
- Map the item-operation cursors for Enchant, Repair and PutOnClear; resolve
  `RecoverCusror`'s load path or record it as a documented gap.
- Render the dragged item as `ItemCursor.nif` at the pointer during
  drag-and-drop, matching the authored item-on-cursor behaviour.
- Extract the exact trigger conditions from the `Fiesta.bin` `VCursorState`
  logic and record them as evidence; the names give the hypothesis only.
- Add a fixed capture per world/interaction state.

## Acceptance

- The cursor matches the authored state for world targets and item
  operations.
- `ItemCursor.nif` shows the dragged item at the cursor.
- The trigger mapping is binary evidence, not a guess.
- The version delta for the item cursors is documented.
- No per-asset cursor literal exists.
- `tools/verify` is green.

## Out of scope

- Loading and rendering the `.cur` set and UI cursors — `UI-021`.
- The inventory and item drag-and-drop logic itself — `GAME-010`.
- Combat reactions to the attack cursor — `GAME-009`.
- Custom cursor art, animation or trails.
