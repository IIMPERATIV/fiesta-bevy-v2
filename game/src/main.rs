//! M2: skinned Fighter-m with KF animation.

mod animation;
mod ambience;
mod bgm;
mod fonts;
mod particles;
mod scene_actor;
mod skin;
mod ui;

use animation::{ActionInfo, AnimationController, KfmPlayback};
use fiesta_shn::values::{map_values, mob_values, MapValues, MobValues, ValuesError};
use fiesta_shn::{ShnEncoding, ShnRegistry};

use fiesta_map as map;
use fiesta_map::manifest;

use std::collections::{HashMap, HashSet};
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use bevy::camera::primitives::MeshAabb;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Camera, ClearColorConfig};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::{
    asset::{load_internal_asset, uuid_handle, RenderAssetUsages},
    camera_controller::free_camera::{FreeCamera, FreeCameraPlugin, FreeCameraState},
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    light::{CascadeShadowConfig, CascadeShadowConfigBuilder, NotShadowCaster},
    math::Affine2,
    mesh::{Indices, VertexAttributeValues},
    pbr::{
        DistanceFog, ExtendedMaterial, FogFalloff, MaterialExtension, MaterialExtensionKey,
        MaterialExtensionPipeline,
    },
    prelude::*,
    render::{
        mesh::MeshVertexBufferLayoutRef,
        render_resource::{
            AsBindGroup, Extent3d, PrimitiveTopology, RenderPipelineDescriptor, ShaderType,
            SpecializedMeshPipelineError, TextureDimension, TextureFormat,
        },
        view::screenshot::{save_to_disk, Screenshot},
    },
    shader::{Shader, ShaderRef},
    ui_widgets::{Activate, Button},
};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, Window};
use fiesta_nif::{AvObject, Block, BlockRef, BoundingVolume, GeometryData, Nif, TimeController, TriGeom};
use skin::{
    build_skeleton, build_skin_part, eval_kf, eval_kf_visibility, load_kf, skin_positions, Kf,
    Skeleton, SkinPart,
};

/// Material with the Fiesta detail-map slot, used by maps and by hair dye.
///
/// The base texture uses UV0. The detail texture uses its own UV set, usually
/// UV1 for maps and UV0 for hair, and is combined with the base colour before
/// Bevy applies vertex colours, alpha and lighting. Map details use the
/// 0.5-neutral form `offset 0.5, gain 1`; hair dye textures are 1x1 colours
/// centred on 0.5 and use `offset 0, gain 2` so a mid-grey dye leaves the base
/// unchanged (D0075).
type MapMaterial = ExtendedMaterial<StandardMaterial, MapDetail>;

const MAP_DETAIL_SHADER: Handle<Shader> =
    uuid_handle!("6f1d8a0e-2b7c-4c1e-9d3a-8b5f0c2e7a41");

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
struct MapDetail {
    #[texture(100)]
    #[sampler(101)]
    detail_texture: Option<Handle<Image>>,
    #[uniform(102)]
    params: MapDetailParams,
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
struct MapDetailParams {
    detail_strength: f32,
    detail_uv_set: u32,
    detail_offset: f32,
    detail_gain: f32,
}

#[derive(Resource, Default)]
struct MapAnimations {
    morphs: Vec<MapMorph>,
    uvs: Vec<MapUvAnimation>,
    alphas: Vec<MapAlphaAnimation>,
    nodes: Vec<MapNodeInstance>,
}

#[derive(Resource)]
struct MapDebug {
    label: String,
    lit: bool,
    sun: Vec3,
}

#[derive(Resource, Default)]
struct FreeflyState(bool);

#[derive(Component)]
struct SunLight;

#[derive(Component)]
struct SkyCamera;

struct MapMorph {
    mesh: Handle<Mesh>,
    base_positions: Vec<[f32; 3]>,
    targets: Vec<Vec<[f32; 3]>>,
    tracks: Vec<FloatTrack>,
}

struct MapUvAnimation {
    material: Handle<MapMaterial>,
    operation: u32,
    track: FloatTrack,
}

/// `NiAlphaController` drives a material's alpha over time.
struct MapAlphaAnimation {
    material: Handle<MapMaterial>,
    track: FloatTrack,
}

/// One spawned prop instance whose node hierarchy is animated.
struct MapNodeInstance {
    path: String,
    placement: Mat4,
    rigid: Vec<(Entity, usize)>,
    skinned: Vec<SkinnedInstancePart>,
    animation: Arc<NodeAnimation>,
}

struct SkinnedInstancePart {
    mesh: Handle<Mesh>,
    skin: SkinPart,
    base_positions: Vec<[f32; 3]>,
    base_normals: Vec<[f32; 3]>,
}

/// Node hierarchy and transform tracks for a single NIF.
struct NodeAnimation {
    parents: Vec<Option<usize>>,
    children: Vec<Vec<usize>>,
    locals: Vec<Mat4>,
    tracks: Vec<NodeTrack>,
}

/// One NiTransformController bound to a node.
struct NodeTrack {
    node: usize,
    base_translation: Vec3,
    base_rotation: Quat,
    base_scale: f32,
    translations: Vec<fiesta_nif::Vec3Key>,
    rotations: Vec<fiesta_nif::QuatKey>,
    euler_rotations: Vec<Vec<fiesta_nif::FloatKey>>,
    scales: Vec<fiesta_nif::FloatKey>,
    start_time: f32,
    stop_time: f32,
    frequency: f32,
    phase: f32,
    /// `NiTimeController.flags`: 0x2 reverse, 0x4 clamp, default loop.
    cycle_flags: u16,
}

struct NodeGraph {
    parents: Vec<Option<usize>>,
    children: Vec<Vec<usize>>,
    locals: Vec<Mat4>,
    nodes: Vec<bool>,
}

impl NodeTrack {
    fn sample(&self, time: f32) -> Mat4 {
        let t = cycle_controller_time(
            time,
            self.start_time,
            self.stop_time,
            self.frequency,
            self.phase,
            self.cycle_flags,
        );
        let translation = if self.translations.is_empty() {
            self.base_translation
        } else {
            skin::eval_vec3_keys(&self.translations, t)
        };
        let rotation = if !self.rotations.is_empty() {
            skin::eval_quat_keys(&self.rotations, t)
        } else if self.euler_rotations.len() >= 3 {
            let x = skin::eval_float_keys(&self.euler_rotations[0], t);
            let y = skin::eval_float_keys(&self.euler_rotations[1], t);
            let z = skin::eval_float_keys(&self.euler_rotations[2], t);
            Quat::from_euler(EulerRot::XYZ, x, y, z)
        } else {
            self.base_rotation
        };
        let scale = if self.scales.is_empty() {
            self.base_scale
        } else {
            skin::eval_float_keys(&self.scales, t)
        };
        Mat4::from_scale_rotation_translation(
            Vec3::splat(skin::sane_scale(scale)),
            rotation,
            translation,
        )
    }
}

impl NodeAnimation {
    fn worlds(&self, time: f32) -> Vec<Mat4> {
        let mut locals = self.locals.clone();
        for track in &self.tracks {
            locals[track.node] = track.sample(time);
        }

        let mut worlds = vec![Mat4::IDENTITY; locals.len()];
        for (index, parent) in self.parents.iter().enumerate() {
            if parent.is_none() && index < locals.len() {
                self.walk(index, Mat4::IDENTITY, &locals, &mut worlds);
            }
        }
        worlds
    }

    fn walk(&self, index: usize, parent: Mat4, locals: &[Mat4], worlds: &mut [Mat4]) {
        let Some(local) = locals.get(index) else {
            return;
        };
        let world = parent * *local;
        worlds[index] = world;
        for &child in self.children.get(index).map(Vec::as_slice).unwrap_or(&[]) {
            self.walk(child, world, locals, worlds);
        }
    }
}

#[derive(Clone, Debug, Default)]
struct FloatTrack {
    keys: Vec<(f32, f32)>,
    start_time: f32,
    stop_time: f32,
    frequency: f32,
    phase: f32,
    cycle_flags: u16,
}

impl FloatTrack {
    fn from_interpolator(
        nif: &Nif,
        interpolator: BlockRef,
        base: &TimeController,
    ) -> Option<Self> {
        let (keys, value) = match block_ref(nif, interpolator)? {
            Block::FloatInterpolator(interpolator) => {
                let keys = match block_ref(nif, interpolator.data) {
                    Some(Block::FloatData(data)) => {
                        data.keys.iter().map(|key| (key.time, key.value)).collect()
                    }
                    _ => Vec::new(),
                };
                (keys, interpolator.value)
            }
            _ => return None,
        };
        let keys = if keys.is_empty() {
            vec![(0.0, value)]
        } else {
            keys
        };
        Some(Self {
            keys,
            start_time: base.start_time,
            stop_time: base.stop_time,
            frequency: base.frequency,
            phase: base.phase,
            cycle_flags: base.flags,
        })
    }

    fn eval(&self, time: f32) -> f32 {
        if self.keys.is_empty() {
            return 0.0;
        }
        let t = cycle_controller_time(
            time,
            self.start_time,
            self.stop_time,
            self.frequency,
            self.phase,
            self.cycle_flags,
        );
        if t <= self.keys[0].0 {
            return self.keys[0].1;
        }
        for pair in self.keys.windows(2) {
            let (t0, v0) = pair[0];
            let (t1, v1) = pair[1];
            if t <= t1 {
                if (t1 - t0).abs() > 1e-6 {
                    return v0 + (v1 - v0) * ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
                }
                return v1;
            }
        }
        self.keys.last().map(|key| key.1).unwrap_or(0.0)
    }
}

impl MaterialExtension for MapDetail {
    fn fragment_shader() -> ShaderRef {
        MAP_DETAIL_SHADER.into()
    }

    /// `in.uv_b` only exists when the mesh layout carries UV1. Maps author
    /// detail on UV1; hair NIFs only ship UV0 and would fail shader
    /// validation on an unconditional `uv_b` access.
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if layout.0.contains(Mesh::ATTRIBUTE_UV_1) {
            if let Some(fragment) = descriptor.fragment.as_mut() {
                fragment.shader_defs.push("DETAIL_UV_B".into());
            }
        }
        Ok(())
    }
}

fn default_client_from_manifest() -> Option<PathBuf> {
    let path = manifest::find_manifest()?;
    let loaded = manifest::load(&path).ok()?;
    sorted_map_entries(&loaded)
        .into_iter()
        .find_map(|entry| entry.client.clone())
        .filter(|path| path.is_dir())
}

fn sorted_map_entries(map_manifest: &manifest::MapManifest) -> Vec<&manifest::MapEntry> {
    let mut entries: Vec<_> = map_manifest.entries().collect();
    entries.sort_by_key(|entry| entry.name.to_ascii_lowercase());
    entries
}

fn print_map_list(map_manifest: &manifest::MapManifest) {
    let entries = sorted_map_entries(map_manifest);
    println!("Available maps ({}):", entries.len());
    for (index, entry) in entries.iter().enumerate() {
        println!("{:>2}) {:<14} {}", index + 1, entry.name, entry.shmd);
    }
}

fn pick_map(force: bool) -> Option<PathBuf> {
    let path = manifest::find_manifest()?;
    let map_manifest = match manifest::load(&path) {
        Ok(map_manifest) => map_manifest,
        Err(error) => {
            eprintln!("{error}");
            return None;
        }
    };
    let entries = sorted_map_entries(&map_manifest);
    print_map_list(&map_manifest);
    if !force && !io::stdin().is_terminal() {
        eprintln!("no terminal input, defaulting to eld");
        return Some(PathBuf::from("eld"));
    }
    print!(
        "Select map [1-{}] or name (default eld): ",
        entries.len()
    );
    io::stdout().flush().ok();
    let mut input = String::new();
    io::stdin().read_line(&mut input).ok()?;
    let input = input.trim();
    if input.is_empty() {
        return Some(PathBuf::from("eld"));
    }
    if let Ok(index) = input.parse::<usize>() {
        if index >= 1 && index <= entries.len() {
            return Some(PathBuf::from(&entries[index - 1].name));
        }
    }
    if map_manifest.get(input).is_some() || Path::new(input).is_file() {
        return Some(PathBuf::from(input));
    }
    eprintln!("unknown map {input}, using eld");
    Some(PathBuf::from("eld"))
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|message| (*message).to_string())
            .or_else(|| {
                info.payload()
                    .downcast_ref::<String>()
                    .map(|message| message.clone())
            })
            .unwrap_or_else(|| "panic".to_string());
        let location = info
            .location()
            .map(|location| {
                format!(
                    "{}:{}:{}",
                    location.file(),
                    location.line(),
                    location.column()
                )
            })
            .unwrap_or_else(|| "unknown".to_string());
        let report = format!(
            "panic at {location}: {message}\n{}",
            std::backtrace::Backtrace::force_capture()
        );
        let _ = std::fs::write("crash.log", &report);
        eprintln!("{report}");
    }));
    let mut args = Args::parse();
    if args.menu && !args.client_explicit {
        if let Some(client) = default_client_from_manifest() {
            args.client = client;
        }
    }
    if args.list_maps {
        if let Some(path) = manifest::find_manifest() {
            match manifest::load(&path) {
                Ok(map_manifest) => {
                    print_map_list(&map_manifest);
                    return;
                }
                Err(error) => {
                    eprintln!("{error}");
                    std::process::exit(2);
                }
            }
        }
        eprintln!("no map manifest found");
        std::process::exit(2);
    }
    if !args.menu && (args.pick || (args.map.is_none() && !args.nif_explicit)) {
        if let Some(picked) = pick_map(args.pick) {
            args.map = Some(picked);
        }
    }
    apply_manifest(&mut args);
    let shn_data = ShnGameData::load(
        &args.client,
        args.shn_root.as_deref(),
        args.shn_encoding.unwrap_or_default(),
    );
    if let Some(class) = args.class.clone() {
        match shn_data.class_body(&args.client, &class) {
            Some(nif) => {
                println!("class: {class} -> {}", nif.display());
                args.nif = nif;
            }
            None => {
                eprintln!(
                    "class {class}: no set body in ChrBasicEquip under {}",
                    args.client.display()
                );
                std::process::exit(2);
            }
        }
    }
    if let Some(actor) = args.actor.clone() {
        match shn_data.actor_paths(&args.client, &actor) {
            Some((nif, kfm)) => {
                println!("actor: {actor} -> {}", nif.display());
                if let Some(kfm) = &kfm {
                    println!("actor: kfm {}", kfm.display());
                }
                args.nif = nif;
                if kfm.is_some() {
                    args.kfm = kfm;
                }
            }
            None => {
                eprintln!(
                    "actor {actor}: not found in MobViewInfo under {}",
                    args.client.display()
                );
                std::process::exit(2);
            }
        }
    }
    let mut preview_state = PreviewState::default();
    preview_state.browser = args.browser;
    preview_state.nif = args.nif.clone();
    if let Some(anim) = args.anim {
        preview_state.anim = anim;
        preview_state.anim_dirty = true;
    }
    if let Some(row) = args.face_row {
        preview_state.face_row = row;
    }
    if let Some(row) = args.hair_row {
        preview_state.hair_row = row;
    }
    if let Some(row) = args.hair_color_row {
        preview_state.hair_color = Some(row);
    }
    if let Some((class, male)) =
        class_sex_from_dir(args.nif.parent().unwrap_or_else(|| Path::new(".")))
    {
        preview_state.class = class;
        preview_state.male = male;
    }
    if args.map.is_some() {
        println!("controls: F freefly toggle, RMB grab, M grab toggle, WASD/QE, Shift run, scroll speed");
        if args.lit {
            println!("sun: arrow keys rotate, --sun x,y,z sets the direction");
        } else {
            println!("sun: pass --lit to enable the sun controls");
        }
    } else {
        println!("preview: RMB drag = orbit, wheel = zoom, H = head/body focus, R = reset, Esc = quit");
    }
    let screenshot = match (&args.screenshot, &args.map) {
        (Some(path), _) => path.to_string_lossy().to_string(),
        (None, Some(map)) => {
            let suffix = if args.camera_distance.is_some() {
                "_close"
            } else {
                ""
            };
            format!(
                "screenshots/m3/{}{suffix}.png",
                map.file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("map")
            )
        }
        (None, None) => format!(
            "screenshots/m2/{}.png",
            args.nif
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("scene")
        ),
    };
    let capture_requested = args.screenshot.is_some() || args.capture_frame.is_some();
    if capture_requested {
        if let Some(parent) = Path::new(&screenshot).parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
    }
    let map_mode = args.map.is_some();

    let free = args.free;
    let present_mode = if std::env::var_os("NO_VSYNC").is_some() {
        bevy::window::PresentMode::AutoNoVsync
    } else {
        bevy::window::PresentMode::AutoVsync
    };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(bevy::window::WindowPlugin {
        primary_window: Some(bevy::window::Window {
            present_mode,
            ..default()
        }),
        ..default()
    }))
    .add_plugins(MaterialPlugin::<MapMaterial>::default());
    if std::env::var_os("PERF_LOG").is_some() {
        app.add_plugins((
            bevy::diagnostic::FrameTimeDiagnosticsPlugin::default(),
            bevy::diagnostic::EntityCountDiagnosticsPlugin::default(),
            bevy::diagnostic::SystemInformationDiagnosticsPlugin,
            bevy::render::diagnostic::RenderDiagnosticsPlugin,
            bevy::diagnostic::LogDiagnosticsPlugin::default(),
        ));
    }
    load_internal_asset!(app, MAP_DETAIL_SHADER, "map_detail.wesl", Shader::from_wesl);
    if map_mode || free {
        app.add_plugins(FreeCameraPlugin);
    }
    app.insert_resource(FreeflyState(free));
    app.init_resource::<KfmPlayback>();
    app.init_resource::<ambience::MapAmbience>();
    app.init_resource::<bgm::MapBgm>();
    app.insert_resource(shn_data);
    app.insert_resource(preview_state);
    app.insert_resource(OrbitCamera {
        // Start from a slightly rotated angle so the default spawn is not
        // hidden behind a rock or tree. Right-drag still turns freely.
        yaw: std::f32::consts::PI,
        pitch: 0.55,
        distance: 1200.0,
    });
    app.insert_resource(ClearColor(Color::srgb(0.04, 0.05, 0.07)));

    let initial_mode = if args.menu {
        AppMode::Menu
    } else if map_mode {
        AppMode::Map
    } else {
        AppMode::Character
    };
    app.init_state::<AppMode>()
        .insert_state(initial_mode)
        .insert_resource(PendingSelection::default());

    // One app, all modes. State-scoped systems replace process relaunching.
    setup_menu_app(&mut app, &args, &screenshot);
    register_map_systems(&mut app);
    register_character_systems(&mut app);
    register_loading_systems(&mut app);

    app.insert_resource(SceneArgs {
        nif: args.nif,
        client: args.client,
        class: args.class,
        kf: args.kf,
        kfm: args.kfm,
        shn_spawn: args.shn_spawn,
        action: args.action,
        event_code: args.event_code,
        combo: args.combo,
        return_code: args.return_code,
        head: args.head,
        hair: args.hair,
        map: args.map,
        time: args.time,
        play: args.play,
        solid: args.solid,
        demo: args.demo,
        debug: args.debug,
        free,
        focus_head: args.focus_head,
        rig_set: args.rig_set,
        orbit_yaw: args.orbit_yaw,
        no_sky: args.no_sky,
        no_water: args.no_water,
        no_props: args.no_props,
        no_audio: args.no_audio,
        map_time: args.map_time,
        lit: args.lit,
        terrain_rotate_180: args.terrain_rotate_180,
        sky_scale: args.sky_scale,
        prefer_client: args.prefer_client,
        camera_distance: args.camera_distance,
        capture_frame: args.capture_frame,
        exit_frame: args.exit_frame,
        toggle_sex_frame: args.toggle_sex_frame,
        player_walk_frame: args.player_walk_frame,
        screenshot,
        fog_scale: args.fog_scale,
        shadows: args.shadows,
        sun: args.sun,
        target: args.target,
        eye: args.eye,
    });

    app.add_systems(Update, capture_and_exit).run();
}

fn prepare_map(pending: Res<PendingSelection>, mut args: ResMut<SceneArgs>) {
    let Some(name) = pending.map.as_deref() else {
        return;
    };
    args.map = Some(resolve_map_name(name, &args.client));
}

fn resolve_map_name(name: &str, fallback_client: &Path) -> PathBuf {
    let requested = PathBuf::from(name);
    if requested.is_file()
        || name.contains('/')
        || name.contains('\\')
        || name.to_ascii_lowercase().ends_with(".shmd")
    {
        return requested;
    }
    if let Some(manifest_path) = manifest::find_manifest() {
        if let Ok(loaded) = manifest::load(&manifest_path) {
            if let Some(entry) = loaded.get(name) {
                let client = entry
                    .client
                    .clone()
                    .map(|path| manifest::resolve_client_path(&path))
                    .unwrap_or_else(|| fallback_client.to_path_buf());
                if let Some(shmd) = manifest::resolve_shmd(&client, &entry.shmd) {
                    return shmd;
                }
            }
        }
    }
    requested
}

fn prepare_character(
    pending: Res<PendingSelection>,
    shn: Res<ShnGameData>,
    mut args: ResMut<SceneArgs>,
    mut state: ResMut<PreviewState>,
) {
    let class = pending
        .class
        .clone()
        .unwrap_or_else(|| "Fighter-m".to_string());
    if let Some(nif) = shn.class_body(&args.client, &class) {
        state.nif = nif.clone();
        args.nif = nif;
    }
    let class_dir = state
        .nif
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    if let Some((index, male)) = class_sex_from_dir(&class_dir) {
        state.class = index;
        state.male = male;
    }
    state.kfm = class_kfm(&class_dir);
    state.browser = true;
    state.rebuild = false;
    state.anim_dirty = false;
    args.kfm = state.kfm.clone();
}

fn register_map_systems(app: &mut App) {
    app.add_systems(
        OnEnter(AppMode::Map),
        (
            prepare_map,
            setup_map,
            ambience::enter_map_ambience,
            bgm::enter_map_bgm,
        )
            .chain(),
    )
        .add_systems(
            Update,
            (
                animate_map_objects,
                adjust_sun,
                toggle_freefly,
                sync_freefly,
                player_move,
                player_locomotion,
                animate,
                update_window_title,
                particles::update_particle_clouds,
                ambience::update_ambience,
                bgm::update_map_bgm,
            )
                .chain()
                .run_if(in_state(AppMode::Map)),
        )
        .add_systems(
            PostUpdate,
            (orbit_camera, sync_sky_camera)
                .chain()
                .run_if(in_state(AppMode::Map)),
        )
        .add_systems(
            OnExit(AppMode::Map),
            (
                ambience::exit_map_ambience,
                bgm::exit_map_bgm,
                despawn_scene,
            ),
        );
}

fn register_character_systems(app: &mut App) {
    app.add_systems(
        OnEnter(AppMode::Character),
        (prepare_character, setup, setup_preview_panel).chain(),
    )
    .add_systems(
        Update,
        (
            browser_input,
            toggle_sex_at_frame,
            apply_animation,
            rebuild_preview,
            animate,
        )
            .chain()
            .run_if(in_state(AppMode::Character)),
    )
    .add_systems(
        PostUpdate,
        (update_preview_title, update_preview_panel, orbit_preview_camera)
            .chain()
            .run_if(in_state(AppMode::Character)),
    )
    .add_systems(OnExit(AppMode::Character), despawn_scene);
}

fn register_loading_systems(app: &mut App) {
    app.add_systems(OnEnter(AppMode::Loading), enter_loading)
        .add_systems(OnExit(AppMode::Loading), exit_loading)
        .add_systems(
            Update,
            loading_advance.run_if(in_state(AppMode::Loading)),
        );
}

fn enter_loading(mut commands: Commands) {
    commands.spawn((Camera2d, LoadingScreen));
    commands
        .spawn((
            LoadingScreen,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.02, 0.03, 0.05)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("Loading..."),
                TextFont {
                    font_size: bevy::text::FontSize::Px(32.0),
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.91, 0.65)),
            ));
        });
}

fn exit_loading(mut commands: Commands, screens: Query<Entity, With<LoadingScreen>>) {
    for entity in &screens {
        commands.entity(entity).despawn();
    }
}

fn loading_advance(
    mut frame: Local<u32>,
    pending: Res<PendingSelection>,
    mut next: ResMut<NextState<AppMode>>,
) {
    *frame += 1;
    if *frame >= 3 {
        *frame = 0;
        next.set(pending.target);
    }
}

fn despawn_scene(
    mut commands: Commands,
    entities: Query<
        Entity,
        Or<(
            With<Mesh3d>,
            With<Camera3d>,
            With<Camera2d>,
            With<MenuRoot>,
            With<PreviewPanel>,
            With<DirectionalLight>,
            With<PointLight>,
            With<SunLight>,
            With<ui::UiOverlay>,
            With<scene_actor::SceneActorRoot>,
        )>,
    >,
) {
    for entity in &entities {
        commands.entity(entity).despawn();
    }
    commands.insert_resource(MapAnimations::default());
    commands.insert_resource(MenuScene::default());
    commands.insert_resource(KfmPlayback::default());
    commands.insert_resource(ui::UiPanels::default());
    commands.insert_resource(scene_actor::SceneActors::default());
}

struct Args {
    nif: PathBuf,
    nif_explicit: bool,
    client: PathBuf,
    client_explicit: bool,
    actor: Option<String>,
    class: Option<String>,
    browser: bool,
    menu: bool,
    menu_maps: bool,
    anim: Option<usize>,
    face_row: Option<usize>,
    hair_row: Option<usize>,
    hair_color_row: Option<usize>,
    shn_root: Option<PathBuf>,
    shn_encoding: Option<ShnEncoding>,
    shn_spawn: bool,
    action: Option<String>,
    kf: Option<PathBuf>,
    kfm: Option<PathBuf>,
    event_code: Option<i32>,
    combo: Vec<i32>,
    return_code: i32,
    head: Option<PathBuf>,
    hair: Option<PathBuf>,
    map: Option<PathBuf>,
    time: f32,
    play: bool,
    solid: bool,
    demo: bool,
    debug: bool,
    free: bool,
    focus_head: bool,
    rig_set: Option<PathBuf>,
    orbit_yaw: f32,
    no_sky: bool,
    no_water: bool,
    no_props: bool,
    no_audio: bool,
    map_time: Option<f32>,
    lit: bool,
    terrain_rotate_180: bool,
    sky_scale: Option<f32>,
    prefer_client: HashSet<String>,
    camera_distance: Option<f32>,
    capture_frame: Option<u32>,
    exit_frame: Option<u32>,
    toggle_sex_frame: Option<u32>,
    player_walk_frame: Option<u32>,
    screenshot: Option<PathBuf>,
    fog_scale: f32,
    shadows: bool,
    sun: Vec3,
    target: Option<Vec3>,
    eye: Option<Vec3>,
    list_maps: bool,
    pick: bool,
}

impl Args {
    fn parse() -> Self {
        let mut nif = None;
        let mut client = None;
        let mut actor = None;
        let mut class = None;
        let mut browser = false;
        // Double-clicking the exe (no arguments) opens the launcher.
        let mut menu = std::env::args().count() == 1;
        let mut menu_maps = false;
        let mut anim = None;
        let mut face_row = None;
        let mut hair_row = None;
        let mut hair_color_row = None;
        let mut shn_root = None;
        let mut shn_encoding = None;
        let mut shn_spawn = false;
        let mut action = None;
        let mut kf = None;
        let mut kfm = None;
        let mut event_code = None;
        let mut combo = Vec::new();
        let mut return_code = 101010i32;
        let mut head = None;
        let mut hair = None;
        let mut map = None;
        let mut time = 0.0;
        let mut play = false;
        let mut solid = false;
        let mut demo = false;
        let mut debug = false;
        let mut free = false;
        let mut focus_head = false;
        let mut rig_set = None;
        let mut orbit_yaw = 0.0;
        let mut no_sky = false;
        let mut no_water = false;
        let mut no_props = false;
        let mut no_audio = false;
        let mut map_time = None;
        let mut lit = false;
        let mut terrain_rotate_180 = false;
        let sky_scale = None;
        let mut camera_distance = None;
        let mut capture_frame = None;
        let mut exit_frame = None;
        let mut toggle_sex_frame = None;
        let mut player_walk_frame = None;
        let mut screenshot = None;
        let mut fog_scale = 1.0;
        let mut shadows = false;
        let mut sun = Vec3::new(0.45, 0.85, 0.3).normalize();
        let mut target = None;
        let mut eye = None;
        let mut list_maps = false;
        let mut pick = false;
        let mut args = std::env::args().skip(1);

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--nif" => nif = args.next().map(PathBuf::from),
                "--client" => client = args.next().map(PathBuf::from),
                "--actor" => actor = args.next(),
                "--class" => class = args.next(),
                "--browser" | "--interactive" => browser = true,
                "--menu" => menu = true,
                "--menu-maps" => menu_maps = true,
                "--anim" => anim = args.next().and_then(|v| v.parse().ok()),
                "--face-row" => face_row = args.next().and_then(|v| v.parse().ok()),
                "--hair-row" => hair_row = args.next().and_then(|v| v.parse().ok()),
                "--hair-color-row" => {
                    hair_color_row = args.next().and_then(|v| v.parse().ok())
                }
                "--shn-root" => shn_root = args.next().map(PathBuf::from),
                "--shn-encoding" => shn_encoding = args.next().and_then(|v| v.parse().ok()),
                "--shn-spawn" => shn_spawn = true,
                "--action" => action = args.next(),
                "--kf" => kf = args.next().map(PathBuf::from),
                "--kfm" => kfm = args.next().map(PathBuf::from),
                "--event-code" => event_code = args.next().and_then(|v| v.parse().ok()),
                "--combo" => combo = args
                    .next()
                    .map(|v| v.split(',').filter_map(|c| c.trim().parse().ok()).collect())
                    .unwrap_or_default(),
                "--return-code" => {
                    return_code = args.next().and_then(|v| v.parse().ok()).unwrap_or(return_code)
                }
                "--head" => head = args.next().map(PathBuf::from),
                "--hair" => hair = args.next().map(PathBuf::from),
                "--map" => map = args.next().map(PathBuf::from),
                "--time" => time = args.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
                "--play" => play = true,
                "--solid" => solid = true,
                "--demo" => demo = true,
                "--debug" => debug = true,
                "--free" => free = true,
                "--focus-head" => focus_head = true,
                "--rig-set" => rig_set = args.next().map(PathBuf::from),
                "--yaw" => {
                    orbit_yaw = args.next().and_then(|v| v.parse().ok()).unwrap_or(orbit_yaw);
                }
                "--no-sky" => no_sky = true,
                "--no-water" => no_water = true,
                "--no-props" => no_props = true,
                "--no-audio" => no_audio = true,
                "--map-time" => map_time = args.next().and_then(|v| v.parse().ok()),
                "--lit" => lit = true,
                "--terrain-rotate-180" => terrain_rotate_180 = true,
                "--distance" => {
                    camera_distance = args.next().and_then(|v| v.parse().ok());
                }
                "--capture-frame" => {
                    capture_frame = args.next().and_then(|v| v.parse().ok()).or(capture_frame);
                }
                "--exit-frame" => {
                    exit_frame = args.next().and_then(|v| v.parse().ok()).or(exit_frame);
                }
                "--toggle-sex-frame" => {
                    toggle_sex_frame = args.next().and_then(|v| v.parse().ok()).or(toggle_sex_frame);
                }
                "--player-walk-frame" => {
                    player_walk_frame = args.next().and_then(|v| v.parse().ok()).or(player_walk_frame);
                }
                "--screenshot" => screenshot = args.next().map(PathBuf::from),
                "--fog" => {
                    fog_scale = args.next().and_then(|v| v.parse().ok()).unwrap_or(fog_scale);
                }
                "--shadows" => shadows = true,
                "--list-maps" => list_maps = true,
                "--pick" => pick = true,
                "--target" => {
                    let Some(raw) = args.next() else {
                        eprintln!("--target expects x,y,z");
                        continue;
                    };
                    let values: Vec<f32> = raw
                        .split(',')
                        .filter_map(|part| part.trim().parse().ok())
                        .collect();
                    if values.len() == 3 {
                        target = Some(Vec3::new(values[0], values[1], values[2]));
                    } else {
                        eprintln!("--target expects x,y,z");
                    }
                }
                "--eye" => {
                    let Some(raw) = args.next() else {
                        eprintln!("--eye expects x,y,z");
                        continue;
                    };
                    let values: Vec<f32> = raw
                        .split(',')
                        .filter_map(|part| part.trim().parse().ok())
                        .collect();
                    if values.len() == 3 {
                        eye = Some(Vec3::new(values[0], values[1], values[2]));
                    } else {
                        eprintln!("--eye expects x,y,z");
                    }
                }
                "--sun" => {
                    let Some(raw) = args.next() else {
                        eprintln!("--sun expects x,y,z");
                        continue;
                    };
                    let values: Vec<f32> = raw
                        .split(',')
                        .filter_map(|part| part.trim().parse().ok())
                        .collect();
                    if values.len() == 3 {
                        let direction = Vec3::new(values[0], values[1], values[2]);
                        if direction.length_squared() > 1e-6 {
                            sun = direction.normalize();
                        }
                    } else {
                        eprintln!("--sun expects x,y,z");
                    }
                }
                other => eprintln!("ignoring argument {other}"),
            }
        }

        let nif_explicit = nif.is_some() || actor.is_some() || class.is_some();
        let nif = nif.unwrap_or_else(|| PathBuf::from("missing.nif"));
        let client_explicit = client.is_some();
        let client = client.unwrap_or_else(|| {
            nif.parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."))
        });
        let prefer_client = HashSet::from([
            "resmap/field/eld/sanctuary.nif".to_string(),
        ]);

        Self {
            nif,
            nif_explicit,
            client,
            client_explicit,
            actor,
            class,
            browser,
            menu,
            menu_maps,
            anim,
            face_row,
            hair_row,
            hair_color_row,
            shn_root,
            shn_encoding,
            shn_spawn,
            action,
            kf,
            head,
            hair,
            map,
            time,
            play,
            solid,
            demo,
            debug,
            free,
            focus_head,
            rig_set,
            orbit_yaw,
            no_sky,
            no_water,
            no_props,
            no_audio,
            map_time,
            lit,
            terrain_rotate_180,
            sky_scale,
            prefer_client,
            camera_distance,
            capture_frame,
            exit_frame,
            toggle_sex_frame,
            player_walk_frame,
            screenshot,
            fog_scale,
            shadows,
            sun,
            target,
            eye,
            list_maps,
            pick,
            kfm,
            event_code,
            combo,
            return_code,
        }
    }
}

fn apply_manifest(args: &mut Args) {
    let Some(map) = args.map.clone() else {
        return;
    };
    if map.is_file() {
        return;
    }

    let requested = map.to_string_lossy().to_string();
    let path_like = requested.contains('/')
        || requested.contains('\\')
        || requested.to_ascii_lowercase().ends_with(".shmd");

    let Some(manifest_path) = manifest::find_manifest() else {
        if path_like {
            panic!("map not found: {}", map.display());
        }
        panic!(
            "unknown map {requested:?}: {} not found (set MAP_MANIFEST)",
            manifest::DEFAULT_MANIFEST
        );
    };
    let manifest = match manifest::load(&manifest_path) {
        Ok(manifest) => manifest,
        Err(error) => panic!("{error}"),
    };
    let Some(entry) = manifest.get(&requested) else {
        if path_like {
            panic!("map not found: {}", map.display());
        }
        let mut names: Vec<&str> = manifest.entries().map(|entry| entry.name.as_str()).collect();
        names.sort_unstable();
        panic!(
            "unknown map {requested:?} in {}; known maps: {}",
            manifest_path.display(),
            names.join(", ")
        );
    };

    let client = entry
        .client
        .clone()
        .map(|path| manifest::resolve_client_path(&path))
        .unwrap_or_else(|| args.client.clone());
    let Some(shmd) = manifest::resolve_shmd(&client, &entry.shmd) else {
        panic!(
            "map [{}] points to missing SHMD {} (client {})",
            entry.name,
            entry.shmd,
            client.display()
        );
    };

    println!(
        "manifest [{}]: {} (client {})",
        entry.name,
        shmd.display(),
        client.display()
    );
    if let Some(minimap) = &entry.minimap {
        println!("manifest [{}]: minimap {minimap}", entry.name);
    }

    args.map = Some(shmd);
    if !args.client_explicit {
        args.client = client;
    }
    if args.camera_distance.is_none() {
        args.camera_distance = entry.distance;
    }
    if entry.terrain_rotate_180 {
        args.terrain_rotate_180 = true;
    }
    args.sky_scale = entry.sky_scale;
    args.prefer_client
        .extend(entry.prefer_client.iter().cloned());
}

