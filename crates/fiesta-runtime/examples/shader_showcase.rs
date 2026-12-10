//! Fixed-scene captures for SHADER-004..007.
//!
//! Modes:
//! - `terrain`: authored `PgTerrain` NIF with the WGSL terrain path.
//! - `terrain-map`: SHMD/INI/HTD terrain composed from authored layers.
//! - `toon`: toon-marked hat with the authored CarToonShade ramp and the
//!   normal-expansion line pass, at a fixed animation time.
//! - `glass`: authored `UrgSwa_swamp.nif` with the glass cube/rainbow path.
//! - `grayscale`, `glow`, `spectral`: the same authored scene through the
//!   generic screen-effect pass.
//!
//! Every mode prints the authored state it consumed. The screenshots are
//! local evidence; `screenshots/` is gitignored.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor,
};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::WindowResolution;

use fiesta_map::{build_terrain, load_htd, parse_ini};
use fiesta_runtime::map_animation::MapAnimations;
use fiesta_runtime::material::{
    FiestaMaterialPlugin, MapDetail, MapDetailParams, MapMaterial,
};
use fiesta_runtime::nif_loader::read_nif;
use fiesta_runtime::nif_query::rot_z_up;
use fiesta_runtime::outline::{OutlineMaterial, OutlinePlugin};
use fiesta_runtime::scene_build::{
    build_nif_parts, position_bounds, CachedPart,
};
use fiesta_runtime::screen_effect::{
    SCREEN_GLOW, SCREEN_GRAYSCALE, SCREEN_SPECTRAL_GLOW, ScreenEffect, ScreenEffectPlugin,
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
    .add_plugins((FiestaMaterialPlugin, OutlinePlugin, ScreenEffectPlugin))
    .insert_resource(ClearColor(Color::srgb(0.55, 0.6, 0.7)))
    .init_resource::<MapAnimations>()
    .init_resource::<Capture>()
    .insert_resource(Request {
        client: args.client,
        mode: args.mode,
        map: args.map,
        screenshot: args.screenshot,
        capture_frame: args.capture_frame,
        time: args.time,
        line: args.line,
        toon: args.toon,
        effect_amount: args.effect_amount,
        effect_threshold: args.effect_threshold,
        effect_intensity: args.effect_intensity,
        outline_width: args.outline_width,
    })
    .add_systems(Startup, setup)
    .add_systems(Update, capture);
    app.run();
    ExitCode::SUCCESS
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Terrain,
    TerrainMap,
    Toon,
    Line,
    Glass,
    Grayscale,
    Glow,
    Spectral,
}

impl Mode {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "terrain" => Some(Self::Terrain),
            "terrain-map" => Some(Self::TerrainMap),
            "toon" => Some(Self::Toon),
            "line" => Some(Self::Line),
            "glass" => Some(Self::Glass),
            "grayscale" => Some(Self::Grayscale),
            "glow" => Some(Self::Glow),
            "spectral" => Some(Self::Spectral),
            _ => None,
        }
    }

    fn screen_mode(self) -> Option<u32> {
        match self {
            Self::Grayscale => Some(SCREEN_GRAYSCALE),
            Self::Glow => Some(SCREEN_GLOW),
            Self::Spectral => Some(SCREEN_SPECTRAL_GLOW),
            _ => None,
        }
    }
}

struct Args {
    client: PathBuf,
    mode: Mode,
    map: Option<PathBuf>,
    screenshot: PathBuf,
    capture_frame: u32,
    time: f32,
    line: bool,
    toon: bool,
    effect_amount: f32,
    effect_threshold: f32,
    effect_intensity: f32,
    outline_width: f32,
}

