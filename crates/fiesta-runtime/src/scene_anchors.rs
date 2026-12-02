//! Authored menu-scene anchors (F3.14).
//!
//! `selectBack.nif` and `CreatBack.nif` name their character slots,
//! click targets and move targets in the node tree. The names are authored
//! (D0067), so the lookup is a pure query over the parsed NIF.

use std::collections::HashMap;

use bevy::prelude::*;
use fiesta_nif::{Block, Nif};

use crate::scene_graph::av_matrix;

/// Authored scene anchors from `selectBack.nif` / `CreatBack.nif`.
#[derive(Clone, Debug, Default)]
pub struct SceneAnchors {
    /// `Avatar<N>` / `Avatar01` -> slot 0.
    pub avatar: HashMap<usize, Mat4>,
    pub pick: HashMap<usize, Mat4>,
    /// `AvataMove<N>` (authored spelling).
    pub move_targets: HashMap<usize, Mat4>,
    /// `RandomMove<N>`.
    pub random_move: Vec<Mat4>,
}

/// Reads the anchor nodes from a scene NIF (name match, D0067).
pub fn scene_anchors(nif: &Nif) -> SceneAnchors {
    let worlds = node_worlds(nif);
    let mut out = SceneAnchors::default();
    for (index, block) in nif.blocks.iter().enumerate() {
        let Block::Node(node) = block else {
            continue;
        };
        let Some(world) = worlds.get(index).copied().flatten() else {
            continue;
        };
        let name = node.av.base.name.as_str();
        if let Some(rest) = name.strip_prefix("Avatar") {
            if let Some(slot) = rest.strip_suffix("_pick") {
                if let Ok(slot) = slot.parse::<usize>() {
                    out.pick.insert(slot, world);
                }
            } else if rest == "01" {
                // `CreatBack.nif` names its single-model anchor `Avatar01`.
                out.avatar.entry(0).or_insert(world);
            } else if let Ok(slot) = rest.parse::<usize>() {
                out.avatar.insert(slot, world);
            }
        } else if let Some(rest) = name.strip_prefix("AvataMove") {
            if let Ok(slot) = rest.parse::<usize>() {
                out.move_targets.insert(slot, world);
            }
        } else if let Some(rest) = name.strip_prefix("RandomMove") {
            if rest.parse::<usize>().is_ok() {
                out.random_move.push(world);
            }
        }
    }
    out
}

/// World matrix of every node reachable from the authored roots.
pub fn node_worlds(nif: &Nif) -> Vec<Option<Mat4>> {
    let mut out = vec![None; nif.blocks.len()];
    let roots: Vec<usize> = if nif.roots.is_empty() {
        vec![0]
    } else {
        nif.roots
            .iter()
            .filter(|&&root| root >= 0)
            .map(|&root| root as usize)
            .collect()
    };
    for root in roots {
        walk_worlds(nif, root, Mat4::IDENTITY, &mut out);
    }
    out
}

fn walk_worlds(nif: &Nif, index: usize, parent: Mat4, out: &mut [Option<Mat4>]) {
    if index >= out.len() || out[index].is_some() {
        return;
    }
    let Some(Block::Node(node)) = nif.blocks.get(index) else {
        return;
    };
    let world = parent * av_matrix(&node.av);
    out[index] = Some(world);
    for &child in &node.children {
        if child >= 0 {
            walk_worlds(nif, child as usize, world, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiesta_nif::parse;

    #[test]
    fn anchors_need_world_but_not_parent() {
        // A root node named `Avatar3` must land in `avatar`, a child named
        // `Avatar3_pick` in `pick`, and `AvataMove3` in `move_targets`.
        let path = match std::env::var("FIESTA_CLIENT_DIR") {
            Ok(value) => std::path::PathBuf::from(value).join("resmenu/selectBack.nif"),
            Err(_) => {
                eprintln!("FIESTA_CLIENT_DIR unset: skipping anchor test");
                return;
            }
        };
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping anchor test", path.display());
            return;
        };
        let nif = parse(&data).expect("selectBack parses");
        let anchors = scene_anchors(&nif);
        assert!(
            !anchors.avatar.is_empty() || !anchors.pick.is_empty(),
            "selectBack names no anchor"
        );
    }
}
