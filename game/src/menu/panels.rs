//! Authored UI panels: one `resmenu` NIF per window, its shapes as
//! screen-space quads with hit regions.
//!
//! Geometry, materials and textures come from `fiesta_runtime::scene_build`;
//! the composition, shape semantics and hit testing are written here.

use std::path::Path;

use bevy::prelude::*;

use fiesta_nif::Nif;
use fiesta_runtime::map_animation::MapAnimations;
use fiesta_runtime::material::MapMaterial;
use fiesta_runtime::scene_build::{build_nif_parts, position_bounds};
use fiesta_runtime::transform_from_matrix;

use super::layout;
use super::MenuRoot;

/// Which authored state a shape belongs to, read from its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeState {
    Base,
    Over,
    Click,
}

/// One renderable shape of a panel.
#[derive(Clone, Debug)]
pub struct Shape {
    /// Name without the state token (`LoginOver` -> `Login`).
    pub key: String,
    /// The authored name as it appears in the NIF.
    pub name: String,
    pub state: ShapeState,
    /// Shape bounds in canvas coordinates.
    pub min: Vec2,
    pub max: Vec2,
    pub entity: Entity,
    /// NIF child order: later shapes draw on top.
    pub order: usize,
}

/// One authored window.
#[derive(Clone, Debug, Default)]
pub struct Panel {
    pub file: String,
    pub origin: Vec2,
    pub min: Vec2,
    pub max: Vec2,
    pub shapes: Vec<Shape>,
    /// World-space offset already applied for the responsive anchor.
    pub offset: Vec2,
}

impl Panel {
    /// Topmost shape under a canvas point.
    pub fn hit(&self, point: Vec2) -> Option<&Shape> {
        let mut best: Option<&Shape> = None;
        for shape in &self.shapes {
            if point.x < shape.min.x
                || point.x > shape.max.x
                || point.y < shape.min.y
                || point.y > shape.max.y
            {
                continue;
            }
            if best.is_none_or(|current| shape.order >= current.order) {
                best = Some(shape);
            }
        }
        best
    }

    /// Bounds of one action key (all its state variants).
    pub fn key_rect(&self, key: &str) -> Option<(Vec2, Vec2)> {
        let mut min = Vec2::splat(f32::INFINITY);
        let mut max = Vec2::splat(f32::NEG_INFINITY);
        let mut found = false;
        for shape in &self.shapes {
            if shape.key == key {
                min = min.min(shape.min);
                max = max.max(shape.max);
                found = true;
            }
        }
        found.then_some((min, max))
    }

    /// Moves the canvas-space bounds and records the applied offset. Entity
    /// transforms are moved by the caller, which owns the ECS query.
    pub fn shift(&mut self, delta: Vec2) {
        self.origin += delta;
        self.min += delta;
        self.max += delta;
        for shape in &mut self.shapes {
            shape.min += delta;
            shape.max += delta;
        }
        self.offset += delta;
    }
}

/// `ID` and `Password` are authored input hit regions without their own art.
/// Their bounds stay available for focus and text placement, but they must not
/// render as grey quads over `Login.tga`.
pub fn is_hit_only_key(key: &str) -> bool {
    matches!(key, "ID" | "Password")
}

/// Keeps the input panel on the measured 4:3 right and bottom padding. The
/// panel, its hit rects and the typed-text anchors use the same bounds.
pub fn anchor_input_panel(
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut panels: ResMut<Panels>,
    mut transforms: Query<&mut Transform>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(panel) = panels.input.as_mut() else {
        return;
    };
    let target = layout::anchor_offset(Vec2::new(window.width(), window.height()));
    let delta = target - panel.offset;
    if delta.length_squared() < 1e-6 {
        return;
    }
    for shape in &panel.shapes {
        if let Ok(mut transform) = transforms.get_mut(shape.entity) {
            transform.translation.x += delta.x;
            transform.translation.y += delta.y;
        }
    }
    panel.shift(delta);
}

/// The four authored account panels.
#[derive(Resource, Default)]
pub struct Panels {
    pub input: Option<Panel>,
    pub server: Option<Panel>,
    pub exit: Option<Panel>,
    pub spawn: Option<Panel>,
}

/// Splits an authored shape name into its action key and state.
pub fn shape_key_state(name: &str) -> (String, ShapeState) {
    for (token, state) in [
        ("Over", ShapeState::Over),
        ("Click", ShapeState::Click),
        ("Normal", ShapeState::Base),
        ("Nor", ShapeState::Base),
    ] {
        let Some(index) = name.find(token) else {
            continue;
        };
        let head = &name[..index];
        let tail = &name[index + token.len()..];
        let boundary = tail.is_empty()
            || (tail.starts_with('_') && tail[1..].chars().all(|c| c.is_ascii_digit()));
        if boundary && !head.is_empty() {
            return (format!("{head}{tail}"), state);
        }
    }
    (name.to_owned(), ShapeState::Base)
}

