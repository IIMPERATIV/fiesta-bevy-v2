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

use bevy::camera::visibility::RenderLayers;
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
use fiesta_runtime::outline::OutlineMaterial;
use fiesta_runtime::post_process::{OutlineMode, ScenePostProcess};
use fiesta_runtime::scene_camera::SceneCamera;
use fiesta_runtime::shader_library::ShaderRole;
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
    /// Render layer this scene was moved to. Particles born at runtime must
    /// land on the same layer as the scene parts, or the scene camera never
    /// draws them.
    layer: usize,
    /// Authored ambient term, applied to the owning camera by the caller.
    pub ambient: Option<(Color, f32)>,
    /// Instance materials owned by this scene, used for targeted render-state
    /// fixes such as double-sided sky/water planes.
    pub materials: Vec<Handle<MapMaterial>>,
    node_names: Vec<Option<String>>,
    force_visible_nodes: Vec<bool>,
    hidden_nodes: Vec<bool>,
    hidden_shapes: Vec<usize>,
    rigid: Vec<RigidPart>,
    skinned: Vec<SkinnedPart>,
    /// Camera-facing quads with their authored billboard mode, typed layer
    /// and camera-facing state.
    pub billboards: Vec<(
        Entity,
        fiesta_runtime::nif_query::BillboardInfo,
        LoginBackdropLayer,
        usize,
    )>,
    pub animation: Option<Arc<NodeAnimation>>,
    pub lod_groups: Vec<fiesta_runtime::nif_query::LodSelection>,
    /// Parent table for the authored `NiCamera.Scene` subtree filter.
    pub node_parents: Vec<Option<usize>>,
    pub particles: Vec<particles::Cloud>,
    /// Normal-expansion outline hulls owned by this scene. They are children
    /// of their authored part, so visibility and transform stay inherited.
    outlines: Vec<Entity>,
    /// Spawned light entities. They must follow the scene onto its render
    /// layer: a light on the default layer cannot illuminate parts moved
    /// to a dedicated layer (the character-select composition), which
    /// leaves those parts lit by ambient and masked lights only.
    lights: Vec<Entity>,
    uvs: Vec<MapUvAnimation>,
    flips: Vec<MapFlipAnimation>,
    alphas: Vec<MapAlphaAnimation>,
    colors: Vec<MapColorAnimation>,
    pub time: f32,
    /// Independent particle clock. `MENU_PARTICLE_TIME` pins it for
    /// deterministic captures; otherwise it follows the frame delta.
    particle_time: f32,
    trace: u32,
    last_bounds_culled: usize,
}

