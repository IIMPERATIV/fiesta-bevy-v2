# SHN format

Stand: 2026-11-27

Format reference: `https://github.com/skeleten/SHN-Editor` (MIT,
`src/SHNDecryptor/Classes/SHNFile.cs`), used the same way the Gamebryo 2.6
sources are used for NIF layouts. Verified against the real tables in
`COMPACT\Client\ressystem`. `Fusion Data Editor 21.0.0`
(`SHN EDITOR\Fusion Data Editor.exe`) renders the same data.

Implemented as `crates/fiesta-shn` since `D0061`, with `tools/shndump` as
CLI. Full `COMPACT` sweep: **475 / 479 files (99.2%)**, 357 unique tables,
229,986 rows, 3,219 columns.

## Layout

| Offset | Type | Meaning |
|---|---|---|
| `0x00` | 32 bytes | crypt header, unused for decoding (`3B 02 00 00 32 30 30 35 ...`) |
| `0x20` | `u32` LE | total length `V` |
| `0x24` | `V - 0x24` bytes | encrypted payload = `file[0x24..V]` |

Decrypt the payload in place, iterating backwards. Every intermediate value
is a byte:

```
num = len & 0xFF
for i = len-1 downto 0:
    data[i] ^= num
    k  = (i & 0xFF) & 0x0F
    k  = (k + 0x55) & 0xFF
    k ^= ((i & 0xFF) * 11) & 0xFF
    k ^= num
    k ^= 0xAA
    num = k
```

The earlier single-byte XOR sweep found nothing because this is a rolling
key derived from the index, not a constant.

Decrypted stream:

```
u32 header
u32 record_count
u32 record_length
u32 column_count
column_count * [ 48-byte name (NUL padded), u32 type, i32 length ]
record_count * [ u16 row marker, values in column order ]
```

`2 + sum(lengths) == record_length` is the sanity check. The row marker is
the row's byte length; values are read by type, not by that marker.

| Type | Rust type | Type | Rust type |
|---|---|---|---|
| 1, 12, 16 | `u8` | 20 | `i8` |
| 2 | `u16` | 13, 21 | `i16` |
| 3, 11, 18, 27, **10** | `u32` | 22 | `i32` |
| 5 | `f32` | 9, 24, **26** | fixed string of `length` bytes |
| **29** | `u64` (8 bytes) | | |

Types 10 and 29 are not in `SHNFile.cs` but occur in the shipped tables:
`ItemMerchantInfo.shn` has `Map` (10, 4 bytes), `AuctionCost.shn`,
`ItemActionCondition.shn` and `ItemActionEffect.shn` have 8-byte fields
(29). Type 26 is read as a fixed `length`-byte field cut at the first NUL,
not as an unbounded C string. That keeps the row offsets exact: the row
arithmetic `2 + sum(lengths)` held for all 475 parsed tables.

Ten tables (`KingdomQuestDesc`, `MIDDesc`, `NpcDialogData`, ...) keep a large
raw text pool after the typed rows; the reader stores it in `ShnTable::tail`
instead of rejecting the file.

Four files are deliberate outliers (`D0061`): three `QuestData.shn` copies
use a different container layout, and `AuctionCost.shn` declares 38 records
of 11 bytes but only carries 114 bytes of row data.

Fixed strings are cut at the first NUL. Text columns use the release's
codepage, so `Name` in HK 2008 is not UTF-8. `ShnEncoding` supports CP949
(the 2016 client, default), Big5 (HK 2008), UTF-8 and Latin-1 through
`encoding_rs` (`D0062`). `InxName`, `FileName` and column names are ASCII.

## Inventory

`COMPACT\Client\ressystem`: 256 SHN, 43.8 MB. `COMPACT\Server\9Data`:
220 SHN. Of the same-name tables 103 are byte-identical between client and
server, 12 differ, 105 are server-only. Keep the client copy as authoritative
for view data, the server copy for gameplay values.

