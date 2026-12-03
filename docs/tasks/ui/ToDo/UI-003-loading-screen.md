---
id: UI-003
title: Authored loading screen
category: ui
status: todo
priority: p3
depends_on: [RESEARCH-001, MAP-001]
evidence:
  - docs/research/binary-evidence.md
  - docs/tasks/ui/Done/F4-login-account-screen.md
acceptance:
  - the loading screen uses the authored per-zone image and progress bar
  - the screen appears during a map load and disappears when the scene is ready
  - a capture shows the screen at a fixed load step
---

# UI-003 Authored loading screen

## Context

The client uses `%sLoading\%s.tga`, `%sLoading\%s.png`, `Common\Loading`,
`loading\NowLoading.TGA`, `loading\ProgressBar.tga`,
`loading\NowLoadingTextColor.tga` and `LoadingFrameWork`. W12e in
`RESEARCH-001` records the per-zone path rules. The screen is UI, not a NIF
block feature.

## Scope

- Compose the loading screen from the authored images.
- Progress bar and text color.
- Fade in and out.
- Resolve the zone image from map data, never from a per-map literal.
- Keep the screen in `game/`, not in `fiesta-runtime` or `fiesta-nif`.

## Acceptance

- A capture at a fixed load step shows the authored image, bar and text color.
- The path comes from the zone data.
- A missing image is a marked fallback, not a blank frame.
- The screen does not block the map load itself.

## Out of scope

- The map load and scene transition. They are `MAP-001` and `GAME-001`.
- Loading BGM, unless an authored link appears.
- World select. It is `UI-001`.
