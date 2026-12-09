---
id: SCRIPT-003
title: ScriptWorld snapshot completeness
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
acceptance:
  - ScriptWorld::from_state fills cur_time_ms, main_char_handle, class, char_mode, moving and attacking from live resources; no field is left at a default when a source exists
  - the bridge has one typed path for a window opened outside the script, and a window opened by GAME-007 is visible to cGetWin and cGetShowWin without a script call
  - WindowState.regist_skill is mirrored into ScriptWorld and cIsRegistSkill answers from it, or the query stays MissingWorldState with the reason recorded
  - a field whose source does not exist produces MissingWorldState; it never answers 0 or false
  - a test builds the snapshot from live resources and proves each populated field and each typed error
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# SCRIPT-003 ScriptWorld snapshot completeness

## Context

SCRIPT-001 found that `ScriptWorld` has the fields for sixteen queries, but
`ScriptWorld::from_state(window, camera)` only copies the window, camera, input,
tutorial, text-effect and servant values. It sets `cur_time_ms`,
`main_char_handle`, `class`, `char_mode`, `moving` and `attacking` to zero/false.
`ScriptWorld` has no `regist_skill` field at all.

`ScriptRunner::set_world` is the only way to change the snapshot. No system in
`game/` calls it today; the tutorial tests set the fields by hand. A script that
runs on the current snapshot reads zero time, handle zero, class zero, mode zero
and "not moving/attacking" regardless of the actual game state.

The same snapshot also has no path for a window the script did not open. The
NPC dialog is opened by the client's interaction path, not by a `cOpen*` call;
GAME-007 owns that interaction. `cCloseNPCDialog` exists, but `cGetWin` and
`cGetShowWin` can only see a dialog that something put into `WindowState.open`.

## Scope

- Populate all existing `ScriptWorld` fields from the live resources that own
  them.
- Add the missing `regist_skill` mirror and decide `cIsRegistSkill` from it.
- Define one typed bridge path for a window opened outside the script. The
  window identifier stays `WindowId`; no string is parsed at runtime.
- Keep `MissingWorldState` for a source that is genuinely absent.

## Rules

- Do not invent a default for an absent source. Time, handle, class, mode,
  movement and attack state are either measured from the owner or typed errors.
- Do not make `from_state` read Bevy resources directly. It stays a pure
  snapshot constructor; the system that builds it owns the resource reads.
- Do not add a second window state. `WindowState.open` remains the single set.
- Do not place an NPC or build a dialog window. GAME-007 owns the interaction
  and the window; this task provides the snapshot rule it uses.
- Do not change the authored blink or camera fallbacks.

## Data

- `crates/fiesta-runtime/src/script_bridge.rs` for `ScriptWorld`,
  `from_state`, `WindowState`, `CameraControl` and `ScriptRunner::set_world`.
- `crates/fiesta-script/src/host.rs` for the `cGet*`/`cIs*` names.
- `docs/tasks/game/Done/F4-script-state.md` for the original state binding and
  the `ScriptWindow` consumer.
- `docs/tasks/game/ToDo/GAME-006-player-on-the-map.md` for the player position,
  movement and attack sources.
- `docs/tasks/game/ToDo/GAME-007-npc-placement-and-dialog.md` for the NPC
  dialog open path.

## Observable step

A headless run enters the map, moves the player and opens the authored NPC
dialog. The script snapshot reports the live time, main-character handle, class,
mode, moving and attacking values and the open dialog. A second run with one
source removed stops that query with `MissingWorldState`; it does not answer
zero. The trace names every field and its source.

## Out of scope

- Player movement, collision and camera (GAME-006).
- NPC placement and dialog interaction (GAME-007).
- Quest, item, skill and stat queries (SCRIPT-006).
- The visible HUD and dialog window (UI-001).
- Server Lua (SCRIPT-005).

## Acceptance

- Every query field that has a source is populated from it.
- `regist_skill` and `cIsRegistSkill` are consistent.
- An externally opened window reaches the snapshot through a typed path.
- An absent source is a typed error, never a silent default.
- A test proves each populated field and each error.
- `tools/check_game_layering` and `tools/verify` are green.
