---
id: NIF-P3.2
title: Mesh emitters and mesh particle updates
category: nif
status: todo
priority: p3
depends_on: [NIF-P3.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - particles spawn from mesh surfaces and vertices with the authored emission type and axis
  - NiPSysMeshUpdateModifier is applied
  - NiMeshParticleSystem and NiMeshPSysData are covered
  - the manifests are updated
  - tools/verify is green
---

# NIF-P3.2 Mesh emitters and mesh particle updates

## Context

Mesh-particle emission is not simulated. This is the largest particle gap by
visible effect after the box emitter.

## Evidence

- `NiPSysMeshEmitter`: 2,689 COMPACT and 2,628 LEGACY.
- `NiPSysMeshUpdateModifier`: 2,582 and 2,560.
- `NiMeshParticleSystem`: 2,582 and 2,560.
- `NiMeshPSysData`: 2,582 and 2,560.

## Scope

- Implement mesh-surface and vertex emission.
- Use the authored emission type and emission axis.
- Apply the mesh update modifier.
- Keep the existing box emitter and seed path.
- Use the authored mesh, not a heuristic substitute.

## Acceptance

- A mesh-emitter fixture emits from a known triangle and vertex.
- The update modifier changes positions as authored.
- A map effect that uses a mesh emitter renders particles.
- `NiPSysMeshEmitter`, `NiPSysMeshUpdateModifier`, `NiMeshParticleSystem` and
  `NiMeshPSysData` are updated in the manifest.

## Implementation

- `nif_particles::mesh_surfaces` resolves each `NiPSysMeshEmitter` AVObject
  (shape or node subtree) through the authored node transforms and extracts
  vertices, normals and triangles in particle-system space. World-space systems
  keep world coordinates, matching Gamebryo's zeroed system transform.
- `MeshEmitter::sample` implements Gamebryo's vertex, face-centre, face-surface,
  edge-centre and edge-surface emission. Velocity types use normals, random
  directions or the authored emission axis.
- The game cloud prefers the mesh emitter over the box emitter for new
  particles and respawns.
- `NiMeshParticleSystem` and `NiMeshPSysData` keep their concrete type and the
  mesh-particle pool/template fields. `mesh_particle_transform` applies the
  authored generation, position, rotation, scale and age update.
- World-space particles are converted from NIF Z-up into Bevy space, and the
  particle fixture frames mesh-emitter bounds in the same space.

## Verification

- `mesh_emitter_samples_known_vertices_and_triangles` checks vertex, face
  centre, edge centre and face-surface positions against a known triangle.
- `mesh_update_places_the_generation_template` checks the Gamebryo mesh-update
  transform.
- `real_mesh_emitter_extracts_the_authored_surface` reads LoginBackground.nif
  when `FIESTA_CLIENT_DIR` is set and checks the extracted mesh surface.
- `real_mesh_particle_system_keeps_pool_and_templates` reads AlkemisBook04.nif
  and checks `NiMeshParticleSystem`/`NiMeshPSysData` typing and templates.
- Particle-fixture captures: `AdlThorn01_candle.nif` renders 50,715 lit pixels
  and `adl_barrier.nif` 43 lit pixels from mesh emitters.
- `tools/verify` is the acceptance gate.

## Out of scope

Spawn, rotation, drag, bomb and collider modifiers. They are NIF-P3.3.
