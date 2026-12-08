//! `Option.nif` button and the authored `OptionSet.nif` modal.
//!
//! The window is a typed state machine over `GAME-012`'s `DisplaySettings`.
//! Nothing here writes `Window` fields directly; Apply queues the display
//! actions and Cancel restores the applied state.

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fiesta_runtime::SfxRequest;

use super::layout;
use super::message::Messages;
use super::panels::{Panels, Shape, ShapeState};

use crate::window_shell::{DisplayError, DisplayResolution, DisplaySettings};

/// Pending choices of the open options window.
#[derive(Resource, Default)]
pub struct Options {
    pub open: bool,
    pending_fullscreen: bool,
    pending_resolution: Option<DisplayResolution>,
    pub hover: Option<String>,
    pub pressed: Option<String>,
    pub error: Option<String>,
}

impl Options {
    /// Opens the window and snapshots the applied display state.
    pub fn open(&mut self, display: &DisplaySettings) {
        self.open = true;
        self.pending_fullscreen = display.is_fullscreen();
        let current = display.current_resolution();
        self.pending_resolution = current.is_valid().then_some(current);
        self.hover = None;
        self.pressed = None;
        self.error = None;
    }

    /// Closes the window and discards the pending choices.
    pub fn cancel(&mut self, display: &DisplaySettings) {
        self.open = false;
        self.pending_fullscreen = display.is_fullscreen();
        let current = display.current_resolution();
        self.pending_resolution = current.is_valid().then_some(current);
        self.hover = None;
        self.pressed = None;
        self.error = None;
    }

    pub fn pending_fullscreen(&self) -> bool {
        self.pending_fullscreen
    }

    pub fn pending_resolution(&self) -> Option<DisplayResolution> {
        self.pending_resolution
    }

    /// Toggles the pending window mode; Apply commits it through GAME-012.
    pub fn toggle_fullscreen(&mut self) {
        self.pending_fullscreen = !self.pending_fullscreen;
    }

    /// Cycles the pending resolution through the monitor list.
    pub fn cycle_resolution(&mut self, display: &DisplaySettings) {
        let next = next_resolution(self.pending_resolution, display.available_resolutions());
        match next {
            Some(resolution) => {
                self.pending_resolution = Some(resolution);
                self.error = None;
            }
            None => {
                self.error = Some(DisplayError::MonitorMissing.to_string());
            }
        }
    }

    /// Commits the pending state. The order comes from `apply_plan`, so the
    /// GAME-012 fullscreen/resolution race stays closed.
    pub fn apply(&mut self, display: &mut DisplaySettings) -> Result<(), DisplayError> {
        let plan = apply_plan(
            display.is_fullscreen(),
            display.current_resolution(),
            self.pending_fullscreen,
            self.pending_resolution,
        );
        for request in plan {
            match request {
                DisplayRequest::SetResolution(resolution) => {
                    if let Err(error) = display.apply_resolution(resolution) {
                        self.error = Some(error.to_string());
                        return Err(error);
                    }
                }
                DisplayRequest::SetFullscreen(on) => display.set_fullscreen(on),
            }
        }
        self.open = false;
        self.error = None;
        Ok(())
    }

    /// One authored control click. Returns whether the key was handled.
    pub fn activate(&mut self, key: &str, display: &mut DisplaySettings) -> bool {
        match key {
            "WinMode" => {
                self.toggle_fullscreen();
                true
            }
            "Resolution" => {
                self.cycle_resolution(display);
                true
            }
            "Apply" => {
                let _ = self.apply(display);
                true
            }
            "Cls" => {
                self.cancel(display);
                true
            }
            _ => false,
        }
    }
}

/// One queued display write. The plan exists as a pure value so the UI tests
/// cover the order without a real window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayRequest {
    SetResolution(DisplayResolution),
    SetFullscreen(bool),
}

/// Orders the writes for the current applied state and the pending choice.
pub fn apply_plan(
    current_fullscreen: bool,
    current_resolution: DisplayResolution,
    pending_fullscreen: bool,
    pending_resolution: Option<DisplayResolution>,
) -> Vec<DisplayRequest> {
    let mut plan = Vec::new();
    if !pending_fullscreen {
        if current_fullscreen {
            plan.push(DisplayRequest::SetFullscreen(false));
        }
        if let Some(resolution) = pending_resolution {
            if resolution != current_resolution {
                plan.push(DisplayRequest::SetResolution(resolution));
            }
        }
    } else if !current_fullscreen {
        if let Some(resolution) = pending_resolution {
            if resolution != current_resolution {
                plan.push(DisplayRequest::SetResolution(resolution));
            }
        }
        plan.push(DisplayRequest::SetFullscreen(true));
    }
    plan
}

/// Next resolution in monitor order, wrapping at the end.
pub fn next_resolution(
    current: Option<DisplayResolution>,
    available: &[DisplayResolution],
) -> Option<DisplayResolution> {
    if available.is_empty() {
        return None;
    }
    match current.and_then(|current| available.iter().position(|item| *item == current)) {
        Some(index) => Some(available[(index + 1) % available.len()]),
        None => Some(available[0]),
    }
}

