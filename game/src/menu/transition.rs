//! User-requested, non-vanilla scene transition black fade.
//!
//! The original client has no fade between scenes. This module is a deliberate
//! aesthetic addition: a full-screen black quad on its own top camera fades in,
//! the pending scene change happens while it is opaque, and it fades out over
//! the new scene. The camera order is above the startup splash, the vignette,
//! the UI panels and the dialogs.

use bevy::camera::ScalingMode;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fiesta_links::{FallbackReason, ValueSource};
use fiesta_runtime::scene_light::{
    SCENE_OUTPUT_DEBAND, SCENE_OUTPUT_EXPOSURE, SCENE_OUTPUT_TONEMAPPING,
};

use super::MenuRoot;
use super::layout::{self, CANVAS};
use super::startup::{self, Startup};

/// No authored duration exists; the default is a marked fallback.
pub const FADE_DURATION: ValueSource<f32> = ValueSource::Fallback {
    value: 0.30,
    reason: FallbackReason::NoAuthoredUnit,
};

/// Dedicated render layer for the overlay. Its camera uses camera order 5,
/// above the startup splash (4), the Bevy UI text camera (3), the panels (2)
/// and the vignette (1).
const FADE_LAYER: usize = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FadePhase {
    #[default]
    Idle,
    Out,
    In,
}

/// The scene change applied while the fade is opaque. Character-select,
/// character-create and map transitions extend this enum when those scenes
/// land; the overlay/fade code stays generic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeTarget {
    StartupToAccount,
}

#[derive(Resource)]
pub struct TransitionFade {
    pub enabled: bool,
    pub duration: ValueSource<f32>,
    pub phase: FadePhase,
    pub alpha: f32,
    pub pending: Option<FadeTarget>,
    pub overlay: Option<Entity>,
    material: Option<Handle<StandardMaterial>>,
}

impl Default for TransitionFade {
    fn default() -> Self {
        Self {
            enabled: true,
            duration: FADE_DURATION,
            phase: FadePhase::Idle,
            alpha: 0.0,
            pending: None,
            overlay: None,
            material: None,
        }
    }
}

impl TransitionFade {
    pub fn is_active(&self) -> bool {
        self.phase != FadePhase::Idle || self.pending.is_some()
    }

    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
    }

    pub fn set_duration(&mut self, seconds: f32) {
        self.duration = ValueSource::Authored {
            value: seconds.max(0.01),
            link: "MENU_FADE_SECONDS",
        };
    }

    /// Requests the splash -> account fade. The account build is complete but
    /// the splash stays visible until the overlay is opaque.
    pub fn request_startup(&mut self) {
        if self.pending.is_none() && self.phase == FadePhase::Idle {
            self.pending = Some(FadeTarget::StartupToAccount);
        }
    }

    /// `MENU_FADE=0` disables the fade, `MENU_FADE_SECONDS` overrides the
    /// marked fallback duration. Read before the splash ends, so the first
    /// transition already honours it.
    pub fn apply_env(&mut self) {
        if std::env::var("MENU_FADE").as_deref() == Ok("0") {
            self.enabled = false;
        }
        if let Ok(value) = std::env::var("MENU_FADE_SECONDS") {
            if let Ok(seconds) = value.parse::<f32>() {
                self.set_duration(seconds);
            }
        }
    }
}

#[derive(Component)]
pub struct FadeOverlay;

/// Spawns the top fade camera and its full-screen quad.
pub fn spawn_overlay(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    fade: &mut TransitionFade,
) {
    commands.spawn((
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
            order: 5,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        Transform::from_translation(layout::canvas_to_world(CANVAS * 0.5, -1000.0))
            .with_rotation(Quat::from_rotation_x(std::f32::consts::PI)),
        RenderLayers::layer(FADE_LAYER),
        MenuRoot,
    ));
    let mesh = meshes.add(Rectangle::new(1.0, 1.0));
    let material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.0, 0.0, 0.0, 0.0),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        ..default()
    });
    let overlay = commands
        .spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(layout::canvas_to_world(CANVAS * 0.5, 1.0)),
            Visibility::Hidden,
            RenderLayers::layer(FADE_LAYER),
            MenuRoot,
            FadeOverlay,
        ))
        .id();
    fade.overlay = Some(overlay);
    fade.material = Some(material);
}

