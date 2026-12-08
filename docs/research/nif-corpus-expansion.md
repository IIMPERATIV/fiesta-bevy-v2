# NIF corpus expansion (NIF-P9.8, 2026-12-08)

`nifaudit` was run with the same runtime manifest over five additional local
client roots. No runtime code was changed in this task. The goal is to see
which block types, layouts and parse variants exist outside the two shipped
corpora before they become a per-NIF surprise.

## Corpus totals

| Corpus | Root | Files | Header OK | Body OK | Blocks | Types | Failures |
|---|---|---:|---:|---:|---:|---:|---:|
| OPEN_BETA | `Legacy/Fiesta Online Open Beta` | 2631 | 2631 | 2631 | 354932 | 91 | 0 |
| MOE | `Legacy/Moe Promise` | 6728 | 6728 | 6728 | 848735 | 111 | 0 |
| SHINE2005 | `Legacy/Shine Online 2005` | 848 | 848 | 836 | 97556 | 82 | 12 |
| SHINE2006 | `Legacy/Shine Online 2006` | 1758 | 1758 | 1758 | 265647 | 92 | 0 |
| BK2006 | `Legacy/Bright Kingdom 2006` | 1510 | 1510 | 1510 | 222441 | 92 | 0 |

## Version distribution

| Corpus | 10.1.0.0 | 10.2.0.0 | 20.0.0.4 |
|---|---:|---:|---:|
| OPEN_BETA | 8 | 223 | 2400 |
| MOE | 6 | 182 | 6540 |
| SHINE2005 | 23 | 825 | 0 |
| SHINE2006 | 7 | 322 | 1429 |
| BK2006 | 7 | 323 | 1180 |
| COMPACT (reference) | 11 | 31 | 9194 |
| Legacy 2015 DE (reference) | 10 | 73 | 8844 |

Shine Online 2005 is the only client with no 20.0.0.4 files at all. That makes
it the strongest legacy-layout probe.

## New block types

Only one type is outside the 115-type manifest:

- `NiPSysEmitterCtlrData`: 1 file, 6 instances, Shine Online 2005,
  `resmap/field/RouVal01/DarkVallyWaterFall.nif`. The same file also fails
  body parsing at its last byte (`wanted 2 bytes at 1341699, file is 1341700`),
  so the block payload is not cleanly readable yet.
  Follow-up: `NIF-P10.0`.

Every other type in the five corpora is already in the manifest. No new
`NPTR_ISShader_v2`, `NiTexturingProperty` or animation variant appeared.

## Legacy layout and parse gaps

All 12 body failures are in Shine Online 2005:

- 6 x `resmap/nifs/EldCem01/Fence_Wood_*.nif` plus `bigskele_green.nif`:
  `unexpected NIF footer (4 bytes) [0, 0, 0, 0]`.
- 1 x `resmap/field/RouVal01/DarkVallyFog.nif`: the footer starts with float
  data (`00 00 80 3F`), i.e. one field remains before the root count.
- 3 x map NIFs: implausible string length / item count (a desync from an
  earlier block, not a string encoding problem).
- 2 x truncated files: `DarkVallyWaterFall.nif` (1 byte short) and
  `street_lampb_broken.nif` (wanted 4 bytes at 40630, file is 40633).

The other 836 Shine 2005 bodies parse. Follow-up: `NIF-P10.1`.

## No layout differences found

The parser consumed every body in OPEN_BETA, MOE, SHINE2006 and BK2006 with
the current 10.1/10.2/20.0 layouts. The corpus-level block histograms match
the two shipped corpora; the old clients do not introduce a second layout for
an already-typed block. The Shine 2005 footer failures are the only layout
gap found.

## Gate decision

The full gate keeps **COMPACT** and **Legacy 2015 DE** only:

- they are the two corpora the shipped client targets;
- they already contain 18,163 NIFs and the complete 115-type manifest;
- the five extra roots add 13,475 NIFs and known legacy gaps without a
  shipped-client change.

The additional roots stay local-only. `nifaudit` already accepts arbitrary
named corpora, so a local run is one command:

```
cargo run -p nifaudit -- \
  --corpus COMPACT "$COMPACT_CLIENT" \
  --corpus LEGACY "$LEGACY_CLIENT" \
  --corpus OPEN_BETA "$OPEN_BETA" \
  --corpus MOE "$MOE" \
  --corpus SHINE2005 "$SHINE2005" \
  --corpus SHINE2006 "$SHINE2006" \
  --corpus BK2006 "$BK2006" \
  --report docs/generated/NIF_TRANSLATION_AUDIT.md \
  --json docs/generated/NIF_TRANSLATION_AUDIT.json
```

The audit's `manifest_errors` and coverage gate will report the
`NiPSysEmitterCtlrData` gap until `NIF-P10.0` closes it; that is expected for a
local-only corpus and is why the extra roots are not part of the gate.

## Follow-up tasks

- `NIF-P10.0` `NiPSysEmitterCtlrData` block.
- `NIF-P10.1` Shine 2005 legacy footer and truncation variants.
