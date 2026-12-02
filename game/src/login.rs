//! Authored account/login sequence (F4/login).
//!
//! The 2015 client's login is a 3D `LoginBackground.nif` plus the authored
//! `resmenu/account` UI: `LogIn.nif` (the full 1024x768 canvas),
//! `LoginInputPanel.nif` (name/password and the four buttons),
//! `LoginServerList.nif` (the server book) and the small Option/Exit buttons.
//!
//! Panel placement is not authored in the files (the original client places
//! the windows in C++), so every offset here is a marked `UiPlacementUnproven`
//! fallback (`docs/specs/F2.md`, U7). Everything else comes from the assets.

use std::collections::BTreeSet;

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fiesta_links::{FallbackReason, ValueSource};

use crate::ui::{self, UiPanel, UiShape, UiShapeState};
use crate::{AppMode, MenuAction, MenuCommand};

/// Window offsets in canvas units, all `UiPlacementUnproven` (U7).
pub const INPUT_OFFSET: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(389.5, 244.5),
    reason: FallbackReason::UiPlacementUnproven,
};
pub const SERVER_OFFSET: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(166.5, 131.0),
    reason: FallbackReason::UiPlacementUnproven,
};
pub const OPTION_OFFSET: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(900.0, 700.0),
    reason: FallbackReason::UiPlacementUnproven,
};
pub const OPTION_SET_OFFSET: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(853.0, 500.0),
    reason: FallbackReason::UiPlacementUnproven,
};
pub const EXIT_OFFSET: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(420.0, 320.0),
    reason: FallbackReason::UiPlacementUnproven,
};
pub const SPAWN_APPS_OFFSET: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(16.0, 730.0),
    reason: FallbackReason::UiPlacementUnproven,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoginScreen {
    #[default]
    Account,
    ServerList,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginField {
    Name,
    Password,
}

#[derive(Resource, Debug, Default)]
pub struct LoginState {
    pub screen: LoginScreen,
    pub name: String,
    pub password: String,
    pub focus: Option<LoginField>,
    pub hover: Option<String>,
    pub pressed: Option<String>,
    pub selected_server: Option<usize>,
    pub message: String,
    pub options_open: bool,
    pub exit_open: bool,
}

/// Panel indices inside `ui::UiPanels`, plus the derived canvas.
#[derive(Resource, Debug, Default)]
pub struct LoginUi {
    pub canvas_min: Vec2,
    pub canvas_max: Vec2,
    pub canvas: Option<usize>,
    pub input: Option<usize>,
    pub server: Option<usize>,
    pub option: Option<usize>,
    pub option_set: Option<usize>,
    pub exit: Option<usize>,
    pub spawn_apps: Option<usize>,
    pub name_text: Option<Entity>,
    pub password_text: Option<Entity>,
    pub message_text: Option<Entity>,
}

impl LoginUi {
    pub fn active_panels(
        &self,
        screen: LoginScreen,
        options_open: bool,
        exit_open: bool,
    ) -> Vec<usize> {
        let mut out = Vec::new();
        if let Some(index) = self.canvas {
            out.push(index);
        }
        match screen {
            LoginScreen::Account => out.extend(self.input),
            LoginScreen::ServerList => out.extend(self.server),
        }
        out.extend(self.option);
        out.extend(self.spawn_apps);
        if screen == LoginScreen::Account && options_open {
            out.extend(self.option_set);
        }
        if exit_open {
            out.extend(self.exit);
        }
        out
    }
}

/// True when this authored shape is an alternative state that must start
/// hidden: the hover/click variants of a button, the non-`Normal` population
/// icons and the `Over_`/`Click_` server-row names.
pub fn alternative_state_hidden(shape: &UiShape) -> bool {
    match shape.state {
        UiShapeState::Over | UiShapeState::Click => true,
        UiShapeState::Static => {
            (shape.name.starts_with("ServerCon") && !shape.name.contains("Normal"))
                || shape.name.contains("Over_")
                || shape.name.contains("Click_")
        }
        UiShapeState::Normal => false,
    }
}

/// Finds the panel whose file name matches; the file decides the role.
pub fn panel_role(path: &std::path::Path) -> Option<&'static str> {
    let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();
    Some(match name.as_str() {
        "login.nif" => "canvas",
        "logininputpanel.nif" => "input",
        "loginserverlist.nif" => "server",
        "option.nif" => "option",
        "optionset.nif" => "option_set",
        "exit.nif" => "exit",
        "spawnappsbutton.nif" => "spawn_apps",
        _ => return None,
    })
}

