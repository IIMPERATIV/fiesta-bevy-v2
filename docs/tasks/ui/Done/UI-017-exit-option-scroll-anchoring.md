---
id: UI-017
title: Exit and option scroll anchoring and activation
category: ui
status: done
priority: p2
closed: 2026-12-08
depends_on: [UI-012]
evidence:
  - game/src/menu/account.rs
  - game/src/menu/options.rs
  - game/src/menu/layout.rs
  - game/src/menu/panels.rs
acceptance:
  - the Exit and Option scroll buttons are anchored at the authored top-right screen edge, not in the middle of the canvas
  - both buttons are visible on the account and server-list screens without pressing a key first
  - clicking the Exit scroll opens the exit dialog immediately; Escape is a keyboard shortcut, not the only trigger
  - clicking the Exit scroll in the exit dialog confirms the exit action
  - the buttons keep their authored hover and pressed states
  - no per-screen coordinate literal is added; the anchor is measured or a marked fallback
  - tools/verify is green
---

# UI-017 Exit and option scroll anchoring and activation

## Context

The Exit and Option scroll buttons (`Option.nif` shapes and the exit scroll)
are currently placed in the middle of the canvas instead of anchored at the
top-right screen edge. The reported capture shows the scroll sitting next to
the logo and a red arrow pointing to the intended top-right corner.

The reported behaviour also notes that the Exit button does not work and that
it only appears after pressing Escape. In the current code
`account.exit_open` is set from the Escape key on the server-list screen; the
Exit scroll action path does not open the dialog on click.

## Scope

- Move the Exit and Option scroll buttons to the authored top-right screen
  anchor, replacing the current middle-of-canvas placement. Use the measured
  authored anchor or a marked `UiPlacementUnproven` fallback.
- Show both buttons on the account and server-list screens without requiring
  Escape or any other key first.
- Wire the Exit scroll click to open the exit dialog (`Account.exit_open`),
  matching the original trigger. Escape stays as a keyboard shortcut.
- Wire the Exit scroll inside the exit dialog to confirm the exit action;
  verify the current action mapping for the reported non-functional click.
- Keep the authored hover and pressed states (`OptionNor`/`OptionOver`/
  `OptionClick`, `BtnNor`/`BtnOver`/`BtnClick`).
- Test the anchoring, the visibility rule and the click-to-open transition
  without a real window.

## Acceptance

- Both scroll buttons sit at the authored top-right edge on the account and
  server-list screens.
- Clicking Exit opens the exit dialog immediately; clicking it in the dialog
  exits.
- Escape remains a keyboard shortcut but is no longer the only trigger.
- No per-screen coordinate literal exists in `game/`.
- `tools/verify` is green.

## Out of scope

- The exit dialog composition (`Exit.nif` is already composed).
- The resolution dropdown (`UI-016`).
- The in-world HUD buttons (`UI-001`).
- The startup splash (`UI-010`).

## Result

Implemented (2026-12-08). `Exit.nif` is a single `108x75` scroll button, not a
multi-button dialog. It is the top scroll of the right-edge stack:

- The scrolls use a window-relative top-right anchor, not fixed canvas
  coordinates. At 1920x1080 they sit at the screen corner instead of beside
  the logo.
- `Exit` is on top and `Option` sits below it, with a 4 px authored-stack gap
  (`EXIT_ORIGIN` y=0, `OPTION_ORIGIN` y=79). `OptionSet.nif` opens below the
  Option scroll, right-aligned to the screen edge (`OPTION_SET_ORIGIN`).
- Both scrolls are visible on the account and server-list screens without
  Escape or any other key. They stay visible while the OptionSet or message
  modal is open; the modal input block still owns the pointer.
- Clicking the Exit scroll (`Cancel` shapes) sends `LoginEvent::Quit`; Escape
  on the server list is the keyboard shortcut. The `Quit` button in the input
  panel also exits.
- The authored `CancelNor`/`CancelOver`/`CancelClick` and `OptionNor`/
  `OptionOver`/`OptionClick` states remain in use.

## Verification

- `cargo test -p fiesta-game`: 90 passed. Tests cover the top-right window
  offset, the vertical scroll stack, the OptionSet anchor and the `Cancel`
  quit action.
- Captures: `screenshots/ui017-account-1024x768.png`,
  `screenshots/ui017-server-1024x768.png` and the 1920x1080 check
  `screenshots/ui-fix-account-1920x1080.png`.
- `tools/verify` is green.
