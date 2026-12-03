---
id: NIF-P2.2
title: Controller manager and sequence playback
category: nif
status: done
priority: p2
closed: 2026-12-03
depends_on: [NIF-P2.1]
evidence:
  - crates/fiesta-runtime/src/scene_graph.rs
  - crates/fiesta-runtime/src/map_animation.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - one selected sequence drives the node, not every loose controller
  - weight, cycle, text keys and blending have tests
  - NiControllerManager and NiControllerSequence stages are updated
  - tools/verify is green
---

# NIF-P2.2 Controller manager and sequence playback

## Context

`NiControllerManager` is parsed and ignored. `NiControllerSequence` is used
only by the KF character path, not by NIF scene playback. Loose controllers
inside a managed NIF play together today.

## Evidence

- 2 COMPACT and 3 LEGACY managers.
- 28 and 32 sequences.
- 1,757 and 1,905 controlled blocks.
- 439 and 412 text-key extras.

## Scope

- Select one active sequence per manager.
- Apply weight, cycle and text keys.
- Blend between sequences only where the authored data supports it.
- Do not let loose controllers inside a managed NIF play unconditionally.

## Acceptance

- A managed NIF fixture proves that only the selected sequence drives the
  node.
- Text keys fire at the authored times.
- A KF character still works through the existing KF path.
- `NiControllerManager` and `NiControllerSequence` are updated in the
  manifest.

## Implementation

`scene_graph::build_sequence_managers` owns the manager layer:

- Every `NiControllerManager` becomes a `SequenceManager` with one
  `SequenceClip` per authored sequence.
- Controlled-block node names come from the sequence string palette; the
  manager's `NiDefaultAVObjectPalette` resolves names to blocks, with the scene
  graph names as fallback. Empty names are never mapped.
- `NiTransformInterpolator` + `NiTransformData` blocks become `NodeTrack`s and
  use the same authored interpolation sampler as loose controllers and KF.
  `NiVisController` + `NiBoolInterpolator` blocks become `VisTrack`s.
  `NiTextKeyExtraData` is copied into the clip.
- BSpline sequence interpolators are counted and deferred to `NIF-P2.3`.
  Particle emitter controls are deferred to `NIF-P3`.

Managed NIFs no longer play loose controllers:

- `NiTransformController`, `NiKeyframeController`, `NiVisController` and
  `NiMultiTargetTransformController` are suppressed when the NIF has a manager.
  Unmanaged NIFs keep the old path.
- `NodeAnimation::worlds`/`visible` use a default playback: one clip per
  manager, preferring the authored `stand`/`idle` loop and otherwise the first
  clip with tracks or visibility.

`map_animation` owns playback:

- `SequencePlayback` selects one clip per manager; only the first playback for
  a manager is used.
- The authored clip weight and the caller weight multiply. Each track blends
  base pose -> clip pose, so a weight of 0.5 lands halfway.
- `SequenceClip.cycle_type` maps 0 loop, 1 reverse/ping-pong and 2 clamp.
  Sequence frequency scales elapsed time; tracks sample in authored time.
- `NodeAnimation::text_events` returns text keys in scene time. Loop clips
  repeat their keys on every period; clamp clips fire once.
- `SequenceFade` is explicit caller state because NIF sequences carry no
  transition table. Only nodes present in both clips crossfade.
- Sequence accumulation roots and multi-sequence priority blending are parsed
  but not applied; they remain in the manifest note.

## Verification

Unit tests in `scene_graph`:

- `managed_nif_plays_only_selected_sequence`: a managed fixture selects
  `stand`, ignores a loose x=100 controller, switches to `attack`, and applies
  weight 0.5.
- `sequence_clamp_holds_the_last_authored_frame`.
- `sequence_fade_blends_two_clips`.
- `text_keys_fire_at_authored_times`.
- `corpus_managed_character_selects_an_idle_sequence`: EglackMad has 14 clips,
  defaults to `Stand`, and `Stand` vs `Attack` changes at least one node.

Unit tests in `map_animation`:

- `sequence_cycle_loop_reverse_and_clamp` uses the same 0 -> 10 track at
  t=12 and expects 2, 8 and 10.
- `sequence_loop_repeats_text_keys` expects keys at 0.5, 1.5 and 2.5.

Corpus: EglackMad (COMPACT/Legacy) 14 clips, Helga 14, M_MajesticLion 4.
EglackMad COMPACT has 852 `NiTransformInterpolator` and 344
`NiBSplineCompTransformInterpolator` sequence blocks; the BSpline ones stay
deferred.

Manifest: `NiControllerManager`, `NiControllerSequence`, `NiStringPalette`,
`NiDefaultAVObjectPalette` and `NiTextKeyExtraData` move to partial/partial
with unit verification. Generated report:
`docs/generated/NIF_TRANSLATION_AUDIT.md`.

`cargo test -p fiesta-runtime`: 71 passed. `tools/verify` is the acceptance
gate.

## Out of scope

BSpline sequences. They are NIF-P2.3. Particle emitter controls are P3.
Sequence accumulation roots and authored multi-sequence priority blending are
not applied.
