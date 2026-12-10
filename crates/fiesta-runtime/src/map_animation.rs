//! Map animation data and evaluation (F3.3).
//!
//! Bevy handles and components live here, but no gameplay systems: morph,
//! UV, alpha and node tracks are built by the map scene in the game crate and
//! evaluated from this typed resource. No file format is read here.

use std::sync::Arc;

use bevy::math::Affine2;
use bevy::prelude::*;
use fiesta_nif::{Block, BlockRef, Nif, TextKey, TimeController};

use crate::material::{MapDetailParams, MapMaterial};
use crate::skin::SkinPart;

#[derive(Resource, Default)]
pub struct MapAnimations {
    pub morphs: Vec<MapMorph>,
    pub uvs: Vec<MapUvAnimation>,
    pub flips: Vec<MapFlipAnimation>,
    pub alphas: Vec<MapAlphaAnimation>,
    pub colors: Vec<MapColorAnimation>,
    pub nodes: Vec<MapNodeInstance>,
}

pub struct MapMorph {
    pub mesh: Handle<Mesh>,
    pub base_positions: Vec<[f32; 3]>,
    pub targets: Vec<Vec<[f32; 3]>>,
    pub tracks: Vec<FloatTrack>,
}

#[derive(Clone)]
pub struct MapUvAnimation {
    pub material: Handle<MapMaterial>,
    /// Authored texture slot: 0 base, 2 detail; other slots are not applied yet.
    pub slot: u32,
    /// Shader-map targets are not ordinary texture slots; keep them separate.
    pub shader_map: bool,
    pub operation: u32,
    pub track: FloatTrack,
    /// Static authored descriptor transform for both texture slots.
    pub authored: UvAuthored,
}

/// One `NiFlipController` bound to a material slot.
#[derive(Clone)]
pub struct MapFlipAnimation {
    pub material: Handle<MapMaterial>,
    /// Authored `NiFlipController.texture_slot`.
    pub slot: u32,
    /// Source images in authored order. A missing source keeps `None` so the
    /// authored index is never shifted.
    pub sources: Vec<Option<Handle<Image>>>,
    pub track: FloatTrack,
}

impl MapFlipAnimation {
    /// Gamebryo `NiFlipController::UpdateValue`: index = floor(value + 0.01),
    /// clamped to the authored source array.
    pub fn source_index(&self, time: f32) -> Option<usize> {
        if self.sources.is_empty() {
            return None;
        }
        let value = self.track.eval(time);
        let index = (value + 0.01).floor() as isize;
        Some(index.clamp(0, self.sources.len() as isize - 1) as usize)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct UvAuthored {
    pub base: Affine2,
    pub detail: Affine2,
    /// Authored transforms for slots 1, 3, 4, 5, decals 6..9 and shader 10.
    pub slots: [Affine2; 13],
}

impl Default for UvAuthored {
    fn default() -> Self {
        Self {
            base: Affine2::IDENTITY,
            detail: Affine2::IDENTITY,
            slots: [Affine2::IDENTITY; 13],
        }
    }
}

/// One composed texture-coordinate transform set for a material.
#[derive(Clone, Copy, Debug)]
pub struct UvState {
    pub base: Affine2,
    pub detail: Affine2,
    pub slots: [Affine2; 13],
    pub has_base: bool,
    pub has_detail: bool,
    pub has_slots: [bool; 13],
}

impl Default for UvState {
    fn default() -> Self {
        Self {
            base: Affine2::IDENTITY,
            detail: Affine2::IDENTITY,
            slots: [Affine2::IDENTITY; 13],
            has_base: false,
            has_detail: false,
            has_slots: [false; 13],
        }
    }
}

/// Composes every authored channel on one material. Multiple controllers on
/// one property are not overwritten; base and detail are separate targets.
pub fn compose_uv_channels(channels: &[&MapUvAnimation], time: f32) -> UvState {
    let mut state = UvState::default();
    if let Some(first) = channels.first() {
        state.base = first.authored.base;
        state.detail = first.authored.detail;
        state.slots = first.authored.slots;
        // Keep the base/detail compatibility fields authoritative for
        // callers that construct UvAuthored before the per-slot array.
        state.slots[0] = first.authored.base;
        state.slots[2] = first.authored.detail;
    }
    for channel in channels {
        let value = channel.track.eval(time);
        let transform = match channel.operation {
            0 => Affine2::from_translation(Vec2::new(value, 0.0)),
            1 => Affine2::from_translation(Vec2::new(0.0, value)),
            2 => Affine2::from_angle(value),
            3 => Affine2::from_scale(Vec2::new(value, 1.0)),
            4 => Affine2::from_scale(Vec2::new(1.0, value)),
            _ => continue,
        };
        let slot = if channel.shader_map {
            // `NiTextureTransformController.shader_map` addresses shader map
            // 0..=2, which are material slots 10..=12. They must not fall
            // through to the ordinary base/detail slots.
            10 + channel.slot.min(2) as usize
        } else {
            channel.slot.min(12) as usize
        };
        state.slots[slot] = transform * state.slots[slot];
        state.has_slots[slot] = true;
        if slot == 0 {
            state.base = state.slots[0];
            state.has_base = true;
        } else if slot == 2 {
            state.detail = state.slots[2];
            state.has_detail = true;
        }
    }
    state
}

/// Clones one material into instance-local state. Texture and mesh assets stay
/// shared; only the mutable material parameters are per instance.
pub fn clone_instance_material(
    materials: &mut Assets<MapMaterial>,
    source: &Handle<MapMaterial>,
) -> Option<Handle<MapMaterial>> {
    let template = materials.get(source)?.clone();
    Some(materials.add(template))
}

/// Remaps authored UV channels onto one instance's cloned material handles.
pub fn instance_uv_channels(
    uvs: &[MapUvAnimation],
    mapping: &std::collections::HashMap<Handle<MapMaterial>, Handle<MapMaterial>>,
) -> Vec<MapUvAnimation> {
    uvs.iter()
        .filter_map(|uv| {
            let material = mapping.get(&uv.material)?;
            Some(MapUvAnimation {
                material: material.clone(),
                ..uv.clone()
            })
        })
        .collect()
}

/// Remaps authored flip channels onto one instance's cloned material handles.
pub fn instance_flip_channels(
    flips: &[MapFlipAnimation],
    mapping: &std::collections::HashMap<Handle<MapMaterial>, Handle<MapMaterial>>,
) -> Vec<MapFlipAnimation> {
    flips
        .iter()
        .filter_map(|flip| {
            let material = mapping.get(&flip.material)?;
            Some(MapFlipAnimation {
                material: material.clone(),
                ..flip.clone()
            })
        })
        .collect()
}

/// Remaps authored alpha channels onto one instance's cloned material handles.
pub fn instance_alpha_channels(
    alphas: &[MapAlphaAnimation],
    mapping: &std::collections::HashMap<Handle<MapMaterial>, Handle<MapMaterial>>,
) -> Vec<MapAlphaAnimation> {
    alphas
        .iter()
        .filter_map(|alpha| {
            let material = mapping.get(&alpha.material)?;
            Some(MapAlphaAnimation {
                material: material.clone(),
                track: alpha.track.clone(),
            })
        })
        .collect()
}

/// Applies all authored UV channels, grouping by material so a later channel
/// cannot erase an earlier one. Each material handle is an instance, so two
/// spawned copies can advance independently.
pub fn apply_uv_animations(uvs: &[MapUvAnimation], materials: &mut Assets<MapMaterial>, time: f32) {
    let mut grouped: std::collections::HashMap<Handle<MapMaterial>, Vec<&MapUvAnimation>> =
        std::collections::HashMap::new();
    for uv in uvs {
        grouped.entry(uv.material.clone()).or_default().push(uv);
    }
    for (handle, channels) in grouped {
        let state = compose_uv_channels(&channels, time);
        let Some(mut material) = materials.get_mut(&handle) else {
            continue;
        };
        if state.has_base {
            material.base.uv_transform = state.base;
        }
        if state.has_detail {
            let matrix = state.detail.matrix2.to_cols_array();
            material.extension.params.detail_uv_matrix = Vec4::from_array(matrix);
            material.extension.params.detail_uv_translation = state.detail.translation;
        }
        for slot in 0..state.slots.len() {
            if !state.has_slots[slot] {
                continue;
            }
            let matrix = state.slots[slot].matrix2.to_cols_array();
            material.extension.params.slot_uv[slot].matrix = Vec4::from_array(matrix);
            material.extension.params.slot_uv[slot].translation = state.slots[slot].translation;
            // Bevy samples the base texture through
            // `StandardMaterial::uv_transform`; `slot_uv[0]` is not consulted
            // for the base channel. Mirror the animated base transform so a
            // `NiTextureTransformController` on slot 0 actually scrolls the
            // water ripples.
            if slot == 0 {
                material.base.uv_transform = state.slots[slot];
            }
        }
    }
}

/// Writes one authored texture slot into a material and keeps the slot flags
/// in sync. Returns false for an unmapped Gamebryo affected-map number.
pub fn set_material_texture(
    material: &mut MapMaterial,
    slot: u32,
    texture: Handle<Image>,
) -> bool {
    match slot {
        0 => {
            material.base.base_color_texture = Some(texture);
            material.extension.params.texture_flags &=
                !MapDetailParams::TEXTURE_BASE_FROM_SHADER;
        }
        1 => {
            material.extension.dark_texture = Some(texture);
            material.extension.params.texture_flags |= MapDetailParams::TEXTURE_DARK;
        }
        2 => {
            material.extension.detail_texture = Some(texture);
            material.extension.params.detail_strength = 1.0;
        }
        3 => {
            material.extension.gloss_texture = Some(texture);
            material.extension.params.texture_flags |= MapDetailParams::TEXTURE_GLOSS;
        }
        4 => {
            material.extension.glow_texture = Some(texture);
            material.extension.params.texture_flags |= MapDetailParams::TEXTURE_GLOW;
        }
        5 => {
            material.extension.bump_texture = Some(texture);
            material.extension.params.texture_flags |= MapDetailParams::TEXTURE_BUMP;
        }
        6..=9 => {
            let index = (slot - 6) as usize;
            let bit = [
                MapDetailParams::TEXTURE_DECAL0,
                MapDetailParams::TEXTURE_DECAL1,
                MapDetailParams::TEXTURE_DECAL2,
                MapDetailParams::TEXTURE_DECAL3,
            ][index];
            match index {
                0 => material.extension.decal0_texture = Some(texture),
                1 => material.extension.decal1_texture = Some(texture),
                2 => material.extension.decal2_texture = Some(texture),
                _ => material.extension.decal3_texture = Some(texture),
            }
            material.extension.params.texture_flags |= bit;
            material.extension.params.decal_count =
                material.extension.params.decal_count.max(index as u32 + 1);
        }
        10..=12 => {
            let index = (slot - 10) as usize;
            let bit = [
                MapDetailParams::TEXTURE_SHADER0,
                MapDetailParams::TEXTURE_SHADER1,
                MapDetailParams::TEXTURE_SHADER2,
            ][index];
            match index {
                0 => material.extension.shader0_texture = Some(texture),
                1 => material.extension.shader1_texture = Some(texture),
                _ => material.extension.shader2_texture = Some(texture),
            }
            material.extension.params.texture_flags |= bit;
            material.extension.params.shader_count =
                material.extension.params.shader_count.max(index as u32 + 1);
        }
        _ => return false,
    }
    true
}

/// Applies every authored flip at the scene clock. A missing source keeps the
/// previous texture instead of shifting the authored index.
pub fn apply_flip_animations(
    flips: &[MapFlipAnimation],
    materials: &mut Assets<MapMaterial>,
    time: f32,
) {
    for flip in flips {
        let Some(index) = flip.source_index(time) else {
            continue;
        };
        let Some(Some(texture)) = flip.sources.get(index) else {
            continue;
        };
        let Some(mut material) = materials.get_mut(&flip.material) else {
            continue;
        };
        set_material_texture(&mut material, flip.slot, texture.clone());
    }
}

/// `NiMaterialColorController` channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialColorField {
    Ambient,
    Diffuse,
    Specular,
    Emissive,
}

impl MaterialColorField {
    pub fn from_raw(value: u16) -> Option<Self> {
        match value & 0x0007 {
            0 => Some(Self::Ambient),
            1 => Some(Self::Diffuse),
            2 => Some(Self::Specular),
            3 => Some(Self::Emissive),
            _ => None,
        }
    }

    /// All four fields now have a renderer slot: diffuse and emissive on
    /// `StandardMaterial`, ambient and specular on the authored material
    /// uniforms in `MapDetailParams`.
    pub fn has_renderer_mapping(self) -> bool {
        true
    }
}

/// One transform sample used by the blend helpers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlendTransform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: f32,
}

impl Default for BlendTransform {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: 1.0,
        }
    }
}

/// Gamebryo's normalized-weight pass: negative weights drop out, weights
/// below the authored threshold are removed, the remainder is normalized and
/// `only_highest` keeps the single strongest entry.
pub fn normalized_blend_weights(
    weights: &[f32],
    threshold: f32,
    only_highest: bool,
) -> Vec<f32> {
    let mut out: Vec<f32> = weights.iter().map(|weight| weight.max(0.0)).collect();
    if threshold > 0.0 {
        for weight in &mut out {
            if *weight < threshold {
                *weight = 0.0;
            }
        }
    }
    let sum: f32 = out.iter().sum();
    if sum > 0.0 {
        for weight in &mut out {
            *weight /= sum;
        }
    } else {
        out.fill(0.0);
    }
    if only_highest {
        if let Some((highest, _)) = out
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
        {
            for (index, weight) in out.iter_mut().enumerate() {
                *weight = if index == highest { 1.0 } else { 0.0 };
            }
        }
    }
    out
}

pub fn blend_float(
    values: &[f32],
    weights: &[f32],
    threshold: f32,
    only_highest: bool,
) -> Option<f32> {
    if values.len() != weights.len() || values.is_empty() {
        return None;
    }
    let normalized = normalized_blend_weights(weights, threshold, only_highest);
    if normalized.iter().all(|weight| *weight == 0.0) {
        return None;
    }
    Some(
        values
            .iter()
            .zip(&normalized)
            .map(|(value, weight)| value * weight)
            .sum(),
    )
}

