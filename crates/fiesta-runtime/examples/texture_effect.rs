//! Synthetic `NiTextureEffect` capture harness for `NIF-P1.4`.
//!
//! Four bands: world-parallel projection, world-perspective projection, sphere
//! map environment and an effect with the clipping plane enabled. Each band
//! has an effect-on and effect-off material; the same camera captures both
//! states, then `examples/image_diff.rs --bands 4 --min-delta 1` measures the
//! per-mode difference.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use bevy::asset::RenderAssetUsages;
use bevy::camera::ScalingMode;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::WindowResolution;

use fiesta_runtime::material::{
    FiestaMaterialPlugin, MapDetail, MapDetailParams, MapMaterial,
};
use fiesta_runtime::texture_effect::{CG_SPHERE_MAP, CG_WORLD_PARALLEL, CG_WORLD_PERSPECTIVE};

const BANDS: [&str; 4] = ["parallel", "perspective", "sphere", "plane"];
const CAPTURE_ON_FRAME: u32 = 600;
const CAPTURE_OFF_FRAME: u32 = 660;

fn main() -> ExitCode {
    let args = Args::parse();
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            resolution: WindowResolution::new(960, 720),
            ..default()
        }),
        ..default()
    }))
    .add_plugins(FiestaMaterialPlugin)
    .init_resource::<Harness>()
    .insert_resource(Request {
        screenshot_on: args.screenshot_on,
        screenshot_off: args.screenshot_off,
    })
    .insert_resource(ClearColor(Color::srgb(0.06, 0.06, 0.08)))
    .add_systems(Startup, setup)
    .add_systems(Update, (swap_materials, capture).chain());
    app.run();
    ExitCode::SUCCESS
}

struct Args {
    screenshot_on: PathBuf,
    screenshot_off: PathBuf,
}

impl Args {
    fn parse() -> Self {
        let mut screenshot_on = PathBuf::from("screenshots/nif-p1.4-effect-on.png");
        let mut screenshot_off = PathBuf::from("screenshots/nif-p1.4-effect-off.png");
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--screenshot-on" => {
                    if let Some(value) = args.next() {
                        screenshot_on = PathBuf::from(value);
                    }
                }
                "--screenshot-off" => {
                    if let Some(value) = args.next() {
                        screenshot_off = PathBuf::from(value);
                    }
                }
                other => eprintln!("unknown argument: {other}"),
            }
        }
        Self {
            screenshot_on,
            screenshot_off,
        }
    }
}

#[derive(Resource)]
struct Request {
    screenshot_on: PathBuf,
    screenshot_off: PathBuf,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    WaitOn,
    CaptureOn,
    SwapToOff,
    WaitOff,
    CaptureOff,
    Done,
}

#[derive(Resource, Default)]
struct Harness {
    entities: Vec<Entity>,
    on: Vec<Handle<MapMaterial>>,
    off: Vec<Handle<MapMaterial>>,
    phase: Phase,
    frame: u32,
    swapped: bool,
    screenshot_on: PathBuf,
    screenshot_off: PathBuf,
    on_done: Arc<AtomicBool>,
    off_done: Arc<AtomicBool>,
    on_error: Arc<Mutex<Option<String>>>,
    off_error: Arc<Mutex<Option<String>>>,
    ready: bool,
}

