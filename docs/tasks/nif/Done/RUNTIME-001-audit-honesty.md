---
id: RUNTIME-001
title: Audit honesty and coverage gate
category: nif
status: done
closed: 2026-12-04
priority: p0
evidence:
  - crates/fiesta-runtime/src/scene_light.rs
  - crates/fiesta-runtime/src/lib.rs
  - tools/nifaudit/src/main.rs
  - crates/fiesta-nif/src/manifest.rs
  - tools/verify
acceptance:
  - scene_light::audit_scene is removed or no longer used as coverage evidence
  - an unknown block type fails the audit
  - a missing manifest entry fails the audit
  - a stage claim without code evidence fails the audit
  - tools/verify is green
---

# RUNTIME-001 Audit honesty and coverage gate

## Context

The render-side `audit_scene` assigns unknown types to `Evaluated` and its
completeness check only sums labels. The generated NIF audit is the real
coverage source, but the gate does not yet enforce it.

## Scope

- Remove `audit_scene` or turn it into a diagnostic that cannot be mistaken for
  coverage.
- Make `tools/nifaudit` fail on an unknown type or a missing spec.
- Add a check that every `full` or `partial` stage has a non-empty evidence
  path.
- Keep the corpus sweep green.

## Acceptance

- A synthetic unknown block type makes the audit exit non-zero.
- A manifest entry without evidence makes the audit exit non-zero.
- `tools/verify` keeps the generated report stable.
- No stage claim changes without a code reference.

## Closed 2026-12-04

- `scene_light::audit_scene`, `RenderAudit`, `Disp`, `classify` and `kind`
  are removed. `authored_lights` remains.
- `tools/nifaudit` already failed on unknown types, missing specs and stage
  claims without evidence. It is now part of `tools/verify` with both corpora.
- The audit normalizes corpus roots so the report is stable across path
  separators.
- `tools/verify` regenerates the NIF audit and fails on report drift.

## Out of scope

Any block-feature implementation. This task only fixes the gate.
