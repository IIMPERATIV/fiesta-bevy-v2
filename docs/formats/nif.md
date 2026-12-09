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
- Bodies: `blocks::parse_block` has a typed arm for every recognised block.
  An unknown type is a typed `NIF_UNSUPPORTED_BLOCK`, never a skipped block.
- Trailer: `u32 num_roots` followed by `num_roots` `i32` references. A fixed
  8-byte footer is wrong because character sets declare four roots (D0058).

## Strings

Fiesta stores Korean names as CP949 inside NIF strings. A strict UTF-8
reader rejected large parts of `reschar`, so the reader keeps the bytes with
a lossy decode, counts every such string and records `string_non_utf8` as a
documented field on the owning block. The block stays `Evaluated` because its
other fields are applied. No file is rejected for this. Measured: 2,115 block
occurrences in the current corpus.

## Accounting

`fiesta_nif::parse_with_audit` returns a `BlockAudit` with exactly one entry
per block index. `entry_count == block_count` is validated in code. Known
consumed-but-uninterpreted fields are documented by type:
`keep_flags`, `compress_flags`, `fast_compare[8]`, `ps2_l`, `ps2_k`,
`generation[]`, `radius`, `height`, `rotation_order`. Authored-hidden nodes
(`NiAVObject.flags & 0x0001`, D0020) are explicit dispositions. Typed blocks,
including `NiCamera` and blocks with a CP949 string, are `Evaluated`; a lossy
string is recorded as a documented field. `NiCamera` is evaluated: the runtime
uses the frustum, the rail/aim sample, the unit-square viewport, the
orthographic flag, `LODAdjust` and the scene reference. `Camera Flags` is
obsolete in `nif.xml` and carried as typed `CameraFlags`; the screen polygon
and screen texture arrays are deprecated and empty in both corpora. Only
opaque blocks are `Documented { NIF_UNDOCUMENTED_FIELD }`.

## Readers added during the F1 rejection audit

- `NiControllerSequence`: `Phase` is present from 10.1.0.106 until 10.4.0.1.
  Our 10.2 KFs carry it. Not reading it shifted every later field by four
  bytes, so the accumulation-root name read `0xFFFFFFFF` as its length.
- `NiBSplineCompFloatInterpolator` and `NiBSplineCompPoint3Interpolator`:
  pure structure from `nif.xml`, no semantic interpretation. These two were
  the actual cause of all 165 rejected `.kf` files, not the four block types
  previously listed in the v1 missing-file list.
- `NiControllerManager` and `NiPSysBombModifier`: pure structure from
  `nif.xml`.

## Readers added during the rejection cleanup

- `NiPSysRotationModifier` in 10.2: the body ends after rotation speed, one
  axis flag and the axis. The three variation/angle floats and the random
  sign byte of 20.x are absent. Reading the 20.x layout consumed 13 bytes
  too many and desynced the next `NiPSysPositionModifier` string length.
  Measured from all eight 10.2 NIFs that carry this block.
- `NiTextureEffect` in 10.2: four extra bytes at the end of the body,
  consumed but not interpreted. Both 10.2 files with this block need them.
- `NiDefaultAVObjectPalette`: a scene ref, then `count` pairs of an inline
  name string and an object ref. Both remaining files parse with it.
- Proprietary or flag-conditional blocks are read as `Block::Opaque`: raw
  bytes are preserved, no fields are invented. Sizes are measured against
  the surrounding blocks and each is the only size that parses the file.
  `NPTR_ISShader_v2` 61, `NsPgToonExtraData` 0, `NiBlendFloatInterpolator`
  10, `NiBlendBoolInterpolator` 7, `NiBlendAccumTransformInterpolator` 238.
  Their audit disposition is `Documented { NIF_UNDOCUMENTED_FIELD }`.

## Authored hidden objects

`NiAVObject.flags` bit 0 is the authored hidden flag (NifSkope shows the
object as hidden). The runtime resolves it through
`nif_query::effective_hidden`, which walks the node graph so a visible
child under a hidden parent is hidden too. Mesh parts and particle clouds
start with `Visibility::Hidden`; hidden lights, cameras and texture
effects are skipped.

The authored hidden state is **not** final: a `NiVisController` on the
object or an ancestor can turn it back on. `NodeAnimation.visible()`
starts from the authored hidden state, applies the controller keys and
selected sequence tracks, then propagates the result through the graph.
This is how hidden slash textures on swords appear during an attack. The
menu scene uses the effective per-geometry visibility, and particle
clouds use the effective per-system visibility. Geometry, lights,
cameras and texture effects are leaves in the visibility graph so the
controller override reaches them too. `reseffect/Flourish.nif` is the
real fixture: hidden node `Plane01` (flags `0x0017`) has a
`NiVisController` with keys `0` until 0.433 s and `1` from 0.467 s; the
child Plane geometry follows those keys. The capture examples exclude
hidden parts and non-default LOD levels for a static frame;
`NIF_KEEP_CULLED` is the debug escape hatch.

## 10.1 block separators

All 848 Shine 2005 10.1.0.0 files parse. Between two block bodies the
exporter writes one 4-byte separator (zero in every measured instance).
It is consumed between blocks, never after the last block before the
footer.

Reference pairs are written contiguously, without the separator:

- a geometry block (`NiTriShape`/`NiTriStrips`) followed by its
  `NiTriShapeData`/`NiTriStripsData`
- a source texture (`NiSourceTexture`/`NiSourceCubeMap`) followed by its
  `NiPixelData`
- `NiParticleSystem`/`NiMeshParticleSystem` followed by its
  `NiPSysEmitterCtlr`
- `NiTextureEffect` has no trailing separator; both observed successors,
  `NiSourceTexture` and `NiNode`, start immediately

Every other pair carries the separator. The rule is version-driven and
needs no per-asset or per-file branch. The separator bytes are consumed,
not interpreted.

The 10.1 body layouts that differ from 20.x are decoded as fields:
`NiTextureTransformController` orders shader map, slot, operation, data;
`NiFlipController` stores start time and delta instead of an interpolator;
`NiKeyframeData` stores the rotation order; geometry has two per-block
variants; the pixel format carries one extra word; and the particle
modifier/emitter bodies follow their 10.1 order. A `NiObjectNET` with a
zero controller ref still carries one extra `u32` in 10.1; a missing
(`-1`) or explicit controller does not.

## Corpus status

9,236 NIF files: all 9,236 parse. No NIF is rejected, for any reason. The
`NIF_STRING_LENGTH_DESYNC`, `NIF_DESYNC`, `NIF_TRUNCATED` and
`NIF_UNSUPPORTED_BLOCK` reasons are absent from the generated report.

Still opaque, deliberately:

- `NPTR_ISShader_v2`, `NiBlend*Interpolator`: no public schema or a
  flag-conditional field layout. Bytes are kept; semantic interpretation
  is a separate decision.

`NiSourceCubeMap` parses but is not sampled; `MushRoom.nif` yields NaN bounds
and `HungryWolf.nif` rotates 180 degrees.
