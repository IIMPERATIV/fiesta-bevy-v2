---
id: NIF-P8.13
title: Account particle system
category: nif
status: done
priority: p6
depends_on: [NIF-P8.11, NIF-P8.12]
evidence:
  - crates/fiesta-runtime/src/nif_particles.rs
  - game/src/menu/particles.rs
  - game/src/menu/scene.rs
  - crates/fiesta-nif/src/manifest.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
acceptance:
  - `PSysData.Num Active` bounds the seed list; pool capacity is not emitted
  - world-space births use the animated parent-node world and are oriented once
  - sprite size is the authored Initial Radius times the per-particle size and node scale
  - the authored alpha blend mode and colour curve feed the sprite material
  - the login spark trail is visible over the temple and no origin blob remains
  - the feather burst follows the bird at the authored 22.3 second window
  - fixed-time captures at 0, 10 and 24 seconds plus the feather window are checked
  - `tools/verify` is green
---

# NIF-P8.13 Account particle system

## Local captures

The particle checks were captured locally under `screenshots/`:
`p8.13-menu-t0.png`, `p8.13-menu-t10.png`, `p8.13-menu-t24.png`,
`p8.13-menu-orange.png`, `p8.13-feather-burst.png`,
`p8.13-original-2015.png`.

## Context

The account scene still showed a large multi-coloured particle blob at the
origin and no authored feathers. The 2015 client (`Fiesta.bin`) was used as
the visual reference: it shows small warm sparks drifting across the temple
and a short feather burst when the bird leaves the sword.

## Findings

- Every `NiPSysData` in `LoginBackground.nif` saves `Num Active = 0` with a
  non-empty vertex pool. Treating every pool entry as a live particle created
  the origin blob.
- World-space particle systems were placed with an identity system world.
  Their parents (`PArray02-Emitter`, `SuperSpray01-Emitter`, ...) carry the
  authored transforms; `SuperSpray01` also has a looping `NiPathInterpolator`.
- World-space positions already carry the oriented emitter world. Applying
  `rot_z_up` a second time in the sprite path mirrored them through Y/Z.
- `NiPSysEmitter.Initial Radius` is the authored particle size. The stored
  per-particle `sizes` entry is its multiplier and the node world scale applies
  as well. The previous `* 4.0` display factor made the sparks large blobs.
- `NiAlphaProperty` for the login sparks is inverse-source-colour / one, i.e.
  additive. The feathers use a different destination mode and stay alpha
  blended.
- `SuperSpray01` loops every 3.33 s, its path loops every 6.7 s, and the bird
  flight / feather window is a clamped 22.3 s event. Scene and particle clocks
  therefore stay on the same zero-based timeline.

## Implementation

- `particle_recipe` reads `Num Active` and limits `seeds` to it. Pool vertices
  remain capacity.
- `particle_system_local` / `particle_system_world` place a system with its
  parent chain and own `NiAVObject`; `spawn_systems` and `animate_clouds` use
  the same matrix.
- `new_particle` transforms birth position, velocity and rotation axis through
  the emitter world once. `sprite_transform` / `mesh_transform` no longer
  apply the NIF orientation to world-space states again.
- Sprite scale is `size * initial_radius * node_world_scale`; the extra display
  multiplier is gone.
- `ParticleRecipe.additive` derives from the authored
  `NiAlphaProperty` source/destination modes; `sprite_material` selects
  `AlphaMode::Add` for the sparks and `AlphaMode::Blend` for the feathers.
- The fixed-time capture path keeps `MENU_SCENE_TIME` / `MENU_PARTICLE_TIME`;
  no production clock is pinned.

## Evidence

- `screenshots/p8.13-menu-t0.png` – no particle blob at the origin.
- `screenshots/p8.13-menu-t10.png` – temple view, clean sky.
- `screenshots/p8.13-menu-t24.png` – warm spark trail over the temple.
- `screenshots/p8.13-menu-orange.png` – closer spark cluster at the authored
  emitter position.
- `screenshots/p8.13-feather-burst.png` – small dark feathers above the bird
  during the 22.3 s window.
- `screenshots/p8.13-original-2015.png` – 2015 client reference captured with
  `PrintWindow`; shows the same small warm sparks and no blob.
- Unit tests: `login_particles_snapshot_only_num_active_entries`,
  `login_particles_keep_the_authored_blend_mode`,
  `particle_world_includes_the_animated_parent`,
  `sprite_size_uses_the_authored_radius_and_node_scale`,
  `world_space_sprites_do_not_reapply_the_emitter_world`.

## Follow-up

The spark brightness is still lower than the client's bloomed reference. The
authored additive blend, size and colour are applied; the remaining gap is the
client glow post-process, not the particle data. P8.6 light photometry remains
blocked on an original client frame.

