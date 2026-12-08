---
id: NIF-P10.1
title: Shine 2005 legacy footer and truncation variants
category: nif
status: todo
priority: p3
depends_on: [NIF-P9.8]
evidence:
  - docs/research/nif-corpus-expansion.md
  - crates/fiesta-nif/src/header.rs
  - crates/fiesta-nif/src/file.rs
acceptance:
  - the 4-byte footer variant and the extra-field variant are decoded or typed
  - the six EldCem01 files parse without a footer error
  - truncated or desynced files stay typed rejections, not panics
  - nifaudit over Shine 2005 reports 0 body failures or a named residual list
  - no per-asset branch; tools/verify is green
---

# NIF-P10.1 Shine 2005 legacy footer and truncation variants

## Context

The P9.8 corpus expansion found 12 body failures in Shine Online 2005, the only
audited client with no 20.0.0.4 files:

- 6 x `resmap/nifs/EldCem01/Fence_Wood_*.nif` and `bigskele_green.nif` fail with
  `unexpected NIF footer (4 bytes) [0, 0, 0, 0]`;
- `DarkVallyFog.nif` has float data (`00 00 80 3F`) before the root count;
- 3 map NIFs desync with an implausible string length or item count;
- 2 files are truncated.

The 10.1/10.2 header and block layouts already parse 836 other Shine 2005
bodies. These are footer variants and truncation cases, not a general 10.x
layout failure.

## Scope

- Identify the 4-byte footer meaning in the EldCem01 files (empty root list
  versus a missing field).
- Identify the extra field before the root count in `DarkVallyFog.nif`.
- Keep truncated/desynced files as typed `NifError` values; never panic.
- Add header/footer tests with the measured byte prefixes and one whole
  EldCem01 file.
- Do not change the 20.0.0.4 path.

## Out of scope

- `NiPSysEmitterCtlrData` (`NIF-P10.0`).
- Adding Shine 2005 to the full gate.
- Repairing truncated assets.

## Result

Pending.
