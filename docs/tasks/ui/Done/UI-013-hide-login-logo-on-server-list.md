---
id: UI-013
title: Hide the login logo on the server list
category: ui
status: done
priority: p3
closed: 2026-12-08
depends_on: [UI-008]
evidence:
  - game/src/menu/account.rs
  - game/src/menu/scene.rs
acceptance:
  - the Fiesta logo billboards are hidden while the server-list screen is active
  - the rest of the login background stays visible and keeps animating
  - returning to the account screen restores the logo
  - the UI asks the scene for a typed layer or anchor; game/ adds no NIF block read and no name substring branch
  - a test covers the account to server-list transition in both directions
  - a fixed capture shows the server list without the logo; tools/verify is green
---

# UI-013 Hide the login logo on the server list

## Context

`LoginBackground.nif` contains the animated Fiesta logo billboards
(`logo01`, `logo01_ori`) in the same scene as the clouds. When the account
screen switches to `Screen::ServerList`, `visible()` swaps the authored panels
but the background scene keeps rendering, so the logo stays on screen behind
`LoginServerList`. The original hides the logo on the server list.

`game/src/menu/scene.rs` already tracks billboards by entity and name and
scales the logo through a marked visual fallback. That name check exists for
the whole login background; it must not grow into a per-screen hide branch in
`game/`.

## Scope

- Confirm on the original client whether only the logo hides or the whole
  backdrop changes. Record the result; if it is unproven, use the logo-only
  behavior the user reported and mark it.
- Expose the logo as a typed scene layer or anchor from the runtime/scene
  layer, for example a `LoginBackdropLayer::Logo` visibility handle. The scene
  owns the mapping from the authored node names to the layer.
- On `Screen::ServerList`, hide the logo layer. On `Screen::Account`, show it.
  Keep every other background node and its animation untouched.
- Do not add `contains("logo")` or a NIF path check to `account.rs`.
- Add a test for the transition in both directions and one fixed capture of
  the server list.

## Acceptance

- The server list renders without the Fiesta logo.
- The clouds and every other background part still render and animate.
- Returning to the account screen shows the logo again.
- `game/` contains no raw NIF access and no per-screen name substring.
- `tools/verify` is green.

## Out of scope

- The world-select composition (`UI-001`).
- Login background lighting, texture filtering (`IMAGE-002`) or billboard
  math.
- Hiding the publisher or aragon strips.

## Result

Implemented (2026-12-08). The login background owns a typed layer:

- `LoginBackdropLayer` maps the authored billboard nodes `logo01` and
  `logo01_ori` to `Logo`; every cloud plane is `Other`.
- The layer is carried by the rigid/skinned scene parts, and `scene::animate`
  multiplies the authored visibility with `layer_visible_on(layer, screen)`.
  `Screen::ServerList` hides the logo, `Screen::Account` leaves it visible.
- The clouds and every other part keep their authored animation and culling.
  The layer mapping lives in `scene.rs`; `account.rs` only changes the screen
  and contains no name substring.
- The 2015 client could not be observed switching screens offline; the
  logo-only behavior comes from the user report and stays the documented
  behavior.

## Verification

- `cargo test -p fiesta-game`: 65 passed. Tests cover the logo/cloud layer
  mapping, both screen directions and a guard that `account.rs` contains no
  `logo` substring.
- Capture: `screenshots/ui013-server-list-1024x768.png` shows the server list
  with the clouds behind it and no Fiesta logo; the account capture
  `screenshots/ui012-option-button-1024x768.png` still shows the logo.
- `tools/verify` is green.
