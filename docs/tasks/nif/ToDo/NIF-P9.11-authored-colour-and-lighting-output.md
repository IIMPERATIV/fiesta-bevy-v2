---
id: NIF-P9.11
title: Authored colour and lighting output fidelity
category: nif
status: todo
priority: p2
depends_on: [NIF-P9.10]
evidence:
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/scene_light.rs
  - game/src/menu/scene.rs
  - docs/tasks/nif/Done/NIF-P9.10-authored-specular-and-gloss-verification.md
acceptance:
  - every authored NiMaterialProperty colour channel is converted through one consistent colour space; diffuse, ambient, specular and emissive no longer mix sRGB and linear
  - the srgb_channel_to_linear path used for vertex colours is applied to the material channels as well, or the channels are declared linear with a reason
  - the camera output has no filmic tonemapping unless the original client is proven to use one; the previous D3D9 look is reproduced
  - the light exposure scaling matches the authored dimmer/light values against an original-client frame
  - a side-by-side capture of the account scene matches the original colour, contrast and lighting within the agreed visual tolerance
  - no per-asset colour or exposure constant is added; tools/verify is green
---

# NIF-P9.11 Authored colour and lighting output fidelity

## Context

A side-by-side comparison shows the Rust account scene is duller and less
contrasty than the original, while the same NIF in NifSkope already looks
right. The authored data is therefore fine; the loss happens in the
read/output pipeline.

Two defects were found:

1. **Mixed colour spaces in `AuthoredMaterial::from_nif`.** `diffuse` is
   converted through `Color::srgba` (sRGB to linear), but `ambient`,
   `specular`, `emissive` and `emissive_color` are passed through
   `Vec4::new` / `LinearRgba::rgb` without conversion. The NIF channels are
   sRGB, so the balance between diffuse and the ambient/specular/emissive
   terms is wrong once the shader computes in linear. `srgb_channel_to_linear`
   already exists for vertex colours but is not applied to the material
   channels.

2. **Camera output path.** The scene camera is spawned with
   `Camera3d::default()` and no explicit `Tonemapping` or `Exposure`.
   Bevy's default filmic tonemapping desaturates and compresses highlights,
   while the 2013 D3D9 client wrote sRGB directly to the framebuffer. The
   lighting exposure scaling (`LIGHT_LUX_PER_DIMMER`, calibrated to
   `Exposure::BLENDER` EV100 9.7) is only correct if the camera uses that
   exposure.

`NIF-P9.10` removed the invented specular/gloss factors. This task makes the
author-ed colour and lighting survive the pipeline unchanged.

## Scope

- Give every `NiMaterialProperty` colour channel one documented colour space.
  Apply `srgb_channel_to_linear` consistently to ambient, specular and
  emissive (or declare them linear with a stable reason and convert diffuse
  instead).
- Verify the camera output path: set `Tonemapping::None` unless an
  original-client frame proves a filmic operator, and align `Exposure` with
  the `LIGHT_LUX_PER_DIMMER` calibration.
- Compare the account scene side by side with the original and record the
  colour, contrast and lighting delta.
- Keep the legacy ambient/specular/emissive model in `map_detail.wesl`; do not
  switch to Bevy's dielectric specular.
- Add a test that pins the colour-space conversion of each material channel.

## Acceptance

- All authored material channels share one colour-space rule.
- The camera reproduces the original look without an invented filmic
  tonemapping.
- The side-by-side capture matches the original colour, contrast and
  lighting within the agreed visual tolerance.
- No per-asset colour, tonemapping or exposure constant exists.
- `tools/verify` is green.

## Out of scope

- The specular/gloss calibration (`NIF-P9.10`, done).
- New shader families (`SHADER-002`, `SHADER-005`, `SHADER-006`).
- Texture decode and colour profiles (`IMAGE-*`).
- Per-scene or per-asset lighting overrides.