| Table | Rows | Cols | Why it matters |
|---|---:|---:|---|
| `MobInfo.shn` | 2878 | 15 | `ID, InxName, Name, Level, MaxHP, WalkSpeed, RunSpeed, IsNPC, Size, WeaponType, ArmorType, GradeType, Type, IsPlayerSide, AbsoluteSize` |
| `MobViewInfo.shn` | 2878 | 17 | `FileName`, `Texture`, `MobPortrait`, `NpcViewIndex`, `BoundingBox`, `ChrMarkSize`, `Group*` |
| `NPCViewInfo.shn` | 565 | 29 | equipment slots + `Class, Gender, FaceShape, HairType, HairColor, BaseActionCode, PeriodActionCode` |
| `HairInfo.shn` | 70 | 30 | real hair part names (`acModelName_Front/Bottom/Top/Acc*`) and textures |
| `FaceInfo.shn` | 48 | 27 | per-class face model/texture indices |
| `ClassName.shn` | 28 | 4 | `ClassID, acPrefix, acEngName`; `Fig` explains the `Fig-m_` KF prefix |
| `ChrBasicEquip.shn` | 6 | 3 | `ChrClass` 0-3 → `MSetNo`/`FSetNo` 200, 4-5 → 1. Default outfit when nothing is equipped: Fighter/Cleric/Mage/Archer → `set200.nif`, Joker/Sentinel → `set001.nif`. These are the NIFs the class KFMs point at |
| `ActionViewInfo.shn` | 105 | 10 | action tokens, `nEventCode`, `LinkActionIndex`, `IsDance`. The `nEventCode` values belong to the same family as the KFM event codes (e.g. 801000 sit / 801100 stand in SHN, 101010 stand / 201020 walk / 805009 dance in `Fighter-m.kfm`), `nAfterCode` 801700 follows sit, `LinkActionIndex` links stand back to sit. The controller consumes the KFM side since `D0060`; full SHN wiring is M2.12 |
| `MapInfo.shn` | 138 | 10 | `MapFolderName`, `RegenX/Y`, `Sight`, `InSide` |
| `TownPortal.shn` | 8 | 6 | `MapName`, `X`, `Y`, `MinLevel` |
| `MapLinkPoint.shn` | 16851 | 4 | from/to/weight graph, useful for click-to-move |
| `Riding.shn` | 2 | 24 | mounts, `RunSpeed`, `BodyType`, `Shape` |

`MobInfo.shn` authored values: `WalkSpeed` 20-50, `RunSpeed` 95-115,
`Size` 1000, `AbsoluteSize` 200. These are a better source for world scale
and movement than the visually tuned `D0048`-`D0051` constants.

## The model mapping is two steps

`MobInfo.InxName` is the `reschar` folder name, but the model key is
`MobViewInfo.FileName`. In 2388 of 2878 rows `FileName != InxName` (NPC
variants sharing one model, e.g. `EldArcGuard02 -> EldArcGuard01`,
`HednisFigGuard01 -> HednisFighterMan`). 2875/2878 `FileName` values have a
`reschar` folder, 2632 have an eponymous NIF. The rest resolve to a
different NIF inside that folder:

| `FileName` | actual NIF |
|---|---|
| `Phino` | `Pino.nif` |
| `PhinoFlie` | `Pinoplee.nif` |
| `KingMushRoom` | `Mushroom.nif` |
| `EldArcGuard01` | `EldArcGuard.nif` |
| `RouTownChiefRoumenus` | `RouTownChiefRoumunus.nif` |
| `MapLinkGate` | `MapLinkGate3.nif` |
| `ArchMageBook` | `ArkMageBook.nif` |

So the generic loader takes `MobViewInfo.FileName`, then the folder's real
NIF (or the KFM's NIF reference). String equality on the mob name is wrong.
`MaraBite` has no folder at all.

`set200.nif` / `set001.nif` live inside the class folders, not at the
`reschar` root. `Archer-f` has `SET001.nif` and `set200.nif`, so resolve
those case-insensitively.

## Archive

`Legacy\HK 2008\Server\_CONF\Shine\MobInfo.shn` uses the same layout: 1389
rows, 14 columns (no `AbsoluteSize`), header `0xcdcdcdcd`. The same decoder
works. HK 2008 Client NIF versions: 3140 x `20.0.0.4`, 218 x `10.2.0.0`,
8 x `10.1.0.0`, the same mix as COMPACT (9045 / 185 / 7). The archive is a
smaller snapshot, not a different format. Its `Name` column is Big5, not
CP949: reading the HK file as CP949 produces 618 replacement characters,
while Big5 yields 3,113 Han code points and the correct name for Slime.

## What M5 still needs (M5.4, M5.5)

- **M5.4**: the units of the authored values. `MobInfo.AbsoluteSize = 200`,
  `Size = 1000`, `WalkSpeed = 30`, `RunSpeed = 104` and `MapInfo.Sight =
  1600` do not map directly onto `UNITS_PER_METRE = 45.5` or `WALK_SPEED =
  170`. The constants in `M4.3` stay untouched until an original size
  reference settles this. `--shn-spawn` already uses `MapInfo.RegenX/Y`
  opt-in (Rou: 5323/4501 becomes Bevy 5323/-4501).
- **M5.5**: wire `MobViewInfo.FileName`, `NPCViewInfo`, `HairInfo`,
  `FaceInfo`, `ActionViewInfo` and `MapLinkPoint` into M2, M4 and M6.
- The four outlier files, if their data is ever needed.
