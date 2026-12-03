---
id: NIF-P2.1
title: Interpolation for transform and quaternion tracks
category: nif
status: todo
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

## Out of scope

BSpline interpolation. It is NIF-P2.3.
