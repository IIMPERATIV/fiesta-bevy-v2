//! Skeleton, KF evaluation and CPU skinning.

use std::collections::HashMap;

use bevy::prelude::*;
use fiesta_nif::{
    AvObject, BSplineCompTransformInterpolator, Block, BoolKey, ControllerSequence,
    FloatKey, Nif, QuatKey, TransformInterpolator, TriGeom, Vec3 as NifVec3, Vec3Key,
};

#[derive(Clone, Copy, Debug)]
pub struct Xform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: f32,
}

impl Default for Xform {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: 1.0,
        }
    }
}

impl Xform {
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            Vec3::splat(self.scale),
            self.rotation,
            self.translation,
        )
    }
}

pub struct NodeInfo {
    pub children: Vec<usize>,
    pub local: Xform,
}

pub struct Skeleton {
    pub nodes: Vec<Option<NodeInfo>>,
    pub name_to_node: HashMap<String, usize>,
    pub locals: Vec<Xform>,
    pub worlds: Vec<Mat4>,
    pub bind_world: Vec<Mat4>,
}

impl Skeleton {
    pub fn reset_locals(&mut self) {
        for (i, node) in self.nodes.iter().enumerate() {
            self.locals[i] = node.as_ref().map(|n| n.local).unwrap_or_default();
        }
    }

    pub fn compute_worlds(&mut self) {
        self.worlds.fill(Mat4::IDENTITY);
        self.walk(0, Mat4::IDENTITY);
    }

    fn walk(&mut self, index: usize, parent: Mat4) {
        let Some(node) = self.nodes.get(index).and_then(|n| n.as_ref()) else {
            return;
        };
        let children = node.children.clone();
        let local = self.locals[index];
        let world = parent * local.matrix();
        self.worlds[index] = world;

        for child in children {
            self.walk(child, world);
        }
    }
}

pub fn build_skeleton(nif: &Nif) -> Skeleton {
    let mut nodes: Vec<Option<NodeInfo>> = (0..nif.blocks.len()).map(|_| None).collect();
    let mut name_to_node = HashMap::new();

    for (i, block) in nif.blocks.iter().enumerate() {
        let (av, child_refs) = match block {
            Block::Node(node) => (&node.av, node.children.as_slice()),
            Block::BillboardNode(node) => (&node.node.av, node.node.children.as_slice()),
            Block::LodNode(node) => (&node.node.av, node.node.children.as_slice()),
            Block::SortAdjustNode(node) => (&node.node.av, node.node.children.as_slice()),
            _ => continue,
        };
        let children = child_refs
            .iter()
            .filter(|&&c| c >= 0)
            .map(|&c| c as usize)
            .collect();
        let local = xform_from_av(av);
        if !av.base.name.is_empty() {
            name_to_node.insert(av.base.name.clone(), i);
        }
        nodes[i] = Some(NodeInfo { children, local });
    }

    let mut skeleton = Skeleton {
        nodes,
        name_to_node,
        locals: vec![Xform::default(); nif.blocks.len()],
        worlds: vec![Mat4::IDENTITY; nif.blocks.len()],
        bind_world: vec![Mat4::IDENTITY; nif.blocks.len()],
    };

    skeleton.reset_locals();
    skeleton.compute_worlds();
    skeleton.bind_world.copy_from_slice(&skeleton.worlds);
    skeleton
}

fn xform_from_av(av: &AvObject) -> Xform {
    Xform {
        translation: Vec3::new(av.translation.x, av.translation.y, av.translation.z),
        rotation: quat_from_matrix(&av.rotation.m),
        scale: if av.scale.is_finite() && av.scale.abs() > 1e-8 {
            av.scale
        } else {
            1.0
        },
    }
}

fn quat_from_matrix(m: &[f32; 9]) -> Quat {
    // The exporter writes the 3x3 in row-major order even though nif.xml lists
    // the fields column-major. Transpose into Bevy's column-major layout.
    let mat = Mat3::from_cols_array(&[
        m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8],
    ]);
    let quat = Quat::from_mat3(&mat);
    if quat.is_finite() {
        quat.normalize()
    } else {
        Quat::IDENTITY
    }
}

pub struct Kf {
    pub nif: Nif,
    pub sequence: ControllerSequence,
    pub palette: String,
    /// `NiVisController` tracks by node name. Fiesta uses these for the
    /// `EyeShape` eyelid (blink) and for effect visibility.
    pub visibility: Vec<(String, Vec<BoolKey>)>,
}

