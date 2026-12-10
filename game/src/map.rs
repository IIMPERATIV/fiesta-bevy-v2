//! Authored map scene composition (GAME-005).
//!
//! Rou is the first map: a new character starts in the Roumen family. This
//! module selects a manifest entry, parses SHMD/INI/HTD through `fiesta-map`,
//! composes every authored NIF through `fiesta-runtime`, applies GlobalLight,
//! fog, background and frustum, and drives the authored map animations.
//!
//! It deliberately has no player, collision, audio or gameplay rule. The
//! headless entry is `--map <name> [--manifest FILE] [--map-time SECONDS]`.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use bevy::asset::RenderAssetUsages;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;

use fiesta_links::{FallbackReason, ValueSource};
use fiesta_map as map_data;
use fiesta_map::manifest;
use fiesta_runtime::map_animation::{MapAnimations, MapNodeInstance, SkinnedInstancePart};
use fiesta_runtime::material::{MapDetail, MapMaterial};
use fiesta_runtime::nif_loader::{read_nif, resolve_client_path_roots};
use fiesta_runtime::nif_query::rot_z_up;
use fiesta_runtime::scene_build::{CachedNif, SceneBuildCounters, apply_scene, prepare_scene};
use fiesta_runtime::texture::load_image;
use fiesta_runtime::transform_from_matrix;
use fiesta_runtime::post_process::ScenePostProcess;
use fiesta_runtime::SceneArgs;
use fiesta_runtime::ShaderRole;

/// The authored sky dome radius used only when the manifest omits `sky_scale`.
const SKY_RADIUS: ValueSource<f32> = ValueSource::Fallback {
    value: 90_000.0,
    reason: FallbackReason::VisualSignoffOpen,
};

/// SHMD fog density needs a render-unit conversion that no authored link
/// provides. The value is the old port's visible calibration, now explicit.
const FOG_DENSITY_SCALE: ValueSource<f32> = ValueSource::Fallback {
    value: 6.0e-5,
    reason: FallbackReason::NoAuthoredUnit,
};

/// Diagnostic camera height ratio. GAME-006 owns the authored orbit camera;
/// this map slice only needs a stable capture view.
const DIAGNOSTIC_CAMERA_RATIO: ValueSource<f32> = ValueSource::Fallback {
    value: 0.5,
    reason: FallbackReason::VisualSignoffOpen,
};

/// `Rou.shmd` carries `DirectionLightDiffuse 1.0 0.976 0.902` and
/// `DirectionLightAmbient 0 0 0`, but the parser still records those lines as
/// unknown (MAP-002). Until that line is typed, the map would only have the
/// GlobalLight ambient and look unlit. This warm diagnostic sun is the old
/// port's visible fallback, explicitly marked so MAP-002 can replace it with
/// the authored values.
const DIAGNOSTIC_SUN_DIRECTION: ValueSource<[f32; 3]> = ValueSource::Fallback {
    value: [0.45, 0.85, 0.3],
    reason: FallbackReason::VisualSignoffOpen,
};
const DIAGNOSTIC_SUN_COLOR: ValueSource<[f32; 3]> = ValueSource::Fallback {
    value: [1.0, 0.96, 0.88],
    reason: FallbackReason::VisualSignoffOpen,
};
const DIAGNOSTIC_SUN_ILLUMINANCE: ValueSource<f32> = ValueSource::Fallback {
    value: 6_000.0,
    reason: FallbackReason::NoAuthoredUnit,
};

/// Adds the authored map scene to the interactive/headless app.
pub(crate) struct MapPlugin;

impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MapAnimations>()
            .add_systems(Startup, load_map)
            .add_systems(Update, fiesta_runtime::animate_map_objects);
    }
}

/// One map run: client root, manifest entry and optional fixed animation time.
#[derive(Resource, Clone, Debug)]
pub(crate) struct MapConfig {
    pub client: PathBuf,
    pub map: String,
    pub manifest: Option<PathBuf>,
    pub time: Option<f32>,
}

#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct MapStats {
    pub entry: String,
    pub shmd: PathBuf,
    pub terrain: bool,
    pub sky: usize,
    pub water: usize,
    pub ground: usize,
    pub props: usize,
    pub unique_nifs: usize,
    pub node_instances: usize,
    pub fallbacks: Vec<String>,
    pub scene_skips: SceneBuildCounters,
}

