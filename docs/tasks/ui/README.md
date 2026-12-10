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
  authored `ID` or `Password` region focuses that field on the first click and
  shows a blinking caret (`UI-014`, `UI-019`).
- `WindowState.messages` feeds the typed prompt queue; the authored blue
  `Common/MessageWin.nif` window shows notice, confirm and choice prompts from
  the same modal (`UI-011`). The dialog text uses the measured UI font; the
  side-by-side against the original prompt is still open (`UI-015`).
- The account and server-list screens carry the authored `Exit.nif` and
  `Option.nif` scrolls stacked at the window's top-right corner. Exit is on
  top, Option below; `OptionSet.nif` opens below the Option scroll and the
  scrolls stay visible while it is open (`UI-012`, `UI-017`).
- The OptionSet resolution control is a field with the authored arrow and a
  clean text dropdown with a silver border, gray backdrop and white text; it
  lists the GAME-012 monitor resolutions and applies the selected mode,
  including exclusive-fullscreen DSR modes (`UI-016`). The 2015 profile skips
  the COMPACT `Option.nif`/`OptionSet.nif` assets; its in-world tabs are
  `UI-027`.
- A user-requested non-vanilla black fade covers splash -> account now; the
  account -> server-book swap stays direct. Character select, character create
  and map loading extend the same `FadeTarget` enum (`UI-020`). The OptionSet
  has a `Fade: On/Off` toggle.
- `LoginServerList` hides the animated logo layer while the clouds and the rest
  of the login background keep animating (`UI-013`). The book is centred on its
  authored page fold, not the texture bounds (`UI-018`).
- Menu asset paths are resolved through the `MenuAssetId`/`MenuAssetMap`
  registry. `MENU_ASSET_TRACE=1` prints the ID, resolved path and source root.
- The startup splash uses `NowLoading.tga` plus `ProgressBar.tga`, fits 4:3
  with black bars and advances through the measured 10/20/70/90/100
  checkpoints. It holds at 0% for 3 s before the build and at 100% for 3 s
  before the UI-020 fade (user override, env-tunable). Each value is tied to a
  real account build stage; input is blocked until the splash is removed.
- Loading is split: the startup splash uses `NowLoading.tga` plus
  `ProgressBar.tga` (UI-010); map loading uses the per-zone image plus a
  `NowLoadingTextColor` reveal overlay (UI-003).
- The login menu is not script-driven. Its message window drains
  `WindowState.messages` when a script bridge resource is present; the in-world
  HUD remains the first full `WindowState` consumer.
- Character select is implemented as a multi-file composition under
  `resmenu/charselect`: `selectBack.nif`, `SelectCam_4_3.nif` /
  `SelectCam_16_9.nif`, `SelectPanel.nif`, `CharacterGlowall.nif` and
  `fairy.nif` (`UI-005`). The camera variant follows the window aspect; the
  four-slot `CharacterStore` is seeded with `MENU_CHARACTERS`, and enter/delete
  emit `CharSelectEvent`. The owner accepted the composition and both camera
  variants on 2026-12-10; the committed capture requirement is waived. The
  typed scene-ready event moved to `AUDIO-009`. Character create (`UI-006`) and
  preview (`UI-007`) are not implemented yet.
- The 2015 window inventory is generated from the 260 identifiers:
  `docs/generated/UI_WINDOW_INVENTORY-2015.md`. It classifies 8 implemented,
  113 missing and 110 out of scope, and maps the 29 `c*` API tokens to their
  target windows. The audit is `UI-001`; the missing slices are `UI-022` to
  `UI-027`.
- Font: `crates/fiesta-font` reads TTF family/subfamily names,
  `crates/fiesta-links` reads `FontSet.shn`, and `game/src/menu/font.rs`
  resolves `font.ini`, client roots, OS fonts and the marked `rod.ttf`
  fallback. The menu UI overlays use the user-requested **Verdana Bold
  13 px, white** override; `FS_Size` and the `font.ini` flag stay marked
  `FONT_INI_UNPROVEN`.
- Font selection: the client uses a 7-entry descriptor table (14/400,
  14/700, 14/400, 15/700, 15/400, 24/400, 24/700) plus the two `FontSet`
  overrides (`FS_NamePanel`, `FS_GM`); index 1 is patched to `verdanab`
  14/400. The static anchors and the runtime hook plan are in
  `docs/research/font-selection.md` (`FONT-004`).

