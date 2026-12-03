//! `NiPathInterpolator` evaluation.
//!
//! Gamebryo stores the path as position keys timed from 0 to 1 and a separate
//! float track that maps controller time to path percentage. The path
//! controller moves its target along that path and, when `FOLLOW` is authored,
//! rotates the target into the path reference frame. `BANK` rolls that frame
//! around the tangent and `FLIP`/`FOLLOW_AXIS` reorient the local axis that
//! points along the path.

use bevy::prelude::*;
use fiesta_nif::{Block, FloatKey, Nif, PathInterpolator, Vec3Key};

use crate::block_ref;
use crate::map_animation::{
    sample_float_keys, sample_vec3_segment, sample_vec3_segment_derivatives,
};

const FLAG_OPEN: u16 = 0x0002;
const FLAG_ALLOW_FLIP: u16 = 0x0004;
const FLAG_BANK: u16 = 0x0008;
const FLAG_CONST_VELOCITY: u16 = 0x0010;
const FLAG_FOLLOW: u16 = 0x0020;
const FLAG_FLIP: u16 = 0x0040;

const GAUSS_ROOTS: [f32; 5] = [0.046910077, 0.230765345, 0.5, 0.769234655, 0.953089922];
const GAUSS_WEIGHTS: [f32; 5] = [
    0.118463442,
    0.239314335,
    0.284444444,
    0.239314335,
    0.118463442,
];

/// Evaluated `NiPathInterpolator`. The controller time is mapped through the
/// percentage keys, then the path keys are sampled and the follow frame is
/// built from the path derivatives.
#[derive(Clone, Debug)]
pub struct Path {
    pub keys: Vec<Vec3Key>,
    pub interpolation: u32,
    pub percent_keys: Vec<FloatKey>,
    pub percent_interpolation: u32,
    pub flags: u16,
    pub bank_dir: i32,
    pub max_bank_angle: f32,
    pub smoothing: f32,
    pub follow_axis: i16,
    /// Arc length from the first key to each key, for constant velocity.
    partial_lengths: Vec<f32>,
    total_length: f32,
    max_curvature: f32,
}

impl Path {
    pub fn from_blocks(nif: &Nif, interpolator: &PathInterpolator) -> Option<Self> {
        let path_data = match block_ref(nif, interpolator.path_data) {
            Some(Block::PosData(data)) => data,
            _ => return None,
        };
        if path_data.keys.is_empty() {
            return None;
        }
        let percent_data = match block_ref(nif, interpolator.percent_data) {
            Some(Block::FloatData(data)) => Some(data),
            _ => None,
        };

        let mut path = Self {
            keys: path_data.keys.clone(),
            interpolation: path_data.interpolation,
            percent_keys: percent_data
                .map(|data| data.keys.clone())
                .unwrap_or_default(),
            percent_interpolation: percent_data.map(|data| data.interpolation).unwrap_or(1),
            flags: interpolator.flags,
            bank_dir: interpolator.bank_dir.signum(),
            max_bank_angle: finite_or(interpolator.max_bank_angle, 0.0),
            smoothing: finite_or(interpolator.smoothing, 0.0).clamp(0.0, 0.5),
            follow_axis: interpolator.follow_axis.clamp(0, 2),
            partial_lengths: Vec::new(),
            total_length: 0.0,
            max_curvature: 0.0,
        };
        path.rebuild_lengths();
        Some(path)
    }

    pub fn follows(&self) -> bool {
        self.flags & FLAG_FOLLOW != 0
    }

    pub fn banks(&self) -> bool {
        self.flags & FLAG_BANK != 0
    }

    /// Translation and rotation at `time` (already controller-cycled).
    /// `base_rotation` is kept when the path does not follow the tangent.
    pub fn sample(&self, time: f32, base_rotation: Quat) -> (Vec3, Quat) {
        if self.keys.is_empty() {
            return (Vec3::ZERO, base_rotation);
        }
        let percent = if self.percent_keys.is_empty() {
            0.0
        } else {
            sample_float_keys(&self.percent_keys, self.percent_interpolation, time)
        };
        let (first, second, u) = self.locate(percent);
        let translation = if first == second {
            vec3(self.keys[first].value)
        } else {
            sample_vec3_segment(&self.keys, self.interpolation, first, u)
        };
        if !self.follows() || self.keys.len() < 2 {
            return (translation, base_rotation);
        }
        let rotation = self.frame_rotation(first, u).unwrap_or(base_rotation);
        (translation, rotation)
    }

