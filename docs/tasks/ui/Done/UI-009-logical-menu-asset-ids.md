---
id: UI-009
title: Logical menu asset IDs
category: ui
status: done
priority: p2
closed: 2026-12-05
depends_on: [PROJECT-002, UI-002]
evidence:
  - game/src/menu/assets.rs
  - game/src/menu/mod.rs
  - game/src/menu/scene.rs
  - game/src/menu/decor.rs
  - game/src/menu/panels.rs
  - crates/fiesta-links/src/root.rs
acceptance:
  - menu asset paths come from one registry keyed by logical IDs; no other menu module builds resmenu/... paths
  - the active ContentProfile supplies roots and domains; today it is the single default profile
  - account screen behaviour and layout are unchanged
  - a missing ID or unresolved asset is a typed error or a marked fallback, never a panic
  - a trace lists asset ID, resolved path and source root
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# UI-009 Logical menu asset IDs

## Context

`game/src/menu/` currently resolves account assets by literal paths such as
`resmenu/account/LoginBackground.nif` and the panel/decor NIFs. The next UI
tasks would add more:

- UI-003 loading screen
- UI-005 character select
- UI-006 character create
- UI-007 character preview

Every new hardcoded path makes the later content-profile switch more
expensive. This task introduces the menu registry once, before those slices
land.

## Scope

- Add a `MenuAssetId` type and a `MenuAssetMap` resource in `game/src/menu/`.
- Give the current account assets stable IDs, for example:
  - `menu.account.background`
  - `menu.account.login_panel`
  - `menu.account.decor`
  - `menu.account.font`
- Build the map from the active `ContentProfile` and its ordered roots.
- Provide one resolve function that returns the path and the root that supplied
  it. A missing asset is a typed error or a marked fallback, never a panic.
- Refactor the account modules to request IDs instead of constructing paths.
- Keep `game/` composition-only: no NIF block reads and no parser calls.
- Add a trace (env-gated, following the existing menu trace style) that prints
  asset ID, resolved path and source root.
- Add tests that every registered ID resolves and that menu modules contain no
  `resmenu/` literals outside the registry and tests.
- Leave the current visual result unchanged; UI-008 stays closed.

## Acceptance

- The account screen renders the same layout and assets as before.
- `MenuAssetId` is the only way menu code names an authored file.
- A missing profile root or missing file produces a named error/fallback, not a
  blank screen or panic.
- The trace proves which root supplied the login background and panels.
- `cargo test`, `cargo run -p taskboard -- --check` and `tools/verify` are
  green.

## Implementation

- `game/src/menu/assets.rs` owns `MenuAssetId`, `MenuProfile`, `MenuAssetMap`,
  `ResolvedMenuAsset` and the typed `MenuAssetError`.
- Eight account assets have stable IDs: background, login panel, server list,
  exit, spawn-apps, vignette, publisher and aragon. Their relative
  `resmenu/account/...` paths exist only in this module.
- `MenuAssetMap` builds one `AssetRoot` per menu-domain root. `MenuProfile`
  carries the coherent `roots` and an optional `menu_roots` override; today the
  single default profile is built from `ClientRoots`.
- `resolve` tries roots in order through `fiesta-links::AssetRoot` (exact,
  then case-insensitive). A hit records the source root; a miss is a
  `MenuAssetError` naming the ID, profile and every tried path.
- `MENU_ASSET_TRACE=1` prints the registered ID count and each resolved
  `ID -> path (profile, root)` pair.
- `mod.rs` and `decor.rs` request IDs instead of building paths. The account
  screen layout, typed text, hit regions and visual result are unchanged.

## Verification

- `cargo test -p fiesta-game`: 29 passed. New tests cover all registered IDs,
  root order, case-insensitive resolution, the menu-domain override, a typed
  missing-asset error and a scan that no other menu module contains a quoted
  `resmenu` path.
- `MENU_ASSET_TRACE=1` on the Legacy 2015 DE client lists all eight IDs and
  resolves each from root 0.
- A 1280x720 capture shows the same account composition as before.
- `cargo run -p taskboard -- --check` and `tools/verify` are green.

## Out of scope

- The settings screen and profile switcher.
- Multi-profile or per-domain mixing UI.
- Loading-screen, character-select, character-create and preview assets; those
  tasks extend the registry later.
- Map, audio and script asset resolution.
