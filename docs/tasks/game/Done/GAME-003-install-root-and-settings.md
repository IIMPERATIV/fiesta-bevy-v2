---
id: GAME-003
title: Install root and local settings
category: game
status: done
priority: p3
depends_on: [PROJECT-002, UI-009]
evidence:
  - game/src/main.rs
  - game/src/menu/mod.rs
  - game/src/menu/assets.rs
  - crates/fiesta-links/src/settings.rs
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

## Result

Implemented (2026-12-05).

- `crates/fiesta-links/src/settings.rs` owns the TOML store: schema 1,
  `Profile` with id/label/version/locale/ordered roots/server root/domains/
  fingerprint, atomic sibling-temp save, older schemas accepted and normalized,
  newer schemas rejected. Platform defaults are `%APPDATA%\fiesta-in-rust\settings.toml`
  on Windows, `~/Library/Application Support/fiesta-in-rust/settings.toml` on
  macOS and `$XDG_CONFIG_HOME|~/.config/fiesta-in-rust/settings.toml` on Linux.
- `resolve_settings_path` implements `--settings`, then `FIESTA_SETTINGS`, then
  the platform default. `resolve_root` implements `--client`, then
  `FIESTA_CLIENT`, then the stored active profile. A CLI/env override never
  rewrites the stored profile; the transient profile keeps the stored metadata
  and drops the per-domain overrides so the explicit root wins.
- `validate_roots` requires every listed root to be a directory and checks every
  required relative path through `AssetRoot` (case-insensitive, no sibling
  guessing). `MissingFiles` names every missing relative path.
- `game/src/main.rs` tracks CLI and environment roots separately, loads the
  settings file, writes the first-run profile when no file exists, prints the
  accepted arguments and exits 0 when no root is given, and exits 2 with the
  named missing files for an invalid root.
- `game/src/menu/assets.rs` projects the active profile into `MenuProfile`
  (id, label, locale, roots, menu domain) and exposes the required menu paths;
  `setup_startup` consumes the resource. A valid root keeps the account screen
  behavior unchanged.

Measured on the COMPACT client:

| Check | Result |
|---|---|
| first run with `--client` | writes `settings.toml` with schema 1, `active_profile = "local"`, label, locale and the root; screenshot exits 0 |
| second run without `--client` | trace `profile: local (Local install) via profile local ...`; screenshot exits 0 |
| first run without a root | prints `--client`, `FIESTA_CLIENT` and the settings path; exit 0 |
| invalid root | exit 2, names all 10 missing `resmenu/...` paths |
| `--client` over a stored profile | trace names `--client ...`; stored file unchanged |
| `FIESTA_CLIENT` over a stored profile | trace names `FIESTA_CLIENT=...`; stored file unchanged |

Tests: 10 settings tests cover parsing, older/newer schema, atomic round-trip,
settings-path precedence, root precedence, missing-file reporting, ordered
roots and the transient profile; 2 menu tests cover the profile projection and
the required-path list. `cargo test -p fiesta-links` and
`cargo test -p fiesta-game` pass.

Gate: `cargo run -p taskboard -- --check` and `tools/verify` green.
