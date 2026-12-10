---
id: UI-028
title: Graphics options in the OptionSet
category: ui
status: todo
priority: p2
depends_on: [SHADER-008, UI-012, UI-016]
evidence:
  - game/src/menu/options.rs
  - game/src/menu/layout.rs
  - game/src/menu/account.rs
  - crates/fiesta-links/src/settings.rs
  - docs/tasks/ui/Done/UI-012-options-button-and-window.md
  - docs/tasks/ui/Done/UI-016-optionset-resolution-dropdown.md
  - docs/tasks/nif/ToDo/SHADER-008-in-game-post-process-stack.md
acceptance:
  - the OptionSet panel that already holds Fullscreen and Resolution gains typed rows for the SHADER-008 preset: master post FX, Bloom, Color Grading, Vignette, Chromatic Aberration, Film Grain, Depth of Field, Motion Blur, Tonemapping and the authored screen effect
  - every row binds to the runtime preset and applies live; the authored OptionSet has no shapes for them, so placement uses a marked fallback and is documented as a user-requested non-vanilla addition
  - the values persist in the settings profile and survive a relaunch; a missing or invalid value falls back with a stable reason
  - the Fullscreen and Resolution rows keep their existing behavior and GAME-012's one-action-per-frame path
  - a fixed capture shows the new rows and the applied preset; keyboard and pointer focus follow the existing options flow
  - tools/verify is green
---

# UI-028 Graphics options in the OptionSet

## Context

The login `OptionSet.nif` already carries the display controls: `WinMode`
(fullscreen) and the `Resolution` dropdown. The same panel has a
user-requested non-vanilla `Fade: On/Off` row with a marked placement
fallback (`FADE_TOGGLE_OFFSET`). The user wants the graphics controls in that
same panel, not in a separate window.

`SHADER-008` owns the runtime preset: Bloom, Color Grading, Vignette,
Chromatic Aberration, Film Grain, Depth of Field, Motion Blur, the tonemapping
A/B and the authored screen effect. This task exposes that preset in the
OptionSet and persists it.

## Scope

- Extend `game/src/menu/options.rs` with typed graphics rows. The authored
  OptionSet has no shapes for them; follow the existing `Fade` row pattern:
  a `ValueSource` offset/size with `FallbackReason::UiPlacementUnproven`.
- Rows:
  - `Post FX: On/Off` (master switch)
  - `Bloom: On/Off`
  - `Color Grading: On/Off`
  - `Vignette: On/Off`
  - `Chromatic Aberration: On/Off`
  - `Film Grain: On/Off`
  - `Depth of Field: On/Off`
  - `Motion Blur: On/Off`
  - `Tonemapping: None / Linear / TonyMcMapface`
  - `Screen Effect: Authored / Glow / Grayscale / Spectral / Off`
- Bind each row to the `SHADER-008` preset resource and apply live.
- Persist the graphics settings in the profile settings file. The current
  `Settings` stores profiles and roots; add a typed graphics section or a
  separate `GraphicsSettings` value with a schema-version rule. A missing
  value is the default preset, not an error.
- Keep the display controls unchanged. `GAME-012`'s one-action-per-frame path
  and the resolution dropdown order stay as they are.
- Add the text nodes to `OptionsText`, the hit regions to the pointer path
  and the keyboard focus to the existing options flow.
- Add a fixed capture of the OptionSet with the new rows and one applied
  preset. Add a pure test for the row layout and the preset round-trip.

## Data

- `game/src/menu/options.rs`: `Options`, `OptionsText`, `activate`,
  `apply`, `FADE_TOGGLE_OFFSET`, `spawn_text`.
- `game/src/menu/layout.rs`: authored panel origins and canvas space.
- `crates/fiesta-links/src/settings.rs`: the persisted profile store.
- `SHADER-008`: the runtime graphics preset.

## Rules

- The rows are a user-requested non-vanilla addition. Document them as such.
- No hand-drawn rectangle. Use the authored OptionSet backdrop and the
  existing text/dropdown style.
- No per-dialog font override.
- A missing preset value is the default, with a stable fallback reason.
- Do not change the display settings behavior or the resolution list.
- The UI never reads NIF blocks. It composes through the existing panel path.

## Out of scope

- The 2015 in-world option tabs (`UI-027`).
- New post-process shaders or Bevy components (`SHADER-008`).
- Map-scene shader content (`GAME-014`).
- Per-map graphics overrides.

## Observable step

Open the login OptionSet. The panel shows the existing Fullscreen and
Resolution controls plus the graphics rows. Toggling Bloom or Color Grading
changes the 3D background immediately. A relaunch keeps the selection. A fixed
capture shows the panel with the rows and the applied state.

## Acceptance

- The OptionSet has the graphics rows and a master Post FX switch.
- Each row applies live through the typed preset.
- The settings round-trip through the profile store; a missing value uses the
  default.
- Fullscreen and Resolution keep their current behavior.
- A fixed capture and the layout/preset tests are attached.
- `tools/verify` is green.