impl Background {
    /// Advances the authored particle clouds and their visibility. The
    /// account background runs this through `drive_particles`; every
    /// character-select composition calls it too. Without this step the
    /// `selectBack.nif` systems stay empty: they author `seeds=0` and only
    /// spawn through the birth-rate update.
    pub fn step_particles(
        &mut self,
        dt: f32,
        commands: &mut Commands,
        materials: &mut Assets<StandardMaterial>,
        transforms: &mut Query<&mut Transform>,
        visibilities: &mut Query<&mut Visibility>,
        cameras: &Query<(&Camera, &GlobalTransform, &Projection)>,
    ) {
        let worlds = self
            .animation
            .as_ref()
            .map(|animation| animation.worlds(self.time));
        let camera = self.camera.and_then(|entity| {
            transforms
                .get(entity)
                .ok()
                .map(|transform| transform.translation)
        });
        let particle_target = std::env::var("MENU_PARTICLE_TIME")
            .ok()
            .and_then(|value| value.parse::<f32>().ok());
        let particle_dt = if let Some(target) = particle_target {
            let remaining = (target - self.particle_time).max(0.0);
            let step = remaining.min(1.0 / 60.0);
            self.particle_time += step;
            step
        } else {
            self.particle_time += dt;
            dt
        };
        let particle_time = self.particle_time;
        let frustum = self.camera.and_then(|entity| {
            cameras
                .get(entity)
                .ok()
                .map(|(_, transform, projection)| projection.compute_frustum(transform))
        });
        particles::animate_clouds(
            &mut self.particles,
            worlds.as_deref(),
            camera,
            frustum.as_ref(),
            particle_time,
            particle_dt,
            commands,
            materials,
            transforms,
            particle_target.is_none(),
        );
        let bounds_culled = self.particles.iter().filter(|cloud| cloud.bounds_culled()).count();
        if bounds_culled != self.last_bounds_culled {
            self.last_bounds_culled = bounds_culled;
            println!(
                "particle bounds cull: culled={} visible={}",
                bounds_culled,
                self.particles.len().saturating_sub(bounds_culled)
            );
        }
        // Particles born above land on the default layer. `insert_render_layer`
        // only covers the entities that existed at composition time, so the
        // runtime-born ones would fall outside the scene camera's layer.
        let layers = RenderLayers::layer(self.layer);
        for cloud in &self.particles {
            for entity in cloud.entities() {
                commands.entity(entity).insert(layers.clone());
            }
        }
        // Particle systems use the same authored animation visibility as mesh
        // parts. A hidden slash/effect system starts culled but a NiVisController
        // can turn it on; without a controller it stays hidden.
        let animated_visibility = self
            .animation
            .as_ref()
            .map(|animation| animation.visible(self.time));
        for cloud in &self.particles {
            let authored_visible = animated_visibility
                .as_ref()
                .and_then(|visible| visible.get(cloud.node()).copied())
                .unwrap_or(!cloud.culled());
            let visible = authored_visible && !cloud.bounds_culled();
            for entity in cloud.entities() {
                set_visibility(visibilities, entity, visible);
            }
        }
        if std::env::var_os("MENU_TRACE_PARTICLES").is_some()
            && particle_time >= 6.0
            && particle_time - particle_dt < 6.0
        {
            if let Some(entity) = self.camera {
                if let Ok((camera, camera_transform, _)) = cameras.get(entity) {
                    particles::trace_cloud_screens(&self.particles, camera, camera_transform);
                }
            }
        }
    }

    /// Drives the authored material/UV/flip/color tracks with this scene's
    /// clock. The account background and every character-select composition
    /// run the same path; morph tracks live on the shared `MapAnimations`
    /// and are driven by `drive_authored_effects`.
    pub fn drive_effects(&self, materials: &mut Assets<MapMaterial>) {
        let now = self.time;
        for alpha in &self.alphas {
            if let Some(mut material) = materials.get_mut(&alpha.material) {
                let value = alpha.track.eval(now).clamp(0.0, 1.0);
                // The controller drives material opacity only. The authored
                // `NiAlphaProperty` still decides blending/testing; switching to
                // Opaque here makes transparent texture texels render black.
                material.base.base_color.set_alpha(value);
            }
        }
        fiesta_runtime::map_animation::apply_uv_animations(&self.uvs, materials, now);
        fiesta_runtime::map_animation::apply_flip_animations(&self.flips, materials, now);
        fiesta_runtime::map_animation::apply_color_animations(&self.colors, materials, now);
    }

    /// Counts used by the composition trace and tests.
    pub fn part_counts(&self) -> (usize, usize, usize) {
        (self.rigid.len(), self.skinned.len(), self.billboards.len())
    }

    /// Moves every rendered part of this scene onto a dedicated render layer.
    /// The character-select camera must not render the account backdrop just
    /// because both scenes use the default layer.
    pub fn insert_render_layer(&mut self, commands: &mut Commands, layer: usize) {
        self.layer = layer;
        let layers = RenderLayers::layer(layer);
        for part in &self.rigid {
            commands.entity(part.entity).insert(layers.clone());
        }
        for part in &self.skinned {
            commands.entity(part.entity).insert(layers.clone());
        }
        for (entity, _, _, _) in &self.billboards {
            commands.entity(*entity).insert(layers.clone());
        }
        for entity in &self.outlines {
            commands.entity(*entity).insert(layers.clone());
        }
        for entity in &self.lights {
            commands.entity(*entity).insert(layers.clone());
        }
        for cloud in &self.particles {
            for entity in cloud.entities() {
                commands.entity(entity).insert(layers.clone());
            }
        }
    }

    /// Makes the scene's materials double-sided. `selectBack.nif` draws its
    /// sky and water as single-sided PolyMesh planes; the select camera sees
    /// their back faces after the authored transform.
    pub fn set_double_sided(&self, materials: &mut Assets<MapMaterial>) {
        for handle in &self.materials {
            if let Some(mut material) = materials.get_mut(handle) {
                material.base.cull_mode = None;
            }
        }
    }

