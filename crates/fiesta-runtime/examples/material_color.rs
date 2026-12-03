//! Same-instance material-colour capture harness.
//!
//! One original NIF instance is spawned through the normal `build_nif_parts`
//! path, its materials are cloned and remapped exactly like the menu, and the
//! camera stays fixed. The harness captures the instance at `--time-a`,
//! advances only the material colour tracks to `--time-b`, captures again, and
//! writes a deterministic pixel-difference summary.
//!
//! Authored alpha tracks are applied at both times so a transparent effect is
//! visible; they are material state, not colour state. Authored `APP_CULLED`
//! flags are respected; set `NIF_KEEP_CULLED=1` for parts that a standalone
//! harness cannot show through an effect-system visibility controller, and
//! state that override in the evidence. The run warns when the selected
//! materials have no authored alpha controller.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::WindowResolution;

use fiesta_runtime::map_animation::{
    MapAlphaAnimation, MapAnimations, MapColorAnimation, MaterialColorField,
    apply_color_animations, clone_instance_material, instance_alpha_channels,
    instance_color_channels,
};
use fiesta_runtime::material::FiestaMaterialPlugin;
use fiesta_runtime::nif_loader::read_nif;
use fiesta_runtime::nif_query::{billboard_ancestor, rot_z_up};
use fiesta_runtime::scene_build::{build_nif_parts, position_bounds};
use fiesta_runtime::transform_from_matrix;

fn main() -> ExitCode {
    let args = Args::parse();
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            resolution: WindowResolution::new(1280, 720),
            ..default()
        }),
        ..default()
    }))
    .add_plugins(FiestaMaterialPlugin)
    .init_resource::<MapAnimations>()
    .init_resource::<Harness>()
    .insert_resource(HarnessRequest {
        client: args.client,
        nif: args.nif,
        screenshot_a: args.screenshot_a,
        screenshot_b: args.screenshot_b,
        diff: args.diff,
        time_a: args.time_a,
        time_b: args.time_b,
        capture_frame_a: args.capture_frame_a,
        capture_frame_b: args.capture_frame_b,
        field: args.field,
        node: args.node,
        no_lights: args.no_lights,
        alpha_time: args.alpha_time,
        debug: args.debug,
    })
    .add_systems(Startup, setup)
    .add_systems(
        Update,
        (apply_material_time, orient_billboards, capture).chain(),
    );
    app.run();
    ExitCode::SUCCESS
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FieldFilter {
    All,
    Diffuse,
    Emissive,
    Ambient,
    Specular,
}

impl FieldFilter {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "all" => Some(Self::All),
            "diffuse" => Some(Self::Diffuse),
            "emissive" => Some(Self::Emissive),
            "ambient" => Some(Self::Ambient),
            "specular" => Some(Self::Specular),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Diffuse => "diffuse",
            Self::Emissive => "emissive",
            Self::Ambient => "ambient",
            Self::Specular => "specular",
        }
    }

    fn matches(self, field: MaterialColorField) -> bool {
        match self {
            Self::All => true,
            Self::Diffuse => field == MaterialColorField::Diffuse,
            Self::Emissive => field == MaterialColorField::Emissive,
            Self::Ambient => field == MaterialColorField::Ambient,
            Self::Specular => field == MaterialColorField::Specular,
        }
    }
}

struct Args {
    client: PathBuf,
    nif: PathBuf,
    screenshot_a: PathBuf,
    screenshot_b: PathBuf,
    diff: PathBuf,
    time_a: f32,
    time_b: f32,
    capture_frame_a: u32,
    capture_frame_b: u32,
    field: FieldFilter,
    node: Option<usize>,
    no_lights: bool,
    alpha_time: Option<f32>,
    debug: bool,
}