pub fn blend_bool(
    values: &[bool],
    weights: &[f32],
    threshold: f32,
    only_highest: bool,
) -> Option<bool> {
    if values.len() != weights.len() || values.is_empty() {
        return None;
    }
    let normalized = normalized_blend_weights(weights, threshold, only_highest);
    let total: f32 = normalized.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let blended: f32 = values
        .iter()
        .zip(&normalized)
        .map(|(value, weight)| if *value { *weight } else { 0.0 })
        .sum();
    Some(blended / total >= 0.5)
}

pub fn blend_transform(
    values: &[BlendTransform],
    weights: &[f32],
    threshold: f32,
    only_highest: bool,
) -> Option<BlendTransform> {
    if values.len() != weights.len() || values.is_empty() {
        return None;
    }
    let normalized = normalized_blend_weights(weights, threshold, only_highest);
    if normalized.iter().all(|weight| *weight == 0.0) {
        return None;
    }
    let mut translation = Vec3::ZERO;
    let mut rotation = Quat::IDENTITY;
    let mut rotation_sum = Vec4::ZERO;
    let mut scale = 0.0;
    let mut first = true;
    for (value, weight) in values.iter().zip(&normalized) {
        if *weight <= 0.0 {
            continue;
        }
        translation += value.translation * *weight;
        scale += value.scale * *weight;
        let mut quat = value.rotation;
        if !first {
            if rotation.dot(quat) < 0.0 {
                quat = -quat;
            }
        } else {
            first = false;
        }
        rotation_sum += Vec4::from_array(quat.to_array()) * *weight;
    }
    if rotation_sum.length_squared() > 1.0e-12 {
        rotation = Quat::from_xyzw(
            rotation_sum.x,
            rotation_sum.y,
            rotation_sum.z,
            rotation_sum.w,
        )
        .normalize();
    }
    Some(BlendTransform {
        translation,
        rotation,
        scale,
    })
}

/// Composes the accumulated delta onto a base transform, matching the
/// `NiBlendAccumTransformInterpolator` accumulation role.
pub fn accumulate_transform(
    base: BlendTransform,
    delta: BlendTransform,
) -> BlendTransform {
    BlendTransform {
        translation: base.translation + delta.translation,
        rotation: (base.rotation * delta.rotation).normalize(),
        scale: base.scale * delta.scale,
    }
}

/// One `NiMaterialColorController` bound to a material.
pub struct MapColorAnimation {
    pub material: Handle<MapMaterial>,
    pub field: MaterialColorField,
    pub track: Point3Track,
}

/// Applies diffuse and emissive channels. Ambient and specular are explicit
/// gaps until the renderer has a faithful mapping.
pub fn apply_color_animations(
    colors: &[MapColorAnimation],
    materials: &mut Assets<MapMaterial>,
    time: f32,
) {
    for color in colors {
        let value = color.track.eval(time);
        let Some(mut material) = materials.get_mut(&color.material) else {
            continue;
        };
        if !color.field.has_renderer_mapping() {
            continue;
        }
        let [r, g, b] = [
            value.x.clamp(0.0, 1.0),
            value.y.clamp(0.0, 1.0),
            value.z.clamp(0.0, 1.0),
        ];
        match color.field {
            MaterialColorField::Diffuse => {
                let alpha = material.base.base_color.alpha();
                material.base.base_color = Color::srgba(r, g, b, alpha);
            }
            MaterialColorField::Emissive => {
                material.base.emissive = LinearRgba::rgb(r, g, b);
                material.extension.params.emissive_color = Vec4::new(r, g, b, 0.0);
            }
            MaterialColorField::Ambient => {
                let legacy = material.extension.params.ambient_color.w;
                material.extension.params.ambient_color = Vec4::new(r, g, b, legacy);
            }
            MaterialColorField::Specular => {
                let power = material.extension.params.specular_color.w;
                material.extension.params.specular_color = Vec4::new(r, g, b, power);
            }
        }
    }
}

/// Remaps authored colour channels onto one instance's cloned material handles.
pub fn instance_color_channels(
    colors: &[MapColorAnimation],
    mapping: &std::collections::HashMap<Handle<MapMaterial>, Handle<MapMaterial>>,
) -> Vec<MapColorAnimation> {
    colors
        .iter()
        .filter_map(|color| {
            let material = mapping.get(&color.material)?;
            Some(MapColorAnimation {
                material: material.clone(),
                field: color.field,
                track: color.track.clone(),
            })
        })
        .collect()
}

/// `NiAlphaController` drives a material's alpha over time.
pub struct MapAlphaAnimation {
    pub material: Handle<MapMaterial>,
    pub track: FloatTrack,
}

/// One `NiVisController` bound to a node.
#[derive(Clone)]
pub struct VisTrack {
    pub node: usize,
    pub keys: Vec<fiesta_nif::BoolKey>,
    pub start_time: f32,
    pub stop_time: f32,
    pub frequency: f32,
    pub phase: f32,
    pub cycle_flags: u16,
    /// `NiBoolTimelineInterpolator` authored this track. The payload is the
    /// same step keys; the flag records the sequence-reset hook.
    pub timeline: bool,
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
    /// `NiControllerManager` sequence sets. A managed NIF plays one selected
    /// clip per manager instead of every loose controller.
    pub managers: Vec<SequenceManager>,
    /// Playback used by `worlds`/`visible` when the caller has no selection:
    /// one clip per manager, chosen by the authored idle name.
    pub default_playback: Vec<SequencePlayback>,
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
    /// Compressed B-spline channels, used instead of the key arrays.
    pub bspline: Option<crate::bspline::Transform>,
    /// `NiPathInterpolator` translation/follow frame, used instead of the
    /// translation key array.
    pub path: Option<crate::path::Path>,
    pub translations: Vec<fiesta_nif::Vec3Key>,
    pub translation_interpolation: u32,
    pub rotations: Vec<fiesta_nif::QuatKey>,
    pub rotation_interpolation: u32,
    pub euler_rotations: Vec<Vec<fiesta_nif::FloatKey>>,
    pub euler_interpolations: [u32; 3],
    pub scales: Vec<fiesta_nif::FloatKey>,
    pub scale_interpolation: u32,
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
    /// Raw `NiLookAtInterpolator.flags`: bit 0 flip, bits 1-2 axis (X/Y/Z).
    pub flags: u16,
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

/// One authored sequence inside a `NiControllerManager`.
#[derive(Clone)]
pub struct SequenceClip {
    pub name: String,
    pub weight: f32,
    /// `NiControllerSequence.cycle_type`: 0 loop, 1 reverse, 2 clamp.
    pub cycle_type: u32,
    pub frequency: f32,
    pub start_time: f32,
    pub stop_time: f32,
    /// Transform tracks resolved to node block indices.
    pub tracks: Vec<NodeTrack>,
    /// Visibility tracks owned by this sequence.
    pub visibility: Vec<VisTrack>,
    /// Authored `NiTextKeyExtraData` entries, in sequence time.
    pub text_keys: Vec<TextKey>,
    /// Resolved `accum_root_name`, when it names a node in this NIF.
    pub accum_root: Option<usize>,
}

impl SequenceClip {
    pub fn duration(&self) -> f32 {
        (self.stop_time - self.start_time).max(0.0)
    }

    pub fn track(&self, node: usize) -> Option<&NodeTrack> {
        self.tracks.iter().find(|track| track.node == node)
    }

    /// Text keys in `[from, to)`, in authored sequence time. Loop sequences
    /// repeat their keys on every authored period; clamp sequences fire once.
    pub fn text_events_between(&self, from: f32, to: f32) -> Vec<TextKey> {
        if self.text_keys.is_empty() || to <= from {
            return Vec::new();
        }
        let span = self.stop_time - self.start_time;
        if span <= 1e-6 {
            return self
                .text_keys
                .iter()
                .filter(|key| key.time >= from && key.time < to)
                .cloned()
                .collect();
        }

        let mut events = Vec::new();
        match self.cycle_type {
            0 => {
                let first_cycle = ((from - self.start_time) / span).floor() as i32;
                let last_cycle = ((to - self.start_time) / span).ceil() as i32;
                for cycle in first_cycle..=last_cycle {
                    let cycle_start = self.start_time + cycle as f32 * span;
                    for key in &self.text_keys {
                        let time = cycle_start + (key.time - self.start_time);
                        if time >= from && time < to {
                            events.push(TextKey {
                                time,
                                value: key.value.clone(),
                            });
                        }
                    }
                }
            }
            1 => {
                let period = 2.0 * span;
                let first_cycle = ((from - self.start_time) / period).floor() as i32;
                let last_cycle = ((to - self.start_time) / period).ceil() as i32;
                for cycle in first_cycle..=last_cycle {
                    let cycle_start = self.start_time + cycle as f32 * period;
                    for key in &self.text_keys {
                        let local = key.time - self.start_time;
                        for time in [
                            cycle_start + local,
                            cycle_start + span + (span - local),
                        ] {
                            if time >= from && time < to {
                                events.push(TextKey {
                                    time,
                                    value: key.value.clone(),
                                });
                            }
                        }
                    }
                }
            }
            _ => {
                let from = from.max(self.start_time);
                let to = to.min(self.stop_time);
                for key in &self.text_keys {
                    if key.time >= from && key.time < to {
                        events.push(key.clone());
                    }
                }
            }
        }
        events.sort_by(|a, b| a.time.total_cmp(&b.time));
        events.dedup_by(|a, b| (a.time - b.time).abs() < 1e-6 && a.value == b.value);
        events
    }
}

/// All authored clips owned by one `NiControllerManager`.
#[derive(Clone)]
pub struct SequenceManager {
    pub target: usize,
    pub cumulative: bool,
    pub clips: Vec<SequenceClip>,
    /// Clip used when the caller supplies no playback. Prefers an authored
    /// stand/idle clip, otherwise the first clip with transform tracks.
    pub default_clip: Option<usize>,
}

/// Explicit caller-side fade between two clips of one manager. NIF sequences
/// carry no transition table; the authored `weight` is still applied.
#[derive(Clone, Copy, Debug)]
pub struct SequenceFade {
    pub clip: usize,
    pub started_at: f32,
    pub duration: f32,
}

/// One active clip per manager. `started_at` is scene time; negative elapsed
/// values clamp to the first frame.
#[derive(Clone, Copy, Debug)]
pub struct SequencePlayback {
    pub manager: usize,
    pub clip: usize,
    pub started_at: f32,
    pub weight: f32,
    pub fade: Option<SequenceFade>,
}

impl SequencePlayback {
    pub fn new(manager: usize, clip: usize, started_at: f32) -> Self {
        Self {
            manager,
            clip,
            started_at,
            weight: 1.0,
            fade: None,
        }
    }

    pub fn with_weight(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }

    pub fn with_fade(mut self, clip: usize, duration: f32) -> Self {
        self.fade = Some(SequenceFade {
            clip,
            started_at: self.started_at,
            duration,
        });
        self
    }
}

/// One fired text key, in scene time.
#[derive(Clone, Debug, PartialEq)]
pub struct SequenceTextEvent {
    pub manager: usize,
    pub clip: String,
    pub time: f32,
    pub value: String,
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
        if let Some(bspline) = &self.bspline {
            let (translation, rotation, scale) = bspline.sample(
                self.start_time,
                self.stop_time,
                t,
                self.base_translation,
                self.base_rotation,
                self.base_scale,
            );
            return Mat4::from_scale_rotation_translation(
                Vec3::splat(crate::skin::sane_scale(scale)),
                rotation,
                translation,
            );
        }
        if let Some(path) = &self.path {
            let (translation, rotation) = path.sample(t, self.base_rotation);
            return Mat4::from_scale_rotation_translation(
                Vec3::splat(crate::skin::sane_scale(self.base_scale)),
                rotation,
                translation,
            );
        }
        let translation = if self.translations.is_empty() {
            self.base_translation
        } else {
            sample_vec3_keys(&self.translations, self.translation_interpolation, t)
        };
        let rotation = if !self.rotations.is_empty() {
            sample_quat_keys(&self.rotations, self.rotation_interpolation, t)
        } else if self.euler_rotations.len() >= 3 {
            let x = sample_float_keys(
                &self.euler_rotations[0],
                self.euler_interpolations[0],
                t,
            );
            let y = sample_float_keys(
                &self.euler_rotations[1],
                self.euler_interpolations[1],
                t,
            );
            let z = sample_float_keys(
                &self.euler_rotations[2],
                self.euler_interpolations[2],
                t,
            );
            // NIF `XYZ_ROTATE` keys are applied in authored X, then Y, then Z
            // order, i.e. Rz * Ry * Rx. Bevy's `EulerRot::XYZ` is the reverse
            // composition, so pass ZYX with the angles in reverse order.
            Quat::from_euler(EulerRot::ZYX, z, y, x)
        } else {
            self.base_rotation
        };
        let scale = if self.scales.is_empty() {
            self.base_scale
        } else {
            sample_float_keys(&self.scales, self.scale_interpolation, t)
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
        self.worlds_with(time, &self.default_playback)
    }

    /// Worlds for explicit per-manager clip selections. Only the first
    /// playback for a manager is used, so a manager never plays two clips.
    pub fn worlds_with(&self, time: f32, playbacks: &[SequencePlayback]) -> Vec<Mat4> {
        let mut locals = self.locals.clone();
        for track in &self.tracks {
            if track.node < locals.len() {
                locals[track.node] = track.sample(time);
            }
        }
        self.apply_sequences(time, playbacks, &mut locals);

        let mut worlds = self.compute_worlds(&locals);
        if !self.look_ats.is_empty() {
            for look_at in &self.look_ats {
                self.apply_look_at(look_at, time, &mut locals, &worlds);
            }
            worlds = self.compute_worlds(&locals);
        }
        worlds
    }

