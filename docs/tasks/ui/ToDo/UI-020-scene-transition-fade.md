---
id: UI-020
title: Scene transition black fade
category: ui
status: todo
priority: p2
depends_on: []
evidence:
  - game/src/menu/decor.rs
  - game/src/menu/mod.rs
  - game/src/menu/account.rs
  - game/src/menu/options.rs
  - crates/fiesta-runtime/src/scene_events.rs
acceptance:
  - a full-screen black overlay fades in before a scene transition and fades out after the new scene is ready
  - the fade covers account to server list, server list to world/character select, character select to map, and map to map through the loading screen
  - the overlay renders above the vignette, panels and dialogs on the topmost UI layer
  - the fade duration is configurable; an unauthored duration is a marked fallback, not a hidden constant
  - a typed setting enables or disables the fade and is exposed in the OptionSet options window
  - the feature is documented as a user-requested non-vanilla aesthetic addition
  - no per-scene or per-transition branch is added; tools/verify is green
---

# UI-020 Scene transition black fade

## Context

**This is a user-requested, non-vanilla aesthetic addition.** The original
client has no black fade between scenes; the user finds it fitting for the
game and wants it. It is deliberately documented as a deviation from vanilla
so it is never mistaken for a fidelity task. Because it is toggleable, a
vanilla-purist run can switch it off again.

The account menu already renders a full-screen vignette overlay
(`darkround.tga`, `UI-002`) on a dedicated UI camera layer. Scene transitions
are typed state changes: `Screen::Account` / `Screen::ServerList` in
`account.rs`, `StartupPhase` in `mod.rs`, and the `AccountReady` event in
`fiesta-runtime::scene_events`. A transition fade is a full-screen black quad
whose alpha animates across these transitions. It composes; it reads no NIF or
SHN blocks.

## Scope

- Add a full-screen black overlay quad on the topmost UI layer, above the
  vignette, panels and dialogs. Follow the `UI-002` vignette overlay pattern.
- Fade the overlay in before a transition begins and out after the target
  scene is ready. The overlay is fully opaque while the scene is swapped, so
  no pop or gray frame is visible.
- Hook the fade to the typed scene transitions:
  - account to server list and back
  - server list to world/character select
  - character select to map through the loading screen
  - map to map reloads
  Keep the hook generic; do not branch per scene.
- Expose the fade duration as a typed setting. If the original has no authored
  duration, use a marked fallback (`FallbackReason`), not a hidden constant.
- Add a typed enable/disable setting for the fade and surface it in the
  `OptionSet` options window (`UI-012`/`UI-016`) as a toggle. The setting
  persists through the existing local profile.
- When disabled, transitions happen immediately with no overlay, preserving
  the current behaviour.
- Document the non-vanilla provenance in the code comment and the task.
- Add a fixed-capture test: the overlay is opaque mid-transition and gone
  after the fade completes; the toggle disables it.

## Acceptance

- A black fade covers the viewport during scene transitions and reveals the
  new scene.
- The fade works across account, server list, character select and the map
  loading screen without a per-scene branch.
- The overlay sits above all other UI.
- The duration is configurable and any default is a marked fallback.
- A settings toggle in the options window turns the fade on and off; off
  reproduces the previous direct transition.
- The feature is marked as a user-requested non-vanilla addition.
- `tools/verify` is green.

## Out of scope

- Per-scene custom transitions (cross-fade, wipe, slide).
- Audio ducking or stingers during the fade (`AUDIO-*`).
- The loading screen content and progress bar (`UI-003`, `UI-010`).
- Fullscreen/resolution behaviour (`GAME-012`).
- In-world HUD transitions (`UI-001`).

## Implementation status

Started (2026-12-08). `game/src/menu/transition.rs` owns the overlay and fade
state:

- `TransitionFade` has `enabled`, a `ValueSource<f32>` duration (default 0.30
  with `FallbackReason::NoAuthoredUnit`), `FadePhase::{Idle,Out,In}`, alpha and
  the overlay entity. `advance` is the pure step; `drive_fade` applies the
  pending screen while the overlay is opaque.
- `Account.pending_screen` is the generic transition hook. Account -> server
  list uses it now; `transition::request_screen` is the public entry point for
  the future server-list -> character-select and map transitions.
- The overlay is a full-screen UI node with `ZIndex(1000)`, above the vignette,
  panels and dialogs. `MENU_FADE_PIN=1` produces the opaque capture; the normal
  fade reveals the server list.
- The OptionSet window has a `Fade: On/Off` row; clicking it toggles the typed
  setting. `MENU_FADE=0` disables it, `MENU_FADE_SECONDS` changes the duration.
- The Exit and Option scrolls stay visible during the fade.

Remaining acceptance items: character-select/map transitions do not exist in
the menu-only build yet; persistence through the local profile is not wired
(the profile store is GAME-003). The task stays in `ToDo` for those slices.
The feature is explicitly marked as a user-requested non-vanilla addition.
