//! Gameplay collision over the authored `NiCollisionData` volumes.
//!
//! `scene_build` converts every authored bounding volume into a root-space
//! AABB. This module is the handoff to gameplay: point, segment and sphere
//! movement queries use exactly those authored bounds.

use bevy::prelude::Vec3;
use fiesta_nif::Nif;

use crate::scene_build::{collect_collision_volumes, CollisionVolume};

#[derive(Clone, Debug, Default)]
pub struct CollisionWorld {
    pub volumes: Vec<CollisionVolume>,
}

#[derive(Clone, Copy, Debug)]
pub struct CollisionHit {
    pub index: usize,
    pub point: Vec3,
    pub normal: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct SphereMove {
    pub position: Vec3,
    pub hit: Option<CollisionHit>,
}

/// Minimal gameplay body (player or prop) moved through the authored world.
#[derive(Clone, Copy, Debug)]
pub struct CollisionBody {
    pub position: Vec3,
    pub radius: f32,
    /// Authored `UserPropBuffer` physics hints, carried for the gameplay layer.
    pub mass: Option<f32>,
    pub friction: Option<f32>,
    pub elasticity: Option<f32>,
    pub unyielding: Option<bool>,
    pub phantom: Option<bool>,
}

impl CollisionBody {
    pub fn new(position: Vec3, radius: f32) -> Self {
        Self {
            position,
            radius,
            mass: None,
            friction: None,
            elasticity: None,
            unyielding: None,
            phantom: None,
        }
    }

    pub fn with_physics(mut self, props: &crate::nif_extras::PhysicsProps) -> Self {
        self.mass = props.mass;
        self.friction = props.friction;
        self.elasticity = props.elasticity;
        self.unyielding = props.unyielding;
        self.phantom = props.phantom;
        self
    }

    pub fn move_by(&mut self, world: &CollisionWorld, delta: Vec3) -> Option<CollisionHit> {
        let moved = world.move_sphere(self.position, self.radius, delta);
        self.position = moved.position;
        moved.hit
    }
}

impl CollisionWorld {
    pub fn new(volumes: Vec<CollisionVolume>) -> Self {
        Self { volumes }
    }

    /// Build the query from the already-extracted scene volumes.
    pub fn from_nif(nif: &Nif, worlds: &[Option<bevy::prelude::Mat4>]) -> Self {
        Self::new(collect_collision_volumes(nif, worlds))
    }

    pub fn bounds(&self, index: usize) -> Option<CollisionVolume> {
        self.volumes.get(index).copied()
    }

    pub fn point(&self, point: Vec3) -> Option<usize> {
        crate::scene_build::collision_at(&self.volumes, point)
    }

    /// Closest authored AABB hit by a segment.
    pub fn sweep(&self, from: Vec3, to: Vec3) -> Option<CollisionHit> {
        sweep_volumes(&self.volumes, from, to, Vec3::ZERO)
    }