impl Args {
    fn parse() -> Self {
        let mut client = None;
        let mut nif = None;
        let mut screenshot_a = PathBuf::from("screenshots/login/material-color-same-a.png");
        let mut screenshot_b = PathBuf::from("screenshots/login/material-color-same-b.png");
        let mut diff = PathBuf::from("screenshots/login/material-color-same-diff.txt");
        let mut time_a = 0.25f32;
        let mut time_b = 0.75f32;
        let mut capture_frame_a = 180u32;
        let mut capture_frame_b = 240u32;
        let mut field = FieldFilter::All;
        let mut node = None;
        let mut no_lights = false;
        let mut alpha_time = None;
        let mut debug = false;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--client" => client = args.next().map(PathBuf::from),
                "--nif" => nif = args.next().map(PathBuf::from),
                "--screenshot-a" => {
                    if let Some(value) = args.next() {
                        screenshot_a = PathBuf::from(value);
                    }
                }
                "--screenshot-b" => {
                    if let Some(value) = args.next() {
                        screenshot_b = PathBuf::from(value);
                    }
                }
                "--diff" => {
                    if let Some(value) = args.next() {
                        diff = PathBuf::from(value);
                    }
                }
                "--time-a" => time_a = args.next().and_then(|v| v.parse().ok()).unwrap_or(time_a),
                "--time-b" => time_b = args.next().and_then(|v| v.parse().ok()).unwrap_or(time_b),
                "--capture-frame-a" => {
                    capture_frame_a = args
                        .next()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(capture_frame_a)
                }
                "--capture-frame-b" => {
                    capture_frame_b = args
                        .next()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(capture_frame_b)
                }
                "--field" => {
                    if let Some(value) = args.next() {
                        match FieldFilter::parse(&value) {
                            Some(parsed) => field = parsed,
                            None => {
                                eprintln!("unknown field filter: {value}");
                                std::process::exit(2);
                            }
                        }
                    }
                }
                "--node" => node = args.next().and_then(|v| v.parse().ok()),
                "--no-lights" => no_lights = true,
                "--alpha-time" => alpha_time = args.next().and_then(|v| v.parse().ok()),
                "--debug" => debug = true,
                other => eprintln!("unknown argument: {other}"),
            }
        }
        let Some(client) = client else {
            eprintln!("--client DIR is required");
            std::process::exit(2);
        };
        let Some(nif) = nif else {
            eprintln!("--nif FILE is required");
            std::process::exit(2);
        };
        if capture_frame_b <= capture_frame_a {
            eprintln!("--capture-frame-b must be greater than --capture-frame-a");
            std::process::exit(2);
        }
        Self {
            client,
            nif,
            screenshot_a,
            screenshot_b,
            diff,
            time_a,
            time_b,
            capture_frame_a,
            capture_frame_b,
            field,
            node,
            no_lights,
            alpha_time,
            debug,
        }
    }
}

#[derive(Resource)]
struct HarnessRequest {
    client: PathBuf,
    nif: PathBuf,
    screenshot_a: PathBuf,
    screenshot_b: PathBuf,
    diff: PathBuf,
    time_a: f32,
    time_b: f32,
    capture_frame_a: u32,
    capture_frame_b: u32,
    field: FieldFilter,
    node: Option<usize>,
    no_lights: bool,
    alpha_time: Option<f32>,
    debug: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    BeforeA,
    WaitA,
    BeforeB,
    WaitB,
    Done,
}

#[derive(Resource, Default)]
struct Harness {
    colors: Vec<MapColorAnimation>,
    alphas: Vec<MapAlphaAnimation>,
    billboards: Vec<(Entity, u16)>,
    time_a: f32,
    time_b: f32,
    alpha_time: Option<f32>,
    phase: Phase,
    frame: u32,
    capture_frame_a: u32,
    capture_frame_b: u32,
    screenshot_a: PathBuf,
    screenshot_b: PathBuf,
    diff: PathBuf,
    field: FieldFilter,
    a_done: Arc<AtomicBool>,
    b_done: Arc<AtomicBool>,
    a_error: Arc<Mutex<Option<String>>>,
    b_error: Arc<Mutex<Option<String>>>,
    ready: bool,
}

impl Default for FieldFilter {
    fn default() -> Self {
        Self::All
    }
}

