---
id: UI-023
title: Character information, title and class windows
category: ui
status: todo
priority: p3
depends_on: [UI-001, UI-005]
evidence:
  - docs/generated/UI_WINDOW_INVENTORY-2015.md
  - crates/fiesta-runtime/src/script_bridge.rs
acceptance:
  - ChrStatus, CharTitle, StatTitle, ClassChange and RevivalMenu compose from the 2015 resmenu/game NIFs
  - the CharWin and CharInfoView script state opens the authored stats window
  - title, stat title, class change and rebirth/revive actions are wired to their authored panels
  - a fixed capture shows the windows and tools/verify is green
---

# UI-023 Character information, title and class windows

## Context

The 2015 client has separate character information surfaces beyond the select
screen: `ChrStatus.nif`, `CharTitle.nif`, `StatTitle.nif`,
`ClassChangeWin.nif` and `RevivalMenu.nif`. The port has the select and create
tasks (`UI-005`/`UI-006`) but no character information composition.

## Scope

- Compose the authored character information windows.
- Bind `WindowId::CharWin` and `WindowId::CharInfoView` to the stats surface.
- Wire the title, stat title, class change and rebirth/revive actions.
- Reuse the shared scene runtime and the menu asset registry.
- Add a fixed capture and tests for the open/close state.

## Out of scope

- Character select composition and slot list (`UI-005`).
- Character create (`UI-006`) and preview (`UI-007`).
- Equipment rules and character persistence (`game/`).

## Acceptance

- The authored windows compose and match the 2015 layout.
- The script state opens and closes the correct surface.
- A missing character or class is a typed error or a marked fallback.
- `tools/verify` is green.
