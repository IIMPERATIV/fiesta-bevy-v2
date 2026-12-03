---
id: NIF-P1.4
title: Texture effects
category: nif
status: todo
priority: p1
depends_on: [NIF-P1.2]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - projection, filtering, clamping and plane enable have a consumer
  - one synthetic fixture per coordinate generation mode
  - NiTextureEffect moves from none to partial or full in the manifest
  - tools/verify is green
---

# NIF-P1.4 Texture effects

## Context

3,148 COMPACT and 3,118 LEGACY `NiTextureEffect` blocks are parsed and
ignored. Almost all use coordinate generation type 2. Two use type
805306368. Texture type 2 is the common case; two blocks use type 33554432.

## Scope

- Implement the authored texture-effect state: coordinate generation,
  texture type, filtering, clamping and plane enable.
- Use the referenced texture through the normal texture path.
- Keep the effect separate from the base and detail slots.
- If a mode has no client evidence, record it as an open gap instead of
  guessing.

## Acceptance

- A synthetic effect block produces a visible projection on a known surface.
- The corpus scan reports every coordinate generation mode as applied or
  explicitly unsupported.
- The manifest stage for `NiTextureEffect` is updated.

## Out of scope

Shader-map semantics. They stay with NIF-P1.2.
