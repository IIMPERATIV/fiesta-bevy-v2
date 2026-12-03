---
id: NIF-P4.1
title: LOD selection and billboard extras
category: nif
status: todo
priority: p4
depends_on: [NIF-P2.4]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - LOD children switch at the authored distances
  - billboard modes and flags are interpreted
  - billboardUp and zMode extras are consumed
  - the manifests are updated
  - tools/verify is green
---

# NIF-P4.1 LOD selection and billboard extras

## Context

Only one LOD child is built. Billboard nodes use a simplified mode mapping,
and the authored `billboardUp` and `zMode` string extras are ignored.

## Evidence

- `NiLODNode`: 4,524 COMPACT and 4,519 LEGACY, with 12,768 and 12,756
  children.
- `NiRangeLODData`: 4,524 and 4,519.
- `NiBillboardNode`: 22,263 and 22,045.
- `billboardUp` extras: 8,185 and 8,152.
- `zMode` extras: 54,129 and 52,820.

## Scope

- Implement distance-based LOD selection from `NiRangeLODData`.
- Interpret every authored billboard mode and flag.
- Read `billboardUp` and `zMode` through a typed extra-data consumer.
- Remove any magic string handling from scene code.
- Keep the current fallback for missing extras.

## Acceptance

- A LOD fixture switches children at the authored distances.
- Billboard fixtures cover every authored mode and the extra-data variants.
- A scene with `zMode` renders with the authored depth behavior.
- `NiLODNode`, `NiRangeLODData` and `NiBillboardNode` are updated in the
  manifest.

## Progress

- `nif_query::lod_groups` / `lod_level_for_distance` read the authored
  `NiRangeLODData` ranges; `build_nif_parts_runtime_lod` builds and tags every
  child; the menu switches entity visibility by camera distance.
- `billboard_info` returns mode plus the `billboardUp` user prop; modes 0..4
  use camera/aim/up behavior.
- `nif_extras` parses `UserPropBuffer`, `billboardUp` and `zMode`. `zMode` is
  typed but its depth behavior is not yet mapped to Bevy.

Remaining: map `zMode` to the authored depth behavior and add the visual
fixture.

## Out of scope

Room and portal culling. It is NIF-P4.2.
