---
id: IMAGE-001
title: Texture runtime audit
category: image
status: todo
priority: p4
evidence:
  - crates/fiesta-image
  - crates/fiesta-runtime/src/texture.rs
acceptance:
  - every image format and texture source is classified as consumed or missing
  - palette and cube-map gaps are quantified
  - the next image slices are written as tasks
---

# IMAGE-001 Texture runtime audit

## Context

The decoders exist. The open question is which formats and texture paths the
runtime actually consumes, and where a fallback hides a gap.

## Scope

- Inventory the image formats in the corpus.
- Classify DDS, TGA, BMP, embedded `NiPixelData`, external `NiSourceTexture`,
  palette and cube map.
- Record every fallback and its reason.
- Do not implement a decoder change in this task.

## Acceptance

- A table lists each format and its runtime state.
- Palette and cube-map gaps have corpus counts.
- The missing pieces become tasks in `docs/tasks/image/ToDo/`.
