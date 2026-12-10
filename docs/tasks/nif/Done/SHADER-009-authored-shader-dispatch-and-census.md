---
id: SHADER-009
title: Authored shader dispatch and name census
category: nif
status: done
priority: p2
depends_on: [SHADER-001, SHADER-002, SHADER-003, SHADER-004, SHADER-005, SHADER-006, SHADER-007]
evidence:
  - crates/fiesta-runtime/src/shader_library.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/examples/shader_showcase.rs
  - docs/formats/shader-library.md
  - docs/tasks/nif/Done/SHADER-001-shader-library-inventory.md
  - docs/tasks/nif/ToDo/SHADER-008-in-game-post-process-stack.md
acceptance:
  - a corpus census counts every authored shader name (NiTriShape shader field and ShaderExtra) in both gate corpora with its spelling variants, registry role and resolved target path; docs/generated/SHADER_NAME_CENSUS.md is generated and committed
  - every authored name in the census resolves to a registry role and a target path, or is a typed unknown with a stable reason; the gate fails on a new unknown name
  - one dispatch function in fiesta-runtime resolves name, extras and bound slots into a typed ShaderDecision; scene_build compares no shader-name literals itself
  - missing or out-of-range authored slot indices are a typed fallback with a stable reason, never a silent default index; a measured engine default is documented with its evidence
  - the filename-contains-toon heuristic is removed or demoted to a documented fallback with a reason; the toon decision uses the registry and the authored extras
  - the material cache digest includes the shader decision, so different modes never collide in one material
  - one authored fixture per registry role asserts the decision and its material parameters (AlphaBlend, VertexAlphaBlend, Terrain, Skinning, SkinningShadow, Toon, Line, Glass, GlowScreen, Grayscale, SpectralGlow)
  - a gate guard rejects shader-name literals outside the dispatch module and its tests
  - SHADER-008 consumes the authored roles from the dispatch decision, not from a second name scan
  - original .NSB/.NSF/.FX/.HSL/.VSH files stay local and are never loaded or committed; tools/verify is green
---

# SHADER-009 Authored shader dispatch and name census

## Context

Authored shaders appear to not load. The original files are never the problem:
the client `.NSB`/`.NSF`/`.FX`/`.HSL`/`.VSH` files stay local by design and
Bevy cannot load them. The port maps an authored shader name to a WGSL or
Bevy path. That mapping currently lives in several places and can drift:

- `shader_blend` in `scene_build` compares the authored name exactly against
  four literals (`AlphaTextureBlender`, `AlphaTextureBlender11`,
  `VCAlphaTextureBlender`, `PgTerrain`/`PgTerrain_NL`). No match returns the
  default blend, which silently renders the standard material.
- Glass uses two more literals; Line goes through `shader_library::lookup`;
  Toon goes through extras markers plus a heuristic that checks whether a
  texture file name contains `toon`.
- The registry in `shader_library` knows 11 roles and its `lookup` documents
  that a consumer must report unknown names instead of silently falling back.
  `shader_blend` does not use `lookup` and reports nothing.
- Missing slot extras silently default to indices `0`, `1`, `2`; out-of-range
  indices silently fall back to the standard path.
- `authored_shader_roles` can find the screen-effect roles, but the game does
  not call it yet; that wiring is `SHADER-008`.
- The skinning family renders through `StandardMaterial`. That may be
  correct, but today it is indistinguishable from "name not recognised".

Nobody counts which authored names actually occur in the corpora, in which
spelling, or whether each one reaches its intended path. That census is the
accounting sum; the single dispatch boundary is the permanent fix, in the
same spirit as `NIF-P11.0` for transforms.

## Scope

### Phase A: census

- Sweep both gate corpora (COMPACT and Legacy 2015) and count every authored
  shader name from `NiTriShape`/`NiTriStrips` shader fields and
  `ShaderExtra` blocks.
- Record the exact spellings (case, extensions, prefixes, technique parts).
- Classify each name: registry role, target path, occurrence count, and
  `unknown` where the registry has no entry.
- Generate `docs/generated/SHADER_NAME_CENSUS.md` from the sweep tool and
  commit it. The gate fails on a new unknown name.

### Phase B: one dispatch boundary

- Add one dispatch function in `fiesta-runtime` (for example
  `resolve_shader_decision`) that takes the authored name, the shape extras
  and the bound-slot state and returns a typed `ShaderDecision`:
  - role and target path for known names;
  - blend/glass/toon parameters for the material roles;
  - a typed fallback with a stable reason for unknown names, missing extras
    or unbound slots.
- Resolve names through `shader_library::lookup` only. Normalise only the
  spelling variants the census measured; each variant gets a test.
- Missing extras are a typed fallback. An index default is allowed only with
  measured engine evidence, recorded in the census/task.
