---
id: NIF-P8.14
title: Euler transform order and account cloud card rotation
category: nif
status: done
priority: p2
depends_on: [NIF-P2.1, NIF-P8.12]
evidence:
  - crates/fiesta-runtime/src/map_animation.rs
  - crates/fiesta-runtime/src/scene_graph.rs
  - crates/fiesta-runtime/src/nif_query.rs
  - game/src/menu/scene.rs
  - crates/fiesta-nif/src/manifest.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/Done/NIF-P8.12-account-scene-visual-fixes.md
acceptance:
  - NIF XYZ Euler keys are composed in the authored order X then Y then Z (Rz * Ry * Rx), not Bevy's default XYZ order
  - a LoginBackground fixture test proves node 348 Plane09 samples the authored rotation at t=0 within 0.1 degrees of its static matrix
  - the opening_sky04 cloud card (block 352, node 348) is no longer hidden by a view-angle rule; authored scene geometry is never hidden to hide a transform defect
  - fixed-time account traces at t=0, 5, 10, 15 and 22.3 report the card normal and the camera dot product, and the card is in front of the camera at t=5 instead of edge-on
  - a corpus scan reports NiTransformData Euler tracks whose t=0 sample differs from the static node matrix by more than 0.5 degrees, and the fixed build reduces that set to zero for constant tracks
  - the NIF audit manifest reflects the Euler path, docs/generated/NIF_TRANSLATION_AUDIT.md is regenerated, and tools/verify is green
---

# NIF-P8.14 Euler transform order and account cloud card rotation

## Report

The account backdrop is missing the cloud layer on the pane at block 352
(`NiTriStrips`, `opening_sky04.tga`) under node 348 (`Plane09`). The pane is a
curved strip, not a flat billboard. The user's NifSkope capture marks block 352
as the pane the texture is projected onto.

This is a regression introduced by the P8.12 workaround, but the workaround
was hiding a deeper defect: the runtime composes authored XYZ Euler rotations
in the wrong order.

## Evidence

### The authored transform

- `LoginBackground.nif` block 351 (`NiTransformData`) uses rotation type 4
  (XYZ Euler) with two constant keys per axis:
  - X = `2.3841858e-7`
  - Y = `-2.0083923` rad
  - Z = `1.5707963` rad
- The static node matrix for node 348 (`av_matrix`) has these columns:
  - X = `(0, -0.4238, 0.9058)`
  - Y = `(-1, 0, 0)`
  - Z = `(0, -0.9058, -0.4238)`
- The same matrix decomposes to `Rz * Ry * Rx` at those Euler angles.

### The runtime transform

`NodeTrack::sample` at `crates/fiesta-runtime/src/map_animation.rs:932` uses:

```rust
Quat::from_euler(EulerRot::XYZ, x, y, z)
```

Bevy's `EulerRot::XYZ` composes `Rx * Ry * Rz`, the reverse of the authored
order. For node 348 this produces:

- sampled columns: X = `(0, 1, 0)`, Y = `(0.4238, 0, -0.9058)`,
  Z = `(-0.9058, 0, -0.4238)`
- sampled Bevy normal: `(-0.9058, -0.4238, 0)`
- static Bevy normal: `(0, -0.4238, 0.9058)`
- error: **146.51 degrees**

`Quat::from_euler(EulerRot::ZYX, z, y, x)` matches the static matrix to
**0.00 degrees** on this node.

Because the card is rotated about 90 degrees away from its authored pose, its
normal is nearly perpendicular to the camera for much of the rail. P8.12's
`BACKGROUND_CARD_EDGE_ON_DOT = 0.15` rule then hides the card. The measured
dot products make the regression explicit:

| scene time | wrong-rotation dot | corrected dot | P8.12 rule |
|---|---|---|---|
| 0.0 | -0.346 | +0.151 | visible, grazing |
| 5.0 | -0.033 | +0.853 | hidden: `abs(dot) < 0.15` |
| 10.0 | +0.105 | +0.975 | hidden: `abs(dot) < 0.15` |

At `t=0` the wrong rotation leaves the card visible only at a grazing angle;
from about `t=2.5` onward the hide rule removes it completely. That is exactly
the reported behaviour: first a pane that could only be seen from the side,
then no cloud layer at all. The corrected dot is not close to the threshold
except at `t=0`, so the fix also removes the flicker risk.

### Scope

A scan of `LoginBackground.nif` found 25 Euler tracks and 20 whose `t=0`
sample differs from the static node matrix by more than 0.5 degrees. The
largest are:

- node 348 `Plane09`: 146.51 degrees (the cloud card)
- node 1008 `Helix15`: 167.49 degrees
- node 1112 `Object140`: 153.92 degrees
- node 786 `Bone10`: 138.00 degrees
- node 749 `Bone02`: 114.32 degrees

