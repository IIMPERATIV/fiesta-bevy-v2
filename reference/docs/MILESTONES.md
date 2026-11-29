# Milestones

As of: 2026-11-29

The compact roadmap lives in `README.md`. This is the working copy with acceptance criteria, evidence and dependencies. There are **12 milestones and 64 slices**, grouped into Core, Maps, Characters/Mobs/NPCs, System, UI and Audio. The sections below follow the IDs; the area assignment is in the overview. IDs are identical in both files so a finding in one slice does not get renamed in another file.

Legend:

- ✅ done, 🚧 started, 🔒 blocked by external input, ⬜ open
- Evidence points to `docs/DECISIONS.md` (D0001 ff.), `docs/*.md`, screenshots and CLI reports
- A slice counts as done only when the acceptance column is met. "Sort of runs" is not enough.
- **D0088 applies to every slice that loads NIFs (M2-M11):** every block of a loaded NIF is `Rendered`, `Evaluated` or `Documented` (with a reason); no block is silently discarded. Exception: **authored hidden elements** (`NiAVObject.flags & 0x0001`, constantly hidden `NiVisController`/`NiBoolData`) are not rendered - that follows the data link (D0020/D0077), it does not discard a block.

## Overview

| Area | M | Goal | Slices | State |
|---|---|---|---:|---|
| Core | M0 | Asset reader is standing | 3 | ✅ done |
| Core | M1 | Static rendering | 2 | ✅ done |
| Characters, Mobs & NPCs | M2 | `reschar` actors | 14 | 🚧 Fighter partly |
| Maps | M3 | Map world | 9 | ✅ engine, 🚧 porting |
| Characters, Mobs & NPCs | M4 | Player and camera | 6 | 🚧 core done |
| System | M5 | SHN data | 5 | 🚧 format decoded |
| System | M6 | Combat loop | 5 | ⬜ open |
| System | M7 | Inventory and equipment | 4 | ⬜ open |
| System | M10 | Leveling and progression | 4 | ⬜ open |
| System | M11 | Server logic | 4 | ⬜ open |
| Audio | M8 | Audio | 3 | ✅ done |
| UI | M9 | UI, HUD, post-processing | 5 | 🚧 menu scenes |

## M0 Asset reader

Goal: read the original files at all and measure the corpus.

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| M0.1 | NIF header and block table across all roots | `nifdump --sweep` runs over the whole client, 9,241 NIFs covered | ✅ D0001 ff. |
| M0.2 | Block bodies | 9,214 / 9,236 bodies parse (99.76%), 7 unsupported and 15 broken sorted into `docs/MISSING.md` | ✅ `nifdump --sweep-blocks` |
| M0.3 | Version gating | 20.0.0.4 with `legacy=false`, 10.2 / 10.1 with `legacy=true`, particle fields from 10.3.0.5 / 20.0.0.2 / 10.3.0.2 | ✅ D0042 |

Dependencies: none.

## M1 Static rendering

Goal: one NIF becomes a visible textured mesh in Bevy.

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| M1.1 | Mesh and texture | DDS loads, triangle and strip data produce a visible mesh | ✅ D0010 |
| M1.2 | Materials | Samplers from `TexDesc.clamp_mode`, own DXT1 alpha decoder, ONE/ONE additive, `base_texture=-1` fallback, `ExtendedMaterial` for UV1, inherited `vertex_mode`, vertex colors sRGB to linear | ✅ D0015, D0019-D0022 |

Dependencies: M0.

## M2 `reschar` actors

