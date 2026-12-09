---
id: UI-026
title: Items, shops and trade
category: ui
status: todo
priority: p3
depends_on: [UI-001, GAME-010]
evidence:
  - docs/generated/UI_WINDOW_INVENTORY-2015.md
  - crates/fiesta-runtime/src/script_bridge.rs
  - docs/tasks/game/Done/SCRIPT-001-host-api-audit.md
acceptance:
  - ChrInv, ComItemWin, NPCBank, ItemUpgrade/ItemUpgradeMsg, ItemTrade, NPCItem, NPCSoul, RandomOptionWin, TermExtendWin, EnchantToolTip/EnchantWin01, SoulPanel, ProductWin/ProductSkillSelect/ProductBar, MoverUpgrade, MakeKaris, ShopPanel and HairShopWin compose from the 2015 resmenu NIFs
  - InvenWin, ItemShop and ShopWin script state and the shop locks drive the authored windows
  - inventory, equipment, storage, upgrade, NPC trade, production, pet/mover, NPC shop and hair shop surfaces are reachable
  - a fixed capture shows the inventory and shop windows and tools/verify is green
---

# UI-026 Items, shops and trade

## Context

The 2015 client has a large item and shop surface: inventory, equipment,
storage, upgrades, enchant, trade, production, pet/mover and NPC shop. The port
has no item UI yet. `SCRIPT-001` maps `cShowInvenWin`, `cSetOpenInvenWin`,
`cCloseShopWin`, the item-shop locks and the blink calls to typed state.

## Scope

- Compose the authored inventory, equipment, storage, upgrade, NPC trade,
  production, pet/mover, NPC shop and hair-shop windows.
- Bind `WindowId::InvenWin`, `ItemShop`, `ShopWin`, `SkillShop` and
  `StoneShop` to the authored surfaces.
- Wire the shop locks and blink states.
- Add a fixed capture and tests for the open/close state.

## Out of scope

- Cash shop, auction house, player-to-player trade and player stores. `UI-001`
  marks them not in scope for the offline single-player build.
- Item rules and server data (`GAME-010`).
- Quest reward flow (`UI-025`).

## Acceptance

- The authored item and shop windows compose and match the 2015 layout.
- The script open/close and lock state reaches the correct surface.
- A missing item or shop asset is a typed error or a marked fallback.
- `tools/verify` is green.
