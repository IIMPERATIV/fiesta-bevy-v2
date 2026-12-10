//! Character select composition and slot state (UI-005).
//!
//! The screen is a multi-file composition: `selectBack.nif` is the 3D scene,
//! `SelectCam_4_3.nif` / `SelectCam_16_9.nif` own the authored camera,
//! `SelectPanel.nif` is the UI panel, `CharacterGlowall.nif` the slot glow and
//! `fairy.nif` the ambient fairy. The runtime composes them through the shared
//! scene pipeline; `game/` never reads NIF blocks.

use std::path::{Path, PathBuf};

use bevy::camera::visibility::RenderLayers;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fiesta_nif::Nif;
use fiesta_runtime::map_animation::MapAnimations;
use fiesta_runtime::material::MapMaterial;
use fiesta_runtime::outline::OutlineMaterial;
use fiesta_runtime::SfxRequest;

use super::account::{Account, Screen};
use super::assets::{MenuAssetId, MenuAssetMap};
use super::font::FontLibrary;
use super::layout;
use super::panels::{self, Panel, ShapeState};
use super::scene::{self, Background};
use super::{ClientRoots, MenuRoot};

/// The authored select screen has four avatar slots.
pub const SLOT_COUNT: usize = 4;

/// Authored action keys and their labels, in NIF order.
pub const BUTTONS: [(&str, &str); 4] = [
    ("PrePage", "Previous"),
    ("DelChar", "Delete"),
    ("CreatChar", "Create"),
    ("Start", "Enter"),
];

/// `Delete` and `Enter` exist only with a character selected.
fn requires_selection(key: &str) -> bool {
    matches!(key, "DelChar" | "Start")
}

/// Keys that belong to another panel mode and stay hidden here: the Ok/Cancel
/// confirm set. The page widgets stay visible; their plate is authored art.
fn is_other_mode_key(key: &str) -> bool {
    matches!(key.trim_end_matches('_'), "Ok" | "Cancel")
}

/// Whether an authored key is shown in the current screen state. An empty or
/// unselected list keeps `Previous` and `Create`; a selected character adds
/// `Delete` and `Enter`.
fn button_enabled(key: &str, has_selection: bool) -> bool {
    !is_other_mode_key(key) && (!requires_selection(key) || has_selection)
}
/// Dedicated render layer for the character-select 3D composition. The account
/// backdrop stays on layer 0 and must not leak through this camera.
const CHAR_SELECT_LAYER: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterSex {
    Male,
    Female,
}

/// One stored character. The UI consumes this; the store belongs to the game
/// layer, not to the NIF composition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharacterSlot {
    pub name: String,
    pub class: String,
    pub level: u16,
    pub sex: CharacterSex,
}

#[derive(Resource)]
pub struct CharacterStore {
    pub slots: Vec<Option<CharacterSlot>>,
    pub selected: Option<usize>,
}

impl Default for CharacterStore {
    fn default() -> Self {
        Self {
            slots: vec![None; SLOT_COUNT],
            selected: None,
        }
    }
}

impl CharacterStore {
    /// Headless seed: `MENU_CHARACTERS="Aria:Fighter:12:f,Borin:Archer:9:m"`.
    /// The store itself is in-memory for UI-005; persistence is a game slice.
    pub fn from_env() -> Self {
        let mut store = Self::default();
        let Ok(value) = std::env::var("MENU_CHARACTERS") else {
            return store;
        };
        for (index, entry) in value
            .split(',')
            .filter(|entry| !entry.trim().is_empty())
            .take(SLOT_COUNT)
            .enumerate()
        {
            let mut parts = entry.split(':');
            let name = parts.next().unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            let class = parts.next().unwrap_or("Fighter").trim().to_owned();
            let level = parts
                .next()
                .and_then(|value| value.trim().parse::<u16>().ok())
                .unwrap_or(1);
            let sex = match parts.next().unwrap_or("f").trim().to_ascii_lowercase().as_str() {
                "m" | "male" => CharacterSex::Male,
                _ => CharacterSex::Female,
            };
            store.slots[index] = Some(CharacterSlot {
                name: name.to_owned(),
                class,
                level,
                sex,
            });
        }
        store.selected = store.slots.iter().position(Option::is_some);
        store
    }

