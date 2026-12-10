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

- `game/` composes the menu and one authored map scene. The map path is
  `--map NAME` and does not depend on the account flow.
- The account screen runs on the shared runtime.
- Map: `crates/fiesta-map` parses SHMD, INI, HTD and SHBD. `MAP-001` measured
  `tools/mapreport` exit 0 for `eld`, `rou`, `urg` and `adl`, and classified
  every input. `GAME-005` now composes one manifest map through the runtime;
  `--map rou` renders the authored terrain, 1580 props, sky, water, fog and map
  animations. `GAME-006` adds the player and collision. `MAP-002` covers 16
  SHMD lines, 15 INI keys and 26 INI line gaps; `MAP-006` adds the generic
  runtime consumer for the two authored directional-light colours; `MAP-003`
  adds room/portal culling (`EldPriDn01/boss.nif` is the room fixture), `MAP-004`
  the map-link contract and `MAP-005` the minimap texture contract.
- SHN: `crates/fiesta-shn` parses every SHN in the corpus, including the quest
  container variant. `SHN-001` measured 253 client tables / 2,546 columns
  (99 fully consumed, 9 partially consumed) and 218 server tables / 1,947
  columns with no server consumer. `SHN-002` to `SHN-006` add the missing
  placement, NPC/dialog, item, skill and server-rule links; `GAME-007` to
  `GAME-011` remain the gameplay consumers. The client `QuestData` has 970
  records, not 2,304; `GAME-008` must use the measured client count.
- Script: `crates/fiesta-script` implements a typed Lua 5.2.2 VM for the seven
  shipped `.script` chunks. `SCRIPT-001` classified all 98 measured client
  `c*` names: 62 implemented actions, 10 request-only, 16 answered queries and
  10 `MissingWorldState`, with 0 stubs. `WindowState` carries typed window and
  menu IDs. The tutorial step machine is implemented; the game-side bootstrap
  is gone. Server AI `.lua` files use Lua 5.1 and 30 distinct `c*` functions,
  but are read-only; `SCRIPT-002` to `SCRIPT-006` close the host, world,
  request and 5.1-runner gaps.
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
  gray window removed; the `ScenePlan` split closed as `NIF-P9.9`.
- `GAME-005` map scene composition (Done). First visible slice: one authored
  manifest map through `fiesta-map` and the shared runtime.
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
- `GAME-014` map-scene shader content and post-process integration (ToDo).
  Terrain, glass, toon/outline, fog and the `SHADER-008` preset in the
  `GAME-005` map scene.
- `MAP-001` map runtime audit (Done).
- `MAP-002` SHMD and INI input line coverage (ToDo).
- `MAP-003` room and portal culling (ToDo).
- `MAP-004` map link data contract (ToDo).
- `MAP-005` minimap texture contract (ToDo).
- `MAP-006` SHMD directional light consumer (ToDo). Generic runtime plan for
  the authored `DirectionLightAmbient`/`DirectionLightDiffuse` colours;
  replaces the marked `GAME-005` diagnostic sun.
- `SHN-001` runtime consumer audit (Done).
- `SHN-002` authored placement areas and waypoints (ToDo).
- `SHN-003` NPC, mob view and dialog data (ToDo).
- `SHN-004` item and equipment data (ToDo).
- `SHN-005` skill and combat data (ToDo).
- `SHN-006` server drop, reward and regen rules (ToDo).
- `SCRIPT-001` host API audit (Done).
- `SCRIPT-002` host protocol and table-returning `cGetCharPos` (ToDo).
- `SCRIPT-003` `ScriptWorld` snapshot completeness (ToDo).
- `SCRIPT-004` script request consumers (ToDo).
- `SCRIPT-005` Lua 5.1 server AI runner (ToDo).
- `SCRIPT-006` remaining query sources (ToDo).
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

The three audits are closed. `GAME-005` is closed; `GAME-006` is the next
prerequisite for the playable loop; `MAP-002` and `SHN-002` to `SHN-006` feed
the data consumers before `GAME-006` to `GAME-011` use them. `SCRIPT-002` to
`SCRIPT-006` close the script side as the world state appears. UI, audio and
character-screen work stays with `UI-001`, `UI-005`, `UI-006`, `UI-007` and
`AUDIO-004`.

## Open

- `GAME-014` map-scene shader content: terrain, glass, toon/outline, fog and
  the post-process preset.
- `GAME-006` player, authored map camera where present, and SHBD/collision
  integration.
- `GAME-007` NPC placement and dialog; `GAME-008` tutorial handoff and quests.
- `GAME-009` combat and XP; `GAME-010` items and inventory.
- `GAME-011` server spawn rules and the offline save loop.
- Character viewer and attachments (`UI-005`, `UI-006`, `UI-007`).
- In-world HUD and character screens (`UI-001`).
- `MAP-002` SHMD/INI line coverage; `MAP-006` directional-light consumer;
  `MAP-003` room/portal culling; `MAP-004`
  map links; `MAP-005` minimap texture.
- `SHN-002` placement/waypoints; `SHN-003` NPC/dialog data; `SHN-004` items;
  `SHN-005` skills; `SHN-006` server drop/reward/regen links.
- `SCRIPT-002` host protocol and `cGetCharPos`; `SCRIPT-003` world snapshot;
  `SCRIPT-004` request consumers; `SCRIPT-005` Lua 5.1 server runner;
  `SCRIPT-006` remaining query sources.
- Map audio and ambience (`AUDIO-004`).
- Click-to-move and interiors.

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
