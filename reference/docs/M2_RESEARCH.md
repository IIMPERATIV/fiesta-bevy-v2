# M2 research: `reschar` as the actor corpus

Stand: 2026-11-26

`reschar` is everything Fiesta treats as a character, not just the player
classes. Survey root was the NA2016 client:

```
C:\Users\Fuchs\Downloads\Fiesta\Fiesta NA 2016\GitHub - NA2016 Base Client 1052022\reschar
```

That tree was removed when `COMPACT` was built on 2026-11-26. The canonical
root is now `C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Client\reschar`, and its
inventory is **identical** (18.897 files, 796 top-level folders, same
extension mix). All counts below still hold. See `docs/CLIENT_LAYOUT.md`.

## Inventory

| Extension | Count | Bytes |
|---|---:|---:|
| `.kf` | 8.833 | 259.114.371 |
| `.dds` | 5.459 | 542.799.832 |
| `.nif` | 3.738 | 650.253.007 |
| `.kfm` | 790 | 5.504.267 |
| `.tga` | 36 | 1.692 |
| `.h` / `.settings` / `.scc` / `.psd` / `.ifl` | 37 | 9.155.661 |
| `.shmd` / `.shbd` | 2 | 2.156.140 |

Total 18.897 files, 805 folders, ~1.47 GB. **No `.ini`, `.txt` or `.shn`
inside `reschar`.** Models and animations sit side by side without a
manifest.

One folder is one entity, named after the model, not after a category. 716 of
796 folders contain an eponymous main NIF (`Slime\Slime.nif`). The canonical
shape is **1 NIF + 1 KFM + at least 1 KF**: 751 of 796 folders, i.e. 94% of
the corpus. 761 have exactly 1 NIF.

Only 14 folders have >=100 files: the 12 player classes, `Common` (2.079
files, shared armour parts) and `MiniHouse`. The 12 classes alone are 8.991
files, 47.6% of the corpus. `Fighter-m` = 233 NIF, 322 KF, 288 DDS, 1 KFM.

## Categories

There are **no** `Mob_`, `NPC_`, `Pet` or `Portal` prefixes (0 hits each).
Classification comes from the folder name plus the SHN tables.

| Category | Pattern | ~Folders |
|---|---|---:|
| Player classes | `Fighter-m/f`, `Archer-*`, `Cleric-*`, `Mage-*`, `Joker-*`, `Sentinel-*` | 12 |
| Class variants / Job2 / costumes | `Hednis*`, `FElf*`, `Job2_*` | 24 |
| NPCs | `Adl*`, `Bera*`, `Eld*`, `Rou*`, `Uru*`; roles `Guard/Smith/Store/Soul/Skill/Item` | 86 |
| Map portal gates | `Gate_*`, `MapLinkGate`, `ID_LinkGate*`, `KQ_Gate1..6`, `T_Gate*`, `ArenaGate_*` | 36 |
| Mounts / vehicles / pets | `M_*`, `DeerSled`, `Pegasus`, `Unicorn`, `MineCar` | ~78 |
| Event / effect objects | `E_*`, `SD_*`, `SW_*`, `KQ_*`, `GT_*`, `ID_*` | ~51 |
| Books / stones / statues | `*Book*`, `*Stone/Statue/Obelisk/Crystal*` | 43 |
| Classic mobs | `Slime`, `Boar`, `Ape`, `Goblin`, `Yeti`, `Lich`, `Golem`, `Dragon`, `Bat` ... | ~500 |

## Animations

KF naming: `<Entity>_<Root>_<Action>.kf`. Root tokens `Bip01` (bipeds),
`Base`, `Main`, `Root`. Action tokens across all 8.833 files: `knockback`
743, `emotion` 730, `run` 637, `walk` 625, `skill` 619, `stand` 589, `die`
500, `attack` 446, `damage` 435, `critical` 371, `idle` 288, `ride` 111,
`sit` 96, `jump` 12.