    fn apply_sequences(
        &self,
        time: f32,
        playbacks: &[SequencePlayback],
        locals: &mut [Mat4],
    ) {
        let mut selected = vec![false; self.managers.len()];
        for playback in playbacks {
            if playback.manager >= self.managers.len() || selected[playback.manager] {
                continue;
            }
            selected[playback.manager] = true;
            let manager = &self.managers[playback.manager];
            let Some(clip) = manager.clips.get(playback.clip) else {
                continue;
            };
            let weight = (clip.weight * playback.weight).clamp(0.0, 1.0);
            if weight <= 0.0 {
                continue;
            }
            let frequency = clip.frequency.max(1e-6);
            let clip_time = clip.start_time + (time - playback.started_at).max(0.0) * frequency;
            let fade = playback.fade.and_then(|fade| {
                let alpha = ((time - fade.started_at) / fade.duration.max(1e-6)).clamp(0.0, 1.0);
                (alpha < 1.0).then_some((fade, alpha))
            });

            for track in &clip.tracks {
                if track.node >= locals.len() {
                    continue;
                }
                let target = track.sample(clip_time);
                let target = if let Some((fade, alpha)) = fade {
                    match manager
                        .clips
                        .get(fade.clip)
                        .and_then(|previous| previous.track(track.node).map(|track| (previous, track)))
                    {
                        Some((previous, previous_track)) => {
                            let previous_time = previous.start_time
                                + (time - fade.started_at).max(0.0)
                                    * previous.frequency.max(1e-6);
                            blend_matrix(previous_track.sample(previous_time), target, alpha)
                        }
                        None => target,
                    }
                } else {
                    target
                };
                locals[track.node] = blend_matrix(locals[track.node], target, weight);
            }
        }
    }

    /// Effective per-node visibility at `time`: authored APP_CULLED state,
    /// `NiVisController` keys, selected sequence visibility, and ancestor
    /// propagation.
    pub fn visible(&self, time: f32) -> Vec<bool> {
        self.visible_with(time, &self.default_playback)
    }

