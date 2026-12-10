//! Fiesta offline port (clean-room).
//!
//! This build is **menu-first**: the account screen is the first layer on top
//! of the engine crates (`fiesta-nif`, `fiesta-runtime`, `fiesta-links`).
//! Gameplay, maps and character screens are rebuilt on this foundation in
//! later slices; nothing here reuses the old project's game code.

mod map;
mod menu;
#[cfg(debug_assertions)]
mod post_debug;
mod window_shell;

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::{PresentMode, WindowResolution};
use fiesta_runtime::sfx::{AmbientTrack, MenuAmbienceConfig, MenuAmbiencePlugin};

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
    let settings_path = match fiesta_links::settings::resolve_settings_path(
        args.settings.clone(),
        args.env_settings.clone(),
    ) {
        Ok(source) => source.path().to_path_buf(),
        Err(error) => fail(error),
    };
    let settings = match fiesta_links::settings::Settings::load(&settings_path) {
        Ok(settings) => settings,
        Err(error) => fail(error),
    };
    let required = if args.map.is_some() {
        Vec::new()
    } else {
        menu::required_relative_paths()
    };
    let startup = match resolve_startup(&args, &settings_path, settings, &required) {
        Ok(Some(startup)) => startup,
        Ok(None) => {
            print_first_run(&settings_path);
            return;
        }
        Err(error) => fail(error),
    };
    if std::env::var_os("FIESTA_PROFILE_TRACE").is_some() {
        println!(
            "profile: {} ({}) via {}; roots: {}",
            startup.profile.id,
            startup.profile.label,
            startup.source.short(),
            startup
                .roots
                .iter()
                .map(|root| root.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            resolution: WindowResolution::new(args.width, args.height),
            present_mode: PresentMode::AutoVsync,
            // The splash reveals the window after its first frame. A capture
            // run stays visible so the readback sees the authored frame.
            visible: args.capture_frame.is_some(),
            ..default()
        }),
        ..default()
    }))
    .add_plugins((
        fiesta_runtime::FiestaMaterialPlugin,
        window_shell::WindowShellPlugin,
    ));
    if let Some(map_name) = args.map.clone() {
        app.add_plugins(map::MapPlugin)
            .insert_resource(map::MapConfig {
                client: startup.roots[0].clone(),
                map: map_name,
                manifest: args.manifest.clone(),
                time: args.map_time,
            });
    } else {
        app.add_plugins((
            fiesta_runtime::OutlinePlugin,
            fiesta_runtime::ScreenEffectPlugin,
            fiesta_runtime::ScenePostProcessPlugin,
            fiesta_runtime::BgmPlugin,
            fiesta_runtime::SfxPlugin,
            MenuAmbiencePlugin,
        ))
        .insert_resource(menu::ClientRoots(startup.roots.clone()))
        .insert_resource(menu::MenuProfile::from_settings(&startup.profile))
        .insert_resource(fiesta_runtime::BgmConfig {
            client: startup.roots[0].clone(),
            map: std::env::var("FIESTA_BGM_MAP").ok(),
            menu_tracks: vec!["title01.mp3".to_owned(), "title02.mp3".to_owned()],
            intro_track: Some("EFX_Total_master.mp3".to_owned()),
            intro_start_secs: std::env::var("FIESTA_BGM_INTRO_START")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(1.0),
            enabled: std::env::var_os("NO_AUDIO").is_none(),
        })
        .insert_resource(fiesta_runtime::SfxConfig {
            client: startup.roots[0].clone(),
            enabled: std::env::var_os("NO_AUDIO").is_none(),
            volume: 1.0,
            click_file: std::env::var("FIESTA_UI_CLICK")
                .unwrap_or_else(|_| fiesta_runtime::UI_CLICK_FILE.to_owned()),
        })
        .insert_resource(MenuAmbienceConfig {
            client: startup.roots[0].clone(),
            enabled: std::env::var_os("NO_AUDIO").is_none(),
            login: vec![
                AmbientTrack::new("sfx_Sky wind-02.wav", 0.5),
                AmbientTrack::new("SFX_EldpPri01.wav", 0.5),
            ],
            charselect: vec![
                AmbientTrack::new("SFX_RouCosCoast01.wav", 0.5),
                AmbientTrack::new("sfx_Sky wind-02.wav", 0.5),
            ],
        })
        .add_plugins(menu::MenuPlugin);
    }
    #[cfg(debug_assertions)]
    app.add_plugins(post_debug::PostDebugPlugin);
    app.insert_resource(Capture {
        frame: args.capture_frame,
        exit: args.exit_frame,
        path: args.screenshot.clone(),
    })
    .init_resource::<CaptureDone>()
    .add_systems(Update, capture_and_exit)
    .run();
}

/// Command line of the menu build.
struct Args {
    cli_client: Option<PathBuf>,
    env_client: Option<PathBuf>,
    settings: Option<PathBuf>,
    env_settings: Option<PathBuf>,
    screenshot: String,
    capture_frame: Option<u32>,
    exit_frame: Option<u32>,
    width: u32,
    height: u32,
    particle_fixture: Option<PathBuf>,
    particle_age: f32,
    map: Option<String>,
    manifest: Option<PathBuf>,
    map_time: Option<f32>,
}

