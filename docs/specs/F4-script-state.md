# F4/S4a: script state binding

Stand: 2026-12-02. Follows `F4-script-bridge.md` (S0-S3) and closes the state
half of S4. The tutorial flow itself (S4b) stays open.

## 1. Measured basis

- `crates/fiesta-script/src/host.rs` maps **98** measured `c*` names to typed
  `EngineFn` variants. `docs/research/lua-api.md` lists them; the count is the
  enum, not a sample.
- `Tutorial.script` `Main` emits **22** calls at startup. Measured with
  `--menu --script --debug` on the installed 2015 client:
  `cTutorialEnable`, `cShowBasicInfo`, `cShowHelpWin`, `cShowAnnounceWin`,
  `cShowQuestNewsWin`, `cShowMiniMapSideWin`, `cEnablePlayGuide`,
  `cShowNPCName`, `cHideNewbieToolTip`, the four `cSetLock*` calls,
  `cSetHideQuestGiveUp`, six `cShowGroundObject("GuideArrow_N", false)` and
  `cLoadChar`.
- Authored window-name tokens used by the scripts: `CHARINFOWIN`,
  `FREESTATVIEW`, `FULLMAP`, `MINIHOUSEMENU`, `NPCDIALOG`, plus the `cIsOpen*`
  window names.
- The login menu is not script-driven. `docs/research/client-binaries.md`
  records `MainMenuWin` and the other menu classes as C++ (`Fiesta.bin`), and
  the tutorial's `cBlinkMainMenu` targets the **in-world** main menu. A visible
  login-menu blink would therefore be an invented mapping, not a port. The
  first visible consumer of `WindowState` is the in-world HUD (`resmenu/game`,
  e.g. `QuestWin.nif`, `QuestNewsWin.nif`, `NPCDialog.nif`), which arrives with
  the inventory and quest scenes.

## 2. Definition of done

1. `WindowState` carries typed `WindowId` and `MenuId` values, not raw script
   strings.
2. Every measured call is classified. `apply_engine_call` matches by
   `EngineFn`, never by string prefix, and never ends in an empty arm. An
   unclassified call is `ScriptError::UnsupportedCall`.
3. Queries (`cGet*`, `cIs*`) are answered from a `ScriptWorld` snapshot. A
   query without backing state is `ScriptError::MissingWorldState`, never a
   silent `0`.
4. A scene can bind one authored surface with `ScriptWindow(WindowId)`.
   `apply_window_state` owns its visibility and the marked blink cadence.
5. No capture changes without `--script`. With `--script` every existing
   capture stays identical, because no camera and no entity is tagged yet.
6. `tools/verify` green.

## 3. Classification

| Kind | Calls |
|---|---|
| Camera | `cMoveCamera`, `cResetCamera`, `cSetCameraCtrl` |
| Input | `cSetEnableInput` |
| Open/close window | `cSetOpen{Char,Inven,Quest,Skill}Win`, `cOpenFreeStat`, `cOpenPlayGuide`, `cOpenQuestConditionWin`, `cShow{Char,Inven,Skill,Help,QuestNews,MiniMapSide,Announce}Win`, `cClose{NPCDialog,BoxAnnounceWin,QuestConditionWin,TextBoxMsgWin,ShopWin}` |
| HUD flag | `cShowBasicInfo`, `cShowInterface`, `cShowHPBar`, `cShowNPCName`, `cEnablePlayGuide`, `cTutorialEnable`, `cHideNewbieToolTip` |
| Blink | `cBlink{Effect,FreeStat,Inven,ItemShop,MainMenu,QuestAccept,ShortCut,Skill,SkillShop,StoneShop}` and the three `cRemoveBlink*` |
| Lock | `cSetLock*`, `cLock*ShopInv`, `cSetHideQuestGiveUp`, `cSetItemShopTab`, `cSetRegistSkill`, `cSetServantFlag` |
| Ground object | `cShowGroundObject` |
| Tutorial mark | `cShowTutorialMark` |
| Text screen | `cStartTextScreenEffect`, `cStopTextScreenEffect` |
| Request (no consumer yet) | `cLoadChar`, `cDeleteChar`, `cMoveMainChar`, `cActChar`, `cActSkill`, `cLoadEffect`, `cAIScriptSet`, `cStaticDamage_smo`, `cAckMainStep`, `cExecCheck` |
| Message | `cScriptMsg` |
| Query | every `cGet*` and `cIs*` |

Requests are collected in `ScriptRequests` so a later scene can consume them.
They are not silently dropped: they are stored, and printed under `--debug`.

## 4. Blink cadence

The client blink period is C++ (`U3` in `docs/specs/F2.md`, "Blink-Zeiten").
`SCRIPT_BLINK_HALF_PERIOD` is `ValueSource::Fallback { value: 0.5,
reason: NoAuthoredUnit }` and every consumer sees the reason. No new ID.

## 5. Gate

- `cargo test -p fiesta-runtime`: every measured call is classified; a missing
  camera argument is still a typed error; `cIsOpenInvenWin` follows
  `cSetOpenInvenWin`; `apply_window_state` flips a tagged entity.
- `--menu --script --debug`: the 22 startup calls are applied with no error.
- Existing menu, charselect, charcreate and Rou captures unchanged.
- `tools/verify` green.
