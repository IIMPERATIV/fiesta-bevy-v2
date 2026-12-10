---
id: SHADER-007
title: Glow and grayscale post-process
category: nif
status: done
priority: p3
depends_on: [SHADER-001, NIF-P9.2]
evidence:
  - crates/fiesta-runtime/src/screen_effect.rs
  - crates/fiesta-runtime/src/screen_effect.wesl
  - crates/fiesta-runtime/src/shader_library.rs
  - crates/fiesta-runtime/src/lib.rs
  - crates/fiesta-runtime/examples/shader_showcase.rs
  - docs/formats/shader-library.md
acceptance:
  - Grayscale, FxGlowScreenEffect and SpectralGlow are implemented as Bevy post-process passes or a documented missing capability
  - the post-process uses authored parameters/render state where available, not a fixed per-scene constant
  - the effect can be enabled/disabled per authored scene data, not per map name
  - a fixed-scene capture covers grayscale, glow and spectral glow
  - no per-map or per-screen post-process branch is added
  - tools/verify is green
---

# SHADER-007 Glow and grayscale post-process

## Context

`Grayscale.fx`, `FxGlowScreenEffect.fx` and `SpectralGlow.fx` are screen-space
effects. Bevy supports post-process pipelines, but the original D3D9 Effects
files cannot be loaded directly.

The runtime must expose a generic post-process path; the scene data selects the
effect and its parameters. A per-map `if` would recreate the single-NIF trap.

## Result (2026-12-09)

- `crates/fiesta-runtime/src/screen_effect.rs` adds `ScreenEffect`, a
  per-camera `FullscreenMaterial` component, and `ScreenEffectPlugin` built on
  Bevy's `FullscreenMaterialPlugin`. Modes are `GRAYSCALE`, `GLOW` and
  `SPECTRAL_GLOW`; `ScreenEffect::from_role` maps the authored `ShaderRole`
  to a mode. The component is the uniform, so a scene enables/disables the
  effect without a shader recompile and without a map or screen name.
- `screen_effect.wesl` implements the luma grayscale, a 9-tap bright-pass blur
  for `FxGlowScreenEffect`, and the time-driven spectral tint. The glow
  downsample/blur chain is collapsed into one pass; the 9-tap radius and
  brightness use the authored/fallback parameters.
- Amount, threshold, intensity and tint have no authored NIF link and are
  marked `VISUAL_SIGNOFF_OPEN` fallbacks; the runtime clock drives the
  spectral pulse. The `SpactralGlow` dark/gloss maps have no scene data yet,
  so the spectral pass remains a generic approximation with those marked
  fallbacks. User visual sign-off 2026-12-10 accepts the result; the values
  stay fallbacks.
- Fixed captures (local, `screenshots/` is gitignored) on the authored
  `KingdomC00.nif` scene at frame 240:
  `screenshots/shader-007/{grayscale,glow,spectral}-240.png` against
  `base-240.png` (grayscale 100 % changed, mean 46.16, max 268; glow 98.49 %,
  mean 75.61, max 347; spectral 97.45 %, mean 17.43, max 137).
- No per-map or per-screen branch was added.
- `tools/verify` is green.
