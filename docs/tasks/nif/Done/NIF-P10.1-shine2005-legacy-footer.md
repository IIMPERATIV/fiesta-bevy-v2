---
id: NIF-P10.1
title: Shine 2005 legacy footer and truncation variants
category: nif
status: done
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

Done 2026-12-08.

- The 4-byte footer `[0, 0, 0, 0]` is the legacy empty-root variant. The
  footer parser now accepts a zero-length root list and keeps `Nif.roots`
  empty; the six EldCem01 files parse whole (`Fence_Wood_1.nif` = 24 blocks).
- The 10.1 extra-field footer is decoded generically when a 4-byte prefix is
  followed by a consistent root count and length. The measured
  `DarkVallyFog.nif` tail (114 bytes, starts `00 00 80 3F`) first looked like
  a typed `NifError::LegacyFooterExtraField`; the P10.2 10.1 geometry fallback
  later showed that the 114 bytes were a geometry desync, and the whole file
  now parses (12 blocks). The typed error remains covered by synthetic tests.
- Truncated and desynced files remain typed `Eof` / `TooManyItems` /
  `StringTooLong` rejections; no panic path was added.
- Footer tests: empty legacy roots, decoded extra-field roots, measured
  extra-field residual, normal/invalid root refs, one whole EldCem01 file
  and the now-parseable DarkVallyFog file (corpus fixtures skip when
  `FIESTA_SHINE2005_DIR` is unset).
- `nifaudit` over Shine 2005 now reports **4 named residuals**, down from 12:
  - `RouTempDn011.nif`: implausible string length.
  - `RouTempDn01_ori0.nif`: implausible item count.
  - `DarkVallyWaterFall.nif`: implausible item count at the block 39/40
    boundary (`NiPSysEmitterCtlrData`/`NiTexturingProperty`).
  - `DarkVallyWaterRoad.nif`: implausible string length.
- P10.0/P10.2 later closed all four residuals with the 10.1 block
  separator model; Shine 2005 now reports **848/848 files, 0 failures**.
- `street_lampb_broken.nif` now parses with the 10.1 geometry/controller
  layouts.
- No per-asset branch; the 20.0.0.4 path is unchanged. `tools/verify` green.
