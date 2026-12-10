# Font selection in the original client

Research note for `FONT-004`. It records the measured font descriptors and the
runtime hook plan. It does not implement the port model.

## Sources

- `COMPACT 2008`: `ressystem\Fiesta.bin` (PE32, image base `0x400000`).
- `2015 DE`: `Fiesta.bin` (PE32, image base `0x400000`).
- `ressystem\font.ini`, `ressystem\FontSet.shn`.
- `ressystem\rod.ttf`, `ressystem\whitrabt.ttf` (COMPACT only).
- Launcher/playguide HTML and CSS.
- Existing evidence: `docs/formats/font.md`,
  `docs/research/binary-evidence.md`.

## What the static scan found

The `.bin` does not carry a complete `LOGFONT` table next to the font names.
The font descriptors are built at runtime from a compact index table and a
default face name.

### COMPACT 2008

- Default descriptor function: `0x403C20`. It takes a font index, uses
  `verdanab` for index 1, height `14`, weight `400`, and returns the descriptor
  at `0x798E10 + index * 0x28`.
- The static table at `0x798E10` (stride `0x28`) has seven meaningful entries:

| Index | Height | Weight | Flags at `+0x18` |
|---:|---:|---:|---|
| 0 | 14 | 400 | 0 |
| 1 | 14 | 700 | 0 |
| 2 | 14 | 400 | 3 |
| 3 | 15 | 700 | 3 |
| 4 | 15 | 400 | 3 |
| 5 | 24 | 400 | 3 |
| 6 | 24 | 700 | 3 |

- The face pointer is at `+0x20`; the static value is the empty string at
  `0x72E668`. The 0x403C20 path patches index 1 to `verdanab` at `0x72E744`,
  height 14, weight 400 when its flag is set. The non-1 face is a runtime
  string at `0x7A6D60` (not present in the raw file).
- Font creation wrappers:
  - `CreateFontIndirectA` at `0x4F29F0`, `0x4F3154`, `0x4F43F3`, `0x4F4B75`.
  - `CreateFontA` at `0x58232C`.
- `FS_NamePanel`/`FS_GM` strings are not in the 2008 binary. The 2008
  `FontSet.shn` still has the two rows; the client likely uses the default
  descriptor or row indices.

### 2015 DE

- Default descriptor function: `0x418350`. It takes the same index, computes
  `index * 0x34`, and returns the descriptor at `0xA59508 + index * 0x34`.
  Index 1 is patched to `verdanab` at `0x94A2E0`, height 14, weight 400 when
  `[0xA3968C]` is set. A second `verdanab` string at `0x94A2EC` is used when
  `[0xA59500]` is set.
- The 2015 table is initialized at runtime; the static file is zeroed. The
  function and stride match the 2008 table semantics.
- `FontSet.shn` loader: `0x418C00`. It calls `0x403DE0` and reports
  `FontSet.shn InitError!!` on failure.
- `FontSet` lookup: `0x419500`. `FS_NamePanel` is at `0x94A344`, `FS_GM` at
  `0x94A354`. Both are resolved at startup into descriptors at `0xA596DC` and
  `0xA59710`.
- `FS_NamePanel`/`FS_GM`/`FontSet.shn` strings are present only in the 2015
  binary.
- `CreateFontIndirectA` wrappers: `0x6035C1`, `0x603F6F`, `0x604805`,
  `0x60600D`. `CreateFontA` wrapper: `0x8A2CA4`.
- The wrapper copies a descriptor struct into a local `LOGFONT`:
  - `+0x00` to `lfHeight`
  - `+0x08` to `lfWeight`
  - `+0x10` to the italic/underline/strikeout bytes
  - `+0x18` to charset/quality
  - `+0x20` to `lfFaceName`
  This is the layout the runtime hook should log.

### Authored styles

`FontSet.shn` has exactly two rows in both clients:

| Style | Family | 2008 size | 2015 size |
|---|---|---:|---:|
| `FS_NamePanel` | `verdana` | 25 | 25 |
| `FS_GM` | `Lucida Sans Demibold Italic` | 18 | 16 |

