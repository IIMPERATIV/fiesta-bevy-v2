---
id: SHN-001
title: Runtime consumer audit
category: game
status: done
priority: p3
evidence:
  - docs/formats/shn.md
  - crates/fiesta-shn/src/lib.rs
  - crates/fiesta-shn/src/values.rs
  - crates/fiesta-shn/src/quest.rs
  - crates/fiesta-links/src/character.rs
  - crates/fiesta-links/src/item.rs
  - crates/fiesta-links/src/map.rs
  - crates/fiesta-links/src/action.rs
  - crates/fiesta-links/src/font.rs
  - crates/fiesta-audio/src/bgm.rs
  - crates/fiesta-audio/src/ambience.rs
  - crates/fiesta-audio/src/damage.rs
  - crates/fiesta-runtime/src/bgm.rs
  - game/src/menu/font.rs
  - crates/fiesta-server/src/ai.rs
  - docs/tasks/game/Done/GAME-001-gameplay-rebuild-audit.md
  - docs/tasks/game/ToDo/GAME-007-npc-placement-and-dialog.md
  - docs/tasks/game/ToDo/GAME-008-tutorial-handoff-and-first-quest.md
  - docs/tasks/game/ToDo/GAME-009-combat-and-xp.md
  - docs/tasks/game/ToDo/GAME-010-items-and-inventory.md
  - docs/tasks/game/ToDo/GAME-011-offline-world-loop.md
acceptance:
  - every SHN table is listed with client or server root
  - every column is classified as consumed, missing or out of scope
  - the next SHN slices are written as tasks
  - no parser change is made unless the audit finds a measured defect
---

# SHN-001 Runtime consumer audit

## Result

All 475 `.shn` files under the two measured roots are accounted for: 472
table instances, two `QuestData` containers and one byte-identical duplicate.
The format doc's 477-file corpus total is broader than these two roots; this
audit measures 475 files and accounts for every one. 472 table instances carry
4,498 columns, but only a small client-side surface is read by code. The server
root has no SHN consumer at all: `fiesta-server` reads the Lua AI scripts, not
the server tables.

The measured state is:

- 253 client tables, 176,200 rows, 2,546 columns. 14 tables have a code reader
  and 94 per-map `AmbienceSound` tables have an audio planner; the rest are
  parsed only, missing a consumer, or out of scope.
- 218 server tables, 210,890 rows, 1,947 columns. No server table has a
  consumer. The server copies of client view tables are `parsed only`.
- One client file is shadowed by a duplicate stem: `ressystem/GBHouse.shn`
  (guild house, 1 row, 5 columns) is not in the name-keyed inventory because
  `ressystem/AmbienceSound/GBHouse.shn` (ambience, 16 rows, 11 columns) wins
  the name. This audit adds the shadowed table.
- Two `QuestData.shn` containers are not SHN tables and fail the SHN inventory
  by design. The client copy has 970 records, the server copy 2,304. GAME-008
  says the client and server copies have 2,304 records; the measured COMPACT
  client copy has 970. The count must be re-measured when GAME-008 starts.
- The parser is not defective. `AuctionCost.ActionCostGrade` is the known
  type-29 `Unstored` column, and `NpcDialogData.Dialog` / `QuestDialog.Dialog`
  are type-26 text pools whose row cell is only the first byte; the text is in
  `ShnTable.tail`. Both are documented limitations, not parser errors.

The next slices are `SHN-002` to `SHN-006`. They cover authored placement and
waypoints, NPC/mob view and dialog data, item and equipment data, skill and
combat data, and server drop/reward/regen rules. The quest consumer stays with
`GAME-008`; no duplicate quest task is written.

## 1. Measured basis

The inventory commands were run with the prebuilt binary, no `cargo`:

```text
target\debug\shndump.exe --inventory C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Client
  > C:\Users\Fuchs\AppData\Local\Temp\opencode\shn-inventory-client.txt
target\debug\shndump.exe --inventory C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Server
  > C:\Users\Fuchs\AppData\Local\Temp\opencode\shn-inventory-server.txt
```

Both commands exit 1 because the inventory tool counts `QuestData.shn` as a
failed SHN table. The table output before that diagnostic is complete. The
tool prints `root` in its `Root` column because each invocation scanned one
root; this audit maps that label to `Client` or `Server`.

The inventory is name-keyed. Two files are therefore not represented as
separate rows:

- `Client/ressystem/GBHouse.shn` is shadowed by
  `Client/ressystem/AmbienceSound/GBHouse.shn`. The shadowed file was dumped
  with `shndump.exe <file> --columns --rows 0`: 5 columns, 1 row.
- `Server/9Data/Shine/View/ActionViewInfo.shn` is byte-identical to
  `Server/9Data/Shine/ActionViewInfo.shn` (SHA-256
  `8CF76F52C0819CBF45853C2F0553117A9EB61F528A3773F5629B1D4C3123B297`).
  It is a duplicate file, not a second table.

The quest containers were measured with `shndump.exe --quest`:

```text
Client/ressystem/QuestData.shn          839,178 bytes, 970 records, u16 header
Server/9Data/Shine/QuestData.shn      2,140,480 bytes, 2,304 records, u32 header
```

| Root | Inventory tables | Rows | Columns | Extra table/file | Accounting |
|---|---:|---:|---:|---|---|
| Client | 253 | 176200 | 2546 | shadowed GBHouse (1 row, 5 columns) | 255 .shn files = 253 names + QuestData + 1 shadow |
| Server | 218 | 210890 | 1947 | byte-identical View/ActionViewInfo.shn | 220 .shn files = 218 names + QuestData + 1 duplicate |
| QuestData | 0 | 0 | 0 | client 970 records, server 2,304 records | non-SHN container; measured with --quest |

## 2. Consumer rule and root separation

A parser call is not a consumer. In this audit:

- `consumed` means code reads a named table or column and returns it for a
  runtime value. The module is named. A link-layer reader that no game or
  runtime system calls is marked `(no runtime caller)`, not promoted to a
  gameplay consumer.
- `parsed only` means the parser can read the table but no code queries it.
  It is a missing-consumer state reported separately so a parser call is not
  mistaken for a consumer.
- `missing consumer` means the table belongs to the current `GAME-005` to
  `GAME-011` chain and no code queries it. The intended consumer task is named.
- `out of scope` means the consuming system is outside the current chain. The
  group reason is given once per appendix section.

The root is part of the identity. A client and a server table with the same
name are never merged:

- `Client GBHouse` is an ambience table (11 columns). `Server GBHouse` is the
  guild-house table (5 columns). The second client `GBHouse` is the shadowed
  guild-house file.
- `Client ItemViewInfo` has 72 columns; `Server ItemViewInfo` has 27 columns
  and a different schema. `Client ItemInfo` has 62 columns; `Server ItemInfo`
  has 57.
- `Client QuestData` is the 970-record u16 variant; `Server QuestData` is the
  2,304-record u32 variant.

The client readers use the client root. `fiesta-links::character` resolves
through `AssetRoot.client`; `fiesta-audio` reads `client/ressystem`;
`game/src/menu/font.rs` reads the client `ressystem/FontSet.shn`. The server
copies of those tables are `parsed only`. `fiesta-shn::values` and the
`fiesta-links` reader surfaces accept a supplied `ShnTable` or `ShnRegistry`,
but no caller builds a server registry. The server crate has no SHN reader.

## 3. Missing data links

1. **Placement.** `MobCoordinate` is the only SHN table with per-mob map areas:
   `MC_ID`, `Mob_ID`, `MapName`, `CenterX`, `CenterY`, `Width`, `Height`,
   `RangeDegree`. It has no consumer. `MapWayPoint` is the only gate/waypoint
   table (`MapID`, `X`, `Y`, `MWP_Gate`) and has no consumer. `NpcSchedule` is
   empty (0 rows), so it cannot be the placement source.
2. **NPC appearance and dialog.** `MobViewInfo.NpcViewIndex` is the typed link
   to `NPCViewInfo.TypeIndex`; neither side has a consumer. `NpcDialogData`
   (`MobIDX`, `FaceCutFile`, `Dialog`) has no consumer. `Dialog` is type 26:
   the row carries one byte, the authored text is in `ShnTable.tail`, and no
   row-to-tail decoder exists.
3. **Items.** Client `ItemInfo` has 62 columns and no consumer. Client
   `ItemViewInfo` has 72 columns; `fiesta-links::item` reads 9. Server
   `ItemViewInfo` has a different 27-column schema and no consumer; server
   `ItemInfo` has 57 columns with auction/economy fields and is not the
   `GAME-010` source. `ItemAction`, `ItemActionCondition`, `ItemActionEffect`,
   `ItemUseEffect`, `ItemViewDummy`, `ItemViewEquipTypeInfo` and
   `UseClassTypeInfo` have no consumer.
4. **Skills and combat.** `ActiveSkill` has 96 columns and no consumer; 19 of
   its columns are nameless `I32` cells that cannot be addressed by name.
   `ActiveSkillInfoServer` has 19 columns and no consumer. `ActionViewInfo`
   has 10 columns; `fiesta-links::action` reads 4.
5. **Quests.** `QuestData` is parsed only. `QuestDialog`, `QuestScript` and
   `QuestSpecies` have no consumer. `QuestDialog.Dialog` is also a type-26
   text pool.
6. **Server rules.** `MobInfoServer.RegenInterval` and `MonEXP`,
   `MobRegenAni.RegenTime`, `MobLifeTime.LifeTime`,
   `ItemInfoServer.DropGroupA/B` and `DropRate*`, and `ShineReward` have no
   consumer. `fiesta-server` reads no SHN.
7. **Nameless columns.** `ActiveSkill` has 19 nameless `I32` cells inside the
   `nIMPT`/`nT0..nT3` block; `WeaponAttrib` has 2 nameless `I16`;
   `KingdomQuest` has 4 nameless; `QuestSpecies` has 4 nameless `Str`;
   `DamageSoundInfo` has 10 nameless `Str` (the damage reader consumes them by
   index); `UpEffect` has 36 nameless `I8`; `ItemOptions` has 8 nameless
   `I16`; `ShineReward` has 10 nameless `I16`. The appendix labels them
   `(unnamed #n)` and never drops them.

## 4. Consumer state summary

| State | Client | Server | Total |
|---|---:|---:|---:|
| fully consumed | 99 | 0 | 99 |
| partial (consumed columns + remaining columns) | 9 | 0 | 9 |
| missing consumer | 24 | 9 | 33 |
| parsed only | 2 | 33 | 35 |
| out of scope | 120 | 176 | 296 |
| **total** | **254** | **218** | **472** |

## 5. Consumed tables

