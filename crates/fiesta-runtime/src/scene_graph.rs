//! NIF node graph and transform-track construction (F3.8).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use bevy::prelude::*;
use fiesta_nif::{
    AvObject, Block, BoolKey, ControllerManager, ControllerSequence, Nif, TransformInterpolator,
};

use crate::map_animation::{
    block_ref, LookAtTrack, NodeAnimation, NodeGraph, NodeTrack, SequenceClip, SequenceManager,
    SequencePlayback, VisTrack,
};
use crate::skin;

pub fn av_matrix(av: &AvObject) -> Mat4 {
    crate::frame::av_matrix(av)
}

pub fn node_parts(block: &Block) -> Option<(&AvObject, &[i32])> {
    match block {
        Block::Node(node) => Some((&node.av, &node.children)),
        Block::BillboardNode(node) => Some((&node.node.av, &node.node.children)),
        Block::LodNode(node) => Some((&node.node.av, &node.node.children)),
        Block::SortAdjustNode(node) => Some((&node.node.av, &node.node.children)),
        Block::RoomGroup(group) => Some((&group.node.av, &group.node.children)),
        Block::Room(room) => Some((&room.node.av, &room.node.children)),
        Block::Portal(portal) => Some((&portal.av, &[])),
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

#[derive(Clone, Copy)]
struct TrackTiming {
    start_time: f32,
    stop_time: f32,
    frequency: f32,
    phase: f32,
    cycle_flags: u16,
}

fn sequence_cycle_flags(cycle_type: u32) -> u16 {
    match cycle_type {
        1 => 0x0002, // reverse / ping-pong
        2 => 0x0004, // clamp
        _ => 0,      // loop
    }
}

fn bspline_base(
    graph: &NodeGraph,
    target: usize,
    interpolator: &fiesta_nif::BSplineCompTransformInterpolator,
) -> (Vec3, Quat, f32) {
    let (static_scale, static_rotation, static_translation) = graph
        .locals
        .get(target)
        .copied()
        .unwrap_or(Mat4::IDENTITY)
        .to_scale_rotation_translation();
    let translation = sane_interpolator_translation(
        Vec3::new(
            interpolator.translation.x,
            interpolator.translation.y,
            interpolator.translation.z,
        ),
        static_translation,
    );
    let scale = sane_interpolator_scale(interpolator.scale, static_scale.x);
    let rotation =
        sane_interpolator_rotation(skin::quat_from_wxyz(interpolator.rotation), static_rotation);
    (translation, rotation, scale)
}

fn bspline_node_track(
    nif: &Nif,
    target: usize,
    base_translation: Vec3,
    base_rotation: Quat,
    base_scale: f32,
    interpolator: &fiesta_nif::BSplineCompTransformInterpolator,
    timing: TrackTiming,
) -> NodeTrack {
    NodeTrack {
        node: target,
        base_translation,
        base_rotation,
        base_scale,
        bspline: crate::bspline::Transform::from_blocks(nif, interpolator),
        path: None,
        translations: Vec::new(),
        translation_interpolation: 1,
        rotations: Vec::new(),
        rotation_interpolation: 1,
        euler_rotations: Vec::new(),
        euler_interpolations: [1; 3],
        scales: Vec::new(),
        scale_interpolation: 1,
        start_time: timing.start_time,
        stop_time: timing.stop_time,
        frequency: timing.frequency,
        phase: timing.phase,
        cycle_flags: timing.cycle_flags,
    }
}

fn transform_base(
    graph: &NodeGraph,
    target: usize,
    interpolator: &TransformInterpolator,
) -> (Vec3, Quat, f32) {
    // Some Fiesta controllers store FLT_MAX sentinels in the interpolator's
    // static transform when only one channel is animated (sea.nif is the
    // known case). Fall back per channel to the target node's static
    // transform instead of collapsing the mesh.
    let (static_scale, static_rotation, static_translation) = graph
        .locals
        .get(target)
        .copied()
        .unwrap_or(Mat4::IDENTITY)
        .to_scale_rotation_translation();
    let translation = sane_interpolator_translation(
        Vec3::new(
            interpolator.translation.x,
            interpolator.translation.y,
            interpolator.translation.z,
        ),
        static_translation,
    );
    let scale = sane_interpolator_scale(interpolator.scale, static_scale.x);
    let rotation =
        sane_interpolator_rotation(skin::quat_from_wxyz(interpolator.rotation), static_rotation);
    (translation, rotation, scale)
}

fn node_track(
    nif: &Nif,
    target: usize,
    base_translation: Vec3,
    base_rotation: Quat,
    base_scale: f32,
    data_ref: i32,
    timing: TrackTiming,
) -> NodeTrack {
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
    NodeTrack {
        node: target,
        base_translation,
        base_rotation,
        base_scale,
        bspline: None,
        path: None,
        translations,
        translation_interpolation,
        rotations,
        rotation_interpolation,
        euler_rotations,
        euler_interpolations,
        scales,
        scale_interpolation,
        start_time: timing.start_time,
        stop_time: timing.stop_time,
        frequency: timing.frequency,
        phase: timing.phase,
        cycle_flags: timing.cycle_flags,
    }
}

fn path_node_track(
    nif: &Nif,
    target: usize,
    base_translation: Vec3,
    base_rotation: Quat,
    base_scale: f32,
    interpolator: &fiesta_nif::PathInterpolator,
    timing: TrackTiming,
) -> Option<NodeTrack> {
    Some(NodeTrack {
        node: target,
        base_translation,
        base_rotation,
        base_scale,
        bspline: None,
        path: Some(crate::path::Path::from_blocks(nif, interpolator)?),
        translations: Vec::new(),
        translation_interpolation: 1,
        rotations: Vec::new(),
        rotation_interpolation: 1,
        euler_rotations: Vec::new(),
        euler_interpolations: [1; 3],
        scales: Vec::new(),
        scale_interpolation: 1,
        start_time: timing.start_time,
        stop_time: timing.stop_time,
        frequency: timing.frequency,
        phase: timing.phase,
        cycle_flags: timing.cycle_flags,
    })
}

fn sequence_node_map(
    nif: &Nif,
    graph: &NodeGraph,
    manager: &ControllerManager,
) -> HashMap<String, usize> {
    let mut names = HashMap::new();
    if let Some(Block::AvObjectPalette(palette)) = block_ref(nif, manager.object_palette) {
        for (name, object) in &palette.objects {
            if *object >= 0 && graph.nodes.get(*object as usize).copied().unwrap_or(false) {
                names.insert(name.clone(), *object as usize);
            }
        }
    }
    // Some exports omit or truncate the manager palette. The node names are
    // authoritative, so fill any missing name from the graph.
    for (index, block) in nif.blocks.iter().enumerate() {
        if !graph.nodes.get(index).copied().unwrap_or(false) {
            continue;
        }
        if let Some((av, _)) = node_parts(block) {
            if !av.base.name.is_empty() {
                names.entry(av.base.name.clone()).or_insert(index);
            }
        }
    }
    names
}

fn sequence_clip(
    nif: &Nif,
    graph: &NodeGraph,
    names: &HashMap<String, usize>,
    sequence: &ControllerSequence,
) -> (SequenceClip, usize, usize) {
    let palette = match block_ref(nif, sequence.string_palette) {
        Some(Block::StringPalette(palette)) => palette.palette.as_str(),
        _ => "",
    };
    let timing = TrackTiming {
        start_time: sequence.start_time,
        stop_time: sequence.stop_time,
        // Sequence frequency is applied by the playback, so the tracks wrap
        // in authored sequence time and stay independent of scene time.
        frequency: 1.0,
        phase: 0.0,
        cycle_flags: sequence_cycle_flags(sequence.cycle_type),
    };

    let mut tracks = Vec::new();
    let mut visibility = Vec::new();
    let mut transform_nodes = HashSet::new();
    let mut visibility_nodes = HashSet::new();
    let deferred_bspline = 0usize;
    let mut controlled_blocks = 0usize;
    for controlled in &sequence.controlled_blocks {
        controlled_blocks += 1;
        let node_name = skin::palette_string(palette, controlled.node_name_offset);
        let Some(&node) = names.get(node_name) else {
            continue;
        };
        match block_ref(nif, controlled.interpolator) {
            Some(Block::TransformInterpolator(interpolator)) => {
                if !transform_nodes.insert(node) {
                    continue;
                }
                let (translation, rotation, scale) = transform_base(graph, node, interpolator);
                tracks.push(node_track(
                    nif,
                    node,
                    translation,
                    rotation,
                    scale,
                    interpolator.data,
                    timing,
                ));
            }
            Some(Block::BSplineCompTransformInterpolator(interpolator)) => {
                if !transform_nodes.insert(node) {
                    continue;
                }
                let (translation, rotation, scale) = bspline_base(graph, node, interpolator);
                tracks.push(bspline_node_track(
                    nif,
                    node,
                    translation,
                    rotation,
                    scale,
                    interpolator,
                    timing,
                ));
            }
            Some(Block::PathInterpolator(interpolator)) => {
                if !transform_nodes.insert(node) {
                    continue;
                }
                let (scale, rotation, translation) = graph
                    .locals
                    .get(node)
                    .copied()
                    .unwrap_or(Mat4::IDENTITY)
                    .to_scale_rotation_translation();
                if let Some(track) = path_node_track(
                    nif,
                    node,
                    translation,
                    rotation,
                    scale.x,
                    interpolator,
                    timing,
                ) {
                    tracks.push(track);
                }
            }
            Some(Block::BoolInterpolator(interpolator)) => {
                let is_vis = matches!(
                    block_ref(nif, controlled.controller),
                    Some(Block::VisController(_))
                ) || skin::palette_string(palette, controlled.controller_type_offset)
                    .contains("Vis");
                if !is_vis || !visibility_nodes.insert(node) {
                    continue;
                }
                let keys = match block_ref(nif, interpolator.data) {
                    Some(Block::BoolData(data)) => data.keys.clone(),
                    _ => vec![BoolKey {
                        time: sequence.start_time,
                        value: interpolator.value,
                        forward: None,
                        backward: None,
                        tbc: None,
                    }],
                };
                visibility.push(VisTrack {
                    node,
                    keys,
                    start_time: sequence.start_time,
                    stop_time: sequence.stop_time,
                    frequency: 1.0,
                    phase: 0.0,
                    cycle_flags: timing.cycle_flags,
                    timeline: interpolator.timeline,
                });
            }
            _ => {}
        }
    }

    let text_keys = match block_ref(nif, sequence.text_keys) {
        Some(Block::TextKeyExtra(extra)) => extra.keys.clone(),
        _ => Vec::new(),
    };
    let accum_root = names.get(&sequence.accum_root_name).copied();
    (
        SequenceClip {
            name: sequence.name.clone(),
            weight: sequence.weight,
            cycle_type: sequence.cycle_type,
            frequency: sequence.frequency,
            start_time: sequence.start_time,
            stop_time: sequence.stop_time,
            tracks,
            visibility,
            text_keys,
            accum_root,
        },
        deferred_bspline,
        controlled_blocks,
    )
}

fn default_sequence_clip(clips: &[SequenceClip]) -> Option<usize> {
    for wanted in ["stand", "idle"] {
        if let Some(index) = clips
            .iter()
            .position(|clip| clip.name.eq_ignore_ascii_case(wanted) && !clip.tracks.is_empty())
        {
            return Some(index);
        }
    }
    if let Some(index) = clips.iter().position(|clip| !clip.tracks.is_empty()) {
        return Some(index);
    }
    (!clips.is_empty()).then_some(0)
}

fn build_sequence_managers(nif: &Nif, graph: &NodeGraph) -> (Vec<SequenceManager>, usize, usize) {
    let mut managers = Vec::new();
    let mut controlled_blocks = 0usize;
    let mut deferred_bspline = 0usize;
    for block in &nif.blocks {
        let Block::ControllerManager(manager) = block else {
            continue;
        };
        let names = sequence_node_map(nif, graph, manager);
        let mut clips = Vec::new();
        for &sequence_ref in &manager.sequences {
            let Some(Block::ControllerSequence(sequence)) = block_ref(nif, sequence_ref) else {
                continue;
            };
            let (clip, deferred, blocks) = sequence_clip(nif, graph, &names, sequence);
            controlled_blocks += blocks;
            deferred_bspline += deferred;
            clips.push(clip);
        }
        let default_clip = default_sequence_clip(&clips);
        managers.push(SequenceManager {
            target: manager.base.target.max(0) as usize,
            cumulative: manager.cumulative,
            clips,
            default_clip,
        });
    }
    (managers, controlled_blocks, deferred_bspline)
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

pub fn collect_node_graph(nif: &Nif, index: usize, parent: Option<usize>, graph: &mut NodeGraph) {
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
            // Geometry, lights, cameras and texture effects are AV-object
            // leaves. Keep them in the child list so visibility propagation
            // and the `NiVisController` override reach them too.
            graph.parents[child] = Some(index);
            graph.children[index].push(child);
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
    let mut managed_loose = 0usize;
    let (managers, sequence_blocks, deferred_bspline) = build_sequence_managers(nif, &graph);
    let managed = !managers.is_empty();

    for block in &nif.blocks {
        match block {
            Block::TransformController(controller) | Block::KeyframeController(controller) => {
                if managed {
                    managed_loose += 1;
                    continue;
                }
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
                        let (static_scale, _, static_translation) = nif
                            .blocks
                            .get(target)
                            .and_then(node_parts)
                            .map(|(av, _)| av_matrix(av).to_scale_rotation_translation())
                            .unwrap_or((Vec3::ONE, Quat::IDENTITY, Vec3::ZERO));
                        let (base_translation, translations) = point3_keys(
                            nif,
                            look_at.translation_interpolator,
                            sane_interpolator_translation(
                                Vec3::new(
                                    look_at.translation.x,
                                    look_at.translation.y,
                                    look_at.translation.z,
                                ),
                                static_translation,
                            ),
                        );
                        let base_translation =
                            sane_interpolator_translation(base_translation, static_translation);
                        let (base_scale, scales) =
                            float_keys(nif, look_at.scale_interpolator, static_scale.x);
                        let base_scale = sane_interpolator_scale(base_scale, static_scale.x);
                        let (roll_base, roll) = float_keys(nif, look_at.roll_interpolator, 0.0);
                        look_ats.push(LookAtTrack {
                            node: target,
                            target: look_at.look_at as usize,
                            base_translation,
                            translations,
                            flags: look_at.flags,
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
                        let (static_scale, static_rotation, static_translation) = nif
                            .blocks
                            .get(target)
                            .and_then(node_parts)
                            .map(|(av, _)| av_matrix(av).to_scale_rotation_translation())
                            .unwrap_or((Vec3::ONE, Quat::IDENTITY, Vec3::ZERO));
                        let timing = TrackTiming {
                            start_time: controller.base.start_time,
                            stop_time: controller.base.stop_time,
                            frequency: controller.base.frequency,
                            phase: controller.base.phase,
                            cycle_flags: controller.base.flags,
                        };
                        if let Some(track) = path_node_track(
                            nif,
                            target,
                            static_translation,
                            static_rotation,
                            static_scale.x,
                            path,
                            timing,
                        ) {
                            tracks.push(track);
                        } else {
                            unsupported += 1;
                        }
                        continue;
                    }
                }

                let timing = TrackTiming {
                    start_time: controller.base.start_time,
                    stop_time: controller.base.stop_time,
                    frequency: controller.base.frequency,
                    phase: controller.base.phase,
                    cycle_flags: controller.base.flags,
                };
                if legacy_keyframe {
                    let Some((av, _)) = nif.blocks.get(target).and_then(node_parts) else {
                        unsupported += 1;
                        continue;
                    };
                    let (scale, rotation, translation) =
                        av_matrix(av).to_scale_rotation_translation();
                    tracks.push(node_track(
                        nif,
                        target,
                        translation,
                        rotation,
                        scale.x,
                        controller.interpolator,
                        timing,
                    ));
                } else {
                    let interpolator = match block_ref(nif, controller.interpolator) {
                        Some(Block::TransformInterpolator(interpolator)) => interpolator,
                        Some(Block::BSplineCompTransformInterpolator(interpolator)) => {
                            let (translation, rotation, scale) =
                                bspline_base(&graph, target, interpolator);
                            tracks.push(bspline_node_track(
                                nif,
                                target,
                                translation,
                                rotation,
                                scale,
                                interpolator,
                                timing,
                            ));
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
                    let (translation, rotation, scale) =
                        transform_base(&graph, target, interpolator);
                    tracks.push(node_track(
                        nif,
                        target,
                        translation,
                        rotation,
                        scale,
                        interpolator.data,
                        timing,
                    ));
                }
            }
            Block::VisController(controller) => {
                if managed {
                    managed_loose += 1;
                    continue;
                }
                let target = controller.base.target;
                if target < 0 || !graph.nodes.get(target as usize).copied().unwrap_or(false) {
                    unsupported += 1;
                    continue;
                }
                let (keys, timeline) = match block_ref(nif, controller.interpolator) {
                    Some(Block::BoolInterpolator(interpolator)) => (
                        match block_ref(nif, interpolator.data) {
                            Some(Block::BoolData(data)) => data.keys.clone(),
                            _ => Vec::new(),
                        },
                        interpolator.timeline,
                    ),
                    _ => (Vec::new(), false),
                };
                visibility.push(VisTrack {
                    node: target as usize,
                    keys,
                    start_time: controller.base.start_time,
                    stop_time: controller.base.stop_time,
                    frequency: controller.base.frequency,
                    phase: controller.base.phase,
                    cycle_flags: controller.base.flags,
                    timeline,
                });
            }
            Block::MultiTargetTransformController(controller) => {
                if managed {
                    managed_loose += 1;
                    continue;
                }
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
                            && graph.nodes.get(**target as usize).copied().unwrap_or(false)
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

    if tracks.is_empty() && look_ats.is_empty() && visibility.is_empty() && managers.is_empty() {
        return None;
    }

    let default_playback: Vec<SequencePlayback> = managers
        .iter()
        .enumerate()
        .filter_map(|(manager, set)| {
            set.default_clip
                .map(|clip| SequencePlayback::new(manager, clip, 0.0))
        })
        .collect();
    let sequence_clips: usize = managers.iter().map(|set| set.clips.len()).sum();

    println!(
        "node animation: {} tracks={} look_at={} vis={} seq_managers={} seq_clips={} managed_loose={} seq_blocks={} deferred_bspline={} nodes={}",
        nif_path
            .file_name()
            .map(|name| name.to_string_lossy())
            .unwrap_or_default(),
        tracks.len(),
        look_ats.len(),
        visibility.len(),
        managers.len(),
        sequence_clips,
        managed_loose,
        sequence_blocks,
        deferred_bspline,
        graph.nodes.iter().filter(|&&is_node| is_node).count()
    );

    let base_hidden = graph
        .locals
        .iter()
        .enumerate()
        .map(|(index, _)| crate::nif_query::authored_hidden(nif, index))
        .collect();

    Some(NodeAnimation {
        parents: graph.parents,
        children: graph.children,
        locals: graph.locals,
        tracks,
        look_ats,
        visibility,
        managers,
        default_playback,
        base_hidden,
    })
}

/// Translation keys of a `NiPoint3Interpolator` (rail).
fn point3_keys(nif: &Nif, interpolator: i32, fallback: Vec3) -> (Vec3, Vec<fiesta_nif::Vec3Key>) {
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
fn float_keys(nif: &Nif, interpolator: i32, fallback: f32) -> (f32, Vec<fiesta_nif::FloatKey>) {
    let Some(Block::FloatInterpolator(interpolator)) = block_ref(nif, interpolator) else {
        return (fallback, Vec::new());
    };
    let keys = match block_ref(nif, interpolator.data) {
        Some(Block::FloatData(data)) => data.keys.clone(),
        _ => Vec::new(),
    };
    (interpolator.value, keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiesta_nif::{
        AvObjectPalette, BoolData, BoolInterpolator, BoolKey, ControlledBlock, ControllerManager,
        ControllerSequence, FloatData, FloatKey, KeyframeData, MultiTargetTransformController,
        NifHeader, Node, ObjectNet, PathInterpolator, PosData, StringPalette, TextKey,
        TextKeyExtra, TimeController, TransformController, TransformInterpolator, Vec3Key,
        VisController, VERSION_20_0_0_4,
    };

    fn test_nif(blocks: Vec<Block>) -> Nif {
        let count = blocks.len();
        Nif {
            header: NifHeader {
                magic: "Gamebryo File Format".to_string(),
                version: VERSION_20_0_0_4,
                legacy: false,
                legacy_101: false,
                endian: 1,
                user_version: 0,
                num_blocks: count as u32,
                block_types: Vec::new(),
                block_type_index: Vec::new(),
                groups: Vec::new(),
                header_len: 0,
            },
            blocks,
            block_offsets: vec![0; count],
            footer: Vec::new(),
            roots: vec![0],
        }
    }

    fn node(name: &str, children: Vec<i32>) -> Block {
        Block::Node(Node {
            av: AvObject {
                base: ObjectNet {
                    name: name.to_string(),
                    ..Default::default()
                },
                scale: 1.0,
                ..Default::default()
            },
            children,
            effects: Vec::new(),
        })
    }

    fn translation_data(keys: &[(f32, f32)]) -> Block {
        Block::TransformData(KeyframeData {
            translation_type: 1,
            translations: keys
                .iter()
                .map(|&(time, x)| Vec3Key {
                    time,
                    value: fiesta_nif::Vec3 { x, y: 0.0, z: 0.0 },
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        })
    }

    fn transform_interpolator(data: i32) -> Block {
        Block::TransformInterpolator(TransformInterpolator {
            translation: fiesta_nif::Vec3::default(),
            rotation: [1.0, 0.0, 0.0, 0.0],
            scale: 1.0,
            data,
        })
    }

    fn text_keys(keys: &[(f32, &str)]) -> Block {
        Block::TextKeyExtra(TextKeyExtra {
            name: String::new(),
            keys: keys
                .iter()
                .map(|&(time, value)| TextKey {
                    time,
                    value: value.to_string(),
                })
                .collect(),
        })
    }

    fn sequence(name: &str, interpolator: i32, text_keys: i32, cycle_type: u32) -> Block {
        Block::ControllerSequence(ControllerSequence {
            name: name.to_string(),
            controlled_blocks: vec![ControlledBlock {
                interpolator,
                controller: 12,
                string_palette: 6,
                node_name_offset: 0,
                controller_type_offset: 5,
                ..Default::default()
            }],
            weight: 1.0,
            text_keys,
            cycle_type,
            frequency: 1.0,
            start_time: 0.0,
            stop_time: 10.0,
            manager: 2,
            accum_root_name: String::new(),
            string_palette: 6,
            ..Default::default()
        })
    }

    /// Two clips ("stand" and "attack") plus a loose controller that would
    /// move the same bone to x=100 if managed NIFs still played loose tracks.
    fn managed_nif() -> Nif {
        test_nif(vec![
            node("Root", vec![1]),    // 0
            node("Bone", Vec::new()), // 1
            Block::ControllerManager(ControllerManager {
                // 2
                base: TimeController {
                    target: 0,
                    ..Default::default()
                },
                cumulative: true,
                sequences: vec![3, 7],
                object_palette: 15,
            }),
            sequence("stand", 4, 10, 2),                   // 3
            transform_interpolator(5),                     // 4
            translation_data(&[(0.0, 0.0), (10.0, 10.0)]), // 5
            Block::StringPalette(StringPalette {
                // 6
                palette: "Bone\0NiTransformController\0".to_string(),
                length: 29,
            }),
            sequence("attack", 8, 11, 2),                   // 7
            transform_interpolator(9),                      // 8
            translation_data(&[(0.0, 0.0), (10.0, -10.0)]), // 9
            text_keys(&[(0.0, "start"), (4.0, "Hit"), (10.0, "end")]), // 10
            text_keys(&[(0.0, "start"), (10.0, "end")]),    // 11
            Block::TransformController(TransformController {
                // 12
                base: TimeController {
                    target: 1,
                    flags: 0x0004,
                    frequency: 1.0,
                    start_time: 0.0,
                    stop_time: 10.0,
                    ..Default::default()
                },
                interpolator: 13,
            }),
            transform_interpolator(14),                       // 13
            translation_data(&[(0.0, 100.0), (10.0, 100.0)]), // 14
            Block::AvObjectPalette(AvObjectPalette {
                // 15
                scene: 0,
                objects: vec![("Bone".to_string(), 1)],
            }),
        ])
    }

    fn animation() -> NodeAnimation {
        let nif = managed_nif();
        let graph = build_node_graph(&nif);
        build_node_animation(&nif, Path::new("managed.nif"), graph).expect("managed animation")
    }

    fn bone_x(worlds: &[Mat4]) -> f32 {
        worlds[1].w_axis.x
    }

    #[test]
    fn real_hidden_target_vis_controller_shows_the_child_geometry() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping vis-controller fixture");
            return;
        };
        let path = std::path::PathBuf::from(&root).join("reseffect/Flourish.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping vis-controller fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("Flourish parses");
        let graph = build_node_graph(&nif);
        let animation =
            build_node_animation(&nif, &path, graph).expect("Flourish has an animation");
        let track = animation
            .visibility
            .iter()
            .find(|track| {
                crate::nif_query::authored_hidden(&nif, track.node)
                    && track.keys.iter().any(|key| key.value == 0)
                    && track.keys.iter().any(|key| key.value != 0)
            })
            .expect("Flourish has a hidden visibility-controller target");
        let hidden_time = track
            .keys
            .iter()
            .find(|key| key.value == 0)
            .expect("hidden key")
            .time;
        let visible_time = track
            .keys
            .iter()
            .find(|key| key.value != 0)
            .expect("visible key")
            .time;
        let shape = animation
            .children
            .get(track.node)
            .and_then(|children| {
                children.iter().copied().find(|&index| {
                    matches!(
                        nif.blocks.get(index),
                        Some(Block::TriStrips(_) | Block::TriShape(_))
                    )
                })
            })
            .expect("the hidden target has a child geometry");
        assert!(
            !animation.visible(hidden_time)[shape],
            "the child geometry starts hidden"
        );
        assert!(
            animation.visible(visible_time)[shape],
            "the visibility controller shows the child geometry"
        );
    }

    #[test]
    fn nif_bspline_transform_builds_a_sampling_track() {
        let nif = test_nif(vec![
            node("Root", vec![1]),
            node("Bone", Vec::new()),
            Block::BSplineData(fiesta_nif::BSplineData {
                float_control_points: Vec::new(),
                compact_control_points: vec![0, 0, 0, 32767, 0, 0, 0, 0, 0, 0, 0, 0],
            }),
            Block::BSplineBasisData(fiesta_nif::BSplineBasisData {
                num_control_points: 4,
            }),
            Block::BSplineCompTransformInterpolator(fiesta_nif::BSplineCompTransformInterpolator {
                start_time: 0.0,
                stop_time: 1.0,
                spline_data: 2,
                basis_data: 3,
                translation: fiesta_nif::Vec3::default(),
                rotation: [1.0, 0.0, 0.0, 0.0],
                scale: 1.0,
                translation_handle: 0,
                rotation_handle: 0xFFFF,
                scale_handle: 0xFFFF,
                translation_offset: 0.0,
                translation_half_range: 10.0,
                ..Default::default()
            }),
            Block::TransformController(TransformController {
                base: TimeController {
                    target: 1,
                    flags: 0x0004,
                    frequency: 1.0,
                    start_time: 0.0,
                    stop_time: 1.0,
                    ..Default::default()
                },
                interpolator: 4,
            }),
        ]);
        let graph = build_node_graph(&nif);
        let animation =
            build_node_animation(&nif, Path::new("bspline.nif"), graph).expect("bspline animation");
        let track = animation.tracks.first().expect("bspline track");
        assert!(track.bspline.is_some(), "BSpline track was not built");
        let first = track.sample(0.0).w_axis.x;
        let middle = track.sample(0.5).w_axis.x;
        assert!((first - middle).abs() > 1e-4, "{first} {middle}");
    }

    #[test]
    fn multi_target_controller_copies_the_base_track_to_extra_nodes() {
        let nif = test_nif(vec![
            node("Root", vec![1, 2, 3]),
            node("Base", Vec::new()),
            node("ExtraA", Vec::new()),
            node("ExtraB", Vec::new()),
            transform_interpolator(5),
            translation_data(&[(0.0, 1.0), (1.0, 6.0)]),
            Block::TransformController(TransformController {
                base: TimeController {
                    target: 1,
                    flags: 0x0004,
                    frequency: 1.0,
                    start_time: 0.0,
                    stop_time: 1.0,
                    ..Default::default()
                },
                interpolator: 4,
            }),
            Block::MultiTargetTransformController(MultiTargetTransformController {
                base: TimeController {
                    target: 1,
                    ..Default::default()
                },
                extra_targets: vec![2, 3],
            }),
        ]);
        let graph = build_node_graph(&nif);
        let animation =
            build_node_animation(&nif, Path::new("multi.nif"), graph).expect("animation");
        let tracks = &animation.tracks;
        assert_eq!(tracks.len(), 3);
        for node in [1, 2, 3] {
            let track = tracks
                .iter()
                .find(|track| track.node == node)
                .expect("target track");
            assert!(track.sample(0.5).w_axis.x > 3.0);
        }
    }

    #[test]
    fn nif_path_follow_builds_a_rotating_track() {
        let nif = test_nif(vec![
            node("Root", vec![1]),
            node("Mover", Vec::new()),
            Block::PosData(PosData {
                interpolation: 1,
                keys: vec![
                    Vec3Key {
                        time: 0.0,
                        value: fiesta_nif::Vec3 {
                            x: 0.0,
                            y: 0.0,
                            z: 0.0,
                        },
                        ..Default::default()
                    },
                    Vec3Key {
                        time: 1.0,
                        value: fiesta_nif::Vec3 {
                            x: 10.0,
                            y: 0.0,
                            z: 0.0,
                        },
                        ..Default::default()
                    },
                ],
            }),
            Block::FloatData(FloatData {
                interpolation: 1,
                keys: vec![
                    FloatKey {
                        time: 0.0,
                        value: 0.0,
                        ..Default::default()
                    },
                    FloatKey {
                        time: 1.0,
                        value: 1.0,
                        ..Default::default()
                    },
                ],
            }),
            Block::PathInterpolator(PathInterpolator {
                flags: 0x0022,
                bank_dir: 1,
                max_bank_angle: 0.0,
                smoothing: 0.0,
                follow_axis: 0,
                path_data: 2,
                percent_data: 3,
            }),
            Block::TransformController(TransformController {
                base: TimeController {
                    target: 1,
                    flags: 0x0004,
                    frequency: 1.0,
                    start_time: 0.0,
                    stop_time: 1.0,
                    ..Default::default()
                },
                interpolator: 4,
            }),
        ]);
        let graph = build_node_graph(&nif);
        let animation =
            build_node_animation(&nif, Path::new("path.nif"), graph).expect("path animation");
        let track = animation.tracks.first().expect("path track");
        assert!(track.path.is_some(), "path track was not built");
        assert!((track.sample(0.5).w_axis.x - 5.0).abs() < 1.0e-4);
        let rotation = track.sample(0.5).to_scale_rotation_translation().1;
        assert!((rotation * Vec3::X - Vec3::X).length() < 1.0e-4);
    }

    fn client_file(relative: &str) -> Option<std::path::PathBuf> {
        let root = std::env::var("FIESTA_CLIENT_DIR").ok()?;
        let path = std::path::PathBuf::from(root).join(relative);
        path.is_file().then_some(path)
    }

    #[test]
    fn real_path_nif_builds_finite_follow_tracks() {
        let Some(path) = client_file("reschar/ArenaCrystal/ArenaCrystal.nif") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping path NIF test");
            return;
        };
        let data = std::fs::read(&path).expect("path NIF");
        let nif = fiesta_nif::parse(&data).expect("parse path NIF");
        let graph = build_node_graph(&nif);
        let animation = build_node_animation(&nif, &path, graph).expect("path animation");
        assert!(
            animation.tracks.iter().any(|track| track.path.is_some()),
            "no NiPathInterpolator track was built"
        );
        for time in [0.0, 0.25, 0.5, 0.75, 1.0] {
            for world in animation.worlds(time) {
                assert!(world.is_finite(), "path pose at {time}s is not finite");
            }
        }
    }

    #[test]
    fn real_look_at_nif_builds_finite_aim_tracks() {
        let Some(path) = client_file("resmap/field/Eld/H_AIRDOLL.nif") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping look-at NIF test");
            return;
        };
        let data = std::fs::read(&path).expect("look-at NIF");
        let nif = fiesta_nif::parse(&data).expect("parse look-at NIF");
        let graph = build_node_graph(&nif);
        let animation = build_node_animation(&nif, &path, graph).expect("look-at animation");
        assert!(
            !animation.look_ats.is_empty(),
            "no NiLookAtInterpolator track was built"
        );
        for world in animation.worlds(1.0) {
            assert!(world.is_finite(), "look-at pose is not finite");
        }
    }

    #[test]
    fn managed_nif_plays_only_selected_sequence() {
        let animation = animation();
        assert!(
            animation.tracks.is_empty(),
            "loose controllers stay suppressed"
        );
        assert_eq!(animation.managers.len(), 1);
        assert_eq!(animation.managers[0].clips.len(), 2);

        let stand = animation.worlds(5.0);
        assert!((bone_x(&stand) - 5.0).abs() < 1e-4);
        assert!(
            (bone_x(&stand) - 100.0).abs() > 1.0,
            "the loose x=100 controller must not play"
        );

        let attack = animation.worlds_with(5.0, &[SequencePlayback::new(0, 1, 0.0)]);
        assert!((bone_x(&attack) + 5.0).abs() < 1e-4);

        let half = animation.worlds_with(5.0, &[SequencePlayback::new(0, 0, 0.0).with_weight(0.5)]);
        assert!((bone_x(&half) - 2.5).abs() < 1e-4);
    }

    #[test]
    fn bool_timeline_interpolator_reaches_the_vis_track() {
        let nif = test_nif(vec![
            node("Root", vec![1]),
            node("Child", Vec::new()),
            Block::VisController(VisController {
                base: TimeController {
                    target: 1,
                    frequency: 1.0,
                    start_time: 0.0,
                    stop_time: 10.0,
                    ..Default::default()
                },
                interpolator: 3,
            }),
            Block::BoolInterpolator(BoolInterpolator {
                value: 1,
                data: 4,
                timeline: true,
            }),
            Block::BoolData(BoolData {
                keys: vec![
                    BoolKey {
                        time: 0.0,
                        value: 1,
                        ..Default::default()
                    },
                    BoolKey {
                        time: 5.0,
                        value: 0,
                        ..Default::default()
                    },
                ],
            }),
        ]);
        let graph = build_node_graph(&nif);
        let animation =
            build_node_animation(&nif, Path::new("timeline.nif"), graph).expect("animation");
        let track = animation
            .visibility
            .iter()
            .find(|track| track.node == 1)
            .expect("vis track");
        assert!(track.timeline, "NiBoolTimelineInterpolator flag");
        assert_eq!(track.keys.len(), 2);
        assert!(animation.visible(0.0)[1]);
        assert!(!animation.visible(6.0)[1]);
    }

    #[test]
    fn only_the_first_playback_per_manager_is_applied() {
        let animation = animation();
        let stand = SequencePlayback::new(0, 0, 0.0);
        let attack = SequencePlayback::new(0, 1, 0.0);
        let worlds = animation.worlds_with(10.0, &[stand, attack]);
        assert!(
            (bone_x(&worlds) - 10.0).abs() < 1.0e-4,
            "the first playback owns the manager"
        );
        let worlds = animation.worlds_with(10.0, &[attack, stand]);
        assert!(
            (bone_x(&worlds) + 10.0).abs() < 1.0e-4,
            "a later playback for the same manager is ignored"
        );
    }

    #[test]
    fn sequence_clamp_holds_the_last_authored_frame() {
        let animation = animation();
        let late = animation.worlds(20.0);
        assert!((bone_x(&late) - 10.0).abs() < 1e-4);
    }

    #[test]
    fn sequence_fade_blends_two_clips() {
        let animation = animation();
        let fade = SequencePlayback::new(0, 1, 0.0).with_fade(0, 2.0);
        let middle = animation.worlds_with(1.0, &[fade]);
        assert!((bone_x(&middle)).abs() < 1e-4);
        let end = animation.worlds_with(2.0, &[fade]);
        assert!((bone_x(&end) + 2.0).abs() < 1e-4);
    }

    #[test]
    fn text_keys_fire_at_authored_times() {
        let animation = animation();
        let playback = SequencePlayback::new(0, 0, 10.0);
        let events = animation.text_events(&playback, 10.0, 15.0);
        let seen: Vec<(f32, &str)> = events
            .iter()
            .map(|event| (event.time, event.value.as_str()))
            .collect();
        assert_eq!(seen, vec![(10.0, "start"), (14.0, "Hit")]);
    }

    #[test]
    fn manager_trace_reports_clip_weight_and_text_events() {
        let animation = animation();
        let playback = SequencePlayback::new(0, 0, 0.0);
        let trace = animation.manager_trace(&[playback], 0.0, 5.0);
        assert_eq!(trace.len(), 1);
        assert!(trace[0].contains("clip='stand'"), "{}", trace[0]);
        assert!(trace[0].contains("weight=1.000"), "{}", trace[0]);
        assert!(trace[0].contains("cumulative=true"), "{}", trace[0]);
        assert!(trace[0].contains("start"), "{}", trace[0]);
    }

    #[test]
    fn corpus_managed_character_selects_an_idle_sequence() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping managed character test");
            return;
        };
        let path = Path::new(&root).join("reschar/EglackMad/EglackMad.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!(
                "{} missing: skipping managed character test",
                path.display()
            );
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("EglackMad parses");
        let graph = build_node_graph(&nif);
        let animation = build_node_animation(&nif, &path, graph).expect("managed animation");
        let manager = &animation.managers[0];
        assert_eq!(manager.clips.len(), 14);
        let default = manager.default_clip.expect("default clip");
        assert_eq!(manager.clips[default].name, "Stand");
        let attack = manager
            .clips
            .iter()
            .position(|clip| clip.name == "Attack")
            .expect("Attack clip");
        let stand_worlds = animation.worlds(1.0);
        let attack_worlds = animation.worlds_with(1.0, &[SequencePlayback::new(0, attack, 0.0)]);
        let mut max_delta = 0.0f32;
        let mut changed_node = None;
        for track in &manager.clips[default].tracks {
            let stand = stand_worlds[track.node].w_axis.truncate();
            let attack = attack_worlds[track.node].w_axis.truncate();
            let delta = (stand - attack).length();
            if delta > max_delta {
                max_delta = delta;
                changed_node = Some(track.node);
            }
        }
        assert!(
            max_delta > 1e-3,
            "selected sequence changed no node (closest node: {changed_node:?}, delta {max_delta})"
        );
    }
}
