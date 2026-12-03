//! Pure NIF queries shared by scene and menu systems (F3.11).

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;
use fiesta_nif::{Block, GeometryData, Nif, TriGeom};

use crate::map_animation::NodeGraph;
use crate::block_ref;
use crate::scene_build::collect_subtree;
use crate::scene_graph::av_matrix;
use crate::texture::TextureRef;

pub fn billboard_ancestor(nif: &Nif, graph: &NodeGraph, node: usize) -> Option<u16> {
    let mut current = Some(node);
    while let Some(index) = current {
        if let Some(Block::BillboardNode(billboard)) = nif.blocks.get(index) {
            return Some(billboard.mode);
        }
        current = graph.parents.get(index).copied().flatten();
    }
    None
}

/// Fiesta stores `FaceLink`, `HairLink`, `HatAcc`, `Eye` and `Mouth` as
/// children of `Bip01 Head` in the set NIF, each with its own authored local
/// transform. Attachment NIFs are modelled in that link's local space, so
/// `head_world * link_local` is the whole binding. This replaces the guessed
/// axis rotation, the 90 degree tilt and the per-asset lifts.
pub fn attachment_link_locals(nif: &Nif) -> HashMap<String, Mat4> {
    let mut out = HashMap::new();
    for block in &nif.blocks {
        let Block::Node(head) = block else {
            continue;
        };
        if head.av.base.name != "Bip01 Head" {
            continue;
        }
        for &child in &head.children {
            let Some(Block::Node(link)) = block_ref(nif, child) else {
                continue;
            };
            if !matches!(
                link.av.base.name.as_str(),
                "FaceLink" | "HairLink" | "HatAcc" | "Eye" | "Mouth"
            ) {
                continue;
            }
            out.insert(link.av.base.name.clone(), av_matrix(&link.av));
        }
    }
    out
}

pub fn parent_world_of(nif: &Nif, target: usize) -> Option<Mat4> {
    fn walk(nif: &Nif, index: usize, parent: Mat4, target: usize) -> Option<Mat4> {
        let Some(Block::Node(node)) = nif.blocks.get(index) else {
            return None;
        };
        let world = parent * av_matrix(&node.av);
        if node
            .children
            .iter()
            .any(|&child| child >= 0 && child as usize == target)
        {
            return Some(world);
        }
        for &child in &node.children {
            if child >= 0 {
                if let Some(found) = walk(nif, child as usize, world, target) {
                    return Some(found);
                }
            }
        }
        None
    }
    nif.roots
        .iter()
        .filter(|&&root| root >= 0)
        .find_map(|&root| walk(nif, root as usize, Mat4::IDENTITY, target))
}

pub fn rot_z_up() -> Quat {
    Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)
}

/// Attachment NIFs name their textures but do not ship the pixels
/// (`1.tga`, `elf-f-hair000.dds`). The set NIF carries the same names as
/// embedded `NiPixelData`, so an external reference resolves to an authored
/// internal texture instead of a missing file or a per-asset override.
pub fn rig_set_texture(rig: &Nif, name: &str, clamp_mode: u32) -> Option<TextureRef> {
    for block in &rig.blocks {
        let Block::SourceTexture(source) = block else {
            continue;
        };
        if source.use_external == 1 || source.pixel_data < 0 {
            continue;
        }
        if source.file_name.eq_ignore_ascii_case(name) {
            return Some(TextureRef::Internal {
                index: source.pixel_data,
                name: source.file_name.clone(),
                clamp_mode,
            });
        }
    }
    None
}

/// True when any geometry in the NIF carries a skin bind.
pub fn has_skinned(nif: &Nif) -> bool {
    nif.blocks.iter().any(|block| match block {
        Block::TriShape(geom) | Block::TriStrips(geom) => geom.skin >= 0,
        _ => false,
    })
}

/// Shape indices active in the authored `NiBoneLODController`.
pub fn active_lod_shapes(nif: &Nif) -> Option<HashSet<i32>> {
    BoneLod::from_nif(nif).map(|lod| lod.active_shapes(lod.default_level))
}

