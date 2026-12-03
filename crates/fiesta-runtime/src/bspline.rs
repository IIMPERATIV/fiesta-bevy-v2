//! Compressed Gamebryo B-spline evaluation.
//!
//! Fiesta stores control points in `NiBSplineData`, either as floats or as
//! signed shorts. `NiBSplineBasisData` supplies the control-point count for an
//! open uniform cubic B-spline. A handle is a start index into the control
//! point array; each channel then strides by its component count (translation
//! 3, rotation 4, scale/float 1, point3 3).
//!
//! The corpus uses `NiBSplineCompTransformInterpolator` in KFs and a small
//! number of NIFs. Float and point3 variants only appear in KFs.

use std::sync::Arc;

use bevy::prelude::*;
use fiesta_nif::{
    BSplineCompFloatInterpolator, BSplineCompPoint3Interpolator,
    BSplineCompTransformInterpolator, BSplineData,
};

pub const INVALID_HANDLE: u32 = 0xFFFF;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Channel {
    pub handle: u32,
    pub offset: f32,
    pub half_range: f32,
}

impl Channel {
    pub const fn invalid() -> Self {
        Self {
            handle: INVALID_HANDLE,
            offset: 0.0,
            half_range: 0.0,
        }
    }

    pub const fn new(handle: u32, offset: f32, half_range: f32) -> Self {
        Self {
            handle,
            offset,
            half_range,
        }
    }

