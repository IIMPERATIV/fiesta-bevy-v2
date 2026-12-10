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
| Radius/size | `max(0.01, initial_radius + (u*2-1)*radius_variation)` is written into the state's particle-size factor (the client's `NiParticlesData.sizes`); `radii` is a separate per-particle multiplier (default `1.0`, written by grow/fade). The rendered factor is their product. | Runtime, P3.15; binary-confirmed `0x84f1bd`/`0x840f99` |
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
| Gravity | `velocity += acceleration * dt`; `strength * 1.6`; force type 0 planar along the axis, 1 spherical toward the particle, other values no force; `exp(-decay * distance)`; turbulence `(u*2-1) * turbulence * turbulence_scale * 500` per axis. | Runtime, binary-confirmed P3.17/P3.18 (`0x8451f0`, `0x8452d3`) |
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

The trace hashes changed once during `NIF-P11.1`: collision death now removes
the particle instead of spending RNG on an immediate respawn. Systems without
that flag keep their pre-P11.1 traces.

## Live path and stepper ownership

`fiesta-runtime::particle_sim::ParticleSim` is the only stepper. The live menu
path builds one sim per cloud and calls `ParticleSim::step_with`; the menu
host only spawns/despawns entities, mirrors transforms/materials, projects
mesh births out of colliders and applies the template contact support offset.
There is no second formula loop in `game/`.

The drift test
`game::menu::particles::tests::live_cloud_steps_through_the_runtime_sim`
drives a recipe through the live cloud host and a standalone sim and compares
per-particle position, velocity, age, life and radius every step.

Two live-path corrections came out of the unification and are intentional:

- The live births now apply the authored `NiPSysVolumeEmitter.Emitter Object`
  matrix, like the runtime sim always did. The old menu copy ignored it.
- `NiPSysUpdateCtlr` sampling happens before the reset-on-loop check, matching
  the runtime trace. A system that authors both observes the runtime order.

Collision death removes the particle in both paths; the birth accumulator is
the only emitter, so a collision death does not spawn an extra replacement in
the same step.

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

## LoginBackground fixture audit (2026-12-06)

Static recipe dump of `COMPACT/Client/resmenu/account/LoginBackground.nif`.
The block indices are fixture-local and are not dispatch keys.

| Block | Authored role | Measured fields |
|---:|---|---|
| 830 | `NiMeshParticleSystem`, `opening_reaf.dds` (leaf) | pool 100, `fill_pools_on_load=false`, birth 0.3/s, visibility 0 at 0 s, 1 at 10 s, 0 at 16.667 s, loop 33.333 s; speed 0, radius 1.18 +/- 0.35, gravity +Z 270, planar collider 1136.68 x 653.42, bounce 0.5, rotation 8.727 +/- 0.349 |
| 981 | `NiParticleSystem`, `Ball_3.dds` | pool 15, birth 15/s, visibility 0..1 s loop, speed 11.81, radius 39.37, life 1.0 |
| 1183, 1201, 1219, 1237, 1255, 1273, 1291, 1309 | `NiParticleSystem`, `loop01.dds` | pool 8, birth 15/s, visibility 0..0.5 s loop, speed 23.62, radius 39.37 or 59.06, life 0.5, grow/fade fade 0.333 |
| 1364 | `NiParticleSystem`, `feather.dds` | pool 18, birth 90/s, visibility 22.333..22.5 s one-shot, speed 60, radius 3.0 +/- 1.5, life 1.0, rotation 6.283 +/- 1.745, path-driven emitter `Dummy04` |

The `NiPSysData` `sizes` and `radii` arrays are all `1.0` in these
systems; there are no saved seeds. The live runtime therefore uses
`seed_size = 1.0` and the emitter `initial_radius` as the only size input.
The feather system has `initial_radius = 3.0`, while the leaf mesh system
uses `1.18`.

The live menu simulation advances through `FixedStepClock` at a fixed 1/60 s
step. Birth accumulation, RNG draw order, drag, gravity and collision
therefore no longer depend on the render frame rate; the render path may
interpolate transforms between the previous and current fixed states without
feeding back into the simulation. The gravity recipe consumes the authored
`force_type`, decay and turbulence. `fill_pools_on_load`,
`default_pool_size`, `generation_pool_sizes` and the added-particle counters
are classified in the field report and the sweep; they are not used as a
live-particle seed (P3.16).

