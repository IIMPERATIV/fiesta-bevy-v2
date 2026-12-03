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

## Out of scope

Spawn, rotation, drag, bomb and collider modifiers. They are NIF-P3.3.
