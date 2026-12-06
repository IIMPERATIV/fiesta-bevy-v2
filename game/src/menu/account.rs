//! Account screen state, input and typed text.
//!
//! The flow follows the authored panels: name/password on
//! `LoginInputPanel`, the server book on `LoginServerList`, the world-select
//! exit dialog (`WorldSelectExitWin`) and the gated sign-up button
//! (`SpawnAppsWin`). This build is menu-only: `Select` asks for the local
//! game, which later slices will start.

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fiesta_runtime::{AccountReady, BgmRequest, SfxRequest};

use super::layout;
use super::panels::{is_hit_only_key, Panels, ShapeState};
use super::MenuRoot;

/// Which authored screen the account flow shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Account,
    ServerList,
}

/// The two typed fields of the input panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Password,
}

/// The account flow's request to the app.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub enum LoginEvent {
    /// The authored `Select` (Join) action.
    Join,
    /// The authored `Quit` action.
    Quit,
}

/// Everything the account screens keep between frames.
#[derive(Resource, Default)]
pub struct Account {
    pub name: String,
    pub password: String,
    pub focus: Option<Field>,
    pub screen: Screen,
    pub hover: Option<String>,
    pub pressed: Option<String>,
    pub row: Option<usize>,
    pub message: String,
    pub exit_open: bool,
    /// `SpawnAppsWin` is loaded but hidden on the authored screen; the hook
    /// `MENU_LOGIN_SPAWN_APPS=1` gates it.
    pub spawn_open: bool,
}

/// Text nodes of the screen (typed name, masked password, message line).
#[derive(Resource, Default)]
pub struct AccountText {
    pub nodes: [Option<Entity>; 3],
}

