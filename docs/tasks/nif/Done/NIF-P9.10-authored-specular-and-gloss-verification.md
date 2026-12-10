---
id: NIF-P9.10
title: Authored specular and gloss verification
category: nif
status: done
priority: p2
depends_on: [NIF-P9.3]
evidence:
  - crates/fiesta-runtime/src/map_detail.wesl
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - docs/tasks/nif/Done/NIF-P9.3-material-specular-shade-dither-fog.md
acceptance:
  - the authored NiMaterialProperty specular colour and glossiness reach the specular lighting without an invented intensity scale
  - AUTHORED_SPECULAR_SCALE is replaced by a verified mapping or kept as an explicit marked fallback with a stable reason, not a user-calibrated guess
  - gloss_to_perceptual_roughness is verified against an original-client frame or stays a documented Assumption
  - the hardcoded non-legacy reflectance 0.5 is documented as a PBR default or replaced by the authored term
  - a side-by-side capture of a specular surface matches the original shine within the agreed visual tolerance
  - no per-asset specular or gloss constant is added; tools/verify is green
---

# NIF-P9.10 Authored specular and gloss verification

## Context

`NIF-P9.3` closed the read path: every authored `NiMaterialProperty` channel
is consumed. `AuthoredMaterial::from_nif` reads `ambient`, `diffuse`,
`specular`, `emissive`, `glossiness` and `alpha`, and
`gloss_to_perceptual_roughness` converts the authored Blinn-Phong power.

The authored values are **not** the invented part. What is invented are the
calibrations layered on top:

- `map_detail.wesl` multiplies every specular term by
  `AUTHORED_SPECULAR_SCALE = 0.5`. The comment states the authored specular
  intensity is "still waiting for an original-client frame" and that 0.5 is a
  user-calibrated reduction that removes the white shine.
- `gloss_to_perceptual_roughness` uses the standard Blinn-Phong/GGX
  conversion `alpha = sqrt(2 / (p + 2))`; this is a plausible formula but it
  is not measured against the original.
- `scene_build.rs` sets `reflectance` to `0.5` for non-legacy materials as a
  PBR default.

The reported visual review confirms the shine looks wrong even though the
authored `NiMaterialProperty` block carries the correct `Specular Color` and
`Glossiness` in NifSkope.

## Scope

- Verify the authored specular intensity against an original-client frame and
  remove the invented `AUTHORED_SPECULAR_SCALE`, or keep it only as a marked
  fallback with a stable reason once the real scale is known.
- Verify the glossiness-to-roughness mapping against the original; keep it as
  a documented Assumption if no public Gamebryo source proves it.
- Decide whether the non-legacy `reflectance = 0.5` should come from the
  authored material or stay a marked PBR default.
- Compare a specular surface (the NifSkope fixture with `Glossiness = 10.0`)
  side by side with the original and record the delta.
- Keep the legacy ambient/specular/emissive model in `map_detail.wesl`; do not
  switch authored materials to Bevy's dielectric specular path.

## Acceptance

- The authored `NiMaterialProperty.specular` colour and `glossiness` drive the
  shine without an invented intensity scale.
- `AUTHORED_SPECULAR_SCALE` is either gone or a documented fallback.
- The gloss mapping is verified or explicitly an Assumption.
- A side-by-side capture matches the original specular intensity within the
  agreed visual tolerance.
- No per-asset specular or gloss constant exists.
- `tools/verify` is green.

## Out of scope

- New shader families (`SHADER-002`, `SHADER-005`, `SHADER-006`).
- Full PBR rework or a switch to Bevy's dielectric specular.
- Texture slot semantics (`NIF-P9.1`).
- Per-object material overrides.

## Result

Done 2026-12-08.

- User visual decision: `AUTHORED_SPECULAR_SCALE` is **0.25**, replacing the
  earlier 0.5 calibration ("Specular Shine / Gloss 0.25"). The authored
  `NiMaterialProperty` specular colour and glossiness still drive the
  highlight shape and tint; the global scale only controls its intensity.
- The scale remains an explicit marked fallback:
  `material::AUTHORED_SPECULAR_SCALE` is
  `ValueSource::Fallback { value: 0.25, reason: VisualSignoffOpen }`. The
  WGSL constant carries the same value and a unit test keeps both in sync.
  It is global and documented, never a per-asset value.
- `gloss_to_perceptual_roughness` stays a documented Assumption: the
  Blinn-Phong/GGX conversion `(2 / (p + 2))^0.25` is the standard formula,
  but no public Gamebryo source or captured original-client frame proves the
  exponent. The doc comment names `VISUAL_SIGNOFF_OPEN`.
- The hardcoded non-legacy `reflectance = 0.5` is now the named
  `material::PBR_DEFAULT_REFLECTANCE`, documented as Bevy's
  `StandardMaterial::default().reflectance`; a unit test asserts the match.
  Authored legacy materials keep `0.0` so the dielectric path is not counted
  twice.
- Visual sign-off: the 0.25 calibration is the user's agreed value
  (2026-12-08, reaffirmed 2026-12-10). The original-client frame is not
  checked in; the owner waived the side-by-side proof on 2026-12-10. The value
  stays a marked fallback because it is a visual calibration, not a measured
  original-client value.
- No per-asset specular or gloss constant was added. `tools/verify` is green.
