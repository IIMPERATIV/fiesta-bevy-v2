# Plan

Stand: 2026-11-29. This is the active plan. The full rationale and all evidence
are in `reference/docs/PORT_ARCHITECTURE.md`; the first slice spec is in
`reference/specs/F0.md`.

## Direction

Rebuild the foundation before adding features. Keep the measurements, drop the
bureaucracy. No milestone tables, no duplicate progress sections, no decisions
that exist only in prose.

Two rules that matter more than any phase:

1. **100 % accounting, not 100 % parsing.** Every corpus file and every NIF
   block lands in a typed category. Unknown is an error unless documented with
   a stable reason ID.
2. **One gate.** `tools/verify` decides if work is done. A screenshot alone is
   not proof.

## Phases

| Phase | Name | Definition of done |
|---|---|---|
| F0 | Foundation | `fiesta-core` with `Disposition`/`BlockAudit`, NIF audit, SHMD/INI loud, unified `fiestadump --sweep --all`, `tools/verify`, doc contradictions fixed |
| F1 | Formats | One `docs/formats/<fmt>.md` per format, image/font/MCO parsers out of `game/` |
| F2 | Links | Single authored-link layer with `ValueSource<T>`; all marked tweaks resolved or explained |
| F3 | Runtime | Bevy loaders and ECS in `fiesta-runtime`; `main.rs` no parser code |
| F4 | Features | Character, maps, UI, audio features resume against the stable base |

F0 is a gate. No feature work starts before it is green.

## Current state

- Full history and the old source tree came over from the first repository.
  Tag `reference/v1` points at the last commit of that work.
- All local-only docs, specs and the uncommitted work from another agent are
  archived under `reference/` and are tracked here. That is deliberate: the
  old setup lost them on a fresh clone.
- The old crates stay in place as the migration baseline. They are moved in
  small slices, never rewritten in one step. Each slice must leave
  `tools/verify` green.

## Measured decisions (F0)

- **NIF strings are CP949, not UTF-8.** A strict UTF-8 reader rejected large
  parts of `reschar` (hair and outfit NIFs). The measured decision is to keep
  the bytes with a lossy decode but count every such string in the reader and
  mark the owning block `Documented { NifInvalidString }` in the audit. An
  invalid string is never silently swallowed and never rejects the file.
- **Corpus numbers after the SHN rescue:** 36.800 files accounted, 36.776
  parsed, 3 documented gaps, 21 rejections. All 477 SHN files now read:
  `AuctionCost` via marker-based row width and the three `QuestData` files
  via the non-SHN script container in `fiesta-shn::quest`. Of the 9.236 NIF
  files, 9.216 parse and 20 remain rejected. The old 15-vs-18 contradiction
  in the archived `MISSING.md` is resolved: the broken count was 15 then.
- **Reason IDs were renamed to name root causes, not symptoms.** The 180
  rejected KFs were a missing `Phase` field in `NiControllerSequence`; the
  165 rejected KFs were two BSpline interpolator types that were never on the
  old unsupported list. Both are now typed readers. The 11 remaining NIF
  string failures and `MapLinkGate.nif` are `NIF_STRING_LENGTH_DESYNC` and
  `NIF_DESYNC`: the root cause is explicitly **not attributed**, and the docs
  say so. `SHN_ALTERNATE_CONTAINER`, `SHN_ROW_DATA_SHORT` and
  `AUDIO_NOT_RIFF` replace names that described fields or guesses.
- The unified sweep replaces the old per-format CLI checks as the gate.
  Verified 2026-11-29: 36.800 files accounted, 36.776 parsed, 3 documented
  gaps, 21 rejections with attributed or honestly unattributed reasons, all
  four `mapreport` maps clean, full `tools/verify` exit 0.

## Gate

`tools/verify` is the only acceptance command. It runs `cargo build
--workspace`, `cargo test -q --workspace`, `fiestadump --sweep --all` and the
four `mapreport` checks, then fails if the generated coverage report drifted.
The corpus roots come from `FIESTA_CLIENT` and `FIESTA_SERVER` (defaults point
at the canonical COMPACT install). Without those roots the full gate exits 2.

`VERIFY_LIGHT=1 tools/verify` runs build and tests only. The git hook and the
CI workflow use that path because neither has the game assets.

## Workflow

Commander writes the spec in `docs/specs/<id>.md`. Worker implements only that
spec. Both read `reference/` when they need historical evidence, but active
decisions go into `docs/`. No agent pushes; integration does fetch, rebase and
push.

## Open decisions

- Promote the active docs to a tracked `docs/` tree while keeping `reference/`
  read-only. Already applied in this repository.
- Fill `docs/formats/` in F1, based on `reference/docs/SHN_INVENTORY.md` and
  the measured corpus notes.
- Wire `tools/verify` into CI once it exists.
