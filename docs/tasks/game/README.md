# Game category

Map, SHN data, script and gameplay share this category. They are sub-areas,
not separate folders.

## Sub-areas

- Map: SHMD, INI, SHBD, terrain, collision, rooms and portals, map audio and
  spawns.
- SHN: data tables and their runtime consumers.
- Script: Lua VM, host API, tutorial and world hooks.
- Gameplay: player, character, combat, items, quests, NPCs and progression.

## Current state

- `game/` is menu-only after the 2026-12-03 reset.
- The account screen runs on the shared runtime.
- Map: `crates/fiesta-map` parses SHMD, INI and SHBD. `tools/mapreport` checks
  four maps. Map rendering, terrain, player movement and map audio were
  removed with the reset and are not rebuilt. Map NIF scenes load through the
  shared scene runtime, but the map layer that places them does not exist in
  `game/`.
- SHN: `crates/fiesta-shn` parses every SHN in the corpus, including the quest
  container variant. `crates/fiesta-server` and the SHN value types exist.
  The parser is not a gameplay consumer; which table drives which system is
  not tracked in one place.
- Script: `crates/fiesta-script` implements a typed Lua 5.2.2 VM for the seven
  shipped `.script` chunks. The host maps 98 measured `c*` names to typed
  engine calls. `WindowState` carries typed window and menu IDs. The tutorial
  step machine runs on the first map tick. Server AI `.lua` files use Lua 5.1
  and 30 distinct `c*` functions.
- Gameplay: map rendering, player movement, character viewer, script and
  tutorial integration and map audio are not rebuilt.
- Window shell: F11 toggles the primary window between windowed and
  borderless fullscreen on the current monitor. The window backend restores
  the windowed size and position; an explicit resolution write in the same
  frame was measured to crash Bevy 0.20.1 (see `Done/GAME-002`).
- Startup: the splash exists, but the account build still runs synchronously
  and can block the first frames. `GAME-004` owns the startup state and async
  scene build; `AUDIO-007` gates the BGM on the scene-ready event.

## Tasks

- `GAME-002` F11 fullscreen toggle (Done). Window shell, not gameplay.
- `GAME-003` install root and local settings (ToDo). App shell, after UI-009.
- `GAME-004` startup loading state and async scene build (ToDo). App shell;
  fixes the gray startup window.
- `GAME-001` gameplay rebuild audit (ToDo).
- `MAP-001` map runtime audit (ToDo).
- `SHN-001` runtime consumer audit (ToDo).
- `SCRIPT-001` host API audit (ToDo).
- `F4-script-bridge`, `F4-script-state` and `F4-tutorial` (Done).

## Open

- Map scene and player.
- Character viewer and attachments.
- Combat, items, quests, NPCs and progression.
- The playable offline loop.
- Map rendering and terrain.
- Terrain or height-field collision from SHBD.
- Room and portal culling for map scenes.
- Map audio and ambience.
- Spawn points, NPC placement and map links.
- SHN per-table consumer audit, quest/item/NPC/skill/drop/spawn tables and
  typed links.
- Full script host API, world hooks, the Lua 5.1 server path and a script
  runner.

## Rules

- `game/` never reads NIF or SHN blocks. `tools/check_game_layering` enforces
  this.
- Every gameplay value is authored or a marked fallback.
- A slice is one observable gameplay step, not a subsystem sketch.
- Map data is authored. No baked or calibrated map constants.
- The map layer composes the runtime. It does not read NIF or SHN blocks.
- SHN client and server tables with the same name stay separate.
- A SHN column without a consumer is documented, not ignored.
- The SHN inventory is generated with `shndump --inventory`, never guessed.
- Unknown script host calls are typed errors, never no-ops.
- The script crate has no Bevy dependency.
- Websearch may be used for Rust, Bevy and algorithm references, not as
  evidence for Fiesta rules. Cite the URL; never copy game code or assets.
- Missing script arguments are errors, never zero or true defaults.