pub fn load_kf(data: &[u8]) -> Option<Kf> {
    let nif = fiesta_nif::parse(data).ok()?;
    let sequence = nif.blocks.iter().find_map(|block| {
        if let Block::ControllerSequence(sequence) = block {
            Some(sequence.clone())
        } else {
            None
        }
    })?;

    let palette = match nif.blocks.get(sequence.string_palette.max(0) as usize) {
        Some(Block::StringPalette(palette)) => palette.palette.clone(),
        _ => String::new(),
    };

    let mut visibility = Vec::new();
    for controlled in &sequence.controlled_blocks {
        let Some(Block::VisController(_)) = block_ref(&nif, controlled.controller) else {
            continue;
        };
        let name = palette_string(&palette, controlled.node_name_offset);
        if name.is_empty() {
            continue;
        }
        let Some(Block::BoolInterpolator(interpolator)) =
            block_ref(&nif, controlled.interpolator)
        else {
            continue;
        };
        let keys = match block_ref(&nif, interpolator.data) {
            Some(Block::BoolData(data)) => data.keys.clone(),
            // `data = -1` is the authored constant state, carried by the
            // interpolator value. `EyeShape` is hidden in many action clips
            // exactly this way.
            _ => vec![BoolKey {
                time: 0.0,
                value: interpolator.value,
                forward: None,
                backward: None,
                tbc: None,
            }],
        };
        visibility.push((name.to_string(), keys));
    }

    Some(Kf {
        nif,
        sequence,
        palette,
        visibility,
    })
}

/// Step-sampled `NiVisController` state at `time`. A node without a key at or
/// before `time` uses its first key.
pub fn eval_kf_visibility(kf: &Kf, time: f32) -> HashMap<String, bool> {
    let mut out = HashMap::new();
    for (name, keys) in &kf.visibility {
        let mut visible = keys.first().map(|key| key.value != 0).unwrap_or(false);
        for key in keys {
            if key.time <= time {
                visible = key.value != 0;
            } else {
                break;
            }
        }
        out.insert(name.clone(), visible);
    }
    out
}

pub fn eval_kf(kf: &Kf, time: f32) -> HashMap<String, Xform> {
    let mut out = HashMap::new();

    for controlled in &kf.sequence.controlled_blocks {
        let name = palette_string(&kf.palette, controlled.node_name_offset);
        if name.is_empty() {
            continue;
        }

        let xform = match block_ref(&kf.nif, controlled.interpolator) {
            Some(Block::TransformInterpolator(interpolator)) => {
                eval_transform_interpolator(&kf.nif, interpolator, time)
            }
            Some(Block::BSplineCompTransformInterpolator(interpolator)) => {
                eval_bspline_interpolator(&kf.nif, interpolator, time)
            }
            _ => continue,
        };

        out.insert(name.to_string(), xform);
    }

    out
}

fn eval_transform_interpolator(
    nif: &Nif,
    interpolator: &TransformInterpolator,
    time: f32,
) -> Xform {
    let mut xform = Xform {
        translation: nif_vec3(interpolator.translation),
        rotation: quat_from_wxyz(interpolator.rotation),
        scale: sane_scale(interpolator.scale),
    };

    if let Some(Block::TransformData(data)) = block_ref(nif, interpolator.data) {
        if !data.quaternion_keys.is_empty() {
            xform.rotation = crate::map_animation::sample_quat_keys(
                &data.quaternion_keys,
                data.rotation_type,
                time,
            );
        }
        if !data.translations.is_empty() {
            xform.translation = crate::map_animation::sample_vec3_keys(
                &data.translations,
                data.translation_type,
                time,
            );
        }
        if !data.scales.is_empty() {
            xform.scale = crate::map_animation::sample_float_keys(
                &data.scales,
                data.scale_type,
                time,
            );
        }
    }

    xform
}

fn eval_bspline_interpolator(
    nif: &Nif,
    interpolator: &BSplineCompTransformInterpolator,
    time: f32,
) -> Xform {
    let mut xform = Xform {
        translation: nif_vec3(interpolator.translation),
        rotation: quat_from_wxyz(interpolator.rotation),
        scale: sane_scale(interpolator.scale),
    };

    let (Some(Block::BSplineData(data)), Some(Block::BSplineBasisData(basis))) = (
        block_ref(nif, interpolator.spline_data),
        block_ref(nif, interpolator.basis_data),
    ) else {
        return xform;
    };

    let (translation, rotation, scale) = crate::bspline::sample_transform(
        data,
        basis.num_control_points,
        interpolator.into(),
        interpolator.start_time,
        interpolator.stop_time,
        time,
        xform.translation,
        xform.rotation,
        xform.scale,
    );
    xform.translation = translation;
    xform.rotation = rotation;
    xform.scale = scale;
    xform
}

