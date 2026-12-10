---
id: FONT-004
title: Font role matrix and generic resolution
category: ui
status: blocked
priority: p2
depends_on: [FONT-001, FONT-002, FONT-003]
evidence:
  - docs/research/font-selection.md
  - docs/formats/font.md
  - game/src/menu/font.rs
  - crates/fiesta-font/src/lib.rs
  - crates/fiesta-links/src/font.rs
  - tools/research/font_xrefs.py
  - tools/research/font_probe.js
  - tools/research/font_probe.py
  - docs/tasks/ui/Done/FONT-003-authored-text-rendering.md
acceptance:
  - a measured font matrix covers the main UI situations with family, size, weight, italic, shadow, color and FontSource
  - every matrix row cites a binary anchor, a runtime log or a capture
  - the client font index table, the default face and the two FontSet styles are decoded and documented
  - a typed FontRole, FontStyle and FontCatalog resolve text by role with ValueSource, not a per-window branch
  - UiText carries the role and the renderer resolves it; the user Tahoma 12 px override is a separate authored layer
  - bitmap and atlas fonts are typed as FontSource::BitmapAtlas, not forced into the TTF path
  - resolver tests and captures for login, character select, HUD and NPC dialog are attached
  - tools/verify is green
---

# FONT-004 Font role matrix and generic resolution

## Context

The original client does not use one font. It selects a descriptor from a
compact index table at the text draw site, and it has two `FontSet.shn`
overrides for the name panel and GM text. The current port uses a user
override (Tahoma 12 px white) for the whole menu, which is correct for the
requested menu look but not a generic model.

The static audit is in `docs/research/font-selection.md`. It found:

- COMPACT 2008: default descriptor function `0x403C20`, table at `0x798E10`
  with stride `0x28`, seven entries (14/400, 14/700, 14/400, 15/700, 15/400,
  24/400, 24/700); index 1 is patched to `verdanab` 14/400.
- 2015 DE: default descriptor function `0x418350`, table at `0xA59508` with
  stride `0x34`, the same index-1 patch, `FontSet` lookup at `0x419500` and
  the `FontSet.shn` load at `0x418C00`.
- `FontSet.shn` has only `FS_NamePanel` (verdana 25) and `FS_GM`
  (Lucida Sans Demibold Italic 18 in 2008, 16 in 2015).
- The `LOGFONT` is built at runtime from a descriptor struct, so a static
  `LOGFONT` scan is not enough. The runtime hook is the decisive step.

## Hold (2026-12-10)

The runtime audit is on hold: the machine has no access to a runnable normal
Fiesta client, so the UI walkthrough cannot be captured. The static audit,
the index table, the `FontSet` anchors and the probe tools are complete. The
task resumes when a runnable client and Frida are available.

## Phase A: runtime audit

Use `tools/research/font_probe.py` and `tools/research/font_probe.js` to hook the 32-bit client:

- `gdi32!CreateFontA`, `CreateFontIndirectA`, `AddFontResourceA`
- `user32!DrawTextA/W`, `TextOutA/W`
- `gdi32!GetTextExtentPointA/W`, `GetTextExtentPoint32A/W`
- `d3dx9_*.dll!D3DXCreateFontA`, `ID3DXFont::DrawTextA`
- Client anchors from the research note for breakpoints.

The static image has no `DrawText`/`TextOut` call sites. The client uses a
custom `PgFont`/`CSpFont` renderer, so `GetTextExtentPoint*` and the custom
draw methods are the decisive hooks; the GDI/USER32 hooks stay as fallbacks.

Walk each UI situation once and record the descriptor and a text sample:

- Login: ID/Password, OK/QUIT, Register, Forgot Password.
- Server list and server book.
- Character select: body, role/level/map highlights, slot names, buttons.
- Character create: class, gender, stats, name.
- HUD: HP/SP, name tags, chat, damage numbers.
- Quest tracker, NPC dialog, tooltips.
- Inventory, skills, system messages, options.

Deliver a `docs/generated/FONT_MATRIX.md` table with one row per role:
`role | family | size | weight | italic | shadow | color | source | evidence`.
`FontSource` is `Ttf`, `BitmapAtlas` or `EngineDefault`.

## Phase B: typed model

Add the generic model to the port:

```rust
pub enum FontRole {
    LoginLabel, LoginButton, ServerName,
    CharSelectBody, CharSelectHighlight, CharSelectButton,
    CharacterCreateLabel, HudLabel, HudValue, NameTag,
    Chat, Damage, QuestTitle, QuestBody, NpcName, DialogBody,
    Tooltip, SystemMessage, OptionLabel,
}

pub enum FontSource { Ttf, BitmapAtlas, EngineDefault }

pub struct FontStyle {
    pub family: String,
    pub size_px: u32,
    pub weight: u16,
    pub italic: bool,
    pub shadow: bool,
    pub color: [u8; 3],
    pub source: FontSource,
}

pub struct FontCatalog { /* role -> ValueSource<FontStyle> */ }
```

- `UiText { role: FontRole }` drives the resolver. No per-window `if`.
- Measured client values are `ValueSource::Measured` with the research note as
  evidence. The user Tahoma 12 px white override is a separate
  `ValueSource::Authored` layer that can override any role.
- A missing role is a marked fallback (`FONT_ROLE_MISSING`), never a silent
  Tahoma or blank.
- Bitmap/atlas text (damage numbers, some HUD values) stays a typed
  `FontSource::BitmapAtlas`; it is not forced through the TTF resolver.

## Data

- `crates/fiesta-font`: TTF name-table reader.
- `crates/fiesta-links/src/font.rs`: `FontSet` styles.
- `game/src/menu/font.rs`: current runtime resolution and OS font scan.
- `docs/formats/font.md`: measured inventory.
- `docs/research/font-selection.md`: static anchors and hook plan.

## Rules

- The matrix is evidence, not a guess. No role gets a value without a binary
  anchor, a runtime log or a capture.
- Do not mix the measured client styles with the user's Tahoma 12 px override.
- Do not add a per-window or per-NIF font special case.
- Do not read NIF blocks in `game/`.
- A missing font remains a marked fallback; no panic and no blank text.
- Keep the existing `FS_NamePanel`/`FS_GM` resolution and the `font.ini` chain.

## Out of scope

- New TTF files or font installation.
- The OptionSet layout (`UI-028`).
- Shader or post-process work (`SHADER-008`).
- Localisation text and translation.

## Observable step

The font matrix lists the role, family, size, weight, italic, shadow and
colour for the main screens. The port resolves the same role through
`FontCatalog`, and a capture shows login, character select, HUD and NPC dialog
with the measured styles. The user override still wins where it is enabled.

## Acceptance

- The matrix covers the main UI roles and cites evidence per row.
- The index table, the default face and the two `FontSet` styles are decoded.
- `FontRole`/`FontStyle`/`FontCatalog` exist with `ValueSource` and no
  per-window branch.
- `UiText { role }` drives the renderer; the Tahoma override is a separate
  authored layer.
- Bitmap/atlas fonts are typed, not forced into TTF.
- Resolver tests and the four captures are attached.
- `tools/verify` is green.
