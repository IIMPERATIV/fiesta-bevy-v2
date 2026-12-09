//! `NiTextureEffect` scene consumers.
//!
//! Fiesta's corpus is almost entirely environment maps: coordinate generation
//! `CG_SPHERE_MAP` (2), texture type `TEX_ENVIRONMENT_MAP` (2), trilinear
//! filtering, clamp in both directions and no clipping plane. Those effects
//! are attached to no affected node list, so they apply to every part of the
//! NIF. Projected light/shadow/fog types and cube-map coordinate generation
//! have no client evidence and are left as explicit gaps.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use fiesta_nif::{Block, Mat33, Nif, TexDesc};

use crate::texture::{
    apply_effect_sampler, load_texture, texture_from_desc,
};

pub const CG_WORLD_PARALLEL: u32 = 0;
pub const CG_WORLD_PERSPECTIVE: u32 = 1;
pub const CG_SPHERE_MAP: u32 = 2;
pub const CG_SPECULAR_CUBE_MAP: u32 = 3;
pub const CG_DIFFUSE_CUBE_MAP: u32 = 4;
pub const TEX_ENVIRONMENT_MAP: u32 = 2;

/// Authored state consumed by `map_detail.wesl`.
#[derive(Clone, Debug)]
pub struct LoadedEffect {
    pub image: Image,
    pub coord_gen: u32,
    pub texture_type: u32,
    pub projection: [Vec4; 3],
    pub translation: Vec4,
    pub plane: Vec4,
    pub plane_enable: bool,
}

impl LoadedEffect {
    pub fn params(&self) -> Vec4 {
        Vec4::new(
            self.coord_gen as f32,
            self.texture_type as f32,
            if self.plane_enable { 1.0 } else { 0.0 },
            1.0,
        )
    }
}

/// Loads the first supported environment effect in the NIF. Later effects are
/// not layered; the corpus has no material that authors two different
/// environment maps, and the two `ElderinGround` blocks are duplicates.
pub fn load_texture_effect(
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
) -> Option<LoadedEffect> {
    let graph = crate::scene_graph::build_node_graph(nif);
    for (index, block) in nif.blocks.iter().enumerate() {
        let Block::TextureEffect(effect) = block else {
            continue;
        };
        if crate::nif_query::effective_hidden(nif, &graph.parents, index) {
            continue;
        }
        if !classify_texture_effect(effect).0 {
            continue;
        }
        let desc = TexDesc {
            source: effect.source_texture,
            clamp_mode: effect.clamping,
            filter_mode: effect.filtering,
            ..Default::default()
        };
        let Some(texture) = texture_from_desc(nif, &desc) else {
            continue;
        };
        let Some(mut image) = load_texture(nif, nif_path, roots, &texture) else {
            continue;
        };
        apply_effect_sampler(&mut image, effect.clamping, effect.filtering);
        let (projection, translation) =
            projection_rows(&effect.projection, effect.projection_translation);
        return Some(LoadedEffect {
            image,
            coord_gen: effect.coord_gen,
            texture_type: effect.texture_type,
            projection,
            translation,
            plane: Vec4::new(
                effect.plane_normal.x,
                effect.plane_normal.y,
                effect.plane_normal.z,
                effect.plane_constant,
            ),
            plane_enable: effect.enable_plane != 0,
        });
    }
    None
}

/// Raw-field convenience wrapper for the supported environment-map case.
pub fn supported_effect(coord_gen: u32, texture_type: u32, affected_nodes: usize) -> bool {
    matches!(
        coord_gen,
        CG_WORLD_PARALLEL | CG_WORLD_PERSPECTIVE | CG_SPHERE_MAP
    ) && texture_type == TEX_ENVIRONMENT_MAP
        && affected_nodes == 0
}

/// One authored `NiTextureEffect` as classified by the runtime.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureEffectTrace {
    pub coord_gen: u32,
    pub texture_type: u32,
    pub filtering: u32,
    pub clamping: u32,
    pub plane_enable: bool,
    pub plane: [f32; 4],
    pub affected_nodes: usize,
    pub supported: bool,
    pub reason: &'static str,
}