fn setup(
    mut commands: Commands,
    request: Res<HarnessRequest>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<fiesta_runtime::MapMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut animations: ResMut<MapAnimations>,
    mut harness: ResMut<Harness>,
) {
    let nif = match read_nif(&request.nif) {
        Ok(nif) => nif,
        Err(error) => {
            eprintln!("read {}: {error}", request.nif.display());
            std::process::exit(2);
        }
    };
    let roots = vec![request.client.clone()];
    let (parts, _, _) = build_nif_parts(
        &mut meshes,
        &mut materials,
        &mut images,
        &mut animations,
        &nif,
        &request.nif,
        &roots,
        true,
        false,
        false,
    );
    if parts.is_empty() {
        eprintln!("no renderable parts in {}", request.nif.display());
        std::process::exit(2);
    }

    let orient = rot_z_up();
    let graph = fiesta_runtime::scene_graph::build_node_graph(&nif);
    let mut mapping = std::collections::HashMap::new();
    let mut instance_nodes = std::collections::HashMap::new();
    let mut instances = Vec::new();
    for part in &parts {
        let Some(material) = clone_instance_material(&mut materials, &part.material) else {
            continue;
        };
        mapping.insert(part.material.clone(), material.clone());
        instance_nodes.insert(material.clone(), part.node);
        let billboard = billboard_ancestor(&nif, &graph, part.node);
        if billboard.is_some() {
            // Same authored billboard blending choice as the menu path.
            if let Some(mut template) = materials.get_mut(&material) {
                template.base.alpha_mode = AlphaMode::Blend;
            }
        }
        instances.push((part, material, billboard));
    }

    let all_colors = instance_color_channels(&animations.colors, &mapping);
    let colors: Vec<MapColorAnimation> = all_colors
        .into_iter()
        .filter(|color| request.field.matches(color.field))
        .filter(|color| match request.node {
            Some(node) => instance_nodes.get(&color.material).copied() == Some(node),
            None => true,
        })
        .collect();
    let selected_materials: std::collections::HashSet<_> =
        colors.iter().map(|color| color.material.clone()).collect();
    let alphas: Vec<MapAlphaAnimation> = instance_alpha_channels(&animations.alphas, &mapping)
        .into_iter()
        .filter(|alpha| selected_materials.contains(&alpha.material))
        .collect();

    if colors.is_empty() {
        eprintln!(
            "no material-colour channels matched field {} in {}",
            request.field.label(),
            request.nif.display()
        );
        std::process::exit(2);
    }

    let animated: std::collections::HashSet<_> =
        colors.iter().map(|color| color.material.clone()).collect();
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let mut framed = false;
    for (part, material, _) in &instances {
        if !animated.contains(material) {
            continue;
        }
        framed = true;
        extend_bounds(&mut min, &mut max, part, orient);
    }
    if !framed {
        for (part, _, _) in &instances {
            extend_bounds(&mut min, &mut max, part, orient);
        }
    }
    let center = (min + max) * 0.5;
    let size = (max - min).max(Vec3::splat(1.0));
    if request.debug {
        for (part, material, billboard) in &instances {
            let (local_min, local_max) = position_bounds(&part.base_positions);
            println!(
                "part {:?} node={} billboard={billboard:?} culled={} animated={} local={local_min:?}..{local_max:?}",
                part.name,
                part.node,
                part.culled,
                animated.contains(material)
            );
        }
        println!("frame center={center:?} size={size:?}");
    }

    for (part, material, billboard) in instances {
        let transform = Transform::from_translation(Vec3::ZERO)
            * transform_from_matrix(Mat4::from_quat(orient) * part.parent_world);
        let culled = part.culled && std::env::var_os("NIF_KEEP_CULLED").is_none();
        let entity = commands
            .spawn((
                Mesh3d(part.mesh.clone()),
                MeshMaterial3d(material),
                transform,
                if culled {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                },
            ))
            .id();
        if let Some(mode) = billboard {
            harness.billboards.push((entity, mode));
        }
    }

    harness.colors = colors;
    harness.alphas = alphas;
    harness.time_a = request.time_a;
    harness.time_b = request.time_b;
    harness.alpha_time = request.alpha_time;
    harness.capture_frame_a = request.capture_frame_a;
    harness.capture_frame_b = request.capture_frame_b;
    harness.screenshot_a = request.screenshot_a.clone();
    harness.screenshot_b = request.screenshot_b.clone();
    harness.diff = request.diff.clone();
    harness.field = request.field;
    harness.ready = true;

    let distance = size.length().max(5.0) * 1.3;
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 45.0_f32.to_radians(),
            near: 0.05,
            far: distance * 10.0,
            ..default()
        }),
        Transform::from_translation(center + Vec3::new(0.0, size.y * 0.15, distance))
            .looking_at(center, Vec3::Y),
    ));
    if !request.no_lights {
        commands.spawn((
            AmbientLight {
                color: Color::WHITE,
                brightness: 800.0,
                ..default()
            },
            Transform::default(),
        ));
        commands.spawn((
            DirectionalLight {
                illuminance: 12_000.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_rotation(Quat::from_rotation_x(-1.0)),
        ));
    }

    println!(
        "harness: parts={} colors={} alphas={} field={} node={:?} time_a={} time_b={} alpha_time={:?}",
        parts.len(),
        harness.colors.len(),
        harness.alphas.len(),
        harness.field.label(),
        request.node,
        harness.time_a,
        harness.time_b,
        harness.alpha_time
    );
    if harness.alphas.is_empty() {
        println!("warning: no alpha controllers; authored transparent materials may be invisible");
    }
}

