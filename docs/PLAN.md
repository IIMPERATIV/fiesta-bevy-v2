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
