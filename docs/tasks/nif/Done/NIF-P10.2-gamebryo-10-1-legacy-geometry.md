---
id: NIF-P10.2
title: Gamebryo 10.1 legacy geometry layout
category: nif
status: done
priority: p2
depends_on: [NIF-P10.0]
evidence:
  - docs/research/nif-corpus-expansion.md
  - crates/fiesta-nif/src/blocks.rs
  - docs/tasks/nif/Done/NIF-P10.0-nipsysemitterctlrdata.md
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

## Result (2026-12-09)

- The 10.1.0.0 geometry layout is selected **per block** from the serialized
  `Has Vertices`/`Num Vertices` bytes, not from a file or asset name. The
  group-id variant has `Num Vertices` at +4 and `Has Vertices` at +8; the
  schema variant has them at +0 and +4. A `Reader` override remains for
  tests.
- 10.1 block boundaries are decoded generically: the exporter writes one
  zero `u32` separator between block bodies and omits it for reference
  pairs (geometry followed by its data, source texture followed by pixel
  data, particle system followed by its emitter controller). `NiTextureEffect`
  has no trailing separator. `file.rs` consumes the separator between
  blocks; the earlier per-type wrapper skips, the 172/212-byte keyframe
  skips and the MapLinkGate-only skip are gone.
- `DarkVallyWaterFall.nif` parses all **303 blocks** to the footer; all six
  `NiPSysEmitterCtlrData` instances (blocks 39, 62, 83, 228, 249, 270)
  validate. `DarkVallyWaterRoad.nif` (79), `RouTempDn011.nif` (1709),
  `RouTempDn01_ori0.nif` (1122), `EnvSet.nif` (27), `MapLinkGate.nif`
  (147), `Fence_Wood_1.nif` (24) and `DarkVallyFog.nif` (12) also parse.
- Shine 2005 corpus: **848 files, 848 parsed, 0 failures** (down from 4).
  COMPACT and LEGACY stay at 9236/9236 and 8927/8927 with zero failures.
- Evidence from `DarkVallyWaterFall.nif` (file size 1341700):
  `NiTriShapeData` block 7 body [1817, 388217); the six
  `NiPSysEmitterCtlrData` bodies start at 573866, 598697, 603718,
  1328356, 1331101 and 1336122; the final `NiStringExtraData` (block 302)
  body is [1341664, 1341692); the 8-byte footer is [1341692, 1341700).
  Between block bodies the separator is 4 bytes; there is none after the
  last block.
- Tests: synthetic selectable geometry, whole `Fence_Wood_1.nif`, whole
  `DarkVallyFog.nif`, whole `MapLinkGate.nif`, whole
  `DarkVallyWaterFall.nif` (303 blocks, six emitter-data blocks), whole
  `DarkVallyWaterRoad.nif`, the two RouTemp temple files (1709/1122
  blocks) and the footer regressions (fixtures skip without
  `FIESTA_SHINE2005_DIR`).
- The capability gate reports `NiTriShapeData` as full with the per-block
  selection note; `NiPSysEmitterCtlrData` remains `none` because P10.0 has
  no runtime consumer (the gate names it).
- `tools/verify` is green.
