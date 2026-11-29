# Decisions

## 0001 Canonical asset set: Fiesta 2016 Steam client

The client at `Matching 2015 & 2016 Client + Server\Full Client` is the base.
Its `ressystem2015` and `ressystem2016` tables are byte-identical, and its
art matches its data. The Hunter Kingdom set has later, larger tables
(ItemViewInfo 25 MB vs 9.5 MB) but no matching art, so mixing them would
produce references to models that do not exist.

Consequence: HK stays on the shelf as a reference for later content, never as
an asset source.

## 0002 Parse NIF at runtime, no glTF intermediate

The engine reads NIF directly into Bevy assets. A glTF roundtrip would lose
named attachment nodes for equipment, Fiesta material flags and per-node
semantics, and it would double the number of formats to debug.

## 0003 Target NIF version 20.0.0.4, NetImmerse block set

Confirmed from real files: `Gamebryo File Format, Version 20.0.0.4`, blocks
`NiTriStrips`, `NiSkinInstance`, `NiSkinData`, `NiSkinPartition`,
`NiTexturingProperty`, `NiSourceTexture`, `NiBoneLODController`. Animations
are KF 20.0.0.4 with `NiControllerSequence` and `NiTransformInterpolator`,
plus KFM 2.0.0.0b animation sets.

## 0004 Header layout: no string table, no block size table

Confirmed against real files and nif.xml version gates: `Num Strings` and
`Max String Length` only exist since 20.1.0.1, and the block size table only
since 20.2.0.5. Fiesta's 20.0.0.4 header ends after the group list. Strings in
block bodies are inline length-prefixed strings, not string-table indices.
Blocks cannot be skipped by size, so walking a file requires parsing every
block type in order. That is the next step.

## 0005 Park NIF 10.x assets

192 of 9,241 client NIFs are version 10.2.0.0 (185) or 10.1.0.0 (7), mostly old
map props (154) and effects (23). They use a different header layout. The engine
targets 20.0.0.4 first; the sweep reports them as "old version", not as broken,
and they are revisited only if a map actually needs one of them.

## 0006 Fiesta block quirks found in the corpus

- Every NIF ends with the 8-byte trailer `01 00 00 00 00 00 00 00`.
- `NiSkinPartition` stores the `Has Faces` byte, although nif.xml marks it as
  calculated.
- Quadratic keyframes (`interpolation == 2`) carry `Forward` and `Backward`
  values after the value, for float, vector and bool keys. TBC keys carry three
  extra floats instead. Quaternion keys only carry TBC.
- `NiPixelData` stores the total byte count in `Num Pixels`, so the payload is
  `Num Pixels * Num Faces` bytes, not multiplied by bytes per pixel.

These four cost the most debugging time; keep them in mind before trusting
nif.xml alone.

## 0007 Rendering notes

- Fiesta's NIF UVs map directly to Bevy's UV space. No V flip. Verified on
  `ItemCursor.nif` (TGA) and `pr_light_2_1.nif` (DDS).
- Z-up to Y-up conversion is `(x, z, -y)`, applied once when building the mesh.
- Bevy pipeline compilation can leave the first seconds of a run blank. The M1
  screenshot harness waits 180 frames before capturing and exits at 300.
- DDS and TGA textures are decoded with the `image` crate, not Bevy's asset
  server, so the client folder never has to become the asset root.

## 0008 Skinning and KF notes

- `Matrix33` in Fiesta NIFs is effectively row-major. Transpose it before
  `Quat::from_mat3`, otherwise every bind rotation is conjugated. This was the
  bug that turned the first skinned frame into spaghetti.
- Quaternions are stored as `(w, x, y, z)`. Bevy wants `(x, y, z, w)`.
- KF local transforms replace the NIF local transforms for the controlled
  bones. Bones without a controlled block keep their bind local transform.
- Compressed B-spline channels are point-major. Decode a value as
  `offset + compact / 32767 * half_range`, evaluate with uniform cubic
  weights, and map time with `u = t * (num_control_points - 3)`.
- At bind pose, `animated_world * inverse_bind_world` is identity within 4e-6,
  which is the check that proves the skeleton math is consistent.
- The KF uses a mix of `NiTransformInterpolator` (keyframes) and
  `NiBSplineCompTransformInterpolator` (limbs). Both are needed, or the
  character only half-animates.

## 0009 Character attachments

- Face and hair NIFs are static meshes in head-bone local space. The head
  bone's rest rotation is a mixed X+Z rotation, so guessing a local axis
  fails. A single 90 degree X rotation only pitches the head into the floor
  or the sky.
- Correct approach: build the head local basis (`right = +X`, `up = +Y`,
  `face = +Z`) and the target character basis (`right = +X`, `up = +Z`,
  `face = -Y`), then post-rotate in world space around the head origin with
  `post = target * current^T`.
- The face plane itself is modeled facing down inside the skull. After the
  basis alignment, add a `+90` degree X pitch around the head origin. Without
  it you look at the inside of the head through the open back.
- LOD children are named `_02` down to `_00`; keep the last child, which is
  the high-detail mesh.
- The face NIF points at a placeholder `1.tga`. Map it to
  `fighter-m-face000.dds` in the same folder.
- `Hair000_Top_L` is a translucent veil, not a complete hairstyle, and its
  texture is untiled elf hair. Hair needs the matching front/top/bottom set
  and a color tint; it stays optional for now.
- The free camera is Bevy's built-in `FreeCameraPlugin`, enabled by the
  `free_camera` feature and the `--free` flag.

## 0010 Map data

- `SHMD` is a text scene: `Sky`/`Water`/`GroundObject` counts followed by
  paths, then light, fog, background, frustum, then prop blocks.
- A prop block is `path count` followed by `count` placement lines with
  eight floats: position `xyz`, quaternion `xyzw`, uniform scale.
- The terrain `INI` is CP949 (Korean comments). Read it as lossy UTF-8, or
  `read_to_string` fails and the terrain silently never builds.
- `HTD` is a `u32` count followed by that many `f32` heights. The count is
  `width * height`.
- Map textures are usually embedded `NiPixelData`, not external files.
  DXT1/3/5 mips are decoded by wrapping the first mip in a minimal DDS
  header and using the `image` crate.
- The terrain is a 50-unit grid from the heightmap, using the first layer's
  diffuse texture. Multi-layer blending from the BMP masks is still open.
- The map camera targets the average prop position, not the first prop, or
  the view ends up inside a door.
- The layer masks are X-flipped relative to the heightmap: `mask_x =
  width - 1 - cell_x`. Without that flip the town masks land on the wrong
  half of the map.
- Bevy's `StandardMaterial` has one base texture, so the ten layers are baked
  into one 2048x1024 RGBA texture at load. A custom shader can replace the
  bake later if the tiling detail matters.
- Map cameras need a far plane of about 100,000. The default 1,000 clips the
  whole terrain.

## 0011 Normal Elderine and the NA2016 package

- The canonical 2016 client ships the Christmas Elderine: `Eld.shmd` points
  at `ElderinGround_w.nif`, the snow overlay and Xmas props.
- The normal Elderine scene is in `Fiesta NA 2016\GitHub - NA2016 Base Client
  1052022\resmap\field\Eld\Eld.shmd`. It points only at `ElderinGround.nif`
  and has no snow or Xmas placements. The matching loading screen is the
  green town.
- `Fiesta NA 2016\NA2016-main` is a server distribution, not a playable
  client. Its `Client` folder is an event stub: `Eld.sbi` with the NPCs
  Oluming, Toryming and Xiaoming, plus a launcher and menu art. It contains
  no map scene.
- Both normal and Christmas `ElderinGround*.nif` contain `NiParticleSystem`
  early in the block list. The parser stops there, so the ground cannot load
  until the particle block cluster is supported. The `_w_snow` and `_w_ground`
  overlays parse on their own.
- The NA2016 server `9Data\Shine\BlockInfo` has the full SHBD/BDT/SBI set,
  but the canonical client already ships the same SHBD files. SHBD is a grid:
  `u32 cells_x`, `u32 row_stride` (`cells_y * 16`), then 16 bytes per cell.
  Adl is 950 x 475 cells.
- Server and client SHN tables are byte-identical, so the NA2016 package adds
  no new item, mob or map data.

## 0012 Morph and particle blocks

- `NiGeomMorpherController` in 20.0.0.4 is the time-controller base, `Morpher
  Flags` (u16), the `NiMorphData` ref, `Always Update` (u8), then a u32 count
  and that many interpolator refs. `MorphWeight` only starts at 20.1.0.3, and
  the unknown-int tail is Bethesda-only, so neither is present here.
- `NiMorphData` is `Num Morphs` (u32), `Num Vertices` (u32), `Relative
  Targets` (u8), then per morph a frame-name string, a legacy weight (f32) and
  `Num Vertices` vectors. The old keyframe fields ended at 10.1.0.0.
- `NiParticleSystem` uses the same Fiesta `NiGeometry` base as `NiTriStrips`
  (AV object, data ref, skin ref, shader flag/name/ref), then `World Space`
  (u8), a modifier count (u32) and the modifier refs.
- `NiPSysData` is not a `NiTriBasedGeomData`: it has no `Num Triangles` field.
  It is `NiGeometryData`, then the `NiParticlesData` arrays, then the particle
  info array. `NiParticleInfo` is 28 bytes in 20.0.0.4: velocity (vec3), age,
  life span, last update, spawn generation (u16), code (u16). The rotation
  axis only exists up to 10.4.0.1.
- `NiPSysGravityModifier` in Fiesta has no `World Aligned` byte. nif.xml's
  Bethesda version condition does not apply, and the next block starts right
  after `Turbulence Scale`.
- `NiPSysRotationModifier` has no Bethesda F76 unknown vector/byte. The fields
  are rotation speed, speed variation, rotation angle, angle variation, random
  sign (u8), random axis (u8) and axis (vec3).
- The rest of the cluster is `NiPSysEmitterCtlr` (time controller, interpolator,
  modifier name, visibility interpolator), `NiPSysUpdateCtlr` (time controller),
  the modifier bases, box and mesh emitters, collider manager and planar
  collider, and `NiColorData` (a Color4 key group).
- Verified: `adl_town.nif` (661 blocks), `ElderinGround.nif` (4,277 blocks) and
  `ElderinGround_w.nif` (2,031 blocks) parse end to end.
- Normal Elderine uses the base client's `Eld.shmd` with the canonical client
  assets. Maps without terrain now frame the prop center instead of the
  default terrain center, and use a closer diagonal camera.
- Minimap reference: `resmenu\minimap\Eld.dds` is a 512x512 layout image.
  World x/y line up with image x/y, with the image top at the south edge.

## 0013 Adl has a winter and a normal variant

- The canonical 2016 `Adl.ini` is the winter event: `snow.dds`,
  `WarH_Ice.dds`, `L9_D.dds` and 5,143 props. The loading screen is event art,
  not the normal map.
- The normal green Adl is in the NA2016 base client. Its `Adl.ini` uses
  `Urg_G1.dds`, `Urg_stone_F2.dds`, `E1_D.dds`, `ROAD.dds`, `urg-ground.dds`
  and `Elfwood_G7.dds`, with 1,321 props and five ground objects.
- `resmenu\minimap\Adl.dds` is green and matches the base-client variant.
- The terrain is split into two 476x476 mask halves: layers 1-9 cover the west
  half (town), layer 10 covers the east half (field). The camera has to target
  the prop center/town half, not the center of the full 951x476 grid.
- With the current X-flipped mask sampling the town lands on the correct half
  relative to the props, but the half boundary and the camera framing still
  need tuning.

## 0014 Legacy NIF 10.x headers and blocks

- The 10.x version field uses the same encoding as 20.x, but the header fields
  are 16-bit: after the magic line and version there is a `u16` endian, then
  `u16 user_version`, `u16 num_blocks`, `u16 unknown`, `u16 num_block_types`,
  the type strings, the `u16` type index and the `u32` group list.
- `TexDesc` up to 10.4.0.1 has `PS2 L` and `PS2 K` (`i16` each) between
  `UV Set` and `Has Texture Transform`. Missing them shifts every texture slot
  by four bytes.
- `NiPixelData` up to 10.4.0.1 uses the old `NiPixelFormat`: pixel format,
  RGBA masks, `Bits Per Pixel` as `u32`, an 8-byte fast-compare blob and
  tiling. It has no renderer hint, extra data, flags or channels. It also has
  no `Num Faces`; the payload is exactly `Num Pixels` bytes.
- `NiGeometryData` only gained the `Additional Data` ref in 20.0.0.4. Reading
  it in 10.x shifts every following field by four bytes.
- `Group ID` only exists since 10.1.0.114 and `NiSourceTexture`'s
  `Direct Render` only since 10.1.0.103. The seven 10.1.0.0 files still need
  those two branches; 10.2.0.0 is covered.
- Verified 10.2 files: `smallcart1` (18 blocks), `horse2` (170), `horse4`
  (173), `duck` (126), `MINIPIG` (184), `flowers1` (23), `grass7` (11).
  `smallcart1` renders textured; the skinned `horse2` renders but its bind
  pose needs a 10.x skin check.

## 0015 Alpha modes and uncompressed textures

- `NiAlphaProperty.flags` bit 0 means blend, bit 9 (`0x0200`) means alpha
  test. The threshold is a byte and maps to `threshold / 255`.
- Water uses `0x120D` or `0x100D`, so it becomes `AlphaMode::Blend`. Foliage
  and grass use `0x1AEC` with threshold 200, so they become
  `AlphaMode::Mask(0.78)`. Geometry without an alpha property stays opaque.
- `NiMaterialProperty.alpha` is multiplied into the base color alpha, which
  matters for the water materials (0.7) and is harmless for opaque geometry.
- `NiPixelData` format 0 is uncompressed RGB/RGBA. The 10.x format stores
  explicit RGBA masks; the 20.x format derives masks from the channel array.
  A missing mask falls back to BGRA/BGR.
- Verified: the Eld water pools render blue, and `field_sky_00.nif` loads its
  512x256 24bpp sky texture. The sky dome itself is not visible in the map
  view because the SHMD background color fills the frame.

## 0016 Mesh particle systems and their controllers

- `NiMeshParticleSystem` has the same body as `NiParticleSystem`: the Fiesta
  geometry base, world-space flag, modifier count and modifier refs.
- `NiMeshPSysData` is `NiPSysData` plus `Default Pool Size`, `Fill Pools On
  Load`, `Num Generations`, the generation list and the particle-mesh ref.
- `NiPSysMeshUpdateModifier` is the modifier base plus a mesh ref array.
  `NiPSysDragModifier` is the modifier base plus drag object, axis,
  percentage, range and range falloff.
- The modifier controllers (`NiPSysModifierActiveCtlr`,
  `NiPSysGravityStrengthCtlr`, `NiPSysEmitterInitialRadiusCtlr`,
  `NiPSysEmitterSpeedCtlr`, `NiPSysEmitterLifeSpanCtlr`,
  `NiPSysInitialRotSpeedCtlr`) are a time controller, an interpolator ref and
  a modifier-name string. `NiPSysResetOnLoopCtlr` is only a time controller.
- `NiPSysSphereEmitter` is the volume emitter plus a radius;
  `NiPSysCylinderEmitter` adds radius and height.
- `NiBoolTimelineInterpolator` has the same body as `NiBoolInterpolator`, and
  `NiSourceCubeMap` has the same body as `NiSourceTexture`.
- `NiPSysSphericalCollider` is the collider base plus a radius.
- `NiLookAtInterpolator` is a `u16` flags field, a target pointer, a target
  name, a `NiQuatTransform` and translation/roll/scale interpolator refs.
- Verified: `Anvil.nif` (346 blocks), `BallCrush.nif` (269) and
  `ArenaCrystal.nif` (949) parse end to end. `H_Popcorn01.nif` (66) and
  `SW_Tornado.nif` (255) cover the timeline and rotation-angle blocks.

## 0017 Map NIF node hierarchy

- The first map renderer baked only the geometry's own `av` transform into the
  mesh and ignored the parent nodes. `ElderinGround.nif` has a `Scene Root`
  with 213 children and world-space node translations, so the town buildings
  were placed at their local positions and disappeared.
- The renderer now walks `NiNode`, `NiBillboardNode`, `NiLODNode` and
  `NiSortAdjustNode` from block 0, accumulates the node matrices and stores the
  parent world for every `NiTriShape`/`NiTriStrips`. Each part is spawned with
  `instance * parent_world`. The geometry's own `av` transform is still baked
  by `MeshBuilder::add_geometry`, so it is not applied twice.
- The LOD skip set still applies before the world walk.
- Verified: `screenshots/m3/Eld.png` now shows the palace, stadium, houses, city wall,
  towers, water basins and props instead of an empty plaza.

## 0018 Map mesh colours and screenshot timing

- `ElderinGround.nif` contains large untextured meshes with per-vertex
  colours: the ground itself (242 vertices, 242 colours, no UVs) and the
  roads/carpets. The `NiMaterialProperty` diffuse is not a reliable base
  colour there; the red road material would turn whole streets red.