fn spawn_text(
    commands: &mut Commands,
    text: &str,
    color: Color,
    size: f32,
) -> Entity {
    commands
        .spawn((
            crate::ui::UiOverlay,
            Text::new(text),
            TextFont {
                font_size: bevy::text::FontSize::Px(size),
                ..default()
            },
            TextColor(color),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
        ))
        .id()
}

/// Creates the typed-text nodes. The authoring has no text geometry for the
/// fields; the client draws them over `ID` / `Password`.
pub fn spawn_texts(commands: &mut Commands, ui: &mut LoginUi) {
    ui.name_text = Some(spawn_text(commands, "", Color::srgb(0.95, 0.92, 0.80), 15.0));
    ui.password_text = Some(spawn_text(commands, "", Color::srgb(0.95, 0.92, 0.80), 15.0));
    ui.message_text = Some(spawn_text(commands, "", Color::srgb(0.95, 0.75, 0.45), 13.0));
}

fn field_rect(panel: &UiPanel, action: &str) -> Option<(Vec2, Vec2)> {
    panel
        .shapes
        .iter()
        .find(|shape| shape.action.eq_ignore_ascii_case(action))
        .map(|shape| (shape.min, shape.max))
}

/// Maps canvas coordinates to window pixels (both axes, +Y down).
pub fn canvas_to_window(
    canvas_min: Vec2,
    canvas_max: Vec2,
    window: Vec2,
    point: Vec2,
) -> Vec2 {
    let center = (canvas_min + canvas_max) * 0.5;
    Vec2::new(
        window.x * 0.5 + (point.x - center.x),
        window.y * 0.5 + (point.y - center.y),
    )
}

/// Inverse of [`canvas_to_window`].
pub fn window_to_canvas(
    canvas_min: Vec2,
    canvas_max: Vec2,
    window: Vec2,
    point: Vec2,
) -> Vec2 {
    let center = (canvas_min + canvas_max) * 0.5;
    Vec2::new(
        point.x - window.x * 0.5 + center.x,
        point.y - window.y * 0.5 + center.y,
    )
}

