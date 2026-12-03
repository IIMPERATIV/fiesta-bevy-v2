---
id: NIF-P1.2
title: Texture slots beyond base and detail
category: nif
status: todo
priority: p1
depends_on: [NIF-P1.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - dark, gloss, glow, bump, decal and shader-map slots have a runtime consumer
  - each slot has a unit test with an authored descriptor
  - the audit stages for NiTexturingProperty and NiTextureTransformController are updated
  - tools/verify is green
---

# NIF-P1.2 Texture slots beyond base and detail

## Context

`NiTexturingProperty` has 32,638 COMPACT and 31,551 LEGACY instances. Only the
base and detail slots are consumed. Dark, gloss, glow, bump, decal and
shader-map slots are parsed and ignored. `NiTextureTransformController` only
composes slots 0 and 2.

## Evidence

| Slot | COMPACT | LEGACY |
|---|---:|---:|
| dark | 2,899 | 2,727 |
| detail | 8,650 | 8,327 |
| gloss | 293 | 278 |
| glow | 507 | 497 |
| bump | 1 | 1 |
| decals | 56 | 56 |
| shader maps | 507 | 489 |

UV transform slots: 0 sees 9,102, 1 sees 976, 2 sees 4,293, 3 sees 59, 4 sees
161, 5 sees 2, 6 sees 36. Two controllers target a shader map.

## Scope

- Extend `MapMaterial` and `MapDetailParams` only where a slot has a real
  runtime meaning.
- Compose UV transforms per slot. A shader-map channel must not be routed to
  base or detail.
- Keep the current base and detail paths intact.
- Do not invent a blend mode for a slot that has no authored apply mode.

## Acceptance

- One synthetic material per new slot asserts the resulting render state.
- A corpus scan reports zero authored slots ignored by the mapper, or an
  explicit reason per remaining slot.
- `NiTexturingProperty` and `NiTextureTransformController` move from partial
  to full in `tools/nifaudit/src/specs.rs` when the evidence supports it.

## Out of scope

Projected texture effects. They are NIF-P1.4.
