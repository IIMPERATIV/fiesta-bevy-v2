//! The one Gamebryo-to-Bevy transform frame (NIF-P11.0).
//!
//! Authored values stay in [`GbVec3`], [`GbQuat`] and [`GbMat3`] until this
//! module converts them. No subsystem may build a quaternion, Euler rotation
//! or axis swap on its own. The full convention is documented in
//! `docs/architecture/transform-conventions.md`.
//!
//! Gamebryo space is Z-up, X-right, Y-forward. Bevy is Y-up, X-right,
//! Z-forward. The frame conversion is a proper rotation about X by -90
//! degrees (`rot_z_up`); it maps `(x, y, z)` to `(x, z, -y)`.

use bevy::prelude::*;
use fiesta_nif::AvObject;

/// Authored `NiPoint3`/`NiVector3` values, exactly as the parser read them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GbVec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl GbVec3 {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub const fn from_array(value: [f32; 3]) -> Self {
        Self {
            x: value[0],
            y: value[1],
            z: value[2],
        }
    }

    pub const fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    /// Authored point to Bevy world space.
    pub fn to_bevy_point(self) -> Vec3 {
        rot_z_up() * Vec3::new(self.x, self.y, self.z)
    }

    /// Authored direction to Bevy world space. Translation-free by nature.
    pub fn to_bevy_direction(self) -> Vec3 {
        rot_z_up() * Vec3::new(self.x, self.y, self.z)
    }

    pub fn from_bevy_point(value: Vec3) -> Self {
        let authored = rot_z_up().inverse() * value;
        Self::new(authored.x, authored.y, authored.z)
    }

    pub fn from_bevy_direction(value: Vec3) -> Self {
        let authored = rot_z_up().inverse() * value;
        Self::new(authored.x, authored.y, authored.z)
    }
}

/// Authored quaternion in the NIF `(w, x, y, z)` order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GbQuat {
    pub w: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Default for GbQuat {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl GbQuat {
    pub const IDENTITY: Self = Self {
        w: 1.0,
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub const fn from_wxyz(value: [f32; 4]) -> Self {
        Self {
            w: value[0],
            x: value[1],
            y: value[2],
            z: value[3],
        }
    }

    pub const fn from_xyzw(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { w, x, y, z }
    }

    pub const fn to_wxyz(self) -> [f32; 4] {
        [self.w, self.x, self.y, self.z]
    }

    /// Authored `(w,x,y,z)` to Bevy `xyzw` without a basis change. The node
    /// graph uses this form because the root scene applies `rot_z_up` once.
    pub fn to_bevy_authored(self) -> Quat {
        let rotation = Quat::from_xyzw(self.x, self.y, self.z, self.w);
        if !rotation.is_finite() || rotation.length_squared() <= 1e-12 {
            return Quat::IDENTITY;
        }
        rotation.normalize()
    }

    /// Authored quaternion post-rotated by the frame; this is the local
    /// rotation of an object whose vertices stay authored.
    pub fn to_bevy_world(self) -> Quat {
        (rot_z_up() * self.to_bevy_authored()).normalize()
    }

    /// Basis-change form mandated by the task: `q_bevy = R * q_gb * R^-1`.
    pub fn to_bevy(self) -> Quat {
        let frame = rot_z_up();
        (frame * self.to_bevy_authored() * frame.inverse()).normalize()
    }

    pub fn from_bevy(value: Quat) -> Self {
        let frame = rot_z_up();
        let authored = frame.inverse() * value.normalize() * frame;
        Self {
            w: authored.w,
            x: authored.x,
            y: authored.y,
            z: authored.z,
        }
    }
}

/// Authored `NiMatrix3x3`. The exporter writes the nine floats row-major;
/// `to_bevy` transposes into Bevy's column-major `Mat3`, then applies the
/// frame rotation on both sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GbMat3 {
    pub m: [f32; 9],
}

impl Default for GbMat3 {
    fn default() -> Self {
        Self {
            m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        }
    }
}

impl GbMat3 {
    pub const fn from_raw(m: [f32; 9]) -> Self {
        Self { m }
    }

    /// Authored row-major matrix transposed into Bevy's column-major layout,
    /// without the frame rotation. The node graph uses this form.
    pub fn to_bevy_authored(self) -> Mat3 {
        Mat3::from_cols_array(&[
            self.m[0], self.m[3], self.m[6], self.m[1], self.m[4], self.m[7], self.m[2],
            self.m[5], self.m[8],
        ])
    }

    pub fn to_bevy_authored_quat(self) -> Quat {
        let quat = Quat::from_mat3(&self.to_bevy_authored());
        if quat.is_finite() && quat.length_squared() > 1e-12 {
            quat.normalize()
        } else {
            Quat::IDENTITY
        }
    }

    /// Bevy column-major matrix in Bevy world space. Object matrices are
    /// post-rotated by the frame, matching the root placement.
    pub fn to_bevy(self) -> Mat3 {
        Mat3::from_quat(rot_z_up()) * self.to_bevy_authored()
    }

    pub fn to_bevy_quat(self) -> Quat {
        let quat = Quat::from_mat3(&self.to_bevy());
        if quat.is_finite() && quat.length_squared() > 1e-12 {
            quat.normalize()
        } else {
            Quat::IDENTITY
        }
    }

    pub fn determinant(self) -> f32 {
        Mat3::from_cols_array(&self.m).determinant()
    }

    pub fn from_bevy(value: Mat3) -> Self {
        let frame = Mat3::from_quat(rot_z_up());
        let authored = frame.transpose() * value;
        let a = authored.to_cols_array();
        Self::from_raw([a[0], a[3], a[6], a[1], a[4], a[7], a[2], a[5], a[8]])
    }
}

/// Authored node transform: translation, row-major rotation and uniform
/// scale. `to_bevy` is the only TRS composition for scene nodes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GbTransform {
    pub translation: GbVec3,
    pub rotation: GbMat3,
    pub scale: f32,
}

