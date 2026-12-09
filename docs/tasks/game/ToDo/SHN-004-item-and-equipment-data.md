---
id: SHN-004
title: Item and equipment data
category: game
status: todo
priority: p3
depends_on: [SHN-001]
evidence:
  - crates/fiesta-shn/src/lib.rs
  - crates/fiesta-links/src/item.rs
  - crates/fiesta-image/src/lib.rs
  - docs/formats/shn.md
  - docs/tasks/game/ToDo/GAME-010-items-and-inventory.md
acceptance:
  - one client `ItemInfo` row resolves the authored `Type`, `Equip`, `DemandLv`, weapon/armour stats, `MaxHP`/`MaxSP`, and the drop/ownership flags for the one `GAME-010` item
  - the item icon, model dummy and equip slot resolve through `ItemViewInfo`, `ItemViewDummy`, `ItemViewEquipTypeInfo` and `ItemServerEquipTypeInfo`; the client and server copies of `ItemViewInfo` are not merged
  - `ItemAction`, `ItemActionCondition`, `ItemActionEffect` and `ItemUseEffect` have typed readers for the item's use action or return a typed `NoItemAction` result
  - `UseClassTypeInfo` resolves the class usability mask for the chosen item, or the task records that the first item has no class restriction
  - `GAME-010` applies one authored stat delta and one authored icon/model through this surface; no price, slot count, stat formula or drop probability is invented
  - no parser change; `game/` contains no `Block::`, no `fiesta_nif::parse` and no `parse_kfm`
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# SHN-004 Item and equipment data

## Context

`SHN-001` found client `ItemInfo` (6,765 rows, 62 columns) with no consumer.
`ItemViewInfo` has 72 client columns; `fiesta-links::item` reads 9. The server
`ItemViewInfo` has a different 27-column schema. `ItemAction`,
`ItemActionCondition`, `ItemActionEffect`, `ItemUseEffect`, `ItemViewDummy`,
`ItemViewEquipTypeInfo`, `UseClassTypeInfo` and server
`ItemServerEquipTypeInfo` have no consumer.

`GAME-010` needs one authored drop, pickup, inventory slot, icon/model and one
equipped stat. This task provides the typed item surface; `GAME-010` owns the
inventory and the observable stat change.

## Scope

- Resolve one client `ItemInfo` row by `InxName`.
- Resolve the icon and model columns from client `ItemViewInfo` and
  `ItemViewDummy`.
- Resolve the equip slot through `ItemViewInfo.EquipType`,
  `ItemViewEquipTypeInfo` and `ItemServerEquipTypeInfo`.
- Resolve the item use action through `ItemAction`, `ItemActionCondition`,
  `ItemActionEffect` and `ItemUseEffect`.
- Resolve `UseClassTypeInfo` for the chosen item.

## Rules

- Do not merge the client and server `ItemViewInfo` schemas. The client copy
  has 72 columns; the server copy has 27.
- Do not invent a price, a drop rate, a slot count or a stat formula.
  `ItemInfo` carries the authored numbers; an unproven conversion is a marked
  fallback.
- One item is enough. Vendors, crafting, enhancement, random options and set
  items stay out of scope (`SHN-001` section 8).
- Do not build the inventory window. `UI-001` owns the window art.

## Observable step

A headless trace reads one authored `ItemInfo` row, prints its stats, icon and
model links, resolves its equip slot and one item-use action, and hands the
typed values to `GAME-010`. A missing icon, model, slot or action is a typed
result, not an empty string.

## Acceptance

- One item row and its icon/model/slot resolve from authored columns.
- The client and server schemas stay separate.
- One stat delta is available to `GAME-010` without a guessed formula.
- Missing data is loud.
- No parser change and the layering guard is green.
- `tools/verify` is green.
