# NIF

Measured from the canonical corpus. Implementation: `crates/fiesta-nif`.

## Container

- Header line: `NetImmerse Gamebryo NIF file`, version string, endian marker.
- Accepted versions: `20.0.0.4` (`legacy=false`), `10.1.0.0` and `10.2.0.0`
  (`legacy=true` / `legacy_101`). Anything else is reported as
  `NIF_UNSUPPORTED_VERSION`.
- Block table: type-name strings, per-block type indices, group list. The
  legacy header carries one extra unknown `u16`; 10.1 carries one extra
  unknown `u32` after the groups. Both are consumed and documented in the
  audit as `header_unknown_u16` / `header_unknown_u32`.
- Bodies: `blocks::parse_block` has 94 type arms. An unknown type is a typed
  `NIF_UNSUPPORTED_BLOCK`, never a skipped block.
- Trailer: `u32 num_roots` followed by `num_roots` `i32` references. A fixed
  8-byte footer is wrong because character sets declare four roots (D0058).

## Strings

Fiesta stores Korean names as CP949 inside NIF strings. A strict UTF-8
reader rejected large parts of `reschar`, so the reader keeps the bytes with
a lossy decode, counts every such string and the owning block is marked
`Documented { NIF_INVALID_STRING }` in the audit. No file is rejected for
this. Measured: 2,293 block occurrences.

## Accounting

`fiesta_nif::parse_with_audit` returns a `BlockAudit` with exactly one entry
per block index. `entry_count == block_count` is validated in code. Known
consumed-but-uninterpreted fields are documented by type:
`keep_flags`, `compress_flags`, `fast_compare[8]`, `ps2_l`, `ps2_k`,
`generation[]`, `radius`, `height`, `rotation_order`. Authored-hidden nodes
(`NiAVObject.flags & 0x0001`, D0020) and the parsed-but-not-evaluated
`NiCamera` (D0058) are explicit dispositions.

## Readers added during the F1 rejection audit

- `NiControllerSequence`: `Phase` is present from 10.1.0.106 until 10.4.0.1.
  Our 10.2 KFs carry it. Not reading it shifted every later field by four
  bytes, so the accumulation-root name read `0xFFFFFFFF` as its length.
- `NiBSplineCompFloatInterpolator` and `NiBSplineCompPoint3Interpolator`:
  pure structure from `nif.xml`, no semantic interpretation. These two were
  the actual cause of all 165 rejected `.kf` files, not the four block types
  previously listed in `MISSING.md`.
- `NiControllerManager` and `NiPSysBombModifier`: pure structure from
  `nif.xml`.

## Corpus status

9,236 NIF files: 9,216 parsed, 11 `NIF_STRING_LENGTH_DESYNC`, 5
`NIF_UNSUPPORTED_BLOCK`, 3 `NIF_TRUNCATED`, 1 `NIF_DESYNC`.

**`NIF_STRING_LENGTH_DESYNC` does not claim the cause is known.** A
billion-byte string length means an earlier block was read with the wrong
field layout. For the 11 affected NIFs the misalignment starts before the
reported block, and 1,509 other NIFs with the same block type parse cleanly,
so no general layout rule was invented. `NIF_DESYNC` is the same honest
category for `MapLinkGate.nif`, where `NiFloatData` ends 20 bytes early and
`NiAlphaProperty` reads `0x80000000` as an item count. Both were already
listed as known 10.1 remnants in the archive (`DECISIONS.md:519,832`,
`MISSING.md:63`, `QUIRKS.md:55`).

Still unsupported, deliberately:

- `NPTR_ISShader_v2`: proprietary block, not present in `nif.xml`. Reading
  its payload would require guessing a structure.
- `NiBlendFloatInterpolator`, `NiBlendAccumTransformInterpolator`: their
  field layout is conditional on bitflags. Deciding which branch applies is
  a semantic decision and belongs to F2/F3, not to a structure-only F1
  reader.

`NiSourceCubeMap` parses but is not sampled; `MushRoom.nif` yields NaN bounds
and `HungryWolf.nif` rotates 180 degrees.
