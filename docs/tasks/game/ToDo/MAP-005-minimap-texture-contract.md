---
id: MAP-005
title: Minimap texture contract
category: game
status: todo
priority: p4
depends_on: [MAP-001]
evidence:
  - crates/fiesta-map/src/manifest.rs
  - crates/fiesta-runtime/src/texture.rs
  - docs/tasks/ui/Done/UI-001-world-select-and-hud-audit.md
acceptance:
  - every manifest entry with a minimap key resolves the authored texture from the entry client root; a missing or undecodable texture is a typed error or a marked fallback
  - the four mapreport fixtures resolve Eld.dds, Rou.dds, Urg.dds and Adl.dds and the trace prints the decoded dimensions
  - the map layer exposes a typed minimap path or handle for the later minimap UI; no minimap HUD or world map screen is drawn here
  - no per-map literal exists outside the manifest entry
  - tools/verify is green
---

# MAP-005 Minimap texture contract

## Context

`fiesta_map::manifest::MapEntry` already carries an optional `minimap` path.
`maps/manifest.ini` sets it for the fixtures: `resmenu/minimap/Eld.dds`,
`resmenu/minimap/Rou.dds`, `resmenu/minimap/Urg.dds` and
`resmenu/minimap/Adl.dds`. All four files exist in the COMPACT client.

The old manifest comment calls the key "logged for the later minimap pass".
No game layer reads it. The minimap HUD and the world map are UI work; the
map input contract is not. This task resolves and decodes the authored
texture and exposes it to the later UI without drawing a minimap.

## Scope

- Resolve the `minimap` key from the manifest entry through the same client
  root resolution as the SHMD.
- Decode the authored image through the existing
  `fiesta_runtime::texture::load_image` path (DDS/TGA/BMP/PNG) and expose its
  path, dimensions and decoded handle where the renderer supports it.
- Report every manifest entry: name, minimap path, resolved or missing, and
  decoded dimensions.
- Mark a missing or undecodable minimap as a typed error or a marked
  fallback. Do not substitute a generated image.

## Data

- `fiesta_map::manifest::{MapEntry, MapManifest, resolve_client_path}`.
- `fiesta_runtime::texture::load_image` for the DDS/TGA/BMP/PNG decode.
- The local `maps/manifest.ini` is the input; it is git-ignored and not an
  evidence path.
- `UI-001` inventories the HUD; `UI-022` owns the minimap composition. The
  minimap render is later UI work.

## Rules

- Do not draw a minimap HUD, a world map or markers in this task.
- Do not add a per-map literal. The path comes from the manifest entry.
- Do not guess a client root. Use the entry root and the established
  resolution order.
- Do not repair a missing or undecodable file. Keep it visible as a typed
  error or a marked fallback.
- `game/` composes the image layer; it does not decode DDS blocks itself.

## Observable step

A fixed report walks the manifest entries and prints the map name, the
authored minimap path, the resolved absolute path and the decoded dimensions.
Eld, Rou, Urg and Adl resolve their `.dds` files. A missing entry is a typed
error. No minimap window is opened.

## Out of scope

- The minimap HUD, world map, markers, zoom and player arrow. `UI-022` owns
  the minimap composition; `UI-001` holds the inventory.
- Map loading screens. `UI-003` owns them.
- A new manifest format or a new image decoder.
- Any map scene, collision or audio work.

## Acceptance

- Every manifest entry with a minimap key is resolved or fails typed.
- The four fixtures decode their authored `.dds` files.
- The map layer exposes the typed minimap data for the later UI.
- No minimap HUD is drawn and no path is hardcoded per map.
- `tools/verify` is green.