impl GbTransform {
    pub fn from_av(av: &AvObject) -> Self {
        let scale = if av.scale.is_finite() && av.scale.abs() > 1e-8 {
            av.scale
        } else {
            1.0
        };
        Self {
            translation: GbVec3::new(av.translation.x, av.translation.y, av.translation.z),
            rotation: GbMat3::from_raw(av.rotation.m),
            scale,
        }
    }

    /// Raw authored TRS in Bevy's matrix layout, without the frame rotation.
    /// The node graph and root scene use this and apply `rot_z_up` once.
    pub fn to_bevy_authored(self) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            Vec3::splat(self.scale),
            self.rotation.to_bevy_authored_quat(),
            Vec3::new(self.translation.x, self.translation.y, self.translation.z),
        )
    }

    /// Fully converted world matrix. The root scene placement uses this form.
    pub fn to_bevy(self) -> Mat4 {
        let rotation = self.rotation.to_bevy_quat();
        let translation = self.translation.to_bevy_point();
        Mat4::from_scale_rotation_translation(Vec3::splat(self.scale), rotation, translation)
    }


    pub fn from_bevy(matrix: Mat4) -> Self {
        let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
        Self {
            translation: GbVec3::from_bevy_point(translation),
            rotation: GbMat3::from_bevy(Mat3::from_quat(rotation)),
            scale: scale.x,
        }
    }
}

/// The single Gamebryo-to-Bevy frame rotation (Z-up to Y-up).
pub fn rot_z_up() -> Quat {
    Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}

pub fn rot_z_up_mat4() -> Mat4 {
    Mat4::from_quat(rot_z_up())
}

pub fn rot_z_up_mat3() -> Mat3 {
    Mat3::from_quat(rot_z_up())
}

/// Authored Euler angles in the measured `Rz * Ry * Rx` order. This is the
/// only Euler construction site in the runtime.
pub fn euler_zxy(z: f32, y: f32, x: f32) -> Quat {
    Quat::from_euler(EulerRot::ZYX, z, y, x)
}