    fn rebuild_lengths(&mut self) {
        self.partial_lengths = vec![0.0; self.keys.len()];
        for index in 0..self.keys.len().saturating_sub(1) {
            let length = self.segment_length(index, 1.0);
            self.partial_lengths[index + 1] = self.partial_lengths[index] + length;
        }
        self.total_length = self.partial_lengths.last().copied().unwrap_or(0.0);
        self.max_curvature = if self.banks() && self.keys.len() >= 2 {
            let mut maximum = 0.0f32;
            for index in 0..self.keys.len() - 1 {
                for step in 0..=16 {
                    let u = step as f32 / 16.0;
                    let curvature = self.coordinate_frame_raw(index, u).3;
                    maximum = maximum.max(curvature);
                }
            }
            maximum
        } else {
            0.0
        };
    }

    /// Segment and normalised parameter for a path percentage.
    fn locate(&self, percent: f32) -> (usize, usize, f32) {
        if self.keys.len() < 2 {
            return (0, 0, 0.0);
        }
        if self.flags & FLAG_CONST_VELOCITY != 0 && self.total_length > 1.0e-6 {
            let mut percent = percent;
            if percent == 1.0 {
                let last = self.keys.len() - 1;
                return (last - 1, last, 1.0);
            }
            if percent < 0.0 {
                percent = percent.rem_euclid(1.0);
            } else if percent > 1.0 {
                percent %= 1.0;
            }
            let target = percent * self.total_length;
            let mut first = self.keys.len() - 2;
            for index in 0..self.keys.len() - 1 {
                if target <= self.partial_lengths[index + 1] {
                    first = index;
                    break;
                }
            }
            let start = self.partial_lengths[first];
            let end = self.partial_lengths[first + 1];
            let local = (target - start).max(0.0);
            let span = end - start;
            if span <= 1.0e-9 {
                return (first, first + 1, 0.0);
            }
            let mut u = (local / span).clamp(0.0, 1.0);
            for _ in 0..32 {
                let travelled = self.segment_length(first, u) - local;
                if travelled.abs() <= 1.0e-4 {
                    break;
                }
                let speed = self.segment_speed(first, u);
                if speed <= 1.0e-9 {
                    break;
                }
                u = (u - travelled / speed).clamp(0.0, 1.0);
            }
            return (first, first + 1, u);
        }

        let start = self.keys[0].time;
        let end = self.keys[self.keys.len() - 1].time;
        let time = percent.clamp(start, end);
        if (time - end).abs() <= 1.0e-6 {
            let last = self.keys.len() - 1;
            return (last - 1, last, 1.0);
        }
        for index in 0..self.keys.len() - 1 {
            let key0 = &self.keys[index];
            let key1 = &self.keys[index + 1];
            if (time - key0.time).abs() <= 1.0e-6 {
                return (index, index + 1, 0.0);
            }
            if time < key1.time {
                let span = key1.time - key0.time;
                if span.abs() <= 1.0e-6 {
                    return (index, index + 1, 0.0);
                }
                let u = ((time - key0.time) / span).clamp(0.0, 1.0);
                return (index, index + 1, u);
            }
        }
        let last = self.keys.len() - 1;
        (last - 1, last, 1.0)
    }

    /// Gamebryo's `PathLength`: Gaussian quadrature of the segment speed.
    fn segment_length(&self, index: usize, max: f32) -> f32 {
        if index + 1 >= self.keys.len() || max <= 0.0 {
            return 0.0;
        }
        let mut result = 0.0;
        for (root, weight) in GAUSS_ROOTS.iter().zip(GAUSS_WEIGHTS.iter()) {
            result += weight * self.segment_speed(index, max * root);
        }
        result * max
    }

    fn segment_speed(&self, index: usize, u: f32) -> f32 {
        let (d1, _) = sample_vec3_segment_derivatives(&self.keys, self.interpolation, index, u);
        d1.length()
    }

