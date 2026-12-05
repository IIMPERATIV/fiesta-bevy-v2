---
id: UI-001
title: World select, character screens and in-world HUD audit
category: ui
status: todo
priority: p3
evidence:
  - docs/tasks/ui/Done/F4-login-account-screen.md
  - docs/generated/UI_WINDOW_XREFS-2015.md
acceptance:
  - every authored window in the 2015 menu, character screens and HUD is inventoried
  - each window is classified as implemented, missing or not in scope
  - the next UI slices are written as tasks
---

# UI-001 World select, character screens and in-world HUD audit

## Context

The account screen is done. World select, character select, character create
and the in-world HUD are not. The script state task already identified the HUD
windows as the first visible `WindowState` consumer.

## Scope

- Inventory `resmenu` windows and the 2015 `c*` window identifiers.
- Include `resmenu/charselect` and `resmenu/charcreate`.
- Map each window to a composition file and a runtime consumer.
- Separate menu windows from in-world HUD windows.
- Record which windows need script state.

## Acceptance

- A generated or hand-checked table lists every window and its state.
- The missing windows become individual tasks in `docs/tasks/ui/ToDo/`.
- No new UI code in this task.

## Out of scope

Implementation of any window. This is an audit task.
