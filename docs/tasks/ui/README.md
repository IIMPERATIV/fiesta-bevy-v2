# UI category

## Sub-areas

- Menus, HUD, loading screens and window state.
- Font: `fiesta-font`, font INI, runtime text rendering and UI text layout.

## Current state

- The account screen is implemented in `game/src/menu/` for the 2015 profile.
- Authored panels: `LoginInputPanel.nif`, `LoginServerList.nif`, `Exit.nif`,
  `SpawnAppsButton.nif`, plus `LoginBackground.nif`.
- Placement is measured, not guessed. `MENU_UI_PROFILE=2008` parks the older
  composition.
- The menu viewport keeps the authored 4:3 horizontal FOV on wide windows.
  The darkround vignette stretches to the window edges.
- The login input panel and the publisher licence strips stay anchored to the
  bottom-right window edges. The `ID`/`Password` hit regions no longer render
  as grey quads; the black publisher band is gone.
- Menu asset paths are resolved through the `MenuAssetId`/`MenuAssetMap`
  registry. `MENU_ASSET_TRACE=1` prints the ID, resolved path and source root.
- The startup splash uses `NowLoading.tga` plus `ProgressBar.tga`, fits 4:3
  with black bars and advances through the measured 10/20/70/90/100
  checkpoints. Each value is tied to a real account build stage; the account
  scene builds behind it and input is blocked until the splash is removed.
- Loading is split: the startup splash uses `NowLoading.tga` plus
  `ProgressBar.tga` (UI-010); map loading uses the per-zone image plus a
  `NowLoadingTextColor` reveal overlay (UI-003).
- The first visible `WindowState` consumer is the in-world HUD, not the login
  menu. The login menu is not script-driven.
- Character select and character create are multi-file compositions under
  `resmenu/charselect` and `resmenu/charcreate`. They are not implemented yet.
- Font: `crates/fiesta-font` parses TTF. The old font modules were removed
  with the game-crate reset. The menu currently has no authored font path.

## Tasks

- `UI-001` world select, character screens and in-world HUD audit (ToDo).
- `UI-002` menu viewport and vignette (Done).
- `UI-003` authored map loading screen (ToDo).
- `UI-004` UI profiles and scaling (ToDo).
- `UI-005` character select screen (ToDo).
- `UI-006` character create screen (ToDo).
- `UI-007` character preview (ToDo).
- `UI-008` login screen visual fixes (Done).
- `UI-009` logical menu asset IDs (Done).
- `UI-010` startup loading screen (Done).
- `FONT-001` font runtime audit (ToDo).

## Open

- World select composition and its server book.
- Character select and character create.
- In-world HUD, inventory, quest windows and NPC dialog windows.
- UI scaling and the 2008 and 2005 profiles.
- Font INI parsing, runtime text rendering and UI text layout.

## Rules

- UI code composes. It does not read NIF blocks. `tools/check_game_layering`
  enforces this.
- NIF block semantics stay in `nif`. UI owns layout, screens, windows, input
  and transitions, including character select and create. A menu capture is
  evidence, not a UI task.
- Every placement is measured or a marked fallback. No literals.
- Loading screen paths come from map data, never from per-map literals.
- Font metrics are authored or marked `FONT_INI_UNPROVEN`.
- No calibrated font size.
- Websearch may be used for Bevy UI and accessibility references, not as
  evidence for authored layout. Cite the URL; never copy game code or assets.
