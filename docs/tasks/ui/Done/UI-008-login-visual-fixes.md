---
id: UI-008
title: Login screen visual fixes
category: ui
status: done
priority: p2
closed: 2026-12-05
depends_on: [F4-LOGIN, UI-002]
evidence:
  - game/src/menu/decor.rs
  - game/src/menu/layout.rs
  - game/src/menu/mod.rs
  - game/src/menu/panels.rs
  - game/src/menu/account.rs
acceptance:
  - the black band behind the publisher strips is gone and the scene shows through
  - the two grey strips above the ID and password fields are gone without changing the authored labels or input boxes
  - at 1024x768 and a wide window the input panel keeps the measured 4:3 right and bottom padding and follows the window edges
  - the publisher and aragon strips keep their authored scale and together stay anchored to the window bottom-right corner on resize
  - panel hit regions and typed text follow the moved panel
  - captures at 4:3 and 16:9 plus tools/verify are green
---

# UI-008 Login screen visual fixes

## Context

The account screen has four visual defects against the original 2015 client:

- A black canvas-width band sits behind the publisher strips. It is the
  explicit black quad in `decor::spawn` (`BAR_TOP..CANVAS.y`), not authored art.
- Two grey strips appear above the ID and password fields. They are the
  `ID` and `Password` shapes of `LoginInputPanel.nif`: authored input hit
  regions, not visible art. They must keep their hit rects but stop rendering.
- The input panel is fixed at the 1024x768 canvas origin. It must keep the
  measured 4:3 padding to the right and bottom window edges instead.
- The publisher/aragon licence strips sit at a fixed canvas height. They must
  keep their authored scale and order but stay at the window bottom-right
  corner.

## Scope

- Remove the black bar quad from `game/src/menu/decor.rs`.
- Exclude the `ID` and `Password` shapes from rendering while keeping their
  `Panel` bounds for click focus.
- Add a responsive bottom-right anchor for the input panel and the licence
  strips. Derive the offset from `window.size() - layout::CANVAS`; do not add
  new placement literals.
- Update panel bounds, hit testing and typed-text placement so they follow the
  responsive origin.
- Keep the licence textures at their authored scale and side-by-side order.

## Implementation

- `layout::anchor_offset(window)` returns `(window - CANVAS) * 0.5`. The UI
  camera is centred, so this world shift preserves the authored 4:3 right and
  bottom screen margins.
- `decor::spawn` no longer creates the black `BAR_TOP..CANVAS.y` quad.
  `Decor` keeps the Publisher/Aragon entities and `anchor_license` moves them
  as one pair to the window's bottom-right corner.
- `Panel` records its applied `offset`; `panel.shift` moves the canvas bounds
  and every shape rect. `panels::anchor_input_panel` moves the same entities
  and updates the panel so `account::pointer` and `account::sync_text` stay in
  sync.
- `ID` and `Password` are marked hit-only (`panels::is_hit_only_key`). They
  keep their rects for focus and text anchors, but are spawned hidden and
  `account::present` never shows them.

## Follow-up (2026-12-05)

The licence pair initially still touched the right window edge, while the
authored bottom padding is 18 px. `decor::license_anchor_offset` now insets the
pair by that same 18 px on windows with spare width, so the right and bottom
screen margins match and the Gamigo/OnsOn marks are no longer clipped. At the
authored 4:3 size there is no horizontal slack, so the authored edge stays.

## Out of scope

- NIF block semantics or changes to `fiesta-runtime`.
- New art or a full-width/stretched licence band.
- UI profiles and scaling (`UI-004`).
- World select, server list, loading screen and other UI slices.

## Verification

- Headless captures with the Legacy 2015 DE client:
  - 1024x768: no black band, no grey strips, the Publisher/Aragon band sits at
    the authored bottom edge.
  - 1280x720: no black band, no grey strips, the input panel keeps the same
    right and bottom screen margins, and the licence pair stays at the
    bottom-right window corner.
  - 1920x1080: the licence pair keeps equal 18 px right and bottom margins;
    the Gamigo and OnsOn marks are fully visible.
- `cargo test -p fiesta-game`: 24 passed. The new tests cover the anchor
  offset, right/bottom margin preservation, licence margins, hit-only input
  shapes and panel bounds after a shift.
- `tools/verify` green.