**KFM is the animation set / combo format, parsed since D0059.** Plain-text
header `;Gamebryo KFM File Version 2.0.0.0b` plus length-prefixed NIF name,
master bone and a table of animations with Fiesta event codes.
`Fighter-m.kfm` is 436 KB with 212 KF references, 44,730 transitions and 83
text key pairs; `Slime.kfm` 4 KB with 16, `Gate_Town.kfm` 130 B with 1. Class
KFMs point at `set200.nif` (Joker / Sentinel: `set001.nif`) with root `Bip01`.
Combos found: `CobStd_One`, `Atk1_1/2/3TwoHandAxe`, `JumpRun_JumpStart`,
`KnockBackA2/B2/C2`, 32 dance emotes, ride/pet sequences.

`fiesta_nif::parse_kfm` reads 2.0.0.0b and 1.2.4b. Full `COMPACT\Client`
sweep: 964 KFM files, 8,290 animations, 0 failures (962 x 2.0.0.0b,
2 x 1.2.4b). Layout reference is niftools `kfm.xml`; three Fiesta deviations
(8-byte text key pairs, two-event intermediate anims, legacy `Name` field)
are documented in `D0059`.

The preview now loads `--kfm <file>` plus `--event-code <n>`; `--kf` remains
an override. `nifdump --kfm` lists animations and `--sweep-kfm` parses a whole
tree. Transitions are evaluated since `D0060`: `AnimationController` blends
according to `kind`/`duration`, plays combo queues, fires text-key successors
and returns to stand. **Still open (M2.12):** `ActionViewInfo` wiring and the
exact semantics of the remaining text-key codes.

## Body parse status on `reschar`

`nifdump --sweep-blocks` over the whole folder: 385.036 blocks,
**3719 / 3738 files parsed (99,49%)** at survey time. After `D0058` the whole
`COMPACT\Client` sweep is **9214 / 9236 (99,76%)**, 7 unsupported + 15 broken.

- Unsupported now: `NPTR_ISShader_v2` 3, `NiControllerManager` 1,
  `NiBlendFloatInterpolator` 1, `NiPSysBombModifier` 1, `NiSpotLight` 1.
  `NiCamera` is gone from this list: all 13 default-outfit sets
  (eight `set200.nif`, four `set001.nif`, `E_Snowman.nif`) parse fully.
- Broken: `ArchMageBook\ArkMageBook.nif`, two 8-byte snow files, plus the
  known 10.1 leftovers in `resmap`.

### The default outfit sets

`ChrBasicEquip.shn` maps `ChrClass` 0-3 to `MSetNo`/`FSetNo` 200 and 4-5 to
1, i.e. Fighter, Cleric, Mage, Archer wear `set200.nif` and Joker, Sentinel
wear `set001.nif` when nothing is equipped. Class folders of the first four
contain both files; Joker and Sentinel only have `set001.nif`. Each folder
has ~33 `set*.nif` variants. A class KFM points at this exact set file:
`Fighter-m.kfm` header names `set200.nif` and root `Bip01`, with 212 `.kf`
references.

`Fighter-m\set200.nif`: 1.158.383 bytes, 626 blocks, 25 block types,
163 `NiNode`, 56 `NiSkinInstance`/`NiSkinData`/`NiSkinPartition`, 36
`NiTriShape`, 12 `NiTriStrips`, 13 embedded `NiPixelData`/`NiSourceTexture`,
3 `NiCamera`, 4 `NiPointLight`, 1 `NiDirectionalLight`, 1
`NiBoneLODController`. It is a complete skinned outfit with its own preview
scene, not a bare body. Its trailer declares four roots: `0, 47, 53, 59`.

Example structures (`nifdump --parse`):

