---
id: PROJECT-001
title: Workspace crate usage audit
category: project
status: todo
priority: p3
depends_on: []
evidence:
  - Cargo.toml
  - game/Cargo.toml
  - crates/fiesta-font/Cargo.toml
  - crates/fiesta-server/Cargo.toml
  - Cargo.lock
acceptance:
  - every workspace crate has a reachability note: used by a binary/tool, tests only, docs only or unused
  - fiesta-font's game dependency is either used by code or removed
  - fiesta-server's role and future consumer are recorded
  - removal candidates are listed with a follow-up task; no crate is deleted in this audit
  - cargo tree --workspace and tools/verify are green
---

# PROJECT-001 Workspace crate usage audit

## Context

The workspace has twelve library crates and eight tool binaries. Most are
reachable, but two need a decision:

- `fiesta-font` is declared as a `fiesta-game` dependency but no `game/src`
  code calls `fiesta_font::`. Either the font runtime work (`FONT-001`) uses it
  or the dependency is removed until it does.
- `fiesta-server` has no binary or tool consumer. It is referenced by tests
  and future gameplay docs; it may be a deliberate data crate for the server
  rules rather than dead code.

Everything else is reachable:

- `fiesta-core` -> `fiesta-nif`, `fiesta-map`, `fiesta-links`
- `fiesta-nif` -> `fiesta-runtime`, `fiesta-links`, `nifdump`, `nifaudit`,
  `fiestadump`
- `fiesta-map` -> `fiesta-runtime`, `fiesta-links`, `mapreport`, `fiestadump`
- `fiesta-shn` -> `fiesta-audio`, `fiesta-runtime`, `shndump`, `sounddump`,
  `fiestadump`
- `fiesta-audio` -> `fiesta-runtime`, `sounddump`, `fiestadump`
- `fiesta-image` -> `fiesta-runtime`
- `fiesta-mco` -> `fiestadump`
- `fiesta-links` -> `fiesta-runtime`, `fiesta-script`
- `fiesta-script` -> `fiesta-runtime`, `fiesta-server` tests
- `fiesta-runtime` -> `fiesta-game`

## Scope

- Build the reachability table from `cargo tree`, `Cargo.toml` and a `use`
  search.
- Decide `fiesta-font` and `fiesta-server` explicitly.
- Name removal candidates and create a follow-up task for any removal.
- Do not delete a crate in this audit.

## Verification

- The table is in the task when it moves to Done.
- `cargo tree --workspace` is green.
- `cargo run -p taskboard -- --check` and `tools/verify` are green.

## Out of scope

- Deleting crates or rewriting their APIs.
- Removing tests that still exercise a crate.
- Changing the workspace member list without a follow-up task.
