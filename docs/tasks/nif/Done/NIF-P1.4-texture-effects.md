---
id: NIF-P1.4
title: Texture effects
category: nif
status: done
priority: p1
depends_on: [NIF-P1.2]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - projection, filtering, clamping and plane enable have a consumer
  - one synthetic fixture per coordinate generation mode
  - NiTextureEffect moves from none to partial or full in the manifest
  - tools/verify is green
---

# NIF-P1.4 Texture effects

## Context

3,148 COMPACT and 3,118 LEGACY `NiTextureEffect` blocks are parsed and
ignored. Almost all use coordinate generation type 2. Two use type
805306368. Texture type 2 is the common case; two blocks use type 33554432.

## Scope

- Implement the authored texture-effect state: coordinate generation,
  texture type, filtering, clamping and plane enable.
- Use the referenced texture through the normal texture path.
- Keep the effect separate from the base and detail slots.
- If a mode has no client evidence, record it as an open gap instead of
  guessing.

## Acceptance

- A synthetic effect block produces a visible projection on a known surface.
- The corpus scan reports every coordinate generation mode as applied or
  explicitly unsupported.
- The manifest stage for `NiTextureEffect` is updated.

## Implementation

`texture_effect::load_texture_effect` reads the first supported
`NiTextureEffect` in a NIF and turns it into a `MapMaterial` slot:

- `coord_gen = 2` (`CG_SPHERE_MAP`) generates reflection UVs from
  `reflect(-V, N)` in `map_detail.wesl`.
- `coord_gen = 0/1` (`CG_WORLD_PARALLEL`/`CG_WORLD_PERSPECTIVE`) consume the
  authored row-major projection matrix and translation, with perspective
  divide for mode 1.
- `texture_type = 2` (`TEX_ENVIRONMENT_MAP`) adds the sampled effect after
  lighting. Types 0/1/3 have shader branches but no corpus evidence.
- `filtering` maps to nearest/bilinear/trilinear/anisotropic sampler state;
  `clamping` maps to the same address modes as the ordinary texture path.
- `enable_plane` discards the negative half-space. The authored normal and
  constant are passed as `effect_plane`.
- `affected_nodes` is empty in every corpus effect, so the effect applies to
  every part of the NIF. A non-empty list is an explicit gap because the
  runtime has no node-level effect mask yet.

The effect texture uses a dedicated binding (125/126), not the base or detail
slot. `texture_flags` bit 12 marks its presence.

## Corpus scan

`cargo run -p nifaudit -- --corpus COMPACT <client> --find-effects
--report screenshots/effects-audit.md --json screenshots/effects-audit.json`

COMPACT counts:

| State | Count | Disposition |
|---|---:|---|
| total | 3,148 | |
| `coord_gen = 2` sphere map | 3,146 | applied |
| `coord_gen = 805306368` | 2 | unsupported; invalid/unknown mode |
| `texture_type = 2` environment | 3,146 | applied |
| `texture_type = 33554432` | 2 | unsupported; same two blocks |
| filtering = 2 trilinear | 3,146 | applied |
| filtering = 0 nearest | 2 | unsupported; same two blocks |
| clamping = 0 clamp both | 3,146 | applied |
| clamping = 33554432 | 2 | unsupported; same two blocks |
| plane = 0 | 3,148 | applied |
| affected = 0 (all parts) | 3,148 | applied |

The two invalid blocks are in `resmap/nifs/common/MapLinkGate.nif`; their
source texture is also missing (`source = ?`). They are recorded as unsupported
instead of guessed.

## Verification

Unit tests:

- `projection_rows_are_row_major` covers the matrix/translation handoff.
- `only_environment_maps_with_known_coordinate_generation_are_applied` covers
  supported and unsupported coordinate/texture/affected combinations, including
  the two invalid 0x30000000 blocks.
- `effect_sampler_maps_filter_and_clamp` covers trilinear clamp-both and
  anisotropic wrap-wrap sampler state.

Synthetic fixtures (`examples/texture_effect.rs`): four bands, captured once
with the effect enabled and once disabled.

```powershell
cargo run -p fiesta-runtime --example texture_effect -- `
  --screenshot-on screenshots/nif-p1.4-effect-on.png `
  --screenshot-off screenshots/nif-p1.4-effect-off.png

cargo run -p fiesta-runtime --example image_diff -- `
  --a screenshots/nif-p1.4-effect-on.png `
  --b screenshots/nif-p1.4-effect-off.png `
  --out screenshots/nif-p1.4-effect-diff.txt `
  --label "NIF-P1.4 texture effect on/off" `
  --bands 4 --labels parallel,perspective,sphere,plane --min-delta 1
```

Measured over `960x720`:

| Band | Coordinate generation | Changed pixels | Mean abs RGB | Max abs RGB |
|---|---|---:|---:|---:|
| parallel | 0, world parallel | 12,150 (7.0312%) | 2.494531 | 74 |
| perspective | 1, world perspective | 15,374 (8.8970%) | 3.192326 | 74 |
| sphere | 2, sphere map | 13,190 (7.6331%) | 3.429657 | 119 |
| plane | 0, plane enabled | 12,150 (7.0312%) | 5.316451 | 119 |
| total | | 52,864 (7.6481%) | 3.608241 | 119 |

Captures: `screenshots/nif-p1.4-effect-on.png`,
`nif-p1.4-effect-off.png`, diff `nif-p1.4-effect-diff.png`.

Real fixtures:

- `ElderinGround.nif`: the two effects use `replection_sky.dds` (sphere map).
  The map capture changes from the flat black underside strip to the blue
  reflective strip, `screenshots/p1.4-eld-effect.png`.
- `Cos_WesternPink01_BELT.nif`: `WesternSky01_CH_Gmap.dds` gives the belt its
  sky reflection, `screenshots/p1.4-belt-effect.png`. The map harness still
  reports one part, one material, 95 positions and 95 normals with and without
  the render-state links.

## Out of scope

Shader-map semantics. They stay with NIF-P1.2.