/// Runtime view of a `NiBoneLODController`.
///
/// Gamebryo stores one node group and one shape/skin group per LOD. The
/// authored `lod` field is the default level. The application chooses a level
/// from distance with its own threshold table; `level_for_distance` applies
/// that table without inventing any per-asset distances.
#[derive(Clone, Debug)]
pub struct BoneLod {
    pub node_groups: Vec<Vec<usize>>,
    /// `(shape block, skin instance block)` per level.
    pub shape_groups: Vec<Vec<(i32, i32)>>,
    pub default_level: usize,
}

impl BoneLod {
    pub fn from_nif(nif: &Nif) -> Option<Self> {
        nif.blocks.iter().find_map(|block| match block {
            Block::BoneLodController(controller) => {
                let levels = (controller.num_lods as usize)
                    .max(controller.node_groups.len())
                    .max(controller.shape_groups.len());
                if levels == 0 {
                    return None;
                }
                let node_groups = (0..levels)
                    .map(|level| {
                        controller
                            .node_groups
                            .get(level)
                            .map(|group| {
                                group
                                    .nodes
                                    .iter()
                                    .filter(|&&node| node >= 0)
                                    .map(|&node| node as usize)
                                    .collect()
                            })
                            .unwrap_or_default()
                    })
                    .collect();
                let shape_groups = (0..levels)
                    .map(|level| {
                        controller
                            .shape_groups
                            .get(level)
                            .map(|group| {
                                group
                                    .infos
                                    .iter()
                                    .map(|info| (info.shape, info.skin_instance))
                                    .collect()
                            })
                            .unwrap_or_default()
                    })
                    .collect();
                Some(Self {
                    node_groups,
                    shape_groups,
                    default_level: (controller.lod as usize).min(levels - 1),
                })
            }
            _ => None,
        })
    }

    pub fn level_count(&self) -> usize {
        self.node_groups.len().max(self.shape_groups.len())
    }

    /// Bones that update at `level`. Gamebryo enables the selected node group
    /// and every higher group, exactly as `NiBoneLODController::SetBoneLOD`.
    pub fn bone_updates(&self, level: usize) -> HashSet<usize> {
        self.node_groups
            .iter()
            .skip(level.min(self.level_count()))
            .flat_map(|group| group.iter().copied())
            .collect()
    }

    pub fn active_shapes(&self, level: usize) -> HashSet<i32> {
        self.shape_groups
            .get(level)
            .map(|group| group.iter().map(|(shape, _)| *shape).collect())
            .unwrap_or_default()
    }

    pub fn skin_instance(&self, level: usize, shape: i32) -> Option<i32> {
        self.shape_groups
            .get(level)?
            .iter()
            .find(|(candidate, _)| *candidate == shape)
            .map(|(_, skin)| *skin)
    }

    /// First level whose threshold is `> distance`, using an ascending
    /// threshold table with one entry per transition (`levels - 1`).
    pub fn level_for_distance(&self, distance: f32, thresholds: &[f32]) -> usize {
        let mut selected = 0;
        for (index, threshold) in thresholds
            .iter()
            .take(self.level_count().saturating_sub(1))
            .enumerate()
        {
            if distance >= *threshold {
                selected = index + 1;
            } else {
                break;
            }
        }
        selected
    }
}


/// Set styles embedded in a base set are named `#Hair...`. A `HairInfo` row
/// names the styles it needs; those stay (only their highest `_00` LOD child),
/// every other embedded style is skipped. Styles shipped as `Common/M|F` NIFs
/// never appear here and are loaded through `HairLink` instead.
pub fn hair_skip_set(nif: &Nif, keep: &HashSet<String>) -> HashSet<usize> {
    let mut skip = HashSet::new();
    for (index, block) in nif.blocks.iter().enumerate() {
        let Block::Node(node) = block else {
            continue;
        };
        // Only `#Hair...` style roots; the `Hair..._S00` children are part of
        // the subtree, not independent styles.
        let Some(name) = node.av.base.name.strip_prefix('#') else {
            continue;
        };
        if !name.starts_with("Hair") {
            continue;
        }
        if keep.contains(name) {
            for &child in &node.children {
                if let Some(Block::Node(child_node)) = block_ref(nif, child) {
                    if !child_node.av.base.name.ends_with("00") {
                        collect_subtree(nif, child as usize, &mut skip);
                    }
                }
            }
        } else {
            collect_subtree(nif, index, &mut skip);
        }
    }
    skip
}

