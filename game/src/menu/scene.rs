//! The authored `LoginBackground.nif` scene.
//!
//! All data comes from the block table through the engine crates: geometry
//! (rigid and skinned), authored lights, camera (fresh `scene_camera`), NIF
//! particle systems and the material/UV/morph tracks.
//!
//! The birds are **skinned** (five `NiSkinInstance`s, 47/11/13 bones) with
//! no `NiControllerManager`: their motion lives in the bone nodes' transform
//! tracks. The scene therefore evaluates the skeleton every frame and
//! deforms the skinned meshes, exactly like the map pipeline does.

use std::path::Path;
use std::sync::Arc;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use fiesta_links::{FallbackReason, ValueSource};
use fiesta_nif::Nif;
use fiesta_runtime::map_animation::{
    MapAlphaAnimation, MapAnimations, MapColorAnimation, MapFlipAnimation, MapUvAnimation,
    NodeAnimation, clone_instance_material, instance_alpha_channels, instance_color_channels,
    instance_flip_channels, instance_uv_channels,
};
use fiesta_runtime::material::MapMaterial;
use fiesta_runtime::nif_query::rot_z_up;
use fiesta_runtime::scene_camera::SceneCamera;
use fiesta_runtime::scene_light::{
    SCENE_OUTPUT_DEBAND, SCENE_OUTPUT_EXPOSURE, SCENE_OUTPUT_TONEMAPPING,
};
use fiesta_runtime::skin::{SkinPart, skin_positions};
use fiesta_runtime::transform_from_matrix;

use super::MenuRoot;
use super::account::{Account, Screen};
use super::particles;

/// The account background and everything it owns.
#[derive(Resource, Default)]
pub struct Background {
    pub camera: Option<Entity>,
    pub view: Option<SceneCamera>,
    rigid: Vec<RigidPart>,
    skinned: Vec<SkinnedPart>,
    /// Camera-facing quads with their authored billboard mode, typed layer
    /// and camera-facing state.
    pub billboards: Vec<(
        Entity,
        fiesta_runtime::nif_query::BillboardInfo,
        LoginBackdropLayer,
    )>,
    pub animation: Option<Arc<NodeAnimation>>,
    pub lod_groups: Vec<fiesta_runtime::nif_query::LodSelection>,
    /// Parent table for the authored `NiCamera.Scene` subtree filter.
    pub node_parents: Vec<Option<usize>>,
    pub particles: Vec<particles::Cloud>,
    uvs: Vec<MapUvAnimation>,
    flips: Vec<MapFlipAnimation>,
    alphas: Vec<MapAlphaAnimation>,
    colors: Vec<MapColorAnimation>,
    pub time: f32,
    /// Independent particle clock. `MENU_PARTICLE_TIME` pins it for
    /// deterministic captures; otherwise it follows the frame delta.
    particle_time: f32,
    trace: u32,
}

/// One rigid scene geometry bound to its node.
struct RigidPart {
    entity: Entity,
    node: usize,
    shape: usize,
    culled: bool,
    lod: Option<(usize, usize)>,
    layer: LoginBackdropLayer,
}

/// One skinned geometry; the mesh is deformed from the animated skeleton.
struct SkinnedPart {
    entity: Entity,
    node: usize,
    shape: usize,
    culled: bool,
    lod: Option<(usize, usize)>,
    layer: LoginBackdropLayer,
    mesh: Handle<Mesh>,
    skin: SkinPart,
    base_positions: Vec<[f32; 3]>,
    base_normals: Vec<[f32; 3]>,
}

/// Typed parts of the authored login backdrop. `game/` screen code asks for a
/// layer; the node-name mapping stays here in the scene composition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginBackdropLayer {
    Logo,
    Other,
}

/// Maps one authored billboard node name to its layer. The measured names are
/// `logo01` and `logo01_ori`; every other billboard (cloud planes) is scenery.
pub fn backdrop_layer(name: &str) -> LoginBackdropLayer {
    if name.to_ascii_lowercase().contains("logo") {
        LoginBackdropLayer::Logo
    } else {
        LoginBackdropLayer::Other
    }
}

/// The server list hides the animated Fiesta logo, the account screen shows
/// it. Every other backdrop part keeps its authored animation.
pub fn layer_visible_on(layer: LoginBackdropLayer, screen: Screen) -> bool {
    layer != LoginBackdropLayer::Logo || screen == Screen::Account
}

