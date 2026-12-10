//! Scene camera extraction, derived directly from the NIF block table.
//!
//! No assumption from earlier menu work: `extract` scans every block for a
//! `NiCamera`, resolves the owning node from the child lists of every node
//! block, walks the node chain to the root, and reads the authored
//! controllers of the camera chain and of the look-at target. The rail, the
//! aim and the roll are sampled from the keys that are actually present.

use fiesta_nif::{Block, BlockRef, FloatKey, Nif, TransformController, Vec3Key};

use crate::map_animation::{block_ref, cycle_controller_time, sample_vec3_keys};
use crate::scene_graph::{av_matrix, node_parts};

use bevy::camera::Viewport;
use bevy::prelude::*;

/// `NiCamera.Camera Flags`. The field is documented as obsolete; both corpora
/// author zero and no renderer bit is defined here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CameraFlags(pub u16);

impl CameraFlags {
    pub fn bits(self) -> u16 {
        self.0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// Gamebryo's unit-square camera viewport (`left, right, top, bottom`, with a
/// bottom-left origin). The default `0,1,1,0` is the whole render target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraViewport {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

impl Default for CameraViewport {
    fn default() -> Self {
        Self {
            left: 0.0,
            right: 1.0,
            top: 1.0,
            bottom: 0.0,
        }
    }
}

impl CameraViewport {
    pub fn from_array([left, right, top, bottom]: [f32; 4]) -> Self {
        let value = |value: f32, fallback: f32| {
            if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                fallback
            }
        };
        Self {
            left: value(left, 0.0),
            right: value(right, 1.0),
            top: value(top, 1.0),
            bottom: value(bottom, 0.0),
        }
    }

    pub fn is_full(self) -> bool {
        self.left <= 0.0 && self.right >= 1.0 && self.top >= 1.0 && self.bottom <= 0.0
    }

    /// Top-left normalised rectangle `[x, y, width, height]`, or `None` for
    /// the full render target.
    pub fn normalized_rect(self) -> Option<[f32; 4]> {
        if self.is_full() || self.left >= self.right || self.bottom >= self.top {
            return None;
        }
        Some([
            self.left,
            1.0 - self.top,
            self.right - self.left,
            self.top - self.bottom,
        ])
    }

    /// Physical top-left position and size for a render-target size.
    pub fn physical_rect(self, physical: UVec2) -> (UVec2, UVec2) {
        let [x, y, width, height] = self
            .normalized_rect()
            .unwrap_or([0.0, 0.0, 1.0, 1.0]);
        let target_width = physical.x.max(1);
        let target_height = physical.y.max(1);
        let position_x =
            ((x * target_width as f32).round() as u32).min(target_width.saturating_sub(1));
        let position_y =
            ((y * target_height as f32).round() as u32).min(target_height.saturating_sub(1));
        let size_x = ((width * target_width as f32).round() as u32)
            .max(1)
            .min(target_width - position_x);
        let size_y = ((height * target_height as f32).round() as u32)
            .max(1)
            .min(target_height - position_y);
        (
            UVec2::new(position_x, position_y),
            UVec2::new(size_x, size_y),
        )
    }

    /// Maps the authored viewport to a Bevy camera viewport. The full target
    /// stays `None`, which is Bevy's resize-following default.
    pub fn to_bevy(self, physical: UVec2) -> Option<Viewport> {
        if self.normalized_rect().is_none() {
            return None;
        }
        let (physical_position, physical_size) = self.physical_rect(physical);
        Some(Viewport {
            physical_position,
            physical_size,
            depth: 0.0..1.0,
        })
    }

    pub fn aspect(self, physical: UVec2) -> f32 {
        let (_, size) = self.physical_rect(physical);
        size.x as f32 / size.y.max(1) as f32
    }
}

/// One authored camera of a scene.
#[derive(Clone, Default)]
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
    /// The camera controller's cycle flags, not `NiCamera.Camera Flags`.
    pub controller_flags: u16,
    /// Obsolete `NiCamera.Camera Flags` field.
    pub camera_flags: CameraFlags,
    pub viewport: CameraViewport,
    pub lod_adjust: f32,
    /// Authored `NiCamera.Scene` root, or `None` for the whole NIF.
    pub scene: Option<usize>,
    /// Deprecated in the NIF format and always empty in both corpora; kept
    /// for audit completeness.
    pub screen_polygons: Vec<BlockRef>,
    pub screen_textures: Vec<BlockRef>,
    /// Static world transform of the chain above the animated node.
    pub prefix: Mat4,
    /// Static transforms between the animated node and the camera block.
    pub suffix: Mat4,
    pub base_position: Vec3,
    pub rail: Vec<Vec3Key>,
    /// Authored `NiPosData.interpolation` for the rail keys.
    pub rail_interpolation: u32,
    pub rotation: Quat,
    pub aim: Option<AimRig>,
}