/// Spawns one authored panel at `origin` (canvas top-left of the panel).
#[allow(clippy::too_many_arguments)]
pub fn spawn_panel(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    nif: &Nif,
    path: &Path,
    roots: &[std::path::PathBuf],
    origin: Vec2,
    z: f32,
) -> Panel {
    let (parts, _, _) = build_nif_parts(
        meshes, materials, images, animations, nif, path, roots, false, false, false,
    );
    let mut panel = Panel {
        file: path.display().to_string(),
        origin,
        ..default()
    };
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = Vec2::splat(f32::NEG_INFINITY);

    for (order, part) in parts.into_iter().enumerate() {
        let (key, state) = shape_key_state(&part.name);
        let hit_only = is_hit_only_key(&key);
        let (local_min, local_max) = position_bounds(&part.base_positions);
        let (lo, hi) = rect_of(&part.parent_world, local_min, local_max);
        let shape_min = Vec2::new(origin.x + lo.x, origin.y + lo.y);
        let shape_max = Vec2::new(origin.x + hi.x, origin.y + hi.y);
        min = min.min(shape_min);
        max = max.max(shape_max);

        let transform = Transform::from_translation(layout::canvas_to_world(
            origin,
            z - order as f32 * 0.01,
        )) * transform_from_matrix(part.parent_world);
        let entity = commands
            .spawn((
                Mesh3d(part.mesh),
                MeshMaterial3d(part.material),
                transform,
                if hit_only {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                },
                MenuRoot,
            ))
            .id();
        panel.shapes.push(Shape {
            key,
            name: part.name,
            state,
            min: shape_min,
            max: shape_max,
            entity,
            order,
        });
    }
    panel.min = min;
    panel.max = max;
    panel
}

/// Axis-aligned bounds of `local` after `world`.
fn rect_of(world: &Mat4, local_min: Vec3, local_max: Vec3) -> (Vec2, Vec2) {
    let mut lo = Vec2::splat(f32::INFINITY);
    let mut hi = Vec2::splat(f32::NEG_INFINITY);
    for corner in [
        Vec3::new(local_min.x, local_min.y, local_min.z),
        Vec3::new(local_max.x, local_min.y, local_min.z),
        Vec3::new(local_min.x, local_max.y, local_min.z),
        Vec3::new(local_max.x, local_max.y, local_min.z),
        Vec3::new(local_min.x, local_min.y, local_max.z),
        Vec3::new(local_max.x, local_min.y, local_max.z),
        Vec3::new(local_min.x, local_max.y, local_max.z),
        Vec3::new(local_max.x, local_max.y, local_max.z),
    ] {
        let point = world.transform_point3(corner);
        lo = lo.min(Vec2::new(point.x, point.y));
        hi = hi.max(Vec2::new(point.x, point.y));
    }
    (lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_tokens_are_split_off() {
        assert_eq!(shape_key_state("Login"), ("Login".into(), ShapeState::Base));
        assert_eq!(
            shape_key_state("LoginOver"),
            ("Login".into(), ShapeState::Over)
        );
        assert_eq!(
            shape_key_state("LoginClick"),
            ("Login".into(), ShapeState::Click)
        );
        assert_eq!(
            shape_key_state("CancelNor"),
            ("Cancel".into(), ShapeState::Base)
        );
        assert_eq!(
            shape_key_state("ServerNameOver_03"),
            ("ServerName_03".into(), ShapeState::Over)
        );
        assert_eq!(
            shape_key_state("ServerConNormal_01"),
            ("ServerCon_01".into(), ShapeState::Base)
        );
        assert_eq!(shape_key_state("Frame"), ("Frame".into(), ShapeState::Base));
    }

    #[test]
    fn input_shapes_are_hit_only() {
        assert!(is_hit_only_key("ID"));
        assert!(is_hit_only_key("Password"));
        assert!(!is_hit_only_key("Login"));
    }

    #[test]
    fn panel_shift_moves_bounds_and_hit_testing() {
        let entity = Entity::PLACEHOLDER;
        let mut panel = Panel {
            origin: Vec2::new(100.0, 100.0),
            min: Vec2::new(100.0, 100.0),
            max: Vec2::new(200.0, 200.0),
            shapes: vec![Shape {
                key: "ID".into(),
                name: "ID".into(),
                state: ShapeState::Base,
                min: Vec2::new(110.0, 110.0),
                max: Vec2::new(190.0, 150.0),
                entity,
                order: 0,
            }],
            ..default()
        };
        panel.shift(Vec2::new(128.0, -24.0));
        assert_eq!(panel.offset, Vec2::new(128.0, -24.0));
        assert_eq!(panel.min, Vec2::new(228.0, 76.0));
        assert_eq!(panel.max, Vec2::new(328.0, 176.0));
        assert_eq!(panel.shapes[0].min, Vec2::new(238.0, 86.0));
        assert!(panel.hit(Vec2::new(250.0, 100.0)).is_some());
        assert!(panel.hit(Vec2::new(120.0, 120.0)).is_none());
    }

    #[test]
    fn hit_testing_prefers_the_topmost_shape() {
        let entity = Entity::PLACEHOLDER;
        let panel = Panel {
            shapes: vec![
                Shape {
                    key: "Frame".into(),
                    name: "Frame".into(),
                    state: ShapeState::Base,
                    min: Vec2::ZERO,
                    max: Vec2::new(100.0, 100.0),
                    entity,
                    order: 0,
                },
                Shape {
                    key: "Login".into(),
                    name: "Login".into(),
                    state: ShapeState::Base,
                    min: Vec2::new(10.0, 10.0),
                    max: Vec2::new(50.0, 50.0),
                    entity,
                    order: 1,
                },
            ],
            ..default()
        };
        assert_eq!(
            panel.hit(Vec2::new(30.0, 30.0)).map(|s| s.key.as_str()),
            Some("Login")
        );
        assert_eq!(
            panel.hit(Vec2::new(90.0, 90.0)).map(|s| s.key.as_str()),
            Some("Frame")
        );
        assert!(panel.hit(Vec2::new(200.0, 200.0)).is_none());
    }
}