    pub fn selected_slot(&self) -> Option<&CharacterSlot> {
        self.selected
            .and_then(|index| self.slots.get(index))
            .and_then(Option::as_ref)
    }

    pub fn select(&mut self, index: usize) {
        if index < self.slots.len() {
            self.selected = Some(index);
        }
    }

    pub fn select_next(&mut self, delta: isize) {
        let current = self.selected.unwrap_or(0) as isize;
        let next = (current + delta).rem_euclid(SLOT_COUNT as isize) as usize;
        self.selected = Some(next);
    }

    pub fn remove_selected(&mut self) -> Option<CharacterSlot> {
        let index = self.selected?;
        let slot = self.slots.get_mut(index)?.take();
        self.selected = self
            .slots
            .iter()
            .position(Option::is_some)
            .or(Some(index));
        slot
    }
}

/// One character-select interaction result.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub enum CharSelectEvent {
    Enter(String),
    Delete(String),
}

#[derive(Resource, Default)]
pub struct CharSelect {
    /// Re-entry guard; set at the start of the build.
    pub built: bool,
    /// Post-build marker; set after every asset and UI node is spawned.
    pub ready: bool,
    pub panel: Option<Panel>,
    pub background: Option<Background>,
    /// SelectCam, glow and fairy render through the select camera but do not
    /// own it.
    pub attached: Vec<Background>,
    pub hover: Option<String>,
    pub pressed: Option<String>,
    pub rows: [Option<Entity>; SLOT_COUNT],
    pub row_rects: [(Vec2, Vec2); SLOT_COUNT],
    pub status: Option<Entity>,
    /// Authored action key and its label entity (`PrePage` -> "Previous").
    pub buttons: Vec<(String, Entity)>,
}

#[derive(Component)]
pub struct CharSelectUi;