/// Shape indices of the `_00` children of the kept `#Hair...` nodes. These
/// are authored per style and must render even when the BoneLOD controller's
/// active shape group excludes them.
pub fn hair_keep_shapes(nif: &Nif, keep: &HashSet<String>) -> HashSet<i32> {
    fn collect(nif: &Nif, index: usize, out: &mut HashSet<i32>) {
        let Some(block) = nif.blocks.get(index) else {
            return;
        };
        if matches!(block, Block::TriShape(_) | Block::TriStrips(_)) {
            out.insert(index as i32);
        }
        if let Block::Node(node) = block {
            for &child in &node.children {
                if child >= 0 {
                    collect(nif, child as usize, out);
                }
            }
        }
    }
    let mut out = HashSet::new();
    for block in &nif.blocks {
        let Block::Node(node) = block else {
            continue;
        };
        // Only the `#Hair...` style roots. Their `Hair..._S00` children also
        // start with "Hair" and must not be treated as separate styles.
        let Some(name) = node.av.base.name.strip_prefix('#') else {
            continue;
        };
        if !name.starts_with("Hair") || !keep.contains(name) {
            continue;
        }
        for &child in &node.children {
            if let Some(Block::Node(child_node)) = block_ref(nif, child) {
                // LOD children are `..._S00`, `..._L00` or `..._00`; only the
                // highest-detail `00` variant of a kept style renders.
                if child_node.av.base.name.ends_with("00") {
                    collect(nif, child as usize, &mut out);
                }
            }
        }
    }
    out
}

pub fn tri_geometry<'a>(
    nif: &'a Nif,
    block: &'a Block,
) -> Option<(
    &'a TriGeom,
    &'a GeometryData,
    Option<&'a [[u16; 3]]>,
    Option<(&'a [u16], &'a [u16])>,
)> {
    match block {
        Block::TriShape(geom) => {
            let Block::TriShapeData(data) = block_ref(nif, geom.data)? else {
                return None;
            };
            Some((geom, &data.geom, Some(data.triangles.as_slice()), None))
        }
        Block::TriStrips(geom) => {
            let Block::TriStripsData(data) = block_ref(nif, geom.data)? else {
                return None;
            };
            Some((
                geom,
                &data.geom,
                None,
                Some((data.strip_lengths.as_slice(), data.points.as_slice())),
            ))
        }
        _ => None,
    }
}

/// Authored node name, billboard-safe.
pub fn node_name(nif: &Nif, index: i32) -> Option<String> {
    if index < 0 {
        return None;
    }
    match nif.blocks.get(index as usize)? {
        Block::Node(node) => Some(node.av.base.name.clone()),
        Block::BillboardNode(node) => Some(node.node.av.base.name.clone()),
        _ => None,
    }
}

/// Whether a block is a particle system.
pub fn is_particle_system(block: &Block) -> bool {
    matches!(block, Block::ParticleSystem(_))
}

pub fn node_children(nif: &Nif, index: usize) -> Option<&[i32]> {
    match nif.blocks.get(index) {
        Some(Block::Node(node)) => Some(&node.children),
        _ => None,
    }
}

/// First node whose authored name matches the predicate.
pub fn find_node(nif: &Nif, mut pred: impl FnMut(&str) -> bool) -> Option<usize> {
    nif.blocks
        .iter()
        .enumerate()
        .find_map(|(index, block)| match block {
            Block::Node(node) if pred(&node.av.base.name) => Some(index),
            _ => None,
        })
}

