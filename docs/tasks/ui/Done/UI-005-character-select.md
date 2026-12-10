---
id: UI-005
title: Character select screen
category: ui
status: done
priority: p3
depends_on: [UI-001]
evidence:
  - game/src/menu/charselect.rs
  - game/src/menu/assets.rs
  - docs/tasks/ui/Done/F4-login-account-screen.md
  - docs/generated/UI_WINDOW_XREFS-2015.md
acceptance:
  - the screen composes the authored selectBack, SelectCam, SelectPanel and glow assets
  - the character slot list shows the stored characters and selects one
  - a capture or the owner's direct visual sign-off shows the screen with the authored 4:3 and 16:9 camera
---

# UI-005 Character select screen

## Context

Character select is a multi-file composition under `resmenu/charselect`:
`selectBack.nif`, `SelectCam_16_9.nif`, `SelectCam_4_3.nif`,
`SelectPanel.nif`, `CharacterGlowall.nif` and `fairy.nif`. It is not one NIF
scene, and it is not a NIF block task.

## Scope

- Compose the background, camera, panel and glow assets.
- Select the camera variant from the aspect ratio.
- Show the stored characters in the slot list and select one.
- Wire the enter and delete actions.
- Reuse the shared scene runtime. Do not read NIF blocks in `game/`.

## Data

- `fiesta-links::CharacterLinks` for class and appearance data.
- The local character store for the slot list. It belongs to the game layer.

## Acceptance

- A capture at 4:3 and 16:9 shows the authored camera and composition.
- The slot list reflects the stored characters.
- A missing character or class is a typed error or a marked fallback.

## Progress 2026-12-09

- `zMode10`/`zMode11` on a plain `NiNode` is a render hint, not a
  billboard. `nif_query::billboard_info` now requires a
  `NiParticleSystem`/`NiPSysData` in the subtree before treating the marker
  as an emitter billboard. On `Plane19`/`Plane26` in `selectBack.nif` the
  marker stays inert, so the water planes keep their authored horizontal
  pose. The previous code rotated them to face the camera and the water
  gradient filled the frame. Tests:
  `z_mode_10_and_11_mark_emitter_nodes_as_billboards`,
  `z_mode_on_a_static_plane_is_not_a_billboard`.
- `Background::hide_subtrees` wrote `false` into `hidden_nodes` for every
  matched subtree, so no hide pass ever took effect. The value is now
  inverted for the hidden target; tests cover hide, force-visible and the
  reset between passes. The select composition keeps all SelectCam
  billboards (tree blur, light glares, painted poster).
- `SelectCam_*.nif` carries a painted character poster
  (`UI_EF/Plane05`, `CharSelectPanel.tga`). It is UI art, so it renders
  unlit with a 1.00 brightness calibration (user decision 2026-12-09)
  instead of being darkened by scene lights. The 3D preview remains
  `UI-007`.
- The water ripple layers animate through
  `NiTextureTransformController` slot 0. Bevy samples the base texture via
  `StandardMaterial::uv_transform`, not via `slot_uv[0]`; the animation now
  mirrors slot 0 into that field. `Background::drive_effects` runs the
  UV/flip/color tracks for both the account background and every
  character-select scene. Test: `base_slot_animation_updates_the_bevy_uv_transform`.
- Character-select particles now update through `Background::step_particles`
  for the composed background and the attached scenes. `selectBack.nif`
  authors `seeds=0`, so the systems only spawn through the birth-rate
  update. Runtime-born particles inherit the scene's render layer; before,
  they stayed on layer 0 while the char-select camera only draws layer 4,
  so they were simulated but invisible.
- `P3.2` (mesh emitters), `P3.3` (modifiers/colliders) and `P8.10` (mesh
  particle rendering) are closed. The char-select gap was integration, not
  a parser or emitter slice.
