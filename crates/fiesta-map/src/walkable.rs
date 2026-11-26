//! Sparse spatial index of walkable triangles baked from ground NIFs.
//!
//! The HTD only describes the heightmap terrain. Fiesta's stairs, bridges,
//! platforms and fountain rims are separate `GroundObject` NIF meshes that sit
//! above it. This index rasterises their upward-facing triangles once at load
//! time so the player can stand on them instead of falling through.
//!
//! Coordinates are Bevy world space: `x` and `z` are the ground plane, `y` is
//! height. A triangle is indexed into every grid cell its XZ bounding box
//! touches; `height_at` then resolves the exact surface height with a
//! barycentric test, so grid size affects lookup cost, not precision.

use std::collections::HashMap;

/// A roughly horizontal triangle in world space.
#[derive(Clone, Copy, Debug)]
struct Triangle {
    a: [f32; 3],
    b: [f32; 3],
    c: [f32; 3],
}

/// Determinant epsilon for the barycentric test in world units.
const DENOM_EPS: f32 = 1e-9;
/// Barycentric slack so points exactly on an edge still count.
const EDGE_EPS: f32 = 1e-4;
/// Minimum upward component of a triangle normal to count as walkable.
/// `0.55` keeps stair treads and gentle ramps, drops walls and setzstufen.
const MIN_UP: f32 = 0.55;

/// Sparse 2D grid of walkable surfaces. Create once per map, add triangles,
/// then query with [`WalkableGround::height_at`].
#[derive(Clone, Debug)]
pub struct WalkableGround {
    cell_size: f32,
    tris: Vec<Triangle>,
    cells: HashMap<(i32, i32), Vec<u32>>,
    rejected: usize,
}

impl Default for WalkableGround {
    fn default() -> Self {
        Self::new(50.0)
    }
}

impl WalkableGround {
    pub fn new(cell_size: f32) -> Self {
        // NIF-only maps have no INI/HTD and report a zero block size. A tiny
        // cell would explode the raster loop, so fall back to the standard
        // Fiesta terrain block of 50 units.
        let cell_size = if cell_size.is_finite() && cell_size >= 1.0 {
            cell_size
        } else {
            50.0
        };
        Self {
            cell_size,
            tris: Vec::new(),
            cells: HashMap::new(),
            rejected: 0,
        }
    }

    pub fn triangle_count(&self) -> usize {
        self.tris.len()
    }

    pub fn cell_count(&self) -> usize {
        self.cells.len()
    }

    pub fn rejected_count(&self) -> usize {
        self.rejected
    }

