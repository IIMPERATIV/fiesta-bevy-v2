---
id: PROJECT-002
title: Content profile and asset ID contract
category: project
status: done
closed: 2026-12-05
priority: p2
depends_on: []
evidence:
  - crates/fiesta-links/src/root.rs
  - game/src/menu/mod.rs
  - docs/architecture/scene-runtime.md
  - docs/architecture/content-profiles.md
  - docs/tasks/README.md
acceptance:
  - docs/architecture/content-profiles.md defines ContentProfile, AssetDomain and AssetId, including the local settings location
  - the contract names the resolution precedence and the fallback or error rule for a missing asset
  - the contract records coherent profiles as the default and per-domain mixing as experimental
  - no runtime code or asset copies are added by this task
  - cargo run -p taskboard -- --check is green
---

# PROJECT-002 Content profile and asset ID contract

## Context

The port reads the user's local Fiesta installation. Today the menu uses a
single `ClientRoots(Vec<PathBuf>)` list and several hardcoded `resmenu/...`
paths. The next UI slices (UI-003, UI-005, UI-006, UI-007) would add more of
them, and the first public build needs a first-run install directory anyway.

Three decisions must be written down before UI and Game code depend on them:

1. What is a content profile?
2. What is a stable asset ID?
3. Where do local settings and paths live?

## Scope

- Define `ContentProfile`: id, label, version hint, locale, ordered roots and
  per-domain roots.
- Define `AssetDomain`: menu, loading, maps, audio, fonts, scripts and shn.
- Define `AssetId` naming and ownership. The menu registry owns menu IDs; map,
  loading and audio IDs use the same shape but their own namespaces.
- Define resolution precedence:
  - explicit CLI value
  - environment override
  - active profile
  - typed error or marked fallback
- Define the local settings location for Windows, macOS and Linux. Settings are
  outside the repository; the repository may ship a schema example only.
- Record the legal rule: the user supplies every installation; the port stores
  paths and fingerprints, never game assets.
- Record the compatibility rule: coherent profiles are the default; per-domain
  mixing is advanced and experimental. A save should record the profile id.
- Name the current code seams: `ClientRoots`, `AssetRoot`, `maps/manifest.ini`,
  `game/src/menu/` and `game/src/main.rs`.

## Acceptance

- `docs/architecture/content-profiles.md` is written and linked from the
  architecture docs.
- The document contains the schema, precedence, fallback/error rule, config
  location and the coherent-vs-mixed decision.
- It names the first implementation tasks: `UI-009` and `GAME-003`.
- No runtime code, no asset copies and no UI are added here.

## Result

`docs/architecture/content-profiles.md` defines:

- the `ContentProfile` schema and the profile id/label/version/locale/roots
  fields
- the `AssetDomain` table for menu, loading, maps, audio, fonts, scripts and
  shn
- stable `AssetId` naming, namespace ownership and the menu registry rule
- the local settings locations and the `--settings` / `FIESTA_SETTINGS`
  precedence
- root and profile precedence: CLI, environment, active profile, typed error
- per-root resolution through `AssetRoot` and the typed missing-asset error
- coherent profiles as the default and per-domain mixing as experimental
- the profile/fingerprint rule for future saves
- the legal rule: user-supplied installations, paths and fingerprints only
- the current code seams: `ClientRoots`, `AssetRoot`, `maps/manifest.ini`,
  `game/src/main.rs` and `game/src/menu/asset()`

It names `UI-009` and `GAME-003` as the first implementation tasks and is
linked from `docs/architecture/scene-runtime.md`, `docs/tasks/README.md` and
the project category README. No runtime code or asset was added.

## Out of scope

- Implementing the profile store or the first-run picker.
- Refactoring `game/src/menu/`.
- Building a profile switcher UI.
- Downloading or bundling any game data.