    /// Double-sided for every part except the listed shape blocks. The water
    /// underside is authored single-sided; forcing it double-sided makes it
    /// cover the sky from above.
    pub fn set_double_sided_except(
        &self,
        shapes: &[usize],
        materials: &mut Assets<MapMaterial>,
    ) {
        for part in &self.rigid {
            if shapes.contains(&part.shape) {
                continue;
            }
            if let Some(mut material) = materials.get_mut(&part.material) {
                material.base.cull_mode = None;
            }
        }
        for part in &self.skinned {
            if shapes.contains(&part.shape) {
                continue;
            }
            if let Some(mut material) = materials.get_mut(&part.material) {
                material.base.cull_mode = None;
            }
        }
    }

    /// Keeps the named authored subtrees visible. The character-select
    /// timeline hides its sky/water environment after the first frame; the
    /// original screen keeps it. Names are authored node names, not indices.
    pub fn force_visible_subtrees(&mut self, names: &[&str]) {
        self.force_visible_nodes = vec![false; self.node_names.len()];
        self.mark_subtrees(names, true, true);
    }

    /// Hides the named authored subtrees. Kept for screens that need to drop
    /// an authored overlay; the select flow currently keeps all SelectCam
    /// billboards.
    #[allow(dead_code)]
    pub fn hide_subtrees(&mut self, names: &[&str]) {
        self.hidden_nodes = vec![false; self.node_names.len()];
        self.mark_subtrees(names, false, false);
    }

    /// Renders the named subtrees unlit at `brightness` times the texture.
    /// Painted UI art such as the `SelectCam` character poster must not be
    /// darkened by scene lights or by the authored legacy diffuse colour.
    pub fn set_unlit_subtrees(
        &self,
        names: &[&str],
        brightness: f32,
        materials: &mut Assets<MapMaterial>,
    ) {
        let color = Color::linear_rgb(brightness, brightness, brightness);
        for part in &self.rigid {
            if self.node_has_ancestor_named(part.node, names) {
                if let Some(mut material) = materials.get_mut(&part.material) {
                    material.base.unlit = true;
                    material.base.base_color = color;
                }
            }
        }
        for part in &self.skinned {
            if self.node_has_ancestor_named(part.node, names) {
                if let Some(mut material) = materials.get_mut(&part.material) {
                    material.base.unlit = true;
                    material.base.base_color = color;
                }
            }
        }
    }

    fn node_has_ancestor_named(&self, node: usize, names: &[&str]) -> bool {
        let mut current = Some(node);
        while let Some(index) = current {
            if let Some(Some(name)) = self.node_names.get(index) {
                if names.iter().any(|wanted| name.eq_ignore_ascii_case(wanted)) {
                    return true;
                }
            }
            current = self.node_parents.get(index).copied().flatten();
        }
        false
    }

    /// Hides individual shape blocks by their NIF block index. Used for
    /// redundant backdrop planes that the original composes behind the sky.
    pub fn hide_shapes(&mut self, shapes: &[usize]) {
        self.hidden_shapes.extend_from_slice(shapes);
    }

    fn mark_subtrees(&mut self, names: &[&str], force: bool, visible: bool) {
        let mut roots = Vec::new();
        for (index, name) in self.node_names.iter().enumerate() {
            if let Some(name) = name {
                if names.iter().any(|wanted| name.eq_ignore_ascii_case(wanted)) {
                    roots.push(index);
                }
            }
        }
        // `force` targets `force_visible_nodes`, so the authored flag is the
        // visibility itself. Otherwise the target is `hidden_nodes`, where a
        // hidden subtree stores `true`. The old code stored `visible` in both
        // vectors, so `hide_subtrees` always wrote `false` and never hid
        // anything (the charselect poster and dark billboards stayed on).
        let value = if force { visible } else { !visible };
        let target = if force {
            &mut self.force_visible_nodes
        } else {
            &mut self.hidden_nodes
        };
        for index in 0..target.len() {
            let mut current = Some(index);
            while let Some(node) = current {
                if roots.contains(&node) {
                    target[index] = value;
                    break;
                }
                current = self.node_parents.get(node).copied().flatten();
            }
        }
    }
}