/// Builds the screen once the account flow enters `Screen::CharacterSelect`.
#[allow(clippy::too_many_arguments)]
pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut outline_materials: ResMut<Assets<OutlineMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut animations: ResMut<MapAnimations>,
    mut std_materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<MenuAssetMap>,
    roots: Res<ClientRoots>,
    windows: Query<&Window, With<PrimaryWindow>>,
    store: Res<CharacterStore>,
    mut charselect: ResMut<CharSelect>,
    mut account: ResMut<Account>,
    library: Res<FontLibrary>,
) {
    if account.screen != Screen::CharacterSelect || charselect.built {
        return;
    }
    charselect.built = true;
    let Ok(window) = windows.single() else {
        account.screen = Screen::ServerList;
        account.message = "Character select needs a window.".to_owned();
        return;
    };
    let roots_vec = roots.0.clone();
    let aspect = window.width() / window.height().max(1.0);
    let camera_id = if aspect > 4.0 / 3.0 + 0.001 {
        MenuAssetId::CharSelectCamera169
    } else {
        MenuAssetId::CharSelectCamera43
    };
    let ids = [
        (MenuAssetId::CharSelectBackground, "selectBack"),
        (camera_id, "SelectCam"),
        (MenuAssetId::CharSelectPanel, "SelectPanel"),
        (MenuAssetId::CharSelectGlow, "CharacterGlowall"),
        (MenuAssetId::CharSelectFairy, "fairy"),
    ];
    let mut resolved = Vec::with_capacity(ids.len());
    for (id, label) in ids {
        match assets.resolve(id) {
            Ok(asset) => resolved.push((id, label, asset.path)),
            Err(error) => {
                account.screen = Screen::ServerList;
                account.message = format!("Character select missing {label}: {error}");
                return;
            }
        }
    }
    let mut nifs: Vec<(MenuAssetId, &'static str, PathBuf, Nif)> = Vec::with_capacity(ids.len());
    for (id, label, path) in resolved {
        match read_nif(&path) {
            Ok(nif) => nifs.push((id, label, path, nif)),
            Err(error) => {
                account.screen = Screen::ServerList;
                account.message = format!("Character select could not read {label}: {error}");
                return;
            }
        }
    }

    let mut back_plan = None;
    let mut cam_plan = None;
    let mut glow_plan = None;
    let mut fairy_plan = None;
    let mut panel = None;
    for (id, _label, path, nif) in nifs {
        match id {
            MenuAssetId::CharSelectBackground => {
                back_plan = Some(scene::prepare_environment(&nif, &path, &roots_vec));
            }
            MenuAssetId::CharSelectCamera43 | MenuAssetId::CharSelectCamera169 => {
                cam_plan = Some(scene::prepare(&nif, &path, &roots_vec));
            }
            MenuAssetId::CharSelectGlow => {
                glow_plan = Some(scene::prepare(&nif, &path, &roots_vec));
            }
            MenuAssetId::CharSelectFairy => {
                fairy_plan = Some(scene::prepare(&nif, &path, &roots_vec));
            }
            MenuAssetId::CharSelectPanel => {
                panel = Some(panels::spawn_panel(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                    &mut animations,
                    &nif,
                    &path,
                    &roots_vec,
                    Vec2::ZERO,
                    10.0,
                ));
            }
            _ => {}
        }
    }
    let (Some(mut back_plan), Some(mut cam_plan)) = (back_plan, cam_plan) else {
        account.screen = Screen::ServerList;
        account.message = "Character select composition is incomplete.".to_owned();
        return;
    };
    let mut view = cam_plan.take_view();
    if let Some(view) = view.as_mut() {
        // The camera comes from a sibling NIF; its `NiCamera.Scene` root uses
        // SelectCam node indices and cannot filter selectBack nodes.
        view.scene = None;
    }
    let cam_ambient = cam_plan.ambient();
    back_plan.set_view(view.clone());
    cam_plan.set_view(view.clone());
    if let Some(plan) = glow_plan.as_mut() {
        plan.set_view(view.clone());
    }
    if let Some(plan) = fairy_plan.as_mut() {
        plan.set_view(view);
    }

    let outline = outline_materials.add(fiesta_runtime::scene_outline_material());
    let mut background = scene::apply(
        back_plan,
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &mut animations,
        &mut std_materials,
        &outline,
    );
    background.insert_render_layer(&mut commands, CHAR_SELECT_LAYER);
    // The water underside is single-sided; every other backdrop plane needs
    // both faces for the select camera.
    background.set_double_sided_except(&[80], &mut materials);
    background.force_visible_subtrees(&[
        "Plane06", "Plane07", "Plane18", "Plane19", "Plane23", "Plane24",
    ]);
    // `scean04_BGV.DDS` is a redundant backdrop plane in front of the authored
    // cloud sky. Kept behind a debug switch until the background pass is fixed.
    if std::env::var_os("MENU_CHARSELECT_HIDE_BGV").is_some() {
        background.hide_shapes(&[299]);
    }
    if let Some(camera) = background.camera {
        commands
            .entity(camera)
            .insert(RenderLayers::layer(CHAR_SELECT_LAYER));
    }
    let mut attached = Vec::new();
    if std::env::var_os("MENU_CHARSELECT_NO_ATTACHED").is_none() {
        for plan in [Some(cam_plan), glow_plan, fairy_plan]
            .into_iter()
            .flatten()
        {
            let mut scene = scene::apply_attached(
                plan,
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut animations,
                &mut std_materials,
                &outline,
            );
            scene.insert_render_layer(&mut commands, CHAR_SELECT_LAYER);
            if std::env::var_os("MENU_CHARSELECT_DOUBLE_SIDED").is_some() {
                scene.set_double_sided(&mut materials);
            }
            attached.push(scene);
        }
    }
    // All SelectCam billboards are authored parts of the composition: the
    // dark tree-blur cards, the light glares and the painted character poster
    // (`Plane05`). The poster is UI art and must render unlit; scene lighting
    // otherwise turns it into a dark silhouette. The 3D preview is UI-007.
    // Brightness is a user calibration (2026-12-09), 1.00 keeps the texture.
    if let Some(cam_scene) = attached.first() {
        cam_scene.set_unlit_subtrees(&["Plane05"], 1.0, &mut materials);
    }
    let ambient = cam_ambient.or(background.ambient);
    if let (Some(camera), Some((color, brightness))) = (background.camera, ambient) {
        commands.entity(camera).insert(AmbientLight {
            color,
            brightness,
            ..default()
        });
    }

    let Some(panel) = panel else {
        account.screen = Screen::ServerList;
        account.message = "Character select panel is missing.".to_owned();
        return;
    };
    for shape in &panel.shapes {
        commands
            .entity(shape.entity)
            .insert(RenderLayers::layer(super::UI_LAYER));
    }
    let text_rect = panel
        .key_rect("TextPanel")
        .unwrap_or((panel.min, panel.max));
    let mut rows = [None; SLOT_COUNT];
    let mut row_rects = [(Vec2::ZERO, Vec2::ZERO); SLOT_COUNT];
    let row_height = 13.0;
    for index in 0..SLOT_COUNT {
        let min = Vec2::new(
            text_rect.0.x + 8.0,
            text_rect.0.y - 4.0 + index as f32 * row_height,
        );
        let max = Vec2::new(text_rect.1.x - 8.0, min.y + 12.0);
        row_rects[index] = (min, max);
        rows[index] = Some(spawn_text(
            &mut commands,
            &library,
            layout::canvas_to_window(window.size(), Vec2::new(min.x, min.y)),
            "",
            Color::WHITE,
        ));
    }
    let status = Some(spawn_text(
        &mut commands,
        &library,
        layout::canvas_to_window(
            window.size(),
            Vec2::new(panel.min.x + 12.0, panel.min.y + 8.0),
        ),
        "",
        Color::WHITE,
    ));

    if std::env::var_os("MENU_CHARSELECT_TRACE").is_some() {
        let (rigid, skinned, billboards) = background.part_counts();
        println!(
            "charselect: composed {} slots at {:.0}x{:.0} camera {} parts={rigid}/{skinned}/{billboards} panel={:?} text={:?} start={:?} cancel={:?}",
            store.slots.iter().filter(|slot| slot.is_some()).count(),
            window.width(),
            window.height(),
            if aspect > 4.0 / 3.0 + 0.001 { "16:9" } else { "4:3" },
            panel.min,
            panel.key_rect("TextPanel"),
            panel.key_rect("Start"),
            panel.key_rect("Cancel")
        );
    }
    // The panel plate and the pagination plate are UI art, like the
    // select-camera poster. Authored at 46% texture alpha they washed out over
    // the bright 3D backdrop; fully opaque they dominated the screen and made
    // the soft border read too thick. The plate materials therefore use a
    // private copy of the atlas with the alpha raised to ~62%. Marked
    // `VISUAL_SIGNOFF_OPEN` (UI-005, user calibration 2026-12-10).
    const PLATE_ALPHA_BOOST: f32 = 1.35;
    let mut boosted: std::collections::HashMap<Handle<Image>, Handle<Image>> =
        std::collections::HashMap::new();
    for shape in &panel.shapes {
        if !matches!(shape.key.trim_end_matches('_'), "Plane01" | "PaginationBG") {
            continue;
        }
        let Some(mut material) = materials.get_mut(&shape.material) else {
            continue;
        };
        let Some(texture) = material.base.base_color_texture.clone() else {
            continue;
        };
        let handle = if let Some(handle) = boosted.get(&texture) {
            handle.clone()
        } else {
            let Some(image) = images.get(&texture) else {
                continue;
            };
            let mut copy = image.clone();
            if let Some(data) = copy.data.as_mut() {
                for pixel in data.chunks_exact_mut(4) {
                    pixel[3] = (pixel[3] as f32 * PLATE_ALPHA_BOOST).min(255.0) as u8;
                }
            }
            let handle = images.add(copy);
            boosted.insert(texture, handle.clone());
            handle
        };
        material.base.base_color_texture = Some(handle);
    }

    let mut buttons = Vec::new();
    for (key, label) in BUTTONS {
        if panel.key_rect(key).is_none() {
            continue;
        }
        let entity = commands
            .spawn((
                CharSelectUi,
                MenuRoot,
                Text::new(label.to_owned()),
                library.ui_text_font(),
                TextColor(Color::WHITE),
                TextLayout::justify(Justify::Center),
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
                Visibility::Hidden,
            ))
            .id();
        buttons.push((key.to_owned(), entity));
    }

    charselect.panel = Some(panel);
    charselect.buttons = buttons;
    charselect.background = Some(background);
    charselect.attached = attached;
    charselect.rows = rows;
    charselect.row_rects = row_rects;
    charselect.status = status;
    charselect.ready = true;
}

fn read_nif(path: &Path) -> Result<Nif, String> {
    fiesta_runtime::nif_loader::read_nif(path).map_err(|error| error.to_string())
}

fn spawn_text(
    commands: &mut Commands,
    library: &FontLibrary,
    canvas: Vec2,
    value: &str,
    color: Color,
) -> Entity {
    commands
        .spawn((
            CharSelectUi,
            MenuRoot,
            Text::new(value.to_owned()),
            library.ui_text_font(),
            TextColor(color),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(canvas.x),
                top: Val::Px(canvas.y),
                ..default()
            },
            Visibility::Hidden,
        ))
        .id()
}

