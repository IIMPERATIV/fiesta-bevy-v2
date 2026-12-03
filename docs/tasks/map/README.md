# Map category

## Current state

- `crates/fiesta-map` parses SHMD, INI and SHBD.
- `tools/mapreport` checks four maps.
- Map rendering, terrain, player movement and map audio were removed with the
  game-crate reset and are not rebuilt yet.
- Map NIF scenes load through the shared scene runtime, but the map layer that
  places them does not exist in `game/`.

## Open

- Map scene rendering and terrain.
- Terrain or height-field collision from SHBD.
- Room and portal culling for map scenes.
- Map audio and ambience.
- Spawn points, NPC placement and map links.

## Rules

- Map data is authored. No baked or calibrated map constants.
- The map layer composes the runtime. It does not read NIF or SHN blocks.