- Rule: textured meshes use a white base colour and the texture. Untextured
  meshes with vertex colours use a white base colour plus `ATTRIBUTE_COLOR`.
  Only meshes with neither texture nor vertex colours use the material
  diffuse.
- The screenshot harness now waits 900 frames before capture and exits at
  1080. The map scene with 569 props and the 4.277-block ground NIF needs
  more than the old 180 frames.
- Non-terrain maps use a top-down camera at 10,000 units. The old 3/4 camera
  could end up inside a roof or palace wall after the scene hierarchy was
  fixed. Terrain maps keep the 25,000-unit 3/4 overview.
- Verified: `screenshots/m3/Eld.png` shows green gardens, stone paths, the blue palace
  roofs, water and the town wall. The early red "carpet" was later traced
  to the culled `#CD` pane, not to a road mesh; see 0020.

## 0019 Detail textures use UV1 in a custom material

- `ElderinGround.nif` uses `NiTexturingProperty.detail_texture` (UV set 1)
  for most town surfaces and the water. Examples: `stadium_ground-01.dds`
  plus `stadium_dark-s02.dds`, `Elderin_cafe_001.dds` plus
  `Elderin_cafe_dark01.DDS`, `knight.DDS` plus
  `center_fountain_dark.DDS`, and `water_blue.dds` plus
  `water2_detail.dds`.
- The map material is now `ExtendedMaterial<StandardMaterial, MapDetail>`.
  `StandardMaterial` keeps base texture, alpha mode, vertex colours and
  culling. `MapDetail` adds the detail texture at binding 100 and samples
  it on its own UV set: `in.uv_b` for UV1, `in.uv` otherwise. The default
  for town detail maps is UV1.
- The detail blend is `base * (0.5 + mix(0.5, detail, strength))`. The old
  CPU bake that multiplied both images in texture space is gone. Every map
  mesh gets `ATTRIBUTE_UV_1` and `ATTRIBUTE_COLOR`; missing sets are filled
  with UV0 or white so the shader has one stable layout.
- The detail shader is embedded with `load_internal_asset!` from
  `game/src/map_detail.wesl`. There is no runtime `assets` folder dependency.
- Verified: the town screenshot shows stone joints, roof tiles, pavement
  and the fountain basin instead of flat colour fields.
- Still open: lighting (map materials are unlit), `dark_texture`,
  water glow/decal with UV2 and texture transforms.
- Only NIFs referenced by `Eld.shmd` are loaded. Extra NIFs in the Eld
  folder (`stadium.nif`, `Castlewall.nif`, `castle_jungja.nif` and others)
  are not part of the scene. `ElderinGround.nif` itself contains the main
  town.

## 0020 The flat look was wrap mode, the wrong asset root and a culled pane

- `NiTexturingProperty` `TexDesc.clamp_mode` is 3 (wrap S and T) on every
  town base texture. Bevy's default sampler clamps to the edge, and many
  town UVs are far outside 0..1 (`HouseRoad` UV0 goes to 27, the cafe to 2).
  Clamping made them sample one edge texel, so large surfaces looked flat.
  `apply_sampler` now maps clamp mode 0..3 to Bevy's address modes.
- The map NIFs were resolved against `--client` (the canonical 2016 winter
  client) even when the `.shmd` came from the NA2016 base client. That pulled
  in winter/event geometry and textures, including Christmas trees. The
  local client root is now derived from the `resmap` ancestor of the map and
  searched before `--client`.
- The large white/red pane is block 7 `#CD` in `ElderinGround.nif`: 5,820
  vertices, no UVs, almost white vertex colours and a red material. Its
  `NiAVObject.flags` contain `APP_CULLED` (0x0001). NifSkope does not draw
  it; we did, first white (vertex colours) and then red (material). Map
  geometry with `flags & 0x0001` is now skipped.
- `NiVertexColorProperty.vertex_mode` is inherited from the root and parent
  nodes. Mode 0 means ignore vertex colours and use the material colour;
  mode 2 uses them. This is why the `#CD` pane turned red instead of white
  once the material was used.
- Verified: `screenshots/m3/Eld_close.png` (3,000-unit 3/4 view) and `screenshots/m3/Eld.png`
  (top-down) now show cobblestone, grass, roof tiles, stone facades and
  props. The hidden pane and the canonical winter props are gone.
- Per-file override: `resmap/field/Eld/sanctuary.nif` is always resolved
  from `--client` (canonical). Both sanctuary files are byte-identical
  (SHA256 `7DCF81C9...`) and `L2_D.dds` is identical too, so this override
  only makes the intended source explicit. The two visible ground patches
  were later traced to `castle_jungja.nif`, not to `sanctuary.nif`; see 0021.

## 0021 Shader maps, vertex colour space and water blending

- Fiesta ground and water NIFs can have `base_texture = -1` and store the
  colour maps in `NiTexturingProperty.shader_textures`. `castle_jungja.nif`
  is the important case in Eld: `Object021` and `shadow01` have 151 and 274
  vertices, the same geometry as `sanctuary.nif` Box01/Box02, but use
  `L3_D.dds` plus `eld_newtexture.dds` through `AlphaBlendMapIndex` and
  `Texture1Index`. Without shader-map support they rendered with no texture,
  white, and covered the dark sanctuary ground.
- `find_texture_desc` now falls back to the first populated shader texture
  when there is no base texture. That restores the dark/textured ground
  patches. Full shader-map composition (alpha blend map and second texture)
  is still approximated by the first map.
- Vertex colours in the NIF are sRGB bytes. They are converted to linear RGB
  before `ATTRIBUTE_COLOR`; otherwise dark greens and browns become milky
  beige. Alpha stays linear.
- `NiAlphaProperty` with source and destination blend mode ONE maps to
  `AlphaMode::Add`. This covers `Water_Add.dds` surfaces; normal alpha water
  stays `AlphaMode::Blend`.
- Verified: `screenshots/m3/Eld.png` and `screenshots/m3/Eld_close.png` now show the two ground
  patches around the pond and stadium in dark/textured form instead of
  white panes.

## 0022 DXT1 punch-through alpha is decoded in-house

- The `image` crate's DDS path decodes DXT1 as RGB8 only. Fiesta banners
  (`eld_street_flag.dds`) and several foliage maps use DXT1's three-colour
  mode with a transparent index 3. The 1-bit alpha was lost, so the
  transparent background rendered as opaque black rectangles.
- `decode_dxt1_rgba` now decodes DXT1 blocks directly: four-colour mode for
  `color0 > color1`, three-colour plus transparent index 3 otherwise.
  DXT3/DXT5 still go through the DDS header and the `image` crate.
- Verified: `eld_street_flag.dds` dumps with 9.7% transparent texels, and
  the lamp/banner close-up no longer shows black rectangles. `screenshots/m3/Eld_close.png`
  with all 569 props is the reference image.

## 0023 Map animation starts with morphs and texture transforms

- `MapAnimations` is filled once per unique map NIF while its parts are
  built. It currently has two kinds of animation:
  - `NiGeomMorpherController` plus `NiMorphData`: base positions are the
    already transformed mesh positions, morph target vectors are transformed
    by the geometry's `av` rotation and scale, and relative/absolute targets
    are both handled. Float interpolators drive the weights. Positions are
    updated on the shared mesh every frame; normals are left at the base
    because map materials are unlit.
  - `NiTextureTransformController` on a `NiTexturingProperty`:
    `FloatInterpolator`/`NiFloatData` drives `StandardMaterial.uv_transform`.
    Operation 0/1 translate U/V, 2 rotates, 3/4 scale.
- Time is `Time::elapsed_secs`; tracks loop using the controller's
  `start_time`, `stop_time`, `frequency` and `phase`.
- Verified with `NIF_TRACE_ANIM=1`: the `streetlight1` flag morph weights sum
  to 1 and change over time; `WaterFlow` UV values advance. Eld reports one
  morph and 22 UV animations.
- Still open: `NiTransformController` node animation for the horses, dog,
  duck, AIRDOLL and castle ship. That needs either node entities or a
  per-part animated world recompute. Particle systems and
  `NiControllerManager` are also still open.

## 0024 NiTransformController animates map nodes and skinned props

- Map node animation is built per unique NIF, not per spawned instance. A
  node graph (parent, children, static local matrix) is cached, and every
  `NiTransformController` is reduced to one `NodeTrack` for its target node.
  Translation, quaternion and XYZ-Euler rotation keys plus scale keys are
  sampled with the controller's `start_time`, `stop_time`, `frequency` and
  `phase`.
- Rotation type 4 is treated as XYZ-Euler with Bevy's `EulerRot::XYZ`. This
  assumption is recorded here because the NIF format does not state the
  multiply order in the file. If a prop spins around the wrong axis, the
  order is the first thing to revisit.
- Some animated props are skinned meshes, not rigid hierarchies: `horse2`,
  `horse4`, `dogAnd`, `duck` and `MINIPIG` carry `NiSkinInstance`. Their
  bones are animated by the same transform tracks, so the runtime now builds
  a bind skeleton and a `SkinPart`, clones the mesh for each animated
  instance (a shared mesh would make all instances fight over vertices) and
  updates positions and normals with `skin_positions` every frame.
- Static props keep the old shared-mesh cache. Only the 28 animated Eld
  instances are evaluated; the town and the other 541 props pay nothing.
- Verified with `NIF_TRACE_ANIM=1`: Eld reports 10 animated NIF types,
  28 node instances, and the first horse2 skinned vertex changes between
  samples. Screenshots `anim_anim_a.png` and `anim_anim_b.png` at map times
  5.39 s and 6.40 s show the scene intact.

## 0025 Map manifest is a dependency-free INI

- The map manifest is `maps/manifest.ini`, not TOML. Adding `serde` and
  `toml` to the runtime for six keys is not worth the dependency surface,
  and the Fiesta map format is already INI-style.
- Lookup order is `MAP_MANIFEST`, then `maps/manifest.ini` in the working
  directory or one of its parents. A section supplies the SHMD path, an
  optional per-map client root, a default camera distance, the minimap
  texture and `prefer_client` overrides.
- `%NAME%` and `$NAME` environment expansion keeps the sample manifest
  portable across machines. The canonical and NA2016 roots live outside
  the repository, so no manifest entry may assume they are relative to the
  checkout.
- `--map <name>` resolves through the manifest only when the argument is
  not an existing file and does not look like a path. Direct `.shmd`
  paths stay valid, which keeps every existing command working.
- The old hardcoded `sanctuary.nif` exception is now the default entry in
  the `prefer_client` set, and manifest entries can add more paths. This
  preserves the known-good normal Eld behaviour while making the rule data.

## 0026 fiesta-map is shared by runtime and mapreport

- SHMD, INI/HTD and manifest parsing moved from `game/src` into the
  `crates/fiesta-map` library. The game and the new `mapreport` binary use
  the same parser, so a map can no longer look valid in the report and fail
  differently in the client.
- `mapreport` is a separate workspace binary. It resolves either a manifest
  name or a direct SHMD path, validates every NIF, terrain HTD and terrain
  layer reference, prints version and feature histograms, and exits
  non-zero on missing or broken assets.
- Triangle output is split into `unique` (sum over distinct NIF files) and
  `instanced` (sum over every placement in the SHMD). The instanced number
  is the useful scene budget; the unique number is useful for cache sizing.
- `NiControllerManager` is counted from the block-type histogram because the
  typed body parser still does not support it. A body parse failure is
  reported with the parser error, not hidden.

## 0027 Rou is the first terrain map after Adl

- The canonical 2016 `Rou.ini` is the winter variant: its ground, block and
  grass layers use `snow_01.dds`. The NA2016 base client contains the normal
  green Rou with `grasst1.dds`, `L3_RE.dds` and `grass_01.dds`. Both variants
  are manifest entries (`rou`, `rou_normal`); the same applies to Bera.
- Terrain maps skip the SHMD sky NIF for now. `field_sky_00.nif` is a small
  dome around the map origin, not a camera skybox. On Rou it rendered as a
  visible blue blob at the map edge, and centring it on the town covered the
  town. The SHMD `BackGroundColor` is the safe first-pass sky. Proper skybox
  handling stays a separate rendering task.
- Rou first pass: 257x257 heights, 4 terrain layers, 1.580 props, 83 unique
  NIFs, 592.571 instanced triangles, 54 animated node instances. Screenshot
  `screenshots/m3/Rou_normal_close.png`, report exit 0.

## 0028 NIF 10.1 body pass: partial, gated behind legacy_101

- 10.1 files do not use the plain NetImmerse schema. Empirically they carry
  one extra u32 after `NiNode` effects, after the geometry block, after
  `NiZBufferProperty`, `NiVertexColorProperty`, `NiStencilProperty`,
  `NiMaterialProperty`, `NiAlphaProperty`, `NiTexturingProperty`,
  `NiCollisionData` and `NiStringExtraData`.
- `NiPixelData` for 10.1 has one extra u32 between the pixel format and
  the channel masks. The group id is present even though the schema only
  lists it from 10.1.0.114.
- `NiKeyframeController` is parsed as a legacy transform controller whose
  data ref points directly at `NiKeyframeData`; `NiKeyframeData` with XYZ
  rotation keys has an extra rotation-order float.
- All new fields are gated on `legacy_101`. 20.0.0.4 and 10.2 files keep
  the old path, so the solved Eld/Adl/Rou rendering is untouched.
- Result: `thornOnly.nif` and `thornOnlytop.nif` now parse. Five files
  remain blocked: `EnvSet.nif` (keyframe data still desyncs before the
  `Box` geometry), `RouTempDn01_ground.nif` (one byte short),
  `MapLinkGate.nif` (implausible count), `treeThin.nif` and `TreeThin2.nif`
  (4 bytes between a `NiTriStripsData` and the following geometry).
- The last-block trailing-u32 theory was tested and rejected: adding a
  tail to every `NiTriStripsData` made the already-working thorn files
  fail with a four-byte overrun. The remaining gap is conditional, not a
  universal tail.

## 0029 sea.nif sentinel transforms and lit specular haze

- `sea.nif` in all three Rou clients has a `NiTransformController` whose
  `NiTransformInterpolator` static translation and scale are `FLT_MAX`
  sentinels; only the rotation channel has keys. Using those sentinels as
  the node base collapsed the sea mesh to a degenerate point, so the SHMD
  water entry was loaded but invisible.
- Node animation now validates translation, rotation and scale
  independently and falls back to the target node's static transform for
  any non-finite or absurd channel. This fixes Rou's sea and keeps the
  existing Eld horse/dog/duck animation path intact.
- Fiesta's `NiMaterialProperty` uses specular 0.9-1.0 and gloss 10 on
  almost every map material, including foliage and hedges. Bevy's default
  `reflectance = 0.5` and `perceptual_roughness = 0.5` turned that into a
  broad white haze in the `--lit` pass.
- Map materials are now diffuse-only for the lit pass: metallic 0,
  perceptual roughness 1, reflectance 0. This is a deliberate first-pass
  approximation. Data-driven specular/glossiness can come back per
  material once water and metal are separated from foliage.
- Verified: `screenshots/m3/Eld_lit_nospec.png` has no white foliage haze, and
  `screenshots/m3/Rou_normal.png` / `screenshots/m3/Rou_tw2008.png` show the sea plane.

## 0030 Terrain bake orientation, sky dome and water/metal specular

- `bake_terrain` now derives the bake height from the terrain aspect
  instead of always baking 2048x1024. Adl stays about 2:1; Rou (257x257)
  bakes square. This removes the vertical squash that made the Rou ground
  features sit at the wrong world position.
- The manifest can set `terrain_rotate_180 = true`. Rou uses it for all
  three clients (NA2016, TW2008, canonical). The rotation is applied to
  the finished RGBA bake, so diffuse, blend masks and layer order rotate
  together. Adl keeps rotation 0.
- Sky NIFs are loaded again on terrain maps. The dome is centred on the
  map target, scaled from its AABB to a 90.000-unit radius, unlit,
  double-sided and fog-disabled. It renders behind Eld and Rou. Adl's
  camera sits in a place where the scaled dome covers the map; that map
  is parked and the sky can be tuned per map later.
- Water entries and materials whose name or texture contains a metal
  keyword get a restrained lit specular response (`reflectance` 0.50 for
  water, 0.55 for metal). Foliage and generic map materials stay
  diffuse-only.
- Verified: `screenshots/m3/Rou_rot180.png`, `screenshots/m3/Rou_sky_rot180.png`,
  `screenshots/m3/Eld_sky.png`, `screenshots/m3/Eld_lit_spec.png`. Adl sky known parked.

## 0031 Terrain normals, sunny light and stronger fog

- `build_terrain` used `dy cross dx`, which points down in NIF space. The
  unlit pass hid it; with the layer bake and sun the whole terrain went
  near-black. It now uses `dx cross dy`, and `terrain_normals_point_up`
  guards the winding.
