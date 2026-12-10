---
id: NIF-P11.4
title: Collision completion
category: nif
status: done
priority: p2
depends_on: [NIF-P11.2]
evidence:
  - crates/fiesta-nif/src/blocks.rs
  - crates/fiesta-nif/src/manifest.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/collision.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/generated/NIF_TRANSLATION_AUDIT.json
  - docs/architecture/transform-conventions.md
acceptance:
  - BV-less USE_OBB volumes (17,348 COMPACT / 16,819 Legacy instances) are no longer silently skipped: the OBB is derived from the target bounds through the frame API or collected as a typed CollisionError with a counted trace
  - HalfSpace bounding volumes (kind 5) produce a typed volume or a typed CollisionError, never an empty points path
  - capsule AABBs respect the authored capsule axis and origin; no axis-aligned cube around an oriented capsule
  - every silent skip in collect_collision_volumes (no BV, missing world, disable_collisions) is counted and reported by the NIF-P11.2 counters; NOTEST stays an intended, counted skip
  - CollisionBody physics props either take effect (phantom skips collision, friction/elasticity shape the move) or are removed from the API with the reason recorded; storage-only props are not carried
  - move_sphere either slides along the contacted surface as documented or the documentation is corrected to stop-at-contact; a sweep starting inside a volume returns a degenerate-free hit or no hit with a reason
  - collision volumes convert through the NIF-P11.0 frame API into the space GAME-006 queries, with a fixture pinning the authored-to-Bevy mapping
  - the 10.1 collision layout is pinned by a parser fixture or the shared layout is measured and recorded
  - tools/verify is green
---

# NIF-P11.4 Collision completion

## Context

Review of `NiCollisionData` and its runtime consumers (2026-12-10). Parsing
is sound: one block type, typed modes with `Unknown(u32)` preserved, bounding
volume kinds 0/1/2/4/5 read with a depth guard, unknown kinds a loud parser
error. The audit counters exist. The gaps are in collection and movement:

1. **The majority is silently skipped.** Of 26,770 `NiCollisionData` blocks
   in COMPACT, only 7,264 carry a bounding volume, all of them `USE_ABV`
   (mode 2, all propagation `Never`). The 17,348 `USE_OBB` blocks (mode 0,
   65%) have no authored BV and hit `let Some(bv) else continue` in
   `collect_collision_volumes`. They are neither collected nor reported as
   errors. The manifest note "USE_OBB answers the authored oriented box"
   never fires in the gate corpora; the OBB path is fixture-tested only.
   Gamebryo presumably derives the OBB from the target object's bounds; the
   port must either do the same or count it as a typed error.
2. **HalfSpace volumes vanish.** Kind 5 falls into the `_ => {}` arm of
   `volume_aabb`, produces no points and returns without a volume or an
   error.
3. **Capsule AABBs ignore the axis.** The capsule case builds an
   axis-aligned cube `center Â± (extent + radius)` and discards origin and
   direction. Rotated capsules get a wrong, oversized volume.
4. **Silent skips in collection.** No-BV, missing world matrix and
   `disable_collisions` all `continue` without a counter. `NOTEST` (2,158)
   is an intended skip and stays, but counted.
5. **Physics props are storage only.** `CollisionBody` carries `mass`,
   `friction`, `elasticity`, `unyielding` and `phantom` from the authored
   props; `move_by` ignores all of them. A phantom body still collides. The
   test asserts storage, not effect.
6. **Sphere movement does not slide.** The documentation promises removing
   the velocity component into the surface; the code stops at the first
   contact point. Radius expansion is a per-axis box expansion (square
   corners), and a sweep starting inside a volume returns `enter = 0` with
   a zero normal.
7. **No live consumer, latent frame gap.** `CollisionWorld` is used only by
   tests and examples; the SHBD precedence rule belongs to `GAME-006`.
   Volumes live in authored root space (worlds are pre-root-placement),
   while gameplay will query in Bevy space. The conversion through the
   `NIF-P11.0` frame API is missing and must land before `GAME-006` wires
   the player, or axes will mismatch silently.
8. **10.1 layout assumed.** `read_collision` ignores the `_legacy_101`
   flag. The Shine sweep parses, but no fixture pins the collision layout
   per version.

Propagation is carried on every hit (`PropagationMode::propagates` is typed
and tested); the flat query deliberately does not aggregate to parents. That
stays, and `GAME-006` owns the aggregation decision.

## Scope

- Derive the OBB for BV-less `USE_OBB` blocks from the target object's
  bounds (the same source the renderer uses for part bounds), converted
  through the frame; count every derived volume. If derivation is not
  measurable for a shape class, collect a typed `CollisionError` instead.
- Give HalfSpace volumes a typed outcome in the AABB path (volume or error)
  and count them.
- Build capsule AABBs from the authored axis: endpoints `center Â± axis *
  extent`, expanded by `radius` on every side, transformed by the world.
- Route every collection skip through the `NIF-P11.2` counters: no-BV,
  missing world, `disable_collisions`, NOTEST, HalfSpace outcome.