/// Text nodes of the options window (mode value, resolution value, error,
/// apply label).
#[derive(Resource, Default)]
pub struct OptionsText {
    pub nodes: [Option<Entity>; 4],
}

/// Creates the four text nodes next to the authored plates.
pub fn spawn_text(commands: &mut Commands, text: &mut ResMut<OptionsText>) {
    for (index, size) in [(0usize, 14.0), (1, 14.0), (2, 14.0), (3, 14.0)] {
        let entity = commands
            .spawn((
                super::MenuRoot,
                Text::new(String::new()),
                TextFont {
                    font_size: bevy::text::FontSize::Px(size),
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.92, 0.80)),
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
            ))
            .id();
        text.nodes[index] = Some(entity);
    }
}

/// Applies the authored state variants. `WinModeNor`/`WinModeClick` are the
/// two checkbox states, not hover and press.
pub fn shape_visible(shape: &Shape, options: &Options) -> bool {
    let hovered = options.hover.as_deref() == Some(shape.key.as_str());
    let pressed = options.pressed.as_deref() == Some(shape.key.as_str());
    if shape.key == "WinMode" {
        return match shape.state {
            ShapeState::Base => !options.pending_fullscreen,
            ShapeState::Click => options.pending_fullscreen,
            ShapeState::Over => hovered,
        };
    }
    match shape.state {
        ShapeState::Base => !hovered && !pressed,
        ShapeState::Over => hovered && !pressed,
        ShapeState::Click => pressed,
    }
}

/// Escape cancels; Enter applies. The window owns input while open.
pub fn keyboard(
    mut messages: MessageReader<KeyboardInput>,
    mut options: ResMut<Options>,
    mut display: ResMut<DisplaySettings>,
    modal: Res<Messages>,
) {
    if !options.open || modal.is_modal() {
        return;
    }
    for message in messages.read() {
        if !message.state.is_pressed() {
            continue;
        }
        match &message.logical_key {
            Key::Escape => options.cancel(&display),
            Key::Enter => {
                let _ = options.apply(&mut display);
            }
            _ => {}
        }
    }
}

/// Hover, press and click on the authored `OptionSet` controls.
#[allow(clippy::too_many_arguments)]
pub fn pointer(
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    panels: Res<Panels>,
    mut options: ResMut<Options>,
    mut display: ResMut<DisplaySettings>,
    mut sfx: MessageWriter<SfxRequest>,
    modal: Res<Messages>,
) {
    if !options.open || modal.is_modal() {
        options.hover = None;
        options.pressed = None;
        return;
    }
    let Some(panel) = panels.options.as_ref() else {
        return;
    };
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        options.hover = None;
        options.pressed = None;
        return;
    };
    let canvas = layout::window_to_canvas(window.size(), cursor);
    let hit = panel.hit_action(canvas).map(|shape| shape.key.clone());
    options.hover = hit.clone();
    options.pressed = if mouse.just_pressed(MouseButton::Left) {
        hit.clone()
    } else {
        None
    };

    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(key) = hit else {
        return;
    };
    sfx.write(SfxRequest::UiClick);
    options.activate(&key, &mut display);
}

