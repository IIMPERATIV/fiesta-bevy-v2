---
id: NIF-P3.20
title: Spark lifetime and grow-fade
category: nif
status: todo
priority: p2
depends_on: [NIF-P3.15]
evidence:
  - docs/tasks/nif/Done/NIF-P3.15-particle-size-and-template-scale.md
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
acceptance:
  - the grow/fade time unit is proven from the client binary or marked as a fallback
  - a fixed trace records alive count and alpha at 0, 25, 50, 75 and 100 percent of the authored life
  - the port capture shows the same spark dwell time as the client capture
  - tools/verify is green
---

# NIF-P3.20 Spark lifetime and grow-fade

## Context

The user reports that the sparks in the login logo and backdrop vanish far
too quickly compared with the client. The particle trace shows the systems
are spawned and emitting:

- 981: `rate=15/s`, `life=1.00`, `speed=11.81`, `NiPSysColorModifier`
- 1183 to 1309 (eight systems): `rate=15/s`, `life=0.50`,
  `speed=23.62`, `NiPSysGrowFadeModifier fade=0.333/0`,
  `NiPSysColorModifier`

`grow_fade_scale` currently treats `fade_time` as seconds and scales the
particle size down over the last `fade_time` of its life. With a 0.5 s life
and a 0.333 fade, two thirds of the life is spent shrinking, and the colour
modifier may also reach alpha 0 before the age-death. Either can make the
spark disappear early.

## Scope

- Re-derive `NiPSysGrowFadeModifier` semantics from the client binary: is
  `Grow Time` / `Fade Time` in seconds or a fraction of life, and is the
  fade applied in the final generation only?
- Check the colour key time base: absolute particle age or normalised age,
  and whether the last key is alpha 0 at the authored end of life.
- Verify `NiPSysAgeDeathModifier` and the initial age of the authored seeds.
- Record the alive count and alpha at 0/25/50/75/100 % of the life for 981
  and one 1183 system.
- Compare the dwell time in the port capture with the client capture.

## Acceptance

- The grow/fade unit is proven or is a marked fallback with a stable reason.
- The trace shows sparks alive for the authored life and fading over the
  authored window.
- The captures show the same dwell time.
- `tools/verify` is green.

## Out of scope

- Leaf motion (`NIF-P3.19`).
- A system that never becomes visible (`NIF-P3.21`).
