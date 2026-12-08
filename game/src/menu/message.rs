//! Typed system prompts on the authored `Common/MessageWin.nif` panel.
//!
//! One window serves notices, confirmations and choices. Requests queue in
//! order and a modal active prompt blocks the account and options input.

use std::collections::VecDeque;

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fiesta_runtime::{SfxRequest, WindowState};

use super::layout;
use super::panels::{Panels, Shape, ShapeState};

/// What the prompt is for. The authored panel is the same for all three.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageKind {
    Notice,
    Confirm,
    Choice,
}

/// Typed result buttons. The labels are the only strings this module owns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageButton {
    Ok,
    Cancel,
    Yes,
    No,
}

impl MessageButton {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Cancel => "Cancel",
            Self::Yes => "Yes",
            Self::No => "No",
        }
    }

    pub const fn is_cancel(self) -> bool {
        matches!(self, Self::Cancel | Self::No)
    }
}

/// Where a request came from. Script, future server packets and local hooks
/// share the same queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageSource {
    Script,
    /// Reserved for future server message packets.
    #[allow(dead_code)]
    Server,
    Local,
}

/// One typed prompt request. The text is supplied by the caller; no prompt
/// string lives in the window implementation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageRequest {
    pub text: String,
    pub kind: MessageKind,
    pub buttons: Vec<MessageButton>,
    pub input: Option<String>,
    pub source: MessageSource,
}

impl MessageRequest {
    pub fn notice(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: MessageKind::Notice,
            buttons: vec![MessageButton::Ok],
            input: None,
            source: MessageSource::Local,
        }
    }

    pub fn confirm(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: MessageKind::Confirm,
            buttons: vec![MessageButton::Yes, MessageButton::No],
            input: None,
            source: MessageSource::Local,
        }
    }

    pub fn choice(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: MessageKind::Choice,
            buttons: vec![MessageButton::Yes, MessageButton::No, MessageButton::Cancel],
            input: None,
            source: MessageSource::Local,
        }
    }

    pub fn with_input(mut self, value: impl Into<String>) -> Self {
        self.input = Some(value.into());
        self
    }

    pub fn with_source(mut self, source: MessageSource) -> Self {
        self.source = source;
        self
    }
}

/// The typed result a caller receives when a prompt closes.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct MessageOutcome {
    pub request_id: u64,
    pub button: MessageButton,
    pub input: Option<String>,
    pub source: MessageSource,
}

#[derive(Clone, Debug)]
struct Queued {
    id: u64,
    request: MessageRequest,
}

#[derive(Clone, Debug)]
struct Active {
    id: u64,
    request: MessageRequest,
    input: String,
}

/// The prompt queue and the one visible prompt.
#[derive(Resource, Default)]
pub struct Messages {
    queue: VecDeque<Queued>,
    current: Option<Active>,
    next_id: u64,
    pub hover: Option<String>,
    pub pressed: Option<String>,
}

impl Messages {
    /// Queues one request and shows it immediately when nothing is visible.
    pub fn request(&mut self, request: MessageRequest) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.queue.push_back(Queued { id, request });
        self.advance();
        id
    }

    pub fn current(&self) -> Option<&MessageRequest> {
        self.current.as_ref().map(|active| &active.request)
    }

    /// A visible prompt owns keyboard and pointer input until it closes.
    pub fn is_modal(&self) -> bool {
        self.current.is_some()
    }

    pub fn current_input(&self) -> Option<&str> {
        self.current
            .as_ref()
            .filter(|active| active.request.input.is_some())
            .map(|active| active.input.as_str())
    }

    #[allow(dead_code)]
    pub fn queue_len(&self) -> usize {
        self.queue.len()
    }

    /// Closes the visible prompt with a typed button and advances the queue.
    pub fn resolve(&mut self, button: MessageButton) -> Option<MessageOutcome> {
        let Active { id, request, input } = self.current.take()?;
        let outcome = MessageOutcome {
            request_id: id,
            button,
            input: request.input.as_ref().map(|_| input),
            source: request.source,
        };
        self.advance();
        Some(outcome)
    }

    pub fn default_button(&self) -> Option<MessageButton> {
        self.current()?.buttons.first().copied()
    }

    pub fn cancel_button(&self) -> Option<MessageButton> {
        let request = self.current()?;
        request
            .buttons
            .iter()
            .copied()
            .find(|button| button.is_cancel())
            .or_else(|| (request.kind == MessageKind::Notice).then(|| request.buttons[0]))
    }

    pub fn button_for_key(&self, key: &str) -> Option<MessageButton> {
        let request = self.current()?;
        let slot = button_slot(key)?;
        let index = button_slots(request.buttons.len())
            .iter()
            .position(|active| *active == slot)?;
        request.buttons.get(index).copied()
    }

    pub fn push_input(&mut self, text: &str) {
        let Some(active) = self.current.as_mut() else {
            return;
        };
        if active.request.input.is_none() {
            return;
        }
        for ch in text.chars().filter(|ch| !ch.is_control()) {
            if active.input.chars().count() < 32 {
                active.input.push(ch);
            }
        }
    }

    pub fn pop_input(&mut self) {
        if let Some(active) = self.current.as_mut() {
            if active.request.input.is_some() {
                active.input.pop();
            }
        }
    }

    fn advance(&mut self) {
        if self.current.is_some() {
            return;
        }
        let Some(queued) = self.queue.pop_front() else {
            return;
        };
        let input = queued.request.input.clone().unwrap_or_default();
        self.current = Some(Active {
            id: queued.id,
            request: queued.request,
            input,
        });
    }
}

