# Particle reference (P3.0)

Read-only behavioural reference for the particle system. This note describes
the formulas used by the deterministic probe and separates authored data,
runtime observations and marked assumptions. It is not a copy of engine code.

## Inputs and evidence

- Authored fields: `fiesta-nif` blocks, `NiParticleSystem`, `NiPSysData`,
  `NiPSysEmitter` and the modifier/controller blocks. The field semantics are
  the NIF schema; the runtime mapping is listed in
  `docs/generated/NIF_TRANSLATION_AUDIT.md`.
- Reference NIFs: `resmenu/account/LoginBackground.nif` (system 981) and
  `reseffect/PrdctSucc.nif` (system 32).
- Probe: `cargo run -p fiesta-runtime --example particle_probe -- <nif>
  <system> [--steps N] [--dt S] [--seed N]`.
- Golden traces: `crates/fiesta-runtime/tests/golden/particles/`.
- Gamebryo field context: the public NIF schema documentation shipped with
  PyFFI (`https://docs.tagnumelite.com/_/downloads/pyffi/en/master/pdf/`) and
  the `NiParticleSystem` concept page
  (`https://geckwiki.com/index.php?title=NiParticleSystem`). These are
  concept/schema references, not Fiesta behaviour evidence.
- Fiesta behaviour in this note is authored data plus the measured account
  scene runs recorded in `docs/tasks/nif/Done/NIF-P8.12-account-scene-visual-fixes.md`
  and `docs/tasks/nif/Done/NIF-P8.13-account-particle-system.md`.

No public Gamebryo 2.x update source was located. A formula below is therefore
marked **Runtime** when it is implemented and covered by a trace, and
**Assumption** when the exact engine formula is not publicly evidenced. The
golden trace freezes the current assumption so a later correction is visible.

## Clock and controller sampling

| Item | Formula / behaviour | Status |
|---|---|---|
| Controller time | `t = time * frequency + phase`; cycle type from bits 1..2 of `flags`: loop, reverse, clamp. | Runtime, `map_animation::cycle_controller_time` |
| Key modes | Linear, quadratic, TBC and step use the authored per-channel mode. | Runtime, `sample_float_keys` |
| Emitter parameter tracks | Speed, initial radius, life, declination variation, planar-angle variation and birth rate are sampled at the particle clock midpoint of the step. | Runtime |
| Visibility/active | `NiPSysEmitterCtlr.visibility` and modifier-active tracks gate emission. The bool track is integrated over the step (`active_fraction`) so a one-tick authored window is not lost at 60 Hz. The two tracks combine as `min(visibility, modifier_active)`; disjoint partial windows are a marked approximation, not an exact key intersection. | Runtime, P3.9; min-combination is an **Assumption** |
| Reset on loop | `NiPSysResetOnLoopCtlr` reuses the controller time; a backward wrap resets ages and the accumulator. | Runtime, `LoopReset` |

## Emission

| Item | Formula / behaviour | Status |
|---|---|---|
| Birth accumulator | `acc += birth_rate * active_fraction * dt`; while `acc >= 1 - 1e-4` and the pool has room, subtract 1 and spawn. The epsilon is a float tolerance for two-frame 30 Hz windows, not an authored rate. There is no spawn-on-activation seed; the client rule for a positive rate below one particle per clip is unproven, so those systems are reference gaps in the sweep (P3.12). | Runtime accumulator, P3.9; client spawn rule **Reference** |
| Spawn order | One `new_particle` call consumes RNG draws in the order: emitter shape, velocity direction, radius, life, rotation. | Runtime; order frozen by trace |
| Point/sphere/cylinder | Shape draws before the velocity draws. | Runtime |
| Box | `x = (u-0.5)*width`, `y = (u-0.5)*height`, `z = (u-0.5)*depth`; each axis is independent, including flat planes. Only an all-zero box falls back to a point with the authored initial radius. | Runtime, P3.11; the all-zero fallback is **Partial** and marked |
| Mesh emitter | Select a surface, then a vertex/face/edge by `emission_type`; `velocity_type` chooses normal, random or emission axis. | Runtime |
| Speed | `speed = max(0, authored_speed + (u*2-1)*speed_variation)`. | Runtime |
| Declination/planar | `declination + (u*2-1)*declination_variation`; same for planar angle. | Runtime |
| Velocity | `(cos(decl)*cos(planar), cos(decl)*sin(planar), sin(decl)) * speed`. | Runtime |
| Emitter object | `NiPSysVolumeEmitter.Emitter Object` is resolved from the authored node hierarchy as a matrix relative to the particle system; the box/sphere/cylinder sample and velocity are transformed by it before the world-space system transform. | Runtime, P3.11; no public Gamebryo formula, but the relative transform is the schema-consistent reading |
| Life | `max(0.1, life + (u*2-1)*life_variation)`. | Runtime |
| Radius/size | `max(0.01, initial_radius + (u*2-1)*radius_variation)`; per-particle `sizes` multiplies it. | Runtime |
| Initial colour | Authored `NiPSysEmitter.initial_color` is exposed by the recipe; the reference trace falls back to it when no colour curve exists. | Runtime in probe; game adoption is P3.4 |

## Random generator

The NIF stores no RNG seed. The runtime uses the existing deterministic LCG:

```text
state = state * 1664525 + 1013904223
unit  = (state >> 8) / 16777216
```

The default probe seed is `0x9E3779B9`. This is a **marked harness seed**, not
authored data. The exact Gamebryo process RNG is not public; the LCG is the
runtime's reproducibility contract. The probe is byte-identical across runs for
the same seed and dt.