#[derive(Resource)]
struct SceneArgs {
    nif: PathBuf,
    client: PathBuf,
    /// `--class` selector for the map actor. `None` defaults to `Fighter-m`
    /// (M4.4; runtime class switching is out of scope).
    class: Option<String>,
    kf: Option<PathBuf>,
    kfm: Option<PathBuf>,
    shn_spawn: bool,
    action: Option<String>,
    event_code: Option<i32>,
    combo: Vec<i32>,
    return_code: i32,
    head: Option<PathBuf>,
    hair: Option<PathBuf>,
    map: Option<PathBuf>,
    time: f32,
    play: bool,
    solid: bool,
    demo: bool,
    debug: bool,
    free: bool,
    focus_head: bool,
    rig_set: Option<PathBuf>,
    orbit_yaw: f32,
    no_sky: bool,
    no_water: bool,
    no_props: bool,
    no_audio: bool,
    map_time: Option<f32>,
    lit: bool,
    terrain_rotate_180: bool,
    sky_scale: Option<f32>,
    prefer_client: HashSet<String>,
    camera_distance: Option<f32>,
    capture_frame: Option<u32>,
    exit_frame: Option<u32>,
    toggle_sex_frame: Option<u32>,
    /// Test hook: from this frame on, `player_move` treats KeyW as pressed.
    /// Headless walk-pose and facing capture (M4.4).
    player_walk_frame: Option<u32>,
    screenshot: String,
    fog_scale: f32,
    shadows: bool,
    sun: Vec3,
    target: Option<Vec3>,
    eye: Option<Vec3>,
}

/// Basic class names in `ChrClass` order, proven by `ChrCreateEquip`.
const CLASS_NAMES: [&str; 6] = [
    "Fighter", "Archer", "Cleric", "Mage", "Joker", "Sentinel",
];

/// Basic class index used by `ChrBasicEquip`. `ChrCreateEquip` proves the
/// order by starting weapon, so this is a data mapping and not a preference.
fn class_index(name: &str) -> Option<usize> {
    match name.to_ascii_lowercase().as_str() {
        "fighter" => Some(0),
        "archer" => Some(1),
        "cleric" => Some(2),
        "mage" => Some(3),
        "joker" => Some(4),
        "sentinel" => Some(5),
        _ => None,
    }
}

/// `FaceInfo` column prefix per basic class, proven by the file names in the
/// class folders (`fighter-m-face000.dds` in `FT_F_Male`).
fn face_column_prefix(class: usize) -> &'static str {
    match class {
        0 => "F",
        1 => "A",
        2 => "C",
        3 => "M",
        4 => "J",
        _ => "S",
    }
}

fn class_sex_from_dir(path: &Path) -> Option<(usize, bool)> {
    let name = path.file_name()?.to_str()?;
    let (class, sex) = name.rsplit_once('-')?;
    let male = match sex {
        "m" => true,
        "f" => false,
        _ => return None,
    };
    Some((class_index(class)?, male))
}

/// Interactive character browser state. Every field resolves through SHN or
/// the set NIF: class via `ChrBasicEquip`, face via `FaceInfo`, hair via
/// `HairInfo`, animation via the class KFM.
#[derive(Resource)]
struct PreviewState {
    /// Resolved set NIF for the current class and sex.
    nif: PathBuf,
    class: usize,
    male: bool,
    face_row: usize,
    hair_row: usize,
    /// `HairColorInfo` row, or `None` for the detail texture the NIF ships
    /// (`25detail.tga`, the authored dark default).
    hair_color: Option<usize>,
    anim: usize,
    /// KFM of the current class folder, once the browser changes the class or
    /// sex. Without it the first `--kfm` would keep driving every later model.
    kfm: Option<PathBuf>,
    /// Keys are only active with `--browser`, so CLI previews stay fixed.
    browser: bool,
    rebuild: bool,
    anim_dirty: bool,
}

impl Default for PreviewState {
    fn default() -> Self {
        Self {
            nif: PathBuf::new(),
            class: 0,
            male: true,
            face_row: 0,
            hair_row: 0,
            hair_color: None,
            anim: 0,
            kfm: None,
            browser: false,
            rebuild: false,
            anim_dirty: false,
        }
    }
}

struct Part {
    /// Mesh entity, used to toggle authored visibility tracks.
    entity: Entity,
    /// Node name whose `NiVisController` state drives this part, e.g.
    /// `EyeShape` for the blink eyelid.
    visibility_node: Option<String>,
    /// Material handle for parts whose alpha is animated (`EyeShape`).
    material: Option<Handle<MapMaterial>>,
    mesh: Handle<Mesh>,
    base_positions: Vec<[f32; 3]>,
    base_normals: Vec<[f32; 3]>,
    skin: Option<SkinPart>,
    rigid: Option<Rigid>,
}

#[derive(Clone, Copy)]
struct Rigid {
    bone: usize,
    /// Authored link-node transform, local to the head bone. The world matrix
    /// is `worlds[bone] * link_local`, so attachments follow the animation
    /// instead of a guessed rotation and a calibrated lift.
    link_local: Mat4,
}

/// Authored SHN values, loaded once at startup. The registry stays lazy;
/// only the tables the client actually needs are read.
#[derive(Resource, Default)]
struct ShnGameData {
    registry: ShnRegistry,
    root: PathBuf,
    encoding: ShnEncoding,
    failures: Vec<String>,
}

const SHN_TABLES: &[&str] = &[
    "MobInfo",
    "MobViewInfo",
    "NPCViewInfo",
    "MapInfo",
    "ActionViewInfo",
    "ClassName",
    "ChrBasicEquip",
    "HairInfo",
    "HairColorInfo",
    "FaceInfo",
    "FontSet",
    "ItemInfo",
    "ItemViewInfo",
    "ActiveSkill",
    "TownPortal",
    "MapLinkPoint",
    "Riding",
];

impl ShnGameData {
    fn load(client: &Path, explicit: Option<&Path>, encoding: ShnEncoding) -> Self {
        let root = explicit.map(Path::to_path_buf).unwrap_or_else(|| {
            let candidate = client.join("ressystem");
            if candidate.is_dir() {
                candidate
            } else {
                client.to_path_buf()
            }
        });
        let mut registry = ShnRegistry::with_encoding(vec![root.clone()], encoding);
        let mut failures = Vec::new();
        for name in SHN_TABLES {
            let path = root.join(format!("{name}.shn"));
            if !path.is_file() {
                continue;
            }
            if let Err(err) = registry.load(&path) {
                failures.push(format!("{name}: {err}"));
            }
        }
        Self {
            registry,
            root,
            encoding,
            failures,
        }
    }

    /// Typed `MobInfo` row. Replaces the former untyped speed/size lookups.
    /// The unit of the speed and size numbers is `Unit::Open` (D0061).
    fn mob_values(&self, inx_name: &str) -> Result<MobValues, ValuesError> {
        let table = self
            .registry
            .table("MobInfo")
            .ok_or_else(|| ValuesError::MissingTable("MobInfo".to_string()))?;
        mob_values(table, inx_name)
    }

    /// Typed `MapInfo` row. Replaces the former untyped spawn/sight lookups.
    /// `RegenX/RegenY` is the proven map world point (D0061), `Sight` is open.
    fn map_values(&self, map: &str) -> Result<MapValues, ValuesError> {
        let table = self
            .registry
            .table("MapInfo")
            .ok_or_else(|| ValuesError::MissingTable("MapInfo".to_string()))?;
        map_values(table, map)
    }

    /// Resolve an actor name through `MobViewInfo`: `InxName` or `FileName`
    /// to the real NIF and KFM inside `client/reschar/<FileName>`.
    ///
    /// The model key is `FileName`, not the mob name: 2388 of 2878 rows
    /// differ, and some folders do not ship an eponymous NIF (`Phino` ->
    /// `Pino.nif`). The first NIF/KFM in the folder is the fallback.
    fn actor_paths(&self, client: &Path, selector: &str) -> Option<(PathBuf, Option<PathBuf>)> {
        let table = self.registry.table("MobViewInfo")?;
        let inx_i = table.column("InxName")?;
        let file_i = table.column("FileName")?;
        let row = table.rows.iter().find(|row| {
            shn_row_text(row, inx_i).eq_ignore_ascii_case(selector)
                || shn_row_text(row, file_i).eq_ignore_ascii_case(selector)
        })?;
        let file_name = shn_row_text(row, file_i);
        let folder = client.join("reschar").join(file_name);
        if !folder.is_dir() {
            return None;
        }
        let eponym = folder.join(format!("{file_name}.nif"));
        let nif = if eponym.is_file() {
            eponym
        } else {
            let mut nifs: Vec<PathBuf> = std::fs::read_dir(&folder)
                .ok()?
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .and_then(|ext| ext.to_str())
                        .map(|ext| ext.eq_ignore_ascii_case("nif"))
                        .unwrap_or(false)
                })
                .collect();
            nifs.sort();
            nifs.into_iter().next()?
        };
        let stem = nif.file_stem()?.to_str()?.to_string();
        let mut kfm_candidates = vec![
            folder.join(format!("{file_name}.kfm")),
            folder.join(format!("{stem}.kfm")),
        ];
        let kfm = if let Some(found) = kfm_candidates
            .drain(..)
            .find(|path| path.is_file())
        {
            Some(found)
        } else {
            let mut kfms: Vec<PathBuf> = std::fs::read_dir(&folder)
                .ok()?
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .and_then(|ext| ext.to_str())
                        .map(|ext| ext.eq_ignore_ascii_case("kfm"))
                        .unwrap_or(false)
                })
                .collect();
            kfms.sort();
            kfms.into_iter().next()
        };
        Some((nif, kfm))
    }

    /// Resolve a class folder (`Fighter-m`, `Mage-f`, ...) to the set body.
    ///
    /// `ChrBasicEquip` maps the basic class to `MSetNo`/`FSetNo` (200 for
    /// classes 0-3, 1 for 4-5). The class index itself comes from
    /// `ChrCreateEquip`'s starting weapon, which is unambiguous:
    /// 0 sword+shield (Fighter), 1 bow (Archer), 2 mace+shield (Cleric),
    /// 3 staff (Mage), 4 double sword (Joker), 5 master blade (Sentinel).
    /// This covers all six classes and both sexes, not just the fighter.
    fn class_body(&self, client: &Path, selector: &str) -> Option<PathBuf> {
        let (class, sex) = selector.rsplit_once('-')?;
        let male = match sex {
            "m" => true,
            "f" => false,
            _ => return None,
        };
        let class_index = match class.to_ascii_lowercase().as_str() {
            "fighter" => 0.0,
            "archer" => 1.0,
            "cleric" => 2.0,
            "mage" => 3.0,
            "joker" => 4.0,
            "sentinel" => 5.0,
            _ => return None,
        };
        let table = self.registry.table("ChrBasicEquip")?;
        let class_i = table.column("ChrClass")?;
        let set_i = table.column(if male { "MSetNo" } else { "FSetNo" })?;
        let row = table
            .rows
            .iter()
            .find(|row| shn_row_number(row, class_i) == Some(class_index))?;
        let set = shn_row_number(row, set_i)? as u32;
        let dir = client.join("reschar").join(selector);
        let body = dir.join(format!("set{set:03}.nif"));
        body.is_file().then_some(body)
    }

    /// Resolve a `FaceInfo` row to the face texture for a class folder.
    ///
    /// The set NIF carries a `1.tga` placeholder on the face plate. `FaceInfo`
    /// has one `FT_<class>_<sex>` column per basic class (F Fighter, C Cleric,
    /// A Archer, M Mage, J Joker, S Sentinel). The texture file is
    /// `<class>-<sex>-face<FT>.dds`. `row` is the `FaceInfo` index.
    fn face_texture(&self, class_dir: &Path, row: usize) -> Option<PathBuf> {
        let name = class_dir.file_name()?.to_str()?;
        let (class, male) = class_sex_from_dir(class_dir)?;
        let table = self.registry.table("FaceInfo")?;
        let ft_i = table.column(&format!(
            "FT_{}_{}",
            face_column_prefix(class),
            if male { "Male" } else { "Female" }
        ))?;
        let ft = shn_row_number(table.rows.get(row)?, ft_i)? as u32;
        let path = class_dir.join(format!("{}-face{ft:03}.dds", name.to_ascii_lowercase()));
        path.is_file().then_some(path)
    }

    /// `FaceInfo` `FM_<class>_<sex>` selects the face mesh: 0 is the set's
    /// `1.tga` plate, 1 is `Face001.nif`, 2 is `Face002.nif`. All 12 class
    /// folders ship both meshes, and the mesh is authored in `FaceLink` space
    /// like the hair parts (D0067).
    fn face_mesh(&self, class_dir: &Path, row: usize) -> Option<PathBuf> {
        let (class, male) = class_sex_from_dir(class_dir)?;
        let table = self.registry.table("FaceInfo")?;
        let fm_i = table.column(&format!(
            "FM_{}_{}",
            face_column_prefix(class),
            if male { "Male" } else { "Female" }
        ))?;
        let fm = shn_row_number(table.rows.get(row)?, fm_i)? as u32;
        if fm == 0 {
            return None;
        }
        let path = class_dir.join(format!("Face{fm:03}.nif"));
        path.is_file().then_some(path)
    }

    fn face_row_count(&self) -> usize {
        self.registry
            .table("FaceInfo")
            .map(|table| table.rows.len())
            .unwrap_or(0)
    }

    /// Indices of `HairInfo` rows that apply to this class and sex.
    fn hair_rows_for(&self, class_dir: &Path) -> Vec<usize> {
        let Some((class, male)) = class_sex_from_dir(class_dir) else {
            return Vec::new();
        };
        let column = match class {
            0 => "fighter",
            1 => "archer",
            2 => "cleric",
            3 => "mage",
            4 => "Joker",
            _ => "Sentinel",
        };
        let Some(table) = self.registry.table("HairInfo") else {
            return Vec::new();
        };
        let Some(column) = table.column(column) else {
            return Vec::new();
        };
        let want = if male { 1.0 } else { 2.0 };
        table
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| shn_row_number(row, column) == Some(want))
            .map(|(index, _)| index)
            .collect()
    }

    fn hair_selector(&self, row: usize) -> Option<String> {
        let table = self.registry.table("HairInfo")?;
        let index_i = table.column("IndexName")?;
        Some(shn_row_text(table.rows.get(row)?, index_i).to_string())
    }

    fn hair_row_label(&self, row: usize) -> String {
        let Some(table) = self.registry.table("HairInfo") else {
            return row.to_string();
        };
        let Some(index_i) = table.column("IndexName") else {
            return row.to_string();
        };
        let Some(name_i) = table.column("HairName") else {
            return row.to_string();
        };
        let Some(entry) = table.rows.get(row) else {
            return row.to_string();
        };
        format!(
            "{} ({})",
            shn_row_text(entry, index_i),
            shn_row_text(entry, name_i)
        )
    }

    fn hair_color_count(&self) -> usize {
        self.registry
            .table("HairColorInfo")
            .map(|table| table.rows.len())
            .unwrap_or(0)
    }

    /// `HairColorInfo` names a 1x1 dye texture per row (`01detail` ...
    /// `36detail`). The archive ships them in `reschar/HDetail` with `.tga`.
    fn hair_color_texture(&self, row: usize) -> Option<String> {
        let table = self.registry.table("HairColorInfo")?;
        let name_i = table.column("ColorTextureName")?;
        let name = shn_row_text(table.rows.get(row)?, name_i);
        if name.is_empty() || name == "-" {
            return None;
        }
        Some(format!("{name}.tga"))
    }

    fn hair_color_label(&self, row: usize) -> String {
        let Some(table) = self.registry.table("HairColorInfo") else {
            return row.to_string();
        };
        let Some(name_i) = table.column("Name") else {
            return row.to_string();
        };
        table
            .rows
            .get(row)
            .map(|entry| shn_row_text(entry, name_i).to_string())
            .unwrap_or_else(|| row.to_string())
    }

    fn face_row_label(&self, row: usize) -> String {
        let Some(table) = self.registry.table("FaceInfo") else {
            return row.to_string();
        };
        let Some(name_i) = table.column("FaceName") else {
            return row.to_string();
        };
        table
            .rows
            .get(row)
            .map(|entry| shn_row_text(entry, name_i).to_string())
            .unwrap_or_else(|| row.to_string())
    }

    /// Resolve a `HairInfo` selector (ID, `IndexName` or `HairName`) into
    /// concrete NIF paths inside a class folder, paired with the texture name
    /// from the same row.
    ///
    /// `HairInfo` has one column per class and gender value 1 = male,
    /// 2 = female. Model names use a `_S_` prefix that is not part of the
    /// file name; the `_S` / `_L` suffix is the gender variant, and a class
    /// folder only ships the variant for its own gender. Each model column has
    /// a matching texture column (`FrontTex`, `BottomTex`, ...). Those names
    /// are the authored link: three rows point at textures that are not in the
    /// archive under the NIF's name (`Hair020.dds`, `elf-f-hair.tga`) but do
    /// exist as the row texture (`_C_Hair000`).
    fn hair_paths(&self, class_dir: &Path, selector: &str) -> Vec<(PathBuf, String)> {
        let Some(table) = self.registry.table("HairInfo") else {
            return Vec::new();
        };
        let dir_name = class_dir
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        let (class_name, gender) = match dir_name.rsplit_once('-') {
            Some((class, "m")) => (class, 1.0),
            Some((class, "f")) => (class, 2.0),
            _ => return Vec::new(),
        };
        let class_column = match class_name {
            "Fighter" => "fighter",
            "Archer" => "archer",
            "Cleric" => "cleric",
            "Mage" => "mage",
            "Joker" => "Joker",
            "Sentinel" => "Sentinel",
            _ => return Vec::new(),
        };
        let (Some(class_i), Some(id_i), Some(index_i), Some(name_i)) = (
            table.column(class_column),
            table.column("ID"),
            table.column("IndexName"),
            table.column("HairName"),
        ) else {
            return Vec::new();
        };
        let selector_id = selector.parse::<f64>().ok();
        let Some(row) = table.rows.iter().find(|row| {
            if shn_row_number(row, class_i) != Some(gender) {
                return false;
            }
            shn_row_text(row, index_i).eq_ignore_ascii_case(selector)
                || shn_row_text(row, name_i).eq_ignore_ascii_case(selector)
                || selector_id.is_some_and(|id| shn_row_number(row, id_i) == Some(id))
        }) else {
            return Vec::new();
        };

        // `HairInfo` names are the real file names: most styles live in
        // `reschar/Common/M|F` with the `_S_` prefix intact, a few ship in the
        // class folder without it. Try the row name first, then the stripped
        // name, in both roots.
        let common = class_dir.parent().map(|parent| {
            parent
                .join("Common")
                .join(if gender == 1.0 { "M" } else { "F" })
        });
        let mut out = Vec::new();
        for (column, texture_column) in [
            ("acModelName_Front", "FrontTex"),
            ("acModelName_Bottom", "BottomTex"),
            ("acModelName_Top", "TopTex"),
            ("acModelName_Acc", "Acc1Tex"),
            ("acModelName_Acc2", "Acc2Tex"),
            ("acModelName_Acc3", "Acc3Tex"),
        ] {
            let Some(index) = table.column(column) else {
                continue;
            };
            let raw = shn_row_text(row, index);
            if raw.is_empty() || raw == "-" {
                continue;
            }
            let texture = table
                .column(texture_column)
                .map(|texture_index| shn_row_text(row, texture_index).to_string())
                .unwrap_or_default();
            let stripped = raw.strip_prefix("_S_").unwrap_or(raw);
            let mut candidates = Vec::new();
            for model in [raw, stripped] {
                candidates.push(class_dir.join(format!("{model}.nif")));
                if let Some(common) = &common {
                    candidates.push(common.join(format!("{model}.nif")));
                }
            }
            if let Some(path) = candidates.into_iter().find(|path| path.is_file()) {
                out.push((path, texture));
            }
        }
        out
    }

    /// Model names referenced by one `HairInfo` row. Some styles ship as
    /// `Common/M|F` NIFs, others are `#Hair...` nodes embedded in the set, so
    /// the same name has to be matched in both places.
    fn hair_styles(&self, row: usize) -> HashSet<String> {
        let mut out = HashSet::new();
        let Some(table) = self.registry.table("HairInfo") else {
            return out;
        };
        let Some(entry) = table.rows.get(row) else {
            return out;
        };
        for column in [
            "acModelName_Front",
            "acModelName_Bottom",
            "acModelName_Top",
            "acModelName_Acc",
            "acModelName_Acc2",
            "acModelName_Acc3",
        ] {
            let Some(index) = table.column(column) else {
                continue;
            };
            let raw = shn_row_text(entry, index);
            if raw.is_empty() || raw == "-" {
                continue;
            }
            for name in [
                raw,
                raw.strip_prefix("_S_").unwrap_or(raw),
                raw.strip_prefix("_C_").unwrap_or(raw),
            ] {
                out.insert(name.to_string());
            }
        }
        out
    }

    /// All `ActionViewInfo` rows keyed by lower-case `InxName`.
    fn actions(&self) -> HashMap<String, ActionInfo> {
        let mut out = HashMap::new();
        let Some(table) = self.registry.table("ActionViewInfo") else {
            return out;
        };
        let (Some(name_i), Some(event_i), Some(after_i), Some(link_i)) = (
            table.column("InxName"),
            table.column("nEventCode"),
            table.column("nAfterCode"),
            table.column("LinkActionIndex"),
        ) else {
            return out;
        };
        for row in &table.rows {
            let Some(name) = row.values.get(name_i).and_then(|value| value.as_str()) else {
                continue;
            };
            let number = |index: usize| {
                row.values
                    .get(index)
                    .and_then(|value| value.as_f64())
                    .unwrap_or(0.0) as i32
            };
            out.insert(
                name.to_ascii_lowercase(),
                ActionInfo {
                    event_code: number(event_i),
                    after_code: number(after_i),
                    link_index: number(link_i) as u16,
                },
            );
        }
        out
    }
}

fn shn_row_number(row: &fiesta_shn::ShnRow, index: usize) -> Option<f64> {
    row.values.get(index).and_then(|value| value.as_f64())
}

fn shn_row_text(row: &fiesta_shn::ShnRow, index: usize) -> &str {
    row.values
        .get(index)
        .and_then(|value| value.as_str())
        .unwrap_or("")
}

#[derive(Resource)]
struct Scene {
    parts: Vec<Part>,
    skeleton: Skeleton,
    kf: Option<Kf>,
    time: f32,
    /// Presentation clock for the authored blink pattern, independent of the
    /// current clip and its transitions.
    blink_clock: f32,
    /// Last applied `EyeShape` state, for the debug log.
    eye_visible: bool,
    debug: bool,
    play: bool,
    duration: f32,
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut images: ResMut<Assets<Image>>,
    args: Res<SceneArgs>,
    shn: Res<ShnGameData>,
    state: Res<PreviewState>,
) {
    build_preview(
        &mut commands,
        meshes.as_mut(),
        materials.as_mut(),
        images.as_mut(),
        &args,
        &shn,
        &state,
    );
}

fn rebuild_preview(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut images: ResMut<Assets<Image>>,
    args: Res<SceneArgs>,
    shn: Res<ShnGameData>,
    mut state: ResMut<PreviewState>,
    scene: Query<Entity, Or<(With<Mesh3d>, With<Camera3d>, With<DirectionalLight>, With<PointLight>)>>,
) {
    if !state.rebuild || !state.browser {
        return;
    }
    state.rebuild = false;
    for entity in &scene {
        commands.entity(entity).despawn();
    }
    build_preview(
        &mut commands,
        meshes.as_mut(),
        materials.as_mut(),
        images.as_mut(),
        &args,
        &shn,
        &state,
    );
}

