//! NIF node graph and transform-track construction (F3.8).

use std::path::Path;

use bevy::prelude::*;
use fiesta_nif::{AvObject, Block, Nif};

use crate::map_animation::{block_ref, NodeAnimation, NodeGraph, NodeTrack};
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
                let mut rotations = Vec::new();
                let mut euler_rotations = Vec::new();
                let mut scales = Vec::new();
                if let Some(Block::TransformData(data)) = block_ref(nif, data_ref) {
                    translations = data.translations.clone();
                    rotations = data.quaternion_keys.clone();
                    euler_rotations = data.xyz_rotations.clone();
                    scales = data.scales.clone();
                }

                tracks.push(NodeTrack {
                    node: target,
                    base_translation,
                    base_rotation,
                    base_scale,
                    translations,
                    rotations,
                    euler_rotations,
                    scales,
                    start_time: controller.base.start_time,
                    stop_time: controller.base.stop_time,
                    frequency: controller.base.frequency,
                    phase: controller.base.phase,
                    cycle_flags: controller.base.flags,
                });
            }
            Block::MultiTargetTransformController(_) => {
                unsupported += 1;
            }
            _ => {}
        }
    }

    if chained > 0 || unsupported > 0 {
        eprintln!(
            "node animation: {} {} chained and {} unsupported controller(s) skipped",
            nif_path.display(),
            chained,
            unsupported
        );
    }
    if tracks.is_empty() {
        return None;
    }

    println!(
        "node animation: {} tracks={} nodes={}",
        nif_path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default(),
        tracks.len(),
        graph.nodes.iter().filter(|&&is_node| is_node).count()
    );

    Some(NodeAnimation {
        parents: graph.parents,
        children: graph.children,
        locals: graph.locals,
        tracks,
    })
}
