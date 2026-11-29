# Porting the remaining maps

Stand: 2026-11-25

Survey over the 148 unique SHMDs in the canonical client and the NA2016
base client. The TW2008 client adds one TW-only SHMD (`kdminidragon`),
so the union of all three roots is 149. The per-map status list is
`docs/MAP_STATUS.md`. NIF checks use `nifdump --parse`; terrain checks
read the sibling `.ini` and its `HeightFileName`. Estimates are
engineering estimates, not measured port times.

## What is already shared

- SHMD parser for Sky, Water, GroundObject, Light, Fog, Background,
  Frustum and prop placements.
- Terrain path: INI + HTD, height mesh and baked multi-layer ground
  texture. Already used for Adl.
- NIF parser: 20.0.0.4 and 10.2 bodies; 10.1 headers with a small body
  gap.
- Map asset selection: local client root first, canonical fallback,
  per-file overrides.
- Materials: embedded/external textures, DXT1/3/5 including DXT1
  punch-through alpha, clamp modes, base + detail UV1, shader-map
  fallback, vertex colours in linear space, additive water.
- Map animation: morph targets, texture-transform tracks and node
  transforms (quaternion and XYZ rotation plus translation tracks).
  `NiFlipController`, `NiAlphaController` and camera-facing
  `NiBillboardNode` planes are still open.
- Prop instancing/cache and the map camera modes.

## Survey result

- 148 unique SHMDs in canonical plus NA2016, 149 with TW2008.
  `docs/MAP_STATUS.md` has the full list with per-map status.
- 55 terrain maps, 94 object-based maps.
- 1.661 unique referenced NIFs in the canonical plus NA2016 pass.
- Referenced NIF versions in that pass: 4.089 at 20.0.0.4, 775 at
  10.2.0.0, 21 at 10.1.0.0.
- 101 maps have all referenced NIFs parsing, 48 maps have at least one
  broken referenced NIF, 3 maps have missing references.
- Feature usage by map:
  - 128 maps use `NiTransformController`.
  - 124 maps use particle systems.
  - 80 maps use `NiTextureTransformController`.
  - 40 maps use Fiesta shader maps.
  - 25 maps use morph controllers.
  - 0 map SHMDs reference a NIF with `NiControllerManager`.

The common broken files are a short list: `WoodHeap1.nif`,
`MaraFire.nif`, `TreeThin2.nif`, `airbubble.nif`,
`skeleton_monolith_blood.nif`, `light_effect.nif`, `treeThin.nif`,
`DarkVally_Frog.nif`, `dn01_FIRE.nif`. `thornOnly.nif` and
`thornOnlytop.nif` were fixed by the 10.1 pass. Several remaining files
are 10.2 layout bugs, not missing features. Fixing the common files would
recover most of the 48 affected maps.

## Map classes and rough effort

| Class | Examples | What is missing | First visual pass |
|---|---|---|---|
| Clean object-based outdoor/field | Eld, small event fields | mostly asset/camera verification | hours |
| Clean terrain outdoor | Rou, Bera, Urg, Adl | layer masks, camera, minimap | half a day to 1.5 days |
| Dungeon/interior | EldPriDn, ElfDn, FireDn | portals/rooms, indoor lighting, fog | 1-3 days |
| Event/PvP/effect-heavy | KD*, War*, Siren, SWar | particles, controller managers, legacy NIFs | 1-3+ days |
| 10.1/legacy-heavy | Thorn/Thin-tree maps | 10.1 bodies and the common broken files | blocked until parser pass |

These are per-map effort after the generic systems exist. The expensive
part of Eld was the pipeline, not the town data.

## Rou first pass (2026-11-25)

- `rou_normal` (NA2016) is green: `grasst1.dds`, `L3_RE.dds`, `grass_01.dds`.
- `rou_tw2008` is the TW2008 variant: `L2_D.dds`, `L8_E.dds`, `L7_D.dds`,
  `L3_D.dds`, 8 ground objects, 1.576 props.
- `rou` (canonical 2016) is the winter variant: the same 4 layers use
  `snow_01.dds` for ground, block and grass.
- Reports all exit 0. NA2016: 257x257 heights, 4 layers, 1.580 props,
  83 unique NIFs, 592.571 instanced triangles. TW2008: 624.480 triangles.
  Canonical: 1.648 props, 87 unique NIFs, 692.467 triangles.
- The terrain path needed two data-side fixes: the bake now follows the
  terrain aspect (square for Rou instead of 2048x1024), and Rou sets
  `terrain_rotate_180 = true` so the baked ground matches the minimap.
  The `sea.nif` node-transform fallback and the sky dome are also in.
  Screenshots `screenshots/m3/Rou_rot180.png`, `screenshots/m3/Rou_sky_rot180.png`,
  `screenshots/m3/Rou_tw2008.png`.
- `sea.nif` was loaded in all three clients but collapsed by `FLT_MAX`
  interpolator sentinels. The fix falls back per channel to the node's
  static transform. See DECISIONS 0029.
- Open visual issues: sky dome is skipped on terrain maps (background colour
  is used), and the ship sails still show white shader-map fallback patches.

## Per-map checklist

1. Resolve the `.shmd` and its local client root.
2. Decide normal vs seasonal variant; add per-file overrides where the
   local root is the event version.
3. Run the map report (`cargo run -p mapreport -- <name>`): missing NIFs,
   broken NIFs, version histogram, terrain yes/no, prop/ground/water counts,
   unique and instanced triangles. Exit code 2 means missing assets, 3 means
   broken NIF bodies.
4. Set the camera target, distance and minimap reference.
5. Check terrain layers and blend masks for terrain maps.
6. Check materials: shader maps, detail UVs, alpha mode, vertex colours.
7. Add map animation where the map needs it. Particle blocks are parsed
   but not rendered yet.
8. Check collision (SHBD) and sound emitters as separate data passes.

Before debugging a visual issue, run through `docs/QUIRKS.md`. It lists
the flat-surface, white-pane, black-banner and wrong-client symptoms
with their usual cause.

## Recommended order

The live list with status and blockers is `docs/MAP_STATUS.md`.

1. Port Bera, the next clean terrain town. The manifest entry exists.
2. Fix `MaraFire.nif` and `WoodHeap1.nif`. 33 maps depend only on them.
3. Port one small object-based dungeon to validate interiors, portals
   and lighting.
4. Close Adl visually: sky per map or depth pass, town/field split.
5. Add particles and `NiControllerManager` only after an event map
   actually needs them. No surveyed map references a controller
   manager.

## Bottom line

Most of the remaining maps are data work, not another Eld. The next
clean outdoor map should be a first-pass in hours. Terrain maps use the
path that already exists for Adl. The real time sinks are dungeons and
effect-heavy event maps, and the common broken NIF list is small enough
to fix once for many maps.