fn build_preview(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    args: &SceneArgs,
    shn: &ShnGameData,
    state: &PreviewState,
) {
    if args.demo {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::default())),
            MeshMaterial3d(materials.add(MapMaterial {
                base: StandardMaterial {
                    base_color: Color::srgb(0.8, 0.7, 0.6),
                    ..default()
                },
                extension: default(),
            })),
            Transform::from_xyz(0.0, 0.5, 0.0),
        ));
        commands.spawn((
            PointLight {
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(4.0, 8.0, 4.0),
        ));
        commands.spawn((
            Camera3d::default(),
            Transform::from_xyz(-2.0, 2.5, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        return;
    }

    let nif_path = if state.nif.as_os_str().is_empty() {
        &args.nif
    } else {
        &state.nif
    };
    let data = std::fs::read(nif_path)
        .unwrap_or_else(|err| panic!("read {}: {err}", nif_path.display()));
    let nif = fiesta_nif::parse(&data)
        .unwrap_or_else(|err| panic!("parse {}: {err}", nif_path.display()));

    // Resolve the animation source. An explicit --kf wins; otherwise a --kfm
    // manifest picks a KF by Fiesta event code (M2.2). The manifest also names
    // the outfit NIF it was authored against, which may differ from --nif.
    let (kf_path, playback) = if let Some(kfm_path) = state.kfm.as_ref().or(args.kfm.as_ref()) {
        let data = std::fs::read(kfm_path)
            .unwrap_or_else(|err| panic!("read {}: {err}", kfm_path.display()));
        let kfm = fiesta_nif::parse_kfm(&data)
            .unwrap_or_else(|err| panic!("parse {}: {err}", kfm_path.display()));
        println!(
            "kfm: {} animations, nif={}, master={} (rendering {})",
            kfm.animations.len(),
            kfm.nif_file_name,
            kfm.master,
            nif_path.display()
        );
        let chosen = match args.event_code {
            Some(code) => kfm.by_event_code(code).unwrap_or_else(|| {
                panic!("event code {code} not found in {}", kfm_path.display())
            }),
            // The stand clip is authored per class: Fighter-m uses
            // `101010 NorStd_One`, Mage-f `101060 NorStd_TwoS`, Joker-m
            // `101000 Norstd`. Hardcoding 101010 breaks the other classes, so
            // pick the `NorStd` clip from the manifest itself. Emotion, jump
            // and act clips are excluded, they only contain "stand" by name.
            None => kfm
                .animations
                .iter()
                .find(|anim| {
                    anim.kf_file_name
                        .to_ascii_lowercase()
                        .contains("norstd")
                })
                .or_else(|| {
                    kfm.animations.iter().find(|anim| {
                        let name = anim.kf_file_name.to_ascii_lowercase();
                        !name.contains("emotion")
                            && !name.contains("jump")
                            && !name.contains("act")
                            && ["idle", "stand", "wait", "normal"]
                                .iter()
                                .any(|token| name.contains(token))
                    })
                })
                .or_else(|| kfm.animations.first())
                .unwrap_or_else(|| panic!("{} has no animations", kfm_path.display())),
        };
        println!("kfm: event {} -> {}", chosen.event_code, chosen.kf_file_name);
        if args.debug {
            for anim in &kfm.animations {
                println!("  kfm anim {} {}", anim.event_code, anim.kf_file_name);
            }
        }
        let start_code = chosen.event_code;
        let start_kf = chosen.kf_file_name.clone();
        let dir = kfm_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let actions = shn.actions();
        let mut controller = AnimationController::new(
            kfm,
            dir.clone(),
            start_code,
            &args.combo,
            args.return_code,
            actions.clone(),
        );
        if let (Some(name), Some(control)) = (args.action.as_ref(), controller.as_mut()) {
            if !control.play_action(name) {
                eprintln!("kfm: action {name} could not be played");
            }
        }
        if controller.is_some() {
            println!(
                "kfm: playback armed, {} combo stages, {} actions, return={}",
                args.combo.len(),
                actions.len(),
                args.return_code
            );
        }
        if args.debug {
            for (name, action) in &actions {
                if action.event_code != 0 || action.after_code != 0 {
                    println!(
                        "  kfm action {name}: event={} after={} link={}",
                        action.event_code, action.after_code, action.link_index
                    );
                }
            }
        }
        (Some(dir.join(&start_kf)), controller)
    } else {
        (args.kf.clone(), None)
    };

    let kf = kf_path.as_ref().and_then(|path| {
        let data = std::fs::read(path).ok()?;
        let kf = load_kf(&data);
        if kf.is_none() {
            eprintln!("failed to parse KF {}", path.display());
        }
        kf
    });

    let mut skeleton = build_skeleton(&nif);

    if let Some(kf) = &kf {
        let anim = eval_kf(kf, args.time);
        for (name, xform) in &anim {
            if let Some(&node) = skeleton.name_to_node.get(name) {
                skeleton.locals[node] = *xform;
            }
        }
        skeleton.compute_worlds();

        if args.debug {
            for name in ["Bip01 Neck", "Bip01 Head"] {
                if let Some(&node) = skeleton.name_to_node.get(name) {
                    let transform = Transform::from_matrix(skeleton.worlds[node]);
                    println!(
                        "{name} world rot={:?} trans={:?}",
                        transform.rotation, transform.translation
                    );
                }
            }
        }

        if args.debug {
            for name in [
                "Bip01 Pelvis",
                "Bip01 Spine",
                "Bip01 L Thigh",
                "Bip01 L Calf",
                "Bip01 R UpperArm",
                "Bip01 R ForeArm",
            ] {
                if let Some(&node) = skeleton.name_to_node.get(name) {
                    if let Some(info) = &skeleton.nodes[node] {
                        let bind = info.local;
                        let anim = anim.get(name).copied().unwrap_or(bind);
                        println!(
                            "bone {name}: bind t={:?} r={:?} s={:.3} | kf t={:?} r={:?} s={:.3}",
                            bind.translation,
                            bind.rotation,
                            bind.scale,
                            anim.translation,
                            anim.rotation,
                            anim.scale
                        );
                    }
                }
            }
        }

        println!(
            "kf: {:?} {} controlled blocks, time {:.2}",
            kf.sequence.name,
            kf.sequence.controlled_blocks.len(),
            args.time
        );
    }

    let has_skinned = nif.blocks.iter().any(|block| match block {
        Block::TriShape(geom) | Block::TriStrips(geom) => geom.skin >= 0,
        _ => false,
    });

    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    let mut parts = Vec::new();
    let mut triangles = 0usize;

    // NiBoneLODController selects one LOD group at runtime. The preview has no
    // distance logic, so draw only the controller's active group. Without
    // this, all three LOD copies of the character are drawn on top of each
    // other, which shows inner faces and doubled geometry (D0056).
    let active_lod_shapes: Option<HashSet<i32>> =
        nif.blocks.iter().find_map(|block| match block {
            Block::BoneLodController(controller) => {
                if args.debug {
                    let node_groups: Vec<Vec<String>> = controller
                        .node_groups
                        .iter()
                        .map(|group| {
                            group
                                .nodes
                                .iter()
                                .filter_map(|&node| match block_ref(&nif, node) {
                                    Some(Block::Node(n)) => Some(n.av.base.name.clone()),
                                    _ => None,
                                })
                                .collect()
                        })
                        .collect();
                    println!(
                        "LOD controller: active={} node_groups={node_groups:?} shapes={:?}",
                        controller.lod,
                        controller
                            .shape_groups
                            .iter()
                            .map(|group| group.infos.iter().map(|info| info.shape).collect::<Vec<_>>())
                            .collect::<Vec<_>>()
                    );
                }
                controller
                    .shape_groups
                    .get(controller.lod as usize)
                    .or_else(|| controller.shape_groups.first())
                    .map(|group| group.infos.iter().map(|info| info.shape).collect())
            }
            _ => None,
        });
    if let (Some(active), true) = (&active_lod_shapes, args.debug) {
        println!("LOD: rendering {} shapes from the active group", active.len());
    }

    // A class folder resolves one HairInfo style. Its names select which
    // embedded `#Hair...` nodes stay; the rest are skipped. Other previews
    // (mobs, maps) keep everything.
    let class_dir = nif_path.parent().unwrap_or_else(|| Path::new("."));
    let is_class = class_sex_from_dir(class_dir).is_some();
    let hair_styles = if is_class {
        let rows = shn.hair_rows_for(class_dir);
        rows.get(state.hair_row)
            .map(|&row| shn.hair_styles(row))
            .unwrap_or_default()
    } else {
        HashSet::new()
    };
    let hair_skip = if is_class {
        hair_skip_set(&nif, &hair_styles)
    } else {
        HashSet::new()
    };
    let hair_keep = if is_class {
        hair_keep_shapes(&nif, &hair_styles)
    } else {
        HashSet::new()
    };
    // `FaceInfo` `FM` decides between the set's 2D face plate (FM=0) and the
    // authored `Face001/002.nif` meshes. The plate is the set shape that
    // samples the `1.tga` placeholder, so it is hidden when a mesh is used.
    let face_mesh = if is_class {
        shn.face_mesh(class_dir, state.face_row)
    } else {
        None
    };
    if args.debug {
        println!(
            "hair color row: {:?} ({:?})",
            state.hair_color,
            state
                .hair_color
                .and_then(|row| shn.hair_color_texture(row))
        );
    }
    if args.debug {
        println!("hair styles: {hair_styles:?}");
        println!("hair keep shapes: {hair_keep:?}");
        println!("hair skip nodes: {}", hair_skip.len());
    }

    for (index, block) in nif.blocks.iter().enumerate() {
        let (geom, geometry, triangles_ref, strips_ref) = match block {
            Block::TriShape(geom) => {
                let Some(Block::TriShapeData(data)) = block_ref(&nif, geom.data) else {
                    continue;
                };
                (geom, &data.geom, Some(data.triangles.as_slice()), None)
            }
            Block::TriStrips(geom) => {
                let Some(Block::TriStripsData(data)) = block_ref(&nif, geom.data) else {
                    continue;
                };
                (
                    geom,
                    &data.geom,
                    None,
                    Some((data.strip_lengths.as_slice(), data.points.as_slice())),
                )
            }
            _ => continue,
        };

        if hair_skip.contains(&index) {
            continue;
        }
        if face_mesh.is_some() && is_face_plate(&nif, geom) {
            continue;
        }
        if let Some(active) = &active_lod_shapes {
            if !active.contains(&(index as i32))
                && !hair_keep.contains(&(index as i32))
            {
                continue;
            }
        }

        if has_skinned && geom.skin < 0 && !hair_keep.contains(&(index as i32)) {
            continue;
        }

        let mut builder = MeshBuilder::default();
        // The stored NiSkinData bone transforms already carry the
        // geometry-to-root constant. Baking geom.av into skinned vertices on
        // top would apply it twice, so skinned parts keep raw vertices (D0039).
        let apply_transform = geom.skin < 0;
        let base = builder.add_geometry(geometry, &geom.av, apply_transform);
        if let Some(tris) = triangles_ref {
            builder.add_triangles(base, tris);
        } else if let Some((lengths, points)) = strips_ref {
            builder.add_strips(base, lengths, points);
        }

        triangles += builder.indices.len() / 3;

        let MeshBuilder {
            positions: base_positions,
            normals: base_normals,
            uvs,
            uvs1: _,
            indices,
        } = builder;

        let skin = if geom.skin >= 0 {
            build_skin_part(&nif, geom, base_positions.len())
        } else {
            None
        };

        if args.debug {
            if let Some(skin) = &skin {
                let bad = |matrix: &Mat4| {
                    matrix
                        .to_cols_array()
                        .iter()
                        .any(|value| !value.is_finite())
                };
                let bad_bind = skin.inverse_bind.iter().any(bad);
                let bad_world = skin
                    .bones
                    .iter()
                    .any(|&bone| skeleton.worlds.get(bone).is_none_or(bad));
                println!(
                    "part {}: skin bones={} bad_bind={bad_bind} bad_world={bad_world}",
                    parts.len(),
                    skin.bones.len()
                );
            }
        }

        let (positions, normals) = if let Some(skin) = &skin {
            skin_positions(
                skin,
                &skeleton.worlds,
                &base_positions,
                &base_normals,
            )
        } else {
            (base_positions.clone(), base_normals.clone())
        };

        if positions.is_empty() {
            continue;
        }
        // Frame the camera on the positions that are actually rendered, not
        // on the unskinned bind bounds.
        let (part_min, part_max) = position_bounds(&positions);
        min = min.min(part_min);
        max = max.max(part_max);

        if args.debug {
            println!(
                "part {}: skinned bounds {part_min:?} .. {part_max:?}",
                parts.len()
            );
        }

        let mesh = make_mesh(positions, normals, uvs, indices);

        let material = if args.solid {
            materials.add(MapMaterial {
                base: StandardMaterial {
                    base_color: Color::srgb(0.75, 0.25, 0.25),
                    unlit: true,
                    cull_mode: Some(bevy::render::render_resource::Face::Back),
                    ..default()
                },
                extension: default(),
            })
        } else {
            let roots = [args.client.clone()];
            let class_dir = nif_path.parent().unwrap_or_else(|| Path::new("."));
            let texture = find_texture(&nif, geom).and_then(|tex| {
                // The set NIF uses a 1x1 `1.tga` placeholder on the face
                // plate, embedded or external. FaceInfo carries the real
                // per-class texture.
                let placeholder = match &tex {
                    TextureRef::External { name, .. } | TextureRef::Internal { name, .. } => {
                        name.eq_ignore_ascii_case("1.tga")
                    }
                };
                if placeholder {
                    if let Some(face) = shn.face_texture(class_dir, state.face_row) {
                        if args.debug {
                            println!("face texture: {}", face.display());
                        }
                        return load_image(&face);
                    }
                }
                load_texture(&nif, nif_path, &roots, &tex)
            });
            // Hair shapes embedded in the set carry the same 1x1 detail slot
            // as the separate hair NIFs, so the selected dye applies to both.
            let detail = if is_hair_texture(&nif, geom) {
                hair_detail_image(
                    &nif,
                    geom,
                    nif_path,
                    &roots,
                    shn,
                    state.hair_color,
                )
            } else {
                None
            };

            materials.add(detail_material(
                StandardMaterial {
                    base_color_texture: texture.map(|image| images.add(image)),
                    base_color: Color::WHITE,
                    unlit: true,
                    alpha_mode: alpha_mode_for(&nif, geom),
                    // Outfit and hair surfaces are open sheets; backface culling
                    // made them vanish from behind. Alpha Mask still hides the
                    // inner faces (D0057).
                    cull_mode: None,
                    ..default()
                },
                detail,
                images,
                true,
            ))
        };

        let mesh_handle = meshes.add(mesh);
        let entity = commands
            .spawn((
                Mesh3d(mesh_handle.clone()),
                MeshMaterial3d(material),
                Transform::from_rotation(rot_z_up()),
            ))
            .id();

        parts.push(Part {
            entity,
            visibility_node: None,
            material: None,
            mesh: mesh_handle,
            base_positions,
            base_normals,
            skin,
            rigid: None,
        });
    }

    if parts.is_empty() {
        panic!("no renderable geometry in {}", nif_path.display());
    }

    // Attachments bind to the authored link nodes in the class set NIF.
    // Fighter-m.nif carries no links; set200.nif, the base body the KFM points
    // at, has FaceLink / HairLink / HatAcc / Eye / Mouth as children of
    // Bip01 Head. Every hair and face model is authored in that link's local
    // space, so head_world * link_local is the whole binding.
    let rig_set = args.rig_set.clone().unwrap_or_else(|| {
        let dir = nif_path.parent().unwrap_or_else(|| Path::new("."));
        ["set200.nif", "set001.nif"]
            .iter()
            .map(|name| dir.join(name))
            .find(|path| path.is_file())
            .unwrap_or_else(|| dir.join("set200.nif"))
    });
    let rig_nif = std::fs::read(&rig_set)
        .ok()
        .and_then(|data| fiesta_nif::parse(&data).ok());
    if rig_nif.is_none() {
        eprintln!("rig set {} could not be parsed", rig_set.display());
    }
    let link_locals = rig_nif
        .as_ref()
        .map(attachment_link_locals)
        .unwrap_or_default();
    if args.debug {
        let mut names: Vec<_> = link_locals.keys().collect();
        names.sort();
        println!("rig set: {} links: {names:?}", rig_set.display());
    }

    // An explicit file path wins. A non-file --hair value is a HairInfo
    // selector (ID, IndexName or HairName) and expands into the parts that
    // exist in the class folder.
    let mut attachments: Vec<(PathBuf, &'static str, Option<String>)> = Vec::new();
    if let Some(head) = args.head.as_ref() {
        attachments.push((head.clone(), "FaceLink", None));
    }
    if class_sex_from_dir(nif_path.parent().unwrap_or_else(|| Path::new("."))).is_some() {
        let class_dir = nif_path.parent().unwrap_or_else(|| Path::new("."));
        let rows = shn.hair_rows_for(class_dir);
        if let Some(&row) = rows.get(state.hair_row) {
            if let Some(selector) = shn.hair_selector(row) {
                let resolved = shn.hair_paths(class_dir, &selector);
                if args.debug {
                    println!(
                        "hair row {row}: {} -> {} parts",
                        shn.hair_row_label(row),
                        resolved.len()
                    );
                }
                attachments.extend(
                    resolved
                        .into_iter()
                        .map(|(path, tex)| (path, "HairLink", Some(tex))),
                );
            }
        }
    } else if let Some(hair) = args.hair.as_ref() {
        if hair.is_file() {
            attachments.push((hair.clone(), "HairLink", None));
        } else {
            let selector = hair.to_string_lossy();
            let class_dir = nif_path.parent().unwrap_or_else(|| Path::new("."));
            let resolved = shn.hair_paths(class_dir, &selector);
            if resolved.is_empty() {
                eprintln!(
                    "hair {selector}: no parts in HairInfo for {}",
                    class_dir.display()
                );
            } else if args.debug {
                for (path, _) in &resolved {
                    println!("hair: {}", path.display());
                }
            }
            attachments.extend(
                resolved
                    .into_iter()
                    .map(|(path, tex)| (path, "HairLink", Some(tex))),
            );
        }
    }

    // `FaceInfo` `FM` 1/2 selects `Face001/002.nif`. The mesh replaces the
    // set's plate and takes the row's `FT` texture, the same authored link the
    // plate uses today.
    if let Some(mesh) = &face_mesh {
        let texture = shn
            .face_texture(class_dir, state.face_row)
            .and_then(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            });
        if args.debug {
            println!(
                "face row {}: FM mesh {} texture {:?}",
                state.face_row,
                mesh.display(),
                texture
            );
        }
        attachments.push((mesh.clone(), "FaceLink", texture));
    }

    if let Some(&head_node) = skeleton.name_to_node.get("Bip01 Head") {
        for (path, link_name, shn_texture) in &attachments {
            let Some(&link_local) = link_locals.get(*link_name) else {
                eprintln!(
                    "attachment {}: no {link_name} in {}",
                    path.display(),
                    rig_set.display()
                );
                continue;
            };
            let Ok(data) = std::fs::read(path) else {
                eprintln!("read attachment {} failed", path.display());
                continue;
            };
            let Ok(attachment) = fiesta_nif::parse(&data) else {
                eprintln!("parse attachment {} failed", path.display());
                continue;
            };

            add_attachment(
                commands,
                meshes,
                materials,
                images,
                &attachment,
                path,
                &args.client,
                head_node,
                &skeleton,
                link_name,
                link_local,
                rig_nif.as_ref(),
                args.solid,
                args.debug,
                shn_texture.as_deref(),
                shn,
                state.hair_color,
                &mut parts,
            );
        }
    }

    let center_nif = (min + max) * 0.5;
    let center = rot_z_up() * center_nif;
    let extent = (max - min).length().max(1.0);
    let distance = extent * 1.6;

    let head_center = skeleton
        .name_to_node
        .get("Bip01 Head")
        .map(|&node| {
            let world = skeleton.worlds[node];
            rot_z_up() * Vec3::new(world.w_axis.x, world.w_axis.y, world.w_axis.z)
        })
        .unwrap_or(center);

    let (camera_target, camera_distance) = if args.focus_head {
        (head_center, 18.0)
    } else {
        (center, distance)
    };

    let mut camera = commands.spawn((
        Camera3d::default(),
        Transform::from_translation(
            camera_target + Vec3::new(0.0, camera_distance * 0.5, camera_distance),
        )
        .looking_at(camera_target, Vec3::Y),
    ));

    if args.free {
        camera.insert(FreeCamera {
            sensitivity: 0.2,
            friction: 25.0,
            walk_speed: 100.0,
            run_speed: 400.0,
            ..default()
        });
    }

    // sqrt(1.25) keeps the first orbit frame identical to the spawned camera
    // offset (0, 0.5*d, d), so enabling the system does not jump the view.
    let home_distance = camera_distance * 1.118_034;
    commands.insert_resource(PreviewOrbit {
        body_center: center,
        head_center,
        focus_head: args.focus_head,
        distance: home_distance,
        home_distance,
        yaw: args.orbit_yaw,
        home_yaw: args.orbit_yaw,
        pitch: 0.5_f32.atan2(1.0),
    });

    commands.spawn((
        PointLight {
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(center + Vec3::new(0.0, extent, extent)),
    ));

    let duration = kf
        .as_ref()
        .map(|kf| (kf.sequence.stop_time - kf.sequence.start_time).max(0.01))
        .unwrap_or(2.0);

    let part_count = parts.len();

    commands.insert_resource(Scene {
        parts,
        skeleton,
        kf,
        time: args.time,
        blink_clock: 0.0,
        eye_visible: false,
        debug: args.debug,
        // The browser must play the KFM even without --play, otherwise the
        // controller never advances and every clip looks like a still pose.
        play: args.play || state.browser,
        duration,
    });
    commands.insert_resource(KfmPlayback {
        controller: playback,
        logged: 0,
    });

    println!(
        "loaded {} blocks, {part_count} parts, {triangles} triangles, skinned={has_skinned}",
        nif.blocks.len()
    );
    println!("center: {center:?} extent: {extent:.2}");
}

fn setup_map(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut std_materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    args: Res<SceneArgs>,
    shn: Res<ShnGameData>,
) {
    let map_path = args.map.as_ref().expect("map path");
    let map_bytes = std::fs::read(map_path)
        .unwrap_or_else(|err| panic!("read map {}: {err}", map_path.display()));
    let shmd = map::parse_shmd(&String::from_utf8_lossy(&map_bytes));

    let mut roots = Vec::new();
    if let Some(local) = client_root_for_map(map_path) {
        println!("local client root: {}", local.display());
        roots.push(local);
    }
    roots.push(args.client.clone());
    let mut animations = MapAnimations::default();

    commands.insert_resource(ClearColor(Color::srgb(
        shmd.background[0],
        shmd.background[1],
        shmd.background[2],
    )));

    if args.lit {
        let light = Color::srgb(shmd.light[0], shmd.light[1], shmd.light[2]);
        commands.insert_resource(GlobalAmbientLight {
            color: light,
            brightness: 160.0,
            ..default()
        });
        let sun_direction = args.sun;
        let shadow_range =
            (args.camera_distance.unwrap_or(10_000.0) * 3.0).clamp(5_000.0, 60_000.0);
        let cascade = args.shadows.then(|| {
            let config: CascadeShadowConfig = CascadeShadowConfigBuilder {
                num_cascades: 4,
                minimum_distance: 50.0,
                maximum_distance: shadow_range,
                first_cascade_far_bound: (shadow_range * 0.1).max(500.0),
                ..default()
            }
            .into();
            config
        });
        let mut sun = commands.spawn((
            DirectionalLight {
                color: Color::srgb(1.0, 0.96, 0.88),
                illuminance: 6_000.0,
                shadow_maps_enabled: cascade.is_some(),
                ..default()
            },
            SunLight,
            Transform::from_translation(sun_direction * 10_000.0)
                .looking_at(Vec3::ZERO, Vec3::Y),
        ));
        if let Some(cascade) = cascade {
            sun.insert(cascade);
        }
        println!(
            "lit: ambient={:?} sun=({:.2},{:.2},{:.2}) shadows={} shadow_range={:.0} fog_density={:.3} fog_color={:?}",
            shmd.light,
            sun_direction.x,
            sun_direction.y,
            sun_direction.z,
            args.shadows,
            shadow_range,
            shmd.fog_density,
            shmd.fog_color
        );
    }
    commands.insert_resource(MapDebug {
        label: map_path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("map")
            .to_string(),
        lit: args.lit,
        sun: args.sun,
    });

    let ini_path = map_path.with_extension("ini");
    let mut terrain = false;
    let mut terrain_center = rot_z_up() * Vec3::new(23775.0, 11900.0, 500.0);
    let mut terrain_sampler = None;
    let mut terrain_shbd: Option<map::Shbd> = None;
    let mut walkable = map::WalkableGround::default();

    if let Ok(ini_bytes) = std::fs::read(&ini_path) {
        let config = map::parse_ini(&String::from_utf8_lossy(&ini_bytes));
        // One grid cell per heightmap cell is enough: precision comes from
        // the triangle interpolation, not from the grid resolution.
        walkable = map::WalkableGround::new(config.block_width);
        terrain_center = rot_z_up()
            * Vec3::new(
                (config.width.saturating_sub(1)) as f32 * config.block_width * 0.5,
                (config.height.saturating_sub(1)) as f32 * config.block_height * 0.5,
                500.0,
            );
        let htd_path = resolve_client_path_roots(&roots, &config.height_file, &args.prefer_client)
            .unwrap_or_else(|| map_path.with_extension("HTD"));

        if let Some(heights) = map::load_htd(&htd_path) {
            if heights.len() == config.width * config.height
                && config.width > 1
                && config.height > 1
            {
                let (positions, normals, uvs, indices) = map::build_terrain(&config, &heights);
                terrain_sampler = Some(TerrainSampler {
                    width: config.width,
                    height: config.height,
                    block_width: config.block_width,
                    block_height: config.block_height,
                    heights: heights.clone(),
                });
                let shbd_path = map_path.with_extension("shbd");
                terrain_shbd = map::load_shbd(&shbd_path);
                if let Some(shbd) = &terrain_shbd {
                    println!(
                        "collision: {}x{} cells ({})",
                        shbd.x_size,
                        shbd.y_size,
                        shbd_path.display()
                    );
                } else {
                    println!("collision: none ({})", shbd_path.display());
                }
                let triangles = indices.len() / 3;
                let vertex_count = positions.len();
                let uvs1 = uvs.clone();
                let mut mesh = make_mesh(positions, normals, uvs, indices);
                mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uvs1);
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_COLOR,
                    vec![[1.0, 1.0, 1.0, 1.0]; vertex_count],
                );

                let terrain_client = roots
                    .first()
                    .map(PathBuf::as_path)
                    .unwrap_or(args.client.as_path());
                let texture = map::bake_terrain(
                    &config,
                    terrain_client,
                    true,
                    args.terrain_rotate_180,
                )
                .map(|(data, width, height)| {
                        println!("terrain texture: baked {width}x{height}");
                        if let Some(path) = std::env::var_os("TERRAIN_DUMP") {
                            if let Err(error) = std::fs::write(&path, &data) {
                                eprintln!("terrain dump {}: {error}", Path::new(&path).display());
                            } else {
                                println!(
                                    "terrain dump: {} ({width}x{height} RGBA)",
                                    Path::new(&path).display()
                                );
                            }
                        }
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
                        config
                            .layers
                            .first()
                            .and_then(|layer| {
                                resolve_client_path_roots(
                                    &roots,
                                    &layer.diffuse,
                                    &args.prefer_client,
                                )
                            })
                            .and_then(|path| {
                                println!("terrain texture: {}", path.display());
                                load_image(&path)
                            })
                    });

                let material = materials.add(MapMaterial {
                    base: StandardMaterial {
                        base_color_texture: texture.map(|image| images.add(image)),
                        base_color: Color::WHITE,
                        unlit: !args.lit,
                        metallic: 0.0,
                        perceptual_roughness: 1.0,
                        reflectance: 0.0,
                        cull_mode: None,
                        ..default()
                    },
                    extension: MapDetail {
                        detail_texture: None,
                        params: MapDetailParams::default(),
                    },
                });

                commands.spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(material),
                    Transform::from_rotation(rot_z_up()),
                ));

                terrain = true;
                println!(
                    "terrain: {}x{} heights, {triangles} triangles",
                    config.width, config.height
                );
            }
        }
    }

    if !terrain {
        eprintln!("terrain not built for {}", map_path.display());
    }

    let prop_center = if shmd.props.is_empty() {
        terrain_center
    } else {
        let sum: Vec3 = shmd
            .props
            .iter()
            .map(|placement| rot_z_up() * Vec3::from_array(placement.position))
            .sum();
        sum / shmd.props.len() as f32
    };
    let computed_target = if shmd.props.is_empty() {
        terrain_center
    } else {
        prop_center
    };
    let map_name = map_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("map");
    // Opt-in: use the authored MapInfo spawn instead of the geometric prop
    // centre. `MapPoint::bevy_position` applies the proven axis mapping
    // (Fiesta `(x, y)` -> Bevy `(x, z = -y)`); the height still comes from
    // the terrain sampler below, never from SHN.
    let map_row = shn.map_values(map_name);
    let shn_target = if args.shn_spawn {
        map_row
            .as_ref()
            .ok()
            .map(|values| Vec3::from_array(values.regen.bevy_position(computed_target.y)))
    } else {
        None
    };
    let target = args.target.or(shn_target).unwrap_or(computed_target);
    commands.insert_resource(ambience::MapCameraTarget(target));

    if args.debug {
        println!(
            "shn: {} tables from {} (encoding {}, failures {})",
            shn.registry.len(),
            shn.root.display(),
            shn.encoding,
            shn.failures.len()
        );
        println!(
            "shn: map target {target:?} (shn_spawn={}, computed {computed_target:?})",
            args.shn_spawn
        );
        match &map_row {
            Ok(values) => {
                let [bevy_x, bevy_z] = values.regen.bevy_ground();
                println!(
                    "shn: MapInfo {} regen = ({}, {}) world -> bevy ({bevy_x:.0}, {bevy_z:.0}); sight = {} open",
                    values.map_name,
                    values.regen.x,
                    values.regen.y,
                    values.sight.raw(),
                );
            }
            Err(err) => println!("shn: values error: {err}"),
        }
        match shn.mob_values("Slime") {
            Ok(values) => println!(
                "shn: MobInfo Slime walk_speed = {} open, run_speed = {} open, size = {} open, absolute_size = {} open",
                values.walk_speed.raw(),
                values.run_speed.raw(),
                values.size.raw(),
                values.absolute_size.raw(),
            ),
            Err(err) => println!("shn: values error: {err}"),
        }
    }

    let mut cache: HashMap<String, CachedNif> = HashMap::new();
    let mut prop_colliders: Vec<PropCollider> = Vec::new();

    let shbd_check = terrain_shbd
        .as_ref()
        .zip(terrain_sampler.as_ref())
        .map(|(shbd, sampler)| (shbd, sampler.block_width, sampler.block_height));
    // NIF-only maps (Eld) have no terrain query and therefore no player;
    // building colliders for them is wasted work.
    let collect_colliders = terrain_sampler.is_some();

    let mut map_objects: Vec<&String> = Vec::new();
    if !args.no_sky {
        map_objects.extend(shmd.sky.iter());
    }
    if !args.no_water && std::env::var_os("NIF_SKIP_WATER").is_none() {
        map_objects.extend(shmd.water.iter());
    }
    map_objects.extend(shmd.ground.iter());

    for path in map_objects {
        if std::env::var_os("NIF_TRACE_INSTANCES").is_some() {
            println!("spawn-ground {path}");
        }
        let water = shmd.water.iter().any(|entry| entry == path);
        let sky = shmd.sky.iter().any(|entry| entry == path);
        spawn_nif_instance(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &mut animations,
            &roots,
            path,
            Transform::from_rotation(rot_z_up()),
            &args.prefer_client,
            args.lit,
            water,
            if sky { Some(target) } else { None },
            args.sky_scale,
            &mut cache,
            None,
            usize::MAX,
            if collect_colliders {
                Some(&mut prop_colliders)
            } else {
                None
            },
            if std::env::var_os("NIF_SKIP_WALKABLE").is_some() || terrain_sampler.is_none() {
                None
            } else {
                Some(&mut walkable)
            },
            false,
            None,
        );
    }

    if !args.no_props {
        for (index, placement) in shmd.props.iter().enumerate() {
            if std::env::var_os("NIF_TRACE_INSTANCES").is_some()
                && placement.path.to_ascii_lowercase().contains("horse")
            {
                println!(
                    "spawn-prop {} at ({:.1},{:.1},{:.1}) scale={:.3}",
                    placement.path,
                    placement.position[0],
                    placement.position[1],
                    placement.position[2],
                    placement.scale
                );
            }
            let placement_transform = Transform {
                translation: Vec3::from_array(placement.position),
                rotation: Quat::from_xyzw(
                    placement.rotation[0],
                    placement.rotation[1],
                    placement.rotation[2],
                    placement.rotation[3],
                ),
                scale: Vec3::splat(placement.scale),
            };
            let transform = Transform::from_rotation(rot_z_up()) * placement_transform;

            spawn_nif_instance(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut animations,
                &roots,
                &placement.path,
                transform,
                &args.prefer_client,
                args.lit,
                false,
                None,
                args.sky_scale,
                &mut cache,
                terrain_sampler.as_ref(),
                index,
                if collect_colliders {
                    Some(&mut prop_colliders)
                } else {
                    None
                },
                None,
                true,
                shbd_check,
            );
        }
    }
    let collider_count = prop_colliders.len();
    let walkable_triangles = walkable.triangle_count();
    let walkable_cells = walkable.cell_count();
    let walkable_rejected = walkable.rejected_count();

    // Spawn only once the prop colliders and baked ground are known: the SHBD
    // gives the nearest walkable cell, the predicate rejects cells occupied
    // by a solid prop, and ground height includes the NIF surfaces.
    if let Some(sampler) = &terrain_sampler {
        let fiesta_x = target.x;
        let fiesta_y = -target.z;
        let ground_height = |x: f32, y: f32| {
            let htd = sampler.height_at(x, y).unwrap_or(target.y);
            let nif = walkable.height_at(x, -y);
            nif.map_or(htd, |n| htd.max(n))
        };
        let spawn_fiesta = terrain_shbd
            .as_ref()
            .and_then(|shbd| {
                shbd.find_walkable_with(
                    fiesta_x,
                    fiesta_y,
                    sampler.block_width,
                    sampler.block_height,
                    |wx, wy| !colliders_block(&prop_colliders, wx, wy, ground_height(wx, wy)),
                )
            })
            .unwrap_or((fiesta_x, fiesta_y));
        let spawn_height = ground_height(spawn_fiesta.0, spawn_fiesta.1);
        let spawn_target = Vec3::new(spawn_fiesta.0, spawn_height, -spawn_fiesta.1);
        if (spawn_target - target).length() > 1.0 {
            println!(
                "player: moved spawn to walkable ({:.0},{:.0}) from ({:.0},{:.0})",
                spawn_target.x, spawn_target.z, target.x, target.z
            );
        }
        if std::env::var_os("NIF_TRACE_WALKABLE").is_some() {
            let world_width = sampler.width as f32 * sampler.block_width;
            let world_height = sampler.height as f32 * sampler.block_height;
            let mut raised = 0usize;
            let mut max_delta = 0.0f32;
            let mut layer_skipped = 0usize;
            for gy in 0..40 {
                for gx in 0..40 {
                    let x = (gx as f32 + 0.5) * world_width / 40.0;
                    let y = (gy as f32 + 0.5) * world_height / 40.0;
                    if let (Some(htd), Some(nif)) =
                        (sampler.height_at(x, y), walkable.height_at(x, -y))
                    {
                        let delta = nif - htd;
                        max_delta = max_delta.max(delta);
                        if delta > 1.0 {
                            raised += 1;
                        }
                        // A surface above the player's head used to be chosen
                        // as the floor; the layer query now ignores it.
                        let floor = walkable
                            .height_at_below(x, -y, htd + LAYER_TOLERANCE)
                            .unwrap_or(htd);
                        if nif - floor > 1.0 {
                            layer_skipped += 1;
                        }
                    }
                }
            }
            let overhead = prop_colliders
                .iter()
                .filter(|c| {
                    let cx = (c.min.x + c.max.x) * 0.5;
                    let cy = -(c.min.z + c.max.z) * 0.5;
                    let feet = sampler.height_at(cx, cy).unwrap_or(0.0);
                    c.min.y > feet + PLAYER_HEIGHT
                })
                .count();
            println!(
                "walkable deltas: {raised}/1600 above HTD, max +{max_delta:.0}, {layer_skipped} upper layers ignored"
            );
            println!(
                "collider heights: {overhead}/{} start above player head ({PLAYER_HEIGHT:.0})",
                prop_colliders.len()
            );
        }
        let player = spawn_player(&mut commands, &mut meshes, &mut std_materials, spawn_target);
        if !capsule_fallback_enabled() {
            spawn_player_actor(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &args,
                &shn,
                args.class.as_deref().unwrap_or("Fighter-m"),
                player,
            );
        }
        commands.insert_resource(TerrainQuery {
            sampler: sampler.clone(),
            shbd: terrain_shbd.clone(),
            walkable,
        });
    }
    commands.insert_resource(PropColliders(prop_colliders));
    println!("colliders: {collider_count} props");
    println!("walkable: {walkable_triangles} triangles, {walkable_cells} cells, {walkable_rejected} rejected");

    let close_up = args.camera_distance.is_some();
    let distance = args
        .camera_distance
        .unwrap_or(if terrain { 25_000.0 } else { 10_000.0 });
    let top_down = !close_up && (args.no_sky || !terrain);
    let camera_offset = if top_down {
        Vec3::new(0.0, distance, 0.0)
    } else {
        Vec3::new(distance * 0.5, distance * 0.7, distance * 0.7)
    };
    let camera_up = if top_down { Vec3::NEG_Z } else { Vec3::Y };
    println!(
        "camera: target=({:.0},{:.0},{:.0}) distance={distance:.0} top_down={top_down}",
        target.x, target.y, target.z
    );

    let camera_transform = if let Some(eye) = args.eye {
        Transform::from_translation(eye).looking_at(target, Vec3::Y)
    } else {
        Transform::from_translation(target + camera_offset).looking_at(target, camera_up)
    };
    let sky_camera_transform = camera_transform.clone();

    if !args.no_sky && !shmd.sky.is_empty() {
        commands.spawn((
            Camera3d::default(),
            Camera {
                order: -1,
                clear_color: ClearColorConfig::Custom(Color::srgb(0.45, 0.55, 0.85)),
                ..default()
            },
            RenderLayers::layer(1),
            Projection::Perspective(PerspectiveProjection {
                fov: 60f32.to_radians(),
                far: 100_000.0,
                ..default()
            }),
            sky_camera_transform,
            SkyCamera,
        ));
    }

    let mut camera = commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 60f32.to_radians(),
            far: 100_000.0,
            ..default()
        }),
        camera_transform,
    ));

    camera.insert(FreeCamera {
        sensitivity: 0.2,
        friction: 25.0,
        walk_speed: 3000.0,
        run_speed: 15000.0,
        ..default()
    });

    if !args.no_sky && !shmd.sky.is_empty() {
        camera.insert(Camera {
            order: 0,
            clear_color: ClearColorConfig::None,
            ..default()
        });
    }
    if args.lit && shmd.fog_density > 0.0 {
        let density = (shmd.fog_density * 6.0e-5 * args.fog_scale).max(1e-7);
        camera.insert(DistanceFog {
            color: Color::srgb(shmd.fog_color[0], shmd.fog_color[1], shmd.fog_color[2]),
            falloff: FogFalloff::ExponentialSquared { density },
            ..default()
        });
        println!(
            "lit: exponential fog density={density:.7} (SHMD {:.3}, scale {:.2})",
            shmd.fog_density, args.fog_scale
        );
    }

    println!(
        "map: {} ground, {} water, {} sky, {} props, {} morphs, {} uv animations, {} node instances",
        shmd.ground.len(),
        shmd.water.len(),
        shmd.sky.len(),
        shmd.props.len(),
        animations.morphs.len(),
        animations.uvs.len(),
        animations.nodes.len()
    );
    commands.insert_resource(animations);
}

#[derive(Clone)]
struct TerrainSampler {
    width: usize,
    height: usize,
    block_width: f32,
    block_height: f32,
    heights: Vec<f32>,
}

impl TerrainSampler {
    fn height_at(&self, x: f32, y: f32) -> Option<f32> {
        if self.width < 2 || self.height < 2 || self.heights.len() < self.width * self.height {
            return None;
        }
        let fx = (x / self.block_width).clamp(0.0, (self.width - 1) as f32 - 0.001);
        let fy = (y / self.block_height).clamp(0.0, (self.height - 1) as f32 - 0.001);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let h00 = *self.heights.get(y0 * self.width + x0)?;
        let h10 = *self.heights.get(y0 * self.width + x1)?;
        let h01 = *self.heights.get(y1 * self.width + x0)?;
        let h11 = *self.heights.get(y1 * self.width + x1)?;
        Some(
            h00 * (1.0 - tx) * (1.0 - ty)
                + h10 * tx * (1.0 - ty)
                + h01 * (1.0 - tx) * ty
                + h11 * tx * ty,
        )
    }
}

/// Terrain height plus SHBD collision, shared by the player and the camera.
/// `walkable` adds the baked GroundObject NIF surfaces on top of the HTD.
#[derive(Resource)]
struct TerrainQuery {
    sampler: TerrainSampler,
    shbd: Option<map::Shbd>,
    walkable: map::WalkableGround,
}

impl TerrainQuery {
    /// Ground height at `(x, y)` in Fiesta map space, given the player's
    /// current `feet` height. Only baked surfaces at or below
    /// `feet + LAYER_TOLERANCE` count, so a bridge above the head is not
    /// treated as the floor. Pass `f32::MAX` to get the highest surface
    /// (used for the initial spawn).
    fn height_at(&self, x: f32, y: f32, feet: f32) -> Option<f32> {
        let htd = self.sampler.height_at(x, y);
        // Bevy (x, height, z) = Fiesta (x, z, -y); the baked index uses
        // Bevy world space, so z = -y here.
        let nif = self
            .walkable
            .height_at_below(x, -y, feet + LAYER_TOLERANCE);
        match (htd, nif) {
            (Some(h), Some(n)) => Some(h.max(n)),
            (Some(h), None) => Some(h),
            (None, Some(n)) => Some(n),
            (None, None) => None,
        }
    }

    fn blocked(&self, x: f32, y: f32) -> bool {
        self.shbd
            .as_ref()
            .and_then(|shbd| {
                shbd.blocked_world(x, y, self.sampler.block_width, self.sampler.block_height)
            })
            .unwrap_or(false)
    }
}

/// A world-space AABB (Bevy space) of one placed map prop. Only props that
/// are big enough and not decorative decoration become colliders.
#[derive(Clone, Copy, Debug)]
struct PropCollider {
    min: Vec3,
    max: Vec3,
}

/// Prop colliders for the current map, collected once at startup.
#[derive(Resource, Default)]
struct PropColliders(Vec<PropCollider>);

/// Fiesta world scale. The asset cross-check (terrain block 50, crate ~57,
/// ship post ~33, `Fighter-m.nif` 46.56 tall) first suggested 100 units/m,
/// then 65, and a further side-by-side against the trees settled on ~45.5.
/// A 1.70 m player is ~77 world units.
const UNITS_PER_METRE: f32 = 45.5;
/// Scale applied to the character NIF (46.56 units tall) when it replaces
/// the placeholder: 77 / 46.56.
const CHARACTER_SCALE: f32 = 1.66;
/// Player is 1.70 m tall with a 0.35 m collision radius. The player
/// transform marks the FEET; the visual capsule is a child of the same size,
/// offset by half the height, so visual and collision now line up.
const PLAYER_HEIGHT: f32 = 1.70 * UNITS_PER_METRE;
const PLAYER_RADIUS: f32 = 0.35 * UNITS_PER_METRE;
/// Geometry properties, deliberately NOT scaled with the player: a stair
/// tread is ~35 units and the ground layer ceiling must cover it, otherwise
/// stairs become unclimbable when the actor shrinks.
const STEP_HEIGHT: f32 = 35.0;
const LAYER_TOLERANCE: f32 = 60.0;
/// Walk speed in world units per second. 1200 was a sprint, 360 a walk,
/// 200 slower, another 15% slower gives 170.
const WALK_SPEED: f32 = 170.0;

/// Shared by the runtime resource and the spawn search: does any solid prop
/// overlap the player's capsule at this map position and feet height?
fn colliders_block(colliders: &[PropCollider], x: f32, y: f32, feet: f32) -> bool {
    let bz = -y;
    colliders.iter().any(|c| {
        x >= c.min.x - PLAYER_RADIUS
            && x <= c.max.x + PLAYER_RADIUS
            && bz >= c.min.z - PLAYER_RADIUS
            && bz <= c.max.z + PLAYER_RADIUS
            && c.min.y < feet + PLAYER_HEIGHT
            && c.max.y > feet + STEP_HEIGHT
    })
}

impl PropColliders {
    /// True when a prop intersects the player at `(x, y)` (Fiesta map space)
    /// at the given feet height, and is too tall to step or jump over.
    fn blocked(&self, x: f32, y: f32, feet: f32) -> bool {
        colliders_block(&self.0, x, y, feet)
    }

    /// Highest walkable prop top directly under the player. Only flat, low
    /// platforms count (a brunnen rim, steps, a low ledge): tall or bulky
    /// geometry like trees and the fountain fish is a wall, not a platform.
    fn support(&self, x: f32, y: f32, feet: f32) -> Option<f32> {
        let bz = -y;
        self.0
            .iter()
            .filter(|c| {
                x >= c.min.x - PLAYER_RADIUS
                    && x <= c.max.x + PLAYER_RADIUS
                    && bz >= c.min.z - PLAYER_RADIUS
                    && bz <= c.max.z + PLAYER_RADIUS
                    && (c.max.y - c.min.y) <= STEP_HEIGHT
                    && c.max.y <= feet + STEP_HEIGHT
                    && c.max.y > feet - LAYER_TOLERANCE
            })
            .map(|c| c.max.y)
            .reduce(f32::max)
    }
}

/// An authored `NiCollisionData` bounding volume, reduced to a world-space
/// AABB in NIF root space. The instance placement is applied later.
#[derive(Clone, Copy, Debug)]
struct CollisionVolume {
    min: Vec3,
    max: Vec3,
}

type CachedNif = (
    Vec<CachedPart>,
    Option<Arc<NodeAnimation>>,
    Vec<CollisionVolume>,
);

/// The walkable player actor on the map.
#[derive(Component)]
struct Player {
    vy: f32,
    grounded: bool,
    /// Set by `player_move`, consumed by `player_locomotion` (M4.4).
    moving: bool,
}

/// Debug fallback: render the old magenta capsule instead of the actor.
/// Marked fallback, not a datalink (M4.4 section 6).
fn capsule_fallback_enabled() -> bool {
    std::env::var_os("NIF_PLAYER_CAPSULE").is_some()
}

fn spawn_player(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    target: Vec3,
) -> Entity {
    // The parent transform is the FEET position. Collision maths stay
    // untouched; the real actor is a scaled child (D0048, M4.4).
    let capsule = capsule_fallback_enabled();
    let mut player = commands.spawn((
        Player {
            vy: 0.0,
            grounded: true,
            moving: false,
        },
        Transform::from_translation(target),
    ));
    if capsule {
        // TWEAK (M4.4-F1): debug fallback, `NIF_PLAYER_CAPSULE=1` restores the
        // old magenta capsule for A/B captures. No datalink.
        // `Capsule3d::new(radius, length)` stores half_length = length / 2, so
        // total height = length + 2*radius (D0049).
        let visual_height = PLAYER_HEIGHT;
        let visual_radius = PLAYER_RADIUS;
        let cylinder_length = (visual_height - 2.0 * visual_radius).max(0.0);
        let mesh = meshes.add(Capsule3d::new(visual_radius, cylinder_length));
        if let Some(aabb) = meshes.get(&mesh).and_then(|mesh| mesh.get_aabb()) {
            let local_min = aabb.center.y - aabb.half_extents.y;
            let local_max = aabb.center.y + aabb.half_extents.y;
            println!(
                "player mesh: local y=({local_min:.1}..{local_max:.1}) child offset={:.1} foot gap={:.1}",
                visual_height * 0.5,
                visual_height * 0.5 + local_min
            );
        }
        let material = materials.add(StandardMaterial {
            // Magenta stays visually distinct from Rou's red tiled roofs.
            base_color: Color::srgb(1.0, 0.0, 1.0),
            unlit: true,
            ..default()
        });
        player.with_children(|parent| {
            parent.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::from_xyz(0.0, visual_height * 0.5, 0.0),
            ));
        });
    }
    println!(
        "player: spawn at ({:.0},{:.0},{:.0}) collision={PLAYER_HEIGHT:.0} capsule={capsule} (char scale {CHARACTER_SCALE})",
        target.x, target.y, target.z
    );
    player.id()
}

