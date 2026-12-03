---
id: NIF-DETAIL-UV
title: Animated detail UV on the authored slot
category: nif
status: done
closed: 2026-12-03
evidence:
  - crates/fiesta-runtime/src/map_animation.rs
  - crates/fiesta-runtime/examples/detail_uv.rs
---
# Slice: animated detail UV on the authored slot

Status: implemented and unit-tested; original-asset render preview captured.
Scope: shared runtime path, no scene-specific branch.

## Reference asset

Legacy 2015 DE:
`reschar\Common\_C_Cos_Eff_Fire_C.nif`

| Item | Value |
|---|---|
| texturing block | 408 |
| detail texture | `WaveFire_02.dds`, UV set 0 |
| controller | 409, target 408, slot 2, operation 1 |
| interpolator / data | 425 / 426 |
| keys | `0.000 -> 0.000`, `1.667 -> 0.500` |
| tangents | in/out 0 at both keys (Bezier `NiKeyType` 2) |
| base channels | 411–414 on slot 0, plus 410 on slot 1 (dark) |

The controller clock is `start=0`, `stop=1.667`, `frequency=1`,
`flags=0x000C`.

## Authored semantics

Gamebryo source used as evidence:

- `NiBezFloatKey::LoadBinary` reads `m_fInTan` then `m_fOutTan`; the NIF
  fields map to `FloatKey.forward` (in) and `FloatKey.backward` (out).
- `NiBezFloatKey::CubicCoefs` uses key0 out-tangent and key1 in-tangent.
- `NiInterpScalar::Bezier` computes
  `A = 3*(Q-P) - (DQ + 2*DP)`, `B = DP + DQ - 2*(Q-P)`,
  `value = P + (DP + (A + B*t)*t)*t`.

For the reference keys, at `t=0.25` of the segment:

- authored Bezier value: `0.078125`
- old linear value: `0.125`

The midpoint is identical for this symmetric curve; quarter time is the
discriminating sample.

## Implementation

- `fiesta-nif`: `FloatData` retains its authored `interpolation` value.
- `fiesta-runtime::FloatTrack` retains full `FloatKey` data and samples
  linear, Bezier, TBC and step/constant modes. TBC follows
  `NiTCBFloatKey::CalculateDVals` and `NiInterpScalar::TCB`.
- `MapUvAnimation` now carries `slot`; `scene_build` collects **all**
  controllers on a texturing property instead of keeping one per target.
- `compose_uv_channels` groups channels per material and composes slot 0
  (base) and slot 2 (detail) independently. A later channel cannot erase a
  sibling.
- `MapDetailParams` carries a 2x2 detail UV matrix and translation;
  `map_detail.wesl` applies it to the detail sample only.
- `apply_uv_animations` is the single path used by the menu scene and the
  map animation system. Material handles are instance-local, so two copies
  can advance at different times.

## Binding follow-up

- `MapUvAnimation` keeps `shader_map`. Shader-map channels are excluded from
  ordinary base/detail composition instead of being misrouted. Real fixtures:
  `resmap\field\RouVal01\DarkVallyEffect.nif` (texturing 30, controller 31)
  and `DarkVallyWaterRoad.nif` (texturing 13, controller 14).
- The static `TexDesc` transform is the starting state. `tex_desc_transform`
  applies translation, scale, rotation and center pivot. Reference:
  `reschar\AdlFH_Salare\AdlFH_Salare.nif`, texturing 201, detail descriptor
  translation `(0, -0.3)`, controller 202 slot 2 op 1, data 210.
- `clone_instance_material` plus `instance_uv_channels` and
  `instance_alpha_channels` give each spawned instance local material state.
  The menu scene uses this path; the preview uses the same helpers.
- Step keys switch to the next value at exactly `t == next_key.time`, matching
  `NiStepFloatKey::Interpolate` when `fNormTime == 1`.

## Verification

- `float_track_bezier_differs_from_linear_between_keys`: reference curve,
  quarter value `0.078125`, linear `0.125`.
- `float_track_step_holds_the_left_key`: includes the exact next-key boundary.
- `uv_channels_compose_without_losing_siblings`: slot 2 op0 + op1 plus slot 0
  compose; base and detail are separate.
- `uv_authored_transforms_survive_and_shader_maps_stay_out`: authored base and
  detail transforms survive; a shader-map channel does not write the base.
- `uv_instances_advance_independently`: two material handles, two times; the
  first instance is unchanged when only the second is advanced.
- `cloned_instance_channels_are_isolated`: the normal clone/remap helpers keep
  two instances independent, including update-order reversal.
- `tex_desc_transform_pivots_and_translates`: descriptor transform math.
- Original-asset render preview:

```powershell
cargo run -p fiesta-runtime --example detail_uv -- `
  --client "C:\Users\Fuchs\Downloads\Fiesta\Legacy\Fiesta Online 2015\Fiesta Online DE" `
  --nif "...\reschar\Common\_C_Cos_Eff_Fire_C.nif" `
  --screenshot screenshots/login/detail-fire-only.png `
  --time-a 0.41675 --time-b 0.0 --detail-only --capture-frame 90
```

The preview renders the same asset twice with independent detail clocks; the
two instances show different detail states while sharing mesh/texture data.

## Limitations

- Only slots 0 (base) and 2 (detail) are applied. Shader-map channels are
  excluded from ordinary composition but not rendered; slots 1/3/4/5/6 remain
  open.
- `TexDesc.transform_method` is not interpreted; the affine pivot order is
  reconstructed and needs client confirmation.
- Vec3, quaternion and colour key tracks still sample linearly; this slice
  covers float tracks only.
- The preview forces material alpha opaque and skips APP_CULLED to make the
  effect visible. Game visibility/alpha behavior is unchanged.
- The original client was not captured for this effect; Gamebryo source plus
  the authored asset are the evidence. Client comparison remains a separate
  verification item.