    /// Coordinate frame from Gamebryo's `NiPosKey::CoordinateFrame` and the
    /// path smoothing blend. Returns `(tangent, normal, binormal, curvature)`.
    fn coordinate_frame(&self, index: usize, u: f32) -> (Vec3, Vec3, Vec3, f32) {
        if self.flags & FLAG_ALLOW_FLIP == 0 || self.smoothing <= 0.0 {
            return self.coordinate_frame_raw(index, u);
        }
        let (tangent, mut normal, _, mut curvature) = self.coordinate_frame_raw(index, u);
        let count = self.keys.len();
        let open = self.flags & FLAG_OPEN != 0;

        if u >= 1.0 - self.smoothing {
            let next = if !open && index + 1 == count - 1 {
                0
            } else {
                index + 1
            };
            if next < count - 1 {
                let a0 = (1.0 - u + self.smoothing) / (2.0 * self.smoothing);
                let a1 = 1.0 - a0;
                let current = self.coordinate_frame_raw(index, 1.0 - self.smoothing);
                let following = self.coordinate_frame_raw(next, self.smoothing);
                normal = (current.1 * a0 + following.1 * a1).normalize_or_zero();
                curvature = current.3 * a0 + following.3 * a1;
            }
        } else if u <= self.smoothing {
            let previous = if !open && index == 0 {
                count - 1
            } else {
                index
            };
            if previous >= 1 {
                let a1 = (self.smoothing - u) / (2.0 * self.smoothing);
                let a0 = 1.0 - a1;
                let current = self.coordinate_frame_raw(index, self.smoothing);
                let before = self.coordinate_frame_raw(previous - 1, 1.0 - self.smoothing);
                normal = (current.1 * a0 + before.1 * a1).normalize_or_zero();
                curvature = current.3 * a0 + before.3 * a1;
            }
        }

        let binormal = tangent.cross(normal);
        (tangent, normal, binormal, curvature)
    }

    fn coordinate_frame_raw(&self, index: usize, u: f32) -> (Vec3, Vec3, Vec3, f32) {
        let (d1, d2) = sample_vec3_segment_derivatives(&self.keys, self.interpolation, index, u);
        let length_squared = d1.length_squared();
        if length_squared <= 1.0e-12 {
            return (Vec3::X, Vec3::Z, Vec3::NEG_Y, 0.0);
        }
        let inverse_length = 1.0 / length_squared.sqrt();
        let tangent = d1 * inverse_length;
        let cross = d1.cross(d2);
        let mut curvature = cross.length() * inverse_length * inverse_length;
        let mut normal = length_squared * d2 - d1.dot(d2) * d1;
        if curvature.abs() > 1.0e-6 {
            normal = normal.normalize_or_zero();
        } else {
            curvature = 0.0;
            normal = if tangent.x.abs() > 1.0e-6 || tangent.y.abs() > 1.0e-6 {
                Vec3::new(tangent.y, -tangent.x, 0.0)
            } else {
                Vec3::new(0.0, -tangent.z, tangent.y)
            };
            normal = normal.normalize_or_zero();
        }
        let binormal = tangent.cross(normal);
        (tangent, normal, binormal, curvature)
    }