impl MapStats {
    fn print_summary(&self) {
        println!(
            "map: {} -> {} terrain={} sky={} water={} ground={} props={} unique_nifs={} node_instances={}",
            self.entry,
            self.shmd.display(),
            self.terrain,
            self.sky,
            self.water,
            self.ground,
            self.props,
            self.unique_nifs,
            self.node_instances
        );
        println!(
            "scene skips: lod={} culled={} no-parent={} template-fallback={} unknown-mode={} shader-fallback={} texture-fail={}",
            self.scene_skips.lod_skips,
            self.scene_skips.culled,
            self.scene_skips.no_parent_world,
            self.scene_skips.template_fallbacks,
            self.scene_skips.unknown_mode_fallbacks,
            self.scene_skips.shader_fallbacks,
            self.scene_skips.texture_load_failures
        );
        for fallback in &self.fallbacks {
            println!("map: fallback: {fallback}");
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MapError {
    NoManifest,
    Manifest { path: PathBuf, detail: String },
    UnknownMap {
        name: String,
        available: Vec<String>,
    },
    MissingShmd {
        map: String,
        shmd: String,
    },
    Read {
        path: PathBuf,
        detail: String,
    },
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoManifest => write!(
                f,
                "no map manifest; set MAP_MANIFEST or pass --manifest maps/manifest.ini"
            ),
            Self::Manifest { path, detail } => {
                write!(f, "cannot read map manifest {}: {detail}", path.display())
            }
            Self::UnknownMap { name, available } => {
                write!(f, "map {name:?} is not in the manifest; available:")?;
                for entry in available {
                    write!(f, " {entry}")?;
                }
                Ok(())
            }
            Self::MissingShmd { map, shmd } => {
                write!(f, "map {map:?} points at missing SHMD {shmd}")
            }
            Self::Read { path, detail } => {
                write!(f, "cannot read map input {}: {detail}", path.display())
            }
        }
    }
}

impl std::error::Error for MapError {}

struct LoadedMap {
    entry: manifest::MapEntry,
    client: PathBuf,
    shmd_path: PathBuf,
    shmd: map_data::Shmd,
    terrain: Option<(map_data::TerrainConfig, Vec<f32>)>,
    fallbacks: Vec<String>,
}

/// One spawned map scene marker.
#[derive(Component)]
struct MapRoot;

fn load_map(
    mut commands: Commands,
    config: Res<MapConfig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut animations: ResMut<MapAnimations>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    let loaded = match load_map_scene(&config) {
        Ok(loaded) => loaded,
        Err(error) => {
            eprintln!("map: {error}");
            std::process::exit(2);
        }
    };
    let stats = spawn_map(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &mut animations,
        &loaded,
        &config,
    );
    commands.insert_resource(SceneArgs {
        nif: loaded.shmd_path.clone(),
        client: loaded.client.clone(),
        map: Some(loaded.shmd_path.clone()),
        map_time: config.time,
        lit: true,
        ..default()
    });
    commands.insert_resource(stats.clone());
    stats.print_summary();
    if let Ok(mut window) = windows.single_mut() {
        window.visible = true;
    }
}

fn load_map_scene(config: &MapConfig) -> Result<LoadedMap, MapError> {
    let manifest_path = config
        .manifest
        .clone()
        .or_else(manifest::find_manifest)
        .ok_or(MapError::NoManifest)?;
    let manifest = manifest::load(&manifest_path).map_err(|detail| MapError::Manifest {
        path: manifest_path.clone(),
        detail,
    })?;
    let entry = manifest
        .get(&config.map)
        .cloned()
        .ok_or_else(|| MapError::UnknownMap {
            name: config.map.clone(),
            available: sorted_entry_names(&manifest),
        })?;
    let client = entry
        .client
        .as_deref()
        .map(manifest::resolve_client_path)
        .unwrap_or_else(|| config.client.clone());
    let shmd_path = manifest::resolve_shmd(&client, &entry.shmd).ok_or_else(|| {
        MapError::MissingShmd {
            map: entry.name.clone(),
            shmd: entry.shmd.clone(),
        }
    })?;
    let bytes = std::fs::read(&shmd_path).map_err(|error| MapError::Read {
        path: shmd_path.clone(),
        detail: error.to_string(),
    })?;
    let shmd = map_data::parse_shmd(&String::from_utf8_lossy(&bytes));

    let mut fallbacks = Vec::new();
    let terrain = load_terrain(&client, &shmd_path, &entry, &mut fallbacks);
    Ok(LoadedMap {
        entry,
        client,
        shmd_path,
        shmd,
        terrain,
        fallbacks,
    })
}

fn sorted_entry_names(manifest: &manifest::MapManifest) -> Vec<String> {
    let mut names: Vec<String> = manifest.entries().map(|entry| entry.name.clone()).collect();
    names.sort();
    names
}

fn load_terrain(
    client: &Path,
    shmd_path: &Path,
    entry: &manifest::MapEntry,
    fallbacks: &mut Vec<String>,
) -> Option<(map_data::TerrainConfig, Vec<f32>)> {
    let ini_path = shmd_path.with_extension("ini");
    if !ini_path.is_file() {
        return None;
    }
    let bytes = match std::fs::read(&ini_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            fallbacks.push(format!(
                "INI {} unreadable: {error}; NIF ground only",
                ini_path.display()
            ));
            return None;
        }
    };
    let config = map_data::parse_ini(&String::from_utf8_lossy(&bytes));
    if config.width < 2 || config.height < 2 || config.layers.is_empty() {
        fallbacks.push(format!(
            "INI {} has no usable terrain grid; NIF ground only",
            ini_path.display()
        ));
        return None;
    }
    let prefer: HashSet<String> = entry.prefer_client.iter().cloned().collect();
    let client_roots = [client.to_path_buf()];
    let htd_path = if config.height_file.is_empty() {
        None
    } else {
        resolve_client_path_roots(&client_roots, &config.height_file, &prefer)
    }
    .unwrap_or_else(|| shmd_path.with_extension("HTD"));
    let Some(heights) = map_data::load_htd(&htd_path) else {
        fallbacks.push(format!(
            "HTD {} unreadable; NIF ground only",
            htd_path.display()
        ));
        return None;
    };
    if heights.len() != config.width * config.height {
        fallbacks.push(format!(
            "HTD {} has {} samples, expected {}; NIF ground only",
            htd_path.display(),
            heights.len(),
            config.width * config.height
        ));
        return None;
    }
    Some((config, heights))
}

