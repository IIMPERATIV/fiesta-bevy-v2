---
id: SCRIPT-005
title: Lua 5.1 server AI runner
category: game
status: todo
priority: p3
depends_on: [SCRIPT-001, GAME-011]
evidence:
  - crates/fiesta-server/src/ai.rs
  - crates/fiesta-server/src/lib.rs
  - crates/fiesta-script/src/chunk.rs
  - docs/research/lua-api.md
  - docs/tasks/game/ToDo/GAME-011-offline-world-loop.md
acceptance:
  - a Lua 5.1 chunk reader accepts the shipped .luac twins (version 0x51) and rejects Lua 5.2 chunks with a typed error
  - one compiled AI script executes one measured entry point against a typed AiHost; every emitted call is one of the measured AiFn names or a typed UnknownHostCall
  - the 30-name surface, the measured opcode set and the argument/return shapes are recorded from the corpus, not guessed
  - server world state for mobs, NPCs, targets, aggro and abstates is typed; a missing object is a typed error, never a zero handle
  - the client VM stays Lua 5.2.2 and unchanged; no server call runs in the client bridge
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# SCRIPT-005 Lua 5.1 server AI runner

## Context

`crates/fiesta-server/src/ai.rs` measures **30 distinct `c*` names** in the plain
AI `.lua` files under `9Data/Shine/AIScript`. The module strips comments and
strings, records `AiFn`, keeps unknown names visible and never executes a script.
There is no `AiHost`, no server VM, no world state and no runner.

The client VM is Lua 5.2.2. The server `.luac` twins are Lua 5.1 (`0x51`), and
`parse_chunk` rejects them with `BadVersion(0x51)`. The plain `.lua` files are
source text; the workspace has no Lua source compiler. The executable path is
therefore the 5.1 compiled twin, with the plain `.lua` as the readable reference.

This task is the server rules prerequisite for GAME-011. It is out of scope for
the client slices GAME-006 through GAME-010.

## Scope

- Add a Lua 5.1 chunk reader for the server twins.
- Add a typed server `AiHost` for the measured 30 names.
- Add typed server world state: object handles, object types, HP, target lists,
  aggro, abstates, regen groups and magic fields.
- Run one compiled AI script's entry point and trace every emitted call.

## Rules

- Do not run server code through the client `EngineFn` bridge. The two surfaces
  are separate; only `cAIScriptSet` is shared by name, and it keeps separate
  semantics.
- Do not invent a mob, NPC, spawn, timer, abstate or aggro rule. Missing corpus
  data is a typed error or a recorded blocker.
- Do not guess argument order or return shape from the names. Measure the
  compiled chunk and the plain source.
- `cExecCheck`, `cSetServantFlag` and `cStaticDamage_smo` are attributed to the
  server by `docs/research/lua-api.md` but are not in the measured 30-name plain
  set. Measure them before adding them to `AiFn`.
- Do not change the client VM, the client chunk reader or the client host.

## Data

- `crates/fiesta-server/src/ai.rs` for `AiFn`, `AiScript`, `parse_ai_script` and
  `load_ai_scripts`.
- `crates/fiesta-script/src/chunk.rs` for the 5.2 header, opcode table and
  `ScriptError::BadVersion`.
- `docs/research/lua-api.md` for the server notes and the 30-name attribution.
- GAME-011 for the offline spawn, respawn and persistence loop.

## Observable step

A headless server test loads one shipped `.luac` twin, runs one measured entry
point against the typed `AiHost`, and prints the call trace. The trace names only
measured `AiFn` calls and their typed arguments. A 5.2 chunk is rejected with a
typed version error, and a missing object handle stops with a typed error.

The 30-name inventory, the 5.1 opcode histogram and the argument/return shapes
are recorded from the corpus in the task evidence or a generated report.

## Out of scope

- Client script execution and the client tutorial (SCRIPT-001..004).
- The offline world loop, persistence and GAME-011 spawn rules.
- Network, login server or external services.
- Client HUD, combat animation and item systems.

## Acceptance

- The 5.1 reader accepts the twins and rejects 5.2.
- One compiled script executes against the typed host.
- The measured server surface and argument shapes are recorded.
- Missing server state is a typed error.
- The client VM and client bridge are unchanged.
- `tools/check_game_layering` and `tools/verify` are green.