- `--lit` uses ambient brightness 160 and a warm directional sun
  (1.0, 0.96, 0.88) at 6000 lux from (0.45, 0.85, 0.30). Fiesta has no
  dynamic sun, so this is a deliberate enhancement, not a data match.
- `--shadows` is opt-in. Cascades cover `camera distance * 3`, clamped
  to 5.000..60.000, four cascades with the default 2048 shadow map. Sky
  parts are `NotShadowCaster`, otherwise the dome would block the sun.
- Fog density factor rose from `1.5e-5` to `6.0e-5`; `--fog <scale>`
  multiplies it. Eld is at 3.6e-5, Rou at 3.42e-5. With the squared
  exponential that is about 15-17 percent at 12.000 units.
- The white specks on Rou are the `Stars` layer of
  `field_sky_01.nif` (`starsSmall512.dds`), not snow particles. They
  are kept on request. `--no-sky` removes them, which confirmed the
  source. Camera-centered sky was tried and reverted: it did not remove
  the stars and pushed the cream horizon over the frame.
- SSAO, bloom, exposure and TAA are not in yet. They belong to a
  separate enhanced-rendering pass; Fiesta itself had baked lighting and
  no SSAO.

## 0032 Abbreviated controller names and XYZ rotation tracks

- `rou_lighthouse.nif` has two `NiTransformController` blocks. Their
  `NiTransformData` uses `type=4` with two XYZ keys per axis, no
  quaternion keys, and no translation or scale keys. The runtime already
  samples `xyz_rotations`; `NIF_TRACE_ANIM=1` shows the node quaternion
  changing. Side-by-side proof:
  `screenshots/m3/Rou_lighthouse_anim.png`.
- `rou_ground.nif` has eight controllers: four XYZ rotation nodes with
  one mesh child each, two translation tracks with 93 keys, and two
  more rotation tracks. The runtime reports eight tracks and the
  quaternion changes.
- The earlier "static" conclusion came from `nifdump --parse` detail
  lines, which abbreviated the block names to `NiTransformCtl`,
  `NiTransformInterp` and `NiTransformData rot=0`. Counting the full
  string missed them. `nifdump` now prints the full controller names
  and `quat=0 xyz=(a,b,c)` for transform data.
- Remaining map animation gaps: `NiFlipController` (`store.nif`),
  `NiAlphaController` (`field_sky_01.nif`, `H_rou_Light.nif`) and
  camera-facing `NiBillboardNode` planes (`rou_ground` Plane65-68).
  `NiMultiTargetTransformController` and BSpline transform
  interpolators are still unsupported in map nodes.

## 0033 Debug camera, map picker and sun controls

- `--list-maps` prints the manifest entries and exits. `--pick`, or
  starting without `--map` and without `--nif`, prints a numbered list
  and reads a number, a manifest name or an SHMD path. Empty input
  defaults to `eld`. Non-terminal stdin falls back to `eld` unless
  `--pick` forces the prompt.
- The map camera now always receives `FreeCamera`; `FreeCameraState`
  decides whether it is active. `F` toggles it, and disabling releases
  the cursor. `--free` still starts with freefly active. Controls are
  WASD/QE, Shift for run, RMB to grab the mouse, M to toggle grab and
  the scroll wheel for speed.
- `--sun x,y,z` sets the directional light direction, normalized on
  load. In map mode the arrow keys rotate azimuth and elevation, move
  the light and print `sun: x=... y=... z=...`. The window title shows
  map name, current sun vector and the FREE state.
- These are debug aids. `--map-time` still freezes the map animation
  for screenshots.

## 0034 Skinned map props use geometry-local vertices

- Map skinned geometry is now built **without** the geometry node's
  `av` transform, and the skinned entity is placed with the map transform
  only. For `horse2` the geometry node is at `(1085, 3430, 74)`, while the
  bones sit near the skeleton root. Previously the geometry offset was
  baked into every vertex, so bone rotations swung the mesh around the
  wrong origin and produced huge spikes. Raw vertices plus the map
  placement fix the horses. Screenshot `screenshots/m3/Eld_horse_fixed.png`.
- `AIRDOLL` is not fixed by this. It is upright at t=0 with the node bind
  but explodes at t>0. Using the `NiSkinData` bone transforms keeps the
  pieces together but tilts the doll. Partition weights, first-frame bind,
  transposed and inverted bind rotations were tested and rejected. The
  next attempt needs a NifSkope pose comparison, not another guess.
- The panic hook writes `crash.log` with a forced backtrace so freefly
  crashes can be diagnosed from a double-clicked build too.

## 0035 Skinned map props apply the geometry transform in the skin matrix

- The skin matrix is now `bone_world * bind_world^-1 * geometry_world`
  in column-vector order. PyFFI's `update_bind_position` documents the
  `NiSkinData` bone transform as `G * B^-1` and the overall transform as
  `G^-1`, which reads `B^-1 * G` once the matrix convention is unwound.
  We build it from the node bind world and the geometry node world instead
  of trusting the `NiSkinData` bone transforms, because the numeric check
  (`NIF_SKIN_CHECK=1`) found no `NiSkinData` variant that reduces to
  identity in any space.
- The skinned entity keeps only the map placement. The skinned output is
  in skeleton-root space, so the geometry offset no longer has to be
  baked into the vertices or re-added to the entity.
- `build_skeleton` now treats `NiBillboardNode`, `NiLodNode` and
  `NiSortAdjustNode` as nodes, matching `build_node_graph`.
- Verified `horse2` at t=0 and t=2 in isolation. `AIRDOLL` has an identity
  geometry node, so this does not change it; that prop stays open.
- Diagnostics: `NIF_SKIN_CHECK=1` prints the bind variant table and the
  t=2 per-bone deviation, `NIF_TRACE_BOUNDS=1` prints skinned bounds and
  `NIF_TRACE_WEIGHTS=1` prints weight coverage.

## 0036 Skin offset is geometry_world * NiSkinData root, not geometry_world (superseded by 0039)

- `NiSkinData` stores a root transform next to the bones. It maps the
  geometry space where the vertices are stored into the skeleton root
  space. The skin matrix therefore ends in `geometry_world * root`, not in
  the raw `geometry_world` from 0035.
- `horse2` proves the point: its geometry node sits at
  `(1085.95, 3430.60, 74.70)` and its `NiSkinData` root is exactly the
  negative of that. 0035 put the geometry offset *inside* the skin matrix,
  so every bone rotation rotated the mesh around a 3598 unit lever arm. At
  t=2 the arm bones translated by ~630 units and the mesh rendered as long
  spikes (`horse2_G_full_d500.png`).
- With `geometry_world * root` the offset collapses to identity for the
  horse, the mesh stays at the map placement, and the animation only
  rotates around the joints. The same check bounds every other skinned
  prop in Eld and Rou.
- Do not use `geometry_world * root^-1`; that doubles the offset for
  `horse2` and is visibly wrong.
- Diagnostics added: `NIF_TRACE_SKIN=1` prints skinned vs base bounds and
  any bone whose skin matrix is non-finite or has an extreme scale or
  translation; `NIF_TRACE_NODES=1` prints animated node locals/worlds;
  `NIF_TRACE_INSTANCES=1` prints instance parts. `nifdump` now prints
  controller `start/stop/frequency/phase`, `NIF_ANIM_DETAIL=1` prints key
  time ranges and translation spans, and `NiSkinInstance` prints its bone
  names.

## 0037 The screenshot harness no longer exits on its own

- `--capture-frame` and `--exit-frame` used to default to 900 and 1080. Every
  normal launch therefore took a screenshot and then killed the process after
  about 18 seconds. That looked like a crash and was reported as one several
  times.
- Both frames are now `Option<u32>` with no default. The app captures and exits
  only when a flag is passed. The default screenshot path stays
  `screenshots/m3/<Map>.png` and is only created when a capture is requested.
- The frame counter also runs in freefly mode, so `--free --exit-frame N` is
  scriptable. Escape still quits immediately.
- Keep a gap between capture and exit; the disk write needs a few frames.
  `--capture-frame 60 --exit-frame 120` is safe, 30/31 is not.

## 0038 Ground skinned map props by their bind-pose bounds (superseded by 0039)

- The 0036 skin offset fixed the lever arm but not the ground contact. The
  skinned mesh now lives in skeleton-root space, and for these animal exports
  the skeleton origin is not at the feet. `horse2` has its root bone at
  `z=56.8` and its lowest skinned vertex at `z=-44.5`, so placing the skeleton
  origin on the floor buried the horse to the belly. `duck.nif` was the only
  correct animal because geometry node, skin root and lowest vertex all sit at
  zero.
- Rule: compute the lowest bind-pose vertex of all skinned parts of a NIF
  once, then lift the skinned part entities by that amount. Multiply by the
  placement scale. Do not use the geometry node translation; `G.z=74.7` would
  float the horse by 30 units. Do not use the Footsteps node; it is at zero
  while the mesh feet are at -44.5.
- The lift is per NIF and shared by all skinned parts, so multi-skin props like
  AIRDOLL cannot separate. It is applied only to skinned parts, not to rigid
  siblings. In `dogAnd.nif` the dog is skinned and the cart is rigid; lifting
  the whole instance would float the cart.
- The lift is constant from the bind pose, not tracked per frame. Tracking the
  lowest animated vertex would bounce the whole animal.
- Verified in the real map: horse on the pavilion floor at t=0 and t=2, dog on
  all four paws, pig on its ledge, duck unchanged. Lifts: duck 0.18, pig 8.02,
  dog 11.93, horse 44.54, chicken 47.93, GuildHall 7.05, Shop04 2.43.
- The whole feature is behind `NIF_GROUND_SKIN=1` until sign-off.
- A debug `--eye x,y,z` camera was added to take side views inside the
  pavilion; the default map camera always looked down through the roof.

## 0039 Use the stored NiSkinData bone transforms as inverse bind

- Gamebryo's skin matrix is `bone_world * NiSkinData::BoneData::boneTransform`,
  not `bone_world * bind_world^-1`. The stored bone transform is the skin-to-bone
  inverse bind. At bind, `bone_world * bone_transform` is a constant
  skin-to-root transform, not identity. For `horse2` the constant is a rotation
  plus about `(-21.7, -0.2, +44.4)`, which contains the missing ground height
  and the missing facing.
- 0036 and 0038 used `bind_world^-1` and compensated for the missing constant
  with `geometry_world * NiSkinData.root` and a manual ground lift. That forced
  the bind to identity and made every animated bone rotate around a pivot that
  was 44 or more units away from the real one. The result was the 20 metre head
  stretch. `duck.nif` was the only animal that looked correct because its
  constant is identity.
- Fix: `build_skin_part` takes a `data_bind` flag. Map skinned parts pass true
  and use `skin_data_matrix(bone_data)` directly. The character preview keeps
  the old skeleton path for now.
- The manual ground lift is removed. The skin's own constant puts the feet on
  the floor and restores the authored facing.
- Verified: horse2 bounds stay stable for t=0..5 (x -66..48, z -0.1..104), dog,
  pig and duck stay in their pose band, and all 28 Eld plus 27 Rou skinned parts
  are sane at t=6. No spikes.
- Reference: NifSkope `src/gl/glmesh.cpp` uses
  `bone->localTrans(skeletonRoot) * boneWeight.trans`; the Gamebryo 1.1
  NiSkinInstance notes define `Mb = root_parent_to_skin * bone_to_root_parent *
  skin_to_bone`. Both use the stored bone transform.

## 0040 Roumen HTD terrain overlaps the authored ground NIF

- The Rou town is drawn twice: the HTD heightfield mesh and the authored
  `rou_ground.nif`, `rou_ground1.nif`, `rou_ground2.nif`. The HTD hills are
  above the ground NIF/plateau, so they cut through roofs, walls, the harbour
  and the path railings.
- This is not the data bind, not the prop placements and not the client
  version. `rou` and `rou_normal` show the same intersection; only the terrain
  texture differs (snow vs grass).
- Hiding the HTD mesh cleans the town but removes the surrounding hills, so a
  global hide or a global vertical offset is wrong. The next step is a cutout
  or height mask under the authored ground NIF, or an alignment of the HTD to
  the ground NIF footprint.
- Diagnostics: `screenshots/m3/Rou_htd_clip.png`,
  `Rou_htd_hidden.png`, `Rou_htd_hidden_overview.png`.
- Code: `game/src/main.rs` (`setup_map`), `crates/fiesta-map/src/lib.rs`
  (`build_terrain`).

## 0041 Skyboxes render behind the map from a second camera

- The old sky path scaled every sky NIF so its bounding sphere filled a
  90,000 unit dome around the map target. That covered the overview camera,
  but it pushed the authored pre-sky landscape in `sky-ur.nif` about 90,000
  units below the map. The pre-sky hills are supposed to be visible from the
  town.
- Moving the sky with the camera brought the pre-sky closer, but it then
  rendered over the map in some views. The sky is a mesh, not a background,
  so ordinary depth/transparency ordering cannot keep it behind the terrain.
- Final approach: a second `Camera3d` with `order = -1` and `RenderLayers(1)`
  renders only the sky entities. The map camera keeps `order = 0`,
  `RenderLayers(0)` and `ClearColorConfig::None`, so the sky is the background
  and the map always draws over it. A `sync_sky_camera` system copies the map
  camera transform and projection every frame.
- The sky entities stay stationary at the map target. Urg uses
  `sky_scale = 1.5` in the manifest, which keeps the pre-sky at the horizon
  without the old 90,000 unit offset. `sky_follow` is gone.
- Open: the low-poly `sky` mesh has a visible rim/seam in some close or
  horizontal views. The default Urg view is clean, but the edge needs a proper
  stitch, larger coverage or a background shader next session.
- Reference: `screenshots/m3/Urg.png` and
  `screenshots/m3/Urg_sky_rim.png` (the latter shows the open rim).

## 0042 NetImmerse particle layouts are version-gated

- Fiesta 10.1/10.2 particle blocks differ from Gamebryo 20.x in four
  version-gated fields. The parser read the 20.x layout for every version,
  so every 10.2 file with `NiPSys*` blocks desynchronized and blew up with
  a bogus string length or item count (`MaraFire.nif` -> 0xFF000000,
  `WoodHeap1.nif` -> 251795651).
- `NiParticleInfo`: pre-10.3.0.5 carries a 12-byte `rotation_axis` that is
  dropped later. Gamebryo ignores it, so does the parser.
- `NiParticlesData`: `has_rotation_angles` and `has_rotation_axes` only
  stream from 10.3.0.5 on.
- `NiPSysData`: `has_rotation_speeds` only streams from 20.0.0.2 on.
- `NiPSysEmitter`: `radius_variation` only streams from 10.3.0.2 on.
- All four are gated on the existing `legacy` flag (true for 10.1/10.2,
  false for 20.x).
- Result: `nifdump --sweep-blocks` went from 9,171 to 9,194 parsed
  (99.24% -> 99.49%), broken 41 -> 18. `MaraFire.nif` and `WoodHeap1.nif`
  now parse, unblocking the 33 maps that depended only on them.
- Sources: `CoreLibs/NiMain/NiParticlesData.cpp`,
  `CoreLibs/NiParticle/_Deprecated/{NiPSysData,NiParticleInfo,NiPSysEmitter}.cpp`
  in `github.com/sigmaco/gamebryo-v2.6`.
- The 18 remaining broken files are the 10.1 leftovers (`EnvSet`,
  `RouTempDn01_ground`, `treeThin`, `TreeThin2`, `MapLinkGate`), two 8-byte
  files and skill effects in `reseffect`.

## 0043 SHBD collision grid

- `.shbd` (Shine Block Data) is the per-map walkable-collision grid, one
  byte per cell: i32 `x_size` (bytes per row), i32 `y_size` (rows), then
  `x_size * y_size` bytes. Each byte packs 8 horizontal collision bits,
  bit 0 = leftmost pixel, set = blocked, clear = walkable.
- Rows are stored bottom-up: row 0 is the lowest Fiesta Y, matching the HTD
  height grid (`index = y * width + x`). This was verified empirically
  against building placements: the market props in `Rou.shmd` land on set
  bits only in the bottom-up reading, and the top-down reading put them on
  clear bits.
- World mapping: one terrain cell is 8x8 collision pixels, so pixel
  `x = world_x * 8 / block_width` and `y = world_y * 8 / block_height`.
  For the standard square maps (`XSize = cells`, `YSize = cells * 8`) this
  is 6.25 units per pixel, matching `gherblino/Fiesta-Online-Tools`
  (`MapXSize = 50 * XSize`, `MapYSize = 6.25 * YSize`).
- Adl is the one odd case: the HTD is 951x476 (950x475 cells) but the SHBD
  is 950x7600 (a full 950x950-cell square), so the collision grid covers
  twice the terrain height. The walkable area sits in the middle rows. The
  lower half maps to the terrain; the upper half is left for the Adl
  town/field split and is parked.
- Parser lives in `fiesta-map` (`load_shbd`, `Shbd::blocked_world`) so the
  runtime and `mapreport` share it. `mapreport` reports cell counts plus
  blocked/walkable bits and flags a missing SHBD as a missing asset when a
  terrain (HTD) is present.

