//! Scene camera extraction, derived directly from the NIF block table.
//!
//! No assumption from earlier menu work: `extract` scans every block for a
//! `NiCamera`, resolves the owning node from the child lists of every node
//! block, walks the node chain to the root, and reads the authored
//! controllers of the camera chain and of the look-at target. The rail, the
//! aim and the roll are sampled from the keys that are actually present.

use fiesta_nif::{Block, Nif, TransformController};

use crate::map_animation::{block_ref, cycle_controller_time};
use crate::scene_graph::{av_matrix, node_parts};

use bevy::prelude::*;

/// One authored camera of a scene.
pub struct SceneCamera {
    pub name: String,
    pub camera_block: usize,
    pub node: usize,
    /// Node names from the animated camera node up to the scene root.
    pub chain: Vec<String>,
    pub frustum: [f32; 6],
    pub orthographic: bool,
    pub stop: f32,
    pub start: f32,
    pub frequency: f32,
    pub phase: f32,
    pub flags: u16,
    /// Static world transform of the chain above the animated node.
    pub prefix: Mat4,
    /// Static transforms between the animated node and the camera block.
    pub suffix: Mat4,
    pub base_position: Vec3,
    pub rail: Vec<(f32, Vec3)>,
    pub rotation: Quat,
    pub aim: Option<AimRig>,
}

/// The look-at rig of an animated camera node.
pub struct AimRig {
    pub target: usize,
    pub target_name: String,
    /// Static world transform of the target's ancestors.
    pub parent_world: Mat4,
    pub base: Vec3,
    pub keys: Vec<(f32, Vec3)>,
    pub roll_base: f32,
    pub roll: Vec<(f32, f32)>,
    pub start: f32,
    pub stop: f32,
    pub frequency: f32,
    pub phase: f32,
    pub flags: u16,
}

/// One sampled camera pose in NIF space.
pub struct CameraSample {
    pub position: Vec3,
    pub aim: Option<Vec3>,
    pub roll: f32,
}

impl SceneCamera {
    /// Finds the scene camera by scanning every block and node.
    pub fn extract(nif: &Nif) -> Option<Self> {
        let (camera_block, camera) = nif
            .blocks
            .iter()
            .enumerate()
            .find_map(|(index, block)| match block {
                Block::Camera(camera) => Some((index, camera)),
                _ => None,
            })?;

        let parents = parent_table(nif);
        let node = parents[camera_block]?;

        // Chain of blocks from the root down to the camera block.
        let mut chain_blocks = vec![camera_block];
        let mut cursor = Some(node);
        while let Some(index) = cursor {
            chain_blocks.push(index);
            cursor = parents[index];
        }
        chain_blocks.reverse();

        let chain = chain_blocks
            .iter()
            .filter_map(|&index| node_parts(&nif.blocks[index]).map(|(av, _)| av.base.name.clone()))
            .collect();

        // The deepest chain node that owns a transform controller drives
        // the camera (the look-at rig sits on an ancestor of the camera).
        let animated = chain_blocks
            .iter()
            .rev()
            .copied()
            .find(|&index| controller_of(nif, index as i32).is_some());

        // Static matrices: above the animated node (prefix) and between it
        // and the camera block (suffix, including the camera's own AV).
        let mut prefix = Mat4::IDENTITY;
        let mut suffix = Mat4::IDENTITY;
        let mut below = animated.is_none();
        for &index in &chain_blocks {
            if Some(index) == animated {
                below = true;
                continue;
            }
            let local = if index == camera_block {
                av_matrix(&camera.av)
            } else {
                local_of(nif, index)
            };
            if below {
                suffix *= local;
            } else {
                prefix *= local;
            }
        }

        let driver = animated.unwrap_or(node);
        let mut base_position = local_of(nif, driver).w_axis.truncate();
        let mut rail = Vec::new();
        let mut rotation = Quat::IDENTITY;
        let mut aim = None;
        let mut stop = 0.0;
        let mut start = 0.0;
        let mut frequency = 1.0;
        let mut phase = 0.0;
        let mut flags = 0;
        if let Some(controller) = controller_of(nif, driver as i32) {
            stop = controller.base.stop_time;
            start = controller.base.start_time;
            frequency = controller.base.frequency;
            phase = controller.base.phase;
            flags = controller.base.flags;
            match block_ref(nif, controller.interpolator) {
                Some(Block::LookAtInterpolator(look_at)) => {
                    base_position = vec3(look_at.translation);
                    rail = point3_keys(nif, look_at.translation_interpolator);
                    if look_at.look_at >= 0 {
                        aim = Some(AimRig::extract(
                            nif,
                            &parents,
                            look_at.look_at as usize,
                            look_at,
                        ));
                    }
                }
                Some(Block::TransformInterpolator(interpolator)) => {
                    base_position = vec3(interpolator.translation);
                    rail = transform_keys(nif, interpolator.data);
                    rotation = quat(interpolator.rotation);
                }
                _ => {}
            }
        }

        Some(Self {
            name: camera.av.base.name.clone(),
            camera_block,
            node: driver,
            chain,
            frustum: camera.frustum,
            orthographic: camera.orthographic,
            stop,
            start,
            frequency,
            phase,
            flags,
            prefix,
            suffix,
            base_position,
            rail,
            rotation,
            aim,
        })
    }

