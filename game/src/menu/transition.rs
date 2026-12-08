//! User-requested, non-vanilla scene transition black fade.
//!
//! The original client has no fade between scenes. This module is a deliberate
//! aesthetic addition: a full-screen black UI overlay fades in, the pending
//! screen is applied while it is opaque, and it fades out over the new scene.
//! The overlay sits on the text camera with a high `ZIndex`, above the
//! vignette, panels and dialogs.

use bevy::prelude::*;
use fiesta_links::{FallbackReason, ValueSource};

use super::MenuRoot;
use super::account::{Account, Screen};

/// No authored duration exists; the default is a marked fallback.
pub const FADE_DURATION: ValueSource<f32> = ValueSource::Fallback {
    value: 0.30,
    reason: FallbackReason::NoAuthoredUnit,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FadePhase {
    #[default]
    Idle,
    Out,
    In,
}

#[derive(Resource)]
pub struct TransitionFade {
    pub enabled: bool,
    pub duration: ValueSource<f32>,
    pub phase: FadePhase,
    pub alpha: f32,
    pub overlay: Option<Entity>,
}

impl Default for TransitionFade {
    fn default() -> Self {
        Self {
            enabled: true,
            duration: FADE_DURATION,
            phase: FadePhase::Idle,
            alpha: 0.0,
            overlay: None,
        }
    }
}

impl TransitionFade {
    pub fn is_active(&self) -> bool {
        self.phase != FadePhase::Idle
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
}

#[derive(Component)]
pub struct FadeOverlay;

/// Spawns the full-screen overlay once the menu UI camera exists.
pub fn spawn_overlay(commands: &mut Commands, fade: &mut TransitionFade) {
    let entity = commands
        .spawn((
            MenuRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.0)),
            ZIndex(1000),
            Visibility::Hidden,
            FadeOverlay,
        ))
        .id();
    fade.overlay = Some(entity);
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

pub fn drive_fade(
    time: Res<Time>,
    mut fade: ResMut<TransitionFade>,
    mut account: ResMut<Account>,
) {
    if std::env::var_os("MENU_FADE_PIN").is_some() {
        fade.phase = FadePhase::Out;
        fade.alpha = 1.0;
        return;
    }
    if account.pending_screen.is_none() && fade.phase == FadePhase::Idle {
        return;
    }
    if !fade.enabled {
        if let Some(target) = account.pending_screen.take() {
            account.screen = target;
        }
        fade.phase = FadePhase::Idle;
        fade.alpha = 0.0;
        return;
    }
    if account.pending_screen.is_some() && fade.phase == FadePhase::Idle {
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
        if let Some(target) = account.pending_screen.take() {
            account.screen = target;
        }
    }
}

pub fn present_fade(
    fade: Res<TransitionFade>,
    mut colors: Query<&mut BackgroundColor, With<FadeOverlay>>,
    mut visibilities: Query<&mut Visibility, With<FadeOverlay>>,
) {
    let Some(entity) = fade.overlay else {
        return;
    };
    if let Ok(mut color) = colors.get_mut(entity) {
        color.0 = Color::srgba(0.0, 0.0, 0.0, fade.alpha);
    }
    if let Ok(mut visibility) = visibilities.get_mut(entity) {
        *visibility = if fade.alpha > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// Screen target used by the fade. The menu build only has account and
/// server-list screens; future character/map slices extend the same target.
pub fn request_screen(account: &mut Account, screen: Screen) {
    account.pending_screen = Some(screen);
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
}