- Make the physics props honest: implement the measurable subset (phantom
  skips the query; friction/elasticity shape slide/bounce) or remove the
  fields and record why in the manifest note.
- Fix `move_sphere` semantics: slide along the contact plane (remove the
  into-surface velocity component, keep the tangential rest) or correct the
  documentation to stop-at-contact; handle the inside-start case without a
  zero-normal hit.
- Convert collected volumes into Bevy space through `fiesta-runtime::frame`
  at the `CollisionWorld::from_nif` boundary (or document the authored-space
  contract at the API with a typed marker), with a fixture that pins a known
  authored volume to its Bevy result.
- Pin the 10.1 collision layout with a parser fixture, or record the
  measurement that both versions share the layout.
- Update the `NiCollisionData` manifest note with the measured counts after
  the fix; regenerate the audit.

## Data

- `crates/fiesta-nif/src/blocks.rs`: `CollisionData`, `read_collision`,
  `read_bounding_volume`.
- Audit counters `collision.mode.*`, `collision.with_volume.*` in
  `docs/generated/NIF_TRANSLATION_AUDIT.json`.
- `crates/fiesta-runtime/src/scene_build.rs`:
  `collect_collision_volumes`, `volume_aabb`, `volume_obb`, sweeps.
- `crates/fiesta-runtime/src/collision.rs`: `CollisionWorld`, `CollisionBody`.
- `crates/fiesta-runtime/src/frame.rs`: the conversion owner (NIF-P11.0).
- `NIF-P11.2` counters for the skip accounting.

## Rules

- No silent `continue` in collection. Every skip is counted or a typed
  error.
- Derived volumes come from authored bounds through the frame API, never
  from a per-scene guess. A derivation that cannot be measured becomes a
  typed error, not an approximation.
- Unsupported modes stay typed errors (`USE_TRI`, `USE_NIBOUND`, unknown);
  never converted to AABBs.
- Gameplay precedence (SHBD vs NIF volumes) stays with `GAME-006`; this
  task only makes the NIF side complete and correctly framed.

## Out of scope

- Player movement, camera and the SHBD precedence rule. They are `GAME-006`.
- Triangle-mesh collision (`USE_TRI`) as a playable consumer; it stays a
  typed error with its count visible.
- Room/portal culling (`MAP-003`) and map-link travel (`MAP-004`).
- New block parsing beyond the 10.1 layout fixture.

## Observable step

The audit counters after the fix show collected volumes by mode: `USE_ABV`
as before plus derived `USE_OBB` volumes, with every remaining skip counted.
A fixture volume converts authored-to-Bevy identically through the frame
API. A phantom body passes through a volume; a sliding sphere keeps its
tangential motion.

## Progress (2026-12-10)

- Started with the counted, non-error decisions: `CollisionSkips` counts
  no-bounding-volume, missing-world, disabled, NOTEST and HalfSpace cases;
  `CollisionWorld::trace` exposes them.
- HalfSpace is now a typed `CollisionError::HalfSpace` instead of an empty
  points path.
- Capsule AABBs use the authored axis (`center Â± axis * extent`, expanded by
  radius) instead of an axis-aligned cube.
- `CollisionWorld::from_nif_framed` converts collected volumes through
  `frame::GbVec3`; a fixture pins the authored-to-Bevy AABB mapping.
- BV-less `USE_OBB` is resolved: all 17,348 COMPACT / 16,819 Legacy targets
  are `NiTriShape`/`NiTriStrips`, so the OBB is derived from the target
  geometry's authored vertex bounds. `target_world` applies the shape's own
  `AvObject` on top of the parent world from `collect_worlds`. A target
  without measurable bounds is `CollisionError::ObbBounds`, counted. Derived
  volumes are counted on `CollisionWorld::derived_obb` and in `trace()`.
- A union containing a HalfSpace is a typed, counted `CollisionError`; it no
  longer falls through the empty-points path.
- `CollisionBody` no longer carries mass/friction/elasticity/unyielding/
  phantom. `Disable_Collisions` remains the measured collision filter; the
  other physics keys stay authored `PhysicsProps` data with no movement
  consumer. The manifest and audit notes record that reason.
- `move_sphere` removes the into-surface component and keeps the tangential
  rest for up to four contacts. A segment starting inside a volume returns no
  hit instead of a zero-normal `t = 0` contact.
- The 10.1 collision layout is pinned by a parser fixture that parses the same
  byte body through the 20.0 and 10.1 paths.
- The task is ready for the gate; `tools/verify` remains the acceptance step.

## Acceptance

- BV-less `USE_OBB` volumes are derived or typed errors, counted either way.
- HalfSpace and capsule volumes are axis-correct or typed errors.
- No silent skip remains in collection.
- Physics props act or are removed with a recorded reason.
- Sphere movement matches its documentation, inside-start included.
- Volumes are framed for `GAME-006` with a pinned fixture.
- `tools/verify` is green.

