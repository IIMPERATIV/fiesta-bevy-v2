//! Skinned-character and shadow capture for `SHADER-003`.
//!
//! The runtime skins vertices on the CPU through `SkinPart`; the material
//! path (`MapMaterial`/`StandardMaterial`) and Bevy's shadow pass consume the
//! same mesh. This example renders one character with the authored materials,
//! a ground plane and a directional shadow. `--no-shadows` produces the
//! before state for the fixed-scene diff.

use std::path::PathBuf;
use std::process::ExitCode;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::WindowResolution;

use fiesta_runtime::map_animation::MapAnimations;
use fiesta_runtime::material::{FiestaMaterialPlugin, MapMaterial};
use fiesta_runtime::nif_loader::read_nif;
use fiesta_runtime::nif_query::rot_z_up;
use fiesta_runtime::scene_build::{
    build_nif_parts_runtime_lod, position_bounds, CachedPart,
};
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
    .init_resource::<Capture>()
    .insert_resource(Request {
        client: args.client,
        nif: args.nif,
        screenshot: args.screenshot,
        capture_frame: args.capture_frame,
        shadows: !args.no_shadows,
    })
    .add_systems(Startup, setup)
    .add_systems(Update, capture);
    app.run();
    ExitCode::SUCCESS
}

struct Args {
    client: PathBuf,
    nif: PathBuf,
    screenshot: PathBuf,
    capture_frame: u32,
    no_shadows: bool,
}

impl Args {
    fn parse() -> Self {
        let mut client = None;
        let mut nif = None;
        let mut screenshot = PathBuf::from("screenshots/shader-003-skin-shadow.png");
        let mut capture_frame = 120u32;
        let mut no_shadows = false;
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
                "--capture-frame" => {
                    capture_frame = args
                        .next()
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(capture_frame);
                }
                "--no-shadows" => no_shadows = true,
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
            capture_frame,
            no_shadows,
        }
    }
}

#[derive(Resource)]
struct Request {
    client: PathBuf,
    nif: PathBuf,
    screenshot: PathBuf,
    capture_frame: u32,
    shadows: bool,
}

#[derive(Resource, Default)]
struct Capture {
    frame: u32,
    done: bool,
}

fn setup(
    mut commands: Commands,
    request: Res<Request>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    mut animations: ResMut<MapAnimations>,
) {
    let nif = match read_nif(&request.nif) {
        Ok(nif) => nif,
        Err(error) => {
            eprintln!("read {}: {error}", request.nif.display());
            std::process::exit(2);
        }
    };
    let roots = vec![request.client.clone()];
    let (parts, _, _) = build_nif_parts_runtime_lod(
        &mut meshes,
        &mut materials,
        &mut images,
        &mut animations,
        &nif,
        &request.nif,
        &roots,
        false,
        false,
        false,
    );
    if parts.is_empty() {
        eprintln!("no renderable parts in {}", request.nif.display());
        std::process::exit(2);
    }
    let keep_culled = std::env::var_os("NIF_KEEP_CULLED").is_some();
    let visible: Vec<&CachedPart> = parts
        .iter()
        .filter(|part| {
            let culled = part.culled && !keep_culled;
            let lod_hidden = part.lod.map(|(_, level)| level != 0).unwrap_or(false);
            !culled && !lod_hidden
        })
        .collect();
    if visible.is_empty() {
        eprintln!("no visible parts in {}", request.nif.display());
        std::process::exit(2);
    }

    let orient = rot_z_up();
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for part in &visible {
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
    let skinned = visible.iter().filter(|part| part.skin.is_some()).count();
    let vertices: usize = visible.iter().map(|part| part.base_positions.len()).sum();
    let bones: usize = visible
        .iter()
        .filter_map(|part| part.skin.as_ref())
        .map(|skin| skin.bones.len())
        .sum();
    println!(
        "skin shadow: nif={} parts={} visible={} hidden={} skinned={skinned} vertices={vertices} bones={bones} size=({:.1},{:.1},{:.1}) shadows={}",
        request.nif.display(),
        parts.len(),
        visible.len(),
        parts.len() - visible.len(),
        size.x,
        size.y,
        size.z,
        request.shadows
    );

    for part in &visible {
        let transform = Transform::from_translation(Vec3::ZERO)
            * transform_from_matrix(Mat4::from_quat(orient) * part.parent_world);
        commands.spawn((
            Mesh3d(part.mesh.clone()),
            MeshMaterial3d(part.material.clone()),
            transform,
        ));
    }

    // Ground plane so the point light has a shadow receiver.
    let ground_size = size.x.max(size.z).max(4.0) * 3.0;
    let ground = standard_materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.34, 0.30),
        perceptual_roughness: 0.95,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(ground_size, 0.2, ground_size))),
        MeshMaterial3d(ground),
        Transform::from_xyz(center.x, min.y - 0.11, center.z),
    ));

    let distance = size.length().max(5.0) * 1.4;
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 45.0_f32.to_radians(),
            near: 0.05,
            far: distance * 10.0,
            ..default()
        }),
        Transform::from_translation(
            center + Vec3::new(-distance * 0.55, size.y * 0.35 + distance * 0.1, distance * 0.85),
        )
        .looking_at(center, Vec3::Y),
    ));
    commands.spawn(AmbientLight {
        color: Color::WHITE,
        brightness: 60.0,
        ..default()
    });
    commands.spawn((
        PointLight {
            intensity: 20_000_000.0,
            range: distance * 6.0,
            shadow_maps_enabled: request.shadows,
            ..default()
        },
        Transform::from_translation(
            center + Vec3::new(size.x * 0.8, size.y * 0.9, size.z * 0.4),
        ),
    ));
}

fn capture(mut commands: Commands, mut capture: ResMut<Capture>, request: Res<Request>) {
    capture.frame += 1;
    if capture.done || capture.frame < request.capture_frame {
        return;
    }
    capture.done = true;
    let path = request.screenshot.clone();
    commands
        .spawn(Screenshot::primary_window())
        .observe(move |captured: On<ScreenshotCaptured>| {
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
        });
}
