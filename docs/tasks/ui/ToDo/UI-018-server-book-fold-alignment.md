---
id: UI-018
title: Server book fold alignment
category: ui
status: todo
priority: p3
depends_on: [UI-001]
evidence:
  - game/src/menu/account.rs
  - game/src/menu/layout.rs
  - game/src/menu/panels.rs
acceptance:
  - the server-list book is positioned so its authored book fold is the visual centre, not the texture centre
  - the book fold anchor is derived from the authored LoginServerList geometry, not a hand-tuned offset
  - the left and right pages remain symmetric around the fold at 4:3 and 16:9
  - the feather and decoration keep their authored page position after the re-centring
  - no per-resolution coordinate literal is added; tools/verify is green
---

# UI-018 Server book fold alignment

## Context

The server-list book (`LoginServerList.nif`) is currently centred on the
texture centre. The reported capture marks the texture centre (red) and the
author-ed book fold (green) with two vertical strips above the book. The
texture centre sits slightly left of the book fold because the feather
decoration extends the texture to the right. The visual result is that the
book looks off-centre even though the texture is centred.

The original places the book so the **book fold** is the visual centre of the
screen. The task is to re-centre on the fold, not on the texture bounds.

## Scope

- Identify the authored book fold in `LoginServerList.nif` (the page seam
  between the left and right pages) and derive its position from the authored
  geometry.
- Anchor the server-list panel so the fold is the canvas centre, not the
  texture centre.
- Keep the feather and page decorations at their authored page offsets after
  the re-centring.
- Verify the composition at 4:3 and 16:9; the fold stays centred.
- Record the fold anchor as measured or a marked fallback; no hand-tuned
  per-resolution offset.

## Acceptance

- The book fold is the visual centre at 4:3 and 16:9.
- Left and right pages are symmetric around the fold.
- The feather keeps its authored page position.
- No per-resolution coordinate literal exists in `game/`.
- `tools/verify` is green.

## Out of scope

- The world-select composition itself (`UI-001`).
- The Exit/Option scroll anchoring (`UI-017`).
- The login input panel placement (`UI-008`).
- Font and text rendering (`FONT-002`, `FONT-003`).
