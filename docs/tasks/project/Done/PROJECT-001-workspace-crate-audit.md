---
id: PROJECT-001
title: Workspace crate usage audit
category: project
status: done
closed: 2026-12-05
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

## Audit result

`cargo tree --workspace` and a `fiesta_*::` search over `crates/`, `game/` and
`tools/` were used. A crate counts as used when a binary, tool, test or another
crate calls it.

| Package | Kind | Consumers | Status |
|---|---|---|---|
| `fiesta-core` | lib | `fiesta-nif`, `fiesta-map`, `fiesta-links`, `fiestadump` | used |
| `fiesta-nif` | lib | `fiesta-runtime`, `fiesta-links`, `fiesta-game`, `nifdump`, `nifaudit`, `fiestadump` | used |
| `fiesta-map` | lib | `fiesta-links`, `fiesta-runtime`, `mapreport`, `fiestadump` | used |
| `fiesta-shn` | lib | `fiesta-audio`, `fiesta-links`, `fiesta-runtime`, `shndump`, `sounddump`, `fiestadump` | used |
| `fiesta-audio` | lib | `fiesta-runtime`, `sounddump`, `fiestadump` | used |
| `fiesta-image` | lib | `fiesta-runtime` | used |
| `fiesta-font` | lib | no runtime or tool consumer; own unit tests | planned (`FONT-001`) |
| `fiesta-mco` | lib | `fiestadump` | used |
| `fiesta-links` | lib | `fiesta-runtime`, `fiesta-script`, `fiesta-game` | used |
| `fiesta-script` | lib | `fiesta-runtime`, `fiesta-server` tests | used |
| `fiesta-server` | lib | no binary/tool consumer; own tests; dev-dep on `fiesta-script` | planned gameplay data |
| `fiesta-runtime` | lib | `fiesta-game` | used |
| `fiesta-game` | bin | entry point | used |
| `nifdump` | bin | inspection CLI, task and docs evidence | used |
| `nifaudit` | bin | `tools/verify` | used |
| `mapreport` | bin | `tools/verify` map checks | used |
| `shndump` | bin | inspection CLI, task and docs evidence | used |
| `sounddump` | bin | inspection CLI, task and docs evidence | used |
| `fiestadump` | bin | `tools/verify` corpus coverage | used |
| `taskboard` | bin | `tools/verify` task-board check | used |

### `fiesta-font`

The crate is a pure TTF `name`-table reader. It is retained for `FONT-001`,
which owns the font runtime and the `FontSet.shn` matching. Nothing in
`game/src` called `fiesta_font::`, so the direct `fiesta-game` dependency was
removed. The crate stays a workspace member and keeps its unit tests.

### `fiesta-server`

The crate reads the server-side AI data and is not a dead module. It has no
binary or tool consumer yet because the playable loop is still being rebuilt.
Its future consumers are the gameplay and data slices (`SHN-001`,
`SCRIPT-001`, `GAME-001`). It stays a workspace member and keeps its tests.

### Dependency cleanup

`game/Cargo.toml` declared six dependencies that no `game/src` module used:

- `fiesta-audio`
- `fiesta-image`
- `fiesta-font`
- `fiesta-map`
- `fiesta-shn`
- `image`

They were removed. `fiesta-audio`, `fiesta-image`, `fiesta-map` and
`fiesta-shn` remain reachable through `fiesta-runtime`; `fiesta-font` is
retained as a workspace crate for `FONT-001`. The remaining direct game
dependencies are `bevy`, `fiesta-links`, `fiesta-nif` and `fiesta-runtime`.

### Removal candidates

No workspace crate is safe to delete in this audit:

- `fiesta-font` is the `FONT-001` dependency.
- `fiesta-server` is the gameplay data crate.
- Every other crate is reachable from a binary, tool or test.

The only removals were the unused `fiesta-game` dependencies above. No
follow-up deletion task is needed. If `FONT-001` or the gameplay rebuild is
cancelled, a new task must decide the crate's fate.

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

## Verification result

2026-12-05:

- `cargo tree --workspace` green; `cargo tree -p fiesta-game --depth 1` now
  shows only `bevy`, `fiesta-links`, `fiesta-nif` and `fiesta-runtime`.
- `cargo check -p fiesta-game` green after the dependency cleanup.
- `cargo run -p taskboard -- --check` green: 76 tasks, 28 open, 48 done.
- `VERIFY_LIGHT=1 tools/verify` green: layering, task board, build and all
  workspace tests. The corpus sweep and NIF audit are outside light mode and
  are unaffected by a dependency-only change.

## Out of scope

- Deleting crates or rewriting their APIs.
- Removing tests that still exercise a crate.
- Changing the workspace member list without a follow-up task.