#[allow(clippy::too_many_arguments)]
fn spawn_map(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    loaded: &LoadedMap,
    config: &MapConfig,
) -> MapStats {
    let mut stats = MapStats {
        entry: loaded.entry.name.clone(),
        shmd: loaded.shmd_path.clone(),
        fallbacks: loaded.fallbacks.clone(),
        ..default()
    };
    let roots = vec![loaded.client.clone()];
    let prefer: HashSet<String> = loaded.entry.prefer_client.iter().cloned().collect();

    commands.insert_resource(ClearColor(Color::srgb(
        loaded.shmd.background[0],
        loaded.shmd.background[1],
        loaded.shmd.background[2],
    )));

    let terrain_center = loaded.terrain.as_ref().map(|(terrain, heights)| {
        let center = spawn_terrain(
            commands,
            meshes,
            materials,
            images,
            loaded,
            terrain,
            heights,
            &roots,
            &prefer,
            &mut stats,
        );
        center
    });
    let prop_center = scene_prop_center(&loaded.shmd.props);
    let target = terrain_center
        .or(prop_center)
        .unwrap_or_else(|| {
            stats
                .fallbacks
                .push("no terrain or props; camera target is the origin".to_string());
            Vec3::ZERO
        });
    let radius = map_radius(loaded.terrain.as_ref().map(|(config, _)| config), &loaded.shmd.props);
    let distance = loaded.entry.distance.unwrap_or_else(|| {
        let value = (radius * 2.0).max(1.0);
        stats.fallbacks.push(format!(
            "manifest distance missing; diagnostic distance {value:.0} ({})",
            FallbackReason::VisualSignoffOpen
        ));
        value
    });
    let ratio = DIAGNOSTIC_CAMERA_RATIO.value();
    let camera_offset = Vec3::new(0.0, distance * ratio, distance);
    let far = loaded.shmd.frustum.max(distance * 4.0);
    if loaded.shmd.frustum <= 0.0 {
        stats.fallbacks.push(format!(
            "SHMD frustum missing; far plane {far:.0} ({})",
            FallbackReason::VisualSignoffOpen
        ));
    }
    let sun_direction = Vec3::from_array(DIAGNOSTIC_SUN_DIRECTION.value()).normalize();
    let sun_color = DIAGNOSTIC_SUN_COLOR.value();
    let sun_position = target + sun_direction * distance.max(1.0);
    commands.insert_resource(bevy::light::DirectionalLightShadowMap { size: 2048 });
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(sun_color[0], sun_color[1], sun_color[2]),
            illuminance: DIAGNOSTIC_SUN_ILLUMINANCE.value(),
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_translation(sun_position).looking_at(target, Vec3::Y),
        MapRoot,
    ));
    stats.fallbacks.push(
        "sun: marked diagnostic fallback; authored DirectionLight lines are MAP-002".to_string(),
    );
    println!(
        "map: sun fallback direction={:?} color={:?} illuminance={:.0} (MAP-002)",
        DIAGNOSTIC_SUN_DIRECTION.value(),
        sun_color,
        DIAGNOSTIC_SUN_ILLUMINANCE.value()
    );
    let mut camera = commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            far,
            ..default()
        }),
        Transform::from_translation(target + camera_offset).looking_at(target, Vec3::Y),
        AmbientLight {
            color: Color::srgb(loaded.shmd.light[0], loaded.shmd.light[1], loaded.shmd.light[2]),
            ..default()
        },
        MapRoot,
    ));
    if loaded.shmd.fog_density > 0.0 {
        let density = (loaded.shmd.fog_density * FOG_DENSITY_SCALE.value()).max(1.0e-7);
        camera.insert(DistanceFog {
            color: Color::srgb(
                loaded.shmd.fog_color[0],
                loaded.shmd.fog_color[1],
                loaded.shmd.fog_color[2],
            ),
            falloff: FogFalloff::ExponentialSquared { density },
            ..default()
        });
    }
    let camera_id = camera.id();
    // Authored shader roles collected from every spawned instance below;
    // the shared preset (SHADER-008) attaches once they are known.
    let mut shader_roles: Vec<ShaderRole> = Vec::new();
    println!(
        "map: camera target=({:.0},{:.0},{:.0}) distance={distance:.0} ratio={ratio:.2} far={far:.0} fog_density={:.3} fog_color={:?} background={:?} light={:?}",
        target.x,
        target.y,
        target.z,
        loaded.shmd.fog_density,
        loaded.shmd.fog_color,
        loaded.shmd.background,
        loaded.shmd.light
    );

    let mut cache = HashMap::new();
    for (path, kind) in scene_objects(&loaded.shmd) {
        let water = kind == SceneKind::Water;
        let sky = kind == SceneKind::Sky;
        let transform = Transform::from_rotation(rot_z_up());
        spawn_nif_instance(
            commands,
            meshes,
            materials,
            images,
            animations,
            &mut cache,
            &roots,
            &prefer,
            path,
            transform,
            water,
            sky,
            sky.then_some(target),
            loaded.entry.sky_scale,
            &mut stats,
            &mut shader_roles,
        );
        match kind {
            SceneKind::Sky => stats.sky += 1,
            SceneKind::Water => stats.water += 1,
            SceneKind::Ground => stats.ground += 1,
        }
    }

    for placement in &loaded.shmd.props {
        let placement_transform = placement_transform(placement, &mut stats);
        let transform = Transform::from_rotation(rot_z_up()) * placement_transform;
        spawn_nif_instance(
            commands,
            meshes,
            materials,
            images,
            animations,
            &mut cache,
            &roots,
            &prefer,
            &placement.path,
            transform,
            false,
            false,
            None,
            loaded.entry.sky_scale,
            &mut stats,
            &mut shader_roles,
        );
        stats.props += 1;
    }

    // One shared preset for the map camera, fed by the authored roles the
    // spawned instances resolved through the shader dispatch (SHADER-008).
    let post = ScenePostProcess::from_env().with_authored_roles(&shader_roles);
    if post.trace {
        println!("{}", post.trace());
    }
    commands.entity(camera_id).insert(post);

    println!(
        "map: manifest {} client {} time={:?}",
        config.map,
        loaded.client.display(),
        config.time
    );
    stats
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SceneKind {
    Sky,
    Water,
    Ground,
}