    /// Adds a triangle when it is big enough and faces mostly upward.
    /// Returns `true` when it was indexed.
    pub fn add_triangle(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> bool {
        let ux = b[0] - a[0];
        let uy = b[1] - a[1];
        let uz = b[2] - a[2];
        let vx = c[0] - a[0];
        let vy = c[1] - a[1];
        let vz = c[2] - a[2];
        let nx = uy * vz - uz * vy;
        let ny = uz * vx - ux * vz;
        let nz = ux * vy - uy * vx;
        let len = (nx * nx + ny * ny + nz * nz).sqrt();
        if len < DENOM_EPS {
            return false;
        }
        // Winding can be either way; only the absolute up component matters.
        if (ny / len).abs() < MIN_UP {
            return false;
        }

        let index = self.tris.len() as u32;
        self.tris.push(Triangle { a, b, c });

        let min_x = a[0].min(b[0]).min(c[0]);
        let max_x = a[0].max(b[0]).max(c[0]);
        let min_z = a[2].min(b[2]).min(c[2]);
        let max_z = a[2].max(b[2]).max(c[2]);
        let cx0 = (min_x / self.cell_size).floor() as i32;
        let cx1 = (max_x / self.cell_size).floor() as i32;
        let cz0 = (min_z / self.cell_size).floor() as i32;
        let cz1 = (max_z / self.cell_size).floor() as i32;
        let span_x = (cx1 as i64 - cx0 as i64).unsigned_abs();
        let span_z = (cz1 as i64 - cz0 as i64).unsigned_abs();
        if !(a[0].is_finite() && a[2].is_finite() && b[0].is_finite() && b[2].is_finite()
            && c[0].is_finite() && c[2].is_finite())
            || span_x > 20_000
            || span_z > 20_000
        {
            self.rejected += 1;
            return false;
        }
        for cz in cz0..=cz1 {
            for cx in cx0..=cx1 {
                self.cells.entry((cx, cz)).or_default().push(index);
            }
        }
        true
    }

    /// Highest walkable surface height at `(x, z)`, linearly interpolated on
    /// the covering triangle. `None` when no ground triangle covers the
    /// point, in which case the caller falls back to the HTD height.
    pub fn height_at(&self, x: f32, z: f32) -> Option<f32> {
        self.height_at_below(x, z, f32::MAX)
    }

    /// Like [`WalkableGround::height_at`], but ignores surfaces above
    /// `max_height`. This is what makes underpasses work: a player standing
    /// below a bridge gets the ground, not the bridge deck. Callers pass
    /// `feet + a small tolerance` so stair treads still count.
    pub fn height_at_below(&self, x: f32, z: f32, max_height: f32) -> Option<f32> {
        let key = (
            (x / self.cell_size).floor() as i32,
            (z / self.cell_size).floor() as i32,
        );
        let candidates = self.cells.get(&key)?;
        let mut best: Option<f32> = None;
        for &index in candidates {
            let Some(tri) = self.tris.get(index as usize) else {
                continue;
            };
            if let Some(height) = triangle_height(tri, x, z) {
                if height <= max_height && best.map_or(true, |current| height > current) {
                    best = Some(height);
                }
            }
        }
        best
    }
}

/// Barycentric interpolation of `y` over the XZ projection of a triangle.
fn triangle_height(tri: &Triangle, x: f32, z: f32) -> Option<f32> {
    let [ax, ay, az] = tri.a;
    let [bx, by, bz] = tri.b;
    let [cx, cy, cz] = tri.c;
    let denom = (bz - cz) * (ax - cx) + (cx - bx) * (az - cz);
    if denom.abs() < DENOM_EPS {
        return None;
    }
    let wa = ((bz - cz) * (x - cx) + (cx - bx) * (z - cz)) / denom;
    let wb = ((cz - az) * (x - cx) + (ax - cx) * (z - cz)) / denom;
    let wc = 1.0 - wa - wb;
    if wa < -EDGE_EPS || wb < -EDGE_EPS || wc < -EDGE_EPS {
        return None;
    }
    Some(wa * ay + wb * by + wc * cy)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(y: f32) -> [[f32; 3]; 3] {
        [[0.0, y, 0.0], [100.0, y, 0.0], [0.0, y, 100.0]]
    }

    #[test]
    fn flat_triangle_is_walkable_and_interpolated() {
        let mut ground = WalkableGround::new(50.0);
        let [a, b, c] = flat(250.0);
        assert!(ground.add_triangle(a, b, c));
        assert_eq!(ground.height_at(10.0, 10.0), Some(250.0));
        assert_eq!(ground.height_at(50.0, 50.0), Some(250.0));
    }

    #[test]
    fn point_outside_triangle_returns_none() {
        let mut ground = WalkableGround::new(50.0);
        let [a, b, c] = flat(100.0);
        ground.add_triangle(a, b, c);
        // Inside the cell bbox but outside the triangle's hypotenuse.
        assert_eq!(ground.height_at(90.0, 90.0), None);
        assert_eq!(ground.height_at(-10.0, -10.0), None);
    }

    #[test]
    fn vertical_wall_is_rejected() {
        let mut ground = WalkableGround::new(50.0);
        let added = ground.add_triangle(
            [0.0, 0.0, 0.0],
            [0.0, 300.0, 0.0],
            [100.0, 0.0, 0.0],
        );
        assert!(!added);
        assert_eq!(ground.triangle_count(), 0);
    }

    #[test]
    fn sloping_surface_interpolates_height() {
        let mut ground = WalkableGround::new(50.0);
        ground.add_triangle(
            [0.0, 0.0, 0.0],
            [100.0, 100.0, 0.0],
            [0.0, 0.0, 100.0],
        );
        // Height rises with the weight of vertex b (x/100).
        let h = ground.height_at(25.0, 25.0).unwrap();
        assert!((h - 25.0).abs() < 1e-3, "height was {h}");
        let h = ground.height_at(50.0, 0.0).unwrap();
        assert!((h - 50.0).abs() < 1e-3, "height was {h}");
    }

    #[test]
    fn overlapping_layers_take_the_highest() {
        let mut ground = WalkableGround::new(50.0);
        for y in [100.0, 400.0, 250.0] {
            let [a, b, c] = flat(y);
            ground.add_triangle(a, b, c);
        }
        assert_eq!(ground.height_at(10.0, 10.0), Some(400.0));
        // A player at ~150 only sees the layers at or below that height,
        // so the bridge deck above them is ignored.
        assert_eq!(ground.height_at_below(10.0, 10.0, 160.0), Some(100.0));
        assert_eq!(ground.height_at_below(10.0, 10.0, 300.0), Some(250.0));
    }

    #[test]
    fn zero_or_bad_cell_size_falls_back_to_50() {
        let mut ground = WalkableGround::new(0.0);
        let [a, b, c] = flat(10.0);
        ground.add_triangle(a, b, c);
        assert_eq!(ground.height_at(10.0, 10.0), Some(10.0));
        assert!(ground.cell_count() > 1, "cell size should be 50, not 0.001");
        assert_eq!(WalkableGround::new(f32::NAN).cell_count(), 0);
    }

    #[test]
    fn large_triangle_is_indexed_across_cells() {
        let mut ground = WalkableGround::new(50.0);
        ground.add_triangle(
            [0.0, 10.0, 0.0],
            [300.0, 10.0, 0.0],
            [0.0, 10.0, 300.0],
        );
        assert_eq!(ground.height_at(250.0, 10.0), Some(10.0));
        assert!(ground.cell_count() > 1);
    }
}
