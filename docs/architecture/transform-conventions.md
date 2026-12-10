# Transform conventions (NIF-P11.0)

Status: active 2026-12-10. `crates/fiesta-runtime/src/frame.rs` is the only
owner of Gamebryo-to-Bevy conversions. This document is the cited reference
for every transform path.

## Spaces

| Name | Axes | Handedness | Use |
|---|---|---|---|
| Gamebryo (authored) | X right, Y forward, Z up | right-handed | NIF, KF/KFM, SHMD placements, particle forces |
| Bevy (render) | X right, Y up, Z forward | right-handed | scene graph, cameras, lights, meshes |
| UV (2D) | U right, V down/up according to the authored texture page | 2D only | texture matrices, decals, particles sprites |

The frame rotation is `R = Rx(-90°)`:

```
gamebryo (x, y, z) -> bevy (x, z, -y)
```

`frame::rot_z_up()` is the only definition. Root scene placements apply it
exactly once. Node graphs, skins, particles, cameras and animation sampling
stay in authored space and receive Bevy-space values only at the root.

## Quaternions

- Authored NIF quaternions are `(w, x, y, z)`.
- Bevy/glam quaternions are `(x, y, z, w)`.
- `GbQuat::to_bevy_authored()` converts the component order only; the node
  graph uses this form and applies the frame at the root.
- `GbQuat::to_bevy()` also applies the basis change
  `q_bevy = R * q_gb * R^-1`.
- `GbQuat::from_bevy()` is the inverse for diagnostics and tests.
- No subsystem may call `Quat::from_xyzw` directly. `tools/check_transform_frames`
  enforces this.

## Euler keys

NIF `XYZ_ROTATE` keys are applied X, then Y, then Z. In rotation-matrix
terms that is `Rz * Ry * Rx`. `frame::euler_zxy(z, y, x)` is the only Euler
construction site; the animated sampler and the static-node path both use it.
`EulerRot::ZYX` is Bevy's matching decomposition order.

## Matrices

- `NiMatrix3x3` is written row-major by the exporter. Bevy `Mat3` is
  column-major. `GbMat3::to_bevy_authored()` transposes the nine values into
  Bevy's storage without changing the basis.
- `GbMat3::to_bevy()` post-rotates an object matrix (`R * M`) so authored
  vertices map straight into Bevy world space. A pure basis-change diagnostic
  uses both sides; production scene code uses the root-once form.
- `GbTransform` owns the authored TRS composition: translation, rotation and
  uniform scale, in that order. `Mat4::from_scale_rotation_translation` is used
  in both the authored-layout and the converted form.
- The node graph uses `to_bevy_authored()`; the root placement uses
  `to_bevy()` (`R * raw`).
- `NiMatrix3x3` is never interpreted as a mirror. A negative scale keeps its
  negative determinant; triangle winding and cull mode follow the authored
  indices. Indices are never reordered to compensate for a frame decision.

## TRS order

Authored and Bevy node transforms use:

```
world = translation * rotation * scale
```

with a uniform authored scale. Non-uniform scale is not authored by the NIF
node property; a matrix with non-uniform scale is decomposed only for
diagnostics, never re-composed as a node.

## Camera

- The authored `NiCamera` forward is `-Z` in authored space.
- The frame conversion maps it to Bevy `-Z` after the root rotation.
- `frame::camera_forward(rotation)` is the typed helper.
- Camera positions and look-at targets are converted at the root with
  `GbVec3::to_bevy_point`; camera-local quaternions use the authored form.

## Particles

- Emitter-local positions, axes, velocities and sizes stay in authored space.
- A world-space recipe's gravity object and colliders are authored in NIF
  world space; `nif_particles::rotate_world_forces` applies the same
  `frame::rot_z_up()` to their axes, positions and normals.
- Particle rotation keys are authored `(w,x,y,z)`; they go through
  `frame::GbQuat::to_bevy_authored()` before being applied in the render
  space.
- No particle subsystem defines its own axis swap.

## Skinning

- `NiSkinData` bone transforms are authored. `skin` builds and evaluates the
  skeleton in authored space with `GbTransform`/`GbMat3`.
- The root scene applies the frame once to the skeleton placement; the skin
  palette is not pre-rotated.
- A bind-pose fixture compares the palette world against the authored bind
  matrix and the frame conversion.

## UV space

- `NiTexturingProperty` matrices, `NiTextureTransformController` and decal UV
  transforms are 2D. They use `Mat2`/`Affine2` directly and must never receive
  `rot_z_up`, `GbMat3` or a 3D Euler conversion.
- The frame guard does not cover `Mat2`; the separation is the type and the
  absence of 3D calls in the UV path.

## Parser layout

- The reader is little-endian for every version.
- 20.0 `NiKeyframeData` stores quaternion keys as `time, w, x, y, z`.
- 10.1 `NiKeyframeData` with `rotation_type == 4` stores an extra
  `rotation_order` float before the three Euler key arrays.
- 10.1 geometry has two measured Group ID variants; the block layout selection
  is in `fiesta-nif`, not in the runtime frame.
- Triangle index order is authored data. It is never repaired downstream.

## Guard

`tools/check_transform_frames` runs in `tools/verify` after the game layering
check. It rejects outside `frame.rs`:

- `Quat::from_xyzw`
- `Quat::from_euler`
- a second `fn rot_z_up`
- `Quat::from_rotation_x(-FRAC_PI_2)`
- the raw `Mat3::from_cols_array(&[m[0], m[3], ...])` permutation

## Fixtures

- `frame::tests` pin per-axis translation, 90-degree authored rotations,
  `Rz*Ry*Rx` Euler order, TRS composition, camera forward, length/angle/cross
  invariants, determinant and the UV separation.
- `scene_graph`, `map_animation`, `skin` and `scene_camera` keep their
  existing regression tests and now call the frame API.
- `fiesta-nif::blocks` pins the 20.0 quaternion and 10.1 Euler byte layouts.
- Character KF playback (`UI-007`, `GAME-006`) must consume this API; no new
  per-subsystem conversion is allowed.