fn scene_objects(shmd: &map_data::Shmd) -> Vec<(&str, SceneKind)> {
    let mut objects = Vec::new();
    objects.extend(shmd.sky.iter().map(|path| (path.as_str(), SceneKind::Sky)));
    objects.extend(shmd.water.iter().map(|path| (path.as_str(), SceneKind::Water)));
    objects.extend(shmd.ground.iter().map(|path| (path.as_str(), SceneKind::Ground)));
    objects
}

fn placement_transform(
    placement: &map_data::Placement,
    stats: &mut MapStats,
) -> Transform {
    let mut rotation = fiesta_runtime::frame::GbQuat::from_xyzw(
        placement.rotation[0],
        placement.rotation[1],
        placement.rotation[2],
        placement.rotation[3],
    )
    .to_bevy_authored();
    if !rotation.is_finite() || rotation.length_squared() < 1.0e-12 {
        stats
            .fallbacks
            .push(format!("prop {} has no usable rotation; identity", placement.path));
        rotation = Quat::IDENTITY;
    } else {
        rotation = rotation.normalize();
    }
    let scale = if placement.scale.is_finite() && placement.scale.abs() > 1.0e-8 {
        placement.scale
    } else {
        stats
            .fallbacks
            .push(format!("prop {} has no usable scale; 1.0", placement.path));
        1.0
    };
    Transform {
        translation: Vec3::from_array(placement.position),
        rotation,
        scale: Vec3::splat(scale),
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_terrain(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    loaded: &LoadedMap,
    terrain: &map_data::TerrainConfig,
    heights: &[f32],
    roots: &[PathBuf],
    prefer: &HashSet<String>,
    stats: &mut MapStats,
) -> Vec3 {
    let (positions, normals, uvs, indices) = map_data::build_terrain(terrain, heights);
    let vertex_count = positions.len();
    let triangle_count = indices.len() / 3;
    let uvs1 = uvs.clone();
    let mut mesh = fiesta_runtime::make_mesh(positions, normals, uvs, indices);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uvs1);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        vec![[1.0, 1.0, 1.0, 1.0]; vertex_count],
    );
    let texture = map_data::bake_terrain(
        terrain,
        &loaded.client,
        true,
        loaded.entry.terrain_rotate_180,
    )
    .map(|(data, width, height)| {
        println!("map: terrain texture baked {width}x{height}");
        Image::new(
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        )
    })
    .or_else(|| {
        terrain.layers.first().and_then(|layer| {
            let path = resolve_client_path_roots(roots, &layer.diffuse, prefer)?;
            stats
                .fallbacks
                .push(format!("terrain bake failed; first layer {}", path.display()));
            load_image(&path)
        })
    });
    if texture.is_none() {
        stats
            .fallbacks
            .push("terrain texture missing; untextured terrain".to_string());
    }
    let material = materials.add(MapMaterial {
        base: StandardMaterial {
            base_color_texture: texture.map(|image| images.add(image)),
            base_color: Color::WHITE,
            metallic: 0.0,
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            cull_mode: None,
            ..default()
        },
        extension: MapDetail::default(),
    });
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(material),
        Transform::from_rotation(rot_z_up()),
        MapRoot,
    ));
    stats.terrain = true;
    println!(
        "map: terrain {}x{} samples, {} triangles, {} layers",
        terrain.width,
        terrain.height,
        triangle_count,
        terrain.layers.len()
    );
    terrain_center(terrain, heights)
}