impl Args {
    fn parse() -> Self {
        let mut client = None;
        let mut mode = Mode::Toon;
        let mut map = None;
        let mut screenshot = PathBuf::from("screenshots/shader-showcase.png");
        let mut capture_frame = 120u32;
        let mut time = 0.0f32;
        let mut line = true;
        let mut toon = true;
        let mut effect_amount = 1.0f32;
        let mut effect_threshold = 0.75f32;
        let mut effect_intensity = 1.0f32;
        let mut outline_width =
            fiesta_runtime::outline::OUTLINE_WIDTH.value();
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--client" => client = args.next().map(PathBuf::from),
                "--mode" => {
                    let value = args.next().unwrap_or_default();
                    mode = Mode::parse(&value).unwrap_or_else(|| {
                        eprintln!("unknown mode: {value}");
                        std::process::exit(2);
                    });
                }
                "--map" => map = args.next().map(PathBuf::from),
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
                "--time" => {
                    time = args
                        .next()
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(time);
                }
                "--no-line" => line = false,
                "--no-toon" => toon = false,
                "--effect-amount" => {
                    effect_amount = args
                        .next()
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(effect_amount)
                }
                "--effect-threshold" => {
                    effect_threshold = args
                        .next()
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(effect_threshold)
                }
                "--effect-intensity" => {
                    effect_intensity = args
                        .next()
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(effect_intensity)
                }
                "--outline-width" => {
                    outline_width = args
                        .next()
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(outline_width)
                }
                other => eprintln!("unknown argument: {other}"),
            }
        }
        let Some(client) = client else {
            eprintln!("--client DIR is required");
            std::process::exit(2);
        };
        Self {
            client,
            mode,
            map,
            screenshot,
            capture_frame,
            time,
            line,
            toon,
            effect_amount,
            effect_threshold,
            effect_intensity,
            outline_width,
        }
    }
}

#[derive(Resource)]
struct Request {
    client: PathBuf,
    mode: Mode,
    map: Option<PathBuf>,
    screenshot: PathBuf,
    capture_frame: u32,
    time: f32,
    line: bool,
    toon: bool,
    effect_amount: f32,
    effect_threshold: f32,
    effect_intensity: f32,
    outline_width: f32,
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
    mut outline_materials: ResMut<Assets<OutlineMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut animations: ResMut<MapAnimations>,
) {
    let (center, size) = match request.mode {
        Mode::Terrain => {
            let path = request
                .client
                .join("resmap/field/ArkDn01/Yak_ground_Pgterrain.nif");
            setup_nif(
                &mut commands,
                &request,
                &path,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut animations,
                &mut outline_materials,
                false,
                false,
                false,
            )
        }
        Mode::TerrainMap => setup_terrain_map(
            &mut commands,
            &request,
            &mut meshes,
            &mut materials,
            &mut images,
        ),
        Mode::Toon => {
            let path = request
                .client
                .join("reschar/MiniHouse/KingdomC00.nif");
            setup_nif(
                &mut commands,
                &request,
                &path,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut animations,
                &mut outline_materials,
                true,
                request.line,
                true,
            )
        }
        Mode::Line => {
            let path = request
                .client
                .join("resitem/Female/Back_DiveSpear01.nif");
            setup_nif(
                &mut commands,
                &request,
                &path,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut animations,
                &mut outline_materials,
                false,
                true,
                true,
            )
        }
        Mode::Glass => {
            let path = request
                .client
                .join("resmap/field/UrgSwa01/UrgSwa_swamp.nif");
            setup_nif(
                &mut commands,
                &request,
                &path,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut animations,
                &mut outline_materials,
                false,
                false,
                false,
            )
        }
        Mode::Grayscale | Mode::Glow | Mode::Spectral => {
            let path = request
                .client
                .join("reschar/MiniHouse/KingdomC00.nif");
            setup_nif(
                &mut commands,
                &request,
                &path,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut animations,
                &mut outline_materials,
                false,
                false,
                false,
            )
        }
    };
    spawn_lighting(&mut commands);
    spawn_camera(&mut commands, &request, center, size);
}

