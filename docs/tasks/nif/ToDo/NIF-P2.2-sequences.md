---
id: NIF-P2.2
title: Controller manager and sequence playback
category: nif
status: todo
priority: p2
depends_on: [NIF-P2.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - one selected sequence drives the node, not every loose controller
  - weight, cycle, text keys and blending have tests
  - NiControllerManager and NiControllerSequence stages are updated
  - tools/verify is green
---

# NIF-P2.2 Controller manager and sequence playback

## Context

`NiControllerManager` is parsed and ignored. `NiControllerSequence` is used
only by the KF character path, not by NIF scene playback. Loose controllers
inside a managed NIF play together today.

## Evidence

- 2 COMPACT and 3 LEGACY managers.
- 28 and 32 sequences.
- 1,757 and 1,905 controlled blocks.
- 439 and 412 text-key extras.

## Scope

- Select one active sequence per manager.
- Apply weight, cycle and text keys.
- Blend between sequences only where the authored data supports it.
- Do not let loose controllers inside a managed NIF play unconditionally.

## Acceptance

- A managed NIF fixture proves that only the selected sequence drives the
  node.
- Text keys fire at the authored times.
- A KF character still works through the existing KF path.
- `NiControllerManager` and `NiControllerSequence` are updated in the
  manifest.

## Out of scope

BSpline sequences. They are NIF-P2.3.
