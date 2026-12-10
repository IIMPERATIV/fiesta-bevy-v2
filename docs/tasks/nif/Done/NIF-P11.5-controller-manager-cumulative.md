---
id: NIF-P11.5
title: Controller manager cumulative playback
category: nif
status: done
priority: p3
depends_on: [NIF-P11.3]
evidence:
  - crates/fiesta-runtime/src/map_animation.rs
  - crates/fiesta-runtime/src/scene_graph.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.json
acceptance:
  - a stateful multi-clip playback either applies NiControllerManager cumulative accumulation, or the one-clip-per-manager design is recorded with the measured corpus counts and no type still claims full manager coverage
  - if accumulation is implemented, a fixture plays two overlapping clips with a non-empty accum_root and proves the accumulated root transform; if the recorded one-clip design is chosen instead, a test proves that a second playback for the same manager is ignored
  - tools/verify is green
---

# NIF-P11.5 Controller manager cumulative playback

## Context

`NIF-P11.3` measured the gate corpora: 2 COMPACT / 3 LEGACY
`NiControllerManager` blocks, all `cumulative=true`, and 28/32
`NiControllerSequence` blocks with a non-empty `accum_root_name`. The parser
and graph carry both fields, and `manager_trace` prints them, but
`NodeAnimation::worlds_with` is stateless and plays one clip per manager. There
is no second active sequence to accumulate and no previous root state to carry
across a clip switch.

This is the one manager-level gap that keeps `NiControllerManager` at apply
`partial` after `NIF-P11.3`.

## Scope

- Add a stateful playback owner (or a documented state transition in the
  existing player) that retains the accumulated root transform across clip
  switches when `cumulative=true`.
- Use the authored `accum_root_name` to select the accumulation node; a name
  that does not resolve stays a typed no-op with a trace.
- Keep one-clip playback as the default when no accumulation state is needed.
- Add a two-clip fixture with a non-empty `accum_root_name` and assert the
  resulting root transform against the authored accumulation rule.
- Update the `NiControllerManager` manifest note and regenerate the audit.

## Research (2026-12-10)

- 2015 client anchors (`Fiesta.bin` SHA256
  `0E6BC55E8AE4145BACA49F61888EE4D4FF8CF33DF5E92035DB8FC9950DB7DA3A`):
  `.?AVNiControllerManager@@` at `0xA4BB28`, COL `0xA02FB8`, vtable
  `0x9B98AC`; `.?AVNiControllerSequence@@` at `0xA4B6F0`, COL `0xA02900`,
  vtable `0x9B91DC`.
- The manager constructor `0x7BDE50` allocates `0x7C` bytes. The
  `cumulative` byte serializes at object `+0x68`: writer `0x7BD2E0`,
  loader/setter `0x7BD380` (vtable slots 6/3).
- Update candidates `0x7BD9C0` and `0x7BCF20` iterate the sequence array and
  call the sequence update, but no direct `[manager+0x68]` check is visible
  yet. The cross-clip accumulation rule remains unmeasured; do not implement
  from the field name.
- nif.xml exposes `AccumFlags` only from 20.3.0.8; Fiesta's 20.0.0.4
  sequences do not carry the flags field. The shared description is still
  explicit: the accum root is "where all accumulated translations, scales and
  rotations are applied".
- The gate corpora author an accum root on every sequence (28/32), but the
  exact cross-clip ordering is not measured. The port must not invent it:
  capture the transition on the original client or pin it with a KFM/NIF
  fixture before applying a formula.
- The current `worlds_with` is stateless (`&self`), so applying accumulation
  needs a new stateful player or a caller-owned transition record.
- Decision 2026-12-10: the port keeps the one-clip-per-manager playback
  contract. `only_the_first_playback_per_manager_is_applied` proves that a
  second playback for the same manager is ignored; no accumulation formula is
  invented. `NiControllerManager` stays apply-Partial with the measured
  counts. Re-entry: a future multi-clip player with a measured transition
  rule.
- The test lives in `scene_graph::tests` and the manifest note records the
  design. Apply counts stay 102 full / 13 partial / 1 none. The full gate is
  green.

## Research update (2026-12-10, user gameplay evidence)

User-reported behavior from years of playing Fiesta, with recorded gameplay
clips and screenshots supplied as reference (recordings of other sessions,
not a controlled measurement of this client):