/// User visual request 2026-12-05: the original login logo projects about
/// 25% smaller than the authored quad with the current menu camera. This is a
/// marked visual fallback, not authored scale data.
const LOGIN_LOGO_SCALE: ValueSource<f32> = ValueSource::Fallback {
    value: 0.75,
    reason: FallbackReason::VisualSignoffOpen,
};

fn billboard_scale(layer: LoginBackdropLayer) -> f32 {
    if layer == LoginBackdropLayer::Logo {
        LOGIN_LOGO_SCALE.value()
    } else {
        1.0
    }
}

/// CPU-side account background: the runtime scene plan plus the menu's
/// authored camera, light, billboard and particle metadata. Built off the main
/// thread and applied without parsing, mesh construction or texture decode.
pub struct BackgroundPlan {
    scene: fiesta_runtime::scene_build::ScenePlan,
    view: Option<SceneCamera>,
    scene_lights: Vec<fiesta_runtime::SceneLight>,
    ambient: Option<(Color, f32)>,
    masked_lights: Vec<fiesta_runtime::SceneLight>,
    masked_records:
        [fiesta_runtime::material::MaskedLight; fiesta_runtime::material::MAX_MASKED_LIGHTS],
    /// Bit `i` selects `masked_lights[i]` for the same-index scene part.
    part_masked_mask: Vec<u32>,
    /// Per-part billboard info and authored backdrop layer.
    part_billboard: Vec<Option<(fiesta_runtime::nif_query::BillboardInfo, LoginBackdropLayer)>>,
    lod_groups: Vec<fiesta_runtime::nif_query::LodSelection>,
    node_parents: Vec<Option<usize>>,
    particles: particles::ParticlePlan,
}

/// Prepares the authored account background without touching Bevy assets,
/// commands or entities. Runs on a worker thread.
pub fn prepare(nif: &Nif, path: &Path, roots: &[std::path::PathBuf]) -> BackgroundPlan {
    let scene = fiesta_runtime::scene_build::prepare_scene_with_options(
        nif,
        path,
        roots,
        fiesta_runtime::scene_build::SceneBuildOptions {
            lit: true,
            water: false,
            sky: false,
            bone_lod_level: None,
            runtime_lod: true,
        },
    );
    let graph = fiesta_runtime::scene_graph::build_node_graph(nif);
    let lod_groups = fiesta_runtime::nif_query::lod_groups(nif);
    let view = SceneCamera::extract(nif);

    // Split authored lights by their Gamebryo node mask. Bevy clusters lights
    // per view, so a masked light is evaluated by the authored material shader
    // for the selected parts instead of being spawned as a Bevy light.
    let mut scene_lights = Vec::new();
    let mut masked_lights = Vec::new();
    for light in fiesta_runtime::authored_lights(nif, rot_z_up()) {
        if light.affected_nodes().is_empty() {
            scene_lights.push(light);
        } else if masked_lights.len() < fiesta_runtime::material::MAX_MASKED_LIGHTS {
            masked_lights.push(light);
        } else {
            eprintln!(
                "menu scene: more than {} masked lights; the rest stay all-scene",
                fiesta_runtime::material::MAX_MASKED_LIGHTS
            );
        }
    }
    let mut masked_records = [fiesta_runtime::material::MaskedLight::default();
        fiesta_runtime::material::MAX_MASKED_LIGHTS];
    for (slot, light) in masked_lights.iter().enumerate() {
        masked_records[slot] = light.masked_light();
    }
    let ambient = scene_lights.iter().find_map(|light| match light {
        fiesta_runtime::SceneLight::Ambient {
            color, brightness, ..
        } => Some((*color, *brightness)),
        _ => None,
    });

    let mut part_billboard = Vec::with_capacity(scene.parts.len());
    let mut part_masked_mask = vec![0u32; scene.parts.len()];
    for (index, part) in scene.parts.iter().enumerate() {
        let billboard =
            fiesta_runtime::nif_query::billboard_info(nif, &graph, part.shape).map(|info| {
                let name =
                    fiesta_runtime::nif_query::node_name(nif, info.node as i32).unwrap_or_default();
                (info, backdrop_layer(&name))
            });
        part_billboard.push(billboard);
        for (slot, light) in masked_lights.iter().enumerate() {
            if light.affects_node(&graph, part.node) {
                part_masked_mask[index] |= 1 << slot;
            }
        }
    }

    let worlds = scene
        .animation
        .as_ref()
        .map(|animation| animation.worlds(0.0))
        .unwrap_or_default();
    let particles = particles::prepare_systems(nif, path, roots, &worlds, &graph.parents);

    BackgroundPlan {
        scene,
        view,
        scene_lights,
        ambient,
        masked_lights,
        masked_records,
        part_masked_mask,
        part_billboard,
        lod_groups,
        node_parents: graph.parents,
        particles,
    }
}

