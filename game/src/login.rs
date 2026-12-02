//! Authored account/login sequence (F4/login).
//!
//! Two UI profiles are selectable through `MENU_UI_PROFILE`
//! (`docs/specs/binary-evidence.md`, W1):
//!
//! - `2015` (default, corpus match): `LoginInputPanel.nif` and
//!   `LoginServerList.nif`, plus the `Exit.nif` (`WorldSelectExitWin`) and
//!   `SpawnAppsButton.nif` (`SpawnAppsWin`) panels the 2015 client loads.
//!   The 2015 client neither ships nor loads `LogIn.nif`; the overlay canvas
//!   is the authored 1024x768 design size.
//! - `2008` (parked): the three account NIFs of the 2008 client, with
//!   `LogIn.nif` as the canvas layer.
//!
//! Panel placement is not authored in the files. The creation arguments are
//! child indices, not positions (W1-2015), so no per-window literals exist;
//! the offsets here remain marked `UiPlacementUnproven` fallbacks (U7).

use std::collections::BTreeSet;

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fiesta_links::{FallbackReason, ValueSource};

use crate::ui::{self, UiPanel, UiShape, UiShapeState};
use crate::{AppMode, MenuAction, MenuCommand};

/// The authored UI design canvas (the 2015 account framework scales a
/// 1024x768 layout; float constant `0x3F47EF9E` = 800/1024).
pub const CANVAS: (Vec2, Vec2) = (Vec2::ZERO, Vec2::new(1024.0, 768.0));

/// Which client UI generation the menu composition follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiProfile {
    V2008,
    V2015,
}

impl UiProfile {
    /// `MENU_UI_PROFILE=2008` selects the parked profile; default is 2015.
    pub fn current() -> Self {
        match std::env::var("MENU_UI_PROFILE").as_deref() {
            Ok("2008") => UiProfile::V2008,
            _ => UiProfile::V2015,
        }
    }

    /// The account-screen NIFs this client generation loads (W1 evidence).
    pub fn account_panels(self) -> &'static [&'static str] {
        match self {
            // The 2015 client references exactly these four account NIFs.
            UiProfile::V2015 => &[
                "account/LoginInputPanel.nif",
                "account/LoginServerList.nif",
                "account/Exit.nif",
                "account/SpawnAppsButton.nif",
            ],
            // The 2008 client loads three; `LogIn.nif` is its canvas layer.
            UiProfile::V2008 => &[
                "account/LogIn.nif",
                "account/LoginInputPanel.nif",
                "account/LoginServerList.nif",
            ],
        }
    }

    /// The input-panel placement for this profile. Never mix the profiles:
    /// the 2015 value is measured, the 2008 value is a parked fallback.
    pub fn input_offset(self) -> ValueSource<Vec2> {
        match self {
            UiProfile::V2015 => INPUT_OFFSET_2015,
            UiProfile::V2008 => INPUT_OFFSET_2008,
        }
    }
}

/// Measured from the 2015 client at 1024x768 (`docs/specs/F4-login.md` §3):
/// panel origin from the `ID`/`Password` field centres — client pixels
/// (775..931, 485..509) and (775..931, 564..588), NIF rects
/// 46..194 x 53..70 and 46..194 x 132..149, 79 px spacing = 1:1 scale.
pub const INPUT_OFFSET_2015: ValueSource<Vec2> = ValueSource::Measured {
    value: Vec2::new(731.5, 435.5),
    evidence: "2015 client screenshot 1024x768; field centres + NIF rects",
};
/// Profile 2008 placement is not measured; it stays the parked centered
/// approximation (U7) and is never mixed with the 2015 measurement.
pub const INPUT_OFFSET_2008: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(389.5, 244.5),
    reason: FallbackReason::UiPlacementUnproven,
};
pub const SERVER_OFFSET: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(166.5, 131.0),
    reason: FallbackReason::UiPlacementUnproven,
};
/// `WorldSelectExitWin` (`Exit.nif`): the single-button dialog of the
/// world-select screen. Its trigger is not extracted (W1-2015); the port
/// opens it with `Esc` on the server list.
pub const EXIT_OFFSET: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(420.0, 320.0),
    reason: FallbackReason::UiPlacementUnproven,
};
/// `SpawnAppsWin` (`SpawnAppsButton.nif`): the authored sign-up button.
/// `SpawnAppsNotice.nif` is not part of the COMPACT corpus, so `Register`
/// reports the offline message instead of opening the notice.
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
    pub exit_open: bool,
    pub spawn_apps_open: bool,
}

