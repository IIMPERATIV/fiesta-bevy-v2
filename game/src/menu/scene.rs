//! The authored `LoginBackground.nif` scene.
//!
//! Geometry, lighting and animation come from the engine crates; the camera
//! is the fresh `fiesta_runtime::scene_camera` extraction (block-table walk,
//! no legacy rig), and the authored effect tracks (material alpha,
//! texture-transform sweeps, morphs) are driven by the scene clock.

use std::path::Path;
use std::sync::Arc;

use bevy::math::{Affine2, Vec2};
use bevy::prelude::*;

use fiesta_nif::Nif;
use fiesta_runtime::map_animation::{MapAnimations, NodeAnimation};
use fiesta_runtime::material::MapMaterial;
use fiesta_runtime::nif_query::rot_z_up;
use fiesta_runtime::scene_build::build_nif_parts;
use fiesta_runtime::scene_camera::SceneCamera;
use fiesta_runtime::transform_from_matrix;

use super::particles;
use super::MenuRoot;

/// The account background: its camera, authored animation and billboards.
#[derive(Resource, Default)]
pub struct Background {
    pub camera: Option<Entity>,
    pub view: Option<SceneCamera>,
    /// Scene geometry: `(entity, node block)` driven by the authored node
    /// animation (the in-NIF keyframe tracks).
    pub parts: Vec<(Entity, usize)>,
    /// Camera-facing quads: `(entity, NiBillboardNode mode)`.
    pub billboards: Vec<(Entity, u16)>,
    pub animation: Option<Arc<NodeAnimation>>,
    /// Authored `NiParticleSystem` clouds.
    pub particles: Vec<particles::Cloud>,
    pub time: f32,
    trace: u32,
}

