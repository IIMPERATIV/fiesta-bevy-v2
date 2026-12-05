---
id: NIF-P9.3
title: Material, specular, shade, dither and fog state
category: nif
status: todo
priority: p3
depends_on: [NIF-P9.0]
evidence:
  - crates/fiesta-runtime/src/render_state.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/map_detail.wesl
  - docs/generated/NIF_TRANSLATION_AUDIT.md
acceptance:
  - NiSpecularProperty applies the authored enable and the documented specular path; the 0.5 fallback is still marked
  - NiShadeProperty applies flat and smooth shading from the authored flag
  - NiDitherProperty applies the authored dither state or documents the missing matrix
  - NiFogProperty applies enable, colour and depth or documents the missing per-material slot
  - a deterministic material trace covers all four types; no per-asset override
  - tools/verify is green
---

# NIF-P9.3 Material, specular, shade, dither and fog state

## Context

Four small material-state types remain partial:

- `NiSpecularProperty`: 225 instances. Enable masks the authored legacy
  specular; PBR fallback materials keep Bevy specular. The authored legacy
  specular is scaled by the documented 0.5 fallback until an original-client
  frame exists (`NIF-P8.6`).
- `NiShadeProperty`: 4 instances. Hard shading derives a face normal; smooth
  shading keeps vertex normals.
- `NiDitherProperty`: 343 instances. Enable maps to a shader dither; the exact
  Gamebryo matrix is not reproduced.
- `NiFogProperty`: 2 instances. Enable maps to `fog_enabled`; authored fog
  colour and depth have no per-material slot.

The task is small in instances but closes four audit gaps and removes
scene-specific material tuning.

## Scope

- Define a typed material-state trace for specular, shade, dither and fog.
- Apply the authored flags and values through the shared material path.
- Keep the specular 0.5 fallback and its stable reason until `NIF-P8.6`
  provides the client frame.
- For dither/fog, either implement the authored state or document the exact
  missing matrix/slot with a reason; do not silently ignore.
- Add synthetic material cases and at least one real NIF using specular or
  shade.
- Update the audit fields.

## Acceptance

- Each of the four types has a typed consumer or a documented partial reason.
- The 0.5 specular fallback remains visible and linked to `NIF-P8.6`.
- No per-asset material override.
- The material trace is deterministic.
- `tools/verify` is green.

## Out of scope

- Light photometry (`NIF-P8.6`).
- Texture slots (P9.1) and texture effects (P9.4).
- Stencil/depth (P9.2).
