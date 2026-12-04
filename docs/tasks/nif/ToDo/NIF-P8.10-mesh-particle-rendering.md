---
id: NIF-P8.10
title: Mesh particle rendering
category: nif
status: todo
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
854 / 833 files. The current game path renders every particle as a
camera-facing sprite; mesh pool sizes, template refs and update transforms are
parsed but not used for rendering.

## Scope

- Resolve `NiMeshPSysData.particle_meshes` and the mesh update templates.
- Spawn authored mesh instances for mesh-particle systems; keep the sprite
  path for ordinary particle systems.
- Apply pool/generation sizes and the authored position/rotation/scale update.
- Test a real mesh-particle fixture and a synthetic system; update the
  manifest.

## Acceptance

- A mesh-particle system spawns mesh entities, not sprite materials.
- The authored pool/template data selects the rendered mesh.
- The per-particle transform follows the authored update.
- A real fixture renders through the mesh path.
- Both types are full in the manifest and the audit is regenerated.

## Out of scope

Changing particle simulation or modifiers.