    /// Move a sphere from `position` by `delta`, stopping it at the first
    /// authored surface and removing the velocity component into that surface.
    pub fn move_sphere(&self, position: Vec3, radius: f32, delta: Vec3) -> SphereMove {
        let radius = radius.max(0.0);
        if let Some(hit) = sweep_volumes(
            &self.volumes,
            position,
            position + delta,
            Vec3::splat(radius),
        ) {
            let corrected = position + (hit.point - position).clamp_length_max(delta.length());
            SphereMove {
                position: corrected,
                hit: Some(hit),
            }
        } else {
            SphereMove {
                position: position + delta,
                hit: None,
            }
        }
    }
}

fn sweep_volumes(
    volumes: &[CollisionVolume],
    from: Vec3,
    to: Vec3,
    expand: Vec3,
) -> Option<CollisionHit> {
    let direction = to - from;
    let mut best: Option<(usize, f32, Vec3, Vec3)> = None;
    for (index, volume) in volumes.iter().enumerate() {
        let min = volume.min - expand;
        let max = volume.max + expand;
        let mut enter = 0.0f32;
        let mut exit = 1.0f32;
        let mut normal = Vec3::ZERO;
        let mut hit = true;
        for axis in 0..3 {
            let origin = from[axis];
            let delta = direction[axis];
            if delta.abs() < 1.0e-9 {
                if origin < min[axis] || origin > max[axis] {
                    hit = false;
                    break;
                }
                continue;
            }
            let mut t0 = (min[axis] - origin) / delta;
            let mut t1 = (max[axis] - origin) / delta;
            let mut axis_normal = -Vec3::from_array([
                (axis == 0) as u8 as f32,
                (axis == 1) as u8 as f32,
                (axis == 2) as u8 as f32,
            ]);
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
                axis_normal = -axis_normal;
            }
            if t0 > enter {
                enter = t0;
                normal = axis_normal;
            }
            exit = exit.min(t1);
            if enter > exit {
                hit = false;
                break;
            }
        }
        if hit && enter <= exit && (0.0..=1.0).contains(&enter) {
            if best.map(|(_, t, _, _)| enter < t).unwrap_or(true) {
                best = Some((index, enter, from + direction * enter, normal));
            }
        }
    }
    best.map(|(index, _, point, normal)| CollisionHit {
        index,
        point,
        normal,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_volume() -> CollisionVolume {
        CollisionVolume {
            min: Vec3::splat(-1.0),
            max: Vec3::splat(1.0),
        }
    }

    #[test]
    fn authored_bounds_answer_point_and_sweep_queries() {
        let world = CollisionWorld::new(vec![box_volume()]);
        assert_eq!(world.bounds(0), Some(box_volume()));
        assert_eq!(world.point(Vec3::ZERO), Some(0));
        let hit = world
            .sweep(Vec3::new(0.0, 0.0, -3.0), Vec3::new(0.0, 0.0, 3.0))
            .expect("segment hit");
        assert_eq!(hit.index, 0);
        assert!((hit.point.z + 1.0).abs() < 1.0e-5);
        assert!((hit.normal.z + 1.0).abs() < 1.0e-5);
    }

    #[test]
    fn real_map_collision_query_returns_authored_bounds() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping map collision test");
            return;
        };
        let path = std::path::PathBuf::from(root).join("resmap/field/EldPriDn01/CENTER_HALL3.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping map collision test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("map NIF parses");
        let mut worlds = vec![None; nif.blocks.len()];
        let mut vertex_modes = vec![None; nif.blocks.len()];
        crate::scene_build::collect_worlds(
            &nif,
            0,
            bevy::prelude::Mat4::IDENTITY,
            None,
            &std::collections::HashSet::new(),
            &mut worlds,
            &mut vertex_modes,
        );
        let world = CollisionWorld::from_nif(&nif, &worlds);
        assert!(!world.volumes.is_empty());
        let bounds = world.bounds(0).expect("first authored volume");
        let center = (bounds.min + bounds.max) * 0.5;
        assert_eq!(world.bounds(0), Some(bounds));
        assert!(world.point(center).is_some());
    }

    #[test]
    fn sphere_stops_at_the_authored_volume() {
        let world = CollisionWorld::new(vec![box_volume()]);
        let moved = world.move_sphere(Vec3::new(0.0, 0.0, -3.0), 0.5, Vec3::new(0.0, 0.0, 4.0));
        assert!(moved.hit.is_some());
        assert!((moved.position.z + 1.5).abs() < 1.0e-5);
        assert_eq!(world.point(moved.position), None);
    }

    #[test]
    fn gameplay_body_collides_with_the_authored_volume() {
        let world = CollisionWorld::new(vec![box_volume()]);
        let mut body = CollisionBody::new(Vec3::new(0.0, 0.0, -3.0), 0.25);
        let hit = body
            .move_by(&world, Vec3::new(0.0, 0.0, 4.0))
            .expect("body hit");
        assert_eq!(hit.index, 0);
        assert!((body.position.z + 1.25).abs() < 1.0e-5);
    }

    #[test]
    fn gameplay_body_carries_authored_physics_props() {
        let props = crate::nif_extras::PhysicsProps {
            mass: Some(2.5),
            friction: Some(0.6),
            elasticity: Some(0.3),
            unyielding: Some(true),
            phantom: Some(false),
            ..Default::default()
        };
        let body = CollisionBody::new(Vec3::ZERO, 0.5).with_physics(&props);
        assert_eq!(body.mass, Some(2.5));
        assert_eq!(body.friction, Some(0.6));
        assert_eq!(body.elasticity, Some(0.3));
        assert_eq!(body.unyielding, Some(true));
        assert_eq!(body.phantom, Some(false));
    }
}
