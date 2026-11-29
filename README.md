# Fiesta in Rust (v2)

<p align="center">
  <img src="assets/header.png" width="560" alt="Fiesta in Rust">
</p>

<p align="center">
  <img alt="files parsed" src="https://img.shields.io/badge/files%20read-36%2C796%2F36%2C800-brightgreen">
</p>

A clean-room, offline reader and renderer for Fiesta Online assets, built on
[Bevy](https://bevyengine.org/). The original game files stay the property of
their owners and are never committed here.

The project is being rebuilt around a measured foundation. The previous
implementation, every decision and every corpus measurement are preserved in
`reference/` and in the git history under the tag `reference/v1`. Nothing was
thrown away.

## Principles

- Authored data links only. No calibrated constants, no per-asset overrides
  unless they are marked and have a reason.
- Every file and every NIF block is accounted for. Unknown bytes, unknown
  blocks and unknown fields are typed errors or documented, never silently
  discarded.
- Format parsers are pure: `&[u8]` in, typed value or typed error out. No Bevy,
  no filesystem I/O in parser crates.
- One gate decides if a slice is done. `tools/verify` runs build, tests, the
  corpus sweep and the map checks.

## Layout

```
docs/PLAN.md          phases and definitions of done
reference/            read-only archive of the first implementation
crates/               current crates, restructured phase by phase
game/                 current Bevy app, slimmed down in F3
tools/                inspection CLIs, later fiestadump and verify
```

`reference/docs/PORT_ARCHITECTURE.md` is the full architectural rationale.
`reference/specs/F0.md` is the first executable slice. Treat both as read-only
history; active plans live in `docs/`.

## Build

```bash
cargo build --workspace
cargo test -q --workspace
```

Point the client at your own Fiesta installation via `maps/manifest.ini`.
No game data is copied into this repository.

## License

MIT OR Apache-2.0