`Cols` is the number of columns in the listed group. For a partial table the
same table appears again under its remaining state in section 6 or 7; the
groups partition the inventory columns.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | ActionViewInfo | 105 | 4 | consumed by fiesta-links::action (no runtime caller) | InxName:Str, LinkActionIndex:U16, nEventCode:U32, nAfterCode:U32 |
| Client | Adl | 2 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | AdlF | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | AdlThorn01 | 12 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | AlDn01 | 25 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | B_Cracker | 33 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Bera | 6 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | BeraMoebius | 2 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | BerKal01 | 3 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | CemDn01 | 23 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | CemDn02 | 11 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | ChrBasicEquip | 6 | 3 | consumed by fiesta-links::character (no runtime caller) | ChrClass:U32, MSetNo:U8, FSetNo:U8 |
| Client | Croad01 | 6 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Croad01D | 7 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | DamageSoundInfo | 21 | 11 | consumed by fiesta-audio::damage (planner only; no runtime caller) | acDmgSndMapByArmorType:Str, (unnamed #2):Str, (unnamed #3):Str, (unnamed #4):Str, (unnamed #5):Str, (unnamed #6):Str, (unnamed #7):Str, (unnamed #8):Str, (unnamed #9):Str, (unnamed #10):Str, (unnamed #11):Str |
| Client | DarkCave | 33 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | DarkTown | 8 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Eld | 25 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | EldCem01 | 52 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | EldCem02 | 45 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | EldFor01 | 17 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | EldGbl01 | 35 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | EldGbl01D | 48 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | EldGbl02 | 14 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | EldPri | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | EldPri01 | 27 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | EldPri02 | 14 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | EldPriDn01 | 15 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | EldPriDn02 | 3 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | EldSleep01 | 26 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | ElfDn01 | 17 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | ElfDn02 | 17 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | FaceInfo | 48 | 25 | consumed by fiesta-links::character (no runtime caller) | FaceName:Str, FM_F_Male:U8, FT_F_Male:U8, FM_F_Female:U8, FT_F_Female:U8, FM_C_Male:U8, FT_C_Male:U8, FM_C_Female:U8, FT_C_Female:U8, FM_A_Male:U8, FT_A_Male:U8, FM_A_Female:U8, FT_A_Female:U8, FM_M_Male:U8, FT_M_Male:U8, FM_M_Female:U8, FT_M_Female:U8, FM_J_Male:U8, FT_J_Male:U8, FM_J_Female:U8, FT_J_Female:U8, FM_S_Male:U8, FT_S_Male:U8, FM_S_Female:U8, FT_S_Female:U8 |
| Client | Fbattle01 | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Fbattle02 | 2 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Fbattle03 | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | FireDn01 | 13 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | FireDn02 | 13 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | FontSet | 2 | 9 | consumed by game/src/menu/font.rs (direct parse; fiesta-links::font interprets) | FS_Index:Str, FS_FontName:Str, FS_Size:U8, FS_Bold:U8, FS_Italic:U8, FS_Outline:U8, FS_R:U8, FS_G:U8, FS_B:U8 |
| Client | ForDn01 | 17 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | ForDn02 | 18 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | GBHouse (AmbienceSound) | 16 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | GblDn01 | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | GblDn02 | 58 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | GoldCave | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | GuildT04 | 44 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | HairColorInfo | 36 | 2 | consumed by fiesta-links::character (no runtime caller) | Name:Str, ColorTextureName:Str |
| Client | HairInfo | 70 | 21 | consumed by fiesta-links::character (no runtime caller) | ID:U8, IndexName:Str, HairName:Str, fighter:U32, archer:U32, cleric:U32, mage:U32, Joker:U32, Sentinel:U32, acModelName_Front:Str, FrontTex:Str, acModelName_Bottom:Str, BottomTex:Str, acModelName_Top:Str, TopTex:Str, acModelName_Acc:Str, Acc1Tex:Str, acModelName_Acc2:Str, Acc2Tex:Str, acModelName_Acc3:Str, Acc3Tex:Str |
| Client | IDGate01 | 11 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | ItemViewInfo | 6765 | 9 | consumed by fiesta-links::item (no runtime caller) | InxName:Str, IconIndex:U32, IconFile:Str, SubIconIndex:U32, SubIconFile:Str, LinkFile:Str, TextureFile:Str, MSetNo:U32, FSetNo:U32 |
| Client | Job1_Dn01 | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Job2_Dn01 | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDAntiHenis | 18 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDEchoCave | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDEddyHill | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDEnMaze | 68 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDGoldHill | 19 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDHoneying | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDHoneyingHill | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDKingkong | 11 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDMDragon | 5 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDPrtShip | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDRockCan | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDSpider | 36 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDUnHall | 36 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | KDVictor | 9 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Leviathan | 32 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | LinkField01 | 7 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Linkfield02 | 15 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | MapInfo | 138 | 4 | consumed by fiesta-shn::values / fiesta-links::map (no game caller) | MapName:Str, RegenX:U32, RegenY:U32, Sight:U32 |
| Client | MapLinkPoint | 16851 | 4 | consumed by fiesta-links::map (no runtime caller; travel out of scope) | MLP_FromID:U32, MLP_ToID:U32, MLP_Weight:U32, MLP_OneWay_Street:U16 |
| Client | MapViewInfo | 138 | 7 | consumed by fiesta-audio::bgm / fiesta-runtime::bgm | MapName:Str, BGM_Name_01:Str, BGM_Name_02:Str, BGM_Name_03:Str, BGMDlyTime:U16, MapFolderName:Str, BGMVol:U32 |
| Client | MHBasic | 2 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | MobInfo | 2878 | 5 | consumed by fiesta-shn::values (extractor only; no game caller) | InxName:Str, WalkSpeed:U32, RunSpeed:U32, Size:U32, AbsoluteSize:U32 |
| Client | MobViewInfo | 2878 | 2 | consumed by fiesta-links::character (no runtime caller) | InxName:Str, FileName:Str |
| Client | OX_field | 5 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | PriDn01 | 190 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | PriDn02 | 190 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | PsyIn | 59 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | PsyOut | 37 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | R_Helga01 | 3 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Rou | 22 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | RouCos01 | 25 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | RouCos02 | 23 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | RouCos03 | 31 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | RouN | 9 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | RouTemDn01 | 152 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | RouTemDn02 | 171 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | RouVal01 | 8 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | RouVal02 | 44 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | SwaDn01 | 40 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | SwaDn02 | 9 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Tower01 | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Tower02 | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Tower03 | 51 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | TownPortal | 8 | 6 | consumed by fiesta-links::map (no runtime caller; travel out of scope) | Index:U8, MinLevel:U8, TP_GroupNo:U8, MapName:Str, X:U32, Y:U32 |
| Client | Urg | 21 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Urg_Alruin | 13 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | UrgDark01 | 11 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | UrgDragon | 47 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Urgfire01 | 80 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | UrgFireDn01 | 51 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | UrgSwa01 | 6 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | UrgSwaDn01 | 15 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | ValDn01 | 15 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | ValDn02 | 34 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | Wedding | 8 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |
| Client | WindyCave | 1 | 11 | consumed by fiesta-audio::ambience (planner only; no runtime caller) | acName:Str, acFileName1:Str, acFileName2:Str, acFileName3:Str, fCenterX:F32, fCenterY:F32, fRadiusX:F32, fRadiusY:F32, fAngle:F32, dwVolume:U32, eSoundType:U32 |


## 6. Missing consumers in the current chain

These tables belong to `GAME-005` to `GAME-011` and have no code reader. The
consumer task is named per table. The complete column list is included; no
column is dropped.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | ActionEffectInfo | 4418 | 7 | missing consumer (SHN-005) | ID:U32, GrapicFile:Str, GEffectPos:Str, GEffectKeep:U8, Geffectdirection:U8, IsDecal:U8, SoundFile:Str |
| Client | ActionEffectItem | 372 | 3 | missing consumer (SHN-005) | SHINE_ITEM_ID:U16, ItemActionID:U16, EnchantMaxLot:U8 |
| Client | ActionViewInfo | 105 | 6 | missing consumer (SHN-005; action name/icon/type) | nIndex:U8, ActionName:Str, IconFileName:Str, nIconNum:U16, eActionType:U32, IsDance:U8 |
| Client | ActiveSkill | 2791 | 96 | missing consumer (SHN-005) | ID:U16, InxName:Str, Name:Str, Grade:U32, Step:U32, MaxStep:U32, DemandType:U32, DemandSk:Str, UseItem:U16, ItemNumber:U32, ItemOption:U32, DemandItem1:U16, DemandItem2:U16, SP:U32, SPRate:U32, HP:U32, HPRate:U32, LP:U32, Range:U32, First:U32, Last:U32, IsMovingSkill:U8, UsableDegree:U16, DirectionRotate:U16, SkillDegree:U16, SkillTargetState:U32, CastTime:U32, DlyTime:U32, DlyGroupNum:U32, DlyTimeGroup:U32, MinWC:U32, MinWCRate:U32, MaxWC:U32, MaxWCRate:U32, MinMA:U32, MinMARate:U32, MaxMA:U32, MaxMARate:U32, AC:U32, MR:U32, Area:U32, TargetNumber:U32, UseClass:U32, StaNameA:Str, StaStrengthA:U32, StaSucRateA:U32, StaNameB:Str, StaStrengthB:U32, StaSucRateB:U32, StaNameC:Str, StaStrengthC:U32, StaSucRateC:U32, StaNameD:Str, StaStrengthD:U32, StaSucRateD:U32, nIMPT:I32, (unnamed #57):I32, (unnamed #58):I32, (unnamed #59):I32, nT0:I32, (unnamed #61):I32, (unnamed #62):I32, (unnamed #63):I32, (unnamed #64):I32, nT1:I32, (unnamed #66):I32, (unnamed #67):I32, (unnamed #68):I32, (unnamed #69):I32, nT2:I32, (unnamed #71):I32, (unnamed #72):I32, (unnamed #73):I32, (unnamed #74):I32, nT3:I32, (unnamed #76):I32, (unnamed #77):I32, (unnamed #78):I32, (unnamed #79):I32, EffectType:U32, SpecialIndexA:U32, SpecialValueA:U32, SpecialIndexB:U32, SpecialValueB:U32, SpecialIndexC:U32, SpecialValueC:U32, SpecialIndexD:U32, SpecialValueD:U32, SpecialIndexE:U32, SpecialValueE:U32, SkillClassifierA:Str, SkillClassifierB:Str, SkillClassifierC:Str, CannotInside:U8, DemandSoul:U8, HitID:U16 |
| Client | ActiveSkillGroup | 2151 | 2 | missing consumer (SHN-005) | InxName:Str, ActiveSkillGroupIndex:U32 |
| Client | ActiveSkillView | 2791 | 32 | missing consumer (SHN-005) | ID:U16, InxName:Str, CancelCasting:U32, TargetChange:U8, IconIndex:U32, IconFile:Str, R:U32, G:U32, B:U32, CastingType:U32, ActionType:U32, CasRdyAction:Str, CasAction:Str, SwingAction:Str, ShoEfSpd:U32, ShoEffect:Str, ShoSnd:Str, LastAction:Str, LastEffectA:Str, eLastEffPos:U32, LastEfASnd:Str, LastAreaEf:Str, LastAEfWhe:Str, LastAESnd:Str, DOTRageEft:Str, DOTRageEftSnd:Str, DOTRageEftLoop:Str, DOTRageEftLoopSnd:Str, Descript:Str, uiDemandLv:U32, Function:Str, HideHandItem:U8 |
| Client | FaceInfo | 48 | 2 | missing consumer (SHN-003; ID/Grade appearance metadata) | ID:U8, Grade:U8 |
| Client | HairColorInfo | 36 | 3 | missing consumer (SHN-003; ID/IndexName/Grade identity) | ID:U8, IndexName:Str, Grade:U8 |
| Client | HairInfo | 70 | 9 | missing consumer (SHN-003; Grade/link flags/exception slots) | Grade:U8, ucIsLink_Front:U8, ucIsLink_Bottom:U8, ucIsLink_Top:U8, Exception1:U32, Exception2:U32, ucIsLink_Acc:U8, ucIsLink_Acc2:U8, ucIsLink_Acc3:U8 |
| Client | ItemAction | 1114 | 5 | missing consumer (SHN-004) | ItemActionID:U16, ConditionID:U16, EffectID:U16, CoolTime:U32, CoolGroupActionID:U16 |
| Client | ItemActionCondition | 322 | 6 | missing consumer (SHN-004) | ConditionID:U16, SubjectTarget:U64, ObjectTarget:U64, ConditionActivity:U64, ActivityRate:U16, Range:U16 |
| Client | ItemActionEffect | 202 | 5 | missing consumer (SHN-004) | EffectID:U16, EffectTarget:U64, EffectActivity:U64, Value:U16, Area:U16 |
| Client | ItemInfo | 6765 | 62 | missing consumer (SHN-004) | ID:U16, InxName:Str, Name:Str, Type:U32, Class:U32, MaxLot:U32, Equip:U32, TwoHand:U8, AtkSpeed:U32, DemandLv:U32, Grade:U32, MinWC:U32, MaxWC:U32, AC:U32, MinMA:U32, MaxMA:U32, MR:U32, WCRate:U32, MARate:U32, ACRate:U32, MRRate:U32, CriRate:U32, CriMinWc:U32, CriMaxWc:U32, CriMinMa:U32, CriMaxMa:U32, MaxHP:U32, MaxSP:U32, MaxAP:U32, WhoEquip:U32, BuyPrice:U32, SellPrice:U32, BuyFame:U32, BuyGToken:U32, WeaponType:U32, ArmorType:U32, UpLimit:U8, UpSucRatio:U16, UpLuckRatio:U16, UpResource:U8, BasicUpInx:U16, AddUpInx:U16, TH:U32, TB:U32, ShieldAC:U32, HitRatePlus:U32, EvaRatePlus:U32, MACriPlus:U32, CriDamPlus:U32, MagCriDamPlus:U32, Belonged:U8, NoDrop:U8, NoSell:U8, NoStorage:U8, NoTrade:U8, NoDelete:U8, TitleName:Str, ItemGradeType:U32, ItemUseSkill:Str, SetItemIndex:Str, ItemFunc:U32, AutoMon:U8 |
| Client | ItemUseEffect | 240 | 9 | missing consumer (SHN-004) | ItemIndex:Str, UseEffectA:U32, UseValueA:U16, UseEffectB:U32, UseValueB:U16, UseEffectC:U32, UseValueC:U16, UseAbstateName:Str, UseAbstateIndex:U32 |
| Client | ItemViewDummy | 3668 | 5 | missing consumer (SHN-004) | InxName:Str, IsMale:U8, DummyType:U32, Nif:Str, ArmorTexture:Str |
| Client | ItemViewEquipTypeInfo | 11 | 5 | missing consumer (SHN-004) | IVET_Index:U32, CosArmor:U8, CosPants:U8, CosBoots:U8, HairVisibleState:U8 |
| Client | ItemViewInfo | 6765 | 63 | missing consumer (SHN-004; model dummy/description/equip type) | ID:U16, PeriodIconIndex:U32, PeriodIconFile:Str, R:U32, G:U32, B:U32, SUB_R:U32, SUB_G:U32, SUB_B:U32, EquipType:U32, GrnItemSize:F32, GrnItemTex:Str, Descript:Str, UpEffect:U16, DropSnd:Str, EquSnd:Str, PutSnd:Str, MDummyType01:U32, MNif01:Str, MArmorTexture01:Str, MDummyType02:U32, MNif02:Str, MArmorTexture02:Str, MDummyType03:U32, MNif03:Str, MArmorTexture03:Str, MDummyType04:U32, MNif04:Str, MArmorTexture04:Str, MDummyType05:U32, MNif05:Str, MArmorTexture05:Str, MDummyType06:U32, MNif06:Str, MArmorTexture06:Str, MDummyType07:U32, MNif07:Str, MArmorTexture07:Str, FDummyType01:U32, FNif01:Str, FArmorTexture01:Str, FDummyType02:U32, FNif02:Str, FArmorTexture02:Str, FDummyType03:U32, FNif03:Str, FArmorTexture03:Str, FDummyType04:U32, FNif04:Str, FArmorTexture04:Str, FDummyType05:U32, FNif05:Str, FArmorTexture05:Str, FDummyType06:U32, FNif06:Str, FArmorTexture06:Str, FDummyType07:U32, FNif07:Str, FArmorTexture07:Str, CosArmor:U8, CosPants:U8, CosBoots:U8, HairVisibleState:U8 |
| Client | MapInfo | 138 | 6 | missing consumer (SHN-002; map scene identity/flags) | ID:U16, Name:Str, IsWMLink:U32, KingdomMap:U8, MapFolderName:Str, InSide:U8 |
| Client | MapWayPoint | 14886 | 4 | missing consumer (SHN-002) | MapID:U16, X:U32, Y:U32, MWP_Gate:U8 |
| Client | MobCoordinate | 3523 | 8 | missing consumer (SHN-002) | MC_ID:U16, Mob_ID:U16, MapName:Str, CenterX:U32, CenterY:U32, Width:U32, Height:U32, RangeDegree:U32 |
| Client | MobInfo | 2878 | 10 | missing consumer (SHN-003; GAME-007 IsNPC, GAME-009 Level/MaxHP) | ID:U16, Name:Str, Level:U32, MaxHP:U32, IsNPC:U8, WeaponType:U32, ArmorType:U32, GradeType:U32, Type:U32, IsPlayerSide:U8 |
| Client | MobNoFadeIn | 52 | 1 | missing consumer (SHN-003) | MobInx:Str |
| Client | MobRandomIdleAni | 6 | 2 | missing consumer (SHN-003) | MobInx:Str, MRI_EventCode:U32 |
| Client | MobSpecies | 2842 | 5 | missing consumer (SHN-003) | ID:U16, MobName:Str, (unnamed #3):Str, (unnamed #4):Str, (unnamed #5):Str |
| Client | MobViewInfo | 2878 | 15 | missing consumer (SHN-003; NpcViewIndex/portrait/appearance) | ID:U16, Texture:Str, AttackType:U32, ShotEffect:Str, MobPortrait:Str, ChrMarkSize:U32, MiniMapIcon:U32, NpcViewIndex:U16, BoundingBox:U16, EffectViewID:U16, SpectralGlow:U8, Group1:Str, Group2:Str, Group3:Str, GroupS:Str |
| Client | MobWeapon | 5818 | 22 | missing consumer (SHN-005) | ID:U32, InxName:Str, Skill:Str, AtkSpd:U16, BlastRate:U16, AtkDly:U16, SwingTime:U16, HitTime:U16, AtkType:U32, MinWC:U32, MaxWC:U32, TH:U16, MinMA:U32, MaxMA:U32, MH:U16, Range:U16, MopAttackTarget:U32, HitType:U32, StaName:Str, StaStrength:U16, StaRate:U16, AggroInitialize:U16 |
| Client | NpcDialogData | 223 | 3 | missing consumer (SHN-003) | MobIDX:Str, FaceCutFile:Str, Dialog:Str |
| Client | NPCViewInfo | 565 | 29 | missing consumer (SHN-003) | TypeIndex:U16, Class:U32, Gender:U16, FaceShape:U8, HairType:U8, HairColor:U8, BaseActionCode:U32, PeriodActionCode:U32, ActionDelayTime:U32, bUseEventAction:U8, Equ_RightHand:Str, Equ_LeftHand:Str, Equ_Body:Str, Equ_Leg:Str, Equ_Shoes:Str, Equ_AccBody:Str, Equ_AccLeg:Str, Equ_AccShoes:Str, Equ_AccMouth:Str, Equ_AccHeadA:Str, Equ_AccEye:Str, Equ_AccHead:Str, Equ_AccLeftHand:Str, Equ_AccRightHand:Str, Equ_AccBack:Str, Equ_AccWeast:Str, Equ_AccHip:Str, Equ_MiniMon:Str, Equ_MiniMon_R:Str |
| Client | QuestDialog | 9286 | 2 | missing consumer (SHN-003; GAME-008) | ID:U16, Dialog:Str |
| Client | QuestSpecies | 2842 | 6 | missing consumer (SHN-003; GAME-008) | ID:U16, MobGroupName:Str, (unnamed #3):Str, (unnamed #4):Str, (unnamed #5):Str, (unnamed #6):Str |
| Client | UseClassTypeInfo | 39 | 28 | missing consumer (SHN-004) | UseClass:U32, Fig:U8, Cfig:U8, War:U8, Gla:U8, Kni:U8, Cle:U8, Hcle:U8, Pal:U8, Hol:U8, Gua:U8, Arc:U8, Harc:U8, Sco:U8, Sha:U8, Ran:U8, Mag:U8, Wmag:U8, Enc:U8, Warl:U8, Wiz:U8, Jok:U8, Chs:U8, Cru:U8, Cls:U8, Ass:U8, Sen:U8, Sav:U8 |
| Client | WeaponAttrib | 14 | 6 | missing consumer (SHN-005) | WeaponType:U32, UsableDegree:U16, IsUsableInMoving:U8, HitRate:I16, (unnamed #5):I16, (unnamed #6):I16 |
| Server | ActiveSkillInfoServer | 2791 | 19 | missing consumer (SHN-005) | ID:U16, InxName:Str, UsualAttack:U8, SkilPyHitRate:U32, SkilMaHitRate:U32, PsySucRate:U32, MagSucRate:U32, StaLevel:U8, DmgIncRate:U32, DmgIncValue:U16, SkillHitType:U32, ItremUseSkill:U8, AggroPerDamage:U32, AbsoluteAggro:U32, AttackStart:U8, AttackEnd:U8, SwingTime:U16, HitTime:U16, AddSoul:U8 |
| Server | ItemInfoServer | 14999 | 17 | missing consumer (SHN-006) | ID:U32, InxName:Str, MarketIndex:Str, City:I8, DropGroupA:Str, DropGroupB:Str, RandomOptionDropGroup:Str, Vanish:U32, looting:U32, DropRateKilledByMob:U16, DropRateKilledByPlayer:U16, ISET_Index:U32, ItemSort_Index:Str, KQItem:U8, PK_KQ_USE:U8, KQ_Item_Drop:U8, PreventAttack:U8 |
| Server | ItemPackage | 27 | 4 | missing consumer (SHN-006) | Handle:U16, ItemID:Str, Content:Str, Number:U16 |
| Server | ItemServerEquipTypeInfo | 34 | 26 | missing consumer (SHN-004) | ISET_Index:U32, Equ_Neckles:U8, Equ_Head:U8, Equ_Ear:U8, Equ_RightHand:U8, Equ_Body:U8, Equ_LeftHand:U8, Equ_RingA:U8, Equ_Pant:U8, Equ_RingB:U8, Equ_Boot:U8, Equ_AccBoot:U8, Equ_AccPant:U8, Equ_AccBody:U8, Equ_AccMouth:U8, Equ_AccEye:U8, Equ_AccHead:U8, Equ_AccLeftHand:U8, Equ_AccRightHand:U8, Equ_AccBack:U8, Equ_CosEff:U8, Equ_AccHip:U8, Equ_MiniMon:U8, Equ_MiniMon_R:U8, Equ_AccShield:U8, Equ_Bracelet:U8 |
| Server | MobInfoServer | 2878 | 49 | missing consumer (SHN-006) | ID:U32, InxName:Str, Visible:U8, AC:U16, TB:U16, MR:U16, MB:U16, EnemyDetectType:U32, MobKillInx:U32, MonEXP:U32, EXPRange:U16, DetectCha:U16, ResetInterval:U8, CutInterval:U16, CutNonAT:U32, FollowCha:U32, PceHPRcvDly:U16, PceHPRcv:U16, AtkHPRcvDly:U16, AtkHPRcv:U16, Str:U16, Dex:U16, Con:U16, Int:U16, Men:U16, MobRaceType:U32, Rank:U8, FamilyArea:U32, FamilyRescArea:U32, FamilyRescCount:U8, BloodingResi:U16, StunResi:U16, MoveSpeedResi:U16, FearResi:U16, ResIndex:Str, KQKillPoint:U16, Return2Regen:U8, IsRoaming:U8, RoamingNumber:U8, RoamingDistance:U16, RoamingRestTime:U16, MaxSP:U16, BroadAtDead:U8, TurnSpeed:U16, WalkChase:U16, AllCanLoot:U8, DmgByHealMin:U16, DmgByHealMax:U16, RegenInterval:U16 |
| Server | MobLifeTime | 47 | 2 | missing consumer (SHN-006) | MobIndex:Str, LifeTime:U16 |
| Server | MobRegenAni | 11 | 4 | missing consumer (SHN-006) | MobIDX:Str, RegenTime:U16, GroupAbStateIDX:Str, IsAggro:U8 |
| Server | QuestScript | 106 | 2 | missing consumer (SHN-003; GAME-008) | ID:U16, Script:Str |
| Server | ShineReward | 435 | 16 | missing consumer (SHN-006) | RewardHandle:U16, RewardType:U8, Argument:Str, Quantity:U32, Upgrade:I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16, (unnamed #11):I16, (unnamed #12):I16, (unnamed #13):I16, (unnamed #14):I16, OptionDegree:U16, TitleDegree:U32 |


## 7. Parsed-only tables

These tables have no reader. Server copies of client view tables are listed
here because the client readers use the client root. `QuestData` is the
non-SHN container; `NpcSchedule` is empty (0 rows) and cannot drive a schedule.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | ItemInfoServer | 14880 | 17 | parsed only (client copy; server-rule table) | ID:U32, InxName:Str, MarketIndex:Str, City:I8, DropGroupA:Str, DropGroupB:Str, RandomOptionDropGroup:Str, Vanish:U32, looting:U32, DropRateKilledByMob:U16, DropRateKilledByPlayer:U16, ISET_Index:U32, ItemSort_Index:Str, KQItem:U8, PK_KQ_USE:U8, KQ_Item_Drop:U8, PreventAttack:U8 |
| Client | ShineReward | 435 | 16 | parsed only (client copy; server-rule table) | RewardHandle:U16, RewardType:U8, Argument:Str, Quantity:U32, Upgrade:I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16, (unnamed #11):I16, (unnamed #12):I16, (unnamed #13):I16, (unnamed #14):I16, OptionDegree:U16, TitleDegree:U32 |
| Server | ActionEffectItem | 372 | 3 | parsed only (server copy; client action table) | SHINE_ITEM_ID:U16, ItemActionID:U16, EnchantMaxLot:U8 |
| Server | ActionRangeFactor | 8 | 4 | parsed only (server copy; client combat table) | ActionRangeIndex:U32, RangeType:U32, RangeStart:U16, RangeEnd:U16 |
| Server | ActionViewInfo | 105 | 10 | parsed only (server copy; no server consumer) | nIndex:U8, InxName:Str, ActionName:Str, LinkActionIndex:U16, IconFileName:Str, nIconNum:U16, eActionType:U32, nEventCode:U32, nAfterCode:U32, IsDance:U8 |
| Server | ActiveSkill | 2791 | 96 | parsed only (server copy; client skill table) | ID:U16, InxName:Str, Name:Str, Grade:U32, Step:U32, MaxStep:U32, DemandType:U32, DemandSk:Str, UseItem:U16, ItemNumber:U32, ItemOption:U32, DemandItem1:U16, DemandItem2:U16, SP:U32, SPRate:U32, HP:U32, HPRate:U32, LP:U32, Range:U32, First:U32, Last:U32, IsMovingSkill:U8, UsableDegree:U16, DirectionRotate:U16, SkillDegree:U16, SkillTargetState:U32, CastTime:U32, DlyTime:U32, DlyGroupNum:U32, DlyTimeGroup:U32, MinWC:U32, MinWCRate:U32, MaxWC:U32, MaxWCRate:U32, MinMA:U32, MinMARate:U32, MaxMA:U32, MaxMARate:U32, AC:U32, MR:U32, Area:U32, TargetNumber:U32, UseClass:U32, StaNameA:Str, StaStrengthA:U32, StaSucRateA:U32, StaNameB:Str, StaStrengthB:U32, StaSucRateB:U32, StaNameC:Str, StaStrengthC:U32, StaSucRateC:U32, StaNameD:Str, StaStrengthD:U32, StaSucRateD:U32, nIMPT:I32, (unnamed #57):I32, (unnamed #58):I32, (unnamed #59):I32, nT0:I32, (unnamed #61):I32, (unnamed #62):I32, (unnamed #63):I32, (unnamed #64):I32, nT1:I32, (unnamed #66):I32, (unnamed #67):I32, (unnamed #68):I32, (unnamed #69):I32, nT2:I32, (unnamed #71):I32, (unnamed #72):I32, (unnamed #73):I32, (unnamed #74):I32, nT3:I32, (unnamed #76):I32, (unnamed #77):I32, (unnamed #78):I32, (unnamed #79):I32, EffectType:U32, SpecialIndexA:U32, SpecialValueA:U32, SpecialIndexB:U32, SpecialValueB:U32, SpecialIndexC:U32, SpecialValueC:U32, SpecialIndexD:U32, SpecialValueD:U32, SpecialIndexE:U32, SpecialValueE:U32, SkillClassifierA:Str, SkillClassifierB:Str, SkillClassifierC:Str, CannotInside:U8, DemandSoul:U8, HitID:U16 |
| Server | ActiveSkillGroup | 2151 | 2 | parsed only (server copy; client skill table) | InxName:Str, ActiveSkillGroupIndex:U32 |
| Server | ActiveSkillView | 2791 | 32 | parsed only (server copy; client view table) | ID:U16, InxName:Str, CancelCasting:U32, TargetChange:U8, IconIndex:U32, IconFile:Str, R:U32, G:U32, B:U32, CastingType:U32, ActionType:U32, CasRdyAction:Str, CasAction:Str, SwingAction:Str, ShoEfSpd:U32, ShoEffect:Str, ShoSnd:Str, LastAction:Str, LastEffectA:Str, eLastEffPos:U32, LastEfASnd:Str, LastAreaEf:Str, LastAEfWhe:Str, LastAESnd:Str, DOTRageEft:Str, DOTRageEftSnd:Str, DOTRageEftLoop:Str, DOTRageEftLoopSnd:Str, Descript:Str, uiDemandLv:U32, Function:Str, HideHandItem:U8 |
| Server | FaceInfo | 48 | 27 | parsed only (server copy; no server consumer) | ID:U8, FaceName:Str, Grade:U8, FM_F_Male:U8, FT_F_Male:U8, FM_F_Female:U8, FT_F_Female:U8, FM_C_Male:U8, FT_C_Male:U8, FM_C_Female:U8, FT_C_Female:U8, FM_A_Male:U8, FT_A_Male:U8, FM_A_Female:U8, FT_A_Female:U8, FM_M_Male:U8, FT_M_Male:U8, FM_M_Female:U8, FT_M_Female:U8, FM_J_Male:U8, FT_J_Male:U8, FM_J_Female:U8, FT_J_Female:U8, FM_S_Male:U8, FT_S_Male:U8, FM_S_Female:U8, FT_S_Female:U8 |
| Server | HairColorInfo | 36 | 5 | parsed only (server copy; no server consumer) | ID:U8, IndexName:Str, Name:Str, ColorTextureName:Str, Grade:U8 |
| Server | HairInfo | 70 | 30 | parsed only (server copy; no server consumer) | ID:U8, IndexName:Str, HairName:Str, Grade:U8, fighter:U32, archer:U32, cleric:U32, mage:U32, Joker:U32, Sentinel:U32, ucIsLink_Front:U8, acModelName_Front:Str, FrontTex:Str, ucIsLink_Bottom:U8, acModelName_Bottom:Str, BottomTex:Str, ucIsLink_Top:U8, acModelName_Top:Str, TopTex:Str, Exception1:U32, Exception2:U32, ucIsLink_Acc:U8, acModelName_Acc:Str, Acc1Tex:Str, ucIsLink_Acc2:U8, acModelName_Acc2:Str, Acc2Tex:Str, ucIsLink_Acc3:U8, acModelName_Acc3:Str, Acc3Tex:Str |
| Server | ItemAction | 1114 | 5 | parsed only (server copy; client item table) | ItemActionID:U16, ConditionID:U16, EffectID:U16, CoolTime:U32, CoolGroupActionID:U16 |
| Server | ItemActionCondition | 322 | 6 | parsed only (server copy; client item table) | ConditionID:U16, SubjectTarget:U64, ObjectTarget:U64, ConditionActivity:U64, ActivityRate:U16, Range:U16 |
| Server | ItemActionEffect | 202 | 5 | parsed only (server copy; client item table) | EffectID:U16, EffectTarget:U64, EffectActivity:U64, Value:U16, Area:U16 |
| Server | ItemUseEffect | 240 | 9 | parsed only (server copy; client item table) | ItemIndex:Str, UseEffectA:U32, UseValueA:U16, UseEffectB:U32, UseValueB:U16, UseEffectC:U32, UseValueC:U16, UseAbstateName:Str, UseAbstateIndex:U32 |
| Server | ItemViewDummy | 3668 | 5 | parsed only (server copy; client item table) | InxName:Str, IsMale:U8, DummyType:U32, Nif:Str, ArmorTexture:Str |
| Server | ItemViewEquipTypeInfo | 11 | 5 | parsed only (server copy; client item table) | IVET_Index:U32, CosArmor:U8, CosPants:U8, CosBoots:U8, HairVisibleState:U8 |
| Server | ItemViewInfo | 14999 | 27 | parsed only (server copy; no server consumer) | ID:U16, InxName:Str, IconIndex:U32, IconFile:Str, SubIconIndex:U32, SubIconFile:Str, PeriodIconIndex:U32, PeriodIconFile:Str, R:U32, G:U32, B:U32, SUB_R:U32, SUB_G:U32, SUB_B:U32, EquipType:U32, LinkFile:Str, TextureFile:Str, MSetNo:U32, FSetNo:U32, GrnItemSize:F32, GrnItemTex:Str, UpEffect:U16, DropSnd:Str, EquSnd:Str, PutSnd:Str, IVET_Index:U32, Descript:Str |
| Server | MapInfo | 138 | 10 | parsed only (server copy; no server consumer) | ID:U16, MapName:Str, Name:Str, IsWMLink:U32, RegenX:U32, RegenY:U32, KingdomMap:U8, MapFolderName:Str, InSide:U8, Sight:U32 |
| Server | MapLinkPoint | 16851 | 4 | parsed only (server copy; no server consumer) | MLP_FromID:U32, MLP_ToID:U32, MLP_Weight:U32, MLP_OneWay_Street:U16 |
| Server | MapViewInfo | 138 | 23 | parsed only (server copy; no server consumer) | ID:U16, MapName:Str, BGM_Name_01:Str, BGM_Name_02:Str, BGM_Name_03:Str, BGMDlyTime:U16, MiniMapScale:F32, Enlargement:U8, KingdomMap:U8, MapFolderName:Str, MinimapView:U8, WorldMapView:U8, Loading:Str, BGMVol:U32, LoadLocation:U8, StartX:U16, StartY:U16, EndX:U16, EndY:U16, WeatherEffect:Str, ZoomMax:U16, MiniMapSort:U8, MWP_IsMove:U32 |
| Server | MapWayPoint | 14886 | 4 | parsed only (server copy; client map table) | MapID:U16, X:U32, Y:U32, MWP_Gate:U8 |
| Server | MobInfo | 2878 | 15 | parsed only (server copy; no server consumer) | ID:U16, InxName:Str, Name:Str, Level:U32, MaxHP:U32, WalkSpeed:U32, RunSpeed:U32, IsNPC:U8, Size:U32, WeaponType:U32, ArmorType:U32, GradeType:U32, Type:U32, IsPlayerSide:U8, AbsoluteSize:U32 |
| Server | MobNoFadeIn | 52 | 1 | parsed only (server copy; client view table) | MobInx:Str |
| Server | MobSpecies | 2878 | 5 | parsed only (server copy; client view table) | ID:U16, MobName:Str, (unnamed #3):Str, (unnamed #4):Str, (unnamed #5):Str |
| Server | MobViewInfo | 2878 | 17 | parsed only (server copy; no server consumer) | ID:U16, InxName:Str, FileName:Str, Texture:Str, AttackType:U32, ShotEffect:Str, MobPortrait:Str, ChrMarkSize:U32, MiniMapIcon:U32, NpcViewIndex:U16, BoundingBox:U16, EffectViewID:U16, SpectralGlow:U8, Group1:Str, Group2:Str, Group3:Str, GroupS:Str |
| Server | MobWeapon | 5815 | 22 | parsed only (server copy; client view table) | ID:U32, InxName:Str, Skill:Str, AtkSpd:U16, BlastRate:U16, AtkDly:U16, SwingTime:U16, HitTime:U16, AtkType:U32, MinWC:U32, MaxWC:U32, TH:U16, MinMA:U32, MaxMA:U32, MH:U16, Range:U16, MopAttackTarget:U32, HitType:U32, StaName:Str, StaStrength:U16, StaRate:U16, AggroInitialize:U16 |
| Server | MultiHitType | 182 | 7 | parsed only (server copy; client combat table) | ID:U16, HitTime:U16, AbIndex:Str, AS_Step:U8, AbStr:U8, AbRate:U16, DmgRate:U16 |
| Server | NpcSchedule | 0 | 9 | parsed only (0 rows; cannot drive a schedule) | Mob_Inx:Str, NS_Year:U16, NS_Month:U8, NS_Day:U8, NS_Hour:U8, NS_Minute:U8, NS_CycleHour:U16, NS_LifeHour:U8, NS_IsMsg:U8 |
| Server | NPCViewInfo | 565 | 29 | parsed only (server copy; client view table) | TypeIndex:U16, Class:U32, Gender:U16, FaceShape:U8, HairType:U8, HairColor:U8, BaseActionCode:U32, PeriodActionCode:U32, ActionDelayTime:U32, bUseEventAction:U8, Equ_RightHand:Str, Equ_LeftHand:Str, Equ_Body:Str, Equ_Leg:Str, Equ_Shoes:Str, Equ_AccBody:Str, Equ_AccLeg:Str, Equ_AccShoes:Str, Equ_AccMouth:Str, Equ_AccHeadA:Str, Equ_AccEye:Str, Equ_AccHead:Str, Equ_AccLeftHand:Str, Equ_AccRightHand:Str, Equ_AccBack:Str, Equ_AccWeast:Str, Equ_AccHip:Str, Equ_MiniMon:Str, Equ_MiniMon_R:Str |
| Server | QuestDialog | 25222 | 2 | parsed only (server copy; client quest text table) | ID:U32, Dialog:Str |
| Server | QuestSpecies | 2878 | 6 | parsed only (server copy; client quest table) | ID:U16, MobGroupName:Str, (unnamed #3):Str, (unnamed #4):Str, (unnamed #5):Str, (unnamed #6):Str |
| Server | TownPortal | 8 | 6 | parsed only (server copy; no server consumer) | Index:U8, MinLevel:U8, TP_GroupNo:U8, MapName:Str, X:U32, Y:U32 |
| Server | UseClassTypeInfo | 39 | 28 | parsed only (server copy; client equipment table) | UseClass:U32, Fig:U8, Cfig:U8, War:U8, Gla:U8, Kni:U8, Cle:U8, Hcle:U8, Pal:U8, Hol:U8, Gua:U8, Arc:U8, Harc:U8, Sco:U8, Sha:U8, Ran:U8, Mag:U8, Wmag:U8, Enc:U8, Warl:U8, Wiz:U8, Jok:U8, Chs:U8, Cru:U8, Cls:U8, Ass:U8, Sen:U8, Sav:U8 |
| Server | WeaponAttrib | 14 | 6 | parsed only (server copy; client combat table) | WeaponType:U32, UsableDegree:U16, IsUsableInMoving:U8, HitRate:I16, (unnamed #5):I16, (unnamed #6):I16 |

The two `QuestData.shn` files are containers, not SHN tables:

| Root | File | Records | SHN columns | State |
|---|---|---:|---:|---|
| Client | `ressystem/QuestData.shn` | 970 | 0 | parsed only (`fiesta-shn::quest`; no consumer) |
| Server | `9Data/Shine/QuestData.shn` | 2,304 | 0 | parsed only (`fiesta-shn::quest`; no consumer) |


## 8. Out-of-scope appendix

These systems are outside the current `GAME-005` to `GAME-011` chain. The
reason is stated once per group. Every table and every column is still listed.
Out of scope is a statement about the current chain, not a claim that the
system can never matter.

### 8.1 Status, effect and passive-skill tables

Reason: Status, reaction and passive-skill execution is beyond GAME-009's one-action slice. No GAME-005..011 task names it.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | AbState | 777 | 19 | out of scope (status/effect/passive) | ID:U16, InxName:Str, AbStataIndex:U32, KeepTimeRatio:U32, KeepTimePower:U8, StateGrade:U8, PartyState1:Str, PartyState2:Str, PartyState3:Str, PartyState4:Str, PartyState5:Str, PartyRange:U32, PartyEnchantNumber:U32, SubAbState:Str, DispelIndex:U32, SubDispelIndex:U32, AbStateSaveType:U32, MainStateInx:Str, Duplicate:U8 |
| Client | AbStateMsg | 21 | 6 | out of scope (status/effect/passive) | AbStateIDX:Str, AbStateMsgTime:U32, AbStateMsgDesc:Str, R:U8, G:U8, B:U8 |
| Client | AbStateView | 776 | 21 | out of scope (status/effect/passive) | ID:U16, inxName:Str, icon:U32, iconFile:Str, Descript:Str, R:U8, G:U8, B:U8, AniIndex:Str, effName:Str, EffNamePos:U32, EffRefresh:U8, LoopEffect:Str, LoopEffPos:U32, LastEffect:Str, LastEffectPos:U32, DOTEffect:Str, DOTEffectPos:U32, IconSort:Str, TypeSort:U32, View:U8 |
| Client | ChargedDeletableBuff | 4 | 1 | out of scope (status/effect/passive) | CDI_IDX:Str |
| Client | ChargedEffect | 4546 | 6 | out of scope (status/effect/passive) | Handle:U16, ItemID:Str, KeepTime_Hour:U16, EffectEnum:U32, EffectValue:U16, StaStrength:U8 |
| Client | PassiveSkill | 503 | 48 | out of scope (status/effect/passive) | ID:U16, InxName:Str, Name:Str, WeaponMastery:U32, DemandSk:Str, MstRtTmp:U32, MstRtSword1:U32, MstRtHammer1:U32, MstRtSword2:U32, MstRtAxe2:U32, MstRtMace1:U32, MstRtBow2:U32, MstRtCrossBow2:U32, MstRtWand2:U32, MstRtStaff2:U32, MstRtClaw:U32, MstRtDSword:U32, MstPlTmp:U32, MstPlSword1:U32, MstPlHammer1:U32, MstPlSword2:U32, MstPlAxe2:U32, MstPlMace1:U32, MstPlBow2:U32, MstPlCrossBow2:U32, MstPlWand2:U32, MstPlStaff2:U32, MstPlClaw:U32, MstPlDSword:U32, SPRecover:U32, TB:U32, MaxSP:U32, MaxLP:U32, Intel:U32, CastingTime:U32, MACriRate:U16, WCRateUp:U32, MARateUp:U32, HpDownDamegeUp:U16, DownDamegeHp:U16, HpDownAcUp:U16, DownAcHp:U16, MoveTBUpPlus:U16, HealUPRate:U16, KeepTimeBuffUPRate:U16, CriDmgUpRate:U16, ActiveSkillGroupInx:U32, DMG_MinusRate:U16 |
| Client | PassiveSkillView | 503 | 10 | out of scope (status/effect/passive) | ID:U16, InxName:Str, Icon:U32, IconFile:Str, R:U32, G:U32, B:U32, Descript:Str, DemandLv:U32, UseClass:U32 |
| Client | PSkillSetAbstate | 16 | 5 | out of scope (status/effect/passive) | PS_InxName:Str, PS_Condition:U32, PS_ConditioRate:U16, PS_AbStateInx:Str, Strength:U8 |
| Client | ReactionType | 3 | 3 | out of scope (status/effect/passive) | RAType:U32, MobInx:Str, Ecode:U32 |
| Client | SetEffect | 1043 | 3 | out of scope (status/effect/passive) | SetItemIndex:Str, Count:U8, ItemActionID:U16 |
| Client | SubAbState | 2041 | 14 | out of scope (status/effect/passive) | ID:U16, InxName:Str, Strength:U32, Type:U32, SubType:U8, KeepTime:U32, ActionIndexA:U32, ActionArgA:U32, ActionIndexB:U32, ActionArgB:U32, ActionIndexC:U32, ActionArgC:U32, ActionIndexD:U32, ActionArgD:U32 |
| Client | ToggleSkill | 6 | 3 | out of scope (status/effect/passive) | TS_SkillInx:Str, TS_Condition:U32, TS_Value:U16 |
| Server | AbState | 777 | 19 | out of scope (status/effect/passive) | ID:U16, InxName:Str, AbStataIndex:U32, KeepTimeRatio:U32, KeepTimePower:U8, StateGrade:U8, PartyState1:Str, PartyState2:Str, PartyState3:Str, PartyState4:Str, PartyState5:Str, PartyRange:U32, PartyEnchantNumber:U32, SubAbState:Str, DispelIndex:U32, SubDispelIndex:U32, AbStateSaveType:U32, MainStateInx:Str, Duplicate:U8 |
| Server | AbStateSaveTypeInfo | 4 | 4 | out of scope (status/effect/passive) | AbStateSaveType:U32, IsSaveLink:U8, IsSaveDie:U8, IsSaveLogoff:U8 |
| Server | AbStateView | 776 | 21 | out of scope (status/effect/passive) | ID:U16, inxName:Str, icon:U32, iconFile:Str, Descript:Str, R:U8, G:U8, B:U8, AniIndex:Str, effName:Str, EffNamePos:U32, EffRefresh:U8, LoopEffect:Str, LoopEffPos:U32, LastEffect:Str, LastEffectPos:U32, DOTEffect:Str, DOTEffectPos:U32, IconSort:Str, TypeSort:U32, View:U8 |
| Server | ActionEffectAbState | 0 | 3 | out of scope (status/effect/passive) | InxName:Str, Strength:U32, ItemActionID:U16 |
| Server | ChargedDeletableBuff | 4 | 1 | out of scope (status/effect/passive) | CDI_IDX:Str |
| Server | ChargedEffect | 4546 | 6 | out of scope (status/effect/passive) | Handle:U16, ItemID:Str, KeepTime_Hour:U16, EffectEnum:U32, EffectValue:U16, StaStrength:U8 |
| Server | GroupAbState | 9 | 3 | out of scope (status/effect/passive) | GroupAbStateIDX:Str, AbstateIDX:Str, Strength:U8 |
| Server | MapBuff | 5 | 3 | out of scope (status/effect/passive) | MapName:Str, ModeIDLv:U32, AbStateIDX:Str |
| Server | MobAbStateDropSetting | 6 | 4 | out of scope (status/effect/passive) | MobInx:Str, ABStateInx:Str, DropType:U32, MaxCount:U8 |
| Server | MobResist | 37 | 11 | out of scope (status/effect/passive) | InxName:Str, ResDot:U16, ResStun:U16, ResMoveSpeed:U16, ResFear:U16, ResBinding:U16, ResReverse:U16, ResMesmerize:U16, ResSeverBone:U16, ResKnockBack:U16, ResTBMinus:U16 |
| Server | PassiveSkill | 503 | 48 | out of scope (status/effect/passive) | ID:U16, InxName:Str, Name:Str, WeaponMastery:U32, DemandSk:Str, MstRtTmp:U32, MstRtSword1:U32, MstRtHammer1:U32, MstRtSword2:U32, MstRtAxe2:U32, MstRtMace1:U32, MstRtBow2:U32, MstRtCrossBow2:U32, MstRtWand2:U32, MstRtStaff2:U32, MstRtClaw:U32, MstRtDSword:U32, MstPlTmp:U32, MstPlSword1:U32, MstPlHammer1:U32, MstPlSword2:U32, MstPlAxe2:U32, MstPlMace1:U32, MstPlBow2:U32, MstPlCrossBow2:U32, MstPlWand2:U32, MstPlStaff2:U32, MstPlClaw:U32, MstPlDSword:U32, SPRecover:U32, TB:U32, MaxSP:U32, MaxLP:U32, Intel:U32, CastingTime:U32, MACriRate:U16, WCRateUp:U32, MARateUp:U32, HpDownDamegeUp:U16, DownDamegeHp:U16, HpDownAcUp:U16, DownAcHp:U16, MoveTBUpPlus:U16, HealUPRate:U16, KeepTimeBuffUPRate:U16, CriDmgUpRate:U16, ActiveSkillGroupInx:U32, DMG_MinusRate:U16 |
| Server | PassiveSkillView | 503 | 10 | out of scope (status/effect/passive) | ID:U16, InxName:Str, Icon:U32, IconFile:Str, R:U32, G:U32, B:U32, Descript:Str, DemandLv:U32, UseClass:U32 |
| Server | PSkillSetAbstate | 16 | 5 | out of scope (status/effect/passive) | PS_InxName:Str, PS_Condition:U32, PS_ConditioRate:U16, PS_AbStateInx:Str, Strength:U8 |
| Server | ReactionType | 1 | 3 | out of scope (status/effect/passive) | RAType:U32, MobInx:Str, Ecode:U32 |
| Server | SetEffect | 1043 | 3 | out of scope (status/effect/passive) | SetItemIndex:Str, Count:U8, ItemActionID:U16 |
| Server | StateField | 6 | 3 | out of scope (status/effect/passive) | AbStateInx:Str, MapName:Str, StateSet:U32 |
| Server | StateItem | 60 | 4 | out of scope (status/effect/passive) | ItemIDX:Str, AbStateInx:Str, StaStrength:U32, StaSucRate:U16 |
| Server | StateMob | 6 | 4 | out of scope (status/effect/passive) | TargetMobInx:Str, ConditionMobInx:Str, AbStateInx:Str, Strength:U32 |
| Server | SubAbState | 2041 | 14 | out of scope (status/effect/passive) | ID:U16, InxName:Str, Strength:U32, Type:U32, SubType:U8, KeepTime:U32, ActionIndexA:U32, ActionArgA:U32, ActionIndexB:U32, ActionArgB:U32, ActionIndexC:U32, ActionArgC:U32, ActionIndexD:U32, ActionArgD:U32 |
| Server | ToggleSkill | 6 | 3 | out of scope (status/effect/passive) | TS_SkillInx:Str, TS_Condition:U32, TS_Value:U16 |


### 8.2 Visual effect and skill-area catalog tables

Reason: Visual effect and skill-area catalogs are beyond GAME-009's first observable attack step.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | DamageEffect | 9 | 5 | out of scope (visual effect catalog) | ID:U16, DamageType:U32, INDEX:Str, IsDamagedObject:U8, EffectID:U16 |
| Client | EffectViewInfo | 41 | 5 | out of scope (visual effect catalog) | ID:U16, Amplitude:U32, Period:U32, Damp:U32, Axis:U32 |
| Server | AreaSkill | 92 | 5 | out of scope (visual effect catalog) | AS_SkillInx:Str, AS_Step:U8, AS_BMPIndex:Str, AS_ImagePin:U32, AS_IsDirection:U8 |
| Server | BMP | 52 | 2 | out of scope (visual effect catalog) | BMPIndex:Str, FileName:Str |
| Server | EffectViewInfo | 41 | 5 | out of scope (visual effect catalog) | ID:U16, Amplitude:U32, Period:U32, Damp:U32, Axis:U32 |


### 8.3 Guild, GB, attendance and dice tables

Reason: Guild, GB gambling, attendance and loyalty systems have no GAME task and are not part of the offline first loop.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | AttendReward | 7 | 4 | out of scope (guild/GB/attendance/dice) | AR_ID:U8, AR_Type:U32, AR_Count:U8, AR_ItemInx:Str |
| Client | DiceDividind | 1 | 16 | out of scope (guild/GB/attendance/dice) | DividendRate:I16, (unnamed #2):I16, (unnamed #3):I16, (unnamed #4):I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16, (unnamed #11):I16, (unnamed #12):I16, (unnamed #13):I16, (unnamed #14):I16, (unnamed #15):I16, AnyTriple:U8 |
| Client | GBDiceDividind | 1 | 16 | out of scope (guild/GB/attendance/dice) | DividendRate:I16, (unnamed #2):I16, (unnamed #3):I16, (unnamed #4):I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16, (unnamed #11):I16, (unnamed #12):I16, (unnamed #13):I16, (unnamed #14):I16, (unnamed #15):I16, AnyTriple:U8 |
| Client | GTIView | 20 | 4 | out of scope (guild/GB/attendance/dice) | ID:U8, InxName:Str, Name:Str, Advantage:U8 |
| Client | GuildGradeData | 5 | 10 | out of scope (guild/GB/attendance/dice) | Type:U8, NeedFame:U32, MaxOfMember:U16, MaxOfGradeMember:I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16 |
| Client | GuildTournamentRequire | 1 | 3 | out of scope (guild/GB/attendance/dice) | MinLv:U8, MinMem:U16, JoinMoney:U32 |
| Client | GuildTournamentSkill | 6 | 6 | out of scope (guild/GB/attendance/dice) | MAP_TYPE:U16, Index:U16, DeathPoint:U16, StaName:Str, TargetType:U32, DlyTime:U32 |
| Client | GuildTournamentSkillDesc | 6 | 6 | out of scope (guild/GB/attendance/dice) | MAP_TYPE:U16, Index:U16, IconIndex:U32, IconFile:Str, Name:Str, Description:Str |
| Server | AttendReward | 7 | 4 | out of scope (guild/GB/attendance/dice) | AR_ID:U8, AR_Type:U32, AR_Count:U8, AR_ItemInx:Str |
| Server | AttendSchedule | 1 | 7 | out of scope (guild/GB/attendance/dice) | AS_StartYear:U16, AS_StartMonth:U8, AS_StartDay:U8, AS_StartHour:U8, AS_StartMinute:U8, AS_JoinKeepTime:U16, AS_CheckTerm:U16 |
| Server | DiceDividind | 1 | 16 | out of scope (guild/GB/attendance/dice) | DividendRate:I16, (unnamed #2):I16, (unnamed #3):I16, (unnamed #4):I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16, (unnamed #11):I16, (unnamed #12):I16, (unnamed #13):I16, (unnamed #14):I16, (unnamed #15):I16, AnyTriple:U8 |
| Server | DiceGame | 5 | 14 | out of scope (guild/GB/attendance/dice) | ItemID:U16, UseMinLv:U16, GetSysRate:U16, GetMasterRate:U16, MinGetMoney:U32, MaxBetMoney:U32, CastTime:U16, DelayTime:U16, WinCode:I32, (unnamed #10):I32, (unnamed #11):I32, LoseCode:I32, (unnamed #13):I32, (unnamed #14):I32 |
| Server | DiceRate | 216 | 1 | out of scope (guild/GB/attendance/dice) | Rate:U32 |
| Server | FriendPointReward | 97 | 3 | out of scope (guild/GB/attendance/dice) | InxName:Str, Lot:U32, FPR_Rate:U32 |
| Server | GBBanTime | 1 | 3 | out of scope (guild/GB/attendance/dice) | GameType:U32, GB_Ban:U32, GB_BanTime:U32 |
| Server | GBDiceDividind | 1 | 16 | out of scope (guild/GB/attendance/dice) | DividendRate:I16, (unnamed #2):I16, (unnamed #3):I16, (unnamed #4):I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16, (unnamed #11):I16, (unnamed #12):I16, (unnamed #13):I16, (unnamed #14):I16, (unnamed #15):I16, AnyTriple:U8 |
| Server | GBDiceGame | 1 | 3 | out of scope (guild/GB/attendance/dice) | MaxBetMoney:U32, CastTime:U16, DelayTime:U16 |
| Server | GBDiceRate | 216 | 1 | out of scope (guild/GB/attendance/dice) | Rate:U32 |
| Server | GBEventCode | 14 | 3 | out of scope (guild/GB/attendance/dice) | GameType:U32, GB_ANI:U32, GB_ECode:U32 |
| Server | GBExchangeMaxCoin | 125 | 2 | out of scope (guild/GB/attendance/dice) | Level:U8, ExchangeMaxCoin:U32 |
| Server | GBHouse | 1 | 5 | out of scope (guild/GB/attendance/dice) | GB_GameMoney:U32, GB_ExchangeTax:U32, GB_ResetTimeHour:U8, GB_ResetTimeMin:U8, GB_ResetTimeSec:U8 |
| Server | GBJoinGameMember | 2 | 3 | out of scope (guild/GB/attendance/dice) | GameType:U32, MinJoinMember:U8, MaxJoinMember:U8 |
| Server | GBReward | 1 | 3 | out of scope (guild/GB/attendance/dice) | GameType:U32, RewardType:U32, Item_INX:Str |
| Server | GBSMAll | 9 | 4 | out of scope (guild/GB/attendance/dice) | GBSM_GroupID:U8, GBSM_Num:U8, GBSM_RatioAll:U16, GBSM_IsJP:U8 |
| Server | GBSMBetCoin | 3 | 2 | out of scope (guild/GB/attendance/dice) | GBSMBet:U32, GBSMCoin:U16 |
| Server | GBSMCardRate | 9 | 2 | out of scope (guild/GB/attendance/dice) | GBSMCard:U32, GBSM_CardRate:U16 |
| Server | GBSMCenter | 1 | 2 | out of scope (guild/GB/attendance/dice) | GBSM_GroupID:U8, GBSM_RatioCenter:U16 |
| Server | GBSMGroup | 12 | 2 | out of scope (guild/GB/attendance/dice) | GBSM_GroupID:U8, GBSMCard:U32 |
| Server | GBSMJPRate | 4 | 3 | out of scope (guild/GB/attendance/dice) | GBSM_MinCount:U32, GBSM_MaxCount:U32, GBSM_JPRate:U32 |
| Server | GBSMLine | 11 | 3 | out of scope (guild/GB/attendance/dice) | GBSM_GroupID:U8, GBSM_Num:U8, GBSM_RatioLine:U16 |
| Server | GBSMNPC | 24 | 2 | out of scope (guild/GB/attendance/dice) | GBSM_MobInx:Str, GBSMBet:U32 |
| Server | GBTaxRate | 2 | 4 | out of scope (guild/GB/attendance/dice) | GameType:U32, GB_TaxRate:U16, GB_JPSave:U32, GB_JPSaveRate:U16 |
| Server | GTIBreedSubject | 6 | 2 | out of scope (guild/GB/attendance/dice) | InxName:Str, MobIndex:Str |
| Server | GTIGetRate | 20 | 7 | out of scope (guild/GB/attendance/dice) | ID:U8, Win1:U8, Lose1:U8, Win2:U8, Lose2:U8, Win3:U8, Lose3:U8 |
| Server | GTIGetRateGap | 3 | 2 | out of scope (guild/GB/attendance/dice) | ID:U8, Gap:U16 |
| Server | GTIServer | 23 | 7 | out of scope (guild/GB/attendance/dice) | ID:U8, InxName:Str, SubjectTarget:U32, EnemyNumber:U8, GTIActionType:U32, Index:Str, Value:U8 |
| Server | GTIView | 20 | 4 | out of scope (guild/GB/attendance/dice) | ID:U8, InxName:Str, Name:Str, Advantage:U8 |
| Server | GTWinScore | 1 | 1 | out of scope (guild/GB/attendance/dice) | WinScore:U16 |
| Server | GuildAcademy | 1 | 4 | out of scope (guild/GB/attendance/dice) | BuffName:Str, LeastJoinTime:U32, RankAggregationTime:I8, (unnamed #4):I8 |
| Server | GuildAcademyLevelUp | 51 | 3 | out of scope (guild/GB/attendance/dice) | Level:U8, Point:U32, BuffTime:U32 |
| Server | GuildAcademyRank | 4 | 4 | out of scope (guild/GB/attendance/dice) | Rank:I8, (unnamed #2):I8, Fame:U32, BuffName:Str |
| Server | GuildGradeData | 5 | 10 | out of scope (guild/GB/attendance/dice) | Type:U8, NeedFame:U32, MaxOfMember:U16, MaxOfGradeMember:I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16 |
| Server | GuildGradeScoreData | 7 | 7 | out of scope (guild/GB/attendance/dice) | GradeScore:I16, (unnamed #2):I16, (unnamed #3):I16, (unnamed #4):I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16 |
| Server | GuildLevelScoreData | 3 | 2 | out of scope (guild/GB/attendance/dice) | CheckLevel:U16, AddLevelScore:U16 |
| Server | GuildTournament | 7 | 18 | out of scope (guild/GB/attendance/dice) | isActive:U8, Weeks:U8, Week:U8, Hour:U8, Minute:U8, TermHour:U8, TermMinute:U8, MatchCycleMin:U16, ExploerTimeMin:U16, WaitPlayTimeSec:U16, PlayTime:U16, Deadline:U16, MatchDelay:U16, Match_161:U16, Match_162:U16, Match_8:U16, Match_4:U16, Match_2:U16 |
| Server | GuildTournamentLvGap | 6 | 3 | out of scope (guild/GB/attendance/dice) | MAP_TYPE:U16, LvGap:F32, PointRate:U16 |
| Server | GuildTournamentMasterBuff | 1 | 2 | out of scope (guild/GB/attendance/dice) | MAP_TYPE:U16, StateName:Str |
| Server | GuildTournamentOccupy | 1 | 3 | out of scope (guild/GB/attendance/dice) | MAP_TYPE:U16, OccupyTime:U16, Score:U16 |
| Server | GuildTournamentRequire | 1 | 3 | out of scope (guild/GB/attendance/dice) | MinLv:U8, MinMem:U16, JoinMoney:U32 |
| Server | GuildTournamentReward | 37 | 11 | out of scope (guild/GB/attendance/dice) | Rank:U8, RewardGroup:U8, RewardType:U32, Value1:U32, Value2:U32, Value3:U32, IO_Str:U32, IO_Con:U32, IO_Dex:U32, IO_Int:U32, IO_Men:U32 |
| Server | GuildTournamentScore | 7 | 8 | out of scope (guild/GB/attendance/dice) | MAP_TYPE:U16, GradeScore:I16, (unnamed #3):I16, (unnamed #4):I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16 |
| Server | GuildTournamentSkill | 6 | 6 | out of scope (guild/GB/attendance/dice) | MAP_TYPE:U16, Index:U16, DeathPoint:U16, StaName:Str, TargetType:U32, DlyTime:U32 |
| Server | HolyPromiseReward | 275 | 13 | out of scope (guild/GB/attendance/dice) | Level:U8, Class:U8, ItemIndex:Str, Lot:U16, Upgrade:U8, IO_Str:U32, IO_Con:U32, IO_Dex:U32, IO_Int:U32, IO_Men:U32, Res1:U32, Res2:U32, Res3:U32 |
| Server | LCGroupRate | 58 | 3 | out of scope (guild/GB/attendance/dice) | Item_ID:U32, LCR_Group:U8, LCR_Rate:U32 |
| Server | LCReward | 525 | 3 | out of scope (guild/GB/attendance/dice) | LCR_Group:U8, Item_Inx:Str, LCR_Lot:U8 |
| Server | MysteryVaultServer | 250 | 6 | out of scope (guild/GB/attendance/dice) | MV_GroupItemInx:Str, ChrClass:U32, ItemInx:Str, Lot:U8, Rate:U16, Group:U8 |
| Client | GBHouse (ressystem, shadowed) | 1 | 5 | out of scope (guild/GB/attendance/dice) | GB_GameMoney:U32, GB_ExchangeTax:U32, GB_ResetTimeHour:U8, GB_ResetTimeMin:U8, GB_ResetTimeSec:U8 |


### 8.4 Auction, cash shop and economy tables

Reason: Economy, vendors, auction and cash-shop systems are excluded by GAME-001 section 7.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | AuctionCost | 38 | 2 | out of scope (auction/cash shop/economy) | ActionCostGrade:U64, AuctionValue:U8 |
| Client | AuctionGroupView | 32 | 2 | out of scope (auction/cash shop/economy) | AuctionSubType:U32, AuctionMainType:U32 |
| Client | AuctionLimit | 1 | 4 | out of scope (auction/cash shop/economy) | AuctionLimitCheckMoney:U32, AuctionStoragePeriod:U16, AuctionTaxRate:U8, AuctionEnrollLimit:U8 |
| Client | AuctionPeriod | 3 | 2 | out of scope (auction/cash shop/economy) | AuctionEnrollPeriod:U32, AuctionPeriodHour:U8 |
| Client | ChargedIconItem | 154 | 5 | out of scope (auction/cash shop/economy) | CII_ID:U16, CI_Inx:Str, IconIndex:U32, IconFile:Str, Descript:Str |
| Client | ChargedMessageItem | 222 | 2 | out of scope (auction/cash shop/economy) | CMI_ID:U16, CI_Inx:Str |
| Client | ItemMoney | 540 | 3 | out of scope (auction/cash shop/economy) | IM_ItemIDX:Str, IM_MoneyIDX:Str, IM_MoneyLot:U16 |
| Client | ItemShop | 3926 | 3 | out of scope (auction/cash shop/economy) | goodsNo:U32, InxName:Str, Lot:U32 |
| Client | ItemShopView | 3559 | 12 | out of scope (auction/cash shop/economy) | goodsNo:U32, Name:Str, IconIndex:U32, IconFile:Str, SubIconIndex:U32, SubIconFile:Str, PeriodIconIndex:U32, PeriodIconFile:Str, R:U32, G:U32, B:U32, Descript:Str |
| Client | MarketSearchInfo | 34 | 2 | out of scope (auction/cash shop/economy) | AuctionSubType:U32, MarketSearchType:U32 |
| Server | ItemInfo | 14999 | 57 | out of scope (auction/cash shop/economy) | ID:U16, InxName:Str, Name:Str, Type:U32, Class:U32, MaxLot:U32, Equip:U32, ItemAuctionGroup:U32, ItemGradeType:U32, TwoHand:U8, AtkSpeed:U32, DemandLv:U32, Grade:U32, MinWC:U32, MaxWC:U32, AC:U32, MinMA:U32, MaxMA:U32, MR:U32, TH:U32, TB:U32, WCRate:U32, MARate:U32, ACRate:U32, MRRate:U32, CriRate:U32, CriMinWc:U32, CriMaxWc:U32, CriMinMa:U32, CriMaxMa:U32, CrlTB:U32, UseClass:U32, BuyPrice:U32, SellPrice:U32, BuyDemandLv:U8, BuyFame:U32, BuyGToken:U32, BuyGBCoin:U32, WeaponType:U32, ArmorType:U32, UpLimit:U8, BasicUpInx:U16, UpSucRatio:U16, UpLuckRatio:U16, UpResource:U8, AddUpInx:U16, ShieldAC:U32, HitRatePlus:U32, EvaRatePlus:U32, MACriPlus:U32, CriDamPlus:U32, MagCriDamPlus:U32, BT_Inx:U32, TitleName:Str, ItemUseSkill:Str, SetItemIndex:Str, ItemFunc:U32 |
| Server | ItemMerchantInfo | 10 | 2 | out of scope (auction/cash shop/economy) | Map:U32, Sub:U8 |
| Server | ItemMoney | 540 | 3 | out of scope (auction/cash shop/economy) | IM_ItemIDX:Str, IM_MoneyIDX:Str, IM_MoneyLot:U16 |
| Server | ItemOptions | 18 | 12 | out of scope (auction/cash shop/economy) | OptionDegree:U16, Type:U32, Interval:U8, Rate:I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16, (unnamed #11):I16, (unnamed #12):I16 |
| Server | ItemShop | 3930 | 3 | out of scope (auction/cash shop/economy) | goodsNo:U32, InxName:Str, Lot:U32 |
| Server | ItemShopView | 3559 | 12 | out of scope (auction/cash shop/economy) | goodsNo:U32, Name:Str, IconIndex:U32, IconFile:Str, SubIconIndex:U32, SubIconFile:Str, PeriodIconIndex:U32, PeriodIconFile:Str, R:U32, G:U32, B:U32, Descript:Str |
| Server | ItemSort | 59 | 1 | out of scope (auction/cash shop/economy) | ItemSort_Index:Str |
| Server | MarketSearchInfo | 34 | 2 | out of scope (auction/cash shop/economy) | AuctionSubType:U32, MarketSearchType:U32 |


### 8.5 Server admin, log and announcement tables

Reason: Server admin switches, kill logs, drop logs and announcements are outside the offline first loop.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | MobKillAnnounceText | 7 | 2 | out of scope (server admin/log/announce) | TextIndex:U32, Text:Str |
| Server | AdminLvSet | 54 | 2 | out of scope (server admin/log/announce) | ALS_Cmd:Str, ALS_Lv:U8 |
| Server | ItemDropLog | 57 | 1 | out of scope (server admin/log/announce) | ItemID:U32 |
| Server | ItemInvenDel | 19 | 2 | out of scope (server admin/log/announce) | InxName:Str, DelCondition:U32 |
| Server | MobKillAble | 3 | 4 | out of scope (server admin/log/announce) | MobKillInx:U32, Cheat:U8, Mob:U8, User:U8 |
| Server | MobKillAnnounce | 7 | 2 | out of scope (server admin/log/announce) | MobID:U32, TextIndex:U32 |
| Server | MobKillLog | 33 | 1 | out of scope (server admin/log/announce) | MobID:U32 |
| Server | SpamerPenalty | 10 | 3 | out of scope (server admin/log/announce) | PenaltyLv:U8, ChatBlockTime:U16, ProbateTime:U16 |
| Server | SpamerPenaltyRule | 1 | 2 | out of scope (server admin/log/announce) | SecondRule:U16, RepeatRule:U8 |
| Server | SpamerReport | 1 | 3 | out of scope (server admin/log/announce) | SR_Term:U32, SR_Number:U16, SR_Message:Str |


### 8.6 Crafting, upgrade, random-option and set-item tables

Reason: Crafting, enhancement, random options and equipment sets are beyond GAME-010's one-drop, one-equip slice.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | BRAccUpgradeInfo | 6 | 24 | out of scope (crafting/upgrade/random option/set item) | ID:U16, InxName:Str, UpFactor:U32, BRAccUpdata:I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16, (unnamed #11):I16, (unnamed #12):I16, (unnamed #13):I16, (unnamed #14):I16, (unnamed #15):I16, (unnamed #16):I16, (unnamed #17):I16, (unnamed #18):I16, (unnamed #19):I16, (unnamed #20):I16, (unnamed #21):I16, (unnamed #22):I16, (unnamed #23):I16, (unnamed #24):I16 |
| Client | Gather | 6 | 9 | out of scope (crafting/upgrade/random option/set item) | GatherID:U16, Index:Str, Type:U32, NeededTool0:Str, NeededTool1:Str, NeededTool2:Str, EqipItemView:Str, AniNumber:U32, Gauge:U32 |
| Client | GradeItemOption | 3857 | 16 | out of scope (crafting/upgrade/random option/set item) | ItemIndex:Str, STR:U16, CON:U16, DEX:U16, INT:U16, MEN:U16, ResistPoison:U16, ResistDeaseas:U16, ResistCurse:U16, ResistMoveSpdDown:U16, ToHitRate:U16, ToBlockRate:U16, MaxHP:U16, MaxSP:U16, WCPlus:U16, MAPlus:U16 |
| Client | ItemDismantle | 13 | 27 | out of scope (crafting/upgrade/random option/set item) | ID:U8, Grade:U8, Armor:I32, (unnamed #4):I32, (unnamed #5):I32, (unnamed #6):I32, (unnamed #7):I32, Boot:I32, (unnamed #9):I32, (unnamed #10):I32, (unnamed #11):I32, (unnamed #12):I32, Shield:I32, (unnamed #14):I32, (unnamed #15):I32, (unnamed #16):I32, (unnamed #17):I32, Weapon:I32, (unnamed #19):I32, (unnamed #20):I32, (unnamed #21):I32, (unnamed #22):I32, Amulet:I32, (unnamed #24):I32, (unnamed #25):I32, (unnamed #26):I32, (unnamed #27):I32 |
| Client | ItemMix | 98 | 2 | out of scope (crafting/upgrade/random option/set item) | Raw_ItemIDX:Str, Mix_ItemIDX:Str |
| Client | ItemUpgrade | 144 | 6 | out of scope (crafting/upgrade/random option/set item) | ID:U32, CriFail:U16, DownFail:U16, NormalFail:U16, nCon:U16, LuckySuc:U16 |
| Client | Produce | 216 | 25 | out of scope (crafting/upgrade/random option/set item) | ProductID:U16, ProduceIndex:Str, Name:Str, Product:Str, Lot:U32, Raw0:Str, Quantity0:U32, Raw1:Str, Quantity1:U32, Raw2:Str, Quantity2:U32, Raw3:Str, Quantity3:U32, Raw4:Str, Quantity4:U32, Raw5:Str, Quantity5:U32, Raw6:Str, Quantity6:U32, Raw7:Str, Quantity7:U32, MasteryType:U32, MasteryGain:U32, NeededMasteryType:U32, NeededMasteryGain:U32 |
| Client | ProduceView | 5 | 12 | out of scope (crafting/upgrade/random option/set item) | ID:U16, InxName:Str, Name:Str, IconIndex:U16, IconFile:Str, SubIconIndex:U16, SubIconFile:Str, MasteryType:U32, RowMasteryGain:U32, NorMasteryGain:U32, HighMasteryGain:U32, BestMasteryGain:U32 |
| Client | RandomOption | 11456 | 5 | out of scope (crafting/upgrade/random option/set item) | DropItemIndex:Str, RandomOptionType:U32, Min:U32, Max:U32, TypeDropRate:U32 |
| Client | SetItem | 442 | 3 | out of scope (crafting/upgrade/random option/set item) | Index:Str, Piece:U8, Effect:Str |
| Client | SetItemEffect | 235 | 8 | out of scope (crafting/upgrade/random option/set item) | Effect:Str, Desc:Str, UseSubject:U8, SkillGroup:Str, From:Str, To:Str, Index:U32, Argument:U32 |
| Client | SetItemName | 393 | 2 | out of scope (crafting/upgrade/random option/set item) | SetItemIndex:Str, SetName:Str |
| Client | SetItemView | 187 | 2 | out of scope (crafting/upgrade/random option/set item) | Index:Str, Name:Str |
| Client | UpEffect | 14 | 37 | out of scope (crafting/upgrade/random option/set item) | ID:U16, UpEffect:I8, (unnamed #3):I8, (unnamed #4):I8, (unnamed #5):I8, (unnamed #6):I8, (unnamed #7):I8, (unnamed #8):I8, (unnamed #9):I8, (unnamed #10):I8, (unnamed #11):I8, (unnamed #12):I8, (unnamed #13):I8, UpTexture:I8, (unnamed #15):I8, (unnamed #16):I8, (unnamed #17):I8, (unnamed #18):I8, (unnamed #19):I8, (unnamed #20):I8, (unnamed #21):I8, (unnamed #22):I8, (unnamed #23):I8, (unnamed #24):I8, (unnamed #25):I8, UpAfterImgEff:I8, (unnamed #27):I8, (unnamed #28):I8, (unnamed #29):I8, (unnamed #30):I8, (unnamed #31):I8, (unnamed #32):I8, (unnamed #33):I8, (unnamed #34):I8, (unnamed #35):I8, (unnamed #36):I8, (unnamed #37):I8 |
| Client | UpgradeInfo | 9780 | 15 | out of scope (crafting/upgrade/random option/set item) | ID:U16, InxName:Str, UpFactor:U32, Updata:I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16, (unnamed #11):I16, (unnamed #12):I16, (unnamed #13):I16, (unnamed #14):I16, (unnamed #15):I16 |
| Server | AccUpgrade | 60 | 6 | out of scope (crafting/upgrade/random option/set item) | ID:U32, CriFail:U16, DownFail:U16, NormalFail:U16, nCon:U16, LuckySuc:U16 |
| Server | AccUpGradeInfo | 3540 | 40 | out of scope (crafting/upgrade/random option/set item) | ID:U16, InxName:Str, UpFactor:U32, Success:U16, Min1:U16, Max1:U16, Limit1:U16, Min2:U16, Max2:U16, Limit2:U16, Min3:U16, Max3:U16, Limit3:U16, Min4:U16, Max4:U16, Limit4:U16, Min5:U16, Max5:U16, Limit5:U16, Min6:U16, Max6:U16, Limit6:U16, Min7:U16, Max7:U16, Limit7:U16, Min8:U16, Max8:U16, Limit8:U16, Min9:U16, Max9:U16, Limit9:U16, Min10:U16, Max10:U16, Limit10:U16, Min11:U16, Max11:U16, Limit11:U16, Min12:U16, Max12:U16, Limit12:U16 |
| Server | BRAccUpgrade | 45 | 6 | out of scope (crafting/upgrade/random option/set item) | ID:U32, CriFail:U16, DownFail:U16, NormalFail:U16, nCon:U16, LuckySuc:U16 |
| Server | BRAccUpgradeInfo | 6 | 24 | out of scope (crafting/upgrade/random option/set item) | ID:U16, InxName:Str, UpFactor:U32, BRAccUpdata:I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16, (unnamed #11):I16, (unnamed #12):I16, (unnamed #13):I16, (unnamed #14):I16, (unnamed #15):I16, (unnamed #16):I16, (unnamed #17):I16, (unnamed #18):I16, (unnamed #19):I16, (unnamed #20):I16, (unnamed #21):I16, (unnamed #22):I16, (unnamed #23):I16, (unnamed #24):I16 |
| Server | EnchantSocketRate | 5 | 4 | out of scope (crafting/upgrade/random option/set item) | ItemGradeType:U32, Socket0:U16, Socket1:U16, Socket2:U16 |
| Server | Gather | 6 | 9 | out of scope (crafting/upgrade/random option/set item) | GatherID:U16, Index:Str, Type:U32, NeededTool0:Str, NeededTool1:Str, NeededTool2:Str, EqipItemView:Str, AniNumber:U32, Gauge:U32 |
| Server | GradeItemOption | 3857 | 16 | out of scope (crafting/upgrade/random option/set item) | ItemIndex:Str, STR:U16, CON:U16, DEX:U16, INT:U16, MEN:U16, ResistPoison:U16, ResistDeaseas:U16, ResistCurse:U16, ResistMoveSpdDown:U16, ToHitRate:U16, ToBlockRate:U16, MaxHP:U16, MaxSP:U16, WCPlus:U16, MAPlus:U16 |
| Server | ItemDismantle | 13 | 27 | out of scope (crafting/upgrade/random option/set item) | ID:U8, Grade:U8, Armor:I32, (unnamed #4):I32, (unnamed #5):I32, (unnamed #6):I32, (unnamed #7):I32, Boot:I32, (unnamed #9):I32, (unnamed #10):I32, (unnamed #11):I32, (unnamed #12):I32, Shield:I32, (unnamed #14):I32, (unnamed #15):I32, (unnamed #16):I32, (unnamed #17):I32, Weapon:I32, (unnamed #19):I32, (unnamed #20):I32, (unnamed #21):I32, (unnamed #22):I32, Amulet:I32, (unnamed #24):I32, (unnamed #25):I32, (unnamed #26):I32, (unnamed #27):I32 |
| Server | ItemMix | 98 | 2 | out of scope (crafting/upgrade/random option/set item) | Raw_ItemIDX:Str, Mix_ItemIDX:Str |
| Server | ItemUpgrade | 72 | 6 | out of scope (crafting/upgrade/random option/set item) | ID:U32, CriFail:U16, DownFail:U16, NormalFail:U16, nCon:U16, LuckySuc:U16 |
| Server | Produce | 216 | 25 | out of scope (crafting/upgrade/random option/set item) | ProductID:U16, ProduceIndex:Str, Name:Str, Product:Str, Lot:U32, Raw0:Str, Quantity0:U32, Raw1:Str, Quantity1:U32, Raw2:Str, Quantity2:U32, Raw3:Str, Quantity3:U32, Raw4:Str, Quantity4:U32, Raw5:Str, Quantity5:U32, Raw6:Str, Quantity6:U32, Raw7:Str, Quantity7:U32, MasteryType:U32, MasteryGain:U32, NeededMasteryType:U32, NeededMasteryGain:U32 |
| Server | ProduceView | 5 | 12 | out of scope (crafting/upgrade/random option/set item) | ID:U16, InxName:Str, Name:Str, IconIndex:U16, IconFile:Str, SubIconIndex:U16, SubIconFile:Str, MasteryType:U32, RowMasteryGain:U32, NorMasteryGain:U32, HighMasteryGain:U32, BestMasteryGain:U32 |
| Server | RandomOption | 11456 | 5 | out of scope (crafting/upgrade/random option/set item) | DropItemIndex:Str, RandomOptionType:U32, Min:U32, Max:U32, TypeDropRate:U32 |
| Server | RandomOptionCount | 5928 | 3 | out of scope (crafting/upgrade/random option/set item) | InxName:Str, LimitCount:U16, LimitDropRate:U16 |
| Server | SetItem | 442 | 3 | out of scope (crafting/upgrade/random option/set item) | Index:Str, Piece:U8, Effect:Str |
| Server | SetItemEffect | 235 | 8 | out of scope (crafting/upgrade/random option/set item) | Effect:Str, Desc:Str, UseSubject:U8, SkillGroup:Str, From:Str, To:Str, Index:U32, Argument:U32 |
| Server | SetItemView | 187 | 2 | out of scope (crafting/upgrade/random option/set item) | Index:Str, Name:Str |
| Server | UpgradeInfo | 9780 | 15 | out of scope (crafting/upgrade/random option/set item) | ID:U16, InxName:Str, UpFactor:U32, Updata:I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16, (unnamed #11):I16, (unnamed #12):I16, (unnamed #13):I16, (unnamed #14):I16, (unnamed #15):I16 |


### 8.7 Housing, pet and mount tables

Reason: Housing, pet and mount systems have no GAME-005..011 task.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | MHEmotion | 117 | 8 | out of scope (housing/pet/mount) | MHEmotionID:U16, ActionViewInfo:U8, ActionIndex:U8, EventCode:U32, LegEventCode:U32, Name:Str, IconIndex:U8, IconFile:Str |
| Client | MIDDesc | 36 | 4 | out of scope (housing/pet/mount) | MID_MapInx:Str, MID_Name:Str, MID_Mission:Str, MID_Desc:Str |
| Client | MIDGroup | 26 | 2 | out of scope (housing/pet/mount) | MID_CompleteGroup:Str, MID_CompleteCnt:U8 |
| Client | MIDungeon | 36 | 11 | out of scope (housing/pet/mount) | MID_MapInx:Str, MID_MinLv:U8, MID_MaxLv:U8, MID_TankNum:U8, MID_HealNum:U8, MID_DealNum:U8, MID_MinUser:U8, MID_MaxUser:U8, MID_MakeParty:U8, MID_CompleteGroup:Str, MID_StartTimeM:U16 |
| Client | MiniHouse | 356 | 11 | out of scope (housing/pet/mount) | Handle:U16, ItemID:Str, DummyType:Str, Backimage:Str, KeepTime_Hour:U16, HPTick:U16, SPTick:U16, HPRecovery:U16, SPRecovery:U16, Casting:U16, Slot:U8 |
| Client | MiniHouseDummy | 1 | 16 | out of scope (housing/pet/mount) | No:U16, Index:Str, IconFileName:Str, nIconNum:U16, HPTick:U16, SPTick:U16, HPRecovery:U16, SPRecovery:U16, Casting:U16, Slot:U8, HouseAType:Str, HouseALoc:U32, HouseBType:Str, HouseBLoc:U32, HouseCType:Str, HouseCLoc:U32 |
| Client | MiniHouseEndure | 4 | 5 | out of scope (housing/pet/mount) | Handle:U16, Endure:I16, (unnamed #3):I16, (unnamed #4):I16, (unnamed #5):I16 |
| Client | MiniHouseFurniture | 89 | 17 | out of scope (housing/pet/mount) | Handle:U16, ItemID:Str, FurnitureType:Str, InvenType:Str, GameType:U32, CanSet:U8, Backimage:Str, WALL:U8, BOTTOM:U8, CEILING:U8, IsAnimation:U8, Weight:U16, KeepTime_Hour:U16, KeepTime_Endure:U16, Grip:U8, MaxSlot:U8, MHEmotionID:U8 |
| Client | MiniHouseFurnitureObjEffect | 13 | 18 | out of scope (housing/pet/mount) | Handle:U16, ItemID:Str, EffectEnum:U32, EffectIndex:Str, ApplyRange:I32, (unnamed #6):I32, (unnamed #7):I32, (unnamed #8):I32, (unnamed #9):I32, UseRange:I32, (unnamed #11):I32, (unnamed #12):I32, (unnamed #13):I32, (unnamed #14):I32, NeedItem:Str, NeedMoney:U32, EffectName:Str, EffectSound:Str |
| Client | MiniHouseObjAni | 183 | 14 | out of scope (housing/pet/mount) | Handle:U16, ItemID:U16, AniGroupIDMaxNum:U8, AniGroupID:U16, EventCode:U32, NextAniHandle:U16, ActorMaxNum:U8, Actor01:U32, Actor02:U32, Actor03:U32, ActeeMaxNum:U8, Actee01:U32, Actee02:U32, Actee03:U32 |
| Client | MinimonAutoUseItem | 221 | 2 | out of scope (housing/pet/mount) | MAUItem:U32, ItemIDX:Str |
| Client | MinimonInfo | 534 | 3 | out of scope (housing/pet/mount) | ItemIDX:Str, MinimonEquipPos:U32, MinimonRole:U32 |
| Client | MoverAbility | 0 | 13 | out of scope (housing/pet/mount) | MoverIDX:Str, MoverLv:U8, HP:U32, WCMin:U32, WCMax:U32, MAMin:U32, MAMax:U32, AC:U16, MR:U16, TH:U16, TB:U16, ResIndex:Str, AbsoluteSize:U32 |
| Client | MoverHG | 461 | 7 | out of scope (housing/pet/mount) | MoverIDX:Str, FeedType:Str, RestoreAmount:U16, MaxHG:U16, CreateHG:U16, Tick:U16, ConsumeHG:U16 |
| Client | MoverItem | 461 | 2 | out of scope (housing/pet/mount) | MoverIDX:Str, ItemIDX:Str |
| Client | MoverMain | 461 | 8 | out of scope (housing/pet/mount) | MoverID:U32, MoverIDX:Str, CastingTime:U32, CoolTime:U32, RunSpeed:U16, WalkSpeed:U16, DurationHour:U16, MaxCharSlot:U8 |
| Client | MoverSlotCharAni | 49 | 5 | out of scope (housing/pet/mount) | MoverTypeIDX:Str, MoverSlotPosition:U8, CharAni:U32, RideLegECode:U32, RideAniECode:U32 |
| Client | MoverSlotView | 489 | 3 | out of scope (housing/pet/mount) | MoverIDX:Str, MoverSlotPosition:U8, IsViewChar:U8 |
| Client | MoverUpgradeEffect | 6 | 8 | out of scope (housing/pet/mount) | RunSpeed:U16, HPSPRecoveryTick:U16, HPSPRecovery:U16, CastingTime:U16, CastingCoolTime:U16, EffectFileName:Str, AbStateIDX:Str, Strength:U8 |
| Client | MoverUseSkill | 0 | 2 | out of scope (housing/pet/mount) | MoverIDX:Str, ActiveSkillIDX:Str |
| Client | MoverView | 458 | 8 | out of scope (housing/pet/mount) | MoverIDX:Str, Name:Str, FolderName:Str, Texture:Str, Normalmage:Str, HungryImage:Str, EatImage:Str, MoverTypeIDX:Str |
| Client | PupMain | 3 | 4 | out of scope (housing/pet/mount) | PupID:U32, PupIDX:Str, ItemIDX:Str, PupSpeed:U16 |
| Client | PupView | 3 | 5 | out of scope (housing/pet/mount) | PupIDX:Str, Name:Str, FileName:Str, Texture:Str, PupSize:U16 |
| Client | Riding | 2 | 24 | out of scope (housing/pet/mount) | Handle:U16, ItemID:Str, Name:Str, BodyType:Str, Shape:Str, UseTime:U16, FeedType:Str, Texture:Str, FeedGauge:U16, HGauge:U16, InitHgauge:U16, Tick:U16, UGauge:U16, RunSpeed:U16, FootSpeed:U16, CastingTime:U16, CoolTime:U32, IconFileN:Str, IconIndex:U16, ImageN:Str, ImageH:Str, ImageE:Str, DummyA:Str, DummyB:Str |
| Server | MiniHouse | 356 | 11 | out of scope (housing/pet/mount) | Handle:U16, ItemID:Str, DummyType:Str, Backimage:Str, KeepTime_Hour:U16, HPTick:U16, SPTick:U16, HPRecovery:U16, SPRecovery:U16, Casting:U16, Slot:U8 |
| Server | MiniHouseDummy | 1 | 16 | out of scope (housing/pet/mount) | No:U16, Index:Str, IconFileName:Str, nIconNum:U16, HPTick:U16, SPTick:U16, HPRecovery:U16, SPRecovery:U16, Casting:U16, Slot:U8, HouseAType:Str, HouseALoc:U32, HouseBType:Str, HouseBLoc:U32, HouseCType:Str, HouseCLoc:U32 |
| Server | MiniHouseEndure | 4 | 5 | out of scope (housing/pet/mount) | Handle:U16, Endure:I16, (unnamed #3):I16, (unnamed #4):I16, (unnamed #5):I16 |
| Server | MiniHouseFurniture | 89 | 17 | out of scope (housing/pet/mount) | Handle:U16, ItemID:Str, FurnitureType:Str, InvenType:Str, GameType:U32, CanSet:U8, Backimage:Str, WALL:U8, BOTTOM:U8, CEILING:U8, IsAnimation:U8, Weight:U16, KeepTime_Hour:U16, KeepTime_Endure:U16, Grip:U8, MaxSlot:U8, MHEmotionID:U8 |
| Server | MiniHouseFurnitureObjEffect | 13 | 18 | out of scope (housing/pet/mount) | Handle:U16, ItemID:Str, EffectEnum:U32, EffectIndex:Str, ApplyRange:I32, (unnamed #6):I32, (unnamed #7):I32, (unnamed #8):I32, (unnamed #9):I32, UseRange:I32, (unnamed #11):I32, (unnamed #12):I32, (unnamed #13):I32, (unnamed #14):I32, NeedItem:Str, NeedMoney:U32, EffectName:Str, EffectSound:Str |
| Server | MiniHouseObjAni | 183 | 14 | out of scope (housing/pet/mount) | Handle:U16, ItemID:U16, AniGroupIDMaxNum:U8, AniGroupID:U16, EventCode:U32, NextAniHandle:U16, ActorMaxNum:U8, Actor01:U32, Actor02:U32, Actor03:U32, ActeeMaxNum:U8, Actee01:U32, Actee02:U32, Actee03:U32 |
| Server | MinimonAutoUseItem | 221 | 2 | out of scope (housing/pet/mount) | MAUItem:U32, ItemIDX:Str |
| Server | MinimonInfo | 534 | 3 | out of scope (housing/pet/mount) | ItemIDX:Str, MinimonEquipPos:U32, MinimonRole:U32 |
| Server | MoverAbility | 0 | 13 | out of scope (housing/pet/mount) | MoverIDX:Str, MoverLv:U8, HP:U32, WCMin:U32, WCMax:U32, MAMin:U32, MAMax:U32, AC:U16, MR:U16, TH:U16, TB:U16, ResIndex:Str, AbsoluteSize:U32 |
| Server | MoverHG | 461 | 7 | out of scope (housing/pet/mount) | MoverIDX:Str, FeedType:Str, RestoreAmount:U16, MaxHG:U16, CreateHG:U16, Tick:U16, ConsumeHG:U16 |
| Server | MoverItem | 461 | 2 | out of scope (housing/pet/mount) | MoverIDX:Str, ItemIDX:Str |
| Server | MoverMain | 461 | 8 | out of scope (housing/pet/mount) | MoverID:U32, MoverIDX:Str, CastingTime:U32, CoolTime:U32, RunSpeed:U16, WalkSpeed:U16, DurationHour:U16, MaxCharSlot:U8 |
| Server | MoverSlotView | 489 | 3 | out of scope (housing/pet/mount) | MoverIDX:Str, MoverSlotPosition:U8, IsViewChar:U8 |
| Server | MoverUpgradeEffect | 6 | 8 | out of scope (housing/pet/mount) | RunSpeed:U16, HPSPRecoveryTick:U16, HPSPRecovery:U16, CastingTime:U16, CastingCoolTime:U16, EffectFileName:Str, AbStateIDX:Str, Strength:U8 |
| Server | MoverUseSkill | 0 | 2 | out of scope (housing/pet/mount) | MoverIDX:Str, ActiveSkillIDX:Str |
| Server | MoverView | 458 | 8 | out of scope (housing/pet/mount) | MoverIDX:Str, Name:Str, FolderName:Str, Texture:Str, Normalmage:Str, HungryImage:Str, EatImage:Str, MoverTypeIDX:Str |
| Server | PupCase | 40 | 3 | out of scope (housing/pet/mount) | PupCaseType:U32, PupMindType:U32, StressNum:U8 |
| Server | PupCaseDesc | 153 | 7 | out of scope (housing/pet/mount) | PupPriorityType:U32, PupCaseType:U32, PupIDX:Str, PupAIType:U32, SM_Inx:Str, ActionEffectID:U32, SoundFile:Str |
| Server | PupFactorCondition | 64 | 5 | out of scope (housing/pet/mount) | PupMindType:U32, PupFactorConditionType:U32, PupFactorType:U32, IsMinus:U8, Value:U32 |
| Server | PupMain | 3 | 4 | out of scope (housing/pet/mount) | PupID:U32, PupIDX:Str, ItemIDX:Str, PupSpeed:U16 |
| Server | PupMind | 4 | 3 | out of scope (housing/pet/mount) | PupMindType:U32, MinMind:U8, MaxMind:U8 |
| Server | PupPriority | 5 | 2 | out of scope (housing/pet/mount) | PupPriorityType:U32, PriorityNum:U8 |
| Server | PupServer | 3 | 5 | out of scope (housing/pet/mount) | PupIDX:Str, MinMind:U8, MaxMind:U8, MinStress:U8, MaxStress:U8 |
| Server | PupView | 3 | 5 | out of scope (housing/pet/mount) | PupIDX:Str, Name:Str, FileName:Str, Texture:Str, PupSize:U16 |
| Server | RareMoverEachRate | 1 | 2 | out of scope (housing/pet/mount) | RMER_ItemIDX:Str, RMER_Rate:U16 |
| Server | RareMoverRate | 19 | 1 | out of scope (housing/pet/mount) | RMR_Rate:U16 |
| Server | RareMoverSubRate | 6 | 1 | out of scope (housing/pet/mount) | RMR_SubRate:U16 |
| Server | Riding | 2 | 24 | out of scope (housing/pet/mount) | Handle:U16, ItemID:Str, Name:Str, BodyType:Str, Shape:Str, UseTime:U16, FeedType:Str, Texture:Str, FeedGauge:U16, HGauge:U16, InitHgauge:U16, Tick:U16, UGauge:U16, RunSpeed:U16, FootSpeed:U16, CastingTime:U16, CoolTime:U32, IconFileN:Str, IconIndex:U16, ImageN:Str, ImageH:Str, ImageE:Str, DummyA:Str, DummyB:Str |


### 8.8 PvP, KQ, party and field-rule tables

Reason: PvP, Kingdom Quest, party, loot-ownership and field-level rules are excluded by GAME-001 section 7.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | BelongTypeInfo | 11 | 7 | out of scope (PvP/KQ/party/field) | BT_Inx:U32, PutOnBelonged:U8, NoDrop:U8, NoSell:U8, NoStorage:U8, NoTrade:U8, NoDelete:U8 |
| Client | FieldLvCondition | 60 | 4 | out of scope (PvP/KQ/party/field) | MapIndex:Str, ModeIDLv:U8, LvFrom:U16, LvTo:U16 |
| Client | KingdomQuest | 64 | 35 | out of scope (PvP/KQ/party/field) | ID:I16, Title:Str, LimitTime:U16, ST_Year:U8, ST_Month:U8, ST_Day:U8, ST_Hour:U8, ST_Minute:U8, ST_Second:U8, StartWaitTime:U16, NextStartMode:U8, NextStartDeleyMin:U16, RepeatMode:U8, RepeatCount:U16, MinLevel:U8, MaxLevel:U8, MinPlayers:U16, MaxPlayers:U16, PlayerRepeatMode:U8, PlayerRepeatCount:U16, PlayerRevivalMode:U8, PlayerRevivalCount:U8, DemandQuest:U16, DemandItem:U16, DemandMobKill:U8, RewardIndex:U32, MapLink:I16, (unnamed #28):I16, (unnamed #29):I16, (unnamed #30):I16, ScriptLanguage:Str, InitValue:Str, UseClass:U32, DemandGender:I8, (unnamed #35):I8 |
| Client | KingdomQuestDesc | 39 | 1 | out of scope (PvP/KQ/party/field) | Desc:Str |
| Client | KQIsVote | 30 | 2 | out of scope (PvP/KQ/party/field) | ID:I16, IsVote:U8 |
| Client | KQTeam | 8 | 8 | out of scope (PvP/KQ/party/field) | ID:I16, MaxMemberGap:U8, IsTeamPVP:U8, KQTeamDivideType:I16, RegenXRed:U32, RegenYRed:U32, RegenXBlue:U32, RegenYBlue:U32 |
| Client | KQVoteDesc | 4 | 3 | out of scope (PvP/KQ/party/field) | ID:U8, KQVoteTitle:Str, KQVoteDescription:Str |
| Client | KQVoteMajorityRate | 2 | 1 | out of scope (PvP/KQ/party/field) | VoteAgreeRate:U8 |
| Client | PVPNoAttack | 8 | 10 | out of scope (PvP/KQ/party/field) | PKN_Field:U32, PKN_PK:U32, PKN_MinLV:U8, PKN_Party:U8, PKN_Guild:U8, PKN_Academy:U8, PKN_Corps:U8, PKN_Wedding:U8, PKN_Holy:U8, PKN_Friend:U8 |
| Client | TermExtendMatch | 312 | 2 | out of scope (PvP/KQ/party/field) | ExtendItemIDX:Str, TermItemIDX:Str |
| Client | TermExtendMatchGroupDesc | 1 | 2 | out of scope (PvP/KQ/party/field) | ExtendItemIDX:Str, TermExtendMatchGroupName:Str |
| Server | BelongDice | 1 | 1 | out of scope (PvP/KQ/party/field) | DiceTimeLimit:U8 |
| Server | BelongTypeInfo | 11 | 7 | out of scope (PvP/KQ/party/field) | BT_Inx:U32, PutOnBelonged:U8, NoDrop:U8, NoSell:U8, NoStorage:U8, NoTrade:U8, NoDelete:U8 |
| Server | DamageLvGapEVP | 24 | 2 | out of scope (PvP/KQ/party/field) | LvGap:U16, DamageRate:U16 |
| Server | DamageLvGapPVE | 24 | 2 | out of scope (PvP/KQ/party/field) | LvGap:U16, DamageRate:U16 |
| Server | DamageLvGapPVP | 151 | 151 | out of scope (PvP/KQ/party/field) | MyLv:U8, TargetLv1:U16, TargetLv2:U16, TargetLv3:U16, TargetLv4:U16, TargetLv5:U16, TargetLv6:U16, TargetLv7:U16, TargetLv8:U16, TargetLv9:U16, TargetLv10:U16, TargetLv11:U16, TargetLv12:U16, TargetLv13:U16, TargetLv14:U16, TargetLv15:U16, TargetLv16:U16, TargetLv17:U16, TargetLv18:U16, TargetLv19:U16, TargetLv20:U16, TargetLv21:U16, TargetLv22:U16, TargetLv23:U16, TargetLv24:U16, TargetLv25:U16, TargetLv26:U16, TargetLv27:U16, TargetLv28:U16, TargetLv29:U16, TargetLv30:U16, TargetLv31:U16, TargetLv32:U16, TargetLv33:U16, TargetLv34:U16, TargetLv35:U16, TargetLv36:U16, TargetLv37:U16, TargetLv38:U16, TargetLv39:U16, TargetLv40:U16, TargetLv41:U16, TargetLv42:U16, TargetLv43:U16, TargetLv44:U16, TargetLv45:U16, TargetLv46:U16, TargetLv47:U16, TargetLv48:U16, TargetLv49:U16, TargetLv50:U16, TargetLv51:U16, TargetLv52:U16, TargetLv53:U16, TargetLv54:U16, TargetLv55:U16, TargetLv56:U16, TargetLv57:U16, TargetLv58:U16, TargetLv59:U16, TargetLv60:U16, TargetLv61:U16, TargetLv62:U16, TargetLv63:U16, TargetLv64:U16, TargetLv65:U16, TargetLv66:U16, TargetLv67:U16, TargetLv68:U16, TargetLv69:U16, TargetLv70:U16, TargetLv71:U16, TargetLv72:U16, TargetLv73:U16, TargetLv74:U16, TargetLv75:U16, TargetLv76:U16, TargetLv77:U16, TargetLv78:U16, TargetLv79:U16, TargetLv80:U16, TargetLv81:U16, TargetLv82:U16, TargetLv83:U16, TargetLv84:U16, TargetLv85:U16, TargetLv86:U16, TargetLv87:U16, TargetLv88:U16, TargetLv89:U16, TargetLv90:U16, TargetLv91:U16, TargetLv92:U16, TargetLv93:U16, TargetLv94:U16, TargetLv95:U16, TargetLv96:U16, TargetLv97:U16, TargetLv98:U16, TargetLv99:U16, TargetLv100:U16, TargetLv101:U16, TargetLv102:U16, TargetLv103:U16, TargetLv104:U16, TargetLv105:U16, TargetLv106:U16, TargetLv107:U16, TargetLv108:U16, TargetLv109:U16, TargetLv110:U16, TargetLv111:U16, TargetLv112:U16, TargetLv113:U16, TargetLv114:U16, TargetLv115:U16, TargetLv116:U16, TargetLv117:U16, TargetLv118:U16, TargetLv119:U16, TargetLv120:U16, TargetLv121:U16, TargetLv122:U16, TargetLv123:U16, TargetLv124:U16, TargetLv125:U16, TargetLv126:U16, TargetLv127:U16, TargetLv128:U16, TargetLv129:U16, TargetLv130:U16, TargetLv131:U16, TargetLv132:U16, TargetLv133:U16, TargetLv134:U16, TargetLv135:U16, TargetLv136:U16, TargetLv137:U16, TargetLv138:U16, TargetLv139:U16, TargetLv140:U16, TargetLv141:U16, TargetLv142:U16, TargetLv143:U16, TargetLv144:U16, TargetLv145:U16, TargetLv146:U16, TargetLv147:U16, TargetLv148:U16, TargetLv149:U16, TargetLv150:U16 |
| Server | FieldLvCondition | 74 | 4 | out of scope (PvP/KQ/party/field) | MapIndex:Str, ModeIDLv:U8, LvFrom:U16, LvTo:U16 |
| Server | KingdomQuest | 57 | 35 | out of scope (PvP/KQ/party/field) | ID:I16, Title:Str, LimitTime:U16, ST_Year:U8, ST_Month:U8, ST_Day:U8, ST_Hour:U8, ST_Minute:U8, ST_Second:U8, StartWaitTime:U16, NextStartMode:U8, NextStartDeleyMin:U16, RepeatMode:U8, RepeatCount:U16, MinLevel:U8, MaxLevel:U8, MinPlayers:U16, MaxPlayers:U16, PlayerRepeatMode:U8, PlayerRepeatCount:U16, PlayerRevivalMode:U8, PlayerRevivalCount:U8, DemandQuest:U16, DemandItem:U16, DemandMobKill:U8, RewardIndex:U32, MapLink:I16, (unnamed #28):I16, (unnamed #29):I16, (unnamed #30):I16, ScriptLanguage:Str, InitValue:Str, UseClass:U32, DemandGender:I8, (unnamed #35):I8 |
| Server | KingdomQuestMap | 38 | 22 | out of scope (PvP/KQ/party/field) | NumOfMap:U8, BaseMap:Str, Map:Str, (unnamed #4):Str, (unnamed #5):Str, (unnamed #6):Str, (unnamed #7):Str, (unnamed #8):Str, (unnamed #9):Str, (unnamed #10):Str, (unnamed #11):Str, (unnamed #12):Str, Clear:I8, (unnamed #14):I8, (unnamed #15):I8, (unnamed #16):I8, (unnamed #17):I8, (unnamed #18):I8, (unnamed #19):I8, (unnamed #20):I8, (unnamed #21):I8, (unnamed #22):I8 |
| Server | KingdomQuestRew | 64 | 33 | out of scope (PvP/KQ/party/field) | ID:U32, IndexString:Str, KQBoxItemIDX:Str, Reward:I16, (unnamed #5):I16, (unnamed #6):I16, (unnamed #7):I16, (unnamed #8):I16, (unnamed #9):I16, (unnamed #10):I16, (unnamed #11):I16, (unnamed #12):I16, (unnamed #13):I16, (unnamed #14):I16, (unnamed #15):I16, (unnamed #16):I16, (unnamed #17):I16, (unnamed #18):I16, RewardRate:I16, (unnamed #20):I16, (unnamed #21):I16, (unnamed #22):I16, (unnamed #23):I16, (unnamed #24):I16, (unnamed #25):I16, (unnamed #26):I16, (unnamed #27):I16, (unnamed #28):I16, (unnamed #29):I16, (unnamed #30):I16, (unnamed #31):I16, (unnamed #32):I16, (unnamed #33):I16 |
| Server | KQIsVote | 30 | 2 | out of scope (PvP/KQ/party/field) | ID:I16, IsVote:U8 |
| Server | KQItem | 2 | 4 | out of scope (PvP/KQ/party/field) | ItemIndex:Str, MoveSpdRate:U16, AbsoluteAttack:U16, PickupLimit:U16 |
| Server | KQTeam | 8 | 8 | out of scope (PvP/KQ/party/field) | ID:I16, MaxMemberGap:U8, IsTeamPVP:U8, KQTeamDivideType:I16, RegenXRed:U32, RegenYRed:U32, RegenXBlue:U32, RegenYBlue:U32 |
| Server | KQVoteMajorityRate | 2 | 1 | out of scope (PvP/KQ/party/field) | VoteAgreeRate:U8 |
| Server | PartyBonusByLvDiff | 31 | 2 | out of scope (PvP/KQ/party/field) | PB_LvDiff:U16, PB_BonusRatio:U16 |
| Server | PartyBonusByMember | 21 | 2 | out of scope (PvP/KQ/party/field) | PB_PartyMember:U8, PB_BonusRatio:U16 |
| Server | PartyBonusLimit | 151 | 2 | out of scope (PvP/KQ/party/field) | PSE_ChrLv:U8, PSE_ExpLimit:U32 |
| Server | TermExtendMatch | 312 | 2 | out of scope (PvP/KQ/party/field) | ExtendItemIDX:Str, TermItemIDX:Str |


### 8.9 Title, fame and collect-card tables

Reason: Title, fame and collect-card progression is beyond the first level-up in GAME-009.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | CharacterTitleData | 128 | 15 | out of scope (title/fame/collect card) | Type:U32, Permit:U32, Refresh:U32, Title0:Str, Value0:U32, Fame0:U32, Title1:Str, Value1:U32, Fame1:U32, Title2:Str, Value2:U32, Fame2:U32, Title3:Str, Value3:U32, Fame3:U32 |
| Client | CharacterTitleStateView | 823 | 3 | out of scope (title/fame/collect card) | Type:U32, TitleLV:U8, Descript:Str |
| Client | CollectCard | 334 | 4 | out of scope (title/fame/collect card) | CC_CardID:U16, CC_ItemInx:Str, CC_CardGradeType:U32, CC_CardMobGroup:U32 |
| Client | CollectCardGroupDesc | 187 | 2 | out of scope (title/fame/collect card) | CC_CardMobGroup:U32, CC_MobGroupName:Str |
| Client | CollectCardReward | 18 | 5 | out of scope (title/fame/collect card) | CC_RewardID:U16, CC_CardRewardType:U32, CC_CardLot:U16, CC_RewardItemInx:Str, CC_RewardLot:U16 |
| Client | CollectCardTitle | 52 | 2 | out of scope (title/fame/collect card) | Type:U32, CC_ItemInx:Str |
| Client | CollectCardView | 334 | 6 | out of scope (title/fame/collect card) | CC_CardID:U16, CC_CardFileName:Str, CC_CardName:Str, CC_CardDesc:Str, CC_MobInx:Str, CC_CardSeason:U8 |
| Client | WeaponTitleData | 1971 | 16 | out of scope (title/fame/collect card) | MobID:U16, Level:U8, Prefix:Str, Suffix:Str, MobKillCount:U32, MinAdd:U16, MaxAdd:U16, SP1_Reference:U8, SP1_Type:I16, SP1_Value:U32, SP2_Reference:U8, SP2_Type:I16, SP2_Value:U32, SP3_Reference:U8, SP3_Type:I16, SP3_Value:U32 |
| Server | CharacterTitleData | 128 | 15 | out of scope (title/fame/collect card) | Type:U32, Permit:U32, Refresh:U32, Title0:Str, Value0:U32, Fame0:U32, Title1:Str, Value1:U32, Fame1:U32, Title2:Str, Value2:U32, Fame2:U32, Title3:Str, Value3:U32, Fame3:U32 |
| Server | CharacterTitleStateServer | 823 | 4 | out of scope (title/fame/collect card) | Type:U32, TitleLV:U8, StateName:Str, Strength:U8 |
| Server | CharacterTitleStateView | 823 | 3 | out of scope (title/fame/collect card) | Type:U32, TitleLV:U8, Descript:Str |
| Server | CollectCard | 334 | 4 | out of scope (title/fame/collect card) | CC_CardID:U16, CC_ItemInx:Str, CC_CardGradeType:U32, CC_CardMobGroup:U32 |
| Server | CollectCardDropRate | 334 | 2 | out of scope (title/fame/collect card) | CC_CardID:U16, CC_CardGetRate:U16 |
| Server | CollectCardGroupDesc | 187 | 2 | out of scope (title/fame/collect card) | CC_CardMobGroup:U32, CC_MobGroupName:Str |
| Server | CollectCardMobGroup | 1180 | 2 | out of scope (title/fame/collect card) | CC_MobInx:Str, CC_CardMobGroup:U32 |
| Server | CollectCardReward | 18 | 5 | out of scope (title/fame/collect card) | CC_RewardID:U16, CC_CardRewardType:U32, CC_CardLot:U16, CC_RewardItemInx:Str, CC_RewardLot:U16 |
| Server | CollectCardStarRate | 12 | 3 | out of scope (title/fame/collect card) | CC_CardGradeType:U32, CC_StarLot:U8, CC_StarRate:U16 |
| Server | CollectCardTitle | 52 | 2 | out of scope (title/fame/collect card) | Type:U32, CC_ItemInx:Str |
| Server | CollectCardView | 334 | 6 | out of scope (title/fame/collect card) | CC_CardID:U16, CC_CardFileName:Str, CC_CardName:Str, CC_CardDesc:Str, CC_MobInx:Str, CC_CardSeason:U8 |
| Server | WeaponTitleData | 1971 | 16 | out of scope (title/fame/collect card) | MobID:U16, Level:U8, Prefix:Str, Suffix:Str, MobKillCount:U32, MinAdd:U16, MaxAdd:U16, SP1_Reference:U8, SP1_Type:I16, SP1_Value:U32, SP2_Reference:U8, SP2_Type:I16, SP2_Value:U32, SP3_Reference:U8, SP3_Type:I16, SP3_Value:U32 |


### 8.10 Social, chat, help, text and colour tables

Reason: Chat, filters, help, text pools, name tables and colour tables belong to UI and social slices, not a gameplay SHN consumer.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | AnnounceData | 14 | 3 | out of scope (social/chat/UI help/text/color) | Type:U32, Message:Str, Value:U32 |
| Client | BadNameFilter | 1175 | 2 | out of scope (social/chat/UI help/text/color) | BadName:Str, Type:U32 |
| Client | BasicInfoFind | 99 | 2 | out of scope (social/chat/UI help/text/color) | BIL_GuideType:U32, BIL_GuideFind:U32 |
| Client | BasicInfoFindUI | 39 | 3 | out of scope (social/chat/UI help/text/color) | UI_File:Str, BIL_GuideFind:U32, BIL_GuideType:U32 |
| Client | BasicInfoFindWord | 91 | 2 | out of scope (social/chat/UI help/text/color) | BIL_GuideFind:U32, BIL_FindWord:Str |
| Client | BasicInfoHelp | 76 | 2 | out of scope (social/chat/UI help/text/color) | BIH_GuideType:U32, BIH_GuideFile:Str |
| Client | BasicInfoLink | 185 | 8 | out of scope (social/chat/UI help/text/color) | BIL_Category:U32, BIL_GuideType:U32, BIL_ConditionType:U32, BIL_ConditionValue:Str, IsTuto:U8, BIL_GuideTypeName:Str, BIL_GuideTypeFile:Str, BIL_Desc:Str |
| Client | BasicInfoTip | 44 | 4 | out of scope (social/chat/UI help/text/color) | BIT_Inx:Str, BIT_Descript:Str, BIT_MinLv:U8, BIT_MaxLv:U8 |
| Client | BasicInfoTipCycle | 1 | 1 | out of scope (social/chat/UI help/text/color) | BTC_Cycle:U32 |
| Client | BasicInfoTitle | 36 | 2 | out of scope (social/chat/UI help/text/color) | BIL_Category:U32, Descript:Str |
| Client | ChatColor | 22 | 4 | out of scope (social/chat/UI help/text/color) | ChatColorID:U8, ColorR:U8, ColorG:U8, ColorB:U8 |
| Client | ClassName | 28 | 4 | out of scope (social/chat/UI help/text/color) | ClassID:U8, acPrefix:Str, acEngName:Str, acLocalName:Str |
| Client | ColorInfo | 55 | 4 | out of scope (social/chat/UI help/text/color) | eColorID:U32, ColorR:U8, ColorG:U8, ColorB:U8 |
| Client | EmotionFilter | 39 | 2 | out of scope (social/chat/UI help/text/color) | String:Str, Action:Str |
| Client | ErrorCodeTable | 709 | 2 | out of scope (social/chat/UI help/text/color) | ErrorCode:U32, ErrorMessageIndex:Str |
| Client | FaceCutMsg | 88 | 3 | out of scope (social/chat/UI help/text/color) | SM_Inx:Str, FaceCutFile:Str, IsCloseBtn:U8 |
| Client | ItemActionEffectDesc | 1025 | 3 | out of scope (social/chat/UI help/text/color) | ItemActionID:U16, UseItem:U8, ItemActionDesc:Str |
| Client | RaceNameInfo | 4 | 4 | out of scope (social/chat/UI help/text/color) | RaceID:U8, acPrefix:Str, acEngName:Str, acLocalName:Str |
| Client | ScriptMsg | 325 | 9 | out of scope (social/chat/UI help/text/color) | SM_ID:U16, SM_Inx:Str, SM_Msg:Str, SM_Pos:U32, R:U8, G:U8, B:U8, SM_Size:U8, SM_LifeTime:U32 |
| Client | SlanderFilter | 1227 | 2 | out of scope (social/chat/UI help/text/color) | Slander:Str, Alternate:Str |
| Client | TextData | 1889 | 4 | out of scope (social/chat/UI help/text/color) | eTextID:U32, acVoice:Str, acSoundEff:Str, acString:Str |
| Client | TextData2 | 1693 | 4 | out of scope (social/chat/UI help/text/color) | eTextID:U32, acVoice:Str, acSoundEff:Str, acString:Str |
| Client | TextData3 | 559 | 4 | out of scope (social/chat/UI help/text/color) | eTextID:U32, acVoice:Str, acSoundEff:Str, acString:Str |
| Client | WorldMapAvatarInfo | 41 | 4 | out of scope (social/chat/UI help/text/color) | MapName:Str, LocalX:U32, LocalY:U32, NormalDn:U8 |
| Client | WPConfig | 10 | 14 | out of scope (social/chat/UI help/text/color) | ID:Str, MapName:Str, GameMode:I16, WPSecret:Str, PremUse:U16, PremHide:I16, ZoneLink:Str, CanMount:I16, FlyMode:U16, ServerLink:U16, SZoneConnect:Str, Time:U32, MapRandom:U16, Voice:Str |
| Server | AnnounceData | 14 | 3 | out of scope (social/chat/UI help/text/color) | Type:U32, Message:Str, Value:U32 |
| Server | BadNameFilter | 1175 | 2 | out of scope (social/chat/UI help/text/color) | BadName:Str, Type:U32 |
| Server | ChatColor | 22 | 4 | out of scope (social/chat/UI help/text/color) | ChatColorID:U8, ColorR:U8, ColorG:U8, ColorB:U8 |
| Server | ClassName | 28 | 4 | out of scope (social/chat/UI help/text/color) | ClassID:U8, acPrefix:Str, acEngName:Str, acLocalName:Str |
| Server | ColorInfo | 52 | 4 | out of scope (social/chat/UI help/text/color) | eColorID:U32, ColorR:U8, ColorG:U8, ColorB:U8 |
| Server | ErrorCodeTable | 709 | 2 | out of scope (social/chat/UI help/text/color) | ErrorCode:U32, ErrorMessageIndex:Str |
| Server | MsgWorldManager | 3 | 1 | out of scope (social/chat/UI help/text/color) | Desc:Str |
| Server | RaceNameInfo | 4 | 4 | out of scope (social/chat/UI help/text/color) | RaceID:U8, acPrefix:Str, acEngName:Str, acLocalName:Str |


### 8.11 Character-creation UI tables

Reason: Character creation and starting equipment are UI-005/UI-006 work, not a GAME-005..011 consumer.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | ChrCreateEquip | 12 | 8 | out of scope (character creation UI) | ChrClass:U32, IsMale:U8, Equ_RightHand:Str, Equ_LeftHand:Str, Equ_Shoes:Str, Equ_Head:Str, Equ_Leg:Str, Equ_Body:Str |
| Server | JobEquipInfo | 5 | 8 | out of scope (character creation UI) | ChrClass:U32, Equ_RightHand:Str, Equ_LeftHand:Str, Equ_Shoes:Str, Equ_Head:Str, Equ_Leg:Str, Equ_Body:Str, Equ_ETC:Str |


### 8.12 Server AI and mob-condition tables

Reason: Server AI execution is explicitly out of GAME-011's offline scope; the AI scripts are read as data only.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | MobConditionView | 11 | 4 | out of scope (server AI/condition) | MobInx:Str, AniType:U32, AniLv:U8, EventCode:U32 |
| Server | MobAutoAction | 4 | 8 | out of scope (server AI/condition) | MobInx:Str, Attack:U32, Target:U32, ActionType:U32, StateInx:Str, Strength:U8, EffectRate:U16, Range:U16 |
| Server | MobConditionServer | 6 | 5 | out of scope (server AI/condition) | MobInx:Str, AniLv:U8, MC_Type:U32, MC_ValueMin:U32, MC_ValueMax:U32 |
| Server | MobConditionView | 11 | 4 | out of scope (server AI/condition) | MobInx:Str, AniType:U32, AniLv:U8, EventCode:U32 |


### 8.13 Miscellaneous single-value configuration

Reason: The table is a grab-bag of event and vote constants with no named GAME-005..011 consumer.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | SingleData | 41 | 2 | out of scope (misc single-value config) | SingleDataIDX:Str, SingleDataValue:U16 |
| Server | SingleData | 41 | 2 | out of scope (misc single-value config) | SingleDataIDX:Str, SingleDataValue:U16 |


### 8.14 Minimap, loading and world-map UI columns

Reason: Minimap, loading-screen and world-map presentation is UI-001/UI-003 work, not a gameplay consumer.

| Root | Table | Rows | Cols | State | Columns |
|---|---|---:|---:|---|---|
| Client | MapViewInfo | 138 | 16 | out of scope (minimap/loading/world map UI; UI-001/UI-003) | ID:U16, MiniMapScale:F32, Enlargement:U8, KingdomMap:U8, MinimapView:U8, WorldMapView:U8, Loading:Str, LoadLocation:U8, StartX:U16, StartY:U16, EndX:U16, EndY:U16, WeatherEffect:Str, ZoomMax:U16, MiniMapSort:U8, MWP_IsMove:U32 |




## 9. Coverage check

| Check | Value |
|---|---:|
| Client inventory tables | 253 |
| Server inventory tables | 218 |
| Shadowed client tables added | 1 |
| Table instances | 472 |
| Columns in the inventory plus shadow | 4498 |
| Appendix rows (partial tables split by column group) | 481 |
| Columns covered by the appendix | 4498 |
| Table instances with a consumer or partial consumer | 108 |
| Table instances with no consumer (missing + parsed) | 68 |
| Table instances out of scope | 296 |

Every table instance appears exactly once in the state map. Every inventory
field is assigned to exactly one consumed, missing, parsed-only or out-of-scope
group; the script asserts that the group column counts sum to the inventory
column count and that partial groups complement their consumed group.

## 10. Follow-up tasks

- `SHN-002` authored placement areas and waypoints. Consumers: `GAME-006`,
  `GAME-007`, `GAME-011`.
- `SHN-003` NPC, mob view and dialog data. Consumers: `GAME-007`, `GAME-009`.
- `SHN-004` item and equipment data. Consumer: `GAME-010`.
- `SHN-005` skill and combat data. Consumer: `GAME-009`.
- `SHN-006` server drop, reward and regen rules. Consumers: `GAME-010`,
  `GAME-011`.

`GAME-008` remains the quest consumer; `QuestData`, `QuestDialog`,
`QuestScript` and `QuestSpecies` are named there and in `SHN-003` where the
dialog data overlaps. No second quest task is written.

## 11. Acceptance

- Every SHN table is listed with its root, row count, column count and
  consumer state.
- Every inventory column is listed exactly once across the consumed, missing,
  parsed-only and out-of-scope groups.
- The follow-up task files `SHN-002` to `SHN-006` exist in
  `docs/tasks/game/ToDo/`.
- No Rust or parser source was changed. The audit found no measured parser
  defect; the `QuestData` inventory failure and the type-26 text pools are
  documented limitations, not new defects.

