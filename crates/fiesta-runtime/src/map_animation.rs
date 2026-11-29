//! Map animation data and evaluation (F3.3).
//!
//! Bevy handles and components live here, but no gameplay systems: morph,
//! UV, alpha and node tracks are built by the map scene in the game crate and
//! evaluated from this typed resource. No file format is read here.

use std::sync::Arc;

use bevy::prelude::*;
use fiesta_nif::{Block, BlockRef, Nif, TimeController};

use crate::material::MapMaterial;
use crate::skin::SkinPart;

#[derive(Resource, Default)]
pub struct MapAnimations {
    pub morphs: Vec<MapMorph>,
    pub uvs: Vec<MapUvAnimation>,
    pub alphas: Vec<MapAlphaAnimation>,
    pub nodes: Vec<MapNodeInstance>,
}

pub struct MapMorph {
    pub mesh: Handle<Mesh>,
    pub base_positions: Vec<[f32; 3]>,
    pub targets: Vec<Vec<[f32; 3]>>,
    pub tracks: Vec<FloatTrack>,
}

pub struct MapUvAnimation {
    pub material: Handle<MapMaterial>,
    pub operation: u32,
    pub track: FloatTrack,
}

/// `NiAlphaController` drives a material's alpha over time.
pub struct MapAlphaAnimation {
    pub material: Handle<MapMaterial>,
    pub track: FloatTrack,
}

/// One spawned prop instance whose node hierarchy is animated.
pub struct MapNodeInstance {
    pub path: String,
    pub placement: Mat4,
    pub rigid: Vec<(Entity, usize)>,
    pub skinned: Vec<SkinnedInstancePart>,
    pub animation: Arc<NodeAnimation>,
}

pub struct SkinnedInstancePart {
    pub mesh: Handle<Mesh>,
    pub skin: SkinPart,
    pub base_positions: Vec<[f32; 3]>,
    pub base_normals: Vec<[f32; 3]>,
}

/// Node hierarchy and transform tracks for a single NIF.
pub struct NodeAnimation {
    pub parents: Vec<Option<usize>>,
    pub children: Vec<Vec<usize>>,
    pub locals: Vec<Mat4>,
    pub tracks: Vec<NodeTrack>,
}

/// One `NiTransformController` bound to a node.
pub struct NodeTrack {
    pub node: usize,
    pub base_translation: Vec3,
    pub base_rotation: Quat,
    pub base_scale: f32,
    pub translations: Vec<fiesta_nif::Vec3Key>,
    pub rotations: Vec<fiesta_nif::QuatKey>,
    pub euler_rotations: Vec<Vec<fiesta_nif::FloatKey>>,
    pub scales: Vec<fiesta_nif::FloatKey>,
    pub start_time: f32,
    pub stop_time: f32,
    pub frequency: f32,
    pub phase: f32,
    /// `NiTimeController.flags`: 0x2 reverse, 0x4 clamp, default loop.
    pub cycle_flags: u16,
}

pub struct NodeGraph {
    pub parents: Vec<Option<usize>>,
    pub children: Vec<Vec<usize>>,
    pub locals: Vec<Mat4>,
    pub nodes: Vec<bool>,
}

impl NodeTrack {
    pub fn sample(&self, time: f32) -> Mat4 {
        let t = cycle_controller_time(
            time,
            self.start_time,
            self.stop_time,
            self.frequency,
            self.phase,
            self.cycle_flags,
        );
        let translation = if self.translations.is_empty() {
            self.base_translation
        } else {
            crate::skin::eval_vec3_keys(&self.translations, t)
        };
        let rotation = if !self.rotations.is_empty() {
            crate::skin::eval_quat_keys(&self.rotations, t)
        } else if self.euler_rotations.len() >= 3 {
            let x = crate::skin::eval_float_keys(&self.euler_rotations[0], t);
            let y = crate::skin::eval_float_keys(&self.euler_rotations[1], t);
            let z = crate::skin::eval_float_keys(&self.euler_rotations[2], t);
            Quat::from_euler(EulerRot::XYZ, x, y, z)
        } else {
            self.base_rotation
        };
        let scale = if self.scales.is_empty() {
            self.base_scale
        } else {
            crate::skin::eval_float_keys(&self.scales, t)
        };
        Mat4::from_scale_rotation_translation(
            Vec3::splat(crate::skin::sane_scale(scale)),
            rotation,
            translation,
        )
    }
}

impl NodeAnimation {
    pub fn worlds(&self, time: f32) -> Vec<Mat4> {
        let mut locals = self.locals.clone();
        for track in &self.tracks {
            locals[track.node] = track.sample(time);
        }

        let mut worlds = vec![Mat4::IDENTITY; locals.len()];
        for (index, parent) in self.parents.iter().enumerate() {
            if parent.is_none() && index < locals.len() {
                self.walk(index, Mat4::IDENTITY, &locals, &mut worlds);
            }
        }
        worlds
    }

