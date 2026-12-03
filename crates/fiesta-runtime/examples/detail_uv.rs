//! Detail-UV preview: render one NIF twice, with independent playback times.
//!
//! This is a verification harness for the shared texture-transform path. It
//! uses the same `build_nif_parts`, `MapMaterial`, `map_detail.wesl` and
//! `apply_uv_animations` as the game. Each instance gets its own material
//! handles; mesh and texture data stay shared.

use std::path::PathBuf;
use std::process::ExitCode;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::WindowResolution;

use fiesta_runtime::map_animation::{MapAnimations, MapUvAnimation, apply_uv_animations};
use fiesta_runtime::material::FiestaMaterialPlugin;
use fiesta_runtime::nif_loader::read_nif;
use fiesta_runtime::nif_query::rot_z_up;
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
    .init_resource::<Preview>()
    .init_resource::<MapAnimations>()
    .insert_resource(PreviewRequest {
        client: args.client,
        nif: args.nif,
        time_a: args.time_a,
        time_b: args.time_b,
        detail_only: args.detail_only,
    })
    .insert_resource(CaptureRequest {
        frame: args.capture_frame,
        path: args.screenshot,
        done: false,
    })
    .add_systems(Startup, setup)
    .add_systems(Update, (drive, capture));
    app.run();
    ExitCode::SUCCESS
}

struct Args {
    client: PathBuf,
    nif: PathBuf,
    screenshot: PathBuf,
    time_a: f32,
    time_b: f32,
    capture_frame: u32,
    detail_only: bool,
}

impl Args {
    fn parse() -> Self {
        let mut client = None;
        let mut nif = None;
        let mut screenshot = PathBuf::from("detail-preview.png");
        let mut time_a = 0.41675;
        let mut time_b = 0.0;
        let mut capture_frame = 30;
        let mut detail_only = false;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--client" => client = args.next().map(PathBuf::from),
                "--nif" => nif = args.next().map(PathBuf::from),
                "--screenshot" => {
                    if let Some(value) = args.next() {
                        screenshot = PathBuf::from(value);
                    }
                }
                "--time-a" => time_a = args.next().and_then(|v| v.parse().ok()).unwrap_or(time_a),
                "--time-b" => time_b = args.next().and_then(|v| v.parse().ok()).unwrap_or(time_b),
                "--capture-frame" => {
                    capture_frame = args
                        .next()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(capture_frame)
                }
                "--detail-only" => detail_only = true,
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
        Self {
            client,
            nif,
            screenshot,
            time_a,
            time_b,
            capture_frame,
            detail_only,
        }
    }
}

#[derive(Resource)]
struct PreviewRequest {
    client: PathBuf,
    nif: PathBuf,
    time_a: f32,
    time_b: f32,
    detail_only: bool,
}

#[derive(Resource, Default)]
struct Preview {
    first: Vec<MapUvAnimation>,
    second: Vec<MapUvAnimation>,
    time_a: f32,
    time_b: f32,
}

#[derive(Resource)]
struct CaptureRequest {
    frame: u32,
    path: PathBuf,
    done: bool,
}

fn setup(
    mut commands: Commands,
    request: Res<PreviewRequest>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<fiesta_runtime::MapMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut animations: ResMut<MapAnimations>,
    mut preview: ResMut<Preview>,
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
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for part in &parts {
        let (local_min, local_max) = position_bounds(&part.base_positions);
        for corner in [local_min, local_max] {
            let world =
                (Mat4::from_quat(orient) * part.parent_world * Mat4::from_translation(corner))
                    .w_axis
                    .truncate();
            min = min.min(world);
            max = max.max(world);
        }
    }
    let center = (min + max) * 0.5;
    let size = (max - min).max(Vec3::splat(1.0));
    let offset = Vec3::X * size.x * 0.65;

    let mut first = Vec::new();
    let mut second = Vec::new();
    for (slot, shift) in [(0usize, -offset), (1, offset)] {
        for part in &parts {
            let Some(mut template) = materials.get(&part.material).cloned() else {
                continue;
            };
            template.base.base_color.set_alpha(1.0);
            template.base.alpha_mode = AlphaMode::Opaque;
            let material = materials.add(template);
            let transform = Transform::from_translation(shift)
                * transform_from_matrix(Mat4::from_quat(orient) * part.parent_world);
            commands.spawn((
                Mesh3d(part.mesh.clone()),
                MeshMaterial3d(material.clone()),
                transform,
            ));
            let target = if slot == 0 { &mut first } else { &mut second };
            for uv in &animations.uvs {
                if request.detail_only && uv.slot != 2 {
                    continue;
                }
                if uv.material == part.material {
                    target.push(MapUvAnimation {
                        material: material.clone(),
                        slot: uv.slot,
                        operation: uv.operation,
                        track: uv.track.clone(),
                    });
                }
            }
        }
    }

    preview.first = first;
    preview.second = second;
    preview.time_a = request.time_a;
    preview.time_b = request.time_b;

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
        AmbientLight {
            color: Color::WHITE,
            brightness: 800.0,
            ..default()
        },
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_rotation_x(-1.0)),
    ));
    println!(
        "preview: parts={} first_uv={} second_uv={} center={center:?} size={size:?}",
        parts.len(),
        preview.first.len(),
        preview.second.len()
    );
}

fn drive(preview: Res<Preview>, mut materials: ResMut<Assets<fiesta_runtime::MapMaterial>>) {
    if preview.first.is_empty() && preview.second.is_empty() {
        return;
    }
    // Apply one instance at a time: the other material set remains untouched.
    apply_uv_animations(&preview.first, &mut materials, preview.time_a);
    apply_uv_animations(&preview.second, &mut materials, preview.time_b);
}

fn capture(mut commands: Commands, mut frame: Local<u32>, mut request: ResMut<CaptureRequest>) {
    *frame += 1;
    if !request.done && *frame == request.frame {
        request.done = true;
        let path = request.path.clone();
        commands.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>| {
                let Ok(image) = captured.image.clone().try_into_dynamic() else {
                    eprintln!("screenshot: conversion failed");
                    return;
                };
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match image.save(&path) {
                    Ok(()) => {
                        println!("Screenshot saved to {}", path.display());
                        std::process::exit(0);
                    }
                    Err(error) => eprintln!("screenshot: {error}"),
                }
            },
        );
    }
}