#[allow(clippy::too_many_arguments)]
fn setup_nif(
    commands: &mut Commands,
    request: &Request,
    path: &Path,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    outline_materials: &mut Assets<OutlineMaterial>,
    animated: bool,
    outline: bool,
    outline_all: bool,
) -> (Vec3, Vec3) {
    let nif = match read_nif(path) {
        Ok(nif) => nif,
        Err(error) => {
            eprintln!("read {}: {error}", path.display());
            std::process::exit(2);
        }
    };
    let roots = vec![request.client.clone()];
    let (parts, animation, _) = build_nif_parts(
        meshes,
        materials,
        images,
        animations,
        &nif,
        path,
        &roots,
        true,
        false,
        false,
    );
    // `build_nif_parts` already drops non-default LOD children; only the
    // authored hidden flag remains.
    if !request.toon {
        for (_, material) in materials.iter_mut() {
            material.extension.params.texture_params.w = 0.0;
        }
    }
    let visible: Vec<&CachedPart> = parts.iter().filter(|part| !part.culled).collect();
    if visible.is_empty() {
        eprintln!("no visible parts in {}", path.display());
        std::process::exit(2);
    }
    let orient = rot_z_up();
    let worlds = animated
        .then(|| {
            animation
                .as_ref()
                .map(|animation| animation.worlds(request.time))
        })
        .flatten();
    let world_of = |part: &CachedPart| {
        worlds
            .as_ref()
            .and_then(|worlds| worlds.get(part.node).copied())
            .unwrap_or(part.parent_world)
    };
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for part in &visible {
        let (local_min, local_max) = position_bounds(&part.base_positions);
        for corner in [local_min, local_max] {
            let world = (Mat4::from_quat(orient)
                * world_of(part)
                * Mat4::from_translation(corner))
            .w_axis
            .truncate();
            min = min.min(world);
            max = max.max(world);
        }
    }
    let center = (min + max) * 0.5;
    let size = (max - min).max(Vec3::splat(1.0));
    let outline_material = outline.then(|| {
        let mut material = OutlineMaterial::default();
        material.params.width = request.outline_width;
        outline_materials.add(material)
    });
    let mut traced_toon = 0usize;
    let mut traced_glass = 0usize;
    for part in &visible {
        let transform = Transform::from_translation(Vec3::ZERO)
            * transform_from_matrix(Mat4::from_quat(orient) * world_of(part));
        commands.spawn((
            Mesh3d(part.mesh.clone()),
            MeshMaterial3d(part.material.clone()),
            transform,
        ));
        if let Some(material) = materials.get(&part.material) {
            let params = &material.extension.params;
            if (params.blend_mode == MapDetailParams::TERRAIN_ALPHA
                || params.blend_mode == MapDetailParams::TERRAIN_BASE)
                && traced_toon == 0
            {
                traced_toon += 1;
                println!(
                    "terrain material: part={} mode={} texture1={} alpha_map={} flags=0x{:X} alpha={:?} unlit={}",
                    part.name,
                    params.blend_mode,
                    params.blend_texture1,
                    params.blend_alpha,
                    params.texture_flags,
                    material.base.alpha_mode,
                    material.base.unlit,
                );
            }
            if params.texture_params.w > 0.5 && traced_toon == 0 {
                traced_toon += 1;
                println!(
                    "toon material: part={} ramp={} blend={} flags=0x{:X}",
                    part.name,
                    material.extension.toon_ramp_texture.is_some(),
                    params.blend_mode,
                    params.texture_flags,
                );
            }
            if params.glass_base_color.w > 0.5 && traced_glass == 0 {
                traced_glass += 1;
                println!(
                    "glass material: part={} cube={} rainbow={} base=({:.3},{:.3},{:.3}) scales=({:.3},{:.3},{:.3},{:.3}) rainbow=({:.3},{:.3})",
                    part.name,
                    material.extension.env_cube_texture.is_some(),
                    material.extension.rainbow_texture.is_some(),
                    params.glass_base_color.x,
                    params.glass_base_color.y,
                    params.glass_base_color.z,
                    params.glass_scales.x,
                    params.glass_scales.y,
                    params.glass_scales.z,
                    params.glass_scales.w,
                    params.glass_rainbow.x,
                    params.glass_rainbow.y,
                );
            }
            if let Some(outline_material) = outline_material.as_ref() {
                if outline_all || params.texture_params.w > 0.5 {
                    commands.spawn((
                        Mesh3d(part.mesh.clone()),
                        MeshMaterial3d(outline_material.clone()),
                        transform,
                    ));
                }
            }
        }
    }
    if let Some(outline_material) = outline_material.as_ref() {
        if let Some(material) = outline_materials.get(outline_material) {
            println!(
                "line material: color=({:.3},{:.3},{:.3}) width={} fallback=VISUAL_SIGNOFF_OPEN",
                material.params.color.x,
                material.params.color.y,
                material.params.color.z,
                material.params.width,
            );
        }
    }
    println!(
        "scene: {} parts={} visible={} center=({:.2},{:.2},{:.2}) size=({:.2},{:.2},{:.2}) time={:.2}",
        path.display(),
        parts.len(),
        visible.len(),
        center.x,
        center.y,
        center.z,
        size.x,
        size.y,
        size.z,
        request.time,
    );
    if let Some(animation) = animation.as_ref() {
        println!(
            "node animation: tracks={} worlds={} visible={}",
            animation.tracks.len(),
            animation.locals.len(),
            animation.visible(request.time).iter().filter(|v| **v).count()
        );
    }
    (center, size)
}