- Remove the direct name comparisons from `scene_build`; it consumes the
  decision. Remove or demote the filename-contains-`toon` heuristic.
- Include the decision in the material cache digest.
- `SHADER-008` consumes the authored screen-effect roles from the decision
  attached to the scene plan, not from a second scan.

### Phase C: fixtures and guard

- One authored fixture per registry role asserting the decision and the
  material parameters (the showcase already covers terrain, glass, toon and
  line; add the remaining roles).
- A gate guard in the spirit of `tools/check_game_layering` that rejects
  shader-name literals outside the dispatch module and its tests.
- A deterministic trace (env-gated per part, counted in summary) that names
  part, authored name, decision and fallback reason.

## Data

- `crates/fiesta-nif`: `geom.shader` field and `ShaderExtra` blocks.
- `crates/fiesta-runtime/src/shader_library.rs`: the 11-role registry.
- `crates/fiesta-runtime/src/scene_build.rs`: current blend/glass/toon/line
  selection and the material digest.
- `crates/fiesta-runtime/examples/shader_showcase.rs`: existing fixtures.
- `docs/formats/shader-library.md`: inventory and port results.
- The gate corpora for the census sweep.

## Rules

- One dispatch owner. No name literals in `scene_build` or `game/`.
- Normalisation comes from the census, never from guessing a spelling.
- An unknown or unbound shader is a typed fallback with a counted trace, not
  a silent standard material.
- The registry is the single source of truth for names and roles. A new
  authored name enters through the census, not through a local comparison.
- Original shader files stay local; never load or commit NSB/NSF/FX/HSL/VSH.
- No per-scene or per-asset shader branch.

## Out of scope

- Loading original shader files or a NSB translator (forbidden by design).
- The post-process preset itself. It is `SHADER-008`.
- Map-scene shader content. It is `GAME-014`, which consumes this dispatch.
- New WGSL effects beyond the existing `SHADER-002` to `SHADER-007` ports.

## Observable step

The census lists every authored name in both corpora with its role and path.
A synthetic shape with each registry name resolves to the expected decision;
a deliberately unknown name fails the census check and is traced as a typed
fallback. Rou, the account background and the showcase fixtures render as
before, now through the single dispatch.

## Progress (2026-12-10)

- Census: `fiesta-runtime/examples/shader_census.rs` walks both gate corpora
  and writes `docs/generated/SHADER_NAME_CENSUS.md`; `tools/verify` regenerates
  it and fails on drift. Measured 6 authored `NiGeometry` names plus the
  `NPTR_IS/PTSEV2` `ShaderExtra` pair, 0 unknown instances. All observed
  material shapes carry their required slot extras; missing/out-of-range
  counts are 0.
- Dispatch: `fiesta_runtime::shader_dispatch::resolve_shader_decision` is the
  only name + extras + slot owner. It returns a typed `ShaderDecision` with
  `ShaderBlend`, toon/glass/line flags and stable fallback reasons
  (`SHADER_NAME_UNKNOWN`, `SHADER_SLOT_MISSING`, `SHADER_SLOT_OUT_OF_RANGE`,
  `SHADER_SLOT_UNBOUND`).
- `scene_build` consumes the decision for blend/glass/line/toon. The
  filename-contains-`toon` heuristic is removed; toon comes from the registry
  role or the authored toon marker/extra. `ScenePlan.shader_roles` is built
  from the decisions, and the menu `BackgroundPlan` passes those roles to
  SHADER-008 instead of rescanning NIF names.
- The material digest includes the typed decision. A synthetic per-role test
  covers all 11 registry roles; the real showcase keeps terrain/glass/toon/line.
- The gate guard `tools/check_shader_literals` fails on a registered name
  outside `shader_library.rs`/`shader_dispatch.rs` and test modules.
- The per-part `NIF_TRACE_SHADER_BLEND` trace names the decision and fallback;
  the `scene skips` summary counts `shader-fallback=N`.
- The census now lists the five registry roles without a gate-corpus shape
  (`SkinningShadow`, `Line`, `GlowScreen`, `Grayscale`, `SpectralGlow`).
  Those roles are exercised by the synthetic dispatch fixture; no authored
  gate-corpus NIF exists for them.
- The full gate is green. The remaining visible fallback in Rou is
  `UR_river.nif` (`PgTerrain`, `SHADER_SLOT_UNBOUND`), counted instead of
  silent; it was already the pre-task fallback path.

## Acceptance

- The census is generated, committed and gate-checked; no unknown names.
- One dispatch function owns name resolution, extras and slot validation.
- No shader-name literal remains outside the dispatch module and tests.
- Every registry role has an authored fixture asserting its decision.
- `SHADER-008` reads authored roles from the decision.
- `tools/verify` is green.