## Tasks

- `UI-001` server select, character screens and in-world HUD audit (Done).
- `UI-002` menu viewport and vignette (Done).
- `UI-003` authored map loading screen (ToDo).
- `UI-004` UI profiles and scaling (ToDo).
- `UI-005` character select screen (Done; user sign-off 2026-12-10).
- `UI-006` character create screen (ToDo).
- `UI-007` character preview (ToDo).
- `UI-008` login screen visual fixes (Done).
- `UI-009` logical menu asset IDs (Done).
- `UI-010` startup loading screen (Done).
- `UI-011` system message and prompt window (Done).
- `UI-012` options button and OptionSet window (Done). Consumes `GAME-012`.
- `UI-013` hide the login logo on the server list (Done).
- `UI-014` focus login fields by click (Done).
- `UI-015` dialog backdrop and text parity (ToDo; implementation complete,
  side-by-side visual sign-off open). Consumes `FONT-003`.
- `UI-016` OptionSet resolution dropdown and selection (Done). Consumes `GAME-012`.
- `UI-017` Exit and option scroll anchoring and activation (Done).
- `UI-018` server book fold alignment (Done).
- `UI-019` login field caret and click responsiveness (Done).
- `UI-020` scene transition black fade (ToDo; splash -> account and OptionSet
  toggle implemented; character/map boundaries pending). User-requested
  non-vanilla addition.
- `UI-021` cursor system and UI cursors (ToDo). Loads the authored `.cur` set
  and the UI cursor states; world/item cursors are `GAME-013`.
- `UI-022` in-world HUD core (ToDo). Consumes `UI-001` and `GAME-007`.
- `UI-023` character information, title and class windows (ToDo).
- `UI-024` skills and quick slots (ToDo).
- `UI-025` quests, collecting and NPC dialog (ToDo).
- `UI-026` items, shops and trade (ToDo).
- `UI-027` 2015 in-world option tabs (ToDo). Consumes `UI-012`; the login
  OptionSet stays the COMPACT fallback.
- `UI-028` graphics options in the OptionSet (ToDo). Consumes `SHADER-008`;
  Bloom, Color Grading, the effect stack and the tonemapping A/B live where
  Fullscreen and Resolution already are.
- `FONT-001` font runtime audit (Done).
- `FONT-002` font resolution and authored styles (Done).
- `FONT-003` authored text rendering and layout (Done).
- `FONT-004` font role matrix and generic resolution (blocked: static audit
  and probes done; the runtime walkthrough needs a runnable client). Decodes
  the client index table and the `FontSet` overrides, then resolves a typed
  `FontRole` catalog. The user Tahoma override stays a separate authored
  layer.

## Open

- In-world HUD, character information, inventory, skills, quests and shops
  (`UI-022` to `UI-026`); the window inventory is
  `docs/generated/UI_WINDOW_INVENTORY-2015.md`.
- Character create (`UI-006`) and preview (`UI-007`). The character-select
  composition is Done; `AUDIO-009` owns its scene-ready trigger.
- Scene transition black fade at the character-select, character-create and
  map-loading boundaries plus persistence (`UI-020`; splash -> account is
  implemented).
- Graphics options in the login OptionSet (`UI-028`; depends on
  `SHADER-008`).
- Font role matrix and generic resolution (`FONT-004`; blocked on a runnable
  client; the static audit and probes are done). The measured client index
  table and the Tahoma override are separate layers.
- The 2015 in-world option tabs (`UI-027`); the login OptionSet is the
  COMPACT fallback.
- UI scaling and the 2008 and 2005 profiles (`UI-004`).

## Rules

- UI code composes. It does not read NIF blocks. `tools/check_game_layering`
  enforces this.
- NIF block semantics stay in `nif`. UI owns layout, screens, windows, input
  and transitions, including character select and create. A menu capture is
  evidence, not a UI task.
- Every placement is measured or a marked fallback. No literals.
- Loading screen paths come from map data, never from per-map literals.
- Font metrics are authored, measured or marked `FONT_INI_UNPROVEN`.
- No calibrated font size.
- Websearch may be used for Bevy UI and accessibility references, not as
  evidence for authored layout. Cite the URL; never copy game code or assets.
