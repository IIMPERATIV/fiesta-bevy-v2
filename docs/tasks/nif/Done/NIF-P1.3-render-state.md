---
id: NIF-P1.3
title: Render state from Ni properties
category: nif
status: todo
priority: p1
depends_on: [NIF-P1.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - ZBuffer, Stencil, Dither, Fog, Specular and Shade each have a typed consumer
  - each property has a unit test with authored flags
  - the audit stages for the six types are updated
  - tools/verify is green
---

# NIF-P1.3 Render state from Ni properties

## Context

The renderer currently ignores every authored render-state property except the
alpha mode. This affects every rendered scene, not one room.

## Evidence

| Type | COMPACT | LEGACY | What is ignored |
|---|---:|---:|---|
| `NiZBufferProperty` | 17,604 | 16,987 | depth test, depth write, source and destination |
| `NiStencilProperty` | 8,226 | 8,007 | stencil enable, function, reference, masks, operations |
| `NiDitherProperty` | 176 | 167 | dither enable and flags |
| `NiFogProperty` | 1 | 1 | fog enable, colour, near and far |
| `NiSpecularProperty` | 124 | 101 | specular enable |
| `NiShadeProperty` | 2 | 2 | flat or smooth shading |

`NiAlphaProperty` already selects Opaque, Blend, Add and Mask. Custom source
and destination blend factors are still open and belong to this task.

## Scope

- Define a typed render-state struct in `fiesta-runtime` that the scene builder
  attaches to each material or mesh.
- Map the authored flags to Bevy pipeline state where Bevy exposes them.
- Where Bevy has no equivalent, mark the gap explicitly and record it in the
  audit. Do not fake a pipeline.
- Keep the existing alpha mode behaviour.

## Acceptance

- A synthetic scene with each property is rendered once with the flag on and
  once with it off, and the captures differ where the property is visible.
- A map scene with ZBuffer and Stencil data keeps the same geometry and loses
  no material.
- `NiZBufferProperty`, `NiStencilProperty`, `NiDitherProperty`,
  `NiFogProperty`, `NiSpecularProperty` and `NiShadeProperty` move from none
  to at least partial in the manifest.

## Implementation

`fiesta-runtime::render_state` is the typed consumer. `RenderState::from_properties`
reads the six property blocks; `RenderStateKey` is the hashable pipeline
permutation used by `MapDetail`'s `AsBindGroup` data. `MapDetail::specialize`
applies the key after Bevy's base specialization.

| Property | Applied | Remaining gap |
|---|---|---|
| `NiZBufferProperty` | Test/write flags and function map to `depth_compare`/`depth_write_enabled`. Gamebryo is standard-Z, Bevy is reverse-Z, so `LESS`/`LESS_EQUAL`/`GREATER`/`GREATER_EQUAL` are mirrored. | None in the exposed pipeline state. |
| `NiStencilProperty` | Draw mode maps to `primitive.cull_mode` (`DRAW_CCW`, `DRAW_CW`, `DRAW_BOTH`). | Bevy's 3D pass is `Depth32Float` with no stencil aspect. wgpu rejects an enabled stencil state on it, so compare, reference, masks and actions stay typed but unapplied. The reference is a render-pass value in any case. |
| `NiDitherProperty` | Bit 0 sets a shader flag and `map_detail.wesl` applies an ordered 4x4 Bayer threshold in final 8-bit range. | The exact Gamebryo matrix is not reproduced. |
| `NiFogProperty` | Bit 0 maps to `StandardMaterial.fog_enabled`; the scene builder uses it instead of the old `!sky` default. | Authored fog colour and depth have no Bevy per-material slot. |
| `NiSpecularProperty` | Bit 0 masks the authored Blinn-Phong term in the legacy material path. | PBR fallback materials keep Bevy's specular. |
| `NiShadeProperty` | Bit 0 clear selects hard shading; the shader derives a face normal from world-position derivatives. | None for the lit path. |

`NiAlphaProperty` custom factors now decode from the real `AlphaFlags` bitfield
(`blend` bit 0, source bits 1..4, destination bits 5..8). `0x000D`
(`SRC_ALPHA`/`ONE`, the particle blend) previously decoded as `ONE`/`ONE` and
turned additive particle quads into solid squares. The existing Opaque, Blend,
Add and Mask selection in `texture.rs` is unchanged. Unknown factors remain an
explicit `alpha_blend_gap` instead of a silent blend.

## Verification

Unit tests:

- `zbuffer_flags_and_function_are_typed` covers flags `0x0003`, function 3,
  the reverse-Z comparisons and `Always`/`Never`.
- `stencil_compare_actions_masks_and_draw_mode_are_typed` covers function,
  reference, mask, fail/z-fail/pass actions and `DRAW_BOTH`.
- `stencil_disabled_produces_ignore_state` covers the disabled property.
- `dither_fog_specular_and_shade_flags_are_typed` covers authored flags for
  all four remaining types.
- `alpha_blend_factors_map_to_bevy` covers `0x00ED`.
- `additive_particles_keep_texture_alpha` covers `0x000D`.
- `unknown_alpha_factor_is_an_explicit_gap` covers an authored factor outside
  the D3D set.

Synthetic scene (`examples/render_state.rs`): six bands, one per property. The
same fixed orthographic camera captures the authored state and the cleared
state. The harness waits 600 frames before the first capture because the first
compilation of the new pipeline permutations can exceed a short capture
window on this machine; that is a harness timing guard, not a render rule.

```powershell
cargo run -p fiesta-runtime --example render_state -- `
  --screenshot-on screenshots/nif-p1.3-render-on.png `
  --screenshot-off screenshots/nif-p1.3-render-off.png

cargo run -p fiesta-runtime --example image_diff -- `
  --a screenshots/nif-p1.3-render-on.png `
  --b screenshots/nif-p1.3-render-off.png `
  --out screenshots/nif-p1.3-render-diff.txt `
  --label "NIF-P1.3 render state on/off" `
  --bands 6 --labels depth,stencil_cull,dither,fog,specular,shade --min-delta 1
```

The diffs are measured over `960x720`; `min_delta=1` so the 1-LSB dither
perturbation counts.

| Band | Changed pixels | Mean abs RGB | Max abs RGB |
|---|---:|---:|---:|
| depth | 7,636 (6.6285%) | 6.308666 | 149 |
| stencil_cull | 9,292 (8.0660%) | 8.170498 | 188 |
| dither | 5,196 (4.5104%) | 0.042523 | 6 |
| fog | 8,464 (7.3472%) | 4.925472 | 114 |
| specular | 1,937 (1.6814%) | 0.169476 | 49 |
| shade | 5,246 (4.5538%) | 0.161250 | 87 |
| total | 37,771 (5.4646%) | 3.296314 | 188 |

Captures: `screenshots/nif-p1.3-render-on.png`,
`screenshots/nif-p1.3-render-off.png`, diff image
`screenshots/nif-p1.3-render-diff.png`.

Map regression (`examples/map_render_state.rs`): `ElderinGround.nif` is built
once with its two `NiZBufferProperty` and one `NiStencilProperty` links, then
again with every render-state property link stripped. Part identity, positions,
normals and material count must match exactly.

```powershell
cargo run -p fiesta-runtime --example map_render_state -- `
  --client "C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Client" `
  --nif "C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Client\resmap\field\Eld\ElderinGround.nif" `
  --screenshot screenshots/nif-p1.3-map-elderin.png --capture-frame 600
```

Measured:

```text
map render-state stripped: parts=517 materials=517 positions=77185 normals=77185
map render-state: geometry and materials preserved with 2 ZBuffer and 1 Stencil blocks
map render-state: nif=...ElderinGround.nif parts=517 materials=517 positions=77185 normals=77185
Screenshot saved to screenshots/nif-p1.3-map-elderin.png
```

Menu regression: `screenshots/p1.3-menu-final.png` is the COMPACT login scene
with the new depth mapping and alpha decode. The additive particle sparkles
stay sparkles instead of becoming solid blue squares.

## Out of scope

`NiTextureEffect` and shader-map rendering. They are NIF-P1.4 and NIF-P1.2.
