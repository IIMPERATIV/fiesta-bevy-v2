---
id: RESEARCH-001
title: Remaining binary evidence items
category: research
status: todo
priority: p2
evidence:
  - docs/research/binary-evidence.md
  - docs/generated/NI_RUNTIME_REGISTRY.md
acceptance:
  - W12f lists all 111 c* names with host status
  - W12d produces the shader and render-state inventory
  - W12b/c record the camera-effect and lighting/fog rules
  - W12e records the loading-screen path rules
  - every measured value has an evidence record
---

# RESEARCH-001 Remaining binary evidence items

## Context

W1-2008, W1-2015 and W12a are done. The binary evidence work list still has
four open W12 items. They are research, not runtime slices.

## Scope

- W12f: the `c*` host API map, all 111 names with implementation status.
- W12d: shader loading, registration and render-state semantics.
- W12b/c: camera effects, lighting and fog rules.
- W12e: per-zone loading-screen path rules.
- Each item lands in `docs/generated/` or `docs/research/` with its evidence
  record.

## Acceptance

- Every item has a generated or recorded artifact.
- Every value cites binary, SHA256, offset, anchor and one runtime
  observation.
- A resolved fallback updates the U-table in
  `docs/tasks/project/Done/F2-authored-link-layer.md`.

## Out of scope

Runtime implementation. The findings become separate tasks in the runtime,
map, UI or NIF category.
