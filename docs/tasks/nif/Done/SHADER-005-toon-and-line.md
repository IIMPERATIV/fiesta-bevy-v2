---
id: SHADER-005
title: Toon and line shader
category: nif
status: done
priority: p3
depends_on: [SHADER-001, NIF-P9.2, NIF-P9.3]
evidence:
  - crates/fiesta-runtime/src/render_state.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/map_detail.wesl
  - crates/fiesta-runtime/src/outline.rs
  - crates/fiesta-runtime/src/outline.wesl
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/nif_extras.rs
  - crates/fiesta-runtime/examples/shader_showcase.rs
  - docs/formats/shader-library.md
acceptance:
  - NPAniToon, NPToon, NPLine, PgAniLine and PgLine semantics are implemented in WGSL or the MapMaterial extension
  - toon shading and line rendering use authored render state and vertex colour, not per-effect branches
  - animated toon/line cases use the existing animation tracks
  - a fixed-scene capture and a material trace cover one static and one animated case
  - no per-effect or per-character shader branch is added
  - tools/verify is green
---

# SHADER-005 Toon and line shader

## Context

The client's `NPAniToon`, `NPToon`, `NPLine`, `PgAniLine` and `PgLine` shaders
cover toon shading and outline/line rendering. They are used by characters,
effects and UI-like overlays.

Bevy can implement both with custom WGSL materials and the existing render-state
path. The original shader files are local reference only.

## Scope

- Implement toon shading and line rendering in the shared material path.
- Feed authored vertex colour, texture, alpha and render state into the shader.
- Keep animated cases on the existing animation tracks; do not add a second
  sampler.
- Add a material trace for a static and an animated case.
- Add fixed-scene captures.
- No per-effect, per-character or per-UI branch.

## Result (2026-12-09)

- Toon: `scene_build` reads the authored `NsPgToonExtraData` marker and the
  `NPTR_IS`/`PTSEV2` shader extra. When no authored toon ramp is present it
  loads the client's global `ressystem/CarToonShade.bmp` and binds it as
  `MapDetail::toon_ramp_texture`. `map_detail.wesl` samples that ramp at the
  first directional light's `N dot L`; an authored toon shader map is used
  instead when present. A missing ramp leaves the standard path (marked
  fallback, no per-asset shader).
- Line: `crates/fiesta-runtime/src/outline.rs` adds `OutlineMaterial`, a
  normal-expansion hull that renders back faces (front faces are discarded,
  back-face culling is disabled in the material specialization) and outputs
  the line colour. Normals are normalized before expansion. The mesh is the
  runtime mesh, so static and CPU-skinned animated characters use the same
  path and the existing animation tracks; no second skin sampler exists.
  Line colour and width have no authored NIF link and are marked
  `VISUAL_SIGNOFF_OPEN` fallbacks. User visual sign-off 2026-12-10 accepts
  the result; the values stay fallbacks.
- No `NiLines`/`NiLinesData` block occurs in the COMPACT or Legacy corpora.
  The authored line techniques are the normal-expansion outline shaders
  (`NPLine`/`NPAniLine`/`PgLine`/`PgAniLine`); the line-primitive block
  itself remains a documented missing capability in the shader inventory.
- `shader_showcase` modes: `toon` (KingdomC00, static t=0 and animated t=1.6,
  toon ramp on/off, optional outline) and `line` (authored
  `Back_DiveSpear01.nif`, outline on/off). `--no-toon`, `--no-line` and
  `--outline-width` are evidence switches only.
- Fixed captures (local, `screenshots/` is gitignored):
  `screenshots/shader-005/toon-{static,animated}120.png`,
  `toon-{before,after}120.png` (toon ramp diff: 12.41 % changed, mean 4.01,
  max 65), `toon-outline120.png`, `toon-animated-outline120.png`, and
  `line-spear{,-before}120.png` (line diff: 1.55 % changed, mean 4.78,
  max 593).
- `tools/verify` is green.
