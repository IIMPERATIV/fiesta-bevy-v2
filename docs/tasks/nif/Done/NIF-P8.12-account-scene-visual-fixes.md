---
id: NIF-P8.12
title: Account scene visual fixes
category: nif
status: done
priority: p6
depends_on: [NIF-P8.7, NIF-P8.10, NIF-P8.11]
evidence:
  - crates/fiesta-runtime/src/map_detail.wesl
  - crates/fiesta-runtime/src/nif_particles.rs
  - crates/fiesta-runtime/src/nif_query.rs
  - game/src/menu/particles.rs
  - game/src/menu/scene.rs
acceptance:
  - the authored particle textures feed the sprite material
  - the authored specular term is reduced by the documented 0.5 fallback
  - sky and cloud cards no longer contribute an edge-on line
  - fixed-time account captures at 0, 5, 10 and 15 seconds are checked
---

# NIF-P8.12 Account scene visual fixes

## Local captures

The fixed-time checks were captured locally under `screenshots/`:
`p8.12-menu-t5.png`, `p8.12-menu-t10.png`.

## Context

A run through `C:\AI\Fiesta-v2\run-game.bat` (which launches this worktree)
reported three account-scene visual problems:

1. The authored specular/shiny response is too strong; the white shine should
   be reduced or re-read.
2. The colored background particles are not rendered with their authored
   look.
3. The cloud layer panes are rotated and do not face the camera; the layer at
   block 352+ contributes a thin edge-on line.

## Findings

- `LoginBackground.nif` has twelve sprite particle systems with authored
  textures: `Ball_3.dds` (blocks 981..1309), `feather.dds` (1364),
  `Ball.dds` (1908/1976), plus one mesh-particle system at 830.
  `menu::particles` only used a generated soft disc, so the authored sprite
  art and its alpha shape were lost.
- The sky is made from flat textured cards. `opening_sky03.tga` is block 342,
  `opening_sky04.tga` is block 352, `opening_moon.tga` is block 359,
  `opening_background.DDS` is block 366 and `opening_background00.dds` is
  block 369. At scene time 5 the camera rail crosses the `opening_sky04` card
  plane; the card is nearly edge-on and rasterizes as a one-pixel diagonal
  line. The authored node transform is correct; only the view angle is
  degenerate.
- The cloud materials author white specular, diffuse and emissive with gloss
  10. The custom legacy path applies that specular, which contributes the
  white shine reported for the temple and background cards.

## Implementation

- `ParticleRecipe` now carries the authored base `texture` resolved from the
  particle shape's `NiTexturingProperty`. `menu::particles` loads that texture
  and uses it as the sprite material's `base_color_texture`; the generated soft
  disc remains only a fallback when the texture is absent or cannot be loaded.
- `map_detail.wesl` has a named `AUTHORED_SPECULAR_SCALE = 0.5`. It scales the
  authored specular in the directional, point, spot and masked-light paths.
  The diffuse and emissive terms are unchanged.
- `nif_query::background_card_role` classifies the authored sky/cloud
  textures:
  - `opening_sky04` is the cloud overlay;
  - the other `opening_sky*` textures are the sky base;
  - `opening_moon` and `opening_background*` keep their authored roles.
- The menu keeps every card's authored transform and hides only the
  `CloudOverlay` card when its plane is within
  `BACKGROUND_CARD_EDGE_ON_DOT` (0.15) of edge-on. The base sky layers are
  never hidden, so the sky does not darken. No card is rotated or moved.

## Captures

- `screenshots/p8.12-menu-t5.png` – the line is gone; the cloud layers remain
  bright and composited.
- `screenshots/p8.12-menu-t10.png` – the two white cloud strips near the logo
  and the sword are gone; the temple, sword and colored particle cloud remain.
- Time 0 and 15 were also checked locally; the sky remains intact.

## Tests

- `real_particle_systems_keep_their_authored_texture` reads
  `LoginBackground.nif` and checks particle system 981 resolves `Ball_3.dds`.
- `login_background_cards_are_typed_by_texture` checks the two sky cards and
  rejects ordinary temple geometry.
- `real_initial_rotation_controller_targets_the_rotation_modifier` and the
  P8.11 seed/controller tests remain green.
- `tools/verify` is green.

## Limits

- The 0.5 specular scale is a marked visual fallback, not a client-measured
  value. It is the user-requested 50 percent reduction until an original
  client frame exists (`NIF-P8.6` is still blocked on that frame).
- The background-card rule is based on the authored texture role, not block
  numbers. A card is hidden only at a degenerate view angle; its authored
  position and rotation are preserved.
- Particle size, color-curve and simulation semantics remain the P8.10/P8.11
  behavior; this task only restores the authored sprite textures.
