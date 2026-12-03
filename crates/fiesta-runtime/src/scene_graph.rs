//! NIF node graph and transform-track construction (F3.8).

use std::path::Path;

use bevy::prelude::*;
use fiesta_nif::{AvObject, Block, Nif};

use crate::map_animation::{block_ref, LookAtTrack, NodeAnimation, NodeGraph, NodeTrack, VisTrack};
use crate::skin;

pub fn av_matrix(av: &AvObject) -> Mat4 {
    let m = av.rotation.m;
    let rotation = Mat3::from_cols_array(&[
        m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8],
    ]);
    let quat = Quat::from_mat3(&rotation).normalize();
    let scale = if av.scale.is_finite() && av.scale.abs() > 1e-8 {
        av.scale
    } else {
        1.0
    };
    Mat4::from_scale_rotation_translation(
        Vec3::splat(scale),
        quat,
        Vec3::new(av.translation.x, av.translation.y, av.translation.z),
    )
}

pub fn node_parts(block: &Block) -> Option<(&AvObject, &[i32])> {
    match block {
        Block::Node(node) => Some((&node.av, &node.children)),
        Block::BillboardNode(node) => Some((&node.node.av, &node.node.children)),
        Block::LodNode(node) => Some((&node.node.av, &node.node.children)),
        Block::SortAdjustNode(node) => Some((&node.node.av, &node.node.children)),
        // Particle systems are transformable scene objects: their controller
        // tracks move the emitter, so they participate in the node graph.
        Block::ParticleSystem(system) => Some((&system.geom.av, &[])),
        _ => None,
    }
}

pub fn sane_interpolator_translation(value: Vec3, fallback: Vec3) -> Vec3 {
    if value.is_finite() && value.abs().max_element() < 1.0e20 {
        value
    } else {
        fallback
    }
}

pub fn sane_interpolator_scale(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value.abs() > 1.0e-8 && value.abs() < 1.0e20 {
        value
    } else {
        fallback
    }
}

pub fn sane_interpolator_rotation(value: Quat, fallback: Quat) -> Quat {
    if value.is_finite() && value.length_squared() > 1.0e-12 {
        value
    } else {
        fallback
    }
}

pub fn build_node_graph(nif: &Nif) -> NodeGraph {
    let mut graph = NodeGraph {
        parents: vec![None; nif.blocks.len()],
        children: vec![Vec::new(); nif.blocks.len()],
        locals: vec![Mat4::IDENTITY; nif.blocks.len()],
        nodes: vec![false; nif.blocks.len()],
    };
    if nif.blocks.is_empty() {
        return graph;
    }
    collect_node_graph(nif, 0, None, &mut graph);
    graph
}

pub fn collect_node_graph(
    nif: &Nif,
    index: usize,
    parent: Option<usize>,
    graph: &mut NodeGraph,
) {
    if graph.nodes.get(index).copied().unwrap_or(true) {
        return;
    }
    let Some(block) = nif.blocks.get(index) else {
        return;
    };
    let Some((av, children)) = node_parts(block) else {
        return;
    };

    graph.parents[index] = parent;
    graph.locals[index] = av_matrix(av);
    graph.nodes[index] = true;
    if let Some(parent) = parent {
        graph.children[parent].push(index);
    }

    for &child in children {
        if child < 0 {
            continue;
        }
        let child = child as usize;
        if child == index || child >= nif.blocks.len() {
            continue;
        }
        if node_parts(&nif.blocks[child]).is_some() {
            collect_node_graph(nif, child, Some(index), graph);
        } else {
            graph.parents[child] = Some(index);
        }
    }
}

