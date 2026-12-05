---
id: UI-003
title: Authored map loading screen
category: ui
status: todo
priority: p3
depends_on: [RESEARCH-001, MAP-001, UI-009]
evidence:
  - docs/research/binary-evidence.md
  - docs/tasks/ui/Done/F4-login-account-screen.md
  - docs/tasks/ui/ToDo/UI-010-startup-loading-screen.md
  - docs/architecture/content-profiles.md
acceptance:
  - the map loading screen uses the authored per-zone image and the NowLoadingTextColor overlay; ProgressBar.tga is not drawn here
  - the overlay is revealed left-to-right as progress; the mostly black strip hides the lower map region and only the coloured text or bar is visible
  - the modern text strip and the older 626x14 bar-shaped overlay are selected from measured profile evidence, not from a hardcoded version name
  - the screen appears during a map load and disappears when the scene is ready
  - a capture shows the screen at a fixed load step
---

# UI-003 Authored loading screen

## Context

The client uses `%sLoading\%s.tga`, `%sLoading\%s.png`, `Common\Loading` and
the per-map images under `resmenu/loading` and `resmenu/Common/Loading`. W12e
in `RESEARCH-001` records the per-zone path rules. The screen is UI, not a NIF
block feature.

Modern map loading does **not** use `ProgressBar.tga`. It draws the per-map
image, then overlays `NowLoadingTextColor.tga` and reveals that overlay
left-to-right as progress. The overlay is mostly black with the localized
"WIRD GELADEN" / "Now Loading" text, so the black area hides the lower map
region and only the coloured text is visible. The user captures show exactly
this: the map art with the title band, then the white text with the cyan
progress wipe.

Older/Moe Promise uses a bar-shaped 626x14 texture in the
`NowLoadingTextColor` slot. The modern 2015 client uses the 1024x93 text strip.
The implementation must select the overlay variant from measured profile
evidence, not from a hardcoded version name.

`ProgressBar.tga` is the **startup splash** bar and belongs to `UI-010`. It is
not part of the map loading screen.

## Scope

- Compose the map loading screen from the authored per-zone image.
- Overlay `NowLoadingTextColor.tga` and reveal it sequentially with progress.
- Do not draw `ProgressBar.tga` on this screen.
- Support the modern text-strip and the older bar-shaped overlay variants from
  measured profile evidence.
- Fade in and out.
- Resolve the zone image from map data, never from a per-map literal.
- Keep the screen in `game/`, not in `fiesta-runtime` or `fiesta-nif`.

## Acceptance

- A capture at a fixed load step shows the authored map image and the
  `NowLoadingTextColor` reveal.
- `ProgressBar.tga` is not referenced by the map loading path.
- The overlay variant is chosen from measured profile evidence.
- The path comes from the zone data.
- A missing image is a marked fallback, not a blank frame.
- The screen does not block the map load itself.

## Out of scope

- The startup splash (`UI-010`) and its `ProgressBar.tga` fill.
- The map load and scene transition. They are `MAP-001` and `GAME-001`.
- Loading BGM, unless an authored link appears.
- World select. It is `UI-001`.