    /// Number of authored rail keys.
    pub fn rail_len(&self) -> usize {
        self.rail.len()
    }

    /// Samples the authored pose at `time` (NIF space).
    pub fn sample(&self, time: f32) -> CameraSample {
        let t = cycle_controller_time(
            time,
            self.start,
            self.stop,
            self.frequency,
            self.phase,
            self.flags,
        );
        let local = Mat4::from_translation(sample_vec3(&self.rail, self.base_position, t))
            * Mat4::from_quat(self.rotation);
        let position = (self.prefix * local * self.suffix).w_axis.truncate();
        let (aim, roll) = match &self.aim {
            Some(rig) => (
                Some(rig.sample(t)),
                sample_float(&rig.roll, rig.roll_base, t),
            ),
            None => (None, 0.0),
        };
        CameraSample { position, aim, roll }
    }
}

impl AimRig {
    fn extract(
        nif: &Nif,
        parents: &[Option<usize>],
        target: usize,
        look_at: &fiesta_nif::LookAtInterpolator,
    ) -> Self {
        let mut chain = Vec::new();
        let mut cursor = parents[target];
        while let Some(index) = cursor {
            chain.push(index);
            cursor = parents[index];
        }
        let mut parent_world = Mat4::IDENTITY;
        for &index in chain.iter().rev() {
            parent_world *= local_of(nif, index);
        }

        let mut base = local_of(nif, target).w_axis.truncate();
        let mut keys = Vec::new();
        if let Some(controller) = controller_of(nif, target as i32) {
            if let Some(Block::TransformInterpolator(interpolator)) =
                block_ref(nif, controller.interpolator)
            {
                base = vec3(interpolator.translation);
                keys = transform_keys(nif, interpolator.data);
            }
        }
        let (roll_base, roll) = float_keys(nif, look_at.roll_interpolator);

        let controller = controller_of(nif, target as i32);
        Self {
            target,
            target_name: look_at.look_at_name.clone(),
            parent_world,
            base,
            keys,
            roll_base,
            roll,
            start: controller.map(|c| c.base.start_time).unwrap_or(0.0),
            stop: controller.map(|c| c.base.stop_time).unwrap_or(0.0),
            frequency: controller.map(|c| c.base.frequency).unwrap_or(1.0),
            phase: controller.map(|c| c.base.phase).unwrap_or(0.0),
            flags: controller.map(|c| c.base.flags).unwrap_or(0),
        }
    }

    fn sample(&self, time: f32) -> Vec3 {
        let t = cycle_controller_time(
            time,
            self.start,
            self.stop,
            self.frequency,
            self.phase,
            self.flags,
        );
        (self.parent_world * Mat4::from_translation(sample_vec3(&self.keys, self.base, t)))
            .w_axis
            .truncate()
    }
}

/// Parent table over the whole block table (node children -> parent).
fn parent_table(nif: &Nif) -> Vec<Option<usize>> {
    let mut parents = vec![None; nif.blocks.len()];
    for (index, block) in nif.blocks.iter().enumerate() {
        if let Some((_, children)) = node_parts(block) {
            for &child in children {
                if child >= 0 && (child as usize) < parents.len() {
                    parents[child as usize] = Some(index);
                }
            }
        }
    }
    parents
}

fn local_of(nif: &Nif, index: usize) -> Mat4 {
    nif.blocks
        .get(index)
        .and_then(node_parts)
        .map(|(av, _)| av_matrix(av))
        .unwrap_or(Mat4::IDENTITY)
}