impl Args {
    fn parse() -> Self {
        let mut cli_client = None;
        let env_client = std::env::var_os("FIESTA_CLIENT").map(PathBuf::from);
        let mut settings = None;
        let env_settings = std::env::var_os("FIESTA_SETTINGS").map(PathBuf::from);
        let mut screenshot = "screenshot.png".to_owned();
        let mut capture_frame = None;
        let mut exit_frame = None;
        let mut width = 1280;
        let mut height = 720;
        let mut particle_fixture = None;
        let mut particle_age = 0.5;
        let mut map = None;
        let mut manifest = None;
        let mut map_time = None;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--client" => cli_client = args.next().map(PathBuf::from),
                "--settings" => settings = args.next().map(PathBuf::from),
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
                "--map" => map = args.next(),
                "--manifest" => manifest = args.next().map(PathBuf::from),
                "--map-time" => map_time = args.next().and_then(|v| v.parse().ok()),
                "--particle-fixture" => particle_fixture = args.next().map(PathBuf::from),
                "--particle-age" => {
                    particle_age = args.next().and_then(|v| v.parse().ok()).unwrap_or(particle_age)
                }
                "--help" | "-h" => {
                    println!(
                        "fiesta-game [--client DIR] [--settings FILE] [--window 1024x768] \
                         [--screenshot PATH] [--capture-frame N] [--exit-frame N]\n\
                         map scene: --map NAME [--manifest FILE] [--map-time SECONDS]\n\
                         client root: --client, then FIESTA_CLIENT, then the stored profile\n\
                         settings file: --settings, then FIESTA_SETTINGS, then the platform default\n\
                         particle fixture: --particle-fixture FILE [--particle-age SECONDS]"
                    );
                    std::process::exit(0);
                }
                other => eprintln!("unknown argument: {other}"),
            }
        }
        Self {
            cli_client,
            env_client,
            settings,
            env_settings,
            screenshot,
            capture_frame,
            exit_frame,
            width,
            height,
            particle_fixture,
            particle_age,
            map,
            manifest,
            map_time,
        }
    }
}

/// The active run after settings and root resolution.
struct ResolvedStartup {
    profile: fiesta_links::settings::Profile,
    roots: Vec<PathBuf>,
    source: fiesta_links::settings::RootSource,
}

/// Applies the root precedence and validates the selected installation.
/// `Ok(None)` means first run with no root at all.
fn resolve_startup(
    args: &Args,
    settings_path: &Path,
    settings: Option<fiesta_links::settings::Settings>,
    required: &[&Path],
) -> Result<Option<ResolvedStartup>, fiesta_links::settings::SettingsError> {
    use fiesta_links::settings::{RootSource, SettingsError};

    if let Some(path) = args.cli_client.as_deref() {
        return startup_from_override(
            settings_path,
            settings.as_ref(),
            path,
            RootSource::Cli(path.to_path_buf()),
            required,
        );
    }
    if let Some(path) = args.env_client.as_deref() {
        return startup_from_override(
            settings_path,
            settings.as_ref(),
            path,
            RootSource::Environment(path.to_path_buf()),
            required,
        );
    }
    let Some(settings) = settings else {
        return Ok(None);
    };
    let profile = settings
        .active()
        .ok_or_else(|| SettingsError::MissingProfile {
            active: settings.active_profile.clone(),
        })?;
    if profile.roots.is_empty() {
        return Err(SettingsError::EmptyRoots {
            id: profile.id.clone(),
        });
    }
    fiesta_links::settings::validate_roots(&profile.roots, required)?;
    Ok(Some(ResolvedStartup {
        profile: profile.clone(),
        roots: profile.roots.clone(),
        source: RootSource::Profile {
            id: profile.id.clone(),
            root: profile.roots[0].clone(),
        },
    }))
}

fn startup_from_override(
    settings_path: &Path,
    settings: Option<&fiesta_links::settings::Settings>,
    root: &Path,
    source: fiesta_links::settings::RootSource,
    required: &[&Path],
) -> Result<Option<ResolvedStartup>, fiesta_links::settings::SettingsError> {
    use fiesta_links::settings;

    let stored = settings.and_then(|settings| settings.active());
    let profile = settings::profile_with_root(stored, root);
    settings::validate_roots(&profile.roots, required)?;
    let store_is_empty = settings.is_none_or(|settings| settings.profiles.is_empty());
    if store_is_empty {
        let mut store = settings.cloned().unwrap_or_else(settings::Settings::new);
        store.active_profile = Some(profile.id.clone());
        if !store.profiles.iter().any(|known| known.id == profile.id) {
            store.profiles.push(profile.clone());
        }
        store.save(settings_path)?;
    }
    Ok(Some(ResolvedStartup {
        roots: profile.roots.clone(),
        profile,
        source,
    }))
}

fn print_first_run(settings_path: &Path) {
    eprintln!("fiesta-game: no Fiesta installation selected.");
    eprintln!("  --client <DIR>        use this installation for this run");
    eprintln!("  FIESTA_CLIENT=<DIR>   use this installation for this run");
    eprintln!("  settings              {}", settings_path.display());
    eprintln!(
        "The first run with --client or FIESTA_CLIENT stores the active profile in that file."
    );
}

fn fail(error: fiesta_links::settings::SettingsError) -> ! {
    eprintln!("fiesta-game: {error}");
    std::process::exit(2);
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