/// Spawns the authored scene, its lights, particles and camera.
#[allow(clippy::too_many_arguments)]
pub fn apply(
    plan: BackgroundPlan,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    std_materials: &mut Assets<StandardMaterial>,
) -> Background {
    let BackgroundPlan {
        scene,
        view,
        scene_lights,
        ambient,
        masked_lights,
        masked_records,
        part_masked_mask,
        part_billboard,
        lod_groups,
        node_parents,
        particles,
    } = plan;
    let (parts, animation, _) =
        fiesta_runtime::scene_build::apply_scene(scene, meshes, materials, images, animations);
    let orient = Transform::from_rotation(rot_z_up());
    let mut billboards = Vec::new();
    let mut rigid = Vec::new();
    let mut skinned = Vec::new();

    let mut material_map = std::collections::HashMap::new();
    for (part_index, part) in parts.into_iter().enumerate() {
        let (billboard, layer) = part_billboard
            .get(part_index)
            .copied()
            .flatten()
            .map(|(info, layer)| (Some(info), layer))
            .unwrap_or((None, LoginBackdropLayer::Other));
        let Some(instance_material) = clone_instance_material(materials, &part.material) else {
            continue;
        };
        material_map.insert(part.material.clone(), instance_material.clone());
        let material_handle = instance_material.clone();
        let mut masked_light_mask = part_masked_mask.get(part_index).copied().unwrap_or(0);
        if masked_light_mask != 0 {
            masked_light_mask &= (1u32 << masked_lights.len()) - 1;
        }
        if let Some(mut material) = materials.get_mut(&material_handle) {
            material.extension.params.masked_light_count = masked_lights.len() as u32;
            material.extension.params.masked_light_mask = masked_light_mask;
            material.extension.params.masked_lights = masked_records;
        }
        // Skinned vertices already come out in NIF (skeleton) space, so the
        // entity carries only the NIF -> Bevy orient. Adding the node world
        // here would transform the skeleton twice.
        let transform = if part.skin.is_some() {
            orient
        } else {
            orient * transform_from_matrix(part.parent_world)
        };
        let culled = part.culled && std::env::var_os("NIF_KEEP_CULLED").is_none();
        let lod = part.lod;
        let lod_hidden = lod.map(|(_, level)| level != 0).unwrap_or(false);
        let entity = commands
            .spawn((
                Mesh3d(part.mesh.clone()),
                MeshMaterial3d(instance_material),
                transform,
                if culled || lod_hidden {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                },
                MenuRoot,
            ))
            .id();
        if let Some(mode) = billboard {
            // Billboard art relies on its texture alpha; without blending
            // the transparent texels render as solid squares.
            if let Some(mut material) = materials.get_mut(&material_handle) {
                material.base.alpha_mode = AlphaMode::Blend;
            }
            billboards.push((entity, mode, layer));
        }
        match part.skin {
            Some(skin) => skinned.push(SkinnedPart {
                entity,
                node: part.node,
                shape: part.shape,
                culled,
                lod,
                layer,
                mesh: part.mesh,
                skin,
                base_positions: part.base_positions,
                base_normals: part.base_normals,
            }),
            None => rigid.push(RigidPart {
                entity,
                node: part.node,
                shape: part.shape,
                culled,
                lod,
                layer,
            }),
        }
    }

    // Authored all-scene lights. Bevy 0.20 attaches the ambient term to the
    // camera.
    for light in scene_lights {
        match light {
            fiesta_runtime::SceneLight::Ambient { .. } => {}
            fiesta_runtime::SceneLight::Directional {
                color,
                illuminance,
                rotation,
                ..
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
                range,
                ..
            } => {
                commands.spawn((
                    PointLight {
                        color,
                        intensity,
                        range,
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
                range,
                inner_angle,
                outer_angle,
                ..
            } => {
                commands.spawn((
                    SpotLight {
                        color,
                        intensity,
                        range,
                        inner_angle,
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

    let projection = view
        .as_ref()
        .map(projection_of)
        .unwrap_or_else(|| Projection::Perspective(PerspectiveProjection::default()));
    if std::env::var_os("MENU_UI_TRACE").is_some() {
        if let Some(view) = view.as_ref() {
            println!(
                "menu camera: '{}' node {} chain {:?} frustum {:?} viewport={:?} lod_adjust={:.3} scene={:?} rail={} stop={:.2} camera_flags=0x{:04X} controller_flags=0x{:04X}",
                view.name,
                view.node,
                view.chain,
                view.frustum,
                view.viewport,
                view.lod_adjust,
                view.scene,
                view.rail_len(),
                view.stop,
                view.camera_flags.bits(),
                view.controller_flags
            );
        }
    }
    let camera = commands
        .spawn((
            Camera3d::default(),
            SCENE_OUTPUT_TONEMAPPING,
            SCENE_OUTPUT_EXPOSURE,
            SCENE_OUTPUT_DEBAND,
            projection,
            Transform::from_rotation(rot_z_up()),
            MenuRoot,
        ))
        .id();
    if let Some((color, brightness)) = ambient {
        commands.entity(camera).insert(AmbientLight {
            color,
            brightness,
            ..default()
        });
    }

    // Authored particle systems at their node's authored world.
    let clouds = particles::apply_systems(particles, commands, meshes, std_materials, images);

    let uvs = instance_uv_channels(&animations.uvs, &material_map);
    let flips = instance_flip_channels(&animations.flips, &material_map);
    let alphas = instance_alpha_channels(&animations.alphas, &material_map);
    let colors = instance_color_channels(&animations.colors, &material_map);

    Background {
        camera: Some(camera),
        view,
        rigid,
        skinned,
        billboards,
        animation,
        lod_groups,
        node_parents,
        particles: clouds,
        uvs,
        flips,
        alphas,
        colors,
        time: 0.0,
        particle_time: 0.0,
        trace: 0,
    }
}

/// Prepares then applies the background. Callers that need the worker-thread
/// split call [`prepare`] and [`apply`] separately.

/// Applies one effective visibility flag to a scene entity.
fn set_visibility(visibilities: &mut Query<&mut Visibility>, entity: Entity, on: bool) {
    if let Ok(mut visibility) = visibilities.get_mut(entity) {
        *visibility = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// The authored projection from `NiCamera.frustum` (l, r, b, t, near, far).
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

/// Authored horizontal FOV from the NIF frustum. The scene is authored for
/// 4:3; wider windows must not expand this horizontal view or edge assets
/// appear cut off.
pub fn authored_horizontal_fov(view: &SceneCamera) -> Option<f32> {
    let [left, right, _, _, near, _] = view.frustum;
    (near > 0.0).then(|| 2.0 * (((right - left).abs() * 0.5) / near).atan())
}

/// FOV policy for the background camera:
///
/// - At or below the authored 4:3 aspect, keep the authored vertical FOV.
/// - On wider windows, keep the authored horizontal FOV and derive the
///   vertical FOV from the window aspect. This removes the extra side geometry
///   at 16:9 and beyond at the cost of cropping top/bottom.
pub fn fitted_vertical_fov(view: &SceneCamera, window_aspect: f32) -> Option<f32> {
    let [left, right, bottom, top, near, _] = view.frustum;
    if near <= 0.0 || window_aspect <= 0.0 {
        return None;
    }
    let authored_aspect = (right - left).abs() / (top - bottom).abs().max(1e-6);
    let vertical = 2.0 * (((top - bottom).abs() * 0.5) / near).atan();
    if window_aspect <= authored_aspect {
        return Some(vertical);
    }
    let horizontal = authored_horizontal_fov(view)?;
    Some(2.0 * ((horizontal * 0.5).tan() / window_aspect).atan())
}

/// Updates the background perspective camera when the window is wider than
/// the authored 4:3 framing. Runs every frame; the source is always the NIF
/// frustum, never the previous fitted value.
pub fn fit_background_fov(
    windows: Query<&Window, With<PrimaryWindow>>,
    background: Res<Background>,
    mut cameras: Query<&mut Camera>,
    mut projections: Query<&mut Projection>,
) {
    let Some(camera) = background.camera else {
        return;
    };
    let Some(view) = background.view.as_ref() else {
        return;
    };
    let Ok(window) = windows.single() else {
        return;
    };
    let physical = UVec2::new(window.physical_width(), window.physical_height());
    if !view.viewport.is_full() {
        if let Ok(mut camera_component) = cameras.get_mut(camera) {
            camera_component.viewport = view.viewport.to_bevy(physical);
        }
    }
    let Some(fov) = fitted_vertical_fov(view, view.viewport.aspect(physical)) else {
        return;
    };
    let Ok(mut projection) = projections.get_mut(camera) else {
        return;
    };
    if let Projection::Perspective(perspective) = &mut *projection {
        perspective.fov = fov;
    }
}

/// Advances the scene: skeleton, rigid parts, skins, billboards and camera.
pub fn animate(
    mut background: ResMut<Background>,
    account: Res<Account>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut transforms: Query<&mut Transform>,
    mut visibilities: Query<&mut Visibility>,
    time: Res<Time>,
) {
    let pinned = std::env::var("MENU_SCENE_TIME")
        .ok()
        .and_then(|value| value.parse::<f32>().ok());
    background.time = pinned.unwrap_or(background.time + time.delta_secs());
    let scene_time = background.time;

    let orient = Transform::from_rotation(rot_z_up());
    let worlds = background
        .animation
        .as_ref()
        .map(|animation| animation.worlds(scene_time));

    // Rigid geometry and the skinned meshes driven by the same skeleton.
    if let Some(worlds) = worlds.as_ref() {
        for part in &background.rigid {
            if let Some(world) = worlds.get(part.node) {
                if let Ok(mut transform) = transforms.get_mut(part.entity) {
                    *transform = orient * transform_from_matrix(*world);
                }
            }
        }
        for part in &background.skinned {
            let Some(mut mesh) = meshes.get_mut(&part.mesh) else {
                continue;
            };
            let (positions, normals) =
                skin_positions(&part.skin, worlds, &part.base_positions, &part.base_normals);
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        }
    }

    // Authored visibility: APP_CULLED parts stay hidden, vis controllers can
    // hide/show subtrees, and a hidden parent hides its children.
    let animated_visibility = background
        .animation
        .as_ref()
        .map(|animation| animation.visible(scene_time));

    let trace_camera = std::env::var_os("MENU_UI_TRACE").is_some() && background.trace < 3;
    if trace_camera {
        background.trace += 1;
    }
    let Some(view) = background.view.as_ref() else {
        return;
    };
    let sample = view.sample(scene_time);
    let position = rot_z_up() * sample.position;
    let aim = sample.aim.map(|aim| rot_z_up() * aim);

    if trace_camera {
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
                    let view_axis = (aim - position).normalize_or_zero();
                    transform.rotation =
                        Quat::from_axis_angle(view_axis, sample.roll) * transform.rotation;
                }
            }
        }
    }

    let lod_levels = background
        .lod_groups
        .iter()
        .map(|group| {
            let center = rot_z_up() * group.center;
            let distance = view.lod_distance((position - center).length());
            fiesta_runtime::nif_query::lod_level_for_distance(group, distance)
        })
        .collect::<Vec<_>>();
    for part in &background.rigid {
        // The animation already starts from `base_hidden` (APP_CULLED) and
        // then applies NiVisController keys plus ancestor propagation. A
        // controller can therefore turn an authored-hidden slash or effect
        // back on; falling back to `!part.culled` is only for parts outside
        // the animation graph.
        let authored_visible = animated_visibility
            .as_ref()
            .and_then(|visible| {
                visible
                    .get(part.shape)
                    .copied()
                    .or_else(|| visible.get(part.node).copied())
            })
            .unwrap_or(!part.culled);
        let scene_ok = view.contains_node(&background.node_parents, part.node);
        let lod_ok = part
            .lod
            .map(|(group, level)| lod_levels.get(group).copied().unwrap_or(0) == level)
            .unwrap_or(true);
        let layer_ok = layer_visible_on(part.layer, account.screen);
        set_visibility(
            &mut visibilities,
            part.entity,
            authored_visible && scene_ok && lod_ok && layer_ok,
        );
    }
    for part in &background.skinned {
        let authored_visible = animated_visibility
            .as_ref()
            .and_then(|visible| {
                visible
                    .get(part.shape)
                    .copied()
                    .or_else(|| visible.get(part.node).copied())
            })
            .unwrap_or(!part.culled);
        let scene_ok = view.contains_node(&background.node_parents, part.node);
        let lod_ok = part
            .lod
            .map(|(group, level)| lod_levels.get(group).copied().unwrap_or(0) == level)
            .unwrap_or(true);
        let layer_ok = layer_visible_on(part.layer, account.screen);
        set_visibility(
            &mut visibilities,
            part.entity,
            authored_visible && scene_ok && lod_ok && layer_ok,
        );
    }

    // Gamebryo billboard modes 0..4. Mode 1 rotates about the model up axis;
    // 0/2 use the camera basis, 3/4 aim at the camera centre.
    let camera_forward = aim
        .map(|aim| (aim - position).normalize_or_zero())
        .unwrap_or(Vec3::NEG_Z);
    let camera_right = camera_forward.cross(Vec3::Y).normalize_or_zero();
    let camera_up = camera_right.cross(camera_forward);
    for (entity, info, layer) in &background.billboards {
        let Ok(mut transform) = transforms.get_mut(*entity) else {
            continue;
        };
        let translation = transform.translation;
        let scale = transform.scale * billboard_scale(*layer);
        if (position - translation).length_squared() < 1e-6 {
            continue;
        }
        let rotation = fiesta_runtime::nif_query::billboard_rotation(
            *info,
            translation,
            position,
            camera_forward,
            camera_up,
            camera_right,
        );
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
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut transforms: Query<&mut Transform>,
    mut visibilities: Query<&mut Visibility>,
    cameras: Query<(&Camera, &GlobalTransform)>,
    time: Res<Time>,
) {
    let worlds = background
        .animation
        .as_ref()
        .map(|animation| animation.worlds(background.time));
    let camera = background.camera.and_then(|entity| {
        transforms
            .get(entity)
            .ok()
            .map(|transform| transform.translation)
    });
    let particle_target = std::env::var("MENU_PARTICLE_TIME")
        .ok()
        .and_then(|value| value.parse::<f32>().ok());
    let particle_dt = if let Some(target) = particle_target {
        let remaining = (target - background.particle_time).max(0.0);
        let step = remaining.min(1.0 / 60.0);
        background.particle_time += step;
        step
    } else {
        let dt = time.delta_secs();
        background.particle_time += dt;
        dt
    };
    let particle_time = background.particle_time;
    particles::animate_clouds(
        &mut background.particles,
        worlds.as_deref(),
        camera,
        particle_time,
        particle_dt,
        &mut commands,
        &mut materials,
        &mut transforms,
        particle_target.is_none(),
    );
    // Particle systems use the same authored animation visibility as mesh
    // parts. A hidden slash/effect system starts culled but a NiVisController
    // can turn it on; without a controller it stays hidden.
    let animated_visibility = background
        .animation
        .as_ref()
        .map(|animation| animation.visible(background.time));
    for cloud in &background.particles {
        let authored_visible = animated_visibility
            .as_ref()
            .and_then(|visible| visible.get(cloud.node()).copied())
            .unwrap_or(!cloud.culled());
        for entity in cloud.entities() {
            set_visibility(&mut visibilities, entity, authored_visible);
        }
    }
    if std::env::var_os("MENU_TRACE_PARTICLES").is_some()
        && particle_time >= 6.0
        && particle_time - particle_dt < 6.0
    {
        if let Some(entity) = background.camera {
            if let Ok((camera, camera_transform)) = cameras.get(entity) {
                particles::trace_cloud_screens(&background.particles, camera, camera_transform);
            }
        }
    }
}

/// Drives the authored material/UV/morph tracks with the scene clock.
pub fn drive_authored_effects(
    background: Res<Background>,
    animations: Res<MapAnimations>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
) {
    let now = background.time;

    for alpha in &background.alphas {
        if let Some(mut material) = materials.get_mut(&alpha.material) {
            let value = alpha.track.eval(now).clamp(0.0, 1.0);
            // The controller drives material opacity only. The authored
            // `NiAlphaProperty` still decides blending/testing; switching to
            // Opaque here makes transparent texture texels render black.
            material.base.base_color.set_alpha(value);
        }
    }

    fiesta_runtime::map_animation::apply_uv_animations(&background.uvs, &mut materials, now);
    fiesta_runtime::map_animation::apply_flip_animations(&background.flips, &mut materials, now);
    fiesta_runtime::map_animation::apply_color_animations(&background.colors, &mut materials, now);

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
    fn background_plan_is_send_and_static() {
        fn assert_send_static<T: Send + 'static>() {}
        assert_send_static::<BackgroundPlan>();
    }

    #[test]
    fn logo_billboard_uses_the_marked_visual_scale() {
        assert!((billboard_scale(LoginBackdropLayer::Logo) - 0.75).abs() < 1.0e-6);
        assert!((billboard_scale(LoginBackdropLayer::Other) - 1.0).abs() < 1.0e-6);
        match LOGIN_LOGO_SCALE {
            ValueSource::Fallback { value, reason } => {
                assert!((value - 0.75).abs() < 1.0e-6);
                assert_eq!(reason, FallbackReason::VisualSignoffOpen);
            }
            _ => panic!("logo scale must be a marked fallback"),
        }
    }

    #[test]
    fn logo_layer_follows_the_account_and_server_list_screens() {
        assert_eq!(backdrop_layer("logo01"), LoginBackdropLayer::Logo);
        assert_eq!(backdrop_layer("logo01_ori"), LoginBackdropLayer::Logo);
        assert_eq!(backdrop_layer("Plane445"), LoginBackdropLayer::Other);
        assert!(layer_visible_on(LoginBackdropLayer::Logo, Screen::Account));
        assert!(!layer_visible_on(
            LoginBackdropLayer::Logo,
            Screen::ServerList
        ));
        assert!(layer_visible_on(
            LoginBackdropLayer::Other,
            Screen::ServerList
        ));
        assert!(
            !include_str!("account.rs")
                .to_ascii_lowercase()
                .contains("logo")
        );
    }

    #[test]
    fn projection_follows_the_authored_frustum() {
        let camera = SceneCamera {
            name: "test".to_owned(),
            camera_block: 0,
            node: 0,
            chain: Vec::new(),
            frustum: [-0.713, 0.713, 0.535, -0.535, 1.0, 5000.0],
            orthographic: false,
            stop: 10.1,
            start: 0.0,
            frequency: 1.0,
            phase: 0.0,
            controller_flags: 0x000c,
            prefix: Mat4::IDENTITY,
            suffix: Mat4::IDENTITY,
            base_position: Vec3::ZERO,
            rail: Vec::new(),
            rotation: Quat::IDENTITY,
            aim: None,
            ..Default::default()
        };
        let Projection::Perspective(perspective) = projection_of(&camera) else {
            panic!("expected perspective");
        };
        let expected = 2.0 * 0.535_f32.atan();
        assert!((perspective.fov - expected).abs() < 1e-4);
        assert!((perspective.near - 1.0).abs() < 1e-4);
    }

    #[test]
    fn wide_windows_keep_the_authored_horizontal_fov() {
        let camera = SceneCamera {
            name: "test".to_owned(),
            camera_block: 0,
            node: 0,
            chain: Vec::new(),
            frustum: [-0.713, 0.713, 0.535, -0.535, 1.0, 5000.0],
            orthographic: false,
            stop: 10.1,
            start: 0.0,
            frequency: 1.0,
            phase: 0.0,
            controller_flags: 0x000c,
            prefix: Mat4::IDENTITY,
            suffix: Mat4::IDENTITY,
            base_position: Vec3::ZERO,
            rail: Vec::new(),
            rotation: Quat::IDENTITY,
            aim: None,
            ..Default::default()
        };
        let authored = 2.0 * 0.535_f32.atan();
        let authored_aspect = (0.713 * 2.0) / (0.535 * 2.0);
        let at_authored = fitted_vertical_fov(&camera, authored_aspect).unwrap();
        assert!((at_authored - authored).abs() < 1e-4);
        let at_narrow = fitted_vertical_fov(&camera, 5.0 / 4.0).unwrap();
        assert!((at_narrow - authored).abs() < 1e-4);

        let at_sixteen_nine = fitted_vertical_fov(&camera, 16.0 / 9.0).unwrap();
        assert!(at_sixteen_nine < authored, "{at_sixteen_nine} {authored}");
        let horizontal = authored_horizontal_fov(&camera).unwrap();
        let horizontal_from_fit = 2.0 * ((at_sixteen_nine * 0.5).tan() * (16.0f32 / 9.0)).atan();
        assert!((horizontal - horizontal_from_fit).abs() < 1e-4);
    }
}
