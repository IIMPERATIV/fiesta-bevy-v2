//! Fiesta offline port (clean-room).
//!
//! This build is **menu-first**: the account screen is the first layer on top
//! of the engine crates (`fiesta-nif`, `fiesta-runtime`, `fiesta-links`).
//! Gameplay, maps and character screens are rebuilt on this foundation in
//! later slices; nothing here reuses the old project's game code.

mod menu;
mod window_shell;

use std::path::PathBuf;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::{PresentMode, WindowResolution};

fn main() {
    let args = Args::parse();
    if let Some(nif) = args.particle_fixture.clone() {
        menu::run_particle_fixture(menu::ParticleFixtureArgs {
            nif,
            age: args.particle_age,
            screenshot: PathBuf::from(&args.screenshot),
            capture_frame: args.capture_frame.unwrap_or(120),
            exit_frame: args
                .exit_frame
                .unwrap_or_else(|| args.capture_frame.unwrap_or(120) + 30),
        });
        return;
    }
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            resolution: WindowResolution::new(args.width, args.height),
            present_mode: PresentMode::AutoVsync,
            ..default()
        }),
        ..default()
    }))
    .add_plugins((
        fiesta_runtime::FiestaMaterialPlugin,
        fiesta_runtime::BgmPlugin,
        window_shell::WindowShellPlugin,
    ))
    .insert_resource(menu::ClientRoots(vec![args.client.clone()]))
    .insert_resource(fiesta_runtime::BgmConfig {
        client: args.client.clone(),
        map: std::env::var("FIESTA_BGM_MAP").ok(),
        menu_track: Some("title01.mp3".to_owned()),
        intro_track: Some("EFX_Total_master.mp3".to_owned()),
        enabled: std::env::var_os("NO_AUDIO").is_none(),
    })
    .insert_resource(Capture {
        frame: args.capture_frame,
        exit: args.exit_frame,
        path: args.screenshot.clone(),
    })
    .init_resource::<CaptureDone>()
    .add_plugins(menu::MenuPlugin)
    .add_systems(Update, capture_and_exit)
    .run();
}

/// Command line of the menu build.
struct Args {
    client: PathBuf,
    screenshot: String,
    capture_frame: Option<u32>,
    exit_frame: Option<u32>,
    width: u32,
    height: u32,
    particle_fixture: Option<PathBuf>,
    particle_age: f32,
}

impl Args {
    fn parse() -> Self {
        let mut client = std::env::var_os("FIESTA_CLIENT").map(PathBuf::from);
        let mut screenshot = "screenshot.png".to_owned();
        let mut capture_frame = None;
        let mut exit_frame = None;
        let mut width = 1280;
        let mut height = 720;
        let mut particle_fixture = None;
        let mut particle_age = 0.5;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--client" => client = args.next().map(PathBuf::from),
                "--screenshot" => {
                    if let Some(value) = args.next() {
                        screenshot = value;
                    }
                }
                "--capture-frame" => capture_frame = args.next().and_then(|v| v.parse().ok()),
                "--exit-frame" => exit_frame = args.next().and_then(|v| v.parse().ok()),
                "--window" => {
                    if let Some(value) = args.next() {
                        if let Some((w, h)) = value.split_once('x') {
                            width = w.parse().unwrap_or(width);
                            height = h.parse().unwrap_or(height);
                        }
                    }
                }
                "--menu" => {}
                "--particle-fixture" => particle_fixture = args.next().map(PathBuf::from),
                "--particle-age" => {
                    particle_age = args.next().and_then(|v| v.parse().ok()).unwrap_or(particle_age)
                }
                "--help" | "-h" => {
                    println!(
                        "fiesta-game --client DIR [--window 1024x768] [--screenshot PATH] \
                         [--capture-frame N] [--exit-frame N]\n\
                         particle fixture: --particle-fixture FILE [--particle-age SECONDS]"
                    );
                    std::process::exit(0);
                }
                other => eprintln!("unknown argument: {other}"),
            }
        }
        let Some(client) = client else {
            eprintln!("--client DIR (or the FIESTA_CLIENT environment variable) is required");
            std::process::exit(2);
        };
        Self {
            client,
            screenshot,
            capture_frame,
            exit_frame,
            width,
            height,
            particle_fixture,
            particle_age,
        }
    }
}

/// Headless capture request.
#[derive(Resource)]
struct Capture {
    frame: Option<u32>,
    exit: Option<u32>,
    path: String,
}

/// Set once the screenshot is on disk; the exit waits for it because the
/// render readback takes a few frames.
#[derive(Resource, Default)]
struct CaptureDone(bool);

/// Captures at `--capture-frame` and exits at `--exit-frame` after the write.
fn capture_and_exit(
    mut commands: Commands,
    mut frame: Local<u32>,
    capture: Res<Capture>,
    done: ResMut<CaptureDone>,
) {
    *frame += 1;
    if capture.frame == Some(*frame) {
        let path = PathBuf::from(&capture.path);
        commands.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>, mut done: ResMut<CaptureDone>| {
                let Ok(image) = captured.image.clone().try_into_dynamic() else {
                    eprintln!("screenshot: image conversion failed");
                    return;
                };
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match image.save(&path) {
                    Ok(()) => {
                        println!("Screenshot saved to {}", path.display());
                        done.0 = true;
                    }
                    Err(error) => eprintln!("screenshot: save failed: {error}"),
                }
            },
        );
    }
    if let Some(exit) = capture.exit {
        let captured = capture.frame.is_none() || done.0;
        if *frame >= exit && captured {
            std::process::exit(0);
        }
    }
}
