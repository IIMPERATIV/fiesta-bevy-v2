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
use super::transition::TransitionFade;
use fiesta_links::{FallbackReason, ValueSource};

use crate::window_shell::{DisplayError, DisplayResolution, DisplaySettings};

/// Maximum resolution rows the authored dropdown can show. Typical monitor
/// lists are far smaller; the list is clipped to this cap.
pub const MAX_RESOLUTION_ROWS: usize = 28;

#[derive(Resource, Default)]
pub struct Dropdown {
    pub list: Option<Entity>,
}

/// Pending choices of the open options window.
#[derive(Resource, Default)]
pub struct Options {
    pub open: bool,
    pending_fullscreen: bool,
    pending_resolution: Option<DisplayResolution>,
    pub hover: Option<String>,
    pub pressed: Option<String>,
    pub error: Option<String>,
    pub dropdown_open: bool,
    pub dropdown_hover: Option<usize>,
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
        self.dropdown_open = false;
        self.dropdown_hover = None;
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
        self.dropdown_open = false;
        self.dropdown_hover = None;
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

    /// Opens or closes the authored resolution dropdown. Opening highlights
    /// the pending selection.
    pub fn toggle_dropdown(&mut self, display: &DisplaySettings) {
        if self.dropdown_open {
            self.dropdown_open = false;
            self.dropdown_hover = None;
            return;
        }
        if display.available_resolutions().is_empty() {
            self.error = Some(DisplayError::MonitorMissing.to_string());
        }
        self.dropdown_open = true;
        self.dropdown_hover = self.pending_resolution.and_then(|pending| {
            display
                .available_resolutions()
                .iter()
                .position(|resolution| *resolution == pending)
        });
    }

    /// Selects one dropdown row. The pending value changes immediately and
    /// the list closes.
    pub fn select_resolution(&mut self, index: usize, available: &[DisplayResolution]) -> bool {
        let Some(resolution) = available.get(index).copied() else {
            return false;
        };
        self.pending_resolution = Some(resolution);
        self.dropdown_open = false;
        self.dropdown_hover = None;
        self.error = None;
        true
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
        self.dropdown_open = false;
        self.dropdown_hover = None;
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
                self.toggle_dropdown(display);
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

/// Authored row height of the resolution dropdown.
pub const DROPDOWN_ROW_HEIGHT: f32 = 14.0;

/// Non-vanilla fade toggle row inside the OptionSet panel. No authored shape
/// exists; the placement is a marked fallback.
pub const FADE_TOGGLE_OFFSET: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(31.0, 82.0),
    reason: FallbackReason::UiPlacementUnproven,
};
pub const FADE_TOGGLE_SIZE: Vec2 = Vec2::new(123.0, 14.0);

pub fn fade_toggle_rect(panel: &super::panels::Panel) -> (Vec2, Vec2) {
    let min = panel.min + FADE_TOGGLE_OFFSET.value();
    (min, min + FADE_TOGGLE_SIZE)
}

/// Dropdown row under a canvas point, or `None` outside the list.
pub fn dropdown_row(point: Vec2, field: (Vec2, Vec2), rows: usize) -> Option<usize> {
    if point.x < field.0.x || point.x > field.1.x {
        return None;
    }
    let top = field.1.y + 1.0;
    if point.y < top {
        return None;
    }
    let row = ((point.y - top) / DROPDOWN_ROW_HEIGHT) as usize;
    (row < rows).then_some(row)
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
    } else {
        if let Some(resolution) = pending_resolution {
            if resolution != current_resolution {
                plan.push(DisplayRequest::SetResolution(resolution));
            }
        }
        if !current_fullscreen {
            plan.push(DisplayRequest::SetFullscreen(true));
        }
    }
    plan
}

/// Text nodes of the options window (mode value, resolution value, error,
/// apply label, resolution dropdown rows).
#[derive(Resource, Default)]
pub struct OptionsText {
    pub nodes: [Option<Entity>; 4],
    pub fade: Option<Entity>,
    pub rows: [Option<Entity>; MAX_RESOLUTION_ROWS],
}

