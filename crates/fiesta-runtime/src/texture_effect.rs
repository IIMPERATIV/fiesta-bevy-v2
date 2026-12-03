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
    for block in &nif.blocks {
        let Block::TextureEffect(effect) = block else {
            continue;
        };
        if !supported_effect(effect.coord_gen, effect.texture_type, effect.effect.affected_nodes.len())
        {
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

pub fn supported_effect(coord_gen: u32, texture_type: u32, affected_nodes: usize) -> bool {
    matches!(
        coord_gen,
        CG_WORLD_PARALLEL | CG_WORLD_PERSPECTIVE | CG_SPHERE_MAP
    ) && texture_type == TEX_ENVIRONMENT_MAP
        && affected_nodes == 0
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
