---
id: AUDIO-004
title: World SFX and ambience playback
category: audio
status: blocked
priority: p4
depends_on: [AUDIO-001, AUDIO-005, MAP-001]
evidence:
  - crates/fiesta-audio/src/ambience.rs
  - crates/fiesta-audio/src/damage.rs
  - docs/tasks/audio/Done/AUDIO-001-runtime-playback-audit.md
  - docs/tasks/game/ToDo/MAP-001-map-runtime-audit.md
  - docs/tasks/game/Done/GAME-001-gameplay-rebuild-audit.md
acceptance:
  - AmbienceSound zones select and play their authored files with the authored gain
  - DamageSoundInfo resolves through the authored grid without inventing a cell rule
  - character and mob action sounds have a documented consumer path
  - positional audio uses a measured distance and attenuation rule, not a guessed one
  - a test proves one zone and one damage cell reach their resolved files
  - tools/verify is green
---

# AUDIO-004 World SFX and ambience playback

## Context

The planners exist: 94 AmbienceSound tables (2,363 rows, 2,413 references;
2,402 resolved), and a 21 x 11 DamageSoundInfo grid (220 references; 208
resolved). The character/mob action sounds are named by convention in
`ressound` (attack, damage, die, skill, stand, walk, run, voice). No runtime
consumer exists, and the effect-name consumer is not yet proven.

## Scope

- Play map ambience from `AmbienceSound` rows and zones.
- Play damage sounds through the authored grid; the row/column semantics stay
  raw until a measurement proves the hit mapping.
- Identify and document the character/mob action-sound consumer path before
  wiring it.
- Use one shared positional-audio path for map and actor sounds.
- Keep unresolved references visible; never repair names.

## Acceptance

- One ambience zone plays its authored file with the authored gain.
- One damage grid cell plays its authored file.
- The action-sound consumer path is documented with evidence.
- Positional distance/attenuation comes from a measured rule or stays a marked
  fallback.
- `tools/verify` is green.

## Blocker

The game is menu-only. There is no map/world scene, no listener, no actor
spawn and no zone evaluation runtime; `GAME-001` and `MAP-001` are open. The
pure planners and the static consumer paths are documented, but "a zone plays"
and "a damage cell plays" cannot be observed without the world layer.

Building a synthetic scene inside the audio crate would be a scene-specific
hack. This task waits for the map/world runtime and the actor event source.
`AUDIO-002` already provides the shared `AudioSource`/`AudioPlayer` path that
the world layer can reuse.

## Evidence

- `crates/fiesta-audio/src/ambience.rs` (94 tables, 2,363 rows)
- `crates/fiesta-audio/src/damage.rs` (21 x 11 grid)
- `docs/research/audio-semantics.md` (voice and numbered-variant consumers)
- `docs/tasks/audio/Done/AUDIO-001-runtime-playback-audit.md`

## Out of scope

BGM playlists, UI sounds and script events.
