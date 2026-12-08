---
id: NIF-P10.2
title: Gamebryo 10.1 legacy geometry layout
category: nif
status: todo
priority: p2
depends_on: [NIF-P10.0]
evidence:
  - docs/research/nif-corpus-expansion.md
  - crates/fiesta-nif/src/blocks.rs
  - docs/tasks/nif/ToDo/NIF-P10.0-nipsysemitterctlrdata.md
acceptance:
  - the Gamebryo 10.1 NiTriShapeData body layout is decoded from the DarkVallyWaterFall.nif payload with the exact field order
  - the parser selects the layout from the NIF version field, not from a per-asset or per-file branch
  - DarkVallyWaterFall.nif parses from block 7 through the trailing NiStringExtraData to the footer without a byte-count error
  - the six NiPSysEmitterCtlrData blocks become reachable and validate against the P10.0 parser
  - the 10.1 geometry offset, remaining bytes and any unknown trailing bytes are recorded as evidence
  - a regression test covers the real file and a synthetic 10.1 geometry block
  - the capability gate reports the 10.1 geometry as decoded; tools/verify is green
---

# NIF-P10.2 Gamebryo 10.1 legacy geometry layout

## Context

`NIF-P10.0` decoded the `NiPSysEmitterCtlrData` block and added its manifest
entry, but the real-file acceptance stays open. `DarkVallyWaterFall.nif`
(Shine Online 2005, `resmap/field/RouVal01/`) stops at **block 7
`NiTriShapeData` (offset 1817)**: the 10.1 geometry body consumes to EOF
(`wanted 2 bytes at 1341699, file is 1341700`).

The last 114 bytes still contain a `NiStringExtraData`
(`NiStringED000`/`sgoKeep`) and a valid one-root footer, so the file is not
truncated — the 10.1 geometry block is laid out differently from what the
20.x reader expects. The P10.0 report names this a "compressed/legacy
geometry layout gap".

Until that layout is decoded, the six `NiPSysEmitterCtlrData` blocks in the
same file cannot be reached, and every Shine 2005 NIF with 10.1 geometry
parses incorrectly.

## Scope

- Reverse the Gamebryo **10.1** `NiTriShapeData` serialization from the
  `DarkVallyWaterFall.nif` payload: the field order before and after the
  vertex data, the vertex/index counts, and whether the body is compressed.
- Select the layout from the NIF version field (10.1 vs 20.x). No per-asset
  or per-file branch.
- Record unknown bytes as typed evidence, not as a guessed field.
- Validate the file end to end: block 7 through the trailing
  `NiStringExtraData` and the footer, with no byte-count error.
- Unblock the P10.0 real-file acceptance: the six `NiPSysEmitterCtlrData`
  blocks become reachable and validate.
- Add a parser regression test with the real file and a synthetic 10.1
  geometry block.

## Acceptance

- The 10.1 geometry layout is decoded and documented.
- `DarkVallyWaterFall.nif` parses to the footer without an error.
- The six `NiPSysEmitterCtlrData` instances validate against the P10.0
  parser.
- Version dispatch is generic; no per-asset branch exists.
- The capability gate reports the 10.1 geometry as decoded.
- `tools/verify` is green.

## Out of scope

- Rendering 10.1 geometry in the runtime; this is parser/manifest
  completeness.
- Adding Shine 2005 to the full corpus gate (`NIF-P9.8`, `NIF-P10.1`).
- Other legacy block types not present in `DarkVallyWaterFall.nif`.
- A runtime consumer for `NiPSysEmitterCtlrData` (stays `input` in P10.0).

## Result (partial, 2026-12-08)

- The 10.1.0.0 geometry layout is selected **per block** from the serialized
  `Has Vertices`/`Num Vertices` bytes, not from a file or asset name. The
  group-id variant has `Num Vertices` at +4 and `Has Vertices` at +8; the
  schema variant has them at +0 and +4. A `Reader` override remains for
  tests.
- The 10.1 `NiFloatData` block has one leading and one trailing `u32` around
  the `KeyGroup`; the 10.1 `NiTextureTransformController` has one leading
  `u32` before the `TimeController`. Both are decoded generically, and the
  old MapLinkGate-only 204-byte skip is gone. MapLinkGate still parses.
- `DarkVallyWaterFall.nif` now parses block 7 through block 23 and reaches
  the first `NiPSysEmitterCtlrData` at block 39. The remaining failure is
  the block 39/40 boundary: the parser gives block 39 305 bytes, but a valid
  `NiTexturingProperty` ObjectNet starts at 573,900, so block 39 is 42 bytes.
  The `NiPSysEmitterCtlrData` / `NiPSysUpdateCtlr` 10.1 body layout is the
  next blocker. The six instances are therefore not yet all validated.
- `DarkVallyFog.nif` parses whole (12 blocks). `street_lampb_broken.nif`
  also parses now. Shine 2005 body failures drop from 6 to **4**:
  `RouTempDn011`, `RouTempDn01_ori0`, `DarkVallyWaterFall`,
  `DarkVallyWaterRoad`.
- Tests: synthetic selectable geometry, whole `Fence_Wood_1.nif`, whole
  `DarkVallyFog.nif`, and the footer regressions (fixtures skip without
  `FIESTA_SHINE2005_DIR`).
- The `NiTriShapeData` manifest note records the per-block selection; the
  audit is regenerated. `tools/verify` green.
- Remaining P10.2 acceptance: the end-to-end `DarkVallyWaterFall.nif`
  parse and the six emitter-block validations. Blocked by the 10.1
  particle/texture body boundary, not by geometry.