pub fn eval_quat_keys(keys: &[QuatKey], time: f32) -> Quat {
    let (a, b, alpha) = key_pair(keys.len(), time, |i| keys[i].time);
    let q0 = quat_from_wxyz(keys[a].value);
    let q1 = quat_from_wxyz(keys[b].value);
    q0.slerp(q1, alpha).normalize()
}

pub fn eval_vec3_keys(keys: &[Vec3Key], time: f32) -> Vec3 {
    let (a, b, alpha) = key_pair(keys.len(), time, |i| keys[i].time);
    nif_vec3(keys[a].value).lerp(nif_vec3(keys[b].value), alpha)
}

pub fn eval_float_keys(keys: &[FloatKey], time: f32) -> f32 {
    let (a, b, alpha) = key_pair(keys.len(), time, |i| keys[i].time);
    keys[a].value + (keys[b].value - keys[a].value) * alpha
}

fn key_pair(len: usize, time: f32, time_of: impl Fn(usize) -> f32) -> (usize, usize, f32) {
    if len == 0 {
        return (0, 0, 0.0);
    }
    if len == 1 || time <= time_of(0) {
        return (0, 0, 0.0);
    }
    if time >= time_of(len - 1) {
        return (len - 1, len - 1, 0.0);
    }

    let mut i = 0;
    while i + 1 < len && time_of(i + 1) < time {
        i += 1;
    }

    let t0 = time_of(i);
    let t1 = time_of(i + 1);
    let alpha = if (t1 - t0).abs() > 1e-6 {
        ((time - t0) / (t1 - t0)).clamp(0.0, 1.0)
    } else {
        0.0
    };

    (i, i + 1, alpha)
}