/// Anchors the authored panel to the bottom edge (40 px margin, horizontally
/// centred) and keeps the button labels on their authored rects. Runs every
/// frame so a window resize re-anchors and the labels follow.
pub fn layout_panel(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut charselect: ResMut<CharSelect>,
    mut transforms: Query<&mut Transform>,
    mut nodes: Query<&mut Node>,
) {
    if !charselect.built {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let size = window.size();

    let Some(panel) = charselect.panel.as_ref() else {
        return;
    };
    let delta = layout::bottom_center_delta(
        size,
        panel.min,
        panel.max,
        layout::CHAR_SELECT_PANEL_MARGIN,
    );
    if delta.length_squared() > 1e-6 {
        let Some(panel) = charselect.panel.as_mut() else {
            return;
        };
        for shape in &panel.shapes {
            if let Ok(mut transform) = transforms.get_mut(shape.entity) {
                transform.translation.x += delta.x;
                transform.translation.y += delta.y;
            }
        }
        panel.shift(delta);
        for (min, max) in &mut charselect.row_rects {
            *min += delta;
            *max += delta;
        }
    }

    let Some(panel) = charselect.panel.as_ref() else {
        return;
    };
    let buttons = charselect.buttons.clone();
    for (key, entity) in &buttons {
        let Some((min, max)) = panel.key_rect(key) else {
            continue;
        };
        let top_left = layout::canvas_to_window(size, min);
        let bottom_right = layout::canvas_to_window(size, max);
        if let Ok(mut node) = nodes.get_mut(*entity) {
            node.left = Val::Px(top_left.x);
            node.top = Val::Px((top_left.y + bottom_right.y) * 0.5 - 8.0);
            node.width = Val::Px((bottom_right.x - top_left.x).max(1.0));
            node.align_items = AlignItems::Center;
            node.justify_content = JustifyContent::Center;
        }
    }
    let row_rects = charselect.row_rects;
    for (index, entity) in charselect.rows.iter().enumerate() {
        let Some(entity) = *entity else {
            continue;
        };
        let (min, _) = row_rects[index];
        let position = layout::canvas_to_window(size, min);
        if let Ok(mut node) = nodes.get_mut(entity) {
            node.left = Val::Px(position.x);
            node.top = Val::Px(position.y);
        }
    }
    if let Some(entity) = charselect.status {
        let position = layout::canvas_to_window(size, panel.min + Vec2::new(12.0, 8.0));
        if let Ok(mut node) = nodes.get_mut(entity) {
            node.left = Val::Px(position.x);
            node.top = Val::Px(position.y);
        }
    }
}

/// Shows/hides the charselect UI, toggles the account/charselect cameras and
/// applies the authored button states.
pub fn present(
    account: Res<Account>,
    store: Res<CharacterStore>,
    charselect: Res<CharSelect>,
    account_background: Res<Background>,
    mut cameras: Query<&mut Camera>,
    mut visibilities: Query<&mut Visibility>,
) {
    let on = account.screen == Screen::CharacterSelect;
    let has_selection = store.selected_slot().is_some();
    if let Some(camera) = account_background.camera {
        if let Ok(mut camera) = cameras.get_mut(camera) {
            camera.is_active = !on;
        }
    }
    if let Some(camera) = charselect.background.as_ref().and_then(|scene| scene.camera) {
        if let Ok(mut camera) = cameras.get_mut(camera) {
            camera.is_active = on;
        }
    }
    if let Some(panel) = charselect.panel.as_ref() {
        for shape in &panel.shapes {
            let active = button_enabled(&shape.key, has_selection)
                && match shape.state {
                    ShapeState::Base => true,
                    ShapeState::Over => charselect.hover.as_deref() == Some(shape.key.as_str()),
                    ShapeState::Click => charselect.pressed.as_deref() == Some(shape.key.as_str()),
                };
            set_visibility(&mut visibilities, shape.entity, on && active);
        }
    }
    for (key, entity) in &charselect.buttons {
        set_visibility(
            &mut visibilities,
            *entity,
            on && button_enabled(key, has_selection),
        );
    }
    for entity in charselect.rows.iter().flatten() {
        set_visibility(&mut visibilities, *entity, on);
    }
    if let Some(entity) = charselect.status {
        set_visibility(&mut visibilities, entity, on);
    }
}

/// Fills the four slot rows and the status line from the typed store.
pub fn sync_text(
    account: Res<Account>,
    store: Res<CharacterStore>,
    charselect: Res<CharSelect>,
    mut texts: Query<&mut Text>,
    mut colors: Query<&mut TextColor>,
) {
    for (index, entity) in charselect.rows.iter().enumerate() {
        let Some(entity) = *entity else {
            continue;
        };
        let label = match store.slots.get(index).and_then(Option::as_ref) {
            Some(slot) => {
                let class = if fiesta_links::character::class_index(&slot.class).is_some() {
                    slot.class.clone()
                } else {
                    format!("{} (unknown)", slot.class)
                };
                format!("{}   Lv {}   {}", slot.name, slot.level, class)
            }
            None => "Empty slot".to_owned(),
        };
        if let Ok(mut text) = texts.get_mut(entity) {
            text.0 = label;
        }
        if let Ok(mut color) = colors.get_mut(entity) {
            color.0 = if store.selected == Some(index) {
                Color::WHITE
            } else {
                Color::srgb(0.78, 0.78, 0.78)
            };
        }
    }
    if let Some(entity) = charselect.status {
        if let Ok(mut text) = texts.get_mut(entity) {
            text.0 = account.message.clone();
        }
        if let Ok(mut color) = colors.get_mut(entity) {
            color.0 = Color::WHITE;
        }
    }
}

/// Pointer selection for the four rows and the authored SelectPanel actions.
pub fn pointer(
    windows: Query<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut account: ResMut<Account>,
    mut store: ResMut<CharacterStore>,
    mut charselect: ResMut<CharSelect>,
    mut events: MessageWriter<CharSelectEvent>,
    mut sfx: MessageWriter<SfxRequest>,
) {
    if account.screen != Screen::CharacterSelect || !charselect.built {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        charselect.hover = None;
        charselect.pressed = None;
        return;
    };
    let canvas = layout::window_to_canvas(window.size(), cursor);
    let row = charselect
        .row_rects
        .iter()
        .position(|(min, max)| in_rect(canvas, *min, *max));
    let has_selection = store.selected_slot().is_some();
    let hit = charselect
        .panel
        .as_ref()
        .and_then(|panel| panel.hit_action(canvas))
        .filter(|shape| button_enabled(&shape.key, has_selection))
        .map(|shape| shape.key.clone());
    charselect.hover = row
        .map(|index| format!("row:{index}"))
        .or_else(|| hit.clone());
    charselect.pressed = if mouse.just_pressed(MouseButton::Left) {
        hit.clone()
    } else {
        None
    };
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    if let Some(index) = row {
        store.select(index);
        sfx.write(SfxRequest::UiClick);
        return;
    }
    let Some(action) = hit else {
        return;
    };
    sfx.write(SfxRequest::UiClick);
    match action.as_str() {
        "Start" | "Ok" => {
            if let Some(slot) = store.selected_slot() {
                events.write(CharSelectEvent::Enter(slot.name.clone()));
            } else {
                account.message = "Select a character first.".to_owned();
            }
        }
        "DelChar" => {
            if let Some(slot) = store.selected_slot() {
                events.write(CharSelectEvent::Delete(slot.name.clone()));
            }
        }
        "CreatChar" => {
            account.message = "Character creation is UI-006.".to_owned();
        }
        "Cancel" | "PrePage" => {
            account.screen = Screen::ServerList;
            account.message.clear();
        }
        _ => {}
    }
}

/// Keyboard slot selection and the enter/delete shortcuts.
pub fn keyboard(
    mut messages: MessageReader<KeyboardInput>,
    mut account: ResMut<Account>,
    mut store: ResMut<CharacterStore>,
    charselect: Res<CharSelect>,
    mut events: MessageWriter<CharSelectEvent>,
) {
    if account.screen != Screen::CharacterSelect || !charselect.built {
        return;
    }
    for message in messages.read() {
        if !message.state.is_pressed() {
            continue;
        }
        match &message.logical_key {
            Key::Character(value) => {
                if let Some(index) = value
                    .chars()
                    .next()
                    .and_then(|ch| ch.to_digit(10))
                    .filter(|digit| (1..=SLOT_COUNT as u32).contains(digit))
                {
                    store.select(index as usize - 1);
                }
            }
            Key::ArrowUp => store.select_next(-1),
            Key::ArrowDown => store.select_next(1),
            Key::Enter => {
                if let Some(slot) = store.selected_slot() {
                    events.write(CharSelectEvent::Enter(slot.name.clone()));
                }
            }
            Key::Delete => {
                if let Some(slot) = store.selected_slot() {
                    events.write(CharSelectEvent::Delete(slot.name.clone()));
                }
            }
            Key::Escape => {
                account.screen = Screen::ServerList;
                account.message.clear();
            }
            _ => {}
        }
    }
}

/// Re-fits the authored charselect camera when the window is resized. The
/// 4:3/16:9 NIF is chosen at build time; this keeps its horizontal FOV on
/// wider windows and fills the viewport.
pub fn fit(
    windows: Query<&Window, With<PrimaryWindow>>,
    charselect: Res<CharSelect>,
    mut cameras: Query<&mut Camera>,
    mut projections: Query<&mut Projection>,
) {
    if !charselect.built {
        return;
    }
    let Some(background) = charselect.background.as_ref() else {
        return;
    };
    let (Some(camera), Some(view)) = (background.camera, background.view.as_ref()) else {
        return;
    };
    let Ok(window) = windows.single() else {
        return;
    };
    let aspect = window.width() / window.height().max(1.0e-4);
    if let Ok(mut camera) = cameras.get_mut(camera) {
        camera.viewport = None;
    }
    let Some(fov) = scene::fitted_vertical_fov(view, aspect) else {
        return;
    };
    if let Ok(mut projection) = projections.get_mut(camera) {
        if let Projection::Perspective(perspective) = &mut *projection {
            perspective.fov = fov;
        }
    }
}

/// Applies the typed enter/delete result. Gameplay is not ported yet, so enter
/// is a typed message; delete clears the local slot.
pub fn flow(
    mut events: MessageReader<CharSelectEvent>,
    mut account: ResMut<Account>,
    mut store: ResMut<CharacterStore>,
) {
    for event in events.read() {
        match event {
            CharSelectEvent::Enter(name) => {
                account.message = format!("Entering {name}...");
                println!("menu: character enter {name}");
            }
            CharSelectEvent::Delete(name) => {
                store.remove_selected();
                account.message = format!("Deleted {name}.");
            }
        }
    }
}

/// Advances the composed character-select scenes through the shared scene
/// animation path.
pub fn animate(
    time: Res<Time>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut std_materials: ResMut<Assets<StandardMaterial>>,
    mut transforms: Query<&mut Transform>,
    mut visibilities: Query<&mut Visibility>,
    cameras: Query<(&Camera, &GlobalTransform, &Projection)>,
    mut charselect: ResMut<CharSelect>,
) {
    if !charselect.built {
        return;
    }
    if let Some(background) = charselect.background.as_mut() {
        scene::animate_background(
            background,
            Screen::CharacterSelect,
            &time,
            &mut meshes,
            &mut transforms,
            &mut visibilities,
        );
        background.drive_effects(&mut materials);
        background.step_particles(
            time.delta_secs(),
            &mut commands,
            &mut std_materials,
            &mut transforms,
            &mut visibilities,
            &cameras,
        );
    }
    for background in &mut charselect.attached {
        scene::animate_background(
            background,
            Screen::CharacterSelect,
            &time,
            &mut meshes,
            &mut transforms,
            &mut visibilities,
        );
        background.drive_effects(&mut materials);
        background.step_particles(
            time.delta_secs(),
            &mut commands,
            &mut std_materials,
            &mut transforms,
            &mut visibilities,
            &cameras,
        );
    }
}

fn in_rect(point: Vec2, min: Vec2, max: Vec2) -> bool {
    point.x >= min.x && point.x <= max.x && point.y >= min.y && point.y <= max.y
}

fn set_visibility(
    visibilities: &mut Query<&mut Visibility>,
    entity: Entity,
    on: bool,
) {
    if let Ok(mut visibility) = visibilities.get_mut(entity) {
        *visibility = if on {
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
    fn store_seeds_four_slots_and_selects_the_first() {
        let mut store = CharacterStore::default();
        store.slots[0] = Some(CharacterSlot {
            name: "Aria".into(),
            class: "Fighter".into(),
            level: 12,
            sex: CharacterSex::Female,
        });
        store.select(0);
        assert_eq!(store.selected_slot().map(|slot| slot.name.as_str()), Some("Aria"));
        store.select_next(1);
        assert_eq!(store.selected, Some(1));
        store.select_next(-1);
        assert_eq!(store.selected, Some(0));
    }

    #[test]
    fn deleting_the_selected_slot_clears_it() {
        let mut store = CharacterStore::default();
        store.slots[0] = Some(CharacterSlot {
            name: "Aria".into(),
            class: "Fighter".into(),
            level: 12,
            sex: CharacterSex::Female,
        });
        store.selected = Some(0);
        assert!(store.remove_selected().is_some());
        assert!(store.slots[0].is_none());
    }

    #[test]
    fn buttons_follow_the_selection_state() {
        // Empty or unselected: Previous and Create only.
        for key in ["PrePage", "CreatChar", "Plane01", "TextPanel", "PaginationBG"] {
            assert!(button_enabled(key, false), "{key} stays visible");
        }
        for key in ["DelChar", "Start", "Ok", "Cancel"] {
            assert!(!button_enabled(key, false), "{key} needs a selection or mode");
        }
        // A selected character adds Delete and Enter.
        for key in ["PrePage", "CreatChar", "DelChar", "Start"] {
            assert!(button_enabled(key, true), "{key} is visible with a selection");
        }
        assert!(!button_enabled("Ok", true));
        assert!(!button_enabled("Cancel", true));
    }
}