## 0044 Walking player, orbit camera and jump (M4)

- The runtime now spawns a placeholder player (a red capsule) on the map and
  drives it with WASD. World position is kept in Fiesta map space
  `(x, y)` in the terrain plane; the Bevy transform is
  `(x, height, -y)` via `rot_z_up`, where `height` comes from the HTD.
- Collision is the SHBD grid (`TerrainQuery::blocked`), which only blocks the
  horizontal plane. The vertical is free for jumping.
- Jumping is a deliberate deviation from the original (Fiesta's jump is just
  an animation, the character stays glued to the ground). Here Space launches
  with a real vertical velocity (`1800`) under gravity (`4000`), then lands
  back on `height_at`. Requested so the player can hop over objects.
- The camera is a Dark-Souls-style third-person orbit: the player stays
  centred, right-drag rotates (yaw/pitch), the wheel zooms. Freefly (`F`)
  still takes over the camera. Left-click click-to-move is the original MMO
  scheme and is not implemented yet.
- WASD is camera-relative: W moves away from the camera along the orbit yaw,
  A/D strafe, and the player turns to face its movement direction. This
  matches the original feel (look south + W walks south, look west + W walks
  west).
- The player spawns on the nearest walkable SHBD cell to the map target
  (`Shbd::find_walkable_with`, a ring search), which also rejects cells
  occupied by a solid prop, so it never starts off-map or inside a crate.
  `mapreport`'s exit codes are unchanged.
- Screenshot timing: `--capture-frame` must be late enough (~120 frames) for
  the map to finish rendering, otherwise the frame is still the clear colour.
  Verified with `screenshots/m4/Rou_player.png`.

## 0045 Prop collision: SHBD plus filtered AABBs

- The SHBD alone is the original 2D movement collision, but it is coarse and
  hand-painted. Empirical check on Rou: 3,452,059 / 4,194,304 pixels blocked
  (82.3%), and of 1648 SHMD prop placements 916 (55.6%) sit on blocked bits,
  731 (44.4%) on walkable ones. Massive props are already solid in the SHBD:
  `boxes1.nif` 81/81, `tree05.nif` 39/39, `rou_marketB/C/C01` 18/18,
  `house02.nif` 9/9. Decoration is deliberately walkable: `flowers1.nif`
  0/34, `buttrerfly.nif` 0/25, `smallStonePile2_2.nif` 0/11.
- This also re-confirms D0043's bottom-up row order: markets 18/18 blocked
  bottom-up vs 11/18 top-down.
- The observed gap (running through models) is the props standing on
  walkable bits. So collision is now SHBD **plus** a filtered prop-AABB layer:
  `PropColliders` collects one world-space AABB per non-decorative prop at
  startup, from the rendered mesh AABBs via `transform placement *
  part.parent_world` (the `audit_placement` recipe). Sky/water/ground objects
  are excluded; they are the map itself, not obstacles.
- Filter: a name blacklist for decoration (grass, flower, butterfly, small
  stones, banner, rope, leaf, bush, weed, mushroom) plus a small size bar
  (`max(x,z) >= 100` or `height >= 250`). On Rou that yields 176 colliders
  across 26 distinct NIF paths, all solid objects (trees, houses, market
  stalls, lamps, ship, smith, wagon, fence, GuildHall, AuctionHouse).
- Height rules, matching the original behaviour (brunnen rim walkable, fish
  not, trees/fences/market stalls solid): a prop blocks the XY plane when it
  intersects the capsule and is taller than `STEP_HEIGHT` (250) above the
  feet; a *flat, low* prop top (`height <= 250`, within a step of the feet)
  raises the ground so the player can stand on it. A real jump can clear low
  obstacles. `PLAYER_RADIUS` 60 doubles as the collision margin.
- Deliberately **not** used as collision geometry: the `#CD` / `#M`
  `APP_CULLED` proxy meshes (`0x0011`, `uvs=0`) and `NiCollisionData`. They
  are editor helpers, not reliable: `ElderinGround.nif` block 7 is a 5820-vert
  untextured pane that would wall off whole districts, and `Eld_CD.nif` is not
  even referenced by `Eld.shmd`. They stay invisible as D0020 intends.
- Implemented in D0047: `AvObject.collision` ->
  `CollisionData.bounding_volume` on `Dummy` nodes; Rou 43, Eld 189.
  Correction to an earlier note: `collision_mode` is `0=OBB, 1=TRI, 2=ABV,
  3=NOTEST, 4=NIBOUND`, so `mode=0` is **not** triangle collision. The only
  reliable switch is the `use_abv` byte, i.e. `bounding_volume.is_some()`.
- Known limitation: props are whole-instance AABBs, so a house with an open
  doorway is one box. Per-part or bounding-volume collision is the fix if
  walkable interiors are needed. Superseded for ground surfaces by D0046;
  the AABB obstacle layer itself was replaced by D0047.

## 0046 Baked ground height from GroundObject NIFs

- The HTD only describes the heightmap terrain. Fiesta's stairs, bridges,
  platforms, fountain rim and the raised house plateau are `GroundObject`
  NIF meshes sitting above it (`Rou.shmd` lists 10, including `rou_ground.nif`
  with 1232 blocks). The player used `height_at` from the HTD only and fell
  visually through all of them.
- `fiesta-map::WalkableGround` is a sparse 2D spatial index, baked once at
  startup. Every upward-facing triangle (`|normal.y| >= 0.55`, so treads and
  ramps but not walls or setzstufen) is indexed into the grid cells its XZ
  bounding box touches. `height_at` resolves the exact height with a
  barycentric test in the XZ plane, so grid size affects lookup cost, not
  precision. Cell size is one HTD block (50 units).
- `game::bake_walkable_parts` reads the rendered mesh vertices/indices,
  applies `placement * part.parent_world`, and feeds the triangles in. Vertex
  positions already include `geom.av` from `MeshBuilder::add_geometry`.
  Only real ground objects are baked; sky and water planes are excluded.
- `TerrainQuery::height_at` is `max(HTD, WalkableGround)`. On Rou that bakes
  13,191 triangles across 8,651 cells; 158 of 1600 grid samples sit above the
  HTD by up to +1258 units. Verified with `NIF_TRACE_WALKABLE`.
- Known limitation at the time: the query took the highest surface per point,
  which snapped the player onto bridges. Resolved in D0048 with
  `height_at_below` and an explicit ceiling. The index still stores only one
  height per cell, but all triangle layers are retained in the cell's list.
- The 176 prop AABB colliders (D0045) are unchanged in this step; D0047
  replaces them with authored collision volumes.
- Regression fix: NIF-only maps (Eld) have no INI, so `block_width` is 0 and
  the cell size fell back to `0.001`, making the raster loop try ~100k cells
  per triangle and killing the process without a Rust panic. `WalkableGround::new`
  now rejects non-finite / sub-1 cell sizes with a 50-unit default, and
  baking is skipped entirely when no terrain sampler exists. Degenerate or
  huge triangles are counted and dropped (`rejected_count`). All four maps
  (eld, urg, adl, rou) verified exit 0.
- Debug flags: `NIF_TRACE_WALKABLE` prints HTD deltas, `NIF_SKIP_WALKABLE`
  disables baking, `NIF_TRACE_PARTS` prints per-part bounds.

## 0047 Authored collision volumes replace prop AABBs

- The two remaining complaints traced to one root: the whole-instance
  render AABB. `rou_light.nif` measured 259 x 373 x 259 (mast 213, shade 259,
  four `NiBillboardNode` glow quads ~80 each) plus a 60-unit margin gave a
  ~380-unit blocked radius, while the visible pole is narrow. Whole AABBs
  also swallowed every effect quad.
- The decisive, previously overlooked datum: **the SHBD already blocks those
  props**. Rou: `boxes1.nif` 81/81, `tree05.nif` 39/39, `rou_light.nif` 27/27,
  markets 18/18. Adding a 3D collider on top is not just redundant, it blocks
  *wider* than the authoritative bitmap. So the SHBD stays authoritative where
  it blocks, and only props standing on a **walkable** bit get a 3D collider.
  `rou_light.nif` now has 0 colliders, which fixes the 5-metre snag.
- Where `bounding_volume.is_some()` (the `use_abv` byte, not `mode`), the
  authored volume wins. `collect_collision_volumes` reduces sphere / OBB /
  capsule / union volumes to a world AABB via `worlds[cd.target]` (which
  already is `parent * av_matrix(node.av)`), then the instance `placement`.
  Verified: `ship_post.nif` yields 33 x 35 x 33 instead of a bloated AABB,
  `drumtong3.nif` 44 x 51 x 43. `propagation` is `3` (PROPAGATE_NEVER)
  throughout, so it can be ignored.
- Props without an authored volume fall back to the render AABB, but only on
  walkable SHBD cells and never for ground objects (whose AABB spans the map).
  On Rou that is 3 paths (umbrella, cat, fence). Total 51 colliders instead
  of 176; 40 are authored volumes, 29 of them from `rou_ground.nif`.
- Billboard / glow filtering became unnecessary: the affected props get no
  collider at all now. No dead filter was added.
- NIF-only maps (Eld) have no terrain query and therefore no player, so
  collider collection is skipped entirely there (0 colliders).
- Verified on all four maps (eld, urg, adl, rou): exit 0, 22 workspace tests
  green. Debug flag `NIF_TRACE_VOLUMES` lists the authored volumes.
- Still open: props whose volume is `mode=3 NOTEST` legitimately have no
  collider; that is authored intent, not a gap. The underpass limitation was
  resolved by D0048.

## 0048 Player size system and layered ground

- There was no size system, only three magic numbers (`PLAYER_RADIUS=60`,
  `PLAYER_HEIGHT=300`, `STEP_HEIGHT=250`). The reference measurement:
  characters are 1.60-1.70 m. Measured asset scale: `Fighter-m.nif` is
  `min=(-16.76,-5.52,-0.08) max=(16.76,4.60,46.48)`, so 46.56 units tall and
  33.52 wide. Against the map (terrain block 50, market crate ~57, ship post
  ~33, authored box volumes 30-45 half-extent) 1 m was first estimated at
  ~100 world units (corrected to ~65 in D0050), and the character NIF was
  assumed to be placed at ~3.65x.
- Initial constants (later revised by D0049/D0050): `UNITS_PER_METRE=100`,
  `CHARACTER_SCALE=3.65`, `PLAYER_HEIGHT=170`, `PLAYER_RADIUS=35`,
  `STEP_HEIGHT=35`, `LAYER_TOLERANCE=60`. Jump retuned from 405 to ~105
  units apex (`gravity=2000`, `jump_velocity=650`).
- The player transform now marks the **FEET**, not the centre. The visual
  capsule is a child entity offset by `PLAYER_HEIGHT/2`, so it rests on the
  ground instead of being half buried. Swapping in the real Fighter-m later
  only replaces that child (with `CHARACTER_SCALE`); collision maths stay
  untouched. The orbit camera looks at chest height.
- Layered ground: `WalkableGround::height_at_below(x, z, max_height)` ignores
  surfaces above the ceiling. `TerrainQuery::height_at(x, y, feet)` uses the
  **old** feet height plus `LAYER_TOLERANCE`, so a rising jump cannot yank the
  player onto a bridge, and walking under a bridge keeps the ground below.
  `height_at(x,z)` (highest surface) remains for the initial spawn.
- Evidence on Rou (`NIF_TRACE_WALKABLE`): of 158/1600 samples with NIF
  surfaces above the HTD, **145 upper layers are now ignored** (old behaviour
  pulled the player up by as much as +1258). **20 of 51 colliders** start above
  the player's head; with 170 instead of 300 units of height they no longer
  block. Those overhead colliders are the clothes lines.
- Placeholder colour changed to magenta so it is distinguishable from Rou's
  red tiled roofs (a screenshot pixel check otherwise counted roofs).
- Movement speed was left at 1200 units/s in this step and lowered in D0049
  after a follow-up request.
- Tests: `overlapping_layers_take_the_highest` now also asserts
  `height_at_below` at two ceilings. 22 workspace tests green, all four maps
  exit 0.

## 0049 Capsule sits on the ground, smaller visual, slower walk

- A screenshot showed the capsule floating and still too large, and
  asked for ~25% less width/height and ~70% slower movement.
- **Floating was a real API bug, not tuning.** `Capsule3d::new(radius,
  length)` (bevy_shape 0.20.1) sets `half_length = length / 2`, so total
  height is `length + 2*radius`. D0048 passed `50` as if it were a half
  length, producing a capsule only 120 units tall while raising the child by
  85. Result: a 25-unit gap under the feet.
- Fix: `cylinder_length = visual_height - 2*visual_radius`, and the child
  offset is `visual_height / 2`. Runtime log now prints the mesh AABB and
  the computed foot gap: `local y=(-63.8..63.8) child offset=63.8
  foot gap=0.0`. Verified, no floating.
- `CAPSULE_SCALE = 0.75` shrank only the visual (128 units tall, radius
  26.25) while collision stayed at `PLAYER_HEIGHT = 170`. This split was
  intentional at the time but removed in D0050, where visual and collision
  were brought back to one shared size.
- `WALK_SPEED = 360` units/s, i.e. 30% of the old 1200. Lowered again in
  D0050.
- The foot-gap calculation is still the correct one and remains in place;
  only the height value changed in D0050.

## 0050 Final actor scale, unified capsule, slower walk

- Visual and collision are one size again: `PLAYER_HEIGHT` and
  `PLAYER_RADIUS` are used for both, `CAPSULE_SCALE` is gone. `foot gap=0.0`
  is preserved. The final tuning (D0051) lands at
  `local y=(-38.7..38.7) child offset=38.7`.
- The asset-derived estimate of 100 units/m made a 1.70 m character visibly
  too large against the map. It was corrected first to 65, then to
  `UNITS_PER_METRE = 45.5` (D0051), so `PLAYER_HEIGHT = 77.35` and
  `PLAYER_RADIUS = 15.93`. `CHARACTER_SCALE` becomes `77.35 / 46.56 = 1.66`.
- `STEP_HEIGHT = 35` and `LAYER_TOLERANCE = 60` stay absolute. They describe
  stair treads and the ground layer ceiling, not the actor, and scaling them
  down with the player would make stairs unclimbable.
- `WALK_SPEED` landed at 170 units/s after a further 15% reduction (D0051).
- Consequence, measured: overhead colliders rose from 20/51 to 25/51 (a
  shorter actor passes under more geometry). The layered-ground result is
  unchanged (145 of 158 upper layers still ignored), because it depends on
  `LAYER_TOLERANCE`, not on player height.
- Verified on eld/urg/adl/rou: exit 0, 22 workspace tests green.

## 0051 Final placeholder tuning and client layout

- One more visual correction: capsule 30% smaller (`110.5 -> 77.35` units,
  radius `22.75 -> 15.93`) and walk another 15% slower (`200 -> 170`).
  Visual and collision stay equal, `foot gap = 0.0`.
- `docs/CLIENT_LAYOUT.md` now records the full client folder map
  (`reschar`, `resctrl`, `reseffect`, `resitem`, `resmap`, `resmenu`,
  `ressound`, `shader`, `Skin`, `LuaScript`, `miles`) and the external
  reference `https://fiesta-wiki.com/`.
- Wiki covers game data (4908 mobs, items, skills, classes, quests) but
  mob pages carry no model filenames, so the `reschar` mapping still has to
  come from SHN tables (M5).
- This is the closing M4 tuning; M2 is the next work item.

## 0052 M2 scope and data-bind A/B switch

- M2 was marked done because one `Fighter-m` renders. Corrected: `reschar`
  is the whole actor corpus. See `docs/M2_RESEARCH.md` for the full survey
  (18.897 files, 796 folders, 3738 NIF, 8833 KF, 790 KFM; 751 of 796 folders
  have the canonical 1 NIF + 1 KFM + KF shape).
- The preview's legacy bind (`build_skin_part(..., Mat4::IDENTITY, false)`)
  is the same defect D0039 fixed for map props. Switching needs three
  changes together: `data_bind = true`, `apply_transform = false` for
  skinned parts (the stored NiSkinData constant already contains the
  geometry-to-root transform, so baking `geom.av` on top applies it twice),
  and a real `geometry_world` for the fallback branch.
- `NIF_DATA_BIND=1` is an opt-in A/B switch, default stays legacy. It changes
  exactly one variable so both paths can be compared live before the legacy
  path is removed.
- A/B evidence on `Fighter-m.nif`: same 9 parts / 2341 tris, bounds
  essentially unchanged (center 23.199 -> 23.429, extent 58.26 -> 58.41),
  no spikes. The bind deviation rises to 5..55 in data-bind mode, which is
  the authored skin-to-root constant (D0039), not an error.
- `--debug` now prints the bind mode next to the deviation, because the
  legacy path aims at identity while data-bind deliberately does not.
- Preview screenshots are single-colour in the headless run (lighting), so
  the visual verdict is still open; the numeric comparison is not.