pub fn quat_from_wxyz(q: [f32; 4]) -> Quat {
    if q.iter().all(|v| v.is_finite()) {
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

pub fn sane_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale.abs() > 1e-8 && scale.abs() < 1e30 {
        scale
    } else {
        1.0
    }
}

pub fn nif_vec3(v: NifVec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn block_ref(nif: &Nif, index: i32) -> Option<&Block> {
    if index < 0 {
        None
    } else {
        nif.blocks.get(index as usize)
    }
}

pub(crate) fn palette_string(palette: &str, offset: u32) -> &str {
    let bytes = palette.as_bytes();
    let start = offset as usize;
    if start >= bytes.len() {
        return "";
    }
    let end = bytes[start..]
        .iter()
        .position(|&byte| byte == 0)
        .map(|i| start + i)
        .unwrap_or(bytes.len());
    std::str::from_utf8(&bytes[start..end]).unwrap_or("")
}

fn skin_data_matrix(bone: &fiesta_nif::BoneData) -> Mat4 {
    Mat4::from_scale_rotation_translation(
        Vec3::splat(sane_scale(bone.scale)),
        quat_from_matrix(&bone.rotation.m),
        Vec3::new(
            bone.translation.x,
            bone.translation.y,
            bone.translation.z,
        ),
    )
}

fn translation_part(matrix: Mat4) -> Mat4 {
    Mat4::from_translation(matrix.w_axis.truncate())
}

fn rotation_part(matrix: Mat4) -> Mat4 {
    let (_, rotation, _) = matrix.to_scale_rotation_translation();
    Mat4::from_quat(rotation)
}

pub fn identity_deviation(matrix: &Mat4) -> f32 {
    let mut max = 0.0f32;
    for column in 0..4 {
        for row in 0..4 {
            let expected = if column == row { 1.0 } else { 0.0 };
            max = max.max((matrix.col(column)[row] - expected).abs());
        }
    }
    max
}

/// Numeric bind-pose check. Prints the identity deviation for every
/// plausible combination of bind world, NiSkinData bone transform, the
/// overall skin transform and the geometry world.
pub fn check_skin_bind(
    nif: &Nif,
    geom: &TriGeom,
    skeleton: &Skeleton,
    geometry_world: Mat4,
    label: &str,
) {
    let Some(Block::SkinInstance(instance)) = block_ref(nif, geom.skin) else {
        return;
    };
    let Some(Block::SkinData(data)) = block_ref(nif, instance.data) else {
        return;
    };
    let bones: Vec<usize> = instance
        .bones
        .iter()
        .filter(|&&bone| bone >= 0)
        .map(|&bone| bone as usize)
        .collect();
    let root = Mat4::from_scale_rotation_translation(
        Vec3::splat(sane_scale(data.scale)),
        quat_from_matrix(&data.rotation.m),
        Vec3::new(
            data.translation.x,
            data.translation.y,
            data.translation.z,
        ),
    );
    let inverse_geometry = geometry_world.inverse();

    let mut parents = vec![None; skeleton.nodes.len()];
    for (index, node) in skeleton.nodes.iter().enumerate() {
        if let Some(node) = node {
            for &child in &node.children {
                if let Some(parent) = parents.get_mut(child) {
                    *parent = Some(index);
                }
            }
        }
    }
    let slot_of: HashMap<usize, usize> = bones
        .iter()
        .enumerate()
        .map(|(slot, &bone)| (bone, slot))
        .collect();
    let mut bind = Vec::new();
    for (slot, &bone) in bones.iter().enumerate() {
        let Some(bone_data) = data.bones.get(slot) else {
            continue;
        };
        let Some(world) = skeleton.bind_world.get(bone).copied() else {
            continue;
        };
        let data_matrix = skin_data_matrix(bone_data);
        let mut chain = Vec::new();
        let mut node = Some(bone);
        while let Some(current) = node {
            if let Some(&chain_slot) = slot_of.get(&current) {
                chain.push(chain_slot);
            }
            node = parents.get(current).copied().flatten();
        }
        chain.reverse();
        let mut accum = Mat4::IDENTITY;
        for chain_slot in chain {
            if let Some(chain_bone) = data.bones.get(chain_slot) {
                accum = accum * skin_data_matrix(chain_bone);
            }
        }
        bind.push((world, data_matrix, accum));
    }

    type Variant = fn(Mat4, Mat4, Mat4, Mat4, Mat4) -> Mat4;
    let variants: Vec<(&str, Variant)> = vec![
        ("world*bone", |w, b, _a, _r, _g| w * b),
        ("world*bone*root", |w, b, _a, r, _g| w * b * r),
        ("root*world*bone", |w, b, _a, r, _g| r * w * b),
        ("inv_geom*world*bone", |w, b, _a, _r, g| g * w * b),
        ("world*bone*inv_geom", |w, b, _a, _r, g| w * b * g),
        ("inv_geom*root*world*bone", |w, b, _a, r, g| g * r * w * b),
        ("inv_geom*world*bone*root", |w, b, _a, r, g| g * w * b * r),
        ("root*world*bone*inv_geom", |w, b, _a, r, g| r * w * b * g),
        ("world*inv_bone", |w, b, _a, _r, _g| w * b.inverse()),
        ("world*root*bone", |w, b, _a, r, _g| w * r * b),
        ("world*root*inv_bone", |w, b, _a, r, _g| w * r * b.inverse()),
        ("world*root*accum", |w, _b, a, r, _g| w * r * a),
        ("world*root*inv_accum", |w, _b, a, r, _g| w * r * a.inverse()),
        ("world*root*T", |w, b, _a, r, _g| w * r * translation_part(b)),
        ("world*root*R", |w, b, _a, r, _g| w * r * rotation_part(b)),
        ("world*T", |w, b, _a, _r, _g| w * translation_part(b)),
        ("world*T*root", |w, b, _a, r, _g| w * translation_part(b) * r),
        ("root*world*T", |w, b, _a, r, _g| r * w * translation_part(b)),
        ("inv_geom*world*T", |w, b, _a, _r, g| g * w * translation_part(b)),
        ("world*R", |w, b, _a, _r, _g| w * rotation_part(b)),
        ("world*R*root", |w, b, _a, r, _g| w * rotation_part(b) * r),
        ("root*world*R", |w, b, _a, r, _g| r * w * rotation_part(b)),
        ("inv_geom*world*R", |w, b, _a, _r, g| g * w * rotation_part(b)),
        ("world*T*R", |w, b, _a, _r, _g| w * translation_part(b) * rotation_part(b)),
        ("world*R*T", |w, b, _a, _r, _g| w * rotation_part(b) * translation_part(b)),
        ("world*accum", |w, _b, a, _r, _g| w * a),
        ("world*inv_accum", |w, _b, a, _r, _g| w * a.inverse()),
        ("root*world*accum", |w, _b, a, r, _g| r * w * a),
        ("root*world*inv_accum", |w, _b, a, r, _g| r * w * a.inverse()),
        ("inv_geom*world*accum", |w, _b, a, _r, g| g * w * a),
        ("inv_geom*world*inv_accum", |w, _b, a, _r, g| g * w * a.inverse()),
        ("inv_geom*root*world*accum", |w, _b, a, r, g| g * r * w * a),
        ("inv_geom*root*world*inv_accum", |w, _b, a, r, g| g * r * w * a.inverse()),
    ];

    println!("skin check {label}: bones={}", bind.len());
    for (name, variant) in variants {
        let mut max = 0.0f32;
        let mut sum = 0.0f32;
        for &(world, bone, accum) in &bind {
            let deviation =
                identity_deviation(&variant(world, bone, accum, root, inverse_geometry));
            max = max.max(deviation);
            sum += deviation;
        }
        println!(
            "  {name:32} max={max:.6} avg={:.6}",
            sum / bind.len().max(1) as f32
        );
    }
}

#[derive(Clone)]
pub struct SkinPart {
    pub bones: Vec<usize>,
    pub inverse_bind: Vec<Mat4>,
    pub influences: Vec<Vec<(usize, f32)>>,
}

pub fn build_skin_part(nif: &Nif, geom: &TriGeom, vertex_count: usize) -> Option<SkinPart> {
    build_skin_part_from(nif, geom.skin, vertex_count, &geom.av.base.name)
}

/// Build a skin part from an explicit `NiSkinInstance`. Bone-LOD selection
/// uses this to swap the authored per-level skin without changing the shape.
pub fn build_skin_part_from(
    nif: &Nif,
    skin_instance: i32,
    vertex_count: usize,
    name: &str,
) -> Option<SkinPart> {
    let instance = match block_ref(nif, skin_instance) {
        Some(Block::SkinInstance(instance)) => instance,
        _ => return None,
    };
    let data = match block_ref(nif, instance.data) {
        Some(Block::SkinData(data)) => data,
        _ => return None,
    };

    let bones: Vec<usize> = instance
        .bones
        .iter()
        .filter(|&&bone| bone >= 0)
        .map(|&bone| bone as usize)
        .collect();

    // Gamebryo's skin matrix is bone_world * NiSkinData.bone_transform. The
    // stored bone transform is the inverse bind in skin space; at bind the
    // product is the authored skin-to-root constant, not identity. Deriving it
    // from the skeleton bind instead loses that constant (rotation and offset)
    // and makes every animated bone rotate around the wrong pivot (D0039).
    // This is the only path now; the legacy skeleton-bind variant was removed
    // in D0056.
    let mut inverse_bind = Vec::with_capacity(bones.len());
    for slot in 0..bones.len() {
        inverse_bind.push(
            data.bones
                .get(slot)
                .map(skin_data_matrix)
                .unwrap_or(Mat4::IDENTITY),
        );
    }

    // Partition path (P9.6). `NiSkinPartition` is what the client weighs the
    // vertices with; `NiSkinData` is the global fallback for vertices the
    // partitions do not cover. Partition bone indices address the skin
    // instance bone list, whose order matches `data.bones`.
    let mut influences: Vec<Vec<(usize, f32)>> = vec![Vec::new(); vertex_count];
    let mut covered = vec![false; vertex_count];
    let mut partition_vertices = 0usize;
    if let Some(Block::SkinPartition(partition)) = block_ref(nif, instance.partition) {
        for part in &partition.partitions {
            if part.num_weights_per_vertex == 0 {
                continue;
            }
            for index in 0..part.num_vertices as usize {
                let vertex = part.vertex_map.get(index).copied().unwrap_or(index as u16) as usize;
                if vertex >= influences.len() {
                    continue;
                }
                // Partition boundaries duplicate vertices. The first partition
                // that covers a mesh vertex supplies its weights; accumulating
                // every duplicate would double the influences.
                if covered[vertex] {
                    continue;
                }
                let (Some(indices), Some(weights)) =
                    (part.bone_indices.get(index), part.vertex_weights.get(index))
                else {
                    continue;
                };
                for (slot, weight) in indices.iter().zip(weights) {
                    if *weight <= 0.0 {
                        continue;
                    }
                    let Some(&global_bone) = part.bones.get(*slot as usize) else {
                        continue;
                    };
                    let slot = global_bone as usize;
                    if slot < bones.len() {
                        influences[vertex].push((slot, *weight));
                    }
                }
                covered[vertex] = true;
                partition_vertices += 1;
            }
        }
    }
    let mut fallback_vertices = 0usize;
    for (slot, bone_data) in data.bones.iter().enumerate() {
        if slot >= bones.len() {
            break;
        }
        for &(vertex, weight) in &bone_data.weights {
            let vertex = vertex as usize;
            if vertex < influences.len() && !covered[vertex] && weight > 0.0 {
                influences[vertex].push((slot, weight));
                covered[vertex] = true;
                fallback_vertices += 1;
            }
        }
    }

    for vertex in &mut influences {
        let sum: f32 = vertex.iter().map(|(_, weight)| *weight).sum();
        if sum > 0.0 {
            for (_, weight) in vertex.iter_mut() {
                *weight /= sum;
            }
        }
    }

    if std::env::var_os("NIF_TRACE_SKIN").is_some() {
        println!(
            "skin path {}: shapes={} partition_vertices={partition_vertices} fallback_vertices={fallback_vertices}",
            name, vertex_count
        );
    }

    if std::env::var_os("NIF_TRACE_WEIGHTS").is_some() {
        let unweighted: Vec<usize> = influences
            .iter()
            .enumerate()
            .filter(|(_, vertex)| vertex.is_empty())
            .map(|(index, _)| index)
            .collect();
        let partition_vertices = match block_ref(nif, instance.partition) {
            Some(Block::SkinPartition(partition)) => partition
                .partitions
                .iter()
                .map(|part| part.num_vertices as usize)
                .sum::<usize>(),
            _ => 0,
        };
        let max_weight_vertex = data
            .bones
            .iter()
            .flat_map(|bone| bone.weights.iter().map(|(vertex, _)| *vertex as usize))
            .max()
            .unwrap_or(0);
        println!(
            "skin weights {}: vertices={} unweighted={} first={:?} partition_vertices={} max_weight_vertex={max_weight_vertex}",
            name,
            vertex_count,
            unweighted.len(),
            &unweighted[..unweighted.len().min(12)],
            partition_vertices
        );
    }

    Some(SkinPart {
        bones,
        inverse_bind,
        influences,
    })
}

/// Proof data for `NiSkinPartition`: the block is a re-indexed view of the
/// global `NiSkinData` bone weights. The runtime skins from `NiSkinData`; this
/// comparison verifies that choice on real files. A rigid partition
/// (`num_weights_per_vertex == 0`) is counted separately because its weights
/// are implicit and the parser keeps no per-vertex array.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartitionComparison {
    pub partitions: usize,
    pub vertices: usize,
    pub weight_mismatches: usize,
    pub palette_mismatches: usize,
    pub rigid_partitions: usize,
    pub rigid_vertices: usize,
}

/// Completeness of the runtime partition path: every partition vertex maps
/// onto the `SkinPart` influence list built from the same partition, and no
/// vertex is left uncovered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartitionCoverage {
    pub partitions: usize,
    pub partition_vertices: usize,
    pub uncovered_vertices: usize,
    pub runtime_mismatches: usize,
}

