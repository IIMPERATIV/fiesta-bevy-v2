# Game category

## Current state

- `game/` is menu-only after the 2026-12-03 reset.
- The account screen runs on the shared runtime.
- Map rendering, player movement, character viewer, script and tutorial
  integration and map audio are not rebuilt.

## Open

- Map scene and player.
- Character viewer and attachments.
- Combat, items, quests, NPCs and progression.
- The playable offline loop.

## Rules

- `game/` never reads NIF or SHN blocks. `tools/check_game_layering` enforces
  this.
- Every gameplay value is authored or a marked fallback.
- A slice is one observable gameplay step, not a subsystem sketch.