/// Locomotion state of the map player. Maps to KFM event codes of the class
/// KFM. The `_One` weapon family is a marked fallback (TWEAK M4.4-1) until M7
/// selects the family from the equipped weapon.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Locomotion {
    Stand,
    Walk,
}

/// Fighter-m reference event codes of the class KFM. Verified against
/// `Fighter-m.kfm` (nifdump 2026-11-27): 101010 = `Fig-m_Bip01_NorStd_One.kf`,
/// 201010 = `Fig-m_Bip01_Walk_One.kf`. Reference values for the unit tests;
/// runtime clip selection goes through `resolve_locomotion_clip` (DL-6).
#[allow(dead_code)] // reference table for the tests, not a runtime selector
fn locomotion_code(locomotion: Locomotion) -> i32 {
    match locomotion {
        Locomotion::Stand => 101010,
        Locomotion::Walk => 201010,
    }
}

/// Resolves the clip of a locomotion state inside one class KFM (DL-6).
/// Stand: the first animation whose `kf_file_name` contains `norstd`
/// (case-insensitive). Walk: the animation with event code
/// `stand_code + 100000` (authored code scheme, verified on all 12 classes),
/// falling back to the first `walk` name entry with a log line when the code
/// is absent. `None` when the KFM has no stand entry at all.
fn resolve_locomotion_clip(kfm: &fiesta_nif::Kfm, locomotion: Locomotion) -> Option<i32> {
    let stand = kfm
        .animations
        .iter()
        .find(|animation| animation.kf_file_name.to_ascii_lowercase().contains("norstd"))?;
    let stand_code = stand.event_code;
    match locomotion {
        Locomotion::Stand => Some(stand_code),
        Locomotion::Walk => {
            let walk_code = stand_code + 100_000;
            if kfm.by_event_code(walk_code).is_some() {
                return Some(walk_code);
            }
            let fallback = kfm
                .animations
                .iter()
                .find(|animation| animation.kf_file_name.to_ascii_lowercase().contains("walk"))?;
            println!(
                "locomotion: code {walk_code} not in class KFM, using {}",
                fallback.kf_file_name
            );
            Some(fallback.event_code)
        }
    }
}

/// Authored name family of the locomotion clip, used as a load-time drift
/// check (DL-6). Stand clips carry `NorStd`, walk clips `Walk` in the KFM.
fn locomotion_name_matches(locomotion: Locomotion, kf_name: &str) -> bool {
    let name = kf_name.to_ascii_lowercase();
    match locomotion {
        Locomotion::Stand => name.contains("norstd"),
        Locomotion::Walk => name.contains("walk"),
    }
}

/// Vertical child offset that puts the lowest rendered point on the feet
/// entity: `offset = -CHARACTER_SCALE * min_z` (DL-13, foot gap 0).
fn actor_foot_offset(local_min_z: f32) -> f32 {
    -CHARACTER_SCALE * local_min_z
}

/// Builds the real player actor (class set + default hair + face, the same
/// composition as the `--class` preview) as a child of the `Player` feet
/// entity, and installs `Scene` + `KfmPlayback` for it (M4.4).
#[allow(clippy::too_many_arguments)]
fn spawn_player_actor(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    args: &SceneArgs,
    shn: &ShnGameData,
    class: &str,
    player: Entity,
) {
    let Some(nif_path) = shn.class_body(&args.client, class) else {
        eprintln!(
            "player actor: no set body for {class} in ChrBasicEquip under {}",
            args.client.display()
        );
        return;
    };
    let data = std::fs::read(&nif_path)
        .unwrap_or_else(|err| panic!("read {}: {err}", nif_path.display()));
    let nif = fiesta_nif::parse(&data)
        .unwrap_or_else(|err| panic!("parse {}: {err}", nif_path.display()));
    let class_dir = nif_path.parent().unwrap_or_else(|| Path::new("."));
    let Some(kfm_path) = class_kfm(class_dir) else {
        eprintln!(
            "player actor: no class KFM in {}",
            class_dir.display()
        );
        return;
    };
    let kfm_data = std::fs::read(&kfm_path)
        .unwrap_or_else(|err| panic!("read {}: {err}", kfm_path.display()));
    let kfm = fiesta_nif::parse_kfm(&kfm_data)
        .unwrap_or_else(|err| panic!("parse {}: {err}", kfm_path.display()));

    // DL-1: the KFM header names the body it was authored against.
    let body_name = nif_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if !kfm.nif_file_name.eq_ignore_ascii_case(body_name) {
        println!(
            "kfm body mismatch: kfm names {} but ChrBasicEquip resolved {}",
            kfm.nif_file_name,
            nif_path.display()
        );
    }

    // DL-6: the stand clip is the first `norstd` entry of the class KFM
    // (case-insensitive); walk is the authored code scheme `stand + 100000`.
    let Some(stand_code) = resolve_locomotion_clip(&kfm, Locomotion::Stand) else {
        println!(
            "player actor: no norstd stand clip in {}",
            kfm_path.display()
        );
        return;
    };
    let stand_name = kfm.by_event_code(stand_code).map(|animation| {
        let name = animation.kf_file_name.clone();
        if !locomotion_name_matches(Locomotion::Stand, &name) {
            println!("kf name check: {name} (stand code {stand_code})");
        }
        name
    });

    // Start pose from the authored stand clip, like the preview does.
    let kf_path = stand_name
        .as_ref()
        .map(|name| class_dir.join(name));
    let kf = kf_path.as_ref().and_then(|path| {
        let data = std::fs::read(path).ok()?;
        load_kf(&data)
    });
    let mut skeleton = build_skeleton(&nif);
    if let Some(kf) = &kf {
        let anim = eval_kf(kf, 0.0);
        for (name, xform) in &anim {
            if let Some(&node) = skeleton.name_to_node.get(name) {
                skeleton.locals[node] = *xform;
            }
        }
        skeleton.compute_worlds();
    }

    let has_skinned = nif.blocks.iter().any(|block| match block {
        Block::TriShape(geom) | Block::TriStrips(geom) => geom.skin >= 0,
        _ => false,
    });

    let mut parts = Vec::new();
    let mut triangles = 0usize;

    // DL-3: only the active `NiBoneLODController` group (D0056).
    let active_lod_shapes: Option<HashSet<i32>> =
        nif.blocks.iter().find_map(|block| match block {
            Block::BoneLodController(controller) => controller
                .shape_groups
                .get(controller.lod as usize)
                .or_else(|| controller.shape_groups.first())
                .map(|group| group.infos.iter().map(|info| info.shape).collect()),
            _ => None,
        });

    // DL-8/DL-9: the class folder resolves one HairInfo style; its names
    // select which embedded `#Hair...` nodes stay (D0069/D0071).
    let is_class = class_sex_from_dir(class_dir).is_some();
    let hair_styles = if is_class {
        shn.hair_rows_for(class_dir)
            .get(0)
            .map(|&row| shn.hair_styles(row))
            .unwrap_or_default()
    } else {
        HashSet::new()
    };
    let hair_skip = if is_class {
        hair_skip_set(&nif, &hair_styles)
    } else {
        HashSet::new()
    };
    let hair_keep = if is_class {
        hair_keep_shapes(&nif, &hair_styles)
    } else {
        HashSet::new()
    };
    // DL-11: default FaceInfo row (Grade 0).
    let face_mesh = if is_class {
        shn.face_mesh(class_dir, 0)
    } else {
        None
    };

    for (index, block) in nif.blocks.iter().enumerate() {
        let (geom, geometry, triangles_ref, strips_ref) = match block {
            Block::TriShape(geom) => {
                let Some(Block::TriShapeData(data)) = block_ref(&nif, geom.data) else {
                    continue;
                };
                (geom, &data.geom, Some(data.triangles.as_slice()), None)
            }
            Block::TriStrips(geom) => {
                let Some(Block::TriStripsData(data)) = block_ref(&nif, geom.data) else {
                    continue;
                };
                (
                    geom,
                    &data.geom,
                    None,
                    Some((data.strip_lengths.as_slice(), data.points.as_slice())),
                )
            }
            _ => continue,
        };

        if hair_skip.contains(&index) {
            continue;
        }
        if face_mesh.is_some() && is_face_plate(&nif, geom) {
            continue;
        }
        if let Some(active) = &active_lod_shapes {
            if !active.contains(&(index as i32)) && !hair_keep.contains(&(index as i32)) {
                continue;
            }
        }
        if has_skinned && geom.skin < 0 && !hair_keep.contains(&(index as i32)) {
            continue;
        }

        let mut builder = MeshBuilder::default();
        // DL-2: the stored NiSkinData bone transforms already carry the
        // geometry-to-root constant; skinned parts keep raw vertices (D0039).
        let apply_transform = geom.skin < 0;
        let base = builder.add_geometry(geometry, &geom.av, apply_transform);
        if let Some(tris) = triangles_ref {
            builder.add_triangles(base, tris);
        } else if let Some((lengths, points)) = strips_ref {
            builder.add_strips(base, lengths, points);
        }

        triangles += builder.indices.len() / 3;

        let MeshBuilder {
            positions: base_positions,
            normals: base_normals,
            uvs,
            uvs1: _,
            indices,
        } = builder;

        let skin = if geom.skin >= 0 {
            build_skin_part(&nif, geom, base_positions.len())
        } else {
            None
        };

        let (positions, normals) = if let Some(skin) = &skin {
            skin_positions(skin, &skeleton.worlds, &base_positions, &base_normals)
        } else {
            (base_positions.clone(), base_normals.clone())
        };

        if positions.is_empty() {
            continue;
        }

        let mesh = make_mesh(positions, normals, uvs, indices);

        let material = if args.solid {
            materials.add(MapMaterial {
                base: StandardMaterial {
                    base_color: Color::srgb(0.75, 0.25, 0.25),
                    unlit: true,
                    cull_mode: Some(bevy::render::render_resource::Face::Back),
                    ..default()
                },
                extension: default(),
            })
        } else {
            let roots = [args.client.clone()];
            let texture = find_texture(&nif, geom).and_then(|tex| {
                // DL-11: replace the set's 1x1 `1.tga` plate with the
                // FaceInfo texture (D0068).
                let placeholder = match &tex {
                    TextureRef::External { name, .. } | TextureRef::Internal { name, .. } => {
                        name.eq_ignore_ascii_case("1.tga")
                    }
                };
                if placeholder {
                    if let Some(face) = shn.face_texture(class_dir, 0) {
                        return load_image(&face);
                    }
                }
                load_texture(&nif, &nif_path, &roots, &tex)
            });
            // DL-10: hair shapes embedded in the set take the authored
            // detail slot; no HairColorInfo row by default (D0075).
            let detail = if is_hair_texture(&nif, geom) {
                hair_detail_image(&nif, geom, &nif_path, &roots, shn, None)
            } else {
                None
            };

            materials.add(detail_material(
                StandardMaterial {
                    base_color_texture: texture.map(|image| images.add(image)),
                    base_color: Color::WHITE,
                    unlit: true,
                    alpha_mode: alpha_mode_for(&nif, geom),
                    // DL-4: open sheets, no backface culling; alpha mask still
                    // hides inner faces (D0057/D0071).
                    cull_mode: None,
                    ..default()
                },
                detail,
                images,
                true,
            ))
        };

        let mesh_handle = meshes.add(mesh);
        let entity = commands
            .spawn((
                Mesh3d(mesh_handle.clone()),
                MeshMaterial3d(material),
                Transform::from_rotation(rot_z_up()),
            ))
            .id();

        parts.push(Part {
            entity,
            visibility_node: None,
            material: None,
            mesh: mesh_handle,
            base_positions,
            base_normals,
            skin,
            rigid: None,
        });
    }

    if parts.is_empty() {
        panic!("no renderable geometry in {}", nif_path.display());
    }

    // DL-5: attachments bind to the authored link nodes of the class set.
    let rig_set = args.rig_set.clone().unwrap_or_else(|| {
        ["set200.nif", "set001.nif"]
            .iter()
            .map(|name| class_dir.join(name))
            .find(|path| path.is_file())
            .unwrap_or_else(|| class_dir.join("set200.nif"))
    });
    let rig_nif = std::fs::read(&rig_set)
        .ok()
        .and_then(|data| fiesta_nif::parse(&data).ok());
    if rig_nif.is_none() {
        eprintln!("rig set {} could not be parsed", rig_set.display());
    }
    let link_locals = rig_nif
        .as_ref()
        .map(attachment_link_locals)
        .unwrap_or_default();

    // DL-8: default HairInfo row 0, same selection as the `--class` preview.
    let mut attachments: Vec<(PathBuf, &'static str, Option<String>)> = Vec::new();
    if is_class {
        let rows = shn.hair_rows_for(class_dir);
        if let Some(&row) = rows.get(0) {
            if let Some(selector) = shn.hair_selector(row) {
                let resolved = shn.hair_paths(class_dir, &selector);
                attachments.extend(
                    resolved
                        .into_iter()
                        .map(|(path, tex)| (path, "HairLink", Some(tex))),
                );
            }
        }
    }
    // DL-11: FaceInfo `FM` 1/2 face mesh with the row's `FT` texture.
    if let Some(mesh) = &face_mesh {
        let texture = shn.face_texture(class_dir, 0).and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        });
        attachments.push((mesh.clone(), "FaceLink", texture));
    }

    if let Some(&head_node) = skeleton.name_to_node.get("Bip01 Head") {
        for (path, link_name, shn_texture) in &attachments {
            let Some(&link_local) = link_locals.get(*link_name) else {
                eprintln!(
                    "attachment {}: no {link_name} in {}",
                    path.display(),
                    rig_set.display()
                );
                continue;
            };
            let Ok(data) = std::fs::read(path) else {
                eprintln!("read attachment {} failed", path.display());
                continue;
            };
            let Ok(attachment) = fiesta_nif::parse(&data) else {
                eprintln!("parse attachment {} failed", path.display());
                continue;
            };

            add_attachment(
                commands,
                meshes,
                materials,
                images,
                &attachment,
                path,
                &args.client,
                head_node,
                &skeleton,
                link_name,
                link_local,
                rig_nif.as_ref(),
                args.solid,
                args.debug,
                shn_texture.as_deref(),
                shn,
                None, // HairColorInfo: authored 25detail default (D0075)
                &mut parts,
            );
        }
    }

    // DL-13: foot gap 0 from the rendered AABBs, in NIF space (Bevy y = z).
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;
    for part in &parts {
        if let Some(aabb) = meshes.get(&part.mesh).and_then(|mesh| mesh.get_aabb()) {
            let low = aabb.center.z - aabb.half_extents.z;
            let high = aabb.center.z + aabb.half_extents.z;
            if low.is_finite() {
                min_z = min_z.min(low);
            }
            if high.is_finite() {
                max_z = max_z.max(high);
            }
        }
    }
    if !min_z.is_finite() || !max_z.is_finite() {
        min_z = 0.0;
        max_z = 0.0;
    }
    let offset_y = actor_foot_offset(min_z);
    let part_count = parts.len();

    let actor_root = commands
        .spawn(Transform::from_xyz(0.0, offset_y, 0.0).with_scale(Vec3::splat(CHARACTER_SCALE)))
        .id();
    let part_entities: Vec<Entity> = parts.iter().map(|part| part.entity).collect();
    commands.entity(actor_root).add_children(&part_entities);
    commands.entity(player).add_child(actor_root);

    let duration = kf
        .as_ref()
        .map(|kf| (kf.sequence.stop_time - kf.sequence.start_time).max(0.01))
        .unwrap_or(2.0);
    commands.insert_resource(Scene {
        parts,
        skeleton,
        kf,
        time: 0.0,
        blink_clock: 0.0,
        eye_visible: false,
        debug: args.debug,
        // The map actor must animate without `--play`, like the browser.
        play: true,
        duration,
    });
    let controller = AnimationController::new(
        kfm,
        class_dir.to_path_buf(),
        stand_code,
        &[],
        args.return_code,
        shn.actions(),
    );
    commands.insert_resource(KfmPlayback {
        controller,
        logged: 0,
    });

    let visual_height = CHARACTER_SCALE * (max_z - min_z);
    println!(
        "player actor: parts={part_count} tris={triangles} scale={CHARACTER_SCALE:.2} local z=({min_z:.2}..{max_z:.2}) child offset={offset_y:.2} foot gap={:.2} visual={visual_height:.0} units vs collision={PLAYER_HEIGHT:.0}",
        offset_y + CHARACTER_SCALE * min_z
    );
}

/// DL-6: switch the class-KFM clip when the player starts or stops moving.
/// `transition_to` blends through the authored KFM transition matrix (D0060).
fn player_locomotion(players: Query<&Player>, mut playback: ResMut<KfmPlayback>) {
    let Ok(player) = players.single() else {
        return;
    };
    let Some(controller) = playback.controller.as_mut() else {
        return;
    };
    let locomotion = if player.moving {
        Locomotion::Walk
    } else {
        Locomotion::Stand
    };
    // DL-6: the class KFM resolves the clip; no fixed per-class code.
    let Some(target) = resolve_locomotion_clip(&controller.kfm, locomotion) else {
        // No stand entry: keep the current clip and make the gap visible.
        let line = "locomotion: no norstd stand clip in class KFM".to_string();
        if controller.log.last() != Some(&line) {
            controller.log.push(line);
        }
        return;
    };
    if controller.current_code == target {
        return;
    }
    if let Some(animation) = controller.kfm.by_event_code(target) {
        let kf_name = animation.kf_file_name.clone();
        if !locomotion_name_matches(locomotion, &kf_name) {
            controller.log.push(format!("kf name check: {kf_name} (code {target})"));
        }
    }
    if controller.transition_to(target) {
        // The locomotion clip is its own hold/return target, so `finish()`
        // loops it instead of returning to stand at the end of a cycle
        // (D0063 hold-loop semantics, DL-7).
        controller.return_code = target;
    }
}

/// Moves the player with camera-relative WASD over the terrain, resolving
/// the ground height from the HTD and blocking movement into SHBD + filtered
/// prop AABBs. Space jumps with a real vertical velocity, landing back on the
/// terrain (or a low prop top). Runs only when freefly is off so WASD is not
/// shared with the camera.
fn player_move(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    freefly: Res<FreeflyState>,
    orbit: Res<OrbitCamera>,
    terrain: Option<Res<TerrainQuery>>,
    colliders: Option<Res<PropColliders>>,
    args: Res<SceneArgs>,
    mut frame: Local<u32>,
    mut players: Query<(&mut Transform, &mut Player)>,
) {
    if freefly.0 {
        return;
    }
    let Some(terrain) = terrain else { return };
    let Ok((mut transform, mut player)) = players.single_mut() else {
        return;
    };

    let dt = time.delta_secs();
    let speed = WALK_SPEED * dt;

    // Test hook: `--player-walk-frame N` presses W from frame N on, so a
    // headless capture can show the walk pose and the facing (M4.4).
    *frame = frame.saturating_add(1);
    let forced_walk = args
        .player_walk_frame
        .is_some_and(|start| *frame >= start);

    // WASD follows the camera yaw. The orbit offset is
    // (cos(pitch)*sin(yaw), _, cos(pitch)*cos(yaw)), so "forward" (away from
    // the camera) in Fiesta (x, y) is (-sin(yaw), cos(yaw)) and "right" is
    // (cos(yaw), sin(yaw)). The player turns to face its movement direction.
    let (sin_yaw, cos_yaw) = orbit.yaw.sin_cos();
    let mut dfx = 0.0;
    let mut dfy = 0.0;
    if keys.pressed(KeyCode::KeyW) || forced_walk {
        dfx -= sin_yaw * speed;
        dfy += cos_yaw * speed;
    }
    if keys.pressed(KeyCode::KeyS) {
        dfx += sin_yaw * speed;
        dfy -= cos_yaw * speed;
    }
    if keys.pressed(KeyCode::KeyD) {
        dfx += cos_yaw * speed;
        dfy += sin_yaw * speed;
    }
    if keys.pressed(KeyCode::KeyA) {
        dfx -= cos_yaw * speed;
        dfy -= sin_yaw * speed;
    }

    // Consumed by `player_locomotion` for the stand/walk clip switch.
    player.moving = dfx != 0.0 || dfy != 0.0;

    let old_x = transform.translation.x;
    let old_y = -transform.translation.z;
    let mut fx = old_x + dfx;
    let mut fy = old_y + dfy;

    if dfx != 0.0 || dfy != 0.0 {
        // Bevy (x, z) = (dfx, -dfy). The class actor's authored front is +Z
        // in Bevy space: the preview at `--yaw 0` shows the face
        // (`screenshots/m4/facing_yaw0.png`). The yaw aligns that authored
        // front with the movement direction. The old capsule formula assumed
        // a -Z front; the capsule was symmetric, the actor is not (M4.4-2).
        transform.rotation = Quat::from_rotation_y(dfx.atan2(-dfy));
    }

    // Vertical motion first: gravity always pulls, Space launches off the
    // ground. The collision check needs the resulting feet height so a jump
    // can clear a low prop instead of being blocked by it.
    // Jump apex ~1 m: v^2 / (2*g) = 650^2 / 4000 = ~105 units.
    let gravity = 2000.0;
    let jump_velocity = 650.0;
    player.vy -= gravity * dt;
    if keys.pressed(KeyCode::Space) && player.grounded {
        player.vy = jump_velocity;
        player.grounded = false;
    }
    let mut height = transform.translation.y + player.vy * dt;

    // Horizontal collision: the SHBD bitmap plus prop AABBs. Both only gate
    // the XY plane, jumping stays free.
    let prop_hit = colliders
        .as_ref()
        .is_some_and(|c| c.blocked(fx, fy, height));
    if terrain.blocked(fx, fy) || prop_hit {
        fx = old_x;
        fy = old_y;
    }

    // Ground is the HTD height, raised by any low prop top the player stands
    // on (brunnen rim, steps). Tall geometry is a wall, not a platform.
    // Use the OLD feet height as the layer ceiling. If we used the new
    // (post-jump) height, a rising player could be yanked up onto a bridge
    // they are merely jumping past.
    let mut ground = terrain
        .height_at(fx, fy, transform.translation.y)
        .unwrap_or(transform.translation.y);
    if let Some(colliders) = &colliders {
        if let Some(top) = colliders.support(fx, fy, height) {
            ground = ground.max(top);
        }
    }
    if height <= ground {
        height = ground;
        player.vy = 0.0;
        player.grounded = true;
    } else {
        player.grounded = false;
    }

    transform.translation.x = fx;
    transform.translation.y = height;
    transform.translation.z = -fy;
}

/// Third-person orbit camera, Dark-Souls style: the player stays centred,
/// right-drag rotates around them and the wheel zooms. Freefly disables it.
#[derive(Resource)]
struct OrbitCamera {
    yaw: f32,
    pitch: f32,
    distance: f32,
}

fn orbit_camera(
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    freefly: Res<FreeflyState>,
    mut orbit: ResMut<OrbitCamera>,
    players: Query<&Transform, (With<Player>, Without<Camera3d>)>,
    mut cameras: Query<&mut Transform, (With<Camera3d>, Without<SkyCamera>, Without<Player>)>,
) {
    if freefly.0 {
        return;
    }
    let Ok(player) = players.single() else {
        return;
    };
    let Ok(mut camera) = cameras.single_mut() else {
        return;
    };

    if mouse.pressed(MouseButton::Right) {
        orbit.yaw -= motion.delta.x * 0.005;
        orbit.pitch += motion.delta.y * 0.005;
        orbit.pitch = orbit.pitch.clamp(-1.35, 1.35);
    }
    orbit.distance -= scroll.delta.y * 250.0;
    orbit.distance = orbit.distance.clamp(300.0, 10_000.0);

    let offset = Vec3::new(
        orbit.distance * orbit.pitch.cos() * orbit.yaw.sin(),
        orbit.distance * orbit.pitch.sin(),
        orbit.distance * orbit.pitch.cos() * orbit.yaw.cos(),
    );
    camera.translation = player.translation + offset + Vec3::Y * PLAYER_HEIGHT * 0.6;
    camera.look_at(player.translation + Vec3::Y * PLAYER_HEIGHT * 0.6, Vec3::Y);
}

/// Orbit camera for the character / monster preview. The map orbit follows the
/// Player capsule, which does not exist in this mode, so this one rotates
/// around the framed scene centre instead.
#[derive(Resource)]
struct PreviewOrbit {
    body_center: Vec3,
    head_center: Vec3,
    focus_head: bool,
    distance: f32,
    home_distance: f32,
    yaw: f32,
    home_yaw: f32,
    pitch: f32,
}

fn orbit_preview_camera(
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    keys: Res<ButtonInput<KeyCode>>,
    freefly: Res<FreeflyState>,
    orbit: Option<ResMut<PreviewOrbit>>,
    mut cameras: Query<&mut Transform, (With<Camera3d>, Without<SkyCamera>)>,
) {
    if freefly.0 {
        return;
    }
    // --demo spawns its own scene and no PreviewOrbit resource.
    let Some(mut orbit) = orbit else {
        return;
    };
    let Ok(mut camera) = cameras.single_mut() else {
        return;
    };

    if keys.just_pressed(KeyCode::KeyH) {
        orbit.focus_head = !orbit.focus_head;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        orbit.distance = orbit.home_distance;
        orbit.yaw = orbit.home_yaw;
        orbit.pitch = 0.5_f32.atan2(1.0);
    }
    if mouse.pressed(MouseButton::Right) {
        orbit.yaw -= motion.delta.x * 0.005;
        orbit.pitch += motion.delta.y * 0.005;
        orbit.pitch = orbit.pitch.clamp(-1.35, 1.35);
    }
    orbit.distance -= scroll.delta.y * orbit.distance * 0.12;
    orbit.distance = orbit.distance.clamp(2.0, 100_000.0);

    let center = if orbit.focus_head {
        orbit.head_center
    } else {
        orbit.body_center
    };
    let offset = Vec3::new(
        orbit.distance * orbit.pitch.cos() * orbit.yaw.sin(),
        orbit.distance * orbit.pitch.sin(),
        orbit.distance * orbit.pitch.cos() * orbit.yaw.cos(),
    );
    camera.translation = center + offset;
    camera.look_at(center, Vec3::Y);
}

/// Interactive selection. Class, sex, face and hair come from SHN rows and
/// rebuild the scene; animation switches only retarget the KFM controller.
fn browser_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<PreviewState>,
    shn: Res<ShnGameData>,
    args: Res<SceneArgs>,
) {
    if !state.browser {
        return;
    }
    let mut changed = false;
    for (key, class) in [
        (KeyCode::Digit1, 0),
        (KeyCode::Digit2, 1),
        (KeyCode::Digit3, 2),
        (KeyCode::Digit4, 3),
        (KeyCode::Digit5, 4),
        (KeyCode::Digit6, 5),
    ] {
        if keys.just_pressed(key) {
            state.class = class;
            changed = true;
        }
    }
    if keys.just_pressed(KeyCode::KeyG) {
        state.male = !state.male;
        changed = true;
    }
    if keys.just_pressed(KeyCode::BracketLeft) {
        state.face_row = state.face_row.saturating_sub(1);
        changed = true;
    }
    if keys.just_pressed(KeyCode::BracketRight) {
        state.face_row += 1;
        changed = true;
    }
    if keys.just_pressed(KeyCode::Comma) {
        state.hair_row = state.hair_row.saturating_sub(1);
        changed = true;
    }
    if keys.just_pressed(KeyCode::Period) {
        state.hair_row += 1;
        changed = true;
    }
    if keys.just_pressed(KeyCode::Space) {
        state.anim = state.anim.wrapping_add(1);
        state.anim_dirty = true;
    }
    if keys.just_pressed(KeyCode::Backspace) {
        state.anim = state.anim.saturating_sub(1);
        state.anim_dirty = true;
    }
    // Hair colour is a `HairColorInfo` row that names a 1x1 detail texture.
    // `None` keeps the NIF's own detail (`25detail`), `C`/`V` cycle the rows
    // and wrap back to the authored default.
    let colors = shn.hair_color_count();
    if keys.just_pressed(KeyCode::KeyC) {
        state.hair_color = match state.hair_color {
            None => (colors > 0).then_some(0),
            Some(row) if row + 1 < colors => Some(row + 1),
            Some(_) => None,
        };
        state.rebuild = true;
    }
    if keys.just_pressed(KeyCode::KeyV) {
        state.hair_color = match state.hair_color {
            None => colors.checked_sub(1),
            Some(0) => None,
            Some(row) => Some(row - 1),
        };
        state.rebuild = true;
    }

    if changed {
        select_class(&shn, &args, &mut state);
    }
}

/// Test hook: `--toggle-sex-frame N` runs the same selection change as the `G`
/// key at frame N, so the rebuild path can be captured reproducibly. Without
/// it the interactive path could only be checked by hand.
fn toggle_sex_at_frame(
    mut frame: Local<u32>,
    args: Res<SceneArgs>,
    shn: Res<ShnGameData>,
    mut state: ResMut<PreviewState>,
) {
    if !state.browser {
        return;
    }
    *frame += 1;
    if args.toggle_sex_frame == Some(*frame) {
        state.male = !state.male;
        select_class(&shn, &args, &mut state);
    }
}

/// Apply a class or sex change. The body comes from `ChrBasicEquip`
/// (`MSetNo`/`FSetNo`); the face and hair indices are clamped to the rows the
/// new class and sex actually have.
/// The class folder ships its own KFM (`Fighter-m.kfm`, `Archer-f.kfm`; the
/// Fighter folders use lower case). Picking it on a class or sex change keeps
/// the animation authored for that body instead of the first `--kfm`.
fn class_kfm(dir: &Path) -> Option<PathBuf> {
    let stem = dir.file_name()?.to_str()?;
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            let is_kfm = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("kfm"));
            let same_name = path
                .file_stem()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.eq_ignore_ascii_case(stem));
            is_kfm && same_name
        })
}

fn select_class(shn: &ShnGameData, args: &SceneArgs, state: &mut PreviewState) {
    let name = format!(
        "{}-{}",
        CLASS_NAMES[state.class],
        if state.male { "m" } else { "f" }
    );
    if let Some(nif) = shn.class_body(&args.client, &name) {
        state.nif = nif;
    }
    let class_dir = state
        .nif
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    // The class folder ships the KFM authored for its own body and stand clip
    // (`Fighter-m.kfm`, `Archer-f.kfm`; Fighter uses lower case). Keeping the
    // first `--kfm` would drive every later class with the wrong manifest.
    state.kfm = class_kfm(&class_dir);
    let face_count = shn.face_row_count();
    let hair_count = shn.hair_rows_for(&class_dir).len();
    state.face_row = state.face_row.min(face_count.saturating_sub(1));
    state.hair_row = state.hair_row.min(hair_count.saturating_sub(1));
    state.rebuild = true;
}

fn apply_animation(mut state: ResMut<PreviewState>, mut playback: ResMut<KfmPlayback>) {
    let Some(controller) = playback.controller.as_mut() else {
        return;
    };
    if !state.anim_dirty {
        // Keep the shown index in sync with the clip the controller actually
        // plays, including transitions the KFM triggers on its own.
        if let Some(index) = controller
            .kfm
            .animations
            .iter()
            .position(|animation| animation.event_code == controller.current_code)
        {
            state.anim = index;
        }
        return;
    }
    state.anim_dirty = false;
    let count = controller.kfm.animations.len();
    if count == 0 {
        return;
    }
    let index = state.anim % count;
    let animation = &controller.kfm.animations[index];
    let code = animation.event_code;
    let name = animation.kf_file_name.clone();
    if controller.transition_to(code) {
        println!("anim {index} -> {code} {name}");
    }
}

fn update_preview_title(
    state: Res<PreviewState>,
    shn: Res<ShnGameData>,
    playback: Res<KfmPlayback>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if !state.browser {
        return;
    }
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    let lines = preview_status_lines(&state, &shn, &playback);
    let keys = "1-6 class  G sex  [ ] face  , . hair  C V color  Space anim  F1 menu";
    window.title = format!("{} | {keys}", lines.join(" | "));
}

#[derive(Component)]
struct PreviewPanel;

