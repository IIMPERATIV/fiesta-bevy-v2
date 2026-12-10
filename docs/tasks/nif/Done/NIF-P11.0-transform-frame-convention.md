---
id: NIF-P11.0
title: Transform frame convention
category: nif
status: done
priority: p2
depends_on: []
evidence:
  - crates/fiesta-runtime/src/frame.rs
  - crates/fiesta-runtime/src/nif_query.rs
  - crates/fiesta-runtime/src/scene_graph.rs
  - crates/fiesta-runtime/src/map_animation.rs
  - crates/fiesta-runtime/src/skin.rs
  - crates/fiesta-runtime/src/bspline.rs
  - crates/fiesta-runtime/src/nif_particles.rs
  - crates/fiesta-runtime/src/scene_camera.rs
  - crates/fiesta-runtime/src/path.rs
  - docs/architecture/scene-runtime.md
  - docs/architecture/transform-conventions.md
  - tools/check_transform_frames
  - crates/fiesta-nif/src/blocks.rs
  - docs/tasks/nif/Done/NIF-P8.14-euler-transform-order.md
acceptance:
  - one frame module in fiesta-runtime owns every Gamebryo-to-Bevy conversion; authored values are typed (GbVec3/GbQuat/GbMat3) and cannot be mixed with Bevy values without conversion
  - all scattered conversion points (quaternion w-first to xyzw, rot_z_up call sites, matrix row/column permutations, look-at/path bases, animated Euler order, particle gravity rotation, skin matrices) go through the frame API; no per-subsystem conversion remains
  - the root scene placement applies the frame conversion exactly once; UV matrix2 values use a separate 2D path and are never given a 3D conversion
  - convention fixtures pin translation per axis, 90-degree rotations per authored axis, animated vs static Euler (Rz*Ry*Rx), TRS composition with non-uniform scale, authored camera forward, skin bind pose, and negative-scale determinant/winding
  - property invariants hold: the conversion preserves lengths, angles and cross products, keeps determinant +1, and round-trips to the identity
  - a gate guard rejects quaternion w-first, Euler construction and ad-hoc axis swaps outside the frame module
  - docs/architecture/transform-conventions.md records axis mapping, handedness, quaternion order, Euler order, matrix storage, TRS order, camera forward, particle space and UV space
  - parser byte fixtures pin the version layouts of transform-bearing blocks (20.0 and 10.1); triangle index order is pinned as authored, never repaired downstream
  - character KF playback (UI-007, GAME-006) consumes the frame API; tools/verify is green
---

# NIF-P11.0 Transform frame convention

## Context

Coordinate, axis and rotation translation bugs keep recurring between the
Gamebryo authored space and the Rust/Bevy runtime. The root cause is not one
wrong constant; it is that the conversion is re-invented per subsystem:

- Quaternion `(w, x, y, z)` to `Quat::from_xyzw` is repeated in `bspline`,
  `skin`, `nif_particles`, `scene_camera` and `map_animation`.
- `rot_z_up()` exists once in `nif_query`, but every caller has to remember to
  apply it; particle gravity does it by hand in `rotate_world_forces`.
- Matrix storage is handled differently per site: a manual permutation in
  `scene_graph`, `from_cols_array` for UV matrices, other builders in `skin`
  and `path`.
- The Euler order `Rz * Ry * Rx` (P8.14) is fixed in the animated sampler, but
  static nodes take a separate path, so the two can drift apart again.
- Look-at and path bases build their own `Mat3::from_cols` variants.

Each subsystem therefore carries a private convention. A fix in one path does
not protect the others, and the failures look like scene-specific bugs
(works in the menu, broken on the map). The parser side is comparatively
stable: the reader is consistently little-endian, and the version layouts
(20.0 vs. 10.1, e.g. the extra `rotation_order` float) are the real reader
risk, not byte direction.

This task makes the convention structural: one frame module, typed authored
values, fixtures with hand-computed expectations, invariants, and a gate
guard. It should land before the character KF wiring (`UI-007`, `GAME-006`),
because skin, animation and camera are exactly the affected paths; doing the
frame first avoids wiring KF playback twice.

## Scope

- Add `fiesta-runtime::frame` (or an equivalent single owner module):
  - typed authored values `GbVec3`, `GbQuat`, `GbMat3` as they come from the
    parser;
  - the single `GB_TO_BEVY` rotation (`rot_z_up`) and the four conversions:
    point, direction, quaternion, matrix. Quaternion conversion conjugates:
    `q_bevy = R * q_gb * R^-1`;
  - Euler construction in authored order (`Rz * Ry * Rx`) as the only
    `from_euler` site;
  - inverse conversion for tests and diagnostics.
- Migrate every existing conversion point behind the frame API:
  `bspline`, `skin`, `nif_particles` (including gravity rotation),
  `scene_camera`, `map_animation` (static and animated Euler),
  `scene_graph` permutation, `path`/look-at bases, `scene_build` placements.
- Apply the root scene placement exactly once. Subsystems receive Bevy-space
  values only.