/// The look-at rig of an animated camera node.
#[derive(Clone)]
pub struct AimRig {
    pub target: usize,
    pub target_name: String,
    /// Static world transform of the target's ancestors.
    pub parent_world: Mat4,
    pub base: Vec3,
    pub keys: Vec<Vec3Key>,
    /// Authored key mode of the target translation track.
    pub keys_interpolation: u32,
    pub roll_base: f32,
    pub roll: Vec<FloatKey>,
    /// Authored key mode of the roll track.
    pub roll_interpolation: u32,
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
    /// World rotation of the camera node. Used when the camera has no
    /// look-at rig (`SelectCam_*.nif`).
    pub rotation: Quat,
}

impl SceneCamera {
    /// Finds the scene camera by scanning every block and node.
    pub fn extract(nif: &Nif) -> Option<Self> {
        let parents = parent_table(nif);
        let (camera_block, camera) = nif
            .blocks
            .iter()
            .enumerate()
            .find_map(|(index, block)| match block {
                Block::Camera(camera)
                    if !crate::nif_query::effective_hidden(nif, &parents, index) =>
                {
                    Some((index, camera))
                }
                _ => None,
            })?;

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
        let driver_matrix = local_of(nif, driver);
        let mut base_position = driver_matrix.w_axis.truncate();
        let mut rail = Vec::new();
        let mut rail_interpolation = 1;
        let (_, mut rotation, _) = driver_matrix.to_scale_rotation_translation();
        let mut aim = None;
        let mut stop = 0.0;
        let mut start = 0.0;
        let mut frequency = 1.0;
        let mut phase = 0.0;
        let mut controller_flags = 0;
        if let Some(controller) = controller_of(nif, driver as i32) {
            stop = controller.base.stop_time;
            start = controller.base.start_time;
            frequency = controller.base.frequency;
            phase = controller.base.phase;
            controller_flags = controller.base.flags;
            match block_ref(nif, controller.interpolator) {
                Some(Block::LookAtInterpolator(look_at)) => {
                    base_position = vec3(look_at.translation);
                    (rail_interpolation, rail) =
                        point3_keys(nif, look_at.translation_interpolator);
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
                    (rail_interpolation, rail) = transform_keys(nif, interpolator.data);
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
            controller_flags,
            camera_flags: CameraFlags(camera.flags),
            viewport: CameraViewport::from_array(camera.viewport),
            lod_adjust: if camera.lod_adjust.is_finite() && camera.lod_adjust > 0.0 {
                camera.lod_adjust
            } else {
                1.0
            },
            scene: (camera.scene >= 0 && (camera.scene as usize) < nif.blocks.len())
                .then_some(camera.scene as usize),
            screen_polygons: camera.screen_polygons.clone(),
            screen_textures: camera.screen_textures.clone(),
            prefix,
            suffix,
            base_position,
            rail,
            rail_interpolation,
            rotation,
            aim,
        })
    }

    /// Number of authored rail keys.
    pub fn rail_len(&self) -> usize {
        self.rail.len()
    }

    /// The authored `NiCamera.Scene` root, or `fallback` when the camera
    /// renders the whole NIF.
    pub fn scene_root(&self, fallback: usize) -> usize {
        self.scene.unwrap_or(fallback)
    }

    /// Whether `node` is inside the authored scene subtree. `None` means the
    /// whole NIF.
    pub fn contains_node(&self, parents: &[Option<usize>], node: usize) -> bool {
        let Some(root) = self.scene else {
            return true;
        };
        let mut current = Some(node);
        while let Some(index) = current {
            if index == root {
                return true;
            }
            current = parents.get(index).copied().flatten();
        }
        false
    }

    /// Gamebryo applies `LODAdjust` as a distance multiplier.
    pub fn lod_distance(&self, distance: f32) -> f32 {
        distance * self.lod_adjust
    }

    /// Samples the authored pose at `time` (NIF space).
    pub fn sample(&self, time: f32) -> CameraSample {
        let t = cycle_controller_time(
            time,
            self.start,
            self.stop,
            self.frequency,
            self.phase,
            self.controller_flags,
        );
        let rail = if self.rail.is_empty() {
            self.base_position
        } else {
            sample_vec3_keys(&self.rail, self.rail_interpolation, t)
        };
        let local = Mat4::from_translation(rail) * Mat4::from_quat(self.rotation);
        let world = self.prefix * local * self.suffix;
        let position = world.w_axis.truncate();
        let (_, rotation, _) = world.to_scale_rotation_translation();
        let (aim, roll) = match &self.aim {
            Some(rig) => (
                Some(rig.sample(t)),
                sample_roll(&rig.roll, rig.roll_interpolation, rig.roll_base, t),
            ),
            None => (None, 0.0),
        };
        CameraSample {
            position,
            aim,
            roll,
            rotation,
        }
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
        let mut keys_interpolation = 1;
        if let Some(controller) = controller_of(nif, target as i32) {
            if let Some(Block::TransformInterpolator(interpolator)) =
                block_ref(nif, controller.interpolator)
            {
                base = vec3(interpolator.translation);
                (keys_interpolation, keys) = transform_keys(nif, interpolator.data);
            }
        }
        let (roll_base, roll_interpolation, roll) = float_keys(nif, look_at.roll_interpolator);

        let controller = controller_of(nif, target as i32);
        Self {
            target,
            target_name: look_at.look_at_name.clone(),
            parent_world,
            base,
            keys,
            keys_interpolation,
            roll_base,
            roll,
            roll_interpolation,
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
        let local = if self.keys.is_empty() {
            self.base
        } else {
            sample_vec3_keys(&self.keys, self.keys_interpolation, t)
        };
        (self.parent_world * Mat4::from_translation(local))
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

fn point3_keys(nif: &Nif, interpolator: i32) -> (u32, Vec<fiesta_nif::Vec3Key>) {
    let Some(Block::Point3Interpolator(interpolator)) = block_ref(nif, interpolator) else {
        return (1, Vec::new());
    };
    let Some(Block::PosData(data)) = block_ref(nif, interpolator.data) else {
        return (1, Vec::new());
    };
    (data.interpolation, data.keys.clone())
}

fn transform_keys(nif: &Nif, data: i32) -> (u32, Vec<fiesta_nif::Vec3Key>) {
    let Some(Block::TransformData(data)) = block_ref(nif, data) else {
        return (1, Vec::new());
    };
    (data.translation_type, data.translations.clone())
}

fn float_keys(nif: &Nif, interpolator: i32) -> (f32, u32, Vec<fiesta_nif::FloatKey>) {
    let Some(Block::FloatInterpolator(interpolator)) = block_ref(nif, interpolator) else {
        return (0.0, 1, Vec::new());
    };
    let (interpolation, keys) = match block_ref(nif, interpolator.data) {
        Some(Block::FloatData(data)) => (data.interpolation, data.keys.clone()),
        _ => (1, Vec::new()),
    };
    (interpolator.value, interpolation, keys)
}

fn sample_roll(
    keys: &[fiesta_nif::FloatKey],
    interpolation: u32,
    base: f32,
    time: f32,
) -> f32 {
    if keys.is_empty() {
        base
    } else {
        crate::map_animation::sample_float_keys(keys, interpolation, time)
    }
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

/// The authored projection from `NiCamera.frustum` (l, r, b, t, near, far).
pub fn projection_of(camera: &SceneCamera) -> Projection {
    let [left, right, bottom, top, near, far] = camera.frustum;
    if camera.orthographic {
        Projection::Orthographic(OrthographicProjection {
            area: Rect::new(left, bottom, right, top),
            near: near.max(0.1),
            far: far.max(near + 1.0),
            ..OrthographicProjection::default_3d()
        })
    } else {
        // Gamebryo stores the perspective frustum as tangent half-extents. The
        // authored near plane is not necessarily 1, so dividing by it again
        // collapses cameras such as `SelectCam_*.nif` (near 242).
        let fov = 2.0 * ((top - bottom).abs() * 0.5).atan();
        Projection::Perspective(PerspectiveProjection {
            fov,
            near: near.max(0.1),
            far: far.max(near + 1.0),
            ..default()
        })
    }
}

/// Authored horizontal FOV from the tangent frustum.
pub fn authored_horizontal_fov(view: &SceneCamera) -> Option<f32> {
    let [left, right, _, _, near, _] = view.frustum;
    (near > 0.0).then(|| 2.0 * ((right - left).abs() * 0.5).atan())
}

/// FOV policy for an authored camera:
///
/// - At or below the authored aspect, keep the authored vertical FOV.
/// - On wider windows, keep the authored horizontal FOV and derive the
///   vertical FOV from the window aspect.
pub fn fitted_vertical_fov(view: &SceneCamera, window_aspect: f32) -> Option<f32> {
    let [left, right, bottom, top, near, _] = view.frustum;
    if near <= 0.0 || window_aspect <= 0.0 {
        return None;
    }
    let authored_aspect = (right - left).abs() / (top - bottom).abs().max(1e-6);
    let vertical = 2.0 * ((top - bottom).abs() * 0.5).atan();
    if window_aspect <= authored_aspect {
        return Some(vertical);
    }
    let horizontal = authored_horizontal_fov(view)?;
    Some(2.0 * ((horizontal * 0.5).tan() / window_aspect).atan())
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

    #[test]
    fn tangent_frustum_gives_the_select_cam_fov() {
        let camera = SceneCamera {
            frustum: [-0.19920148, 0.19920148, 0.112051, -0.112051, 242.42, 49621.8],
            ..Default::default()
        };
        let horizontal = authored_horizontal_fov(&camera).unwrap();
        assert!((horizontal.to_degrees() - 22.5).abs() < 0.1);
        let vertical = fitted_vertical_fov(&camera, 16.0 / 9.0).unwrap();
        assert!((vertical.to_degrees() - 12.8).abs() < 0.1);
    }

    #[test]
    fn wide_window_keeps_the_authored_horizontal_fov() {
        let camera = SceneCamera {
            frustum: [-0.19920148, 0.19920148, 0.112051, -0.112051, 242.42, 49621.8],
            ..Default::default()
        };
        let authored = authored_horizontal_fov(&camera).unwrap();
        let aspect = 32.0 / 9.0;
        let vertical = fitted_vertical_fov(&camera, aspect).unwrap();
        let horizontal = 2.0 * ((vertical * 0.5).tan() * aspect).atan();
        assert!((horizontal - authored).abs() < 1.0e-4);
    }

    #[test]
    fn projection_keeps_the_authored_near_plane() {
        let camera = SceneCamera {
            frustum: [-0.19920148, 0.19920148, 0.112051, -0.112051, 242.42, 49621.8],
            ..Default::default()
        };
        match projection_of(&camera) {
            Projection::Perspective(projection) => {
                assert!((projection.near - 242.42).abs() < 1.0e-4);
                assert!((projection.far - 49621.8).abs() < 1.0e-2);
            }
            _ => panic!("perspective camera expected"),
        }
    }

    #[test]
    fn default_viewport_is_the_full_render_target() {
        let viewport = CameraViewport::default();
        assert!(viewport.is_full());
        assert_eq!(viewport.normalized_rect(), None);
        let physical = UVec2::new(1200, 800);
        assert!(viewport.to_bevy(physical).is_none());
        assert_eq!(viewport.aspect(physical), 1.5);
    }

    #[test]
    fn non_default_viewport_changes_the_render_rect() {
        let viewport = CameraViewport::from_array([0.25, 0.75, 0.75, 0.25]);
        assert_eq!(viewport.normalized_rect(), Some([0.25, 0.25, 0.5, 0.5]));
        let physical = UVec2::new(1000, 800);
        let (position, size) = viewport.physical_rect(physical);
        assert_eq!(position, UVec2::new(250, 200));
        assert_eq!(size, UVec2::new(500, 400));
        let bevy = viewport.to_bevy(physical).expect("sub-viewport");
        assert_eq!(bevy.physical_position, position);
        assert_eq!(bevy.physical_size, size);
        assert!((viewport.aspect(physical) - 1.25).abs() < 1e-6);
    }

    #[test]
    fn camera_flags_and_lod_adjust_are_typed() {
        let flags = CameraFlags(0x8001);
        assert_eq!(flags.bits(), 0x8001);
        assert!(!flags.is_empty());
        assert!(CameraFlags::default().is_empty());

        let camera = SceneCamera {
            lod_adjust: 2.0,
            ..Default::default()
        };
        assert_eq!(camera.lod_distance(10.0), 20.0);
    }

    #[test]
    fn scene_reference_filters_to_the_authored_subtree() {
        let parents = [None, Some(0), Some(1), None];
        let camera = SceneCamera {
            scene: Some(1),
            ..Default::default()
        };
        assert!(camera.contains_node(&parents, 1));
        assert!(camera.contains_node(&parents, 2));
        assert!(!camera.contains_node(&parents, 0));
        assert!(!camera.contains_node(&parents, 3));
        assert_eq!(camera.scene_root(0), 1);

        let whole_scene = SceneCamera::default();
        for node in 0..4 {
            assert!(whole_scene.contains_node(&parents, node));
        }
        assert_eq!(whole_scene.scene_root(3), 3);
    }

    #[test]
    fn compact_preview_camera_matches_the_authored_fields() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping camera fixture");
            return;
        };
        let path = std::path::PathBuf::from(root)
            .join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping camera fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("login NIF parses");
        let camera = SceneCamera::extract(&nif).expect("authored preview camera");
        assert_eq!(camera.viewport, CameraViewport::default());
        assert_eq!(camera.camera_flags, CameraFlags(0));
        assert_eq!(camera.lod_adjust, 1.0);
        assert_eq!(camera.scene, None);
        assert!(camera.screen_polygons.is_empty());
        assert!(camera.screen_textures.is_empty());
    }

    fn point3_key(time: f32, x: f32) -> Vec3Key {
        Vec3Key {
            time,
            value: fiesta_nif::Vec3 { x, y: 0.0, z: 0.0 },
            ..Default::default()
        }
    }

    #[test]
    fn camera_rail_uses_the_authored_key_mode() {
        let camera = SceneCamera {
            base_position: Vec3::ZERO,
            rail: vec![point3_key(0.0, 0.0), point3_key(10.0, 10.0)],
            // Step keys hold the previous value until the next authored key.
            rail_interpolation: 5,
            rotation: Quat::IDENTITY,
            prefix: Mat4::IDENTITY,
            suffix: Mat4::IDENTITY,
            controller_flags: 0x0004,
            start: 0.0,
            stop: 10.0,
            frequency: 1.0,
            phase: 0.0,
            ..Default::default()
        };
        assert!((camera.sample(5.0).position.x - 0.0).abs() < 1e-6);
        assert!((camera.sample(10.0).position.x - 10.0).abs() < 1e-6);
    }

    #[test]
    fn roll_track_uses_the_authored_key_mode() {
        let keys = vec![
            FloatKey {
                time: 0.0,
                value: 0.0,
                ..Default::default()
            },
            FloatKey {
                time: 10.0,
                value: 1.0,
                ..Default::default()
            },
        ];
        assert!((sample_roll(&keys, 5, 0.0, 5.0) - 0.0).abs() < 1e-6);
        assert!((sample_roll(&keys, 5, 0.0, 10.0) - 1.0).abs() < 1e-6);
        assert!((sample_roll(&[], 1, 0.25, 3.0) - 0.25).abs() < 1e-6);
    }
}
