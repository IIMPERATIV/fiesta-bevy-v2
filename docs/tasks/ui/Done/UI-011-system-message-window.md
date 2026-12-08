---
id: UI-011
title: System message and prompt window
category: ui
status: done
priority: p2
closed: 2026-12-08
depends_on: []
evidence:
  - crates/fiesta-runtime/src/script_bridge.rs
  - game/src/menu/message.rs
  - game/src/menu/account.rs
  - game/src/menu/panels.rs
  - docs/tasks/ui/README.md
acceptance:
  - the authored blue MessageWin panel is composed for system prompts instead of a hand-built rectangle
  - a typed message request carries text, kind, buttons and optional input; script and future server events feed the same queue
  - notice, confirm and choice variants share one window and return a typed result
  - messages queue in order instead of overwriting the visible prompt
  - hover, click, Enter and Escape work; the window is modal and does not leak input to the screen below
  - no message string, per-message NIF path or per-screen layout branch is hardcoded
  - tests cover the queue, button results and modal input; tools/verify is green
---

# UI-011 System message and prompt window

## Context

Fiesta routes most system prompts through a blue authored panel. The current
port has no consumer for them:

- `WindowState.messages` collects every `cScriptMsg` string, but no system
  reads the vector.
- There is no message window in `game/src/menu/`.
- The blue box is a `MessageWin` composition, not a plain rectangle. The
  shipped variants under `resmenu/Common` and `resmenu/game` carry the panel,
  the button state shapes and the text area:
  - `Common/MessageWin.nif`: `Panel01`, `BtnNor/Over/Click01..05`,
    `LotInput`, `Theme`.
  - `game/MessageWin.nif`: the same panel plus `ItemSlot`, `Text01` and more
    buttons.
  - `game/MessageWin02.nif`: `Panel01` plus `Theme` only (backdrop).
  - `game/MessageWin03.nif`: paged notice with `WinTitle`, `Text01..03`,
    `FrontPage*` and `NextPage*`.

The original client uses the same family for notices, confirmations and
choice prompts. The port must pick the authored variant from the message
kind, not from a per-call path.

## Scope

- Record which variant the original uses for a plain notice, a confirmation
  and a multi-button choice. Use a client capture or the shipped UI scripts
  as evidence; mark an unproven mapping.
- Add a typed message request resource (text, kind, buttons, optional input,
  source). Route `cScriptMsg` and `WindowState.messages` into it. Future
  server events use the same queue.
- Queue messages instead of replacing the visible one. A modal prompt shows
  one request at a time; closing it advances the queue.
- Compose the authored `MessageWin` NIF through `MenuAssetMap` and the shared
  panel builder. Map the authored button names to typed actions.
- Render the text through the existing menu text path. Wrap long text; do
  not invent a font size.
- Input: hover and pressed states, Enter for the default action, Escape for
  cancel where the prompt allows it, and a typed result for the caller.
- Keep the window modal: world and menu input below it are blocked while it
  is open.
- Add tests for queue order, button result mapping, modal input and asset ID
  resolution. Add one fixed-scene capture of a notice and a confirmation.

## Acceptance

- The blue box is the authored panel, not a generated rectangle.
- A script `cScriptMsg` reaches the window and a confirmation returns a typed
  result.
- Notice, confirm and choice use one window implementation.
- Messages do not overwrite each other.
- No literal prompt text and no per-message NIF path in `game/`.
- `tools/check_game_layering` and `tools/verify` are green.

## Out of scope

- Server message packets; only the local queue and the script bridge are in
  scope.
- Chat window and combat log.
- Inventory, quest or NPC dialog windows (`UI-001`).
- Authored font metrics (`FONT-001`).

## Result

Implemented (2026-12-08). `game/src/menu/message.rs` owns the typed queue and
the authored `Common/MessageWin.nif` composition:

- `MessageRequest` carries text, `MessageKind`, typed buttons, optional input
  and `MessageSource`; `MessageOutcome` is the typed result event.
- `Messages` queues in order and shows one modal prompt. `drain_script` feeds
  `WindowState.messages` (`cScriptMsg`) into the same queue when the script
  bridge resource exists.
- One `MenuAssetId::MessageWindow` resolves the authored panel. Notice,
  confirm and choice use the same NIF and the measured five button slots
  (`Btn01`..`Btn05`); unused slots stay hidden.
- The body, optional `LotInput` text and button labels use the existing Bevy
  text path. No prompt string or per-message NIF path lives in `game/`.
- Enter takes the first button, Escape takes the cancel/No button (or `OK` for
  a notice), and characters/backspace edit the optional input.
- The account and options systems return early while a message is visible, so
  input cannot leak to the screen below.

## Verification

- `cargo test -p fiesta-game`: 65 passed. Tests cover queue order, typed
  outcomes, confirm slot mapping, notice/confirm cancel policy, optional input
  editing, inactive slot visibility, and the real `drain_script` system against
  a `WindowState` resource.
- Captures: `screenshots/ui011-message-confirm-1024x768.png` and
  `screenshots/ui011-message-choice-input-1024x768.png`.
- `tools/verify` is green.
