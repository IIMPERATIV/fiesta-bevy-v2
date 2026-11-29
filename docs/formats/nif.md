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

## Corpus status

9,236 files, 9,215 parsed (99,77 %), 6 with unsupported blocks, 15 broken.
Open: `NPTR_ISShader_v2`, `NiControllerManager`, `NiPSysBombModifier`,
`NiBlendFloatInterpolator`; `NiSourceCubeMap` parses but is not sampled;
`MushRoom.nif` yields NaN bounds and `HungryWolf.nif` rotates 180 degrees.
