# Slice: authored material colour playback

Status: closed 2026-12-03 for diffuse and self-illumination. Ambient and
specular are explicit renderer gaps. Client visual comparison remains
unverified.

Scope: `NiMaterialColorController` fields 0-3 on `NiMaterialProperty`.

## Closure state

| Item | State | Evidence |
|---|---|---|
| diffuse (field 1) | supported | authored key evaluation, unit test, same-instance render |
| self-illumination (field 3) | supported | authored key evaluation, unit test, same-instance render |
| ambient (field 0) | closed as renderer gap | Gamebryo/D3D semantics, client shader constants, Bevy material limits |
| specular (field 2) | closed as renderer gap | Gamebryo/D3D semantics, client shader constants, Bevy material limits |
| `NiColorData`-backed material colour | closed as corpus-absent | 4,141 controllers swept in both corpora; zero colour-data sources |
| same-instance before/after | supported | fixed-camera harness, two captures, pixel-difference summary |
| client comparison | unverified | no deterministic character-costume replay in the install |

## Reference assets

### Emissive fixture

Legacy 2015 DE:
`reschar\Common\_C_Cos_Eff_Fire_C.nif`

| Item | Value |
|---|---|
| material | 401, `Material #1429` |
| static material | ambient/specular `(0.36, 0.30, 0.42)`, diffuse `(0.63, 0.13, 0.91)`, static emissive `(0.91, 0.39, 0.14)`, alpha 0 |
| controller | 403, target 401, `target_color = 3` (self-illumination) |
| interpolator / data | 404 / 405 |
| key mode | 2 (Bezier, zero tangents) |
| keys | `0.000 -> (0.9, 0.4, 0.1)`, `0.733 -> (0.9, 0.7, 0.4)`, `1.667 -> (0.8, 0.1, 0.1)` |
| alpha | controller 402 drives `0.0 -> 0.5 -> 0.0`; held at 0.5 by `--alpha-time 0.25` |

### Diffuse fixture

COMPACT (same asset family in Legacy):
`reseffect\B_Albireo_Attack.nif`

| Item | Value |
|---|---|
| material | 33, `fx_spark` |
| static material | ambient `(0, 0, 0)`, diffuse `(1.0, 0.35, 0)`, specular `(0.9, 0.9, 0.9)`, emissive `(1.0, 0.35, 0)` |
| controller | 36, target 33, `target_color = 1` (diffuse) |
| interpolator / data | 37 / 38 |
| key mode | 2 (Bezier, zero tangents) |
| keys | `0.000 -> (1.0, 0.4, 0.0)`, `1.000 -> (0.9, 0.2, 0.0)` |
| alpha | controller 34 drives `0 -> 1` at 0.1 and `1 -> 0` after 0.5; held at 1.0 by `--alpha-time 0.25` |

The same material also has an emissive controller (35, data 40:
`1.0/0.4/0 -> 1.0/0.2/0`). The harness can select one field at a time so the
two channels are measured independently.

## Authored semantics

Gamebryo `NiMaterialColorController`:

- Target is `NiMaterialProperty`.
- `FIELD_MASK = 0x0007`; values: 0 ambient, 1 diffuse, 2 specular, 3
  self-illumination.
- `NiPoint3Interpolator` + `NiPosData`.
- Written colour components are clamped to `0..1`.

Bevy mapping:

- diffuse -> `StandardMaterial.base_color.rgb` (alpha preserved)
- self-illumination -> `StandardMaterial.emissive`
- ambient and specular are not written to `StandardMaterial` because it has
  no per-material ambient colour and no coloured specular term.

At quarter time for the diffuse curve (`u = 0.25`, zero tangents):
`(0.984375, 0.36875, 0.0)`. Linear would give
`(0.975, 0.35, 0.0)`. At three-quarter time:
`(0.915625, 0.23125, 0.0)`.

### Why ambient and specular are a renderer gap

The 2015 client consumes the material channels. Measured evidence:

- `shader\AlphaTextureBlender.NSF` declares `Implementation FixedFunction`,
  `Lighting = true`, and uses `TA_Diffuse` stages. The D3D9 fixed-function
  lighting path multiplies material ambient by the ambient light and material
  specular by the light specular (with the material power).
- `shader\Skinning.fx` is a compiled FX binary whose constant table contains
  `MaterialDiffuse`, `MaterialSpecular`, `MaterialSpecularPower`,
  `MaterialAmbient`, `AmbientLightColor`, `PointLightAmbient`, and
  `DirectionalLightSpecular`.
- `Fiesta.bin` (2015) contains the strings `NiMaterialColorController`
  (offset 5,993,056), `NiMaterialProperty` (6,008,296), `MaterialAmbient`
  (6,148,528), and `MaterialSpecular` (6,148,544).

Bevy's `StandardMaterial` exposes one scalar `reflectance`, one `metallic`
and one `perceptual_roughness`; it has no per-material ambient colour and no
coloured specular parameter. Its ambient term is a global light, not a
material tint. Writing these values into `base_color`, `emissive` or
`reflectance` would be an approximation. A faithful mapping needs the legacy
Phong/fixed-function material path from backlog P1.1, so fields 0 and 2 stay
explicit gaps here.

Runtime contract:

- `MaterialColorField::has_renderer_mapping()` is true only for diffuse and
  emissive.
- `apply_color_animations` skips the other fields.
- `NIF_TRACE_MATERIAL_COLOR=1` prints every skipped controller with its NIF
  path, controller index and field.
- The audit stage for `NiMaterialColorController` remains `partial` and names
  the exact counts.

## `NiColorData` audit