- Particle density was wrong in two independent places, both found by
  measuring instead of eyeballing:
  - A zero-size authored `NiPSysBoxEmitter` box was treated as a point with
    the *particle radius* as spawn sphere: `selectBack.nif` smoke 310/339
    (`radius 40` and `20`) scattered its births across a ball as wide as the
    puffs themselves, which made the chimney smoke a solid mass. The client
    writes `initial_radius` into `NiPSysData.sizes` (particle size), so an
    authored zero box now emits from the box centre. Only a system without
    any volume block keeps the documented radius fallback. Tests:
    `zero_extent_box_emits_from_a_point_not_the_particle_radius`,
    `a_missing_volume_block_keeps_the_radius_fallback`.
  - `SPRITE_EXTENT` was `2.0`, so `sizes * radii` drew every billboard at
    twice its authored width. The authored size is the quad's full extent,
    so the base quad is `1 x 1` now. Visual fallback, still
    `VISUAL_SIGNOFF_OPEN`.
  Authored data confirmed correct: smoke 310 pool 31, rate 6/s, life 6.67 s,
  grow 2.667 s, fade 0, colour alpha 0 -> 0.86 -> 0, so the pool stays full
  by design and the fade comes from the colour track, not from a missing
  death path.
- Mesh-particle templates get no authored roll. The `selectBack.nif` balloon
  (blocks 388/396/403, spawned from 425/455/483) is a body of revolution
  about Z with its narrow tip at `Z = -5.17` and the crown at `+Z`. The
  rendered pose needs the tip pointing down, which takes a 45 degree roll
  toward the camera about the screen-horizontal axis (NIF X), applied only
  to templates whose system authors no `NiPSysRotationModifier`. Systems
  with authored tumbling (confetti) keep their own motion. Marked
  `VISUAL_SIGNOFF_OPEN` (`TEMPLATE_ROLL`).
- The corrected zero-box emitter changed deterministic spawn positions, so
  `crates/fiesta-runtime/tests/golden/particles/login_981_60.csv` and
  `prdctsucc_32_10.csv` were regenerated with the
  `regenerate_particle_goldens` helper (ignored test) and re-verified. The
  leaf collision traces in `particle_update_trace` moved their pinned
  first-contact step (835 to 833) and speed (54.09 to 58.179, 131.17 to
  114.401); the collision invariants themselves are unchanged.

## Result (2026-12-10)

The composition is implemented; the remaining acceptance item is visual
evidence, not code.

- `game/src/menu/charselect.rs` builds the screen when
  `Account::screen == Screen::CharacterSelect`: `selectBack.nif`,
  `SelectCam_4_3.nif`/`SelectCam_16_9.nif` selected from the window aspect,
  `SelectPanel.nif`, `CharacterGlowall.nif` and `fairy.nif`. Every asset is
  resolved through `MenuAssetId`/`MenuAssetMap`; `game/` reads no NIF blocks.
- `CharacterStore` owns four slots and a selection. `MENU_CHARACTERS` seeds it
  for a headless run; persistence is the game slice (`GAME-003` profile store),
  not this task.
- `CharSelectEvent::{Enter, Delete}` are wired. Enter/delete work through the
  keyboard and pointer paths; `UI-005` does not persist the result.
- The charselect background, camera, glow and fairy render on the select
  layers; particles, UV animation and visibility use the shared runtime.
- A typed ready event for downstream consumers does **not** exist yet. The
  build only sets `CharSelect.built`; `AUDIO-009` needs a scene-ready trigger
  and therefore stays blocked.
- The 4:3 and 16:9 captures are not checked in; `screenshots/` is gitignored.
- **User sign-off (2026-12-10): accepted.** The owner accepted the composition
  and both camera variants directly; the committed-capture requirement is
  waived. The typed scene-ready event moved to `AUDIO-009`, which now owns the
  charselect ambience trigger.

## Out of scope

- Character creation. It is `UI-006`.
- The character preview model. It is `UI-007`.
- The world transition and character persistence. They belong to `game/`.
