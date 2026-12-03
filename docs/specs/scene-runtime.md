# Scene runtime (engine contract)

This is the contract for turning **any** Fiesta NIF scene into a live scene.
It exists so a new map, character, cutscene or menu does not get a private
repair: every scene goes through the same evaluation and the game only binds
entities, materials and input.

The runtime lives in `fiesta-runtime`; `game/` remains composition.

## 1. Pipeline

```
Nif (fiesta-nif)
  -> NodeGraph + NodeAnimation      transforms, look-at, visibility, multi-target
  -> MapAnimations                  morph, UV, alpha (property tracks)
  -> SkinPart / SkinData            skinned geometry
  -> SceneCamera                    NiCamera + frustum + rail/aim
  -> SceneLight                     ambient / directional / point / spot
  -> nif_particles                  emitter, seeds, gravity, colour
  -> game scene                     entities, material handles, mesh updates
```

`build_nif_parts` walks the node graph once and returns geometry in NIF
space with its parent node and skin. It does **not** decide camera, game
state or scene-specific visibility.

## 2. Spaces and evaluation order

1. Static locals from `NiAVObject` (`translation`, `rotation`, `scale`).
2. `NiTransformController` / `NiKeyframeController` tracks overwrite locals
   at scene time, using the authored start/stop/frequency/phase and cycle
   flags (`0x0002` reverse, `0x0004` clamp, otherwise loop).
3. `NiLookAtInterpolator` runs after the transform pass: rail translation plus
   target world gives the controlled node's rotation, preserving its authored
   local up axis and roll track. Its whole subtree follows.
4. World matrices are accumulated root-to-leaf.
5. `NiVisController` + `NiAVObject.flags & 0x0001` (APP_CULLED) produce
   effective visibility; a hidden parent hides its children.
6. Skinned vertices are `world(bone) * inverse(bind) * vertex` in NIF space;
   the entity carries only the NIF -> Bevy orient.
7. Audio/particles/materials consume the same sample; no subsystem re-samples
   controllers with different timing.

The render orientation is `rot_z_up` (`Ni` Z-up -> Bevy Y-up), applied once at
the entity boundary.

## 3. Coverage

| NIF family | State | Where |
|---|---|---|
| `NiNode`, `NiBillboardNode`, `NiLODNode`, `NiSortAdjustNode` | parsed, graph walk | `scene_graph` |
| `NiTransformController` (transform interpolator) | sampled | `map_animation` |
| `NiKeyframeController` (legacy) | sampled | `map_animation` |
| `NiLookAtInterpolator` + rail/roll/scale | sampled in the graph | `map_animation` |
| `NiVisController` | sampled, ancestor propagation | `map_animation` |
| `NiMultiTargetTransformController` | copies the controlled track to extras | `scene_graph` |
| `NiGeomMorpherController` + morph data | targets and float tracks | `scene_build` |
| `NiTextureTransformController` | UV translate/rotate/scale | `scene_build` |
| `NiAlphaController` | material opacity (alpha mode stays authored) | `scene_build` |
| `NiSkinInstance` / `NiSkinPartition` | bind + per-frame skinning | `skin` |
| `NiCamera` + frustum | extracted, rail/aim sampled | `scene_camera` |
| `NiAmbientLight` / `NiDirectionalLight` / `NiPointLight` / `NiSpotLight` | spawned | `scene_light` |
| `NiParticleSystem` (box emitter, seeds) | emitter + seed simulation | `nif_particles`, game |
| `NiPSysEmitterCtlr` birth rate | sampled | `nif_particles` |
| `NiPSysGravityModifier`, `NiPSysGrowFadeModifier`, `NiPSysColorModifier` | applied | `nif_particles` |
| `NiTextureEffect`, shader maps | parsed, material lightmap pass | `scene_build` |
| `NiStencilProperty`, `NiZBufferProperty`, `NiDitherProperty`, `NiFogProperty` | parsed; render state partial | `scene_build` |
| `NiCollisionData` | volumes collected | `scene_build` |

## 4. Known gaps (engine work, not scene patches)

These are counted in the corpus so they are not forgotten:

- `NiControllerManager` / `NiControllerSequence`: 2 character NIFs.
  Loose controllers currently play; a sequence-aware player (weight, cycle,
  text keys, multiple sequences) is the next animation layer.
- `NiBSplineCompTransformInterpolator`: 2 character NIFs. Needs the Gamebryo
  basis + compressed quantisation; currently logged and skipped.
- `NiMaterialColorController`: not applied yet (material diffuse/emissive
  channels).
- `NiFlipController`: source texture flip not applied yet (2 effect NIFs).
- `NiPSysMeshEmitter`, `NiPSysMeshUpdateModifier`, `NiPSysColliderManager`,
  `NiPSysPlanarCollider`: one mesh-particle system; colliders are read but
  not simulated.
- `NiBoneLODController`: bone LOD groups not applied.
- LOD selection: `lod_skip_set` keeps the highest-detail child; distance-based
  switching is a renderer decision, not hard-coded.
- Fog/stencil/shader render-state mapping is partial.

Every gap has a corpus count and an engine home; none is a reason to edit a
single scene.

## 5. Rules

- No scene names, node indices or placement constants in `game/` unless they
  are typed `ValueSource` with evidence or a stable fallback ID.
- The game crate never matches `Block::` or calls a parser (enforced by
  `tools/check_game_layering`).
- A visible defect must be fixed in the evaluation layer; a scene may only
  supply data the NIF does not contain (locale, viewport, user input).