/// One rigid scene geometry bound to its node.
struct RigidPart {
    name: String,
    entity: Entity,
    node: usize,
    shape: usize,
    material: Handle<MapMaterial>,
    culled: bool,
    lod: Option<(usize, usize)>,
    layer: LoginBackdropLayer,
}

/// One skinned geometry; the mesh is deformed from the animated skeleton.
struct SkinnedPart {
    name: String,
    entity: Entity,
    node: usize,
    shape: usize,
    material: Handle<MapMaterial>,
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
    counters: fiesta_runtime::scene_build::SceneBuildCounters,
    view: Option<SceneCamera>,
    source: String,
    node_names: Vec<Option<String>>,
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
    /// Authored screen-effect roles referenced by the scene's shader names.
    authored_effects: Vec<ShaderRole>,
}

/// Prepares the authored account background without touching Bevy assets,
/// commands or entities. Runs on a worker thread.
pub fn prepare(nif: &Nif, path: &Path, roots: &[std::path::PathBuf]) -> BackgroundPlan {
    prepare_with(nif, path, roots, false, false)
}

/// Prepares a scene with its authored sky and water. `selectBack.nif` carries
/// both; the login background does not.
pub fn prepare_environment(nif: &Nif, path: &Path, roots: &[std::path::PathBuf]) -> BackgroundPlan {
    prepare_with(nif, path, roots, true, true)
}

fn prepare_with(
    nif: &Nif,
    path: &Path,
    roots: &[std::path::PathBuf],
    water: bool,
    sky: bool,
) -> BackgroundPlan {
    let scene = fiesta_runtime::scene_build::prepare_scene_with_options(
        nif,
        path,
        roots,
        fiesta_runtime::scene_build::SceneBuildOptions {
            lit: true,
            water,
            sky,
            bone_lod_level: None,
            runtime_lod: true,
        },
    );
    let graph = fiesta_runtime::scene_graph::build_node_graph(nif);
    let node_names = (0..nif.blocks.len())
        .map(|index| fiesta_runtime::nif_query::node_name(nif, index as i32))
        .collect();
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
    let counters = scene.counters;
    let authored_effects = scene.shader_roles.clone();

    BackgroundPlan {
        scene,
        counters,
        view,
        source: path.display().to_string(),
        node_names,
        scene_lights,
        ambient,
        masked_lights,
        masked_records,
        part_masked_mask,
        part_billboard,
        lod_groups,
        node_parents: graph.parents,
        particles,
        authored_effects,
    }
}

impl BackgroundPlan {
    /// Removes the authored camera so it can be attached to another NIF's
    /// scene. `SelectCam_*.nif` is a camera-only composition; `selectBack.nif`
    /// is the geometry.
    pub fn take_view(&mut self) -> Option<SceneCamera> {
        self.view.take()
    }

    /// Applies an authored camera from a sibling composition.
    pub fn set_view(&mut self, view: Option<SceneCamera>) {
        self.view = view;
    }

