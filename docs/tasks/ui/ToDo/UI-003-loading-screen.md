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
  - docs/tasks/ui/Done/UI-010-startup-loading-screen.md
  - docs/architecture/content-profiles.md
acceptance:
  - the map loading screen uses the authored per-zone image and the NowLoadingTextColor overlay; ProgressBar.tga is not drawn here
  - the per-map image already carries the white localized text; the implementation does not draw a second white text layer
  - the opaque overlay is clipped left-to-right; its black hides the map and the white text, and the cyan text is the visible progress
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

Modern map loading does **not** use `ProgressBar.tga`. The per-map image is
1024x768 and already contains the title band, the map art and the white
"WIRD GELADEN" / "Now Loading" text on its black bottom band. The client then
draws `NowLoadingTextColor.tga` as an opaque strip: 1024x93, alpha 255
everywhere, mostly black, with cyan text. The strip is clipped left-to-right;
the black part covers the map and the white text, so only the growing cyan
text is visible. The user captures show exactly this: white text, then cyan
left-to-right, then all cyan.

The sampled 2015 DE strip has 85,926 black pixels of 95,232; the cyan text is
the only significant non-black colour. The white text is therefore part of the
per-map image, not a second UI layer.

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