This is an engine-level transform defect, not a scene-specific card problem.

## Required change

1. Fix the Euler conversion in `NodeTrack::sample` so NIF XYZ keys are
   composed X, then Y, then Z (`Rz * Ry * Rx`). Do not special-case block 352
   or `opening_sky04`.
2. Add a fixture test that parses `LoginBackground.nif`, builds the node
   animation, and asserts node 348's sampled rotation at `t=0` matches the
   static node matrix. Also cover one non-constant Euler track once one is
   found, so the test is not only a constant-key shortcut.
3. Remove the cloud-specific visibility override from
   `game/src/menu/scene.rs` (`BACKGROUND_CARD_EDGE_ON_DOT` and the
   `CloudOverlay` branch). The authored card is allowed to become edge-on
   naturally; hiding authored geometry is not a fix. Keep or drop
   `BackgroundCardRole` as diagnostics, but no role may drive visibility.
4. Add a deterministic trace that prints, at `t=0, 5, 10, 15, 22.3`, the card
   position, authored normal, camera position and dot product. At `t=5` the
   dot must be clearly positive with the corrected rotation.
5. Check the other Euler tracks in the corpus after the fix. Constant tracks
   must match the static matrix; animated tracks must match their authored
   first key at `t=0`. Record the remaining mismatch set in the task evidence
   instead of silently accepting it.
6. Update `crates/fiesta-nif/src/manifest.rs` for `NiTransformData` Euler handling if
   the stage claim changes, regenerate
   `docs/generated/NIF_TRANSLATION_AUDIT.md`, and run `tools/verify`.

## Relationship to P8.12

P8.12 closed as if the authored transform were correct and only the view angle
were degenerate. Its acceptance item "sky and cloud cards no longer contribute
an edge-on line" was met by hiding the `opening_sky04` card. That workaround is
superseded here: the card was edge-on because the Euler conversion produced a
wrong rotation, and hiding it removed the cloud layer instead of repairing it.
P8.12 must not be reopened, but its hide rule must be removed.

## Implementation

- `NodeTrack::sample` now converts NIF XYZ Euler keys with
  `Quat::from_euler(EulerRot::ZYX, z, y, x)`, i.e. `Rz * Ry * Rx`.
- The `BACKGROUND_CARD_EDGE_ON_DOT` constant and the cloud-overlay visibility
  loop were removed from `game/src/menu/scene.rs`. No authored card is hidden
  because of the view angle. `BackgroundCardRole` remains a typed diagnostic
  helper only and no longer feeds visibility.
- `NiTransformData` in the audit manifest now states the authored Euler order.

## Measurements

### Fixture

`LoginBackground.nif` node 348 (`Plane09`) samples the authored static matrix
at `t=0` with an error below **0.1°**. The `login_euler_tracks_use_the_authored_order`
test scans the same NIF:

- 25 Euler tracks: 12 constant, 13 animated
- 0 constant tracks differ from the static matrix by more than 0.5°
- 0 animated tracks differ from their authored first-key composition by more
  than 0.1°

### Card trace

`login_cloud_card_faces_the_camera_after_the_euler_fix` prints the card
position, normal, camera position and dot product:

| scene time | dot |
|---|---:|
| 0.0 | 0.151 |
| 5.0 | 0.853 |
| 10.0 | 0.975 |
| 15.0 | 0.975 |
| 22.3 | 0.974 |

The corrected card faces the camera from `t=5` onward; the old 0.15 cull
threshold is no longer needed and is gone.

### Corpus scan

The ignored `corpus_euler_tracks_use_the_authored_order` test scanned the
COMPACT client:

- 9,236 NIF files, 9,236 parsed, 0 failed
- 12,506 Euler tracks: 4,737 constant, 7,769 animated
- 0 constant tracks differ from the static matrix by more than 0.5°
- 0 animated tracks differ from their authored first-key composition by more
  than 0.1°
- 904 animated tracks intentionally differ from the static matrix at `t=0`
  because their authored first key is not the static pose; the largest
  remaining differences are recorded from the scan output (worst: nodes 8 and
  384 at 179.5°, node 504 at 179.32°, nodes 54 and 158 at 179.04°). This set is
  authored data, not an Euler-order error.

### Visual check

Fixed-time captures with `MENU_SCENE_TIME=5` and `10` show the
`opening_sky04` cloud card in front of the camera; the cloud layer is no longer
missing. These captures are local evidence only; the deterministic tests are
the acceptance proof.

## Non-goals

- Do not rotate, move or rescale block 352 in the game layer.
- Do not add a new fallback angle or a scene-specific threshold.
- Do not change P8.12's specular or particle work; this task only fixes the
  transform order and removes the visibility workaround that depended on it.