fn terrain_center(terrain: &map_data::TerrainConfig, heights: &[f32]) -> Vec3 {
    let width = terrain.width.saturating_sub(1) as f32 * terrain.block_width;
    let height = terrain.height.saturating_sub(1) as f32 * terrain.block_height;
    let center_index = (terrain.height / 2) * terrain.width + terrain.width / 2;
    let z = heights.get(center_index).copied().unwrap_or(0.0);
    rot_z_up() * Vec3::new(width * 0.5, height * 0.5, z)
}

fn scene_prop_center(props: &[map_data::Placement]) -> Option<Vec3> {
    if props.is_empty() {
        return None;
    }
    let sum: Vec3 = props
        .iter()
        .map(|placement| Vec3::from_array(placement.position))
        .sum();
    Some(rot_z_up() * (sum / props.len() as f32))
}

fn map_radius(terrain: Option<&map_data::TerrainConfig>, props: &[map_data::Placement]) -> f32 {
    let terrain_radius = terrain.map(|terrain| {
        let width = terrain.width.saturating_sub(1) as f32 * terrain.block_width;
        let height = terrain.height.saturating_sub(1) as f32 * terrain.block_height;
        width.max(height) * 0.5
    });
    let prop_radius = if props.is_empty() {
        None
    } else {
        let center: Vec3 = props
            .iter()
            .map(|placement| Vec3::from_array(placement.position))
            .sum::<Vec3>()
            / props.len() as f32;
        Some(
            props
                .iter()
                .map(|placement| Vec3::from_array(placement.position).distance(center))
                .fold(0.0f32, f32::max)
                .max(1.0),
        )
    };
    terrain_radius.or(prop_radius).unwrap_or(1.0).max(1.0)
}