/// Always-visible selection panel for the browser. The window title repeats
/// the same state, but it is clipped by the OS and invisible in screenshots.
fn setup_preview_panel(mut commands: Commands, state: Res<PreviewState>) {
    if !state.browser {
        return;
    }
    commands.spawn((
        PreviewPanel,
        Text::new(""),
        TextFont {
            font_size: bevy::text::FontSize::Px(14.0),
            ..default()
        },
        TextColor(Color::srgb(0.92, 0.94, 0.98)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(12.0),
            left: Val::Px(12.0),
            padding: UiRect::all(Val::Px(10.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.55)),
    ));
}

fn update_preview_panel(
    state: Res<PreviewState>,
    shn: Res<ShnGameData>,
    playback: Res<KfmPlayback>,
    mut panels: Query<&mut Text, With<PreviewPanel>>,
) {
    if !state.browser {
        return;
    }
    let lines = preview_status_lines(&state, &shn, &playback);
    let body = format!(
        "{}\n\n1-6  class      G  sex\n[ ]  face       , .  hair\nC V  hair color Space  anim\nF1   menu",
        lines.join("\n")
    );
    for mut text in &mut panels {
        **text = body.clone();
    }
}

/// One line per selection, shared by the window title and the on-screen panel.
fn preview_status_lines(
    state: &PreviewState,
    shn: &ShnGameData,
    playback: &KfmPlayback,
) -> Vec<String> {
    let class_dir = state.nif.parent().unwrap_or_else(|| Path::new("."));
    let hair_rows = shn.hair_rows_for(class_dir);
    let hair = hair_rows
        .get(state.hair_row)
        .map(|&row| shn.hair_row_label(row))
        .unwrap_or_else(|| "-".to_string());
    let face = shn.face_row_label(state.face_row);
    let color = match state.hair_color {
        Some(row) => shn.hair_color_label(row),
        None => "authored".to_string(),
    };
    let anim = playback
        .controller
        .as_ref()
        .and_then(|controller| {
            controller
                .kfm
                .animations
                .get(state.anim % controller.kfm.animations.len().max(1))
        })
        .map(|animation| format!("{} {}", animation.event_code, animation.kf_file_name))
        .unwrap_or_else(|| "-".to_string());
    vec![
        format!(
            "{} {}",
            CLASS_NAMES[state.class],
            if state.male { "m" } else { "f" }
        ),
        format!("face  {}  {}", state.face_row, face),
        format!("hair  {}  {}", state.hair_row, hair),
        format!("color {color}"),
        format!("anim  {anim}"),
    ]
}

fn transformed_bounds(matrix: Mat4, min: Vec3, max: Vec3) -> (Vec3, Vec3) {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for corner in 0..8 {
        let point = Vec3::new(
            if corner & 1 == 0 { min.x } else { max.x },
            if corner & 2 == 0 { min.y } else { max.y },
            if corner & 4 == 0 { min.z } else { max.z },
        );
        let world = matrix.transform_point3(point);
        lo = lo.min(world);
        hi = hi.max(world);
    }
    (lo, hi)
}

fn audit_placement(
    path: &str,
    index: usize,
    parts: &[CachedPart],
    placement: &Transform,
    terrain: Option<&TerrainSampler>,
) {
    let placement_matrix = placement.to_matrix();
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for part in parts {
        let matrix = if part.skin.is_some() {
            placement_matrix
        } else {
            placement_matrix * part.parent_world
        };
        let (part_min, part_max) =
            transformed_bounds(matrix, part.local_min, part.local_max);
        min = min.min(part_min);
        max = max.max(part_max);
    }
    if !min.is_finite() {
        return;
    }
    let map_x = placement.translation.x;
    let map_y = -placement.translation.z;
    let ground = terrain
        .and_then(|sampler| sampler.height_at(map_x, map_y))
        .unwrap_or(placement.translation.y);
    let delta = min.y - ground;
    let origin = placement.translation.y;
    let origin_delta = origin - ground;
    println!(
        "audit {path} #{index} map=({map_x:.1},{map_y:.1}) origin={origin:.1} odelta={origin_delta:.1} min=({:.1},{:.1},{:.1}) max=({:.1},{:.1},{:.1}) ground={ground:.1} delta={delta:.1}",
        min.x, min.y, min.z, max.x, max.y, max.z
    );
}

fn prop_bounds(parts: &[CachedPart], meshes: &Assets<Mesh>) -> Option<(Vec3, f32)> {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    let mut found = false;
    for part in parts {
        let Some(mesh) = meshes.get(&part.mesh) else {
            continue;
        };
        let Some(aabb) = mesh.get_aabb() else {
            continue;
        };
        let (scale, _, _) = part.parent_world.to_scale_rotation_translation();
        let radius = aabb.half_extents.length() * scale.abs().max_element().max(1.0);
        let center = part.parent_world.transform_point3(aabb.center.into());
        min = min.min(center - Vec3::splat(radius));
        max = max.max(center + Vec3::splat(radius));
        found = true;
    }
    found.then(|| {
        let center = (min + max) * 0.5;
        let radius = (max - min).length() * 0.5;
        (center, radius.max(1.0))
    })
}

/// World-space AABB of every part of an instance, in Bevy space. Uses the
/// rendered mesh AABBs (always present) instead of the audit-only
/// `local_min`/`local_max`, and mirrors `audit_placement`: skinned parts use
/// the placement matrix alone, rigid parts also apply `parent_world`.
fn prop_aabb(parts: &[CachedPart], meshes: &Assets<Mesh>, placement: Mat4) -> Option<(Vec3, Vec3)> {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    let mut found = false;
    for part in parts {
        let Some(mesh) = meshes.get(&part.mesh) else {
            continue;
        };
        let Some(aabb) = mesh.get_aabb() else {
            continue;
        };
        let world = if part.skin.is_some() {
            placement
        } else {
            placement * part.parent_world
        };
        let local_min: Vec3 = (aabb.center - aabb.half_extents).into();
        let local_max: Vec3 = (aabb.center + aabb.half_extents).into();
        let (lo, hi) = transformed_bounds(world, local_min, local_max);
        if std::env::var_os("NIF_TRACE_PARTS").is_some() {
            let (_, _, translation) = world.to_scale_rotation_translation();
            println!(
                "PART size=({:.0},{:.0},{:.0}) local=({:.0},{:.0},{:.0})..({:.0},{:.0},{:.0}) world_t=({:.0},{:.0},{:.0}) skin={}",
                hi.x - lo.x, hi.y - lo.y, hi.z - lo.z,
                local_min.x, local_min.y, local_min.z,
                local_max.x, local_max.y, local_max.z,
                translation.x, translation.y, translation.z,
                part.skin.is_some()
            );
        }
        min = min.min(lo);
        max = max.max(hi);
        found = true;
    }
    found.then(|| (min, max))
}

/// Bakes the upward-facing triangles of a GroundObject instance into the
/// walkable height index. Vertex positions already include `geom.av`
/// (MeshBuilder::add_geometry), so only `parent_world` and the instance
/// `placement` are still needed to reach Bevy world space.
fn bake_walkable_parts(
    parts: &[CachedPart],
    meshes: &Assets<Mesh>,
    placement: Mat4,
    ground: &mut map::WalkableGround,
) {
    for part in parts {
        if part.skin.is_some() {
            continue;
        }
        let Some(mesh) = meshes.get(&part.mesh) else {
            continue;
        };
        let Some(VertexAttributeValues::Float32x3(vertices)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            continue;
        };
        let Some(Indices::U32(indices)) = mesh.indices() else {
            continue;
        };
        let world = placement * part.parent_world;
        for tri in indices.chunks_exact(3) {
            let vertex = |index: u32| -> Option<[f32; 3]> {
                let local = Vec3::from_array(*vertices.get(index as usize)?);
                let world_pos = world.transform_point3(local);
                Some([world_pos.x, world_pos.y, world_pos.z])
            };
            if let (Some(a), Some(b), Some(c)) =
                (vertex(tri[0]), vertex(tri[1]), vertex(tri[2]))
            {
                ground.add_triangle(a, b, c);
            }
        }
    }
}

/// Decoration is intentionally walk-through in the original (grass, flowers,
/// butterflies, small stones, banners). Everything else above a modest size
/// becomes a collider; the SHBD already blocks the massive props, this layer
/// fills the gaps where a real model stands on a walkable bit.
fn prop_is_collider(path: &str, min: Vec3, max: Vec3) -> bool {
    let lower = path.to_ascii_lowercase();
    const DECOR: &[&str] = &[
        "grass", "flower", "butter", "buttrerfly", "smallstone", "banner", "rope", "leaf",
        "bush", "weed", "mushroom", "butterfly",
    ];
    if DECOR.iter().any(|tag| lower.contains(tag)) {
        return false;
    }
    let size = max - min;
    // A low bar: the name blacklist is the primary decoration filter, this
    // only drops the tiny leftovers so a pebble never becomes a wall.
    size.x.max(size.z) >= 100.0 || size.y >= 250.0
}

fn spawn_nif_instance(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    roots: &[PathBuf],
    path: &str,
    transform: Transform,
    prefer_client: &HashSet<String>,
    lit: bool,
    water: bool,
    sky_target: Option<Vec3>,
    sky_scale: Option<f32>,
    cache: &mut HashMap<String, CachedNif>,
    audit: Option<&TerrainSampler>,
    placement_index: usize,
    colliders: Option<&mut Vec<PropCollider>>,
    walkable: Option<&mut map::WalkableGround>,
    allow_aabb_fallback: bool,
    // `(shbd, block_width, block_height)` for prop instances. Props whose
    // centre is already blocked by the SHBD need no extra collider; adding
    // one only widens the blocked area (the lantern symptom).
    shbd_check: Option<(&map::Shbd, f32, f32)>,
) {
    if std::env::var_os("NIF_SKIP_ELDERIN").is_some()
        && path
            .to_ascii_lowercase()
            .ends_with("elderinground.nif")
    {
        return;
    }
    if std::env::var_os("NIF_SKIP_HORSE1").is_some()
        && path.to_ascii_lowercase().ends_with("horse1.nif")
    {
        return;
    }
    if let Some(only) = std::env::var_os("NIF_ONLY") {
        let path_lower = path.to_ascii_lowercase();
        let matches = only
            .to_string_lossy()
            .split(',')
            .map(|part| part.trim().to_ascii_lowercase())
            .filter(|part| !part.is_empty())
            .any(|part| path_lower.contains(&part));
        if !matches {
            return;
        }
    }

    let sky = sky_target.is_some();
    let cache_key = format!("{water}:{sky}:{path}");
    let (parts, animation, volumes) = if let Some(cached) = cache.get(&cache_key) {
        cached.clone()
    } else {
        let Some(nif_path) = resolve_client_path_roots(roots, path, prefer_client) else {
            eprintln!("missing map nif {path}");
            return;
        };
        println!("nif: {}", nif_path.display());
        let Ok(data) = std::fs::read(&nif_path) else {
            eprintln!("read {} failed", nif_path.display());
            return;
        };
        let nif = match fiesta_nif::parse(&data) {
            Ok(nif) => nif,
            Err(err) => {
                eprintln!("parse {} failed: {err}", nif_path.display());
                return;
            }
        };
        let built = build_nif_parts(
            meshes,
            materials,
            images,
            animations,
            &nif,
            &nif_path,
            roots,
            lit && !sky,
            water,
            sky,
        );
        cache.insert(cache_key, built.clone());
        built
    };

    let placement_transform = if let Some(target) = sky_target {
        let (center, radius) = prop_bounds(&parts, meshes).unwrap_or((Vec3::ZERO, 1.0));
        let scale = sky_scale
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(90_000.0 / radius.max(1.0));
        let rotation = rot_z_up();
        let offset = rotation * (center * scale);
        let translation = target - offset;
        println!(
            "sky: {path} center=({:.0},{:.0},{:.0}) radius={radius:.0} scale={scale:.3} target=({:.0},{:.0},{:.0})",
            center.x, center.y, center.z, target.x, target.y, target.z
        );
        Transform {
            translation,
            rotation,
            scale: Vec3::splat(scale),
        }
    } else {
        transform.clone()
    };
    let placement = placement_transform.to_matrix();
    // Only real ground geometry becomes walkable, not the sky dome (which is
    // re-positioned above) or the water planes.
    if let Some(ground) = walkable {
        if !sky && !water {
            bake_walkable_parts(&parts, meshes, placement, ground);
        }
    }
    if let Some(colliders) = colliders {
        // The SHBD is authoritative where it blocks. Only props standing on
        // a walkable bit need a 3D collider, and only those get one.
        let already_blocked = shbd_check.is_some_and(|(shbd, bw, bh)| {
            shbd.blocked_world(
                placement_transform.translation.x,
                -placement_transform.translation.z,
                bw,
                bh,
            ) == Some(true)
        });
        if !already_blocked {
            // Authored NiCollisionData volumes win: they are the shapes the
            // level designer meant (e.g. ship_post.nif is ~33 wide instead
            // of a bloated render AABB).
            if !sky && !water {
                for volume in &volumes {
                    let (min, max) = transformed_bounds(placement, volume.min, volume.max);
                    if std::env::var_os("NIF_TRACE_VOLUMES").is_some() {
                        let size = max - min;
                        println!(
                            "volume {path} size=({:.0},{:.0},{:.0})",
                            size.x, size.y, size.z
                        );
                    }
                    colliders.push(PropCollider { min, max });
                }
            }
            // Props without any authored volume fall back to the render AABB.
            // Ground objects never do: their AABB spans the whole map.
            if allow_aabb_fallback && volumes.is_empty() {
                if let Some((min, max)) = prop_aabb(&parts, meshes, placement) {
                    if prop_is_collider(path, min, max) {
                        if std::env::var_os("NIF_TRACE_COLLIDERS").is_some() {
                            let size = max - min;
                            println!(
                                "collider {path} size=({:.0},{:.0},{:.0})",
                                size.x, size.y, size.z
                            );
                        }
                        colliders.push(PropCollider { min, max });
                    }
                }
            }
        }
    }
    if placement_index != usize::MAX
        && std::env::var_os("NIF_AUDIT_PLACEMENTS").is_some()
    {
        audit_placement(path, placement_index, &parts, &placement_transform, audit);
    }
    let has_animation = animation.is_some();
    if std::env::var_os("NIF_TRACE_INSTANCES").is_some()
        && path.to_ascii_lowercase().contains("horse")
    {
        println!(
            "instance {path} parts={} animation={:?}",
            parts.len(),
            animation
                .as_ref()
                .map(|animation| Arc::as_ptr(animation) as usize)
        );
        for part in &parts {
            println!(
                "  part mesh={:?} skin={} parent={:?}",
                part.mesh.id(),
                part.skin.is_some(),
                part.parent_world.w_axis
            );
        }
    }
    let mut rigid = Vec::new();
    let mut skinned = Vec::new();
    for part in parts {
        let animated_skin = if has_animation && part.skin.is_some() {
            meshes.get(&part.mesh).cloned()
        } else {
            None
        };
        let is_skinned = animated_skin.is_some();
        let mesh = animated_skin
            .map(|mesh| meshes.add(mesh))
            .unwrap_or_else(|| part.mesh.clone());
        if std::env::var_os("NIF_TRACE_INSTANCES").is_some()
            && path.to_ascii_lowercase().contains("horse")
        {
            println!(
                "  spawned part mesh={:?} skin={}",
                mesh.id(),
                part.skin.is_some()
            );
        }
        let entity_transform = if part.skin.is_some() {
            placement_transform.clone()
        } else {
            placement_transform.clone() * transform_from_matrix(part.parent_world)
        };
        let entity = commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(part.material),
                entity_transform,
            ))
            .id();
        if sky_target.is_some() {
            commands
                .entity(entity)
                .insert(NotShadowCaster)
                .insert(RenderLayers::layer(1));
        }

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
            path: path.to_string(),
            placement,
            rigid,
            skinned,
            animation,
        });
    }
}

fn transform_from_matrix(matrix: Mat4) -> Transform {
    let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
    Transform {
        translation,
        rotation,
        scale,
    }
}

fn av_matrix(av: &AvObject) -> Mat4 {
    let m = av.rotation.m;
    let rotation = Mat3::from_cols_array(&[
        m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8],
    ]);
    let quat = Quat::from_mat3(&rotation).normalize();
    let scale = if av.scale.is_finite() && av.scale.abs() > 1e-8 {
        av.scale
    } else {
        1.0
    };
    Mat4::from_scale_rotation_translation(
        Vec3::splat(scale),
        quat,
        Vec3::new(av.translation.x, av.translation.y, av.translation.z),
    )
}

fn vertex_color_mode_props(nif: &Nif, props: &[i32]) -> Option<u32> {
    for &prop in props {
        if let Some(Block::VertexColor(color)) = block_ref(nif, prop) {
            return Some(color.vertex_mode);
        }
    }
    None
}

fn vertex_color_mode_block(nif: &Nif, index: usize) -> Option<u32> {
    match nif.blocks.get(index)? {
        Block::TriShape(geom) => vertex_color_mode_props(nif, &geom.av.properties),
        Block::TriStrips(geom) => vertex_color_mode_props(nif, &geom.av.properties),
        _ => None,
    }
}

fn collect_worlds(
    nif: &Nif,
    index: usize,
    parent: Mat4,
    inherited_vertex_mode: Option<u32>,
    skip: &HashSet<usize>,
    worlds: &mut [Option<Mat4>],
    vertex_modes: &mut [Option<u32>],
) {
    if skip.contains(&index) {
        return;
    }
    let Some(block) = nif.blocks.get(index) else {
        return;
    };
    match block {
        Block::Node(node) => visit_node(
            nif,
            node,
            index,
            parent,
            inherited_vertex_mode,
            skip,
            worlds,
            vertex_modes,
        ),
        Block::BillboardNode(node) => visit_node(
            nif,
            &node.node,
            index,
            parent,
            inherited_vertex_mode,
            skip,
            worlds,
            vertex_modes,
        ),
        Block::LodNode(node) => visit_node(
            nif,
            &node.node,
            index,
            parent,
            inherited_vertex_mode,
            skip,
            worlds,
            vertex_modes,
        ),
        Block::SortAdjustNode(node) => visit_node(
            nif,
            &node.node,
            index,
            parent,
            inherited_vertex_mode,
            skip,
            worlds,
            vertex_modes,
        ),
        Block::TriShape(_) | Block::TriStrips(_) => {
            worlds[index] = Some(parent);
            vertex_modes[index] =
                vertex_color_mode_block(nif, index).or(inherited_vertex_mode);
        }
        _ => {}
    }
}

fn visit_node(
    nif: &Nif,
    node: &fiesta_nif::Node,
    index: usize,
    parent: Mat4,
    inherited_vertex_mode: Option<u32>,
    skip: &HashSet<usize>,
    worlds: &mut [Option<Mat4>],
    vertex_modes: &mut [Option<u32>],
) {
    let world = parent * av_matrix(&node.av);
    worlds[index] = Some(world);
    let vertex_mode =
        vertex_color_mode_props(nif, &node.av.properties).or(inherited_vertex_mode);
    vertex_modes[index] = vertex_mode;
    for &child in &node.children {
        if child < 0 {
            continue;
        }
        let child = child as usize;
        if skip.contains(&child) {
            continue;
        }
        match nif.blocks.get(child) {
            Some(Block::TriShape(_) | Block::TriStrips(_)) => {
                worlds[child] = Some(world);
                vertex_modes[child] = vertex_color_mode_block(nif, child).or(vertex_mode);
            }
            _ => collect_worlds(
                nif,
                child,
                world,
                vertex_mode,
                skip,
                worlds,
                vertex_modes,
            ),
        }
    }
}

fn node_parts(block: &Block) -> Option<(&AvObject, &[i32])> {
    match block {
        Block::Node(node) => Some((&node.av, &node.children)),
        Block::BillboardNode(node) => Some((&node.node.av, &node.node.children)),
        Block::LodNode(node) => Some((&node.node.av, &node.node.children)),
        Block::SortAdjustNode(node) => Some((&node.node.av, &node.node.children)),
        _ => None,
    }
}

fn billboard_ancestor(nif: &Nif, graph: &NodeGraph, node: usize) -> Option<u16> {
    let mut current = Some(node);
    while let Some(index) = current {
        if let Some(Block::BillboardNode(billboard)) = nif.blocks.get(index) {
            return Some(billboard.mode);
        }
        current = graph.parents.get(index).copied().flatten();
    }
    None
}

fn build_node_graph(nif: &Nif) -> NodeGraph {
    let mut graph = NodeGraph {
        parents: vec![None; nif.blocks.len()],
        children: vec![Vec::new(); nif.blocks.len()],
        locals: vec![Mat4::IDENTITY; nif.blocks.len()],
        nodes: vec![false; nif.blocks.len()],
    };
    if nif.blocks.is_empty() {
        return graph;
    }
    collect_node_graph(nif, 0, None, &mut graph);
    graph
}

fn collect_node_graph(
    nif: &Nif,
    index: usize,
    parent: Option<usize>,
    graph: &mut NodeGraph,
) {
    if graph.nodes.get(index).copied().unwrap_or(true) {
        return;
    }
    let Some(block) = nif.blocks.get(index) else {
        return;
    };
    let Some((av, children)) = node_parts(block) else {
        return;
    };

    graph.parents[index] = parent;
    graph.locals[index] = av_matrix(av);
    graph.nodes[index] = true;
    if let Some(parent) = parent {
        graph.children[parent].push(index);
    }

    for &child in children {
        if child < 0 {
            continue;
        }
        let child = child as usize;
        if child == index || child >= nif.blocks.len() {
            continue;
        }
        if node_parts(&nif.blocks[child]).is_some() {
            collect_node_graph(nif, child, Some(index), graph);
        } else {
            graph.parents[child] = Some(index);
        }
    }
}

/// Gamebryo controller cycle: 0x2 reverse (ping-pong), 0x4 clamp, otherwise
/// loop. Both the rail and the look-at target use 0x000c (active + clamp), so
/// they end together at stop_time instead of restarting (D0083).
fn cycle_controller_time(
    time: f32,
    start_time: f32,
    stop_time: f32,
    frequency: f32,
    phase: f32,
    flags: u16,
) -> f32 {
    let mut t = time * frequency.max(1e-6) + phase;
    let span = stop_time - start_time;
    if span > 1e-6 {
        if flags & 0x0004 != 0 {
            t = t.clamp(start_time, stop_time);
        } else if flags & 0x0002 != 0 {
            let period = 2.0 * span;
            let r = (t - start_time).rem_euclid(period);
            t = if r <= span {
                start_time + r
            } else {
                stop_time - (r - span)
            };
        } else {
            t = start_time + (t - start_time).rem_euclid(span);
        }
    }
    t
}

#[cfg(test)]
fn wrap_controller_time(
    time: f32,
    start_time: f32,
    stop_time: f32,
    frequency: f32,
    phase: f32,
) -> f32 {
    cycle_controller_time(time, start_time, stop_time, frequency, phase, 0)
}

fn sane_interpolator_translation(value: Vec3, fallback: Vec3) -> Vec3 {
    if value.is_finite() && value.abs().max_element() < 1.0e20 {
        value
    } else {
        fallback
    }
}

fn sane_interpolator_scale(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value.abs() > 1.0e-8 && value.abs() < 1.0e20 {
        value
    } else {
        fallback
    }
}

fn sane_interpolator_rotation(value: Quat, fallback: Quat) -> Quat {
    if value.is_finite() && value.length_squared() > 1.0e-12 {
        value
    } else {
        fallback
    }
}

fn build_node_animation(nif: &Nif, nif_path: &Path, graph: NodeGraph) -> Option<NodeAnimation> {
    let mut tracks = Vec::new();
    let mut chained = 0usize;
    let mut unsupported = 0usize;

    for block in &nif.blocks {
        match block {
            Block::TransformController(controller) | Block::KeyframeController(controller) => {
                let legacy_keyframe = matches!(block, Block::KeyframeController(_));
                if controller.base.next >= 0 {
                    chained += 1;
                }
                let target = controller.base.target;
                if target < 0 {
                    unsupported += 1;
                    continue;
                }
                let target = target as usize;
                if !graph.nodes.get(target).copied().unwrap_or(false) {
                    eprintln!(
                        "node animation: {} target {target} is not a supported node",
                        nif_path.display()
                    );
                    unsupported += 1;
                    continue;
                }

                let (base_translation, base_rotation, base_scale, data_ref) =
                    if legacy_keyframe {
                        let Some((av, _)) = nif.blocks.get(target).and_then(node_parts) else {
                            unsupported += 1;
                            continue;
                        };
                        let (scale, rotation, translation) =
                            av_matrix(av).to_scale_rotation_translation();
                        (translation, rotation, scale.x, controller.interpolator)
                    } else {
                        let interpolator = match block_ref(nif, controller.interpolator) {
                            Some(Block::TransformInterpolator(interpolator)) => interpolator,
                            Some(Block::BSplineCompTransformInterpolator(_)) => {
                                eprintln!(
                                    "node animation: {} uses an unsupported BSpline interpolator",
                                    nif_path.display()
                                );
                                unsupported += 1;
                                continue;
                            }
                            _ => {
                                unsupported += 1;
                                continue;
                            }
                        };
                        // Some Fiesta controllers store FLT_MAX sentinels in
                        // the interpolator's static transform when only one
                        // channel is animated (sea.nif is the known case).
                        // Fall back per channel to the target node's static
                        // transform instead of collapsing the mesh.
                        let (static_scale, static_rotation, static_translation) = nif
                            .blocks
                            .get(target)
                            .and_then(node_parts)
                            .map(|(av, _)| av_matrix(av).to_scale_rotation_translation())
                            .unwrap_or((Vec3::ONE, Quat::IDENTITY, Vec3::ZERO));

                        let translation = sane_interpolator_translation(
                            Vec3::new(
                                interpolator.translation.x,
                                interpolator.translation.y,
                                interpolator.translation.z,
                            ),
                            static_translation,
                        );
                        let scale =
                            sane_interpolator_scale(interpolator.scale, static_scale.x);
                        let rotation = sane_interpolator_rotation(
                            skin::quat_from_wxyz(interpolator.rotation),
                            static_rotation,
                        );

                        (translation, rotation, scale, interpolator.data)
                    };

                let mut translations = Vec::new();
                let mut rotations = Vec::new();
                let mut euler_rotations = Vec::new();
                let mut scales = Vec::new();
                if let Some(Block::TransformData(data)) = block_ref(nif, data_ref) {
                    translations = data.translations.clone();
                    rotations = data.quaternion_keys.clone();
                    euler_rotations = data.xyz_rotations.clone();
                    scales = data.scales.clone();
                }

                tracks.push(NodeTrack {
                    node: target,
                    base_translation,
                    base_rotation,
                    base_scale,
                    translations,
                    rotations,
                    euler_rotations,
                    scales,
                    start_time: controller.base.start_time,
                    stop_time: controller.base.stop_time,
                    frequency: controller.base.frequency,
                    phase: controller.base.phase,
                    cycle_flags: controller.base.flags,
                });
            }
            Block::MultiTargetTransformController(_) => {
                unsupported += 1;
            }
            _ => {}
        }
    }

    if chained > 0 || unsupported > 0 {
        eprintln!(
            "node animation: {} {} chained and {} unsupported controller(s) skipped",
            nif_path.display(),
            chained,
            unsupported
        );
    }
    if tracks.is_empty() {
        return None;
    }

    println!(
        "node animation: {} tracks={} nodes={}",
        nif_path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default(),
        tracks.len(),
        graph.nodes.iter().filter(|&&is_node| is_node).count()
    );

    Some(NodeAnimation {
        parents: graph.parents,
        children: graph.children,
        locals: graph.locals,
        tracks,
    })
}

fn nif_vec3(v: &fiesta_nif::Vec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

/// Collects every `NiCollisionData` that actually carries a bounding volume
/// (`use_abv == 1`, i.e. `bounding_volume.is_some()`; `mode=0/3` have no
/// volume bytes at all). Volumes live in the local space of `cd.target`, so
/// `worlds[target]` is the matrix that brings them into NIF root space.
fn collect_collision_volumes(nif: &Nif, worlds: &[Option<Mat4>]) -> Vec<CollisionVolume> {
    let mut out = Vec::new();
    for block in &nif.blocks {
        let Block::CollisionData(cd) = block else {
            continue;
        };
        let Some(bv) = cd.bounding_volume.as_ref() else {
            continue;
        };
        let Some(world) = worlds.get(cd.target.max(0) as usize).copied().flatten() else {
            continue;
        };
        volume_aabb(bv, world, &mut out, 0);
    }
    out
}

/// Reduces a (possibly nested union) bounding volume to a world AABB by
/// transforming its corner points. Half-spaces are unbounded and skipped.
fn volume_aabb(
    bv: &BoundingVolume,
    world: Mat4,
    out: &mut Vec<CollisionVolume>,
    depth: usize,
) {
    if depth > 8 {
        return;
    }
    let mut points: Vec<Vec3> = Vec::new();
    match bv.kind {
        0 => {
            if let Some((center, radius)) = &bv.sphere {
                let c = nif_vec3(center);
                for sx in [-*radius, *radius] {
                    for sy in [-*radius, *radius] {
                        for sz in [-*radius, *radius] {
                            points.push(c + Vec3::new(sx, sy, sz));
                        }
                    }
                }
            }
        }
        1 => {
            if let Some((center, axes, extent)) = &bv.box_bv {
                let c = nif_vec3(center);
                let ax = [nif_vec3(&axes[0]), nif_vec3(&axes[1]), nif_vec3(&axes[2])];
                for sx in [-1.0, 1.0] {
                    for sy in [-1.0, 1.0] {
                        for sz in [-1.0, 1.0] {
                            points.push(
                                c + ax[0] * extent.x * sx
                                    + ax[1] * extent.y * sy
                                    + ax[2] * extent.z * sz,
                            );
                        }
                    }
                }
            }
        }
        2 => {
            if let Some((center, _origin, extent, radius)) = &bv.capsule {
                let c = nif_vec3(center);
                let d = extent + radius;
                for sx in [-d, d] {
                    for sy in [-d, d] {
                        for sz in [-d, d] {
                            points.push(c + Vec3::new(sx, sy, sz));
                        }
                    }
                }
            }
        }
        4 => {
            for child in &bv.union_bv {
                volume_aabb(child, world, out, depth + 1);
            }
            return;
        }
        _ => {}
    }
    if points.is_empty() {
        return;
    }
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for point in points {
        let w = world.transform_point3(point);
        min = min.min(w);
        max = max.max(w);
    }
    out.push(CollisionVolume { min, max });
}

#[derive(Clone)]
struct CachedPart {
    name: String,
    mesh: Handle<Mesh>,
    material: Handle<MapMaterial>,
    parent_world: Mat4,
    node: usize,
    base_positions: Vec<[f32; 3]>,
    base_normals: Vec<[f32; 3]>,
    skin: Option<SkinPart>,
    local_min: Vec3,
    local_max: Vec3,
}

fn build_nif_parts(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    lit: bool,
    water: bool,
    sky: bool,
) -> CachedNif {
    let skip = lod_skip_set(nif);
    let graph = build_node_graph(nif);
    let has_skins = nif.blocks.iter().any(|block| match block {
        Block::TriShape(geom) | Block::TriStrips(geom) => geom.skin >= 0,
        _ => false,
    });
    let skeleton = has_skins.then(|| build_skeleton(nif));
    let audit_placements = std::env::var_os("NIF_AUDIT_PLACEMENTS").is_some();
    let mut out = Vec::new();
    let mut morph_controllers = HashMap::new();
    let mut uv_controllers = HashMap::new();
    let mut alpha_controllers = HashMap::new();
    for (controller_index, block) in nif.blocks.iter().enumerate() {
        match block {
            Block::GeomMorpherController(controller) if controller.base.target >= 0 => {
                morph_controllers.insert(controller.base.target as usize, controller_index);
            }
            Block::TextureTransformController(controller) if controller.base.target >= 0 => {
                uv_controllers.insert(controller.base.target as usize, controller_index);
            }
            Block::AlphaController(controller) if controller.base.target >= 0 => {
                alpha_controllers.insert(controller.base.target as usize, controller_index);
            }
            _ => {}
        }
    }
    let mut worlds = vec![None; nif.blocks.len()];
    let mut vertex_modes = vec![None; nif.blocks.len()];
    if !nif.blocks.is_empty() {
        collect_worlds(
            nif,
            0,
            Mat4::IDENTITY,
            None,
            &skip,
            &mut worlds,
            &mut vertex_modes,
        );
    }

    for (index, block) in nif.blocks.iter().enumerate() {
        if skip.contains(&index) {
            if std::env::var_os("NIF_TRACE_SKIP_PARTS").is_some() {
                eprintln!("skip part {index}: LOD/visibility skip");
            }
            continue;
        }
        if let Block::TriShape(geom) | Block::TriStrips(geom) = block {
            if geom.av.flags & 0x0001 != 0
                && std::env::var_os("NIF_KEEP_CULLED").is_none()
            {
                if std::env::var_os("NIF_TRACE_SKIP_PARTS").is_some() {
                    eprintln!("skip part {index} {}: APP_CULLED", geom.av.base.name);
                }
                continue;
            }
        }

        let (geom, geometry, triangles_ref, strips_ref) = match block {
            Block::TriShape(geom) => {
                let Some(Block::TriShapeData(data)) = block_ref(nif, geom.data) else {
                    continue;
                };
                (geom, &data.geom, Some(data.triangles.as_slice()), None)
            }
            Block::TriStrips(geom) => {
                let Some(Block::TriStripsData(data)) = block_ref(nif, geom.data) else {
                    continue;
                };
                (
                    geom,
                    &data.geom,
                    None,
                    Some((data.strip_lengths.as_slice(), data.points.as_slice())),
                )
            }
            _ => continue,
        };

        let mut builder = MeshBuilder::default();
        let skinned_geometry = geom.skin >= 0;
        let base = builder.add_geometry(geometry, &geom.av, !skinned_geometry);
        if skinned_geometry && std::env::var_os("NIF_TRACE_BOUNDS").is_some() {
            if let Some((min, max)) = builder.bounds() {
                println!(
                    "skin bounds {}: min=({:.1},{:.1},{:.1}) max=({:.1},{:.1},{:.1}) geom_t=({:.1},{:.1},{:.1})",
                    geom.av.base.name,
                    min.x,
                    min.y,
                    min.z,
                    max.x,
                    max.y,
                    max.z,
                    geom.av.translation.x,
                    geom.av.translation.y,
                    geom.av.translation.z
                );
            }
        }
        if let Some(tris) = triangles_ref {
            builder.add_triangles(base, tris);
        } else if let Some((lengths, points)) = strips_ref {
            builder.add_strips(base, lengths, points);
        }

        let MeshBuilder {
            positions,
            normals,
            uvs,
            uvs1,
            indices,
        } = builder;

        if positions.is_empty() {
            continue;
        }

        let vertex_count = positions.len();
        let mut normals = normals;
        if normals.len() != vertex_count {
            normals = vec![[0.0, 0.0, 1.0]; vertex_count];
        }
        let mut uvs = uvs;
        if uvs.len() != vertex_count {
            uvs = vec![[0.0, 0.0]; vertex_count];
        }
        let mut uvs1 = uvs1;
        if uvs1.len() != vertex_count {
            uvs1 = uvs.clone();
        }

        let base_desc = find_texture_desc(nif, geom);
        let detail_desc = find_detail_texture_desc(nif, geom);
        let base_texture =
            base_desc.and_then(|desc| load_texture_desc(nif, nif_path, roots, desc));
        let detail_texture =
            detail_desc.and_then(|desc| load_texture_desc(nif, nif_path, roots, desc));
        let base_uv_set = base_desc.map(|desc| desc.uv_set).unwrap_or(0);
        let detail_uv_set = detail_desc.map(|desc| desc.uv_set).unwrap_or(0);
        if base_uv_set != 0 {
            println!(
                "base texture uses UV{base_uv_set}: {}",
                nif_path.display()
            );
        }
        let has_base = base_texture.is_some();
        let has_detail = detail_texture.is_some();

        let vertex_mode = vertex_color_mode_props(nif, &geom.av.properties)
            .or(vertex_modes[index]);
        let use_vertex_colors = vertex_mode.map(|mode| mode != 0).unwrap_or(true);
        let vertex_color_values = vertex_colors(geometry);
        let has_vertex_colors = use_vertex_colors && vertex_color_values.is_some();
        let colors = if use_vertex_colors {
            vertex_color_values.unwrap_or_else(|| vec![[1.0, 1.0, 1.0, 1.0]; vertex_count])
        } else {
            vec![[1.0, 1.0, 1.0, 1.0]; vertex_count]
        };
        let color_first = colors.first().copied().unwrap_or([0.0; 4]);
        let uv_first = uvs.first().copied().unwrap_or([0.0, 0.0]);
        let uv_last = uvs.last().copied().unwrap_or([0.0, 0.0]);
        let morph_base_positions = morph_controllers
            .contains_key(&index)
            .then(|| positions.clone());
        let base_positions = positions.clone();
        let base_normals = normals.clone();
        let skin = skeleton
            .as_ref()
            .and_then(|_| build_skin_part(nif, geom, vertex_count));
        let (local_min, local_max) = if audit_placements {
            match (skin.as_ref(), skeleton.as_ref()) {
                (Some(skin), Some(skeleton)) => {
                    let (bind_positions, _) =
                        skin_positions(skin, &skeleton.worlds, &base_positions, &base_normals);
                    position_bounds(&bind_positions)
                }
                _ => position_bounds(&base_positions),
            }
        } else {
            (Vec3::ZERO, Vec3::ZERO)
        };
        let mut mesh = make_mesh(positions, normals, uvs, indices);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uvs1);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);

        let material = find_material(nif, geom);
        let metal = !sky && lit && looks_like_metal(nif, geom);
        let (reflectance, roughness) = if !sky && lit && water {
            (0.50, 0.18)
        } else if metal {
            (0.55, 0.35)
        } else {
            (0.0, 1.0)
        };
        let material_color = if has_base || has_vertex_colors {
            Color::WHITE
        } else {
            material
                .map(|material| {
                    Color::srgba(
                        material.diffuse.r,
                        material.diffuse.g,
                        material.diffuse.b,
                        material.alpha,
                    )
                })
                .unwrap_or(Color::WHITE)
        };
        let alpha_mode = alpha_mode_for(nif, geom);

        if std::env::var_os("NIF_TRACE_SANCTUARY").is_some()
            && nif_path
                .file_name()
                .map(|name| name.eq_ignore_ascii_case("sanctuary.nif"))
                .unwrap_or(false)
        {
            let source_name = |desc: Option<&fiesta_nif::TexDesc>| {
                desc.and_then(|desc| match block_ref(nif, desc.source) {
                    Some(Block::SourceTexture(source)) => Some(source.file_name.clone()),
                    _ => None,
                })
            };
            println!(
                "sanctuary {}: base={:?} loaded={} detail={:?} loaded={} uv0={:?}..{:?} colors={} use={} mode={:?} first_color={:?} material={:?}",
                geom.av.base.name,
                source_name(base_desc),
                has_base,
                source_name(detail_desc),
                has_detail,
                uv_first,
                uv_last,
                vertex_count,
                use_vertex_colors,
                vertex_mode,
                color_first,
                material_color
            );
        }

        let material = materials.add(MapMaterial {
            base: StandardMaterial {
                base_color_texture: base_texture.map(|image| images.add(image)),
                base_color: material_color,
                unlit: !lit || sky,
                fog_enabled: !sky,
                // Fiesta's exporter writes white specular and gloss 10 on
                // nearly every map material, including foliage. Keep generic
                // map materials diffuse-only, but give water and detected
                // metal a restrained specular response in the lit pass.
                metallic: 0.0,
                perceptual_roughness: roughness,
                reflectance,
                alpha_mode,
                cull_mode: None,
                ..default()
            },
            extension: MapDetail {
                detail_texture: detail_texture.map(|image| images.add(image)),
                params: MapDetailParams {
                    detail_strength: if has_detail { 1.0 } else { 0.0 },
                    detail_uv_set: detail_uv_set.min(1),
                    detail_offset: 0.5,
                    detail_gain: 1.0,
                },
            },
        });

        let Some(parent_world) = worlds[index] else {
            if std::env::var_os("NIF_TRACE_SKIP_PARTS").is_some() {
                eprintln!(
                    "skip part {} {}: no parent world",
                    index, geom.av.base.name
                );
            }
            continue;
        };
        if std::env::var_os("NIF_SKIN_CHECK").is_some() && geom.skin >= 0 {
            if let Some(skeleton) = skeleton.as_ref() {
                skin::check_skin_bind(
                    nif,
                    geom,
                    skeleton,
                    parent_world * av_matrix(&geom.av),
                    &format!("{}:{}", nif_path.display(), geom.av.base.name),
                );
            }
        }
        let mesh_handle = meshes.add(mesh);

        if let Some(base_positions) = morph_base_positions {
            if let Some(&controller_index) = morph_controllers.get(&index) {
                if let Some(Block::GeomMorpherController(controller)) =
                    nif.blocks.get(controller_index)
                {
                    if let Some(morph) = build_morph_animation(
                        nif,
                        controller,
                        mesh_handle.clone(),
                        &base_positions,
                        geometry,
                        &geom.av,
                    ) {
                        animations.morphs.push(morph);
                    }
                }
            }
        }

        if let Some(property_index) = find_texturing_index(nif, geom) {
            if let Some(&controller_index) = uv_controllers.get(&property_index) {
                if let Some(Block::TextureTransformController(controller)) =
                    nif.blocks.get(controller_index)
                {
                    if let Some(track) =
                        FloatTrack::from_interpolator(nif, controller.interpolator, &controller.base)
                    {
                        animations.uvs.push(MapUvAnimation {
                            material: material.clone(),
                            operation: controller.operation,
                            track,
                        });
                    }
                }
            }
        }

        if let Some(material_index) = find_material_index(nif, geom) {
            if let Some(&controller_index) = alpha_controllers.get(&material_index) {
                if let Some(Block::AlphaController(controller)) = nif.blocks.get(controller_index) {
                    if let Some(track) =
                        FloatTrack::from_interpolator(nif, controller.interpolator, &controller.base)
                    {
                        animations.alphas.push(MapAlphaAnimation {
                            material: material.clone(),
                            track,
                        });
                    }
                }
            }
        }

        out.push(CachedPart {
            name: geom.av.base.name.clone(),
            mesh: mesh_handle,
            material,
            parent_world,
            node: graph.parents.get(index).copied().flatten().unwrap_or(0),
            base_positions,
            base_normals,
            skin,
            local_min,
            local_max,
        });
        if std::env::var_os("NIF_TRACE_PARTS").is_some() {
            println!(
                "part {index} {} node={} t=({:.1},{:.1},{:.1})",
                geom.av.base.name,
                graph.parents.get(index).copied().flatten().unwrap_or(0),
                parent_world.w_axis.x,
                parent_world.w_axis.y,
                parent_world.w_axis.z
            );
        }
    }

    let animation = build_node_animation(nif, nif_path, graph).map(Arc::new);
    if std::env::var_os("NIF_SKIN_CHECK").is_some() {
        if let (Some(animation), Some(skeleton)) = (&animation, &skeleton) {
            let worlds = animation.worlds(0.0);
            let mut max = 0.0f32;
            for part in &out {
                if let Some(skin) = &part.skin {
                    for &bone in &skin.bones {
                        if let (Some(world), Some(bind)) =
                            (worlds.get(bone), skeleton.bind_world.get(bone))
                        {
                            max = max.max(skin::identity_deviation(
                                &(*world * bind.inverse()),
                            ));
                        }
                    }
                }
            }
            println!(
                "animation bind {}: max={max:.6}",
                nif_path.display()
            );
            let worlds2 = animation.worlds(2.0);
            let mut rows = Vec::new();
            for part in &out {
                if let Some(skin) = &part.skin {
                    for &bone in &skin.bones {
                        if let (Some(world), Some(bind)) =
                            (worlds2.get(bone), skeleton.bind_world.get(bone))
                        {
                            let name = skeleton
                                .name_to_node
                                .iter()
                                .find(|&(_, &node)| node == bone)
                                .map(|(name, _)| name.as_str())
                                .unwrap_or("?");
                            rows.push((skin::identity_deviation(&(*world * bind.inverse())), name));
                        }
                    }
                }
            }
            rows.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (deviation, name) in rows.iter().take(6) {
                println!("  bone {name}: t2_deviation={deviation:.4}");
            }
        }
    }
    let volumes = collect_collision_volumes(nif, &worlds);
    (out, animation, volumes)
}