    fn frame_rotation(&self, index: usize, u: f32) -> Option<Quat> {
        let (tangent, normal, binormal, curvature) = self.coordinate_frame(index, u);
        if tangent.length_squared() < 1.0e-8 {
            return None;
        }
        let mut frame = if self.flags & FLAG_ALLOW_FLIP != 0 {
            Mat3::from_cols(tangent, -normal, -binormal)
        } else {
            let mut up = Vec3::Z.cross(tangent).normalize_or_zero();
            if up.length_squared() < 1.0e-8 {
                up = Vec3::Y.cross(tangent).normalize_or_zero();
            }
            if up.length_squared() < 1.0e-8 {
                up = Vec3::X.cross(tangent).normalize_or_zero();
            }
            let right = tangent.cross(up);
            Mat3::from_cols(tangent, up, right)
        };

        if self.flags & FLAG_FLIP != 0 {
            frame.x_axis = -frame.x_axis;
            frame.y_axis = -frame.y_axis;
        }

        match self.follow_axis {
            1 => {
                let at = frame.x_axis;
                let up = frame.y_axis;
                frame.x_axis = -up;
                frame.y_axis = at;
            }
            2 => {
                let at = frame.x_axis;
                let right = frame.z_axis;
                frame.x_axis = -right;
                frame.z_axis = at;
            }
            _ => {}
        }

        if self.banks() {
            let mut amount = self.bank_dir as f32 * self.max_bank_angle;
            if self.max_curvature > 1.0e-8 && curvature < self.max_curvature {
                amount *= (4.0 / std::f32::consts::PI) * (curvature / self.max_curvature).atan();
            }
            if amount.abs() > 1.0e-6 {
                frame = Mat3::from_quat(Quat::from_axis_angle(tangent, amount)) * frame;
            }
        }

        // The smoothing blend mixes normals from two segments. Re-orthogonalise
        // the frame against the current tangent before turning it into a
        // quaternion; Gamebryo's matrix path tolerates the small skew, a
        // quaternion must be unit length.
        let x = frame.x_axis.normalize_or_zero();
        let y = (frame.y_axis - x * x.dot(frame.y_axis)).normalize_or_zero();
        if x.length_squared() < 0.5 || y.length_squared() < 0.5 {
            return None;
        }
        let z = x.cross(y);
        Some(Quat::from_mat3(&Mat3::from_cols(x, y, z)))
    }
}