#[allow(clippy::too_many_arguments)]
fn spawn_nif_instance(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    cache: &mut HashMap<String, CachedNif>,
    roots: &[PathBuf],
    prefer: &HashSet<String>,
    path: &str,
    transform: Transform,
    water: bool,
    sky: bool,
    sky_target: Option<Vec3>,
    sky_scale: Option<f32>,
    stats: &mut MapStats,
    shader_roles: &mut Vec<ShaderRole>,
) {
    let key = format!("{water}:{sky}:{path}");
    let cached = if let Some(cached) = cache.get(&key) {
        cached.clone()
    } else {
        let Some(nif_path) = resolve_client_path_roots(roots, path, prefer) else {
            stats.fallbacks.push(format!("missing map NIF {path}"));
            return;
        };
        let nif = match read_nif(&nif_path) {
            Ok(nif) => nif,
            Err(error) => {
                stats
                    .fallbacks
                    .push(format!("cannot parse {}: {error}", nif_path.display()));
                return;
            }
        };
        let plan = prepare_scene(&nif, &nif_path, roots, !sky, water, sky);
        stats.scene_skips.accumulate(&plan.counters);
        let built = apply_scene(plan, meshes, materials, images, animations);
        cache.insert(key, built.clone());
        stats.unique_nifs += 1;
        built
    };
    let (parts, animation, _) = cached;
    let placement_transform = if let Some(target) = sky_target {
        let (center, radius) = parts_bounds(&parts).unwrap_or((Vec3::ZERO, 1.0));
        let scale = sky_scale
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or_else(|| SKY_RADIUS.value() / radius.max(1.0));
        let rotation = rot_z_up();
        let offset = rotation * (center * scale);
        if sky_scale.is_none() {
            stats
                .fallbacks
                .push(format!("sky {path} uses the marked 90k dome radius"));
        }
        Transform {
            translation: target - offset,
            rotation,
            scale: Vec3::splat(scale),
        }
    } else {
        transform
    };
    let placement = placement_transform.to_matrix();
    let has_animation = animation.is_some();
    let mut rigid = Vec::new();
    let mut skinned = Vec::new();
    for part in parts {
        if let Some(role) = part.shader.role {
            if !shader_roles.contains(&role) {
                shader_roles.push(role);
            }
        }
        let animated_skin = if has_animation && part.skin.is_some() {
            meshes.get(&part.mesh).cloned()
        } else {
            None
        };
        let is_skinned = animated_skin.is_some();
        let mesh = animated_skin
            .map(|mesh| meshes.add(mesh))
            .unwrap_or_else(|| part.mesh.clone());
        let entity_transform = if part.skin.is_some() {
            placement_transform
        } else {
            placement_transform * transform_from_matrix(part.parent_world)
        };
        let entity = commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(part.material),
                entity_transform,
                if part.culled {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                },
                MapRoot,
            ))
            .id();
        if has_animation {
            if is_skinned {
                if let Some(skin) = part.skin {
                    skinned.push(SkinnedInstancePart {
                        mesh,
                        skin,
                        base_positions: part.base_positions,
                        base_normals: part.base_normals,
                    });
                }
            } else {
                rigid.push((entity, part.node));
            }
        }
    }
    if let Some(animation) = animation {
        animations.nodes.push(MapNodeInstance {
            path: path.to_owned(),
            placement,
            rigid,
            skinned,
            animation,
        });
        stats.node_instances += 1;
    }
}