| Model | Category | Blocks | Notable |
|---|---|---:|---|
| `Fighter-m.nif` | class | 269 | 16 NiSkinData, 9 skinned parts, 32 bones, 2341 tris |
| `Slime.nif` | mob | 88 | 2 NiSkinData, 3 NiCollisionData, 2 embedded NiPixelData |
| `MaraSailor.nif` | humanoid NPC | 111 | 5 NiSkinInstance, 6 NiCollisionData |
| `Gate_Town.nif` | portal gate | 219 | **0 NiSkinData** (rigid), 14 NiTransformController, 2 NiParticleSystem, full NiPSys cluster |
| `M_HoppingDuck.nif` | mount | 1794 | 93 NiBillboardNode, 113 NiTransformController, 107 NiAlphaController, 4 NiParticleSystem |

## Known M2 defects

| Defect | Reference |
|---|---|
| Head / face orientation, basis alignment + 90 deg X "close but wrong" | `docs/BUGS.md:3-13` |
| Character preview still on the **old skeleton bind** | `docs/BUGS.md:41-43`, `DECISIONS.md:755-757` |
| KFM sets / `NiControllerManager` deliberately deferred | `QUIRKS.md:67`, `MILESTONES.md` M3 deferred |
| Real `Fighter-m` instead of the capsule, with `CHARACTER_SCALE` | `MILESTONES.md` M4 open |
| Attachments limited to `--head` / `--hair`, no equipment slots | `main.rs` `setup` / `add_attachment` |
| Particles, `NiAlphaController`, `NiBillboardNode`, `NiFlipController` | `docs/MISSING.md` |

## Code path

- Preview: `fn setup` (Startup), `fn animate` (Update), `build_skeleton` and
  `eval_kf` in `game/src/skin.rs`.
- **One path everywhere since D0056:** `build_skin_part(nif, geom,
  vertex_count)` uses `bone_world * NiSkinData.bone_transform` (D0039) for
  both the preview and `build_nif_parts`. The legacy skeleton-bind branch and
  the `NIF_DATA_BIND` A/B switch are gone. Skinned parts keep raw vertices
  (`apply_transform = geom.skin < 0`), because the stored constant already
  contains the geometry-to-root transform.
- `setup` reads `NiBoneLODController.shape_groups[controller.lod]` and renders
  only those shape refs. `Fighter-m.nif` has three groups of three shapes
  (1212 / 673 / 456 tris); drawing all nine at once produced doubled parts.
  Group 0 (`active=0`, refs `[212, 204, 220]`) is the high-detail one.
- `alpha_mode_for(nif, geom)` reads `NiAlphaProperty` and picks Add / Blend /
  `Mask(threshold/255)` / Opaque. Used by `setup`, `build_nif_parts` and
  `add_attachment`. `Fighter-m` has `flags=0x3AEC threshold=30`, so blending
  is off and the low-alpha texels of `Body.DDS` (DXT5, 5196 alpha-0 pixels)
  are discarded instead of drawn. Preview and attachments use
  `cull_mode: Some(Face::Back)` (`D0057`).
- Screenshots: `--capture-frame 400 --exit-frame 420` for NIF previews,
  ~120 for maps (`D0055`).

## SHN mapping

The merged `COMPACT\Client\ressystem` holds 256 SHN (43,8 MB),
`COMPACT\Server\9Data` another 220. The old `ressystem2015`/`ressystem2016`
split no longer exists. Format, type map and a full table inventory are in
`docs/SHN_FORMAT.md`; `Fusion Data Editor 21.0.0` renders the same data.

SHN payloads use a **rolling XOR key derived from the byte index**, not a
constant byte. That is why raw scans and a single-byte XOR sweep found no
column names. `github.com/skeleten/SHN-Editor` (MIT) documents the loop; a
`crates/fiesta-shn` now reads 475 of 479 tables across `COMPACT` (D0061).
Use `shndump --sweep <client>` or `shndump <file.shn>` instead of the Python
prototype. `ShnGameData` in the game loads 15 tables at startup.

`MobInfo.shn` (317.472 bytes, 2878 rows, 15 columns):

| ID | InxName | Name | Level | MaxHP | WalkSpeed | RunSpeed | IsNPC | Size | WeaponType | ArmorType | GradeType | Type | IsPlayerSide | AbsoluteSize |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|

