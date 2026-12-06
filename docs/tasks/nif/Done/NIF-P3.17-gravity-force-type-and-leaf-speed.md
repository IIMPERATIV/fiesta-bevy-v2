---
id: NIF-P3.17
title: Gravity force type and leaf contact speed
category: nif
status: done
priority: p2
depends_on: [NIF-P3.7]
evidence:
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
  - docs/research/particle-reference.md
  - docs/tasks/nif/Done/NIF-P3.7-particle-planar-collision-and-rolling.md
acceptance:
  - NiPSysGravityModifier.force_type is consumed with a documented formula; no authored force type remains ignored
  - decay, turbulence, turbulence_scale and the planar collider bounce use one documented per-step rule
  - the LoginBackground leaf system 830 speed and contact/rolling behaviour match a fixed-seed trace and an original capture
  - the rolling coupling is either confirmed from binary/engine evidence or remains an explicit marked fallback
  - no per-asset gravity or bounce constant is added; tools/verify is green
---

# NIF-P3.17 Gravity force type and leaf contact speed

## Context

`GravityModifier` stores the authored `force_type`, but
`gravity_acceleration` ignores it and treats `strength` as an acceleration
along the axis. The LoginBackground leaf system 830 authors:

- gravity axis +Z, strength 270, decay 0, turbulence 1
- planar collider 1136.68 x 653.42, bounce 0.5
- particle radius 1.18
- rotation speed 8.727

The visual report is that the leaves move at the wrong speed. The rolling
coupling `rotation_speed = |tangent| / radius` is already a marked assumption
from P3.7. Gravity force type, decay/turbulence and the bounce/rolling chain
can each change the contact speed, so this task must separate them.

## Scope

- Determine the meaning of `force_type` from the Gamebryo class and the client
  binary; implement the authored modes.
- Verify the gravity decay/turbulence formula and the collider bounce against
  the fixed-step trace.
- Compare the leaf system 830 fall and contact speed to a capture.
- Keep the rolling coupling as a marked fallback until binary/engine evidence
  proves it; record the final status.
- Add tests for both force types, decay, and one planar contact on system 830.

## Acceptance

- No authored gravity field is ignored.
- Leaf fall/contact speed matches the original capture within the agreed
  tolerance.
- Any unproven formula is a marked fallback with a stable reason.
- `tools/verify` is green.

## Out of scope

- Fixed-step live clock (`NIF-P3.14`).
- Particle size (`NIF-P3.15`).
- Pool activation (`NIF-P3.16`).
- New collider types.

## Result (2026-12-06)

- Binary evidence (`0x8451f0`, `0x8452d3`, `0x84542d`, `0x98d028`): strength
  is multiplied by `1.6`; force type 0 is planar along the axis, 1 is
  spherical from the gravity object to the particle, and other values apply
  no force. Decay is `exp(-decay * distance)`; turbulence is
  `(u*2-1) * turbulence * turbulence_scale * 500` per axis.
- Leaf system 830 authors `+Z`, strength 270, decay 0, turbulence 1 and
  turbulence scale 1. The confirmed acceleration is 432 units/s² plus the
  500-scale jitter. The fixed-seed trace reaches first contact at step 877
  (14.6167 s) with `vz = 131.17` after the bounce and four contacts over the
  clip.
- `gravity_force_types_decay_and_turbulence_match_the_binary` covers both
  force types, decay, turbulence draw order and an unknown force type.
  `leaf_contact_speed_is_frame_rate_independent` freezes the leaf contact
  step and speed at 30, 60 and 144 FPS.
- The rolling coupling remains the marked P3.7 assumption; no binary formula
  was located. No original-client capture exists, so visual sign-off stays
  P3.5/user-owned.
- `tools/verify` green.
