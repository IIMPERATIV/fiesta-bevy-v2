//! Map-scene regression for `NIF-P1.3`.
//!
//! Loads a real map NIF, builds it once with the authored render-state
//! properties and once with every `NiZBufferProperty`, `NiStencilProperty`,
//! `NiDitherProperty`, `NiFogProperty`, `NiSpecularProperty` and
//! `NiShadeProperty` link removed. Part count, per-part geometry, position and
//! normal counts, and material coverage must stay identical. The normal build
//! is also captured so the scene is visible.
//!
//! The fixture used for the task evidence is `ElderinGround.nif`, which has
//! two ZBuffer properties and one Stencil property.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::WindowResolution;

use fiesta_nif::{Block, Nif};
use fiesta_runtime::map_animation::MapAnimations;
use fiesta_runtime::material::{FiestaMaterialPlugin, MapDetailParams, MapMaterial};
use fiesta_runtime::nif_loader::read_nif;
use fiesta_runtime::nif_query::rot_z_up;
use fiesta_runtime::scene_build::{build_nif_parts, position_bounds, CachedPart};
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
        disable_blend: args.disable_blend,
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
    disable_blend: bool,
}

impl Args {
    fn parse() -> Self {
        let mut client = None;
        let mut nif = None;
        let mut screenshot = PathBuf::from("screenshots/nif-p1.3-map.png");
        let mut capture_frame = 600u32;
        let mut disable_blend = false;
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
                "--disable-blend" => disable_blend = true,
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
            disable_blend,
        }
    }
}

#[derive(Resource)]
struct Request {
    client: PathBuf,
    nif: PathBuf,
    screenshot: PathBuf,
    capture_frame: u32,
    disable_blend: bool,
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
    let missing_materials = parts
        .iter()
        .filter(|part| materials.get(&part.material).is_none())
        .count();
    if missing_materials != 0 {
        eprintln!("authored build has {missing_materials} parts without a material");
        std::process::exit(1);
    }
    let (zbuffer_count, stencil_count) = render_state_counts(&nif);

    let mut stripped = nif.clone();
    strip_render_state_properties(&mut stripped);
    let mut stripped_animations = MapAnimations::default();
    let (stripped_parts, _, _) = build_nif_parts(
        &mut meshes,
        &mut materials,
        &mut images,
        &mut stripped_animations,
        &stripped,
        &request.nif,
        &roots,
        true,
        false,
        false,
    );

    compare(
        &parts,
        &stripped_parts,
        &request.nif,
        zbuffer_count,
        stencil_count,
    );

    if request.disable_blend {
        for (_, material) in materials.iter_mut() {
            material.extension.params.blend_mode = MapDetailParams::BLEND_NONE;
        }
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

    for part in &visible {
        let transform = Transform::from_translation(Vec3::ZERO)
            * transform_from_matrix(Mat4::from_quat(orient) * part.parent_world);
        commands.spawn((
            Mesh3d(part.mesh.clone()),
            MeshMaterial3d(part.material.clone()),
            transform,
        ));
    }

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

    println!(
        "map render-state: nif={} parts={} materials={} positions={} normals={}",
        request.nif.display(),
        parts.len(),
        distinct_materials(&parts),
        total_positions(&parts),
        total_normals(&parts),
    );
}

fn strip_render_state_properties(nif: &mut Nif) {
    let mut strip = HashSet::new();
    for (index, block) in nif.blocks.iter().enumerate() {
        if matches!(
            block,
            Block::ZBuffer(_)
                | Block::Stencil(_)
                | Block::Dither(_)
                | Block::Fog(_)
                | Block::Specular(_)
                | Block::Shade(_)
        ) {
            strip.insert(index);
        }
    }
    for block in &mut nif.blocks {
        let geom = match block {
            Block::TriShape(geom) | Block::TriStrips(geom) => geom,
            _ => continue,
        };
        geom.av.properties.retain(|property| {
            *property < 0 || !strip.contains(&(*property as usize))
        });
    }
}

fn compare(
    authored: &[CachedPart],
    stripped: &[CachedPart],
    nif: &Path,
    zbuffer_count: usize,
    stencil_count: usize,
) {
    if authored.len() != stripped.len() {
        fail(&format!(
            "{}: part count changed with render-state properties: {} -> {}",
            nif.display(),
            authored.len(),
            stripped.len()
        ));
    }
    for (index, (a, b)) in authored.iter().zip(stripped).enumerate() {
        if a.node != b.node || a.name != b.name {
            fail(&format!(
                "{}: part {index} identity changed: node {} {:?} -> node {} {:?}",
                nif.display(),
                a.node,
                a.name,
                b.node,
                b.name
            ));
        }
        if a.base_positions != b.base_positions || a.base_normals != b.base_normals {
            fail(&format!(
                "{}: part {index} geometry changed: positions {} -> {}, normals {} -> {}",
                nif.display(),
                a.base_positions.len(),
                b.base_positions.len(),
                a.base_normals.len(),
                b.base_normals.len()
            ));
        }
    }
    let authored_materials = distinct_materials(authored);
    let stripped_materials = distinct_materials(stripped);
    if authored_materials != stripped_materials {
        fail(&format!(
            "{}: material count changed: {} -> {}",
            nif.display(),
            authored_materials,
            stripped_materials
        ));
    }
    println!(
        "map render-state stripped: parts={} materials={} positions={} normals={}",
        stripped.len(),
        stripped_materials,
        total_positions(stripped),
        total_normals(stripped)
    );
    println!(
        "map render-state: geometry and materials preserved with {zbuffer_count} ZBuffer and {stencil_count} Stencil blocks"
    );
}

fn render_state_counts(nif: &Nif) -> (usize, usize) {
    let mut zbuffer = 0;
    let mut stencil = 0;
    for block in &nif.blocks {
        match block {
            Block::ZBuffer(_) => zbuffer += 1,
            Block::Stencil(_) => stencil += 1,
            _ => {}
        }
    }
    (zbuffer, stencil)
}

fn distinct_materials(parts: &[CachedPart]) -> usize {
    parts
        .iter()
        .map(|part| part.material.id())
        .collect::<HashSet<_>>()
        .len()
}

fn total_positions(parts: &[CachedPart]) -> usize {
    parts.iter().map(|part| part.base_positions.len()).sum()
}

fn total_normals(parts: &[CachedPart]) -> usize {
    parts.iter().map(|part| part.base_normals.len()).sum()
}

fn capture(
    mut commands: Commands,
    request: Res<Request>,
    mut state: ResMut<Capture>,
) {
    state.frame += 1;
    if state.done || state.frame < request.capture_frame {
        return;
    }
    state.done = true;
    let path = request.screenshot.clone();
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

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1);
}
