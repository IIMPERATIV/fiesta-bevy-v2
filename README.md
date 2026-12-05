# Fiesta in Rust (v2)

<p align="center">
  <img src="assets/header.png" width="560" alt="Fiesta in Rust">
</p>

<p align="center">
  <a href="https://github.com/IIMPERATIV/fiesta-bevy-v2/actions/workflows/verify.yml">
    <img alt="verify" src="https://github.com/IIMPERATIV/fiesta-bevy-v2/actions/workflows/verify.yml/badge.svg?branch=main">
  </a>
  <img alt="roadmap" src="https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/IIMPERATIV/fiesta-bevy-v2/badges/roadmap.json">
  <img alt="corpus" src="https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/IIMPERATIV/fiesta-bevy-v2/badges/corpus.json">
  <img alt="NIF runtime" src="https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/IIMPERATIV/fiesta-bevy-v2/badges/nif.json">
  <img alt="license" src="https://img.shields.io/github/license/IIMPERATIV/fiesta-bevy-v2">
</p>

<p align="center">
  <sub>roadmap: closed task files. corpus: parsed files. NIF runtime: block types with a full or partial apply stage.</sub>
</p>

A complete, clean-room **offline port of Fiesta Online** in Rust and
[Bevy](https://bevyengine.org/). The target is the whole game: a playable
offline RPG that keeps the original MMORPG's functions and behavior true to
the source, with the server-side rules simulated locally. This is not an
asset viewer and not a reader tool. The original game files stay the property
of their owners and are never committed here.

We are still building the foundation. Phases F0 through F3 make the parsers,
data links and Bevy runtime measurably correct; phase F4 brings the playable
game together, including combat, items, quests, progression and NPCs. The
previous implementation, every decision and every corpus measurement are
preserved in `reference/` and in the git history under the tag `reference/v1`.
Nothing was thrown away.

## Principles

- The target is the full game. Every slice is one step toward a playable
  offline RPG, not an end in itself.
- Behavior stays true to the original. Where no authored data link exists, the
  fallback is marked with a reason. Gameplay is never invented.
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
game/                 current Bevy app, becoming the playable offline RPG
tools/                inspection CLIs, later fiestadump and verify
```

`docs/PLAN.md` is the active plan. `docs/tasks/README.md` is the work queue
and `docs/tasks/ROADMAP.md` is the ordered ToDo list. The historical rationale
lives in the git history under the tag `reference/v1`.

## Build

```bash
cargo build --workspace
cargo test -q --workspace
```

Point the client at your own Fiesta installation via `maps/manifest.ini`.
No game data is copied into this repository.

## License

MIT OR Apache-2.0