    pub fn is_valid(self) -> bool {
        self.handle != INVALID_HANDLE
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransformChannels {
    pub translation: Channel,
    pub rotation: Channel,
    pub scale: Channel,
}

impl From<&BSplineCompTransformInterpolator> for TransformChannels {
    fn from(interpolator: &BSplineCompTransformInterpolator) -> Self {
        Self {
            translation: Channel::new(
                interpolator.translation_handle,
                interpolator.translation_offset,
                interpolator.translation_half_range,
            ),
            rotation: Channel::new(
                interpolator.rotation_handle,
                interpolator.rotation_offset,
                interpolator.rotation_half_range,
            ),
            scale: Channel::new(
                interpolator.scale_handle,
                interpolator.scale_offset,
                interpolator.scale_half_range,
            ),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Float {
    pub data: Arc<BSplineData>,
    pub num_control_points: u32,
    pub channel: Channel,
    pub base: f32,
    pub start_time: f32,
    pub stop_time: f32,
}

impl Float {
    pub fn from_blocks(
        nif: &fiesta_nif::Nif,
        interpolator: &BSplineCompFloatInterpolator,
    ) -> Option<Self> {
        let data = match nif.blocks.get(interpolator.spline_data.max(0) as usize) {
            Some(fiesta_nif::Block::BSplineData(data)) => data,
            _ => return None,
        };
        let basis = match nif.blocks.get(interpolator.basis_data.max(0) as usize) {
            Some(fiesta_nif::Block::BSplineBasisData(basis)) => basis,
            _ => return None,
        };
        Some(Self {
            data: Arc::new(data.clone()),
            num_control_points: basis.num_control_points,
            channel: Channel::new(
                interpolator.handle,
                interpolator.float_offset,
                interpolator.float_half_range,
            ),
            base: if interpolator.value.is_finite() {
                interpolator.value
            } else {
                0.0
            },
            start_time: interpolator.start_time,
            stop_time: interpolator.stop_time,
        })
    }

    pub fn sample(&self, time: f32) -> f32 {
        sample_float(
            &self.data,
            self.num_control_points,
            self.channel,
            self.start_time,
            self.stop_time,
            time,
            self.base,
        )
    }
}

#[derive(Clone, Debug)]
pub struct Point3 {
    pub data: Arc<BSplineData>,
    pub num_control_points: u32,
    pub channel: Channel,
    pub base: Vec3,
    pub start_time: f32,
    pub stop_time: f32,
}

impl Point3 {
    pub fn from_blocks(
        nif: &fiesta_nif::Nif,
        interpolator: &BSplineCompPoint3Interpolator,
    ) -> Option<Self> {
        let data = match nif.blocks.get(interpolator.spline_data.max(0) as usize) {
            Some(fiesta_nif::Block::BSplineData(data)) => data,
            _ => return None,
        };
        let basis = match nif.blocks.get(interpolator.basis_data.max(0) as usize) {
            Some(fiesta_nif::Block::BSplineBasisData(basis)) => basis,
            _ => return None,
        };
        let base = Vec3::new(
            interpolator.value.x,
            interpolator.value.y,
            interpolator.value.z,
        );
        Some(Self {
            data: Arc::new(data.clone()),
            num_control_points: basis.num_control_points,
            channel: Channel::new(
                interpolator.handle,
                interpolator.position_offset,
                interpolator.position_half_range,
            ),
            base: if base.is_finite() { base } else { Vec3::ZERO },
            start_time: interpolator.start_time,
            stop_time: interpolator.stop_time,
        })
    }

    pub fn sample(&self, time: f32) -> Vec3 {
        sample_point3(
            &self.data,
            self.num_control_points,
            self.channel,
            self.start_time,
            self.stop_time,
            time,
            self.base,
        )
    }
}

/// One resolved compressed transform track. `data` is shared by all channels
/// of one NIF block, so cloning a `NodeTrack` only bumps the `Arc`.
#[derive(Clone, Debug)]
pub struct Transform {
    pub data: Arc<BSplineData>,
    pub num_control_points: u32,
    pub channels: TransformChannels,
}

impl Transform {
    pub fn from_blocks(
        nif: &fiesta_nif::Nif,
        interpolator: &BSplineCompTransformInterpolator,
    ) -> Option<Self> {
        let data = match nif.blocks.get(interpolator.spline_data.max(0) as usize) {
            Some(fiesta_nif::Block::BSplineData(data)) => data,
            _ => return None,
        };
        let basis = match nif.blocks.get(interpolator.basis_data.max(0) as usize) {
            Some(fiesta_nif::Block::BSplineBasisData(basis)) => basis,
            _ => return None,
        };
        Some(Self {
            data: Arc::new(data.clone()),
            num_control_points: basis.num_control_points,
            channels: interpolator.into(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sample(
        &self,
        start_time: f32,
        stop_time: f32,
        time: f32,
        base_translation: Vec3,
        base_rotation: Quat,
        base_scale: f32,
    ) -> (Vec3, Quat, f32) {
        sample_transform(
            &self.data,
            self.num_control_points,
            self.channels,
            start_time,
            stop_time,
            time,
            base_translation,
            base_rotation,
            base_scale,
        )
    }
}

/// Samples a compressed transform without allocating a shared track.
#[allow(clippy::too_many_arguments)]
pub fn sample_transform(
    data: &BSplineData,
    num_control_points: u32,
    channels: TransformChannels,
    start_time: f32,
    stop_time: f32,
    time: f32,
    base_translation: Vec3,
    base_rotation: Quat,
    base_scale: f32,
) -> (Vec3, Quat, f32) {
    let Some((index, weights)) = basis_weights(num_control_points, start_time, stop_time, time)
    else {
        return (base_translation, base_rotation, base_scale);
    };
    let translation = if channels.translation.is_valid() {
        Vec3::new(
            channel(data, channels.translation, 3, 0, index, &weights),
            channel(data, channels.translation, 3, 1, index, &weights),
            channel(data, channels.translation, 3, 2, index, &weights),
        )
    } else {
        base_translation
    };
    let rotation = if channels.rotation.is_valid() {
        quat_from_wxyz([
            channel(data, channels.rotation, 4, 0, index, &weights),
            channel(data, channels.rotation, 4, 1, index, &weights),
            channel(data, channels.rotation, 4, 2, index, &weights),
            channel(data, channels.rotation, 4, 3, index, &weights),
        ])
    } else {
        base_rotation
    };
    let scale = if channels.scale.is_valid() {
        channel(data, channels.scale, 1, 0, index, &weights)
    } else {
        base_scale
    };
    (translation, rotation, scale)
}

pub fn sample_float(
    data: &BSplineData,
    num_control_points: u32,
    channel_value: Channel,
    start_time: f32,
    stop_time: f32,
    time: f32,
    base: f32,
) -> f32 {
    if !channel_value.is_valid() {
        return base;
    }
    let Some((index, weights)) = basis_weights(num_control_points, start_time, stop_time, time)
    else {
        return base;
    };
    channel(data, channel_value, 1, 0, index, &weights)
}

pub fn sample_point3(
    data: &BSplineData,
    num_control_points: u32,
    channel_value: Channel,
    start_time: f32,
    stop_time: f32,
    time: f32,
    base: Vec3,
) -> Vec3 {
    if !channel_value.is_valid() {
        return base;
    }
    let Some((index, weights)) = basis_weights(num_control_points, start_time, stop_time, time)
    else {
        return base;
    };
    Vec3::new(
        channel(data, channel_value, 3, 0, index, &weights),
        channel(data, channel_value, 3, 1, index, &weights),
        channel(data, channel_value, 3, 2, index, &weights),
    )
}

fn basis_weights(
    num_control_points: u32,
    start_time: f32,
    stop_time: f32,
    time: f32,
) -> Option<(usize, [f32; 4])> {
    let points = num_control_points as usize;
    if points < 4 {
        return None;
    }
    let span = stop_time - start_time;
    let t = if span.abs() > 1e-6 {
        ((time - start_time) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let u = t * (points - 3) as f32;
    let index = (u.floor() as usize).min(points - 4);
    let s = (u - index as f32).clamp(0.0, 1.0);
    Some((index, cubic_weights(s)))
}

fn channel(
    data: &BSplineData,
    channel_value: Channel,
    components: usize,
    component: usize,
    index: usize,
    weights: &[f32; 4],
) -> f32 {
    let mut sum = 0.0;
    for (tap, weight) in weights.iter().enumerate() {
        let point = index + tap;
        let offset = channel_value.handle as usize + point * components + component;
        let value = if let Some(&raw) = data.compact_control_points.get(offset) {
            channel_value.offset + (raw as f32 / 32767.0) * channel_value.half_range
        } else if let Some(&raw) = data.float_control_points.get(offset) {
            raw
        } else {
            continue;
        };
        sum += value * weight;
    }
    sum
}

fn cubic_weights(s: f32) -> [f32; 4] {
    let s2 = s * s;
    let s3 = s2 * s;
    [
        (1.0 - 3.0 * s + 3.0 * s2 - s3) / 6.0,
        (4.0 - 6.0 * s2 + 3.0 * s3) / 6.0,
        (1.0 + 3.0 * s + 3.0 * s2 - 3.0 * s3) / 6.0,
        s3 / 6.0,
    ]
}

fn quat_from_wxyz(q: [f32; 4]) -> Quat {
    if q.iter().all(|value| value.is_finite()) {
        let quat = Quat::from_xyzw(q[1], q[2], q[3], q[0]);
        if quat.length_squared() > 1e-12 {
            quat.normalize()
        } else {
            Quat::IDENTITY
        }
    } else {
        Quat::IDENTITY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(compact: Vec<i16>) -> BSplineData {
        BSplineData {
            float_control_points: Vec::new(),
            compact_control_points: compact,
        }
    }

    #[test]
    fn cubic_weights_are_the_uniform_basis() {
        let weights = cubic_weights(0.0);
        assert!((weights[0] - 1.0 / 6.0).abs() < 1e-6);
        assert!((weights[1] - 4.0 / 6.0).abs() < 1e-6);
        assert!((weights[2] - 1.0 / 6.0).abs() < 1e-6);
        assert!(weights[3].abs() < 1e-6);
        for s in [0.25, 0.5, 0.75, 1.0] {
            let sum: f32 = cubic_weights(s).iter().sum();
            assert!((sum - 1.0).abs() < 1e-5, "{s}: {sum}");
        }
    }

    #[test]
    fn compact_channel_maps_offset_and_half_range() {
        let high = data(vec![32767; 4]);
        let zero = data(vec![0; 4]);
        let low = data(vec![-32767; 4]);
        let high_value = sample_float(
            &high,
            4,
            Channel::new(0, 5.0, 2.0),
            0.0,
            1.0,
            0.5,
            0.0,
        );
        let zero_value = sample_float(
            &zero,
            4,
            Channel::new(0, 5.0, 2.0),
            0.0,
            1.0,
            0.5,
            0.0,
        );
        let low_value = sample_float(
            &low,
            4,
            Channel::new(0, 5.0, 2.0),
            0.0,
            1.0,
            0.5,
            0.0,
        );
        assert!((high_value - 7.0).abs() < 1e-5, "{high_value}");
        assert!((zero_value - 5.0).abs() < 1e-5, "{zero_value}");
        assert!((low_value - 3.0).abs() < 1e-5, "{low_value}");
    }

    #[test]
    fn transform_handles_use_control_point_indices() {
        // Four translation points (3 components), four rotation points
        // (4 components), four scale points (1 component).
        let mut compact = Vec::new();
        compact.extend([0i16; 12]); // translation, maps to offset 1
        for _ in 0..4 {
            compact.extend([32767i16, -32767, -32767, -32767]); // identity quat
        }
        compact.extend([0i16; 4]); // scale, maps to offset 2
        let data = data(compact);
        let channels = TransformChannels {
            translation: Channel::new(0, 1.0, 0.0),
            rotation: Channel::new(12, 0.5, 0.5),
            scale: Channel::new(28, 2.0, 0.0),
        };
        let (translation, rotation, scale) = sample_transform(
            &data,
            4,
            channels,
            0.0,
            1.0,
            0.5,
            Vec3::splat(9.0),
            Quat::IDENTITY,
            9.0,
        );
        assert!((translation - Vec3::splat(1.0)).length() < 1e-5);
        assert!(rotation.dot(Quat::IDENTITY).abs() > 0.9999);
        assert!((scale - 2.0).abs() < 1e-5);

        let invalid = TransformChannels {
            translation: Channel::invalid(),
            rotation: Channel::invalid(),
            scale: Channel::invalid(),
        };
        let (translation, rotation, scale) = sample_transform(
            &data,
            4,
            invalid,
            0.0,
            1.0,
            0.5,
            Vec3::splat(3.0),
            Quat::IDENTITY,
            4.0,
        );
        assert_eq!(translation, Vec3::splat(3.0));
        assert_eq!(rotation, Quat::IDENTITY);
        assert_eq!(scale, 4.0);
    }

    #[test]
    fn float_and_point3_use_the_same_quantisation() {
        let scalar = data(vec![32767; 4]);
        let value = sample_float(
            &scalar,
            4,
            Channel::new(0, 10.0, 4.0),
            0.0,
            1.0,
            0.0,
            0.0,
        );
        assert!((value - 14.0).abs() < 1e-5);

        let point = data(vec![
            32767, 0, -32767, 32767, 0, -32767, 32767, 0, -32767, 32767, 0, -32767,
        ]);
        let value = sample_point3(
            &point,
            4,
            Channel::new(0, 1.0, 2.0),
            0.0,
            1.0,
            0.0,
            Vec3::ZERO,
        );
        assert!((value.x - 3.0).abs() < 1e-5, "{value:?}");
        assert!((value.y - 1.0).abs() < 1e-5, "{value:?}");
        assert!((value.z + 1.0).abs() < 1e-5, "{value:?}");
    }
}
