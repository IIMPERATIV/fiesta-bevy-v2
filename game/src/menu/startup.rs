//! Startup splash: `NowLoading.tga` plus the authored progress fill.
//!
//! The client binary loads `NowLoading.TGA` and `ProgressBar.tga` in its
//! startup initializer and advances the bar through the measured checkpoints
//! 10, 20, 70, 90 and 100. The port maps those checkpoints to real account
//! build stages; the bar value changes only when a stage completes.

use std::path::PathBuf;

use bevy::camera::ScalingMode;
use bevy::camera::visibility::RenderLayers;
use bevy::math::{Affine2, Mat2};
use bevy::prelude::*;
use bevy::tasks::Task;
use bevy::window::PrimaryWindow;
use fiesta_links::ValueSource;
use fiesta_nif::Nif;
use fiesta_runtime::scene_events::AccountReady;
use fiesta_runtime::scene_light::{
    SCENE_OUTPUT_DEBAND, SCENE_OUTPUT_EXPOSURE, SCENE_OUTPUT_TONEMAPPING,
};
use fiesta_runtime::texture::load_image;

use super::assets::{MenuAssetId, MenuAssetMap};
use super::layout::{self, CANVAS};

/// Measured startup checkpoints from the client initializer.
pub const STARTUP_STEPS: [f32; 5] = [10.0, 20.0, 70.0, 90.0, 100.0];

/// User request 2026-12-08: show the authored splash at 0% for a few seconds
/// before the account assets start loading. This is a deliberate non-vanilla
/// hold, not a measured client checkpoint. `MENU_STARTUP_HOLD_SECONDS`
/// overrides it; `0` skips the hold for captures.
pub const HOLD_SECONDS: ValueSource<f32> = ValueSource::Authored {
    value: 3.0,
    link: "user request 2026-12-08: hold the splash at 0% for a few seconds",
};

/// User request 2026-12-08: hold the completed bar at 100% for a few seconds
/// before the fade removes the splash and reveals the account. Also
/// non-vanilla. `MENU_STARTUP_COMPLETE_HOLD_SECONDS` overrides it; `0` skips.
pub const COMPLETE_HOLD_SECONDS: ValueSource<f32> = ValueSource::Authored {
    value: 3.0,
    link: "user request 2026-12-08: hold the splash at 100% before the login",
};

/// Measured: the startup material and texture first reach a presented frame on
/// internal frame 4. Earlier frames are the black startup clear; the window
/// stays hidden until this frame so the first presented frame is the splash.
pub const SPLASH_READY_FRAME: u32 = 4;

/// Fill rectangle inside the bar frame in `NowLoading.tga` (1024x768 space).
/// The 16 px fill is four pixels below the old top-aligned fill, the middle
/// point between the original capture and the first user mockup.
pub const BAR_LEFT: f32 = 285.0;
pub const BAR_RIGHT: f32 = 795.0;
pub const BAR_TOP: f32 = 580.0;
pub const BAR_BOTTOM: f32 = 596.0;

const STARTUP_LAYER: usize = 2;

/// Typed startup lifecycle. The account build runs only in `Loading`; the
/// splash is the first presented frame and `Ready` is the only state that
/// unlocks the account input systems.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartupPhase {
    #[default]
    Splash,
    Loading,
    Ready,
    Error,
}

/// One parsed account NIF, keyed by its logical menu asset ID.
pub type AccountNif = (MenuAssetId, Result<(PathBuf, Nif), String>);

/// Result of one worker-thread account build: every parsed panel NIF plus the
/// prepared background scene.
pub struct AccountBuild {
    pub parsed: Vec<AccountNif>,
    pub background: Option<Result<super::scene::BackgroundPlan, String>>,
}

#[derive(Resource)]
pub struct Startup {
    pub phase: StartupPhase,
    pub progress: f32,
    pub stage: usize,
    pub frames_visible: u32,
    pub done: bool,
    pub text_spawned: bool,
    pub pinned: Option<f32>,
    /// Seconds left on the user-requested 0% hold. The account build does not
    /// start while this is positive.
    pub hold_remaining: f32,
    /// Seconds of the user-requested 100% hold. It starts in stage 12, after
    /// the account build is complete and the bar has reached 100.
    pub complete_hold: f32,
    pub complete_hold_remaining: f32,
    /// Set once the 100% hold requested the splash fade; prevents re-requests
    /// after the fade returns to idle.
    pub fade_requested: bool,
    pub assets_task: Option<Task<AccountBuild>>,
    pub parsed: Vec<AccountNif>,
    /// Prepared account background; applied on the main thread at stage 2.
    pub background: Option<Result<super::scene::BackgroundPlan, String>>,
    pub error: Option<String>,
    pub error_shown: bool,
    pub window_shown: bool,
    pub presented_frames: u32,
    pub camera: Entity,
    pub backdrop: Entity,
    pub image: Entity,
    pub fill: Entity,
}

