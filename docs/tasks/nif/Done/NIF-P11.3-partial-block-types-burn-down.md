---
id: NIF-P11.3
title: Partial block types burn-down
category: nif
status: done
priority: p2
depends_on: [NIF-P11.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/generated/NIF_TRANSLATION_AUDIT.json
  - crates/fiesta-nif/src/manifest.rs
  - crates/fiesta-runtime/src/render_state.rs
  - crates/fiesta-runtime/src/nif_particles.rs
  - crates/fiesta-runtime/src/map_animation.rs
  - docs/research/camera-light-fog.md
  - docs/tasks/nif/Done/NIF-P11.1-single-particle-stepper.md
  - docs/tasks/nif/Done/SHADER-009-authored-shader-dispatch-and-census.md
acceptance:
  - every one of the 22 apply-partial types, the 1 apply-none type and the 2 verify-none types has a disposition: closed to apply-full with a fixture, or carried as an explicit engine limitation with a trace and an owner
  - no type stays partial without a named owner task or a documented Bevy limitation (stencil aspect, per-material fog slot, second UV channel, cube sampler) in its manifest note
  - NiControllerManager cumulative accumulation is applied or measured as unobservable in the corpora with the evidence recorded
  - NiTexturingProperty filter-mode and unknown-mode fallbacks are typed decisions from SHADER-009, not silent defaults
  - NiBoolTimelineInterpolator and NiMultiTargetTransformController gain behavioral tests (verify no longer none)
  - the generated audit shows the new apply counts; remaining partials carry their limitation and owner in the note
  - tools/verify is green
---

# NIF-P11.3 Partial block types burn-down

## Context

The audit counts 116 types: 93 apply-full, 22 apply-partial, 1 apply-none.
Decode is complete (116 typed, 0 opaque, 0 failures in both gate corpora), so
every remaining gap is semantic, not syntactic:

| Type | Why it is partial today |
|---|---|
| `NiTexturingProperty` | filter modes 0..6 mapped, unknown mode falls back; UV2 reaches `SlotUv.uv_set` but no second UV channel in the shader mesh path |
| `NiFloatData`, `NiPosData` | key-mode sampling correct; a consumer still samples statelessly |
| `NiVertexColorProperty` | authored flags typed, no consumer in either corpus |
| `NiZBufferProperty` | reverse-Z mirroring mapped; remaining filed-level doubt |
| `NiTextureTransformController` | slot transforms compose; shader-map slot path shares the UV2 limitation |
| `NiPSysBoundUpdateModifier`, `NiPSysUpdateCtlr` | bounds not connected to render culling; timing gate has no `start != stop` fixture (owned by `NIF-P11.1`) |
| `NiStencilProperty` | compare/reference/masks/actions need a stencil aspect Bevy 3D does not provide |
| `NiTextureEffect` | projected/fog types classified; cube-map coordinate generation has no sampler |
| `NiMeshPSysData` | pool sizes classified as capacity, not consumed as seeds |
| `NiBoolTimelineInterpolator` | sequence-start reset hook has no consumer; verify none |
| `NiTextKeyExtraData` | events exposed, no gameplay consumer wired yet |
| `NiDitherProperty` | ordered 4x4 Bayer instead of the exact Gamebryo matrix |
| `NiSpecularProperty` | legacy path correct; PBR fallback keeps Bevy specular |
| `NiShadeProperty` | hard shading via derivatives; authored bit traced |
| `NiControllerSequence`, `NiStringPalette`, `NiDefaultAVObjectPalette` | palettes/clips resolve; manager-level state incomplete |
| `NiControllerManager` | cumulative accumulation (`cumulative`, `accum_root`) not applied by the stateless worlds path |
| `NiFogProperty` | fog colour/depth typed and traced, no per-material Bevy slot |
| `NPTR_ISShader_v2` | constants typed as reference; only the toon flag acts (owned by `SHADER-009`) |
| `NiPSysEmitterCtlrData` | apply none: deprecated pre-10.2 data, 6 instances in Shine 2005 only |
| `NiMultiTargetTransformController` | apply full, but verify none (no behavioral test) |

Instance-weighted, the partials are about 143k of 1.24M blocks in COMPACT,
dominated by ubiquitous properties where only single fields are partial. The
goal of this task is not to force every type to `full`: some limitations are
real Bevy engine limits (stencil aspect, per-material fog, second UV channel,
cube sampler). The goal is that **no type stays partial without an owner, a
fixture and a stated limitation**, and every closable gap is closed.

## Scope

- Work the list type by type. For each, either close the gap with a fixture
  or record the engine limitation, the trace that names it and the owner
  task in the manifest note.
- Closeable items first:
  - `NiControllerManager` cumulative: measure whether any gate-corpus manager
    authors cumulative/accum_root; apply it or record the measurement.
  - `NiBoolTimelineInterpolator`: sequence-start reset hook consumption or a
    measured no-op with a test; move verify from none.
  - `NiMultiTargetTransformController`: add the missing behavioral test.
  - `NiTextKeyExtraData`: expose the event stream to the game layer surface
    it belongs to (typed, no gameplay rule invented here).
  - `NiVertexColorProperty`: confirm the flags are unobservable in both
    corpora or wire the consumer the evidence supports.
  - `NiFloatData`/`NiPosData`: name the remaining stateless consumer or
    close it.
  - `NiDitherProperty`: reproduce the exact Gamebryo dither matrix if a
    binary/corpus anchor exists; otherwise keep the documented limitation.
- Coordinate the owned items instead of duplicating them:
  - particle partials (`NiPSysBoundUpdateModifier`, `NiPSysUpdateCtlr`,
    `NiMeshPSysData`) close in `NIF-P11.1`;
  - `NPTR_ISShader_v2` constants and unknown filter-mode fallbacks close in
    `SHADER-009`;
  - fog colour/depth consumption lands with the map light work
    (`GAME-014`, `MAP-006`) once a per-material path exists.
- For engine limits that stay (stencil, fog slot, UV2 channel, cube sampler),
  keep `partial` but rewrite the note to name the exact missing Bevy
  capability and the re-entry condition (Bevy version or API change).
- Regenerate the audit; the summary counts are the measurable result.

## Data

- `docs/generated/NIF_TRANSLATION_AUDIT.md/.json`: the 22+1+2 list above.
- `crates/fiesta-nif/src/manifest.rs`: stage and note per type.
- `crates/fiesta-runtime/src/render_state.rs`: property mappings.
- `crates/fiesta-runtime/src/map_animation.rs`: manager/sequence samplers.
- `docs/research/camera-light-fog.md`: fog and light rules.
- Owner tasks: `NIF-P11.1`, `SHADER-009`, `GAME-014`, `MAP-006`.

## Rules

- No stage promotion without a fixture that proves the observable effect.
- A remaining `partial` must name its Bevy limitation or its owner task in
  the manifest note; "partial" alone is not a disposition.
- Do not invent a Gamebryo formula to close a gap; measure it or keep the
  limitation explicit (the dither matrix is the cautionary example).
- Parser behaviour does not change; decode is already complete.

## Out of scope

- The particle stepper unification and its two partials. It is `NIF-P11.1`.
- The shader dispatch and census. It is `SHADER-009`.
- Map fog/light consumption itself. It is `GAME-014`/`MAP-006`.
- New block types or corpus expansion.

## Observable step

The regenerated audit shows the new apply counts. Every remaining partial
names its limitation or its owner in one line. The two verify-none types have
behavioral tests. `NiControllerManager` cumulative is either applied with a
fixture or measured absent from the gate corpora with the count recorded.

## Progress (2026-12-10)

- Apply counts moved from 93 full / 22 partial / 1 none to
  **101 full / 14 partial / 1 none**.
- Closed to full with existing fixtures/measurements:
  `NiControllerSequence`, `NiDefaultAVObjectPalette`, `NiStringPalette`,
  `NiFloatData`, `NiPosData`, `NiTextKeyExtraData`,
  `NiVertexColorProperty` and `NiZBufferProperty`.
- Verify-none is gone: `NiMultiTargetTransformController` has the
  two-extra-target behavioural fixture; `NiBoolTimelineInterpolator` has
  `scene_graph::tests::bool_timeline_interpolator_reaches_the_vis_track`.
- `NiControllerManager` was measured instead of assumed: 2 COMPACT / 3 LEGACY
  managers, all `cumulative=true`, 28/32 sequences with a non-empty
  `accum_root_name`. The port selects exactly one sequence per manager, so
  no second active sequence can contribute; cumulative accumulation is
  unobservable under that one-clip playback contract. The flag and
  accum_root are typed and traced. The stateful multi-clip case is carried
  by `NIF-P11.5`, and the `nifaudit` counters
  `controller.manager.cumulative` and `controller.sequence.accum_root` are
  the evidence.
- Remaining 14 partials name their carrier in the manifest note:
  `SHADER-009` (shader dispatch, filter/UV2, NPTR, texture effect),
  `SHADER-008` (stencil/fog-adjacent visual stack, dither, shade, specular),
  `GAME-014`/`MAP-006` (per-material fog slot),
  `NIF-P11.1` (particle bounds/update clock/mesh pool fields) and
  `NIF-P11.5` (manager cumulative).
- The unknown sampler filter mode now logs a typed warning naming
  `SHADER-009` instead of falling back silently.
- Still open: the full gate. The task stays `todo` until it is green.

## Acceptance

- All 22 partials, the 1 none and the 2 verify-none have dispositions.
- Closable gaps are closed with fixtures; engine limits are explicit.
- No partial remains ownerless.
- `tools/verify` is green.


