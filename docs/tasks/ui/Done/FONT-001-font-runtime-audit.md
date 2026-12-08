---
id: FONT-001
title: Font runtime audit
category: ui
status: done
priority: p4
closed: 2026-12-08
evidence:
  - crates/fiesta-font
  - crates/fiesta-links/src/font.rs
  - docs/formats/font.md
  - docs/tasks/ui/ToDo/FONT-002-font-resolution-and-styles.md
  - docs/tasks/ui/ToDo/FONT-003-authored-text-rendering.md
acceptance:
  - the authored font mapping is identified or marked unproven
  - the runtime text path is classified
  - the next font slices are written as tasks
---

# FONT-001 Font runtime audit

## Context

The TTF parser exists. The runtime text path and the authored font INI are not
tracked.

## Audit result

Corpus check on `COMPACT/Client/ressystem` and
`Legacy/Fiesta Online 2015/Fiesta Online DE/ressystem`.

`FontSet.shn` is 702 bytes in both installs. It has 9 columns and 2 rows:

| Index | Family | Size | Bold | Italic | Outline | RGB | Profile difference |
|---|---|---:|---|---|---|---|---|
| `FS_NamePanel` | `verdana` | 25 | 0 | 0 | 0 | 0,0,0 | same in COMPACT and Legacy |
| `FS_GM` | `Lucida Sans Demibold Italic` | 18 | 0 | 0 | 0 | 0,0,0 | Legacy 2015 DE uses 16 |

`font.ini` is 22 bytes and byte-identical in both installs:

```text
verdana 1
verdana 0
```

The client parser uses `%s %d` (`0x72E750`) and the font-name converter at
`0x403C80` replaces `#` with a space. The integer is stored as a global boolean
at `0x798F28`; its meaning is **unproven**. Do not treat it as bold or italic
without further evidence.

| Font input | State |
|---|---|
| `FontSet.shn` | parsed by `fiesta-links::font::styles`; no runtime consumer |
| `font.ini` | not parsed by the port; binary form and `#` rule measured; flag unproven |
| `COMPACT/ressystem/rod.ttf` | 61,560 bytes; TTF family `Rod`; documented fallback, not resolved |
| `COMPACT/ressystem/whitrabt.ttf` | 13,040 bytes; TTF families `New` / `White Rabbit`; no consumer |
| Legacy 2015 client fonts | no TTF in the client root; relies on OS fonts |
| OS fonts | Verdana / Lucida Sans lookup not implemented |
| `crates/fiesta-font` | TTF `name` table reader only; no resolver or rasteriser |
| current account text | Bevy default font, hardcoded 16 px |
| current startup error text | Bevy default font, hardcoded 18 px |
| `FS_Size` | raw authored value; px versus pt is unproven (`FONT_INI_UNPROVEN`) |
| `FS_Outline` | no current text path; must be applied or marked unsupported |
| `shinefontfileencrypt` | Shine-era encrypted font path; out of this 2015 scope |

The historical resolver chain (client folder, OS fonts, `rod.ttf` fallback) is
recorded in `docs/formats/font.md`, but the current game has no resolver.
`docs/formats/font.md` describes the intended behavior, not implemented code.

## Runtime classification

- **Parsed:** `FontSet.shn` through `fiesta-links`.
- **Parsed only:** TTF family names through `fiesta-font`.
- **Missing:** `font.ini` parser, client/OS font lookup, `rod.ttf` fallback, any
  `FontSet` consumer, authored size/colour/outline in the text path.
- **Current fallback:** Bevy default font with literal pixel sizes. This is not
  an authored fallback because no `ValueSource`/`FallbackReason` is attached.
- **Unproven units:** `FS_Size` px/pt and the `font.ini` integer flag.

## Next slices

- `FONT-002` resolves FontSet styles, parses `font.ini`, and resolves family
  against client roots, OS fonts and `rod.ttf`, with typed fallbacks.
- `FONT-003` renders account and startup text with the resolved style and
  classifies size/outline fallbacks.

## Scope

- Inventory the font files and INI data in the corpus.
- Identify the client font mapping.
- Classify rendering, layout and fallback.
- Do not implement text rendering in this task.

## Acceptance

- A table lists each font input and its state.
- Unproven units carry a fallback reason.
- The missing pieces become tasks in `docs/tasks/ui/ToDo/`.

## Verification

- `shndump` reads both `FontSet.shn` files; COMPACT `FS_GM` is 18, Legacy 2015
  DE is 16.
- `font.ini` hashes match across both installs; the content is the two
  `verdana <flag>` lines above.
- Binary strings `font.ini`, `%s %d`, `verdana.ttf` and the `0x403C80`
  `#`-to-space converter are recorded with their VAs.
- `cargo run -p taskboard -- --check` and `tools/verify` are green after the
  follow-up tasks are added.
