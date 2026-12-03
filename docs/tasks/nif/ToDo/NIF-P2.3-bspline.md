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

## Out of scope

Sequence blending. It is NIF-P2.2.