/// One fade step. `apply` is true when the outgoing fade reaches opaque and
/// the scene swap must happen.
pub fn advance(phase: FadePhase, alpha: f32, dt: f32, duration: f32) -> (FadePhase, f32, bool) {
    let half = (duration * 0.5).max(0.01);
    match phase {
        FadePhase::Idle => (FadePhase::Idle, alpha, false),
        FadePhase::Out => {
            let alpha = (alpha + dt / half).min(1.0);
            if alpha >= 1.0 {
                (FadePhase::In, 1.0, true)
            } else {
                (FadePhase::Out, alpha, false)
            }
        }
        FadePhase::In => {
            let alpha = (alpha - dt / half).max(0.0);
            if alpha <= 0.0 {
                (FadePhase::Idle, 0.0, false)
            } else {
                (FadePhase::In, alpha, false)
            }
        }
    }
}

fn apply_target(target: FadeTarget, commands: &mut Commands, startup: &mut Startup) {
    match target {
        FadeTarget::StartupToAccount => startup::finish(commands, startup),
    }
}

pub fn drive_fade(
    mut commands: Commands,
    time: Res<Time>,
    mut startup: ResMut<Startup>,
    mut fade: ResMut<TransitionFade>,
) {
    if std::env::var_os("MENU_FADE_PIN").is_some() {
        fade.phase = FadePhase::Out;
        fade.alpha = 1.0;
        return;
    }
    if fade.pending.is_none() && fade.phase == FadePhase::Idle {
        return;
    }
    if !fade.enabled {
        if let Some(target) = fade.pending.take() {
            apply_target(target, &mut commands, &mut startup);
        }
        fade.phase = FadePhase::Idle;
        fade.alpha = 0.0;
        return;
    }
    if fade.pending.is_some() && fade.phase == FadePhase::Idle {
        fade.phase = FadePhase::Out;
    }
    let (phase, alpha, apply) = advance(
        fade.phase,
        fade.alpha,
        time.delta_secs(),
        fade.duration.value(),
    );
    fade.phase = phase;
    fade.alpha = alpha;
    if apply {
        if let Some(target) = fade.pending.take() {
            apply_target(target, &mut commands, &mut startup);
        }
    }
}

pub fn present_fade(
    windows: Query<&Window, With<PrimaryWindow>>,
    fade: Res<TransitionFade>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut transforms: Query<&mut Transform>,
    mut visibilities: Query<&mut Visibility, With<FadeOverlay>>,
) {
    let (Some(entity), Some(material)) = (fade.overlay, fade.material.as_ref()) else {
        return;
    };
    if let Ok(window) = windows.single() {
        if let Ok(mut transform) = transforms.get_mut(entity) {
            transform.translation = layout::canvas_to_world(CANVAS * 0.5, 1.0);
            transform.scale = Vec3::new(window.width(), window.height(), 1.0);
        }
    }
    if let Some(mut material) = materials.get_mut(material) {
        material.base_color = Color::srgba(0.0, 0.0, 0.0, fade.alpha);
    }
    if let Ok(mut visibility) = visibilities.get_mut(entity) {
        *visibility = if fade.alpha > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_reaches_opaque_then_returns_to_idle() {
        let mut phase = FadePhase::Out;
        let mut alpha = 0.0;
        let mut applied = false;
        for _ in 0..20 {
            let (next_phase, next_alpha, apply) = advance(phase, alpha, 0.05, 0.4);
            phase = next_phase;
            alpha = next_alpha;
            applied |= apply;
        }
        assert!(applied);
        assert_eq!(phase, FadePhase::Idle);
        assert!(alpha.abs() < 1.0e-6);
    }

    #[test]
    fn default_duration_is_a_marked_fallback() {
        match FADE_DURATION {
            ValueSource::Fallback { value, reason } => {
                assert!((value - 0.30).abs() < 1.0e-6);
                assert_eq!(reason, FallbackReason::NoAuthoredUnit);
            }
            _ => panic!("fade duration must be a marked fallback"),
        }
    }

    #[test]
    fn startup_request_waits_for_the_next_frame() {
        let mut fade = TransitionFade::default();
        assert!(!fade.is_active());
        fade.request_startup();
        assert!(fade.is_active());
        assert_eq!(fade.pending, Some(FadeTarget::StartupToAccount));
    }

    #[test]
    fn toggle_disables_the_fade() {
        let mut fade = TransitionFade::default();
        assert!(fade.enabled);
        fade.toggle();
        assert!(!fade.enabled);
    }
}