pub fn partition_coverage(nif: &Nif, geom: &TriGeom) -> Option<PartitionCoverage> {
    let partitions = match block_ref(nif, geom.skin) {
        Some(Block::SkinInstance(instance)) => match block_ref(nif, instance.partition) {
            Some(Block::SkinPartition(partition)) => &partition.partitions,
            _ => return None,
        },
        _ => return None,
    };
    if partitions.is_empty() {
        return None;
    }
    let vertex_count = match block_ref(nif, geom.data) {
        Some(Block::TriStripsData(data)) => data.geom.vertices.len(),
        Some(Block::TriShapeData(data)) => data.geom.vertices.len(),
        _ => return None,
    };
    let part = build_skin_part_from(nif, geom.skin, vertex_count, &geom.av.base.name)?;
    let mut covered = vec![false; vertex_count];
    let mut result = PartitionCoverage {
        partitions: partitions.len(),
        ..Default::default()
    };
    for partition in partitions {
        if partition.num_weights_per_vertex == 0 {
            continue;
        }
        for index in 0..partition.num_vertices as usize {
            let vertex = partition
                .vertex_map
                .get(index)
                .copied()
                .unwrap_or(index as u16) as usize;
            if vertex >= vertex_count {
                continue;
            }
            // The runtime takes the first covering partition for a duplicated
            // boundary vertex; compare against the same choice.
            if covered[vertex] {
                continue;
            }
            let mut pairs = Vec::new();
            if let (Some(indices), Some(weights)) = (
                partition.bone_indices.get(index),
                partition.vertex_weights.get(index),
            ) {
                for (slot, weight) in indices.iter().zip(weights) {
                    if *weight <= 0.0 {
                        continue;
                    }
                    let Some(&global_bone) = partition.bones.get(*slot as usize) else {
                        continue;
                    };
                    pairs.push((global_bone, *weight));
                }
            }
            normalize_weights(&mut pairs);
            pairs.sort_by_key(|(bone, _)| *bone);
            let mut runtime: Vec<(u16, f32)> = part
                .influences
                .get(vertex)
                .map(|influences| {
                    influences
                        .iter()
                        .map(|(slot, weight)| (*slot as u16, *weight))
                        .collect()
                })
                .unwrap_or_default();
            normalize_weights(&mut runtime);
            runtime.sort_by_key(|(bone, _)| *bone);
            if !weights_match(&pairs, &runtime) {
                result.runtime_mismatches += 1;
            }
            covered[vertex] = true;
            result.partition_vertices += 1;
        }
    }
    result.uncovered_vertices = covered.iter().filter(|covered| !**covered).count();
    Some(result)
}

