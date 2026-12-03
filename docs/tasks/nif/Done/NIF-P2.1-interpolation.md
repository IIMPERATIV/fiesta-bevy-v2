---
id: NIF-P2.1
title: Interpolation for transform and quaternion tracks
category: nif
status: done
priority: p2
depends_on: [NIF-P1.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - translation, quaternion and scale tracks sample linear, Bezier, TBC and step
  - unit tests use keys whose expected value differs from linear
  - NiTransformData and NiKeyframeData stages are updated
  - tools/verify is green
---

# NIF-P2.1 Interpolation for transform and quaternion tracks

## Context

Float tracks already preserve and sample linear, Bezier, TBC and step with
Gamebryo tangents. Transform and quaternion tracks still sample linearly.

## Evidence

- 2,215,167 COMPACT and 2,201,824 LEGACY translation keys.
- 1,038,869 and 1,022,432 quaternion keys.
- 46,652 and 46,507 TBC keys.
- 307,205 and 304,550 forward and backward keys.

`NiTransformData` is input and partial. `NiKeyframeData` is input and partial.
`NiTransformInterpolator` is input and full only because the data it carries is
sampled linearly.

## Scope

- Extend the transform sampler to the same key modes as `FloatTrack`.
- Cover translation, quaternion and scale channels.
- Keep the existing cycle flags and authored timing.
- Do not change the float track path.

## Acceptance

- A synthetic transform track with a non-linear key pair differs from linear
  at the quarter point.
- A KF character and a NIF node both use the new sampler.
- `NiTransformData` and `NiKeyframeData` move to full in the manifest when the
  remaining channels are covered.

## Implementation

`NiTransformData`/`NiKeyframeData` now keep the per-channel key type instead of
discarding it:

- `rotation_type`, `xyz_rotation_types[3]`, `translation_type` and `scale_type`.
- The parser uses the typed key readers, so Bezier forward/backward values and
  TBC triples are retained per channel.

`map_animation::sample_float_keys`, `sample_vec3_keys` and `sample_quat_keys`
are the shared samplers:

- Float and vec3 use the same `bezier_value`/`tcb_value`/`tcb_tangents` math as
  `FloatTrack`.
- Quaternion linear uses shortest-path slerp. TBC uses component-wise
  `NiTCBQuatKey` tangents and normalizes the result. Quadratic quaternions
  derive Catmull-Rom-style neighbour tangents because `QuatKey` has no
  serialized forward/backward values. Step holds the first key until the next
  key time.
- Step compares `u >= 1`, matching the exact switch used by `FloatTrack`.

Both paths call the same samplers:

- NIF node: `NodeTrack` keeps `translation_interpolation`,
  `rotation_interpolation`, `euler_interpolations` and
  `scale_interpolation`; `sample()` uses the typed functions.
- KF character: `skin::eval_transform_interpolator` reads the types from
  `NiTransformData` and samples translation, quaternion and scale the same way.
- Euler XYZ rotation channels keep their own per-axis types.

Authored controller timing and cycle flags are unchanged.

## Corpus scan

`cargo run -p nifaudit -- --corpus COMPACT <client> --corpus LEGACY <legacy>
--report screenshots/keyframe-audit.md --json screenshots/keyframe-audit.json`

COMPACT / LEGACY counts:

| Channel | Type 0 | Linear 1 | Quadratic 2 | TBC 3 | XYZ 4 |
|---|---:|---:|---:|---:|---:|
| rotation | 7,202 / 7,104 | 2,947 / 2,901 | 0 / 0 | 404 / 403 | 12,748 / 12,552 |
| translation | 16,087 / 15,816 | 6,818 / 6,749 | 8 / 8 | 384 / 383 | 4 / 4 |
| scale | 10,819 / 10,653 | 226 / 226 | 12,245 / 12,070 | 11 / 11 | 0 / 0 |
| XYZ axis | 31,659 / 31,224 | 1,219 / 1,222 | 37,025 / 36,434 | 0 / 0 | 0 / 0 |

Total TBC keys: 46,652 / 46,507. Forward/backward keys: 307,205 / 304,550.
There are no authored quadratic quaternion channels. Four translation blocks
carry type 4, which is not a translation key type; they fall back to linear.

## Verification

Unit tests:

- `transform_translation_samples_bezier_tbc_and_step` uses non-linear tangents
  and a TBC curve whose quarter value is `0.15625` instead of linear `0.25`.
- `transform_scale_samples_bezier` asserts a Bezier quarter value above the
  linear `1.5` and covers step at the next key.
- `quaternion_tbc_differs_from_slerp_and_step_holds` compares slerp, derived
  quadratic and TBC quaternions and checks the step hold.
- `node_track_uses_the_authored_translation_interpolation` exercises the NIF
  `NodeTrack::sample` path.
- `kf_transform_uses_the_authored_interpolation` exercises
  `skin::eval_transform_interpolator` through a synthetic `NiTransformData`.

`NiTransformData` and `NiKeyframeData` move from `partial` to `full` in the NIF
manifest. `tools/verify` is the acceptance gate.

## Out of scope

BSpline interpolation. It is NIF-P2.3.