## 0053 M2 course and the SHN mapping key

- Decision: finish `Fighter-m` first, then widen to the rest of `reschar`.
  A clean player model is the base for every other actor, not the other way
  round. The `NIF_DATA_BIND=1` A/B switch (D0052) is the first step; its
  numeric comparison passed, the visual verdict is still open.
- `MobInfo.shn` opened with `Fusion Data Editor v21.0.0` resolves the mapping
  question: column **`InxName` = `reschar` folder name**. Sampled rows
  `Slime`, `MushRoom`, `Imp`, `Crab`, `Honeying`, `HungryWolf`, `Ratman`,
  `Boar`, `Boogy`, `MaraCrew`, `MaraSailor` all have a folder and an
  eponymous NIF (12 of 14 rows have a folder). `Phino` has a folder but no
  `Phino.nif`; `PhinoFile`/`MaraBite` have none, so the SHN is authoritative
  and string equality on the folder name is not enough.
- Other columns: `Size` 1000, `AbsoluteSize` 200, `WalkSpeed` 20-50,
  `RunSpeed` 95-115, `IsNPC`, `IsPlayerSide`, `WeaponType`, `ArmorType`,
  `GradeType`, `Type`. A separate `NPCViewInfo.shn` tab exists. These are a
  better source for world scale and movement speeds than the visually
  tuned `D0048`-`D0051` constants; revisit when M5 lands.
- `docs/M2_RESEARCH.md` corrected: SHN payloads are encoded (raw scans and
  single-byte XOR find no column names) but decodable with the editor, so
  the earlier "no readable mapping" statement was too pessimistic.
- `STATUS.md` compacted into a session start brief.

## 0054 COMPACT as asset root, and the SHN format decoded

- The asset tree was rebuilt as a merged "newest version wins" client:
  `C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Client` (34.994 files / 5,4 GB)
  plus `COMPACT\Server` (1.806 files / 462 MB). The former Full Client and
  NA2016 trees no longer exist. `Legacy\HK 2008` (the original 2008 release,
  12.334 files) is an archive, `Legacy\Hunter Kingdom Files` a second one.
  The TW2008 client under `Downloads/` is still alive.
- `maps/manifest.ini` was repointed to `COMPACT/Client`; all eight map
  sections previously pointed at dead roots (`mapreport eld` exited 5 with
  "SHMD not found"). The `_normal`/`_winter` sections are kept as slots for
  future A/B comparisons, `rou_tw2008` keeps its live TW2008 root. Verified
  Eld/Adl/Rou/Urg/Bera SHMD and minimaps exist under COMPACT.
- Client `.exe`/`.dll` are gone (0 files), Server still has 22. HK 2008
  Client keeps only `d3dx9_25.dll` and `Mss32.dll`, runtime libraries, not
  game logic. The offline client needs none of them.
- SHN payloads are **not** single-byte XOR. `github.com/skeleten/SHN-Editor`
  (MIT, `SHNFile.cs`) documents a rolling XOR key derived from the byte index;
  that is why the earlier sweep found nothing. Full layout, type map and
  verified table inventory in `docs/SHN_FORMAT.md`. Decoder verified on
  `MobInfo.shn`, `MobViewInfo.shn`, `NPCViewInfo.shn`, `HairInfo.shn`,
  `FaceInfo.shn`, `ClassName.shn`, `ChrBasicEquip.shn`, `ActionViewInfo.shn`,
  `MapInfo.shn`, `TownPortal.shn`, `MapLinkPoint.shn`, `Riding.shn` and the
  HK 2008 `MobInfo.shn`. M5 is now implementation, not reverse engineering.
- Correction to D0053: the row is `PhinoFlie`, not `PhinoFile`. Its folder
  contains `Pinoplee.nif`. The real model key is `MobViewInfo.FileName`,
  which differs from `InxName` in 2388 of 2878 rows; 2875/2878 have a
  `reschar` folder, 2632 an eponymous NIF. The generic loader must resolve
  via `FileName` plus the folder's real NIF or the KFM, never by string
  equality on the mob name.
- `ClassName.shn` `acPrefix` = `Fig` explains the `Fig-m_` KF prefix.
  `ChrBasicEquip.shn` `MSetNo`/`FSetNo` 200/1 explains why class KFMs point
  at `set200.nif` / `set001.nif`. Those NIFs live inside the class folders,
  not at the `reschar` root, with mixed case (`SET001.nif` vs `set200.nif`).
- `NPCViewInfo.shn` has the 29-column equipment slot set, `HairInfo.shn` the
  real hair part model names, `MapInfo.shn` 138 maps with `RegenX/Y` and
  `Sight` 1600. These replace the guessed `--head`/`--hair` attachments and
  give authored values instead of the visually tuned `D0048`-`D0051`
  constants. Revisit the constants when `fiesta-shn` lands.
- HK 2008 NIF versions: 3140 x 20.0.0.4, 218 x 10.2.0.0, 8 x 10.1.0.0,
  the same mix as COMPACT (9045 / 185 / 7). The archive is a smaller
  snapshot, not a different format, so the existing parser covers it.
- `Fusion Data Editor 21.0.0` is now at
  `C:\Users\Fuchs\Downloads\Fiesta\SHN EDITOR\Fusion Data Editor.exe`.

## 0055 NIF preview screenshots need about 400 frames

- Symptom: `--nif` preview screenshots at `--capture-frame 120` were a single
  flat colour, the clear colour, while map screenshots at the same frame count
  rendered correctly.
- Ruled out with evidence: camera (a green control cuboid at the camera target
  rendered at frame 120), material (`--solid` with `unlit` on and off stayed
  flat), mesh AABB (`mesh.get_aabb()` returned a valid box inside the frustum,
  skinned bounds finite) and the screenshot pipeline (`--demo` rendered 78,187
  distinct colours at frame 120).
- Cause: the nine NIF meshes and their DDS textures reach the render world
  later than a single primitive. The screenshot fired before that upload. At
  `--capture-frame 400 --exit-frame 420` all four variants render.
- Evidence: `screenshots/m2/ab_long_*.png` at 400 vs `screenshots/m2/ab_*.png`
  at 120 (15,060 bytes, one colour).
- Workaround, no code change: use 400/420 for NIF previews, keep ~120 for maps.
  The frame counter is correct, only the chosen instant was early. A robust
  trigger would wait on asset events, which is separate work and not needed yet.

## 0056 Data bind is the only skinning path, plus single LOD group

- Visual A/B verdict: **data bind**. `bone_world * NiSkinData.bone_transform`
  (D0039) is now the only skinning path for both the preview and
  `build_nif_parts`. The legacy skeleton-bind branch, the `data_bind` and
  `geometry_world` parameters of `build_skin_part`, the `NIF_DATA_BIND` A/B
  switch and the bind-deviation debug output are removed. Skinned parts keep
  raw vertices (`apply_transform = geom.skin < 0`) because the stored constant
  already contains the geometry-to-root transform.
- Reason: with animation the legacy path tears the limbs apart, the same
  failure D0039 documented for map props. Numerically the A/B was close
  (extent 58.26 vs 58.41, no spikes), so only the animated visual decided it.
- `Fighter-m.nif` has a `NiBoneLODController` with `lods=3 shapes=3` and
  `NiBoneLOD#Skin#0#0#`, `#1#1#`, `#2#2#` groups. The preview used to draw all
  nine shapes at once, which showed doubled parts and inner faces. `setup` now
  reads `shape_groups[controller.lod]` (`active=0`, refs `[212, 204, 220]`)
  and renders only those. Triangle counts per group: 1212 / 673 / 456, so
  group 0 is the high-detail one. This also cuts the preview from 9 parts /
  2341 tris to 3 parts / 1212 tris.
- Map props are unchanged; they already use the data bind. Both mapreport and
  all four game-map runs still exit 0, 22 workspace tests green.

## 0057 Alpha property and backface culling in the character preview

- Symptom (user screenshot vs NifSkope): the body looked see-through from the
  front; sleeves, belly and chest showed their inner faces, plus dark scribbles
  that looked like a scarf.
- Ruled out: inverted face winding (0/164, 0/332 and only 12/716 triangles
  oppose their vertex normal), the DDS decoder (the loaded RGBA matches the
  raw DXT5; low-alpha texels carry valid red, mean RGB 173/9/8), and forcing
  alpha to 255 (byte-identical render, no change). `AlphaMode::Opaque` alone
  also kept the scribbles, `cull_mode: None` kept the inner faces.
- Cause: `Fighter-m.nif` has `NiAlphaProperty flags=0x3AEC threshold=30`, i.e.
  blending **off** and alpha **test** on. The preview hardcoded
  `AlphaMode::Blend` and `cull_mode: None`, so low-alpha dark texels were
  blended over the dark background and backfaces were drawn. `Body.DDS` is
  DXT5 with 5196 alpha-0 texels (about 8%).
- Fix: `alpha_mode_for(nif, geom)` derives the mode from `NiAlphaProperty`
  (Add / Blend / `Mask(threshold/255)` / Opaque). It replaces the inline
  duplicate in `build_nif_parts` and is now also used by `setup` and
  `add_attachment`, so head and hair get the same treatment. The preview uses
  `cull_mode: Some(Face::Back)`, matching NifSkope and the user's verdict.
- Verified: `screenshots/m2/ab_shipped-tex.png` is byte-identical to the
  `Mask(30/255)` probe, clean red shirt, no inner faces, no scribbles.

## 0058 Default outfit sets, NiCamera and the variable root trailer

- User finding, verified against `ChrBasicEquip.shn` (6 rows, columns
  `ChrClass`, `MSetNo`, `FSetNo`): `ChrClass` 0-3 → 200, 4-5 → 1. Fighter,
  Cleric, Mage and Archer wear `set200.nif`, Joker and Sentinel `set001.nif`
  when nothing is equipped. Those files are exactly the NIFs the class KFMs
  name (`Fighter-m.kfm` header: `set200.nif`, root `Bip01`, 212 `.kf` refs).
  The first four class folders contain both set files, Joker/Sentinel only
  `set001.nif`; every folder has about 33 `set*.nif` variants.
- `Fighter-m\set200.nif` is a complete skinned outfit with its own preview
  scene: 626 blocks / 25 types, 163 `NiNode`, 56 skin triplets, 36
  `NiTriShape`, 12 `NiTriStrips`, 13 embedded textures, 3 `NiCamera`, 4
  `NiPointLight`, 1 `NiDirectionalLight`, 1 `NiBoneLODController`.
- `NiCamera` was the last blocker for these files. Layout verified byte-wise
  on block 47 at offset 19162: `NiAVObject`, `flags u16`, six frustum floats
  (-0.09/0.09/0.09/-0.09/1.0/5000.0), `orthographic u8`, four viewport
  floats, `lod_adjust f32`, `scene i32`, then two counts with their refs.
  The block is 140 bytes and the next `NiNode` (`Haduri01.Target`) starts at
  exactly 19302. All three cameras in the file have the same length. Added a
  no-op `Block::Camera` that parses these fields without evaluating them.
- After that, a second, previously invisible defect appeared: the parser
  assumed a fixed 8-byte footer `[1,0,0,0,0,0,0,0]` (one root). The set
  files declare four roots (`0, 47, 53, 59`, i.e. the scene root and the
  three cameras), so the trailer is `u32 num_roots` plus `num_roots` `i32`
  refs (20 bytes here). `Nif` now stores `footer: Vec<u8>` and `roots:
  Vec<i32>`; the check validates the count and every reference against the
  block count. The normal one-root case still passes.
- Result: all 13 default-outfit sets plus `E_Snowman.nif` parse with
  `body parse OK`. Full `COMPACT\Client` sweep: 9214 / 9236 bodies (99,76%,
  up from 99,49%), 7 unsupported (down from 29) and 15 broken. `NiCamera`
  disappeared from the unsupported list entirely. `NifError::BadFooter`
  now carries `Vec<u8>` so variable trailers can be reported.

## 0059 KFM parser, outfit sets and the camera question

- User knowledge, confirmed in the assets: `set*.nif` are swappable outfits.
  They replace torso (with arms), feet, legs/hips and head. `set200.nif` is the
  base body worn when nothing is equipped; `set001.nif` is Joker/Sentinel's
  base (D0058). `Fighter-m` has 33 `set*.nif` variants; `set200.nif` is
  1,158,383 bytes while other sets are 250-400 KB. Attachment slot nodes in
  `set200.nif` are `Bip01 Head`, `Eye`, `Mouth`, `HairLink`, `HatAcc`,
  `FaceLink`, plus `Bip01 Ponytail*` chains.
- Implemented `fiesta_nif::parse_kfm` for Gamebryo KFM 2.0.0.0b, using
  niftools `kfm.xml` as the layout reference (like Gamebryo 2.6 for NIF).
  Header line, unknown byte, NIF file name, master bone, four unknown
  scalars, `num_animations`, one `Animation` per entry, final unknown int.
- Three Fiesta deviations, each verified byte-wise and against all 964 KFM
  files in `COMPACT\Client`:
  - `Num TextKeyPairs` (inside a `Transition` with `Type != 5`) is followed by
    that many 8-byte pairs (`i32` event code, `f32` time). `kfm.xml` documents
    only the count. `Fighter-m.kfm` has 83 such pairs.
  - `IntermediateAnim` is two sized strings (`end`, `start`), not the
    `int + SizedString` from `kfm.xml`. Found in `Archer-m.kfm` animation 124.
  - Two files use `1.2.4b` (e.g. `EldGaianBjurin.kfm`). That version has no
    unknown byte after the header and an extra `Name` per animation
    (`NormalStand`, `Greeting`, ...), matching the `ver1`/`ver2` bounds in
    `kfm.xml`. Both versions are supported.
- Numbers: `Fighter-m.kfm` = 212 animations, 44,730 transitions, 83 text key
  pairs, final int 0, EOF exactly at 436,443 bytes. Full sweep: 964/964 KFM
  parse, 8,290 animations, 962 x 2.0.0.0b + 2 x 1.2.4b.
- Integration: `--kfm <file>` loads the manifest, `--event-code <n>` selects
  the animation (`101010` stand, `201020` walk, `805009` dance), `--kf` stays
  as an explicit override. `nifdump --kfm` lists animations,
  `nifdump --sweep-kfm` parses a whole client tree. `Kfm::by_event_code` and
  `by_name` are the lookup helpers. The manifest's `nif` reference is logged
  separately because it names `set200.nif` while the preview still renders
  `Fighter-m.nif`.
- Camera answer with evidence: `set200.nif` has three `NiCamera` blocks
  (`Haduri01/02/03`, each with a `.Target` node) plus `Haduri Light`
  (4 `NiPointLight`, 1 `NiDirectionalLight`). The transform controllers point
  at `Bip01` (target 3), not at the cameras, and all three cameras are
  declared as roots in the trailer. These are static character-select /
  paperdoll angles, not the in-game camera. Effect NIFs such as
  `Claude_Enter.nif` do pair `NiCamera` with `NiTransformController` (23.33 s),
  so camera moves exist but need their own controller-to-camera pass. M4 keeps
  the Bevy orbit camera; the Haduri angles belong to a future M9 select
  screen, and the effect cameras to M2.7.
- Deliberately deferred as M2.11: evaluating the 44,730 transitions,
  intermediate anims and text keys for blending, attack chains and return to
  stand. Parsing them is done, playback is not.
- Verified: 5 `fiesta-nif` unit tests green, full workspace build clean,
  `nifdump --sweep-kfm` exit 0, three event codes rendered to distinct poses
  (`screenshots/m2/kfm_*.png`), `mapreport` on eld/rou/urg/adl exit 0.

## 0060 KFM transitions, blending, combos and return to stand

- The KFM transition table is a complete N x N matrix, not a sparse graph.
  `Fighter-m.kfm` has 212 animations, each with exactly 211 transitions, no
  self-transitions, and every target is a valid animation event code. That is
  44,730 authored transition rules.
- `kind` semantics, measured over the whole file: 39,041 x `5` (hard cut, no
  extra fields), 4,058 x `2` (blend), 1,569 x `0` (mostly duration 0.0),
  62 x `3`. Blend durations are 0.05 / 0.1 / 0.15 / 0.2 / 0.25 / 0.3 s, with
  1,159 entries at 0.0. `kind == 5` or `duration < 0.001` is treated as a hard
  cut so a sub-millisecond duration does not produce a fake one-frame blend.
- `IntermediateAnim` has two events (`end`, `start`) in some files, but is
  empty in all 44,730 transitions of `Fighter-m.kfm`. Text keys occur in 83
  transitions, all with time `-1.0`, codes 803300 (32), 801100 (32), 706800
  (7), and 5/3/1 (4 each).
- Text-key chains are evidenced: `KnockBackA1` (403000) fires `5`, and `5` is
  `KnockBackA2`; `B1` (404000) fires `3` = `B2`; `C1` (405000) fires `1` =
  `C2`. `ActSitKeep` (801700) fires 801100, which is the `stand` code in
  `ActionViewInfo.shn`. The successor interpretation is applied only when the
  fired code is a real animation in the manifest; otherwise it stays an event.
  The exact meaning of 803300 / 706800 and of time `-1.0` remains M2.12.
