---
id: GAME-011
title: Offline world loop and persistence
category: game
status: todo
priority: p3
depends_on: [GAME-008, GAME-009, GAME-010, SHN-001]
evidence:
  - crates/fiesta-server
  - crates/fiesta-shn
  - crates/fiesta-links/src/settings.rs
  - crates/fiesta-links/src/map.rs
  - docs/PLAN.md
  - docs/formats/shn.md
  - docs/tasks/game/Done/GAME-003-install-root-and-settings.md
acceptance:
  - mob spawn and respawn use the authored server source named by SHN-001; no timer, count or respawn point is invented
  - a character store saves the map, position, level, XP, inventory, equipment and quest state outside the repository
  - a relaunch loads the save and resumes the same observable state; a missing or corrupt save is a typed error, not a silent new character
  - one killed mob respawns under the authored rule during the same offline session
  - the loop is local only: no network, no login server and no external service
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# GAME-011 Offline world loop and persistence

## Context

The project target is a complete offline RPG, but the game has no character
store and no save/load. `fiesta-links::settings` stores the install root, not
a character. Server rules were never built: `fiesta-server` reads the AI
scripts as data, and the server SHN tables parse, but no spawn, respawn,

Gameplay note (user 2026-12-09): in the original, logging out stores the
character's last position and logging back in (after character select) spawns
there. A newly created character starts in **Roumen**. The save/load contract
therefore includes at least: character id, class/appearance and the last
world position.
drop or quest rule runs locally.

This task closes the first offline loop. It is the last slice in the
`GAME-001` chain.

## Scope

- Add the local character store and a save file outside the repository.
- Save and load map, position, level, XP, inventory, equipment and quest
  state.
- Run authored mob spawn and respawn rules from the server data that
  `SHN-001` names.
- Prove the loop: start, play, save, quit, relaunch, resume.
- Keep the loop local and deterministic for the test.

## Data

- `fiesta-server` for the AI data surface and the server-rule layer.
- `fiesta-shn` server tables; `SHN-001` names the spawn/regen source.
- `fiesta-links::settings` for the settings location convention; the
  character save is a separate file.
- `fiesta-links::map` for `MapInfo`, `TownPortal` and `MapLinkPoint`.
- `GAME-003` for the install-root and settings pattern.

## Rules

- Do not invent a respawn timer, a spawn count or a spawn point. Use the
  authored server data; if the unit is open, carry it as a marked fallback
  and record the blocker.
- Do not put the save inside the repository or the client installation.
- Do not add a network path, a login server or a remote account.
- Do not invent economy, vendors or a full server AI. They are later slices.
- A corrupt save is a typed error with a recovery path, not a silent reset.

## Observable step

A fixed headless run starts a character on the authored map, kills one mob,
picks up one item, saves and exits. A second run loads the save and restores
the map, position, level, XP, inventory and quest state. During the first run
the killed mob respawns under the authored server rule. The trace names the
save path, every restored field and the respawn source.

## Out of scope

- Multi-map travel through portals and map links.
- Vendors, economy and a full server AI execution path.
- Character select, create and the account-to-world UI flow (`UI-005`,
  `UI-006`); a documented development entry is allowed until they land.
- Network play, parties, PvP and instances.
- The HUD and quest window (`UI-001`).

## Acceptance

- The character store and save file work outside the repository.
- Relaunch restores the same observable state.
- A missing or corrupt save is a typed error.
- One authored respawn rule runs.
- The loop is local only and deterministic for the test.
- `tools/check_game_layering` and `tools/verify` are green.
