---
id: NIF-P7
title: Manifest reconcile pass
category: nif
status: done
closed: 2026-12-04
priority: p6
depends_on: [NIF-P6]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/generated/NIF_TRANSLATION_AUDIT.json
  - crates/fiesta-nif/src/manifest.rs
  - docs/tasks/nif/README.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - every note that names a closed NIF task as future work is updated to the implemented behavior
  - every note touched by this pass names the authored field or observable that is still missing
  - the registry comment and NIF category state match the 115-type manifest
  - tools/verify is green
---

# NIF-P7 Manifest reconcile pass

## Context

The P1-P6 implementation tasks are closed, but several manifest notes still
describe their work as open. The audit is the coverage authority, so a stale
note is a false claim in the same way as a stage without a code path.

This pass reconciles the notes and stages in `crates/fiesta-nif/src/manifest.rs`
against the code that actually exists after P1-P6. It does not add new block
behavior.

## Evidence

- Audit: 115 types, 110 typed and 5 opaque, 1,243,172 COMPACT and 1,212,863
  LEGACY blocks, zero parse failures.
- Stale future references found in the current manifest:
  `NiBoneLODController` ("Scene LOD nodes remain NIF-P4.1"),
  `NiControllerSequence` ("Particle controllers remain P3"),
  `NiPSysModifierActiveCtlr` ("wait for P3.3") and both
  `NiPSysInitialRot*Ctlr` notes ("rotation modifier is not simulated yet").
- `NiParticleSystem`/`NiMeshParticleSystem` still list rotation, spawn, drag,
  bomb and colliders as open although P3.2/P3.3 implemented them.
- `NiCollisionData` is `eval partial` / `apply full`, but the note does not say
  that `collision_mode` and `propagation` are the missing fields. NIF-P4.3
  delivered the applied volume handoff, not full evaluation of every field.
- The `ALL_TYPES` comment still calls the registry 113 types; it now has 115.

## Scope

- Update the manifest notes and evidence paths for the affected types.
- Keep the stage values honest: no stage moves up without a code path and a
  test. Downgrades and clarified partial reasons are allowed.
- Update the NIF category README to the post-P6 state.
- Mark the historical progress notes in the NIF backlog as historical where
  they contradict the current manifest.
- Regenerate `docs/generated/NIF_TRANSLATION_AUDIT.md` and `.json`.

## Acceptance

- No manifest note names a closed NIF task as future work.
- Every note touched by this pass states which authored field is not consumed.
- `NiCollisionData` explains the `eval partial` / `apply full` split.
- The registry comment matches the 115-type manifest.
- `tools/verify` is green.

## Progress

- Registry comment corrected to 115 types (113 corpus types plus the two
  BSpline variants with no corpus instances).
- Stale future references removed from `NiBoneLODController`,
  `NiControllerSequence`, `NiPSysModifierActiveCtlr`, both
  `NiPSysInitialRot*Ctlr` entries and `NiPSysResetOnLoopCtlr`.
- `NiParticleSystem`/`NiMeshParticleSystem` and
  `NiPSysData`/`NiMeshPSysData` now name the implemented rotation, spawn,
  drag, bomb, grow/fade and collider paths, and the remaining sprite-rendering
  and seed-rotation gaps.
- `NiCollisionData` now states that `collision_mode` and `propagation` are the
  reason `eval` stays partial while the authored volume is applied.
- `NiLODNode` names the unused `switch_flags`/`index`; `NiBillboardNode`
  names the metadata-only center/rigid variants.
- NIF README reflects the post-P6 state; the backlog marks its progress
  paragraphs as historical.

## Closed 2026-12-04

The stale P3/P4/P6 notes were reconciled without changing any stage upward.
`NiCollisionData` now records the applied volume handoff and the missing
collision-mode/propagation evaluation. The registry comment and NIF category
state match the 115-type manifest. `tools/verify` is green.

## Out of scope

- Implementing the missing fields: flip controllers, sphere/cylinder emitters,
  opaque blend interpolators, collision mode/propagation, mesh-particle
  geometry, light units or stencil state.
- Reopening a closed task. Conflicts are recorded in this task, not rewritten
  into the old work order.