fn extend_bounds(
    min: &mut Vec3,
    max: &mut Vec3,
    part: &fiesta_runtime::scene_build::CachedPart,
    orient: Quat,
) {
    let (local_min, local_max) = position_bounds(&part.base_positions);
    for corner in [local_min, local_max] {
        let world = (Mat4::from_quat(orient) * part.parent_world * Mat4::from_translation(corner))
            .w_axis
            .truncate();
        *min = min.min(world);
        *max = max.max(world);
    }
}

fn apply_material_time(
    harness: Res<Harness>,
    mut materials: ResMut<Assets<fiesta_runtime::MapMaterial>>,
) {
    if !harness.ready {
        return;
    }
    let time = match harness.phase {
        Phase::BeforeA | Phase::WaitA => harness.time_a,
        Phase::BeforeB | Phase::WaitB => harness.time_b,
        Phase::Done => return,
    };
    // Authored alpha tracks are visibility state, not colour. `--alpha-time`
    // holds them at one authored time while the colour track advances, so the
    // diff measures colour rather than opacity. Without it the alpha track
    // follows the capture time.
    let alpha_at = harness.alpha_time.unwrap_or(time);
    for alpha in &harness.alphas {
        if let Some(mut material) = materials.get_mut(&alpha.material) {
            let value = alpha.track.eval(alpha_at).clamp(0.0, 1.0);
            material.base.base_color.set_alpha(value);
        }
    }
    apply_color_animations(&harness.colors, &mut materials, time);
}

fn orient_billboards(
    mut transforms: Query<(&mut Transform, Option<&Camera3d>)>,
    harness: Res<Harness>,
) {
    if !harness.ready {
        return;
    }
    let Some(position) = transforms
        .iter()
        .find_map(|(transform, camera)| camera.is_some().then_some(transform.translation))
    else {
        return;
    };
    for &(entity, mode) in &harness.billboards {
        let Ok((mut transform, _)) = transforms.get_mut(entity) else {
            continue;
        };
        let translation = transform.translation;
        let scale = transform.scale;
        let direction = position - translation;
        if direction.length_squared() < 1e-6 {
            continue;
        }
        let rotation = match mode {
            // The authored quad front is -Z. `billboardUp` modes yaw only.
            1 | 4 => Quat::from_rotation_y(direction.x.atan2(direction.z)),
            _ => {
                Transform::from_translation(translation)
                    .looking_at(position, Vec3::Y)
                    .rotation
            }
        };
        *transform = Transform {
            translation,
            rotation,
            scale,
        };
    }
}

fn capture(mut commands: Commands, mut harness: ResMut<Harness>) {
    if !harness.ready || harness.phase == Phase::Done {
        return;
    }
    harness.frame += 1;

    match harness.phase {
        Phase::BeforeA if harness.frame >= harness.capture_frame_a => {
            harness.phase = Phase::WaitA;
            spawn_capture(
                &mut commands,
                harness.screenshot_a.clone(),
                harness.a_done.clone(),
                harness.a_error.clone(),
                "a",
            );
        }
        Phase::WaitA if harness.a_done.load(Ordering::SeqCst) => {
            if let Some(error) = harness.a_error.lock().unwrap().clone() {
                fail(&format!("capture a: {error}"));
            }
            println!("captured {}", harness.screenshot_a.display());
            harness.phase = Phase::BeforeB;
        }
        Phase::BeforeB if harness.frame >= harness.capture_frame_b => {
            harness.phase = Phase::WaitB;
            spawn_capture(
                &mut commands,
                harness.screenshot_b.clone(),
                harness.b_done.clone(),
                harness.b_error.clone(),
                "b",
            );
        }
        Phase::WaitB if harness.b_done.load(Ordering::SeqCst) => {
            if let Some(error) = harness.b_error.lock().unwrap().clone() {
                fail(&format!("capture b: {error}"));
            }
            println!("captured {}", harness.screenshot_b.display());
            harness.phase = Phase::Done;
            match write_diff(
                &harness.screenshot_a,
                &harness.screenshot_b,
                &harness.diff,
                harness.time_a,
                harness.time_b,
                harness.field,
            ) {
                Ok(summary) => {
                    println!("{summary}");
                    std::process::exit(0);
                }
                Err(error) => fail(&format!("diff: {error}")),
            }
        }
        _ => {}
    }
}