/// Creates the list background, the authored text plates, the dropdown arrow
/// and the resolution rows.
pub fn spawn_text(
    commands: &mut Commands,
    text: &mut ResMut<OptionsText>,
    dropdown: &mut Dropdown,
    library: &super::font::FontLibrary,
) {
    let list = commands
        .spawn((
            super::MenuRoot,
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            BackgroundColor(Color::srgba(0.24, 0.24, 0.27, 0.94)),
            Visibility::Hidden,
        ))
        .id();
    dropdown.list = Some(list);
    for index in 0..4 {
        let entity = commands
            .spawn((
                super::MenuRoot,
                Text::new(String::new()),
                library.ui_text_font(),
                TextColor(library.ui_color()),
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
            ))
            .id();
        text.nodes[index] = Some(entity);
    }
    let fade = commands
        .spawn((
            super::MenuRoot,
            Text::new("Fade: On"),
            library.ui_text_font(),
            TextColor(Color::WHITE),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            Visibility::Hidden,
        ))
        .id();
    text.fade = Some(fade);
    for row in 0..MAX_RESOLUTION_ROWS {
        let entity = commands
            .spawn((
                super::MenuRoot,
                Text::new(String::new()),
                library.ui_text_font(),
                TextColor(Color::WHITE),
                TextLayout::justify(Justify::Left),
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
                Visibility::Hidden,
            ))
            .id();
        text.rows[row] = Some(entity);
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
    if shape.key == "Resolution" {
        return match shape.state {
            ShapeState::Base => !options.dropdown_open && !hovered && !pressed,
            ShapeState::Over => hovered && !options.dropdown_open && !pressed,
            ShapeState::Click => options.dropdown_open || pressed,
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
    fade: Res<TransitionFade>,
) {
    if !options.open || modal.is_modal() || fade.is_active() {
        return;
    }
    for message in messages.read() {
        if !message.state.is_pressed() {
            continue;
        }
        match &message.logical_key {
            Key::Escape => {
                if options.dropdown_open {
                    options.dropdown_open = false;
                    options.dropdown_hover = None;
                } else {
                    options.cancel(&display);
                }
            }
            Key::Enter => {
                if options.dropdown_open {
                    options.dropdown_open = false;
                    options.dropdown_hover = None;
                } else {
                    let _ = options.apply(&mut display);
                }
            }
            _ => {}
        }
    }
}

/// Deterministic fullscreen-resolution check:
/// `MENU_LOGIN_OPTIONS_SELECT_FULLSCREEN=WxH` enters fullscreen, then selects
/// the mode through the options state machine after the transition settled.
pub fn display_test_hook(
    mut display: ResMut<DisplaySettings>,
    mut options: ResMut<Options>,
    startup: Res<super::startup::Startup>,
    mut frame: Local<u32>,
) {
    if !startup.done {
        return;
    }
    *frame += 1;
    let Ok(value) = std::env::var("MENU_LOGIN_OPTIONS_SELECT_FULLSCREEN") else {
        return;
    };
    if *frame == 5 {
        display.set_fullscreen(true);
    }
    if *frame != 30 {
        return;
    }
    let Some((width, height)) = value.split_once('x') else {
        return;
    };
    let (Ok(width), Ok(height)) = (width.parse(), height.parse()) else {
        return;
    };
    let target = DisplayResolution::new(width, height);
    let available = display.available_resolutions();
    if let Some(index) = available
        .iter()
        .position(|resolution| *resolution == target)
    {
        options.open(&display);
        options.select_resolution(index, available);
        if let Err(error) = options.apply(&mut display) {
            eprintln!("menu: MENU_LOGIN_OPTIONS_SELECT_FULLSCREEN: {error}");
        }
    } else {
        eprintln!("menu: MENU_LOGIN_OPTIONS_SELECT_FULLSCREEN={value}: not in the monitor list");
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
    mut fade: ResMut<TransitionFade>,
    mut sfx: MessageWriter<SfxRequest>,
    modal: Res<Messages>,
) {
    if !options.open || modal.is_modal() || fade.is_active() {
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
    let available = display.available_resolutions();
    let field = panel.key_rect("Resolution");
    if options.dropdown_open {
        options.hover = None;
        options.pressed = None;
        if let Some(field) = field {
            if let Some(row) = dropdown_row(canvas, field, available.len().min(MAX_RESOLUTION_ROWS))
            {
                options.dropdown_hover = Some(row);
                if mouse.just_pressed(MouseButton::Left) {
                    sfx.write(SfxRequest::UiClick);
                    options.select_resolution(row, available);
                }
                return;
            }
        }
        options.dropdown_hover = None;
        if mouse.just_pressed(MouseButton::Left) {
            options.dropdown_open = false;
        }
        return;
    }

    let hit = panel.hit_action(canvas).map(|shape| shape.key.clone());
    options.hover = hit.clone();
    options.pressed = if mouse.just_pressed(MouseButton::Left) {
        hit.clone()
    } else {
        None
    };

    if mouse.just_pressed(MouseButton::Left) {
        let (min, max) = fade_toggle_rect(panel);
        if in_rect(canvas, min, max) {
            sfx.write(SfxRequest::UiClick);
            fade.toggle();
            return;
        }
    }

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
    display: Res<DisplaySettings>,
    panels: Res<Panels>,
    modal: Res<Messages>,
    text: Res<OptionsText>,
    dropdown: Res<Dropdown>,
    fade: Res<TransitionFade>,
    library: Res<super::font::FontLibrary>,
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
            library.ui_color(),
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
            library.ui_color(),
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
            Color::WHITE,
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
            shown && !options.dropdown_open,
            Justify::Center,
        );
    }
    if let Some(entity) = text.fade {
        let (min, max) = fade_toggle_rect(panel);
        let label = if fade.enabled {
            "Fade: On"
        } else {
            "Fade: Off"
        };
        place(
            &mut commands,
            entity,
            label,
            window.size(),
            Some((min, (max.x - min.x).max(1.0))),
            Color::WHITE,
            shown,
            Justify::Left,
        );
    }

    let available = display.available_resolutions();
    let field = panel.key_rect("Resolution");
    let rows = available.len().min(MAX_RESOLUTION_ROWS);
    let list_open = shown && options.dropdown_open && rows > 0;
    if let (Some(list), Some((min, max))) = (dropdown.list, field) {
        let anchor = Vec2::new(min.x, max.y + 2.0);
        let screen = layout::canvas_to_window(window.size(), anchor);
        let height = rows as f32 * DROPDOWN_ROW_HEIGHT + 4.0;
        commands.entity(list).insert((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(screen.x),
                top: Val::Px(screen.y),
                width: Val::Px(max.x - min.x),
                height: Val::Px(height),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.24, 0.24, 0.27, 0.94)),
            BorderColor::all(Color::srgb(0.78, 0.78, 0.82)),
            if list_open {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        ));
    }

    for (index, entity) in text.rows.iter().enumerate() {
        let Some(entity) = *entity else {
            continue;
        };
        if !list_open || index >= available.len() {
            hide(&mut commands, entity);
            continue;
        }
        let Some((min, max)) = field else {
            hide(&mut commands, entity);
            continue;
        };
        let anchor = Vec2::new(
            min.x + 4.0,
            max.y + 4.0 + index as f32 * DROPDOWN_ROW_HEIGHT,
        );
        let width = (max.x - min.x - 8.0).max(1.0);
        let bold = options.pending_resolution() == Some(available[index])
            || options.dropdown_hover == Some(index);
        let mut font = library.ui_text_font();
        if bold {
            font.weight = FontWeight::BOLD;
        }
        commands.entity(entity).insert(font);
        place(
            &mut commands,
            entity,
            &available[index].to_string(),
            window.size(),
            Some((anchor, width)),
            Color::WHITE,
            true,
            Justify::Left,
        );
    }
}

fn hide(commands: &mut Commands, entity: Entity) {
    commands
        .entity(entity)
        .insert((Text::new(String::new()), Visibility::Hidden));
}

fn in_rect(point: Vec2, min: Vec2, max: Vec2) -> bool {
    point.x >= min.x && point.x <= max.x && point.y >= min.y && point.y <= max.y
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
    fn fullscreen_resolution_change_is_applied_in_place() {
        let plan = apply_plan(
            true,
            DisplayResolution::new(1920, 1080),
            true,
            Some(DisplayResolution::new(2880, 1620)),
        );
        assert_eq!(
            plan,
            vec![DisplayRequest::SetResolution(DisplayResolution::new(
                2880, 1620
            ))]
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
    fn dropdown_open_selects_and_closes() {
        let display = DisplaySettings::default();
        let mut options = Options::default();
        options.open(&display);
        options.toggle_dropdown(&display);
        assert!(options.dropdown_open);
        options.toggle_dropdown(&display);
        assert!(!options.dropdown_open);

        let available = [
            DisplayResolution::new(1920, 1080),
            DisplayResolution::new(1280, 720),
        ];
        options.toggle_dropdown(&display);
        assert!(options.select_resolution(1, &available));
        assert!(!options.dropdown_open);
        assert_eq!(options.pending_resolution(), Some(available[1]));
        assert!(!options.select_resolution(9, &available));
    }

    #[test]
    fn dropdown_row_uses_the_authored_field_rect() {
        let field = (Vec2::new(450.0, 382.0), Vec2::new(574.0, 396.0));
        assert_eq!(dropdown_row(Vec2::new(500.0, 397.0), field, 3), Some(0));
        assert_eq!(dropdown_row(Vec2::new(500.0, 411.0), field, 3), Some(1));
        assert_eq!(dropdown_row(Vec2::new(500.0, 425.0), field, 3), Some(2));
        assert_eq!(dropdown_row(Vec2::new(500.0, 441.0), field, 3), None);
        assert_eq!(dropdown_row(Vec2::new(400.0, 400.0), field, 3), None);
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
