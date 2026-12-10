---
id: NIF-P9.11
title: Authored colour and lighting output fidelity
category: nif
status: done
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
  - the light exposure scaling matches the authored dimmer/light values against an original-client frame or the owner's direct visual sign-off
  - the legacy lighting equation reproduces the D3D9 fixed-function diffuse/ambient/emissive terms; the 1/PI factor stays the documented energy normalization and the original-client proof is waived by the owner (2026-12-10)
  - a side-by-side capture or the owner's direct visual sign-off of the account scene matches the original colour, contrast and lighting within the agreed visual tolerance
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

3. **Legacy lighting equation in `map_detail.wesl`.** The diffuse term is
   multiplied by `INV_PI` (`1/pi ~= 0.318`), darkening diffuse by a factor
   of ~3.14. The 2013 D3D9 fixed-function path used
   `LightColor * MaterialDiffuse * max(0, dot(N, L))` with **no** `1/pi`.
   The `LUX_PER_DIMMER` scaling and the ambient/diffuse/emissive balance are
   likewise unverified against the original.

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
- Verify the legacy lighting equation in `map_detail.wesl` against the D3D9
  fixed-function model. The `INV_PI` factor and the `LUX_PER_DIMMER` scaling
  must either match the original or stay marked fallbacks; no invented
  darkening factor.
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

## Result (implementation, 2026-12-08)

- `AuthoredMaterial::from_nif` converts `ambient`, `specular`, `emissive` and
  `emissive_color` with the single `material::srgb_channel_to_linear`
  transfer. `diffuse` keeps `Color::srgba`; its linear result matches the
  same transfer. The gloss power in `specular.w` and the legacy flag in
  `ambient.w` stay untouched. `scene_build` re-exports the helper so vertex
  colours use the same function.
- `authored_channels_share_the_srgb_to_linear_rule` pins every channel; the
  existing static-channel test now asserts the linear values.
- Camera output policy lives in `scene_light`:
  `SCENE_OUTPUT_TONEMAPPING = Tonemapping::None`,
  `SCENE_OUTPUT_EXPOSURE = Exposure::BLENDER`, and
  `SCENE_OUTPUT_DEBAND = DebandDither::Disabled`. The account scene, the
  vignette/panel cameras, the splash, the fade overlay and the particle
  fixture all use the same components. A unit test pins the policy.
- The `NiMaterialProperty` manifest note now documents the shared colour
  rule; `docs/generated/NIF_TRANSLATION_AUDIT.*` was regenerated for COMPACT
  and Legacy 2015.
- Before/after captures: `screenshots/p9.11-before-1280x720.png` (filmic
  tonemapping, mixed colour spaces) and
  `screenshots/p9.11-after-1280x720.png` (identity output, linear channels).
  The after image is more saturated and contrasty, matching the reported
  "duller" delta. The original-client side-by-side is not checked into the
  repository; that visual tolerance remains user-owned.
- `tools/verify` is green on the implementation tree.

## Sign-off (2026-12-10)

All code and test acceptance items are met.

- **User sign-off: accepted.** The owner accepted the account output (colour,
  contrast and lighting) directly. The original-client side-by-side proof is
  waived; the before/after captures stay local.
- `INV_PI` in `blinn_phong_term` and the diffuse term stays as the documented
  energy normalization. It is not a per-asset darkening factor. The
  original-client proof of the factor is waived by the same decision.
- `LUX_PER_DIMMER` keeps its measured calibration from `NIF-P8.6`.
- No per-asset colour, tonemapping or exposure constant exists. `tools/verify`
  is green.

The remaining runtime gap named in `docs/research/camera-light-fog.md` is the
per-material fog colour/depth and the `fogon`/`fogoff` consumer. That work is
not part of this task; it belongs to `GAME-005` and the map scene.
