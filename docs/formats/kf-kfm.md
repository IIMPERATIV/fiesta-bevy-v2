# KF and KFM

## KF

A `.kf` file is a NIF file. `crates/fiesta-nif` parses its bodies, including
`ControllerSequence`, `StringPalette`, `NiVisController` and
`NiBoolInterpolator` tracks. Evaluation and text-key semantics live in the
game layer, not in the parser. `fiestadump` audits KF with the same NIF
path, so KF blocks are accounted exactly like NIF blocks.

Authored links used by the runtime:

- `ActionViewInfo.nEventCode` / `nAfterCode` / `LinkActionIndex`.
- `MHEmotion.EventCode` / `LegEventCode`.
- Text keys choose successors; `nAfterCode` becomes a hold loop.

## KFM

`crates/fiesta-nif/src/kfm.rs` parses versions `2.0.0.0b` and `1.2.4b`.
Measured corpus: 964/964 manifests, 8,290 animations. `--kfm --event-code`
selects a clip; `--kf` remains an override. Transitions come from the NxN
matrix in the manifest (`kind=5` is a hard cut, other kinds blend over
`duration`).

`fiestadump` classifies `.kfm` through `parse_kfm`. A failure is recorded as
`NIF_BROKEN_BODY`.
