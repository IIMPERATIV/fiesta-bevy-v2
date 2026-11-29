//! Pure NIF queries shared by scene and menu systems (F3.11).

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;
use fiesta_nif::{Block, Nif};

use crate::map_animation::NodeGraph;
use crate::block_ref;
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
    nif.blocks.iter().find_map(|block| match block {
        Block::BoneLodController(controller) => controller
            .shape_groups
            .get(controller.lod as usize)
            .or_else(|| controller.shape_groups.first())
            .map(|group| group.infos.iter().map(|info| info.shape).collect()),
        _ => None,
    })
}