The client binary contains the Gamebryo `NiPSys*` class names and the
Miles API, but a string scan exposes no numeric particle update constants.
A function-level audit is `NIF-P3.18` (below).

## Client-binary semantics audit (2026-12-06, NIF-P3.18)

Source: `Legacy\Fiesta Online 2015\Fiesta Online DE\Fiesta.bin`, PE32,
image base `0x400000`. Addresses are virtual addresses. The audit used
absolute string/RTTI xrefs, factory functions, vtables and targeted
disassembly; no game code or asset is copied.

Method: the class-name string is the registration anchor (for example
`NiPSysGravityModifier` at `0x9c0c78`). The static initializer pushes a
factory before each class string; the factory allocates the object, calls
the constructor and installs the vtable. `NiPSysModifier::Update` is vtable
entry 15 (byte offset `+0x3c`).

| Address | Function | Fields consumed | Status |
|---|---|---|---|
| `0x8450d0` | `NiPSysGravityModifier` factory | allocates `0x3c` bytes, base ctor `0x84f830`, vtable `0x9c1c7c` | Confirmed |
| `0x8451f0` | gravity update (vtable `+0x3c`) | axis `+0x1c..+0x24`, decay `+0x28`, strength `+0x2c`, force type `+0x30`, turbulence `+0x34`, turbulence scale `+0x38` | Confirmed |
| `0x8452d3` | strength scaling | `strength * 1.6`; the double constant is at `0x9c1cc8` (`0x3ff99999a0000000`) | Confirmed |
| `0x8452d0` / `0x8452e9` | force-type dispatch | `0` planar (`0x8458e6`), `1` spherical (`0x8452f6`), other values return without applying force (`0x8459a5`) | Confirmed |
| `0x845531`, `0x84563f` | per-particle delta | `time - particle_info[+0x14]` | Confirmed |
| `0x476850` | vector normalize | normalizes in place and returns the original length | Confirmed |
| `0x785e6c` | `expf` wrapper | exponential decay factor | Confirmed |
| `0x5e4bd0` | RNG | `rand()*2/2^31 - 1`, uniform `[-1, 1)` | Confirmed |
| `0x98d028` | turbulence constant | double `500.0` | Confirmed |
| `0x84ef70` | emitter particle initialization helper | writes per-particle sizes/radii, position and velocity | Confirmed |
| `0x84f1bd` | emitter radius write | `sizes[i] = initial_radius + (u*2-1) * radius_variation`, no factor 2 | Confirmed |
| `0x84f1d2` | radii default | `radii[i] = 1.0` | Confirmed |
| `0x82dfd0` | `NiParticlesData` base ctor | sizes pointer `+0x44`, num active `+0x48`, radii pointer `+0x4c` | Confirmed |
| `0x848530` | `NiPSysData` factory | `0x68` bytes, particle info `+0x5c`, rotation speeds `+0x60`, added-particle fields `+0x64` | Confirmed |
| `0x840e60` | `NiPSysMeshUpdateModifier` update | template by particle index, position, node world, `scale = abs(sizes[i] * radii[i])` at `0x840f99` | Confirmed |
| `0x8410c0` | `NiPSysMeshUpdateModifier` factory | vtable `0x9c1654` | Confirmed |
| `0x844470` | `NiPSysGrowFadeModifier` update | grow `+0x18`, grow generation `+0x1c`, fade `+0x20`, fade generation `+0x24`; particle generation `+0x18`, age `+0xc`, life `+0x10` | Confirmed |
| `0x8443b0` | `NiPSysGrowFadeModifier` factory | vtable `0x9c1afc` | Confirmed |
| `0x84df60` | `NiMeshPSysData` factory | particle meshes `+0x68`, default pool size `+0x78`, fill/pool fields `+0x7c..+0x84`, `+0x88` flag | Confirmed layout |
| `0x8484b0` / `0x848450` | particle add/remove helpers | active count `+0x48`, pool cursor `+0x64`, pool limit `+0x66`, particle info `+0x5c` | Confirmed |

### Answers

