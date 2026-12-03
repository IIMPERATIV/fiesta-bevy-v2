---
id: NIF-P5
title: Light units, attenuation and spot cones
category: nif
status: todo
priority: p5
depends_on: [NIF-P1.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - the dimmer-to-lux mapping has a measured source or a marked fallback
  - point attenuation constants are applied
  - spot inner angle and exponent are applied
  - the light manifests are updated
  - tools/verify is green
---

# NIF-P5 Light units, attenuation and spot cones

## Context

All four authored light types are spawned. Colour and dimmer are used, but the
dimmer has no measured photometric unit. Point attenuation and the spot inner
cone and exponent are ignored.

## Evidence

- `NiAmbientLight`: 72 COMPACT and 79 LEGACY.
- `NiDirectionalLight`: 250 and 266.
- `NiPointLight`: 53 and 53.
- `NiSpotLight`: 1 and 1.
- Current fallback: `1000.0` lux per dimmer, reason `NO_AUTHORED_UNIT`.

## Scope

- Find the client light-unit mapping from binary evidence, or keep the marked
  fallback and document why.
- Apply point attenuation constants.
- Apply the spot inner angle and exponent.
- Keep colour and dimmer behavior unchanged.

## Acceptance

- A synthetic light test maps each authored field.
- A scene capture compares the lit result against the client, or records the
  remaining gap as `VISUAL_SIGNOFF_OPEN`.
- The four light types are updated in the manifest.

## Out of scope

Light animation tracks. They belong to the controller tasks.
