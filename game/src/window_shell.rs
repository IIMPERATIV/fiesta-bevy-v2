//! Global window shell.
//!
//! F11 toggles the primary window between windowed and borderless fullscreen.
//! The handler is a window-shell system, not a menu key handler, so it works on
//! the account screen, on the server list and while the exit dialog is open.

use bevy::input::ButtonInput;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};

/// Adds the global window-shell systems to the interactive app.
pub(crate) struct WindowShellPlugin;

impl Plugin for WindowShellPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, toggle_fullscreen);
    }
}

/// Pure mode decision, kept free of Bevy window queries so it can be tested
/// without opening a real window. Any non-windowed mode leaves fullscreen, so
/// a future exclusive fullscreen path still has a way out.
///
/// The window backend restores the pre-fullscreen size and position when the
/// mode returns to `Windowed`. Setting the saved resolution explicitly in the
/// same frame was measured to crash Bevy 0.20.1: the depth target stayed at
/// monitor size while the color target already had the windowed size.
fn plan_toggle(mode: WindowMode) -> WindowMode {
    if mode == WindowMode::Windowed {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    }
}

/// Edge-triggered F11 handler. Holding the key keeps `just_pressed` false, so
/// the mode changes once per press and not once per keyboard repeat.
fn toggle_fullscreen(
    keys: Res<ButtonInput<KeyCode>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if !keys.just_pressed(KeyCode::F11) {
        return;
    }
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    window.mode = plan_toggle(window.mode);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::window::VideoModeSelection;

    #[test]
    fn windowed_enters_borderless_fullscreen_on_the_current_monitor() {
        assert_eq!(
            plan_toggle(WindowMode::Windowed),
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        );
    }

    #[test]
    fn borderless_fullscreen_returns_to_windowed() {
        assert_eq!(
            plan_toggle(WindowMode::BorderlessFullscreen(MonitorSelection::Current)),
            WindowMode::Windowed
        );
    }

    #[test]
    fn exclusive_fullscreen_returns_to_windowed() {
        assert_eq!(
            plan_toggle(WindowMode::Fullscreen(
                MonitorSelection::Current,
                VideoModeSelection::Current,
            )),
            WindowMode::Windowed
        );
    }
}
