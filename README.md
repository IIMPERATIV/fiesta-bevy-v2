<p align="center">
  <img src="assets/header.png" width="560" alt="Fiesta in Rust">
</p>

<h1 align="center">Fiesta Online in Rust</h1>

<p align="center">
  A clean-room Rust engine for <a href="#about">Fiesta Online</a>, built on <a href="https://bevyengine.org/">Bevy</a>.<br>
  It reads the original Gamebryo (<code>.nif</code>) assets and plays them offline.
</p>

<p align="center">
  <img alt="milestones" src="https://img.shields.io/badge/milestones-3%2F12-blueviolet">
  <img alt="slices" src="https://img.shields.io/badge/slices-31%2F64-green">
  <img alt="nif corpus" src="https://img.shields.io/badge/NIF%20bodies%20parsed-99.76%25-brightgreen">
  <img alt="maps" src="https://img.shields.io/badge/maps%20complete-2%2F149-yellow">
  <img alt="license" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue">
  <img alt="engine" src="https://img.shields.io/badge/engine-Bevy-orange">
</p>

> **Not a port and not a decompilation.** The game files stay the property of
> their owners and are not part of this repository. This project is a
> from-scratch reader and renderer for the original asset formats.

---

## About

Fiesta Online shipped on the Gamebryo engine. The client and its assets
(`.nif` meshes, `.shmd`/`.shbd` maps, `.shn` data tables) still exist, but
nothing plays them anymore. This project is a ground-up Rust reimplementation
that reads those original files directly and renders them in
[Bevy](https://bevyengine.org/)

**Principle:** use the authored data links in the assets for every transform
and reference, skin binds, attachment link nodes, embedded textures, SHBD
collision. No calibrated constants and no per-asset tweaks. Where no data
link exists, a fallback is marked as such instead of being hidden in a magic
number.

## Progress

<!-- BEGIN PROGRESS -->
Generated from `docs/MILESTONES.md` by `tools/sync_readme.py`. Do not edit by hand.

Status: ✅ done, 🚧 in progress, 🔒 blocked, ⬜ open.


### M0 Asset reader

| ID | Slice | State |
|---|---|---|
| M0.1 | NIF header and block table across all roots | ✅ |
| M0.2 | Block bodies | ✅ |
| M0.3 | Version gating | ✅ |

### M1 Static rendering

| ID | Slice | State |
|---|---|---|
| M1.1 | Mesh and texture | ✅ |
| M1.2 | Materials | ✅ |

### M2 `reschar` actors

| ID | Slice | State |
|---|---|---|
| M2.1 | Data bind in the preview | ✅ |
| M2.2 | KFM parser and set loader | ✅ |
| M2.3 | Hair attachments | ✅ |
| M2.13 | Face/head slot | ✅ |
| M2.4 | Head orientation | ✅ |
| M2.5 | Fighter in M4 | 🚧 |
| M2.6 | Generic actor loader | ✅ |
| M2.14 | Skin/orientation outliers | 🚧 |
| M2.7 | Effects | 🚧 |
| M2.8 | LOD selection | ✅ |
| M2.9 | Material fidelity | ✅ |
| M2.10 | Set NIFs | ✅ |
| M2.11 | KFM transitions and combos | ✅ |
| M2.12 | ActionViewInfo and text-key semantics | ✅ |

### M3 Map world

| ID | Slice | State |
|---|---|---|
| M3.1 | SHMD/INI/HTD + manifest | ✅ |
| M3.2 | Terrain bake | ✅ |
| M3.3 | Props | ✅ |
| M3.4 | Textures, light, sky | ✅ |
| M3.5 | Map animation | ✅ |
| M3.6 | Collision | ✅ |
| M3.7 | Walkable ground | ✅ |
| M3.8 | Porting | 🚧 |
| M3.9 | Visual polish | ⬜ |

### M4 Player and camera

| ID | Slice | State |
|---|---|---|
| M4.1 | Capsule, orbit, jump | ✅ |
| M4.2 | Collision in the controller | ✅ |
| M4.3 | Size system | ✅ |
| M4.4 | Real actor | 🚧 |
| M4.5 | Click-to-move | ⬜ |
| M4.6 | Interiors | ⬜ |

### M5 SHN data

| ID | Slice | State |
|---|---|---|
| M5.1 | Reader | ✅ |
| M5.2 | Codepage | ✅ |
| M5.3 | Table registry | ✅ |
| M5.4 | Calibration | 🚧 |
| M5.5 | Wiring | ⬜ |

### M6 Combat loop

| ID | Slice | State |
|---|---|---|
| M6.1 | Targeting | ⬜ |
| M6.2 | Combos | ⬜ |
| M6.3 | Damage | ⬜ |
| M6.4 | Skill VFX | ⬜ |
| M6.5 | Reactions | ⬜ |

### M7 Inventory and equipment

| ID | Slice | State |
|---|---|---|
| M7.1 | Item tables | ⬜ |
| M7.2 | Slots | ⬜ |
| M7.3 | Models | ⬜ |
| M7.4 | Icons | ⬜ |

### M8 Audio

| ID | Slice | State |
|---|---|---|
| M8.1 | Containers | ✅ |
| M8.2 | Ambience | 🚧 |
| M8.3 | SFX | 🚧 |

### M9 UI, HUD and post-processing

| ID | Slice | State |
|---|---|---|
| M9.1 | HUD | ✅ |
| M9.2 | Combat text | ⬜ |
| M9.3 | Post | ⬜ |
| M9.4 | Scene flow | ⬜ |
| M9.5 | UI canvas match (U1) | 🚧 |

### M10 Leveling and progression

| ID | Slice | State |
|---|---|---|
| M10.1 | XP and level curve | ⬜ |
| M10.2 | Attributes | ⬜ |
| M10.3 | Skill unlocks | ⬜ |
| M10.4 | Class paths | ⬜ |

### M11 Server logic

| ID | Slice | State |
|---|---|---|
| M11.1 | Spawns | ⬜ |
| M11.2 | Drops | ⬜ |
| M11.3 | Quests | ⬜ |
| M11.4 | Economy | ⬜ |

### Cross-cutting

| ID | Slice | State |
|---|---|---|
| C1 | UI canvas match (U1) | 🚧 |

65 entries: 31 done, 10 in progress, 0 blocked, 24 open
<!-- END PROGRESS -->

Twelve milestones, 64 slices plus one cross-cutting entry, each with a concrete acceptance test. Slices are
grouped by area. The IDs stay stable, so notes in the local work folder keep
pointing at the same piece of work. Detailed evidence lives there as well and
is not part of this repository.

### Core

The asset reader and the first renderer. Everything else builds on these two.

| ID | Slice | State |
|---|---|---|
| M0.1 | NIF header and block table across the corpus | ✅ |
| M0.2 | 9,214 / 9,236 bodies parse (99.76%) | ✅ |
| M0.3 | Version gating for 10.1 / 10.2 / 20 | ✅ |
| M1.1 | Static mesh with DDS texture in Bevy | ✅ |
| M1.2 | Samplers, DXT1 alpha, vertex colors, detail UV1 | ✅ |

### Maps

Loading, baking, collision and the long tail of porting the original worlds.

| ID | Slice | State |
|---|---|---|
| M3.1 | SHMD / INI / HTD, manifest, `mapreport` | ✅ |
| M3.2 | Terrain bake, layers, normals, rotation rules | ✅ |
| M3.3 | Props placement, shared cache, node hierarchy | ✅ |
| M3.4 | Textures, samplers, light, fog, sky | ✅ |
| M3.5 | Map animation: morph, UV, node, skinned props | ✅ |
| M3.6 | Collision: SHBD plus `NiCollisionData` volumes | ✅ |
| M3.7 | Walkable ground bake with layer ceiling | ✅ |
| M3.8 | Porting: 2 finished, 2 started, 145 open | 🚧 |
| M3.9 | Adl sky/layer, foliage edges, water, shader maps | ⬜ |

### Characters, Mobs & NPCs

Actor models, skeletons, animation sets, attachments and the player controller.

| ID | Slice | State |
|---|---|---|
| M2.1 | Data-bind skinning in the preview | ✅ |
| M2.8 | Single LOD group from `NiBoneLODController` | ✅ |
| M2.9 | `NiAlphaProperty` alpha mode and backface culling | ✅ |
| M2.10 | `NiCamera` parser and variable NIF root trailer | ✅ |
| M2.2 | KFM manifest parser and set loader | ✅ |
| M2.11 | KFM transitions, blending, combos, return to stand | ✅ |
| M2.12 | `ActionViewInfo` integration and text-key semantics | ✅ |
| M2.3 | Hair attachments from `HairInfo` | ✅ |
| M2.13 | `FaceInfo` face meshes (`FM`) and textures (`FT`) | ✅ |
| M2.4 | Head/face orientation on `Bip01 Head` | ✅ |
| M2.5 | Real `Fighter-m` in the game scene | 🚧 implemented and verified headless; visual sign-off open |
| M2.6 | Actor resolution via `MobViewInfo.FileName` | ✅ |
| M2.14 | Skin/orientation outliers (`MushRoom`, `HungryWolf`) | 🚧 |
| M2.7 | Gates and mounts: particles, billboards, alpha | 🚧 remaining controllers open |
| M4.1 | Capsule controller: WASD, orbit, jump | ✅ |
| M4.2 | Collision and ground height in the controller | ✅ |
| M4.3 | Size system: 1 m = 45.5 units, player 77 / 16 | ✅ |
| M4.4 | Real actor replaces the capsule | 🚧 implemented and verified headless; visual sign-off open |
| M4.5 | Click-to-move and `MapLinkPoint` path graph | ⬜ |
| M4.6 | House interiors and open doorways | ⬜ |

### System

Data tables, combat, inventory, progression and the server-side rules that an
offline client has to simulate locally.

| ID | Slice | State |
|---|---|---|
| M5.1 | SHN reader: header, rolling XOR, typed rows | ✅ |
| M5.2 | Codepage decoding (CP949 / Big5) | ✅ |
| M5.3 | Table registry, client and server `9Data` roots | ✅ |
| M5.4 | Scale and speed from authored SHN values | 🚧 values exposed, units open |
| M5.5 | Tables wired into M2, M4 and M6 | ⬜ |
| M6.1 | Target selection and action codes | ⬜ |
| M6.2 | Attack chains from KFM combos | ⬜ |
| M6.3 | Damage, HP and reaction states | ⬜ |
| M6.4 | Skill effects from `reseffect` | ⬜ |
| M6.5 | Knockback, death, loot hooks | ⬜ |
| M7.1 | `ItemInfo` / `ItemViewInfo` tables | ⬜ |
| M7.2 | Equipment slots on the actor | ⬜ |
| M7.3 | `resitem` weapon and armour models | ⬜ |
| M7.4 | Item icons and HUD binding | ⬜ |
| M10.1 | XP and level curve from `MobInfo` and `BasicInfo` | ⬜ |
| M10.2 | Stats, attribute and skill points | ⬜ |
| M10.3 | Skill unlocks from `ActiveSkill` and `ActiveSkillGroup` | ⬜ |
| M10.4 | Class promotion and `ClassName` paths | ⬜ |
| M11.1 | Spawn tables from server `9Data` | ⬜ |
| M11.2 | Drops and loot from server tables | ⬜ |
| M11.3 | Quests and NPC interactions | ⬜ |
| M11.4 | Shops, auction and economy tables | ⬜ |

### UI

HUD, menus, combat text and the deferred post-processing pass.

| ID | Slice | State |
|---|---|---|
| M9.1 | `resmenu` HUD and fonts | ✅ menu scene pipeline (launcher, `LoginBackground`, camera rig, particles, billboards, morph/UV/alpha, `AppMode` states) |
| M9.2 | `resctrl` floating combat text | ⬜ |
| M9.3 | SSAO, Bloom, Exposure and TAA pass | ⬜ |
| M9.4 | `account -> charselect -> charcreate` scene flow with UI NIFs and class KFM playback | ⬜ |
| M9.5 | UI canvas match (U1) | 🚧 deliberately open, see C1 |

### Audio

Original sound containers and map ambience.

| ID | Slice | State |
|---|---|---|
| M8.1 | `ressound` container and codecs | ✅ |
| M8.2 | Map ambience from `AmbienceSound` | 🚧 on `m8-audio`, not merged |
| M8.3 | Character and UI sound effects | 🚧 on `m8-audio`, not merged |

M8.1 is in `main`. M8.2 and M8.3 live on the pushed `m8-audio` branch (`5e6575d`) and are not merged yet.

### Current focus

The menu scene pipeline is standing: `--menu` opens a launcher over the
`LoginBackground.nif` intro (camera rail, particles, billboards, morph/UV/
alpha), with `AppMode` states and a loading screen. Map selection and the
character browser run in the same process. The real player actor is in place
(M2.5 / M4.4) and verified headless; visual sign-off is still open. Next is
the full `account -> charselect -> charcreate` flow, with UI NIFs as
screen-space overlays with hit regions and class KFM playback from
`CharSelectAni`/`CharCreateAni`. After that come the remaining
particle/material controllers. Audio containers are in `main`; map ambience
and SFX are on the pushed `m8-audio` branch and not merged yet.

### By the numbers

- **9,214 / 9,236** NIF bodies parse cleanly (99.76%); 22 remain unsupported
  or broken: one Fiesta shader type, a few controller/particle blocks and
  legacy 10.1 assets. `NiCamera` is parsed now, so all character set NIFs load
- **`reschar`**: 18,897 files, 796 folders, 3,738 NIF, 8,833 KF, 964 KFM
  with 8,290 animations; **751 / 796** folders have the canonical
  1 NIF + 1 KFM + KF shape
- **Characters**: 70 `HairInfo` rows, 48 `FaceInfo` rows, 36 `HairColorInfo`
  dye textures; every hair row in all 12 class-sex combinations resolves its
  base texture
- **Menus**: 46 `resmenu` NIFs (9,570 blocks) audited; `LoginBackground.nif`
  alone carries 1,999 blocks with 151 node tracks, 120 billboards, 13 particle
  systems and a camera rig
- **SHN**: `fiesta-shn` parses **473 tables** with 4 documented parser
  failures, 229,986 rows, 3,219 columns; `MobInfo` has 2,878 rows,
  `MobViewInfo` 2,878, `NPCViewInfo` 565, `MapLinkPoint` 16,851
- **2 of 149** maps finished (Eld, Rou), 2 started (Adl, Urg), 145 open;
  skinned map props build their own local skeleton and stay stable under
  animation
- Release build on Eld (1280×720): **54 FPS** with VSync, **67–72** without;
  the full breakdown is kept in the local work folder

## Hard-won lessons

A lot of the time in this project went into asset quirks that have no
documentation anywhere else: texture sampling modes, client-root resolution,
vertex color inheritance, sentinel values hiding inside animation keys, and
how Gamebryo links animation data to a node. They're written up as they're
noted in the local work folder as they are found, so the same bug doesn't get
solved twice.

## Layout

```
game/                Bevy client: previews, character browser, map mode
crates/fiesta-nif    NIF reader (header, block table, block bodies)
crates/fiesta-map    SHMD/INI/HTD and manifest parsing, shared by game and mapreport
crates/fiesta-shn    SHN reader (header, rolling XOR, typed rows, codepages)
tools/nifdump        NIF and KFM inspection, corpus sweeps
tools/shndump        SHN table and column dump
tools/mapreport      map coverage report
```

## Running

`fiesta-game.exe` with no arguments opens the launcher menu directly (the client
root comes from `maps/manifest.ini`). START opens the character browser, the map
list builds a map in the same process, and `F1` returns to the menu.

Point the client at a Fiesta installation; nothing is copied into the repo.

```bash
# interactive character browser
cargo run -p fiesta-game -- --browser --class Fighter-m \
  --client <Client> --kfm <Client>/reschar/Fighter-m/Fighter-m.kfm

# map mode
cargo run -p fiesta-game -- --map eld

# asset inspection
cargo run -p shndump -- <Client>/ressystem/HairInfo.shn --columns --rows 10
cargo run -p nifdump -- <Client>/reschar/Fighter-m/set200.nif --parse
```

Headless captures use `--capture-frame N --exit-frame M --screenshot <png>`;
the character preview needs about 400 frames before the first capture.


## Asset source

Bring your own Fiesta client. The engine takes a path to the client folder,
it never copies game data into the repo. `assets/` (besides this README's
own header image) is gitignored.


## License

MIT OR Apache-2.0