/// Classifies one effect without loading its texture. A supported effect is
/// an environment map with a sphere/world coordinate generation and no
/// affected-node mask. Everything else is a typed, named gap.
pub fn classify_texture_effect(effect: &fiesta_nif::TextureEffect) -> (bool, &'static str) {
    if matches!(effect.coord_gen, CG_SPECULAR_CUBE_MAP | CG_DIFFUSE_CUBE_MAP) {
        return (
            false,
            "cube-map coordinate generation is IMAGE-001; not sampled as 2D",
        );
    }
    if effect.texture_type != TEX_ENVIRONMENT_MAP {
        return (
            false,
            "projected light/shadow/fog texture type is not implemented",
        );
    }
    if !effect.effect.affected_nodes.is_empty() {
        return (
            false,
            "non-empty affected-node list is not applied to a node mask",
        );
    }
    if !matches!(
        effect.coord_gen,
        CG_WORLD_PARALLEL | CG_WORLD_PERSPECTIVE | CG_SPHERE_MAP
    ) {
        return (
            false,
            "invalid/unknown coordinate generation; typed, not fatal",
        );
    }
    (true, "sphere/world environment map applied")
}

/// Deterministic trace for every `NiTextureEffect` in one NIF, supported or
/// not. Invalid coordinate generations are data, never a panic.
pub fn texture_effect_trace(nif: &Nif) -> Vec<TextureEffectTrace> {
    nif.blocks
        .iter()
        .filter_map(|block| {
            let Block::TextureEffect(effect) = block else {
                return None;
            };
            let (supported, reason) = classify_texture_effect(effect);
            Some(TextureEffectTrace {
                coord_gen: effect.coord_gen,
                texture_type: effect.texture_type,
                filtering: effect.filtering,
                clamping: effect.clamping,
                plane_enable: effect.enable_plane != 0,
                plane: [
                    effect.plane_normal.x,
                    effect.plane_normal.y,
                    effect.plane_normal.z,
                    effect.plane_constant,
                ],
                affected_nodes: effect.effect.affected_nodes.len(),
                supported,
                reason,
            })
        })
        .collect()
}

#[cfg(test)]
mod effect_trace_tests {
    use super::*;

    fn effect(coord_gen: u32, texture_type: u32, affected: usize) -> fiesta_nif::TextureEffect {
        let mut effect = fiesta_nif::TextureEffect {
            coord_gen,
            texture_type,
            filtering: 2,
            clamping: 3,
            enable_plane: 1,
            plane_normal: fiesta_nif::Vec3 {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
            plane_constant: -4.0,
            ..Default::default()
        };
        effect.effect.affected_nodes = vec![0; affected];
        effect
    }

    #[test]
    fn supported_environment_effect_is_traced() {
        let effect = effect(CG_SPHERE_MAP, TEX_ENVIRONMENT_MAP, 0);
        let (supported, reason) = classify_texture_effect(&effect);
        assert!(supported, "{reason}");
        let nif = Nif {
            header: fiesta_nif::NifHeader {
                magic: "Gamebryo File Format, Version 20.0.0.4".to_string(),
                version: fiesta_nif::VERSION_20_0_0_4,
                legacy: false,
                legacy_101: false,
                endian: 1,
                user_version: 0,
                num_blocks: 1,
                block_types: vec!["NiTextureEffect".to_string()],
                block_type_index: vec![0],
                groups: Vec::new(),
                header_len: 0,
            },
            blocks: vec![Block::TextureEffect(effect)],
            block_offsets: vec![0],
            footer: Vec::new(),
            roots: vec![0],
        };
        let trace = texture_effect_trace(&nif);
        assert_eq!(trace.len(), 1);
        assert!(trace[0].supported);
        assert_eq!(trace[0].coord_gen, CG_SPHERE_MAP);
        assert_eq!(trace[0].clamping, 3);
        assert!(trace[0].plane_enable);
    }

    #[test]
    fn unsupported_effect_types_keep_a_stable_reason() {
        let cube = effect(CG_SPECULAR_CUBE_MAP, TEX_ENVIRONMENT_MAP, 0);
        let (supported, reason) = classify_texture_effect(&cube);
        assert!(!supported);
        assert!(reason.contains("IMAGE-001"), "{reason}");

        let projected = effect(CG_SPHERE_MAP, 0, 0);
        assert!(!classify_texture_effect(&projected).0);

        let masked = effect(CG_SPHERE_MAP, TEX_ENVIRONMENT_MAP, 2);
        assert!(!classify_texture_effect(&masked).0);

        let invalid = effect(0x3000_0000, TEX_ENVIRONMENT_MAP, 0);
        let (supported, reason) = classify_texture_effect(&invalid);
        assert!(!supported);
        assert!(reason.contains("invalid"), "{reason}");
    }

    #[test]
    fn real_map_nif_texture_effect_trace_matches_the_authored_block() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping texture-effect trace");
            return;
        };
        let path = std::path::Path::new(&root).join("resmap/field/Adl/adl_town.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping texture-effect trace", path.display());
            return;
        };
        let Ok(nif) = fiesta_nif::parse(&data) else {
            eprintln!("{} unparsable: skipping texture-effect trace", path.display());
            return;
        };
        let trace = texture_effect_trace(&nif);
        assert!(!trace.is_empty(), "adl_town.nif authors NiTextureEffect");
        for entry in &trace {
            if entry.supported {
                assert!(matches!(
                    entry.coord_gen,
                    CG_WORLD_PARALLEL | CG_WORLD_PERSPECTIVE | CG_SPHERE_MAP
                ));
                assert_eq!(entry.texture_type, TEX_ENVIRONMENT_MAP);
                assert_eq!(entry.affected_nodes, 0);
            } else {
                assert!(!entry.reason.is_empty());
            }
        }
    }
}