fn find_texturing_index(nif: &Nif, geom: &TriGeom) -> Option<usize> {
    for &property in &geom.av.properties {
        if property >= 0 {
            if let Some(Block::Texturing(_)) = block_ref(nif, property) {
                return Some(property as usize);
            }
        }
    }
    None
}

fn transform_vector(av: &AvObject, value: fiesta_nif::Vec3) -> [f32; 3] {
    let m = av.rotation.m;
    let scale = if av.scale.is_finite() && av.scale.abs() > 1e-8 {
        av.scale
    } else {
        1.0
    };
    let x = value.x * scale;
    let y = value.y * scale;
    let z = value.z * scale;
    [
        m[0] * x + m[1] * y + m[2] * z,
        m[3] * x + m[4] * y + m[5] * z,
        m[6] * x + m[7] * y + m[8] * z,
    ]
}

fn build_morph_animation(
    nif: &Nif,
    controller: &fiesta_nif::GeomMorpherController,
    mesh: Handle<Mesh>,
    base_positions: &[[f32; 3]],
    geometry: &GeometryData,
    av: &AvObject,
) -> Option<MapMorph> {
    let Some(Block::MorphData(data)) = block_ref(nif, controller.data) else {
        return None;
    };
    if geometry.vertices.len() < base_positions.len() {
        return None;
    }

    let mut targets = Vec::new();
    for morph in &data.morphs {
        if morph.vectors.len() < base_positions.len() {
            continue;
        }
        let mut target = Vec::with_capacity(base_positions.len());
        for (i, vector) in morph.vectors.iter().take(base_positions.len()).enumerate() {
            let delta = if data.relative_targets != 0 {
                *vector
            } else {
                let base = geometry.vertices[i];
                fiesta_nif::Vec3 {
                    x: vector.x - base.x,
                    y: vector.y - base.y,
                    z: vector.z - base.z,
                }
            };
            target.push(transform_vector(av, delta));
        }
        targets.push(target);
    }

    let tracks: Vec<FloatTrack> = controller
        .interpolators
        .iter()
        .map(|&interpolator| {
            FloatTrack::from_interpolator(nif, interpolator, &controller.base).unwrap_or_default()
        })
        .collect();
    let count = targets.len().min(tracks.len());
    if count == 0 {
        return None;
    }
    targets.truncate(count);
    let tracks = tracks.into_iter().take(count).collect();

    Some(MapMorph {
        mesh,
        base_positions: base_positions.to_vec(),
        targets,
        tracks,
    })
}

fn sync_freefly(freefly: Res<FreeflyState>, mut cameras: Query<&mut FreeCameraState>) {
    if !freefly.is_changed() {
        return;
    }
    for mut state in &mut cameras {
        state.enabled = freefly.0;
    }
}

fn sync_sky_camera(
    main: Query<(&Transform, &Projection), (With<Camera3d>, Without<SkyCamera>)>,
    mut sky: Query<(&mut Transform, &mut Projection), With<SkyCamera>>,
) {
    let Ok((main_transform, main_projection)) = main.single() else {
        return;
    };
    for (mut transform, mut projection) in &mut sky {
        *transform = main_transform.clone();
        *projection = main_projection.clone();
    }
}

fn toggle_freefly(
    keys: Res<ButtonInput<KeyCode>>,
    mut freefly: ResMut<FreeflyState>,
    mut cameras: Query<&mut FreeCameraState, With<Camera3d>>,
    mut cursors: Query<&mut CursorOptions>,
) {
    if !keys.just_pressed(KeyCode::KeyF) {
        return;
    }
    let Ok(mut state) = cameras.single_mut() else {
        return;
    };
    state.enabled = !state.enabled;
    freefly.0 = state.enabled;
    if state.enabled {
        println!("freefly: on (RMB grabs the mouse, M toggles grab)");
    } else {
        if let Ok(mut cursor) = cursors.single_mut() {
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = true;
        }
        println!("freefly: off");
    }
}

fn adjust_sun(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut map_debug: ResMut<MapDebug>,
    mut lights: Query<&mut Transform, With<SunLight>>,
    mut last_print: Local<f32>,
) {
    if !map_debug.lit {
        return;
    }
    let dt = time.delta_secs();
    let mut azimuth = map_debug.sun.z.atan2(map_debug.sun.x);
    let mut elevation = map_debug.sun.y.clamp(-1.0, 1.0).asin();
    let mut changed = false;
    if keys.pressed(KeyCode::ArrowLeft) {
        azimuth += 0.9 * dt;
        changed = true;
    }
    if keys.pressed(KeyCode::ArrowRight) {
        azimuth -= 0.9 * dt;
        changed = true;
    }
    if keys.pressed(KeyCode::ArrowUp) {
        elevation += 0.6 * dt;
        changed = true;
    }
    if keys.pressed(KeyCode::ArrowDown) {
        elevation -= 0.6 * dt;
        changed = true;
    }
    if !changed {
        return;
    }
    elevation = elevation.clamp(0.05, 1.45);
    let direction = Vec3::new(
        elevation.cos() * azimuth.cos(),
        elevation.sin(),
        elevation.cos() * azimuth.sin(),
    )
    .normalize();
    map_debug.sun = direction;
    for mut transform in &mut lights {
        *transform = Transform::from_translation(direction * 10_000.0)
            .looking_at(Vec3::ZERO, Vec3::Y);
    }
    if time.elapsed_secs() - *last_print > 0.25 {
        *last_print = time.elapsed_secs();
        println!(
            "sun: x={:.3} y={:.3} z={:.3}",
            direction.x, direction.y, direction.z
        );
    }
}

fn update_window_title(
    map_debug: Option<Res<MapDebug>>,
    freefly: Res<FreeflyState>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut last: Local<String>,
) {
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    let mut title = String::from("Fiesta");
    if let Some(debug) = &map_debug {
        title.push_str(" | ");
        title.push_str(&debug.label);
        if debug.lit {
            title.push_str(&format!(
                " | sun {:.2},{:.2},{:.2}",
                debug.sun.x, debug.sun.y, debug.sun.z
            ));
        }
    }
    if freefly.0 {
        title.push_str(" | FREE");
    }
    title.push_str(" | F freefly");
    if map_debug.map(|debug| debug.lit).unwrap_or(false) {
        title.push_str(", arrows sun");
    }
    if *last != title {
        window.title = title.clone();
        *last = title;
    }
}

fn animate_map_objects(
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

fn client_root_for_map(map_path: &Path) -> Option<PathBuf> {
    map_path
        .ancestors()
        .find(|path| {
            path.file_name()
                .map(|name| name.eq_ignore_ascii_case("resmap"))
                .unwrap_or(false)
        })
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

fn resolve_client_path_roots(
    roots: &[PathBuf],
    path: &str,
    prefer_client: &HashSet<String>,
) -> Option<PathBuf> {
    let path = path
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_string();
    if prefer_client.contains(&manifest::normalize_asset_path(&path)) {
        for root in roots.iter().rev() {
            let candidate = root.join(&path);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        return None;
    }
    roots
        .iter()
        .map(|root| root.join(&path))
        .find(|candidate| candidate.is_file())
}

/// Authored blink shape and timing. `EyeShape` is visible for ~0.067 s in an
/// authored idle KF (`HednisMan01_Bip01_Idle1.kf`, keys 0.300..0.367 in a 2 s
/// loop). Player stand clips carry no `EyeShape` track, so the browser repeats
/// that authored closure as a marked fallback, expanded into a close/hold/open
/// ramp so the lid moves instead of popping. Every second blink keeps the eye
/// closed longer. Clips with their own `NiVisController` always win.
const BLINK_LOOP: f32 = 4.0;
const BLINK_START: f32 = 0.300;
const BLINK_CLOSE: f32 = 0.120;
const BLINK_HOLD: f32 = 0.067;
const BLINK_HOLD_LONG: f32 = 0.300;
const BLINK_OPEN: f32 = 0.180;

fn blink_alpha(clock: f32) -> f32 {
    let long = ((clock / BLINK_LOOP).floor() as i64) % 2 == 1;
    let hold = if long { BLINK_HOLD_LONG } else { BLINK_HOLD };
    let phase = clock % BLINK_LOOP;
    if phase < BLINK_START {
        return 0.0;
    }
    let t = phase - BLINK_START;
    if t < BLINK_CLOSE {
        return ease(t / BLINK_CLOSE);
    }
    if t < BLINK_CLOSE + hold {
        return 1.0;
    }
    if t < BLINK_CLOSE + hold + BLINK_OPEN {
        return ease(1.0 - (t - BLINK_CLOSE - hold) / BLINK_OPEN);
    }
    0.0
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn animate(
    delta: Res<Time>,
    scene: Option<ResMut<Scene>>,
    mut playback: ResMut<KfmPlayback>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut visibilities: Query<&mut Visibility>,
) {
    // Menu/loading modes run this system slot without a `Scene`; the map
    // actor and the preview both install one (M4.4).
    let Some(mut scene) = scene else { return };
    if !scene.play {
        return;
    }
    let dt = delta.delta_secs();
    scene.blink_clock += dt;

    let pose = if let Some(controller) = playback.controller.as_mut() {
        controller.update(dt)
    } else {
        scene.time += dt;
        let t = scene.time % scene.duration;
        scene.kf.as_ref().map(|kf| eval_kf(kf, t))
    };

    // Print newly appended controller log lines without holding a borrow on
    // the playback resource while writing back the cursor.
    let (new_lines, total) = match playback.controller.as_ref() {
        Some(controller) => (
            controller
                .log
                .get(playback.logged..)
                .unwrap_or(&[])
                .to_vec(),
            controller.log.len(),
        ),
        None => (Vec::new(), playback.logged),
    };
    for line in &new_lines {
        println!("kfm: {line}");
    }
    playback.logged = total;

    let Some(pose) = pose else {
        return;
    };

    // Authored `NiVisController` state of the current clip. Clips without any
    // visibility track (the player stand KFs) fall back to the authored idle
    // blink pattern above.
    let visibility = match playback.controller.as_ref() {
        Some(controller) => controller.current_visibility(),
        None => scene
            .kf
            .as_ref()
            .map(|kf| eval_kf_visibility(kf, scene.time % scene.duration.max(0.01))),
    };
    let blink_hold = std::env::var_os("NIF_BLINK_HOLD").is_some();
    // Screenshot hook: freeze the fallback clock at a given second so the
    // close/hold/open ramp can be captured deterministically.
    let blink_clock = std::env::var("NIF_BLINK_AT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(scene.blink_clock);
    let tracked = visibility.as_ref().is_some_and(|map| !map.is_empty());
    let eye_alpha = if blink_hold {
        1.0
    } else if tracked {
        match visibility
            .as_ref()
            .and_then(|map| map.get("EyeShape"))
            .copied()
            .unwrap_or(false)
        {
            true => 1.0,
            false => 0.0,
        }
    } else {
        blink_alpha(blink_clock)
    };
    if scene.debug && (eye_alpha > 0.5) != scene.eye_visible {
        println!(
            "eyeshape closed={} alpha={eye_alpha:.2} blink_clock={:.3}",
            eye_alpha > 0.5, blink_clock
        );
        scene.eye_visible = eye_alpha > 0.5;
    }

    let Scene {
        parts, skeleton, ..
    } = &mut *scene;

    skeleton.reset_locals();
    for (name, xform) in pose {
        if let Some(&node) = skeleton.name_to_node.get(&name) {
            skeleton.locals[node] = xform;
        }
    }
    skeleton.compute_worlds();

    for part in parts.iter() {
        if let Some(node) = &part.visibility_node {
            let alpha = if node == "EyeShape" {
                eye_alpha
            } else {
                match &visibility {
                    Some(map) if !map.is_empty() => {
                        if map.get(node).copied().unwrap_or(false) {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    _ => 0.0,
                }
            };
            if let Some(handle) = &part.material {
                if let Some(mut material) = materials.get_mut(handle) {
                    material.base.base_color = Color::srgba(1.0, 1.0, 1.0, alpha);
                }
            }
            if let Ok(mut state) = visibilities.get_mut(part.entity) {
                *state = if alpha > 0.001 {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }

        let (positions, normals) = if let Some(skin) = &part.skin {
            skin_positions(
                skin,
                &skeleton.worlds,
                &part.base_positions,
                &part.base_normals,
            )
        } else if let Some(rigid) = &part.rigid {
            rigid_positions(
                rigid,
                &skeleton.worlds,
                &part.base_positions,
                &part.base_normals,
            )
        } else {
            continue;
        };

        if let Some(mut mesh) = meshes.get_mut(&part.mesh) {
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        }
    }
}

fn rigid_positions(
    rigid: &Rigid,
    worlds: &[Mat4],
    base_positions: &[[f32; 3]],
    base_normals: &[[f32; 3]],
) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let world =
        worlds.get(rigid.bone).copied().unwrap_or(Mat4::IDENTITY) * rigid.link_local;

    let mut positions = Vec::with_capacity(base_positions.len());
    let mut normals = Vec::with_capacity(base_positions.len());

    for (i, position) in base_positions.iter().enumerate() {
        positions.push(
            world
                .transform_point3(Vec3::from_array(*position))
                .to_array(),
        );

        if let Some(normal) = base_normals.get(i) {
            normals.push(
                world
                    .transform_vector3(Vec3::from_array(*normal))
                    .normalize_or_zero()
                    .to_array(),
            );
        }
    }

    (positions, normals)
}

/// Fiesta stores `FaceLink`, `HairLink`, `HatAcc`, `Eye` and `Mouth` as
/// children of `Bip01 Head` in the set NIF, each with its own authored local
/// transform. Attachment NIFs are modelled in that link's local space, so
/// `head_world * link_local` is the whole binding. This replaces the guessed
/// axis rotation, the 90 degree tilt and the per-asset lifts.
fn attachment_link_locals(nif: &Nif) -> HashMap<String, Mat4> {
    let mut out = HashMap::new();
    for block in &nif.blocks {
        let Block::Node(head) = block else {
            continue;
        };
        if head.av.base.name != "Bip01 Head" {
            continue;
        }
        for &child in &head.children {
            let Some(Block::Node(link)) = block_ref(nif, child) else {
                continue;
            };
            if !matches!(
                link.av.base.name.as_str(),
                "FaceLink" | "HairLink" | "HatAcc" | "Eye" | "Mouth"
            ) {
                continue;
            }
            out.insert(link.av.base.name.clone(), av_matrix(&link.av));
        }
    }
    out
}

fn rot_z_up() -> Quat {
    Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}

fn block_ref(nif: &Nif, index: i32) -> Option<&Block> {
    if index < 0 {
        None
    } else {
        nif.blocks.get(index as usize)
    }
}

/// Attachment NIFs name their textures but do not ship the pixels
/// (`1.tga`, `elf-f-hair000.dds`). The set NIF carries the same names as
/// embedded `NiPixelData`, so an external reference resolves to an authored
/// internal texture instead of a missing file or a per-asset override.
fn rig_set_texture(rig: &Nif, name: &str, clamp_mode: u32) -> Option<TextureRef> {
    for block in &rig.blocks {
        let Block::SourceTexture(source) = block else {
            continue;
        };
        if source.use_external == 1 || source.pixel_data < 0 {
            continue;
        }
        if source.file_name.eq_ignore_ascii_case(name) {
            return Some(TextureRef::Internal {
                index: source.pixel_data,
                name: source.file_name.clone(),
                clamp_mode,
            });
        }
    }
    None
}

fn add_attachment(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    nif: &Nif,
    nif_path: &Path,
    client: &Path,
    head_node: usize,
    skeleton: &Skeleton,
    link_name: &str,
    link_local: Mat4,
    rig: Option<&Nif>,
    solid: bool,
    debug: bool,
    shn_texture: Option<&str>,
    shn: &ShnGameData,
    hair_color: Option<usize>,
    parts: &mut Vec<Part>,
) {
    let skip = lod_skip_set(nif);
    if debug {
        println!(
            "attachment {}: link={link_name} local={link_local:?}",
            nif_path.display()
        );
    }
    // `Face001/002.nif` carry an `EyeShape` sibling: the closed-eyelid layer
    // used for blinking. Its visibility comes from the active KF's
    // `NiVisController`; the shapes are rendered but start hidden.
    let mut eye_shapes = HashSet::new();
    for (index, block) in nif.blocks.iter().enumerate() {
        if let Block::Node(node) = block {
            if node.av.base.name.eq_ignore_ascii_case("EyeShape") {
                collect_subtree(nif, index, &mut eye_shapes);
            }
        }
    }
    let rigid = Rigid {
        bone: head_node,
        link_local,
    };

    for (index, block) in nif.blocks.iter().enumerate() {
        if skip.contains(&index) {
            continue;
        }

        let (geom, geometry, triangles_ref, strips_ref) = match block {
            Block::TriShape(geom) => {
                let Some(Block::TriShapeData(data)) = block_ref(nif, geom.data) else {
                    continue;
                };
                (geom, &data.geom, Some(data.triangles.as_slice()), None)
            }
            Block::TriStrips(geom) => {
                let Some(Block::TriStripsData(data)) = block_ref(nif, geom.data) else {
                    continue;
                };
                (
                    geom,
                    &data.geom,
                    None,
                    Some((data.strip_lengths.as_slice(), data.points.as_slice())),
                )
            }
            _ => continue,
        };

        if debug {
            let t = &geom.av.translation;
            println!(
                "attachment {}: block {index} av.rot={:?} av.t=({:.2},{:.2},{:.2}) av.s={:.3}",
                nif_path.display(),
                geom.av.rotation.m,
                t.x,
                t.y,
                t.z,
                geom.av.scale,
            );
        }
        let is_eye = eye_shapes.contains(&index);

        let mut builder = MeshBuilder::default();
        let base = builder.add_geometry(geometry, &geom.av, true);
        if let Some(tris) = triangles_ref {
            builder.add_triangles(base, tris);
        } else if let Some((lengths, points)) = strips_ref {
            builder.add_strips(base, lengths, points);
        }

        let MeshBuilder {
            positions,
            normals,
            uvs,
            uvs1: _,
            indices,
        } = builder;

        if positions.is_empty() {
            continue;
        }

        let (skinned_positions, skinned_normals) =
            rigid_positions(&rigid, &skeleton.worlds, &positions, &normals);
        if debug {
            let (bmin, bmax) = position_bounds(&positions);
            let (smin, smax) = position_bounds(&skinned_positions);
            let origin = skeleton.worlds[head_node].w_axis;
            println!(
                "attachment {}: base {bmin:?}..{bmax:?} -> skinned {smin:?}..{smax:?} head=({:.2},{:.2},{:.2})",
                nif_path.display(),
                origin.x,
                origin.y,
                origin.z,
            );
        }
        let mesh = make_mesh(skinned_positions, skinned_normals, uvs, indices);

        let material = if solid {
            materials.add(MapMaterial {
                base: StandardMaterial {
                    base_color: Color::srgb(0.75, 0.25, 0.25),
                    unlit: true,
                    cull_mode: None,
                    ..default()
                },
                extension: default(),
            })
        } else {
            let roots = [client.to_path_buf()];
            // Attachment NIFs name their textures but do not ship the pixels
            // ("1.tga", "elf-f-hair000.dds"). The set NIF carries some of the
            // same names as embedded pixel data, so resolve there first. For
            // hair, the `HairInfo` row has its own texture column per part;
            // that name wins over the NIF name when both exist, and covers the
            // three rows whose NIF texture is absent from the archive. This is
            // the authored link, not an SHN override or a per-asset tweak.
            let nif_texture = find_texture(nif, geom);
            let clamp_mode = nif_texture.as_ref().map(|tex| match tex {
                TextureRef::External { clamp_mode, .. }
                | TextureRef::Internal { clamp_mode, .. } => *clamp_mode,
            });
            let mut candidates: Vec<TextureRef> = Vec::new();
            // `FT` is the face texture for the face mesh. `EyeShape` is a
            // sibling with its own `EyeShapeNNN.dds` eyelid; overriding it
            // with the face texture painted the face onto the lashes.
            if !is_eye {
                if let (Some(name), Some(clamp_mode)) = (shn_texture, clamp_mode) {
                    if !name.is_empty() && name != "-" {
                        candidates.push(TextureRef::External {
                            name: name.to_string(),
                            clamp_mode,
                        });
                    }
                }
            }
            candidates.extend(nif_texture);
            let texture = candidates.iter().find_map(|tex| {
                match (tex, rig) {
                    (TextureRef::External { name, clamp_mode }, Some(rig_nif)) => {
                        rig_set_texture(rig_nif, name, *clamp_mode)
                            .and_then(|internal| {
                                load_texture(rig_nif, nif_path, &roots, &internal)
                            })
                            .or_else(|| load_texture(nif, nif_path, &roots, tex))
                    }
                    _ => load_texture(nif, nif_path, &roots, tex),
                }
            });
            // Hair parts take the dye detail from `HairColorInfo` when a row
            // is selected, else the detail slot the NIF authors. Other
            // attachments (face, explicit --head) keep their flat material.
            let detail = if link_name == "HairLink" || is_hair_texture(nif, geom) {
                hair_detail_image(nif, geom, nif_path, &roots, shn, hair_color)
            } else {
                None
            };
            let hair_dye = detail.is_some();

            let mut base = StandardMaterial {
                base_color_texture: texture.map(|image| images.add(image)),
                base_color: Color::WHITE,
                unlit: true,
                alpha_mode: alpha_mode_for(nif, geom),
                // Hair strands are single-sided sheets; cull their backfaces
                // and the style disappears when the camera orbits behind.
                cull_mode: None,
                ..default()
            };
            if is_eye {
                // The authored `NiVisController` is boolean. The preview
                // fades the opaque lid in and out so the blink reads as a
                // movement; clips with their own track still decide when.
                base.alpha_mode = AlphaMode::Blend;
                base.base_color = Color::srgba(1.0, 1.0, 1.0, 0.0);
            }
            materials.add(detail_material(base, detail, images, hair_dye))
        };

        let mesh_handle = meshes.add(mesh);
        let material_for_part = is_eye.then(|| material.clone());
        let entity = commands
            .spawn((
                Mesh3d(mesh_handle.clone()),
                MeshMaterial3d(material),
                Transform::from_rotation(rot_z_up()),
                if is_eye {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                },
            ))
            .id();

        parts.push(Part {
            entity,
            visibility_node: is_eye.then(|| "EyeShape".to_string()),
            material: material_for_part,
            mesh: mesh_handle,
            base_positions: positions,
            base_normals: normals,
            skin: None,
            rigid: Some(rigid),
        });
    }
}

/// Set styles embedded in a base set are named `#Hair...`. A `HairInfo` row
/// names the styles it needs; those stay (only their highest `_00` LOD child),
/// every other embedded style is skipped. Styles shipped as `Common/M|F` NIFs
/// never appear here and are loaded through `HairLink` instead.
fn hair_skip_set(nif: &Nif, keep: &HashSet<String>) -> HashSet<usize> {
    let mut skip = HashSet::new();
    for (index, block) in nif.blocks.iter().enumerate() {
        let Block::Node(node) = block else {
            continue;
        };
        // Only `#Hair...` style roots; the `Hair..._S00` children are part of
        // the subtree, not independent styles.
        let Some(name) = node.av.base.name.strip_prefix('#') else {
            continue;
        };
        if !name.starts_with("Hair") {
            continue;
        }
        if keep.contains(name) {
            for &child in &node.children {
                if let Some(Block::Node(child_node)) = block_ref(nif, child) {
                    if !child_node.av.base.name.ends_with("00") {
                        collect_subtree(nif, child as usize, &mut skip);
                    }
                }
            }
        } else {
            collect_subtree(nif, index, &mut skip);
        }
    }
    skip
}

/// Shape indices of the `_00` children of the kept `#Hair...` nodes. These
/// are authored per style and must render even when the BoneLOD controller's
/// active shape group excludes them.
fn hair_keep_shapes(nif: &Nif, keep: &HashSet<String>) -> HashSet<i32> {
    fn collect(nif: &Nif, index: usize, out: &mut HashSet<i32>) {
        let Some(block) = nif.blocks.get(index) else {
            return;
        };
        if matches!(block, Block::TriShape(_) | Block::TriStrips(_)) {
            out.insert(index as i32);
        }
        if let Block::Node(node) = block {
            for &child in &node.children {
                if child >= 0 {
                    collect(nif, child as usize, out);
                }
            }
        }
    }
    let mut out = HashSet::new();
    for block in &nif.blocks {
        let Block::Node(node) = block else {
            continue;
        };
        // Only the `#Hair...` style roots. Their `Hair..._S00` children also
        // start with "Hair" and must not be treated as separate styles.
        let Some(name) = node.av.base.name.strip_prefix('#') else {
            continue;
        };
        if !name.starts_with("Hair") || !keep.contains(name) {
            continue;
        }
        for &child in &node.children {
            if let Some(Block::Node(child_node)) = block_ref(nif, child) {
                // LOD children are `..._S00`, `..._L00` or `..._00`; only the
                // highest-detail `00` variant of a kept style renders.
                if child_node.av.base.name.ends_with("00") {
                    collect(nif, child as usize, &mut out);
                }
            }
        }
    }
    out
}

fn lod_skip_set(nif: &Nif) -> HashSet<usize> {
    let mut skip = HashSet::new();
    for block in &nif.blocks {
        if let Block::LodNode(lod) = block {
            // Fiesta names LODs _00 (highest) through _02 (lowest); the last
            // child is the high-detail mesh.
            let keep = lod.node.children.len().saturating_sub(1);
            for (i, &child) in lod.node.children.iter().enumerate() {
                if i != keep && child >= 0 {
                    collect_subtree(nif, child as usize, &mut skip);
                }
            }
        }
    }
    skip
}

fn collect_subtree(nif: &Nif, index: usize, out: &mut HashSet<usize>) {
    if !out.insert(index) {
        return;
    }
    if let Some(Block::Node(node)) = nif.blocks.get(index) {
        for &child in &node.children {
            if child >= 0 {
                collect_subtree(nif, child as usize, out);
            }
        }
    }
}

enum TextureRef {
    External { name: String, clamp_mode: u32 },
    Internal {
        index: i32,
        name: String,
        clamp_mode: u32,
    },
}

fn texture_from_desc(nif: &Nif, desc: &fiesta_nif::TexDesc) -> Option<TextureRef> {
    let Some(Block::SourceTexture(source)) = block_ref(nif, desc.source) else {
        return None;
    };
    if source.use_external == 1 {
        if !source.file_name.is_empty() {
            return Some(TextureRef::External {
                name: source.file_name.clone(),
                clamp_mode: desc.clamp_mode,
            });
        }
    } else if source.pixel_data >= 0 {
        return Some(TextureRef::Internal {
            index: source.pixel_data,
            name: source.file_name.clone(),
            clamp_mode: desc.clamp_mode,
        });
    }
    None
}

fn find_texture_desc<'a>(nif: &'a Nif, geom: &'a TriGeom) -> Option<&'a fiesta_nif::TexDesc> {
    for &property in &geom.av.properties {
        if let Some(Block::Texturing(texturing)) = block_ref(nif, property) {
            if let Some(desc) = &texturing.base_texture {
                if texture_from_desc(nif, desc).is_some() {
                    return Some(desc);
                }
            }
            // Fiesta shader maps: some ground and water meshes have no base
            // texture and store their colour map in the first shader slot.
            for shader in &texturing.shader_textures {
                if let Some(desc) = &shader.texture {
                    if texture_from_desc(nif, desc).is_some() {
                        return Some(desc);
                    }
                }
            }
        }
    }
    None
}

fn find_detail_texture_desc<'a>(
    nif: &'a Nif,
    geom: &'a TriGeom,
) -> Option<&'a fiesta_nif::TexDesc> {
    for &property in &geom.av.properties {
        if let Some(Block::Texturing(texturing)) = block_ref(nif, property) {
            if let Some(desc) = &texturing.detail_texture {
                if texture_from_desc(nif, desc).is_some() {
                    return Some(desc);
                }
            }
        }
    }
    None
}

/// A hair shape is one whose base texture name contains "hair"
/// (`_C_Hair000.dds`, `_S_fighter-m-hair001.dds`, `elf-f-hair000.dds`). This
/// is how the set-embedded styles and the separate hair NIFs are told apart
/// from outfit pieces that share the same material path.
fn is_hair_texture(nif: &Nif, geom: &TriGeom) -> bool {
    find_texture(nif, geom).is_some_and(|tex| match tex {
        TextureRef::External { name, .. } | TextureRef::Internal { name, .. } => {
            name.to_ascii_lowercase().contains("hair")
        }
    })
}

/// Build a material with the Fiesta detail slot. `hair_dye` selects the
/// `base * detail * 2` form (`HairColorInfo` textures are 1x1 colours centred
/// on 0.5); everything else uses the 0.5-neutral map form.
fn detail_material(
    base: StandardMaterial,
    detail: Option<Image>,
    images: &mut Assets<Image>,
    hair_dye: bool,
) -> MapMaterial {
    let (detail_strength, detail_offset, detail_gain) = if detail.is_some() && hair_dye {
        (1.0, 0.0, 2.0)
    } else if detail.is_some() {
        (1.0, 0.5, 1.0)
    } else {
        (0.0, 0.5, 1.0)
    };
    MapMaterial {
        base,
        extension: MapDetail {
            detail_texture: detail.map(|image| images.add(image)),
            params: MapDetailParams {
                detail_strength,
                detail_uv_set: 0,
                detail_offset,
                detail_gain,
            },
        },
    }
}

/// Hair dye image: the selected `HairColorInfo` row, or the detail texture the
/// hair NIF authors (`25detail.tga` = HairColor_25 "Dark"). `None` means the
/// shape has no detail slot and keeps its flat base texture.
fn hair_detail_image(
    nif: &Nif,
    geom: &TriGeom,
    nif_path: &Path,
    roots: &[PathBuf],
    shn: &ShnGameData,
    hair_color: Option<usize>,
) -> Option<Image> {
    if let Some(row) = hair_color {
        if let Some(name) = shn.hair_color_texture(row) {
            let texture = TextureRef::External {
                name,
                clamp_mode: 3,
            };
            if let Some(image) = load_texture(nif, nif_path, roots, &texture) {
                return Some(image);
            }
        }
    }
    let desc = find_detail_texture_desc(nif, geom)?;
    load_texture_desc(nif, nif_path, roots, desc)
}

fn find_texture(nif: &Nif, geom: &TriGeom) -> Option<TextureRef> {
    find_texture_desc(nif, geom).and_then(|desc| texture_from_desc(nif, desc))
}

/// The set's face plate is the shape that samples the `1.tga` placeholder.
/// `FaceInfo` `FT` replaces its texture, and `FM` 1/2 hides it entirely.
fn is_face_plate(nif: &Nif, geom: &TriGeom) -> bool {
    find_texture(nif, geom).is_some_and(|tex| match tex {
        TextureRef::External { name, .. } | TextureRef::Internal { name, .. } => {
            name.eq_ignore_ascii_case("1.tga")
        }
    })
}

fn find_alpha<'a>(nif: &'a Nif, geom: &TriGeom) -> Option<&'a fiesta_nif::Alpha> {
    for &property in &geom.av.properties {
        if let Some(Block::Alpha(alpha)) = block_ref(nif, property) {
            return Some(alpha);
        }
    }
    None
}

/// Gamebryo's NiAlphaProperty decides between blending, alpha testing and
/// opaque rendering. Ignoring it falls back to Blend, which draws the dark
/// low-alpha texels of a DXT5 body texture over the background and makes the
/// character look see-through (D0057).
fn alpha_mode_for(nif: &Nif, geom: &TriGeom) -> AlphaMode {
    match find_alpha(nif, geom) {
        Some(alpha) if alpha.flags & 0x0001 != 0 => {
            let src = (alpha.flags >> 4) & 0x000F;
            let dst = (alpha.flags >> 8) & 0x000F;
            if src == 0 && dst == 0 {
                AlphaMode::Add
            } else {
                AlphaMode::Blend
            }
        }
        Some(alpha) if alpha.flags & 0x0200 != 0 => {
            AlphaMode::Mask((alpha.threshold as f32 / 255.0).clamp(0.01, 0.99))
        }
        _ => AlphaMode::Opaque,
    }
}

fn find_material<'a>(nif: &'a Nif, geom: &TriGeom) -> Option<&'a fiesta_nif::Material> {
    for &property in &geom.av.properties {
        if let Some(Block::Material(material)) = block_ref(nif, property) {
            return Some(material);
        }
    }
    None
}

fn find_material_index(nif: &Nif, geom: &TriGeom) -> Option<usize> {
    for &property in &geom.av.properties {
        if property >= 0 {
            if let Some(Block::Material(_)) = block_ref(nif, property) {
                return Some(property as usize);
            }
        }
    }
    None
}

fn looks_like_metal(nif: &Nif, geom: &TriGeom) -> bool {
    const KEYWORDS: &[&str] = &[
        "metal", "iron", "steel", "gold", "silver", "bronze", "copper", "brass",
        "armor", "sword", "shield", "chain", "anvil", "cannon", "gear", "pipe",
        "rail", "lock", "coin",
    ];

    let material_name = find_material(nif, geom)
        .map(|material| material.base.name.to_ascii_lowercase())
        .unwrap_or_default();
    let texture_name = find_texture_desc(nif, geom)
        .and_then(|desc| match block_ref(nif, desc.source) {
            Some(Block::SourceTexture(source)) => {
                Some(source.file_name.to_ascii_lowercase())
            }
            _ => None,
        })
        .unwrap_or_default();

    KEYWORDS
        .iter()
        .any(|keyword| material_name.contains(keyword) || texture_name.contains(keyword))
}

fn srgb_channel_to_linear(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn vertex_colors(geom: &GeometryData) -> Option<Vec<[f32; 4]>> {
    if geom.colors.len() != geom.vertices.len() {
        return None;
    }
    Some(
        geom.colors
            .iter()
            .map(|color| {
                [
                    srgb_channel_to_linear(color.r),
                    srgb_channel_to_linear(color.g),
                    srgb_channel_to_linear(color.b),
                    color.a,
                ]
            })
            .collect(),
    )
}

fn load_texture(
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    texture: &TextureRef,
) -> Option<Image> {
    match texture {
        TextureRef::External { name, clamp_mode } => {
            let Some(path) = resolve_texture_roots(roots, nif_path, name) else {
                println!(
                    "texture missing: {name} (referenced by {})",
                    nif_path.display()
                );
                return None;
            };
            println!("texture: {}", path.display());
            let mut image = load_image(&path)?;
            apply_sampler(&mut image, *clamp_mode);
            Some(image)
        }
        TextureRef::Internal {
            index,
            name,
            clamp_mode,
        } => {
            let Some(Block::PixelData(pixel_data)) = block_ref(nif, *index) else {
                return None;
            };
            let mip = pixel_data.mipmaps.first()?;
            println!(
                "embedded texture: format={} {}x{}",
                pixel_data.format.pixel_format, mip.width, mip.height
            );
            let mut image = pixel_data_to_image(pixel_data)?;
            apply_sampler(&mut image, *clamp_mode);
            dump_texture(name, *index, &image);
            Some(image)
        }
    }
}

fn apply_sampler(image: &mut Image, clamp_mode: u32) {
    let (u, v) = match clamp_mode {
        0 => (
            ImageAddressMode::ClampToEdge,
            ImageAddressMode::ClampToEdge,
        ),
        1 => (ImageAddressMode::ClampToEdge, ImageAddressMode::Repeat),
        2 => (ImageAddressMode::Repeat, ImageAddressMode::ClampToEdge),
        _ => (ImageAddressMode::Repeat, ImageAddressMode::Repeat),
    };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: u,
        address_mode_v: v,
        address_mode_w: v,
        ..default()
    });
}

fn load_texture_desc(
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    desc: &fiesta_nif::TexDesc,
) -> Option<Image> {
    let texture = texture_from_desc(nif, desc)?;
    load_texture(nif, nif_path, roots, &texture)
}

fn dump_texture(name: &str, index: i32, image: &Image) {
    let Some(dir) = std::env::var_os("NIF_DUMP_TEXTURES") else {
        return;
    };
    let Some(data) = image.data.as_ref() else {
        return;
    };
    let width = image.texture_descriptor.size.width;
    let height = image.texture_descriptor.size.height;
    let Some(buffer) = image::RgbaImage::from_raw(width, height, data.clone()) else {
        return;
    };
    let safe = name.replace(['\\', '/', ':'], "_");
    let file = if safe.is_empty() {
        format!("{index:05}.png")
    } else {
        format!("{index:05}_{safe}.png")
    };
    let path = PathBuf::from(dir).join(file);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    if let Err(err) = buffer.save(&path) {
        eprintln!("dump texture {}: {err}", path.display());
    }
}

fn pixel_data_to_image(pixel_data: &fiesta_nif::PixelData) -> Option<Image> {
    let mip = pixel_data.mipmaps.first()?;
    let width = mip.width;
    let height = mip.height;
    if matches!(pixel_data.format.pixel_format, 0 | 1 | 2 | 3) {
        return pixel_data_to_uncompressed_image(pixel_data, mip);
    }
    let (fourcc, block_size) = match pixel_data.format.pixel_format {
        4 => (*b"DXT1", 8u32),
        5 => (*b"DXT3", 16u32),
        6 => (*b"DXT5", 16u32),
        _ => return None,
    };

    let blocks_x = (width + 3) / 4;
    let blocks_y = (height + 3) / 4;
    let size = blocks_x * blocks_y * block_size;
    let offset = mip.offset as usize;
    if offset + size as usize > pixel_data.data.len() {
        return None;
    }
    let data = &pixel_data.data[offset..offset + size as usize];

    if pixel_data.format.pixel_format == 4 {
        // DXT1 carries a 1-bit punch-through alpha in its three-colour mode.
        // The image crate's DXT1 path decodes RGB only, so banners and
        // foliage cut-outs come out as opaque black rectangles.
        let rgba = decode_dxt1_rgba(data, width, height)?;
        return Some(Image::new(
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            rgba,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        ));
    }

    let mut dds = Vec::with_capacity(128 + data.len());
    dds.extend_from_slice(b"DDS ");
    dds.extend_from_slice(&124u32.to_le_bytes());
    dds.extend_from_slice(&0x81007u32.to_le_bytes());
    dds.extend_from_slice(&height.to_le_bytes());
    dds.extend_from_slice(&width.to_le_bytes());
    dds.extend_from_slice(&size.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&1u32.to_le_bytes());
    for _ in 0..11 {
        dds.extend_from_slice(&0u32.to_le_bytes());
    }
    dds.extend_from_slice(&32u32.to_le_bytes());
    dds.extend_from_slice(&0x4u32.to_le_bytes());
    dds.extend_from_slice(&fourcc);
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0x1000u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(data);

    let image = image::load_from_memory_with_format(&dds, image::ImageFormat::Dds).ok()?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();

    Some(Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    ))
}