/// Spawns the black startup layer, the authored splash and the progress fill.
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    assets: &MenuAssetMap,
) -> Startup {
    let pinned = std::env::var("MENU_STARTUP_STEP")
        .ok()
        .and_then(|value| value.parse::<f32>().ok())
        .map(|value| value.clamp(0.0, 100.0));
    let progress = pinned.unwrap_or(0.0);
    let hold = match std::env::var("MENU_STARTUP_HOLD_SECONDS") {
        Ok(value) => value
            .parse::<f32>()
            .unwrap_or_else(|_| HOLD_SECONDS.value()),
        Err(_) if pinned.is_some() => 0.0,
        Err(_) => HOLD_SECONDS.value(),
    }
    .max(0.0);
    let complete_hold = match std::env::var("MENU_STARTUP_COMPLETE_HOLD_SECONDS") {
        Ok(value) => value
            .parse::<f32>()
            .unwrap_or_else(|_| COMPLETE_HOLD_SECONDS.value()),
        Err(_) if pinned.is_some() => 0.0,
        Err(_) => COMPLETE_HOLD_SECONDS.value(),
    }
    .max(0.0);

    let camera = commands
        .spawn((
            Camera3d::default(),
            SCENE_OUTPUT_TONEMAPPING,
            SCENE_OUTPUT_EXPOSURE,
            SCENE_OUTPUT_DEBAND,
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::WindowSize,
                scale: 1.0,
                near: 0.1,
                far: 2000.0,
                ..OrthographicProjection::default_2d()
            }),
            Camera {
                order: 4,
                clear_color: ClearColorConfig::Custom(Color::BLACK),
                ..default()
            },
            Transform::from_translation(layout::canvas_to_world(CANVAS * 0.5, -1000.0))
                .with_rotation(Quat::from_rotation_x(std::f32::consts::PI)),
            RenderLayers::layer(STARTUP_LAYER),
        ))
        .id();

    let flip_v = Affine2::from_mat2_translation(
        Mat2::from_cols(Vec2::new(1.0, 0.0), Vec2::new(0.0, -1.0)),
        Vec2::new(0.0, 1.0),
    );

    let backdrop_mesh: Mesh = Rectangle::new(1.0, 1.0).into();
    let backdrop = commands
        .spawn((
            Mesh3d(meshes.add(backdrop_mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::BLACK,
                unlit: true,
                cull_mode: None,
                ..default()
            })),
            Transform::from_translation(layout::canvas_to_world(CANVAS * 0.5, 1.0)),
            RenderLayers::layer(STARTUP_LAYER),
        ))
        .id();

    let background = assets.resolve(MenuAssetId::StartupBackground);
    let background_texture = match &background {
        Ok(asset) => load_image(&asset.path).map(|image| images.add(image)),
        Err(error) => {
            eprintln!("menu startup: {error}");
            None
        }
    };
    if background.is_ok() && background_texture.is_none() {
        eprintln!(
            "menu startup: {} is not a readable texture",
            background.as_ref().expect("checked").path.display()
        );
    }
    let image_mesh: Mesh = Rectangle::new(CANVAS.x, CANVAS.y).into();
    let image = commands
        .spawn((
            Mesh3d(meshes.add(image_mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: if background_texture.is_some() {
                    Color::WHITE
                } else {
                    Color::BLACK
                },
                base_color_texture: background_texture,
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                cull_mode: None,
                uv_transform: flip_v,
                ..default()
            })),
            Transform::from_translation(layout::canvas_to_world(CANVAS * 0.5, 0.0)),
            RenderLayers::layer(STARTUP_LAYER),
        ))
        .id();

    let progress_texture = match assets.resolve(MenuAssetId::StartupProgress) {
        Ok(asset) => load_image(&asset.path).map(|image| images.add(image)),
        Err(error) => {
            eprintln!("menu startup: {error}");
            None
        }
    };
    let bar_width = BAR_RIGHT - BAR_LEFT;
    let bar_height = BAR_BOTTOM - BAR_TOP;
    let fill_mesh: Mesh = Rectangle::new(bar_width, bar_height).into();
    let fill = commands
        .spawn((
            Mesh3d(meshes.add(fill_mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: if progress_texture.is_some() {
                    Color::WHITE
                } else {
                    Color::NONE
                },
                base_color_texture: progress_texture,
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                cull_mode: None,
                uv_transform: flip_v,
                ..default()
            })),
            Transform::from_translation(layout::canvas_to_world(
                Vec2::new(BAR_LEFT + bar_width * 0.5, BAR_TOP + bar_height * 0.5),
                -1.0,
            )),
            RenderLayers::layer(STARTUP_LAYER),
        ))
        .id();

    if std::env::var_os("MENU_STARTUP_TRACE").is_some() {
        println!(
            "startup: pinned={:?} progress={progress:.0} hold={hold:.1}s complete_hold={complete_hold:.1}s",
            pinned
        );
    }

    Startup {
        phase: StartupPhase::Splash,
        progress,
        stage: 0,
        frames_visible: 0,
        done: false,
        text_spawned: false,
        pinned,
        hold_remaining: hold,
        complete_hold,
        complete_hold_remaining: 0.0,
        fade_requested: false,
        assets_task: None,
        parsed: Vec::new(),
        background: None,
        error: None,
        error_shown: false,
        window_shown: false,
        presented_frames: 0,
        camera,
        backdrop,
        image,
        fill,
    }
}

