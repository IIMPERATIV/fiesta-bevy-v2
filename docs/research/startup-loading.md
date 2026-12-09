# Startup loading screen evidence

Source: `UI-010` in `docs/tasks/ui/ToDo/UI-010-startup-loading-screen.md`.
Read-only static analysis of the COMPACT and Legacy 2015 DE `Fiesta.bin`.
The startup splash is the open spellbook with the horizontal bar and the
localized "WIRD GELADEN" / "Now Loading" mark.

## 1. Binary and string references

| Profile | Binary | Size |
|---|---|---:|
| COMPACT | `COMPACT/Client/ressystem/Fiesta.bin` | 3,837,952 bytes |
| Legacy 2015 DE | `Legacy/Fiesta Online 2015/Fiesta Online DE/Fiesta.bin` | 7,123,456 bytes |

Both are PE32, image base `0x400000`.

| String | COMPACT file / VA | Legacy file / VA |
|---|---|---|
| `loading\NowLoading.TGA` | `0x331184` / `0x731184` | `0x54FE60` / `0x951860` |
| `loading\ProgressBar.tga` | `0x33116C` / `0x73116C` | `0x54FE78` / `0x951878` |
| `loading\NowLoadingTextColor.tga` | `0x3340AC` / `0x7340AC` | `0x555B8C` / `0x95758C` |
| `TextData.shn` | `0x3311F8` / `0x7311F8` | `0x54FDDC` / `0x9517DC` |
| `TextData2.shn` | `0x3311CC` / `0x7311CC` | `0x54FE08` / `0x951808` |
| `TextData3.shn` | absent | `0x54FE34` / `0x951834` |

Absolute immediate references (`push imm32`):

| String | COMPACT ref VA | Legacy ref VA |
|---|---|---|
| `NowLoading.TGA` | `0x41AB84` in `0x41AA40` | `0x44CE75` in `0x44CD10` |
| `ProgressBar.tga` | `0x41ABAD` in `0x41AA40` | `0x44CEB4` in `0x44CD10` |
| `NowLoadingTextColor.tga` | `0x4564D8`, `0x53AC94` | `0x4B57EC` |

`NowLoadingTextColor.tga` is not referenced by the startup functions. Its
COMPACT reference at `0x4564D8` is next to the map-loading path template
`%sLoading\%s.tga` at `0x4564BC`; it belongs to `UI-003`, not this splash.

## 2. Startup order

The Legacy startup initializer is `0x44CD10` (the COMPACT analogue is
`0x41AA40`). The relevant order is:

1. Load `TextData.shn` (`0x44D980`), `TextData2.shn` (`0x44DA60`) and
   `TextData3.shn` (`0x44DB40`). COMPACT loads TextData/TextData2 only.
2. Create the splash window and copy `loading\NowLoading.TGA` and
   `loading\ProgressBar.tga` into the loading object (`0x44CE75`,
   `0x44CEB4`).
3. Set progress to 10 (`0x44CF2E`) after the loading object is ready.
4. Run the first subsystem block and set 20 (`0x44CFF0`).
5. Run the next block and set 70 (`0x44D02B`).
6. Run the next block and set 90 (`0x44D081`).
7. Run the last block and set 100 (`0x44D156`); further initialization
   continues behind the full bar.
8. The initializer returns and the login/account composition can start.

COMPACT uses the same checkpoints: `0x41AC11` (10), `0x41ACBC` (20),
`0x41ACFD` (70), `0x41AD59` (90), `0x41AE2D` (100). The progress update
function is `0x419F90`; Legacy is `0x44BF00`.

The progress source is a **step/checkpoint count**, not a file count, byte
count or timed animation. The update function receives the integer value,
converts it with `percent / 100.0` (`0x44C04E`), and sets the bar width.

## 3. Splash composition

- `NowLoading.tga` is 1024x768 RGBA in both installs. It contains the
  spellbook, seal, bar frame and localized text.
- `ProgressBar.tga` is 512x16 RGBA; both installs ship the same file
  (SHA-256 `C6A0E2827B20917DC7E760E64C66FC860B4265D33D7EE110FB5AC07CF95E502B`).