/// Keeps the mode and resolution values on their authored text plates.
pub fn sync_text(
    mut commands: Commands,
    windows: Query<&Window, With<PrimaryWindow>>,
    options: Res<Options>,
    panels: Res<Panels>,
    modal: Res<Messages>,
    text: Res<OptionsText>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let shown = options.open && modal.current().is_none();
    let Some(panel) = panels.options.as_ref() else {
        return;
    };
    let mode_anchor = panel
        .key_rect("WinModeText")
        .map(|(min, max)| (min, max.x - min.x));
    let resolution_anchor = panel
        .key_rect("Resolution")
        .map(|(min, max)| (min, max.x - min.x));
    let apply_anchor = panel
        .key_rect("Apply")
        .map(|(min, max)| (min, max.x - min.x));
    let error_anchor = Some((
        Vec2::new(panel.min.x, panel.max.y + 4.0),
        panel.max.x - panel.min.x,
    ));

    let mode = if options.pending_fullscreen() {
        "Fullscreen".to_owned()
    } else {
        "Windowed".to_owned()
    };
    let resolution = options
        .pending_resolution()
        .map(|resolution| resolution.to_string())
        .unwrap_or_else(|| "unavailable".to_owned());

    if let Some(entity) = text.nodes[0] {
        place(
            &mut commands,
            entity,
            &mode,
            window.size(),
            mode_anchor,
            Color::srgb(0.95, 0.92, 0.80),
            shown,
            Justify::Left,
        );
    }
    if let Some(entity) = text.nodes[1] {
        place(
            &mut commands,
            entity,
            &resolution,
            window.size(),
            resolution_anchor,
            Color::srgb(0.95, 0.92, 0.80),
            shown,
            Justify::Left,
        );
    }
    if let Some(entity) = text.nodes[2] {
        let error = options.error.clone().unwrap_or_default();
        place(
            &mut commands,
            entity,
            &error,
            window.size(),
            error_anchor,
            Color::srgb(1.0, 0.55, 0.55),
            shown && !error.is_empty(),
            Justify::Left,
        );
    }
    if let Some(entity) = text.nodes[3] {
        place(
            &mut commands,
            entity,
            "Apply",
            window.size(),
            apply_anchor,
            Color::WHITE,
            shown,
            Justify::Center,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn place(
    commands: &mut Commands,
    entity: Entity,
    value: &str,
    window: Vec2,
    anchor: Option<(Vec2, f32)>,
    color: Color,
    visible: bool,
    justify: Justify,
) {
    let Some((anchor, width)) = anchor else {
        return;
    };
    let screen = layout::canvas_to_window(window, anchor);
    commands.entity(entity).insert((
        Text::new(value.to_owned()),
        TextColor(color),
        TextLayout::justify(justify),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(screen.x),
            top: Val::Px(screen.y),
            width: Val::Px(width.max(1.0)),
            ..default()
        },
        if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_fullscreen_applies_the_resolution_first() {
        let plan = apply_plan(
            false,
            DisplayResolution::new(1280, 720),
            true,
            Some(DisplayResolution::new(1920, 1080)),
        );
        assert_eq!(
            plan,
            vec![
                DisplayRequest::SetResolution(DisplayResolution::new(1920, 1080)),
                DisplayRequest::SetFullscreen(true),
            ]
        );
    }

    #[test]
    fn leave_fullscreen_restores_before_the_new_resolution() {
        let plan = apply_plan(
            true,
            DisplayResolution::new(1280, 720),
            false,
            Some(DisplayResolution::new(1920, 1080)),
        );
        assert_eq!(
            plan,
            vec![
                DisplayRequest::SetFullscreen(false),
                DisplayRequest::SetResolution(DisplayResolution::new(1920, 1080)),
            ]
        );
    }

    #[test]
    fn unchanged_state_queues_nothing() {
        let resolution = DisplayResolution::new(1280, 720);
        assert!(apply_plan(false, resolution, false, Some(resolution)).is_empty());
        assert!(apply_plan(true, resolution, true, None).is_empty());
    }

    #[test]
    fn resolution_cycles_and_wraps() {
        let available = [
            DisplayResolution::new(1920, 1080),
            DisplayResolution::new(1280, 720),
        ];
        assert_eq!(
            next_resolution(Some(available[0]), &available),
            Some(available[1])
        );
        assert_eq!(
            next_resolution(Some(available[1]), &available),
            Some(available[0])
        );
        assert_eq!(next_resolution(None, &available), Some(available[0]));
        assert_eq!(next_resolution(None, &[]), None);
    }

    #[test]
    fn open_snapshots_and_cancel_restores_the_applied_state() {
        let display = DisplaySettings::default();
        let mut options = Options::default();
        options.open(&display);
        assert!(options.open);
        assert!(!options.pending_fullscreen());
        options.toggle_fullscreen();
        assert!(options.pending_fullscreen());
        options.cancel(&display);
        assert!(!options.open);
        assert!(!options.pending_fullscreen());
    }

    #[test]
    fn apply_commits_fullscreen_and_closes() {
        let mut display = DisplaySettings::default();
        let mut options = Options::default();
        options.open(&display);
        options.toggle_fullscreen();
        assert_eq!(options.apply(&mut display), Ok(()));
        assert!(!options.open);
        assert!(display.is_fullscreen());
    }

    #[test]
    fn unavailable_resolution_is_a_typed_error_and_keeps_the_window() {
        let mut display = DisplaySettings::default();
        let mut options = Options::default();
        options.open(&display);
        options.pending_resolution = Some(DisplayResolution::new(1280, 720));
        assert_eq!(
            options.apply(&mut display),
            Err(DisplayError::MonitorMissing)
        );
        assert!(options.open);
        assert!(options.error.is_some());
    }

    #[test]
    fn winmode_variants_show_the_pending_checkbox_state() {
        let mut options = Options::default();
        let nor = Shape {
            key: "WinMode".into(),
            name: "WinModeNor".into(),
            state: ShapeState::Base,
            min: Vec2::ZERO,
            max: Vec2::splat(10.0),
            entity: Entity::PLACEHOLDER,
            order: 0,
        };
        let click = Shape {
            state: ShapeState::Click,
            name: "WinModeClick".into(),
            ..nor.clone()
        };
        assert!(shape_visible(&nor, &options));
        assert!(!shape_visible(&click, &options));
        options.toggle_fullscreen();
        assert!(!shape_visible(&nor, &options));
        assert!(shape_visible(&click, &options));
    }
}
