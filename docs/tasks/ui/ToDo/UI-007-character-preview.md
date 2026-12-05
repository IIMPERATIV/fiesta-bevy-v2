---
id: UI-007
title: Character preview
category: ui
status: todo
priority: p3
depends_on: [UI-005, UI-006]
evidence:
  - crates/fiesta-runtime/src/skin.rs
  - crates/fiesta-runtime/src/scene_camera.rs
  - crates/fiesta-links/src/character.rs
acceptance:
  - a created character renders in the select and create screens with the authored equipment, hair and face
  - the idle animation plays from the authored KF
  - the preview camera matches the authored composition
---

# UI-007 Character preview

## Context

Both character screens show a 3D character. The shared runtime already owns
skinning, KF sampling, camera and lights. The preview is a UI component that
uses those systems; it is not a NIF block task.

## Scope

- Load the character NIF and KF through `fiesta-runtime`.
- Apply the authored equipment, hair, face and hair color.
- Play the authored idle animation.
- Match the authored preview camera and light.
- Keep material handles instance-local.

## Rules

- `game/` does not read NIF blocks. Use the runtime queries and
  `tools/check_game_layering` stays green.
- If a block feature is missing, write a NIF task and link it here. Do not
  bypass the runtime.
- A missing character asset is a typed error or a marked fallback.

## Acceptance

- A created character appears in both screens with the selected equipment,
  hair and face.
- The idle animation plays from the authored KF.
- A capture matches the authored camera framing.

## Out of scope

- The screen composition and input. They are `UI-005` and `UI-006`.
- Character creation rules and persistence. They belong to `game/`.