/// Spawns the authored background scene, its lights and its camera.
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    std_materials: &mut Assets<StandardMaterial>,
    nif: &Nif,
    path: &Path,
    roots: &[std::path::PathBuf],
) -> Background {
    let (parts, animation, _) = build_nif_parts(
        meshes, materials, images, animations, nif, path, roots, true, false, false,
    );
    let orient = Transform::from_rotation(rot_z_up());
    let graph = fiesta_runtime::scene_graph::build_node_graph(nif);
    let mut billboards = Vec::new();
    let mut scene_parts = Vec::new();
    for part in parts {
        let billboard = fiesta_runtime::nif_query::billboard_ancestor(nif, &graph, part.node);
        let matrix = orient * transform_from_matrix(part.parent_world);
        let entity = commands
            .spawn((
                Mesh3d(part.mesh),
                MeshMaterial3d(part.material),
                matrix,
                MenuRoot,
            ))
            .id();
        scene_parts.push((entity, part.node));
        if let Some(mode) = billboard {
            billboards.push((entity, mode));
        }
    }

    // Authored lights (one ambient, one directional, one spot in the login
    // scene), evaluated, not replaced. Bevy 0.20 attaches the ambient term
    // to the camera.
    let mut ambient = None;
    for light in fiesta_runtime::authored_lights(nif, rot_z_up()) {
        match light {
            fiesta_runtime::SceneLight::Ambient { color, brightness } => {
                ambient = Some((color, brightness));
            }
            fiesta_runtime::SceneLight::Directional {
                color,
                illuminance,
                rotation,
            } => {
                commands.spawn((
                    DirectionalLight {
                        color,
                        illuminance,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_rotation(rotation),
                    MenuRoot,
                ));
            }
            fiesta_runtime::SceneLight::Point {
                color,
                intensity,
                position,
            } => {
                commands.spawn((
                    PointLight {
                        color,
                        intensity,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_translation(position),
                    MenuRoot,
                ));
            }
            fiesta_runtime::SceneLight::Spot {
                color,
                intensity,
                position,
                rotation,
                outer_angle,
            } => {
                commands.spawn((
                    SpotLight {
                        color,
                        intensity,
                        outer_angle,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    Transform::from_translation(position).with_rotation(rotation),
                    MenuRoot,
                ));
            }
        }
    }

    let view = SceneCamera::extract(nif);
    let projection = view
        .as_ref()
        .map(projection_of)
        .unwrap_or_else(|| Projection::Perspective(PerspectiveProjection::default()));
    if std::env::var_os("MENU_UI_TRACE").is_some() {
        if let Some(view) = view.as_ref() {
            println!(
                "menu camera: '{}' block {} node {} chain {:?} frustum {:?} rail={} stop={:.2}",
                view.name,
                view.camera_block,
                view.node,
                view.chain,
                view.frustum,
                view.rail_len(),
                view.stop
            );
        }
    }
    let camera = commands
        .spawn((
            Camera3d::default(),
            projection,
            Transform::from_rotation(rot_z_up()),
            MenuRoot,
        ))
        .id();

    // Authored particle systems, spawned at their node's authored world.
    let worlds = animation
        .as_ref()
        .map(|animation| animation.worlds(0.0))
        .unwrap_or_default();
    let particles = particles::spawn_systems(
        commands,
        meshes,
        std_materials,
        images,
        nif,
        &worlds,
        &graph.parents,
    );
    if let Some((color, brightness)) = ambient {
        commands.entity(camera).insert(AmbientLight {
            color,
            brightness,
            ..default()
        });
    }

    Background {
        camera: Some(camera),
        view,
        parts: scene_parts,
        billboards,
        animation,
        particles,
        time: 0.0,
        trace: 0,
    }
}

/// The authored projection from the camera's `NiCamera` frustum
/// (left, right, bottom, top, near, far).
pub fn projection_of(camera: &SceneCamera) -> Projection {
    let [left, right, bottom, top, near, far] = camera.frustum;
    if camera.orthographic {
        Projection::Orthographic(OrthographicProjection {
            area: Rect::new(left, bottom, right, top),
            near: near.max(0.1),
            far: far.max(near + 1.0),
            ..OrthographicProjection::default_3d()
        })
    } else {
        // Gamebryo stores the perspective frustum as the half-extents at the
        // near plane (the canvas is +Y down, so bottom/top invert).
        let fov = 2.0 * (((top - bottom).abs() * 0.5) / near.max(0.001)).atan();
        Projection::Perspective(PerspectiveProjection {
            fov,
            near: near.max(0.1),
            far: far.max(near + 1.0),
            ..default()
        })
    }
}

/// Drives the authored camera, billboards and effect tracks.
pub fn animate(
    mut background: ResMut<Background>,
    mut transforms: Query<&mut Transform>,
    time: Res<Time>,
) {
    let pinned = std::env::var("MENU_SCENE_TIME")
        .ok()
        .and_then(|value| value.parse::<f32>().ok());
    background.time = pinned.unwrap_or(background.time + time.delta_secs());
    let scene_time = background.time;

    let Some(view) = background.view.as_ref() else {
        return;
    };
    let sample = view.sample(scene_time);
    let position = rot_z_up() * sample.position;
    let aim = sample.aim.map(|aim| rot_z_up() * aim);

    if std::env::var_os("MENU_UI_TRACE").is_some() && background.trace < 3 {
        background.trace += 1;
        println!(
            "menu camera: pos=({:.0},{:.0},{:.0}) aim={:?} roll={:.3} t={:.2}",
            position.x, position.y, position.z, aim, sample.roll, scene_time
        );
    }

    if let Some(camera) = background.camera {
        if let Ok(mut transform) = transforms.get_mut(camera) {
            transform.translation = position;
            if let Some(aim) = aim {
                transform.look_at(aim, Vec3::Y);
                if sample.roll.abs() > 1e-4 {
                    // Roll around the view axis, as the authored roll track.
                    let view_axis = (aim - position).normalize_or_zero();
                    transform.rotation =
                        Quat::from_axis_angle(view_axis, sample.roll) * transform.rotation;
                }
            }
        }
    }

    // The authored node animation (in-NIF keyframe tracks) drives every
    // scene part; billboards are oriented after their animated world.
    if let Some(animation) = background.animation.as_ref() {
        let worlds = animation.worlds(scene_time);
        let orient = Transform::from_rotation(rot_z_up());
        for &(entity, node) in &background.parts {
            if let Some(world) = worlds.get(node) {
                if let Ok(mut transform) = transforms.get_mut(entity) {
                    *transform = orient * transform_from_matrix(*world);
                }
            }
        }
    }

    // Authored billboards face the camera: the rotate-about-up modes (1 and
    // 4, the `billboardUp` property) only yaw; the other modes face fully.
    // The quads are authored with their front at -Z.
    for &(entity, mode) in &background.billboards {
        let Ok(mut transform) = transforms.get_mut(entity) else {
            continue;
        };
        let translation = transform.translation;
        let scale = transform.scale;
        let direction = position - translation;
        if direction.length_squared() < 1e-6 {
            continue;
        }
        let rotation = match mode {
            1 | 4 => Quat::from_rotation_y(direction.x.atan2(direction.z) + std::f32::consts::PI),
            _ => {
                Transform::from_translation(translation)
                    .looking_at(position, Vec3::Y)
                    .rotation
                    * Quat::from_rotation_y(std::f32::consts::PI)
            }
        };
        *transform = Transform {
            translation,
            rotation,
            scale,
        };
    }
}

/// Advances the authored particle clouds.
pub fn drive_particles(
    mut background: ResMut<Background>,
    mut transforms: Query<&mut Transform>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    time: Res<Time>,
) {
    let dt = time.delta_secs();
    particles::animate_clouds(
        &mut background.particles,
        &mut transforms,
        &mut materials,
        dt,
    );
}

/// Drives the authored material/UV/morph tracks with the scene clock.
pub fn drive_authored_effects(
    background: Res<Background>,
    animations: Res<MapAnimations>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
) {
    let now = background.time;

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

    for morph in &animations.morphs {
        if let Some(mut mesh) = meshes.get_mut(&morph.mesh) {
            let mut positions = morph.base_positions.clone();
            for (target, track) in morph.targets.iter().zip(&morph.tracks) {
                let weight = track.eval(now).clamp(0.0, 1.0);
                if weight.abs() < 1e-5 {
                    continue;
                }
                for (position, delta) in positions.iter_mut().zip(target) {
                    position[0] += delta[0] * weight;
                    position[1] += delta[1] * weight;
                    position[2] += delta[2] * weight;
                }
            }
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_follows_the_authored_frustum() {
        // The login scene frustum: half-extents 0.713 / 0.535 at near 1.
        let camera = SceneCamera {
            name: "test".to_owned(),
            camera_block: 0,
            node: 0,
            chain: Vec::new(),
            frustum: [-0.713, 0.713, 0.535, -0.535, 1.0, 5000.0],
            orthographic: false,
            stop: 10.1,
            prefix: Mat4::IDENTITY,
            suffix: Mat4::IDENTITY,
            base_position: Vec3::ZERO,
            rail: Vec::new(),
            rotation: Quat::IDENTITY,
            aim: None,
        };
        let Projection::Perspective(perspective) = projection_of(&camera) else {
            panic!("expected perspective");
        };
        let expected = 2.0 * 0.535_f32.atan();
        assert!((perspective.fov - expected).abs() < 1e-4);
        assert!((perspective.near - 1.0).abs() < 1e-4);
    }
}
