---
id: SCRIPT-002
title: Host call protocol and table-returning cGetCharPos
category: game
status: todo
priority: p2
depends_on: [SCRIPT-001, GAME-006]
evidence:
  - crates/fiesta-script/src/host.rs
  - crates/fiesta-script/src/vm.rs
  - crates/fiesta-script/src/value.rs
  - crates/fiesta-runtime/src/script_bridge.rs
  - docs/tasks/game/Done/F4-tutorial.md
acceptance:
  - the host can return a table value owned by the VM; no host-side TableId is invented
  - cGetCharPos returns the table shape and units measured from the shipped chunk, or MissingWorldState when the character position is absent
  - a test has a script read the returned table fields and proves the host never fabricates a position
  - the measured Lua type of boolean queries is recorded and matched; a query the chunk tests as a condition does not answer with a numeric zero
  - the eleven cShow* calls that currently use unwrap_or(true) are measured; a required boolean is MissingArgument, an optional one is documented
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# SCRIPT-002 Host call protocol and table-returning cGetCharPos

## Context

SCRIPT-001 found three gaps in the host value protocol, not in a gameplay
system:

- `cGetCharPos` is the only measured table-returning query. The VM owns the
  `TableStore` and allocates table IDs in `OP_NEWTABLE` and `require`;
  `ScriptHost::call` returns `Value`s and has no handle to allocate a table. The
  query is therefore `MissingWorldState`, and a host that guessed a `TableId`
  would address another script's table.
- Boolean scalar queries return `1.0`/`0.0`. Lua treats `0` as true, so the
  chunk must be checked for truthiness versus an explicit comparison. `cGetWin`
  already returns real booleans, so the typed value exists.
- Eleven `cShow*` arms (`cShowCharWin`, `cShowInvenWin`, `cShowSkillWin`,
  `cShowHelpWin`, `cShowAnnounceWin`, `cShowQuestNewsWin`,
  `cShowMiniMapSideWin`, `cShowBasicInfo`, `cShowInterface`, `cShowHPBar`,
  `cShowNPCName`) substitute `true` when the boolean argument is absent. The
  project rule says a missing argument is an error, never a `true` default.

This task fixes the call protocol. It does not add a gameplay position system,
a camera system or a HUD consumer.

## Scope

- Add a host-to-VM way to allocate a table result without exposing a raw
  `TableId` to the host.
- Bind `cGetCharPos` to a typed character position source owned by GAME-006.
- Measure the table keys and units from the shipped chunk. Do not guess whether
  the fields are `x/y/z`, `X/Y/Z` or another measured shape.
- Measure the boolean query return type used by the chunks.
- Measure the arity of the eleven `cShow*` calls and replace the convenience
  default with a typed required or optional argument.

## Rules

- A missing position is `ScriptError::MissingWorldState`; `(0, 0, 0)` is not a
  position.
- A host table must live in the VM's `TableStore`. The host must not construct a
  `TableId` from an index it does not own.
- Do not add a fallback for an absent key or an unknown unit. If the chunk does
  not state the unit, the task records the gap and stops.
- Do not implement player movement, collision or the map scene. GAME-006 owns
  the position source; this task only exposes it to script.
- Do not change the eleven call sites to another silent default. Either the
  argument is measured as required, or the optional form is documented with its
  measured behavior.

## Data

- `crates/fiesta-script/src/host.rs` for `EngineCall`, `ScriptHost` and
  `EngineFn`.
- `crates/fiesta-script/src/vm.rs` for `invoke_native`, `TableStore` and
  `write_results`.
- `crates/fiesta-script/src/value.rs` for `Value::Table` and `Table`.
- `crates/fiesta-runtime/src/script_bridge.rs` for `EventHost`, `ScriptWorld`
  and the `CGetCharPos` arm.
- `docs/tasks/game/Done/F4-tutorial.md` for the measured tutorial call path.

## Observable step

A primed tutorial step that asks for the character position reads a table with
the measured fields and values. The trace names the fields and the source
position. With the position source absent, the same step stops with
`MissingWorldState` and no fabricated coordinate.

A second test calls one boolean query the way the chunk calls it and asserts the
measured result type. A third calls `cShowCharWin()` with no argument and gets
the measured required-or-optional behavior.

## Out of scope

- Player spawn, movement and collision (GAME-006).
- Camera position and orientation (GAME-006).
- Quest, item, skill and stat queries (SCRIPT-006).
- Server Lua (SCRIPT-005).
- Any new gameplay state or scene.

## Acceptance

- The host returns a VM-owned table for `cGetCharPos`.
- The table shape and units are measured, not guessed.
- An absent position is a typed error.
- Boolean query types match the measured chunk use.
- The eleven `cShow*` arities are measured and enforced.
- `tools/check_game_layering` and `tools/verify` are green.
