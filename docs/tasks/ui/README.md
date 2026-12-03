# UI category

## Current state

- The account screen is implemented in `game/src/menu/` for the 2015 profile.
- Authored panels: `LoginInputPanel.nif`, `LoginServerList.nif`, `Exit.nif`,
  `SpawnAppsButton.nif`, plus `LoginBackground.nif`.
- Placement is measured, not guessed. `MENU_UI_PROFILE=2008` parks the older
  composition.
- The first visible `WindowState` consumer is the in-world HUD, not the login
  menu. The login menu is not script-driven.

## Open

- World select composition and its server book.
- In-world HUD, inventory, quest windows and NPC dialog windows.
- UI scaling and the 2008 and 2005 profiles.

## Rules

- UI code composes. It does not read NIF blocks. `tools/check_game_layering`
  enforces this.
- Every placement is measured or a marked fallback. No literals.
