---
id: SHADER-008
title: In-game post-process stack and authored effect wiring
category: nif
status: todo
priority: p1
depends_on: [SHADER-007, NIF-P9.11]
evidence:
  - crates/fiesta-runtime/src/screen_effect.rs
  - crates/fiesta-runtime/src/outline.rs
  - crates/fiesta-runtime/src/scene_light.rs
  - crates/fiesta-runtime/examples/shader_showcase.rs
  - game/src/main.rs
  - game/src/menu/scene.rs
  - game/src/menu/mod.rs
  - docs/tasks/nif/Done/SHADER-007-glow-and-grayscale-post-process.md
  - docs/tasks/nif/Done/NIF-P9.11-authored-colour-and-lighting-output.md
acceptance:
  - Bloom, ColorGrading, Vignette, ChromaticAberration, FilmGrain, DepthOfField and MotionBlur are typed stages in one runtime preset and reach the 3D scene camera; the UI, vignette, screen-space and fade cameras stay ungraded
  - Tonemapping None, Linear and TonyMcMapface are selectable; the preset records that None disables color grading, exposure and dither, so graded modes use Linear or TonyMcMapface
  - Film Grain is a custom WGSL fullscreen pass because Bevy 0.20 has no FilmGrain component; it composes with Bloom and the effect stack
  - the preset separates authored and engine effects (GlowScreen, Grayscale, SpectralGlow, and the 2015 Haze/DoF/AfterImage candidates) from modern non-vanilla stages; Depth of Field uses the 2015 parameters only when the effect and mask are located, and AfterImage is not renamed Motion Blur
  - authored GlowScreen, Grayscale and SpectralGlow roles attach a ScreenEffect when the scene shader names select them; a typed debug force mode applies one on the menu for inspection
  - authored Line shapes produce an OutlineMaterial hull in the scene build, not only in the showcase
  - env A/B switches for the post stack, tonemapping, authored effect and outline exist; a deterministic trace names every stage and its source
  - fixed captures cover 720p and 1080p, post off and on, the tonemapping A/B and the three forced authored effects; the 1080p release run stays at vsync 60
  - every aesthetic value is a ValueSource fallback with a stable reason and is documented as a user-requested non-vanilla visual preset
  - no per-scene branch is added; tools/verify is green
---

# SHADER-008 In-game post-process stack and authored effect wiring

## Context

The runtime already contains the shader work, but the game does not use it:

- `game/src/main.rs` registers only `FiestaMaterialPlugin`. `OutlinePlugin`
  and `ScreenEffectPlugin` exist only in
  `crates/fiesta-runtime/examples/shader_showcase.rs`.
- The menu cameras use `SCENE_OUTPUT_TONEMAPPING = Tonemapping::None`,
  `SCENE_OUTPUT_EXPOSURE = Exposure::BLENDER` and
  `SCENE_OUTPUT_DEBAND = DebandDither::Disabled`. Bevy documents `None` as
  "no color grading, exposure, or dither applies", so a `ColorGrading`
  component would be ignored until the camera switches to `Linear` or a
  filmic transform.
- `scene_build` selects terrain, toon and glass materials from the authored
  shader name, but it never attaches a `ScreenEffect` and never builds an
  outline hull. Those paths exist only in the showcase.
- The menu NIFs (`LoginBackground`, `selectBack`, `SelectCam`, `SelectPanel`,
  `CharacterGlowall`, `fairy`) contain no authored shader names for
  `FxGlowScreenEffect`, `Grayscale`, `SpactralGlow`, `NPToon`, `PgLine`,
  `ComplexGlassT` or `PgTerrain`. Authored effects therefore need an explicit
  debug force mode in the menu; real authored selection becomes visible with
  map and character content.

The user asked for the full post-process set: Bloom, Color Grading, Vignette,
Chromatic Aberration, Film Grain, Depth of Field and Motion Blur, plus a
tonemapping A/B and the authored Glow/Grayscale/Spectral effects in the menu.

## Binary evidence (2026-12-10)

Both gate binaries carry the D3DX9 shader/effect framework
(`D3DXCompileShader`, `D3DXCreateEffectFromFileA`, `NiD3DXEffectShader`,
`NSB`/`NSF`, `MaskShader`, `renderstate_entry_*`, `TCI_*`). The post-process
family is much smaller than a modern engine:

| Effect | 2008 | 2015 | Measured names |
|---|---|---|---|
| GlowScreen | yes | yes | `CGlowScreenEffect`, `FxGlowScreenEffect`, `FxGlownessBlurringFilter`, `FxDownScale4x4Filter`, `Glowness`, `BlendFactor`, `NumBlurring`, `DownScaling`, `GaussFactor` |
| Grayscale | shader file | yes | `Grayscale.fx`, `FxSkinning_Greyscale`, `FxNoSkinning_Greyscale` |
| SpectralGlow | yes | yes | `SpactralGlow.fx`, `FxSkinning_SpactralGlow`, `FxNoSkinning_SpactralGlow`, `CSpactralGlow_Shader_Controller` |
| Haze | no | engine class | `CHazeScreenEffect`, `FxHazeRender`, `g_Haze_X_Scale`, `g_Haze_Y_Scale`, `HazeAccumulator` |
| Depth of Field | no | engine class | `CDepthOfFieldEffect`, `FxDOFEffectWithNoMRT`, `g_fDOFDistance`, `g_fDOFFalloff`, `res effect\MaskMap01.dds` |
| AfterImage | no | engine class | `CAfterImageEffect`, `FxAfterImage`, `g_fRate` |
| Tonemapping | no | no | no ToneMap/Tony/ACES/AgX string |
| Color grading | no | no | no ColorGrade/contrast/saturation/lift string; the 2015 `Gamma` hits are libpng decoder messages |
| HDR bloom | no | no | no Bloom/HDR pipeline string; `D3DFMT_A16B16G16R16F`, `R16F` and `R32F` formats exist |
| Vignette, Chromatic Aberration, Film Grain, Motion Blur | no | no | no matching string |

The 2015 `Haze`, `DepthOfField` and `AfterImage` classes have **no shipped
`.fx` file** in the 22-file `shader/` directory, and `res effect\MaskMap01.dds`
is not present in the 2015 corpus. They are engine classes and effect names,
not proven active authored effects. The 2008 client has no Haze/DoF/AfterImage
class at all.

The fidelity split is therefore:

- **Authored/engine:** GlowScreen (a downsample/blur/glow/blend pass, not HDR
  bloom), Grayscale, SpectralGlow, and the 2015 Haze/DoF/AfterImage candidates.
- **Modern, non-vanilla:** HDR Bloom, ColorGrading, Vignette, Chromatic
  Aberration, Film Grain and Motion Blur. AfterImage is not Motion Blur; if it
  is reproduced, it keeps its own name and parameters.

## Scope

- Add a typed graphics preset in `fiesta-runtime` (for example
  `ScenePostProcess`) that owns every stage and its parameters:
  - Bloom: intensity, low-frequency boost, threshold, composite mode.
  - ColorGrading: global exposure, temperature, tint, hue, post saturation,
    midtone range, and the shadow/midtone/highlight contrast, saturation,
    gamma, gain and lift.
  - Vignette, ChromaticAberration and LensDistortion from Bevy's effect stack.
  - DepthOfField and MotionBlur with their Bevy requirements and prepasses.
  - Film Grain: a new custom WGSL fullscreen pass, because Bevy 0.20 has no
    `FilmGrain` component. Reuse the `FullscreenMaterial` pattern from
    `screen_effect.rs`; do not invent a second render-node framework.
  - Tonemapping: `None`, `Linear` and `TonyMcMapface`, with the documented
    rule that `None` disables grading.
  - Treat the 2015 engine classes `CHazeScreenEffect`, `CDepthOfFieldEffect`
    and `CAfterImageEffect` as candidate authored paths. Use their measured
    parameters only when the effect and its asset are located; otherwise keep
    them as marked modern fallbacks. AfterImage keeps its own name and is not
    Motion Blur.
- Attach the preset to the 3D scene camera only. The vignette camera, the
  screen-space panel camera, the Bevy UI camera and the fade camera keep
  their current output policy.
- Register `OutlinePlugin` and `ScreenEffectPlugin` in the game.
- Scan the composed scene's authored shader names through
  `shader_library::lookup` and attach `ScreenEffect` for `GlowScreen`,
  `Grayscale` or `SpectralGlow` when present. Add a typed debug force mode so
  the menu can show each effect even though its NIFs do not author one.
- Generate an `OutlineMaterial` hull for authored `Line` shapes in the scene
  build. The showcase code is the reference; the runtime path is generic.
- Add env A/B switches, for example:
  - `FIESTA_POST=off|bloom|grade|full`
  - `FIESTA_TONEMAP=none|linear|tony`
  - `FIESTA_POST_EFFECT=none|glow|grayscale|spectral`
  - `FIESTA_OUTLINE=0|1`
- Add a deterministic trace that names each stage, its enabled state, its
  source and its effective values.
- Capture before/after at 1280x720 and 1920x1080, post off/on, tonemapping
  A/B and the three forced authored effects. Re-run the release benchmark.
- Document the feature as a user-requested non-vanilla visual extension. Every
  aesthetic value is a marked fallback until the user calibrates it.

