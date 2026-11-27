//! M9.1: `resmenu` UI NIFs as a screen-space overlay.
//!
//! The UI NIFs carry no node transforms (measured: identity on
//! `SelectPanel.nif`, `LogIn.nif`, `CreatPanel.nif`); placement lives in the
//! vertex data. Button state is authored in the shape name (`StartNor`,
//! `StartOver`, `StartClick`), so the groups come from the assets, not from a
//! per-panel table (D0067).

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, ScalingMode};
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource, FontWeight};
use fiesta_nif::Nif;
use std::path::{Path, PathBuf};

use crate::fonts::FontStyle;
use crate::{build_nif_parts, position_bounds, transformed_bounds, MapMaterial};

/// UI geometry units per screen pixel. `1.0` renders one authored unit as one
/// pixel at scale 1 (Bevy `ScalingMode::WindowSize`).
///
/// TWEAK (M9.1): U1 is not proven. The authored vertex bounds of the resmenu
/// panels were not yet compared against an original client screenshot, so the
/// unit mapping stays at 1:1 until that measurement is recorded in
/// `docs/DECISIONS.md` (spec section 6, U1).
pub const UI_UNITS_PER_PIXEL: f32 = 1.0;

/// State of a button shape, derived from the authored shape name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiShapeState {
    Static,
    Normal,
    Over,
    Click,
}

/// One renderable shape of a UI NIF. `action` is the shape name without the
/// state suffix (Datalink: shape name, spec 2.1).
#[derive(Clone, Debug)]
pub struct UiShape {
    pub name: String,
    pub action: String,
    pub state: UiShapeState,
    pub entity: Entity,
    pub min: Vec2,
    pub max: Vec2,
    pub child_order: usize,
}

/// A loaded UI NIF with its shapes and geometry bounds (UI space).
#[derive(Clone, Debug)]
pub struct UiPanel {
    pub nif: PathBuf,
    pub shapes: Vec<UiShape>,
    pub min: Vec2,
    pub max: Vec2,
}

#[derive(Resource, Default)]
pub struct UiPanels {
    pub panels: Vec<UiPanel>,
    pub camera: Option<Entity>,
}

/// Marker for screen-space UI entities that are not meshes (text nodes), so
/// `despawn_scene` can clear them like the rest of the scene.
#[derive(Component)]
pub struct UiOverlay;

/// State switch for one action group. M9.4 attaches hit regions here.
pub trait UiActionGroup {
    fn actions(&self) -> Vec<String>;
    /// Sets the state and returns the `(entity, visible)` pairs the caller
    /// applies. Static shapes stay visible in every state.
    fn set_state(&mut self, action: &str, state: UiShapeState) -> Vec<(Entity, bool)>;
}

impl UiActionGroup for UiPanel {
    fn actions(&self) -> Vec<String> {
        let mut seen = std::collections::BTreeSet::new();
        for shape in &self.shapes {
            if shape.state != UiShapeState::Static {
                seen.insert(shape.action.clone());
            }
        }
        seen.into_iter().collect()
    }

    fn set_state(&mut self, action: &str, state: UiShapeState) -> Vec<(Entity, bool)> {
        let mut out = Vec::new();
        for shape in &self.shapes {
            if shape.action != action {
                continue;
            }
            let visible = shape.state == UiShapeState::Static || shape.state == state;
            out.push((shape.entity, visible));
        }
        out
    }
}

/// Shape name -> (action, state).
///
/// The authored suffixes are `Nor`, `Nomal` (sic, `RegisterNomal`), `Norm`
/// (`PrevPage_Norm`), `Over` and `Click`; every other shape is static
/// (`Plane01`, `TextPanel`, `ID`, `Password`, `Job`).
pub fn parse_shape_state(name: &str) -> (String, UiShapeState) {
    let lower = name.to_ascii_lowercase();
    // Longer/more specific suffixes first; "Norm" must win over nothing but is
    // listed before the shorter "Nor" for clarity.
    for (suffix, state) in [
        ("over", UiShapeState::Over),
        ("click", UiShapeState::Click),
        ("nomal", UiShapeState::Normal),
        ("norm", UiShapeState::Normal),
        ("nor", UiShapeState::Normal),
    ] {
        if lower.ends_with(suffix) && name.len() > suffix.len() {
            let action = name[..name.len() - suffix.len()].to_string();
            return (action, state);
        }
    }
    (name.to_string(), UiShapeState::Static)
}