## Per-step update

| Item | Formula / behaviour | Status |
|---|---|---|
| Age/death | `age += dt`; if `age > life`, spawn children when authored, then respawn only while the emitter is active. Outside the authored window the particle is removed after its life. | Runtime, P3.9 |
| Rotation | `angle += dt * rotation_speed`; the initial angle/axis come from the modifier or the authored seed. | Runtime |
| Gravity | `velocity += acceleration * dt`; planar/spherical force, decay and turbulence. | Runtime; formula is the runtime implementation, **Assumption** for exact Gamebryo decay |
| Drag | Project velocity onto the authored axis and remove `percentage * dt` of it, with range/falloff. | Runtime; **Assumption** for the per-frame factor |
| Bomb | Add `force * delta_v * decay * dt` along the authored symmetry. | Runtime; **Assumption** |
| Position | `position += velocity * dt`. | Runtime |
| Collision | Test planar/spherical colliders. The tangential component is preserved; the normal component is reflected with `(1 + bounce) * vn`. Contact sets `rotation_axis = tangent x normal` and `rotation_speed = |tangent| / radius`; contact position is separated by `1e-3` along the normal. Die/spawn flags apply once per resolved contact. | Runtime, P3.7; rolling coupling is a marked **Assumption** (no public Gamebryo formula) |
| Spawn on death | `NiPSysSpawnModifier` percentage/count/generation/life/variation drives child states. | Runtime |
| Grow/fade | Grow scale by `age/grow_time`; fade by `(life-age)/fade_time`. | Runtime |
| Colour | `NiColorData` keyed by particle age, using the authored interpolation. | Runtime |
| World space | `NiParticleSystem.WorldSpace` births through the current animated parent world; the particle state then stays in world space. Existing world-space particles keep their position when the parent moves. | Runtime, P3.9 |
| Update clock | `NiPSysUpdateCtlr` is sampled before the emitter/modifier phase. The LoginBackground controllers author `start=stop=0`; the sample is the particle clock. | Runtime, partial: no additional timing gate observable |
| Position modifier | `NiPSysPositionModifier` gates the `position += velocity * dt` step. | Runtime, full |
| Bounds | `NiPSysBoundUpdateModifier` refreshes the pool bounds every `update_skip` step; the bounds cover the sampled positions. | Runtime, partial: render culling is not connected to the bound |

## Mesh-particle material state

`MeshTemplate.render_state` carries the full `RenderState` from the template
geometry properties. The menu material maps the authored test function:

| Test function | Bevy `AlphaMode` | Status |
|---|---|---|
| 0 always | authored blend/opaque | Runtime |
| 4 greater | `Mask(reference + 1/255)` | Runtime; exact for 8-bit alpha |
| 6 greater-equal | `Mask(reference)` | Runtime; exact, leaf template 849 |
| 7 never | `Mask(2.0)` | Runtime |
| 1/2/3/5 | authored blend/opaque plus a warning | Typed gap, no mesh template in the measured corpora |

Stencil `draw_mode` 1/2 maps to back/front culling; disabled stencil keeps
`cull_mode = None`. Sprite particles remain `Blend`, or `Add` when the authored
alpha property says additive.

## Corpus sweep

`cargo run -p fiesta-runtime --example particle_sweep -- --corpus COMPACT
<dir> --corpus LEGACY <dir> --report docs/generated/PARTICLE_SWEEP.md` walks
every NIF, discovers systems by `Block::ParticleSystem`, and runs the fixed-seed
stepper. It reports emitter, modifier, controller, collider, mesh-alpha and cull
coverage for both corpora, plus typed skips (`recipe-missing`, `no-emitter`,
`emitter-never-visible`, `birth-budget-below-one`). A positive birth rate with
less than one particle of authored visible budget per clip is listed with its
birth, visibility and active tracks under
`birth-budget-below-one (reference)`; the client spawn-on-activation rule is
unproven, so these are not presented as `verified-no-particle`.

## Probe and golden trace

The probe prints one CSV row per particle:

```text
index,px,py,pz,vx,vy,vz,age,life,size,r,g,b,a,axis_x,axis_y,axis_z,angle
```

It uses fixed `dt` and seed. Golden comparisons are in
`crates/fiesta-runtime/tests/particle_golden.rs` with a `1e-4` tolerance. A
screenshot is not behaviour evidence for this note.

## Field status

`nif_particles::particle_field_statuses` returns the full authored field list
with `Applied`, `Partial`, `Unsupported` or `Absent` for one system. The P3.0
test exercises the two reference systems and requires every entry to be
classified.

## Current gaps (P3.12)

- Exact Gamebryo decay/drag/bomb constants are runtime assumptions; the trace
  freezes them.
- Box-emitter all-zero fallback is a marked harness rule; flat planes and
  full boxes use the authored extents. The emitter-object relative transform is
  schema-consistent but has no public Gamebryo source.
- The client's spawn-on-activation rule for a positive birth rate below one
  particle per clip is unproven; no original-client capture exists. P3.12
  records every affected system as a reference gap and keeps one generic
  accumulator rule.
- `NiPSysData.num_added_particles` / `added_particles_base` are parsed but not
  consumed; they are pool bookkeeping in the measured NIFs.
- The render-side `game` simulation still does not consume the simulation
  bounds for render culling; bounds are trace evidence only.
- Alpha test functions 1/2/3/5 have no StandardMaterial mapping and surface a
  warning; no mesh template in the measured corpora uses them.
- The rolling coupling formula is an assumption; the leaf trace freezes it.