    /// Authored ambient term, when the plan carries one.
    pub fn ambient(&self) -> Option<(Color, f32)> {
        self.ambient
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
    outline: &Handle<OutlineMaterial>,
) -> Background {
    apply_inner(
        plan,
        commands,
        meshes,
        materials,
        images,
        animations,
        std_materials,
        outline,
        true,
        true,
    )
}

/// Spawns the scene geometry without a camera or lights. Used for the
/// multi-file character-select composition, where `SelectCam_*.nif` owns
/// the only camera and the backdrop plan owns the lights (the attached
/// plans carry duplicates of the same Max default lights; spawning them
/// would double the direct light).
#[allow(clippy::too_many_arguments)]
pub fn apply_attached(
    plan: BackgroundPlan,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    std_materials: &mut Assets<StandardMaterial>,
    outline: &Handle<OutlineMaterial>,
) -> Background {
    apply_inner(
        plan,
        commands,
        meshes,
        materials,
        images,
        animations,
        std_materials,
        outline,
        false,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn apply_inner(
    plan: BackgroundPlan,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    std_materials: &mut Assets<StandardMaterial>,
    outline: &Handle<OutlineMaterial>,
    spawn_camera: bool,
    spawn_lights: bool,
) -> Background {
    let BackgroundPlan {
        scene,
        counters,
        view,
        source,
        node_names,
        scene_lights,
        ambient,
        masked_lights,
        masked_records,
        part_masked_mask,
        part_billboard,
        lod_groups,
        node_parents,
        particles,
        authored_effects,
    } = plan;
    let post = ScenePostProcess::from_env().with_authored_roles(&authored_effects);
    if post.trace {
        println!("{}", post.trace());
    }
    if spawn_camera {
        let mut counters = counters;
        counters.template_fallbacks += particles.template_fallbacks;
        println!(
            "scene skips: lod={} culled={} no-parent={} template-fallback={} unknown-mode={} shader-fallback={} texture-fail={}",
            counters.lod_skips,
            counters.culled,
            counters.no_parent_world,
            counters.template_fallbacks,
            counters.unknown_mode_fallbacks,
            counters.shader_fallbacks,
            counters.texture_load_failures,
        );
    }
    let authored_outline = post.outline != OutlineMode::Off;
    let forced_outline = post.outline == OutlineMode::Forced;
    let (parts, animation, _) =
        fiesta_runtime::scene_build::apply_scene(scene, meshes, materials, images, animations);
    let only_part = std::env::var("NIF_ONLY_PART")
        .ok()
        .and_then(|value| value.parse::<usize>().ok());
    let skip_part = std::env::var("NIF_SKIP_PART")
        .ok()
        .and_then(|value| value.parse::<usize>().ok());
    let skip_source = std::env::var("NIF_SKIP_SOURCE").ok();
    let parts = if let Some(only) = only_part {
        parts.into_iter().filter(|part| part.shape == only).collect()
    } else if let Some(skip) = skip_part {
        if skip_source
            .as_ref()
            .is_none_or(|filter| source.contains(filter))
        {
            parts.into_iter().filter(|part| part.shape != skip).collect()
        } else {
            parts
        }
    } else {
        parts
    };
    let orient = Transform::from_rotation(rot_z_up());
    let mut billboards = Vec::new();
    let mut rigid = Vec::new();
    let mut skinned = Vec::new();
    let mut outlines = Vec::new();

    let mut material_map = std::collections::HashMap::new();
    let mut material_handles = Vec::new();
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
        material_handles.push(instance_material.clone());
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
                MeshMaterial3d(instance_material.clone()),
                transform,
                if culled || lod_hidden {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                },
                MenuRoot,
            ))
            .id();
        if (part.outline && authored_outline) || forced_outline {
            let hull = commands
                .spawn((
                    Mesh3d(part.mesh.clone()),
                    MeshMaterial3d(outline.clone()),
                    ChildOf(entity),
                    MenuRoot,
                ))
                .id();
            outlines.push(hull);
        }
        if let Some(mode) = billboard {
            // Billboard art relies on its texture alpha; without blending
            // the transparent texels render as solid squares.
            if let Some(mut material) = materials.get_mut(&material_handle) {
                material.base.alpha_mode = AlphaMode::Blend;
            }
            billboards.push((entity, mode, layer, part.node));
        }
        match part.skin {
            Some(skin) => skinned.push(SkinnedPart {
                name: part.name.clone(),
                entity,
                node: part.node,
                shape: part.shape,
                material: instance_material,
                culled,
                lod,
                layer,
                mesh: part.mesh,
                skin,
                base_positions: part.base_positions,
                base_normals: part.base_normals,
            }),
            None => rigid.push(RigidPart {
                name: part.name.clone(),
                entity,
                node: part.node,
                shape: part.shape,
                material: instance_material,
                culled,
                lod,
                layer,
            }),
        }
    }

