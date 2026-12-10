//! Gameplay collision over the authored `NiCollisionData` volumes.
//!
//! `scene_build` converts every authored bounding volume into a root-space
//! AABB. This module is the handoff to gameplay: point, segment and sphere
//! movement queries use exactly those authored bounds.

use bevy::prelude::Vec3;
use fiesta_nif::{Nif, PropagationMode};

use crate::scene_build::{collect_collision_volumes, CollisionError, CollisionVolume};

#[derive(Clone, Debug, Default)]
pub struct CollisionWorld {
    pub volumes: Vec<CollisionVolume>,
    /// Authored modes that have no faithful shape consumer (`USE_TRI`,
    /// `USE_NIBOUND`, unknown values, or an OBB that did not survive the
    /// transform). They are never silently converted to AABBs.
    pub errors: Vec<CollisionError>,
    /// Counted non-error decisions from the collection pass.
    pub skips: crate::scene_build::CollisionSkips,
    /// `USE_OBB` volumes derived from target geometry bounds because the block
    /// carried no authored bounding volume.
    pub derived_obb: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct CollisionHit {
    pub index: usize,
    pub point: Vec3,
    pub normal: Vec3,
    /// Fraction of the swept segment at which the hit occurred.
    pub time: f32,
    /// Authored `NiCollisionData.propagation`; gameplay uses
    /// `PropagationMode::propagates` to decide whether the event bubbles up.
    pub propagation: PropagationMode,
}

#[derive(Clone, Copy, Debug)]
pub struct SphereMove {
    pub position: Vec3,
    pub hit: Option<CollisionHit>,
}

/// Minimal gameplay body (player or prop) moved through the authored world.
///
/// Authored `UserPropBuffer` values stay in [`crate::nif_extras::PhysicsProps`]
/// as data. Only `Disable_Collisions` has a measured collision consumer today;
/// mass, friction, elasticity, unyielding and phantom have no movement
/// consumer, so the body does not pretend to carry them.
#[derive(Clone, Copy, Debug)]
pub struct CollisionBody {
    pub position: Vec3,
    pub radius: f32,
}

impl CollisionBody {
    pub fn new(position: Vec3, radius: f32) -> Self {
        Self { position, radius }
    }

    pub fn move_by(&mut self, world: &CollisionWorld, delta: Vec3) -> Option<CollisionHit> {
        let moved = world.move_sphere(self.position, self.radius, delta);
        self.position = moved.position;
        moved.hit
    }
}

impl CollisionWorld {
    pub fn new(volumes: Vec<CollisionVolume>) -> Self {
        Self {
            volumes,
            errors: Vec::new(),
            skips: crate::scene_build::CollisionSkips::default(),
            derived_obb: 0,
        }
    }

    /// Build the query from the already-extracted scene volumes.
    pub fn from_nif(nif: &Nif, worlds: &[Option<bevy::prelude::Mat4>]) -> Self {
        let collection = collect_collision_volumes(nif, worlds);
        Self {
            volumes: collection.volumes,
            errors: collection.errors,
            skips: collection.skips,
            derived_obb: collection.derived_obb,
        }
    }

    /// Build the query in Bevy world space. `GAME-006` queries this form;
    /// volumes are converted exactly once through the NIF-P11.0 frame.
    pub fn from_nif_framed(nif: &Nif, worlds: &[Option<bevy::prelude::Mat4>]) -> Self {
        let collection = collect_collision_volumes(nif, worlds);
        Self {
            volumes: collection
                .volumes
                .into_iter()
                .map(CollisionVolume::to_bevy)
                .collect(),
            errors: collection.errors,
            skips: collection.skips,
            derived_obb: collection.derived_obb,
        }
    }

    pub fn bounds(&self, index: usize) -> Option<CollisionVolume> {
        self.volumes.get(index).copied()
    }

    /// Deterministic summary of every collection decision.
    pub fn trace(&self) -> String {
        format!(
            "collision: volumes={} derived-obb={} errors={} skips: no-bv={} missing-world={} disabled={} no-test={} half-space={}",
            self.volumes.len(),
            self.derived_obb,
            self.errors.len(),
            self.skips.no_bounding_volume,
            self.skips.missing_world,
            self.skips.disabled,
            self.skips.no_test,
            self.skips.half_space,
        )
    }

    pub fn point(&self, point: Vec3) -> Option<usize> {
        crate::scene_build::collision_at(&self.volumes, point)
    }

