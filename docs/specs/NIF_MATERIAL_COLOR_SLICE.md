# Slice: authored material colour playback

Status: implemented and unit-tested; render preview captured.
Scope: `NiMaterialColorController` diffuse and self-illumination channels.

## Reference assets

### Emissive fixture

Legacy 2015 DE:
`reschar\Common\_C_Cos_Eff_Fire_C.nif`

| Item | Value |
|---|---|
| material | 401, `Material #1429` |
| controller | 403, target 401, `target_color = 3` (self-illumination) |
| interpolator / data | 404 / 405 |
| key mode | 2 (Bezier, zero tangents) |
| keys | `0.000 -> (0.9, 0.4, 0.1)`, `0.733 -> (0.9, 0.7, 0.4)`, `1.667 -> (0.8, 0.1, 0.1)` |

### Diffuse fixture

COMPACT (same asset family in Legacy):
`reseffect\B_Albireo_Attack.nif`

| Item | Value |
|---|---|
| material | 33, `fx_spark` |
| controller | 36, target 33, `target_color = 1` (diffuse) |
| interpolator / data | 37 / 38 |
| key mode | 2 (Bezier, zero tangents) |
| keys | `0.000 -> (1.0, 0.4, 0.0)`, `1.000 -> (0.9, 0.2, 0.0)` |

The same material also has an emissive controller (35, data 40:
`1.0/0.4/0 -> 1.0/0.2/0`), useful for channel isolation.

## Authored semantics

Gamebryo `NiMaterialColorController`:

- Target is `NiMaterialProperty`.
- `FIELD_MASK = 0x0007`; values: 0 ambient, 1 diffuse, 2 specular, 3
  self-illumination.
- `NiPoint3Interpolator` + `NiPosData`.
- Written colour components are clamped to `0..1`.

Bevy mapping used here:

- diffuse -> `StandardMaterial.base_color.rgb` (alpha preserved)
- self-illumination -> `StandardMaterial.emissive`
- ambient and specular remain explicit gaps.

At quarter time for the diffuse curve (`u = 0.25`, zero tangents):
`(0.984375, 0.36875, 0.0)`. Linear would give
`(0.975, 0.35, 0.0)`.

## Implementation

- `NiPosData` and `NiColorData` retain their authored interpolation mode.
- `Point3Track` samples linear, Bezier, TBC and step for vector channels.
  TBC follows `NiTCBFloatKey`/`NiInterpScalar::TCB` per component.
- `MapColorAnimation` carries a typed `MaterialColorField` and target material.
- `scene_build` collects every material-colour controller by material and
  channel; controllers do not overwrite UV or alpha channels.
- `apply_color_animations` applies diffuse/emissive with `0..1` clamping.
- `instance_color_channels` remaps colour channels onto each instance's cloned
  material handles, matching the UV/alpha path.

## Verification

- `point3_track_bezier_matches_the_reference_colour_curve`: reference diffuse
  quarter value and divergence from linear.
- `material_color_fields_map_to_the_expected_channels`.
- `material_color_applies_diffuse_and_emissive_without_touching_alpha`.
- `material_color_instances_are_independent`: two cloned materials, two times,
  update-order reversal.
- `tools/verify` remains the gate.

Render preview:

```powershell
cargo run -p fiesta-runtime --example detail_uv -- `
  --client "C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Client" `
  --nif "...\reseffect\B_Albireo_Attack.nif" `
  --screenshot screenshots/login/material-color.png `
  --time-a 0.25 --time-b 0.0 --capture-frame 90
```

## Limitations

- Ambient and specular are not applied.
- `NiColorData`-backed material colour is not part of this slice; the
  controller path uses `NiPosData`.
- Client comparison for these colour curves is not yet captured; Gamebryo
  source and authored data are the current evidence.
- The render preview uses two side-by-side instances; a same-instance
  before/after capture still needs a dedicated fixed-camera harness.
