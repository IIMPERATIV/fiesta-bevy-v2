# MCO (Miles options)

Implementation: `crates/fiesta-mco`. Measured from all three shipped files
in `Client/ressystem`. There is no public format specification and no
original code available, so this spec records bytes, not guessed semantics.

## Measured header

| File | Size | Word 0 | Word 1 | Word 2 | Payload |
|---|---:|---:|---:|---:|---:|
| `OptionSound.mco` | 24 | 0x0006 | 0x1403 | 0x0000 | 18 bytes |
| `Option.mco` | 61 | 0x0005 | 0x1803 | 0x0000 | 55 bytes |
| `KeyMapping.mco` | 244 | 0x07DD | 0x1407 | 0x0000 | 238 bytes |

All values are little-endian `u16`. Word 2 is zero in every shipped file.
Word 0 and word 1 differ, but their meaning is **not proven**. No key codes,
option values or record layout are inferred.

## Reader

`parse_mco` reads the six-byte header and reports `payload_len`. A file
shorter than six bytes is `McoError::TooShort`.

`fiestadump` classifies `.mco` as `ParsedWithGap {
MCO_UNINTERPRETED_PAYLOAD }`. That is an accounting category, not a claim
that the payload is understood. The payload stays on disk and is never
discarded or rewritten.

## Open

The payload layout is unknown. It needs either a reference sample with
known option values or an original-code anchor before any field can be
typed. Until then, do not add fields to this crate.
