//! Synthetic render-state capture harness for `NIF-P1.3`.
//!
//! Six bands, one per authored `NiProperty`: depth test/write, stencil draw
//! mode (cull), dither, fog enable, specular enable and flat shading. The same
//! fixed camera captures the scene once with the authored state applied and
//! once with it cleared. The on/off pair is compared with
//! `examples/image_diff.rs --bands 6 --min-delta 1`.
//!
//! The properties are built through `RenderState::from_blocks`, the same entry
//! point the scene builder uses, so the harness exercises the typed mapping
//! and not a parallel set of manual fields. Stencil reference is a render-pass
//! value and Bevy's 3D pass has no stencil aspect; that gap is recorded in the
//! audit. The stencil property's draw mode is still a pipeline cull mode and
//! is what the stencil band shows.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use bevy::asset::RenderAssetUsages;
use bevy::camera::ScalingMode;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::WindowResolution;

use fiesta_nif::{Color3, Dither, Fog, Shade, Specular, Stencil, ZBuffer};
use fiesta_runtime::material::{FiestaMaterialPlugin, MapDetail, MapDetailParams, MapMaterial};
use fiesta_runtime::render_state::RenderState;

const BANDS: [&str; 6] = ["depth", "stencil_cull", "dither", "fog", "specular", "shade"];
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
        let mut screenshot_on = PathBuf::from("screenshots/nif-p1.3-render-on.png");
        let mut screenshot_off = PathBuf::from("screenshots/nif-p1.3-render-off.png");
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
    let quad = meshes.add(Rectangle::new(1.65, 1.65));
    let sphere = meshes.add(Sphere::new(0.78).mesh().uv(32, 16));

    // A smooth horizontal ramp makes the 1-LSB ordered-dither perturbation
    // measurable across many pixels.
    let gradient = images.add(gradient_image(512, 64));

    let depth_z = ZBuffer {
        flags: 0x0003,
        function: 3,
        ..default()
    };
    let depth_none = ZBuffer {
        flags: 0x0000,
        function: 7,
        ..default()
    };
    let stencil_both = Stencil {
        enabled: 1,
        function: 7,
        reference: 0,
        mask: 0xFF,
        fail_action: 0,
        z_fail_action: 0,
        pass_action: 0,
        draw_mode: 3,
        ..default()
    };
    let dither_on = Dither {
        flags: 0x0001,
        ..default()
    };
    let dither_off = Dither {
        flags: 0x0000,
        ..default()
    };
    let fog_on = Fog {
        flags: 0x0003,
        depth: 30.0,
        color: Color3 {
            r: 1.0,
            g: 0.2,
            b: 0.4,
        },
        ..default()
    };
    let fog_off = Fog {
        flags: 0x0000,
        depth: 30.0,
        color: Color3 {
            r: 1.0,
            g: 0.2,
            b: 0.4,
        },
        ..default()
    };
    let specular_on = Specular {
        flags: 0x0001,
        ..default()
    };
    let specular_off = Specular {
        flags: 0x0000,
        ..default()
    };
    let shade_hard = Shade {
        flags: 0x0000,
        ..default()
    };
    let shade_smooth = Shade {
        flags: 0x0001,
        ..default()
    };

    let depth_on = RenderState::from_blocks(Some(&depth_z), None, None, None, None, None, None);
    let depth_off = RenderState::from_blocks(Some(&depth_none), None, None, None, None, None, None);
    let cull_on =
        RenderState::from_blocks(None, Some(&stencil_both), None, None, None, None, None);
    let cull_off = RenderState::default();
    let dither_state_on =
        RenderState::from_blocks(None, None, Some(&dither_on), None, None, None, None);
    let dither_state_off =
        RenderState::from_blocks(None, None, Some(&dither_off), None, None, None, None);
    let fog_state_on =
        RenderState::from_blocks(None, None, None, Some(&fog_on), None, None, None);
    let fog_state_off =
        RenderState::from_blocks(None, None, None, Some(&fog_off), None, None, None);
    let specular_state_on =
        RenderState::from_blocks(None, None, None, None, Some(&specular_on), None, None);
    let specular_state_off =
        RenderState::from_blocks(None, None, None, None, Some(&specular_off), None, None);
    let shade_state_on =
        RenderState::from_blocks(None, None, None, None, None, Some(&shade_hard), None);
    let shade_state_off =
        RenderState::from_blocks(None, None, None, None, None, Some(&shade_smooth), None);

    // Band 0: the red quad is opaque and writes depth first. The green quad is
    // transparent, so it draws after the opaque pass. With depth test on it
    // fails against the nearer red; with depth test off it paints over red.
    // Transparent back-to-front ordering makes the result deterministic.
    let depth_red = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::srgb(0.85, 0.1, 0.1),
            unlit: true,
            ..default()
        },
        RenderState::default(),
    );
    let depth_green_on = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::srgb(0.1, 0.75, 0.2),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        },
        depth_on,
    );
    let depth_green_off = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::srgb(0.1, 0.75, 0.2),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        },
        depth_off,
    );
    commands.spawn((
        Mesh3d(quad.clone()),
        MeshMaterial3d(depth_red),
        Transform::from_xyz(0.0, 5.0, 0.0),
    ));
    let depth_entity = commands
        .spawn((
            Mesh3d(quad.clone()),
            MeshMaterial3d(depth_green_on.clone()),
            Transform::from_xyz(0.0, 5.0, -0.5),
        ))
        .id();

    // Band 1: the quad is rotated to face away from the camera. The default
    // material culls its back face; DRAW_BOTH from NiStencilProperty shows it.
    let cull_on_material = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::srgb(0.15, 0.4, 0.95),
            unlit: true,
            ..default()
        },
        cull_on,
    );
    let cull_off_material = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::srgb(0.15, 0.4, 0.95),
            unlit: true,
            ..default()
        },
        cull_off,
    );
    let cull_entity = commands
        .spawn((
            Mesh3d(quad.clone()),
            MeshMaterial3d(cull_on_material.clone()),
            Transform::from_xyz(0.0, 3.0, 0.0)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
        ))
        .id();

    // Band 2: dither on a smooth ramp.
    let dither_on_material = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(gradient.clone()),
            unlit: true,
            ..default()
        },
        dither_state_on,
    );
    let dither_off_material = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(gradient.clone()),
            unlit: true,
            ..default()
        },
        dither_state_off,
    );
    let dither_entity = commands
        .spawn((
            Mesh3d(quad.clone()),
            MeshMaterial3d(dither_on_material.clone()),
            Transform::from_xyz(0.0, 1.0, 0.0),
        ))
        .id();

    // Band 3: same quad, camera fog active, only the material's fog flag
    // differs.
    let fog_on_material = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::srgb(0.1, 0.85, 0.75),
            unlit: true,
            ..default()
        },
        fog_state_on,
    );
    let fog_off_material = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::srgb(0.1, 0.85, 0.75),
            unlit: true,
            ..default()
        },
        fog_state_off,
    );
    let fog_entity = commands
        .spawn((
            Mesh3d(quad.clone()),
            MeshMaterial3d(fog_on_material.clone()),
            Transform::from_xyz(0.0, -1.0, -2.0),
        ))
        .id();

    // Bands 4 and 5: a lit sphere for the authored specular term and for flat
    // versus smooth shading.
    let specular_on_material = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::srgb(0.55, 0.55, 0.6),
            perceptual_roughness: 0.35,
            ..default()
        },
        specular_state_on,
    );
    let specular_off_material = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::srgb(0.55, 0.55, 0.6),
            perceptual_roughness: 0.35,
            ..default()
        },
        specular_state_off,
    );
    let specular_entity = commands
        .spawn((
            Mesh3d(sphere.clone()),
            MeshMaterial3d(specular_on_material.clone()),
            Transform::from_xyz(0.0, -3.0, 0.0),
        ))
        .id();

    let shade_on_material = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::srgb(0.75, 0.65, 0.45),
            perceptual_roughness: 0.6,
            ..default()
        },
        shade_state_on,
    );
    let shade_off_material = build_material(
        &mut materials,
        StandardMaterial {
            base_color: Color::srgb(0.75, 0.65, 0.45),
            perceptual_roughness: 0.6,
            ..default()
        },
        shade_state_off,
    );
    let shade_entity = commands
        .spawn((
            Mesh3d(sphere),
            MeshMaterial3d(shade_on_material.clone()),
            Transform::from_xyz(0.0, -5.0, 0.0),
        ))
        .id();

    harness.entities = vec![
        depth_entity,
        cull_entity,
        dither_entity,
        fog_entity,
        specular_entity,
        shade_entity,
    ];
    harness.on = vec![
        depth_green_on,
        cull_on_material,
        dither_on_material,
        fog_on_material,
        specular_on_material,
        shade_on_material,
    ];
    harness.off = vec![
        depth_green_off,
        cull_off_material,
        dither_off_material,
        fog_off_material,
        specular_off_material,
        shade_off_material,
    ];
    harness.screenshot_on = request.screenshot_on.clone();
    harness.screenshot_off = request.screenshot_off.clone();
    harness.ready = true;

    commands.spawn((
        Camera3d::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: 13.0,
            },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_xyz(0.0, 0.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
        DistanceFog {
            color: Color::srgb(0.9, 0.1, 0.5),
            falloff: FogFalloff::Linear {
                start: 3.0,
                end: 10.0,
            },
            ..default()
        },
    ));
    commands.spawn((
        AmbientLight {
            color: Color::WHITE,
            brightness: 250.0,
            ..default()
        },
        Transform::default(),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 9_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_rotation_x(-0.55) * Quat::from_rotation_y(0.35)),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 3_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_rotation(Quat::from_rotation_x(-0.2) * Quat::from_rotation_y(-0.8)),
    ));

    println!("render-state harness: bands={BANDS:?}");
}

fn build_material(
    materials: &mut Assets<MapMaterial>,
    mut base: StandardMaterial,
    state: RenderState,
) -> Handle<MapMaterial> {
    base.fog_enabled = state.fog_enabled.unwrap_or(false);
    let params = MapDetailParams {
        // The legacy flag enables the authored ambient/specular/emissive path;
        // ambient itself stays black so only the authored specular term
        // changes between the specular on/off pair.
        ambient_color: Vec4::new(0.0, 0.0, 0.0, 1.0),
        specular_color: Vec4::new(1.0, 1.0, 1.0, 64.0),
        render_flags: state.shader_flags(),
        ..default()
    };
    materials.add(MapMaterial {
        base,
        extension: MapDetail {
            detail_texture: None,
            params,
            render_state: state,
            ..Default::default()
        },
    })
}

fn gradient_image(width: u32, height: u32) -> Image {
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for _y in 0..height {
        for x in 0..width {
            let value = (x * 255 / width.max(1)) as u8;
            data.extend_from_slice(&[value, value, value, 255]);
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
    println!("render-state harness: switched to off materials");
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
