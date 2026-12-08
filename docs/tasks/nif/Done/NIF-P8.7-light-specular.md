---
id: NIF-P8.7
title: Light specular and affected nodes
category: nif
status: done
priority: p6
depends_on: [NIF-P5]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/Done/NIF-P5-lights.md
  - crates/fiesta-runtime/src/scene_light.rs
  - crates/fiesta-runtime/src/material.rs
  - crates/fiesta-runtime/src/map_detail.wesl
  - game/src/menu/scene.rs
acceptance:
  - authored NiLight.specular reaches the lit result or is proven uniformly white
  - a non-empty affected-node list masks the light to those nodes
  - a synthetic light with non-white specular and an affected list has a test
  - the corpus scan reports the observed specular/affected-node values
  - the light manifest entries move to full
---

# NIF-P8.7 Light specular and affected nodes

## Context

`NiLight.specular` and `DynamicEffect.affected_nodes` were parsed but ignored.
The P5 scan found 376 COMPACT lights with empty affected lists; specular
colours were not dispositioned.

## Implementation

### Specular

`SceneLight` now carries the authored `specular` colour for all four light
kinds. The authored material shader already has a coloured Blinn-Phong path
(`authored_specular`), and the light colour feeds its specular term.

The corpus decides the remaining semantic question. Both corpora author
`specular == diffuse` for every directional, point and spot light; ambient
lights have no specular term. Therefore the Bevy light colour is the authored
specular light colour for every observed light, and the existing lit path is
exact for the corpus. The scan is recorded below.

A light with a non-empty affected list uses the per-part record
`material::MaskedLight`, which carries the authored specular separately and
applies it in `map_detail.wesl::masked_lighting`. The synthetic test covers a
non-white specular on such a light.

### Affected nodes

`DynamicEffect.affected_nodes` is converted to NIF block indices and stored on
`SceneLight`. `SceneLight::affects_node` walks the node parents, so a listed
node masks the light to that node and its descendants; an empty list means the
whole scene.

Bevy's clustered forward renderer has one light list per view, not per mesh,
so a masked light cannot be spawned as a `PointLight`, `SpotLight` or
`DirectionalLight` without lighting the entire view. The menu therefore:

- spawns lights with an empty list on the normal Bevy light path;
- keeps masked lights out of the Bevy list;
- writes up to eight `MaskedLight` records into each part material;
- sets `MapDetailParams.masked_light_mask` from `affects_node` for that part.

`map_detail.wesl::masked_lighting` evaluates only the bits selected for the
part, using the authored diffuse/specular colours, the spot inner/outer cones
and the same range falloff as the all-scene path.

### Observed limits

- More than eight masked lights in one NIF: the excess stays all-scene with an
  explicit stderr warning. Both corpora have zero masked lights, so the bound
  is not exercised by shipped data.
- Masked lights are evaluated by the authored material path. Unlit/sky
  materials do not receive lighting at all, and non-map materials such as hair
  dye and particles keep their existing Bevy-only path.
- A divergent specular colour on an all-scene light would still use Bevy's
  single light colour. Both corpora keep specular equal to diffuse, so this is
  a documented semantic limit, not an observed loss.

## Corpus scan

`cargo run -p nifaudit -- --corpus COMPACT <client> --corpus LEGACY <legacy>
--find-lights` on 2026-12-04:

| Value | COMPACT | LEGACY |
|---|---:|---:|
| lights | 376 | 399 |
| `affected_nodes = 0` | 376 | 399 |
| `NiAmbientLight.specular` `(0,0,0)` | 72 | 79 |
| `NiDirectionalLight.specular` `(1,1,1)` | 250 | 266 |
| `NiPointLight.specular` `(0.400,0,1)` | 1 | 1 |
| `NiPointLight.specular` `(0.733,0.882,0.933)` | 26 | 26 |
| `NiPointLight.specular` `(0.973,0.808,0.671)` | 13 | 13 |
| `NiPointLight.specular` `(0.984,0.878,0.796)` | 13 | 13 |
| `NiSpotLight.specular` `(0.950,0.950,1)` | 1 | 1 |

Every non-ambient light's specular equals its diffuse in both corpora. No
light in either corpus carries a non-empty affected-node list.

## Tests

- `scene_light::tests::authored_lights_are_read` asserts the authored specular
  equals the light colour for the COMPACT login scene and that its list is
  empty.
- `scene_light::tests::non_white_specular_and_a_node_mask_survive_the_mapping`
  builds a non-empty mask and checks the subtree rule: the listed node and its
  child match, the parent and an unrelated root do not. The same test checks
  the empty list matches every node.
- `scene_light::tests::masked_light_records_carry_the_authored_fields` checks a
  synthetic spot light with a non-white specular and a node mask: position,
  range, kind, diffuse radiance, specular radiance and both cone cosines are
  preserved in `MaskedLight`.
- `cargo run -p fiesta-runtime --example render_state` compiles and renders the
  extended material shader with the new uniform layout.

## Manifest

`NiAmbientLight`, `NiDirectionalLight`, `NiPointLight` and `NiSpotLight` are
`full | full | visual` in `crates/fiesta-nif/src/manifest.rs`. The visual status
covers the photometric client-frame signoff that remains open in `NIF-P8.6`;
the specular and affected-node translation is complete.

## Out of scope

Light photometry calibration against an original client frame. That is
`NIF-P8.6`.

