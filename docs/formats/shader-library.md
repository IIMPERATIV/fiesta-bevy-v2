# Shader library inventory (SHADER-001)

Status: closed 2026-12-09. The client `shader/` directory is reference
material only. No `.NSB`, `.NSF`, `.fx`, `.hlsl` or `.vsh` file is copied
into the repository or loaded by the runtime.

## Method

- Inventory the local `shader/` directory of the COMPACT and Legacy 2015
  clients. Both roots ship the same 22 files: 6 `.NSB`, 4 `.NSF`, 5 `.fx`,
  1 `.hlsl` and 6 `.vsh`.
- Read the shader definitions, effect technique names and printable strings
  locally to identify purpose, textures, uniforms and render state.
- Scan the authored NIF/KF corpora for exact length-prefixed shader strings.
  A plain substring search is not used: `Glass` also appears in texture and
  material names, and `Skinning` also appears in `FxSkinningBaseMap` texture
  names.
- Use `ressystem/Fiesta.bin` only to identify the technique names the client
  engine selects. It is not authored scene data.
- Map every role to the existing `MapMaterial`, Bevy `StandardMaterial` or a
  typed missing capability. Ports themselves are SHADER-002..SHADER-007.

## File inventory

| File | Kind | Role | Purpose |
|---|---|---|---|
| `AlphaTextureBlender.NSB` | compiled Gamebryo shader | AlphaBlend | Fixed-function blend of `Texture1` and `Texture2` by `AlphaBlendMap` alpha. |
| `AlphaTextureBlender.NSF` | shader definition | AlphaBlend | Definition of the same shader; render state enables alpha blending and lighting. |
| `AlphaTextureBlender11.NSB` | compiled Gamebryo shader | AlphaBlend | Variant of the same blend; fog and texture-transform flags disabled. |
| `AlphaTextureBlender11.NSF` | shader definition | AlphaBlend | Definition of the 11 variant. |
| `VCAlphaTextureBlender.NSB` | compiled Gamebryo shader | VertexAlphaBlend | Blends `Texture1` and `Texture2` by vertex-colour alpha, then applies `Detail`. Alpha test/blend are disabled because alpha is the selector. |
| `VCAlphaTextureBlender.NSF` | shader definition | VertexAlphaBlend | Definition with one-pass and two-pass implementations. |
| `PgTerrain.NSB` | compiled Gamebryo shader | Terrain | Base texture plus `AlphaBlendMap`, alpha blend, vertex colour and lighting. |
| `PgTerrain.NSF` | shader definition | Terrain | Defines both `PgTerrain` and the base-only `PgTerrain_NL` (no alpha-blend map stage). |
| `PgTerrain_NL.NSB` | compiled Gamebryo shader | Terrain | No-lighting terrain variant; no authored NIF names it. |
| `Skinning.fx` | DirectX 9 effect | Skinning | Skinned character techniques for base, detail, hair, dark and gloss maps, with and without line output. |
| `FxSkinning_Shadow.fx` | DirectX 9 effect | SkinningShadow | Skinned shadow technique with the same skin/light constants. |
| `NPToon.vsh` | vertex shader | Toon | Static toon vertex path; passes `N dot L` as the toon ramp coordinate. |
| `NPAniToon.vsh` | vertex shader | Toon | Skinned toon vertex path with index-palette skinning. |
| `NPLine.vsh` | vertex shader | Line | Static line expansion along the normal by line size. |
| `NPAniLine.vsh` | vertex shader | Line | Skinned line expansion. |
| `PgLine.vsh` | vertex shader | Line | Line expansion with ambient colour terms. |
| `PgAniLine.vsh` | vertex shader | Line | Skinned line expansion with ambient colour terms. |
| `Glass.NSB` | compiled Gamebryo shader | Glass | `ComplexGlassT` refraction/reflection effect with `EnvMap` and `RainbowMap`. |
| `Glass.hlsl` | HLSL source | Glass | ATI RenderMonkey Complex Glass reference used by `Glass.NSB`. |
| `FxGlowScreenEffect.fx` | DirectX 9 effect | GlowScreen | Downsample, blur, glowness and screen blend passes. |
| `Grayscale.fx` | DirectX 9 effect | Grayscale | Full-screen greyscale with skinned and non-skinned techniques. |
| `SpactralGlow.fx` | DirectX 9 effect | SpectralGlow | Skinned spectral glow plus dark-map and gloss-map techniques. |

