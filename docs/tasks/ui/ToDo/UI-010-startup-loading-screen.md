---
id: UI-010
title: Startup loading screen
category: ui
status: todo
priority: p3
depends_on: [UI-009]
evidence:
  - docs/research/binary-evidence.md
  - game/src/menu/mod.rs
  - game/src/menu/assets.rs
  - docs/architecture/content-profiles.md
  - docs/tasks/ui/README.md
acceptance:
  - docs/research/startup-loading.md records the startup state machine, asset list, text source and progress steps from the client binary and assets
  - the startup screen appears before the account screen and the account scene becomes visible only when the startup steps finish
  - the authored 1024x768 screen is fitted 4:3 with black bars and no distortion; the progress fill is clipped to the measured bar interior
  - progress comes from measured startup steps or the client timeline, never an invented duration
  - the NowLoadingTextColor role is selected from measured profile evidence: text-colour wipe or bar overlay; the modern 2015 DE variant is implemented and the older bar variant is either implemented or recorded with a follow-up profile task
  - input is blocked while the screen is visible and the transition matches the client or is a marked fallback
  - loading assets resolve through MenuAssetMap and the active ContentProfile; missing assets are typed errors or marked fallbacks
  - a deterministic trace records step and progress, and a fixed-step capture shows the authored screen
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# UI-010 Startup loading screen

## Context

The original client shows a startup loading screen before the account menu: the
open spellbook, a blue circular seal, the horizontal progress bar and the
localized "WIRD GELADEN" / "Now Loading" artwork.

The current port goes straight from `MenuPlugin` startup to the account scene.
`menu::setup` loads the background, panels and decor synchronously; the window
is black until that work finishes. There is no startup screen and no progress
state.

## Asset evidence

Both COMPACT and Legacy 2015 DE ship the screen under
`resmenu/loading/`:

| File | Size | Role |
|---|---|---|
| `NowLoading.tga` | 1024x768 RGBA | full screen: book, seal, bar frame and localized text |
| `ProgressBar.tga` | 512x16 RGBA | progress fill gradient |
| `NowLoadingTextColor.tga` | 1024x93 RGBA | text color layer; exact composition to be measured |
| `resmenu/Common/Loading.tga` | 1024x1024 RGB | different generic map/zone loading art (dog and fountain); UI-003 owns it, not this task |

The German `NowLoading.tga` contains "WIRD GELADEN"; the English variant
contains "Now Loading". The text is baked into the localised image, so the
implementation must not render a second text layer unless the client evidence
shows one.

The role of `NowLoadingTextColor.tga` is **version-dependent**. The local
installs show at least two variants:

| Version | `NowLoadingTextColor.tga` | Observation |
|---|---|---|
| Open Beta | 1024x93 RGBA | text mask, "NOW LOADING" |
| Moe Promise | 626x14 RGBA | bar-shaped gradient, visually the `ProgressBar.tga` texture |
| COMPACT / 2015 DE | 1024x93 RGBA | localized text mask; `NowLoading.tga` carries the baked text |

The client overlays this image sequentially as the progress indicator. In the
older/Moe variant it is a bar; in the modern variant it is a text-colour wipe.
The exact draw order with `ProgressBar.tga` is still to be measured: the two
may be drawn together in the modern screen, while the older screen uses the
`NowLoadingTextColor` bar as the fill.

The user capture is 1028x785 with black bars around the 4:3 artwork. The
screen is a screen-space image UI, not a NIF scene.

`resmenu/loading` also contains the per-map loading images. Those belong to
`UI-003`; this task uses only the startup artwork.

## Research first

`docs/research/binary-evidence.md` W12e already records the loading-screen path
rules. This task adds `docs/research/startup-loading.md` with:

- the startup state machine and the order of asset loads, scene build and the
  account transition
- which code increments the progress bar and whether the value is file count,
  byte count, step count or a timed animation
- the role of `NowLoadingTextColor.tga`: text-colour wipe, bar overlay, unused
  variant or something else
- a comparison of every local version (`COMPACT`, Open Beta, Moe Promise,
  2015 DE): dimensions, hashes and visible content of `NowLoading.tga`,
  `NowLoadingTextColor.tga` and `ProgressBar.tga`
- the branch or profile flag that selects the text-wipe variant versus the
  bar-overlay variant
- whether `ProgressBar.tga` and `NowLoadingTextColor.tga` are drawn together in
  the modern screen, and which one advances with progress
- the measured bar interior from `NowLoading.tga`, including the fill start and
  end pixels
- the fade-in, fade-out and minimum-display behaviour, if any
- the localized text source and the exact profile/locale lookup

Search strings and references in `Fiesta.bin` and the client executable for
`NowLoading`, `ProgressBar`, `NowLoadingTextColor`, `WIRD GELADEN` and
`NOW LOADING`. Record offsets or string references, not guesses.

If the progress/timing evidence needs a larger binary workstream, stop this
task and create `RESEARCH-002` instead of inventing a duration.

## Scope

- Add a startup state/phase that renders the loading screen while the account
  scene assets are prepared.
- Add the loading assets to `MenuAssetMap` with stable IDs such as
  `menu.loading.startup.background`, `menu.loading.startup.progress` and
  `menu.loading.startup.text_color`.
- Fit the authored 1024x768 artwork to the window with a 4:3 aspect and black
  bars, following the measured behaviour.
- Draw the progress fill clipped to the measured bar interior. Do not stretch
  the fill texture outside the frame.
- Drive the progress from the measured startup steps or the client timeline.
  If the authored progress is not observable, use the documented startup steps
  and mark the timing as a fallback with a stable reason.
- Block input during the screen. Match the client's transition to the account
  screen or mark the transition as a fallback.
- Keep the screen in `game/` as composition. Do not read NIF blocks.
- Add a deterministic trace and a fixed-step capture. A screenshot alone is
  not acceptance.

## Out of scope

- The per-zone map loading screen (`UI-003`) and its zone image lookup.
- The account screen composition (`UI-002`, `F4-login-account-screen`).
- Intro movies, publisher logos and BGM.
- The login/server handshake.
- Multi-profile UI or live profile switching.

## Split rule

If the binary evidence reveals a separate startup/login state machine that is
larger than this screen, create a research task and stop. Do not invent
progress values or a timed bar.