Goal: **any** `reschar` model is bound and animated correctly. A halfway rendered Fighter does not meet the milestone. Corpus and categories: `docs/M2_RESEARCH.md`. Decision: finish Fighter first, then breadth (D0053).

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| M2.1 | Data bind in the preview | Preview and map props use `bone_world * NiSkinData.bone_transform`, legacy path removed, animations stay stable | ✅ D0039 / D0056 |
| M2.2 | KFM parser and set loader | `parse_kfm` reads 2.0.0.0b and 1.2.4b, 964/964 KFM with 8,290 animations; `--kfm --event-code` picks the KF, `--kf` stays an override | ✅ D0059 |
| M2.3 | Hair attachments | `--hair` takes a `HairInfo` selector (ID, `IndexName`, `HairName`), resolves class/gender and the `_S_` prefix, attaches Front/Bottom/Top/Acc to `Bip01 Head`; `HairColorInfo` dyes through the detail slot (`C`/`V` in the browser) | ✅ D0064, D0075 |
| M2.13 | Face/head slot | `FaceInfo` `FM` 0-2 picks the plate or `Face001/002.nif`, `FT` the texture; the `EyeShape` lid follows the `NiVisController` track (D0077), stand KFs without a track use the authored blink fallback | ✅ D0067, D0074, D0077 |
| M2.4 | Head orientation | Front/profile reference matched: `FaceLink`/`HairLink` from `set200.nif` as `worlds[bone] * link_local`, no flip, lift or calibration; embedded set textures bound by file name | ✅ D0067 |
| M2.5 | Fighter in M4 | Real `Fighter-m` replaces the capsule, `CHARACTER_SCALE` 1.66 | 🚧 implemented and verified headless (D0088, Spec Rev. 3, `screenshots/m4/`), visual sign-off open |
| M2.6 | Generic actor loader | `--actor Name` resolves folder/NIF/KFM via `MobViewInfo.FileName`, including `Phino -> Pino.nif`; start clip prefers idle/stand; camera frames the skinned bounds | ✅ D0065 |
| M2.14 | Skin/orientation outliers | `MushRoom.nif` yields NaN bounds, `HungryWolf.nif` renders rotated 180 degrees (master `Dummy01`); cause still open | 🚧 D0065 |
| M2.7 | Effects | `NiBillboardNode` (camera-facing, alpha), `NiAlphaController` (material alpha via `MapAnimations.alphas`) and the particle pipeline (`particles.rs`: box emitter, gravity, grow/fade, colour) run generically; `NiFlipController`, `NiMultiTargetTransformController`, `NiPathInterpolator`, mesh emitter/drag/collider/spawn rate open | 🚧 D0071, D0082, D0086 |
| M2.8 | LOD selection | Only the shape group active in `NiBoneLODController` is rendered; no duplicate parts | ✅ D0056 |
| M2.9 | Material fidelity | `NiAlphaProperty` decides add / blend / `Mask(threshold)` / opaque, preview and attachments use backface culling; clean NifSkope comparison | ✅ D0057 |
| M2.10 | Set NIFs | `NiCamera` parsed as a no-op, variable root trailer (`num_roots` plus refs); all 13 standard outfit sets load, sweep at 99.76% | ✅ D0058 |
| M2.11 | KFM transitions and combos | `AnimationController` evaluates the NxN transition matrix (`kind=5` hard cut, otherwise blend over `duration`), plays `--combo` chains, fires text-key successors and returns to stand | ✅ D0060 |
| M2.12 | ActionViewInfo and text-key semantics | 105 actions bound to the controller (`--action sit`), `nAfterCode` as hold loop, text-key priority queue > hold > text key > stand; `*Keep*` -> `*Stand*` and knockback chains verified | ✅ D0063 |

Dependencies: M1, M2.5 also M4.3, M2.3 also M5.1.

## M3 Map world