`nifaudit --find-color` now reports, for every controller, the target block,
the interpolator block and the data block. Measured 2026-12-03:

| Corpus | controllers | diffuse | emissive | ambient | specular | `NiPoint3Interpolator` + `NiPosData` | no evaluable source | `NiColorData` / `NiColorInterpolator` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| COMPACT | 2,129 | 199 | 1,831 | 69 | 30 | 2,079 | 50 | 0 |
| Legacy | 2,012 | 196 | 1,722 | 66 | 28 | 1,961 | 51 | 0 |

"no evaluable source" = 47/48 controllers with `interpolator = -1` plus 3/3
with an out-of-range reference. No material-colour controller references
`NiColorData`; no `NiColorInterpolator` block exists in either corpus. The
`NiColorData` stages stay open for the particle/colour families that do use
them, not for this controller.

The material-colour track now rejects a present non-`NiPosData` source
instead of substituting the interpolator constant. That case has a unit test
and no corpus occurrence.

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

Numeric and unit evidence:

- `point3_track_bezier_matches_the_reference_colour_curve`: reference diffuse
  quarter value and divergence from linear.
- `material_color_fields_map_to_the_expected_channels`: all four fields plus
  the renderer-mapping contract.
- `material_color_applies_diffuse_and_emissive_without_touching_alpha`:
  ambient/specular channels in the same batch do not leak into the result.
- `material_color_instances_are_independent`: two cloned materials, two times,
  update-order reversal.
- `point3_track_rejects_non_posdata_instead_of_using_a_constant`.
- `point3_track_uses_the_interpolator_value_when_no_data_block_exists`.

Same-instance render evidence:

Both reference parts carry the authored `APP_CULLED` flag. The harness
respects it by default. A standalone NIF has no effect-system visibility
controller to show an active effect, so the evidence runs set the documented
`NIF_KEEP_CULLED=1` override, matching the menu's debug path. That override is
part of the evidence, not hidden.

```powershell
# Diffuse: B_Albireo_Attack, material node 30, authored alpha 1.0 at both times.
$env:NIF_KEEP_CULLED = "1"
cargo run -p fiesta-runtime --example material_color -- `
  --client "C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Client" `
  --nif "...\reseffect\B_Albireo_Attack.nif" `
  --screenshot-a screenshots/login/material-color-diffuse-a.png `
  --screenshot-b screenshots/login/material-color-diffuse-b.png `
  --diff screenshots/login/material-color-diffuse-diff.txt `
  --time-a 0.25 --time-b 0.75 --alpha-time 0.25 --field diffuse --node 30 `
  --capture-frame-a 240 --capture-frame-b 300

# Emissive: _C_Cos_Eff_Fire_C, material node 398, authored alpha 0.5 at both times.
# No harness lights: the NIF has no authored lights and this isolates emissive.
cargo run -p fiesta-runtime --example material_color -- `
  --client "C:\Users\Fuchs\Downloads\Fiesta\Legacy\Fiesta Online 2015\Fiesta Online DE" `
  --nif "...\reschar\Common\_C_Cos_Eff_Fire_C.nif" `
  --screenshot-a screenshots/login/material-color-emissive-a.png `
  --screenshot-b screenshots/login/material-color-emissive-b.png `
  --diff screenshots/login/material-color-emissive-diff.txt `
  --time-a 0.25 --time-b 0.5 --alpha-time 0.25 --field emissive --node 398 `
  --capture-frame-a 240 --capture-frame-b 300 --no-lights
```

Measured summaries (fixed camera, same instance, same scene; only the selected
material-colour track advances, while the authored alpha track is held at one
authored time so opacity cannot confound the diff):

| Fixture | Changed pixels | Mean abs RGB | Max abs | Bounding box |
|---|---:|---:|---:|---|
| diffuse, 0.25 -> 0.75 | 19,250 / 921,600 (2.0888%) | 0.058383 | 6 | 548,264 - 735,451 |
| emissive, 0.25 -> 0.5 | 16,179 / 921,600 (1.7555%) | 0.059140 | 11 | 578,341 - 701,524 |

The harness uses the normal `build_nif_parts`, `clone_instance_material` and
`instance_color_channels` path. It does not force opacity; the authored alpha
tracks are held at one authored time because the fixtures are transparent
effects. It respects
authored culling and uses `NIF_KEEP_CULLED=1` for the two `APP_CULLED` effect
parts as stated above. It does not apply UV tracks. The diffuse run uses the
fixed harness light rig (ambient 800, directional 12,000); the emissive run
uses no harness lights because the NIF has none. The images are in the
git-ignored `screenshots/login/` directory; the numbers above are the durable
record.

## Client comparison

Attempted 2026-12-03:

- `_C_Cos_Eff_Fire_C.nif` is a character costume effect, not a menu asset.
  The 2015 install has no offline model viewer, and the login/menu data does
  not reference the file.
- A deterministic client frame would require a live server, an account with
  the costume equipped, and a fixed camera/time. That state is not available
  in this workspace, and modifying the installed client to force the asset is
  outside the slice.
- Therefore no 2015 client image was captured. Client fidelity for the colour
  curves is **unverified**. The client shader constants and the authored keys
  are the current client-side evidence, not a pixel comparison.

If a client capture becomes possible, compare the same times (0.25/0.75 for
the diffuse fixture, 0.25/0.5 for the emissive fixture) with the harness
images.

## Remaining open state

- Ambient and specular material colour, together with static ambient/specular
  and static emissive mapping, belong to P1.1 material translation.
- `NiColorData` remains open for the particle/colour consumers that use it.
- Client visual comparison for these fixtures remains unverified.
