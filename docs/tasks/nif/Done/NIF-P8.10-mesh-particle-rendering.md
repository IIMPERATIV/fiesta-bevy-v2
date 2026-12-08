---
id: NIF-P8.10
title: Mesh particle rendering
category: nif
status: done
priority: p6
depends_on: [NIF-P3.2]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
acceptance:
  - NiMeshParticleSystem spawns authored mesh instances instead of sprites
  - the authored pool/template data selects the mesh
  - per-particle transform follows the authored mesh update
  - a real mesh-particle fixture renders with the mesh path
  - NiMeshParticleSystem and NiMeshPSysData move to full
---

# NIF-P8.10 Mesh particle rendering

## Context

There are 2,582 COMPACT / 2,560 LEGACY `NiMeshParticleSystem` blocks in
854 / 833 files. The previous game path rendered every particle as a
camera-facing sprite; the mesh pool sizes, template refs and update transforms
were parsed but unused for rendering.

## Implementation

- `nif_particles::mesh_template_blocks` resolves the authored template list.
  `NiPSysMeshUpdateModifier.meshes` wins; when it is empty,
  `NiMeshPSysData.particle_meshes` is resolved as a template node and its shape
  children are collected. A recursion depth of eight prevents cycles.
- `nif_particles::mesh_template` builds the authored `NiTriShape`/
  `NiTriStrips` geometry into plain position/normal/UV/index buffers and reads
  the template's `NiMaterialProperty.diffuse`, alpha mode and base texture.
- `nif_particles::mesh_templates` returns the resolved templates in authored
  order.
- `menu::particles` now builds a `Mesh` asset per template and spawns mesh
  entities for `NiMeshParticleSystem` clouds. Ordinary particle systems keep
  the sprite path.
- `mesh_particle_transform` selects the template from `ParticleState.generation`
  (clamped to the authored template count) and supplies the per-particle
  translation, rotation and scale. The game composes that transform with the
  system's node world (local-space) or the NIF-to-Bevy orient (world-space).
- The template material uses the authored base texture when it loads and the
  template diffuse as a tint; per-particle colour and alpha still come from the
  authored colour track and fade. A template that cannot be built falls back to
  the sprite path with an explicit warning.

## Fixture

The account scene's `LoginBackground.nif` block 830 is a real mesh-particle
system with one template:

```text
particle system 830: seeds=100 rate0=0.3 life=16.67 speed=0.00 mesh=false mesh_particles=true mesh_templates=1
cloud 830 world_space=true mesh_particles=true templates=1
```

`AlkemisBook04.nif` is the unit-test fixture. It carries an explicit
`NiPSysMeshUpdateModifier` template list and `NiMeshPSysData.particle_meshes`.
The tests resolve the blocks, build non-empty meshes and check that every index
is in range. A second test clears the modifier list and verifies the
`particle_meshes` node fallback still resolves the template.

## Visual evidence

`screenshots/p8.10-menu.png` is the account screen with the mesh path active.
The full menu capture was taken at 1024x768 with the normal `--screenshot`
path.

`screenshots/p8.10-particles-025.png` is the authored particle fixture at
simulation age 0.25:

```powershell
cargo run -p fiesta-game -- --client <client> `
  --particle-fixture "...\resmenu\account\LoginBackground.nif" `
  --particle-age 0.25 --screenshot screenshots/p8.10-particles-025.png `
  --capture-frame 120 --exit-frame 150
```

The fixture reports 13 clouds; node 830 is the mesh system and resolves one
template. The earlier P8.10 candidate captures at age 0 were empty because the
fixture had not advanced enough; the 0.25 capture is the real render.

## Limits

- Particle rotation seeds, initial-rotation controllers, modifier active gates
  and loop reset remain `NIF-P8.11`; this task changes rendering, not the
  simulation.
- Template material import covers diffuse, alpha blending and the base texture.
  Gloss, glow, detail and decal slots of a particle template are not composed.
- A mesh system with no resolvable template falls back to sprites rather than
  dropping the effect; the fallback is logged.

## Manifest

`NiMeshParticleSystem` and `NiMeshPSysData` are `full | full | unit`/
`visual` in `crates/fiesta-nif/src/manifest.rs`. `NiPSysMeshUpdateModifier` apply is
full; `NiParticleSystem` stays partial for the P8.11 simulation work.

