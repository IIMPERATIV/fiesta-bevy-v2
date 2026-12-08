---
id: NIF-P10.0
title: NiPSysEmitterCtlrData block
category: nif
status: todo
priority: p3
depends_on: [NIF-P9.8]
evidence:
  - docs/research/nif-corpus-expansion.md
  - crates/fiesta-nif/src/blocks.rs
  - crates/fiesta-nif/src/manifest.rs
acceptance:
  - the block layout is decoded from the Shine 2005 payload or marked as a typed unsupported block
  - a parser and manifest entry exist and nifaudit no longer reports the type as missing
  - DarkVallyWaterFall.nif parses through the block to the footer
  - no per-asset branch; tools/verify is green
---

# NIF-P10.0 NiPSysEmitterCtlrData block

## Context

The P9.8 corpus expansion found exactly one block type outside the 115-type
manifest: `NiPSysEmitterCtlrData`. It appears 6 times in one Shine Online 2005
file, `resmap/field/RouVal01/DarkVallyWaterFall.nif`. The same file is one byte
short at the end (`wanted 2 bytes at 1341699, file is 1341700`), so the payload
cannot be read until the preceding layout is understood.

The type is not referenced by any of the two shipped corpora (COMPACT and
Legacy 2015 DE), so it does not change the shipped client. It is a completeness
gap for the older corpus.

## Scope

- Decode the serialized layout from the Shine 2005 payload; the block name
  suggests emitter-controller data, but do not guess the field order.
- Add a typed parser block and a manifest entry with `input`/`partial` until a
  consumer exists.
- If the file is truncated before the block can be validated, record the exact
  offset and the remaining bytes as evidence.
- Add a parser test with the measured payload and an audit check.

## Out of scope

- A runtime consumer; this task is parser/manifest completeness.
- The 12 Shine 2005 footer/truncation failures (`NIF-P10.1`).
- Adding Shine 2005 to the full gate.

## Result (partial, 2026-12-08)

- `NiPSysEmitterCtlrData` is a typed block: one float `KeyGroup`
  (`num_keys`, optional interpolation, linear/quadratic/TBC keys), `uint`
  active-key count, then linear `(float time, byte value)` keys. Layout is
  taken from the public nif.xml definition; the Shine 2005 payload is not
  reachable (see below).
- `Block::PSysEmitterCtlrData` has a parser, `type_name()`, a `lib.rs` export
  and a manifest entry (`decode typed`, `eval input`, `apply none`,
  `verify unit`). `nifaudit` over Shine 2005 no longer reports the type as
  missing; the coverage gate accepts it.
- Synthetic tests cover a linear float key, two active byte keys, a TBC key
  group and the block dispatch.
- Real-file blocker: the file's block table lists six
  `NiPSysEmitterCtlrData` instances, but parsing stops earlier at block 7
  `NiTriShapeData` (offset 1817). The 10.1 geometry body consumes to EOF:
  `wanted 2 bytes at 1341699, file is 1341700`; the last 114 bytes contain
  another block (`NiStringExtraData`, `NiStringED000`/`sgoKeep`) and a valid
  one-root footer, so this is a compressed/legacy geometry layout gap, not a
  missing footer. Exact offset and remaining bytes are recorded here.
- The file-specific acceptance "DarkVallyWaterFall.nif parses through the
  block to the footer" stays open until the legacy compressed geometry layout
  is decoded; no per-asset branch was added.