fn rgb565(value: u16) -> [u8; 3] {
    let r = ((value >> 11) & 0x1F) as u32;
    let g = ((value >> 5) & 0x3F) as u32;
    let b = (value & 0x1F) as u32;
    [
        ((r * 255 + 15) / 31) as u8,
        ((g * 255 + 31) / 63) as u8,
        ((b * 255 + 15) / 31) as u8,
    ]
}

fn decode_dxt1_rgba(data: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let blocks_x = (width + 3) / 4;
    let blocks_y = (height + 3) / 4;
    let needed = (blocks_x * blocks_y * 8) as usize;
    if data.len() < needed {
        return None;
    }

    let mut out = vec![0u8; (width * height * 4) as usize];
    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            let base = ((by * blocks_x + bx) * 8) as usize;
            let c0 = u16::from_le_bytes([data[base], data[base + 1]]);
            let c1 = u16::from_le_bytes([data[base + 2], data[base + 3]]);
            let bits = u32::from_le_bytes([
                data[base + 4],
                data[base + 5],
                data[base + 6],
                data[base + 7],
            ]);
            let p0 = rgb565(c0);
            let p1 = rgb565(c1);
            let mut colors = [[0u8; 4]; 4];
            colors[0] = [p0[0], p0[1], p0[2], 255];
            colors[1] = [p1[0], p1[1], p1[2], 255];
            if c0 > c1 {
                colors[2] = [
                    ((p0[0] as u32 * 2 + p1[0] as u32) / 3) as u8,
                    ((p0[1] as u32 * 2 + p1[1] as u32) / 3) as u8,
                    ((p0[2] as u32 * 2 + p1[2] as u32) / 3) as u8,
                    255,
                ];
                colors[3] = [
                    ((p0[0] as u32 + p1[0] as u32 * 2) / 3) as u8,
                    ((p0[1] as u32 + p1[1] as u32 * 2) / 3) as u8,
                    ((p0[2] as u32 + p1[2] as u32 * 2) / 3) as u8,
                    255,
                ];
            } else {
                colors[2] = [
                    ((p0[0] as u32 + p1[0] as u32) / 2) as u8,
                    ((p0[1] as u32 + p1[1] as u32) / 2) as u8,
                    ((p0[2] as u32 + p1[2] as u32) / 2) as u8,
                    255,
                ];
                colors[3] = [0, 0, 0, 0];
            }

            for i in 0..16u32 {
                let index = ((bits >> (i * 2)) & 0x3) as usize;
                let x = bx * 4 + (i % 4);
                let y = by * 4 + (i / 4);
                if x < width && y < height {
                    let offset = ((y * width + x) * 4) as usize;
                    out[offset..offset + 4].copy_from_slice(&colors[index]);
                }
            }
        }
    }
    Some(out)
}

fn pixel_data_to_uncompressed_image(
    pixel_data: &fiesta_nif::PixelData,
    mip: &fiesta_nif::MipMap,
) -> Option<Image> {
    let bpp = pixel_data.format.bits_per_pixel;
    if bpp != 24 && bpp != 32 {
        return None;
    }

    let bytes_per_pixel = (bpp / 8) as usize;
    let width = mip.width as usize;
    let height = mip.height as usize;
    let size = width * height * bytes_per_pixel;
    let offset = mip.offset as usize;
    if offset + size > pixel_data.data.len() {
        return None;
    }
    let data = &pixel_data.data[offset..offset + size];

    let (red_mask, green_mask, blue_mask, alpha_mask) =
        if pixel_data.format.red_mask == 0
            && pixel_data.format.green_mask == 0
            && pixel_data.format.blue_mask == 0
        {
            if bpp == 32 {
                (0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000)
            } else {
                (0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0)
            }
        } else {
            (
                pixel_data.format.red_mask,
                pixel_data.format.green_mask,
                pixel_data.format.blue_mask,
                pixel_data.format.alpha_mask,
            )
        };

    let extract = |value: u32, mask: u32, default: u8| -> u8 {
        if mask == 0 {
            return default;
        }
        let shift = mask.trailing_zeros();
        let bits = mask.count_ones();
        let raw = (value & mask) >> shift;
        if bits >= 32 {
            return raw as u8;
        }
        let max = (1u32 << bits) - 1;
        ((raw * 255 + max / 2) / max) as u8
    };

    let mut rgba = Vec::with_capacity(width * height * 4);
    for pixel in data.chunks_exact(bytes_per_pixel) {
        let value = u32::from_le_bytes([
            pixel[0],
            pixel[1],
            pixel[2],
            if bytes_per_pixel == 4 { pixel[3] } else { 0 },
        ]);
        rgba.push(extract(value, red_mask, 0));
        rgba.push(extract(value, green_mask, 0));
        rgba.push(extract(value, blue_mask, 0));
        rgba.push(extract(value, alpha_mask, 255));
    }

    Some(Image::new(
        Extent3d {
            width: mip.width,
            height: mip.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    ))
}

fn resolve_texture_roots(roots: &[PathBuf], nif: &Path, file: &str) -> Option<PathBuf> {
    let file = file.replace('\\', "/");
    // A NIF stores the authored base name. The archive moves the same file
    // around, so the name is tried as authored and with the two packaging
    // prefixes that appear throughout reschar: `_S_` (shared) and `_C_`
    // (class). Both are visible in HairInfo model and texture columns, and
    // those columns omit the file extension.
    let mut bases = vec![file.clone()];
    // Hair NIFs name the 1x1 dye file with a CP949 suffix the archive
    // dropped: `25detail_<korean>.tga` on disk is `25detail.tga`. The bytes
    // decode as replacement characters, so only the ASCII `detail` prefix is
    // reliable.
    if let Some(index) = file.to_ascii_lowercase().find("detail") {
        let end = index + "detail".len();
        if file[end..].starts_with('_') {
            let ext = Path::new(&file)
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("tga");
            bases.push(format!("{}.{ext}", &file[..end]));
        }
    }
    if Path::new(&file).extension().is_none() {
        for ext in ["dds", "tga", "png"] {
            bases.push(format!("{file}.{ext}"));
        }
    }
    let mut names = Vec::new();
    for base in bases {
        names.push(base.clone());
        names.push(format!("_S_{base}"));
        names.push(format!("_C_{base}"));
    }
    let mut exact = Vec::new();
    let mut dirs = Vec::new();
    if let Some(dir) = nif.parent() {
        // `1.tga` is a face plate name, not a real file; the class folders
        // already ship `fighter-m-face000.dds` next to the set.
        if file.eq_ignore_ascii_case("1.tga") {
            exact.push(dir.join("fighter-m-face000.dds"));
        }
        dirs.push(dir.to_path_buf());
    }
    for root in roots {
        let reschar = root.join("reschar");
        dirs.push(root.clone());
        dirs.push(reschar.join("Common"));
        dirs.push(reschar.join("Common").join("M"));
        dirs.push(reschar.join("Common").join("F"));
        // Detail layers (`25detail.tga`, `01detail.tga`) have their own
        // folder; the NIFs reference them by bare name.
        dirs.push(reschar.join("HDetail"));
        dirs.push(root.join("resmap").join("fieldTexture"));
        dirs.push(root.join("resmenu").join("game"));
    }

    if let Some(path) = exact.into_iter().find(|path| path.is_file()) {
        return Some(path);
    }
    for dir in &dirs {
        for name in &names {
            let path = dir.join(name);
            if path.is_file() {
                return Some(path);
            }
        }
    }

    // Last resort: the file lives in another class folder than the one the
    // part was loaded from (`elf-f-hair000.dds` ships in every class folder,
    // while the shared hair NIF sits in `Common/M`).
    for root in roots {
        for name in &names {
            if let Some(path) = index_lookup(root, name) {
                return Some(path);
            }
        }
    }
    None
}

/// All textures under `reschar`, keyed by lower-case file name. Built lazily
/// on the first unresolved reference, because the archive does not keep one
/// folder per purpose.
fn index_lookup(root: &Path, file: &str) -> Option<PathBuf> {
    static INDEX: OnceLock<Mutex<Option<(PathBuf, HashMap<String, PathBuf>)>>> = OnceLock::new();
    let cache = INDEX.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().ok()?;
    let stale = guard
        .as_ref()
        .map(|(cached, _)| cached.as_path() != root)
        .unwrap_or(true);
    if stale {
        let mut map = HashMap::new();
        collect_textures(&root.join("reschar"), &mut map);
        *guard = Some((root.to_path_buf(), map));
    }
    guard
        .as_ref()?
        .1
        .get(&file.to_ascii_lowercase())
        .cloned()
}

fn collect_textures(dir: &Path, out: &mut HashMap<String, PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_textures(&path, out);
            continue;
        }
        let is_texture = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                ext.eq_ignore_ascii_case("dds")
                    || ext.eq_ignore_ascii_case("tga")
                    || ext.eq_ignore_ascii_case("png")
            });
        if !is_texture {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        out.entry(name.to_ascii_lowercase()).or_insert(path);
    }
}

fn load_image(path: &Path) -> Option<Image> {
    let image = image::open(path).ok()?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();

    Some(Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    ))
}

fn capture_and_exit(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut f1_done: Local<bool>,
    args: Res<SceneArgs>,
    input: Res<ButtonInput<KeyCode>>,
    mode: Res<State<AppMode>>,
    mut pending: ResMut<PendingSelection>,
    mut next: ResMut<NextState<AppMode>>,
) {
    if !*f1_done
        && std::env::var_os("MENU_AUTO_F1").is_some()
        && *mode.get() != AppMode::Menu
    {
        *f1_done = true;
        pending.target = AppMode::Menu;
        pending.map = None;
        pending.class = None;
        next.set(AppMode::Loading);
    }
    if input.just_pressed(KeyCode::F1) && *mode.get() != AppMode::Menu {
        pending.target = AppMode::Menu;
        pending.map = None;
        pending.class = None;
        next.set(AppMode::Loading);
    }
    if input.just_pressed(KeyCode::Escape) {
        std::process::exit(0);
    }

    *frame += 1;

    if args.capture_frame == Some(*frame) {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(PathBuf::from(&args.screenshot)));
    }

    if args.exit_frame == Some(*frame) {
        std::process::exit(0);
    }
}

fn position_bounds(positions: &[[f32; 3]]) -> (Vec3, Vec3) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for position in positions {
        let point = Vec3::from_array(*position);
        min = min.min(point);
        max = max.max(point);
    }
    (min, max)
}

fn make_mesh(
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
) -> Mesh {
    let vertex_count = positions.len();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );

    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);

    if normals.len() == vertex_count {
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    }
    if uvs.len() == vertex_count {
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    }

    mesh.insert_indices(Indices::U32(indices));
    mesh
}

#[derive(Default)]
struct MeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    uvs1: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    fn add_geometry(&mut self, geom: &GeometryData, av: &AvObject, apply_transform: bool) -> u32 {
        let base = self.positions.len() as u32;
        let m = av.rotation.m;
        let scale = if apply_transform { av.scale } else { 1.0 };
        let t = if apply_transform {
            av.translation
        } else {
            fiesta_nif::Vec3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            }
        };

        for (i, vertex) in geom.vertices.iter().enumerate() {
            let x = vertex.x * scale;
            let y = vertex.y * scale;
            let z = vertex.z * scale;

            let (rx, ry, rz) = if apply_transform {
                (
                    m[0] * x + m[1] * y + m[2] * z,
                    m[3] * x + m[4] * y + m[5] * z,
                    m[6] * x + m[7] * y + m[8] * z,
                )
            } else {
                (x, y, z)
            };

            self.positions.push([rx + t.x, ry + t.y, rz + t.z]);

            if let Some(normal) = geom.normals.get(i) {
                let (nx, ny, nz) = if apply_transform {
                    (
                        m[0] * normal.x + m[1] * normal.y + m[2] * normal.z,
                        m[3] * normal.x + m[4] * normal.y + m[5] * normal.z,
                        m[6] * normal.x + m[7] * normal.y + m[8] * normal.z,
                    )
                } else {
                    (normal.x, normal.y, normal.z)
                };
                self.normals.push([nx, ny, nz]);
            }

            if let Some(set) = geom.uvs.first() {
                if let Some(&(u, v)) = set.get(i) {
                    self.uvs.push([u, v]);
                }
            }
            if let Some(set) = geom.uvs.get(1) {
                if let Some(&(u, v)) = set.get(i) {
                    self.uvs1.push([u, v]);
                }
            }
        }

        base
    }

    fn add_triangles(&mut self, base: u32, triangles: &[[u16; 3]]) {
        for triangle in triangles {
            self.indices.push(base + triangle[0] as u32);
            self.indices.push(base + triangle[1] as u32);
            self.indices.push(base + triangle[2] as u32);
        }
    }

    fn add_strips(&mut self, base: u32, lengths: &[u16], points: &[u16]) {
        let mut offset = 0usize;

        for &length in lengths {
            let length = length as usize;
            for i in 0..length.saturating_sub(2) {
                let a = base + points[offset + i] as u32;
                let b = base + points[offset + i + 1] as u32;
                let c = base + points[offset + i + 2] as u32;

                if i % 2 == 0 {
                    self.indices.extend_from_slice(&[a, b, c]);
                } else {
                    self.indices.extend_from_slice(&[b, a, c]);
                }
            }
            offset += length;
        }
    }

    fn bounds(&self) -> Option<(Vec3, Vec3)> {
        if self.positions.is_empty() {
            return None;
        }

        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);

        for position in &self.positions {
            let point = Vec3::from_array(*position);
            min = min.min(point);
            max = max.max(point);
        }

        Some((min, max))
    }
}

/// One process for launcher, map and character viewer. `Loading` shows the
/// Fiesta-themed loading overlay for a few frames while the target scene is
/// built on `OnEnter`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, States)]
enum AppMode {
    #[default]
    Menu,
    Loading,
    Map,
    Character,
}

/// Set by the launcher before switching to `Loading`; `OnEnter(Map)` resolves
/// the map name into `SceneArgs`.
#[derive(Resource, Default)]
struct PendingSelection {
    target: AppMode,
    map: Option<String>,
    class: Option<String>,
}

#[derive(Component)]
struct LoadingScreen;

const MAPS_PER_PAGE: usize = 30;

#[derive(Resource)]
struct MenuConfig {
    client: PathBuf,
}

#[derive(Resource, Default)]
struct MenuMaps(Vec<String>);

#[derive(Resource, Default)]
struct MenuState {
    screen: MenuScreen,
    page: usize,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum MenuScreen {
    #[default]
    Main,
    Maps,
}

#[derive(Component, Clone)]
enum MenuAction {
    Start,
    Maps,
    Back,
    Page(i32),
    Map(String),
}

#[derive(Message, Clone)]
struct MenuCommand(MenuAction);

#[derive(Resource, Default)]
struct MenuArt {
    start: Option<Handle<Image>>,
}

/// Static geometry plus the authored node animation of `LoginBackground.nif`.
#[derive(Resource, Default)]
struct MenuScene {
    parts: Vec<(Entity, usize)>,
    billboards: Vec<(Entity, u16)>,
    animation: Option<Arc<NodeAnimation>>,
    rig: Option<MenuCameraRig>,
    orient: Quat,
    camera: Option<Entity>,
    camera_position: Vec3,
    target_node: Option<usize>,
    time: f32,
}

/// The 2016 login rig: a `NiTransformController` on `LOGIN_BG_1_C` whose
/// interpolator is a `NiLookAtInterpolator`. The translation track is the
/// camera rail (clouds -> temple), `look_at` is the authored aim node.
struct MenuCameraRig {
    keys: Vec<(f32, Vec3)>,
    base: Vec3,
    look_at: usize,
    stop: f32,
}

#[derive(Component)]
struct MenuRoot;

fn spawn_menu_camera(mut commands: Commands, mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    // UI camera only overlays the 3D login scene; the scene camera clears.
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
    ));
    if let Ok(mut window) = windows.single_mut() {
        window.title = "Fiesta | Menue".to_string();
    }
}


fn parent_world_of(nif: &Nif, target: usize) -> Option<Mat4> {
    fn walk(nif: &Nif, index: usize, parent: Mat4, target: usize) -> Option<Mat4> {
        let Some(Block::Node(node)) = nif.blocks.get(index) else {
            return None;
        };
        let world = parent * av_matrix(&node.av);
        if node
            .children
            .iter()
            .any(|&child| child >= 0 && child as usize == target)
        {
            return Some(world);
        }
        for &child in &node.children {
            if child >= 0 {
                if let Some(found) = walk(nif, child as usize, world, target) {
                    return Some(found);
                }
            }
        }
        None
    }
    nif.roots
        .iter()
        .filter(|&&root| root >= 0)
        .find_map(|&root| walk(nif, root as usize, Mat4::IDENTITY, target))
}

fn menu_camera_rig(nif: &Nif) -> Option<MenuCameraRig> {
    // Generic: any `NiTransformController` whose interpolator is a
    // `NiLookAtInterpolator` is a camera rig. The 2016 login rig is on node 25,
    // but later scenes put it elsewhere.
    let (controller, look_at) = nif.blocks.iter().find_map(|block| {
        if let Block::TransformController(controller) = block {
            if let Some(Block::LookAtInterpolator(look_at)) = block_ref(nif, controller.interpolator)
            {
                return Some((controller, look_at));
            }
        }
        None
    })?;
    let base = Vec3::new(
        look_at.translation.x,
        look_at.translation.y,
        look_at.translation.z,
    );
    let mut keys = Vec::new();
    if let Some(Block::Point3Interpolator(interpolator)) =
        block_ref(nif, look_at.translation_interpolator)
    {
        if let Some(Block::PosData(data)) = block_ref(nif, interpolator.data) {
            keys = data
                .keys
                .iter()
                .map(|key| {
                    (
                        key.time,
                        Vec3::new(key.value.x, key.value.y, key.value.z),
                    )
                })
                .collect();
        }
    }
    Some(MenuCameraRig {
        keys,
        base,
        look_at: look_at.look_at.max(0) as usize,
        stop: controller.base.stop_time,
    })
}

fn sample_rig_position(keys: &[(f32, Vec3)], base: Vec3, time: f32) -> Vec3 {
    if keys.is_empty() {
        return base;
    }
    if time <= keys[0].0 {
        return keys[0].1;
    }
    for pair in keys.windows(2) {
        let (t0, p0) = pair[0];
        let (t1, p1) = pair[1];
        if time <= t1 {
            let span = (t1 - t0).max(1e-6);
            let f = ((time - t0) / span).clamp(0.0, 1.0);
            return p0.lerp(p1, f);
        }
    }
    keys[keys.len() - 1].1
}

fn spawn_menu_background(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut std_materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut animations: ResMut<MapAnimations>,
    config: Res<MenuConfig>,
    mut scene: ResMut<MenuScene>,
) {
    // M9.1: `MENU_UI_SET` swaps the default login backdrop for one of the
    // authored resmenu scene sets; `spawn_ui_set_scene` owns that path.
    if std::env::var_os("MENU_UI_SET").is_some() {
        return;
    }
    // The login scene is the menu background. `MENU_SCENE=0` keeps the clean
    // panel for debugging.
    if std::env::var("MENU_SCENE").as_deref() == Ok("0") {
        return;
    }
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.65, 0.68, 0.78),
        brightness: 350.0,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(
            Quat::from_rotation_x(-0.9) * Quat::from_rotation_y(0.6),
        ),
    ));
    let path = std::env::var_os("MENU_BG")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            config
                .client
                .join("resmenu")
                .join("account")
                .join("LoginBackground.nif")
        });
    let data = match std::fs::read(&path) {
        Ok(data) => data,
        Err(err) => {
            eprintln!("menu: read {}: {err}", path.display());
            return;
        }
    };
    let nif = match fiesta_nif::parse(&data) {
        Ok(nif) => nif,
        Err(err) => {
            eprintln!("menu: parse {}: {err}", path.display());
            return;
        }
    };
    let roots = [config.client.clone()];
    let no_rot = std::env::var_os("MENU_NO_ROT").is_some();
    let orient = if no_rot {
        Quat::IDENTITY
    } else {
        rot_z_up()
    };
    scene.orient = orient;
    let (parts, animation, _) = build_nif_parts(
        &mut meshes,
        &mut materials,
        &mut images,
        animations.as_mut(),
        &nif,
        &path,
        &roots,
        true,
        false,
        false,
    );

    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    let mut solid_min = Vec3::splat(f32::INFINITY);
    let mut solid_max = Vec3::splat(f32::NEG_INFINITY);
    let graph = build_node_graph(&nif);
    for part in parts {
        let matrix = Mat4::from_quat(orient) * part.parent_world;
        let mut local_min = Vec3::splat(f32::INFINITY);
        let mut local_max = Vec3::splat(f32::NEG_INFINITY);
        for position in &part.base_positions {
            let point = Vec3::from_array(*position);
            local_min = local_min.min(point);
            local_max = local_max.max(point);
        }
        let billboard = billboard_ancestor(&nif, &graph, part.node);
        if billboard.is_some() {
            // Cloud/foliage billboards rely on their texture alpha; without
            // blending they render as opaque grey cards over the scene.
            if let Some(mut material) = materials.get_mut(&part.material) {
                material.base.alpha_mode = AlphaMode::Blend;
            }
        }
        if local_min.is_finite() && local_max.is_finite() {
            let (lo, hi) = transformed_bounds(matrix, local_min, local_max);
            min = min.min(lo);
            max = max.max(hi);
            if billboard.is_none() && !part.name.to_ascii_lowercase().contains("plane") {
                solid_min = solid_min.min(lo);
                solid_max = solid_max.max(hi);
            }
        }
        let entity = commands
            .spawn((
                Mesh3d(part.mesh),
                MeshMaterial3d(part.material),
                transform_from_matrix(matrix),
            ))
            .id();
        if let Some(mode) = billboard {
            scene.billboards.push((entity, mode));
        }
        scene.parts.push((entity, part.node));
    }
    if std::env::var_os("MENU_TRACE_RIG").is_some() {
        if let Some(Block::Node(node)) = nif.blocks.get(25) {
            println!("menu rig 25 children={:?}", node.children);
        }
        for probe in [309usize, 310, 311] {
            let parent = graph.parents.get(probe).copied().flatten();
            let name = match nif.blocks.get(probe) {
                Some(Block::Node(node)) => node.av.base.name.clone(),
                Some(Block::BillboardNode(node)) => node.node.av.base.name.clone(),
                _ => "-".to_string(),
            };
            println!("menu rig node {probe} ({name}) parent={parent:?}");
        }
        if let Some(animation) = &animation {
            for track in &animation.tracks {
                if track.node <= 320 {
                    println!(
                        "menu rig track node={} start={:.3} stop={:.3}",
                        track.node, track.start_time, track.stop_time
                    );
                }
            }
        }
    }
    // Particle systems sit under nodes; use the same graph worlds as the
    // scene so their emitters move with animated nodes.
    let node_worlds = animation.as_ref().map(|animation| animation.worlds(0.0));
    if let Some(worlds) = &node_worlds {
        for (index, block) in nif.blocks.iter().enumerate() {
            if !matches!(block, Block::ParticleSystem(_)) {
                continue;
            }
            let node = graph.parents.get(index).copied().flatten().unwrap_or(0);
            let world = worlds.get(node).copied().unwrap_or(Mat4::IDENTITY);
            let matrix = Mat4::from_quat(orient) * world;
            particles::spawn_particle_clouds(
                &mut commands,
                &mut meshes,
                &mut std_materials,
                &nif,
                index,
                matrix,
            );
        }
    }
    scene.animation = animation;
    scene.rig = menu_camera_rig(&nif);
    let target_node = nif.blocks.iter().enumerate().find_map(|(index, block)| {
        if let Block::Node(node) = block {
            node.av
                .base
                .name
                .to_ascii_lowercase()
                .contains("target")
                .then_some(index)
        } else {
            None
        }
    });
    scene.target_node = target_node;
    let camera = nif.blocks.iter().enumerate().find_map(|(index, block)| {
        match block {
            Block::Camera(camera) => Some((index, camera)),
            _ => None,
        }
    });
    if let Some((camera_index, camera)) = camera {
        // `NiCamera` sits under `LOGIN_BG_1_C` (block 25): the parent node
        // carries the authored translation and the roughly -67 degree X
        // rotation. Gamebryo's camera forward maps to Bevy's -Z only after a
        // 180 degree local yaw, otherwise it renders the backdrop behind it.
        let parent_world = parent_world_of(&nif, camera_index).unwrap_or(Mat4::IDENTITY);
        let matrix = Mat4::from_quat(orient) * parent_world * av_matrix(&camera.av);
        let mut transform = transform_from_matrix(matrix);
        // Gamebryo's camera forward axis is not documented in the file. The
        // 2008 login scene is the reference: its rig is stationary, and only
        // the `ny` basis (-Y forward) shows scene content instead of the
        // backdrop. MENU_CAM_AXIS keeps the other axes testable.
        let axis = std::env::var("MENU_CAM_AXIS").unwrap_or_else(|_| "ny".to_string());
        let basis = match axis.as_str() {
            "ny" => Quat::from_rotation_y(std::f32::consts::PI),
            "pz" => Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            "nz" => Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
            _ => Quat::IDENTITY,
        };
        transform.rotation = transform.rotation * basis;
        let near = camera.frustum[4].abs().max(0.05);
        let far = camera.frustum[5].abs().max(100.0);
        let fov = 2.0 * (((camera.frustum[2] - camera.frustum[3]).abs() / (2.0 * near)).atan());
        let solid_center = if solid_min.is_finite() && solid_max.is_finite() {
            (solid_min + solid_max) * 0.5
        } else {
            (min + max) * 0.5
        };
        let solid_size = if solid_max.is_finite() {
            (solid_max - solid_min).max(Vec3::splat(1.0))
        } else {
            Vec3::splat(1000.0)
        };
        let to_scene = (solid_center - transform.translation).normalize_or_zero();
        let forward = transform.rotation * Vec3::NEG_Z;
        let camera_entity = if forward.dot(to_scene) < 0.2 {
            // The 2016 rig points at the cloud layer; the client moved it on a
            // rail we do not have. Frame the solid temple geometry instead.
            let distance = solid_size.length().max(50.0) * 0.9;
            let eye = solid_center
                + Vec3::new(solid_size.x * 0.05, solid_size.y * 0.15, distance);
            commands
                .spawn((
                    Camera3d::default(),
                    Transform::from_translation(eye).looking_at(solid_center, Vec3::Y),
                ))
                .id()
        } else {
            commands
                .spawn((
                    Camera3d::default(),
                    Projection::Perspective(PerspectiveProjection {
                        fov,
                        near,
                        far,
                        ..default()
                    }),
                    transform,
                ))
                .id()
        };
        println!(
            "menu: camera axis {axis} at ({:.1},{:.1},{:.1}) forward_dot={:.2}",
            transform.translation.x,
            transform.translation.y,
            transform.translation.z,
            forward.dot(to_scene)
        );
        scene.camera = Some(camera_entity);
        scene.camera_position = transform.translation;
    } else {
        let center = if min.is_finite() && max.is_finite() {
            (min + max) * 0.5
        } else {
            Vec3::ZERO
        };
        let size = if max.is_finite() {
            (max - min).max(Vec3::splat(1.0))
        } else {
            Vec3::splat(1000.0)
        };
        let distance = size.length().max(50.0) * 0.85;
        let eye = center + Vec3::new(size.x * 0.02, size.y * 0.05, distance);
        let camera_entity = commands
            .spawn((
                Camera3d::default(),
                Transform::from_translation(eye).looking_at(center, Vec3::Y),
            ))
            .id();
        scene.camera = Some(camera_entity);
        scene.camera_position = eye;
    }
}