fn spawn_capture(
    commands: &mut Commands,
    path: PathBuf,
    done: Arc<AtomicBool>,
    error: Arc<Mutex<Option<String>>>,
    label: &'static str,
) {
    commands.spawn(Screenshot::primary_window()).observe(
        move |captured: On<ScreenshotCaptured>| {
            let result = captured
                .image
                .clone()
                .try_into_dynamic()
                .map_err(|error| format!("conversion: {error}"))
                .and_then(|image| {
                    if let Some(parent) = path.parent() {
                        std::fs::create_dir_all(parent)
                            .map_err(|error| format!("create {}: {error}", parent.display()))?;
                    }
                    image
                        .save(&path)
                        .map_err(|error| format!("save {}: {error}", path.display()))
                });
            if let Err(message) = result {
                eprintln!("capture {label}: {message}");
                *error.lock().unwrap() = Some(message);
            }
            done.store(true, Ordering::SeqCst);
        },
    );
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1);
}

fn write_diff(
    path_a: &PathBuf,
    path_b: &PathBuf,
    diff_path: &PathBuf,
    time_a: f32,
    time_b: f32,
    field: FieldFilter,
) -> Result<String, String> {
    let a = image::open(path_a)
        .map_err(|error| format!("read {}: {error}", path_a.display()))?
        .to_rgba8();
    let b = image::open(path_b)
        .map_err(|error| format!("read {}: {error}", path_b.display()))?
        .to_rgba8();
    if a.dimensions() != b.dimensions() {
        return Err(format!(
            "size mismatch: {}x{} vs {}x{}",
            a.width(),
            a.height(),
            b.width(),
            b.height()
        ));
    }

    let width = a.width();
    let height = a.height();
    let mut changed = 0u64;
    let mut sum_abs = 0u64;
    let mut max_abs = 0u8;
    let mut bbox = (u32::MAX, u32::MAX, 0u32, 0u32);
    let mut diff_image = image::RgbaImage::new(width, height);
    for (x, y, pixel_a) in a.enumerate_pixels() {
        let pixel_b = b.get_pixel(x, y);
        let mut pixel_diff = image::Rgba([0, 0, 0, 255]);
        let mut pixel_changed = false;
        for channel in 0..3 {
            let delta = pixel_a[channel].abs_diff(pixel_b[channel]);
            sum_abs += delta as u64;
            max_abs = max_abs.max(delta);
            if delta > 1 {
                pixel_changed = true;
            }
            pixel_diff[channel] = (delta as u16 * 8).min(255) as u8;
        }
        if pixel_changed {
            changed += 1;
            bbox.0 = bbox.0.min(x);
            bbox.1 = bbox.1.min(y);
            bbox.2 = bbox.2.max(x);
            bbox.3 = bbox.3.max(y);
        }
        diff_image.put_pixel(x, y, pixel_diff);
    }
    if let Some(parent) = diff_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("create {}: {error}", parent.display()))?;
    }
    let diff_image_path = diff_path.with_extension("png");
    diff_image
        .save(&diff_image_path)
        .map_err(|error| format!("save {}: {error}", diff_image_path.display()))?;

    let pixels = (width as u64) * (height as u64);
    let changed_percent = if pixels == 0 {
        0.0
    } else {
        changed as f64 * 100.0 / pixels as f64
    };
    let mean_abs = if pixels == 0 {
        0.0
    } else {
        sum_abs as f64 / (pixels as f64 * 3.0)
    };
    let bbox_text = if changed == 0 {
        "none".to_string()
    } else {
        format!("{},{}-{},{}", bbox.0, bbox.1, bbox.2, bbox.3)
    };
    let summary = format!(
        "material-colour diff\n\
         image_a: {}\n\
         image_b: {}\n\
         diff_image: {}\n\
         field: {}\n\
         time_a: {time_a}\n\
         time_b: {time_b}\n\
         size: {width}x{height}\n\
         changed_pixels: {changed} ({changed_percent:.4}%)\n\
         mean_abs_rgb: {mean_abs:.6}\n\
         max_abs_rgb: {max_abs}\n\
         bbox: {bbox_text}",
        path_a.display(),
        path_b.display(),
        diff_image_path.display(),
        field.label()
    );
    std::fs::write(diff_path, &summary)
        .map_err(|error| format!("write {}: {error}", diff_path.display()))?;
    Ok(summary)
}