pub fn build_node_animation(nif: &Nif, nif_path: &Path, graph: NodeGraph) -> Option<NodeAnimation> {
    let mut tracks = Vec::new();
    let mut look_ats = Vec::new();
    let mut visibility = Vec::new();
    let mut multi_targets: Vec<(usize, Vec<usize>)> = Vec::new();
    let mut chained = 0usize;
    let mut unsupported = 0usize;

    for block in &nif.blocks {
        match block {
            Block::TransformController(controller) | Block::KeyframeController(controller) => {
                let legacy_keyframe = matches!(block, Block::KeyframeController(_));
                if controller.base.next >= 0 {
                    chained += 1;
                }
                let target = controller.base.target;
                if target < 0 {
                    unsupported += 1;
                    continue;
                }
                let target = target as usize;
                if !graph.nodes.get(target).copied().unwrap_or(false) {
                    eprintln!(
                        "node animation: {} target {target} is not a supported node",
                        nif_path.display()
                    );
                    unsupported += 1;
                    continue;
                }

                // A look-at controller drives rotation from another node's
                // animated world. It is part of node animation, not a camera
                // special case: child geometry (login logo, attached props)
                // must inherit the same transform.
                if !legacy_keyframe {
                    if let Some(Block::LookAtInterpolator(look_at)) =
                        block_ref(nif, controller.interpolator)
                    {
                        if look_at.look_at < 0
                            || !graph
                                .nodes
                                .get(look_at.look_at as usize)
                                .copied()
                                .unwrap_or(false)
                        {
                            unsupported += 1;
                            continue;
                        }
                        let (base_translation, translations) = point3_keys(
                            nif,
                            look_at.translation_interpolator,
                            Vec3::new(
                                look_at.translation.x,
                                look_at.translation.y,
                                look_at.translation.z,
                            ),
                        );
                        let (base_scale, scales) =
                            float_keys(nif, look_at.scale_interpolator, 1.0);
                        let (roll_base, roll) =
                            float_keys(nif, look_at.roll_interpolator, 0.0);
                        look_ats.push(LookAtTrack {
                            node: target,
                            target: look_at.look_at as usize,
                            base_translation,
                            translations,
                            static_rotation: sane_interpolator_rotation(
                                skin::quat_from_wxyz(look_at.rotation),
                                Quat::IDENTITY,
                            ),
                            base_scale,
                            scales,
                            roll_base,
                            roll,
                            start_time: controller.base.start_time,
                            stop_time: controller.base.stop_time,
                            frequency: controller.base.frequency,
                            phase: controller.base.phase,
                            cycle_flags: controller.base.flags,
                        });
                        continue;
                    }
                }

                // `NiPathInterpolator`: translation along an authored path,
                // parameterised by the percent track. The path keys are
                // 0..1 parameter values, the percent keys are controller
                // times, so pre-sample them into ordinary time keys.
                if !legacy_keyframe {
                    if let Some(Block::PathInterpolator(path)) =
                        block_ref(nif, controller.interpolator)
                    {
                        let path_keys = match block_ref(nif, path.path_data) {
                            Some(Block::PosData(data)) => data.keys.as_slice(),
                            _ => &[],
                        };
                        let percent_keys = match block_ref(nif, path.percent_data) {
                            Some(Block::FloatData(data)) => data.keys.as_slice(),
                            _ => &[],
                        };
                        let (static_scale, static_rotation, static_translation) = nif
                            .blocks
                            .get(target)
                            .and_then(node_parts)
                            .map(|(av, _)| av_matrix(av).to_scale_rotation_translation())
                            .unwrap_or((Vec3::ONE, Quat::IDENTITY, Vec3::ZERO));
                        let mut translations = Vec::new();
                        for key in percent_keys {
                            let value = crate::skin::eval_vec3_keys(path_keys, key.value);
                            translations.push(fiesta_nif::Vec3Key {
                                time: key.time,
                                value: fiesta_nif::Vec3 {
                                    x: value.x,
                                    y: value.y,
                                    z: value.z,
                                },
                                forward: None,
                                backward: None,
                                tbc: None,
                            });
                        }
                        if translations.is_empty() {
                            translations.extend_from_slice(path_keys);
                        }
                        tracks.push(NodeTrack {
                            node: target,
                            base_translation: static_translation,
                            base_rotation: static_rotation,
                            base_scale: static_scale.x,
                            translations,
                            translation_interpolation: 1,
                            rotations: Vec::new(),
                            rotation_interpolation: 1,
                            euler_rotations: Vec::new(),
                            euler_interpolations: [1; 3],
                            scales: Vec::new(),
                            scale_interpolation: 1,
                            start_time: controller.base.start_time,
                            stop_time: controller.base.stop_time,
                            frequency: controller.base.frequency,
                            phase: controller.base.phase,
                            cycle_flags: controller.base.flags,
                        });
                        continue;
                    }
                }

                let (base_translation, base_rotation, base_scale, data_ref) =
                    if legacy_keyframe {
                        let Some((av, _)) = nif.blocks.get(target).and_then(node_parts) else {
                            unsupported += 1;
                            continue;
                        };
                        let (scale, rotation, translation) =
                            av_matrix(av).to_scale_rotation_translation();
                        (translation, rotation, scale.x, controller.interpolator)
                    } else {
                        let interpolator = match block_ref(nif, controller.interpolator) {
                            Some(Block::TransformInterpolator(interpolator)) => interpolator,
                            Some(Block::BSplineCompTransformInterpolator(_)) => {
                                eprintln!(
                                    "node animation: {} uses an unsupported BSpline interpolator",
                                    nif_path.display()
                                );
                                unsupported += 1;
                                continue;
                            }
                            _ => {
                                if std::env::var_os("NIF_TRACE_CONTROLLERS").is_some() {
                                    eprintln!(
                                        "node animation: {} controller target {target} has no supported interpolator",
                                        nif_path.display()
                                    );
                                }
                                unsupported += 1;
                                continue;
                            }
                        };
                        // Some Fiesta controllers store FLT_MAX sentinels in
                        // the interpolator's static transform when only one
                        // channel is animated (sea.nif is the known case).
                        // Fall back per channel to the target node's static
                        // transform instead of collapsing the mesh.
                        let (static_scale, static_rotation, static_translation) = nif
                            .blocks
                            .get(target)
                            .and_then(node_parts)
                            .map(|(av, _)| av_matrix(av).to_scale_rotation_translation())
                            .unwrap_or((Vec3::ONE, Quat::IDENTITY, Vec3::ZERO));

                        let translation = sane_interpolator_translation(
                            Vec3::new(
                                interpolator.translation.x,
                                interpolator.translation.y,
                                interpolator.translation.z,
                            ),
                            static_translation,
                        );
                        let scale =
                            sane_interpolator_scale(interpolator.scale, static_scale.x);
                        let rotation = sane_interpolator_rotation(
                            skin::quat_from_wxyz(interpolator.rotation),
                            static_rotation,
                        );

                        (translation, rotation, scale, interpolator.data)
                    };

                let mut translations = Vec::new();
                let mut translation_interpolation = 1;
                let mut rotations = Vec::new();
                let mut rotation_interpolation = 1;
                let mut euler_rotations = Vec::new();
                let mut euler_interpolations = [1; 3];
                let mut scales = Vec::new();
                let mut scale_interpolation = 1;
                if let Some(Block::TransformData(data)) = block_ref(nif, data_ref) {
                    translations = data.translations.clone();
                    translation_interpolation = data.translation_type;
                    rotations = data.quaternion_keys.clone();
                    rotation_interpolation = data.rotation_type;
                    euler_rotations = data.xyz_rotations.clone();
                    euler_interpolations = data.xyz_rotation_types;
                    scales = data.scales.clone();
                    scale_interpolation = data.scale_type;
                }

                tracks.push(NodeTrack {
                    node: target,
                    base_translation,
                    base_rotation,
                    base_scale,
                    translations,
                    translation_interpolation,
                    rotations,
                    rotation_interpolation,
                    euler_rotations,
                    euler_interpolations,
                    scales,
                    scale_interpolation,
                    start_time: controller.base.start_time,
                    stop_time: controller.base.stop_time,
                    frequency: controller.base.frequency,
                    phase: controller.base.phase,
                    cycle_flags: controller.base.flags,
                });
            }
            Block::VisController(controller) => {
                let target = controller.base.target;
                if target < 0 || !graph.nodes.get(target as usize).copied().unwrap_or(false) {
                    unsupported += 1;
                    continue;
                }
                let keys = match block_ref(nif, controller.interpolator) {
                    Some(Block::BoolInterpolator(interpolator)) => {
                        match block_ref(nif, interpolator.data) {
                            Some(Block::BoolData(data)) => data.keys.clone(),
                            _ => Vec::new(),
                        }
                    }
                    _ => Vec::new(),
                };
                visibility.push(VisTrack {
                    node: target as usize,
                    keys,
                    start_time: controller.base.start_time,
                    stop_time: controller.base.stop_time,
                    frequency: controller.base.frequency,
                    phase: controller.base.phase,
                    cycle_flags: controller.base.flags,
                });
            }
            Block::MultiTargetTransformController(controller) => {
                let target = controller.base.target;
                if target < 0 {
                    unsupported += 1;
                    continue;
                }
                let extras = controller
                    .extra_targets
                    .iter()
                    .filter(|target| {
                        **target >= 0
                            && graph
                                .nodes
                                .get(**target as usize)
                                .copied()
                                .unwrap_or(false)
                    })
                    .map(|target| *target as usize)
                    .collect::<Vec<_>>();
                if extras.is_empty() {
                    unsupported += 1;
                } else {
                    multi_targets.push((target as usize, extras));
                }
            }
            _ => {}
        }
    }

    let mut copies = Vec::new();
    for (target, extras) in multi_targets {
        let Some(base) = tracks.iter().find(|track| track.node == target).cloned() else {
            unsupported += extras.len();
            continue;
        };
        for extra in extras {
            if tracks.iter().any(|track| track.node == extra) {
                continue;
            }
            let mut copy = base.clone();
            copy.node = extra;
            copies.push(copy);
        }
    }
    tracks.extend(copies);

    if chained > 0 || unsupported > 0 {
        eprintln!(
            "node animation: {} {} chained and {} unsupported controller(s) skipped",
            nif_path.display(),
            chained,
            unsupported
        );
    }

    if tracks.is_empty() && look_ats.is_empty() && visibility.is_empty() {
        return None;
    }

    println!(
        "node animation: {} tracks={} look_at={} vis={} nodes={}",
        nif_path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default(),
        tracks.len(),
        look_ats.len(),
        visibility.len(),
        graph.nodes.iter().filter(|&&is_node| is_node).count()
    );

    let base_hidden = graph
        .locals
        .iter()
        .enumerate()
        .map(|(index, _)| {
            nif.blocks
                .get(index)
                .and_then(node_parts)
                .map(|(av, _)| av.flags & 0x0001 != 0)
                .unwrap_or(false)
        })
        .collect();

    Some(NodeAnimation {
        parents: graph.parents,
        children: graph.children,
        locals: graph.locals,
        tracks,
        look_ats,
        visibility,
        base_hidden,
    })
}

/// Translation keys of a `NiPoint3Interpolator` (rail).
fn point3_keys(
    nif: &Nif,
    interpolator: i32,
    fallback: Vec3,
) -> (Vec3, Vec<fiesta_nif::Vec3Key>) {
    let Some(Block::Point3Interpolator(interpolator)) = block_ref(nif, interpolator) else {
        return (fallback, Vec::new());
    };
    let base = Vec3::new(
        interpolator.value.x,
        interpolator.value.y,
        interpolator.value.z,
    );
    let keys = match block_ref(nif, interpolator.data) {
        Some(Block::PosData(data)) => data.keys.clone(),
        _ => Vec::new(),
    };
    (base, keys)
}

/// Float keys of a `NiFloatInterpolator`.
fn float_keys(
    nif: &Nif,
    interpolator: i32,
    fallback: f32,
) -> (f32, Vec<fiesta_nif::FloatKey>) {
    let Some(Block::FloatInterpolator(interpolator)) = block_ref(nif, interpolator) else {
        return (fallback, Vec::new());
    };
    let keys = match block_ref(nif, interpolator.data) {
        Some(Block::FloatData(data)) => data.keys.clone(),
        _ => Vec::new(),
    };
    (interpolator.value, keys)
}