- `ActionViewInfo.shn` (105 rows) maps UI actions to `nEventCode` (801000 sit,
  801100 stand), `nAfterCode` (801700 after sit) and `LinkActionIndex`
  (stand links back to row 6, sit). Full wiring is M2.12.
- Implementation: `game/src/animation.rs` holds `AnimationController` and
  `blend_pose` (translation/scale lerp, quaternion slerp, bones present on
  only one side keep their value). `KfmPlayback` is a separate Bevy resource
  so `animate` can borrow playback and scene together. `finish()` priority:
  text-key successor, next queued combo stage, return to stand, loop.
- CLI: `--combo <c1,c2,c3>` queues stages, `--return-code` sets the fallback
  (default 101010 = `NorStd_One`), `--play` is required for playback.
- Verified chains: `101010 -> 301010 -> 302010 -> 303010 -> 101010` (attack
  combo), `101010 -> 102010 -> 806008 -> 101010` with 0.200 s and 0.300 s
  blends logged start to finish, and `403000 -> 5 -> 101010` (text-key chain
  without an explicit combo). Screenshots `screenshots/m2/kfm_combo.png` and
  `kfm_201020.png` show intact poses during playback.
- Three new unit tests cover `blend_pose` (translation, rotation, scale,
  one-sided bones, clamped factor). Workspace: 30 tests green, build clean,
  `mapreport` eld/rou/urg/adl exit 0, KFM sweep 964/964 still green.
- Roadmap: 60 slices, M2.11 done, M2.12 open.

## 0061 SHN reader, registry and the calibration boundary

- Decision: M5.1 comes before M2.12 and M5.5. `ActionViewInfo.shn` is
  exactly the table M2.12 needs, and the same reader unlocks M2.6, M2.3,
  M4.5, M6, M7 and the server-side rules. The COMPACT tree holds 479 SHN
  files that were unusable before.
- New crate `crates/fiesta-shn` with `tools/shndump` as CLI. Layout per
  `docs/SHN_FORMAT.md`: 32-byte crypt header, `u32` total length, rolling
  XOR payload (symmetrical, so the same routine encrypts for unit tests),
  `u32` header/count/length/columns, 48-byte column descriptors, typed
  rows with a `u16` marker. `2 + sum(lengths) == record_length` held for
  every parsed table.
- Two shipped column types are not in `SHNFile.cs`: type 10 (4 bytes,
  `ItemMerchantInfo.Map`) and type 29 (8 bytes, `AuctionCost`,
  `ItemActionCondition`, `ItemActionEffect`). Read as `u32` / `u64`.
  Type 26 is a fixed `length`-byte field cut at the first NUL, not an
  unbounded C string; that keeps row offsets exact.
- Ten tables (`KingdomQuestDesc`, `MIDDesc`, `NpcDialogData`, ...) append a
  raw text pool after the typed rows. `ShnTable::tail` stores it instead of
  rejecting the file; decoding is M5.2. Strings use lossy UTF-8 for now, so
  ASCII identifiers are exact and CP949 / Big5 names are not.
- Full `COMPACT` sweep: **475 / 479 files (99.2%)**, 357 unique tables,
  229,986 rows, 3,219 columns, 10 text pools. Four deliberate outliers:
  three `QuestData.shn` copies in a different container format, and
  `AuctionCost.shn` which declares 38 records of 11 bytes but only carries
  114 bytes of row data.
- M5.3: `ShnRegistry` over client `ressystem` and server `9Data/Shine`;
  `ShnGameData` loads 15 tables at startup, `--shn-root` overrides the root.
  `row_by_str` / `numeric` / `mob_speed` / `map_spawn` / `map_sight` are the
  lookup helpers. `shndump --sweep / --tables / <file>` is the diagnostic.
- M5.4 calibration, deliberately partial. `--debug` logs the authored
  values: `MapInfo` Rou `RegenX/Y = 5323/4501`, `Sight = 1600`,
  `MobInfo` Slime `WalkSpeed/RunSpeed = 30/104`, `AbsoluteSize = 200`.
  `--shn-spawn` sets the camera target opt-in to the authored spawn
  (Fiesta `(x, y)` to Bevy `(x, z, -y)`, height from the terrain sampler):
  Rou becomes `(5323, 744, -4501)` instead of the geometric prop centre
  `(6376, 744, -7464)`.
- **The M4.3 constants were NOT replaced.** `AbsoluteSize = 200`,
  `WalkSpeed = 30` and `Sight = 1600` have no proven relation to
  `UNITS_PER_METRE = 45.5` or `WALK_SPEED = 170`. Blindly overwriting a
  guessed constant with an uninterpretable number would be worse than the
  guess. M5.4 stays open until an original size/speed reference exists.
  This is the one place where "calibrate now" was deliberately refused.
- M5.2 (CP949/Big5), M5.4 (units), M5.5 (wiring) remain open.
- Verified: 5 `fiesta-shn` unit tests (roundtrip, all column types, empty
  table, bad inputs), 35 workspace tests green, build clean, `mapreport`
  eld/rou/urg/adl exit 0, SHN sweep 475/479, KFM sweep 964/964 unchanged.
- Roadmap: 60 slices. M5.1 and M5.3 done, M5.4 in progress.

## 0062 SHN text codepages: CP949 and Big5

- `fiesta-shn` now decodes text columns through `encoding_rs` (0.8.44).
  `ShnEncoding` supports `Cp949` (EUC-KR / Windows-949, the 2016 client),
  `Big5` (HK 2008), `Utf8` and `Latin1`. Default is CP949, matching the
  canonical COMPACT client. `parse_shn` keeps the default; the explicit
  entry point is `parse_shn_with_encoding`, and `ShnRegistry::with_encoding`
  carries the codepage for a root.
- CLI: `shndump --encoding cp949|big5|utf8|latin1`, `--shn-encoding` in the
  game. `ShnTable.encoding` records what was used.
- Evidence: CP949 bytes `BD BD B6 F3 C0 D3` decode to the Korean name for
  Slime; Big5 bytes `A5 76 B5 DC A9 69` decode to the traditional Chinese
  name (U+53F2 U+840A U+59C6). The HK 2008 `MobInfo.shn` name column
  contains exactly those Big5 bytes.
- Measured over the real tables: COMPACT `MobInfo` with CP949 gives 0
  replacement characters and 47 Hangul code points. HK 2008 `MobInfo` with
  Big5 gives 0 replacement characters and 3,113 Han code points. The same
  HK file read as CP949 produces 618 replacement characters, which is the
  proof that Big5 is the right codepage for the archive.
- Sweeps: COMPACT still 475/479 with CP949; HK 2008 98/101 with Big5. The
  remaining HK failures are the same structural outliers (QuestData and
  friends), not text decoding.
- Three new unit tests: CP949 vs Big5 on the same bytes, Big5 from the HK
  release, and codepage name parsing. Workspace: 38 tests green, build
  clean, `mapreport` eld/rou/urg/adl exit 0.
- M5.2 done. M5.4 (units) and M5.5 (wiring) remain.

## 0063 ActionViewInfo wiring and the text-key priority

- `AnimationController` now takes the 105 `ActionViewInfo` rows as a
  `HashMap<String, ActionInfo>` and exposes `play_action(name)`. CLI:
  `--action sit`, `--action stand`, `--action PenaltyStand1`, ...
- `ActionInfo` is `event_code` (`nEventCode`), `after_code` (`nAfterCode`) and
  `link_index` (`LinkActionIndex`). `play_action` prefers `nEventCode` and
  falls back to `nAfterCode` when a class KFM does not contain the start code.
  `nAfterCode` becomes the controller's return code, so the hold animation is
  entered and looped.
- Measured rows: `sit` = 801000 / after 801700, `stand` = 801100 / after 0,
  `PenaltyStand1` = 803300 / after 0. KFM names: 801000 `Emotion_ActSit`,
  801100 `Emotion_ActStand`, 801700 `Emotion_ActSitKeep`, 802800
  `Emotion_BowKeep1`, 803300 `Emotion_PenaltyStand1`, 706800 `S_Neglect`.
  An earlier note claimed Fighter-m had no 801000; that was a bad filter in
  the survey, the animation exists.
- `finish()` priority is now: queued combo stage, hold/return loop, text-key
  successor, return to stand. The hold loop comes before the text key on
  purpose: `ActSitKeep` carries a text key to `ActStand` for the case where
  something transitions away from it, but while it is the active return
  target it must keep sitting. This also keeps the KnockBackA1 -> 5 -> A2
  chain working, because that animation is not the return target.
- Verified playback: `--action sit` runs 805009 -> 801000 -> 801700, then
  loops with no further transition. `--action stand` runs 801100 -> 101010
  with a 0.1 s blend. `--action penaltystand1` runs 803300 -> 101010 with a
  0.2 s blend. `--debug` lists all 105 actions.
- Text-key interpretation is now consistent: the `*Keep*` animations point to
  their `*Stand*` counterpart (801700 -> 801100, 803200 -> 803300), the
  KnockBack starters point to the next stage (A1 -> 5 = A2). The `-1.0` time
  is read as "on transition", not as a negative timestamp.
- 38 workspace tests green, build clean, `mapreport` eld/rou/urg/adl exit 0.
- M2.12 done. Remaining: M5.4 units, M5.5 wiring, M2.3 attachments, M4.4.

## 0064 HairInfo attachments

- `--hair` now accepts a `HairInfo` selector instead of only a file path:
  `base_hair01`, `Wolf Cut` or an ID. A path that exists stays a path.
- Resolution rules, verified against Fighter-m: `HairInfo` has one column per
  class (`fighter`, `archer`, `cleric`, `mage`, `Joker`, `Sentinel`) and a
  gender value (`1` male, `2` female). Model names use a `_S_` prefix that is
  not part of the file name; the `_S` / `_L` suffix is the gender variant and
  a class folder ships only its own variant. `-` means the part is absent.
- `ShnGameData::hair_paths` maps the class folder (`Fighter-m`) to the column
  and gender, finds the row by `IndexName`, `HairName` or `ID`, strips `_S_`,
  and keeps only parts that exist as `<name>.nif` in the class folder.
- Verified: `base_hair01` / `Wolf Cut` resolves to `Hair000_Front_L`,
  `Hair000_Bottom_L`, `Hair000_Top_L` (3 parts, 6 parts total with the body)
  and the screenshot `screenshots/m2/hair_base_hair01.png` shows the hair
  seated on the head. `base_hair00` resolves to the Hair001 set. The hair is
  grey because the base texture is grey; per-character `HairColor` tinting is
  future work.
- `--head Face001.nif` loads (2 parts) but the face is not visible. Fighter-m
  ships `Face001.nif`, `Face002.nif` and 52 `fighter-m-face*.dds`; `FaceInfo`
  has `FM` 0-2 and `FT` 0-51. The face attachment sits on `Bip01 Head` like
  the hair, which does render, so the remaining problem is the face model
  orientation/bind, i.e. M2.4. No guessing without the frontal/profile
  reference the user still has to supply.
- Slice split: M2.3 is now "hair attachments" (done); the face/head slot is
  M2.13, blocked on M2.4. `NPCViewInfo` equipment is part of the generic
  actor loader M2.6.
- 38 workspace tests green, build clean, `mapreport` eld/rou/urg/adl exit 0.

## 0065 Generic actor resolution and render framing

- `--actor <name>` resolves through `MobViewInfo`: `InxName` or `FileName`
  to `client/reschar/<FileName>`. The NIF is the eponymous file, otherwise
  the first `.nif` in the folder; the KFM is `<FileName>.kfm`,
  `<nif stem>.kfm`, otherwise the first `.kfm`. This handles the known
  mismatches: `Phino` -> `Phino/Pino.nif`, `MushRoom` -> `MushRoom.nif`.
- Start clip selection: an explicit `--event-code` wins, otherwise the first
  animation whose KF name contains `idle`, `stand`, `wait` or `normal`.
  Without this the preview started on `knockback01`, which is the first entry
  in many mob KFMs. Verified: Slime -> `Slime_Bip01_Idle.kf` (101000),
  MushRoom -> `Mushroom_stand_Bip01_Stand.kf` (102000), Phino ->
  `Pino_Bip01_Stand.kf` (102000), HungryWolf -> `..._Stand.kf` (102000).
- Camera framing now uses the skinned positions, not `builder.bounds()`.
  The bind bounds were far off for several mobs: Phino went from
  `(0, -6.5, -0.3)` to `(0.7, 25.2, 3.4)`, Slime from 5.25 to 17.3 on Y,
  HungryWolf from -8.0 to 20.9. `screenshots/m2/actor3_*.png` show the
  correctly framed results. This is a real fix, not a workaround.
- Two render outliers remain and are not guessed at:
  - `MushRoom.nif`: skinned bounds are `-3.4e38`, i.e. NaN/Inf. The skin
    matrices or stored bone transforms for this file produce non-finite
    positions. The mesh loads (64 blocks, 1464 tris) but cannot be drawn.
  - `HungryWolf.nif`: finite bounds but the model renders 180 degrees
    flipped. Master bone is `Dummy01` (not `Bip01`); the stand KF is
    `HungryWolf_stand_Dummy01_Stand.kf`. Likely a root/bind rotation
    difference, needs a dedicated look.
- Deeper measurement on the two outliers: MushRoom has 21 bones with finite
  inverse-bind and finite world matrices (`bad_bind=false`,
  `bad_world=false`), yet the skinned positions collapse to `f32::MIN`.
  The corruption is therefore in the weight application or the weight sum,
  not in the stored matrices. HungryWolf has finite bounds and finite
  matrices; its flip is a model/KF root rotation around `Dummy01`. Both
  need a focused follow-up and are logged under `--debug`.
- Slime, MushRoom (geometry), Phino and HungryWolf all load and animate
  through the same code path. Slime and Phino render correctly.
- Slice split: M2.6 is actor resolution (done); the skin/orientation
  outliers are M2.14. 62 slices, 27 done.
- 38 workspace tests green, build clean, `mapreport` eld/rou/urg/adl exit 0.

## 0066 Head/hair orientation and preview orbit (superseded by 0067)

This slice is kept for the record. The calibrated 180 degree flip and the
`--head-lift` / `--hair-lift` constants were removed again in 0067, once the
authored link nodes in `set200.nif` were found. Do not reintroduce per-asset
tuning from here.

## 0067 Datalinks instead of tweaks (project rule) and the attachment rebinding

**Project rule, decided by Freddy 2026-11-27:** wherever the assets carry an
authored transform or reference, use that link. No own tweaks, no calibrated
constants, no per-asset overrides. This is the same line as 0039/0056 (skin
bind) and 0043/0047 (SHBD collision), now applied to every remaining layer.
A tweak is only acceptable when no data link exists, and then it must be
marked as such.

- `set200.nif` is the base body the `Fighter-m.kfm` points at. It carries
  `FaceLink`, `HairLink`, `HatAcc`, `Eye` and `Mouth` as children of
  `Bip01 Head`, each with its own authored local transform. `Fighter-m.nif`
  has only 3 head children and none of these links.
- Both NIFs have an identical `Bip01 Head` rotation
  `[0.997,0.022,-0.069; -0.035,0.978,-0.206; 0.063,0.208,0.976]` and
  `t=(2.49,0,0)`, so the set's link matrices compose with our skeleton
  without any conversion.
- All five links share the same rotation
  `[0,-0.084,0.996; 0,-0.996,-0.084; 1,0,0]`. That is exactly the transform
  the old `post_rotation` tried to guess with a target basis, a 90 degree
  tilt and a 180 degree flip.
- `Rigid` now stores `link_local: Mat4` and `rigid_positions` computes
  `worlds[bone] * link_local`. Attachments follow the KF animation through
  the same path as skinned parts. `post_rotation`, `basis`, `flip`, `tilt`,
  `--head-lift` and `--hair-lift` are gone.
- Measured, no calibration: with the link matrices the face lands at world
  `Y -5.23..0.56`, `Z 43.68..51.08` and the hair at `Z 43.12..54.61`.
  The hand-calibrated 0066 values were `Y -5.06..0.65`, `Z 40.52..47.89`
  plus lifts 3 and 7, i.e. within one unit. The authored link reproduces the
  tuning the screenshots had to find.
- Visual result: `link_front.png`, `link_side.png`. The front strand now
  falls into the face, the face sits higher, the brows are above the eyes.
  All three points from Freddy's direct comparison resolved at once.
- Texture link: attachment NIFs name textures they do not ship
  (`Face001.nif` -> `1.tga`, `Hair000_*` -> `elf-f-hair000.dds`, plus a
  detail `.tga` with a broken CP949 name). `set200.nif` carries the same
  names as embedded `NiPixelData`. `rig_set_texture()` resolves an external
  reference to that embedded block by file name, falling back to the
  external file only when no match exists. `--debug` confirms the embedded
  256x256 hair textures and `fighter-m-face000.dds` are loaded.
