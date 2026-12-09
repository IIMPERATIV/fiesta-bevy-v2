---
id: GAME-008
title: Tutorial handoff and first quest
category: game
status: todo
priority: p3
depends_on: [GAME-007, SHN-001, SCRIPT-001, UI-001]
evidence:
  - crates/fiesta-shn/src/quest.rs
  - crates/fiesta-script
  - crates/fiesta-runtime/src/script_bridge.rs
  - docs/formats/quest.md
  - docs/tasks/game/Done/F4-tutorial.md
  - docs/PLAN.md
acceptance:
  - the tutorial bootstrap runs on map entry with the authored start gate and clock, resumes from OpenNPCDialog and advances to the next authored step
  - one authored quest whose objective is reachable through NPC interaction is accepted, advanced and completed; if the corpus has no such quest, the task records the blocker instead of inventing one
  - the quest state is typed and the transition trace names the quest, objective and reward source
  - a missing quest record, script string, window identifier or reward column is a typed error or a marked fallback
  - the task does not invent quest text, objective counts, XP or item rewards
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# GAME-008 Tutorial handoff and first quest

## Context

F4/S4b closed the tutorial step machine. The tutorial runs `Main(handle)`,
advances through `StepControl` and stops at its first `OpenNPCDialog` because
no NPC or dialog existed in the game layer. `GAME-007` supplies the NPC and
the scripted dialog path.

Gameplay note (user 2026-12-09): the tutorial map is an alternative start
for new characters, but its **server data is not available** in the current
corpus. Until that data exists, `Roumen` is the start map (`GAME-005`) and
the tutorial handoff waits on the missing server-side tutorial data.

The `QuestData` container is parsed by `fiesta-shn::quest`: three shipped
copies, with 2,304 records in the client and server copies and 970 in the
shader copy. The game never had a quest state machine, objective tracker or
reward consumer.

## Scope

- Bootstrap `ScriptRunner` on map entry, prime the tutorial state fields the
  scripts read and drive the tutorial from the map clock.
- Resume the tutorial from `OpenNPCDialog` and advance it through the next
  authored steps.
- Add one quest state path: accept, objective progress, complete and reward.
- Bind the quest state to the authored dialog and script data.
- Trace the tutorial step and quest transitions.

## Data

- `fiesta-shn::quest` and `docs/formats/quest.md` for `QuestData`.
- `fiesta-script` and `fiesta-runtime::script_bridge` for the authored calls.
- `docs/tasks/game/Done/F4-tutorial.md` for the measured tutorial fields and
  the `OpenNPCDialog` behavior.
- `UI-001` for any authored quest or dialog window.

## Rules

- The client owns the tutorial fields that the scripts only read; do not
  change the shipped scripts.
- Do not invent a quest, an objective count, a reward or a quest window.
  A missing authored link is a typed error or a marked fallback.
- Pick the first authored quest whose objective is observable with the
  systems that exist. A combat-gated quest waits for `GAME-009`.
- Quest persistence is `GAME-011`; this task keeps the state in memory.

## Observable step

A fixed headless run enters the map, completes the tutorial dialog step and
accepts one authored quest. The trace names the tutorial step transitions,
the quest record, the objective change and the reward. The run completes the
quest through the authored objective path without a missing-window or
missing-script error.

## Out of scope

- The authored quest window and HUD (`UI-001`).
- Combat objectives and mob kills (`GAME-009`).
- Quest persistence (`GAME-011`).
- Server-side quest rules beyond the locally simulated state.
- Multi-map quest travel.

## Acceptance

- The tutorial resumes from its first dialog wait and advances.
- One authored quest completes through a reachable objective.
- The reward and objective values come from authored data.
- Missing data is loud, not silent.
- The trace proves the tutorial and quest transitions.
- `tools/check_game_layering` and `tools/verify` are green.