/// NIF matrices are row-major. The shader consumes one row per `vec4`.
pub fn projection_rows(
    matrix: &Mat33,
    translation: fiesta_nif::Vec3,
) -> ([Vec4; 3], Vec4) {
    let m = matrix.m;
    (
        [
            Vec4::new(m[0], m[1], m[2], 0.0),
            Vec4::new(m[3], m[4], m[5], 0.0),
            Vec4::new(m[6], m[7], m[8], 0.0),
        ],
        Vec4::new(translation.x, translation.y, translation.z, 0.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_rows_are_row_major() {
        let matrix = Mat33 {
            m: [
                1.0, 2.0, 3.0,
                4.0, 5.0, 6.0,
                7.0, 8.0, 9.0,
            ],
        };
        let (rows, translation) = projection_rows(
            &matrix,
            fiesta_nif::Vec3 {
                x: 0.1,
                y: 0.2,
                z: 0.3,
            },
        );
        assert_eq!(rows[0], Vec4::new(1.0, 2.0, 3.0, 0.0));
        assert_eq!(rows[1], Vec4::new(4.0, 5.0, 6.0, 0.0));
        assert_eq!(rows[2], Vec4::new(7.0, 8.0, 9.0, 0.0));
        assert_eq!(translation, Vec4::new(0.1, 0.2, 0.3, 0.0));
    }

    #[test]
    fn only_environment_maps_with_known_coordinate_generation_are_applied() {
        assert!(supported_effect(CG_SPHERE_MAP, TEX_ENVIRONMENT_MAP, 0));
        assert!(supported_effect(CG_WORLD_PARALLEL, TEX_ENVIRONMENT_MAP, 0));
        assert!(supported_effect(
            CG_WORLD_PERSPECTIVE,
            TEX_ENVIRONMENT_MAP,
            0
        ));
        assert!(!supported_effect(0x3000_0000, 0x0200_0000, 0));
        assert!(!supported_effect(CG_SPECULAR_CUBE_MAP, TEX_ENVIRONMENT_MAP, 0));
        assert!(!supported_effect(CG_SPHERE_MAP, 0, 0));
        assert!(!supported_effect(CG_SPHERE_MAP, TEX_ENVIRONMENT_MAP, 1));
    }
}