pub fn compare_skin_partition(nif: &Nif, geom: &TriGeom) -> Option<PartitionComparison> {
    let instance = match block_ref(nif, geom.skin) {
        Some(Block::SkinInstance(instance)) => instance,
        _ => return None,
    };
    let data = match block_ref(nif, instance.data) {
        Some(Block::SkinData(data)) => data,
        _ => return None,
    };
    let partitions = match block_ref(nif, instance.partition) {
        Some(Block::SkinPartition(partition)) => &partition.partitions,
        _ => return None,
    };
    if partitions.is_empty() {
        return None;
    }

    // Global per-vertex weights, normalised per vertex.
    let mut global: HashMap<u16, Vec<(u16, f32)>> = HashMap::new();
    for (bone_index, bone) in data.bones.iter().enumerate() {
        for &(vertex, weight) in &bone.weights {
            if weight > 0.0 {
                global
                    .entry(vertex)
                    .or_default()
                    .push((bone_index as u16, weight));
            }
        }
    }
    for weights in global.values_mut() {
        normalize_weights(weights);
        weights.sort_by_key(|(bone, _)| *bone);
    }

    let mut result = PartitionComparison {
        partitions: partitions.len(),
        ..Default::default()
    };
    for part in partitions {
        if part.bones.len() != part.num_bones as usize
            || part
                .bones
                .iter()
                .any(|&bone| bone as usize >= data.bones.len())
        {
            result.palette_mismatches += 1;
        }
        let count = part.num_vertices as usize;
        if part.num_weights_per_vertex == 0 {
            result.rigid_partitions += 1;
            result.rigid_vertices += count;
            continue;
        }
        for index in 0..count {
            result.vertices += 1;
            let vertex = part.vertex_map.get(index).copied().unwrap_or(index as u16);
            let mut pairs = Vec::new();
            let indices = part.bone_indices.get(index);
            let weights = part.vertex_weights.get(index);
            if let (Some(indices), Some(weights)) = (indices, weights) {
                for (slot, weight) in indices.iter().zip(weights) {
                    if *weight <= 0.0 {
                        continue;
                    }
                    let Some(&global_bone) = part.bones.get(*slot as usize) else {
                        result.palette_mismatches += 1;
                        continue;
                    };
                    pairs.push((global_bone, *weight));
                }
            }
            normalize_weights(&mut pairs);
            pairs.sort_by_key(|(bone, _)| *bone);
            let expected = global.get(&vertex).cloned().unwrap_or_default();
            if !weights_match(&pairs, &expected) {
                result.weight_mismatches += 1;
            }
        }
    }
    Some(result)
}

