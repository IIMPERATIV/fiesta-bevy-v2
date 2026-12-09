---
id: SCRIPT-006
title: Remaining query sources
category: game
status: todo
priority: p3
depends_on: [SCRIPT-001, GAME-008, GAME-009, GAME-010]
evidence:
  - crates/fiesta-runtime/src/script_bridge.rs
  - crates/fiesta-script/src/host.rs
  - docs/research/lua-api.md
  - docs/tasks/game/ToDo/GAME-008-tutorial-handoff-and-first-quest.md
  - docs/tasks/game/ToDo/GAME-009-combat-and-xp.md
  - docs/tasks/game/ToDo/GAME-010-items-and-inventory.md
  - docs/tasks/game/Done/SHN-001-runtime-consumer-audit.md
acceptance:
  - cIsBuyStone, cIsEndWar, cIsEquipItem, cIsHaveItem, cIsLearnSkill, cIsSelectSkill, cGetQuestStatus and cGetRemainStatPoint each have a typed source or an explicit out-of-scope decision naming the task that owns it
  - cIsRegistSkill is resolved by SCRIPT-003 or explicitly documented as out of scope
  - a query whose source is absent returns MissingWorldState; it never answers 0 or false
  - the sources come from the gameplay state owned by GAME-008, GAME-009 and GAME-010; this task adds no quest, item, skill or stat system
  - a test per answered query proves the authored or typed source reaches the value
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# SCRIPT-006 Remaining query sources

## Context

SCRIPT-001 leaves ten queries at `MissingWorldState`. `cGetCharPos` is
SCRIPT-002 and `cIsRegistSkill` is a bridge-local mirror owned by SCRIPT-003.
The remaining eight ask for gameplay state that does not exist in the client
port yet:

| Query | State it asks for | Owner |
|---|---|---|
| `cGetQuestStatus` | quest status | GAME-008 |
| `cGetRemainStatPoint` | unspent stat points | GAME-009 |
| `cIsBuyStone` | stone-shop purchase state | GAME-010 |
| `cIsEndWar` | war end state | GAME-009 |
| `cIsEquipItem` | equipped item | GAME-010 |
| `cIsHaveItem` | inventory item | GAME-010 |
| `cIsLearnSkill` | learned skill | GAME-009 |
| `cIsSelectSkill` | selected skill | GAME-009 |

The bridge must not guess a `true`/`false` for a query whose state is not
implemented. The current `MissingWorldState` is correct; this task turns each
query into either a typed source or an explicit out-of-scope record.

## Scope

- Map each of the eight queries to the typed gameplay state owned by GAME-008,
  GAME-009 or GAME-010.
- Add the snapshot field and the `answer_query` arm for each source that exists.
- Record an out-of-scope decision with the owning task for each source that does
  not exist, so the query list is closed rather than forgotten.
- Keep `MissingWorldState` for the absent case.

This is a query-mapping task. It consumes gameplay state; it does not build the
quest, item, skill or stat system.

## Rules

- Do not answer a query from an invented zero, an empty string or a guessed
  enum. An absent source stays `MissingWorldState`.
- Do not duplicate GAME-008, GAME-009 or GAME-010. If a state type is missing,
  write the dependency in the task and stop.
- Do not add a scene-specific branch to `answer_query`. The arm reads a typed
  snapshot field.
- Do not change the measured argument or return shape of a query. Measure it
  from the chunk first.

## Data

- `crates/fiesta-runtime/src/script_bridge.rs` for `ScriptWorld`, `from_state`
  and `answer_query`.
- `crates/fiesta-script/src/host.rs` for the eight `EngineFn` names.
- `docs/research/lua-api.md` for the measured name list.
- GAME-008 for quest state, GAME-009 for combat/skill/stat state, GAME-010 for
  item/inventory state.
- SHN-001 for the authored table and column sources those tasks consume.

## Observable step

A headless run with the authored quest, skill and inventory fixtures answers
each implemented query with the live value and traces the field it came from.
A run without one source stops that query with `MissingWorldState` and names the
owning task. No query in the eight returns a silent zero.

## Out of scope

- Quest acceptance, objectives and rewards (GAME-008).
- Combat, XP, skills and stat points (GAME-009).
- Items, inventory and equipment (GAME-010).
- `cGetCharPos` (SCRIPT-002).
- `cIsRegistSkill` (SCRIPT-003).
- Server AI (SCRIPT-005).

## Acceptance

- Each of the eight queries has a typed source or a recorded out-of-scope owner.
- Absent sources are typed errors.
- The gameplay tasks own the state; this task only maps it.
- A test proves each answered query and each typed error.
- `tools/check_game_layering` and `tools/verify` are green.