/// `BtnNor01`/`BtnOver01`/`BtnClick01` -> slot 1.
pub fn button_slot(key: &str) -> Option<u8> {
    key.strip_prefix("Btn")?.parse().ok()
}

/// Which authored button slots a request uses. The slot table is inferred
/// from the measured 60 px button rectangles; the original multi-button
/// arrangement is not observable offline, so it stays a marked layout
/// fallback.
pub fn button_slots(count: usize) -> &'static [u8] {
    match count {
        0 | 1 => &[1],
        2 => &[2, 3],
        3 => &[5, 1, 3],
        4 => &[5, 2, 3, 4],
        _ => &[5, 2, 1, 3, 4],
    }
}

/// Authored state variants for the active request.
pub fn shape_visible(shape: &Shape, messages: &Messages) -> bool {
    let Some(request) = messages.current() else {
        return false;
    };
    if shape.key == "LotInput" {
        return request.input.is_some();
    }
    let Some(slot) = button_slot(&shape.key) else {
        return true;
    };
    if !button_slots(request.buttons.len()).contains(&slot) {
        return false;
    }
    let hovered = messages.hover.as_deref() == Some(shape.key.as_str());
    let pressed = messages.pressed.as_deref() == Some(shape.key.as_str());
    match shape.state {
        ShapeState::Base => !hovered && !pressed,
        ShapeState::Over => hovered && !pressed,
        ShapeState::Click => pressed,
    }
}

/// Text nodes of the prompt: body, optional input, five button labels.
#[derive(Resource, Default)]
pub struct MessageText {
    pub body: Option<Entity>,
    pub input: Option<Entity>,
    pub buttons: [Option<Entity>; 5],
}

pub fn spawn_text(commands: &mut Commands, text: &mut ResMut<MessageText>) {
    let body = commands
        .spawn((
            super::MenuRoot,
            Text::new(String::new()),
            TextFont {
                font_size: bevy::text::FontSize::Px(16.0),
                ..default()
            },
            TextColor(Color::srgb(0.95, 0.92, 0.80)),
            TextLayout::default(),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
        ))
        .id();
    text.body = Some(body);
    let input = commands
        .spawn((
            super::MenuRoot,
            Text::new(String::new()),
            TextFont {
                font_size: bevy::text::FontSize::Px(14.0),
                ..default()
            },
            TextColor(Color::WHITE),
            TextLayout::default(),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
        ))
        .id();
    text.input = Some(input);
    for slot in 0..5 {
        let entity = commands
            .spawn((
                super::MenuRoot,
                Text::new(String::new()),
                TextFont {
                    font_size: bevy::text::FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.92, 0.80)),
                TextLayout::justify(Justify::Center),
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
            ))
            .id();
        text.buttons[slot] = Some(entity);
    }
}

/// Drains `cScriptMsg` strings into the typed queue. The resource only exists
/// once the script bridge runs; the menu build skips this system without it.
pub fn drain_script(mut state: Option<ResMut<WindowState>>, mut messages: ResMut<Messages>) {
    let Some(state) = state.as_mut() else {
        return;
    };
    if state.messages.is_empty() {
        return;
    }
    let texts = std::mem::take(&mut state.messages);
    for text in texts {
        messages.request(MessageRequest::notice(text).with_source(MessageSource::Script));
    }
}

/// Enter takes the default button, Escape the cancel button where allowed,
/// and the optional input edits with the normal character/backspace keys.
pub fn keyboard(
    mut keys: MessageReader<KeyboardInput>,
    mut messages: ResMut<Messages>,
    mut outcomes: MessageWriter<MessageOutcome>,
) {
    if messages.current().is_none() {
        return;
    }
    let has_input = messages
        .current()
        .is_some_and(|request| request.input.is_some());
    let default = messages.default_button();
    let cancel = messages.cancel_button();
    for message in keys.read() {
        if !message.state.is_pressed() {
            continue;
        }
        match &message.logical_key {
            Key::Escape => {
                if let Some(button) = cancel {
                    if let Some(outcome) = messages.resolve(button) {
                        outcomes.write(outcome);
                    }
                }
            }
            Key::Enter => {
                if let Some(button) = default {
                    if let Some(outcome) = messages.resolve(button) {
                        outcomes.write(outcome);
                    }
                }
            }
            Key::Backspace if has_input => messages.pop_input(),
            Key::Character(value) if has_input => messages.push_input(value),
            _ => {}
        }
    }
}

