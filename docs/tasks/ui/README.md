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
- The login input panel stays anchored to the bottom-right window edges. The
  publisher licence strip is left-bound, the aragon strip right-bound, and both
  render in front of the darkround vignette. The `ID`/`Password` hit regions no
  longer render as grey quads; the black publisher band is gone. Clicking the
  authored `ID` or `Password` region now focuses that field (`UI-014`).
- `WindowState.messages` feeds the typed prompt queue; the authored blue
  `Common/MessageWin.nif` window shows notice, confirm and choice prompts from
  the same modal (`UI-011`).
- The account and server-list screens carry the authored `Option.nif` button at
  the top-right edge. It opens `OptionSet.nif` for the pending fullscreen and
  resolution settings, applied through `GAME-012` (`UI-012`).
- `LoginServerList` hides the animated logo layer while the clouds and the rest
  of the login background keep animating (`UI-013`).
- Menu asset paths are resolved through the `MenuAssetId`/`MenuAssetMap`
  registry. `MENU_ASSET_TRACE=1` prints the ID, resolved path and source root.
- The startup splash uses `NowLoading.tga` plus `ProgressBar.tga`, fits 4:3
  with black bars and advances through the measured 10/20/70/90/100
  checkpoints. Each value is tied to a real account build stage; the account
  scene builds behind it and input is blocked until the splash is removed.
- Loading is split: the startup splash uses `NowLoading.tga` plus
  `ProgressBar.tga` (UI-010); map loading uses the per-zone image plus a
  `NowLoadingTextColor` reveal overlay (UI-003).
- The login menu is not script-driven. Its message window drains
  `WindowState.messages` when a script bridge resource is present; the in-world
  HUD remains the first full `WindowState` consumer.
- Character select and character create are multi-file compositions under
  `resmenu/charselect` and `resmenu/charcreate`. They are not implemented yet.
- Font: `crates/fiesta-font` parses TTF family names and
  `crates/fiesta-links` reads `FontSet.shn`, but the menu still uses Bevy's
  default font. `font.ini`, OS font lookup and the `rod.ttf` fallback are not
  implemented; `FONT-002` and `FONT-003` own them.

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
- `UI-011` system message and prompt window (Done).
- `UI-012` options button and OptionSet window (Done). Consumes `GAME-012`.
- `UI-013` hide the login logo on the server list (Done).
- `UI-014` focus login fields by click (Done).
- `UI-015` dialog backdrop and text parity (ToDo). Consumes `FONT-003`.
- `UI-016` OptionSet resolution dropdown and selection (ToDo). Consumes `GAME-012`.
- `UI-017` Exit and option scroll anchoring and activation (ToDo).
- `UI-018` server book fold alignment (ToDo).
- `UI-019` login field caret and click responsiveness (ToDo).
- `FONT-001` font runtime audit (Done).
- `FONT-002` font resolution and authored styles (ToDo).
- `FONT-003` authored text rendering and layout (ToDo).

## Open

- World select composition and its server book.
- Character select and character create.
- In-world HUD, inventory, quest windows and NPC dialog windows.
- UI scaling and the 2008 and 2005 profiles.
- Font INI parsing, client/OS font resolution and the `rod.ttf` fallback
  (`FONT-002`).
- Authored font rendering, size/outline fallbacks and UI text layout
  (`FONT-003`).
- Dialog backdrop/text parity against the original client (`UI-015`).
- OptionSet resolution dropdown and working selection (`UI-016`).
- Exit/option scroll anchoring and activation (`UI-017`).
- Server book fold alignment (`UI-018`).
- Login field caret and click responsiveness (`UI-019`).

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