fn parts_bounds(parts: &[fiesta_runtime::scene_build::CachedPart]) -> Option<(Vec3, f32)> {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    let mut found = false;
    for part in parts {
        for position in &part.base_positions {
            let world = part.parent_world.transform_point3(Vec3::from_array(*position));
            min = min.min(world);
            max = max.max(world);
            found = true;
        }
    }
    if !found {
        return None;
    }
    let center = (min + max) * 0.5;
    let radius = ((max - min).length() * 0.5).max(1.0);
    Some((center, radius))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiesta_map::Placement;

    fn placement(x: f32, y: f32, z: f32) -> Placement {
        Placement {
            path: "prop.nif".to_string(),
            position: [x, y, z],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: 1.0,
        }
    }

    #[test]
    fn manifest_lookup_is_case_insensitive() {
        let (manifest, warnings) = manifest::MapManifest::parse(
            "[rou]\nshmd = resmap/field/Rou/Rou.shmd\ndistance = 12000\n",
        );
        assert!(warnings.is_empty());
        assert!(manifest.get("rou").is_some());
        assert!(manifest.get("ROU").is_some());
    }

    #[test]
    fn terrain_center_uses_the_authored_extent_and_height() {
        let terrain = map_data::TerrainConfig {
            width: 3,
            height: 3,
            block_width: 50.0,
            block_height: 50.0,
            ..default()
        };
        let heights = vec![0.0, 0.0, 0.0, 0.0, 7.0, 0.0, 0.0, 0.0, 0.0];
        let center = terrain_center(&terrain, &heights);
        let expected = rot_z_up() * Vec3::new(50.0, 50.0, 7.0);
        assert!((center - expected).length() < 1.0e-5);
    }

    #[test]
    fn prop_center_uses_the_authored_positions() {
        let center = scene_prop_center(&[placement(0.0, 0.0, 0.0), placement(2.0, 4.0, 6.0)])
            .expect("prop center");
        let expected = rot_z_up() * Vec3::new(1.0, 2.0, 3.0);
        assert!((center - expected).length() < 1.0e-5);
    }

    #[test]
    fn empty_props_have_no_center() {
        assert!(scene_prop_center(&[]).is_none());
    }

    #[test]
    fn sky_radius_fallback_is_marked() {
        match SKY_RADIUS {
            ValueSource::Fallback { value, reason } => {
                assert!((value - 90_000.0).abs() < 1.0e-3);
                assert_eq!(reason, FallbackReason::VisualSignoffOpen);
            }
            _ => panic!("sky radius must be a marked fallback"),
        }
    }

    #[test]
    fn fog_scale_fallback_is_marked() {
        match FOG_DENSITY_SCALE {
            ValueSource::Fallback { value, reason } => {
                assert!((value - 6.0e-5).abs() < 1.0e-9);
                assert_eq!(reason, FallbackReason::NoAuthoredUnit);
            }
            _ => panic!("fog scale must be a marked fallback"),
        }
    }

    #[test]
    fn diagnostic_sun_fallbacks_are_marked() {
        match DIAGNOSTIC_SUN_DIRECTION {
            ValueSource::Fallback { value, reason } => {
                assert_eq!(value, [0.45, 0.85, 0.3]);
                assert_eq!(reason, FallbackReason::VisualSignoffOpen);
            }
            _ => panic!("sun direction must be a marked fallback"),
        }
        match DIAGNOSTIC_SUN_COLOR {
            ValueSource::Fallback { value, reason } => {
                assert_eq!(value, [1.0, 0.96, 0.88]);
                assert_eq!(reason, FallbackReason::VisualSignoffOpen);
            }
            _ => panic!("sun color must be a marked fallback"),
        }
        match DIAGNOSTIC_SUN_ILLUMINANCE {
            ValueSource::Fallback { value, reason } => {
                assert!((value - 6_000.0).abs() < 1.0e-3);
                assert_eq!(reason, FallbackReason::NoAuthoredUnit);
            }
            _ => panic!("sun illuminance must be a marked fallback"),
        }
    }
}