/// Hover and click on the five authored button slots. A click never reaches
/// the account or options panels below.
pub fn pointer(
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    panels: Res<Panels>,
    mut messages: ResMut<Messages>,
    mut outcomes: MessageWriter<MessageOutcome>,
    mut sfx: MessageWriter<SfxRequest>,
) {
    if messages.current().is_none() {
        messages.hover = None;
        messages.pressed = None;
        return;
    }
    let Some(panel) = panels.message.as_ref() else {
        return;
    };
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        messages.hover = None;
        messages.pressed = None;
        return;
    };
    let canvas = layout::window_to_canvas(window.size(), cursor);
    let hit = panel.hit_action(canvas).map(|shape| shape.key.clone());
    messages.hover = hit.clone();
    messages.pressed = if mouse.just_pressed(MouseButton::Left) {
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
    let Some(button) = messages.button_for_key(&key) else {
        return;
    };
    sfx.write(SfxRequest::UiClick);
    if let Some(outcome) = messages.resolve(button) {
        outcomes.write(outcome);
    }
}

/// Places the body, optional input and active button labels.
pub fn sync_text(
    mut commands: Commands,
    windows: Query<&Window, With<PrimaryWindow>>,
    messages: Res<Messages>,
    panels: Res<Panels>,
    text: Res<MessageText>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let size = window.size();
    let Some(panel) = panels.message.as_ref() else {
        return;
    };
    let Some(request) = messages.current() else {
        for entity in text
            .body
            .into_iter()
            .chain(text.input)
            .chain(text.buttons.iter().flatten().copied())
        {
            hide(&mut commands, entity);
        }
        return;
    };

    if let Some(entity) = text.body {
        let anchor = Vec2::new(panel.min.x + 10.0, panel.min.y + 8.0);
        let width = (panel.max.x - panel.min.x - 20.0).max(1.0);
        place(
            &mut commands,
            entity,
            &request.text,
            size,
            anchor,
            width,
            Color::srgb(0.95, 0.92, 0.80),
            true,
            Justify::Left,
        );
    }

    if let Some(entity) = text.input {
        let visible = request.input.is_some();
        let rect = panel.key_rect("LotInput");
        let anchor = rect.map(|(min, _)| Vec2::new(min.x + 4.0, min.y));
        let width = rect.map(|(min, max)| (max.x - min.x - 8.0).max(1.0));
        if let (Some(anchor), Some(width)) = (anchor, width) {
            let value = if visible {
                messages.current_input().unwrap_or_default().to_owned()
            } else {
                String::new()
            };
            place(
                &mut commands,
                entity,
                &value,
                size,
                anchor,
                width,
                Color::WHITE,
                visible,
                Justify::Left,
            );
        } else {
            hide(&mut commands, entity);
        }
    }

    let slots = button_slots(request.buttons.len());
    for (index, slot) in slots.iter().copied().enumerate() {
        let Some(entity) = text.buttons.get(index).copied().flatten() else {
            continue;
        };
        let key = format!("Btn{slot:02}");
        let Some((min, max)) = panel.key_rect(&key) else {
            hide(&mut commands, entity);
            continue;
        };
        let Some(button) = request.buttons.get(index).copied() else {
            hide(&mut commands, entity);
            continue;
        };
        place(
            &mut commands,
            entity,
            button.label(),
            size,
            Vec2::new(min.x, min.y + 1.0),
            (max.x - min.x).max(1.0),
            Color::srgb(0.95, 0.92, 0.80),
            true,
            Justify::Center,
        );
    }
    for entity in text.buttons.iter().skip(slots.len()).flatten().copied() {
        hide(&mut commands, entity);
    }
}

#[allow(clippy::too_many_arguments)]
fn place(
    commands: &mut Commands,
    entity: Entity,
    value: &str,
    window: Vec2,
    anchor: Vec2,
    width: f32,
    color: Color,
    visible: bool,
    justify: Justify,
) {
    let screen = layout::canvas_to_window(window, anchor);
    let node = Node {
        position_type: PositionType::Absolute,
        left: Val::Px(screen.x),
        top: Val::Px(screen.y),
        width: Val::Px(width),
        ..default()
    };
    commands.entity(entity).insert((
        Text::new(value.to_owned()),
        TextColor(color),
        TextLayout::justify(justify),
        node,
        if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
    ));
}

