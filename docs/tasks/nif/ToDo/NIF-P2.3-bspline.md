---
id: NIF-P2.3
title: Compressed BSpline evaluation
category: nif
status: todo
priority: p2
depends_on: [NIF-P2.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - transform, float and point3 BSpline tracks evaluate control points and quantisation ranges
  - unit tests use known control points
  - NiBSplineBasisData, NiBSplineData and the three compressed interpolators are updated
  - tools/verify is green
---

# NIF-P2.3 Compressed BSpline evaluation

## Context

Compressed BSpline interpolation is not implemented. The transform variant is
logged and skipped. The float and point3 variants are registered but absent
from NIFs; they do appear in KFs.

## Evidence

NIFs:

| Type | COMPACT | LEGACY |
|---|---:|---:|
| `NiBSplineCompTransformInterpolator` | 477 | 559 |
| `NiBSplineCompFloatInterpolator` | 0 | 0 |
| `NiBSplineCompPoint3Interpolator` | 0 | 0 |
| `NiBSplineBasisData` | 24 | 28 |
| `NiBSplineData` | 24 | 28 |

KFs add 160,086 and 158,681 transform instances, 844 and 864 float instances,
93 and 100 point3 instances, 7,996 and 7,930 basis blocks, 8,079 and 8,014 data
blocks.

## Scope

- Implement the Gamebryo compressed BSpline evaluator.
- Cover the transform, float and point3 variants.
- Use the authored basis data, quantisation ranges and control point counts.
- Keep the existing non-BSpline paths unchanged.

## Acceptance

- A synthetic compressed track with known control points evaluates to the
  expected value at a known time.
- A KF with a BSpline transform plays instead of being skipped.
- The five BSpline types move from none or input to full in the manifest.

## Implementation

New `fiesta-runtime::bspline` module:

- `Channel` is an authored handle plus compact `offset`/`half_range`.
- `Transform`, `Float` and `Point3` resolve `NiBSplineData` and
  `NiBSplineBasisData`.
- Open uniform cubic basis: `u = t * (control_points - 3)`, four control
  points per segment, the same weights for every channel.
- Handles are start indices into the control-point array; translation strides
  3, rotation 4, scale/float 1, point3 3. `0xFFFF` keeps the authored base
  value.
- Compact shorts map as `offset + raw / 32767 * half_range`; float control
  points are used directly when no compact array exists.

Runtime wiring:

- `NodeTrack` carries an optional `bspline::Transform`. Loose NIF
  `NiTransformController` and `NiControllerSequence` clips both build that
  track and sample it through the existing cycle flags.
- `skin::eval_bspline_interpolator` now uses the shared evaluator, so the KF
  path and the NIF path share one implementation.
- `FloatTrack::from_interpolator` and `Point3Track::from_interpolator` accept
  the compressed float/point3 variants; existing alpha, texture-transform and
  material-colour consumers can sample them.

## Corpus evidence

NIFs:

| Type | COMPACT | LEGACY |
|---|---:|---:|
| `NiBSplineCompTransformInterpolator` | 477 | 559 |
| `NiBSplineCompFloatInterpolator` | 0 | 0 |
| `NiBSplineCompPoint3Interpolator` | 0 | 0 |
| `NiBSplineBasisData` | 24 | 28 |
| `NiBSplineData` | 24 | 28 |

KFs: 160,086 / 158,681 transform instances, 844 / 864 float, 93 / 100 point3,
7,996 / 7,930 basis and 8,079 / 8,014 data blocks.

Measured real fixture `reschar/AdlAertsina/AdlAertsina_Bip01_Idle.kf`:
48 blocks, 12 compressed transform tracks, 62 control points, 3,720 compact
shorts. Rotation handles are 0, 434, 682, ... with a four-short stride and
translation handles 248, ... with a three-short stride, confirming the handle
index model. A sample at 0s and 1s produces different finite poses.

## Verification

Unit tests:

- `cubic_weights_are_the_uniform_basis` checks the basis weights and partition
  of unity.
- `compact_channel_maps_offset_and_half_range` checks the signed-short range
  endpoints and centre.
- `transform_handles_use_control_point_indices` builds translation, identity
  rotation and scale channels at their real handle offsets and verifies the
  base fallback for `0xFFFF`.
- `float_and_point3_use_the_same_quantisation` checks scalar and point3
  channels.
- `nif_bspline_transform_builds_a_sampling_track` builds a synthetic NIF with
  a BSpline transform controller and checks that the `NodeTrack` samples two
  different values.
- `kf_bspline_transform_plays` loads the real idle KF when
  `FIESTA_CLIENT_DIR` is set and checks that the pose changes between 0s and
  1s.

`NiBSplineBasisData`, `NiBSplineData` and the three compressed interpolators
move to full in the manifest. `tools/verify` is the acceptance gate.

## Out of scope

Sequence blending. It is NIF-P2.2.