`SpactralGlow.fx` is the shipped spelling. The task title uses
"SpectralGlow"; the registry accepts both spellings.

## Authored references

The scan covers the COMPACT client root (9,236 NIFs); the Legacy 2015 root
has the same matching files. Counts are exact length-prefixed authored
strings, not substring hits. Each reference is a `NiGeometry` shader name
(the inline shader name plus its extra-data constants).

| Authored name | Files | Occurrences | Examples |
|---|---:|---:|---|
| `AlphaTextureBlender` | 1 | 1 | `resmap/field/UrgFire01/ElderinGround.nif` |
| `AlphaTextureBlender11` | 2 | 4 | `resmap/field/BFGate01/BFGate01.nif`, `BFGate01_W.nif` |
| `VCAlphaTextureBlender` | 43 | 244 | 42 map NIFs plus `reschar/SirenStatue/SirenStatue.nif` |
| `PgTerrain` | 23 | 51 | `resmap/field/ArkDn01/Yak_ground_Pgterrain.nif`, `EchoCave/Echocavemap.nif` |
| `Glass` | 2 | 2 | `resmap/field/UrgSwa01/UrgSwa_swamp.nif`, `s_UrgSwa_swamp.nif` |
| `PgTerrain_NL` | 0 | 0 | defined in `PgTerrain.NSF`, selected by lighting state |
| all skinning, toon, line and post-process names | 0 | 0 | no authored NIF reference |

`Glass` has six plain string hits in the scan; four are material names
(`H_Nightmare01`, three `IN_ModenTable01` files and their duplicated paths).
Only the two `UrgSwa` files carry the glass shader name, followed by the
authored `EnvMapIndex`, `RainbowMapIndex`, `ambient`, `refractionScale`,
`reflectionScale`, `indexOfRefractionRatio`, `rainbowSpread`, `rainbowScale`
and `baseColor` constants.

The engine binary `ressystem/Fiesta.bin` additionally names
`FxSkinningBaseMap`, `FxSkinningHairDetailMap`, `FxSkinningBaseMapWithOutLine`,
`FxSkinningDMWithOutLine`, `FxSkinningShadow`, `NsPgToonAni`,
`NsPgToonNoAni`, `PgLine`, `PgAniLine`, `FxGlowScreenEffect`,
`FxSkinning_SpactralGlow` and `FxNoSkinning_SpactralGlow`. These are engine
selections, not authored NIF references. `NPToon`, `NPAniToon`, `NPLine` and
`NPAniLine` appear only as shader files; the active toon path in the client is
`NsPgToon*`.

## Runtime registry

The code registry is `crates/fiesta-runtime/src/shader_library.rs`. Lookup is
keyed by authored name and role; the file inventory above is evidence only.

| Role | Authored names | Target | Status | Follow-up |
|---|---|---|---|---|
| AlphaBlend | `AlphaTextureBlender`, `AlphaTextureBlender11` | MapMaterial | partial | SHADER-002 |
| VertexAlphaBlend | `VCAlphaTextureBlender` | MapMaterial | partial | SHADER-002 |
| Terrain | `PgTerrain`, `PgTerrain_NL` | MapMaterial | partial: authored mode + alpha map + `_NL` | SHADER-004 (Done) |
| Skinning | `FxSkinningBaseMap`, `FxSkinningBaseMap_NoPixelShader`, `FxSkinningBaseMapWithOutLine`, `FxSkinningHairDetailMap`, `FxSkinningHairDetailMap_NoPixelShader`, `FxSkinningDMWithOutLine` | StandardMaterial | partial | SHADER-003 |
| SkinningShadow | `FxSkinningShadow`, `FxSkinningShadow_NoPixelShader` | StandardMaterial | partial | SHADER-003 |
| Toon | `NPToon`, `NPAniToon`, `NsPgToonAni`, `NsPgToonNoAni` | MaterialExtension | partial: `CarToonShade` ramp + authored marker | SHADER-005 (Done) |
| Line | `NPLine`, `NPAniLine`, `PgLine`, `PgAniLine` | MaterialExtension | partial: normal-expansion outline; no authored `NiLines` data | SHADER-005 (Done) |
| Glass | `Glass`, `ComplexGlassT` | MaterialExtension | partial: cube reflection/refraction + rainbow | SHADER-006 (Done) |
| GlowScreen | `FxGlowScreenEffect` and its downsample/blur passes | PostProcess | partial: 9-tap glow pass | SHADER-007 (Done) |
| Grayscale | `FxSkinning_Greyscale`, `FxNoSkinning_Greyscale`, `Grayscale` | PostProcess | partial: luma pass | SHADER-007 (Done) |
| SpectralGlow | `FxSkinning_SpactralGlow`, `FxNoSkinning_SpactralGlow`, dark/gloss variants, `SpactralGlow`/`SpectralGlow` | PostProcess | partial: time-driven tint; dark/gloss masks open | SHADER-007 (Done) |