    pub fn visible_with(&self, time: f32, playbacks: &[SequencePlayback]) -> Vec<bool> {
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

        let mut selected = vec![false; self.managers.len()];
        for playback in playbacks {
            if playback.manager >= self.managers.len() || selected[playback.manager] {
                continue;
            }
            selected[playback.manager] = true;
            let Some(clip) = self.managers[playback.manager].clips.get(playback.clip) else {
                continue;
            };
            if clip.weight * playback.weight < 0.5 {
                continue;
            }
            let clip_time = clip.start_time
                + (time - playback.started_at).max(0.0) * clip.frequency.max(1e-6);
            for track in &clip.visibility {
                if track.node < visible.len() {
                    visible[track.node] = track.sample(clip_time);
                }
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

    /// Text keys crossed by one playback in `[from, to)`, in scene time.
    /// NIF sequences have no gameplay consumer yet; this is the typed event
    /// stream a caller (AI, audio or VFX) can consume.
    pub fn text_events(        &self,
        playback: &SequencePlayback,
        from: f32,
        to: f32,
    ) -> Vec<SequenceTextEvent> {
        let Some(manager) = self.managers.get(playback.manager) else {
            return Vec::new();
        };
        let Some(clip) = manager.clips.get(playback.clip) else {
            return Vec::new();
        };
        let frequency = clip.frequency.max(1e-6);
        let local_from = (from - playback.started_at).max(0.0) * frequency;
        let local_to = (to - playback.started_at).max(0.0) * frequency;
        if local_to <= local_from {
            return Vec::new();
        }
        clip.text_events_between(
            clip.start_time + local_from,
            clip.start_time + local_to,
        )
        .into_iter()
        .map(|key| SequenceTextEvent {
            manager: playback.manager,
            clip: clip.name.clone(),
            time: playback.started_at + (key.time - clip.start_time) / frequency,
            value: key.value,
        })
        .collect()
    }

    /// One line per selected manager playback: clip, effective weight,
    /// cumulative flag, accumulation root, fade and the text events in
    /// `[from, to)`. This is the deterministic manager/palette/text trace.
    pub fn manager_trace(
        &self,
        playbacks: &[SequencePlayback],
        from: f32,
        to: f32,
    ) -> Vec<String> {
        let mut out = Vec::new();
        for (index, manager) in self.managers.iter().enumerate() {
            let Some(playback) = playbacks.iter().find(|playback| playback.manager == index) else {
                continue;
            };
            let Some(clip) = manager.clips.get(playback.clip) else {
                continue;
            };
            let weight = (clip.weight * playback.weight).clamp(0.0, 1.0);
            let events: Vec<String> = self
                .text_events(playback, from, to)
                .into_iter()
                .map(|event| event.value)
                .collect();
            out.push(format!(
                "manager {index} clip='{}' weight={weight:.3} cumulative={} accum_root={:?} fade={:?} events={events:?}",
                clip.name, manager.cumulative, clip.accum_root, playback.fade
            ));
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
        let mut at = target_world - node_world;

        let scale = if look_at.scales.is_empty() {
            look_at.base_scale
        } else {
            crate::skin::eval_float_keys(&look_at.scales, t)
        };

        // Gamebryo `NiLookAtInterpolator::Update`. The authored axis selects
        // which local column points at the target; flip reverses the look
        // direction before the frame is built.
        let rotation = if at.length_squared() >= 0.001 {
            at = at.normalize();
            let (mut up, dot) = if at.z.abs() > 0.999 && at.z.abs() < 1.001 {
                (Vec3::Y, at.y)
            } else {
                (Vec3::Z, at.z)
            };
            up = (up - at * dot).normalize_or_zero();
            if look_at.flags & 0x0001 == 0 {
                at = -at;
            }
            let right = up.cross(at);
            let world = match (look_at.flags >> 1) & 0x3 {
                0 => Mat3::from_cols(at, up, -right),
                1 => Mat3::from_cols(right, at, -up),
                _ => Mat3::from_cols(right, up, at),
            };
            let parent_rotation = parent_world.to_scale_rotation_translation().1;
            let mut local = parent_rotation.inverse() * Quat::from_mat3(&world);
            if !look_at.roll.is_empty() || look_at.roll_base.abs() > 1.0e-6 {
                let roll = if look_at.roll.is_empty() {
                    look_at.roll_base
                } else {
                    crate::skin::eval_float_keys(&look_at.roll, t)
                };
                local *= Quat::from_rotation_z(-roll);
            }
            local
        } else {
            Quat::IDENTITY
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

/// Decomposed local-matrix blend used by sequence weight and fades.
fn blend_matrix(from: Mat4, to: Mat4, t: f32) -> Mat4 {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return from;
    }
    if t >= 1.0 {
        return to;
    }
    let (from_scale, from_rotation, from_translation) = from.to_scale_rotation_translation();
    let (to_scale, to_rotation, to_translation) = to.to_scale_rotation_translation();
    Mat4::from_scale_rotation_translation(
        from_scale.lerp(to_scale, t),
        from_rotation.slerp(to_rotation, t),
        from_translation.lerp(to_translation, t),
    )
}

#[derive(Clone, Debug, Default)]
pub struct FloatTrack {
    pub keys: Vec<fiesta_nif::FloatKey>,
    /// Raw `NiKeyType`: 1 linear, 2 Bezier, 3 TBC, 5 step/constant.
    pub interpolation: u32,
    pub bspline: Option<crate::bspline::Float>,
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
        if let Some(Block::BSplineCompFloatInterpolator(interpolator)) =
            block_ref(nif, interpolator)
        {
            return Some(Self {
                keys: Vec::new(),
                interpolation: 1,
                bspline: Some(crate::bspline::Float::from_blocks(nif, interpolator)?),
                start_time: base.start_time,
                stop_time: base.stop_time,
                frequency: base.frequency,
                phase: base.phase,
                cycle_flags: base.flags,
            });
        }
        let (mut keys, mut interpolation, value) = match block_ref(nif, interpolator)? {
            Block::FloatInterpolator(interpolator) => {
                let (keys, interpolation) = match block_ref(nif, interpolator.data) {
                    Some(Block::FloatData(data)) => (data.keys.clone(), data.interpolation),
                    _ => (Vec::new(), 1),
                };
                (keys, interpolation, interpolator.value)
            }
            _ => return None,
        };
        if keys.is_empty() {
            keys.push(fiesta_nif::FloatKey {
                time: 0.0,
                value,
                ..Default::default()
            });
            interpolation = 1;
        }
        Some(Self {
            keys,
            interpolation,
            bspline: None,
            start_time: base.start_time,
            stop_time: base.stop_time,
            frequency: base.frequency,
            phase: base.phase,
            cycle_flags: base.flags,
        })
    }

    pub fn eval(&self, time: f32) -> f32 {
        if let Some(bspline) = &self.bspline {
            let t = cycle_controller_time(
                time,
                self.start_time,
                self.stop_time,
                self.frequency,
                self.phase,
                self.cycle_flags,
            );
            return bspline.sample(t);
        }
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
        if t <= self.keys[0].time {
            return self.keys[0].value;
        }
        for pair in self.keys.windows(2) {
            let (key0, key1) = (&pair[0], &pair[1]);
            if t <= key1.time {
                let span = key1.time - key0.time;
                if span.abs() < 1e-6 {
                    return key1.value;
                }
                let u = ((t - key0.time) / span).clamp(0.0, 1.0);
                return match self.interpolation {
                    2 => bezier_value(
                        key0.value,
                        key0.backward.unwrap_or(0.0),
                        key1.value,
                        key1.forward.unwrap_or(0.0),
                        u,
                    ),
                    3 => tcb_value(&self.keys, key0, key1, u),
                    5 => {
                        if u >= 1.0 {
                            key1.value
                        } else {
                            key0.value
                        }
                    }
                    _ => key0.value + (key1.value - key0.value) * u,
                };
            }
        }
        self.keys.last().map(|key| key.value).unwrap_or(0.0)
    }
}

/// Gamebryo `NiInterpScalar::Bezier`: `forward` is the in-tangent and
/// `backward` the out-tangent (`NiBezFloatKey::LoadBinary` order).
fn bezier_value(p: f32, dp: f32, q: f32, dq: f32, time: f32) -> f32 {
    let a = 3.0 * (q - p) - (dq + 2.0 * dp);
    let b = dp + dq - 2.0 * (q - p);
    p + (dp + (a + b * time) * time) * time
}

/// Gamebryo `NiTCBFloatKey::CalculateDVals` + `NiInterpScalar::TCB`.
fn tcb_value(
    keys: &[fiesta_nif::FloatKey],
    key0: &fiesta_nif::FloatKey,
    key1: &fiesta_nif::FloatKey,
    time: f32,
) -> f32 {
    let (_, dp) = tcb_tangents(keys, key0);
    let (dq, _) = tcb_tangents(keys, key1);
    let a = 3.0 * (key1.value - key0.value) - (dq + 2.0 * dp);
    let b = dp + dq - 2.0 * (key1.value - key0.value);
    key0.value + (dp + (a + b * time) * time) * time
}

/// Returns `(in_tangent, out_tangent)` for one TCB key. Endpoint neighbors are
/// extrapolated exactly as `NiTCBFloatKey::FillDerivedVals` does.
fn tcb_tangents(keys: &[fiesta_nif::FloatKey], key: &fiesta_nif::FloatKey) -> (f32, f32) {
    let Some(index) = keys
        .iter()
        .position(|candidate| std::ptr::eq(candidate, key))
    else {
        return (0.0, 0.0);
    };
    let (tension, continuity, bias) = key.tbc.unwrap_or((0.0, 0.0, 0.0));
    let (prev_value, prev_len, next_value, next_len) = if index == 0 {
        let next = &keys[1.min(keys.len() - 1)];
        (
            2.0 * key.value - next.value,
            1.0,
            next.value,
            (next.time - key.time).max(1e-6),
        )
    } else if index + 1 == keys.len() {
        let prev = &keys[index - 1];
        (
            prev.value,
            (key.time - prev.time).max(1e-6),
            2.0 * key.value - prev.value,
            1.0,
        )
    } else {
        let prev = &keys[index - 1];
        let next = &keys[index + 1];
        (
            prev.value,
            (key.time - prev.time).max(1e-6),
            next.value,
            (next.time - key.time).max(1e-6),
        )
    };
    let diff1 = key.value - prev_value;
    let diff2 = next_value - key.value;
    let opc = 1.0 + continuity;
    let omc = 1.0 - continuity;
    let opb = 1.0 + bias;
    let omb = 1.0 - bias;
    let homt = 0.5 * (1.0 - tension);
    let homtopc = homt * opc;
    let homtomc = homt * omc;
    let mut ds = (homtomc * opb) * diff1 + (homtopc * omb) * diff2;
    let mut dd = (homtopc * opb) * diff1 + (homtomc * omb) * diff2;
    let inv = 2.0 / (prev_len + next_len);
    ds *= prev_len * inv;
    dd *= next_len * inv;
    (ds, dd)
}

/// One `NiColorData` RGBA track (particle colour and similar).
#[derive(Clone, Debug, Default)]
pub struct ColorTrack {
    pub keys: Vec<fiesta_nif::ColorKey>,
    /// Raw `NiKeyType`: 1 linear, 2 Bezier, 3 TBC, 5 step/constant.
    pub interpolation: u32,
}

impl ColorTrack {
    pub fn from_color_data(data: &fiesta_nif::ColorData) -> Option<Self> {
        if data.keys.is_empty() {
            return None;
        }
        Some(Self {
            keys: data.keys.clone(),
            interpolation: data.interpolation,
        })
    }

    /// Samples at an absolute time. Particle age maps directly to key time;
    /// outside the key range the first/last key is held.
    pub fn eval(&self, time: f32) -> [f32; 4] {
        if self.keys.is_empty() {
            return [1.0; 4];
        }
        if time <= self.keys[0].time {
            return color4(self.keys[0].value);
        }
        for index in 0..self.keys.len().saturating_sub(1) {
            let key0 = &self.keys[index];
            let key1 = &self.keys[index + 1];
            if time <= key1.time {
                let span = key1.time - key0.time;
                if span.abs() < 1e-6 {
                    return color4(key1.value);
                }
                let u = ((time - key0.time) / span).clamp(0.0, 1.0);
                return sample_color_segment(&self.keys, self.interpolation, index, u);
            }
        }
        self.keys
            .last()
            .map(|key| color4(key.value))
            .unwrap_or([1.0; 4])
    }
}

fn color4(value: fiesta_nif::Color4) -> [f32; 4] {
    [value.r, value.g, value.b, value.a]
}

fn color4_lerp(a: [f32; 4], b: [f32; 4], u: f32) -> [f32; 4] {
    let mut out = [0.0; 4];
    for channel in 0..4 {
        out[channel] = a[channel] + (b[channel] - a[channel]) * u;
    }
    out
}

fn sample_color_segment(
    keys: &[fiesta_nif::ColorKey],
    interpolation: u32,
    index: usize,
    u: f32,
) -> [f32; 4] {
    let key0 = &keys[index];
    let key1 = &keys[index + 1];
    let p = color4(key0.value);
    let q = color4(key1.value);
    match interpolation {
        2 => {
            let dp = key0.backward.map(color4).unwrap_or([0.0; 4]);
            let dq = key1.forward.map(color4).unwrap_or([0.0; 4]);
            let mut out = [0.0; 4];
            for channel in 0..4 {
                out[channel] = bezier_value(p[channel], dp[channel], q[channel], dq[channel], u);
            }
            out
        }
        3 => {
            let (_, dp) = tcb_tangents_color(keys, index);
            let (dq, _) = tcb_tangents_color(keys, index + 1);
            let mut out = [0.0; 4];
            for channel in 0..4 {
                let a = 3.0 * (q[channel] - p[channel]) - (dq[channel] + 2.0 * dp[channel]);
                let b = dp[channel] + dq[channel] - 2.0 * (q[channel] - p[channel]);
                out[channel] = p[channel] + (dp[channel] + (a + b * u) * u) * u;
            }
            out
        }
        5 => {
            if u >= 1.0 {
                q
            } else {
                p
            }
        }
        _ => color4_lerp(p, q, u),
    }
}

/// `(in_tangent, out_tangent)` per RGBA channel for one TBC colour key.
fn tcb_tangents_color(keys: &[fiesta_nif::ColorKey], index: usize) -> ([f32; 4], [f32; 4]) {
    let key = &keys[index];
    let (tension, continuity, bias) = key.tbc.unwrap_or((0.0, 0.0, 0.0));
    let (prev, prev_len, next, next_len) = if index == 0 {
        let next = &keys[1.min(keys.len() - 1)];
        let value = color4(key.value);
        let next_value = color4(next.value);
        let mut extrapolated = [0.0; 4];
        for channel in 0..4 {
            extrapolated[channel] = 2.0 * value[channel] - next_value[channel];
        }
        (extrapolated, 1.0, next_value, (next.time - key.time).max(1e-6))
    } else if index + 1 == keys.len() {
        let prev = &keys[index - 1];
        let value = color4(key.value);
        let prev_value = color4(prev.value);
        let mut extrapolated = [0.0; 4];
        for channel in 0..4 {
            extrapolated[channel] = 2.0 * value[channel] - prev_value[channel];
        }
        (
            prev_value,
            (key.time - prev.time).max(1e-6),
            extrapolated,
            1.0,
        )
    } else {
        let prev = &keys[index - 1];
        let next = &keys[index + 1];
        (
            color4(prev.value),
            (key.time - prev.time).max(1e-6),
            color4(next.value),
            (next.time - key.time).max(1e-6),
        )
    };
    let value = color4(key.value);
    let mut in_tangent = [0.0; 4];
    let mut out_tangent = [0.0; 4];
    for channel in 0..4 {
        let diff1 = value[channel] - prev[channel];
        let diff2 = next[channel] - value[channel];
        let opc = 1.0 + continuity;
        let omc = 1.0 - continuity;
        let opb = 1.0 + bias;
        let omb = 1.0 - bias;
        let homt = 0.5 * (1.0 - tension);
        let homtopc = homt * opc;
        let homtomc = homt * omc;
        let mut ds = (homtomc * opb) * diff1 + (homtopc * omb) * diff2;
        let mut dd = (homtopc * opb) * diff1 + (homtomc * omb) * diff2;
        let inv = 2.0 / (prev_len + next_len);
        ds *= prev_len * inv;
        dd *= next_len * inv;
        in_tangent[channel] = ds;
        out_tangent[channel] = dd;
    }
    (in_tangent, out_tangent)
}

/// One `NiPoint3Interpolator` track (material colour and similar).
#[derive(Clone, Debug, Default)]
pub struct Point3Track {
    pub keys: Vec<fiesta_nif::Vec3Key>,
    pub interpolation: u32,
    pub bspline: Option<crate::bspline::Point3>,
    pub start_time: f32,
    pub stop_time: f32,
    pub frequency: f32,
    pub phase: f32,
    pub cycle_flags: u16,
}

impl Point3Track {
    pub fn from_interpolator(
        nif: &Nif,
        interpolator: BlockRef,
        base: &TimeController,
    ) -> Option<Self> {
        if let Some(Block::BSplineCompPoint3Interpolator(interpolator)) =
            block_ref(nif, interpolator)
        {
            return Some(Self {
                keys: Vec::new(),
                interpolation: 1,
                bspline: Some(crate::bspline::Point3::from_blocks(nif, interpolator)?),
                start_time: base.start_time,
                stop_time: base.stop_time,
                frequency: base.frequency,
                phase: base.phase,
                cycle_flags: base.flags,
            });
        }
        Self::from_blocks(&nif.blocks, interpolator, base)
    }

    fn from_blocks(
        blocks: &[Block],
        interpolator: BlockRef,
        base: &TimeController,
    ) -> Option<Self> {
        if interpolator < 0 {
            return None;
        }
        let (mut keys, mut interpolation, value) = match blocks.get(interpolator as usize)? {
            Block::Point3Interpolator(interpolator) => {
                let (keys, interpolation) = if interpolator.data < 0 {
                    (Vec::new(), 1)
                } else {
                    match blocks.get(interpolator.data as usize) {
                        Some(Block::PosData(data)) => (data.keys.clone(), data.interpolation),
                        // A present non-PosData block is not a silent
                        // constant: reject it so the caller records a gap.
                        Some(_) => return None,
                        None => (Vec::new(), 1),
                    }
                };
                (
                    keys,
                    interpolation,
                    Vec3::new(
                        interpolator.value.x,
                        interpolator.value.y,
                        interpolator.value.z,
                    ),
                )
            }
            _ => return None,
        };
        if keys.is_empty() {
            keys.push(fiesta_nif::Vec3Key {
                time: 0.0,
                value: fiesta_nif::Vec3 {
                    x: value.x,
                    y: value.y,
                    z: value.z,
                },
                ..Default::default()
            });
            interpolation = 1;
        }
        Some(Self {
            keys,
            interpolation,
            bspline: None,
            start_time: base.start_time,
            stop_time: base.stop_time,
            frequency: base.frequency,
            phase: base.phase,
            cycle_flags: base.flags,
        })
    }

    pub fn eval(&self, time: f32) -> Vec3 {
        if let Some(bspline) = &self.bspline {
            let t = cycle_controller_time(
                time,
                self.start_time,
                self.stop_time,
                self.frequency,
                self.phase,
                self.cycle_flags,
            );
            return bspline.sample(t);
        }
        if self.keys.is_empty() {
            return Vec3::ZERO;
        }
        let t = cycle_controller_time(
            time,
            self.start_time,
            self.stop_time,
            self.frequency,
            self.phase,
            self.cycle_flags,
        );
        if t <= self.keys[0].time {
            return vec3(self.keys[0].value);
        }
        for index in 0..self.keys.len().saturating_sub(1) {
            let key0 = &self.keys[index];
            let key1 = &self.keys[index + 1];
            if t <= key1.time {
                let span = key1.time - key0.time;
                if span.abs() < 1e-6 {
                    return vec3(key1.value);
                }
                let u = ((t - key0.time) / span).clamp(0.0, 1.0);
                return sample_vec3_segment(&self.keys, self.interpolation, index, u);
            }
        }
        self.keys.last().map(|key| vec3(key.value)).unwrap_or(Vec3::ZERO)
    }
}

fn vec3(value: fiesta_nif::Vec3) -> Vec3 {
    Vec3::new(value.x, value.y, value.z)
}

pub(crate) fn sample_vec3_segment(
    keys: &[fiesta_nif::Vec3Key],
    interpolation: u32,
    index: usize,
    u: f32,
) -> Vec3 {
    let key0 = &keys[index];
    let key1 = &keys[index + 1];
    match interpolation {
        2 => {
            let dp = key0.backward.map(vec3).unwrap_or(Vec3::ZERO);
            let dq = key1.forward.map(vec3).unwrap_or(Vec3::ZERO);
            Vec3::new(
                bezier_value(key0.value.x, dp.x, key1.value.x, dq.x, u),
                bezier_value(key0.value.y, dp.y, key1.value.y, dq.y, u),
                bezier_value(key0.value.z, dp.z, key1.value.z, dq.z, u),
            )
        }
        3 => {
            let (_, dp) = tcb_tangents_vec3(keys, index);
            let (dq, _) = tcb_tangents_vec3(keys, index + 1);
            Vec3::new(
                bezier_value(key0.value.x, dp.x, key1.value.x, dq.x, u),
                bezier_value(key0.value.y, dp.y, key1.value.y, dq.y, u),
                bezier_value(key0.value.z, dp.z, key1.value.z, dq.z, u),
            )
        }
        5 => {
            if u >= 1.0 {
                vec3(key1.value)
            } else {
                vec3(key0.value)
            }
        }
        _ => vec3(key0.value).lerp(vec3(key1.value), u),
    }
}

/// First and second derivatives of a `NiPosKey` segment with respect to the
/// normalised segment parameter. Path interpolation is the only caller.
pub(crate) fn sample_vec3_segment_derivatives(
    keys: &[fiesta_nif::Vec3Key],
    interpolation: u32,
    index: usize,
    u: f32,
) -> (Vec3, Vec3) {
    let key0 = &keys[index];
    let key1 = &keys[index + 1];
    let (dp, dq) = match interpolation {
        2 => (
            key0.backward.map(vec3).unwrap_or(Vec3::ZERO),
            key1.forward.map(vec3).unwrap_or(Vec3::ZERO),
        ),
        3 => {
            let (_, dp) = tcb_tangents_vec3(keys, index);
            let (dq, _) = tcb_tangents_vec3(keys, index + 1);
            (dp, dq)
        }
        5 => return (Vec3::ZERO, Vec3::ZERO),
        _ => return (vec3(key1.value) - vec3(key0.value), Vec3::ZERO),
    };
    let d = |p: f32, dp: f32, q: f32, dq: f32| {
        let a = 3.0 * (q - p) - (dq + 2.0 * dp);
        let b = dp + dq - 2.0 * (q - p);
        (dp + (2.0 * a + 3.0 * b * u) * u, 2.0 * a + 6.0 * b * u)
    };
    let (x1, x2) = d(key0.value.x, dp.x, key1.value.x, dq.x);
    let (y1, y2) = d(key0.value.y, dp.y, key1.value.y, dq.y);
    let (z1, z2) = d(key0.value.z, dp.z, key1.value.z, dq.z);
    (Vec3::new(x1, y1, z1), Vec3::new(x2, y2, z2))
}

fn tcb_tangents_vec3(
    keys: &[fiesta_nif::Vec3Key],
    index: usize,
) -> (Vec3, Vec3) {
    if keys.is_empty() {
        return (Vec3::ZERO, Vec3::ZERO);
    }
    let key = &keys[index];
    let (tension, continuity, bias) = key.tbc.unwrap_or((0.0, 0.0, 0.0));
    let (prev_value, prev_len, next_value, next_len) = if index == 0 {
        let next = &keys[1.min(keys.len() - 1)];
        (
            vec3(key.value) * 2.0 - vec3(next.value),
            1.0,
            vec3(next.value),
            (next.time - key.time).max(1e-6),
        )
    } else if index + 1 == keys.len() {
        let prev = &keys[index - 1];
        (
            vec3(prev.value),
            (key.time - prev.time).max(1e-6),
            vec3(key.value) * 2.0 - vec3(prev.value),
            1.0,
        )
    } else {
        let prev = &keys[index - 1];
        let next = &keys[index + 1];
        (
            vec3(prev.value),
            (key.time - prev.time).max(1e-6),
            vec3(next.value),
            (next.time - key.time).max(1e-6),
        )
    };
    let value = vec3(key.value);
    let diff1 = value - prev_value;
    let diff2 = next_value - value;
    let opc = 1.0 + continuity;
    let omc = 1.0 - continuity;
    let opb = 1.0 + bias;
    let omb = 1.0 - bias;
    let homt = 0.5 * (1.0 - tension);
    let mut ds = diff1 * (homt * omc * opb) + diff2 * (homt * opc * omb);
    let mut dd = diff1 * (homt * opc * opb) + diff2 * (homt * omc * omb);
    let inv = 2.0 / (prev_len + next_len);
    ds *= prev_len * inv;
    dd *= next_len * inv;
    (ds, dd)
}

pub(crate) fn sample_float_keys(
    keys: &[fiesta_nif::FloatKey],
    interpolation: u32,
    time: f32,
) -> f32 {
    if keys.is_empty() {
        return 0.0;
    }
    if time <= keys[0].time {
        return keys[0].value;
    }
    for index in 0..keys.len().saturating_sub(1) {
        let key0 = &keys[index];
        let key1 = &keys[index + 1];
        if time <= key1.time {
            let span = key1.time - key0.time;
            if span.abs() < 1e-6 {
                return key1.value;
            }
            let u = ((time - key0.time) / span).clamp(0.0, 1.0);
            return match interpolation {
                2 => bezier_value(
                    key0.value,
                    key0.backward.unwrap_or(0.0),
                    key1.value,
                    key1.forward.unwrap_or(0.0),
                    u,
                ),
                3 => tcb_value(keys, key0, key1, u),
                5 => {
                    if u >= 1.0 {
                        key1.value
                    } else {
                        key0.value
                    }
                }
                _ => key0.value + (key1.value - key0.value) * u,
            };
        }
    }
    keys.last().map(|key| key.value).unwrap_or(0.0)
}

pub(crate) fn sample_vec3_keys(
    keys: &[fiesta_nif::Vec3Key],
    interpolation: u32,
    time: f32,
) -> Vec3 {
    if keys.is_empty() {
        return Vec3::ZERO;
    }
    if time <= keys[0].time {
        return vec3(keys[0].value);
    }
    for index in 0..keys.len().saturating_sub(1) {
        let key1 = &keys[index + 1];
        if time <= key1.time {
            let span = key1.time - keys[index].time;
            if span.abs() < 1e-6 {
                return vec3(key1.value);
            }
            let u = ((time - keys[index].time) / span).clamp(0.0, 1.0);
            return sample_vec3_segment(keys, interpolation, index, u);
        }
    }
    keys.last().map(|key| vec3(key.value)).unwrap_or(Vec3::ZERO)
}

pub(crate) fn sample_quat_keys(
    keys: &[fiesta_nif::QuatKey],
    interpolation: u32,
    time: f32,
) -> Quat {
    if keys.is_empty() {
        return Quat::IDENTITY;
    }
    if time <= keys[0].time {
        return crate::skin::quat_from_wxyz(keys[0].value);
    }
    for index in 0..keys.len().saturating_sub(1) {
        let key1 = &keys[index + 1];
        if time <= key1.time {
            let span = key1.time - keys[index].time;
            if span.abs() < 1e-6 {
                return crate::skin::quat_from_wxyz(key1.value);
            }
            let u = ((time - keys[index].time) / span).clamp(0.0, 1.0);
            return sample_quat_segment(keys, interpolation, index, u);
        }
    }
    keys.last()
        .map(|key| crate::skin::quat_from_wxyz(key.value))
        .unwrap_or(Quat::IDENTITY)
}

fn sample_quat_segment(
    keys: &[fiesta_nif::QuatKey],
    interpolation: u32,
    index: usize,
    u: f32,
) -> Quat {
    let q0 = crate::skin::quat_from_wxyz(keys[index].value);
    let mut q1 = crate::skin::quat_from_wxyz(keys[index + 1].value);
    if q0.dot(q1) < 0.0 {
        q1 = -q1;
    }
    match interpolation {
        // QuatKey never stores forward/backward tangents in the serialized
        // format. Quadratic keys derive Catmull-Rom-style tangents from the
        // neighbour values; TBC keys use their authored tension/bias/continuity.
        2 | 3 => {
            let (_, dp) = tcb_tangents_quat(keys, index);
            let (dq, _) = tcb_tangents_quat(keys, index + 1);
            let p = keys[index].value;
            let q = keys[index + 1].value;
            let mut out = [0.0; 4];
            for channel in 0..4 {
                out[channel] = bezier_value(p[channel], dp[channel], q[channel], dq[channel], u);
            }
            crate::skin::quat_from_wxyz(out)
        }
        5 => {
            if u >= 1.0 {
                q1
            } else {
                q0
            }
        }
        _ => q0.slerp(q1, u).normalize(),
    }
}

fn tcb_tangents_quat(
    keys: &[fiesta_nif::QuatKey],
    index: usize,
) -> ([f32; 4], [f32; 4]) {
    if keys.is_empty() {
        return ([0.0; 4], [0.0; 4]);
    }
    let key = &keys[index];
    let (tension, continuity, bias) = key.tbc.unwrap_or((0.0, 0.0, 0.0));
    let (prev_value, prev_len, next_value, next_len) = if index == 0 {
        let next = &keys[1.min(keys.len() - 1)];
        let mut extrapolated = [0.0; 4];
        for channel in 0..4 {
            extrapolated[channel] = 2.0 * key.value[channel] - next.value[channel];
        }
        (
            extrapolated,
            1.0,
            next.value,
            (next.time - key.time).max(1e-6),
        )
    } else if index + 1 == keys.len() {
        let prev = &keys[index - 1];
        let mut extrapolated = [0.0; 4];
        for channel in 0..4 {
            extrapolated[channel] = 2.0 * key.value[channel] - prev.value[channel];
        }
        (
            prev.value,
            (key.time - prev.time).max(1e-6),
            extrapolated,
            1.0,
        )
    } else {
        let prev = &keys[index - 1];
        let next = &keys[index + 1];
        (
            prev.value,
            (key.time - prev.time).max(1e-6),
            next.value,
            (next.time - key.time).max(1e-6),
        )
    };
    let opc = 1.0 + continuity;
    let omc = 1.0 - continuity;
    let opb = 1.0 + bias;
    let omb = 1.0 - bias;
    let homt = 0.5 * (1.0 - tension);
    let inv = 2.0 / (prev_len + next_len);
    let mut ds = [0.0; 4];
    let mut dd = [0.0; 4];
    for channel in 0..4 {
        let diff1 = key.value[channel] - prev_value[channel];
        let diff2 = next_value[channel] - key.value[channel];
        ds[channel] = (diff1 * (homt * omc * opb) + diff2 * (homt * opc * omb))
            * prev_len
            * inv;
        dd[channel] = (diff1 * (homt * opc * opb) + diff2 * (homt * omc * omb))
            * next_len
            * inv;
    }
    (ds, dd)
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
        assert_eq!(
            cycle_controller_time(12.0, 0.0, 10.0, 1.0, 0.0, 0x0004),
            10.0
        );
    }

    #[test]
    fn shader_map_channels_target_material_slots_ten_to_twelve() {
        let channel = MapUvAnimation {
            material: Handle::default(),
            slot: 1,
            shader_map: true,
            operation: 0,
            track: FloatTrack {
                keys: vec![float_key(0.0, 0.25)],
                interpolation: 1,
                bspline: None,
                start_time: 0.0,
                stop_time: 0.0,
                frequency: 1.0,
                phase: 0.0,
                cycle_flags: 0,
            },
            authored: UvAuthored::default(),
        };
        let state = compose_uv_channels(&[&channel], 0.0);
        assert!(state.has_slots[11], "shader map 1 maps to material slot 11");
        assert!((state.slots[11].translation.x - 0.25).abs() < 1e-6);
        assert_eq!(state.slots[2], Affine2::IDENTITY, "detail slot untouched");
    }

    fn float_key(time: f32, value: f32) -> fiesta_nif::FloatKey {
        fiesta_nif::FloatKey {
            time,
            value,
            ..Default::default()
        }
    }

    fn point3_key(
        time: f32,
        value: (f32, f32, f32),
        forward: (f32, f32, f32),
        backward: (f32, f32, f32),
    ) -> fiesta_nif::Vec3Key {
        fiesta_nif::Vec3Key {
            time,
            value: fiesta_nif::Vec3 {
                x: value.0,
                y: value.1,
                z: value.2,
            },
            forward: Some(fiesta_nif::Vec3 {
                x: forward.0,
                y: forward.1,
                z: forward.2,
            }),
            backward: Some(fiesta_nif::Vec3 {
                x: backward.0,
                y: backward.1,
                z: backward.2,
            }),
            tbc: None,
        }
    }

    fn quat_key(
        time: f32,
        value: [f32; 4],
        tbc: Option<(f32, f32, f32)>,
    ) -> fiesta_nif::QuatKey {
        fiesta_nif::QuatKey { time, value, tbc }
    }

    #[test]
    fn transform_translation_samples_bezier_tbc_and_step() {
        let bezier = vec![
            fiesta_nif::Vec3Key {
                time: 0.0,
                value: fiesta_nif::Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                forward: Some(fiesta_nif::Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                }),
                backward: Some(fiesta_nif::Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                }),
                tbc: None,
            },
            fiesta_nif::Vec3Key {
                time: 1.0,
                value: fiesta_nif::Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 1.0,
                },
                forward: Some(fiesta_nif::Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                }),
                backward: Some(fiesta_nif::Vec3 {
                    x: 0.0,
                    y: 0.0,
                    z: 10.0,
                }),
                tbc: None,
            },
        ];
        let bezier_value = sample_vec3_keys(&bezier, 2, 0.25).z;
        assert!(bezier_value > 1.0, "{bezier_value}");

        let mut tbc = vec![
            point3_key(0.0, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
            point3_key(1.0, (0.0, 0.0, 1.0), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
        ];
        for key in &mut tbc {
            key.tbc = Some((1.0, 0.0, 0.0));
        }
        let tbc_value = sample_vec3_keys(&tbc, 3, 0.25).z;
        assert!((tbc_value - 0.15625).abs() < 1e-5, "{tbc_value}");

        let step = sample_vec3_keys(&bezier, 5, 0.999).z;
        assert!(step.abs() < 1e-6, "{step}");
        assert!((sample_vec3_keys(&bezier, 5, 1.0).z - 1.0).abs() < 1e-6);
    }

    #[test]
    fn transform_scale_samples_bezier() {
        let keys = vec![
            fiesta_nif::FloatKey {
                time: 0.0,
                value: 1.0,
                forward: None,
                backward: Some(4.0),
                tbc: None,
            },
            fiesta_nif::FloatKey {
                time: 1.0,
                value: 3.0,
                forward: Some(0.0),
                backward: None,
                tbc: None,
            },
        ];
        assert!((sample_float_keys(&keys, 1, 0.25) - 1.5).abs() < 1e-6);
        let bezier = sample_float_keys(&keys, 2, 0.25);
        assert!(bezier > 1.5, "{bezier}");
        assert!((sample_float_keys(&keys, 5, 0.999) - 1.0).abs() < 1e-6);
        assert!((sample_float_keys(&keys, 5, 1.0) - 3.0).abs() < 1e-6);
    }

    #[test]
    fn quaternion_tbc_differs_from_slerp_and_step_holds() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let keys = vec![
            quat_key(0.0, [1.0, 0.0, 0.0, 0.0], Some((0.0, 0.0, 0.0))),
            quat_key(1.0, [half, 0.0, 0.0, half], Some((0.0, 0.0, 0.0))),
        ];
        let slerp = sample_quat_keys(&keys, 1, 0.25);
        let bezier = sample_quat_keys(&keys, 2, 0.25);
        let tbc = sample_quat_keys(&keys, 3, 0.25);
        assert!(slerp.dot(bezier) < 0.99999, "{slerp:?} {bezier:?}");
        assert!(slerp.dot(tbc) < 0.99999, "{slerp:?} {tbc:?}");
        let step = sample_quat_keys(&keys, 5, 0.999);
        assert!(step.dot(Quat::IDENTITY) > 0.9999, "{step:?}");
    }

    #[test]
    fn node_track_uses_the_authored_translation_interpolation() {
        let track = NodeTrack {
            node: 0,
            base_translation: Vec3::ZERO,
            base_rotation: Quat::IDENTITY,
            base_scale: 1.0,
            bspline: None,
            path: None,
            translations: vec![
                fiesta_nif::Vec3Key {
                    time: 0.0,
                    value: fiesta_nif::Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    forward: None,
                    backward: Some(fiesta_nif::Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 10.0,
                    }),
                    tbc: None,
                },
                fiesta_nif::Vec3Key {
                    time: 1.0,
                    value: fiesta_nif::Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 1.0,
                    },
                    forward: Some(fiesta_nif::Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: 10.0,
                    }),
                    backward: None,
                    tbc: None,
                },
            ],
            translation_interpolation: 2,
            rotations: Vec::new(),
            rotation_interpolation: 1,
            euler_rotations: Vec::new(),
            euler_interpolations: [1; 3],
            scales: Vec::new(),
            scale_interpolation: 1,
            start_time: 0.0,
            stop_time: 1.0,
            frequency: 1.0,
            phase: 0.0,
            cycle_flags: 0x0004,
        };
        let z = track.sample(0.25).w_axis.z;
        assert!(z > 1.0, "{z}");
    }

    fn color_key(time: f32, value: [f32; 4]) -> fiesta_nif::ColorKey {
        fiesta_nif::ColorKey {
            time,
            value: fiesta_nif::Color4 {
                r: value[0],
                g: value[1],
                b: value[2],
                a: value[3],
            },
            ..Default::default()
        }
    }

    #[test]
    fn color_track_linear_interpolates_rgba() {
        let track = ColorTrack {
            keys: vec![
                color_key(0.0, [0.0, 0.0, 0.0, 1.0]),
                color_key(1.0, [1.0, 0.5, 0.0, 0.0]),
            ],
            interpolation: 1,
        };
        let value = track.eval(0.25);
        assert!((value[0] - 0.25).abs() < 1e-6, "{value:?}");
        assert!((value[1] - 0.125).abs() < 1e-6, "{value:?}");
        assert!((value[2] - 0.0).abs() < 1e-6, "{value:?}");
        assert!((value[3] - 0.75).abs() < 1e-6, "{value:?}");
    }

    #[test]
    fn color_track_bezier_matches_zero_tangent_curve() {
        let track = ColorTrack {
            keys: vec![
                color_key(0.0, [0.0, 0.2, 0.4, 1.0]),
                color_key(1.0, [1.0, 1.0, 1.0, 0.0]),
            ],
            interpolation: 2,
        };
        // Zero tangents: p + (q - p) * (3u^2 - 2u^3); at u=0.25 -> 0.15625.
        let value = track.eval(0.25);
        assert!((value[0] - 0.15625).abs() < 1e-5, "{value:?}");
        assert!((value[1] - 0.325).abs() < 1e-5, "{value:?}");
        assert!((value[2] - 0.49375).abs() < 1e-5, "{value:?}");
        assert!((value[3] - 0.84375).abs() < 1e-5, "{value:?}");
    }

    #[test]
    fn color_track_step_switches_at_the_next_key() {
        let track = ColorTrack {
            keys: vec![
                color_key(0.0, [0.1, 0.2, 0.3, 1.0]),
                color_key(1.0, [0.9, 0.8, 0.7, 0.5]),
            ],
            interpolation: 5,
        };
        let before = track.eval(0.999);
        assert!((before[0] - 0.1).abs() < 1e-6, "{before:?}");
        let at_key = track.eval(1.0);
        assert!((at_key[0] - 0.9).abs() < 1e-6, "{at_key:?}");
        assert!((at_key[3] - 0.5).abs() < 1e-6, "{at_key:?}");
    }

    #[test]
    fn color_track_tbc_midpoint_is_symmetric() {
        let track = ColorTrack {
            keys: vec![
                color_key(0.0, [0.0, 0.0, 0.0, 1.0]),
                color_key(1.0, [1.0, 0.5, 0.25, 0.0]),
            ],
            interpolation: 3,
        };
        let value = track.eval(0.5);
        assert!((value[0] - 0.5).abs() < 1e-5, "{value:?}");
        assert!((value[1] - 0.25).abs() < 1e-5, "{value:?}");
        assert!((value[2] - 0.125).abs() < 1e-5, "{value:?}");
        assert!((value[3] - 0.5).abs() < 1e-5, "{value:?}");
    }

    #[test]
    fn color_track_clamps_outside_keys() {
        let track = ColorTrack {
            keys: vec![
                color_key(0.2, [0.2, 0.3, 0.4, 0.5]),
                color_key(0.8, [0.8, 0.7, 0.6, 0.5]),
            ],
            interpolation: 1,
        };
        assert_eq!(track.eval(0.0), [0.2, 0.3, 0.4, 0.5]);
        assert_eq!(track.eval(1.0), [0.8, 0.7, 0.6, 0.5]);
    }

    #[test]
    fn point3_track_rejects_non_posdata_instead_of_using_a_constant() {
        let blocks = vec![
            Block::Point3Interpolator(fiesta_nif::Point3Interpolator {
                value: fiesta_nif::Vec3 {
                    x: 0.25,
                    y: 0.5,
                    z: 0.75,
                },
                data: 1,
            }),
            Block::ColorData(fiesta_nif::ColorData::default()),
        ];
        assert!(
            Point3Track::from_blocks(&blocks, 0, &TimeController::default()).is_none(),
            "a present NiColorData must not fall back to the interpolator constant"
        );
    }

    #[test]
    fn point3_track_uses_the_interpolator_value_when_no_data_block_exists() {
        let blocks = vec![Block::Point3Interpolator(fiesta_nif::Point3Interpolator {
            value: fiesta_nif::Vec3 {
                x: 0.25,
                y: 0.5,
                z: 0.75,
            },
            data: -1,
        })];
        let track = Point3Track::from_blocks(&blocks, 0, &TimeController::default())
            .expect("constant interpolator");
        assert_eq!(track.keys.len(), 1);
        assert!((track.keys[0].value.x - 0.25).abs() < 1e-6);
        assert!((track.keys[0].value.y - 0.5).abs() < 1e-6);
        assert!((track.keys[0].value.z - 0.75).abs() < 1e-6);
    }

    #[test]
    fn point3_track_bezier_matches_the_reference_colour_curve() {
        // B_Albireo_Attack.nif, material 33: diffuse 1.0/0.4/0 -> 0.9/0.2/0,
        // Bezier with zero endpoint tangents.
        let track = Point3Track {
            keys: vec![
                point3_key(0.0, (1.0, 0.4, 0.0), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
                point3_key(1.0, (0.9, 0.2, 0.0), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
            ],
            interpolation: 2,
            stop_time: 1.0,
            frequency: 1.0,
            cycle_flags: 0x0004,
            ..Point3Track::default()
        };
        let value = track.eval(0.25);
        assert!((value.x - 0.984375).abs() < 1e-5, "{value:?}");
        assert!((value.y - 0.36875).abs() < 1e-5, "{value:?}");
        assert!(value.z.abs() < 1e-6);
        let linear_x = 1.0 + (0.9 - 1.0) * 0.25;
        assert!((value.x - linear_x).abs() > 1e-3);
    }

    #[test]
    fn material_color_fields_map_to_the_expected_channels() {
        assert_eq!(
            MaterialColorField::from_raw(0),
            Some(MaterialColorField::Ambient)
        );
        assert_eq!(
            MaterialColorField::from_raw(1),
            Some(MaterialColorField::Diffuse)
        );
        assert_eq!(
            MaterialColorField::from_raw(2),
            Some(MaterialColorField::Specular)
        );
        assert_eq!(
            MaterialColorField::from_raw(3),
            Some(MaterialColorField::Emissive)
        );
        assert_eq!(
            MaterialColorField::from_raw(0x0103),
            Some(MaterialColorField::Emissive)
        );
        assert_eq!(MaterialColorField::from_raw(7), None);
        assert!(MaterialColorField::Ambient.has_renderer_mapping());
        assert!(MaterialColorField::Diffuse.has_renderer_mapping());
        assert!(MaterialColorField::Specular.has_renderer_mapping());
        assert!(MaterialColorField::Emissive.has_renderer_mapping());
    }

    #[test]
    fn material_color_applies_diffuse_and_emissive_without_touching_alpha() {
        let mut materials = Assets::<MapMaterial>::default();
        let material = materials.add(MapMaterial {
            base: StandardMaterial {
                base_color: Color::srgba(0.2, 0.3, 0.4, 0.5),
                ..Default::default()
            },
            extension: crate::material::MapDetail {
                params: crate::material::MapDetailParams {
                    ambient_color: Vec4::new(0.0, 0.0, 0.0, 1.0),
                    ..Default::default()
                },
                ..Default::default()
            },
        });
        let make_track = |values: ((f32, f32, f32), (f32, f32, f32))| Point3Track {
            keys: vec![
                point3_key(0.0, values.0, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
                point3_key(1.0, values.1, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
            ],
            interpolation: 2,
            stop_time: 1.0,
            frequency: 1.0,
            cycle_flags: 0x0004,
            ..Point3Track::default()
        };
        let channels = [
            MapColorAnimation {
                material: material.clone(),
                field: MaterialColorField::Diffuse,
                track: make_track(((1.0, 0.4, 0.0), (0.9, 0.2, 0.0))),
            },
            MapColorAnimation {
                material: material.clone(),
                field: MaterialColorField::Emissive,
                track: make_track(((1.0, 0.4, 0.0), (1.0, 0.2, 0.0))),
            },
            MapColorAnimation {
                material: material.clone(),
                field: MaterialColorField::Ambient,
                track: make_track(((0.05, 0.15, 0.25), (0.95, 0.85, 0.75))),
            },
            MapColorAnimation {
                material: material.clone(),
                field: MaterialColorField::Specular,
                track: make_track(((0.9, 0.8, 0.7), (0.1, 0.2, 0.3))),
            },
        ];
        apply_color_animations(&channels, &mut materials, 0.25);
        let mat = materials.get(&material).unwrap();
        let diffuse = mat.base.base_color.to_srgba();
        assert!((diffuse.red - 0.984375).abs() < 1e-4, "{diffuse:?}");
        assert!((diffuse.green - 0.36875).abs() < 1e-4, "{diffuse:?}");
        assert!((diffuse.alpha - 0.5).abs() < 1e-4, "{diffuse:?}");
        let emissive = mat.base.emissive;
        assert!((emissive.green - 0.36875).abs() < 1e-4, "{emissive:?}");
        let emissive_color = mat.extension.params.emissive_color;
        assert!((emissive_color.y - 0.36875).abs() < 1e-4, "{emissive_color:?}");
        let ambient = mat.extension.params.ambient_color;
        assert!((ambient.x - 0.190625).abs() < 1e-4, "{ambient:?}");
        assert!((ambient.y - 0.259375).abs() < 1e-4, "{ambient:?}");
        assert!((ambient.z - 0.328125).abs() < 1e-4, "{ambient:?}");
        assert!((ambient.w - 1.0).abs() < 1e-6, "{ambient:?}");
        let specular = mat.extension.params.specular_color;
        assert!((specular.x - 0.775).abs() < 1e-4, "{specular:?}");
        assert!((specular.y - 0.70625).abs() < 1e-4, "{specular:?}");
        assert!((specular.z - 0.6375).abs() < 1e-4, "{specular:?}");
        assert!((specular.w - 10.0).abs() < 1e-6, "{specular:?}");
    }

    #[test]
    fn material_color_instances_are_independent() {
        let mut materials = Assets::<MapMaterial>::default();
        let source = materials.add(MapMaterial {
            base: StandardMaterial::default(),
            extension: crate::material::MapDetail::default(),
        });
        let first = clone_instance_material(&mut materials, &source).expect("clone");
        let second = clone_instance_material(&mut materials, &source).expect("clone");
        let track = Point3Track {
            keys: vec![
                point3_key(0.0, (0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
                point3_key(1.0, (1.0, 1.0, 1.0), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)),
            ],
            interpolation: 2,
            stop_time: 1.0,
            frequency: 1.0,
            cycle_flags: 0x0004,
            ..Point3Track::default()
        };
        let authored = vec![MapColorAnimation {
            material: source.clone(),
            field: MaterialColorField::Emissive,
            track,
        }];
        let first_map = std::collections::HashMap::from([(source.clone(), first.clone())]);
        let second_map = std::collections::HashMap::from([(source.clone(), second.clone())]);
        let first_channels = instance_color_channels(&authored, &first_map);
        let second_channels = instance_color_channels(&authored, &second_map);
        apply_color_animations(&first_channels, &mut materials, 0.25);
        apply_color_animations(&second_channels, &mut materials, 0.75);
        let first_value = materials.get(&first).unwrap().base.emissive.green;
        let second_value = materials.get(&second).unwrap().base.emissive.green;
        assert!((first_value - 0.15625).abs() < 1e-4, "{first_value}");
        assert!((second_value - 0.84375).abs() < 1e-4, "{second_value}");
        apply_color_animations(&first_channels, &mut materials, 0.5);
        let second_after = materials.get(&second).unwrap().base.emissive.green;
        assert!((second_after - second_value).abs() < 1e-5);
    }

    #[test]
    fn float_track_evaluates_linear_keys() {
        let track = FloatTrack {
            keys: vec![float_key(0.0, 2.0), float_key(10.0, 4.0)],
            interpolation: 1,
            stop_time: 20.0,
            frequency: 1.0,
            ..FloatTrack::default()
        };
        assert_eq!(track.eval(0.0), 2.0);
        assert_eq!(track.eval(5.0), 3.0);
        assert_eq!(track.eval(10.0), 4.0);
    }

    #[test]
    fn float_track_bezier_differs_from_linear_between_keys() {
        // Real Legacy 2015 asset: _C_Cos_Eff_Fire_C.nif, texturing[408],
        // controller[409], slot 2, op 1; 0 -> 0.5 over 1.667 s with zero
        // endpoint tangents (a symmetric smoothstep).
        let mut first = float_key(0.0, 0.0);
        first.forward = Some(0.0);
        first.backward = Some(0.0);
        let mut last = float_key(1.667, 0.5);
        last.forward = Some(0.0);
        last.backward = Some(0.0);
        let track = FloatTrack {
            keys: vec![first, last],
            interpolation: 2,
            stop_time: 1.667,
            frequency: 1.0,
            ..FloatTrack::default()
        };
        let quarter = track.eval(1.667 * 0.25);
        assert!((quarter - 0.078125).abs() < 1e-5, "quarter={quarter}");
        let linear = 0.5 * 0.25;
        assert!((quarter - linear).abs() > 1e-3);
    }

    #[test]
    fn float_track_step_holds_the_left_key() {
        let track = FloatTrack {
            keys: vec![float_key(0.0, 0.0), float_key(1.0, 1.0)],
            interpolation: 5,
            stop_time: 1.0,
            frequency: 1.0,
            cycle_flags: 0x0004,
            ..FloatTrack::default()
        };
        assert_eq!(track.eval(0.5), 0.0);
        assert_eq!(track.eval(0.999), 0.0);
        assert_eq!(track.eval(1.0), 1.0);
    }

    fn look_at(node: usize, target: usize) -> LookAtTrack {
        LookAtTrack {
            node,
            target,
            base_translation: Vec3::ZERO,
            translations: Vec::new(),
            flags: 0x0004,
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
            managers: Vec::new(),
            default_playback: Vec::new(),
            base_hidden: vec![false; 4],
        };
        let worlds = animation.worlds(0.0);
        let forward = worlds[1].to_scale_rotation_translation().1 * Vec3::NEG_Z;
        assert!((forward - Vec3::X).length() < 1e-4, "{forward:?}");
        let child = worlds[2].w_axis.truncate();
        assert!(
            (child - Vec3::new(2.0, 0.0, 0.0)).length() < 1e-4,
            "{child:?}"
        );
    }

    #[test]
    fn look_at_axis_and_flip_follow_the_authored_flags() {
        let mut x_axis = look_at(1, 3);
        x_axis.flags = 0x0000;
        let mut flipped = look_at(1, 3);
        flipped.flags = 0x0005;
        for (track, look_axis) in [(x_axis, Vec3::NEG_X), (flipped, Vec3::Z)] {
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
                look_ats: vec![track],
                visibility: Vec::new(),
                managers: Vec::new(),
                default_playback: Vec::new(),
                base_hidden: vec![false; 4],
            };
            let worlds = animation.worlds(0.0);
            let rotation = worlds[1].to_scale_rotation_translation().1;
            assert!(
                (rotation * look_axis - Vec3::X).length() < 1e-4,
                "flags {:#06x} gave {look_axis:?} -> {:?}",
                animation.look_ats[0].flags,
                rotation * look_axis
            );
        }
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
                timeline: false,
            }],
            managers: Vec::new(),
            default_playback: Vec::new(),
            base_hidden: vec![true, false],
        };
        let visible = animation.visible(0.0);
        assert!(!visible[0]);
        assert!(!visible[1], "a hidden ancestor hides its children");
    }

    #[test]
    fn visibility_controller_can_show_an_authored_hidden_geometry() {
        // Root node 0 -> hidden geometry 1 (the sword slash case). The
        // geometry starts APP_CULLED but its NiVisController turns it on.
        let animation = NodeAnimation {
            parents: vec![None, Some(0)],
            children: vec![vec![1], Vec::new()],
            locals: vec![Mat4::IDENTITY; 2],
            tracks: Vec::new(),
            look_ats: Vec::new(),
            visibility: vec![VisTrack {
                node: 1,
                keys: vec![
                    fiesta_nif::BoolKey {
                        time: 0.0,
                        value: 0,
                        ..Default::default()
                    },
                    fiesta_nif::BoolKey {
                        time: 1.0,
                        value: 1,
                        ..Default::default()
                    },
                ],
                start_time: 0.0,
                stop_time: 2.0,
                frequency: 1.0,
                phase: 0.0,
                cycle_flags: 0,
                timeline: false,
            }],
            managers: Vec::new(),
            default_playback: Vec::new(),
            base_hidden: vec![false, true],
        };
        let at_zero = animation.visible(0.0);
        assert!(at_zero[0]);
        assert!(!at_zero[1], "the authored-hidden geometry starts culled");
        let at_one = animation.visible(1.0);
        assert!(at_one[0]);
        assert!(
            at_one[1],
            "the controller re-enables the authored-hidden geometry"
        );
    }

    #[test]
    fn uv_channels_compose_without_losing_siblings() {
        let track = FloatTrack {
            keys: vec![float_key(0.0, 0.0), float_key(1.0, 1.0)],
            interpolation: 1,
            stop_time: 1.0,
            frequency: 1.0,
            ..FloatTrack::default()
        };
        let handle = Handle::<MapMaterial>::default();
        let channels = [
            MapUvAnimation {
                material: handle.clone(),
                slot: 2,
                shader_map: false,
                operation: 0,
                track: track.clone(),
                authored: UvAuthored::default(),
            },
            MapUvAnimation {
                material: handle.clone(),
                slot: 2,
                shader_map: false,
                operation: 1,
                track: track.clone(),
                authored: UvAuthored::default(),
            },
            MapUvAnimation {
                material: handle,
                slot: 0,
                shader_map: false,
                operation: 0,
                track,
                authored: UvAuthored::default(),
            },
        ];
        let refs: Vec<&MapUvAnimation> = channels.iter().collect();
        let state = compose_uv_channels(&refs, 0.25);
        assert!((state.base.translation.x - 0.25).abs() < 1e-5);
        assert!(state.base.translation.y.abs() < 1e-6);
        assert!((state.detail.translation.x - 0.25).abs() < 1e-5);
        assert!((state.detail.translation.y - 0.25).abs() < 1e-5);
    }

    #[test]
    fn uv_authored_transforms_survive_and_shader_maps_stay_out() {
        let authored = UvAuthored {
            base: Affine2::from_translation(Vec2::new(1.0, 2.0)),
            detail: Affine2::from_translation(Vec2::new(0.0, -0.3)),
            ..Default::default()
        };
        let track = FloatTrack {
            keys: vec![float_key(0.0, 0.0), float_key(1.0, -0.3)],
            interpolation: 1,
            stop_time: 1.0,
            frequency: 1.0,
            ..FloatTrack::default()
        };
        let handle = Handle::<MapMaterial>::default();
        let channels = [
            MapUvAnimation {
                material: handle.clone(),
                slot: 2,
                shader_map: false,
                operation: 1,
                track: track.clone(),
                authored,
            },
            MapUvAnimation {
                material: handle,
                slot: 0,
                shader_map: true,
                operation: 1,
                track,
                authored,
            },
        ];
        let refs: Vec<&MapUvAnimation> = channels.iter().collect();
        let state = compose_uv_channels(&refs, 0.5);
        assert!((state.base.translation.x - 1.0).abs() < 1e-5);
        assert!((state.base.translation.y - 2.0).abs() < 1e-5);
        assert!((state.detail.translation.x - 0.0).abs() < 1e-5);
        assert!((state.detail.translation.y + 0.45).abs() < 1e-5);
        assert!(!state.has_base, "a shader map must not write the base slot");
    }

    #[test]
    fn cloned_instance_channels_are_isolated() {
        let mut materials = Assets::<MapMaterial>::default();
        let source = materials.add(MapMaterial {
            base: StandardMaterial::default(),
            extension: crate::material::MapDetail::default(),
        });
        let track = FloatTrack {
            keys: vec![float_key(0.0, 0.0), float_key(1.0, 1.0)],
            interpolation: 1,
            stop_time: 1.0,
            frequency: 1.0,
            ..FloatTrack::default()
        };
        let authored = UvAuthored {
            base: Affine2::IDENTITY,
            detail: Affine2::from_translation(Vec2::new(0.0, -0.3)),
            ..Default::default()
        };
        let authored_uvs = vec![MapUvAnimation {
            material: source.clone(),
            slot: 2,
            shader_map: false,
            operation: 1,
            track,
            authored,
        }];
        let first_material = clone_instance_material(&mut materials, &source).expect("clone");
        let second_material = clone_instance_material(&mut materials, &source).expect("clone");
        let first_map = std::collections::HashMap::from([(
            source.clone(),
            first_material.clone(),
        )]);
        let second_map = std::collections::HashMap::from([(
            source.clone(),
            second_material.clone(),
        )]);
        let first_uvs = instance_uv_channels(&authored_uvs, &first_map);
        let second_uvs = instance_uv_channels(&authored_uvs, &second_map);
        apply_uv_animations(&first_uvs, &mut materials, 0.25);
        apply_uv_animations(&second_uvs, &mut materials, 0.75);
        let first_y = materials
            .get(&first_material)
            .unwrap()
            .extension
            .params
            .detail_uv_translation
            .y;
        let second_y = materials
            .get(&second_material)
            .unwrap()
            .extension
            .params
            .detail_uv_translation
            .y;
        assert!((first_y + 0.05).abs() < 1e-5);
        assert!((second_y - 0.45).abs() < 1e-5);
        // Re-applying the first instance must not disturb the second.
        apply_uv_animations(&first_uvs, &mut materials, 0.5);
        let second_after = materials
            .get(&second_material)
            .unwrap()
            .extension
            .params
            .detail_uv_translation
            .y;
        assert!((second_after - second_y).abs() < 1e-6);
    }

    #[test]
    fn uv_instances_advance_independently() {
        let track = FloatTrack {
            keys: vec![float_key(0.0, 0.0), float_key(1.0, 1.0)],
            interpolation: 1,
            stop_time: 1.0,
            frequency: 1.0,
            ..FloatTrack::default()
        };
        let mut materials = Assets::<MapMaterial>::default();
        let material = || MapMaterial {
            base: StandardMaterial::default(),
            extension: crate::material::MapDetail::default(),
        };
        let first = materials.add(material());
        let second = materials.add(material());
        let animations = vec![
            MapUvAnimation {
                material: first.clone(),
                slot: 2,
                shader_map: false,
                operation: 1,
                track: track.clone(),
                authored: UvAuthored::default(),
            },
            MapUvAnimation {
                material: second.clone(),
                slot: 2,
                shader_map: false,
                operation: 1,
                track,
                authored: UvAuthored::default(),
            },
        ];
        apply_uv_animations(&animations, &mut materials, 0.25);
        let first_value = materials
            .get(&first)
            .unwrap()
            .extension
            .params
            .detail_uv_translation
            .y;
        let second_value = materials
            .get(&second)
            .unwrap()
            .extension
            .params
            .detail_uv_translation
            .y;
        assert!((first_value - 0.25).abs() < 1e-5);
        assert!((second_value - 0.25).abs() < 1e-5);

        apply_uv_animations(&animations[1..], &mut materials, 0.75);
        let first_after = materials
            .get(&first)
            .unwrap()
            .extension
            .params
            .detail_uv_translation
            .y;
        let second_after = materials
            .get(&second)
            .unwrap()
            .extension
            .params
            .detail_uv_translation
            .y;
        assert!((first_after - first_value).abs() < 1e-6);
        assert!((second_after - 0.75).abs() < 1e-5);
    }

    #[test]
    fn base_slot_animation_updates_the_bevy_uv_transform() {
        // Bevy samples the base texture through `StandardMaterial::uv_transform`,
        // not through `slot_uv[0]`. The water ripple layers scroll exactly here,
        // so a slot 0 animation must mirror into the base material.
        let mut materials = Assets::<MapMaterial>::default();
        let material = materials.add(MapMaterial::default());
        let track = FloatTrack {
            keys: vec![float_key(0.0, 0.0), float_key(1.0, 1.0)],
            interpolation: 1,
            stop_time: 1.0,
            frequency: 1.0,
            ..FloatTrack::default()
        };
        let animations = vec![MapUvAnimation {
            material: material.clone(),
            slot: 0,
            shader_map: false,
            operation: 0,
            track,
            authored: UvAuthored::default(),
        }];
        apply_uv_animations(&animations, &mut materials, 0.25);
        let value = &materials.get(&material).unwrap().base.uv_transform;
        assert!((value.translation.x - 0.25).abs() < 1e-5, "{value:?}");
    }

    #[test]
    fn uv_controllers_select_the_authored_texture_slot() {
        let mut materials = Assets::<MapMaterial>::default();
        let material = materials.add(MapMaterial::default());
        let track = FloatTrack {
            keys: vec![float_key(0.0, 0.0), float_key(1.0, 0.5)],
            interpolation: 1,
            stop_time: 1.0,
            frequency: 1.0,
            ..FloatTrack::default()
        };
        let animations: Vec<MapUvAnimation> = [1u32, 3, 4, 5, 6]
            .into_iter()
            .map(|slot| MapUvAnimation {
                material: material.clone(),
                slot,
                shader_map: false,
                operation: 0,
                track: track.clone(),
                authored: UvAuthored::default(),
            })
            .collect();
        apply_uv_animations(&animations, &mut materials, 0.5);
        let params = &materials.get(&material).unwrap().extension.params;
        for slot in [1usize, 3, 4, 5, 6] {
            assert!(
                (params.slot_uv[slot].translation.x - 0.25).abs() < 1e-5,
                "slot {slot}"
            );
        }
        assert_eq!(params.slot_uv[2].translation.x, 0.0);
    }

    fn translation_track(keys: &[(f32, f32)], cycle_flags: u16) -> NodeTrack {
        NodeTrack {
            node: 0,
            base_translation: Vec3::ZERO,
            base_rotation: Quat::IDENTITY,
            base_scale: 1.0,
            bspline: None,
            path: None,
            translations: keys
                .iter()
                .map(|&(time, x)| fiesta_nif::Vec3Key {
                    time,
                    value: fiesta_nif::Vec3 { x, y: 0.0, z: 0.0 },
                    forward: None,
                    backward: None,
                    tbc: None,
                })
                .collect(),
            translation_interpolation: 1,
            rotations: Vec::new(),
            rotation_interpolation: 1,
            euler_rotations: Vec::new(),
            euler_interpolations: [1; 3],
            scales: Vec::new(),
            scale_interpolation: 1,
            start_time: 0.0,
            stop_time: 10.0,
            frequency: 1.0,
            phase: 0.0,
            cycle_flags,
        }
    }

    fn sequence_animation(clip: SequenceClip) -> NodeAnimation {
        NodeAnimation {
            parents: vec![None],
            children: vec![Vec::new()],
            locals: vec![Mat4::IDENTITY],
            tracks: Vec::new(),
            look_ats: Vec::new(),
            visibility: Vec::new(),
            managers: vec![SequenceManager {
                target: 0,
                cumulative: false,
                clips: vec![clip],
                default_clip: Some(0),
            }],
            default_playback: vec![SequencePlayback::new(0, 0, 0.0)],
            base_hidden: vec![false],
        }
    }

    #[test]
    fn sequence_cycle_loop_reverse_and_clamp() {
        for (cycle_type, flags, expected) in [(0, 0, 2.0), (1, 0x0002, 8.0), (2, 0x0004, 10.0)] {
            let clip = SequenceClip {
                name: "test".to_string(),
                weight: 1.0,
                cycle_type,
                frequency: 1.0,
                start_time: 0.0,
                stop_time: 10.0,
                tracks: vec![translation_track(&[(0.0, 0.0), (10.0, 10.0)], flags)],
                visibility: Vec::new(),
                text_keys: Vec::new(),
                accum_root: None,
            };
            let animation = sequence_animation(clip);
            let x = animation.worlds(12.0)[0].w_axis.x;
            assert!(
                (x - expected).abs() < 1e-4,
                "cycle {cycle_type}: x={x}, expected {expected}"
            );
        }
    }

    #[test]
    fn sequence_loop_repeats_text_keys() {
        let clip = SequenceClip {
            name: "loop".to_string(),
            weight: 1.0,
            cycle_type: 0,
            frequency: 1.0,
            start_time: 0.0,
            stop_time: 2.0,
            tracks: Vec::new(),
            visibility: Vec::new(),
            text_keys: vec![
                fiesta_nif::TextKey {
                    time: 0.5,
                    value: "a".to_string(),
                },
                fiesta_nif::TextKey {
                    time: 1.5,
                    value: "b".to_string(),
                },
            ],
            accum_root: None,
        };
        let events = clip.text_events_between(0.0, 3.0);
        let seen: Vec<(f32, &str)> = events
            .iter()
            .map(|event| (event.time, event.value.as_str()))
            .collect();
        assert_eq!(seen, vec![(0.5, "a"), (1.5, "b"), (2.5, "a")]);
    }

    fn flip_track() -> FloatTrack {
        FloatTrack {
            keys: vec![
                fiesta_nif::FloatKey {
                    time: 0.0,
                    value: 0.0,
                    ..Default::default()
                },
                fiesta_nif::FloatKey {
                    time: 1.0,
                    value: 1.0,
                    ..Default::default()
                },
                fiesta_nif::FloatKey {
                    time: 2.0,
                    value: 2.0,
                    ..Default::default()
                },
            ],
            interpolation: 1,
            bspline: None,
            start_time: 0.0,
            stop_time: 2.0,
            frequency: 1.0,
            phase: 0.0,
            cycle_flags: 0,
        }
    }

    #[test]
    fn flip_index_uses_gamebryo_rounding_and_cycle() {
        let flip = MapFlipAnimation {
            material: Handle::default(),
            slot: 0,
            sources: vec![None, None, None],
            track: flip_track(),
        };
        assert_eq!(flip.source_index(0.0), Some(0));
        assert_eq!(flip.source_index(0.5), Some(0));
        assert_eq!(flip.source_index(1.0), Some(1));
        assert_eq!(flip.source_index(1.5), Some(1));
        assert_eq!(flip.source_index(1.999), Some(2));
        // The loop wraps at the stop time.
        assert_eq!(flip.source_index(2.0), Some(0));
        assert_eq!(flip.source_index(2.1), Some(0));
    }

    #[test]
    fn flip_updates_the_authored_material_slot() {
        let mut materials = Assets::<MapMaterial>::default();
        let mut images = Assets::<Image>::default();
        let first = images.add(Image::default());
        let second = images.add(Image::default());
        let handle = materials.add(MapMaterial {
            base: StandardMaterial::default(),
            extension: crate::material::MapDetail::default(),
        });
        let flip = MapFlipAnimation {
            material: handle.clone(),
            slot: 0,
            sources: vec![Some(first), Some(second.clone())],
            track: flip_track(),
        };
        apply_flip_animations(&[flip], &mut materials, 1.0);
        let material = materials.get(&handle).expect("material");
        assert_eq!(
            material.base.base_color_texture.as_ref().map(Handle::id),
            Some(second.id())
        );
    }

    #[test]
    fn flip_skips_a_missing_source_instead_of_shifting_the_index() {
        let mut materials = Assets::<MapMaterial>::default();
        let mut images = Assets::<Image>::default();
        let second = images.add(Image::default());
        let handle = materials.add(MapMaterial {
            base: StandardMaterial::default(),
            extension: crate::material::MapDetail::default(),
        });
        let flip = MapFlipAnimation {
            material: handle.clone(),
            slot: 0,
            sources: vec![None, Some(second.clone())],
            track: FloatTrack {
                keys: vec![fiesta_nif::FloatKey {
                    time: 0.0,
                    value: 0.0,
                    ..Default::default()
                }],
                interpolation: 1,
                bspline: None,
                start_time: 0.0,
                stop_time: 1.0,
                frequency: 1.0,
                phase: 0.0,
                cycle_flags: 0,
            },
        };
        apply_flip_animations(&[flip], &mut materials, 0.0);
        let material = materials.get(&handle).expect("material");
        assert!(material.base.base_color_texture.is_none());
    }

    #[test]
    fn flip_updates_the_detail_slot_and_marks_it_present() {
        let mut materials = Assets::<MapMaterial>::default();
        let mut images = Assets::<Image>::default();
        let first = images.add(Image::default());
        let second = images.add(Image::default());
        let handle = materials.add(MapMaterial {
            base: StandardMaterial::default(),
            extension: crate::material::MapDetail::default(),
        });
        let flip = MapFlipAnimation {
            material: handle.clone(),
            slot: 2,
            sources: vec![Some(first), Some(second.clone())],
            track: flip_track(),
        };
        apply_flip_animations(&[flip], &mut materials, 1.0);
        let material = materials.get(&handle).expect("material");
        assert_eq!(
            material.extension.detail_texture.as_ref().map(Handle::id),
            Some(second.id())
        );
        assert_eq!(material.extension.params.detail_strength, 1.0);
    }

    #[test]
    fn login_card_euler_order_matches_static_node() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping Euler fixture");
            return;
        };
        let path =
            std::path::PathBuf::from(root).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping Euler fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("LoginBackground parses");
        let graph = crate::scene_graph::build_node_graph(&nif);
        let animation =
            crate::scene_graph::build_node_animation(&nif, &path, graph).expect("node animation");

        let card = animation
            .tracks
            .iter()
            .find(|track| track.node == 348 && !track.euler_rotations.is_empty())
            .expect("node 348 Euler track");
        let static_rotation = nif
            .blocks
            .get(348)
            .and_then(crate::scene_graph::node_parts)
            .map(|(av, _)| crate::scene_graph::av_matrix(av).to_scale_rotation_translation().1)
            .expect("node 348 static rotation");
        let sampled_card = card
            .sample(0.0)
            .to_scale_rotation_translation()
            .1;
        let error = sampled_card.angle_between(static_rotation).to_degrees();
        assert!(error < 0.1, "node 348 Euler error {error} degrees");

        // Cover an animated Euler track as well, not only constant keys.
        let non_constant = animation
            .tracks
            .iter()
            .find(|track| {
                !track.euler_rotations.is_empty()
                    && track.euler_rotations.iter().any(|axis| {
                        axis.windows(2)
                            .any(|keys| (keys[0].value - keys[1].value).abs() > 1.0e-5)
                    })
            })
            .unwrap_or_else(|| {
                for track in &animation.tracks {
                    if !track.euler_rotations.is_empty() {
                        eprintln!(
                            "Euler node {} axes {:?}",
                            track.node,
                            track
                                .euler_rotations
                                .iter()
                                .map(|axis| axis.iter().map(|key| key.value).collect::<Vec<_>>())
                                .collect::<Vec<_>>()
                        );
                    }
                }
                panic!("LoginBackground has an animated Euler track")
            });
        let start = non_constant
            .sample(non_constant.start_time)
            .to_scale_rotation_translation()
            .1;
        let mid_time = non_constant.start_time
            + 0.5 * (non_constant.stop_time - non_constant.start_time).max(1.0);
        let mid = non_constant
            .sample(mid_time)
            .to_scale_rotation_translation()
            .1;
        assert!(
            start.angle_between(mid).to_degrees() > 0.1,
            "node {} Euler track is constant",
            non_constant.node
        );
        let x = sample_float_keys(
            &non_constant.euler_rotations[0],
            non_constant.euler_interpolations[0],
            mid_time,
        );
        let y = sample_float_keys(
            &non_constant.euler_rotations[1],
            non_constant.euler_interpolations[1],
            mid_time,
        );
        let z = sample_float_keys(
            &non_constant.euler_rotations[2],
            non_constant.euler_interpolations[2],
            mid_time,
        );
        let expected = Quat::from_euler(EulerRot::ZYX, z, y, x);
        let error = mid.angle_between(expected).to_degrees();
        assert!(error < 0.1, "node {} Euler error {error} degrees", non_constant.node);
    }

    #[derive(Default)]
    struct EulerScan {
        constant: usize,
        animated: usize,
        constant_bad: Vec<(usize, f32)>,
        animated_bad: Vec<(usize, f32)>,
        animated_static_differ: Vec<(usize, f32)>,
    }

    fn scan_euler_tracks(nif: &Nif, path: &std::path::Path) -> EulerScan {
        let graph = crate::scene_graph::build_node_graph(nif);
        let Some(animation) = crate::scene_graph::build_node_animation(nif, path, graph) else {
            return EulerScan::default();
        };
        let mut scan = EulerScan::default();
        for track in &animation.tracks {
            if track.euler_rotations.len() < 3
                || track.euler_rotations.iter().any(|axis| axis.is_empty())
            {
                continue;
            }
            let Some(static_rotation) = nif
                .blocks
                .get(track.node)
                .and_then(crate::scene_graph::node_parts)
                .map(|(av, _)| {
                    crate::scene_graph::av_matrix(av)
                        .to_scale_rotation_translation()
                        .1
                })
            else {
                continue;
            };
            let sampled = track
                .sample(0.0)
                .to_scale_rotation_translation()
                .1;
            let is_constant = track.euler_rotations.iter().all(|axis| {
                axis.iter()
                    .all(|key| (key.value - axis[0].value).abs() < 1.0e-5)
            });
            let t = cycle_controller_time(
                0.0,
                track.start_time,
                track.stop_time,
                track.frequency,
                track.phase,
                track.cycle_flags,
            );
            let x = sample_float_keys(
                &track.euler_rotations[0],
                track.euler_interpolations[0],
                t,
            );
            let y = sample_float_keys(
                &track.euler_rotations[1],
                track.euler_interpolations[1],
                t,
            );
            let z = sample_float_keys(
                &track.euler_rotations[2],
                track.euler_interpolations[2],
                t,
            );
            let authored = Quat::from_euler(EulerRot::ZYX, z, y, x);
            let authored_error = sampled.angle_between(authored).to_degrees();
            if is_constant {
                scan.constant += 1;
                let static_error = sampled.angle_between(static_rotation).to_degrees();
                if static_error > 0.5 {
                    scan.constant_bad.push((track.node, static_error));
                }
            } else {
                scan.animated += 1;
                if authored_error > 0.1 {
                    scan.animated_bad.push((track.node, authored_error));
                }
                let static_error = sampled.angle_between(static_rotation).to_degrees();
                if static_error > 0.5 {
                    scan.animated_static_differ.push((track.node, static_error));
                }
            }
        }
        scan
    }

    #[test]
    fn login_euler_tracks_use_the_authored_order() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping Euler scan");
            return;
        };
        let path =
            std::path::PathBuf::from(root).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping Euler scan", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("LoginBackground parses");
        let scan = scan_euler_tracks(&nif, &path);
        eprintln!(
            "Euler scan LoginBackground: constant={} bad={:?} animated={} bad={:?} static-differ={:?}",
            scan.constant,
            scan.constant_bad,
            scan.animated,
            scan.animated_bad,
            scan.animated_static_differ
        );
        assert_eq!(
            scan.constant + scan.animated,
            25,
            "LoginBackground Euler track count"
        );
        assert!(
            scan.constant > 0 && scan.animated > 0,
            "constant={} animated={}",
            scan.constant,
            scan.animated
        );
        assert!(scan.constant_bad.is_empty(), "{:?}", scan.constant_bad);
        assert!(scan.animated_bad.is_empty(), "{:?}", scan.animated_bad);
    }

    #[test]
    #[ignore = "scans the client corpus; set FIESTA_CLIENT_DIR"]
    fn corpus_euler_tracks_use_the_authored_order() {
        fn collect(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    collect(&path, files);
                } else if path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("nif"))
                {
                    files.push(path);
                }
            }
        }

        let root = std::env::var("FIESTA_CLIENT_DIR")
            .expect("set FIESTA_CLIENT_DIR for the corpus Euler scan");
        let mut files = Vec::new();
        collect(std::path::Path::new(&root), &mut files);
        let mut parsed = 0usize;
        let mut failed = 0usize;
        let mut scan = EulerScan::default();
        for path in &files {
            let Ok(data) = std::fs::read(path) else {
                failed += 1;
                continue;
            };
            let Ok(nif) = fiesta_nif::parse(&data) else {
                failed += 1;
                continue;
            };
            parsed += 1;
            let item = scan_euler_tracks(&nif, path);
            scan.constant += item.constant;
            scan.animated += item.animated;
            scan.constant_bad.extend(item.constant_bad);
            scan.animated_bad.extend(item.animated_bad);
            scan.animated_static_differ
                .extend(item.animated_static_differ);
        }
        let mut worst = scan.animated_static_differ.clone();
        worst.sort_by(|left, right| right.1.total_cmp(&left.1));
        worst.truncate(20);
        eprintln!(
            "Euler corpus: files={} parsed={parsed} failed={failed} constant={} constant-bad={} animated={} animated-bad={} animated-static-differ={} worst={worst:?}",
            files.len(),
            scan.constant,
            scan.constant_bad.len(),
            scan.animated,
            scan.animated_bad.len(),
            scan.animated_static_differ.len()
        );
        assert!(scan.constant_bad.is_empty(), "{:?}", scan.constant_bad);
        assert!(scan.animated_bad.is_empty(), "{:?}", scan.animated_bad);
    }

    #[test]
    fn login_cloud_card_faces_the_camera_after_the_euler_fix() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping cloud-card trace");
            return;
        };
        let path =
            std::path::PathBuf::from(root).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping cloud-card trace", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("LoginBackground parses");
        let graph = crate::scene_graph::build_node_graph(&nif);
        let animation =
            crate::scene_graph::build_node_animation(&nif, &path, graph).expect("node animation");
        let camera = crate::scene_camera::SceneCamera::extract(&nif).expect("scene camera");
        let mut dots = Vec::new();
        for time in [0.0, 5.0, 10.0, 15.0, 22.3] {
            let worlds = animation.worlds(time);
            let card = worlds[348];
            let position = card.w_axis.truncate();
            let normal = card.transform_vector3(Vec3::Z).normalize_or_zero();
            let sample = camera.sample(time);
            let to_camera = (sample.position - position).normalize_or_zero();
            let dot = normal.dot(to_camera);
            eprintln!(
                "cloud card t={time:.1} pos={position:?} normal={normal:?} camera={:?} dot={dot:.3}",
                sample.position
            );
            dots.push(dot);
        }
        assert!(
            dots[1] > 0.5,
            "t=5 card must face the camera, dot={:.3}",
            dots[1]
        );
        assert!(
            dots[2] > 0.5 && dots[3] > 0.5 && dots[4] > 0.5,
            "held camera must keep the card in front, dots={dots:?}"
        );
    }

    #[test]
    fn real_flip_fixture_advances_through_sources() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping flip fixture");
            return;
        };
        let path = std::path::PathBuf::from(root)
            .join("reschar/ChristmasTree/ChristmasTree.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping flip fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("flip fixture parses");
        let mut changing = 0;
        for block in &nif.blocks {
            let Block::FlipController(controller) = block else {
                continue;
            };
            if controller.sources.len() < 2 {
                continue;
            }
            let Some(track) =
                FloatTrack::from_interpolator(&nif, controller.interpolator, &controller.base)
            else {
                continue;
            };
            let flip = MapFlipAnimation {
                material: Handle::default(),
                slot: controller.texture_slot,
                sources: vec![None; controller.sources.len()],
                track,
            };
            let stop = controller.base.stop_time.max(1.0);
            let first = flip.source_index(0.0);
            let last = flip.source_index(stop);
            assert!(first.is_some() && last.is_some());
            if first != last {
                changing += 1;
            }
        }
        assert!(changing > 0, "fixture has a flip that advances");
    }

    #[test]
    fn blend_float_uses_normalized_weights_and_threshold() {
        let blended = blend_float(&[0.0, 10.0], &[0.25, 0.75], 0.0, false).expect("blend");
        assert!((blended - 7.5).abs() < 1.0e-5);
        assert!((blended - 0.0).abs() > 1.0e-5);
        assert!((blended - 10.0).abs() > 1.0e-5);

        // The low weight is removed and the remaining child is normalized.
        assert_eq!(blend_float(&[0.0, 10.0], &[0.25, 0.75], 0.5, false), Some(10.0));
        // Only the highest weighted child survives.
        assert_eq!(blend_float(&[0.0, 10.0], &[0.25, 0.75], 0.0, true), Some(10.0));
        assert_eq!(blend_float(&[0.0], &[], 0.0, false), None);
    }

    #[test]
    fn blend_bool_uses_the_half_threshold() {
        assert_eq!(
            blend_bool(&[false, true], &[0.6, 0.4], 0.0, false),
            Some(false)
        );
        assert_eq!(
            blend_bool(&[false, true], &[0.4, 0.6], 0.0, false),
            Some(true)
        );
        assert_eq!(blend_bool(&[true], &[0.0], 0.0, false), None);
    }

    #[test]
    fn blend_transform_mixes_translation_rotation_and_scale() {
        let identity = BlendTransform {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: 1.0,
        };
        let quarter = BlendTransform {
            translation: Vec3::new(10.0, 0.0, 0.0),
            rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            scale: 3.0,
        };
        let blended = blend_transform(&[identity, quarter], &[0.25, 0.75], 0.0, false)
            .expect("transform blend");
        assert!((blended.translation.x - 7.5).abs() < 1.0e-5);
        assert!((blended.scale - 2.5).abs() < 1.0e-5);
        let angle = blended.rotation.to_axis_angle().1;
        assert!(angle > 0.01 && angle < std::f32::consts::FRAC_PI_2 - 0.01);
        assert!((blended.translation.x - identity.translation.x).abs() > 1.0e-5);
        assert!((blended.translation.x - quarter.translation.x).abs() > 1.0e-5);

        let accumulated = accumulate_transform(identity, quarter);
        assert_eq!(accumulated.translation, quarter.translation);
        assert_eq!(accumulated.scale, quarter.scale);
        let angle = accumulated.rotation.to_axis_angle().1;
        assert!((angle - std::f32::consts::FRAC_PI_2).abs() < 1.0e-5);
    }
}