fn normalize_weights(pairs: &mut [(u16, f32)]) {
    let sum: f32 = pairs.iter().map(|(_, weight)| *weight).sum();
    if sum > 0.0 {
        for (_, weight) in pairs {
            *weight /= sum;
        }
    }
}

fn weights_match(a: &[(u16, f32)], b: &[(u16, f32)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|((bone_a, weight_a), (bone_b, weight_b))| {
                bone_a == bone_b && (weight_a - weight_b).abs() <= 1.0e-4
            })
}

pub fn skin_positions(
    part: &SkinPart,
    worlds: &[Mat4],
    base_positions: &[[f32; 3]],
    base_normals: &[[f32; 3]],
) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let mut matrices = Vec::with_capacity(part.bones.len());
    for (slot, &bone) in part.bones.iter().enumerate() {
        let world = worlds.get(bone).copied().unwrap_or(Mat4::IDENTITY);
        matrices.push(world * part.inverse_bind[slot]);
    }

    let mut positions = Vec::with_capacity(base_positions.len());
    let mut normals = Vec::with_capacity(base_positions.len());

    for (i, position) in base_positions.iter().enumerate() {
        let point = Vec3::from_array(*position);
        let normal = base_normals
            .get(i)
            .map(|n| Vec3::from_array(*n))
            .unwrap_or(Vec3::Y);

        let influences = &part.influences[i];
        if influences.is_empty() {
            positions.push(point.to_array());
            normals.push(normal.to_array());
            continue;
        }

        let mut out = Vec3::ZERO;
        let mut out_normal = Vec3::ZERO;

        for &(slot, weight) in influences {
            let matrix = matrices[slot];
            out += matrix.transform_point3(point) * weight;
            out_normal += matrix.transform_vector3(normal) * weight;
        }

        positions.push(out.to_array());
        normals.push(out_normal.normalize_or_zero().to_array());
    }

    (positions, normals)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kf_transform_uses_the_authored_interpolation() {
        let data = fiesta_nif::KeyframeData {
            translation_type: 2,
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
            ..Default::default()
        };
        let interpolator = TransformInterpolator {
            data: 0,
            ..Default::default()
        };
        let nif = Nif {
            header: fiesta_nif::NifHeader {
                magic: String::new(),
                version: 0,
                legacy: false,
                legacy_101: false,
                endian: 0,
                user_version: 0,
                num_blocks: 1,
                block_types: Vec::new(),
                block_type_index: Vec::new(),
                groups: Vec::new(),
                header_len: 0,
            },
            blocks: vec![Block::TransformData(data)],
            block_offsets: Vec::new(),
            footer: Vec::new(),
            roots: Vec::new(),
        };
        let xform = eval_transform_interpolator(&nif, &interpolator, 0.25);
        assert!(xform.translation.z > 1.0, "{xform:?}");
    }

    #[test]
    fn kf_bspline_transform_plays() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping BSpline KF test");
            return;
        };
        let path = std::path::PathBuf::from(root)
            .join("reschar/AdlAertsina/AdlAertsina_Bip01_Idle.kf");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping BSpline KF test", path.display());
            return;
        };
        let Some(kf) = load_kf(&data) else {
            panic!("BSpline KF did not load");
        };
        let first = eval_kf(&kf, 0.0);
        let second = eval_kf(&kf, 1.0);
        assert!(!first.is_empty(), "BSpline clip produced no pose");
        let changed = first.iter().any(|(name, a)| {
            let Some(b) = second.get(name) else {
                return false;
            };
            a.translation.distance(b.translation) > 1e-4
                || (a.scale - b.scale).abs() > 1e-4
                || a.rotation.dot(b.rotation).abs() < 0.9999
        });
        assert!(changed, "BSpline transform did not animate between 0s and 1s");
    }

    #[test]
    fn real_character_partition_matches_the_global_skin_weights() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping skin partition proof");
            return;
        };
        let path = std::path::PathBuf::from(&root)
            .join("reschar/EglackMad/EglackMad.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping skin partition proof", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("EglackMad parses");
        let mut checked = 0;
        for block in &nif.blocks {
            let (Block::TriStrips(geom) | Block::TriShape(geom)) = block else {
                continue;
            };
            let Some(coverage) = partition_coverage(&nif, geom) else {
                continue;
            };
            assert_eq!(
                coverage.runtime_mismatches, 0,
                "{} partition path: {coverage:?}",
                geom.av.base.name
            );
            assert_eq!(
                coverage.uncovered_vertices, 0,
                "{} partition coverage: {coverage:?}",
                geom.av.base.name
            );
            checked += 1;
        }
        assert!(checked > 0, "EglackMad has a partitioned skin");
    }
}
