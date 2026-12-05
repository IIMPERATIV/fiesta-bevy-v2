---
id: GAME-003
title: Install root and local settings
category: game
status: todo
priority: p3
depends_on: [PROJECT-002, UI-009]
evidence:
  - game/src/main.rs
  - game/src/menu/mod.rs
  - crates/fiesta-links/src/root.rs
  - docs/formats/map.md
acceptance:
  - first run accepts an install root, validates the required files for the active profile and reports missing paths by name
  - the chosen root is stored in a local settings file outside the repository
  - CLI --client and FIESTA_CLIENT still override the stored profile
  - an invalid path fails with a clear error; no silent fallback to a guessed installation
  - unit tests cover settings parsing, path precedence and validation with temporary roots
  - cargo run -p taskboard -- --check and tools/verify are green
---

# GAME-003 Install root and local settings

## Context

The end user must select their own Fiesta installation. The current build
already accepts `--client` and `FIESTA_CLIENT`, and `ClientRoots` holds an
ordered list, but there is no persistent local profile and no validation.

This task is the app-shell side of PROJECT-002. It does not build a profile
switcher; it makes one profile usable and persistent.

## Scope

- Implement the local settings file defined by PROJECT-002. Keep it outside the
  repository:
  - Windows: `%APPDATA%`
  - macOS/Linux: the platform config directory
- Store at least the active profile id, label, ordered roots, locale and schema
  version.
- On startup, resolve in this order:
  1. explicit `--client`
  2. `FIESTA_CLIENT`
  3. stored active profile
  4. clear error with the expected next step
- Validate the selected root against the required files for the active profile.
  Report every missing relative path by name; do not guess a sibling folder.
- Write the settings file atomically and tolerate an older schema version.
- Add a small first-run path: if no setting exists and no CLI/env root is
  given, print the accepted arguments and exit cleanly. The graphical picker is
  a later UI task.
- Unit tests use temporary directories; no real client files are required.
- Keep `game/` composition-only and the existing menu behavior unchanged when a
  valid root is supplied.

## Acceptance

- A valid root starts the current account screen.
- An invalid root names the missing files and does not fall back silently.
- The settings file is created outside the repository and contains paths only,
  no assets.
- `--client` and `FIESTA_CLIENT` still win over the stored profile.
- Temporary-root tests cover parse, precedence and validation.
- `cargo run -p taskboard -- --check` and `tools/verify` are green.

## Out of scope

- The graphical install-directory picker and settings screen.
- Multiple profiles and switching at runtime.
- Per-domain mixing.
- Downloading or copying game data.
