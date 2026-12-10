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
use fiesta_runtime::sfx::{MenuAmbienceRequest, MenuAmbienceScene, MenuAmbienceState};
use fiesta_runtime::{AccountReady, BgmRequest, SfxRequest};

use super::MenuRoot;
use super::charselect::CharSelect;
use super::layout;
use super::message::Messages;
use super::options::Options;
use super::panels::{Panels, ShapeState, is_hit_only_key, is_label_key};
use crate::window_shell::{DisplayResolution, DisplaySettings};

/// Which authored screen the account flow shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Account,
    ServerList,
    CharacterSelect,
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
    /// `SpawnAppsWin` is loaded but hidden on the authored screen; the hook
    /// `MENU_LOGIN_SPAWN_APPS=1` gates it.
    pub spawn_open: bool,
}

/// Text nodes of the screen (typed name, masked password, message line).
#[derive(Resource, Default)]
pub struct AccountText {
    pub nodes: [Option<Entity>; 3],
}

/// Blinking caret bar in the focused login field.
#[derive(Resource, Default)]
pub struct Caret {
    pub entity: Option<Entity>,
}

/// The original client shows a blinking caret. No authored cadence is in the
/// client resources, so the half-period is a marked fallback.
pub const CARET_BLINK_HALF_PERIOD: fiesta_links::ValueSource<f32> =
    fiesta_links::ValueSource::Fallback {
        value: 0.5,
        reason: fiesta_links::FallbackReason::NoAuthoredUnit,
    };

/// Caret top-left from the authored field rect and the measured text width.
pub fn caret_position(field: (Vec2, Vec2), text_width: f32) -> Vec2 {
    Vec2::new(field.0.x + text_width + 1.0, field.0.y + 2.0)
}

pub fn caret_height(field: (Vec2, Vec2)) -> f32 {
    (field.1.y - field.0.y - 4.0).max(1.0)
}

/// Blink state: one second on/off with the marked half-period.
pub fn caret_on(elapsed: f32, half_period: f32) -> bool {
    (elapsed / half_period.max(0.05)).rem_euclid(2.0) < 1.0
}