fn vec3(value: fiesta_nif::Vec3) -> Vec3 {
    Vec3::new(value.x, value.y, value.z)
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(time: f32, x: f32, y: f32, z: f32) -> Vec3Key {
        Vec3Key {
            time,
            value: fiesta_nif::Vec3 { x, y, z },
            forward: None,
            backward: None,
            tbc: None,
        }
    }

    fn percent(time: f32, value: f32) -> FloatKey {
        FloatKey {
            time,
            value,
            forward: None,
            backward: None,
            tbc: None,
        }
    }

    fn path(keys: Vec<Vec3Key>, flags: u16) -> Path {
        let mut path = Path {
            keys,
            interpolation: 1,
            percent_keys: vec![percent(0.0, 0.0), percent(1.0, 1.0)],
            percent_interpolation: 1,
            flags,
            bank_dir: 1,
            max_bank_angle: 0.0,
            smoothing: 0.0,
            follow_axis: 0,
            partial_lengths: Vec::new(),
            total_length: 0.0,
            max_curvature: 0.0,
        };
        path.rebuild_lengths();
        path
    }

    #[test]
    fn follow_axis_zero_puts_local_x_on_the_tangent() {
        let path = path(
            vec![key(0.0, 0.0, 0.0, 0.0), key(1.0, 10.0, 0.0, 0.0)],
            FLAG_OPEN | FLAG_FOLLOW,
        );
        let (translation, rotation) = path.sample(0.5, Quat::IDENTITY);
        assert!((translation - Vec3::new(5.0, 0.0, 0.0)).length() < 1.0e-4);
        assert!((rotation * Vec3::X - Vec3::X).length() < 1.0e-4);
        assert!((rotation * Vec3::Y - Vec3::Y).length() < 1.0e-4);
    }

    #[test]
    fn follow_axis_one_puts_local_y_on_the_tangent() {
        let mut path = path(
            vec![key(0.0, 0.0, 0.0, 0.0), key(1.0, 10.0, 0.0, 0.0)],
            FLAG_OPEN | FLAG_FOLLOW,
        );
        path.follow_axis = 1;
        let (_, rotation) = path.sample(0.5, Quat::IDENTITY);
        assert!((rotation * Vec3::Y - Vec3::X).length() < 1.0e-4);
    }

    #[test]
    fn follow_axis_two_puts_local_z_on_the_tangent() {
        let mut path = path(
            vec![key(0.0, 0.0, 0.0, 0.0), key(1.0, 10.0, 0.0, 0.0)],
            FLAG_OPEN | FLAG_FOLLOW,
        );
        path.follow_axis = 2;
        let (_, rotation) = path.sample(0.5, Quat::IDENTITY);
        assert!((rotation * Vec3::Z - Vec3::X).length() < 1.0e-4);
    }

    #[test]
    fn constant_velocity_reparameterises_by_arc_length() {
        // Key times 0, 0.25 and 1: the first segment is only a tenth of the
        // path length but occupies a quarter of key time.
        let mut path = path(
            vec![
                key(0.0, 0.0, 0.0, 0.0),
                key(0.25, 9.0, 0.0, 0.0),
                key(1.0, 10.0, 0.0, 0.0),
            ],
            FLAG_OPEN,
        );
        path.flags |= FLAG_CONST_VELOCITY;
        path.rebuild_lengths();
        let (translation, _) = path.sample(0.5, Quat::IDENTITY);
        assert!(
            (translation.x - 5.0).abs() < 0.05,
            "constant velocity sample {translation:?}"
        );
        path.flags &= !FLAG_CONST_VELOCITY;
        let (translation, _) = path.sample(0.5, Quat::IDENTITY);
        assert!(
            translation.x > 9.0,
            "key-time sample should sit in the short final segment: {translation:?}"
        );
    }

    #[test]
    fn banking_rolls_the_frame_around_the_tangent() {
        let keys = vec![
            key(0.0, 0.0, 0.0, 0.0),
            key(0.5, 5.0, 2.0, 0.0),
            key(1.0, 10.0, 0.0, 0.0),
        ];
        let mut plain = path(keys.clone(), FLAG_OPEN | FLAG_FOLLOW);
        plain.smoothing = 0.0;
        let mut banked = path(keys, FLAG_OPEN | FLAG_FOLLOW | FLAG_BANK);
        banked.smoothing = 0.0;
        banked.max_bank_angle = 0.5;
        let (_, plain_rotation) = plain.sample(0.5, Quat::IDENTITY);
        let (_, banked_rotation) = banked.sample(0.5, Quat::IDENTITY);
        assert!(
            plain_rotation.dot(banked_rotation).abs() < 0.999,
            "banking did not change the frame"
        );
        let tangent = plain_rotation * Vec3::X;
        assert!(
            (banked_rotation * Vec3::X - tangent).length() < 1.0e-4,
            "banking must keep the follow axis on the tangent"
        );
    }

    #[test]
    fn allow_flip_uses_the_curvature_normal_and_smoothing() {
        let keys = vec![
            key(0.0, 0.0, 0.0, 0.0),
            key(0.5, 5.0, 2.0, 0.0),
            key(1.0, 10.0, 0.0, 0.0),
        ];
        let mut p = path(keys, FLAG_OPEN | FLAG_FOLLOW | FLAG_ALLOW_FLIP);
        p.smoothing = 0.02;
        let plain = path(
            vec![key(0.0, 0.0, 0.0, 0.0), key(1.0, 10.0, 0.0, 0.0)],
            FLAG_OPEN | FLAG_FOLLOW | FLAG_ALLOW_FLIP,
        );
        let (_, straight) = plain.sample(0.5, Quat::IDENTITY);
        assert!((straight * Vec3::Y - Vec3::Y).length() < 1.0e-4);
        for time in [0.0, 0.25, 0.5, 0.98, 1.0] {
            let (translation, rotation) = p.sample(time, Quat::IDENTITY);
            assert!(translation.is_finite() && rotation.is_finite());
            assert!(
                (rotation.length() - 1.0).abs() < 1.0e-4,
                "time {time} quat {rotation:?}"
            );
        }
    }

    #[test]
    fn sampling_uses_the_percentage_track() {
        let mut data = path(
            vec![key(0.0, 0.0, 0.0, 0.0), key(1.0, 10.0, 0.0, 0.0)],
            FLAG_OPEN,
        );
        data.percent_keys = vec![percent(0.0, 0.0), percent(2.0, 1.0)];
        let (translation, _) = data.sample(1.0, Quat::IDENTITY);
        assert!((translation.x - 5.0).abs() < 1.0e-4);
        let (translation, _) = data.sample(0.5, Quat::IDENTITY);
        assert!((translation.x - 2.5).abs() < 1.0e-4);
    }
}
