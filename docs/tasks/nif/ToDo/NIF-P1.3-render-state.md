---
id: NIF-P1.3
title: Render state from Ni properties
category: nif
status: todo
priority: p1
depends_on: [NIF-P1.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - ZBuffer, Stencil, Dither, Fog, Specular and Shade each have a typed consumer
  - each property has a unit test with authored flags
  - the audit stages for the six types are updated
  - tools/verify is green
---

# NIF-P1.3 Render state from Ni properties

## Context

The renderer currently ignores every authored render-state property except the
alpha mode. This affects every rendered scene, not one room.

## Evidence

| Type | COMPACT | LEGACY | What is ignored |
|---|---:|---:|---|
| `NiZBufferProperty` | 17,604 | 16,987 | depth test, depth write, source and destination |
| `NiStencilProperty` | 8,226 | 8,007 | stencil enable, function, reference, masks, operations |
| `NiDitherProperty` | 176 | 167 | dither enable and flags |
| `NiFogProperty` | 1 | 1 | fog enable, colour, near and far |
| `NiSpecularProperty` | 124 | 101 | specular enable |
| `NiShadeProperty` | 2 | 2 | flat or smooth shading |

`NiAlphaProperty` already selects Opaque, Blend, Add and Mask. Custom source
and destination blend factors are still open and belong to this task.

## Scope

- Define a typed render-state struct in `fiesta-runtime` that the scene builder
  attaches to each material or mesh.
- Map the authored flags to Bevy pipeline state where Bevy exposes them.
- Where Bevy has no equivalent, mark the gap explicitly and record it in the
  audit. Do not fake a pipeline.
- Keep the existing alpha mode behaviour.

## Acceptance

- A synthetic scene with each property is rendered once with the flag on and
  once with it off, and the captures differ where the property is visible.
- A map scene with ZBuffer and Stencil data keeps the same geometry and loses
  no material.
- `NiZBufferProperty`, `NiStencilProperty`, `NiDitherProperty`,
  `NiFogProperty`, `NiSpecularProperty` and `NiShadeProperty` move from none
  to at least partial in the manifest.

## Out of scope

`NiTextureEffect` and shader-map rendering. They are NIF-P1.4 and NIF-P1.2.