**`InxName` is the `reschar` folder name, but `MobViewInfo.FileName` is the
model key.** In 2388 of 2878 rows the two differ (NPC variants share one
model, e.g. `EldArcGuard02 -> EldArcGuard01`). 2875/2878 `FileName` values
have a `reschar` folder, 2632 have an eponymous NIF. The rest resolve to a
different NIF inside the folder: `Phino` -> `Pino.nif`, `PhinoFlie` ->
`Pinoplee.nif`, `KingMushRoom` -> `Mushroom.nif`, `EldArcGuard01` ->
`EldArcGuard.nif`, `RouTownChiefRoumenus` -> `RouTownChiefRoumunus.nif`.
`MaraBite` has no folder at all. (D0053's `PhinoFile` was a misread of the
screenshot; the row is `PhinoFlie`.)

`NPCViewInfo.shn` (565 rows, 29 columns) carries the equipment slots
(`Equ_RightHand`, `Equ_Body`, `Equ_AccHead`, ...) plus `Class`, `Gender`,
`FaceShape`, `HairType`, `HairColor`, `BaseActionCode`. `HairInfo.shn` has
the real hair part model names, `FaceInfo.shn` the face indices.
`ClassName.shn` `acPrefix` = `Fig` explains the `Fig-m_` KF prefix;
`ChrBasicEquip.shn` `MSetNo`/`FSetNo` 200/1 explains the `set200.nif` /
`set001.nif` KFM targets. Those NIFs live inside the class folders.

Authored values: `Size` 1000, `AbsoluteSize` 200, `WalkSpeed` 20-50,
`RunSpeed` 95-115, `MapInfo.Sight` 1600. Much better than the guessed world
scale in `D0048`-`D0051`; recalibrate when `fiesta-shn` lands.

The wiki (https://fiesta-wiki.com/, 4908 mobs) has stats and quest links but
no model filenames, so SHN is the mapping source, not the wiki.

## Recommended order

Die Slice-IDs entsprechen `docs/MILESTONES.md` und dem README.

1. **M5.1, `fiesta-shn` reader** (D0054). Small, self-contained, and it feeds
   the Fighter directly: equipment slots, face/hair part names, class prefix,
   action codes and authored scale instead of guesses. See
   `docs/SHN_FORMAT.md`.
2. **M2.12, `ActionViewInfo` wiring and text-key semantics**. The N x N
   transition matrix is already played back (`D0060`), including 0.2 s and
   0.3 s blends, attack chains and return to stand.
3. **M2.3, attachments** from `NPCViewInfo` / `HairInfo` / `FaceInfo`.
4. **M4.4, real Fighter in the game scene** instead of the capsule.
5. **M2.7, effects** for gates and mounts: particles, billboards and alpha
   controllers. The `NiCamera` no-op parser is already done (`M2.10`, D0058),
   so the set NIFs are readable.
6. **M2.4, head orientation** last: `BUGS.md` explicitly says guessing without
   a reference is pointless.

Done: M2.1 (data-bind only, legacy removed), M2.2 (KFM parser and set
loader), M2.8 (single LOD group), M2.9 (alpha property and culling),
M2.10 (set-NIF parser) and M2.11 (transitions, blending, combos,
return to stand).
Then a generic folder loader over the 751 canonical "1 NIF + 1 KFM + KFs"
folders covers 94% of the corpus, including mobs, NPCs, gates and mounts.
Effect outliers (`Gate_Town`, `M_HoppingDuck`, `MiniHouse`) come last.

Caveat for that loader: resolve from `MobViewInfo.FileName`, then the
folder's real NIF or the KFM's NIF reference. String equality on the mob
name is wrong in 2388 of 2878 rows. Known extra mismatches: `MiniHoues`,
`GolblinMage`, `Guild_Windmil_A/B/C`, `M_FlyingLion01`, `WaterBridon`.
