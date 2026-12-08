---
id: SHADER-001
title: Shader library inventory and WGSL mapping
category: nif
status: todo
priority: p2
depends_on: [NIF-P9.0]
evidence:
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/map_detail.wesl
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/nif_extras.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-nif/src/manifest.rs
acceptance:
  - every shader file in the local client shader/ directory is inventoried with type, purpose and authored references
  - each shader is mapped to MapMaterial, StandardMaterial, MaterialExtension, a post-process or a typed missing capability
  - the shader registry is keyed by authored name/role, not by file path or scene name
  - the original NSB, FX, HSL and VSH files stay local; no binary or source copy is committed
  - a report lists the port tasks and the shaders that are not needed for the current slices
  - tools/verify is green
---

# SHADER-001 Shader library inventory and WGSL mapping

## Context

The client ships a `shader/` directory with Gamebryo and DirectX 9 artefacts:

- `.NSB` / `.NSF`: compiled Gamebryo shader and shader definitions
- `.fx`: DirectX 9 Effects files
- `.hsl`: HLSL source
- `.vsh`: vertex shader source/assembly

Bevy 0.20 uses wgpu and WGSL. It cannot load NSB, D3D9 Effects, DXBC or
Gamebryo shader binaries. The shader files are reference material for the
effects, not runtime assets.

The current runtime already has `MapMaterial` and `map_detail.wesl` for NIF
render state. The shader library must extend that path, not create a second
shader system.

## Scope

- Inventory the local client shader directory:
  - AlphaTextureBlender / AlphaTextureBlender11 / VCAIphaTextureBlender
  - PgTerrain / PgTerrain_NL
  - Skinning / FxSkinning_Shadow
  - NPAniLine / NPAniToon / NPLine / NPToon / PgAniLine / PgLine
  - Glass
  - FxGlowScreenEffect / SpectralGlow / Grayscale
- Find which authored NIF, UI, map or effect data references each shader name.
  Use the corpus and `NPTR_ISShader_v2`/material names, not guesses.
- Define a shader registry:
  - authored name/role
  - material family
  - required textures/uniforms/render state
  - implemented path or typed missing capability
- Map each shader to:
  - `MapMaterial` / `map_detail.wesl` extension
  - Bevy `StandardMaterial` / `MaterialExtension`
  - a post-process pipeline
  - a typed `missing` entry with a reason
- Decide which shaders are needed for the current account/menu, map and
  character slices and which can wait.
- Do not implement the ports in this task; create the registry, report and
  follow-up tasks.

## Acceptance

- The inventory covers every file in the local `shader/` directory.
- Every shader has a registry row and a consumer/port decision.
- The report names references from authored data, not only folder names.
- No NSB/FX/HSL/VSH file is committed or loaded by the runtime.
- Follow-up port tasks are named.
- `tools/verify` is green.

## Out of scope

- Porting the effects (SHADER-002 to SHADER-007).
- A binary NSB or D3D9 Effects translator.
- New gameplay or UI screens.