- Give UV `matrix2` values a separate 2D type/path; never apply the 3D frame
  conversion to them.
- Add convention fixtures with hand-computed expectations:
  - translation with distinct per-axis values;
  - 90-degree rotations about each authored axis;
  - combined animated Euler keys vs. the static node (generalise the
    `LoginBackground` node-348 regression from P8.14);
  - non-uniform scale with rotation (TRS composition order);
  - authored camera forward direction;
  - skin palette bone world matrix against the bind pose;
  - negative scale: determinant sign, triangle winding and cull mode stay
    consistent after conversion.
- Add property invariants: lengths, angles and cross products are preserved;
  determinant stays `+1`; `from_authored(to_authored(x)) == x`.
- Add parser byte fixtures for transform-bearing block layouts in both
  versions (20.0 and 10.1). Triangle index order is pinned as authored.
- Write `docs/architecture/transform-conventions.md` as the single reference:
  axis mapping, handedness, quaternion order (authored `w,x,y,z` vs. Bevy
  `xyzw`), Euler order, matrix storage (authored vs. column-major), TRS
  order, camera forward, particle space, UV space.
- Add a guard to `tools/verify` (in the spirit of `check_game_layering`) that
  rejects w-first quaternion construction, `from_euler` and ad-hoc axis swaps
  outside the frame module and its tests.

## Data

- `nif_query::rot_z_up` today; the frame module replaces ad-hoc call sites.
- `map_animation` Euler sampler and the P8.14 node-348 regression.
- `scene_graph` matrix handling, `skin` palette, `path` look-at bases,
  `scene_camera` quaternion parsing.
- `docs/architecture/scene-runtime.md` for the runtime contract.
- Corpus fixtures under `FIESTA_CLIENT` for the camera/skin cases; synthetic
  fixtures run everywhere.

## Rules

- One owner module. No subsystem-local axis swap, sign flip or permutation.
- Authored values stay authored until the frame boundary; the parser output
  is never silently reinterpreted.
- The conversion is a proper rotation (determinant `+1`). A mirror is a bug,
  not a variant; winding and cull mode must remain consistent.
- No per-scene or per-asset repair. A failing fixture means the convention or
  the fixture is wrong; fix the module, not the scene.
- Triangle indices and vertex order from the parser are data. Never reorder
  them to compensate for a frame decision.
- New transform code must use the frame API and cite the convention document.

## Out of scope

- New block parsing or manifest coverage changes.
- Character KF content and playback wiring itself (`UI-007`, `GAME-006`
  consume the result).
- Map terrain placement and SHBD collision frames beyond the shared root
  conversion.
- A second frame for maps or menus; there is exactly one Gamebryo space.

## Observable step

A synthetic fixture with distinct per-axis translations and 90-degree
rotations converts to hand-computed Bevy values. The `LoginBackground`
Euler regression passes through the same code path as static nodes. Rou, the
account background and a character bind pose render with the root conversion
applied once; captures match the pre-task visuals. The guard fails when a new
ad-hoc conversion is added outside the frame module.

## Progress (2026-12-10)

- `crates/fiesta-runtime/src/frame.rs` owns `GbVec3`, `GbQuat` (`w,x,y,z`),
  `GbMat3` (row-major authored input), `GbTransform`, the single `rot_z_up`,
  the only `Rz*Ry*Rx` Euler construction, camera forward and `look_at_basis`.
  Authored-layout and fully converted forms are separate.
- Migrated runtime call sites: `scene_graph::av_matrix`, `skin` quaternion
  helpers and skeleton `Xform`, `bspline` keys, `scene_camera` rotations,
  `nif_particles` rotation keys, `map_animation` Euler/decomposed look-at,
  `nif_query` billboard basis and `path` frame rotation. `nif_query::rot_z_up`
  is a re-export of the frame module.
- `tools/check_transform_frames` rejects direct `Quat::from_xyzw`,
  `Quat::from_euler`, a second `rot_z_up`, the ad-hoc Z-up rotation and the raw
  matrix permutation outside `frame.rs`; it is wired into `tools/verify` and
  fails on a deliberate probe.
- Fixtures cover per-axis translation, 90-degree authored rotations,
  animated/static Euler order, TRS with scale, camera forward, quaternion and
  matrix round-trips, length/angle/cross invariants, determinant and the UV
  separation. Parser byte fixtures pin the 20.0 quaternion and 10.1 Euler
  layouts.
- Character KF playback (`skin::eval_kf`/`sample_quat_keys`) consumes the
  frame API through `skin::quat_from_wxyz`; the P8.14 animated/static Euler
  regression now also runs through `frame::euler_zxy`.
- `tools/verify` is green (full and medium runs).

## Acceptance

- One frame module owns all conversions; authored types prevent mixing spaces.
- No scattered conversion remains in `skin`, `bspline`, particles, camera,
  path, scene graph or animation sampling.
- Fixtures and invariants pin every convention listed above.
- The gate guard is green on the migrated tree and fails on a deliberate
  ad-hoc conversion.
- `docs/architecture/transform-conventions.md` is the cited reference.
- `tools/verify` is green.