impl Startup {
    /// True while the user-requested 0% hold is still running. The build
    /// scheduler waits; the splash stays on its first presented frame.
    pub fn holding(&self) -> bool {
        self.hold_remaining > 0.0
    }

    /// Stops the build on the first unrecoverable input error.
    pub fn fail(&mut self, message: String) {
        self.phase = StartupPhase::Error;
        self.error = Some(message);
        self.stage = usize::MAX;
    }

    /// Consumes one parsed account NIF once its build stage runs.
    pub fn take_parsed(&mut self, id: MenuAssetId) -> Option<(PathBuf, Nif)> {
        let index = self.parsed.iter().position(|(parsed, _)| *parsed == id)?;
        self.parsed.swap_remove(index).1.ok()
    }
}

/// Fits the 1024x768 splash into the window with a 4:3 aspect. The startup
/// camera clears black, so the leftover space is the authored black bar.
pub fn fit(
    windows: Query<&Window, With<PrimaryWindow>>,
    startup: Res<Startup>,
    mut transforms: Query<&mut Transform>,
) {
    if startup.done {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let fit = (window.width() / CANVAS.x)
        .min(window.height() / CANVAS.y)
        .max(0.0001);
    let center = CANVAS * 0.5;
    if let Ok(mut transform) = transforms.get_mut(startup.backdrop) {
        transform.translation = layout::canvas_to_world(center, 1.0);
        transform.scale = Vec3::new(window.width(), window.height(), 1.0);
    }
    if let Ok(mut transform) = transforms.get_mut(startup.image) {
        transform.translation = layout::canvas_to_world(center, 0.0);
        transform.scale = Vec3::new(fit, fit, 1.0);
    }
    update_fill(&startup, fit, &mut transforms);
}

/// One hold step. The caller feeds frame time and stops scheduling the build
/// when the result reaches zero.
pub fn advance_hold(remaining: f32, delta_seconds: f32) -> f32 {
    (remaining - delta_seconds.max(0.0)).max(0.0)
}

/// Counts rendered startup frames and reveals the window only after the first
/// splash frame exists. A normal run starts with `Window.visible = false`, so
/// the OS gray frame never reaches the desktop. A capture run keeps the window
/// visible from the start; this system only marks it shown.
pub fn tick(
    time: Res<Time>,
    mut startup: ResMut<Startup>,
    mut fade: ResMut<super::transition::TransitionFade>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if !startup.done {
        startup.frames_visible = startup.frames_visible.saturating_add(1);
    }
    let trace = std::env::var_os("MENU_STARTUP_TRACE").is_some();
    if startup.frames_visible == 1 && trace {
        println!("startup: internal frame 1 black clear, window hidden");
    }
    if !startup.window_shown && startup.frames_visible >= SPLASH_READY_FRAME {
        if let Ok(mut window) = windows.single_mut() {
            window.visible = true;
            startup.window_shown = true;
            startup.presented_frames = 1;
            if trace {
                println!(
                    "startup: presented frame 1 splash at internal frame {}",
                    startup.frames_visible
                );
                if startup.holding() {
                    println!("startup: holding at 0% for {:.1}s", startup.hold_remaining);
                }
            }
        }
    }
    if startup.window_shown && startup.holding() {
        startup.hold_remaining = advance_hold(startup.hold_remaining, time.delta_secs());
        if !startup.holding() && trace {
            println!("startup: 0% hold complete, build starts");
        }
    }
    if startup.text_spawned && startup.pinned.is_none() && !startup.fade_requested {
        if startup.complete_hold_remaining > 0.0 {
            startup.complete_hold_remaining =
                advance_hold(startup.complete_hold_remaining, time.delta_secs());
        }
        if startup.complete_hold_remaining <= 0.0 {
            startup.fade_requested = true;
            fade.request_startup();
            if trace {
                println!("startup: 100% hold complete, fade starts");
            }
        }
    }
}

/// Renders a readable error state when the account inputs cannot be read. The
/// splash camera is replaced by a black UI camera so the message is visible
/// even before the account scene exists.
pub fn show_error(
    mut commands: Commands,
    mut startup: ResMut<Startup>,
    library: Res<super::font::FontLibrary>,
) {
    if startup.phase != StartupPhase::Error || startup.error_shown {
        return;
    }
    startup.error_shown = true;
    let message = startup
        .error
        .clone()
        .unwrap_or_else(|| "unknown startup error".to_string());
    eprintln!("startup error: {message}");
    commands.spawn((
        Camera2d,
        Camera {
            order: 10,
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(32.0),
            top: Val::Px(32.0),
            max_width: Val::Px(720.0),
            ..default()
        },
        Text::new(format!(
            "Startup failed\n\n{message}\n\nCheck the install root and restart."
        )),
        library.ui_text_font(),
        // The authored FS_GM colour is black; the diagnostic stays red so it
        // remains visible on the black startup clear.
        TextColor(Color::WHITE),
    ));
}

/// Removes the startup layer after the final checkpoint. `done` unlocks the
/// account input systems.
pub fn finish(commands: &mut Commands, startup: &mut Startup) {
    if startup.done {
        return;
    }
    startup.done = true;
    startup.phase = StartupPhase::Ready;
    for entity in [
        startup.camera,
        startup.backdrop,
        startup.image,
        startup.fill,
    ] {
        commands.entity(entity).despawn();
    }
    commands.write_message(AccountReady);
    if std::env::var_os("MENU_STARTUP_TRACE").is_some() {
        println!("startup: AccountReady");
    }
}

fn update_fill(startup: &Startup, fit: f32, transforms: &mut Query<&mut Transform>) {
    let Ok(mut transform) = transforms.get_mut(startup.fill) else {
        return;
    };
    let bar_width = BAR_RIGHT - BAR_LEFT;
    let bar_height = BAR_BOTTOM - BAR_TOP;
    let progress = (startup.progress / 100.0).clamp(0.0, 1.0);
    let width = (bar_width * progress).max(0.0001);
    let center = CANVAS * 0.5;
    let fill_center = Vec2::new(BAR_LEFT + width * 0.5, BAR_TOP + bar_height * 0.5);
    let world = center + (fill_center - center) * fit;
    transform.translation = layout::canvas_to_world(world, -1.0);
    transform.scale = Vec3::new(progress.max(0.0001) * fit, fit, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_checkpoints_match_the_client_steps() {
        assert_eq!(STARTUP_STEPS, [10.0, 20.0, 70.0, 90.0, 100.0]);
    }

    #[test]
    fn bar_interior_is_inside_the_authored_frame() {
        assert_eq!(BAR_LEFT, 285.0);
        assert_eq!(BAR_RIGHT, 795.0);
        assert_eq!(BAR_TOP, 580.0);
        assert_eq!(BAR_BOTTOM, 596.0);
        assert!(BAR_LEFT < BAR_RIGHT && BAR_TOP < BAR_BOTTOM);
    }

    #[test]
    fn hold_counts_down_to_zero_and_stops() {
        assert!((advance_hold(3.0, 1.25) - 1.75).abs() < 1.0e-6);
        assert_eq!(advance_hold(0.5, 1.0), 0.0);
        assert_eq!(advance_hold(0.0, 1.0), 0.0);
        assert_eq!(advance_hold(1.0, -1.0), 1.0);
    }

    #[test]
    fn hold_duration_is_the_user_requested_authored_value() {
        match HOLD_SECONDS {
            ValueSource::Authored { value, link } => {
                assert!((value - 3.0).abs() < 1.0e-6);
                assert!(link.contains("user request 2026-12-08"));
            }
            _ => panic!("hold duration must be the user-authored value"),
        }
        match COMPLETE_HOLD_SECONDS {
            ValueSource::Authored { value, link } => {
                assert!((value - 3.0).abs() < 1.0e-6);
                assert!(link.contains("user request 2026-12-08"));
            }
            _ => panic!("complete hold duration must be the user-authored value"),
        }
    }
}