    // Authored all-scene lights. Bevy 0.20 attaches the ambient term to the
    // camera. Directional lights cast shadow maps: without them the
    // stairwell/terrace interiors lit flat where the original sits in
    // cast shade (measured against the user's original-client capture).
    let mut light_entities: Vec<Entity> = Vec::new();
    if spawn_lights {
    commands.insert_resource(bevy::light::DirectionalLightShadowMap { size: 2048 });
    for light in scene_lights {
        match light {
            fiesta_runtime::SceneLight::Ambient { .. } => {}
            fiesta_runtime::SceneLight::Directional {
                color,
                illuminance,
                rotation,
                ..
            } => {
                if std::env::var_os("FIESTA_LIGHT_TRACE").is_some() {
                    // Bevy directional lights shine along local -Z.
                    let forward = rotation * Vec3::NEG_Z;
                    println!(
                        "light: directional illuminance={:.1} forward=({:.3},{:.3},{:.3})",
                        illuminance, forward.x, forward.y, forward.z
                    );
                }
                light_entities.push(
                    commands
                        .spawn((
                            DirectionalLight {
                                color,
                                illuminance,
                                shadow_maps_enabled: true,
                                ..default()
                            },
                            Transform::from_rotation(rotation),
                            MenuRoot,
                        ))
                        .id(),
                );
            }
            fiesta_runtime::SceneLight::Point {
                color,
                intensity,
                position,
                range,
                ..
            } => {
                light_entities.push(
                    commands
                        .spawn((
                            PointLight {
                                color,
                                intensity,
                                range,
                                shadow_maps_enabled: false,
                                ..default()
                            },
                            Transform::from_translation(position),
                            MenuRoot,
                        ))
                        .id(),
                );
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
                light_entities.push(
                    commands
                        .spawn((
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
                        ))
                        .id(),
                );
            }
        }
    }
    }

    let camera = if spawn_camera {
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
                post.clone(),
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
        Some(camera)
    } else {
        None
    };

    // Authored particle systems at their node's authored world.
    let clouds = particles::apply_systems(particles, commands, meshes, std_materials, images);

    let uvs = instance_uv_channels(&animations.uvs, &material_map);
    let flips = instance_flip_channels(&animations.flips, &material_map);
    let alphas = instance_alpha_channels(&animations.alphas, &material_map);
    let colors = instance_color_channels(&animations.colors, &material_map);