- `--rig-set <path>` overrides the set used for links and textures. Default
  is `set200.nif` beside the body NIF, falling back to `set001.nif`. Later
  this should come from `ChrBasicEquip` instead of a file-name default.
- The hair is still grey because `elf-f-hair000.dds` is a grey base texture.
  The colour comes from character `HairColor`, another data link that is not
  wired yet. Likewise `FaceInfo` FM/FT variants are mapped but not selected.
  No tint constant was added.
- `nifdump` now prints each `NiNode` rotation matrix, which is how the link
  transforms were found.
- 38 workspace tests green, build clean, `git diff --check` clean.

### 0066 details (historical, superseded by 0067)

- M2.4 is resolved. Freddy supplied the missing reference by orbiting the
  character himself: the neck pointed up and the face pointed at the back,
  for both `Face001.nif` and the three `Hair000_*` parts. He asked for two
  180 degree turns and a small lift for the hair only.
- Root cause, measured instead of guessed:
  - `nifdump --parse --blocks --types --trace` on `Face001.nif` and
    `Hair000_Front_L/Bottom_L/Top_L.nif`: all `NiNode` transforms are
    identity (`t=(0,0,0) s=1`), and every `NiTriStrips` `av.rotation` is
    the identity matrix. The node hierarchy is not the cause.
  - All four attachments share one `add_attachment` path and therefore one
    `post_rotation`. `--debug` printed the identical quaternion
    `Quat(-0.0297, 0.7067, 0.0297, 0.7063)` for all of them. That rotation
    was built from a guessed axis convention
    (`target = Mat3::from_cols(X, Z, -Y)`) plus a 90 degree X tilt.
  - Bounds before the fix put the face at world `Y -1.65..4.06` with the
    head bone at `Y=-0.50`, i.e. on `+Y`, the back side. Confirmed by the
    reference screenshots.
- Fix: two 180 degree turns around orthogonal axes collapse into one 180
  degree turn around the remaining axis. Here that is X, which inverts up
  (Z) and forward (Y) and leaves right (X) alone. Applied in world space as
  `flip * tilt * basis`, so it multiplies the existing orientation from the
  left. Bounds after the fix put the face at `Y -5.06..0.65`, the front.
- Lifts are separate world-space `Vec3(0, 0, lift)` offsets applied after
  the rotation in `rigid_positions` (`Rigid.offset`). Defaults calibrated
  by screenshot, not by guessing:
  - `--head-lift 3`: 0 leaves the chin in the collar, 6 and 9 detach the
    head from the neck. 3 sits on the neck.
  - `--hair-lift 7`: 5 leaves strands hanging into the forehead, 9 and 11
    make the hair float above the skull. 7 seats it on the crown.
  - Verified with `final_front.png`, `final_side.png`, `headlift_*.png`,
    `hairlift_*.png` in `screenshots/m2/`.
- M2.13: the face/head slot now renders. `FaceInfo` FM 0-2 / FT 0-51 and
  the 52 `fighter-m-face*.dds` are mapped but the texture variants and
  `HairInfo` `FrontTex`/`BottomTex`/`TopTex` (per-character hair colour) are
  still unwired, so M2.13 stays in progress.
- Preview orbit: the existing `orbit_camera` is map-only and follows the
  `Player` capsule, which does not exist in the character/monster preview.
  `PreviewOrbit` plus `orbit_preview_camera` now run in `PostUpdate` for the
  preview, rotating around the framed skinned centre. RMB drag orbits,
  wheel zooms proportionally, `H` toggles head/body focus, `R` resets,
  `Esc` quits. `--yaw` sets the start angle; `--demo` is guarded by
  `Option<ResMut<PreviewOrbit>>` because it spawns no such resource.
- `--debug` printed per-attachment `av.rotation`, `av.translation`,
  `post_rotation`, the head origin and base/skinned bounds at the time.
- The `post_rotation` was a documented workaround. 0067 replaced it with the
  authored `FaceLink` / `HairLink` transforms from `set200.nif`.
- 38 workspace tests green, build clean, `git diff --check` clean.

## 0068 set200 is the default body, Fighter-m is a side path

- `ChrBasicEquip.shn` (6 rows, `ChrClass`, `MSetNo`, `FSetNo`): classes 0-3
  use set 200, classes 4-5 use set 1. `Fighter-m.kfm` already points at
  `set200.nif`. `Fighter-m.nif` is not the runtime body.
- Decision (Freddy, 2026-11-27): stop polishing `Fighter-m.nif`. The default
  character is the class set, later resolved through `ClassName` and
  `ChrBasicEquip`. `Fighter-m.nif` stays as an alternate body only.
- Measured: `set200.nif` carries the outfit and the hair with textures, but
  its face plate is a `1.tga` placeholder with 1x1 pixels
  (`set200_datalink.png`). The real face is `FaceLink` plus `FaceInfo`, and
  the 52 `fighter-m-face*.dds` are external. That is the next datalink.
- Consequence for the character path, all from data: `--class <name>` ->
  `ClassName` -> `ChrBasicEquip` -> set NIF -> `HairInfo` / `FaceInfo`.
  Locations come from `MapInfo` and `MapLinkPoint`. The remaining map
  constants (`terrain_rotate_180`, `sky_scale`) go away once the authored
  equivalent is found in the map data.
- Implemented: `--class <name>` (for example `Fighter-m`) resolves through
  `ChrCreateEquip`/`ChrBasicEquip` to `reschar/<name>/set<200|001>.nif`.
  All 12 class/sex folders load: Fighter, Archer, Cleric and Mage on set
  200, Joker and Sentinel on set 1. No class-specific code.
- `ChrCreateEquip` also proves the class index order that `ChrBasicEquip`
  needs: 0 sword+shield (Fighter), 1 bow (Archer), 2 mace+shield (Cleric),
  3 staff (Mage), 4 double sword (Joker), 5 master blade (Sentinel). This is
  data, not an assumption. My earlier order (Fighter, Cleric, Mage, Archer)
  was wrong.
- `FaceInfo` grade 0 row plus the `FT_<class>_<sex>` column yields the real
  face texture and replaces the 1x1 `1.tga` face-plate placeholder in the
  set. Verified: `Fighter-m` -> `fighter-m-face000.dds`, `Cleric-m` ->
  `cleric-m-face001.dds`, `Mage-f` -> `mage-f-face003.dds`. The placeholder
  can be embedded (`set200.nif`) or external, both are matched.
- The ~180 degree question: the five links share
  `[0,-0.084,0.996; 0,-0.996,-0.084; 1,0,0]` under `Bip01 Head`. Its trace is
  -0.996, so the rotation angle is about 176 degrees. That is the offset the
  old code ignored at the head and tried to rebuild with `post_rotation`. The
  link carries it, which is why the wolf looks correct now.

## 0070 Interactive character preview

- `--browser` (alias `--interactive`) makes the preview keyboard driven. The
  scene is rebuilt when class, sex, face or hair change; an animation switch
  only retargets the KFM controller.
- `PreviewState` holds `nif`, `class`, `male`, `face_row`, `hair_row`, `anim`,
  `browser`, `rebuild`, `anim_dirty`. The old `setup` body became
  `build_preview`, so startup and rebuild run the same code.
- Data links, no hardcoded content:
  - class 1-6 -> `CLASS_NAMES` in ChrClass order (proven by ChrCreateEquip),
    body via `ChrBasicEquip` -> `set200`/`set001`.
  - face: `FaceInfo` row -> `FT_<class>_<sex>` -> `<class>-<sex>-face<FT>.dds`.
  - hair: `HairInfo` rows filtered by the class column and 1=male/2=female.
    Model names resolve in `Common/M|F` first (with the `_S_` prefix), then in
    the class folder. The set's embedded `#Hair...` nodes are skipped while a
    style is selected, which fixes D0069.
  - animation: the class KFM animation list; `--anim <index>` for tests.
- Keys: `1`-`6` class, `G` sex, `[` `]` face, `,` `.` hair,
  `Space`/`Backspace` animation, `H`/`R`/mouse orbit as before. The window
  title carries the current selection.
- Verified: `--browser` Fighter-m with `base_hair00` loads 3 hair parts and 7
  parts / 2106 tris instead of the embedded 10 parts / 2924 tris.
  `--anim 5` switches to 806008 `MH_Watch01`. `--class Fighter-m` without the
  browser now also resolves one style, so the seven-style stack from D0069 is
  gone.
- Still open: a Bevy UI panel (title bar for now), `HairColor` tinting and the
  `FaceInfo` FM face models.

## 0071 Browser fixes from the first interactive review

Freddy's first pass over the browser found five issues. Three are fixed and
verified, two are documented with their data links and remain open.

- **Animation did not play.** `Scene.play` was `args.play`, which is false
  without `--play`. It is now `args.play || state.browser`. Verified: with
  `--anim 5`, frames 400 and 410 produce different images, so the controller
  advances instead of holding one pose.
- **Hair and outfit vanished from behind.** Both the body and attachment
  materials used `cull_mode: Some(Face::Back)`. These are open sheets, so they
  disappeared when the camera orbited behind. Both are `None` now; the alpha
  mask from 0057 still hides inner faces. Verified with `verify_back.png`.
- **`base_hair020` rendered nothing.** That is `HairInfo` row 38 (browser
  index 18 for Fighter-m). It has no `Common/M|F` files, only two names
  (`Hair017_Bottom_S`, `Hair017_Top_S`) that are `#Hair...` nodes inside the
  set. `hair_styles()` now collects the row's model names, `hair_skip_set()`
  keeps matching style roots and `hair_keep_shapes()` exempts their highest
  `..._S00` LOD shapes from the BoneLOD and skinned-only filters. Two easy
  bugs found on the way: LOD children end in `_S00` (not `_00`), and the
  `Hair..._S00` child nodes also start with "Hair", so only `#Hair` roots may
  be classified as styles. Verified: 6 parts / 2396 tris and the style is
  visible in `fix_hair18.png`.
- **Open: different body size per sex.** No SHN carries a character scale.
  `RaceNameInfo` has only race names, `UseClassTypeInfo` only class flags.
  The size is in the NIF bounds: Fighter-m `extent 57.21`, Fighter-f `51.88`.
  `build_preview` recomputes `PreviewOrbit` from those bounds, but
  `insert_resource` is deferred and the rebuild happens in `Update`, so the
  first frame of a `G` switch may still use the old camera. Next step is to
  apply the orbit state immediately on rebuild. Not guessed away.
- **Open: two face mesh types.** `FaceInfo` has `FM_*` and `FT_*` columns per
  class and sex; `FM` is 0-2 and every one of the 12 class folders ships
  `Face001.nif` and `Face002.nif`. `FM=0` is the set's `1.tga` face plate
  (what we render today), `FM>0` selects a separate face mesh that must
  replace the plate and take the `FT` texture. Currently only `FT` is wired.
- Added `--face-row` and `--hair-row` as test hooks for reproducible
  screenshots.

## 0072 Hair texture resolution across archive folders

The archive does not keep a texture next to the NIF that names it. A hair NIF
stores the authored base name (`cleric-m-hair000.dds`), but the file may be
`_S_cleric-m-hair000.dds` in `Common/M`, or `_C_Hair000.dds` in
`reschar/Common`, or a detail layer in `reschar/HDetail`. `HairInfo` texture
columns omit the extension entirely (`_C_Hair000`).

- `resolve_texture_roots` now tries the name as authored, with `_S_` and `_C_`
  prefixes, with `.dds/.tga/.png` appended when missing, in the NIF folder,
  the client root, `reschar/Common`, `reschar/Common/M|F`, `reschar/HDetail`
  and the known map/menu texture folders.
- A last-resort index maps every texture under `reschar` (2894 files) by
  lower-case file name. It is built lazily on the first unresolved reference.
  This covers files that live in a different class folder than the part, e.g.
  `elf-f-hair000.dds`, which ships in all 12 class folders while the shared
  hair NIF sits in `Common/M`.
- Hair parts also take the `HairInfo` texture column that belongs to their
  model column (`FrontTex`, `BottomTex`, `TopTex`, `Acc1Tex`...). That name is
  tried before the NIF name. Three rows point at textures that are absent
  from the archive under the NIF name: row 40/46 use `Hair020.dds`, row 54
  uses `elf-f-hair.tga`. All three carry `_C_Hair000`, which exists.
- A missing texture is logged as `texture missing: <name> (referenced by
  <nif>)` instead of silently rendering white.
- Audit result after the change: every hair row of all 12 class-sex combos
  resolves its base texture. The remaining names from a raw string scan
  (`29428cd4.dds`) are unused leftovers, not texture blocks; `nifdump`
  shows only `elf-f-hair000.dds` and `25detail.tga` for those NIFs.
- Verified with `fix_hair09.png` (row 22, `_S_cleric-m-hair000.dds`),
  `fix_hair46.png` (male row 46), `fix_hair40f.png` (female row 40) and
  `fix_hair54f.png` (female row 54). Row 18 still renders 6 parts.

## 0073 Class and sex switch use the class KFM (size report explained)

Freddy reported that switching to female with `G` made the model look
stretched. Measured: the female body itself was correct. The cause was the
manifest. `build_preview` only ever read `args.kfm`, so after `G` the female
mesh was posed by `Fighter-m.kfm`; its skeleton rest and the male KFM pose
produced `extent 58.36 / center y 26.30`, while the direct `--class Fighter-f`
build with `Fighter-f.kfm` gives `extent 53.88 / center y 24.79`.

- `PreviewState` now carries `kfm`. `select_class()` (shared by the `G` key and
  the `--toggle-sex-frame` test hook) picks the KFM from the new class folder:
  `class_kfm(dir)` takes the single `.kfm` whose stem equals the folder name,
  case-insensitively (`Fighter-m.kfm` and `fighter-m.kfm` both exist).
- The live `G` switch now loads `Fig-f_Bip01_NorStd_One.kf` and produces the
  same bounds as the direct female build (`live_sex_f2.png`).
- `--toggle-sex-frame N` was added so the interactive rebuild path can be
  captured reproducibly, like `--face-row` / `--hair-row`.
- No scale is invented: men and women differ by their authored NIF geometry
  (D0071), not by a number in any SHN.

## 0074 FaceInfo FM 1/2 face meshes replace the set plate

- `FaceInfo` has `FM_<class>_<sex>` (0-2) and `FT_<class>_<sex>` per row.
  `FM=0` is the set's face plate; `FM=1/2` is `Face001.nif` / `Face002.nif`.
  All 12 class folders ship both meshes.
- `face_mesh()` reads the matching `FM` column and returns the NIF; `FM=0`
  returns nothing and the plate stays.
- When a mesh is used, the set shape that samples the `1.tga` placeholder is
  skipped. The face mesh binds to `FaceLink` like the hair parts (D0067); its
  skinned bounds match the hidden plate within 0.05 units, so no extra
  transform is applied.
- The row's `FT` texture is passed as the attachment texture, so `Face001`
  (whose own texture is the `1.tga` placeholder) gets
  `fighter-m-face004.dds` and `Face002` gets the texture its row names.
- `Face001/002.nif` also contain an `EyeShape` sibling: a closed-eye eyelid
  layer used for blinking. Rendering it puts a second eyelid above the painted
  eyes, and binding it to the `Eye` link drops it onto the chest. It is hidden
  for `FaceLink` attachments until the flip/visibility controller exists.
  This is marked as a fallback, not as a data link.
- Verified `face_fix1.png` (Face 1, FM=1), `face_fix4.png` (Face 2, FM=2) and
  `face_f_fix1.png` (female Face 1). `--face-row 0` still renders the plate.

## 0075 HairColorInfo drives the hair detail slot

`HairColorInfo` has 36 rows: `ID`, `IndexName`, `Name`, `ColorTextureName`,
`Grade`. `ColorTextureName` is a 1x1 texture in `reschar/HDetail`
(`01detail.tga` ... `36detail.tga`), i.e. a flat dye colour, not a pattern.

- Hair NIFs already contain that slot: `NiTexturingProperty` with
  `apply_mode = 2` (modulate) and `detail = 25detail_<CP949 suffix>.tga`. The
  archive dropped the suffix, so `resolve_texture_roots` now also tries the
  ASCII prefix up to `detail` plus the extension. That resolves every hair
  NIF's authored default (HairColor_25 "Dark").
- `detail_material` builds the existing detail material with two forms:
  maps keep `offset 0.5, gain 1` (`0.5 + detail`, neutral at 0.5); hair dye
  uses `offset 0, gain 2` (`detail * 2`). The gain follows from the textures:
  they are centred on 0.5 (e.g. `19detail` = 125,128,101) and no channel goes
  above 0.84, so a neutral dye cannot be 1.0.
- Hair shapes are recognised by their base texture name (contains "hair"),
  which covers set-embedded styles and the separate `Hair*` NIFs without a
  list of asset names.
- `C` / `V` cycle the `HairColorInfo` rows and wrap back to `None`, which
  keeps the authored `25detail` default. `--hair-color-row N` is the capture
  hook. The title shows the current colour name.