fn setup(
    mut commands: Commands,
    request: Res<Request>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut harness: ResMut<Harness>,
) {
    let effect_image = images.add(effect_texture());
    let quad = meshes.add(Rectangle::new(1.7, 1.7));
    let sphere = meshes.add(Sphere::new(0.78).mesh().uv(32, 16));

    let parallel_projection = [
        Vec4::new(0.5, 0.0, 0.0, 0.0),
        Vec4::new(0.0, 0.5, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 1.0, 0.0),
    ];
    let parallel_translation = Vec4::new(0.5, -2.0, 0.0, 0.0);
    let perspective_projection = [
        Vec4::new(0.5, 0.0, 0.0, 0.0),
        Vec4::new(0.0, 0.5, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 0.6, 0.0),
    ];
    let perspective_translation = Vec4::new(0.5, -1.0, 1.2, 0.0);
    let plane = Vec4::new(1.0, 0.0, 0.0, 0.0);

    let mut effect = |enabled: bool,
                      coord_gen: u32,
                      projection: [Vec4; 3],
                      translation: Vec4,
                      plane_enable: bool| {
        let mut params = MapDetailParams {
            ambient_color: Vec4::new(0.0, 0.0, 0.0, 1.0),
            render_flags: 1,
            effect_projection: projection,
            effect_translation: translation,
            effect_plane: plane,
            ..default()
        };
        if enabled {
            params.texture_flags |= MapDetailParams::TEXTURE_EFFECT;
            params.effect_params = Vec4::new(
                coord_gen as f32,
                2.0,
                if plane_enable { 1.0 } else { 0.0 },
                1.0,
            );
        }
        materials.add(MapMaterial {
            base: StandardMaterial {
                base_color: Color::srgb(0.55, 0.55, 0.58),
                unlit: true,
                ..default()
            },
            extension: MapDetail {
                effect_texture: Some(effect_image.clone()),
                params,
                ..default()
            },
        })
    };

    let parallel_on = effect(
        true,
        CG_WORLD_PARALLEL,
        parallel_projection,
        parallel_translation,
        false,
    );
    let parallel_off = effect(
        false,
        CG_WORLD_PARALLEL,
        parallel_projection,
        parallel_translation,
        false,
    );
    let perspective_on = effect(
        true,
        CG_WORLD_PERSPECTIVE,
        perspective_projection,
        perspective_translation,
        false,
    );
    let perspective_off = effect(
        false,
        CG_WORLD_PERSPECTIVE,
        perspective_projection,
        perspective_translation,
        false,
    );
    let sphere_on = effect(true, CG_SPHERE_MAP, parallel_projection, Vec4::ZERO, false);
    let sphere_off = effect(false, CG_SPHERE_MAP, parallel_projection, Vec4::ZERO, false);
    let plane_on = effect(
        true,
        CG_WORLD_PARALLEL,
        parallel_projection,
        Vec4::new(0.5, 1.0, 0.0, 0.0),
        true,
    );
    let plane_off = effect(
        false,
        CG_WORLD_PARALLEL,
        parallel_projection,
        Vec4::new(0.5, 1.0, 0.0, 0.0),
        true,
    );

    let parallel_entity = commands
        .spawn((
            Mesh3d(quad.clone()),
            MeshMaterial3d(parallel_on.clone()),
            Transform::from_xyz(0.0, 5.0, 0.0),
        ))
        .id();
    let perspective_entity = commands
        .spawn((
            Mesh3d(quad.clone()),
            MeshMaterial3d(perspective_on.clone()),
            Transform::from_xyz(0.0, 3.0, 0.0)
                .with_rotation(Quat::from_rotation_x(-0.65)),
        ))
        .id();
    let sphere_entity = commands
        .spawn((
            Mesh3d(sphere),
            MeshMaterial3d(sphere_on.clone()),
            Transform::from_xyz(0.0, 1.0, 0.0),
        ))
        .id();
    let plane_entity = commands
        .spawn((
            Mesh3d(quad.clone()),
            MeshMaterial3d(plane_on.clone()),
            Transform::from_xyz(0.0, -1.0, 0.0),
        ))
        .id();

    harness.entities = vec![
        parallel_entity,
        perspective_entity,
        sphere_entity,
        plane_entity,
    ];
    harness.on = vec![parallel_on, perspective_on, sphere_on, plane_on];
    harness.off = vec![parallel_off, perspective_off, sphere_off, plane_off];
    harness.screenshot_on = request.screenshot_on.clone();
    harness.screenshot_off = request.screenshot_off.clone();
    harness.ready = true;

    commands.spawn((
        Camera3d::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: 10.0,
            },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_xyz(0.0, 2.0, 6.0).looking_at(Vec3::new(0.0, 2.0, 0.0), Vec3::Y),
    ));

    println!("texture-effect harness: bands={BANDS:?}");
}

fn effect_texture() -> Image {
    let size = 256u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let checker = ((x / 32) + (y / 32)) % 2;
            let color = if checker == 0 {
                [220u8, 40, 40, 255]
            } else {
                [30u8, 180, 230, 255]
            };
            let cross = (x as i32 - y as i32).abs() < 4 || (x + y) % 64 < 4;
            let color = if cross {
                [245u8, 245, 245, 255]
            } else {
                color
            };
            data.extend_from_slice(&color);
        }
    }
    Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

fn swap_materials(
    mut harness: ResMut<Harness>,
    mut materials: Query<&mut MeshMaterial3d<MapMaterial>>,
) {
    if !harness.ready || harness.phase != Phase::SwapToOff || harness.swapped {
        return;
    }
    for (index, entity) in harness.entities.iter().enumerate() {
        if let Ok(mut material) = materials.get_mut(*entity) {
            material.0 = harness.off[index].clone();
        }
    }
    harness.swapped = true;
    harness.phase = Phase::WaitOff;
    println!("texture-effect harness: switched to off materials");
}

fn capture(mut commands: Commands, mut harness: ResMut<Harness>) {
    if !harness.ready || harness.phase == Phase::Done {
        return;
    }
    harness.frame += 1;

    match harness.phase {
        Phase::WaitOn if harness.frame >= CAPTURE_ON_FRAME => {
            harness.phase = Phase::CaptureOn;
            spawn_capture(
                &mut commands,
                harness.screenshot_on.clone(),
                harness.on_done.clone(),
                harness.on_error.clone(),
                "on",
            );
        }
        Phase::CaptureOn if harness.on_done.load(Ordering::SeqCst) => {
            if let Some(error) = harness.on_error.lock().unwrap().clone() {
                fail(&format!("capture on: {error}"));
            }
            println!("captured {}", harness.screenshot_on.display());
            harness.phase = Phase::SwapToOff;
        }
        Phase::WaitOff if harness.frame >= CAPTURE_OFF_FRAME => {
            harness.phase = Phase::CaptureOff;
            spawn_capture(
                &mut commands,
                harness.screenshot_off.clone(),
                harness.off_done.clone(),
                harness.off_error.clone(),
                "off",
            );
        }
        Phase::CaptureOff if harness.off_done.load(Ordering::SeqCst) => {
            if let Some(error) = harness.off_error.lock().unwrap().clone() {
                fail(&format!("capture off: {error}"));
            }
            println!("captured {}", harness.screenshot_off.display());
            harness.phase = Phase::Done;
            std::process::exit(0);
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
