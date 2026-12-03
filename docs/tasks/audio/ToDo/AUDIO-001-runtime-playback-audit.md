---
id: AUDIO-001
title: Runtime playback audit
category: audio
status: todo
priority: p4
evidence:
  - crates/fiesta-audio
  - docs/formats/audio.md
acceptance:
  - every parser output is classified as consumed, missing or out of scope
  - the BGM, effect and UI sound paths are identified
  - the next audio slices are written as tasks
---

# AUDIO-001 Runtime playback audit

## Context

The parsers are complete but the runtime playback path is not. The menu reset
removed the old audio modules without a replacement.

## Scope

- Inventory the audio files and their consumers in the original client.
- Classify BGM, effect, UI and map audio.
- Record the volume, delay, loop and 3D semantics that are still fallbacks.
- Do not implement playback in this task.

## Acceptance

- A table lists each audio family and its current runtime state.
- The playback slices become tasks in `docs/tasks/audio/ToDo/`.
- No new audio code is written.
