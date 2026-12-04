---
id: NIF-P8.7
title: Light specular and affected nodes
category: nif
status: todo
priority: p6
depends_on: [NIF-P5]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/Done/NIF-P5-lights.md
  - crates/fiesta-runtime/src/scene_light.rs
acceptance:
  - authored NiLight.specular reaches the lit result or is proven uniformly white
  - a non-empty affected-node list masks the light to those nodes
  - a synthetic light with non-white specular and an affected list has a test
  - the corpus scan reports the observed specular/affected-node values
  - the light manifest entries move to full
---

# NIF-P8.7 Light specular and affected nodes

## Context

`NiLight.specular` and `DynamicEffect.affected_nodes` are parsed but ignored.
The P5 scan found 376 COMPACT lights with empty affected lists; specular
colours were not dispositioned.

## Scope

- Add the authored specular colour to `SceneLight` and the custom lit path, or
  prove the corpus is uniformly white and record the semantic limit.
- Apply `affected_nodes` as a per-light node mask; an empty list means
  all-scene.
- Test a synthetic non-white specular and a non-empty affected list; scan both
  corpora; update the manifest.

## Acceptance

- Authored specular reaches the lit result or is proven uniformly white.
- A non-empty affected list masks the light.
- The synthetic test covers both fields.
- The corpus scan records every observed value.
- The light entries are full in the manifest and the audit is regenerated.

## Out of scope

Dimmer units and attenuation curves.
