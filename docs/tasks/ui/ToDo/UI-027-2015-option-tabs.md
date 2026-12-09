---
id: UI-027
title: 2015 in-world option tabs
category: ui
status: todo
priority: p3
depends_on: [UI-001, UI-012]
evidence:
  - docs/generated/UI_WINDOW_INVENTORY-2015.md
  - game/src/menu/options.rs
  - docs/tasks/ui/Done/UI-012-options-button-and-window.md
acceptance:
  - Option_Common, Option_Graphic, Option_Sound, Option_System and Option_UISetting compose from the 2015 resmenu/game NIFs
  - the tabs are reachable from the in-game main menu
  - the login OptionSet stays the COMPACT fallback; the two profiles never mix assets
  - the authored option bars bind to typed settings and a fixed capture shows the tabs
  - tools/verify is green
---

# UI-027 2015 in-world option tabs

## Context

`UI-012` implements the login `Option.nif`/`OptionSet.nif` from COMPACT. The
2015 DE profile does not ship those files; it ships
`game/Option_Common.nif`, `Option_Graphic.nif`, `Option_Sound.nif`,
`Option_System.nif` and `Option_UISetting.nif` instead. The current port
therefore has a documented COMPACT fallback, not the 2015 in-world option
surface.

## Scope

- Compose the five 2015 option tabs and the authored option bars.
- Open the tabs from the in-game main menu.
- Bind the sound and graphic bars to typed settings; keep the login
  `OptionSet` as the COMPACT fallback.
- Add a fixed capture and tests for the tab switching.

## Out of scope

- The login `OptionSet` and resolution dropdown (`UI-012`/`UI-016`).
- Persisting the options beyond the existing local settings work.
- The 2008 profile.

## Acceptance

- The 2015 option tabs compose and are reachable in game.
- The login OptionSet still starts on the 2015 profile without mixing assets.
- A missing tab or option bar is a typed error or a marked fallback.
- `tools/verify` is green.