/// Node index of the first node with this authored name (case-insensitive).
pub fn node_index(nif: &Nif, name: &str) -> Option<usize> {
    find_node(nif, |candidate| candidate.eq_ignore_ascii_case(name))
}

/// Block indices below every node with this authored name.
pub fn subtree_of_named(nif: &Nif, name: &str) -> HashSet<usize> {
    let mut out = HashSet::new();
    for (index, block) in nif.blocks.iter().enumerate() {
        let Block::Node(node) = block else {
            continue;
        };
        if node.av.base.name.eq_ignore_ascii_case(name) {
            collect_subtree(nif, index, &mut out);
        }
    }
    out
}

/// Authored `NiBoneLODController` groups, for the diagnostic trace only.
pub struct LodReport {
    pub active: usize,
    pub node_groups: Vec<Vec<String>>,
    pub shape_groups: Vec<Vec<i32>>,
}

pub fn lod_report(nif: &Nif) -> Option<LodReport> {
    nif.blocks.iter().find_map(|block| match block {
        Block::BoneLodController(controller) => Some(LodReport {
            active: controller.lod as usize,
            node_groups: controller
                .node_groups
                .iter()
                .map(|group| {
                    group
                        .nodes
                        .iter()
                        .filter_map(|&node| match nif.blocks.get(node as usize) {
                            Some(Block::Node(node)) => Some(node.av.base.name.clone()),
                            _ => None,
                        })
                        .collect()
                })
                .collect(),
            shape_groups: controller
                .shape_groups
                .iter()
                .map(|group| group.infos.iter().map(|info| info.shape).collect())
                .collect(),
        }),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiesta_nif::{
        BoneLodController, NifHeader, NodeSet, SkinInfo, SkinInfoSet, TimeController,
        VERSION_20_0_0_4,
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

    fn group(shape: i32, skin: i32) -> SkinInfoSet {
        SkinInfoSet {
            infos: vec![SkinInfo {
                shape,
                skin_instance: skin,
            }],
        }
    }

    #[test]
    fn bone_lod_resolves_levels_and_skins() {
        let nif = test_nif(vec![Block::BoneLodController(BoneLodController {
            base: TimeController::default(),
            lod: 1,
            num_lods: 3,
            num_node_groups: 3,
            node_groups: vec![
                NodeSet { nodes: Vec::new() },
                NodeSet {
                    nodes: vec![7],
                },
                NodeSet {
                    nodes: vec![8, 9],
                },
            ],
            shape_groups: vec![group(5, 12), group(5, 13), group(5, 14)],
            shape_group_refs: Vec::new(),
        })]);
        let lod = BoneLod::from_nif(&nif).expect("bone LOD");
        assert_eq!(lod.level_count(), 3);
        assert_eq!(lod.default_level, 1);
        assert_eq!(lod.skin_instance(0, 5), Some(12));
        assert_eq!(lod.skin_instance(1, 5), Some(13));
        assert_eq!(lod.skin_instance(2, 5), Some(14));
        assert_eq!(lod.skin_instance(2, 6), None);
        assert_eq!(lod.active_shapes(0), HashSet::from([5]));
        assert_eq!(lod.bone_updates(1), HashSet::from([7, 8, 9]));
        assert!(lod.bone_updates(3).is_empty());
    }

    #[test]
    fn bone_lod_distance_table_switches_at_each_threshold() {
        let lod = BoneLod {
            node_groups: vec![Vec::new(), Vec::new(), Vec::new()],
            shape_groups: vec![Vec::new(), Vec::new(), Vec::new()],
            default_level: 0,
        };
        let thresholds = [5.0, 15.0];
        assert_eq!(lod.level_for_distance(4.9, &thresholds), 0);
        assert_eq!(lod.level_for_distance(5.0, &thresholds), 1);
        assert_eq!(lod.level_for_distance(14.9, &thresholds), 1);
        assert_eq!(lod.level_for_distance(15.0, &thresholds), 2);
        assert_eq!(lod.level_for_distance(100.0, &thresholds), 2);
    }
}