Goal: render and port SHMD maps with terrain, props, lighting and collision. Engine work and content porting are separate so an open map screenshot does not block the parser.

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| M3.1 | SHMD/INI/HTD + manifest | `mapreport <name>` exits 0 with a `collision:` line, local client root ahead of `--client` | ✅ D0025, D0026, D0043 |
| M3.2 | Terrain bake | Bake follows the aspect, Rou rotated 180 degrees, normals `dx cross dy`, layers and `height_at_below` | ✅ D0030, D0031, D0046, D0048 |
| M3.3 | Props | SHMD placements, shared cache, node hierarchy, `APP_CULLED` skipped | ✅ D0017 |
| M3.4 | Textures, light, sky | Embedded `NiPixelData`, DXT1/3/5, samplers, alpha, warm sun, exponential fog, domes centred | ✅ D0010, D0015, D0020-D0022, D0029-D0031 |
| M3.5 | Map animation | Morph, UV transform, node transform including XYZ and translation tracks, skinned props via `bone_world * NiSkinData.bone_transform` | ✅ D0023, D0024, D0032, D0039 |
| M3.6 | Collision | SHBD is authoritative where it blocks, `NiCollisionData` volumes on walkable bits, AABB only as fallback, sky/water/ground excluded | ✅ D0043, D0045, D0047 |
| M3.7 | Walkable ground | Baked height grid from ground-object triangles with a layer ceiling; stairs, bridges and plateaus walkable | ✅ D0046, D0048 |
| M3.8 | Porting | 149 SHMDs: 2 finished (Eld, Rou), 2 started (Adl, Urg), 145 open; Bera is the next clean test, 18 maps carry 10.1 remains | 🚧 `docs/MAP_STATUS.md` |
| M3.9 | Visual polish | Adl sky and town/field layer split, foliage mask edges, water glow and decal UV2, full shader map composition | ⬜ `docs/QUIRKS.md` |

Dependencies: M0, M1. M3.6 and M3.7 feed into M4.2.

Note: the particle blockers `MaraFire.nif` and `WoodHeap1.nif` are fixed with D0042 and unlocked 33 maps. The old `docs/MAP_STATUS.md` is from 2026-11-25 and still lists them as open.

## M4 Player and camera

Goal: a controllable player moves through the world with correct collision.

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| M4.1 | Capsule, orbit, jump | Camera-relative WASD, right mouse orbits, wheel zooms, real vertical velocity with landing on `height_at` | ✅ D0044 |
| M4.2 | Collision in the controller | Player stops at SHBD and volume obstacles, ground from `max(HTD, NIF)` with a layer ceiling | ✅ D0043, D0046-D0048 |
| M4.3 | Size system | 1 m = 45.5 units, player 77 units tall / 16 radius, visual = collision, transform at the foot point with `foot gap = 0`, `WALK_SPEED` 170 | ✅ D0048-D0051; calibration followed in M5.4 |
| M4.4 | Real actor | `Fighter-m` instead of the magenta capsule, with M2.1 and `CHARACTER_SCALE` 1.66 | 🚧 implemented and verified headless (D0088, Spec Rev. 3, `screenshots/m4/`), visual sign-off open |
| M4.5 | Click-to-move | Left click moves to the target, `MapLinkPoint.shn` with 16,851 edges as a graph | ⬜ D0054 |
| M4.6 | Interiors | Per-part or per-triangle collision so doors stay open where SHBD is walkable | ⬜ |

Dependencies: M3.6, M3.7. M4.4 also M2.

## M5 SHN data

Goal: typed tables instead of hardcoded values. The format is decoded, the implementation is in place. Full layout: `docs/SHN_FORMAT.md`.

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| M5.1 | Reader | `fiesta-shn`: 32-byte header, length field, rolling XOR, typed columns and rows. 473 tables parsed, 4 documented outliers, 229,986 rows, 3,219 columns | ✅ D0061 |
| M5.2 | Codepage | `ShnEncoding` CP949/Big5/Utf8/Latin1 via `encoding_rs`; COMPACT 0 replacement characters, HK 2008 3,113 Han characters with Big5 | ✅ D0062 |
| M5.3 | Table registry | `ShnRegistry` over client `ressystem` and server `9Data/Shine`, `ShnGameData` loads 15 tables at startup | ✅ D0061 |
| M5.4 | Calibration | Authored values (`AbsoluteSize`, `WalkSpeed`, `RunSpeed`, `Sight`, `RegenX/Y`) are available typed; `--shn-spawn` uses `MapInfo` opt-in. Units of the size/speed values are still unverified | 🚧 D0061, `crates/fiesta-shn/src/values.rs` |
| M5.5 | Wiring | Tables feed M2.3 attachments, M4.5 navigation and M6.3 damage values | ⬜ |

Dependencies: none. M5.1 was the only real blocker for the rest.

## M6 Combat loop