1. **Is `initial_radius` a radius or a size?** The emitter writes
   `initial_radius + variation` directly into `NiPSysData.sizes` at
   `0x84f1bd`; there is no diameter factor and no second multiplication.
   The same helper writes `1.0` into `radii` (`0x84f1d2`). The mesh update
   consumes both: `scale = abs(sizes[i] * radii[i])` (`0x840f99`). The
   field is therefore the authored particle size value. Whether the
   billboard quad is a unit quad or a `2 x 2` quad is a renderer detail and
   is still **Unproven**; the live renderer uses a `2 x 2` sprite extent as
   a marked visual fallback (P3.15).

2. **How is `force_type` applied?** Confirmed. Only `0` and `1` are
   handled. `0` applies `axis * (strength * 1.6)`; `1` applies
   `normalize(particle_position - gravity_position) * (strength * 1.6)`.
   Other values return without applying a force. Decay is
   `exp(-decay * distance)`, where distance is `abs(dot(axis, delta))` for
   planar and `length(delta)` for spherical. Turbulence is
   `(u*2-1) * turbulence * turbulence_scale * 500` per axis, added to the
   acceleration. The per-particle delta is `time - last_update`.

3. **What do the data/pool fields mean?** `NiPSysData.num_active` is the
   live/saved particle count (`+0x48`); it bounds the per-particle update
   loops and the add/remove helpers. `num_added_particles` and
   `added_particles_base` are spawn bookkeeping fields at `+0x64`/`+0x66`
   (class property names `AddParticleBases` and `NumAddedParticles` are in
   the meta block after vtable `0x9c257c`); their exact spawn-modifier
   consumer is **Unproven**. `NiMeshPSysData.default_pool_size` is
   `+0x78`; `fill_pools_on_load` and the generation pool array are at
   `+0x7c..+0x84`. No consumer for `fill_pools_on_load` was located, so it
   is treated as mesh-clone allocation and **not** a live-particle seed.
   System 830 authors `fill_pools_on_load = false`; no seed is invented.

The runtime applies the confirmed gravity, decay and turbulence formulas in
`nif_particles::gravity_acceleration`; the formulas are frozen by the
particle traces. The sprite extent and the pool fill remain marked
fallbacks. The binary is not redistributed and remains in the user's local
install.

## P3.15 size decision (2026-12-06)

- The client writes `initial_radius + variation` directly into the
  per-particle `NiParticlesData.sizes` array (`0x84f1bd`) and writes `1.0`
  into `radii` (`0x84f1d2`). The mesh update applies
  `scale = abs(sizes[i] * radii[i])` exactly once (`0x840f99`). The runtime
  keeps the same product in `ParticleState` as `(radius, size)`, so a leaf
  with `initial_radius = 1.18` renders at scale `1.18`, not `1.18^2`.
- `size_default`/`radius_default` are read from the parsed arrays even when
  the system has no saved seeds; a zero seed entry falls back to them.
- The sprite billboard is generated by the renderer and is not in the NIF.
  The live renderer uses a `2 x 2` base quad (`SPRITE_EXTENT`) so the
  authored size is the quad's full extent. This is a marked visual fallback
  with reference `VISUAL_SIGNOFF_OPEN`; it is not a per-asset or per-NIF
  multiplier. Feather system 1364 has `initial_radius = 3.0` and therefore a
  3-unit particle scale (6-unit rendered quad); leaf system 830 is a mesh
  template and is not doubled.
- No original-client capture exists for these two systems. The fixed trace
  is the size evidence; the visual comparison remains user-owned (P3.5).

## P3.17 gravity and leaf contact decision (2026-12-06)

- The client formula is confirmed and implemented generically:
  `strength * 1.6`, planar or spherical force type, `exp(-decay * distance)`,
  and per-axis turbulence `(u*2-1) * turbulence * turbulence_scale * 500`.
  Force types other than 0/1 produce no force, matching the client's return
  at `0x8459a5`.
