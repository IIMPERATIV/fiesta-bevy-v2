---
id: NIF-P9.2
title: Depth, stencil and vertex colour state
category: nif
status: done
priority: p2
depends_on: [NIF-P9.0]
evidence:
  - crates/fiesta-runtime/src/render_state.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-nif/src/manifest.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
acceptance:
  - NiZBufferProperty applies test, write and compare against Bevy's reverse-Z correctly
  - NiStencilProperty either reaches a stencil-enabled pass or is a documented limitation with no silent compare/action loss
  - NiVertexColorProperty applies vertex mode, lighting mode and flags; ignored fields are typed and explained
  - a deterministic render-state trace proves the authored state reaches the pipeline for a real mesh
  - no per-asset render-state override is added
  - tools/verify is green
---

# NIF-P9.2 Depth, stencil and vertex colour state

## Context

Three render-state types remain partial with high instance counts:

- `NiZBufferProperty`: 34,591 instances. Depth test/write/function map to the
  material pipeline, but Gamebryo uses standard Z and Bevy renders reverse-Z;
  ordered compares are mirrored and need proof.
- `NiStencilProperty`: 16,233 instances. Draw mode maps to cull mode, but the
  Bevy 3D pass uses `Depth32Float` with no stencil aspect, so compare,
  reference, masks and actions are typed but not applied.
- `NiVertexColorProperty`: 39,370 instances. Vertex colour mode is used;
  lighting mode and property flags are ignored.

This is a shared pipeline problem. A per-mesh override would recreate the
single-NIF trap.

## Scope

- Build a typed render-state trace: for a given shape, print depth, stencil and
  vertex-colour state as applied to the material/pipeline.
- Fix reverse-Z mapping and prove ordered compares with unit tests.
- For stencil: either add a stencil-capable pass or explicitly document the
  limitation and ensure the authored state cannot silently change culling or
  masking. A separate stencil pass is acceptable if it is generic.
- Apply vertex lighting mode and flags, or list the exact ignored bits with a
  reason.
- Add a real-NIF mesh case and a synthetic case for the stencil combination
  that the current pass cannot express.
- Update the audit with the resulting `full`/`partial` fields.

## Acceptance

- The render-state trace matches the authored values for a real mesh.
- Reverse-Z ordered compares are tested.
- Stencil is either applied or a documented, tested limitation; no silent drop.
- Vertex lighting mode/flags are applied or named.
- No per-asset state override.
- `tools/verify` is green.

## Out of scope

- Material/specular/fog properties (P9.3).
- Texture slots (P9.1).
- A general renderer rewrite beyond the stencil pass if needed.

## Result (2026-12-08)

- Property inheritance was the hidden defect: `scene_build` only read the
  shape's own property list, so the login's three `NiZBufferProperty` blocks
  on ancestor nodes never reached the material. The render state now walks
  the parent chain root-to-leaf and appends the shape's own list, so the
  nearest authored property wins.
- `RenderState::trace` is the deterministic per-shape trace (depth
  test/write/function and the mirrored compare, stencil function/reference/
  masks/actions/draw mode, vertex mode/lighting/flags/unlit). It is printed
  by `NIF_TRACE_RENDER_STATE`.
- Reverse-Z: every authored `TestFunction` is mirrored and unit-tested
  (`0` Always, `1` Greater, `2` Equal, `3` GreaterEqual, `4` Less,
  `5` NotEqual, `6` LessEqual, `7` Never). The login trace shows
  `function=3 compare=GreaterEqual`.
- Stencil: the typed state is applied only when the target format has a
  stencil aspect; Bevy's `Depth32Float` 3D pass does not, so this is a
  documented pass limitation, never a silent drop. Draw mode still maps to
  the pipeline cull mode. Both branches are unit-tested.
- Vertex colour: `VertexColorState { flags, vertex_mode, lighting_mode }` is
  typed. `lighting_mode == 0` (emissive) now sets `unlit` on the material;
  mode 1 keeps lit shading. The authored flags are typed with no consumer in
  either corpus and are named in the audit.
- Real-NIF test: `real_login_nif_render_state_matches_the_authored_properties`
  walks the login NIF and compares the trace against the authored blocks.
- No per-asset render-state override was added.
