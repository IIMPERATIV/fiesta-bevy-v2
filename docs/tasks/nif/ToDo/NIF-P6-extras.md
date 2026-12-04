---
id: NIF-P6
title: Extra data consumers
category: nif
status: todo
priority: p6
depends_on: [NIF-P4.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/generated/NIF_EXTRAS.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - every observed extra-data key is classified as metadata, render state, animation or gameplay
  - each non-metadata key has a consumer test
  - the extra-data manifests are updated
  - tools/verify is green
---

# NIF-P6 Extra data consumers

## Context

Extra data is parsed and exposed but almost never consumed. This task owns the
handoff from NIF extras to runtime behavior.

## Evidence

| Type | COMPACT | LEGACY |
|---|---:|---:|
| `NiStringExtraData` | 131,175 | 129,339 |
| `NiIntegerExtraData` | 1,136 | 1,110 |
| `NiFloatExtraData` | 130 | 130 |
| `NiColorExtraData` | 63 | 63 |
| `NiIntegersExtraData` | 45 | 45 |
| `NiBooleanExtraData` | 27 | 27 |
| `NiTextKeyExtraData` | 439 | 412 |

`billboardUp` and `zMode` are the known render keys and belong to NIF-P4.1.
The rest must be classified before a consumer is written.

## Scope

- Build a typed extra-data registry.
- Classify every key observed in the corpus.
- Consume the non-metadata keys through the shared runtime.
- Keep unknown keys documented, never silently dropped.
- Do not add scene-specific string checks.

## Acceptance

- The corpus report lists every extra-data key with a classification.
- Each non-metadata key has a consumer test.
- The extra-data types are updated in the manifest.

## Progress

- `nif_extras` has a typed `ExtraClass`/`ExtraSource` registry, parses
  `UserPropBuffer` into key/value pairs, filters exporter noise and exposes
  `billboard_up`/`z_mode` plus `physics_props`.
- `docs/generated/NIF_EXTRAS.md` is generated from both corpora and lists every
  observed key with its class. Render keys drive the billboard path; the
  physics keys drive `PhysicsProps`, gameplay body data and the
  `Disable_Collisions` filter in `collect_collision_volumes`.
- Consumer tests cover `billboard`/`billboardUp`, `zMode10/11` and every
  gameplay physics key. All remaining keys are classified as metadata, with
  the reason recorded in the report and the manifest.
- `NiStringExtraData` and the numeric extra types are full in the manifest.

## Out of scope

`billboardUp` and `zMode` rendering. They are NIF-P4.1.
