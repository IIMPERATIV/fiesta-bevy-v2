---
id: NIF-P9.7
title: Shader extras
category: nif
status: todo
priority: p3
depends_on: [NIF-P9.0]
evidence:
  - crates/fiesta-runtime/src/nif_extras.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-nif/src/blocks.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
acceptance:
  - NPTR_ISShader_v2 decodes the shader pair and the 40-byte constant struct into typed fields
  - every constant field has a consumer, or is listed as a stable unsupported field with evidence
  - the toon material flag remains applied and the constants do not silently change material behavior
  - a synthetic payload and a real NIF are traced; no per-asset shader branch
  - tools/verify is green
---

# NIF-P9.7 Shader extras

## Context

`NPTR_ISShader_v2` has 38 instances and is partial. The 61-byte payload decodes
as `NPTR_IS`/`PTSEV2` plus a 40-byte constant struct. The shader pair sets the
toon material flag; the constant fields have no proven per-field consumer and
remain explicitly unsupported.

This is a small type, but it is opaque enough that guessing would violate the
project rules. The task must either find evidence for the constants or record
them as a typed reference without affecting the material.

## Scope

- Expand the typed payload: every constant field with offset, type and value.
- Search the client binary/corpus for consumers of the constants; cite the
  evidence or mark the field unsupported.
- Keep the toon flag behavior stable.
- Add a synthetic payload test and a real-NIF trace.
- If no consumer exists, mark the type as a documented reference rather than
  inventing a shader parameter.
- No per-asset shader override.

## Acceptance

- The payload fields are typed and readable.
- Each field is applied or explicitly unsupported with evidence.
- The toon flag behavior is unchanged and tested.
- No guessed shader constants.
- `tools/verify` is green.

## Out of scope

- General `NiTexturingProperty` shader stages (P9.1).
- `NiTextureEffect` (P9.4).
- New shader authoring.
