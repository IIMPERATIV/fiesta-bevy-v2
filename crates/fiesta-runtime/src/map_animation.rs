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

/// One `NiVisController` bound to a node.
pub struct VisTrack {
    pub node: usize,
    pub keys: Vec<fiesta_nif::BoolKey>,
    pub start_time: f32,
    pub stop_time: f32,
    pub frequency: f32,
    pub phase: f32,
    pub cycle_flags: u16,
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
    /// `NiLookAtInterpolator` controllers (camera rails and any other
    /// aim-driven node). They are evaluated after the transform tracks
    /// because their rotation depends on the target's world position.
    pub look_ats: Vec<LookAtTrack>,
    /// `NiVisController` tracks (node visibility over time).
    pub visibility: Vec<VisTrack>,
    /// `NiAVObject.flags & 0x0001` (APP_CULLED): hidden until a controller
    /// or the application shows it.
    pub base_hidden: Vec<bool>,
}

/// One `NiTransformController` bound to a node.
#[derive(Clone)]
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

/// One `NiLookAtInterpolator` bound to a node.
pub struct LookAtTrack {
    pub node: usize,
    pub target: usize,
    pub base_translation: Vec3,
    pub translations: Vec<fiesta_nif::Vec3Key>,
    /// Authored local up/forward reference; keeps the authored roll axis.
    pub static_rotation: Quat,
    pub base_scale: f32,
    pub scales: Vec<fiesta_nif::FloatKey>,
    pub roll_base: f32,
    pub roll: Vec<fiesta_nif::FloatKey>,
    pub start_time: f32,
    pub stop_time: f32,
    pub frequency: f32,
    pub phase: f32,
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

impl VisTrack {
    pub fn sample(&self, time: f32) -> bool {
        if self.keys.is_empty() {
            return true;
        }
        let t = cycle_controller_time(
            time,
            self.start_time,
            self.stop_time,
            self.frequency,
            self.phase,
            self.cycle_flags,
        );
        let mut value = self.keys.first().map(|key| key.value != 0).unwrap_or(true);
        for key in &self.keys {
            if key.time <= t {
                value = key.value != 0;
            } else {
                break;
            }
        }
        value
    }
}

impl NodeAnimation {
    pub fn worlds(&self, time: f32) -> Vec<Mat4> {
        let mut locals = self.locals.clone();
        for track in &self.tracks {
            if track.node < locals.len() {
                locals[track.node] = track.sample(time);
            }
        }

        let mut worlds = self.compute_worlds(&locals);
        if !self.look_ats.is_empty() {
            for look_at in &self.look_ats {
                self.apply_look_at(look_at, time, &mut locals, &worlds);
            }
            worlds = self.compute_worlds(&locals);
        }
        worlds
    }

    /// Effective per-node visibility at `time`: authored APP_CULLED state,
    /// `NiVisController` keys, and ancestor propagation.
    pub fn visible(&self, time: f32) -> Vec<bool> {
        let mut visible: Vec<bool> = if self.base_hidden.len() == self.locals.len() {
            self.base_hidden.iter().map(|hidden| !hidden).collect()
        } else {
            vec![true; self.locals.len()]
        };
        for track in &self.visibility {
            if track.node < visible.len() && !track.keys.is_empty() {
                visible[track.node] = track.sample(time);
            }
        }
        let mut out = vec![false; visible.len()];
        let mut visited = vec![false; visible.len()];
        for (index, parent) in self.parents.iter().enumerate() {
            if parent.is_none() {
                self.walk_visibility(index, true, &visible, &mut out, &mut visited);
            }
        }
        out
    }

    fn walk_visibility(
        &self,
        index: usize,
        parent_visible: bool,
        visible: &[bool],
        out: &mut [bool],
        visited: &mut [bool],
    ) {
        if index >= out.len() || visited[index] {
            return;
        }
        visited[index] = true;
        let on = parent_visible && visible.get(index).copied().unwrap_or(true);
        out[index] = on;
        for &child in self.children.get(index).map(Vec::as_slice).unwrap_or(&[]) {
            self.walk_visibility(child, on, visible, out, visited);
        }
    }

    fn compute_worlds(&self, locals: &[Mat4]) -> Vec<Mat4> {
        let mut worlds = vec![Mat4::IDENTITY; locals.len()];
        for (index, parent) in self.parents.iter().enumerate() {
            if parent.is_none() && index < locals.len() {
                self.walk(index, Mat4::IDENTITY, locals, &mut worlds);
            }
        }
        worlds
    }