- `NowLoading.tga` differs between the German and English installs only in the
  baked text ("WIRD GELADEN" vs "Now Loading"); the binary path has no locale
  token. The localized file comes from the selected installation root.
- The splash is a screen-space image; the client capture is 1028x785 with black
  bars around the 4:3 artwork.
- No separate text layer is drawn: the text is part of `NowLoading.tga` and the
  startup path does not reference `NowLoadingTextColor.tga`.

### Measured bar interior

Pixel scan of both `NowLoading.tga` variants in 1024x768 space:

| Edge | Pixel |
|---|---|
| frame outer left | 260 |
| fill interior left | 285 |
| fill interior right | 794 |
| frame outer right | 819 |
| frame outer top | 573 |
| inner slot top | 576 |
| fill top | 580 |
| fill bottom | 596 |
| inner slot bottom | 600 |
| frame outer bottom | 602 |

The usable fill is 510x16 at `(285, 580)..(795, 596)` in top-left origin
coordinates. The old top-aligned fill started at 576; the reviewed position
moves it four pixels down inside the same frame. The 512x16 progress texture is
drawn inside that interior and must not extend past either cap.

## 4. Fade and minimum display

The startup initializer sets the checkpoints directly and does not reference an
alpha/fade track or a minimum-display timer for the splash. The screen remains
above the account until initialization returns; the transition is a hard cut
in the static path. Because the client visual transition itself is not signed
off, the port uses a hard cut and marks that choice `VISUAL_SIGNOFF_OPEN`.

The binary has no authored hold duration. `UI-010` therefore ties each measured
checkpoint to real port work: parse the account background (10), build the
scene (20), build the panels (70), build the decor (90) and prepare the typed
text/reveal (100). The bar does not advance on a timer; a missing stage leaves
it at the last completed checkpoint.

## 5. Localized text and map-loading cross-reference

The startup text is baked into `NowLoading.tga`; no `TextData` lookup is used
for the splash text. `TextData.shn` and friends are loaded by the same
initializer for the client's general text tables, not for the splash glyphs.

`NowLoadingTextColor.tga` is the map-loading text overlay. The map-loading
path composes `%sLoading\%s.tga|png`, `Common\Loading`,
`loading\NowLoadingTextColor.tga` and the map progress bar. It is a different
draw path from the startup splash and belongs to `UI-003`.

### Per-zone loading path (W12e)

Measured strings for the map-loading path:

| String | Anchor (2015 DE) | Role |
|---|---|---|
| `%sLoading\%s.tga` | `0x4564BC` | Zone loading image, TGA variant. |
| `%sLoading\%s.png` | W12 string set | Zone loading image, PNG variant. |
| `Common\Loading` | W12 string set | Shared loading asset folder. |
| `loading\NowLoadingTextColor.tga` | `0x555B8C` / `0x95758C` | Map-loading text colour overlay. |
| `LoadingFrameWork` | W12 string set | Loading framework class/name. |

The two `%s` substitutions are the zone folder and the zone file stem; the
exact mapping and the tip/bar behaviour are not proven from a runtime
observation. `UI-003` consumes these rules and must keep an unproven mapping
marked, not guessed.

## 6. Port mapping

`game/src/menu/startup.rs` mirrors the measured screen:

- `MenuAssetId::StartupBackground` and `StartupProgress` resolve through
  `MenuAssetMap`.
- The splash is fitted 4:3 with black bars; the bar uses the measured interior
  and the progress texture is clipped to the checkpoint percentage.
- The account build waits until at least one splash frame has run, then advances
  through real build stages; the bar value changes only when a stage completes.
- Input is blocked until the account is ready at the 100 checkpoint.
- `MENU_STARTUP_STEP=<percent>` pins a deterministic capture and
  `MENU_STARTUP_TRACE=1` prints the checkpoints.
- The hard cut at 100 is `VISUAL_SIGNOFF_OPEN` until the client transition is
  visually signed off.
