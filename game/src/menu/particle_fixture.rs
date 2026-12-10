//! Deterministic particle-fixture capture.
//!
//! Loads one authored NIF, spawns only its particle systems through the same
//! `menu::particles` path as the account scene, and advances the real `Cloud`
//! simulation with a fixed 60 Hz step. `--particle-age` selects the capture
//! age. Run it twice and compare the images with the `image_diff` example.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::WindowResolution;

use fiesta_runtime::nif_loader::read_nif;
use fiesta_runtime::nif_query::rot_z_up;
use fiesta_runtime::scene_light::{
    SCENE_OUTPUT_DEBAND, SCENE_OUTPUT_EXPOSURE, SCENE_OUTPUT_TONEMAPPING,
};

use super::particles::{self, Cloud};

pub struct ParticleFixtureArgs {
    pub nif: PathBuf,
    pub age: f32,
    pub screenshot: PathBuf,
    pub capture_frame: u32,
    pub exit_frame: u32,
}

#[derive(Resource)]
struct FixtureRequest {
    nif: PathBuf,
    age: f32,
    screenshot: PathBuf,
    capture_frame: u32,
    exit_frame: u32,
}

#[derive(Resource, Default)]
struct FixtureClouds(Vec<Cloud>);

#[derive(Resource, Default)]
struct FixtureCapture {
    frame: u32,
    done: Arc<AtomicBool>,
}

pub fn run_particle_fixture(args: ParticleFixtureArgs) {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            resolution: WindowResolution::new(1280, 720),
            ..default()
        }),
        ..default()
    }))
    .insert_resource(ClearColor(Color::BLACK))
    .insert_resource(FixtureRequest {
        nif: args.nif,
        age: args.age,
        screenshot: args.screenshot,
        capture_frame: args.capture_frame,
        exit_frame: args.exit_frame,
    })
    .init_resource::<FixtureClouds>()
    .init_resource::<FixtureCapture>()
    .add_systems(Startup, setup)
    .add_systems(Update, (simulate, capture).chain());
    app.run();
}

fn setup(
    mut commands: Commands,
    request: Res<FixtureRequest>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut clouds: ResMut<FixtureClouds>,
) {
    let nif = match read_nif(&request.nif) {
        Ok(nif) => nif,
        Err(error) => {
            eprintln!("read {}: {error}", request.nif.display());
            std::process::exit(2);
        }
    };

    let mut worlds = vec![None; nif.blocks.len()];
    let mut vertex_modes = vec![None; nif.blocks.len()];
    fiesta_runtime::scene_build::collect_worlds(
        &nif,
        0,
        Mat4::IDENTITY,
        None,
        &std::collections::HashSet::new(),
        &mut worlds,
        &mut vertex_modes,
    );
    let worlds: Vec<Mat4> = worlds
        .into_iter()
        .map(|world| world.unwrap_or(Mat4::IDENTITY))
        .collect();

    clouds.0 = particles::spawn_systems(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &nif,
        &request.nif,
        &[],
        &worlds,
        &[],
    );

    let (min, max) = fiesta_runtime::nif_particles::particle_bounds(&nif, &worlds)
        .unwrap_or((Vec3::splat(-10.0), Vec3::splat(10.0)));
    let orient = Mat4::from_quat(rot_z_up());
    let mut rotated_min = Vec3::splat(f32::MAX);
    let mut rotated_max = Vec3::splat(f32::MIN);
    for x in [min.x, max.x] {
        for y in [min.y, max.y] {
            for z in [min.z, max.z] {
                let point = orient.transform_point3(Vec3::new(x, y, z));
                rotated_min = rotated_min.min(point);
                rotated_max = rotated_max.max(point);
            }
        }
    }
    let center = (rotated_min + rotated_max) * 0.5;
    let size = (rotated_max - rotated_min).max(Vec3::splat(1.0));
    let distance = size.length().max(5.0) * 1.2;
    commands.spawn((
        Camera3d::default(),
        SCENE_OUTPUT_TONEMAPPING,
        SCENE_OUTPUT_EXPOSURE,
        SCENE_OUTPUT_DEBAND,
        Projection::Perspective(PerspectiveProjection {
            fov: 45.0_f32.to_radians(),
            near: 0.05,
            far: distance * 10.0,
            ..default()
        }),
        Transform::from_translation(center + Vec3::new(0.0, size.y * 0.1, distance))
            .looking_at(center, Vec3::Y),
    ));

    println!(
        "particle fixture: clouds={} center={center:?} size={size:?} age={}",
        clouds.0.len(),
        request.age
    );
}

fn simulate(
    mut commands: Commands,
    request: Res<FixtureRequest>,
    mut clouds: ResMut<FixtureClouds>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut transforms: ParamSet<(Query<&mut Transform>, Query<&Transform, With<Camera3d>>)>,
    mut clock: Local<f32>,
) {
    let age = request.age;
    let dt = if *clock < age {
        (age - *clock).min(1.0 / 60.0)
    } else {
        0.0
    };
    *clock += dt;
    let camera = transforms
        .p1()
        .single()
        .ok()
        .map(|transform| transform.translation);
    particles::animate_clouds(
        &mut clouds.0,
        None,
        camera,
        None,
        *clock,
        dt,
        &mut commands,
        &mut materials,
        &mut transforms.p0(),
        false,
    );
}

fn capture(
    mut commands: Commands,
    request: Res<FixtureRequest>,
    mut capture: ResMut<FixtureCapture>,
) {
    capture.frame += 1;
    if capture.frame == request.capture_frame {
        let path = request.screenshot.clone();
        let done = capture.done.clone();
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
                        done.store(true, Ordering::SeqCst);
                    }
                    Err(error) => eprintln!("screenshot: {error}"),
                }
            },
        );
    }
    if capture.frame >= request.exit_frame && capture.done.load(Ordering::SeqCst) {
        std::process::exit(0);
    }
}
