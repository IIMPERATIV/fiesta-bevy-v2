---
id: NIF-P1.1
title: Authored material channels
category: nif
status: done
closed: 2026-12-03
evidence:
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/map_detail.wesl
---

# NIF-P1.1 Authored material channels

Closed 2026-12-03. `material::AuthoredMaterial` maps ambient, diffuse,
specular, emissive, glossiness and alpha from `NiMaterialProperty` into
`MapMaterial` and `MapDetailParams`.

## Evidence

- Diffuse keeps the existing `Color::srgba` path.
- Ambient, specular and emissive use the authored D3D material space.
- Gloss maps to perceptual roughness with `(2 / (p + 2))^0.25` and to the
  Blinn-Phong power.
- The legacy shader path adds authored ambient, texture-modulated emissive and
  coloured Blinn-Phong specular for directional, point and spot lights.
- Hair dye and non-NIF materials keep Bevy PBR.
- Reference fixtures: `_C_Cos_Eff_Fire_C.nif` material 401 and
  `B_Albireo_Attack.nif` material 33.

## Remaining

Client visual comparison is still open. It is tracked by the verification
rules in `docs/tasks/nif/BACKLOG.md`, not by a code task.