Both are black, bold/italic/outline off. They are name-panel and GM overrides,
not a general UI font list.

## Interpretation

The UI font logic is not a per-window table of names. It is:

1. A compact descriptor table with seven size/weight entries (index 0-6).
2. A default face (`verdanab` for index 1, another face for the rest).
3. Two `FontSet` overrides for the name panel and GM text.
4. A `font.ini` family (`verdana`) and the shipped TTF files.

The UI code chooses an index at the text draw site. The runtime hook must map
that index to the situation. The static table gives the sizes/weights; the
runtime trace gives the caller and the actual text.

## Runtime hook plan

Hook these APIs in a 32-bit process:

| API | Fields |
|---|---|
| `gdi32!CreateFontA` | height, weight, italic, charset, face, caller |
| `gdi32!CreateFontIndirectA` | full `LOGFONT`, caller |
| `gdi32!AddFontResourceA` | TTF path |
| `user32!DrawTextA/W` | current `HFONT` via `GetCurrentObject`/`GetObjectA`, text, caller |
| `user32!TextOutA/W` | current `HFONT`, text, caller |
| `gdi32!GetTextExtentPointA/W`, `GetTextExtentPoint32A/W` | current `HFONT`, text run, caller |
| `d3dx9_*.dll!D3DXCreateFontA` | height, weight, italic, charset, face |
| `ID3DXFont::DrawTextA` | font object and text |

Static `DrawTextA/W` and `TextOutA/W` have **zero** call sites in both
binaries. The client uses a custom `PgFont`/`CSpFont` renderer; the GDI font is
only the glyph source. `GetTextExtentPoint*` is the text-run anchor of that
renderer. The `PgFont`/`CSpFont` draw methods are the next breakpoints, found
through RTTI/vtable or the callers of the font-creation wrappers.

Static breakpoint anchors:

- 2008: `0x403C20` (default descriptor), `0x4F29F0`, `0x4F3154`,
  `0x4F43F3`, `0x4F4B75` (font creation), `0x58232C` (`CreateFontA`).
- 2015: `0x418350` (default descriptor), `0x419500` (FontSet lookup),
  `0x418C00` (FontSet load), `0x6035C1`, `0x603F6F`, `0x604805`,
  `0x60600D` (font creation), `0x8A2CA4` (`CreateFontA`).

Walk these situations once and record the font handle, descriptor and a text
sample:

- Login: ID/Password, OK/QUIT, Register, Forgot Password.
- Server list and server book.
- Character select: body, slot names, Previous/Delete/Create/Enter.
- Character create: class, gender, stats, name.
- HUD: HP/SP, name tags, chat, damage numbers.
- Quest tracker, NPC dialog, tooltips.
- Inventory, skills, system messages, options.

Output schema:

```json
{"api":"CreateFontIndirectA","height":14,"weight":400,"italic":0,
 "charset":0,"face":"verdanab","caller":"0x...","text":null}
{"api":"DrawTextA","height":14,"weight":400,"face":"verdanab",
 "caller":"0x...","text":"xkl, you are Lv. 1 Fighter..."}
```

Tools:

- `tools/research/font_xrefs.py`: static xref scan (`pefile`, `capstone`).
- `tools/research/font_probe.js`: Frida hooks.
- `tools/research/font_probe.py`: Frida runner and JSONL writer.

Frida is not installed on the current machine (2026-12-10). The probe is ready
for the runtime phase once `pip install frida` is available.

## Open questions

- The meaning of indices 0-6 and the `+0x18` flags (shadow, outline, charset,
  or quality).
- The non-1 face at `0x7A6D60` in 2008 and the runtime-initialized 2015 table.
- Whether damage numbers and some HUD values are bitmap/atlas fonts rather
  than TTF.
- Locale differences between COMPACT 2008, 2015 DE and the legacy clients.

## Next step

Run the probe on both clients, fill the `FontRole` matrix, then implement the
typed `FontCatalog` in the port. The resolver must keep measured values,
authored overrides (Tahoma 12 px white) and fallbacks separate.
