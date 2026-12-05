---
id: UI-009
title: Logical menu asset IDs
category: ui
status: todo
priority: p2
depends_on: [PROJECT-002, UI-002]
evidence:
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

## Out of scope

- The settings screen and profile switcher.
- Multi-profile or per-domain mixing UI.
- Loading-screen, character-select, character-create and preview assets; those
  tasks extend the registry later.
- Map, audio and script asset resolution.
