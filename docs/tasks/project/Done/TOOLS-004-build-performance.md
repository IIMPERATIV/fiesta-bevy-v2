---
id: TOOLS-004
title: Build time and debug artifact control
category: project
status: done
priority: p1
depends_on: []
evidence:
  - Cargo.toml
  - tools/verify
  - docs/tasks/project/README.md
acceptance:
  - dev and test profile artifacts carry no full debug info by default
  - dependencies and build-override artifacts carry no debug info
  - a one-crate change no longer relinks multi-GB PDBs
  - line tables for workspace crates remain available through
  CARGO_PROFILE_DEV_DEBUG=1; dependencies stay without debug info
  - a runtime-only change is measured below two minutes with cargo test --workspace
  - tools/verify is green
---

# TOOLS-004 Build time and debug artifact control

## Context

A runtime-only change could take 10-15 minutes on Windows. The cause was not
the test suite, which finishes in seconds. It was the dev/test debug info:

- `target/debug` grew to 80.35 GB, of which 57.8 GB were PDB files.
- Single example PDBs reached 1.1-2.1 GB; `fiesta_game.pdb` reached 1.9 GB.
- A change in `fiesta-runtime` relinked every dependent test binary and
  example, writing tens of GB of PDB data while Windows Defender scanned it.

Cargo's default dev profile uses full debug info. The workspace had no
profile override.

## Change

`Cargo.toml` now sets:

- `[profile.dev] debug = 0`
- `[profile.test] debug = 0`
- `[profile.dev.package."*"] debug = false`
- `[profile.dev.build-override] debug = false`
- `[profile.test.build-override] debug = false`

Line tables for the workspace crates are still available on demand
(dependencies stay without debug info):

```powershell
$env:CARGO_PROFILE_DEV_DEBUG = "1"
cargo build
```

The next normal build returns to `debug = 0`.

## Measurements

On the Ryzen 9 5950X / 32 GB / Kingston NVMe machine:

| Case | Time |
|---|---:|
| Full test build after the profile change | 4:21 |
| No-op `cargo test --workspace` | 4 s |
| Touch `fiesta-runtime/src/texture.rs`, then `cargo test --workspace` | 0:49 |
| Full `cargo build -p fiesta-game` with `debug = 0` | 0:22 |

The one-crate change is the relevant local loop: 49 seconds instead of
10-15 minutes. Default Cargo jobs and `-j 16` measured the same.

## Follow-up

The old PDBs remain until `target` is cleaned. They are stale artifacts from
the previous profile and can be removed with `cargo clean` when the disk space
is needed. This task does not delete them.