    Background {
        camera,
        view,
        layer: 0,
        ambient,
        materials: material_handles,
        force_visible_nodes: vec![false; node_names.len()],
        hidden_nodes: vec![false; node_names.len()],
        hidden_shapes: Vec::new(),
        node_names,
        rigid,
        skinned,
        billboards,
        animation,
        lod_groups,
        node_parents,
        particles: clouds,
        outlines,
        lights: light_entities,
        uvs,
        flips,
        alphas,
        colors,
        time: 0.0,
        particle_time: 0.0,
        trace: 0,
        last_bounds_culled: 0,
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

pub use fiesta_runtime::scene_camera::{fitted_vertical_fov, projection_of};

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
    animate_background(
        &mut background,
        account.screen,
        &time,
        &mut meshes,
        &mut transforms,
        &mut visibilities,
    );
}

/// One scene instance. The account background and the character-select
/// composition share the same animation path; the caller supplies the screen
/// used by the authored logo-layer rule.
pub fn animate_background(
    background: &mut Background,
    screen: Screen,
    time: &Time,
    meshes: &mut Assets<Mesh>,
    transforms: &mut Query<&mut Transform>,
    visibilities: &mut Query<&mut Visibility>,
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
    let mut position = rot_z_up() * sample.position;
    if screen == Screen::CharacterSelect {
        if let Ok(value) = std::env::var("MENU_CHARSELECT_CAM_Y") {
            if let Ok(y) = value.parse::<f32>() {
                position.y = y;
            }
        }
    }
    let aim = sample.aim.map(|aim| rot_z_up() * aim);

    if trace_camera {
        let forward = rot_z_up() * (sample.rotation * Vec3::NEG_Z);
        let r = Mat3::from_quat(sample.rotation);
        println!(
            "menu camera: pos=({:.0},{:.0},{:.0}) aim={:?} roll={:.3} t={:.2} forward=({:.2},{:.2},{:.2}) rot=[{:.2},{:.2},{:.2};{:.2},{:.2},{:.2};{:.2},{:.2},{:.2}]",
            position.x, position.y, position.z, aim, sample.roll, scene_time,
            forward.x, forward.y, forward.z,
            r.x_axis.x, r.x_axis.y, r.x_axis.z,
            r.y_axis.x, r.y_axis.y, r.y_axis.z,
            r.z_axis.x, r.z_axis.y, r.z_axis.z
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
            } else {
                // `SelectCam_*.nif` has no look-at rig. Its `NiCamera` block
                // carries a P90 pitch; the authored view axis is local +X.
                // Keep the full authored rotation so pitch and up survive.
                let offset = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
                let axis = Vec3::X;
                let forward = (rot_z_up() * (sample.rotation * axis)).normalize_or_zero();
                if forward.length_squared() > 1.0e-6 {
                    transform.translation = position;
                    transform.rotation = rot_z_up() * sample.rotation * offset;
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
        let layer_ok = layer_visible_on(part.layer, screen);
        let hidden = background
            .hidden_nodes
            .get(part.node)
            .copied()
            .unwrap_or(false)
            || background.hidden_shapes.contains(&part.shape);
        // `selectBack.nif` carries its sky and water as PolyMesh geometry. The
        // authored visibility track hides them on the menu timeline; the
        // character-select composition keeps them.
        let keep_environment = screen == Screen::CharacterSelect
            && (part.name.eq_ignore_ascii_case("PolyMesh")
                || background
                    .force_visible_nodes
                    .get(part.node)
                    .copied()
                    .unwrap_or(false));
        set_visibility(
            visibilities,
            part.entity,
            (authored_visible || keep_environment) && !hidden && scene_ok && lod_ok && layer_ok,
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
        let layer_ok = layer_visible_on(part.layer, screen);
        let hidden = background
            .hidden_nodes
            .get(part.node)
            .copied()
            .unwrap_or(false)
            || background.hidden_shapes.contains(&part.shape);
        let keep_environment = screen == Screen::CharacterSelect
            && (part.name.eq_ignore_ascii_case("PolyMesh")
                || background
                    .force_visible_nodes
                    .get(part.node)
                    .copied()
                    .unwrap_or(false));
        set_visibility(
            visibilities,
            part.entity,
            (authored_visible || keep_environment) && !hidden && scene_ok && lod_ok && layer_ok,
        );
    }

    // Gamebryo billboard modes 0..4. Mode 1 rotates about the model up axis;
    // 0/2 use the camera basis, 3/4 aim at the camera centre.
    let camera_forward = aim
        .map(|aim| (aim - position).normalize_or_zero())
        .unwrap_or(Vec3::NEG_Z);
    let camera_right = camera_forward.cross(Vec3::Y).normalize_or_zero();
    let camera_up = camera_right.cross(camera_forward);
    for (entity, info, layer, node) in &background.billboards {
        if background
            .hidden_nodes
            .get(*node)
            .copied()
            .unwrap_or(false)
        {
            set_visibility(visibilities, *entity, false);
            continue;
        }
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
    cameras: Query<(&Camera, &GlobalTransform, &Projection)>,
    time: Res<Time>,
) {
    background.step_particles(
        time.delta_secs(),
        &mut commands,
        &mut materials,
        &mut transforms,
        &mut visibilities,
        &cameras,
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

    background.drive_effects(&mut materials);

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
    use fiesta_runtime::scene_camera::authored_horizontal_fov;

    #[test]
    fn background_plan_is_send_and_static() {
        fn assert_send_static<T: Send + 'static>() {}
        assert_send_static::<BackgroundPlan>();
    }

    fn tree_background() -> Background {
        let mut background = Background::default();
        background.node_names = vec![
            Some("Root".to_string()),
            Some("Plane05".to_string()),
            Some("Editable Mesh".to_string()),
            Some("Other".to_string()),
        ];
        background.node_parents = vec![None, Some(0), Some(1), Some(0)];
        background.hidden_nodes = vec![false; 4];
        background.force_visible_nodes = vec![false; 4];
        background
    }

    #[test]
    fn hide_subtrees_marks_the_subtree_hidden() {
        let mut background = tree_background();
        background.hide_subtrees(&["Plane05"]);
        assert_eq!(background.hidden_nodes, vec![false, true, true, false]);
    }

    #[test]
    fn force_visible_subtrees_marks_the_subtree_visible() {
        let mut background = tree_background();
        background.force_visible_subtrees(&["Plane05"]);
        assert_eq!(
            background.force_visible_nodes,
            vec![false, true, true, false]
        );
    }

    #[test]
    fn hiding_resets_a_previous_hide_pass() {
        let mut background = tree_background();
        background.hide_subtrees(&["Plane05"]);
        background.hide_subtrees(&["Other"]);
        assert_eq!(background.hidden_nodes, vec![false, false, false, true]);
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
