---
id: RESEARCH-001
title: Remaining binary evidence items
category: project
status: done
closed: 2026-12-09
priority: p2
evidence:
  - docs/research/binary-evidence.md
  - docs/research/lua-host-api.md
  - docs/research/camera-light-fog.md
  - docs/research/startup-loading.md
  - docs/formats/shader-library.md
  - docs/generated/NI_RUNTIME_REGISTRY.md
acceptance:
  - W12f lists every measured c* name with host status (98 typed plus 18 binary-only, 116 total)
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

## Result (2026-12-09)

- **W12f** -> `docs/research/lua-host-api.md`: 98 typed names with host
  status (62 implemented, 16 query, 10 request-only, 10 missing) plus 18
  binary-only names from the 2015 API string block (`0x548e74..0x5497f0`).
  The older 111 count is superseded by the 116-name measurement.
- **W12d** -> `docs/formats/shader-library.md`: 22-file shader inventory,
  11 authored roles and their render state. `SHADER-001` is closed.
- **W12b/c** -> `docs/research/camera-light-fog.md`: camera commands, light
  mapping, fog state and the unproven `cCameraEffect`/`CameraShake` and
  `fogon`/`fogoff` gaps.
- **W12e** -> `docs/research/startup-loading.md` section 5: per-zone
  `%sLoading\%s.tga|png`, `Common\Loading`, `NowLoadingTextColor.tga` and the
  loading framework; `UI-003` consumes the rules.
- Every artifact names its binary, SHA256, anchor or code path; values without
  a runtime observation stay explicitly unproven.
- `docs/research/binary-evidence.md` marks all W12 items done.
- Runtime follow-ups stay with `GAME-005` (map light/fog), a camera-effect
  slice after `GAME-006`, and the existing `SHADER-002`..`007`.
