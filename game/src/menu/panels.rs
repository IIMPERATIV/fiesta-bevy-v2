//! Authored UI panels: one `resmenu` NIF per window, its shapes as
//! screen-space quads with hit regions.
//!
//! The geometry, materials and textures come from the engine crates
//! (`fiesta_runtime::scene_build`); the composition, the shape semantics and
//! the hit testing are written here against the authored asset layout.

use std::path::Path;

use bevy::prelude::*;

use fiesta_nif::Nif;
use fiesta_runtime::map_animation::MapAnimations;
use fiesta_runtime::material::MapMaterial;
use fiesta_runtime::scene_build::{build_nif_parts, position_bounds};
use fiesta_runtime::transform_from_matrix;

use super::layout;
use super::MenuRoot;

/// Which authored state one shape belongs to, read from its name.
///
/// - `Login` / `Frame` / `ID`: base, always on
/// - `LoginOver`, `CancelOver`: shown while the pointer hovers the action
/// - `LoginClick`, `CancelClick`: shown while the action is pressed
/// - `ServerNameNor_03` / `ServerNameOver_03`: base/hover of server row 3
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

/// One authored window: its origin on the canvas and its shapes.
#[derive(Clone, Debug, Default)]
pub struct Panel {
    pub file: String,
    pub origin: Vec2,
    pub min: Vec2,
    pub max: Vec2,
    pub shapes: Vec<Shape>,
}

impl Panel {
    /// The action key under a canvas point, topmost shape wins.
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

    /// Bounds of one action key (base and variants together).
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
///
/// `LoginOver` -> (`Login`, Over), `CancelNor` -> (`Cancel`, Base),
/// `ServerNameOver_03` -> (`ServerName_03`, Over), `Frame` -> (`Frame`, Base).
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

/// Spawns one authored panel NIF at `origin` (canvas top-left of the panel).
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
    let (parts, _, _) = build_nif_parts(meshes, materials, images, animations, nif, path, roots, false, false, false);
    let mut panel = Panel {
        file: path.display().to_string(),
        origin,
        ..default()
    };
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = Vec2::splat(f32::NEG_INFINITY);

    for (order, part) in parts.into_iter().enumerate() {
        let (key, state) = shape_key_state(&part.name);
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
                Visibility::Inherited,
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
        assert_eq!(shape_key_state("LoginOver"), ("Login".into(), ShapeState::Over));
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
        // `Normal` must not be eaten by the `Nor` token.
        assert_eq!(
            shape_key_state("ServerConNormal_01"),
            ("ServerCon_01".into(), ShapeState::Base)
        );
        assert_eq!(shape_key_state("Frame"), ("Frame".into(), ShapeState::Base));
    }

    #[test]
    fn hit_testing_prefers_the_topmost_shape() {
        let entity = Entity::PLACEHOLDER;
        let shapes = vec![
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
        ];
        let panel = Panel {
            shapes,
            ..default()
        };
        assert_eq!(panel.hit(Vec2::new(30.0, 30.0)).map(|s| s.key.as_str()), Some("Login"));
        assert_eq!(panel.hit(Vec2::new(90.0, 90.0)).map(|s| s.key.as_str()), Some("Frame"));
        assert!(panel.hit(Vec2::new(200.0, 200.0)).is_none());
    }
}