## Data

- Bevy 0.20: `bevy::post_process::bloom::Bloom`,
  `bevy::post_process::dof::DepthOfField`,
  `bevy::post_process::motion_blur::MotionBlur`,
  `bevy::post_process::effect_stack::{Vignette, ChromaticAberration,
  LensDistortion}` and `bevy::render::view::ColorGrading`.
- Existing runtime: `screen_effect.rs`, `outline.rs`, `scene_light.rs`,
  `scene_build.rs` and `shader_library.rs`.
- Existing game composition: `game/src/main.rs`, `game/src/menu/scene.rs`
  and `game/src/menu/mod.rs`.

## Rules

- One typed preset, no per-scene or per-map `if`.
- UI cameras are never graded; the UI text stays crisp.
- `Tonemapping::None` is not a graded mode. Do not add `ColorGrading` and
  expect it to work under `None`.
- Film Grain is a real WGSL pass, not a fake noise texture on a panel.
- A missing authored effect is not an error; it is a typed `None` state.
- A forced effect is a debug path, not the default and not a scene rule.
- Every aesthetic value needs a stable fallback reason and a capture.
- Do not change the NIF manifest for this task; no block type changes.

## Out of scope

- Map terrain, glass and authored fog/light content. It is `GAME-014`, after
  `GAME-005`.
- The OptionSet rows and persistence. It is `UI-028`.
- New NIF block parsing or manifest coverage.
- A per-map graphics preset.

## Progress (2026-12-10)

- The preset initially shipped disabled by default (`FIESTA_POST` unset
  meant Off) and gated authored screen effects behind the modern preset,
  so neither rendered in a normal launch. Authored selection is now
  independent of the preset mode, the default is Full with Linear
  tonemapping for graded modes, and the map camera carries the same
  preset fed by the roles its instances resolved.
- Stacking separate `FullscreenMaterial` passes (custom bloom, film
  grain, screen effect) plus the Bevy effect stack made the effective
  stage set frame-dependent on the animated menu camera: measured
  discrete global brightness states toggling in irregular bursts, with
  DepthOfField/MotionBlur states additionally destroying leaf alpha.
  The game path now uses one merged fullscreen pass (`ScenePostPass`,
  `scene_post.wesl`) applying bloom, authored screen effect, vignette,
  chromatic aberration and film grain in a fixed order; DepthOfField
  and MotionBlur are opt-in stages (`FIESTA_DOF` / `FIESTA_MOTION`)
  until their prepass interaction is understood. After the merge the
  user confirmed the flicker is gone and CA/grain render.
- Bloom starting calibration changed from threshold 0.9 / intensity
  0.04 (invisible on the clamped LDR output) to 0.8 / 0.8; still a
  `VISUAL_SIGNOFF_OPEN` fallback awaiting user calibration.
- Film grain and chromatic aberration were removed from the default
  preset at the user's request (still switchable via `FIESTA_GRAIN` /
  `FIESTA_CA`); bloom stays as the modern equivalent of the authored
  glow. First contrast calibration against the user's original-client
  terrace screenshot: exposure -0.25 EV, deeper shadows (gain 0.8,
  contrast 1.15) and saturation 1.12, measured on the charselect
  capture (ground 147 -> 128, sky 139 -> 107). Still
  `VISUAL_SIGNOFF_OPEN` pending the user's look approval.
- Fixed alongside: character/NPC/monster toon shapes select their ramp
  through the `ToonRampIndex` integer extra, which the dispatch did not
  read (see `NIF-P11.5` research update). The dispatch now validates
  the ramp slot and `scene_build` takes the ramp from that authored
  shader-map slot.

## Observable step

The menu 3D background renders with Bloom and the full post-process stack at
1280x720 and 1920x1080. A trace names every active stage and its values. The
A/B captures show the difference between `Tonemapping::None`, `Linear` and
`TonyMcMapface`, and between post off and post full. The forced Glow,
Grayscale and Spectral captures show the authored screen effects on the menu.
The release run still holds vsync 60 at 1080p.

## Acceptance

- The 3D scene camera carries the typed preset; the UI, vignette,
  screen-space and fade cameras do not.
- Bloom, ColorGrading, Vignette, ChromaticAberration, FilmGrain, DepthOfField
  and MotionBlur are individually switchable and traced.
- The tonemapping A/B is selectable and documented; the graded modes use
  `Linear` or `TonyMcMapface`.
- Authored Glow/Grayscale/Spectral effects attach when the scene selects
  them; the debug force mode works on the menu.
- Authored `Line` shapes get an outline hull in the scene build.
- Fixed captures and the 1080p release benchmark are attached to the task.
- `tools/verify` is green.