/// Creates the three text nodes with the measured client UI font and the
/// hidden caret bar.
pub fn spawn_text(
    commands: &mut Commands,
    text: &mut ResMut<AccountText>,
    caret: &mut ResMut<Caret>,
    library: &super::font::FontLibrary,
) {
    for index in 0..3 {
        let entity = commands
            .spawn((
                MenuRoot,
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
    let entity = commands
        .spawn((
            MenuRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(1.5),
                height: Val::Px(1.0),
                ..default()
            },
            BackgroundColor(Color::BLACK),
            Visibility::Hidden,
        ))
        .id();
    caret.entity = Some(entity);
}

/// Headless hooks: `MENU_LOGIN_NAME`, `MENU_LOGIN_FOCUS`,
/// `MENU_LOGIN_SCREEN`, `MENU_LOGIN_SPAWN_APPS`, `MENU_LOGIN_OPTIONS`,
/// `MENU_LOGIN_OPTIONS_DROPDOWN`, `MENU_LOGIN_OPTIONS_SELECT=WxH`,
/// `MENU_LOGIN_MESSAGE`, `MENU_FADE=0`, `MENU_FADE_SECONDS`,
/// `MENU_UI_SOUND_TEST=click`.
pub fn env_hooks(
    mut account: ResMut<Account>,
    mut done: Local<bool>,
    startup: Res<super::startup::Startup>,
    mut options: ResMut<Options>,
    mut display: ResMut<DisplaySettings>,
    mut messages: ResMut<Messages>,
    mut fade: ResMut<super::transition::TransitionFade>,
) {
    if *done || !startup.done {
        return;
    }
    *done = true;
    if let Ok(name) = std::env::var("MENU_LOGIN_NAME") {
        account.name = name;
    }
    if let Ok(focus) = std::env::var("MENU_LOGIN_FOCUS") {
        account.focus = Some(match focus.as_str() {
            "password" => Field::Password,
            _ => Field::Name,
        });
    }
    if std::env::var("MENU_LOGIN_SCREEN").as_deref() == Ok("server") {
        account.screen = Screen::ServerList;
    }
    if std::env::var("MENU_LOGIN_SCREEN").as_deref() == Ok("charselect") {
        account.screen = Screen::CharacterSelect;
    }
    if std::env::var_os("MENU_LOGIN_SPAWN_APPS").is_some() {
        account.spawn_open = true;
    }
    if std::env::var_os("MENU_LOGIN_OPTIONS").is_some() {
        options.open(&display);
    }
    if std::env::var_os("MENU_LOGIN_OPTIONS_DROPDOWN").is_some() {
        options.open(&display);
        options.toggle_dropdown(&display);
    }
    if let Ok(value) = std::env::var("MENU_LOGIN_OPTIONS_SELECT") {
        if let Some((width, height)) = value.split_once('x') {
            if let (Ok(width), Ok(height)) = (width.parse(), height.parse()) {
                let target = DisplayResolution::new(width, height);
                let available = display.available_resolutions();
                if let Some(index) = available
                    .iter()
                    .position(|resolution| *resolution == target)
                {
                    options.open(&display);
                    options.select_resolution(index, available);
                    if let Err(error) = options.apply(&mut display) {
                        eprintln!("menu: MENU_LOGIN_OPTIONS_SELECT: {error}");
                    }
                } else {
                    eprintln!("menu: MENU_LOGIN_OPTIONS_SELECT={value}: not in the monitor list");
                }
            }
        }
    }
    if let Ok(kind) = std::env::var("MENU_LOGIN_MESSAGE") {
        let text = std::env::var("MENU_LOGIN_MESSAGE_TEXT").unwrap_or_default();
        if !text.is_empty() {
            let input = std::env::var("MENU_LOGIN_MESSAGE_INPUT").ok();
            let mut request = match kind.as_str() {
                "confirm" => super::message::MessageRequest::confirm(text),
                "choice" => super::message::MessageRequest::choice(text),
                _ => super::message::MessageRequest::notice(text),
            };
            if let Some(input) = input {
                request = request.with_input(input);
            }
            messages.request(request);
        }
    }
    fade.apply_env();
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
    mut events: MessageWriter<LoginEvent>,
    startup: Res<super::startup::Startup>,
    options: Res<Options>,
    modal: Res<Messages>,
    fade: Res<super::transition::TransitionFade>,
) {
    if !startup.done || options.open || modal.is_modal() || fade.is_active() {
        return;
    }
    if account.screen == Screen::CharacterSelect {
        return;
    }
    for message in messages.read() {
        if !message.state.is_pressed() {
            continue;
        }
        // World select: Escape is the keyboard shortcut for the exit scroll.
        if account.screen == Screen::ServerList {
            if matches!(message.logical_key, Key::Escape) {
                events.write(LoginEvent::Quit);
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

/// What one click in the account composition means. Buttons win over the
/// authored field rectangles because `hit_action` ignores hit-only shapes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClickAction {
    Activate(String),
    Focus(Field),
    ClearFocus,
    None,
}

/// Resolves a click without touching the ECS, so the bug from UI-014 can be
/// reproduced in a unit test.
pub fn click_action(panels: &Panels, account: &Account, canvas: Vec2) -> ClickAction {
    let mut hit = None;
    for panel in visible(panels, account) {
        if let Some(shape) = panel.hit_action(canvas) {
            hit = Some(shape.key.clone());
        }
    }
    if let Some(key) = hit {
        return ClickAction::Activate(key);
    }
    if account.screen == Screen::Account {
        if let Some(panel) = panels.input.as_ref() {
            if let Some((min, max)) = panel.key_rect("ID") {
                if in_rect(canvas, min, max) {
                    return ClickAction::Focus(Field::Name);
                }
            }
            if let Some((min, max)) = panel.key_rect("Password") {
                if in_rect(canvas, min, max) {
                    return ClickAction::Focus(Field::Password);
                }
            }
            if panel.contains(canvas) {
                return ClickAction::ClearFocus;
            }
        }
    }
    ClickAction::None
}

/// Topmost actionable shape under the cursor, ignoring fields and labels.
pub fn hover_target(panels: &Panels, account: &Account, canvas: Vec2) -> Option<String> {
    let mut hit = None;
    for panel in visible(panels, account) {
        if let Some(shape) = panel.hit_action(canvas) {
            hit = Some(shape.key.clone());
        }
    }
    hit
}

/// Pointer hover, press and click against the authored hit regions.
#[allow(clippy::too_many_arguments)]
pub fn pointer(
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    panels: Res<Panels>,
    mut account: ResMut<Account>,
    mut events: MessageWriter<LoginEvent>,
    mut sfx: MessageWriter<SfxRequest>,
    startup: Res<super::startup::Startup>,
    mut options: ResMut<Options>,
    display: Res<DisplaySettings>,
    modal: Res<Messages>,
    fade: Res<super::transition::TransitionFade>,
) {
    if !startup.done || options.open || modal.is_modal() || fade.is_active() {
        account.hover = None;
        account.pressed = None;
        return;
    }
    if account.screen == Screen::CharacterSelect {
        account.hover = None;
        account.pressed = None;
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        account.hover = None;
        account.pressed = None;
        return;
    };
    let canvas = layout::window_to_canvas(window.size(), cursor);
    let hit = hover_target(&panels, &account, canvas);
    account.hover = hit.clone();
    account.pressed = if mouse.just_pressed(MouseButton::Left) {
        hit
    } else {
        None
    };

    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let action = click_action(&panels, &account, canvas);
    if action != ClickAction::None {
        sfx.write(SfxRequest::UiClick);
    }
    match action {
        ClickAction::Activate(key) => {
            if key == "Option" {
                options.open(&display);
            } else if let Some(event) = act(&key, &mut account) {
                events.write(event);
            }
        }
        ClickAction::Focus(field) => account.focus = Some(field),
        ClickAction::ClearFocus => account.focus = None,
        ClickAction::None => {}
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
            out.extend(panels.option.as_ref());
            out.extend(panels.exit.as_ref());
        }
        Screen::ServerList => {
            out.extend(panels.server.as_ref());
            out.extend(panels.option.as_ref());
            out.extend(panels.exit.as_ref());
        }
        Screen::CharacterSelect => {}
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
        "Cancel" => return Some(LoginEvent::Quit),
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
    let hovered = account.hover.as_deref() == Some(shape.key.as_str());
    let pressed = account.pressed.as_deref() == Some(shape.key.as_str());
    match shape.state {
        ShapeState::Base => !hovered && !pressed,
        ShapeState::Over => hovered && !pressed,
        ShapeState::Click => pressed,
    }
}

/// Applies the authored-variant visibility to every panel shape.
pub fn present(
    account: Res<Account>,
    panels: Res<Panels>,
    options: Res<Options>,
    modal: Res<Messages>,
    mut visibilities: Query<&mut Visibility>,
) {
    let message_open = modal.is_modal();
    let account_screen = account.screen == Screen::Account;
    let server_screen = account.screen == Screen::ServerList;

    let mut apply = |panel: Option<&super::panels::Panel>,
                     shown: bool,
                     visible_shape: &dyn Fn(&super::panels::Shape) -> bool| {
        let Some(panel) = panel else {
            return;
        };
        for shape in &panel.shapes {
            let on = shown
                && !is_hit_only_key(&shape.key)
                && !is_label_key(&shape.key)
                && visible_shape(shape);
            if let Ok(mut visibility) = visibilities.get_mut(shape.entity) {
                *visibility = if on {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    };

    apply(panels.input.as_ref(), account_screen, &|shape| {
        shape_visible(shape, &account)
    });
    apply(panels.server.as_ref(), server_screen, &|shape| {
        shape_visible(shape, &account)
    });
    let scrolls_shown = account_screen || server_screen;
    apply(panels.exit.as_ref(), scrolls_shown, &|shape| {
        shape_visible(shape, &account)
    });
    apply(
        panels.spawn.as_ref(),
        account.spawn_open && account_screen,
        &|shape| shape_visible(shape, &account),
    );
    apply(panels.option.as_ref(), scrolls_shown, &|shape| {
        shape_visible(shape, &account)
    });
    apply(
        panels.options.as_ref(),
        options.open && !message_open,
        &|shape| super::options::shape_visible(shape, &options),
    );
    apply(panels.message.as_ref(), message_open, &|shape| {
        super::message::shape_visible(shape, &modal)
    });
}

/// Keeps the typed text on the screen.
pub fn sync_text(
    mut commands: Commands,
    windows: Query<&Window, With<PrimaryWindow>>,
    account: Res<Account>,
    panels: Res<Panels>,
    text: Res<AccountText>,
    library: Res<super::font::FontLibrary>,
    time: Res<Time>,
    layouts: Query<&bevy::text::TextLayoutInfo>,
    caret: Res<Caret>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let size = window.size();
    let visible = account.screen == Screen::Account;
    let ui_color = library.ui_color();

    if let (Some(entity), Some(panel)) = (text.nodes[0], panels.input.as_ref()) {
        place(
            &mut commands,
            entity,
            &account.name,
            size,
            panel.key_rect("ID").map(|(min, _)| min),
            ui_color,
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
            ui_color,
            account.focus == Some(Field::Password),
            visible,
        );
    }
    if let (Some(entity), Some(panel)) = (text.nodes[2], panels.input.as_ref()) {
        let anchor = panel
            .key_rect("Register")
            .map(|(min, max)| Vec2::new(min.x, max.y + 4.0));
        place(
            &mut commands,
            entity,
            &account.message,
            size,
            anchor,
            ui_color,
            false,
            visible,
        );
    }

    let focused = match account.focus {
        Some(Field::Name) => Some((text.nodes[0], "ID")),
        Some(Field::Password) => Some((text.nodes[1], "Password")),
        None => None,
    };
    let blink_on = caret_on(time.elapsed_secs(), CARET_BLINK_HALF_PERIOD.value());
    if let (Some((Some(text_entity), key)), Some(caret_entity), Some(panel)) =
        (focused, caret.entity, panels.input.as_ref())
    {
        if let Some(field) = panel.key_rect(key) {
            let text_width = layouts
                .get(text_entity)
                .map(|layout| layout.size.x / layout.scale_factor.max(1.0e-4))
                .unwrap_or(0.0);
            let point = caret_position(field, text_width);
            let screen = layout::canvas_to_window(size, point);
            commands.entity(caret_entity).insert((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(screen.x),
                    top: Val::Px(screen.y),
                    width: Val::Px(1.5),
                    height: Val::Px(caret_height(field)),
                    ..default()
                },
                BackgroundColor(Color::BLACK),
                if visible && blink_on {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
            ));
        }
    } else if let Some(caret_entity) = caret.entity {
        commands.entity(caret_entity).insert(Visibility::Hidden);
    }
}

/// Places one text node at a canvas point. The focus colour is a UI state;
/// the non-focused colour is the authored `FontSet` RGB.
#[allow(clippy::too_many_arguments)]
fn place(
    commands: &mut Commands,
    entity: Entity,
    value: &str,
    window: Vec2,
    anchor: Option<Vec2>,
    base_color: Color,
    active: bool,
    visible: bool,
) {
    let Some(anchor) = anchor else {
        return;
    };
    let screen = layout::canvas_to_window(window, anchor);
    commands.entity(entity).insert((
        Text::new(value.to_owned()),
        TextColor(if active { Color::WHITE } else { base_color }),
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
    mut account: ResMut<Account>,
    mut exit: MessageWriter<AppExit>,
    mut bgm: MessageWriter<BgmRequest>,
    mut ambience: MessageWriter<MenuAmbienceRequest>,
) {
    for event in events.read() {
        match event {
            LoginEvent::Join => {
                account.screen = Screen::CharacterSelect;
                account.message.clear();
                println!("menu: character select requested");
            }
            LoginEvent::Quit => {
                ambience.write(MenuAmbienceRequest::Stop);
                bgm.write(BgmRequest::Stop);
                exit.write(AppExit::Success);
            }
        }
    }
}

/// Keeps the menu ambient bed on the visible screen. The service itself
/// rejects requests before `AccountReady`.
pub fn sync_ambience(
    ambience: Res<MenuAmbienceState>,
    account: Res<Account>,
    charselect: Res<CharSelect>,
    mut requests: MessageWriter<MenuAmbienceRequest>,
    mut current: Local<Option<MenuAmbienceScene>>,
) {
    if !ambience.enabled || !ambience.ready {
        return;
    }
    let target = match account.screen {
        Screen::Account => Some(MenuAmbienceScene::Login),
        Screen::CharacterSelect if charselect.ready => Some(MenuAmbienceScene::CharSelect),
        // The charselect build runs in the same chained update; keep the
        // current bed until the scene exists.
        Screen::CharacterSelect => return,
        _ => None,
    };
    if *current == target {
        return;
    }
    *current = target;
    match target {
        Some(scene) => requests.write(MenuAmbienceRequest::Scene(scene)),
        None => requests.write(MenuAmbienceRequest::Stop),
    };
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
        assert_eq!(act("Cancel", &mut account), Some(LoginEvent::Quit));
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

    fn click_shape(key: &str, name: &str, min: Vec2, max: Vec2, order: usize) -> Shape {
        click_state_shape(key, name, ShapeState::Base, min, max, order)
    }

    fn click_state_shape(
        key: &str,
        name: &str,
        state: ShapeState,
        min: Vec2,
        max: Vec2,
        order: usize,
    ) -> Shape {
        Shape {
            key: key.to_owned(),
            name: name.to_owned(),
            state,
            min,
            max,
            entity: Entity::PLACEHOLDER,
            order,
        }
    }

    fn input_panel() -> super::super::panels::Panel {
        super::super::panels::Panel {
            min: Vec2::new(100.0, 100.0),
            max: Vec2::new(400.0, 300.0),
            shapes: vec![
                click_shape(
                    "Frame",
                    "Frame",
                    Vec2::new(100.0, 100.0),
                    Vec2::new(400.0, 300.0),
                    0,
                ),
                click_shape(
                    "Login",
                    "Login",
                    Vec2::new(150.0, 110.0),
                    Vec2::new(250.0, 140.0),
                    1,
                ),
                click_state_shape(
                    "Login",
                    "LoginOver",
                    ShapeState::Over,
                    Vec2::new(150.0, 110.0),
                    Vec2::new(250.0, 140.0),
                    1,
                ),
                click_shape(
                    "ID",
                    "ID",
                    Vec2::new(120.0, 120.0),
                    Vec2::new(260.0, 150.0),
                    2,
                ),
                click_shape(
                    "Password",
                    "Password",
                    Vec2::new(120.0, 170.0),
                    Vec2::new(260.0, 200.0),
                    3,
                ),
            ],
            ..default()
        }
    }

    #[test]
    fn clicks_focus_fields_and_buttons_win_over_fields() {
        let panels = Panels {
            input: Some(input_panel()),
            ..default()
        };
        let account = Account::default();
        assert_eq!(
            click_action(&panels, &account, Vec2::new(140.0, 130.0)),
            ClickAction::Focus(Field::Name)
        );
        assert_eq!(
            click_action(&panels, &account, Vec2::new(140.0, 180.0)),
            ClickAction::Focus(Field::Password)
        );
        assert_eq!(
            click_action(&panels, &account, Vec2::new(300.0, 260.0)),
            ClickAction::ClearFocus
        );
        assert_eq!(
            click_action(&panels, &account, Vec2::new(900.0, 900.0)),
            ClickAction::None
        );
        // `Login` is geometrically under the taller `ID` rect. The field is
        // not an action, so the button still wins the click.
        assert_eq!(
            click_action(&panels, &account, Vec2::new(170.0, 125.0)),
            ClickAction::Activate("Login".to_owned())
        );
        assert_eq!(
            hover_target(&panels, &account, Vec2::new(140.0, 130.0)),
            None
        );
        assert_eq!(
            hover_target(&panels, &account, Vec2::new(300.0, 260.0)),
            None
        );
        assert_eq!(
            hover_target(&panels, &account, Vec2::new(170.0, 125.0)),
            Some("Login".to_owned())
        );
    }

    #[test]
    fn generic_button_states_are_exclusive() {
        let mut account = Account::default();
        let base = shape("Login", "Login", ShapeState::Base);
        let over = shape("Login", "LoginOver", ShapeState::Over);
        let click = shape("Login", "LoginClick", ShapeState::Click);
        assert!(shape_visible(&base, &account));
        account.hover = Some("Login".to_owned());
        assert!(!shape_visible(&base, &account));
        assert!(shape_visible(&over, &account));
        assert!(!shape_visible(&click, &account));
        account.pressed = Some("Login".to_owned());
        assert!(!shape_visible(&over, &account));
        assert!(shape_visible(&click, &account));
    }

    #[test]
    fn option_button_is_a_typed_click_action() {
        let mut option = super::super::panels::Panel {
            min: Vec2::new(900.0, 0.0),
            max: Vec2::new(1024.0, 80.0),
            ..default()
        };
        option.shapes = vec![
            click_shape(
                "Option",
                "OptionNor",
                Vec2::new(916.0, 0.0),
                Vec2::new(1024.0, 75.0),
                1,
            ),
            click_state_shape(
                "Option",
                "OptionOver",
                ShapeState::Over,
                Vec2::new(916.0, 0.0),
                Vec2::new(1024.0, 75.0),
                2,
            ),
            click_state_shape(
                "Option",
                "OptionClick",
                ShapeState::Click,
                Vec2::new(916.0, 0.0),
                Vec2::new(1024.0, 75.0),
                3,
            ),
        ];
        let panels = Panels {
            option: Some(option),
            ..default()
        };
        let account = Account::default();
        assert_eq!(
            click_action(&panels, &account, Vec2::new(950.0, 30.0)),
            ClickAction::Activate("Option".to_owned())
        );
    }

    #[test]
    fn caret_blinks_on_the_authored_field_bounds() {
        let field = (Vec2::new(775.0, 485.0), Vec2::new(931.0, 509.0));
        assert_eq!(caret_position(field, 30.0), Vec2::new(806.0, 487.0));
        assert_eq!(caret_height(field), 20.0);
        assert!(caret_on(0.0, 0.5));
        assert!(!caret_on(0.6, 0.5));
        assert!(caret_on(1.1, 0.5));
        assert!(!caret_on(1.6, 0.5));
        match CARET_BLINK_HALF_PERIOD {
            fiesta_links::ValueSource::Fallback { value, reason } => {
                assert!((value - 0.5).abs() < 1.0e-6);
                assert_eq!(reason, fiesta_links::FallbackReason::NoAuthoredUnit);
            }
            _ => panic!("caret cadence must be a marked fallback"),
        }
    }
}
