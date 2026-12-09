---
id: SCRIPT-004
title: Script request consumers
category: game
status: todo
priority: p2
depends_on: [SCRIPT-001, GAME-006]
evidence:
  - crates/fiesta-runtime/src/script_bridge.rs
  - crates/fiesta-script/src/host.rs
  - docs/tasks/game/Done/F4-script-state.md
  - docs/tasks/game/ToDo/GAME-006-player-on-the-map.md
  - docs/tasks/game/ToDo/GAME-007-npc-placement-and-dialog.md
  - docs/tasks/game/ToDo/GAME-009-combat-and-xp.md
  - docs/tasks/game/ToDo/GAME-011-offline-world-loop.md
acceptance:
  - every EngineFn that apply_engine_call queues has exactly one named consumer, or an explicit unconsumed report with a stable reason
  - ScriptRequests is drained by its consumers and PlayerMotion is consumed and cleared; a queued call is never silently dropped
  - cMoveMainChar reaches the player path, and the tutorial's cLoadChar/cDeleteChar/cActChar path has a named owner
  - cScriptMsg keeps its existing consumer at game/src/menu/message.rs::drain_script
  - a test proves a synthetic queued call reaches its consumer and an unclaimed call is visible in the report
  - no new fallback, stub or silent no-op is added
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# SCRIPT-004 Script request consumers

## Context

`apply_engine_call` has two request paths:

- `cMoveMainChar` writes `PlayerMotion.move_to`.
- `cLoadChar`, `cDeleteChar`, `cActChar`, `cActSkill`, `cLoadEffect`,
  `cAIScriptSet`, `cStaticDamage_smo`, `cAckMainStep` and `cExecCheck` push the
  original `EngineCall` into `ScriptRequests.calls`.

Neither resource has a reader in `crates/fiesta-runtime` or `game/`. SCRIPT-001
proved that the calls are stored, not dropped, but a queue that is never drained
is not a consumer. It also hides the ownership question: which task turns
`cActSkill` into an animation, and which task turns `cAckMainStep` into a
tutorial transition?

## Scope

- Define the request consumer contract: one owner per queued `EngineFn`, or an
  explicit unconsumed report.
- Drain `ScriptRequests` in the owning systems instead of appending forever.
- Consume `PlayerMotion.move_to` and clear it after the player path reads it.
- Keep the existing `cScriptMsg` consumer untouched.

Named owners:

| Call | Owner |
|---|---|
| `cMoveMainChar` | GAME-006 player path |
| `cLoadChar`, `cDeleteChar`, `cActChar` | GAME-007 actor path |
| `cActSkill`, `cLoadEffect`, `cStaticDamage_smo` | GAME-009 combat path |
| `cAckMainStep` | GAME-008 tutorial transition |
| `cAIScriptSet`, `cExecCheck` | GAME-011 server/AI path |

This task defines and proves the contract. A consumer system may be absent only
if the task reports that call as unconsumed with its owner; a consumer may not
pretend to handle a call it does not implement.

## Rules

- Do not drop a queued call because its consumer does not exist. Report it with
  the call name and the owning task.
- Do not add a catch-all arm that turns an unknown request into no-op.
- Do not implement NPC dialog, combat or server AI here. The named tasks own the
  behavior; this task owns the queue and the report.
- `cScriptMsg` stays on `WindowState.messages` and
  `game/src/menu/message.rs::drain_script`; it is the one live consumer and must
  not regress.
- A request carries the original arguments. A consumer that needs typed
  arguments validates them; it does not re-read the script string.

## Data

- `crates/fiesta-runtime/src/script_bridge.rs` for `ScriptRequests`,
  `PlayerMotion`, `apply_engine_call` and the request arms.
- `crates/fiesta-script/src/host.rs` for the queued `EngineFn` variants.
- `docs/tasks/game/Done/F4-script-state.md` for the original request
  classification.
- GAME-006, GAME-007, GAME-008, GAME-009 and GAME-011 for the consumer systems.

## Observable step

A headless run emits one `cMoveMainChar` and one queued request. The trace shows
the player target reaching the player path and the queued request reaching its
named consumer. A second run with no consumer for one call reports the call name
and owner instead of dropping it. The `cScriptMsg` path still reaches the UI-011
queue.

## Out of scope

- The player movement implementation (GAME-006).
- NPC dialog and actor placement (GAME-007).
- Combat, skills and damage (GAME-009).
- Server AI rules (GAME-011).
- The visible HUD and message window (UI-001, UI-011).

## Acceptance

- Every queued call has a named owner or an explicit unconsumed report.
- `ScriptRequests` and `PlayerMotion` are drained.
- The existing message consumer still works.
- A test proves both the consumed and the unclaimed case.
- No fallback, stub or silent no-op is added.
- `tools/check_game_layering` and `tools/verify` are green.
