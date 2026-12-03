---
id: FONT-001
title: Font runtime audit
category: font
status: todo
priority: p4
evidence:
  - crates/fiesta-font
  - docs/formats/font.md
acceptance:
  - the authored font mapping is identified or marked unproven
  - the runtime text path is classified
  - the next font slices are written as tasks
---

# FONT-001 Font runtime audit

## Context

The TTF parser exists. The runtime text path and the authored font INI are not
tracked.

## Scope

- Inventory the font files and INI data in the corpus.
- Identify the client font mapping.
- Classify rendering, layout and fallback.
- Do not implement text rendering in this task.

## Acceptance

- A table lists each font input and its state.
- Unproven units carry a fallback reason.
- The missing pieces become tasks in `docs/tasks/font/ToDo/`.
