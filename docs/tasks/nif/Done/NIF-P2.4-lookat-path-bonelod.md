---
id: NIF-P2.4
title: Look-at flags, path banking and bone LOD
category: nif
status: done
priority: p2
depends_on: [NIF-P2.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - look-at flags are interpreted
  - path follow-axis and banking are applied
  - bone LOD is a runtime choice
  - the three manifests are updated
  - tools/verify is green
---

# NIF-P2.4 Look-at flags, path banking and bone LOD

## Context

Three related gaps: look-at flags are ignored, path banking and follow-axis
are ignored, and bone LOD is parsed for diagnostics but never applied.

## Evidence

- 6 look-at interpolators, all flags `0x0004`.
- 1,242 COMPACT and 1,253 LEGACY path interpolators. Follow-axis 0 is 1,209
  and 1,219; axis 1 is 27 and 28; axis 2 is 6 and 6. Bank direction 1 is
  1,242 and 1,253.
- 665 and 665 bone-LOD controllers with 1,979 LODs and node groups.

## Scope

- Honor the look-at flags instead of applying rail and aim unconditionally.
- Apply path follow-axis rotation and banking, and the authored smoothing.
- Make bone-LOD selection a runtime choice instead of always using the highest
  LOD.
- Keep the current camera sample separate.

## Acceptance

- A look-at fixture covers both flag states.
- A path fixture covers both follow axes and banking.
- A bone-LOD fixture switches to a lower LOD at the authored threshold.
- `NiLookAtInterpolator`, `NiPathInterpolator` and `NiBoneLODController` are
  updated in the manifest.

## Implementation

### Look-at

`map_animation::apply_look_at` follows Gamebryo's
`NiLookAtInterpolator::Update`:

- `flags & 0x0001` flips the look direction.
- `(flags >> 1) & 0x3` selects the local X, Y or Z column that points at the
  target.
- The up vector is world Z, falling back to Y when the aim is vertical; the
  frame is converted into the parent's rotation space.
- The roll interpolator post-multiplies a Z rotation by `-roll`.
- Invalid `FLT_MAX` translation/scale sentinels fall back to the node's static
  transform.

### Path

New `fiesta-runtime::path` module:

- `Path::from_blocks` resolves `NiPosData`, `NiFloatData` and the flags.
- The percentage track is sampled with its authored key mode.
- `CONST_VELOCITY` uses Gamebryo's Gaussian-quadrature arc length and Newton
  inversion; without it the percentage maps to path key time.
- `FOLLOW` builds the reference frame from the path derivative: tangent, world
  Z up, right, then applies `FLIP` and the authored follow axis.
- `ALLOW_FLIP` uses the curvature normal with the authored smoothing blend.
- `BANK` rolls around the tangent by `bank_dir * max_bank_angle`, scaled by
  `4/pi * atan(curvature / max_curvature)` when curvature is below the path
  maximum.
- `NodeTrack` carries an optional `Path` for loose controllers and sequence
  controlled blocks.

### Bone LOD

`nif_query::BoneLod` exposes the authored node and shape/skin groups. The
authored `lod` field is the default level. `level_for_distance` applies a
runtime threshold table; `NiBoneLODController` stores no distance itself, so
the threshold table is the caller's LOD policy and the test fixture authors
`[5, 15]`. `skin::build_skin_part_from` accepts the selected skin instance and
`scene_build::build_nif_parts_with_bone_lod` threads the level through part
construction while `build_nif_parts` keeps the default.

## Verification

Unit tests:

- `follow_axis_zero_puts_local_x_on_the_tangent`,
  `follow_axis_one_puts_local_y_on_the_tangent` and
  `follow_axis_two_puts_local_z_on_the_tangent`.
- `constant_velocity_reparameterises_by_arc_length`.
- `banking_rolls_the_frame_around_the_tangent`.
- `allow_flip_uses_the_curvature_normal_and_smoothing`.
- `look_at_axis_and_flip_follow_the_authored_flags` covers X/Z axes and flip.
- `bone_lod_resolves_levels_and_skins` and
  `bone_lod_distance_table_switches_at_each_threshold`.
- `nif_path_follow_builds_a_rotating_track` builds a synthetic NIF and samples
  the `NodeTrack`.
- `real_path_nif_builds_finite_follow_tracks` and
  `real_look_at_nif_builds_finite_aim_tracks` run when `FIESTA_CLIENT_DIR` is
  set.

`NiLookAtInterpolator`, `NiPathInterpolator` and `NiBoneLODController` are
full runtime blocks in the manifest. `tools/verify` is the acceptance gate.

## Out of scope

Scene LOD nodes and range LOD data. They are NIF-P4.1.