- LoginBackground leaf system 830 authors `axis = +Z`, `strength = 270`,
  `decay = 0`, `turbulence = 1`, `turbulence_scale = 1`. With the confirmed
  `1.6` factor its acceleration is `432` units/s² before the `500`-scale
  turbulence jitter. The gravity object and the planar collider are authored
  in NIF world space; the fixed trace rotates both into render space first
  (P3.19). The fixed-seed 60 Hz trace reaches its first planar contact at
  step 835 (13.9167 s) with `vy = 54.09` after the bounce. The same trace is
  reproduced at 30, 60 and 144 FPS through `FixedStepClock`.
- The rolling coupling `rotation_speed = |tangent| / radius` remains the
  marked P3.7 assumption; no binary formula for that coupling was located.
  The contact speed itself is confirmed against the client gravity formula,
  not against an original capture (none exists). Visual sign-off remains
  P3.5/user-owned.

## P3.19 force space decision (2026-12-08)

- The port simulates world-space particles in render space: `new_particle`
  transforms the system-local start position with the emitter world
  (`rot_z_up * particle_system_world`). `NiPSysGravityModifier` and
  `NiPSysPlanarCollider` are authored in NIF world space, so their axes,
  positions and normals must be rotated by `rot_z_up` too.
  `particle_recipe` previously returned them unrotated: the leaves received
  a horizontal push in render space and the floor plane stood vertical.
  This is the reported left-to-right fly-by.
- `nif_particles::rotate_world_forces` rotates the gravity axis/position and
  the collider position/normal/axes for world-space recipes only. Local-space
  particles stay in system space and are untouched.
- Contact response is the client's `NiPSysCollider::ResolveCollider`
  (`0x840290`): the first contact in a frame reflects the normal and scales
  the **whole** velocity by the authored `Bounce` (`NiPSysCollider +0x8`);
  repeated contacts in the same frame only remove the normal component. The
  runtime resolves one contact per fixed step, so every contact is that
  first branch. The old runtime only mirrored the normal component, which
  left the tangential speed untouched and made the leaves slide across the
  floor forever. The fixed trace now keeps a settled leaf on the plane
  (`vy ~ 0`, `vx` decays from 253 to 4 over six seconds).
- Accepted limit (2026-12-08, user choice): the authored turbulence still
  gives a settled leaf a slow drift, so one leaf can reach the planar
  collider edge after roughly 12 s and fall off. No resting override is
  added; a rest state is not proven from the client binary.
- Mesh-emitter samples are always system-relative (`mesh_surfaces` uses
  `system_world.inverse()`), because `new_particle` applies the emitter world
  once. The old world-space branch transformed the sample twice.
- A first-leaf contact is a fixed trace, not a capture: no original-client
  frame of system 830 exists. Visual sign-off remains P3.5/user-owned.

## P3.20 fade and colour timing decision (2026-12-08)

- `NiPSysGrowFadeModifier.Grow Time` and `Fade Time` are seconds. A zero
  window means "no ramp": the old helper substituted `0.001` and drove the
  alpha to zero for every system without a grow/fade modifier. System 981
  (no modifier) was therefore fully transparent for its whole life.
- `NiPSysColorModifier` keys are normalised by particle life, not absolute
  age. Systems 981 (`life = 1.0`) and 1183 (`life = 0.5`) author the same
  0..1 ramp; sampling by seconds would clip 1183 at the ramp midpoint and
  pop the sparks out. The trace records `color_age = age / life`.
- The 1183..1309 emitters and 981 run a looping visibility window
  (`NiTimeController` flags `0x0008` -> loop); the emitter-window theory in
  the original P3.21 task was wrong. Their particles are alive (87 each at
  scene time 10 s); only the backdrop 1908/1976 particles fall inside the
  viewport.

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
- `NiPSysData.num_added_particles` / `added_particles_base` are classified as
  runtime spawn bookkeeping; the exact spawn-modifier consumer is unproven,
  so they are reported but not used as a live seed.
- `NiMeshPSysData.fill_pools_on_load` has no located client consumer; it is
  reported as pool allocation, not as a live-particle seed. System 830
  authors `false` and keeps the generic birth accumulator.
- The render-side `game` simulation still does not consume the simulation
  bounds for render culling; bounds are trace evidence only.
- Alpha test functions 1/2/3/5 have no StandardMaterial mapping and surface a
  warning; no mesh template in the measured corpora uses them.
- The rolling coupling formula is an assumption; the leaf trace freezes it.
