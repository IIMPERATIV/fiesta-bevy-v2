---
id: NIF-P3.8
title: Particle mesh alpha and material state
category: nif
status: done
priority: p2
depends_on: [NIF-P3.6]
evidence:
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
  - crates/fiesta-runtime/src/render_state.rs
  - crates/fiesta-runtime/tests/particle_update_trace.rs
  - docs/generated/PARTICLE_SWEEP.md
acceptance:
  - MeshTemplate carries alpha test, blend, threshold, test function and stencil/cull state, not only a bool
  - the LoginBackground leaf template 849 with NiAlphaProperty 851 (flags 0x1AEC, threshold 150) renders with the authored alpha test
  - opaque square borders around leaf particles are gone; texture alpha is honoured
  - the sprite particle path keeps its blend/additive behaviour and is tested
  - no per-asset or per-scene material override is added
  - tools/verify is green
---

# NIF-P3.8 Particle mesh alpha and material state

## Context

The leaf mesh template is `NiTriShape` 849 under `NewRoot` 848:

- texturing 850, base texture 397
- `NiAlphaProperty` 851: flags `0x1AEC`, threshold 150
- `NiVertexColorProperty` 852
- `NiMaterialProperty` 853: diffuse white, alpha 1
- `NiStencilProperty` 854: enabled 0
- `NiTriShapeData` 855: 25 vertices, 32 triangles

`MeshTemplate` stores only `alpha_blend: bool` from
`RenderState::alpha_mode() == AlphaMode::Blend`. `mesh_template_material`
then chooses `AlphaMode::Blend` or `AlphaMode::Opaque`. The leaf alpha test is
lost, so transparent texels render as opaque squares around each leaf.

`RenderState` already reads the alpha test bits and threshold; this task must
carry that state into mesh-particle materials instead of reducing it to a
boolean.

## Scope

- Extend `MeshTemplate` with the authored `RenderStateKey` or an equivalent
  typed material state: alpha blend, alpha test function and threshold,
  stencil draw/cull mode, depth and texture alpha.
- Make `mesh_template_material` apply the authored alpha test. If
  `AlphaMode::Mask` cannot express the authored compare function, use the
  existing `render_state`/`map_detail.wesl` path or a typed custom material;
  do not silently drop the test.
- Keep texture alpha and the authored cull mode (the leaf template has stencil
  disabled, so do not force back-face culling if the authored state says
  otherwise).
- Verify the sprite path still uses `Blend`/`Add` as authored.
- Add a trace/capture of the leaf template material showing the alpha cutoff;
  the square border is the failing visual, not the acceptance proof.

## Acceptance

- The leaf template material shows the authored alpha test threshold and no
  square borders.
- `MeshTemplate` is not reduced to a boolean; the full alpha test state is
  testable.
- Sprite particles keep their authored blend/additive path.
- No per-asset material override is added.
- `tools/verify` is green.

## Out of scope

- Particle update order and bounds (NIF-P3.6).
- Collision and rolling (NIF-P3.7).
- Emitter lifecycle (NIF-P3.9).
- General non-particle material changes.

## Result (2026-12-05)

- `MeshTemplate.render_state` carries the complete `RenderState`; `alpha_blend`
  remains as a derived convenience flag.
- `mesh_alpha_mode` maps the authored compare exactly where Bevy can express
  it: function 6 (`>=`) uses `Mask(reference)`, function 4 (`>`) uses
  `Mask(reference + 1/255)` which is exact for 8-bit alpha, function 7 never
  passes, function 0 uses the authored blend/opaque mode. Unsupported functions
  1/2/3/5 emit a warning instead of dropping the test silently.
- `mesh_cull_mode` reads stencil `draw_mode`; the leaf stencil is disabled and
  keeps `cull_mode = None`.
- `leaf_mesh_template_carries_the_authored_alpha_test` loads template 849 and
  asserts function 6, reference 150/255, 32 triangles, base texture and
  disabled stencil. `leaf_alpha_test_and_cull_state_feed_the_mesh_material`
  covers the derived mode; `sprite_material_keeps_blend_and_additive_modes`
  keeps the sprite path.
- Corpus sweep: 1,474 mesh templates, 690 with no alpha test, 775 function 4,
  9 function 6, 1,474 with no cull; no function 1/2/3/5 template exists.
- `tools/verify` green.