    fn apply_look_at(
        &self,
        look_at: &LookAtTrack,
        time: f32,
        locals: &mut [Mat4],
        worlds: &[Mat4],
    ) {
        if look_at.node >= locals.len() || look_at.target >= worlds.len() {
            return;
        }
        let t = cycle_controller_time(
            time,
            look_at.start_time,
            look_at.stop_time,
            look_at.frequency,
            look_at.phase,
            look_at.cycle_flags,
        );
        let translation = if look_at.translations.is_empty() {
            look_at.base_translation
        } else {
            crate::skin::eval_vec3_keys(&look_at.translations, t)
        };
        let parent_world = self.parents[look_at.node]
            .and_then(|parent| worlds.get(parent).copied())
            .unwrap_or(Mat4::IDENTITY);
        let node_world = parent_world.transform_point3(translation);
        let target_world = worlds[look_at.target].w_axis.truncate();
        let forward = target_world - node_world;

        let scale = if look_at.scales.is_empty() {
            look_at.base_scale
        } else {
            crate::skin::eval_float_keys(&look_at.scales, t)
        };
        let rotation = if forward.length_squared() > 1.0e-8 {
            let up = parent_world.transform_vector3(look_at.static_rotation * Vec3::Y);
            let mut world_rotation = look_rotation(forward, up);
            let roll = if look_at.roll.is_empty() {
                look_at.roll_base
            } else {
                crate::skin::eval_float_keys(&look_at.roll, t)
            };
            if roll.abs() > 1.0e-5 {
                world_rotation = Quat::from_axis_angle(forward.normalize(), roll) * world_rotation;
            }
            let parent_rotation = parent_world.to_scale_rotation_translation().1;
            parent_rotation.inverse() * world_rotation
        } else {
            look_at.static_rotation
        };

        locals[look_at.node] = Mat4::from_scale_rotation_translation(
            Vec3::splat(crate::skin::sane_scale(scale)),
            rotation,
            translation,
        );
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

/// Rotation whose local -Z axis points along `forward`, with `up` as the
/// authored local +Y hint. This is Gamebryo's look-at camera/billboard
/// convention and is independent of the scene that uses it.
fn look_rotation(forward: Vec3, up: Vec3) -> Quat {
    let f = forward.normalize_or_zero();
    if f.length_squared() < 1.0e-8 {
        return Quat::IDENTITY;
    }
    let mut right = f.cross(up);
    if right.length_squared() < 1.0e-8 {
        right = f.cross(Vec3::Z);
        if right.length_squared() < 1.0e-8 {
            right = f.cross(Vec3::X);
        }
    }
    let right = right.normalize_or_zero();
    let up = right.cross(f).normalize_or_zero();
    Quat::from_mat3(&Mat3::from_cols(right, up, -f))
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

    fn look_at(node: usize, target: usize) -> LookAtTrack {
        LookAtTrack {
            node,
            target,
            base_translation: Vec3::ZERO,
            translations: Vec::new(),
            static_rotation: Quat::IDENTITY,
            base_scale: 1.0,
            scales: Vec::new(),
            roll_base: 0.0,
            roll: Vec::new(),
            start_time: 0.0,
            stop_time: 10.0,
            frequency: 1.0,
            phase: 0.0,
            cycle_flags: 0x0004,
        }
    }

    #[test]
    fn look_at_rotates_the_node_and_its_children_together() {
        // 0 root, 1 rig, 2 child under rig, 3 aim target.
        let animation = NodeAnimation {
            parents: vec![None, Some(0), Some(1), Some(0)],
            children: vec![vec![1, 3], vec![2], Vec::new(), Vec::new()],
            locals: vec![
                Mat4::IDENTITY,
                Mat4::IDENTITY,
                Mat4::from_translation(Vec3::new(0.0, 0.0, -2.0)),
                Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0)),
            ],
            tracks: Vec::new(),
            look_ats: vec![look_at(1, 3)],
            visibility: Vec::new(),
            base_hidden: vec![false; 4],
        };
        let worlds = animation.worlds(0.0);
        let forward = worlds[1].to_scale_rotation_translation().1 * Vec3::NEG_Z;
        assert!((forward - Vec3::X).length() < 1e-4, "{forward:?}");
        let child = worlds[2].w_axis.truncate();
        assert!((child - Vec3::new(2.0, 0.0, 0.0)).length() < 1e-4, "{child:?}");
    }

    #[test]
    fn visibility_follows_controllers_and_hidden_ancestors() {
        let animation = NodeAnimation {
            parents: vec![None, Some(0)],
            children: vec![vec![1], Vec::new()],
            locals: vec![Mat4::IDENTITY; 2],
            tracks: Vec::new(),
            look_ats: Vec::new(),
            visibility: vec![VisTrack {
                node: 0,
                keys: Vec::new(),
                start_time: 0.0,
                stop_time: 0.0,
                frequency: 1.0,
                phase: 0.0,
                cycle_flags: 0,
            }],
            base_hidden: vec![true, false],
        };
        let visible = animation.visible(0.0);
        assert!(!visible[0]);
        assert!(!visible[1], "a hidden ancestor hides its children");
    }
}