/// Panel indices inside `ui::UiPanels`, plus the derived canvas.
#[derive(Resource, Debug, Default)]
pub struct LoginUi {
    pub canvas_min: Vec2,
    pub canvas_max: Vec2,
    pub canvas: Option<usize>,
    pub input: Option<usize>,
    pub server: Option<usize>,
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
        exit_open: bool,
        spawn_apps_open: bool,
    ) -> Vec<usize> {
        let mut out = Vec::new();
        if let Some(index) = self.canvas {
            out.push(index);
        }
        match screen {
            LoginScreen::Account => {
                out.extend(self.input);
                // The 2015 client loads `SpawnAppsButton.nif`, but the
                // authored account screen does not show it (verified against
                // the running client). Shown only through the explicit hook.
                if spawn_apps_open {
                    out.extend(self.spawn_apps);
                }
            }
            LoginScreen::ServerList => out.extend(self.server),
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
    for message in messages.read() {
        if !message.state.is_pressed() {
            continue;
        }
        // The exit dialog is modal: `Esc` closes it, everything else waits.
        if state.exit_open {
            if matches!(message.logical_key, Key::Escape) {
                state.exit_open = false;
            }
            continue;
        }
        // World select: the authored `WorldSelectExitWin` is opened with
        // `Esc` (its client trigger is not extracted, W1-2015).
        if state.screen == LoginScreen::ServerList {
            if matches!(message.logical_key, Key::Escape) {
                state.exit_open = true;
            }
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
            "Login" | "Quit" | "Register" | "ForgotPW" | "Select" | "Cancel" => {
                Some(shape.action.clone())
            }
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
    for index in ui.active_panels(state.screen, state.exit_open, state.spawn_apps_open) {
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
        "Cancel" => state.exit_open = false,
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
    // Only the account set has configured login panels. Other menu sets
    // (charselect/charcreate) own their panels and must not be hidden.
    if ui.input.is_none() && ui.server.is_none() {
        return;
    }
    let active: BTreeSet<usize> = ui
        .active_panels(state.screen, state.exit_open, state.spawn_apps_open)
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

/// Headless hooks: `MENU_LOGIN_SCREEN=server` opens the server book,
/// `MENU_LOGIN_NAME` prefills the name field, `MENU_LOGIN_EXIT=1` opens the
/// authored exit dialog and `MENU_LOGIN_SPAWN_APPS=1` shows the loaded
/// `SpawnAppsWin` button (hidden by default: the running client does not
/// show it on the authored account screen).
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
    if std::env::var_os("MENU_LOGIN_EXIT").is_some() {
        state.exit_open = true;
    }
    if std::env::var_os("MENU_LOGIN_SPAWN_APPS").is_some() {
        state.spawn_apps_open = true;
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
    fn only_the_authored_exit_dialog_closes_on_cancel() {
        let mut state = LoginState::default();
        state.exit_open = true;
        handle_click("Cancel", &mut state);
        assert!(!state.exit_open);
        // `Option` is not part of either account composition.
        handle_click("Option", &mut state);
        assert_eq!(state.screen, LoginScreen::Account);
        assert!(state.message.is_empty());
    }

    #[test]
    fn placement_offsets_the_authored_panel() {
        // 2015 measured from the running client; 2008 parked fallback.
        assert_eq!(
            UiProfile::V2015.input_offset().value(),
            Vec2::new(731.5, 435.5)
        );
        assert_eq!(
            UiProfile::V2008.input_offset().value(),
            Vec2::new(389.5, 244.5)
        );
        assert_eq!(SERVER_OFFSET.value(), Vec2::new(166.5, 131.0));
    }

    #[test]
    fn profile_2015_loads_the_four_account_panels() {
        let files = UiProfile::V2015.account_panels();
        assert_eq!(
            files,
            &[
                "account/LoginInputPanel.nif",
                "account/LoginServerList.nif",
                "account/Exit.nif",
                "account/SpawnAppsButton.nif",
            ]
        );
        let roles: Vec<_> = files
            .iter()
            .map(|p| panel_role(std::path::Path::new(p)))
            .collect();
        assert_eq!(
            roles,
            vec![Some("input"), Some("server"), Some("exit"), Some("spawn_apps")]
        );
    }

    #[test]
    fn profile_2008_keeps_its_canvas_composition() {
        let files = UiProfile::V2008.account_panels();
        assert_eq!(
            files,
            &[
                "account/LogIn.nif",
                "account/LoginInputPanel.nif",
                "account/LoginServerList.nif",
            ]
        );
        assert_eq!(
            panel_role(std::path::Path::new(files[0])),
            Some("canvas")
        );
        assert!(files.iter().all(|p| !p.contains("Exit")));
    }

    #[test]
    fn exit_dialog_toggles_only_when_open() {
        let mut ui = LoginUi::default();
        ui.input = Some(0);
        ui.exit = Some(1);
        assert_eq!(
            ui.active_panels(LoginScreen::Account, false, false),
            vec![0]
        );
        assert_eq!(
            ui.active_panels(LoginScreen::Account, true, false),
            vec![0, 1]
        );
    }

    #[test]
    fn spawn_apps_is_loaded_but_gated() {
        let mut ui = LoginUi::default();
        ui.input = Some(0);
        ui.spawn_apps = Some(1);
        assert_eq!(
            ui.active_panels(LoginScreen::Account, false, false),
            vec![0]
        );
        assert_eq!(
            ui.active_panels(LoginScreen::Account, false, true),
            vec![0, 1]
        );
    }
}
