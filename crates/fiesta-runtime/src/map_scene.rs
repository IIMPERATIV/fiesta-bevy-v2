//! Map animation Bevy system (F3.5).
//! The authored tracks live in `map_animation`; this system only drives them.

use std::collections::HashSet;

use bevy::math::Affine2;
use bevy::prelude::*;

use crate::map_animation::MapAnimations;
use crate::scene_args::SceneArgs;
use crate::skin::skin_positions;
use crate::MapMaterial;

/// Decompose an authored world matrix into a Bevy transform without changing
/// the matrix. Used by both the game scene and this animation system.
pub fn transform_from_matrix(matrix: Mat4) -> Transform {
    let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
    Transform {
        translation,
        rotation,
        scale,
    }
}

pub fn animate_map_objects(
    time: Res<Time>,
    args: Res<SceneArgs>,
    animations: Res<MapAnimations>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut transforms: Query<&mut Transform>,
    mut last_trace: Local<f32>,
    mut instance_trace: Local<bool>,
    mut skin_trace: Local<bool>,
    mut node_trace: Local<bool>,
) {
    if animations.morphs.is_empty() && animations.uvs.is_empty() && animations.nodes.is_empty() {
        return;
    }
    let now = args.map_time.unwrap_or_else(|| time.elapsed_secs());
    if std::env::var_os("NIF_TRACE_ANIM").is_some() && now - *last_trace > 1.0 {
        *last_trace = now;
        let morph_weight = animations
            .morphs
            .first()
            .and_then(|morph| morph.tracks.first())
            .map(|track| track.eval(now));
        let morph_sum = animations
            .morphs
            .first()
            .map(|morph| morph.tracks.iter().map(|track| track.eval(now)).sum::<f32>())
            .unwrap_or(0.0);
        let uv_value = animations.uvs.first().map(|uv| uv.track.eval(now));
        let node_tracks = animations
            .nodes
            .first()
            .map(|instance| instance.animation.tracks.len())
            .unwrap_or(0);
        let traced_instance = animations
            .nodes
            .iter()
            .find(|instance| instance.path.to_ascii_lowercase().contains("horse2"))
            .or_else(|| animations.nodes.first());
        let node_path = traced_instance
            .map(|instance| instance.path.as_str())
            .unwrap_or("-");
        let node_transform = traced_instance
            .and_then(|instance| {
                let tracked: HashSet<usize> = instance
                    .animation
                    .tracks
                    .iter()
                    .map(|track| track.node)
                    .collect();
                instance
                    .rigid
                    .iter()
                    .find(|(_, node)| tracked.contains(node))
                    .map(|(entity, _)| *entity)
            })
            .and_then(|entity| transforms.get(entity).ok())
            .map(|transform| (transform.translation, transform.rotation));
        let skinned_count = traced_instance
            .map(|instance| instance.skinned.len())
            .unwrap_or(0);
        let skinned_vertex = traced_instance
            .and_then(|instance| instance.skinned.first())
            .and_then(|part| meshes.get(&part.mesh))
            .and_then(|mesh| match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
                Some(bevy::mesh::VertexAttributeValues::Float32x3(values)) => {
                    values.first().copied()
                }
                _ => None,
            });
        println!(
            "anim t={now:.2} morph={morph_weight:?} sum={morph_sum:.3} uv={uv_value:?} node_tracks={node_tracks} node_nif={node_path} node_xf={node_transform:?} skinned={skinned_count} skinned_vertex={skinned_vertex:?}"
        );
    }
    for morph in &animations.morphs {
        if let Some(mut mesh) = meshes.get_mut(&morph.mesh) {
            let mut positions = morph.base_positions.clone();
            for (target, track) in morph.targets.iter().zip(&morph.tracks) {
                let weight = track.eval(now).clamp(0.0, 1.0);
                if weight.abs() < 1e-5 {
                    continue;
                }
                for (position, delta) in positions.iter_mut().zip(target) {
                    position[0] += weight * delta[0];
                    position[1] += weight * delta[1];
                    position[2] += weight * delta[2];
                }
            }
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        }
    }

    for uv in &animations.uvs {
        if let Some(mut material) = materials.get_mut(&uv.material) {
            let value = uv.track.eval(now);
            material.base.uv_transform = match uv.operation {
                0 => Affine2::from_translation(Vec2::new(value, 0.0)),
                1 => Affine2::from_translation(Vec2::new(0.0, value)),
                2 => Affine2::from_angle(value),
                3 => Affine2::from_scale(Vec2::new(value, 1.0)),
                4 => Affine2::from_scale(Vec2::new(1.0, value)),
                _ => Affine2::IDENTITY,
            };
        }
    }

    for alpha in &animations.alphas {
        if let Some(mut material) = materials.get_mut(&alpha.material) {
            let value = alpha.track.eval(now).clamp(0.0, 1.0);
            material.base.base_color.set_alpha(value);
            material.base.alpha_mode = if value >= 0.999 {
                AlphaMode::Opaque
            } else {
                AlphaMode::Blend
            };
        }
    }

    for instance in &animations.nodes {
        let worlds = instance.animation.worlds(now);
        if std::env::var_os("NIF_TRACE_NODES").is_some()
            && !instance.animation.tracks.is_empty()
            && !*node_trace
        {
            let mut locals = instance.animation.locals.clone();
            for track in &instance.animation.tracks {
                locals[track.node] = track.sample(now);
            }
            for (index, parent) in instance.animation.parents.iter().enumerate() {
                let Some(parent) = *parent else {
                    continue;
                };
                let world = worlds
                    .get(index)
                    .map(|m| m.w_axis.truncate())
                    .unwrap_or(Vec3::ZERO);
                let (scale, _, translation) =
                    locals[index].to_scale_rotation_translation();
                if scale.max_element() > 1.05
                    || scale.min_element() < 0.95
                    || translation.length() > 45.0
                    || world.length() > 200.0
                {
                    println!(
                        "node {index} parent={parent} local_t=({:.1},{:.1},{:.1}) s=({:.2},{:.2},{:.2}) world_t=({:.1},{:.1},{:.1})",
                        translation.x,
                        translation.y,
                        translation.z,
                        scale.x,
                        scale.y,
                        scale.z,
                        world.x,
                        world.y,
                        world.z
                    );
                }
            }
        }
        for &(entity, node) in &instance.rigid {
            if let Ok(mut transform) = transforms.get_mut(entity) {
                let world = worlds.get(node).copied().unwrap_or(Mat4::IDENTITY);
                *transform = transform_from_matrix(instance.placement * world);
            }
        }
        for part in &instance.skinned {
            if let Some(mut mesh) = meshes.get_mut(&part.mesh) {
                let (positions, normals) = skin_positions(
                    &part.skin,
                    &worlds,
                    &part.base_positions,
                    &part.base_normals,
                );
                if !*skin_trace && std::env::var_os("NIF_TRACE_SKIN").is_some() {
                    let mut min = Vec3::splat(f32::MAX);
                    let mut max = Vec3::splat(f32::MIN);
                    for position in &positions {
                        let p = Vec3::from_array(*position);
                        min = min.min(p);
                        max = max.max(p);
                    }
                    let (base_min, base_max) = part.base_positions.iter().fold(
                        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                        |(lo, hi), position| {
                            let p = Vec3::from_array(*position);
                            (lo.min(p), hi.max(p))
                        },
                    );
                    println!(
                        "skin {} mesh={:?} min=({:.1},{:.1},{:.1}) max=({:.1},{:.1},{:.1}) base=({:.1},{:.1},{:.1})..({:.1},{:.1},{:.1})",
                        instance.path,
                        part.mesh.id(),
                        min.x,
                        min.y,
                        min.z,
                        max.x,
                        max.y,
                        max.z,
                        base_min.x,
                        base_min.y,
                        base_min.z,
                        base_max.x,
                        base_max.y,
                        base_max.z
                    );
                    for (slot, &bone) in part.skin.bones.iter().enumerate() {
                        let Some(world) = worlds.get(bone).copied() else {
                            continue;
                        };
                        let skin = world * part.skin.inverse_bind[slot];
                        let (scale, _rotation, translation) =
                            skin.to_scale_rotation_translation();
                        if scale.max_element() > 1.5
                            || scale.min_element() < 0.6
                            || translation.length() > 250.0
                            || !skin.is_finite()
                        {
                            let world_t = world.w_axis.truncate();
                            let inv_t = part.skin.inverse_bind[slot].w_axis.truncate();
                            println!(
                                "  bone slot={slot} node={bone} finite={} world_t=({:.1},{:.1},{:.1}) inv_bind_t=({:.1},{:.1},{:.1}) scale=({:.3},{:.3},{:.3}) skin_t=({:.1},{:.1},{:.1})",
                                skin.is_finite(),
                                world_t.x,
                                world_t.y,
                                world_t.z,
                                inv_t.x,
                                inv_t.y,
                                inv_t.z,
                                scale.x,
                                scale.y,
                                scale.z,
                                translation.x,
                                translation.y,
                                translation.z
                            );
                        }
                    }
                }
                if !*instance_trace
                    && std::env::var_os("NIF_TRACE_INSTANCES").is_some()
                    && instance.path.to_ascii_lowercase().contains("horse")
                {
                    println!(
                        "anim {} mesh={:?} v0={:?}",
                        instance.path,
                        part.mesh.id(),
                        positions.first()
                    );
                }
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
                mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
            }
        }
    }
    if std::env::var_os("NIF_TRACE_INSTANCES").is_some() {
        *instance_trace = true;
    }
    if std::env::var_os("NIF_TRACE_SKIN").is_some() {
        *skin_trace = true;
    }
    if std::env::var_os("NIF_TRACE_NODES").is_some() {
        *node_trace = true;
    }
}