- The detail shader now sets `DETAIL_UV_B` in `specialize` only when the mesh
  layout has UV1, because hair meshes ship UV0 only and an unconditional
  `in.uv_b` failed shader validation. Maps still sample detail on UV1.
- Verified: authored default is dark hair (`color_default.png`), Aqua
  `color_0.png`, Blond `color_21.png`, Silver `color_25.png`; Eld map still
  renders with its detail layer (`map_detail_check.png`).

## 0076 On-screen selection panel

The browser wrote everything into the window title, which the OS clips and
which does not appear in a headless screenshot. A `Text` UI node with a
semi-transparent `BackgroundColor` now shows the same five lines (class/sex,
face row and name, hair row and name, hair colour, animation) plus the key
list. `preview_status_lines()` is shared by the title and the panel so the two
cannot drift. Only spawned with `--browser`; the map and one-shot previews are
unchanged.

## 0077 Blink: authored EyeShape visibility, own texture

`Face001/002.nif` contain an `EyeShape` sibling: an opaque skin patch with
closed lids and lashes, i.e. the blink frame. No flip controller exists; the
state is authored as `NiVisController` tracks in the KFs.

- `Kf` now keeps `visibility: Vec<(node, keys)>` parsed from
  `NiVisController` -> `NiBoolInterpolator` -> `NiBoolData`.
  `eval_kf_visibility` step-samples it. `data = -1` is the authored constant
  state from the interpolator (`EyeShape` is hidden that way in many action
  clips) and gets a single key at t=0.
- `add_attachment` renders `EyeShape` but starts it `Hidden`; `Part` stores
  its entity and visibility node. `animate` applies the active clip's track.
- `EyeShape` keeps its own `EyeShapeNNN.dds`. The `FaceInfo` `FT` override now
  only applies to the face mesh, not to the eyelid sibling. Before this the
  lashes sampled the face texture.
- Player stand KFs (`NorStd_One/Two/...`) carry no `EyeShape` track. The
  fallback repeats the authored closure from `HednisMan01_Bip01_Idle1.kf`
  (visible 0.300..0.367 s), looping every 4 s; the authored 2 s NPC loop read
  as rapid in the preview. Marked as a fallback, not a data link.
- `NIF_BLINK_HOLD=1` holds the eyelid on for placement screenshots.
  `nifdump` prints `NiBoolData` key times and values.
- Verified `blink_open.png` (painted eyes) and `blink_closed.png` (own lash
  texture, aligned over the eyes).

## 0078 NiSpotLight layout in Fiesta 20.0.0.4

`LoginBackground.nif` aborted at block 1180 with `NiSpotLight`. The block is a
`NiPointLight` plus cutoff angle and exponent; the inner spot angle only exists
in later Gamebryo versions. Reading it here consumed 4 extra bytes and shifted
every following block (`implausible string length`). With the two-float reader
the file parses completely: 1,999 blocks, 186 renderable parts, 151 node
animation tracks. `Block::SpotLight` is now part of the reader.

## 0079 Launcher menu and the login background attempt

- `--menu` starts a small Bevy UI launcher. The Winged START art from
  `assets/start_button.png` starts the character browser; "Karte waehlen"
  lists the manifest maps in pages of 30 and starts `--map <name>`.
- A selection spawns the same executable with the chosen arguments and exits
  the launcher, so both modes stay one process. `F1` in the browser or a map
  returns to the menu the same way.
- `LoginBackground.nif` loads through the map NIF builder (geometry, embedded
  textures, 151 node tracks) behind `MENU_SCENE=1`. The default menu stays the
  clean dark panel because the camera rig is not solved yet.
- The camera block (310) sits under `LOGIN_BG_1_C` (block 25,
  `t=(0,-1391.5,6780.3)`, X rotation about -67 degree) and has
  `LOGIN_BG_1_C.Target` (block 311, animated over 10.1 s) as a sibling.
  Using the position and the parent rotation still renders the backdrop, so
  the Gamebryo camera basis (which local axis is forward) is not decoded yet.
  This is recorded as open, not papered over with an invented camera.

## 0080 Blink ramp and the long blink variant

The authored `NiVisController` is boolean. The preview now fades the lid in
and out instead of popping it: 0.12 s close, 0.067 s authored hold, 0.18 s
open. Every second blink uses a 0.30 s hold. Clips with their own visibility
track still win. `NIF_BLINK_AT=<seconds>` freezes the fallback clock for
screenshots.

## 0081 Camera axis calibrated against the 2008 login scene

The 2008 `LoginBackground.nif` has a stationary `LOGIN_BG_1_C` at
`t=(-7635.92,1023.58,443.07)` with an almost identity rotation and a
`NiCamera` child. Rendering that file with each candidate local forward axis
(`+Y`, `-Y`, `+Z`, `-Z`) shows scene content only for **-Y**: `orient *
RotY(180)`. That is the Gamebryo camera basis, measured rather than guessed;
`MENU_CAM_AXIS` keeps the other axes selectable for tests.

The 2016 `LOGIN_BG_1_C` carries a strong X rotation and its camera sits at
`(0,6780.3,1391.5)` after the parent chain. With the calibrated basis it still
renders mostly a dark/grey backdrop instead of the courtyard, so the rig is
not finished: the node controller on the rig, the backdrop alpha and the
2016 set layout still need checking. `MENU_SCENE=1` shows the current state;
the default menu is unaffected.

## 0082 Login intro: billboards, RGBA textures and the look-at camera rig

- Uncompressed textures with `pixel_format = 1` (RGBA) were skipped by the
  loader because only format 0 was routed to the uncompressed path. Formats
  0-3 now use it; eight login textures (clouds, foliage) appear.
- `NiBillboardNode` parts are tagged at build time and turned toward the
  active camera each frame (`+Z` front, up-axis modes 4/5 rotate about Y
  only). Their material is set to `AlphaMode::Blend`, so cloud cards no
  longer draw as grey rectangles. This is what made the old 2008 courtyard
  readable and the 2016 clouds visible.
- The 2016 rig is `NiTransformController` target 25 with a
  `NiLookAtInterpolator` (block 26/27): a translation track on the rail and
  a `look_at` target node (311). `menu_camera_rig()` reads both; the camera
  starts in the clouds and lands on the temple/sword at t=10.1 s, exactly the
  authored shot. `MENU_SCENE_TIME=<s>` freezes the intro for screenshots.
- The map NIF builder is now lit for the menu (ambient 350 + one directional
  light); the scene was too dark unlit.
- `MENU_SCENE=0` keeps the clean panel, `MENU_BG` loads the 2008 reference
  file, `MENU_CAM_AXIS` exposes the calibrated camera axes.

## 0083 Authored controller cycle, not an invented camera loop

`nifdump` now prints `NiTimeController.flags` and `NiLookAtInterpolator`
fields, plus `NiFloatData`/`NiPosData` keys. The 2016 login camera data:

- controller 26 on `LOGIN_BG_1_C`: `flags=0x000c`, `freq=1`, `phase=0`,
  `start=0`, `stop=10.1`.
- `NiLookAtInterpolator` (27): `look_at=311`, `trans_i=28`, `roll_i=-1`,
  `scale_i=30` (constant 1). No authored roll track exists.
- `NiPosData` (29): 304 rail keys from 0 to 10.1 s.
- target controller 312 on 311: also `flags=0x000c`, `stop=10.1`.

`0x0004` is Gamebryo CYCLE_TYPE_CLAMP. The old `wrap_controller_time` looped
every controller regardless of flags, which repeated the sway and desynced the
rail from the look-at target. `cycle_controller_time` now handles clamp,
reverse (`0x0002`) and loop (default); `NodeTrack` and `FloatTrack` carry the
flags. Both the rail and the target now run on the same clock and end together
at 10.1 s. Nothing here is interpreted: `roll_i=-1` stays -1, no sway added.

## 0084 Generic menu scene animation and default launcher

- The menu keeps a `MapAnimations` resource and drives morph/UV tracks with
  `animate_menu_objects`, the same code path as maps. Node tracks, billboards
  and the camera rig stay in `animate_menu_scene`. This avoids a second
  animation implementation for future `resmenu` scenes.
- Running `fiesta-game.exe` with no arguments opens `--menu` directly; the
  client root comes from the first `maps/manifest.ini` entry, not a hardcoded
  path. The map picker is skipped in menu mode.
- `nifdump` prints controller flags, look-at fields and key times/values so a
  new scene can be inspected before any code is written.
- `docs/MENU_SCENES.md` is the futureproof reference: data links, pipeline,
  camera rig, texture formats, animation classes, test hooks and open items.
- Open: in-process mode switch with a loading screen (map selection currently
  spawns a process), alpha/flip controllers and particle rendering.

## 0085 One process: state-scoped menu, loading, map and character

Map selection no longer spawns a second `fiesta-game.exe`. `AppMode` is a Bevy
state (`Menu / Loading / Map / Character`), with `PendingSelection` carrying
the chosen map or class. `OnEnter` prepares `SceneArgs` / `PreviewState` and
runs the existing `setup_map` / `setup`; `OnExit` despawns meshes, cameras,
lights and UI panels and resets `MapAnimations`, `MenuScene`, `KfmPlayback`.
All systems are `run_if(in_state(...))`. `F1` returns from Map/Character to
Menu through the same `Loading` overlay.

Verified headlessly with `MENU_AUTO_MAP=eld`, `MENU_AUTO_START=1` and
`MENU_AUTO_F1=1`: menu -> map, menu -> character and map -> menu all stay in
one process. `fiesta-game.exe` with no arguments opens the menu directly, with
the client root from `maps/manifest.ini`.

## 0086 Particle pipeline and generic alpha/camera rig

- `particles.rs` renders `NiParticleSystem` / `NiMeshParticleSystem` as
  camera-facing quads in one dynamic mesh per system. The initial
  `NiPSysData` positions seed the cloud; respawn uses the authored
  `NiPSysBoxEmitter` (speed, declination, planar angle, box size, life,
  radius) and `PSysGravityModifier`/`PSysGrowFadeModifier`/`PSysColorModifier`
  drive motion and fade. One update path serves menu and map scenes.
- `NiAlphaController` is now a `MapAnimations.alphas` track: the material
  alpha follows the authored `NiFloatData` keys and switches between Opaque
  and Blend. Same code path for menu and map.
- `menu_camera_rig` no longer hardcodes node 25: any
  `NiTransformController` with a `NiLookAtInterpolator` is a camera rig, so
  `SelectCam_*`/`CreatCam_*` work without per-scene code.
- Audit of the 46 `resmenu` NIFs (9,570 blocks) is in
  `docs/MENU_SCENES.md`: which features are wired and which are still open
  (flip, multi-target, bool timeline, path interpolator, mesh emitters,
  lights, skinning, UI NIFs).

## 0087 UI canvas is `LogIn.nif` geometry; fit rule stays a marked decision

- The resmenu UI canvas is the geometry of the full-canvas layer
  `resmenu\account\LogIn.nif`: shapes `Panel`/`Plane01` measure
  **(0,0)..(1024,768)**, confirmed by **130/130** loading screens in
  `resmenu\loading\` (PNG IHDR, no variant). Origin is top-left, +Y down
  (see 0081 family, N3 of M9.1). The canvas is read at runtime from the
  asset; there is no hardcoded resolution constant.
- The panel geometry carries absolute canvas coordinates
  (`SelectPanel.nif` 15..645 x 590..739, `CreatPanel.nif` 20..1074 x
  256..768 with a bleed past the right edge). The overlay camera therefore
  maps the **canvas**, not the union of the loaded panels — the old union
  mapping centred panels and was wrong.
- The canvas-to-window fit rule has **no data link** (no config in the
  client, no UI aspect variants; the 3D layer has 16:9/4:3 camera variants,
  the UI layer does not). Default is `Letterbox` (Freddy 2026-11-27:
  stretched UI is ugly), `Stretch` stays selectable for comparison.
  Both rules are identical at 1024x768, which is the reference resolution
  for all UI comparison runs (`MENU_UI_SIZE`).
- UI quads are authored with +Y down: the overlay camera is `RotX(180)`;
  rendered the naive way the login book comes out 180 degrees rotated.
- Closed by `docs/specs/U1.md`; the reference-screenshot comparison
  confirms the canvas and does not decide the fit rule.

## 0088 No blocks are dropped (project rule, like 0067)

**Rule, decided by Freddy 2026-11-28:** every block of a **loaded** NIF is
accounted for. It is `Rendered`, `Evaluated` or `Documented` (not
renderable, with a measured reason), and the three counts must sum to the
block count. A silent `continue`/skip without documentation is a bug, not
behaviour. This applies to every slice and milestone that loads NIFs
(M2 actors, M3 maps, M4 player, M5 tables, M6-M8, M9 UI/menus, M10-M11),
not only the menu scenes.

**The only sanctioned exception: authored hidden elements.** When the asset
itself marks an element as hidden — `NiAVObject.flags & 0x0001`
(`APP_CULLED`, 0020) or a constant hidden `NiVisController`/`NiBoolData`
track (0077) — the element is **not rendered**. That is following the data
link, not dropping a block: the visibility was evaluated and obeyed. Its
disposition is `Documented("authored hidden")`. No override flag, no
per-asset switch.

Consequences already measured:

- **Lights are evaluated, not replaced.** A scene that carries its own
  `NiDirectionalLight`/`NiAmbientLight`/`NiSpotLight` uses them. The
  global ambient/directional from M9.1 remains only as a fallback for
  scenes without authored lights (marked).
- **`NiZBufferProperty`/`NiStencilProperty`** are evaluated where their
  fields are proven (`flags`, `threshold`); the meaning of `func` is still
  open and stays `Documented` until proven.
- **`NiCamera.screen_polygons`/`screen_textures`** are measured before
  being left unrendered (a candidate for the missing login logo/news,
  see 0087's open items).
- **ExtraData** (`zMode10`, `billboardUp`, `NiOptimizeKeep`, `KFAccumRoot`)
  is documented as carrying no coordinates; it stays ignored on purpose.

The trigger was the `SelectCam_16_9.nif` finding: the file is a full scene
(57 blocks: 5 `NiTriStrips` with 4 embedded textures, 3 lights, 2 animated
transforms with 301 translation keys) and we extracted only its
`NiCamera`, discarding 56 blocks. The parser was correct (57/57); the
classification was wrong. Implemented and audited in `docs/specs/M9.5.md`
(DL8, A9); the audit type is `BlockDisposition`/`BlockAudit`/`audit_blocks`.

## Still open after M4 collision

- Real `Fighter-m` model instead of the capsule, using `CHARACTER_SCALE`
  and the (now default) data-bind path.
- Click-to-move (left click), MMO style.
- House interiors / doorways: a whole-instance volume still walls off a
  doorway where the SHBD is walkable. Per-part or triangle-level collision
  would fix it.

## 0088 M4.4 real player actor: data links, locomotion code scheme, +Z facing

- The map player is the class actor, not the capsule: `ChrBasicEquip`
  (`ChrClass` -> `MSetNo`/`FSetNo`) resolves `reschar/<class>/set200.nif`
  (Joker/Sentinel `set001.nif`); the class KFM header `nif_file_name`
  cross-checks it. Default `--class` is `Fighter-m` (MILESTONES M4.4).
- The composition is the `--class` preview path: `HairInfo` default row,
  `FaceInfo` grade-0 row (FM/FT), `FaceLink`/`HairLink` authored link locals
  (`worlds[bone] * link_local`), embedded textures by file name, data-bind
  skinning, active `NiBoneLODController` group, `NiAlphaProperty`.
- `CHARACTER_SCALE 1.66` stays (M4.3 constant frozen until M5.4). Measured:
  7 parts / 2106 tris, `local z -0.12..55.56`, visual 92 units vs 77.35
  collision. Documented, not re-derived.
- Locomotion: the KFM event codes are scheme-coded, state (101 stand,
  201 walk, 202 run) x weapon family (`000` Non, `010` One, `030` Bow,
  `060` TwoS, `070` TwoHandAxe, `080` sp-ham). Verified on all 12 classes
  that walk = stand + 100000. Stand resolves by the `norstd` name family
  (case-insensitive; Joker writes `Norstd`). The fixed 101010/201010 remain
  as Fighter-m reference values. `return_code` follows the active locomotion
  clip so the walk cycle loops (D0063 hold-loop semantics).
- Facing: the actor's authored front is +Z in Bevy space (`--yaw 0` shows
  the face, `--yaw pi` the back). The movement yaw is `atan2(dfx, -dfy)`;
  the old capsule formula assumed -Z and is gone. No per-asset rotation.
- Evidence: `docs/specs/M4.4.md` (Rev. 3), `screenshots/m4/` (stand, walk,
  Mage-f walk, capsule A/B, facing pair), 71 workspace tests.
- Still open: M5.4 recalibration of `CHARACTER_SCALE`/`WALK_SPEED`; manual
  visual acceptance of the moving actor on a spawn without blockers (Rou's
  spawn is boxed in by SHBD-blocked trees).