/// Creates the three text nodes.
pub fn spawn_text(commands: &mut Commands, text: &mut ResMut<AccountText>) {
    for (index, size) in [(0usize, 16.0), (1, 16.0), (2, 14.0)] {
        let entity = commands
            .spawn((
                MenuRoot,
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

/// Headless hooks: `MENU_LOGIN_NAME`, `MENU_LOGIN_SCREEN`, `MENU_LOGIN_EXIT`,
/// `MENU_LOGIN_SPAWN_APPS`, `MENU_UI_SOUND_TEST=click`.
pub fn env_hooks(
    mut account: ResMut<Account>,
    mut done: Local<bool>,
    startup: Res<super::startup::Startup>,
) {
    if *done || !startup.done {
        return;
    }
    *done = true;
    if let Ok(name) = std::env::var("MENU_LOGIN_NAME") {
        account.name = name;
    }
    if std::env::var("MENU_LOGIN_SCREEN").as_deref() == Ok("server") {
        account.screen = Screen::ServerList;
    }
    if std::env::var_os("MENU_LOGIN_EXIT").is_some() {
        account.exit_open = true;
    }
    if std::env::var_os("MENU_LOGIN_SPAWN_APPS").is_some() {
        account.spawn_open = true;
    }
}

/// Deterministic verification hook: one authored click after `AccountReady`.
pub fn sound_test_hook(
    mut ready: MessageReader<AccountReady>,
    mut sfx: MessageWriter<SfxRequest>,
    mut done: Local<bool>,
) {
    if *done || ready.read().next().is_none() {
        return;
    }
    *done = true;
    if std::env::var("MENU_UI_SOUND_TEST").as_deref() == Ok("click") {
        sfx.write(SfxRequest::UiClick);
    }
}

/// Typed input for the account screen.
pub fn keyboard(
    mut messages: MessageReader<KeyboardInput>,
    mut account: ResMut<Account>,
    startup: Res<super::startup::Startup>,
) {
    if !startup.done {
        return;
    }
    for message in messages.read() {
        if !message.state.is_pressed() {
            continue;
        }
        // The exit dialog is modal.
        if account.exit_open {
            if matches!(message.logical_key, Key::Escape) {
                account.exit_open = false;
            }
            continue;
        }
        // World select: the authored `WorldSelectExitWin` opens with `Esc`.
        if account.screen == Screen::ServerList {
            if matches!(message.logical_key, Key::Escape) {
                account.exit_open = true;
            }
            continue;
        }
        match &message.logical_key {
            Key::Tab => {
                account.focus = Some(match account.focus {
                    Some(Field::Name) | None => Field::Password,
                    Some(Field::Password) => Field::Name,
                });
            }
            Key::Escape => account.focus = None,
            Key::Enter => {
                if account.name.trim().is_empty() {
                    account.message = "Enter a character name.".to_owned();
                } else {
                    account.screen = Screen::ServerList;
                    account.message.clear();
                }
            }
            Key::Backspace => match account.focus {
                Some(Field::Name) => {
                    account.name.pop();
                }
                Some(Field::Password) => {
                    account.password.pop();
                }
                None => {}
            },
            Key::Character(value) => {
                for ch in value.chars().filter(|ch| !ch.is_control()) {
                    match account.focus {
                        Some(Field::Name) if account.name.chars().count() < 16 => {
                            account.name.push(ch);
                        }
                        Some(Field::Password) if account.password.chars().count() < 16 => {
                            account.password.push(ch);
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

/// Pointer hover, press and click against the authored hit regions.
pub fn pointer(
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    panels: Res<Panels>,
    mut account: ResMut<Account>,
    mut events: MessageWriter<LoginEvent>,
    mut sfx: MessageWriter<SfxRequest>,
    startup: Res<super::startup::Startup>,
) {
    if !startup.done {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        account.hover = None;
        return;
    };
    let canvas = layout::window_to_canvas(window.size(), cursor);

    let mut hit = None;
    for panel in visible(&panels, &account) {
        if let Some(shape) = panel.hit(canvas) {
            hit = Some(shape.key.clone());
        }
    }
    account.hover = hit.clone();
    account.pressed = if mouse.just_pressed(MouseButton::Left) {
        hit.clone()
    } else {
        None
    };

    if mouse.just_pressed(MouseButton::Left) {
        let clicked_input = account.screen == Screen::Account
            && panels.input.as_ref().is_some_and(|panel| {
                panel
                    .key_rect("ID")
                    .is_some_and(|(min, max)| in_rect(canvas, min, max))
                    || panel
                        .key_rect("Password")
                        .is_some_and(|(min, max)| in_rect(canvas, min, max))
            });
        if hit.is_some() || clicked_input {
            sfx.write(SfxRequest::UiClick);
        }
    }

    if mouse.just_pressed(MouseButton::Left) {
        if let Some(action) = hit {
            if let Some(event) = act(&action, &mut account) {
                events.write(event);
            }
        } else if account.screen == Screen::Account {
            if let Some(panel) = panels.input.as_ref() {
                if let Some((min, max)) = panel.key_rect("ID") {
                    if in_rect(canvas, min, max) {
                        account.focus = Some(Field::Name);
                    }
                }
                if let Some((min, max)) = panel.key_rect("Password") {
                    if in_rect(canvas, min, max) {
                        account.focus = Some(Field::Password);
                    }
                }
            }
        }
    }
}

/// The authored screens that are on right now.
pub fn visible<'a>(panels: &'a Panels, account: &Account) -> Vec<&'a super::panels::Panel> {
    let mut out = Vec::new();
    match account.screen {
        Screen::Account => {
            out.extend(panels.input.as_ref());
            if account.spawn_open {
                out.extend(panels.spawn.as_ref());
            }
        }
        Screen::ServerList => out.extend(panels.server.as_ref()),
    }
    if account.exit_open {
        out.extend(panels.exit.as_ref());
    }
    out
}

/// One authored action key under the cursor.
fn act(action: &str, account: &mut Account) -> Option<LoginEvent> {
    if let Some(row) = row_of(action) {
        account.row = Some(row);
        account.message = format!("Server row {row} selected.");
        return None;
    }
    match action {
        "Login" => {
            if account.name.trim().is_empty() {
                account.message = "Enter a character name.".to_owned();
            } else {
                account.screen = Screen::ServerList;
                account.message.clear();
                account.focus = None;
            }
        }
        "Quit" => return Some(LoginEvent::Quit),
        "Register" => {
            account.message = "Registration needs the original portal (offline).".to_owned()
        }
        "ForgotPW" => {
            account.message = "Password recovery needs the original portal (offline).".to_owned()
        }
        "Select" => return Some(LoginEvent::Join),
        "Cancel" => account.exit_open = false,
        _ => {}
    }
    None
}

/// `ServerName_03` -> 3.
fn row_of(key: &str) -> Option<usize> {
    key.strip_prefix("ServerName_")?.parse().ok()
}

fn in_rect(point: Vec2, min: Vec2, max: Vec2) -> bool {
    point.x >= min.x && point.x <= max.x && point.y >= min.y && point.y <= max.y
}

/// Authored variant visibility for one shape.
pub fn shape_visible(shape: &super::panels::Shape, account: &Account) -> bool {
    if let Some(row) = row_of(&shape.key) {
        let hovered = account.hover.as_deref().and_then(row_of) == Some(row);
        let selected = account.row == Some(row);
        return match shape.state {
            ShapeState::Base => !hovered && !selected,
            ShapeState::Over => hovered,
            ShapeState::Click => selected && !hovered,
        };
    }
    // Population icons: the authored `Normal` variant is the default; the
    // others are server-side states we cannot observe offline.
    if shape.name.starts_with("ServerCon") {
        return shape.name.contains("Normal");
    }
    match shape.state {
        ShapeState::Base => true,
        ShapeState::Over => account.hover.as_deref() == Some(shape.key.as_str()),
        ShapeState::Click => account.pressed.as_deref() == Some(shape.key.as_str()),
    }
}

/// Applies the authored-variant visibility to every panel shape.
pub fn present(
    account: Res<Account>,
    panels: Res<Panels>,
    mut visibilities: Query<&mut Visibility>,
) {
    for (index, panel) in [
        panels.input.as_ref(),
        panels.server.as_ref(),
        panels.exit.as_ref(),
        panels.spawn.as_ref(),
    ]
    .into_iter()
    .enumerate()
    {
        let Some(panel) = panel else { continue };
        let shown = match index {
            0 => account.screen == Screen::Account,
            1 => account.screen == Screen::ServerList,
            2 => account.exit_open,
            _ => account.spawn_open && account.screen == Screen::Account,
        };
        for shape in &panel.shapes {
            let on = shown && shape_visible(shape, &account) && !is_hit_only_key(&shape.key);
            if let Ok(mut visibility) = visibilities.get_mut(shape.entity) {
                *visibility = if on {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}

/// Keeps the typed text on the screen.
pub fn sync_text(
    mut commands: Commands,
    windows: Query<&Window, With<PrimaryWindow>>,
    account: Res<Account>,
    panels: Res<Panels>,
    text: Res<AccountText>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let size = window.size();
    let visible = account.screen == Screen::Account;

    if let (Some(entity), Some(panel)) = (text.nodes[0], panels.input.as_ref()) {
        place(
            &mut commands,
            entity,
            &account.name,
            size,
            panel.key_rect("ID").map(|(min, _)| min),
            account.focus == Some(Field::Name),
            visible,
        );
    }
    if let (Some(entity), Some(panel)) = (text.nodes[1], panels.input.as_ref()) {
        let masked = "*".repeat(account.password.chars().count());
        place(
            &mut commands,
            entity,
            &masked,
            size,
            panel.key_rect("Password").map(|(min, _)| min),
            account.focus == Some(Field::Password),
            visible,
        );
    }
    if let (Some(entity), Some(panel)) = (text.nodes[2], panels.input.as_ref()) {
        let anchor = panel
            .key_rect("Register")
            .map(|(min, max)| Vec2::new(min.x, max.y + 4.0));
        place(&mut commands, entity, &account.message, size, anchor, false, visible);
    }
}

/// Places one text node at a canvas point.
#[allow(clippy::too_many_arguments)]
fn place(
    commands: &mut Commands,
    entity: Entity,
    value: &str,
    window: Vec2,
    anchor: Option<Vec2>,
    active: bool,
    visible: bool,
) {
    let Some(anchor) = anchor else {
        return;
    };
    let screen = layout::canvas_to_window(window, anchor);
    commands.entity(entity).insert((
        Text::new(value.to_owned()),
        TextColor(if active {
            Color::srgb(1.0, 1.0, 0.85)
        } else {
            Color::srgb(0.95, 0.92, 0.80)
        }),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(screen.x),
            top: Val::Px(screen.y),
            ..default()
        },
        if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
    ));
}

/// Applies the account events to the app.
pub fn flow(
    mut events: MessageReader<LoginEvent>,
    mut exit: MessageWriter<AppExit>,
    mut bgm: MessageWriter<BgmRequest>,
) {
    for event in events.read() {
        match event {
            LoginEvent::Join => {
                println!("menu: join requested (gameplay is not ported in this build yet)");
            }
            LoginEvent::Quit => {
                bgm.write(BgmRequest::Stop);
                exit.write(AppExit::Success);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::panels::Shape;

    fn shape(key: &str, name: &str, state: ShapeState) -> Shape {
        Shape {
            key: key.to_owned(),
            name: name.to_owned(),
            state,
            min: Vec2::ZERO,
            max: Vec2::splat(10.0),
            entity: Entity::PLACEHOLDER,
            order: 0,
        }
    }

    #[test]
    fn login_requires_a_name_and_opens_the_book() {
        let mut account = Account::default();
        assert_eq!(act("Login", &mut account), None);
        assert_eq!(account.screen, Screen::Account);
        assert!(account.message.contains("name"));

        account.name = "Freddy".to_owned();
        assert_eq!(act("Login", &mut account), None);
        assert_eq!(account.screen, Screen::ServerList);
        assert!(account.message.is_empty());
    }

    #[test]
    fn join_and_quit_are_the_only_app_events() {
        let mut account = Account::default();
        assert_eq!(act("Select", &mut account), Some(LoginEvent::Join));
        assert_eq!(act("Quit", &mut account), Some(LoginEvent::Quit));
        assert_eq!(act("Register", &mut account), None);
    }

    #[test]
    fn server_rows_select_and_drive_their_variants() {
        let mut account = Account::default();
        assert_eq!(act("ServerName_03", &mut account), None);
        assert_eq!(account.row, Some(3));

        let base = shape("ServerName_03", "ServerNameNor_03", ShapeState::Base);
        let over = shape("ServerName_03", "ServerNameOver_03", ShapeState::Over);
        let click = shape("ServerName_03", "ServerNameClick_03", ShapeState::Click);
        account.hover = Some("ServerName_03".to_owned());
        assert!(!shape_visible(&base, &account));
        assert!(shape_visible(&over, &account));
        assert!(!shape_visible(&click, &account));
        account.hover = None;
        assert!(shape_visible(&click, &account));
    }

    #[test]
    fn population_icons_show_only_the_authored_default() {
        let account = Account::default();
        let normal = shape("ServerCon_01", "ServerConNormal_01", ShapeState::Base);
        let closed = shape("ServerConClosed_01", "ServerConClosed_01", ShapeState::Base);
        assert!(shape_visible(&normal, &account));
        assert!(!shape_visible(&closed, &account));
    }
}