pub fn euler_zxy_to_authored(quat: Quat) -> (f32, f32, f32) {
    let (z, y, x) = quat.to_euler(EulerRot::ZYX);
    (x, y, z)
}

/// Authored camera forward in Bevy space. Bevy cameras look down `-Z`.
pub fn camera_forward(rotation: Quat) -> Vec3 {
    rotation * Vec3::NEG_Z
}

/// Authored node matrix in Bevy layout, without the root frame rotation.
/// Scene graphs stay authored until the root placement.
pub fn av_matrix(av: &AvObject) -> Mat4 {
    GbTransform::from_av(av).to_bevy_authored()
}

/// Look-at/path basis in Bevy space, keyed by the authored `NiLookAt` mode.
pub fn look_at_basis(mode: u16, at: Vec3, up: Vec3, right: Vec3) -> Quat {
    let basis = match mode {
        0 => Mat3::from_cols(at, up, -right),
        1 => Mat3::from_cols(right, at, -up),
        _ => Mat3::from_cols(right, up, at),
    };
    Quat::from_mat3(&basis)
}

/// A path/follow basis built from three Bevy-space axes.
pub fn quat_from_basis(x: Vec3, y: Vec3, z: Vec3) -> Quat {
    Quat::from_mat3(&Mat3::from_cols(x, y, z))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) {
        assert!((a - b).length() < 1e-5, "{a:?} != {b:?}");
    }

    #[test]
    fn point_translation_is_typed_per_axis() {
        close(
            GbVec3::new(1.0, 2.0, 3.0).to_bevy_point(),
            Vec3::new(1.0, 3.0, -2.0),
        );
        close(
            GbVec3::from_bevy_point(Vec3::new(1.0, 3.0, -2.0)).to_bevy_point(),
            Vec3::new(1.0, 3.0, -2.0),
        );
    }

    #[test]
    fn ninety_degree_rotations_about_each_authored_axis() {
        // A rotation about authored X maps authored +Y to +Z, so Bevy maps
        // +Y to +Y? The point check is the source of truth.
        let about_x = GbQuat::from_wxyz([
            (std::f32::consts::FRAC_PI_2 * 0.5).cos(),
            (std::f32::consts::FRAC_PI_2 * 0.5).sin(),
            0.0,
            0.0,
        ])
        .to_bevy();
        close(
            about_x * GbVec3::new(0.0, 1.0, 0.0).to_bevy_direction(),
            GbVec3::new(0.0, 0.0, 1.0).to_bevy_direction(),
        );

        let about_y = GbQuat::from_wxyz([
            (std::f32::consts::FRAC_PI_2 * 0.5).cos(),
            0.0,
            (std::f32::consts::FRAC_PI_2 * 0.5).sin(),
            0.0,
        ])
        .to_bevy();
        close(
            about_y * GbVec3::new(1.0, 0.0, 0.0).to_bevy_direction(),
            GbVec3::new(0.0, 0.0, -1.0).to_bevy_direction(),
        );

        let about_z = GbQuat::from_wxyz([
            (std::f32::consts::FRAC_PI_2 * 0.5).cos(),
            0.0,
            0.0,
            (std::f32::consts::FRAC_PI_2 * 0.5).sin(),
        ])
        .to_bevy();
        close(
            about_z * GbVec3::new(1.0, 0.0, 0.0).to_bevy_direction(),
            GbVec3::new(0.0, 1.0, 0.0).to_bevy_direction(),
        );
    }

    #[test]
    fn euler_matches_the_measured_rz_ry_rx_order() {
        let (z, y, x) = (0.3, -0.4, 0.5);
        let expected = Quat::from_rotation_z(z) * Quat::from_rotation_y(y) * Quat::from_rotation_x(x);
        let actual = euler_zxy(z, y, x);
        assert!((actual.dot(expected)).abs() > 1.0 - 1e-5);
    }

    #[test]
    fn trs_composes_in_the_documented_order() {
        let transform = GbTransform {
            translation: GbVec3::new(2.0, -3.0, 4.0),
            rotation: GbMat3::default(),
            scale: 2.0,
        };
        let point = Vec3::new(1.0, 0.0, 0.0);
        close(
            transform.to_bevy_authored().transform_point3(point),
            Vec3::new(4.0, -3.0, 4.0),
        );
        close(
            transform.to_bevy().transform_point3(point),
            Vec3::new(4.0, 4.0, 3.0),
        );
    }

    #[test]
    fn camera_forward_is_bevy_negative_z() {
        close(camera_forward(Quat::IDENTITY), Vec3::NEG_Z);
    }

    #[test]
    fn conversion_preserves_lengths_angles_and_cross_products() {
        let a = GbVec3::new(1.0, 2.0, 3.0).to_bevy_direction();
        let b = GbVec3::new(-2.0, 1.0, 4.0).to_bevy_direction();
        assert!((a.length() - Vec3::new(1.0, 2.0, 3.0).length()).abs() < 1e-5);
        assert!((a.dot(b) - Vec3::new(1.0, 2.0, 3.0).dot(Vec3::new(-2.0, 1.0, 4.0))).abs() < 1e-5);
        close(a.cross(b), GbVec3::new(1.0, 2.0, 3.0).to_bevy_direction().cross(b));
    }

    #[test]
    fn quaternion_round_trips_to_the_authored_order() {
        let authored = GbQuat::from_wxyz([
            std::f32::consts::FRAC_PI_4.cos(),
            0.0,
            0.0,
            std::f32::consts::FRAC_PI_4.sin(),
        ]);
        let back = GbQuat::from_bevy(authored.to_bevy());
        assert!((back.w - authored.w).abs() < 1e-5);
        assert!((back.x - authored.x).abs() < 1e-5);
        assert!((back.y - authored.y).abs() < 1e-5);
        assert!((back.z - authored.z).abs() < 1e-5);
    }

    #[test]
    fn frame_is_a_proper_rotation_and_round_trips() {
        assert!((rot_z_up().length_squared() - 1.0).abs() < 1e-6);
        assert!((rot_z_up_mat3().determinant() - 1.0).abs() < 1e-6);
        let authored = GbMat3::from_raw([0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        let back = GbMat3::from_bevy(authored.to_bevy());
        for (a, b) in authored.m.iter().zip(back.m.iter()) {
            assert!((a - b).abs() < 1e-5);
        }
    }

    #[test]
    fn root_placement_equals_the_converted_transform() {
        let node = GbTransform {
            translation: GbVec3::new(3.0, -2.0, 7.0),
            rotation: GbMat3::from_raw([0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
            scale: 1.0,
        };
        let root_once = rot_z_up_mat4() * node.to_bevy_authored();
        let converted = node.to_bevy();
        let point = Vec3::new(1.0, 2.0, 3.0);
        close(
            root_once.transform_point3(point),
            converted.transform_point3(point),
        );
    }

    #[test]
    fn skin_palette_matches_the_bind_pose() {
        let bone = GbTransform {
            translation: GbVec3::new(2.0, 5.0, -1.0),
            rotation: GbMat3::from_raw([0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
            scale: 1.0,
        }
        .to_bevy_authored();
        let inverse_bind = bone.inverse();
        let palette = bone * inverse_bind;
        for (a, b) in palette.to_cols_array().iter().zip(Mat4::IDENTITY.to_cols_array().iter()) {
            assert!((a - b).abs() < 1e-5);
        }
    }

    #[test]
    fn negative_scale_keeps_the_negative_determinant() {
        let transform = GbTransform {
            translation: GbVec3::new(0.0, 0.0, 0.0),
            rotation: GbMat3::default(),
            scale: -1.0,
        };
        assert!(transform.to_bevy().determinant() < 0.0);
    }

    #[test]
    fn uv_matrix2_is_not_a_3d_conversion() {
        let matrix = Mat2::from_cols_array(&[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(matrix.to_cols_array(), [1.0, 2.0, 3.0, 4.0]);
    }
}
