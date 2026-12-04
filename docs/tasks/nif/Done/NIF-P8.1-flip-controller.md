---
id: NIF-P8.1
title: Flip controller texture animation
category: nif
status: done
closed: 2026-12-04
priority: p6
depends_on: [NIF-P1.2]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-nif/src/blocks.rs
  - crates/fiesta-runtime/src/map_animation.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - game/src/menu/scene.rs
acceptance:
  - an authored NiFlipController selects the expected source at the authored time
  - the selected source updates the authored texture slot on MapMaterial/MapDetailParams
  - a corpus fixture with multiple sources flips without a panic
  - NiFlipController moves to full in the manifest
---

# NIF-P8.1 Flip controller texture animation

## Context

`NiFlipController` exists in 356 COMPACT / 353 LEGACY blocks across 148 / 146
files. It is parsed as a time controller, float interpolator, texture slot and
source list, but no runtime consumer exists. Materials keep their initial
texture handle.

## Scope

- Add a `FlipTrack` that samples the authored float interpolator and maps the
  index to the authored `sources` list.
- Resolve `NiSourceTexture` handles for the affected texture slot and update
  the material at runtime.
- Honor controller start/stop/frequency/phase and cycle flags.
- Test a synthetic three-source flip at start, mid and wrap; use a real corpus
  file with multiple sources.
- Update the `NiFlipController` manifest entry.

## Acceptance

- The sampled source index follows the authored timing.
- The selected source reaches the authored material slot.
- A real fixture with multiple sources flips without a panic.
- `NiFlipController` is full in the manifest and the audit is regenerated.

## Progress

- `MapFlipAnimation` evaluates the authored float index with Gamebryo's
  `floor(value + 0.01)` rounding and clamps it to the source list.
- `scene_build` resolves flip controllers on the `NiTexturingProperty` target,
  loads every authored `NiSourceTexture` with the slot's clamp mode and binds
  the channel to the part material.
- `apply_flip_animations` writes the selected image into the authored base,
  dark, detail, gloss, glow, bump, decal or shader slot and keeps the slot
  flags/counts in sync.
- The menu scene and map scene drive the channels with the scene clock.
- Tests cover the authored index/timing, base and detail slot updates, missing
  source handling, `TextureSlot` round-trips and the real `ChristmasTree.nif`
  fixture with multiple sources.

## Closed 2026-12-04

`NiFlipController` is `full` in the manifest. The real `ChristmasTree.nif`
fixture builds flip channels, resolves source images and advances through the
authored sources. `tools/verify` is green.

## Out of scope

New texture slots, UV transforms and shader-map flips.