/// Builds one `resmenu` UI NIF as a screen-space overlay.
///
/// The authored geometry is kept verbatim (DL1); `build_nif_parts` supplies
/// textures, alpha and the sampler rules used everywhere else
/// (D0015/D0020/D0057/D0082). `z_base` plus the child order sets the draw
/// order (TWEAK U6).
pub fn build_ui_panel(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    z_base: f32,
) -> UiPanel {
    // UI alpha/UV tracks are not needed for M9.1; the pipeline still parses
    // them, they just go to a throw-away track list.
    let mut animations = crate::MapAnimations::default();
    let (parts, _animation, _volumes) = build_nif_parts(
        meshes,
        materials,
        images,
        &mut animations,
        nif,
        nif_path,
        roots,
        false,
        false,
        false,
    );

    let mut shapes = Vec::new();
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = Vec2::splat(f32::NEG_INFINITY);

    for (order, part) in parts.into_iter().enumerate() {
        let (local_min, local_max) = position_bounds(&part.base_positions);
        if !local_min.is_finite() || !local_max.is_finite() {
            continue;
        }
        let (lo, hi) = transformed_bounds(part.parent_world, local_min, local_max);
        let shape_min = Vec2::new(lo.x, lo.y);
        let shape_max = Vec2::new(hi.x, hi.y);
        let (action, state) = parse_shape_state(&part.name);

        // TWEAK (M9.1): U6 - there is no proven sort field
        // (`NiZBufferProperty.func` is not decoded), so the NIF child order
        // becomes the depth order: later shapes draw on top.
        let z = z_base - order as f32 * 0.01;
        let transform = crate::transform_from_matrix(
            Mat4::from_translation(Vec3::new(0.0, 0.0, z)) * part.parent_world,
        );
        let visible = matches!(state, UiShapeState::Static | UiShapeState::Normal);
        let entity = commands
            .spawn((
                Mesh3d(part.mesh),
                MeshMaterial3d(part.material),
                transform,
                if visible {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
                RenderLayers::layer(1),
                UiOverlay,
            ))
            .id();

        min = min.min(shape_min);
        max = max.max(shape_max);
        shapes.push(UiShape {
            name: part.name,
            action,
            state,
            entity,
            min: shape_min,
            max: shape_max,
            child_order: order,
        });
    }

    UiPanel {
        nif: nif_path.to_path_buf(),
        shapes,
        min,
        max,
    }
}

/// Applies one action state to the visibility of its shapes.
pub fn apply_ui_state(
    panel: &mut UiPanel,
    action: &str,
    state: UiShapeState,
    visibility: &mut Query<&mut Visibility>,
) {
    for shape in &panel.shapes {
        if shape.action != action {
            continue;
        }
        let visible = shape.state == UiShapeState::Static || shape.state == state;
        if let Ok(mut current) = visibility.get_mut(shape.entity) {
            *current = if visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
}

/// Authored text area: the bounds of the `TextPanel`, `ID` or `Password`
/// shapes (priority in that order). `None` when the panel has none.
pub fn ui_text_anchor(panel: &UiPanel) -> Option<(Vec2, Vec2)> {
    for wanted in ["TextPanel", "ID", "Password"] {
        for shape in &panel.shapes {
            if shape.action.eq_ignore_ascii_case(wanted) {
                return Some((shape.min, shape.max));
            }
        }
    }
    None
}

/// Orthographic UI camera (order 2, `clear_color: None`) that maps the union
/// of the panel bounds to the window. Only entities on render layer 1 are
/// drawn, so the 3D scene camera stays untouched.
pub fn setup_ui_camera(
    commands: &mut Commands,
    min: Vec2,
    max: Vec2,
    ui_units_per_pixel: f32,
) -> Entity {
    let center = (min + max) * 0.5;
    // Test hook for the authored orientation. The resmenu quads are authored
    // in screen space with +Y down (RotX(180): screen_x = +x, screen_y = -y);
    // rendered the naive way the login book comes out 180 degrees rotated.
    // `MENU_UI_CAM` exposes the four candidates the same way `MENU_CAM_AXIS`
    // does for the login rig.
    let rotation = match std::env::var("MENU_UI_CAM").as_deref() {
        Ok("id") => Quat::IDENTITY,
        Ok("y") => Quat::from_rotation_y(std::f32::consts::PI),
        Ok("z") => Quat::from_rotation_z(std::f32::consts::PI),
        _ => Quat::from_rotation_x(std::f32::consts::PI),
    };
    let translation =
        Vec3::new(center.x, center.y, 0.0) + rotation * Vec3::new(0.0, 0.0, 100.0);
    commands
        .spawn((
            Camera3d::default(),
            Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::WindowSize,
                scale: ui_units_per_pixel.max(f32::EPSILON),
                near: 0.1,
                far: 200.0,
                ..OrthographicProjection::default_2d()
            }),
            Camera {
                order: 2,
                clear_color: ClearColorConfig::None,
                ..default()
            },
            Transform::from_translation(translation).with_rotation(rotation),
            RenderLayers::layer(1),
            UiOverlay,
        ))
        .id()
}

/// Spawns one text node inside the authored text area of `panel`.
///
/// The position is a fraction of the panel union, so it follows the same
/// camera mapping as the panel geometry. Without a `TextPanel`/`ID`/`Password`
/// shape the panel centre is used (TWEAK U2).
pub fn spawn_ui_text(
    commands: &mut Commands,
    panel: &UiPanel,
    union: (Vec2, Vec2),
    text: &str,
    style: &FontStyle,
    font: Handle<Font>,
) -> Option<Entity> {
    let (union_min, union_max) = union;
    let span = (union_max - union_min).max(Vec2::splat(1.0));
    let (anchor_min, anchor_max) = ui_text_anchor(panel)
        .map(|bounds| bounds)
        // TWEAK (M9.1): U2 - no authored coordinates for text without a
        // TextPanel/ID/Password shape.
        .unwrap_or((panel.min, panel.max));

    // Authored UI space is screen space with +Y down, so the anchor's minimum
    // corner is its visual top-left.
    let left = ((anchor_min.x - union_min.x) / span.x).clamp(0.0, 1.0);
    let top = ((anchor_min.y - union_min.y) / span.y).clamp(0.0, 1.0);
    let width = ((anchor_max.x - anchor_min.x) / span.x).clamp(0.01, 1.0);

    let mut text_font = TextFont {
        font: FontSource::Handle(font),
        font_size: FontSize::Px(style.size as f32),
        ..default()
    };
    if style.bold {
        text_font.weight = FontWeight::BOLD;
    }
    if style.italic {
        text_font.style = bevy::text::FontStyle::Italic;
    }

    Some(
        commands
            .spawn((
                UiOverlay,
                Text::new(text),
                text_font,
                TextColor(Color::srgb(
                    style.color[0] as f32 / 255.0,
                    style.color[1] as f32 / 255.0,
                    style.color[2] as f32 / 255.0,
                )),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(left * 100.0),
                    top: Val::Percent(top * 100.0),
                    width: Val::Percent(width * 100.0),
                    ..default()
                },
            ))
            .id(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_authored_state_suffixes() {
        assert_eq!(
            parse_shape_state("StartNor"),
            ("Start".to_string(), UiShapeState::Normal)
        );
        assert_eq!(
            parse_shape_state("StartOver"),
            ("Start".to_string(), UiShapeState::Over)
        );
        assert_eq!(
            parse_shape_state("StartClick"),
            ("Start".to_string(), UiShapeState::Click)
        );
        // `Nomal` and `Norm` are shipped spellings, not typos to normalise.
        assert_eq!(
            parse_shape_state("RegisterNomal"),
            ("Register".to_string(), UiShapeState::Normal)
        );
        assert_eq!(
            parse_shape_state("PrevPage_Norm"),
            ("PrevPage_".to_string(), UiShapeState::Normal)
        );
        assert_eq!(
            parse_shape_state("Class_FighterOver"),
            ("Class_Fighter".to_string(), UiShapeState::Over)
        );
        assert_eq!(
            parse_shape_state("TextPanel"),
            ("TextPanel".to_string(), UiShapeState::Static)
        );
        assert_eq!(
            parse_shape_state("Plane01"),
            ("Plane01".to_string(), UiShapeState::Static)
        );
    }
}
