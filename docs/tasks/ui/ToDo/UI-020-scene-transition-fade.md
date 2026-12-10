---
id: UI-020
title: Scene transition black fade
category: ui
status: todo
priority: p2
depends_on: []
evidence:
  - game/src/menu/transition.rs
  - game/src/menu/startup.rs
  - game/src/menu/mod.rs
  - game/src/menu/account.rs
  - game/src/menu/options.rs
  - crates/fiesta-runtime/src/scene_events.rs
acceptance:
  - a full-screen black overlay fades in before a scene transition and fades out after the new scene is ready
  - the fade covers splash to account now; the character-select scene exists
    (`UI-005`) and its fade target, character create and map loading are the
    remaining boundaries; it does not run between account and server list
  - the overlay renders above the startup splash, the vignette, panels and dialogs on its own camera layer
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
are typed state changes: `StartupPhase` in `mod.rs`, `Screen::Account` /
`Screen::ServerList` in `account.rs`, and the `AccountReady` event in
`fiesta-runtime::scene_events`. A transition fade is a full-screen black quad
whose alpha animates across these transitions. It composes; it reads no NIF or
SHN blocks.

The user explicitly wants the fade on the scene boundaries **splash -> account,
login/server book -> character select, character select <-> character create,
and map loading -> gameplay**, not between the account and server-book screens.
The server book stays a direct swap.

## Scope

- Add a full-screen black overlay quad on its own camera layer above the
  startup splash (`order 4`), the text camera (`order 3`), the panels (`order 2`)
  and the vignette (`order 1`). It therefore covers every menu layer, including
  dialogs.
- Fade the overlay in before a transition begins and out after the target
  scene is ready. The overlay is fully opaque while the scene is swapped, so
  no pop or gray frame is visible.
- Hook the fade to the requested typed scene transitions:
  - splash to account
  - login/server book to character select
  - character select to character create and back
  - character select and map loading to gameplay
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

- A black fade covers the viewport during the requested scene transitions and
  reveals the new scene.
- The fade works on splash -> account now and on character select, character
  create and map loading as those scenes land, without a per-scene branch.
- The overlay sits above all other menu layers.
- The duration is configurable and any default is a marked fallback.
- A settings toggle in the options window turns the fade on and off; off
  reproduces the previous direct transition.
- The feature is marked as a user-requested non-vanilla addition.
- `tools/verify` is green.

## Out of scope

- Per-scene custom transitions (cross-fade, wipe, slide).
- A fade between account and server list; the user wants that swap direct.
- Audio ducking or stingers during the fade (`AUDIO-*`).
- The loading screen content and progress bar (`UI-003`, `UI-010`).
- Fullscreen/resolution behaviour (`GAME-012`).
- In-world HUD transitions (`UI-001`).

## Implementation status

Started (2026-12-08). `game/src/menu/transition.rs` owns the overlay and fade
state:

- `TransitionFade` has `enabled`, a `ValueSource<f32>` duration (default 0.30
  with `FallbackReason::NoAuthoredUnit`), `FadePhase::{Idle,Out,In}`, alpha,
  the overlay entity, its material and the pending `FadeTarget`. `advance` is
  the pure step; `drive_fade` applies the pending target while the overlay is
  opaque.
- `FadeTarget::StartupToAccount` is the first real target: `spawn_menu_text`
  arms the 100% hold, `startup::tick` requests the fade when it elapses, and
  `drive_fade` calls `startup::finish` while the screen is black. Character
  select, character create and map loading extend the same enum.
- The overlay is a full-screen mesh quad on its own orthographic camera
  (`order 5`, render layer 5), so it renders above the startup splash and every
  menu layer. It is not a Bevy UI node; the startup camera clears black above
  the UI cameras, which a UI node cannot cover.
- Account -> server list stays a direct `account.screen` change. There is no
  fade request for it.
- The OptionSet window has a `Fade: On/Off` row; clicking it toggles the typed
  setting. `MENU_FADE=0` disables it, `MENU_FADE_SECONDS` changes the duration,
  `MENU_FADE_PIN=1` holds the overlay opaque for the fixed capture.
- The Exit and Option scrolls stay visible during the fade.

Remaining acceptance items: the character-select scene now exists (`UI-005`,
2026-12-10), but `FadeTarget` still only has `StartupToAccount`; the
login/server-book -> character-select boundary is not wired. Character create
and map loading do not exist in the menu-only build yet. Persistence through
the local profile is not wired (the profile store is `GAME-003`). The task
stays `todo` for those code slices. The feature is explicitly marked as a
user-requested non-vanilla addition.