- Actor position is never driven by animation root motion: walking, running
  and jumping move the actor through the client movement code, and combat
  range is a per-class radius checked by gameplay code. All body movement
  inside clips is visual only.
- The rest idle and combat idle are separate sequences. The variant does not
  switch on a timer after combat; it changes at animation-swap events:
  entering the mini-house, mounting, emote animations (sit/dance), map
  changes, and equipping/unequipping the weapon.
- Walking and running are separate clips. Some skills can be used while
  running: the torso animation separates from the legs so the character does
  not slide.
- Mounts have no mount/dismount clip; the pose change is covered by
  particle/character effects. Sitting down and standing up are clips with
  clean transitions.

Hunter Kingdom 2008 character data checked against that report
(`reschar/Archer-f`, `Archer-f.kfm`: 98 animations, 9505 transitions, master
`Bip01`):

- Animation IDs confirm the states: `101030 NorStd_Bow` (rest idle),
  `102030 CobStd_Bow` (combat idle), `201030 Walk_Bow`, `202030 Run_Bow`,
  `251010/252010 JumpRun/JumpStand_JumpStart`, `801000 Emotion_ActSit`,
  `801700 ActSitKeep`, `801100 ActStand`, `202022 Emotion_ActRide`.
- Every sampled sequence authors `accum_root_name = "Bip01"` and no manager
  (supplied by the client at runtime). No sampled character KF contains a
  `NiBlendAccumTransformInterpolator` (Walk/Run/NorStd/CobStd/Jump/Sit
  files: 0 hits).
- All bone translation keys in Walk (1.0 s), Run (0.667 s), NorStd and
  CobStd (2.0 s each) are constant over time: zero root motion, rotations
  only. JumpStart moves only one bone's translation slightly; Land (0.333 s)
  is translation-static.
- Quick-skill torso overlays are bone-subset sequences in the data:
  `Bip01 Spine1_Qickskil1_Bow` controls 44 blocks against 65 for full-body
  clips, which is how a skill plays over the running legs.

`ressystem/Jump.nif` in the same install is not a character animation: it is
a 10-block scene whose only mesh is a purple `Box` on a `Jump` node with 21
authored Z translation keys (0 to 34 back to 0 over 0.667 s). The player
jump animations are the per-class KF files above
(`Arc-f_Bip01_JumpStand_JumpStart.kf`, `..._Land.kf`, `..._Jump_DownHill.kf`).

Consequence for the acceptance path: on the character side there is no
measured case where cross-clip accumulation moves anything â€” the KFM
transition table drives state changes instead. The remaining cumulative
question is the scene-manager case from the gate corpora. Do not apply KF
root translations to the actor transform in later character work; that is
the guardrail this evidence establishes.

Further user-reported movement behavior (same date), checked against the
Hunter Kingdom 2008 files:

- Dance emotes can move the character mesh visually away from the actor
  root; starting to move cancels the emote and the mesh snaps back to the
  root position instantly, with no root blend (user report, same date).
  Measured in `Arc-f_Bip01_Emotion_ActDance3.kf`: exactly
  one bone carries 311 translation keys ranging x[-6.46, 5.09],
  y[-0.04, 1.94], z[20.55, 25.53] â€” the visual root drift the report
  describes. `ActDance1` (6.667 s) keeps every translation constant, so the
  drift is clip-specific, not a manager accumulation effect.
- Jump never clears objects: authoring a jump height or ballistic arc would
  invent behavior the original does not have. Downhill jumps use a
  dedicated clip (`Arc-f_Bip01_Jump_DownHill.kf`, 0.667 s, constant bone
  translations); the actor height follows the terrain from the movement
  code while the clip plays, which is the reported glide/fall look and the
  reported small client/server position disagreement. Catching that
  disagreement as a gameplay feature is out of scope offline; keeping
  logical actor position and visual root offset separate reproduces the
  look without a server.

## Rules

- No invented accumulation formula. The fixture pins the measured Gamebryo
  rule or the limitation stays explicit.
- Parser and block coverage do not change.
- The particle path is out of scope; `NIF-P11.1` owns its remaining partials.

## Out of scope

- Multi-clip blending of non-root bones beyond what the authored manager
  already selects.
- New NIF block types.
- Gameplay animation state machines.

## Observable step

The audit's `controller.manager.cumulative` counter is unchanged, and a
two-clip fixture shows the accumulated root transform instead of the last
clip replacing it.