    /// Closest authored AABB hit by a segment.
    pub fn sweep(&self, from: Vec3, to: Vec3) -> Option<CollisionHit> {
        sweep_volumes(&self.volumes, from, to, Vec3::ZERO)
    }

    /// Move a sphere from `position` by `delta`, removing the velocity
    /// component into each contacted surface and keeping the tangential
    /// remainder. Up to four contacts are resolved per call. A segment that
    /// starts inside a volume reports no hit for that volume (see
    /// [`CollisionVolume::sweep`]); the caller owns the push-out.
    pub fn move_sphere(&self, position: Vec3, radius: f32, delta: Vec3) -> SphereMove {
        let radius = radius.max(0.0);
        let mut current = position;
        let mut remaining = delta;
        let mut first_hit = None;
        for _ in 0..4 {
            if remaining.length_squared() <= 1.0e-12 {
                break;
            }
            let Some(hit) = sweep_volumes(
                &self.volumes,
                current,
                current + remaining,
                Vec3::splat(radius),
            ) else {
                current += remaining;
                break;
            };
            if first_hit.is_none() {
                first_hit = Some(hit);
            }
            let contact = current + remaining * hit.time;
            let into_surface = remaining.dot(hit.normal);
            if into_surface >= -1.0e-6 {
                // Tangential or leaving contact: nothing left to remove.
                current = contact;
                break;
            }
            let slide = remaining - hit.normal * into_surface;
            if slide.length_squared() <= 1.0e-10 {
                current = contact;
                break;
            }
            // Step off the surface so the next sweep does not re-enter the
            // same volume at t=0 while moving tangentially.
            current = contact + hit.normal * 1.0e-4;
            remaining = slide;
        }
        SphereMove {
            position: current,
            hit: first_hit,
        }
    }
}

fn sweep_volumes(
    volumes: &[CollisionVolume],
    from: Vec3,
    to: Vec3,
    expand: Vec3,
) -> Option<CollisionHit> {
    let mut best: Option<(usize, f32, Vec3, Vec3, PropagationMode)> = None;
    for (index, volume) in volumes.iter().enumerate() {
        if let Some((enter, point, normal)) = volume.sweep(from, to, expand) {
            if best.map(|(_, t, _, _, _)| enter < t).unwrap_or(true) {
                best = Some((index, enter, point, normal, volume.propagation));
            }
        }
    }
    best.map(|(index, time, point, normal, propagation)| CollisionHit {
        index,
        point,
        normal,
        time,
        propagation,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_volume() -> CollisionVolume {
        CollisionVolume {
            min: Vec3::splat(-1.0),
            max: Vec3::splat(1.0),
            mode: fiesta_nif::CollisionMode::UseAbv,
            propagation: PropagationMode::OnSuccess,
            obb: None,
        }
    }

    #[test]
    fn framed_volume_converts_through_the_unique_frame() {
        let authored = CollisionVolume {
            min: Vec3::new(1.0, 2.0, 3.0),
            max: Vec3::new(4.0, 5.0, 6.0),
            mode: fiesta_nif::CollisionMode::UseAbv,
            propagation: PropagationMode::OnSuccess,
            obb: None,
        };
        let bevy = authored.to_bevy();
        assert!((bevy.min - Vec3::new(1.0, 3.0, -5.0)).length() < 1e-5);
        assert!((bevy.max - Vec3::new(4.0, 6.0, -2.0)).length() < 1e-5);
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
    fn sphere_slides_along_a_contact_plane() {
        let world = CollisionWorld::new(vec![box_volume()]);
        let moved = world.move_sphere(
            Vec3::new(-3.0, 0.0, 0.0),
            0.5,
            Vec3::new(4.0, 0.0, 2.0),
        );
        let hit = moved.hit.expect("side hit");
        assert!((hit.normal.x + 1.0).abs() < 1.0e-5);
        assert!((moved.position.x + 1.5).abs() < 1.0e-3);
        // The z component is tangential and survives the contact.
        assert!((moved.position.z - 2.75).abs() < 1.0e-3);
    }

    #[test]
    fn sweep_starting_inside_has_no_degenerate_hit() {
        let world = CollisionWorld::new(vec![box_volume()]);
        assert!(world.sweep(Vec3::ZERO, Vec3::new(0.0, 0.0, 3.0)).is_none());
    }

    #[test]
    fn gameplay_body_only_carries_measured_state() {
        let body = CollisionBody::new(Vec3::ZERO, 0.5);
        assert_eq!(body.position, Vec3::ZERO);
        assert_eq!(body.radius, 0.5);
    }
}

