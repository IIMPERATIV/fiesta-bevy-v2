---
id: NIF-P3.19
title: Leaf drift and planar contact
category: nif
status: done
priority: p2
depends_on: [NIF-P3.17]
evidence:
  - docs/tasks/nif/Done/NIF-P3.17-gravity-force-type-and-leaf-speed.md
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
  - crates/fiesta-runtime/tests/particle_update_trace.rs
acceptance:
  - the turbulence term is re-derived from the client binary with its unit and integration documented
  - the leaf system 830 fixed-seed trace keeps lateral speed bounded and reaches the authored collider plane
  - the port capture shows the leaves settling and drifting instead of crossing the frame
  - no per-asset constant is added; tools/verify is green
---

# NIF-P3.19 Leaf drift and planar contact

## Context

The login leaves (particle system 830) now use the confirmed gravity force
type and contact speed from `NIF-P3.17`. The visual report from the user on
2026-12-06 is still wrong: the leaves race from left to right without ever
touching the ground, while the client lets them fall, touch the floor and
drift slowly to the right.

The trace shows the gap. System 830 is world-space with mesh particles:

- gravity axis `+Z`, strength 270, so `270 * 1.6 = 432` units/s² down
- turbulence 1.0, turbulence scale 1.0, no drag modifier
- `GRAVITY_TURBULENCE_SCALE = 500`, applied as an acceleration per axis
- `NiPSysPlanarCollider` 1136.68 x 653.42, bounce 0.5, particle radius 1.18

`gravity_acceleration` adds up to `±500` units/s² per axis of random
acceleration, integrated as `velocity += acceleration * dt`. Over a 0.5 s
fall that is up to 250 units/s of lateral velocity, which dwarfs the 432
units/s² gravity and can carry a leaf off the collider before it contacts
the plane.

## Scope

- Re-audit `0x98d028` and its callers: is the 500 scale an acceleration, a
  velocity delta, or a per-second damping? Does the client apply the random
  term per step or per emission?
- Check whether the client clamps the random term or applies it along the
  particle's own axes instead of world axes.
- Verify the collider plane, its world transform and the particle radius for
  system 830 against a fixed-seed trace.
- Compare the port capture with the client capture for fall, contact and
  drift direction.
- Add a fixed-seed test that asserts a bounded lateral speed and at least
  one contact with the authored plane.

## Acceptance

- The turbulence unit and integration are proven from the binary, or the
  difference is a marked fallback with a stable reason.
- The trace reaches the authored collider plane at the authored height.
- The capture shows contact and slow drift, not a left-to-right fly-by.
- No per-asset constant; `tools/verify` is green.

## Result (2026-12-08)

- Cause: `particle_recipe` returned the `NiPSysGravityModifier` axis and the
  `NiPSysPlanarCollider` in NIF world space, while world-space particles are
  simulated in render space. In render space the leaves received the `+Z`
  gravity as a horizontal push and the floor plane stood vertical, so they
  crossed the frame instead of falling onto it.
- Fix: `nif_particles::rotate_world_forces` rotates the gravity
  axis/position and the collider position/normal/axes by `rot_z_up` for
  world-space recipes. Mesh-emitter samples are always system-relative
  (`mesh_surfaces` uses `system_world.inverse()`); the old world-space
  branch transformed them twice.
- Second defect found on the follow-up capture (2026-12-08): the collider
  only mirrored the normal component, so a leaf kept its tangential speed
  and slid across the floor instead of lying on it. The client's
  `NiPSysCollider::ResolveCollider` (`0x840290`) reflects and then scales
  the **whole** velocity by the authored `Bounce` (0.5).
  `resolve_contact_velocity` now does that; a settled leaf keeps `vy ~ 0`
  and its `vx` decays from 253 to 4 over six seconds instead of staying at
  253.
- Known limit, accepted 2026-12-08 (user choice, option 2): the authored
  turbulence keeps a slow drift on a settled leaf, so a leaf can reach the
  collider edge after roughly 12 s. No resting override is added; the
  client has no proven rest state for that branch.
- Evidence: the fixed-seed 60 Hz trace reaches the planar collider at step
  835 (13.9167 s) with `vy = 54.09` after the bounce; 30 and 144 FPS
  reproduce the trace through `FixedStepClock`
  (`leaf_contact_speed_is_frame_rate_independent`). The turbulence unit and
  integration are the P3.18 binary result (`0x98d028` = 500 per axis,
  `velocity += acceleration * dt`).
- No per-asset constant was added. The visual fall comparison remains
  P3.5/user-owned; no original-client capture of system 830 exists.

## Out of scope

- Gravity strength and force type, already closed in `NIF-P3.17`.
- Spark lifetime and visibility (`NIF-P3.20`, `NIF-P3.21`).