The alpha/skinning paths are marked **partial**, not missing: `MapMaterial`
and `map_detail.wesl` already carry alpha test, blend factors, vertex colour,
texture slots, render state and lights; Bevy already skins and casts shadows.
The follow-up tasks close the authored semantics, not a second shader system.

## Required authored inputs

| Role | Textures | Uniforms / constants | Render state |
|---|---|---|---|
| AlphaBlend | `Texture1`, `Texture2`, `AlphaBlendMap` | world/view/projection, lights | alpha blend, alpha test, texture slots, lighting |
| VertexAlphaBlend | `Texture1`, `Texture2`, `Detail` | world/view/projection, lights | vertex-colour alpha, texture slots, alpha test/blend disabled |
| Terrain | `Texture1`, `AlphaBlendMap` | world/view/projection, lights | alpha blend, vertex colour, lighting (or `_NL`) |
| Skinning | base/dark/detail/decal/gloss/reflection maps | lights, material, soft/hair/lamb skin weights | skinning, vertex colour, alpha test/blend, outline |
| SkinningShadow | base map | lights, world/view/projection | skinning, shadow pass, alpha test |
| Toon | toon ramp | world/view/projection, line colour, light direction | toon ramp, single light, vertex colour |
| Line | none | world/view/projection, line colour/size, ambient | line expansion, vertex colour |
| Glass | `EnvMap`, `RainbowMap` | world/view/projection, inverse world/view, base colour, refraction/reflection, IOR, ambient, rainbow spread/scale | transparent, reflection, refraction |
| GlowScreen | source and glow maps | downsample offsets, sample offsets/weights, glowness, blend factor, screen shift | screen effect |
| Grayscale | base map | world/view/projection | screen effect, skinned variant |
| SpectralGlow | base/dark/gloss maps | world/view/projection, lights, time | screen effect, skinned variant |

The `Texture1Index`, `Texture2Index` and `DetailIndex` `NiIntegerExtraData`
values are the authored slot selectors for the alpha/vertex-alpha/terrain
families. They are parsed and consumed by the material path; SHADER-002 and
SHADER-004 closed that mapping.

## Current slices

- Account/menu: no authored reference to any of these shaders. The existing
  `StandardMaterial`/`MapMaterial` path is sufficient.
- Character select/create: no authored shader name. The client selects the
  `FxSkinning*` family by engine default; Bevy's `StandardMaterial` skinning
  already renders the current slices. SHADER-003 closed the authored
  dark/detail/gloss and shadow parity.
- Map: `PgTerrain`, `VCAlphaTextureBlender`, `AlphaTextureBlender` and
  `AlphaTextureBlender11` are authored. SHADER-002/SHADER-004 implement the
  material path; `GAME-005` still owns the game map state.
- Glass: six authored string hits, two real shader references in `UrgSwa`.
  SHADER-006 implements the cube/rainbow glass path.
- Toon/line and post-process: no authored NIF references in the gate
  corpora. SHADER-005 implements the authored toon marker + ramp and the
  normal-expansion line pass; SHADER-007 implements the generic screen
  effects. Their inputs and fallbacks stay visible in the registry.

## W12d coverage

`RESEARCH-001` W12d (shader and render-state inventory) is satisfied by this
document:

- The 22-file `shader/` inventory covers every shipped NSB/NSF/FX/HSL/VSH file.
- Each registry role lists its textures, uniforms/constants and required render
  state (see the per-role table above).
- The binary render-state vocabulary (`MaskShader`, `renderstate_entry_*`,
  `TCI_*` texture-stage modes) is recorded in
  `docs/research/binary-evidence.md`; the mapping uses the authored role, never
  the file path.
- No `NSB`/`NSF`/`FX`/`HSL`/`VSH` file is loaded or committed; the six
  `SHADER-002`..`007` ports own the runtime paths and their marked gaps.

## Port results (2026-12-09)

