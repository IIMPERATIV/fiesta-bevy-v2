---
id: UI-021
title: Cursor system and UI cursors
category: ui
status: todo
priority: p2
depends_on: []
evidence:
  - game/src/menu/account.rs
  - game/src/menu/layout.rs
  - crates/fiesta-runtime/src/texture.rs
acceptance:
  - the authored .cur cursor files from resmenu/cursor are loaded and set as the Bevy window cursor
  - the Windows .cur and Cursor.tga formats are decoded into cursor images with their authored hotspot
  - a typed cursor registry maps each UI state to its authored cursor file; no per-screen literal path is added
  - the UI cursors NorCursor, Scroll, CastCursor, NonCastCursor, DropCursor and DropCursor2 switch on their authored triggers
  - the exact trigger mapping is extracted from the Fiesta.bin cursor table and recorded as evidence, not guessed from the file names
  - the version difference is documented: the 2015 DE and Moe Promise binaries load PutOnClear, Enchant and repairCursor in addition to the shared eleven
  - a fixed capture shows the correct cursor on each UI state; tools/verify is green
---

# UI-021 Cursor system and UI cursors

## Context

Fiesta ships its own cursor set in `resmenu/cursor` (16 files). The client
binaries reference them through a `cursor\*.cur` string table
(`0x330bec` in COMPACT). Our port has **no cursor system**: `game/` only
reads `window.cursor_position()` for hit testing, and Bevy renders its
default cursor.

Comparing all five shipped binaries (COMPACT, 2015 DE, Open Beta, Moe
Promise, Shine 2007) resolves the set:

- **11 cursors in every version**: `NorCursor`, `AtkCursor`, `CastCursor`,
  `NonCastCursor`, `NpcCursor`, `QuestCursor`, `CollectCursor`,
  `MiningCursor`, `DropCursor`, `DropCursor2`, `Scroll`.
- **3 cursors only in 2015 DE and Moe Promise**: `PutOnClear`, `Enchant`,
  `repairCursor` (the load string is `repairCursor`, lowercase `r`, while the
  file is `RepairCursor.cur`).
- `RecoverCusror.cur` has no `cursor\` load string in any binary, but a
  `recover` state string exists; `Cursor.tga` is image data, not a `.cur`.
- All versions also carry `Game\ItemCursor.nif` (`ItemCurser`), a **3D item
  cursor rendered as a NIF** for drag-and-drop, plus `Game\popupCursor`.
- The 2015 DE binary exposes the state machine RTTI: `VCursorState` /
  `AVCursorState`, and the state strings `recover`, `Repair`, `Enchant`,
  `PutOnClear`, `RepairO`.
- The Windows API imports (`LoadCursorA`, `SetCursor`, `ShowCursor`,
  `DestroyCursor`, `GetCursorPos`, `SetCursorPos`) confirm the client sets a
  system cursor per state.

The cursor set splits into UI cursors and world/interaction cursors. The UI
cursors are needed now and belong to the menu; the world and item cursors are
`GAME-013` because they depend on what is under the pointer in the world.

## Scope

- Decode the authored `.cur` cursor files (and `Cursor.tga`) into cursor
  images, including the authored hotspot offset. Mark the decoding rule
  measured or a marked fallback.
- Add a typed cursor registry in the UI layer: each UI state maps to its
  authored cursor file through a stable ID, not a literal path.
- Set the Bevy window cursor from the registry and switch it on state change.
- Wire the UI cursor states:
  - `NorCursor` — default, nothing actionable under the pointer
  - `Scroll` — over a scrollbar or scrollable UI
  - `CastCursor` / `NonCastCursor` — a spell/skill is active with a valid /
    invalid target
  - `DropCursor` / `DropCursor2` — dragging an item to drop or place it
- Extract the exact trigger mapping from the `Fiesta.bin` cursor table and
  record it as evidence; the file names give the hypothesis only. The
  `VCursorState` / `AVCursorState` RTTI names the state machine to mirror.
- Document the version delta: `PutOnClear`, `Enchant` and `repairCursor` load
  only in the 2015 DE and Moe Promise binaries. Resolve `RecoverCusror.cur`
  (no `cursor\` load string, but a `recover` state exists) and `Cursor.tga`
  (image data) as evidence.
- Add a fixed capture showing the correct cursor per UI state.

## Acceptance

- The window cursor matches the authored cursor on every UI state.
- The `.cur`/`.tga` decode and hotspot are correct.
- The registry is ID-based; no per-screen literal path exists.
- The trigger mapping is binary evidence, not a guess.
- The unreferenced files are classified.
- `tools/verify` is green.

## Out of scope

- World-interaction cursors (Atk, Npc, Quest, Collect, Mining) and the
  item-operation cursors (Enchant, Repair, Recover, PutOnClear) — `GAME-013`.
- The 3D `ItemCursor.nif` item-on-cursor rendering for drag-and-drop —
  `GAME-013`.
- Animating cursors or cursor trails.
