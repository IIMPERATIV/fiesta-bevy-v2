---
id: GAME-010
title: Items and inventory
category: game
status: todo
priority: p3
depends_on: [GAME-009, SHN-001, UI-001]
evidence:
  - crates/fiesta-links/src/item.rs
  - crates/fiesta-shn
  - crates/fiesta-image
  - docs/formats/shn.md
  - docs/formats/image.md
  - docs/PLAN.md
acceptance:
  - one authored drop source named by SHN-001 resolves a known item; no drop table or probability is invented
  - the item is picked up and stored as an inventory instance; the slot and stack state are typed
  - the authored icon resolves through ItemViewInfo and fiesta-links; a missing icon or texture is a typed error or a marked fallback
  - the item can be equipped and changes the authored stat; one authored model attachment is verified if the item carries a model link, otherwise the gap is documented
  - a fixed trace shows the drop, pickup, inventory slot and equipped stat; a capture shows the item or its icon
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# GAME-010 Items and inventory

## Context

Inventory was never built. M7.1-M7.4 are open: item tables, slots, models
and icons. The data links exist: `ItemInfo` and `ItemViewInfo` parse,
`fiesta-links::item` exposes the authored icon and model columns and
`fiesta-image` decodes the image formats. There is no item instance, no
inventory, no equipment state and no drop consumer.

This slice proves the item loop: one authored drop, pickup, inventory slot
and one equipped stat change.

## Scope

- Resolve one authored drop from the source that `SHN-001` names.
- Create an item instance, pick it up and store it in a typed inventory.
- Resolve the authored icon and render it through the shared image path.
- Equip the item and apply its authored stat change.
- Verify one authored model attachment if the item has a model link.

## Data

- `fiesta-shn` `ItemInfo` and `ItemViewInfo`.
- `fiesta-links::item` for `IconFile`, `IconIndex`, `MSetNo`, `FSetNo` and
  the model link.
- `fiesta-image` for the icon texture.
- `fiesta-runtime` for the character and model attachment.
- `SHN-001` for the exact drop source and columns.

## Rules

- Do not invent a drop probability, an item price, a slot count or a stat
  formula. Use the authored source; a missing source is a typed error or a
  marked fallback.
- Do not build the inventory window here. `UI-001` owns the authored window
  inventory; this task owns the item and inventory state.
- The inventory is in memory in this slice. `GAME-011` owns the save.
- One item is enough. A full equipment set, vendors and economy are later.

## Observable step

A fixed headless run kills the `GAME-009` mob, receives one authored drop,
picks it up and shows the item instance in the inventory. Equipping it
changes the authored stat. The trace names the drop source, the item row, the
icon, the slot and the stat delta. A capture shows the item icon or the model
attachment.

## Out of scope

- The inventory and equipment windows (`UI-001`).
- Vendors, prices and economy in later slices.
- Full character re-skin for every equipment slot.
- Item crafting, enhancement, durability and sockets.
- Inventory persistence (`GAME-011`).

## Acceptance

- One authored drop resolves and can be picked up.
- The item appears in a typed inventory slot.
- The authored icon resolves or the gap is marked.
- Equipping changes the authored stat.
- The trace and capture prove the slice.
- `tools/check_game_layering` and `tools/verify` are green.
