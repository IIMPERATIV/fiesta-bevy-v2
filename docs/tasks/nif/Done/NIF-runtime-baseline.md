---
id: NIF-RUNTIME-BASELINE
title: NIF runtime baseline before the next block slices
category: nif
status: done
closed: 2026-12-04
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/generated/NIF_TRANSLATION_AUDIT.json
---

# NIF runtime baseline

This task records what the NIF runtime already does, so later slices do not
redo it and agents do not mistake a parsed block for an applied one.

## Baseline

The audit is the authority. Regenerate it with `tools/nifaudit` after every
slice. The baseline below is the 2026-12-03 state.

| System | Types | State |
|---|---|---|
| Scene graph | `NiNode`, `NiBillboardNode`, `NiLODNode`, `NiSortAdjustNode` | full graph walk; billboard and LOD selection partial |
| Static geometry | `NiTriShape`, `NiTriStrips` and their data | full |
| Skin | `NiSkinInstance`, `NiSkinData` | full |
| Skin partition | `NiSkinPartition` | unused; skinning uses `NiSkinData` |
| Textures | `NiSourceTexture`, `NiPixelData` | full for base and detail slots |
| Materials | `NiMaterialProperty` | full, including ambient, diffuse, specular, emissive, gloss and alpha |
| Material colour | `NiMaterialColorController` | all four fields |
| Texture transform | `NiTextureTransformController` | slots 0 and 2; other slots open |
| Transform animation | `NiTransformController`, `NiKeyframeController` | full |
| Visibility | `NiVisController` | full |
| Morph | `NiGeomMorpherController`, `NiMorphData` | full |
| Look-at | `NiLookAtInterpolator` | rail, aim, roll and scale; flags ignored |
| Path | `NiPathInterpolator` | translation; banking and smoothing ignored |
| Camera | `NiCamera` | frustum and rail/aim; viewport and flags ignored |
| Lights | `NiAmbientLight`, `NiDirectionalLight`, `NiPointLight`, `NiSpotLight` | colour, dimmer, position, cutoff; attenuation and inner cone open |
| Particles | `NiParticleSystem`, box emitter, seeds, gravity, fade, colour, first birth rate | partial |

## What this baseline does not mean

`Documented` in the parser is not runtime coverage. The parser still labels
most blocks `Evaluated` even when no runtime consumer reads them. The audit
manifest is the coverage source.

## Next

The open slices are the ToDo tasks in this category. The execution order is in
`docs/tasks/README.md`.
