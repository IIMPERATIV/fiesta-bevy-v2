---
id: NIF-P1.2
title: Texture slots beyond base and detail
category: nif
status: done
priority: p1
depends_on: [NIF-P1.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - dark, gloss, glow, bump, decal and shader-map slots have a runtime consumer
  - each slot has a unit test with an authored descriptor
  - the audit stages for NiTexturingProperty and NiTextureTransformController are updated
  - tools/verify is green
---

# NIF-P1.2 Texture slots beyond base and detail

## Context

`NiTexturingProperty` has 32,638 COMPACT and 31,551 LEGACY instances. Only the
base and detail slots are consumed. Dark, gloss, glow, bump, decal and
shader-map slots are parsed and ignored. `NiTextureTransformController` only
composes slots 0 and 2.

## Evidence

| Slot | COMPACT | LEGACY |
|---|---:|---:|
| dark | 2,899 | 2,727 |
| detail | 8,650 | 8,327 |
| gloss | 293 | 278 |
| glow | 507 | 497 |
| bump | 1 | 1 |
| decals | 56 | 56 |
| shader maps | 507 | 489 |

UV transform slots: 0 sees 9,102, 1 sees 976, 2 sees 4,293, 3 sees 59, 4 sees
161, 5 sees 2, 6 sees 36. Two controllers target a shader map.

## Scope

- Extend `MapMaterial` and `MapDetailParams` only where a slot has a real
  runtime meaning.
- Compose UV transforms per slot. A shader-map channel must not be routed to
  base or detail.
- Keep the current base and detail paths intact.
- Do not invent a blend mode for a slot that has no authored apply mode.

## Acceptance

- One synthetic material per new slot asserts the resulting render state.
- A corpus scan reports zero authored slots ignored by the mapper, or an
  explicit reason per remaining slot.
- `NiTexturingProperty` and `NiTextureTransformController` move from partial
  to full in `crates/fiesta-nif/src/manifest.rs` when the evidence supports it.

## Implementation

`texture::TextureSlot` is the typed slot map:
`Base=0`, `Dark=1`, `Detail=2`, `Gloss=3`, `Glow=4`, `Bump=5`,
`Decal(0..3)=6..9`, `Shader(0..2)=10..12`. `texture_slot_desc` resolves each
authored `TexDesc` through the same `NiTexturingProperty`; the base slot no
longer falls through to a shader map.

`MapDetail` now carries optional dark, gloss, glow, bump, decal 0..3 and shader
0..2 textures. `MapDetailParams.slot_uv` holds the authored 2x2 matrix,
translation and UV set for every slot. `map_detail.wesl` applies:

- dark as a base multiply;
- gloss as a multiplier on the authored specular term, and as a roughness
  remap on the PBR fallback;
- glow as an additive term after lighting;
- bump as a screen-space derivative of the authored height, with the authored
  luma scale/offset and bump matrix;
- decals with the authored `NiTexturingProperty.apply_mode` (`REPLACE`,
  `DECAL` alpha blend, `MODULATE`);
- shader 0..2 through the same apply mode. A shader map whose name contains
  `toon` is sampled as a ramp by the first directional light's `NdotL`.

`compose_uv_channels`/`apply_uv_animations` now write slots 0..6 into
`MapDetailParams.slot_uv`; slot 0 also keeps `StandardMaterial.uv_transform`
and slot 2 keeps the existing detail fields for compatibility. Slots 7..12
are static-only.

## Corpus scan

`cargo run -p nifaudit -- --corpus COMPACT <client> --find-slots
--report screenshots/slots-audit.md --json screenshots/slots-audit.json`

COMPACT counts (loadable descriptors; UV sets from the authored `TexDesc`):

| Slot | Instances | UV0 | UV1 | UV2 | Transforms |
|---|---:|---:|---:|---:|---:|
| base | 32,194 | 32,194 | 0 | 0 | 6,471 |
| dark | 2,899 | 2,204 | 695 | 0 | 1,066 |
| detail | 8,650 | 4,874 | 3,676 | 100 | 3,598 |
| gloss | 293 | 248 | 19 | 26 | 31 |
| glow | 507 | 427 | 50 | 30 | 146 |
| bump | 1 | 1 | 0 | 0 | 1 |
| decal 0 | 56 | 28 | 23 | 5 | 36 |
| shader maps | 507 | 346 | 134 | 26 | — |

Shader map ids: 0 = 200, 1 = 173, 2 = 134. 506 of 507 shader textures load;
one is missing in the corpus. 128 properties combine a base map with shader
maps, 71 are shader-only (their shader slot 0 becomes the colour source).

Remaining explicit reasons:

- **UV2**: 187 slot instances author `uv_set = 2` (detail 100, gloss 26,
  glow 30, decal 5, shader 26). The mesh pipeline carries UV0 and UV1 only;
  those slots sample UV0. A third UV attribute needs a custom vertex layout.
- **Shader maps beyond slot 2**: three shader textures are bound. The corpus
  scan reports map ids 0..2; a property with more stages would need a general
  stage pipeline.
- **Toon semantics**: `ToonRamp.bmp` is sampled as an `NdotL` ramp, not a full
  `NsPgToon` implementation. Other shader maps use the authored apply mode.
- **Bump**: the fixed-function bump matrix and luma terms are applied, but the
  normal perturbation is a screen-space derivative approximation.
- **Decals 1..3**: the bindings and shader path exist; the corpus has only
  decal 0.

## Verification

Unit tests:

- `every_authored_texture_slot_has_a_typed_descriptor` covers base, dark,
  detail, gloss, glow, bump, decal 0 and shader 0, plus the slot indices.
- `texture_slot_flags_and_apply_mode_are_packed` covers the material flags and
  authored apply mode.
- `slot_uv_preserves_the_authored_affine_transform` covers the per-slot
  uniform.
- `uv_controllers_select_the_authored_texture_slot` covers slots 1/3/4/5/6
  writing their own `MapDetailParams.slot_uv` entries without touching slot 2.
- Existing base/detail UV tests and detail transform tests remain green.

Real-fixture captures (fixed camera, 600-frame capture guard for the first
pipeline compilation):

| Fixture | Slots exercised | Capture |
|---|---|---|
| `Anvil.nif` | dark, gloss | `screenshots/p1.2-anvil.png` |
| `BH_Humar.nif` | glow | `screenshots/p1.2-glow.png` |
| `Alruin_WaterStone.nif` | decal 0 | `screenshots/p1.2-decal.png` |
| `SirenStatue.nif` | shader map 1/2 | `screenshots/p1.2-shader-map.png` |

The same `map_render_state` harness compares each NIF with its ZBuffer/Stencil
links stripped; part count, positions, normals and materials stay unchanged.
No `texture missing` lines appear for the loaded slot textures except the
corpus-wide missing `ToonRamp.bmp` reference in `DarknessArmor_BR.nif`.

## Out of scope

Projected texture effects. They are NIF-P1.4.

