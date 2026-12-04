---
id: NIF-P8.8
title: Collision mode and propagation
category: nif
status: todo
priority: p6
depends_on: [NIF-P4.3]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-runtime/src/collision.rs
  - crates/fiesta-runtime/src/scene_build.rs
acceptance:
  - collision_mode and propagation are typed on every collected volume
  - NOTEST volumes are skipped and USE_ABV/USE_OBB volumes answer the authored query
  - unsupported modes such as USE_TRI are typed errors, not silent AABBs
  - a synthetic volume per observed mode has a test
  - NiCollisionData moves to full for observed modes, partial with an explicit reason otherwise
---

# NIF-P8.8 Collision mode and propagation

## Context

`NiCollisionData` has 26,770 COMPACT / 26,091 LEGACY instances; 7,264 / 7,162
carry a bounding volume. The runtime applies the authored volume but ignores
`collision_mode` and `propagation`. The manifest records `eval partial`,
`apply full`.

## Scope

- Scan both corpora for the observed `collision_mode` and `propagation` values
  and record them.
- Add the fields to `CollisionVolume`/`CollisionWorld`.
- Apply `NOTEST`, `USE_ABV`, `USE_OBB` and the observed propagation modes;
  reject `USE_TRI`/`USE_NIBOUND` explicitly until a triangle path exists.
- Test each observed mode and propagation rule; update the manifest and the
  P4.3 reconcile note.

## Acceptance

- Every collected volume carries its authored mode and propagation.
- Observed modes answer the expected query or are explicitly unsupported.
- A synthetic volume per observed mode has a test.
- The P4.3 reconcile note and `NiCollisionData` manifest entry reflect the
  final split.
- `tools/verify` is green.

## Out of scope

SHBD terrain collision and triangle mesh collision.