fn controller_of(nif: &Nif, target: i32) -> Option<&TransformController> {
    nif.blocks.iter().find_map(|block| match block {
        Block::TransformController(controller) if controller.base.target == target => {
            Some(controller)
        }
        _ => None,
    })
}

fn point3_keys(nif: &Nif, interpolator: i32) -> Vec<(f32, Vec3)> {
    let Some(Block::Point3Interpolator(interpolator)) = block_ref(nif, interpolator) else {
        return Vec::new();
    };
    let Some(Block::PosData(data)) = block_ref(nif, interpolator.data) else {
        return Vec::new();
    };
    data.keys
        .iter()
        .map(|key| (key.time, vec3(key.value)))
        .collect()
}

fn transform_keys(nif: &Nif, data: i32) -> Vec<(f32, Vec3)> {
    let Some(Block::TransformData(data)) = block_ref(nif, data) else {
        return Vec::new();
    };
    data.translations
        .iter()
        .map(|key| (key.time, vec3(key.value)))
        .collect()
}

fn float_keys(nif: &Nif, interpolator: i32) -> (f32, Vec<(f32, f32)>) {
    let Some(Block::FloatInterpolator(interpolator)) = block_ref(nif, interpolator) else {
        return (0.0, Vec::new());
    };
    let keys = match block_ref(nif, interpolator.data) {
        Some(Block::FloatData(data)) => data
            .keys
            .iter()
            .map(|key| (key.time, key.value))
            .collect(),
        _ => Vec::new(),
    };
    (interpolator.value, keys)
}

/// Linear sample of `(time, Vec3)` keys with a base fallback.
pub fn sample_vec3(keys: &[(f32, Vec3)], base: Vec3, time: f32) -> Vec3 {
    if keys.is_empty() {
        return base;
    }
    if time <= keys[0].0 {
        return keys[0].1;
    }
    for pair in keys.windows(2) {
        let (t0, v0) = pair[0];
        let (t1, v1) = pair[1];
        if time <= t1 {
            if (t1 - t0).abs() < 1e-6 {
                return v1;
            }
            return v0 + (v1 - v0) * ((time - t0) / (t1 - t0)).clamp(0.0, 1.0);
        }
    }
    keys.last().map(|(_, value)| *value).unwrap_or(base)
}

/// Linear sample of `(time, f32)` keys with a base fallback.
pub fn sample_float(keys: &[(f32, f32)], base: f32, time: f32) -> f32 {
    if keys.is_empty() {
        return base;
    }
    if time <= keys[0].0 {
        return keys[0].1;
    }
    for pair in keys.windows(2) {
        let (t0, v0) = pair[0];
        let (t1, v1) = pair[1];
        if time <= t1 {
            if (t1 - t0).abs() < 1e-6 {
                return v1;
            }
            return v0 + (v1 - v0) * ((time - t0) / (t1 - t0)).clamp(0.0, 1.0);
        }
    }
    keys.last().map(|(_, value)| *value).unwrap_or(base)
}

fn vec3(value: fiesta_nif::Vec3) -> Vec3 {
    Vec3::new(value.x, value.y, value.z)
}

/// NIF stores rotation quaternions as `(w, x, y, z)`; FLT_MAX sentinels mean
/// "no rotation" and fall back to identity.
fn quat(value: [f32; 4]) -> Quat {
    if value.iter().all(|v| v.is_finite() && v.abs() < 1e6) {
        Quat::from_xyzw(value[1], value[2], value[3], value[0]).normalize()
    } else {
        Quat::IDENTITY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_sampling_interpolates_and_clamps() {
        let keys = vec![(0.0, Vec3::ZERO), (10.0, Vec3::new(100.0, 0.0, 0.0))];
        assert_eq!(sample_vec3(&keys, Vec3::ZERO, 5.0).x, 50.0);
        assert_eq!(sample_vec3(&keys, Vec3::ZERO, 12.0).x, 100.0);
        assert_eq!(sample_vec3(&keys, Vec3::ZERO, -1.0).x, 0.0);
        assert_eq!(sample_float(&[], 0.25, 3.0), 0.25);
    }

    #[test]
    fn quaternion_is_wxyz() {
        let rotation = quat([1.0, 0.0, 0.0, 0.0]);
        assert_eq!(rotation, Quat::IDENTITY);
    }
}