/// M9.1: `MENU_UI_SET=account|charselect|charcreate` loads one of the
/// authored `resmenu` scene sets: the scene background, the authored camera
/// NIF, the UI panels as a screen-space overlay and the class models on their
/// slot anchors. Without the env hook the default login menu is untouched.
#[allow(clippy::too_many_arguments)]
fn spawn_ui_set_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut std_materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut animations: ResMut<MapAnimations>,
    config: Res<MenuConfig>,
    mut scene: ResMut<MenuScene>,
    shn: Res<ShnGameData>,
    args: Res<SceneArgs>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut font_assets: ResMut<Assets<bevy::text::Font>>,
    mut font_set: ResMut<fonts::FontSet>,
    mut ui: ResMut<ui::UiPanels>,
    mut actors: ResMut<scene_actor::SceneActors>,
    mut visibilities: Query<&mut Visibility>,
) {
    let Some(set) = std::env::var("MENU_UI_SET").ok() else {
        return;
    };
    if std::env::var("MENU_SCENE").as_deref() == Ok("0") {
        return;
    }
    let resmenu = config.client.join("resmenu");
    let (backgrounds, panels, camera_dir): (Vec<PathBuf>, Vec<PathBuf>, Option<PathBuf>) =
        match set.as_str() {
            "account" => (
                vec![resmenu.join("account").join("LoginBackground.nif")],
                [
                    "account/LogIn.nif",
                    "account/LoginInputPanel.nif",
                    "account/LoginServerList.nif",
                    "account/Option.nif",
                    "account/OptionSet.nif",
                    "account/Exit.nif",
                    "account/SpawnAppsButton.nif",
                ]
                .iter()
                .map(|path| resmenu.join(path))
                .collect(),
                None,
            ),
            "charselect" => (
                vec![
                    resmenu.join("charselect").join("selectBack.nif"),
                    resmenu.join("charselect").join("CharacterGlowall.nif"),
                    resmenu.join("charselect").join("fairy.nif"),
                ],
                vec![resmenu.join("charselect").join("SelectPanel.nif")],
                Some(resmenu.join("charselect")),
            ),
            "charcreate" => (
                vec![resmenu.join("charcreate").join("CreatBack.nif")],
                [
                    "charcreate/CreatPanel.nif",
                    "charcreate/CreatCharClass.nif",
                    "charcreate/CreatCharInfo.nif",
                    "charcreate/CreatCharExitButton.nif",
                    "charcreate/CreatCharTurnButton.nif",
                    "charcreate/ClassStat.nif",
                    "charcreate/ClassTree.nif",
                ]
                .iter()
                .map(|path| resmenu.join(path))
                .collect(),
                Some(resmenu.join("charcreate")),
            ),
            other => {
                eprintln!("menu: unknown MENU_UI_SET {other}");
                return;
            }
        };

    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.65, 0.68, 0.78),
        brightness: 350.0,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(
            Quat::from_rotation_x(-0.9) * Quat::from_rotation_y(0.6),
        ),
    ));

    let orient = rot_z_up();
    scene.orient = orient;
    let roots = [config.client.clone()];

    let mut background_nif = None;
    for path in &backgrounds {
        let data = match std::fs::read(path) {
            Ok(data) => data,
            Err(error) => {
                eprintln!("menu ui: read {}: {error}", path.display());
                continue;
            }
        };
        let nif = match fiesta_nif::parse(&data) {
            Ok(nif) => nif,
            Err(error) => {
                eprintln!("menu ui: parse {}: {error}", path.display());
                continue;
            }
        };
        spawn_menu_scene_parts(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &mut animations,
            &mut std_materials,
            &mut scene,
            &nif,
            path,
            orient,
            &roots,
        );
        if background_nif.is_none() {
            background_nif = Some(nif);
        }
    }

    // The scene camera is authored in `SelectCam_*` / `CreatCam_*`
    // (D0067/D0081); the background NIFs carry no `NiCamera` of their own.
    if let Some(dir) = camera_dir.as_deref() {
        let aspect = windows
            .single()
            .map(|window| window.width() / window.height())
            .unwrap_or(16.0 / 9.0);
        if let Some(path) = scene_camera_file(dir, aspect) {
            match std::fs::read(&path).ok().and_then(|data| fiesta_nif::parse(&data).ok()) {
                Some(nif) => {
                    if let Some((camera, position)) =
                        spawn_authored_camera(&mut commands, &nif, orient)
                    {
                        scene.camera = Some(camera);
                        scene.camera_position = position;
                        println!("menu ui: camera {}", path.display());
                    }
                }
                None => eprintln!("menu ui: camera {} does not parse", path.display()),
            }
        } else {
            eprintln!("menu ui: no camera NIF in {}", dir.display());
        }
    }

    // UI panels: authored geometry, no per-panel offsets (DL1).
    let mut ui_min = Vec2::splat(f32::INFINITY);
    let mut ui_max = Vec2::splat(f32::NEG_INFINITY);
    for path in &panels {
        let data = match std::fs::read(path) {
            Ok(data) => data,
            Err(error) => {
                eprintln!("menu ui: read {}: {error}", path.display());
                continue;
            }
        };
        let nif = match fiesta_nif::parse(&data) {
            Ok(nif) => nif,
            Err(error) => {
                eprintln!("menu ui: parse {}: {error}", path.display());
                continue;
            }
        };
        let mut panel = ui::build_ui_panel(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &nif,
            path,
            &roots,
            0.0,
        );
        if panel.shapes.is_empty() {
            eprintln!("menu ui: {} has no renderable shapes", path.display());
            continue;
        }
        if args.debug {
            println!(
                "ui panel {} bounds {:?}..{:?}",
                panel.nif.display(),
                panel.min,
                panel.max
            );
            for action in ui::UiActionGroup::actions(&panel) {
                let states: Vec<String> = panel
                    .shapes
                    .iter()
                    .filter(|shape| shape.action == action)
                    .map(|shape| {
                        format!(
                            "{}={:?} z{}",
                            shape.name, shape.state, shape.child_order
                        )
                    })
                    .collect();
                println!("  ui action {action}: {states:?}");
                for state in [
                    ui::UiShapeState::Normal,
                    ui::UiShapeState::Over,
                    ui::UiShapeState::Click,
                ] {
                    ui::apply_ui_state(&mut panel, &action, state, &mut visibilities);
                }
                for (entity, visible) in
                    ui::UiActionGroup::set_state(&mut panel, &action, ui::UiShapeState::Normal)
                {
                    if let Ok(mut current) = visibilities.get_mut(entity) {
                        *current = if visible {
                            Visibility::Inherited
                        } else {
                            Visibility::Hidden
                        };
                    }
                }
            }
        }
        ui_min = ui_min.min(panel.min);
        ui_max = ui_max.max(panel.max);
        ui.panels.push(panel);
    }
    if ui.panels.is_empty() {
        eprintln!("menu ui: no panels loaded for {set}");
    } else {
        ui.camera = Some(ui::setup_ui_camera(
            &mut commands,
            ui_min,
            ui_max,
            ui::UI_UNITS_PER_PIXEL,
        ));
    }

    // Fonts: `FontSet.shn` styles, resolved through the authored family name.
    if let Ok(index) = std::env::var("MENU_UI_FONT") {
        if font_set.styles.is_empty() {
            if let Some(table) = shn.registry.table("FontSet") {
                *font_set = fonts::FontSet::from_shn(table);
                println!("font: FontSet.shn loaded ({} styles)", font_set.styles.len());
            } else {
                eprintln!("font: FontSet.shn not loaded");
            }
            // `font.ini` semantics are not proven (U4); read and log only.
            if let Ok(text) =
                std::fs::read_to_string(config.client.join("ressystem").join("font.ini"))
            {
                println!("font: font.ini {:?}", fonts::parse_font_ini(&text));
            }
        }
        let style = font_set.style(&index).cloned();
        if let Some(style) = style {
            let resolver = fonts::FallbackFontResolver {
                inner: fonts::ChainFontResolver {
                    first: fonts::ClientFontResolver,
                    second: fonts::OsFontResolver,
                },
                fallback: config.client.join("ressystem").join("rod.ttf"),
            };
            match font_set.font(font_assets.as_mut(), &config.client, &resolver, &style.family) {
                Some(font) => {
                    let panel = ui
                        .panels
                        .iter()
                        .find(|panel| ui::ui_text_anchor(panel).is_some())
                        .or_else(|| ui.panels.first());
                    if let Some(panel) = panel {
                        let text = format!("{} ({})", style.index, style.family);
                        ui::spawn_ui_text(
                            &mut commands,
                            panel,
                            (ui_min, ui_max),
                            &text,
                            &style,
                            font,
                        );
                    }
                }
                None => eprintln!("font: no file for family {}", style.family),
            }
        } else {
            eprintln!("font: {index} is not in FontSet.shn");
        }
    }

    // Class models on the authored slot anchors (DL4-DL6).
    let Some(background_nif) = background_nif else {
        return;
    };
    let anchors = scene_actor::scene_anchors(&background_nif);
    if args.debug {
        let mut slots: Vec<usize> = anchors.avatar.keys().copied().collect();
        slots.sort_unstable();
        println!("scene anchors: avatar={slots:?} pick={} move={} random={}",
            anchors.pick.len(),
            anchors.move_targets.len(),
            anchors.random_move.len(),
        );
    }
    match set.as_str() {
        "charselect" => {
            let kfm_dir = resmenu.join("charselect").join("CharSelectAni");
            for (slot, class_dir, phase) in parse_ui_slots(std::env::var("MENU_UI_SLOTS").ok()) {
                let Some(kfm_path) = kfm_file_in(&kfm_dir, &class_dir) else {
                    eprintln!("menu actor slot {slot}: no KFM for {class_dir}");
                    continue;
                };
                let Some(kfm) = read_kfm(&kfm_path) else {
                    continue;
                };
                let Some(code) = scene_actor::avatar_event_code(&kfm, slot, phase) else {
                    eprintln!("menu actor slot {slot}: no {phase:?} clip in {class_dir}");
                    continue;
                };
                let Some(&anchor) = anchors.avatar.get(&slot) else {
                    // Slot 6 exists in the KFMs but has no anchor in
                    // `selectBack.nif`; do not invent one (F3).
                    eprintln!("menu actor slot {slot}: no Avatar anchor");
                    continue;
                };
                if let Some(actor) = scene_actor::spawn_scene_actor(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                    &kfm,
                    &kfm_dir,
                    &config.client,
                    &shn,
                    anchor,
                    slot,
                    code,
                ) {
                    println!(
                        "menu actor slot {slot}: {class_dir} {} event {code}",
                        kfm.nif_file_name
                    );
                    if args.debug {
                        println!(
                            "  actor root {:?} anchor {:?} slot {}",
                            actor.root, actor.anchor, actor.slot
                        );
                    }
                    actors.actors.push(actor);
                }
            }
        }
        "charcreate" => {
            let kfm_dir = resmenu.join("charcreate").join("CharCreateAni");
            let class_dir = std::env::var("MENU_UI_CLASS").unwrap_or_else(|_| "Fighter-m".to_string());
            let phase = parse_create_phase(
                std::env::var("MENU_UI_PHASE").unwrap_or_else(|_| "CreatePose".to_string()),
            );
            if let Some(kfm_path) = kfm_file_in(&kfm_dir, &class_dir) {
                if let Some(kfm) = read_kfm(&kfm_path) {
                    if let Some(code) = scene_actor::create_event_code(&kfm, phase) {
                        if let Some(&anchor) = anchors.avatar.get(&0) {
                            if let Some(actor) = scene_actor::spawn_scene_actor(
                                &mut commands,
                                &mut meshes,
                                &mut materials,
                                &mut images,
                                &kfm,
                                &kfm_dir,
                                &config.client,
                                &shn,
                                anchor,
                                0,
                                code,
                            ) {
                                println!(
                                    "menu actor: {class_dir} {phase:?} event {code}"
                                );
                                if args.debug {
                                    println!(
                                        "  actor root {:?} anchor {:?} slot {}",
                                        actor.root, actor.anchor, actor.slot
                                    );
                                }
                                actors.actors.push(actor);
                            }
                        } else {
                            eprintln!("menu actor: CreatBack.nif has no Avatar01 anchor");
                        }
                    } else {
                        eprintln!("menu actor: {class_dir} has no {phase:?} clip");
                    }
                }
            } else {
                eprintln!("menu actor: no KFM for {class_dir}");
            }
        }
        _ => {}
    }
}

/// Spawns one authored menu background NIF: parts, billboards and particles.
#[allow(clippy::too_many_arguments)]
fn spawn_menu_scene_parts(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    std_materials: &mut Assets<StandardMaterial>,
    scene: &mut MenuScene,
    nif: &Nif,
    path: &Path,
    orient: Quat,
    roots: &[PathBuf],
) {
    let (parts, animation, _) = build_nif_parts(
        meshes,
        materials,
        images,
        animations,
        nif,
        path,
        roots,
        true,
        false,
        false,
    );
    let graph = build_node_graph(nif);
    for part in parts {
        let matrix = Mat4::from_quat(orient) * part.parent_world;
        let billboard = billboard_ancestor(nif, &graph, part.node);
        if billboard.is_some() {
            if let Some(mut material) = materials.get_mut(&part.material) {
                material.base.alpha_mode = AlphaMode::Blend;
            }
        }
        let entity = commands
            .spawn((
                Mesh3d(part.mesh),
                MeshMaterial3d(part.material),
                transform_from_matrix(matrix),
            ))
            .id();
        if let Some(mode) = billboard {
            scene.billboards.push((entity, mode));
        }
        scene.parts.push((entity, part.node));
    }

    let node_worlds = animation.as_ref().map(|animation| animation.worlds(0.0));
    if let Some(worlds) = &node_worlds {
        for (index, block) in nif.blocks.iter().enumerate() {
            if !matches!(block, Block::ParticleSystem(_)) {
                continue;
            }
            let node = graph.parents.get(index).copied().flatten().unwrap_or(0);
            let world = worlds.get(node).copied().unwrap_or(Mat4::IDENTITY);
            particles::spawn_particle_clouds(
                commands,
                meshes,
                std_materials,
                nif,
                index,
                Mat4::from_quat(orient) * world,
            );
        }
    }
    if scene.animation.is_none() {
        scene.animation = animation;
    }
}

/// Picks the authored 16:9 or 4:3 scene camera for the window aspect.
///
/// TWEAK (M9.1): U3 - both files are authored, but the original selection
/// threshold is not documented; the closer authored aspect wins.
fn scene_camera_file(dir: &Path, aspect: f32) -> Option<PathBuf> {
    let wide = (aspect - 16.0 / 9.0).abs() <= (aspect - 4.0 / 3.0).abs();
    let prefix = match dir.file_name().and_then(|name| name.to_str()) {
        Some("charselect") => "SelectCam",
        Some("charcreate") => "CreatCam",
        _ => return None,
    };
    let path = dir.join(format!(
        "{prefix}_{}.nif",
        if wide { "16_9" } else { "4_3" }
    ));
    path.is_file().then_some(path)
}

/// Spawns a `Camera3d` from the authored `NiCamera` block and its parent
/// chain. Basis `orient * RotY(180)` as calibrated against the 2008 login
/// scene (D0081).
fn spawn_authored_camera(
    commands: &mut Commands,
    nif: &Nif,
    orient: Quat,
) -> Option<(Entity, Vec3)> {
    let (index, camera) = nif.blocks.iter().enumerate().find_map(|(index, block)| {
        match block {
            Block::Camera(camera) => Some((index, camera)),
            _ => None,
        }
    })?;
    let parent_world = parent_world_of(nif, index).unwrap_or(Mat4::IDENTITY);
    // The `NiCamera` block carries Gamebryo's camera-object basis (a fixed
    // -90 degree rotation, measured in both `SelectCam_*` files). The authored
    // placement is the node chain `Camera01_169` / `Camera01_43`; using the
    // camera AV basis on top turns the view away from the anchors
    // (dot -0.11 vs +0.99 measured against `Avatar0`).
    let matrix = Mat4::from_quat(orient) * parent_world;
    let mut transform = transform_from_matrix(matrix);
    // The 2016 login backdrop needs `RotY(180)` (D0081). These scene cameras
    // are authored the other way round; the basis stays identity and
    // `MENU_CAM_AXIS` keeps the login alternatives testable.
    let axis = std::env::var("MENU_CAM_AXIS").unwrap_or_default();
    let basis = match axis.as_str() {
        "ny" => Quat::from_rotation_y(std::f32::consts::PI),
        "pz" => Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        "nz" => Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
        _ => Quat::IDENTITY,
    };
    transform.rotation = transform.rotation * basis;
    let near = camera.frustum[4].abs().max(0.05);
    let far = camera.frustum[5].abs().max(100.0);
    // Gamebryo stores left/right/top/bottom as normalised tangents; the two
    // shipped files encode 16:9 (0.199/0.112 = 1.777) and 4:3. Bevy's
    // perspective projection takes the vertical FOV, so `2*atan(top)`.
    let half_height = camera.frustum[2].abs().max(camera.frustum[3].abs());
    let fov = if half_height > 1e-4 {
        2.0 * half_height.atan()
    } else {
        2.0 * (((camera.frustum[2] - camera.frustum[3]).abs() / (2.0 * near)).atan())
    };
    if std::env::var_os("MENU_TRACE_RIG").is_some() {
        println!(
            "scene camera: frustum={:?} near={near:.3} far={far:.1} fov={:.3}rad pos={:?} forward={:?}",
            camera.frustum,
            fov,
            transform.translation,
            transform.rotation * Vec3::NEG_Z
        );
        println!(
            "scene camera av: t={:?} s={} r={:?}",
            camera.av.translation, camera.av.scale, camera.av.rotation.m
        );
    }
    let position = transform.translation;
    let entity = commands
        .spawn((
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection {
                fov,
                near,
                far,
                ..default()
            }),
            transform,
        ))
        .id();
    Some((entity, position))
}

/// `slot:class-dir[:phase]` list for the character-select scene.
fn parse_ui_slots(
    value: Option<String>,
) -> Vec<(usize, String, scene_actor::AvatarPhase)> {
    use scene_actor::AvatarPhase;
    let raw = value.unwrap_or_else(|| "0:Fighter-m,1:Archer-f,2:Cleric-f,3:Mage-m".to_string());
    raw.split(',')
        .filter_map(|entry| {
            let mut parts = entry.trim().split(':');
            let slot = parts.next()?.trim().parse::<usize>().ok()?;
            let class_dir = parts.next()?.trim().to_string();
            let phase = match parts
                .next()
                .map(|phase| phase.trim().to_ascii_lowercase())
                .as_deref()
            {
                Some("activepose") => AvatarPhase::ActivePose,
                Some("activeendpose") => AvatarPhase::ActiveEndPose,
                Some("endtoreturn") => AvatarPhase::Endtoreturn,
                _ => AvatarPhase::Pose,
            };
            Some((slot, class_dir, phase))
        })
        .collect()
}

fn parse_create_phase(value: String) -> scene_actor::CreatePhase {
    match value.to_ascii_lowercase().as_str() {
        "createselect" => scene_actor::CreatePhase::CreateSelect,
        "idle" => scene_actor::CreatePhase::Idle,
        _ => scene_actor::CreatePhase::CreatePose,
    }
}

/// Case-insensitive KFM lookup by file stem inside a scene animation folder.
fn kfm_file_in(dir: &Path, stem: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let is_kfm = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("kfm"))
            .unwrap_or(false);
        let matches = path
            .file_stem()
            .and_then(|name| name.to_str())
            .map(|name| name.eq_ignore_ascii_case(stem))
            .unwrap_or(false);
        if is_kfm && matches {
            return Some(path);
        }
    }
    None
}

fn read_kfm(path: &Path) -> Option<fiesta_nif::Kfm> {
    match std::fs::read(path) {
        Ok(data) => match fiesta_nif::parse_kfm(&data) {
            Ok(kfm) => Some(kfm),
            Err(error) => {
                eprintln!("menu actor: parse {}: {error}", path.display());
                None
            }
        },
        Err(error) => {
            eprintln!("menu actor: read {}: {error}", path.display());
            None
        }
    }
}

fn animate_menu_scene(
    time: Res<Time>,
    mut scene: ResMut<MenuScene>,
    mut transforms: Query<&mut Transform>,
) {
    let forced_time = std::env::var("MENU_SCENE_TIME")
        .ok()
        .and_then(|value| value.parse::<f32>().ok());
    scene.time = forced_time.unwrap_or(scene.time + time.delta_secs());
    let worlds = scene
        .animation
        .as_ref()
        .map(|animation| animation.worlds(scene.time));
    if let Some(worlds) = &worlds {
        for &(entity, node) in &scene.parts {
            if let Ok(mut transform) = transforms.get_mut(entity) {
                let world = worlds.get(node).copied().unwrap_or(Mat4::IDENTITY);
                *transform = transform_from_matrix(Mat4::from_quat(scene.orient) * world);
            }
        }
    }

    let camera_position = scene
        .camera
        .and_then(|entity| transforms.get(entity).ok())
        .map(|transform| transform.translation)
        .unwrap_or(scene.camera_position);
    for &(entity, mode) in &scene.billboards {
        if let Ok(mut transform) = transforms.get_mut(entity) {
            let position = transform.translation;
            let scale = transform.scale;
            let direction = camera_position - position;
            if direction.length_squared() < 1e-6 {
                continue;
            }
            let rotation = match mode {
                // Rotate about up only.
                4 | 5 => Quat::from_rotation_y(direction.x.atan2(direction.z)),
                // Face the camera; keep the quad's +Z toward it.
                _ => {
                    let look = Transform::from_translation(position)
                        .looking_at(camera_position, Vec3::Y)
                        .rotation;
                    look * Quat::from_rotation_y(std::f32::consts::PI)
                }
            };
            *transform = Transform {
                translation: position,
                rotation,
                scale,
            };
        }
    }

    if let Some(rig) = &scene.rig {
        let t = scene.time.clamp(0.0, rig.stop.max(0.0));
        let position = sample_rig_position(&rig.keys, rig.base, t);
        let camera_position =
            (Mat4::from_quat(scene.orient) * Mat4::from_translation(position))
                .w_axis
                .truncate();
        let target = worlds.as_ref().and_then(|worlds| {
            worlds.get(rig.look_at).map(|world| {
                (Mat4::from_quat(scene.orient) * *world)
                    .w_axis
                    .truncate()
            })
        });
        if let (Some(camera), Some(target)) = (scene.camera, target) {
            if let Ok(mut transform) = transforms.get_mut(camera) {
                *transform =
                    Transform::from_translation(camera_position).looking_at(target, Vec3::Y);
            }
        }
    }

    if let (Some(camera), Some(target_node)) = (scene.camera, scene.target_node) {
        if scene.rig.is_none() {
            if let Some(worlds) = &worlds {
                if let Some(target) = worlds.get(target_node) {
                    let target = (Mat4::from_quat(scene.orient) * *target)
                        .w_axis
                        .truncate();
                    if let Ok(mut transform) = transforms.get_mut(camera) {
                        transform.translation = scene.camera_position;
                        transform.look_at(target, Vec3::Y);
                    }
                }
            }
        }
    }
}

/// Same authored morph/UV/alpha tracks as a map scene, driven by the menu's
/// clock. One generic animation path so menu and map NIFs do not diverge.
fn animate_menu_objects(
    scene: Res<MenuScene>,
    animations: Res<MapAnimations>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
) {
    let now = scene.time;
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
}

fn setup_menu_app(app: &mut App, args: &Args, screenshot: &str) {
    app.add_message::<MenuCommand>()
        .insert_resource(MenuConfig {
            client: args.client.clone(),
        })
        .insert_resource(MenuCapture {
            frame: args.capture_frame,
            exit: args.exit_frame,
            path: screenshot.to_string(),
        })
        .insert_resource(load_menu_maps())
        .insert_resource(MenuState {
            screen: if args.menu_maps {
                MenuScreen::Maps
            } else {
                MenuScreen::Main
            },
            page: 0,
        })
        .init_resource::<MenuArt>()
        .init_resource::<MenuScene>()
        .init_resource::<MapAnimations>()
        .init_resource::<ui::UiPanels>()
        .init_resource::<scene_actor::SceneActors>()
        .init_resource::<fonts::FontSet>()
        .add_systems(
            OnEnter(AppMode::Menu),
            (
                spawn_menu_camera,
                load_menu_art,
                spawn_menu_background,
                spawn_ui_set_scene,
            )
                .chain(),
        )
        .add_systems(OnExit(AppMode::Menu), despawn_scene)
        .add_systems(
            Update,
            (
                menu_title,
                menu_escape,
                menu_capture,
                animate_menu_scene,
                animate_menu_objects,
                scene_actor::animate_scene_actors,
                particles::update_particle_clouds,
                menu_ui,
                menu_commands,
                menu_auto_select,
            )
                .chain()
                .run_if(in_state(AppMode::Menu)),
        );
}

fn menu_auto_select(mut done: Local<bool>, mut out: MessageWriter<MenuCommand>) {
    if *done {
        return;
    }
    *done = true;
    if let Ok(name) = std::env::var("MENU_AUTO_MAP") {
        out.write(MenuCommand(MenuAction::Map(name)));
    } else if std::env::var_os("MENU_AUTO_START").is_some() {
        out.write(MenuCommand(MenuAction::Start));
    }
}

fn menu_title(mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    if let Ok(mut window) = windows.single_mut() {
        if window.title != "Fiesta | Menue" {
            window.title = "Fiesta | Menue".to_string();
        }
    }
}

#[derive(Resource)]
struct MenuCapture {
    frame: Option<u32>,
    exit: Option<u32>,
    path: String,
}

fn menu_capture(mut commands: Commands, mut frame: Local<u32>, capture: Res<MenuCapture>) {
    *frame += 1;
    if capture.frame == Some(*frame) {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(PathBuf::from(&capture.path)));
    }
    if capture.exit == Some(*frame) {
        std::process::exit(0);
    }
}

fn load_menu_maps() -> MenuMaps {
    let names = manifest::find_manifest()
        .and_then(|path| manifest::load(&path).ok())
        .map(|loaded| {
            sorted_map_entries(&loaded)
                .into_iter()
                .map(|entry| entry.name.clone())
                .collect()
        })
        .unwrap_or_default();
    MenuMaps(names)
}

fn load_menu_art(mut images: ResMut<Assets<Image>>, mut art: ResMut<MenuArt>) {
    // The START art lives in the repository, not in the game client.
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("assets")
        .join("start_button.png");
    art.start = load_image(&path).map(|image| images.add(image));
}

fn menu_escape(keys: Res<ButtonInput<KeyCode>>) {
    if keys.just_pressed(KeyCode::Escape) {
        std::process::exit(0);
    }
}

fn menu_button(
    parent: &mut ChildSpawnerCommands<'_>,
    label: &str,
    action: MenuAction,
    width: f32,
) {
    let click = action.clone();
    parent
        .spawn((
            Button,
            action,
            Node {
                width: Val::Px(width),
                height: Val::Px(40.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.10, 0.14, 0.22, 0.95)),
            BorderColor::all(Color::srgb(0.45, 0.55, 0.75)),
        ))
        .observe(move |_: On<Activate>, mut out: MessageWriter<MenuCommand>| {
            out.write(MenuCommand(click.clone()));
        })
        .with_children(|button| {
            button.spawn((
                Text::new(label),
                TextFont {
                    font_size: bevy::text::FontSize::Px(17.0),
                    ..default()
                },
                TextColor(Color::srgb(0.94, 0.96, 1.0)),
            ));
        });
}

fn menu_ui(
    mut commands: Commands,
    state: Res<MenuState>,
    maps: Res<MenuMaps>,
    art: Res<MenuArt>,
    roots: Query<Entity, With<MenuRoot>>,
) {
    // M9.1: with `MENU_UI_SET` the authored resmenu UI replaces the launcher;
    // otherwise both draw on top of each other.
    if std::env::var_os("MENU_UI_SET").is_some() {
        for entity in &roots {
            commands.entity(entity).despawn();
        }
        return;
    }
    if !state.is_changed() && !art.is_changed() && !roots.is_empty() {
        return;
    }
    for entity in &roots {
        commands.entity(entity).despawn();
    }

    let root = commands
        .spawn((
            MenuRoot,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.012, 0.020, 0.035, 0.45)),
        ))
        .id();

    commands.entity(root).with_children(|parent| {
        parent.spawn((
            Text::new("FIESTA"),
            TextFont {
                font_size: bevy::text::FontSize::Px(52.0),
                ..default()
            },
            TextColor(Color::srgb(0.96, 0.91, 0.62)),
        ));

        match state.screen {
            MenuScreen::Main => {
                if let Some(handle) = &art.start {
                    parent
                        .spawn((
                            Button,
                            MenuAction::Start,
                            ImageNode::new(handle.clone()),
                            Node {
                                width: Val::Px(430.0),
                                height: Val::Px(105.0),
                                ..default()
                            },
                        ))
                        .observe(
                            |_: On<Activate>, mut out: MessageWriter<MenuCommand>| {
                                out.write(MenuCommand(MenuAction::Start));
                            },
                        );
                } else {
                    menu_button(parent, "Charakter Viewer", MenuAction::Start, 300.0);
                }
                menu_button(parent, "Karte waehlen", MenuAction::Maps, 300.0);
                parent.spawn((
                    Text::new("F1 bringt dich aus Spiel und Karte hierher zurueck"),
                    TextFont {
                        font_size: bevy::text::FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.55, 0.62, 0.74)),
                ));
            }
            MenuScreen::Maps => {
                let start = state.page * MAPS_PER_PAGE;
                let names: Vec<String> = maps
                    .0
                    .iter()
                    .skip(start)
                    .take(MAPS_PER_PAGE)
                    .cloned()
                    .collect();
                parent.spawn((
                    Text::new(if maps.0.is_empty() {
                        "Keine maps/manifest.ini gefunden".to_string()
                    } else {
                        format!("Karte waehlen  (Seite {}/{} )", state.page + 1, menu_pages(&maps))
                    }),
                    TextFont {
                        font_size: bevy::text::FontSize::Px(20.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.85, 0.88, 0.96)),
                ));
                parent
                    .spawn(Node {
                        display: Display::Grid,
                        grid_template_columns: RepeatedGridTrack::flex(5, 1.0),
                        row_gap: Val::Px(7.0),
                        column_gap: Val::Px(7.0),
                        ..default()
                    })
                    .with_children(|grid| {
                        for name in names {
                            let action = MenuAction::Map(name.clone());
                            let label = name.clone();
                            let click = action.clone();
                            grid.spawn((
                                Button,
                                action,
                                Node {
                                    width: Val::Px(178.0),
                                    height: Val::Px(32.0),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(5.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.08, 0.11, 0.17, 0.95)),
                                BorderColor::all(Color::srgb(0.30, 0.38, 0.52)),
                            ))
                            .observe(
                                move |_: On<Activate>, mut out: MessageWriter<MenuCommand>| {
                                    out.write(MenuCommand(click.clone()));
                                },
                            )
                            .with_children(move |button| {
                                button.spawn((
                                    Text::new(label),
                                    TextFont {
                                        font_size: bevy::text::FontSize::Px(13.0),
                                        ..default()
                                    },
                                    TextColor(Color::srgb(0.88, 0.90, 0.96)),
                                ));
                            });
                        }
                    });

                parent
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(10.0),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|row| {
                        menu_button(row, "Hauptmenue", MenuAction::Back, 150.0);
                        menu_button(row, "< Seite", MenuAction::Page(-1), 110.0);
                        menu_button(row, "Seite >", MenuAction::Page(1), 110.0);
                    });
            }
        }
    });
}

fn menu_pages(maps: &MenuMaps) -> usize {
    ((maps.0.len() + MAPS_PER_PAGE - 1) / MAPS_PER_PAGE).max(1)
}

fn menu_commands(
    mut messages: MessageReader<MenuCommand>,
    mut state: ResMut<MenuState>,
    maps: Res<MenuMaps>,
    mut pending: ResMut<PendingSelection>,
    mut next: ResMut<NextState<AppMode>>,
) {
    for message in messages.read() {
        match &message.0 {
            MenuAction::Start => {
                pending.target = AppMode::Character;
                pending.map = None;
                pending.class = Some("Fighter-m".to_string());
                next.set(AppMode::Loading);
            }
            MenuAction::Maps => {
                state.screen = MenuScreen::Maps;
                state.page = 0;
            }
            MenuAction::Back => {
                state.screen = MenuScreen::Main;
            }
            MenuAction::Page(delta) => {
                let pages = menu_pages(&maps) as i32;
                state.page = (state.page as i32 + delta).clamp(0, pages - 1) as usize;
            }
            MenuAction::Map(name) => {
                pending.target = AppMode::Map;
                pending.map = Some(name.clone());
                pending.class = None;
                next.set(AppMode::Loading);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec3_key(time: f32, x: f32, y: f32, z: f32) -> fiesta_nif::Vec3Key {
        fiesta_nif::Vec3Key {
            time,
            value: fiesta_nif::Vec3 { x, y, z },
            ..default()
        }
    }

    #[test]
    fn controller_time_wraps_and_scales() {
        assert!((wrap_controller_time(12.0, 0.0, 10.0, 1.0, 0.0) - 2.0).abs() < 1e-5);
        assert!((wrap_controller_time(1.5, 0.0, 10.0, 2.0, 0.0) - 3.0).abs() < 1e-5);
        assert!((wrap_controller_time(2.0, 0.0, 0.0, 1.0, 0.0) - 2.0).abs() < 1e-5);
    }

    #[test]
    fn node_track_interpolates_translation() {
        let track = NodeTrack {
            node: 0,
            base_translation: Vec3::ZERO,
            base_rotation: Quat::IDENTITY,
            base_scale: 1.0,
            translations: vec![vec3_key(0.0, 0.0, 0.0, 0.0), vec3_key(10.0, 10.0, 0.0, 0.0)],
            rotations: Vec::new(),
            euler_rotations: Vec::new(),
            scales: Vec::new(),
            start_time: 0.0,
            stop_time: 10.0,
            frequency: 1.0,
            phase: 0.0,
            cycle_flags: 0,
        };

        let matrix = track.sample(5.0);
        assert!((matrix.w_axis.x - 5.0).abs() < 1e-5);
        let wrapped = track.sample(15.0);
        assert!((wrapped.w_axis.x - 5.0).abs() < 1e-5);
    }

    #[test]
    fn interpolator_sentinels_fall_back_to_static_transform() {
        let fallback_t = Vec3::new(6400.0, -100.0, 343.0);
        let translation = sane_interpolator_translation(Vec3::splat(-f32::MAX), fallback_t);
        assert_eq!(translation, fallback_t);
        assert_eq!(
            sane_interpolator_scale(-f32::MAX, 1.0),
            1.0,
            "FLT_MAX scale must not collapse the node"
        );
        assert_eq!(
            sane_interpolator_rotation(Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), Quat::IDENTITY),
            Quat::IDENTITY
        );
        assert_eq!(
            sane_interpolator_translation(Vec3::new(1.0, 2.0, 3.0), fallback_t),
            Vec3::new(1.0, 2.0, 3.0)
        );
    }

    #[test]
    fn node_animation_moves_child_world() {
        let track = NodeTrack {
            node: 0,
            base_translation: Vec3::ZERO,
            base_rotation: Quat::IDENTITY,
            base_scale: 1.0,
            translations: vec![vec3_key(0.0, 0.0, 0.0, 0.0), vec3_key(10.0, 10.0, 0.0, 0.0)],
            rotations: Vec::new(),
            euler_rotations: Vec::new(),
            scales: Vec::new(),
            start_time: 0.0,
            stop_time: 10.0,
            frequency: 1.0,
            phase: 0.0,
            cycle_flags: 0,
        };
        let animation = NodeAnimation {
            parents: vec![None, Some(0)],
            children: vec![vec![1], Vec::new()],
            locals: vec![Mat4::from_translation(Vec3::new(2.0, 0.0, 0.0)), Mat4::IDENTITY],
            tracks: vec![track],
        };

        let worlds = animation.worlds(5.0);
        assert!((worlds[1].w_axis.x - 5.0).abs() < 1e-5);
    }

    #[test]
    fn locomotion_codes_are_the_authored_fighter_clips() {
        assert_eq!(locomotion_code(Locomotion::Stand), 101010);
        assert_eq!(locomotion_code(Locomotion::Walk), 201010);
    }

    #[test]
    fn actor_foot_offset_puts_the_lowest_point_on_the_feet() {
        // Measured set200 composition: lowest skinned point at z = -0.12.
        let min_z = -0.12;
        let offset = actor_foot_offset(min_z);
        let foot_gap = offset + CHARACTER_SCALE * min_z;
        assert!(foot_gap.abs() < 1e-4);
        assert!((offset - CHARACTER_SCALE * 0.12).abs() < 1e-4);
    }

    #[test]
    fn locomotion_name_check_rejects_foreign_clips() {
        assert!(locomotion_name_matches(
            Locomotion::Stand,
            "Fig-m_Bip01_NorStd_One.kf"
        ));
        assert!(locomotion_name_matches(
            Locomotion::Walk,
            "Fig-m_Bip01_Walk_One.kf"
        ));
        assert!(!locomotion_name_matches(
            Locomotion::Stand,
            "Fig-m_Bip01_Walk_One.kf"
        ));
        assert!(!locomotion_name_matches(
            Locomotion::Walk,
            "Fig-m_Bip01_NorStd_One.kf"
        ));
    }

    fn synthetic_kfm(animations: &[(i32, &str)]) -> fiesta_nif::Kfm {
        fiesta_nif::Kfm {
            version: "2.0.0.0b".to_string(),
            version_kind: fiesta_nif::kfm::KfmVersion::V2000b,
            nif_file_name: "set200.nif".to_string(),
            master: "Bip01".to_string(),
            unknown_byte: 0,
            unknown_int_1: 0,
            unknown_int_2: 0,
            unknown_float_1: 0.0,
            unknown_float_2: 0.0,
            animations: animations
                .iter()
                .map(|(event_code, kf_file_name)| fiesta_nif::KfmAnimation {
                    event_code: *event_code,
                    name: None,
                    kf_file_name: (*kf_file_name).to_string(),
                    index: 0,
                    transitions: Vec::new(),
                })
                .collect(),
            unknown_int_3: 0,
        }
    }

    #[test]
    fn locomotion_resolution_uses_the_authored_code_scheme() {
        // Reference table, deliberately out of order: the first `norstd`
        // entry wins, walk comes from the code scheme `stand + 100000`.
        let kfm = synthetic_kfm(&[
            (201070, "Fig-m_Bip01_Walk_TwoHandAxe.kf"),
            (101010, "Fig-m_Bip01_NorStd_One.kf"),
            (201010, "Fig-m_Bip01_Walk_One.kf"),
            (101020, "Fig-m_Bip01_NorStd_Two.kf"),
        ]);
        assert_eq!(
            resolve_locomotion_clip(&kfm, Locomotion::Stand),
            Some(101010)
        );
        assert_eq!(
            resolve_locomotion_clip(&kfm, Locomotion::Walk),
            Some(201010)
        );
        // Joker spells it `Norstd`; the name check is case-insensitive.
        assert!(locomotion_name_matches(
            Locomotion::Stand,
            "Joker-M_Bip01_Norstd.kf"
        ));
        // Missing walk code falls back to the first `walk` name entry.
        let no_walk_family = synthetic_kfm(&[
            (101010, "Cab-m_Bip01_NorStd_One.kf"),
            (201070, "Cab-m_Bip01_Walk_TwoHandAxe.kf"),
            (201080, "Cab-m_Bip01_Walk_sp-ham.kf"),
        ]);
        assert_eq!(
            resolve_locomotion_clip(&no_walk_family, Locomotion::Walk),
            Some(201070)
        );
        // No stand entry at all: the actor renders static, no clip.
        let no_stand = synthetic_kfm(&[(202000, "X_Bip01_Run_Non.kf")]);
        assert_eq!(resolve_locomotion_clip(&no_stand, Locomotion::Stand), None);
    }
}