    fn walk(&self, index: usize, parent: Mat4, locals: &[Mat4], worlds: &mut [Mat4]) {
        let Some(local) = locals.get(index) else {
            return;
        };
        let world = parent * *local;
        worlds[index] = world;
        for &child in self.children.get(index).map(Vec::as_slice).unwrap_or(&[]) {
            self.walk(child, world, locals, worlds);
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct FloatTrack {
    pub keys: Vec<(f32, f32)>,
    pub start_time: f32,
    pub stop_time: f32,
    pub frequency: f32,
    pub phase: f32,
    pub cycle_flags: u16,
}

impl FloatTrack {
    pub fn from_interpolator(
        nif: &Nif,
        interpolator: BlockRef,
        base: &TimeController,
    ) -> Option<Self> {
        let (keys, value) = match block_ref(nif, interpolator)? {
            Block::FloatInterpolator(interpolator) => {
                let keys = match block_ref(nif, interpolator.data) {
                    Some(Block::FloatData(data)) => {
                        data.keys.iter().map(|key| (key.time, key.value)).collect()
                    }
                    _ => Vec::new(),
                };
                (keys, interpolator.value)
            }
            _ => return None,
        };
        let keys = if keys.is_empty() {
            vec![(0.0, value)]
        } else {
            keys
        };
        Some(Self {
            keys,
            start_time: base.start_time,
            stop_time: base.stop_time,
            frequency: base.frequency,
            phase: base.phase,
            cycle_flags: base.flags,
        })
    }

    pub fn eval(&self, time: f32) -> f32 {
        if self.keys.is_empty() {
            return 0.0;
        }
        let t = cycle_controller_time(
            time,
            self.start_time,
            self.stop_time,
            self.frequency,
            self.phase,
            self.cycle_flags,
        );
        if t <= self.keys[0].0 {
            return self.keys[0].1;
        }
        for pair in self.keys.windows(2) {
            let (t0, v0) = pair[0];
            let (t1, v1) = pair[1];
            if t <= t1 {
                if (t1 - t0).abs() > 1e-6 {
                    return v0 + (v1 - v0) * ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
                }
                return v1;
            }
        }
        self.keys.last().map(|key| key.1).unwrap_or(0.0)
    }
}

/// Index into a NIF block table. Negative references are absent.
pub fn block_ref(nif: &Nif, index: i32) -> Option<&Block> {
    if index < 0 {
        None
    } else {
        nif.blocks.get(index as usize)
    }
}

/// Gamebryo controller cycle: 0x2 reverse (ping-pong), 0x4 clamp, otherwise
/// loop. Both rail and look-at target use 0x000c (active + clamp) so they end
/// together at `stop_time` instead of restarting (D0083).
pub fn cycle_controller_time(
    time: f32,
    start_time: f32,
    stop_time: f32,
    frequency: f32,
    phase: f32,
    flags: u16,
) -> f32 {
    let mut t = time * frequency.max(1e-6) + phase;
    let span = stop_time - start_time;
    if span > 1e-6 {
        if flags & 0x0004 != 0 {
            t = t.clamp(start_time, stop_time);
        } else if flags & 0x0002 != 0 {
            let period = 2.0 * span;
            let r = (t - start_time).rem_euclid(period);
            t = if r <= span {
                start_time + r
            } else {
                stop_time - (r - span)
            };
        } else {
            t = start_time + (t - start_time).rem_euclid(span);
        }
    }
    t
}

/// Test helper: the default loop case without a controller flag.
pub fn wrap_controller_time(
    time: f32,
    start_time: f32,
    stop_time: f32,
    frequency: f32,
    phase: f32,
) -> f32 {
    cycle_controller_time(time, start_time, stop_time, frequency, phase, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_and_clamp_match_authored_flags() {
        assert!((wrap_controller_time(12.0, 0.0, 10.0, 1.0, 0.0) - 2.0).abs() < 1e-5);
        assert_eq!(cycle_controller_time(12.0, 0.0, 10.0, 1.0, 0.0, 0x0004), 10.0);
    }

    #[test]
    fn float_track_evaluates_linear_keys() {
        let track = FloatTrack {
            keys: vec![(0.0, 2.0), (10.0, 4.0)],
            stop_time: 20.0,
            frequency: 1.0,
            ..FloatTrack::default()
        };
        assert_eq!(track.eval(0.0), 2.0);
        assert_eq!(track.eval(5.0), 3.0);
        assert_eq!(track.eval(10.0), 4.0);
    }
}