fn setup_terrain_map(
    commands: &mut Commands,
    request: &Request,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
) -> (Vec3, Vec3) {
    let map_dir = request
        .map
        .clone()
        .unwrap_or_else(|| request.client.join("resmap/field/UrgSwa01"));
    let Some(stem) = map_dir.file_name().and_then(|name| name.to_str()) else {
        eprintln!("map path has no directory name: {}", map_dir.display());
        std::process::exit(2);
    };
    let ini_path = map_dir.join(format!("{stem}.ini"));
    let htd_path = map_dir.join(format!("{stem}.HTD"));
    let Ok(ini) = std::fs::read(&ini_path) else {
        eprintln!("read {}", ini_path.display());
        std::process::exit(2);
    };
    let config = parse_ini(&String::from_utf8_lossy(&ini));
    let Some(heights) = load_htd(&htd_path) else {
        eprintln!("read {}", htd_path.display());
        std::process::exit(2);
    };
    let (positions, normals, uvs, indices) = build_terrain(&config, &heights);
    let vertex_count = positions.len();
    let uvs1 = uvs.clone();
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    let orient = rot_z_up();
    for position in &positions {
        let world = orient * Vec3::from_array(*position);
        min = min.min(world);
        max = max.max(world);
    }
    let mut mesh = fiesta_runtime::make_mesh(positions, normals, uvs, indices);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uvs1);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        vec![[1.0, 1.0, 1.0, 1.0]; vertex_count],
    );
    let Some((data, width, height)) = fiesta_map::bake_terrain(&config, &request.client, true, false)
    else {
        eprintln!("terrain bake failed for {}", ini_path.display());
        std::process::exit(2);
    };
    let mut image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    fiesta_runtime::texture::generate_mip_chain(&mut image);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        address_mode_w: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    let texture = images.add(image);
    let material = materials.add(MapMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            unlit: false,
            metallic: 0.0,
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            cull_mode: None,
            ..default()
        },
        extension: MapDetail {
            shader0_texture: Some(texture),
            params: MapDetailParams {
                blend_mode: MapDetailParams::TERRAIN_BASE,
                blend_texture1: 0,
                texture_flags: MapDetailParams::TEXTURE_SHADER0,
                ..default()
            },
            ..default()
        },
    });
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(material),
        Transform::from_rotation(orient),
    ));
    let center = (min + max) * 0.5;
    let size = (max - min).max(Vec3::splat(1.0));
    println!(
        "terrain map: {} layers={} height={}x{} block={}x{} bake={}x{} mode={}",
        ini_path.display(),
        config.layers.len(),
        config.width,
        config.height,
        config.block_width,
        config.block_height,
        width,
        height,
        MapDetailParams::TERRAIN_BASE,
    );
    for layer in &config.layers {
        println!(
            "terrain layer: name={:?} diffuse={:?} blend={:?} rect=({},{},{},{}) uv_scale={}",
            layer.name,
            layer.diffuse,
            layer.blend,
            layer.start_x,
            layer.start_y,
            layer.width,
            layer.height,
            layer.uv_scale_diffuse,
        );
    }
    (center, size)
}

fn spawn_lighting(commands: &mut Commands) {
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

fn spawn_camera(commands: &mut Commands, request: &Request, center: Vec3, size: Vec3) {
    let mode = request.mode;
    let distance = if matches!(mode, Mode::Toon) {
        size.max_element().max(5.0) * 1.35
    } else {
        size.length().max(5.0) * 1.4
    };
    // The authored glass surface is a horizontal map plane; the reflective
    // term needs an oblique view instead of the edge-on default.
    let offset = match mode {
        Mode::Glass => Vec3::new(0.0, distance * 0.45, distance * 0.9),
        Mode::Terrain | Mode::TerrainMap => Vec3::new(0.0, distance * 0.55, distance * 0.8),
        _ => Vec3::new(0.0, size.y * 0.15, distance),
    };
    let mut camera = commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 45.0_f32.to_radians(),
            near: 0.05,
            far: distance * 20.0,
            ..default()
        }),
        Transform::from_translation(center + offset).looking_at(center, Vec3::Y),
    ));
    if let Some(screen_mode) = mode.screen_mode() {
        let mut effect = ScreenEffect::default();
        effect.mode = screen_mode;
        effect.time = request.time;
        effect.amount = request.effect_amount;
        effect.threshold = request.effect_threshold;
        effect.intensity = request.effect_intensity;
        println!("{}", effect.trace());
        camera.insert(effect);
    }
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