Goal: an enemy is selected, attacked and reacts.

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| M6.1 | Targeting | Left click on a `NiCollisionData` volume selects a `reschar` object from `MobInfo` | ⬜ |
| M6.2 | Combos | Attack chains from KFM and `ActionViewInfo` (`nEventCode`, `LinkActionIndex`) | ⬜ depends on M2.2 |
| M6.3 | Damage | HP, level, `WeaponType`, `ArmorType` and `GradeType` from `MobInfo`, hit and death visible | ⬜ depends on M5.1 |
| M6.4 | Skill VFX | `reseffect` particles and the `ActionViewInfo` link | ⬜ |
| M6.5 | Reactions | Knockback, damage, critical and death run as KF states (743 / 435 / 371 / 500 files in the corpus) | ⬜ |

Dependencies: M2, M4, M5.

## M7 Inventory and equipment

Goal: items exist as data and as visible models on the character.

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| M7.1 | Item tables | `ItemInfo` (5.7 MB) and `ItemViewInfo` (9.6 MB) typed | ⬜ |
| M7.2 | Slots | `Equ_RightHand` through `Equ_AccWeast` from `NPCViewInfo` bound on the actor | ⬜ depends on M2.3 |
| M7.3 | Models | `resitem` weapons and armour load and follow the bones | ⬜ |
| M7.4 | Icons | Item icons from `resmenu` in the HUD, coupled to M9.1 | ⬜ |

Dependencies: M2.3, M5.1, M9.1 for M7.4.

## M8 Audio

Goal: the original sounds play in the offline client.

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| M8.1 | Containers | `ressound` (3,433 files) and Miles containers read, codecs identified | ✅ `2f436e7`, `crates/fiesta-audio`, `tools/sounddump` |
| M8.2 | Ambience | `AmbienceSound` SHN (95 files in `ressystem`) supplies the map soundtrack | ✅ `56a6f11` |
| M8.3 | SFX | Character and UI sounds hooked to actions from M6 and M9 | ✅ `56a6f11` |

Dependencies: M5.1 for M8.2.

## M9 UI, HUD and post-processing

Goal: interface and effects that do not fall into the asset loader.

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| M9.1 | HUD | `resmenu` (4,045 files), fonts and menus rendered | ✅ D0079-D0087: menu scene pipeline, launcher, `AppMode` flow, UI NIF placement and class-model KFM. 274/274 NIF blocks, 26/26 KFM, 44 tests green. U1/C1 deliberately left open |
| M9.2 | Combat text | `resctrl` damage, miss and crit sprites positioned over the target | ⬜ `docs/CLIENT_LAYOUT.md` |
| M9.3 | Post | Own enhanced-rendering pass for SSAO, bloom, exposure and TAA; deliberately deferred because it is not in the original | ⬜ |
| M9.4 | Scene flow | `account -> charselect -> charcreate` via `AppMode` states, UI NIFs as screen-space overlays with hit regions, class-model KFM from `CharSelectAni`/`CharCreateAni` | ⬜ depends on M9.1 |
| M9.5 | UI canvas match (U1) | Match panel positions against the original client, D0087 | 🚧 deliberately open, see C1 |

Dependencies: M1 and M6 for M9.2. M9.4 builds on M9.1. M9.5 points to C1.

## M10 Leveling and progression

Goal: XP, level, attributes and skills follow the original tables.

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| M10.1 | XP and level curve | `MobInfo.Level` and `BasicInfo*` supply XP requirement and level limits, a mob grants the tabulated XP | ⬜ |
| M10.2 | Attributes | Stats, attribute points and regeneration from SHN, visible on the character | ⬜ |
| M10.3 | Skill unlocks | `ActiveSkill` / `ActiveSkillGroup` unlock skills by level, KFM combo is selected | ⬜ depends on M2.2 |
| M10.4 | Class paths | `ClassName` and `ChrBasicEquip` supply promotion and starting equipment | ⬜ |

Dependencies: M5.1, M2.2 for M10.3.

## M11 Server logic

