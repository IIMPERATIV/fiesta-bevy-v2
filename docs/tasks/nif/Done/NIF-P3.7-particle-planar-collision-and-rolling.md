---
id: NIF-P3.7
title: Particle planar collision and rolling
category: nif
status: done
priority: p2
depends_on: [NIF-P3.6]
evidence:
  - crates/fiesta-runtime/src/nif_particles.rs
  - crates/fiesta-runtime/src/particle_sim.rs
  - game/src/menu/particles.rs
  - crates/fiesta-runtime/tests/particle_update_trace.rs
  - crates/fiesta-runtime/tests/particle_matrix.rs
  - docs/research/particle-reference.md
acceptance:
  - NiPSysColliderManager and NiPSysPlanarCollider apply the authored collider chain, plane transform, bounce and spawn/die flags
  - ground contact preserves tangential motion and rolling instead of zeroing the whole velocity
  - the LoginBackground leaf system 830 with planar collider 845 traces continued rolling after first contact over at least 10 s
  - the authored bounce 0.5 is applied; no scene-specific friction or restitution constant is added
  - the leaf particles do not pile up at one point or stick to the plane
  - tools/verify is green
---

# NIF-P3.7 Particle planar collision and rolling

## Context

The leaf system is the mesh-particle system at block 830:

- `NiPSysBoxEmitter` 840: life 16.67 s, speed 0.
- `NiPSysRotationModifier` 842: rotation speed 8.727 ± 0.349, random axis.
- `NiPSysGravityModifier` 843: axis `(0,0,1)`, strength 270.
- `NiPSysColliderManager` 844 with `NiPSysPlanarCollider` 845:
  bounce 0.5, spawn false, die false, object `Deflector01` (block 857),
  size 1136.68 x 653.42.
- `NiPSysPositionModifier` 846, `NiPSysMeshUpdateModifier` 847,
  `NiPSysBoundUpdateModifier` 856.

`resolve_collision` in `nif_particles.rs` reflects the normal component and
then multiplies the entire velocity by `bounce`. That damps the tangential
component on every contact and places the particle exactly on the plane.
Visually the leaves fly to one spot and stop instead of rolling over the
ground.

The authored collider object and size are present; this task must apply the
full planar-collider semantics, not add a manual friction value.

## Scope

- Apply the collider chain from `NiPSysColliderManager` through `next`.
- Use the authored object transform for the plane, plus the authored x/y axes
  and extents.
- Separate normal and tangential response: bounce the normal component with
  the authored restitution, preserve tangential velocity, and couple rotation
  to the contact so a rotating leaf rolls instead of sticking.
- Apply `spawn_on_collide` and `die_on_collide` exactly once per contact.
- Add a deterministic trace of the leaf system: position, velocity, rotation
  angle and contact count over at least 10 s, at fixed 1/60 s steps.
- Check the result against the particle reference note; mark any unproven
  formula as an assumption with a reason instead of tuning it per scene.

## Acceptance

- The leaf trace shows repeated contact and continued tangential travel; the
  particle does not stop on the first contact.
- The rotation track and the linear motion stay coupled (rolling, not sliding
  in place).
- The authored bounce 0.5 and collider extents are visible in the trace.
- No scene-specific friction, restitution or manual position is added.
- `tools/verify` is green.

## Out of scope

- Update order and bounds (NIF-P3.6).
- Mesh-particle alpha (NIF-P3.8).
- Emitter lifecycle and parent transforms (NIF-P3.9).
- Visual sign-off (NIF-P3.5, user-owned).

## Result (2026-12-05)

- `resolve_collision` preserves the tangent and reflects only the normal:
  `v -= normal * ((1 + bounce) * vn)`. A `1e-3` normal separation prevents a
  resting particle from crossing the plane at `t = 0` forever.
- Contact sets `rotation_axis = tangent x normal` and
  `rotation_speed = |tangent| / radius`. This is a documented assumption; no
  friction or restitution constant was added.
- `ParticleSim.contact_count` increments once per resolved contact; spawn and
  die flags run once in the same branch. `die_on_collide` removes the particle
  when the emitter is inactive.
- `leaf_planar_collision_keeps_tangential_travel` runs system 830 for 60 s:
  4 contacts, first at step 902, normal speed after contact +97.988,
  tangential travel 35506.016 units, rotation speed 428.128. The test asserts
  the authored bounce 0.5 and collider extents.
- `collider_lifecycle_flags_apply_once_per_contact` covers spawn and die flags.
- `tools/verify` green.