pub fn sync_text(
    mut commands: Commands,
    window: Query<&Window, With<PrimaryWindow>>,
    state: Res<LoginState>,
    ui: Option<Res<LoginUi>>,
    panels: Res<ui::UiPanels>,
) {
    let Some(ui) = ui else {
        return;
    };
    let Ok(window) = window.single() else {
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    let Some(input) = ui.input.and_then(|index| panels.panels.get(index)) else {
        return;
    };

    let mut place = |text_entity: Option<Entity>, field: &str, value: String, active: bool| {
        let Some(entity) = text_entity else {
            return;
        };
        let Some((min, max)) = field_rect(input, field) else {
            return;
        };
        let screen = canvas_to_window(ui.canvas_min, ui.canvas_max, size, min);
        let width = (max.x - min.x).max(10.0);
        commands.entity(entity).insert((
            Text::new(value),
            TextColor(if active {
                Color::srgb(1.0, 1.0, 0.85)
            } else {
                Color::srgb(0.95, 0.92, 0.80)
            }),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(screen.x + 2.0),
                top: Val::Px(screen.y - 1.0),
                width: Val::Px(width),
                ..default()
            },
        ));
    };

    let masked: String = "*".repeat(state.password.chars().count());
    place(
        ui.name_text,
        "ID",
        state.name.clone(),
        state.focus == Some(LoginField::Name),
    );
    place(
        ui.password_text,
        "Password",
        masked,
        state.focus == Some(LoginField::Password),
    );

    let visible = state.screen == LoginScreen::Account;
    for entity in [ui.name_text, ui.password_text] {
        if let Some(entity) = entity {
            commands
                .entity(entity)
                .insert(if visible {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
        }
    }

    if let Some(entity) = ui.message_text {
        let screen = canvas_to_window(
            ui.canvas_min,
            ui.canvas_max,
            size,
            Vec2::new(input.min.x + 20.0, input.max.y + 12.0),
        );
        commands.entity(entity).insert((
            Text::new(state.message.clone()),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(screen.x),
                top: Val::Px(screen.y),
                ..default()
            },
        ));
    }
}

/// Keyboard input for the two text fields.
pub fn keyboard(
    mut messages: MessageReader<KeyboardInput>,
    mut state: ResMut<LoginState>,
) {
    if state.screen != LoginScreen::Account {
        for _ in messages.read() {}
        return;
    }
    for message in messages.read() {
        if !message.state.is_pressed() {
            continue;
        }
        match &message.logical_key {
            Key::Tab => {
                state.focus = Some(match state.focus {
                    Some(LoginField::Name) | None => LoginField::Password,
                    Some(LoginField::Password) => LoginField::Name,
                });
            }
            Key::Enter => {
                if state.name.trim().is_empty() {
                    state.message = "Enter a character name.".to_owned();
                } else {
                    state.screen = LoginScreen::ServerList;
                    state.message.clear();
                }
            }
            Key::Escape => {
                state.focus = None;
            }
            Key::Backspace => match state.focus {
                Some(LoginField::Name) => {
                    state.name.pop();
                }
                Some(LoginField::Password) => {
                    state.password.pop();
                }
                None => {}
            },
            Key::Character(value) => {
                let text = value.to_string();
                for ch in text.chars().filter(|ch| !ch.is_control()) {
                    match state.focus {
                        Some(LoginField::Name) if state.name.chars().count() < 16 => {
                            state.name.push(ch);
                        }
                        Some(LoginField::Password) if state.password.chars().count() < 16 => {
                            state.password.push(ch);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

/// One actionable shape under the cursor.
fn hit_action(panel: &UiPanel, point: Vec2) -> Option<String> {
    let mut best: Option<(&UiShape, String)> = None;
    for shape in &panel.shapes {
        if point.x < shape.min.x
            || point.x > shape.max.x
            || point.y < shape.min.y
            || point.y > shape.max.y
        {
            continue;
        }
        let action = match shape.action.as_str() {
            "Login" | "Quit" | "Register" | "ForgotPW" | "Select" | "Option"
            | "Cancel" | "Apply" | "Cls" => Some(shape.action.clone()),
            name if name.starts_with("ServerNameNor_") => Some(name.to_owned()),
            _ => None,
        };
        if let Some(action) = action {
            if best.as_ref().is_none_or(|(current, _)| {
                shape.child_order >= current.child_order
            }) {
                best = Some((shape, action));
            }
        }
    }
    best.map(|(_, action)| action)
}

/// Hover and click handling. Row names map to `ServerNameNor_NN`; the index is
/// parsed from the authored suffix.
pub fn pointer(
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    panels: Res<ui::UiPanels>,
    ui: Option<Res<LoginUi>>,
    mut state: ResMut<LoginState>,
    mut commands: MessageWriter<MenuCommand>,
) {
    let Some(ui) = ui else {
        return;
    };
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        state.hover = None;
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    let canvas = window_to_canvas(ui.canvas_min, ui.canvas_max, size, cursor);

    let mut hit = None;
    for index in ui.active_panels(state.screen, state.options_open, state.exit_open) {
        if let Some(panel) = panels.panels.get(index) {
            if let Some(action) = hit_action(panel, canvas) {
                hit = Some(action);
            }
        }
    }
    state.hover = hit.clone();
    state.pressed = if mouse.just_pressed(MouseButton::Left) {
        hit.clone()
    } else {
        None
    };

    if mouse.just_pressed(MouseButton::Left) {
        if let Some(action) = hit {
            if let Some(command) = handle_click(&action, &mut state) {
                commands.write(MenuCommand(command));
            }
        } else if let Some(input) = ui.input.and_then(|index| panels.panels.get(index)) {
            if let Some((min, max)) = field_rect(input, "ID") {
                if canvas.x >= min.x && canvas.x <= max.x && canvas.y >= min.y
                    && canvas.y <= max.y
                {
                    state.focus = Some(LoginField::Name);
                }
            }
            if let Some((min, max)) = field_rect(input, "Password") {
                if canvas.x >= min.x && canvas.x <= max.x && canvas.y >= min.y
                    && canvas.y <= max.y
                {
                    state.focus = Some(LoginField::Password);
                }
            }
        }
    }
}

fn handle_click(action: &str, state: &mut LoginState) -> Option<MenuAction> {
    if let Some(rest) = action.strip_prefix("ServerNameNor_") {
        if let Ok(row) = rest.parse::<usize>() {
            state.selected_server = Some(row);
            state.message = format!("Server row {row} selected.");
        }
        return None;
    }
    match action {
        "Login" => {
            if state.name.trim().is_empty() {
                state.message = "Enter a character name.".to_owned();
            } else {
                state.screen = LoginScreen::ServerList;
                state.message.clear();
                state.focus = None;
            }
        }
        "Quit" => std::process::exit(0),
        "Register" => {
            state.message = "Registration needs the original portal (offline).".to_owned()
        }
        "ForgotPW" => {
            state.message = "Password recovery needs the original portal (offline).".to_owned()
        }
        "Select" => {
            // Offline: the authored server rows all lead to the local game.
            if state.selected_server.is_none() {
                state.selected_server = Some(0);
            }
            return Some(MenuAction::Start);
        }
        "Option" => state.options_open = !state.options_open,
        "Cancel" | "Cls" => {
            state.options_open = false;
            state.exit_open = false;
        }
        "Apply" => {
            state.options_open = false;
            state.message = "Options are not ported yet.".to_owned();
        }
        _ => {}
    }
    None
}

/// Applies the authored-variant visibility for the current screen.
pub fn presentation(
    state: Res<LoginState>,
    ui: Option<Res<LoginUi>>,
    panels: Res<ui::UiPanels>,
    mut visibilities: Query<&mut Visibility>,
) {
    let Some(ui) = ui else {
        return;
    };
    // Only the account set has a configured login UI. Other menu sets
    // (charselect/charcreate) own their panels and must not be hidden.
    if ui.canvas.is_none() {
        return;
    }
    let active: BTreeSet<usize> = ui
        .active_panels(state.screen, state.options_open, state.exit_open)
        .into_iter()
        .collect();
    for (index, panel) in panels.panels.iter().enumerate() {
        let panel_visible = active.contains(&index);
        for shape in &panel.shapes {
            let mut visible = panel_visible && shape_visible(shape, &state);
            if !panel_visible {
                visible = false;
            }
            if let Ok(mut visibility) = visibilities.get_mut(shape.entity) {
                *visibility = if visible {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}

/// `ServerNameNor_03` -> `(3, "Nor")`.
fn row_variant(name: &str) -> Option<(usize, &'static str)> {
    let rest = name.strip_prefix("ServerName")?;
    let (variant, number) = if let Some(n) = rest.strip_prefix("Nor_") {
        ("Nor", n)
    } else if let Some(n) = rest.strip_prefix("Over_") {
        ("Over", n)
    } else if let Some(n) = rest.strip_prefix("Click_") {
        ("Click", n)
    } else {
        return None;
    };
    Some((number.parse().ok()?, variant))
}

fn shape_visible(shape: &UiShape, state: &LoginState) -> bool {
    if let Some((row, variant)) = row_variant(&shape.name) {
        let hovered = state
            .hover
            .as_deref()
            .and_then(row_variant)
            .is_some_and(|(hover_row, _)| hover_row == row);
        let selected = state.selected_server == Some(row);
        return match variant {
            "Nor" => !hovered && !selected,
            "Over" => hovered,
            "Click" => selected && !hovered,
            _ => false,
        };
    }
    // Population icons: `ServerConNormal` wins; the other states stay hidden.
    if shape.name.starts_with("ServerCon") {
        return shape.name.contains("Normal");
    }
    match shape.state {
        UiShapeState::Over => state
            .hover
            .as_ref()
            .is_some_and(|hit| hit == &shape.action),
        UiShapeState::Click => state
            .pressed
            .as_ref()
            .is_some_and(|hit| hit == &shape.action),
        UiShapeState::Static | UiShapeState::Normal => true,
    }
}

/// Headless hooks: `MENU_LOGIN_SCREEN=server` opens the server book and
/// `MENU_LOGIN_NAME` prefills the name field.
pub fn env_hooks(mut state: ResMut<LoginState>, mut done: Local<bool>) {
    if *done {
        return;
    }
    *done = true;
    if let Ok(name) = std::env::var("MENU_LOGIN_NAME") {
        state.name = name;
    }
    if std::env::var("MENU_LOGIN_SCREEN").as_deref() == Ok("server") {
        state.screen = LoginScreen::ServerList;
    }
    if std::env::var_os("MENU_LOGIN_OPTIONS").is_some() {
        state.options_open = true;
    }
}

/// Registers the login systems on the menu.
pub fn register(app: &mut App) {
    app.init_resource::<LoginState>()
        .init_resource::<LoginUi>()
        .add_systems(
            Update,
            (
                env_hooks,
                keyboard,
                pointer,
                sync_text,
                presentation,
            )
                .chain()
                .run_if(in_state(AppMode::Menu)),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvas_and_window_mappings_are_inverse() {
        let min = Vec2::new(0.0, 0.0);
        let max = Vec2::new(1024.0, 768.0);
        let window = Vec2::new(1280.0, 720.0);
        let point = Vec2::new(512.0, 384.0);
        let screen = canvas_to_window(min, max, window, point);
        assert_eq!(screen, Vec2::new(640.0, 360.0));
        let back = window_to_canvas(min, max, window, screen);
        assert!((back - point).length() < 1e-4);
    }

    #[test]
    fn login_requires_a_name_and_opens_the_server_book() {
        let mut state = LoginState::default();
        assert_eq!(handle_click("Login", &mut state), None);
        assert_eq!(state.screen, LoginScreen::Account);
        assert!(state.message.contains("name"));

        state.name = "Freddy".to_owned();
        assert_eq!(handle_click("Login", &mut state), None);
        assert_eq!(state.screen, LoginScreen::ServerList);
        assert!(state.message.is_empty());
    }

    #[test]
    fn join_starts_the_local_game_and_marks_a_row() {
        let mut state = LoginState::default();
        assert_eq!(
            handle_click("ServerNameNor_03", &mut state),
            None
        );
        assert_eq!(state.selected_server, Some(3));
        assert_eq!(
            handle_click("Select", &mut state),
            Some(MenuAction::Start)
        );
    }

    #[test]
    fn option_opens_and_cancel_closes() {
        let mut state = LoginState::default();
        handle_click("Option", &mut state);
        assert!(state.options_open);
        handle_click("Cancel", &mut state);
        assert!(!state.options_open);
    }

    #[test]
    fn placement_offsets_the_authored_panel() {
        let offset = INPUT_OFFSET.value();
        assert_eq!(offset, Vec2::new(389.5, 244.5));
        assert_eq!(SERVER_OFFSET.value(), Vec2::new(166.5, 131.0));
    }
}
