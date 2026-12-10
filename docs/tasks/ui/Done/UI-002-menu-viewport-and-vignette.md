---
id: UI-002
title: Menu viewport and vignette
category: ui
status: done
closed: 2026-12-03
evidence:
  - game/src/menu/scene.rs
  - game/src/menu/decor.rs
  - game/src/menu/mod.rs
---

# UI-002 Menu viewport and vignette

## Context

The account screen runs on the authored 1024x768 canvas. Wide windows and the
darkround vignette needed the authored composition instead of a stretched
frame.

## Closed 2026-12-03

- `d5da0c2`: keep the authored 4:3 horizontal FOV on wide windows.
- `f457e32`: stretch the darkround vignette to the window edges.

## Evidence

- `game/src/menu/scene.rs` owns the camera and FOV behavior.
- `game/src/menu/decor.rs` owns the vignette composition.
- `game/src/menu/mod.rs` wires both into the menu.

## Follow-up

A client capture at a wide aspect was the visual sign-off. **User sign-off
2026-12-10: accepted** at the current widths; the original client capture is
waived. It belongs to the UI verification work, not to a new code task.
