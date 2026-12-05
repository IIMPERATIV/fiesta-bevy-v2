---
id: UI-005
title: Character select screen
category: ui
status: todo
priority: p3
depends_on: [UI-001]
evidence:
  - docs/tasks/ui/Done/F4-login-account-screen.md
  - docs/generated/UI_WINDOW_XREFS-2015.md
acceptance:
  - the screen composes the authored selectBack, SelectCam, SelectPanel and glow assets
  - the character slot list shows the stored characters and selects one
  - a capture shows the screen with the authored 4:3 and 16:9 camera
---

# UI-005 Character select screen

## Context

Character select is a multi-file composition under `resmenu/charselect`:
`selectBack.nif`, `SelectCam_16_9.nif`, `SelectCam_4_3.nif`,
`SelectPanel.nif`, `CharacterGlowall.nif` and `fairy.nif`. It is not one NIF
scene, and it is not a NIF block task.

## Scope

- Compose the background, camera, panel and glow assets.
- Select the camera variant from the aspect ratio.
- Show the stored characters in the slot list and select one.
- Wire the enter and delete actions.
- Reuse the shared scene runtime. Do not read NIF blocks in `game/`.

## Data

- `fiesta-links::CharacterLinks` for class and appearance data.
- The local character store for the slot list. It belongs to the game layer.

## Acceptance

- A capture at 4:3 and 16:9 shows the authored camera and composition.
- The slot list reflects the stored characters.
- A missing character or class is a typed error or a marked fallback.

## Out of scope

- Character creation. It is `UI-006`.
- The character preview model. It is `UI-007`.
- The world transition and character persistence. They belong to `game/`.
- Full particle fidelity. The open NIF slices `P3.2` and `P3.3` cover it.