Goal: server-side rules run locally offline so the world behaves like the original. Main source is `Server\9Data` with 220 SHN files.

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| M11.1 | Spawns | `MobCoordinate` and `MobSpecies` from `9Data` place mobs with level and respawn | ⬜ |
| M11.2 | Drops | Loot tables from `9Data` yield items on mob death | ⬜ depends on M6.3 / M7.1 |
| M11.3 | Quests | NPC interaction, quest flow and rewards from SHN | ⬜ depends on M5.1 |
| M11.4 | Economy | `ItemShop`, `Auction*` and price tables from `9Data` feed vendors and the auction house | ⬜ depends on M7.1 / M9.1 |

Dependencies: M5.1, M5.3, M6.3 and M7.1.

## Cross-cutting

Topics that do not fit an area but still need a decision. Stable IDs like the slices, so notes and specs can refer to them.

| ID | What | Acceptance | State / evidence |
|---|---|---|---|
| C1 | UI canvas match (U1) | Match the absolute canvas coordinates of the panels against the original client, then remove the last tweak | 🚧 D0087, linked from M9.5 |
| C2 | Foundation (F0) | Account for every corpus file and NIF block through `fiesta-core`, unify all sweeps into `fiestadump --sweep --all`, gate every slice on `tools/verify` | 🚧 `docs/PORT_ARCHITECTURE.md`, `docs/specs/F0.md` |

## Current focus

**Freeze (from 2026-11-29):** no M2/M4/M8/M9 slice may start until C2/F0 is green. C2 is a gate, not a feature.

1. **C2/F0** foundation: implement `Disposition`/`BlockAudit` for real, make SHMD/INI loud, unify the sweeps, add `tools/verify` and fix the doc contradictions. Spec: `docs/specs/F0.md`.
2. **M9.4** scene flow `account -> charselect -> charcreate`: UI NIFs as screen-space overlays with hit regions, class-model KFM playback from `CharSelectAni`/`CharCreateAni`, navigation buttons. Blocked by C2.
2. **M2.7** remaining particle/material controllers: `NiFlipController`, `NiMultiTargetTransformController`, `NiPathInterpolator`, mesh emitter, drag, collider, spawn rate.
3. **M2.5 / M4.4** implemented and verified headless (D0088); the visual sign-off of the moving actor is still open.
4. **M5.4** verify the units of the size/speed values.

Done: M2.1 (data bind, legacy removed), M2.2 (KFM parser), M2.3 (hair + hair colour), M2.4 (head orientation), M2.6 (generic actor), M2.8 (one LOD group), M2.9 (alpha property and backface culling), M2.10 (set NIFs), M2.11 (transitions, blending, combos, return to stand), M2.12 (ActionViewInfo), M2.13 (FaceInfo FM/FT, EyeShape blink), M3.1-M3.7 (map engine), M4.1-M4.3 (controller, collision, size), M4.4/M2.5 (real actor, D0088, visual sign-off open), M5.1-M5.3 (SHN reader, codepages, registry), M8.1-M8.3 (sound containers, ambience, SFX). Menu scene pipeline: launcher, LoginBackground with camera rig, particles, billboards, morph/UV/alpha, `AppMode` states (D0079-D0086).

Older backlog, superseded by the list above:

1. **M5.5** wire tables into attachments and navigation; **M5.4** verify units once an original size reference exists.
2. **M2.3** attachments from `NPCViewInfo` / `HairInfo` / `FaceInfo`.
3. **M2.6** generic loader via `MobViewInfo.FileName`.
4. **M4.4** real Fighter instead of the capsule, then breadth via `reschar`.

## Global acceptance

- `cargo test -q --workspace`: all tests green.
- `mapreport eld`, `rou`, `urg`, `adl`: exit 0, collision line present.
- `cargo run -p fiesta-game -- --map rou --lit --fog 1.5 --screenshot ...` with `--capture-frame 120 --exit-frame 130` produces a real frame.
- NIF preview with `--capture-frame 400 --exit-frame 420` produces the model, not just the clear colour (D0055).
- No name from old commit messages in tracked files; old commits stay untouched, no history rewrite.
