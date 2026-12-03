---
id: UI-004
title: UI profiles and scaling
category: ui
status: todo
priority: p4
depends_on: [UI-001]
evidence:
  - docs/tasks/ui/Done/F4-login-account-screen.md
  - docs/generated/UI_WINDOW_XREFS-2015.md
  - docs/generated/UI_WINDOW_XREFS.md
acceptance:
  - 2008 and 2015 compositions never mix measured and fallback values
  - the canvas scales from 1024x768 without changing authored placement
  - a capture per profile shows the correct composition
---

# UI-004 UI profiles and scaling

## Context

`MENU_UI_PROFILE` selects the UI generation: `auto` and `2015` use the primary
2015 composition, `2008` parks the older account screen, and `2005` is
groundwork for the Shine-era profile. Values from different profiles must
never mix.

## Scope

- Finish the 2008 profile composition and its visual check.
- Decide whether the 2005 profile needs a composition or stays out of scope.
- Scale the authored 1024x768 canvas without moving authored placements.
- Keep measured and fallback values separate per profile.

## Acceptance

- A capture per active profile shows the correct composition.
- No profile reads a value measured from another binary.
- Scaling a wide window preserves the authored layout.

## Out of scope

- World select and the in-world HUD. They are `UI-001`.
- The loading screen. It is `UI-003`.
