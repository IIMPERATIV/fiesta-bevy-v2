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
  `Decor` keeps Publisher and Aragon as separate strips; `anchor_license`
  gives each its own screen corner (Publisher left, Aragon right).
- `Panel` records its applied `offset`; `panel.shift` moves the canvas bounds
  and every shape rect. `panels::anchor_input_panel` moves the same entities
  and updates the panel so `account::pointer` and `account::sync_text` stay in
  sync.
- `ID` and `Password` are marked hit-only (`panels::is_hit_only_key`). They
  keep their rects for focus and text anchors, but are spawned hidden and
  `account::present` never shows them.

## Follow-up (2026-12-05): licence corners and vignette order

The pair anchor was replaced by per-strip corners:

- `Publisher.tga` (gamigo in 2015) is left-bound to the left screen edge.
- `aragon.tga` (OnsOn in 2015, gamigo in COMPACT) is right-bound to the right
  screen edge. Each strip uses its own texture height, so Compact's 512x64
  aragon content sits above the bottom instead of being clipped.
- The vignette now has its own camera and render layer before the UI camera, so
  the login panel, licence strips and panel textures always render in front of
  `darkround.tga`.

## Out of scope

- NIF block semantics or changes to `fiesta-runtime`.
- New art or a full-width/stretched licence band.
- UI profiles and scaling (`UI-004`).
- World select, server list, loading screen and other UI slices.

## Verification

- Headless captures with the Legacy 2015 DE and COMPACT clients:
  - 2015 DE: gamigo sits at the left screen corner, OnsOn at the right corner.
  - COMPACT: the gamigo/aragon strip is right-bound and fully visible; its
    content is no longer clipped below the window.
  - The login panel, licence strips and panel textures render in front of the
    darkround vignette.
- `cargo test -p fiesta-game`: 36 passed. The tests cover the anchor offset,
  licence strip centres, hit-only input shapes and panel bounds after a shift.
- `tools/verify` green.