fn hide(commands: &mut Commands, entity: Entity) {
    commands
        .entity(entity)
        .insert((Text::new(String::new()), Visibility::Hidden));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_queue_in_order_and_advance() {
        let mut messages = Messages::default();
        assert!(!messages.is_modal());
        messages.request(MessageRequest::notice("first"));
        messages.request(MessageRequest::notice("second"));
        assert!(messages.is_modal());
        assert_eq!(
            messages.current().map(|request| request.text.as_str()),
            Some("first")
        );
        assert_eq!(messages.queue_len(), 1);
        let outcome = messages.resolve(MessageButton::Ok).expect("result");
        assert_eq!(outcome.button, MessageButton::Ok);
        assert_eq!(
            messages.current().map(|request| request.text.as_str()),
            Some("second")
        );
        let second = messages.resolve(MessageButton::Ok).expect("result");
        assert_ne!(outcome.request_id, second.request_id);
        assert!(messages.current().is_none());
    }

    #[test]
    fn confirm_buttons_map_to_the_authored_slots() {
        let mut messages = Messages::default();
        messages.request(MessageRequest::confirm("continue?"));
        assert_eq!(messages.button_for_key("Btn02"), Some(MessageButton::Yes));
        assert_eq!(messages.button_for_key("Btn03"), Some(MessageButton::No));
        assert_eq!(messages.button_for_key("Btn01"), None);
        assert_eq!(messages.default_button(), Some(MessageButton::Yes));
    }

    #[test]
    fn notice_escape_uses_ok_and_confirm_escape_uses_no() {
        let mut messages = Messages::default();
        messages.request(MessageRequest::notice("notice"));
        assert_eq!(messages.cancel_button(), Some(MessageButton::Ok));
        messages.resolve(MessageButton::Ok);
        messages.request(MessageRequest::confirm("confirm"));
        assert_eq!(messages.cancel_button(), Some(MessageButton::No));
    }

    #[test]
    fn optional_input_is_edited_and_returned() {
        let mut messages = Messages::default();
        messages.request(MessageRequest::choice("name?").with_input(""));
        messages.push_input("Freddy");
        messages.pop_input();
        assert_eq!(messages.current_input(), Some("Fredd"));
        let outcome = messages.resolve(MessageButton::Yes).expect("result");
        assert_eq!(outcome.input.as_deref(), Some("Fredd"));
    }

    #[test]
    fn inactive_slots_are_hidden() {
        let mut messages = Messages::default();
        let shape = |key: &str, state: ShapeState| Shape {
            key: key.into(),
            name: key.into(),
            state,
            min: Vec2::ZERO,
            max: Vec2::splat(10.0),
            entity: Entity::PLACEHOLDER,
            order: 0,
        };
        assert!(!shape_visible(&shape("Btn01", ShapeState::Base), &messages));
        messages.request(MessageRequest::confirm("confirm"));
        assert!(!shape_visible(&shape("Btn01", ShapeState::Base), &messages));
        assert!(shape_visible(&shape("Btn02", ShapeState::Base), &messages));
        assert!(shape_visible(&shape("Btn03", ShapeState::Base), &messages));
        messages.hover = Some("Btn02".into());
        assert!(!shape_visible(&shape("Btn02", ShapeState::Base), &messages));
        assert!(shape_visible(&shape("Btn02", ShapeState::Over), &messages));
    }

    #[test]
    fn script_messages_reach_the_same_queue() {
        let mut messages = Messages::default();
        let mut state = WindowState::default();
        state.messages.push("one".to_owned());
        state.messages.push("two".to_owned());
        for text in std::mem::take(&mut state.messages) {
            messages.request(MessageRequest::notice(text).with_source(MessageSource::Script));
        }
        assert_eq!(
            messages.current().map(|request| request.text.as_str()),
            Some("one")
        );
        assert_eq!(messages.queue_len(), 1);
        assert_eq!(
            messages.current().map(|request| request.source),
            Some(MessageSource::Script)
        );
    }

    #[test]
    fn drain_script_system_takes_window_messages() {
        use bevy::ecs::system::RunSystemOnce;

        let mut world = World::new();
        world.insert_resource(Messages::default());
        world.insert_resource(WindowState {
            messages: vec!["from script".to_owned()],
            ..default()
        });
        world.run_system_once(drain_script).expect("drain runs");
        let messages = world.resource::<Messages>();
        assert_eq!(
            messages.current().map(|request| request.text.as_str()),
            Some("from script")
        );
        assert_eq!(
            messages.current().map(|request| request.source),
            Some(MessageSource::Script)
        );
        assert!(world.resource::<WindowState>().messages.is_empty());
    }
}
