---
id: UI-006
title: Character create screen
category: ui
status: todo
priority: p3
depends_on: [UI-001, UI-005]
evidence:
  - crates/fiesta-links/src/character.rs
  - docs/tasks/ui/ToDo/UI-005-character-select.md
acceptance:
  - the screen composes CreatBack, CreatCam, CreatPanel, CreatCharClass, CreatCharInfo, ClassStat and ClassTree
  - class, sex, name and appearance choices come from authored character data
  - a capture shows the create screen with the authored camera
---

# UI-006 Character create screen

## Context

Character create is a multi-file composition under `resmenu/charcreate`:
`CreatBack.nif`, `CreatCam_16_9.nif`, `CreatCam_4_3.nif`, `CreatPanel.nif`,
`CreatCharClass.nif`, `CreatCharInfo.nif`, `CreatCharExitButton.nif`,
`CreatCharTurnButton.nif`, `ClassStat.nif` and `ClassTree.nif`.

## Scope

- Compose the background, camera, panel, class, stat and tree assets.
- Select class and sex.
- Name input with validation.
- Appearance controls for face, hair and hair color.
- Pass the selection to the preview and the character store.
- Reuse the shared scene runtime. Do not read NIF blocks in `game/`.

## Data

- `fiesta-links::CharacterLinks`: class names, `ChrCreateEquip`,
  `FaceInfo`, `HairInfo` and `HairColorInfo`.
- If a table or column is missing, add a `links` or `shn` task. Do not invent
  the value.

## Acceptance

- A capture shows the create screen with the authored camera.
- Every class and sex offered by the screen exists in the authored data.
- A failed name or missing appearance value is a typed error or a marked
  fallback.

## Out of scope

- The character preview renderer. It is `UI-007`.
- Character persistence and the world transition. They belong to `game/`.
- The NIF block features used by the background. They stay in `nif`.
