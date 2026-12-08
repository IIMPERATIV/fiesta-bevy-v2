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
  step machine is implemented; it ran on the first map tick before the reset,
  and the game-side bootstrap is gone. Server AI `.lua` files use Lua 5.1 and
  30 distinct `c*` functions.
- Gameplay: `GAME-001` lists every lost system and writes the rebuild order
  as `GAME-005` through `GAME-011`. The first playable slice is `GAME-006`:
  the player stands and moves on the `GAME-005` map scene with the authored
  map camera where present and SHBD collision. No gameplay slice is
  implemented yet.
- Window shell: F11 toggles the primary window between windowed and
  borderless fullscreen on the current monitor. `DisplaySettings` in
  `game/src/window_shell.rs` is the typed API for the current windowed
  resolution, mode and monitor list; it queues one display action per frame,
  restores the saved windowed resolution and position on exit and returns typed
  errors for invalid or unavailable resolutions. F11 and the future options UI
  use the same path; the GAME-002 same-frame crash is documented in
  `Done/GAME-002`.
- Startup: the window stays hidden until the splash frame is ready, the
  account NIFs are parsed off the main thread, and panels build one per frame.
  `AccountReady` is emitted at the reveal. `GAME-004` is closed; the former
  ~680 ms main-thread background stage is gone since `NIF-P9.9` split it into
  worker-thread `scene::prepare` and a 2 ms main-thread `scene::apply`.
  `AUDIO-007` consumes `AccountReady`.
- Install root: `--client`, then `FIESTA_CLIENT`, then the stored active
  profile. The profile lives outside the repository
  (`%APPDATA%\fiesta-in-rust\settings.toml` on Windows); the first run with an
  explicit root writes it. Invalid roots name every missing required path and
  fail without a guessed fallback.

## Tasks

- `GAME-001` gameplay rebuild audit (Done). The order is below.
- `GAME-002` F11 fullscreen toggle (Done). Window shell, not gameplay.
- `GAME-003` install root and local settings (Done). App shell, after UI-009.
- `GAME-004` startup loading state and async scene build (Done). App shell;
  gray window removed and the bounded 683 ms stage documented.
- `GAME-005` map scene composition (ToDo). First visible slice, after `MAP-001`.
- `GAME-006` player on the map (ToDo). First playable slice.
- `GAME-007` NPC placement and scripted dialog (ToDo).
- `GAME-008` tutorial handoff and first quest (ToDo).
- `GAME-009` combat and XP (ToDo).
- `GAME-010` items and inventory (ToDo).
- `GAME-011` offline world loop and persistence (ToDo).
- `GAME-012` display-settings API (Done). Fullscreen and resolution for
  `UI-012`.
- `GAME-013` world and item interaction cursors (ToDo). Atk/Npc/Quest/
  Collect/Mining and the item-operation cursors, plus `ItemCursor.nif` at the
  pointer. Consumes `UI-021`.
- `MAP-001` map runtime audit (ToDo).
- `SHN-001` runtime consumer audit (ToDo).
- `SCRIPT-001` host API audit (ToDo).
- `F4-script-bridge`, `F4-script-state` and `F4-tutorial` (Done).

## Gameplay rebuild order

1. `GAME-005` composes one authored map scene.
2. `GAME-006` is the first playable slice: player, authored map camera where
   present, and SHBD collision on the `GAME-005` scene. It does not wait for
   the character screens, map audio or the HUD.
3. `GAME-007` places authored NPCs and opens the scripted dialog.
4. `GAME-008` resumes the tutorial from its first dialog wait and completes
   one authored quest.
5. `GAME-009` adds target, damage, death, XP and the first level-up.
6. `GAME-010` adds a drop, pickup, inventory slot and one equipped stat.
7. `GAME-011` closes the local loop: authored spawn/regen rules, character
   save and relaunch.

The audits `MAP-001`, `SHN-001` and `SCRIPT-001` are prerequisites for the
task that consumes their table or call inventory. `GAME-004` is closed;
`MAP-001` is the remaining prerequisite for `GAME-005`. UI, audio and
character-screen work stays with `UI-001`, `UI-005`, `UI-006`, `UI-007` and
`AUDIO-004`.

## Open

- `GAME-005` map rendering, terrain, props and authored map settings.
- `GAME-006` player, authored map camera where present, and SHBD/collision
  integration.
- `GAME-007` NPC placement and dialog; `GAME-008` tutorial handoff and quests.
- `GAME-009` combat and XP; `GAME-010` items and inventory.
- `GAME-011` server spawn rules and the offline save loop.
- Character viewer and attachments (`UI-005`, `UI-006`, `UI-007`).
- In-world HUD and character screens (`UI-001`).
- Room and portal culling for map scenes, click-to-move and interiors.
- Map audio and ambience (`AUDIO-004`).
- Spawn points, NPC placement and map links; the link data exists, the
  runtime consumer does not.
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