- SHADER-002 (Done): alpha and vertex-colour blend semantics, including the
  authored texture-index extras and the leaf/foliage capture.
- SHADER-003 (Done): skinning material parity and the authored shadow state.
- SHADER-004 (Done): terrain material with `PgTerrain`/`PgTerrain_NL` selected
  from the authored shader name and slots; SHMD terrain layers compose through
  `fiesta_map` + the runtime material.
- SHADER-005 (Done): toon material with the authored `CarToonShade` ramp and
  the normal-expansion line/outline pass; the cartoon capture composes both
  (ramp + black outline). `NiLines`/`NiLinesData` stay a documented missing
  capability (zero occurrences in both corpora).
- SHADER-006 (Done): ComplexGlassT reflection/refraction, embedded six-face
  cube map and rainbow strip.
- SHADER-007 (Done): grayscale, 9-tap glow and time-driven spectral glow as
  one generic `ScreenEffect` fullscreen material.

## 2015 engine post-process classes

The 2015 DE binary carries post-process engine classes beyond the 22 shipped
shader files:

| Class | Effect names / parameters | Shipped shader file |
|---|---|---|
| `CGlowScreenEffect` | `FxGlowScreenEffect`, `FxGlownessBlurringFilter`, `FxDownScale4x4Filter`, `Glowness`, `BlendFactor`, `NumBlurring`, `DownScaling`, `GaussFactor` | `FxGlowScreenEffect.fx` (2008 and 2015) |
| `CHazeScreenEffect` | `FxHazeRender`, `g_Haze_X_Scale`, `g_Haze_Y_Scale`, `HazeAccumulator` | none |
| `CDepthOfFieldEffect` | `FxDOFEffectWithNoMRT`, `g_fDOFDistance`, `g_fDOFFalloff`, `res effect\MaskMap01.dds` | none; the mask is absent from the corpus |
| `CAfterImageEffect` | `FxAfterImage`, `g_fRate` | none |
| `CSpactralGlow_Shader_Controller` | `FxSkinning_SpactralGlow`, `FxNoSkinning_SpactralGlow` | `SpactralGlow.fx` |

The 2008 binary has GlowScreen, Grayscale and SpectralGlow only. Neither
binary contains a tonemapping, color-grading, HDR-bloom, vignette, chromatic
aberration, film-grain or motion-blur string. The Haze/DoF/AfterImage classes
are engine names without a shipped `.fx`; their runtime use is unproven.
`SHADER-008` treats them as candidate authored paths and keeps the modern
stages marked as non-vanilla fallbacks.

## Not needed as separate runtime paths

- `PgTerrain_NL`: an implementation variant of `PgTerrain`; the port selects
  it from the authored shader name and omits the `AlphaBlendMap` alpha stage.
  The shape's `NiVertexColorProperty.lighting_mode` still feeds the lit state.
- `AlphaTextureBlender11`: an 11-stage variant with the same blend semantics;
  two authored map files use it.
- `*_NoPixelShader` skinning/shadow techniques: fixed-function fallbacks for
  hardware without pixel shaders; the WGSL path has no equivalent split.
- `NPToon`/`NPAniToon`/`NPLine`/`NPAniLine`: reference vertex shaders with no
  authored or engine reference; the active client toon path is `NsPgToon*`
  and the active line path is `PgLine`/`PgAniLine`.


## Dispatch and census (SHADER-009)

`fiesta-runtime::shader_dispatch::resolve_shader_decision` is the only
name-to-material boundary. It consumes the registry, the shape's integer
extras and the bound shader-map slots and returns a typed `ShaderDecision`
(role, target, blend slots, toon/glass/line, fallback reason). `scene_build`
maps that decision to `MapMaterial` and keeps no authored-name comparisons.

The gate corpus census (`docs/generated/SHADER_NAME_CENSUS.md`) measured
6 authored `NiGeometry` names plus the `NPTR_IS/PTSEV2` `ShaderExtra` pair,
0 unknown instances. The registry's other roles have no gate-corpus shape;
the per-role dispatch test synthesizes one for each registry row.

Missing or out-of-range extras/slots are typed fallbacks
(`SHADER_SLOT_MISSING`, `SHADER_SLOT_OUT_OF_RANGE`, `SHADER_SLOT_UNBOUND`);
an unregistered name is `SHADER_NAME_UNKNOWN`. The scene summary counts
`shader-fallback=N`. The filename-contains-`toon` heuristic is gone; toon
comes from the registry role or the authored toon marker/extra.
