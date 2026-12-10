//! NIF texture resolution and Bevy image/material construction (F3.6).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use bevy::asset::RenderAssetUsages;
use bevy::image::{
    Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor,
};
use bevy::math::Affine2;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDataOrder, TextureDimension, TextureFormat, TextureViewDescriptor,
    TextureViewDimension,
};
use fiesta_nif::{Block, BlockRef, Nif, TexDesc, Texturing, TriGeom};
use fiesta_links::FallbackReason;

use crate::map_animation::block_ref;
use crate::{MapDetail, MapDetailParams, MapMaterial};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TextureRef {
    External {
        name: String,
        clamp_mode: u32,
        filter_mode: u32,
    },
    Internal {
        index: i32,
        name: String,
        clamp_mode: u32,
        filter_mode: u32,
    },
    /// Six-face `NiSourceCubeMap` source. `load_texture` uses face 0 as a
    /// marked 2D fallback; cube-aware consumers call `load_cube_texture`.
    Cube {
        index: i32,
        name: String,
        clamp_mode: u32,
        filter_mode: u32,
    },
}

impl TextureRef {
    pub fn is_cube(&self) -> bool {
        matches!(self, Self::Cube { .. })
    }
}

fn internal_texture_ref(
    nif: &Nif,
    index: i32,
    name: String,
    clamp_mode: u32,
    filter_mode: u32,
) -> Option<TextureRef> {
    let Some(Block::PixelData(pixel_data)) = block_ref(nif, index) else {
        return None;
    };
    match pixel_data.num_faces.max(1) {
        1 => Some(TextureRef::Internal {
            index,
            name,
            clamp_mode,
            filter_mode,
        }),
        6 => Some(TextureRef::Cube {
            index,
            name,
            clamp_mode,
            filter_mode,
        }),
        _ => None,
    }
}

pub fn texture_from_desc(nif: &Nif, desc: &fiesta_nif::TexDesc) -> Option<TextureRef> {
    let Some(Block::SourceTexture(source)) = block_ref(nif, desc.source) else {
        return None;
    };
    if source.use_external == 1 {
        if !source.file_name.is_empty() {
            return Some(TextureRef::External {
                name: source.file_name.clone(),
                clamp_mode: desc.clamp_mode,
                filter_mode: desc.filter_mode,
            });
        }
    } else if source.pixel_data >= 0 {
        return internal_texture_ref(
            nif,
            source.pixel_data,
            source.file_name.clone(),
            desc.clamp_mode,
            desc.filter_mode,
        );
    }
    None
}

/// Resolves a `NiSourceTexture` directly, for consumers such as
/// `NiFlipController` that hold source blocks rather than `TexDesc`s.
pub fn texture_ref_from_source(
    nif: &Nif,
    source: BlockRef,
    clamp_mode: u32,
    filter_mode: u32,
) -> Option<TextureRef> {
    let Block::SourceTexture(source) = block_ref(nif, source)? else {
        return None;
    };
    if source.use_external == 1 {
        (!source.file_name.is_empty()).then(|| TextureRef::External {
            name: source.file_name.clone(),
            clamp_mode,
            filter_mode,
        })
    } else if source.pixel_data >= 0 {
        internal_texture_ref(
            nif,
            source.pixel_data,
            source.file_name.clone(),
            clamp_mode,
            filter_mode,
        )
    } else {
        None
    }
}

/// Authored texture slots. The index is the `NiTextureTransformController`
/// texture-slot number for the fixed-function slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureSlot {
    Base,
    Dark,
    Detail,
    Gloss,
    Glow,
    Bump,
    Decal(u8),
    Shader(u8),
}

impl TextureSlot {
    pub fn index(self) -> u32 {
        match self {
            Self::Base => 0,
            Self::Dark => 1,
            Self::Detail => 2,
            Self::Gloss => 3,
            Self::Glow => 4,
            Self::Bump => 5,
            Self::Decal(index) => 6 + index as u32,
            Self::Shader(index) => 10 + index as u32,
        }
    }

    /// Gamebryo's affected-map number back to the typed slot.
    pub fn from_index(index: u32) -> Option<Self> {
        match index {
            0 => Some(Self::Base),
            1 => Some(Self::Dark),
            2 => Some(Self::Detail),
            3 => Some(Self::Gloss),
            4 => Some(Self::Glow),
            5 => Some(Self::Bump),
            6..=9 => Some(Self::Decal((index - 6) as u8)),
            10..=12 => Some(Self::Shader((index - 10) as u8)),
            _ => None,
        }
    }
}

/// The first `NiTexturingProperty` on a geometry, in authored property order.
pub fn find_texturing<'a>(nif: &'a Nif, geom: &'a TriGeom) -> Option<&'a Texturing> {
    for &property in &geom.av.properties {
        if let Some(Block::Texturing(texturing)) = block_ref(nif, property) {
            return Some(texturing);
        }
    }
    None
}

pub fn texture_slot_desc<'a>(
    texturing: &'a Texturing,
    slot: TextureSlot,
) -> Option<&'a TexDesc> {
    match slot {
        TextureSlot::Base => texturing.base_texture.as_ref(),
        TextureSlot::Dark => texturing.dark_texture.as_ref(),
        TextureSlot::Detail => texturing.detail_texture.as_ref(),
        TextureSlot::Gloss => texturing.gloss_texture.as_ref(),
        TextureSlot::Glow => texturing.glow_texture.as_ref(),
        TextureSlot::Bump => texturing.bump_texture.as_ref(),
        TextureSlot::Decal(index) => texturing
            .decal_textures
            .get(index as usize)
            .and_then(|desc| desc.as_ref()),
        TextureSlot::Shader(index) => texturing
            .shader_textures
            .get(index as usize)
            .and_then(|shader| shader.texture.as_ref()),
    }
}

/// One authored texture slot as it reaches the material.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureSlotTrace {
    pub slot: u32,
    pub kind: &'static str,
    pub texture: String,
    pub uv_set: u32,
    pub clamp_mode: u32,
    pub filter_mode: u32,
    pub has_transform: bool,
    pub matrix: [f32; 4],
    pub translation: [f32; 2],
}

fn slot_kind(slot: TextureSlot) -> &'static str {
    match slot {
        TextureSlot::Base => "base",
        TextureSlot::Dark => "dark",
        TextureSlot::Detail => "detail",
        TextureSlot::Gloss => "gloss",
        TextureSlot::Glow => "glow",
        TextureSlot::Bump => "bump",
        TextureSlot::Decal(0) => "decal0",
        TextureSlot::Decal(1) => "decal1",
        TextureSlot::Decal(2) => "decal2",
        TextureSlot::Decal(3) => "decal3",
        TextureSlot::Decal(_) => "decal",
        TextureSlot::Shader(0) => "shader0",
        TextureSlot::Shader(1) => "shader1",
        TextureSlot::Shader(2) => "shader2",
        TextureSlot::Shader(_) => "shader",
    }
}

/// Deterministic per-slot trace: exactly the texture, UV set, clamp/filter
/// mode and composed transform the material receives for one
/// `NiTexturingProperty`. The bump slot folds in the authored bump matrix.
pub fn texture_slot_trace(nif: &Nif, texturing: &Texturing) -> Vec<TextureSlotTrace> {
    let slots = [
        TextureSlot::Base,
        TextureSlot::Dark,
        TextureSlot::Detail,
        TextureSlot::Gloss,
        TextureSlot::Glow,
        TextureSlot::Bump,
        TextureSlot::Decal(0),
        TextureSlot::Decal(1),
        TextureSlot::Decal(2),
        TextureSlot::Decal(3),
        TextureSlot::Shader(0),
        TextureSlot::Shader(1),
        TextureSlot::Shader(2),
    ];
    slots
        .into_iter()
        .filter_map(|slot| {
            let desc = texture_slot_desc(texturing, slot)?;
            let texture = texture_from_desc(nif, desc)?;
            let name = match &texture {
                TextureRef::External { name, .. }
                | TextureRef::Internal { name, .. }
                | TextureRef::Cube { name, .. } => name.clone(),
            };
            let affine = if slot == TextureSlot::Bump {
                let bump = bevy::math::Mat2::from_cols_array(&texturing.bump_matrix);
                let base = tex_desc_transform(desc);
                Affine2::from_mat2_translation(bump * base.matrix2, bump * base.translation)
            } else {
                tex_desc_transform(desc)
            };
            Some(TextureSlotTrace {
                slot: slot.index(),
                kind: slot_kind(slot),
                texture: name,
                uv_set: desc.uv_set,
                clamp_mode: desc.clamp_mode,
                filter_mode: desc.filter_mode,
                has_transform: desc.has_transform,
                matrix: affine.matrix2.to_cols_array(),
                translation: affine.translation.to_array(),
            })
        })
        .collect()
}

/// Base slot without the historical shader-map fallback. Shader maps are a
/// separate channel and must not be routed through the base descriptor.
pub fn find_authored_base_texture_desc<'a>(
    nif: &'a Nif,
    geom: &'a TriGeom,
) -> Option<&'a TexDesc> {
    let texturing = find_texturing(nif, geom)?;
    let desc = texturing.base_texture.as_ref()?;
    texture_from_desc(nif, desc).is_some().then_some(desc)
}

pub fn find_texture_desc<'a>(nif: &'a Nif, geom: &'a TriGeom) -> Option<&'a fiesta_nif::TexDesc> {
    for &property in &geom.av.properties {
        if let Some(Block::Texturing(texturing)) = block_ref(nif, property) {
            if let Some(desc) = &texturing.base_texture {
                if texture_from_desc(nif, desc).is_some() {
                    return Some(desc);
                }
            }
            // Fiesta shader maps: some ground and water meshes have no base
            // texture and store their colour map in the first shader slot.
            for shader in &texturing.shader_textures {
                if let Some(desc) = &shader.texture {
                    if texture_from_desc(nif, desc).is_some() {
                        return Some(desc);
                    }
                }
            }
        }
    }
    None
}

pub fn find_detail_texture_desc<'a>(
    nif: &'a Nif,
    geom: &'a TriGeom,
) -> Option<&'a fiesta_nif::TexDesc> {
    for &property in &geom.av.properties {
        if let Some(Block::Texturing(texturing)) = block_ref(nif, property) {
            if let Some(desc) = &texturing.detail_texture {
                if texture_from_desc(nif, desc).is_some() {
                    return Some(desc);
                }
            }
        }
    }
    None
}

pub fn find_texture(nif: &Nif, geom: &TriGeom) -> Option<TextureRef> {
    find_texture_desc(nif, geom).and_then(|desc| texture_from_desc(nif, desc))
}

/// A hair shape is one whose base texture name contains "hair"
/// (`_C_Hair000.dds`, `_S_fighter-m-hair001.dds`, `elf-f-hair000.dds`). This
/// is how the set-embedded styles and the separate hair NIFs are told apart
/// from outfit pieces that share the same material path.
pub fn is_hair_texture(nif: &Nif, geom: &TriGeom) -> bool {
    find_texture(nif, geom).is_some_and(|tex| match tex {
        TextureRef::External { name, .. }
        | TextureRef::Internal { name, .. }
        | TextureRef::Cube { name, .. } => {
            name.to_ascii_lowercase().contains("hair")
        }
    })
}

/// The set's face plate is the shape that samples the `1.tga` placeholder.
/// `FaceInfo` `FT` replaces its texture, and `FM` 1/2 hides it entirely.
pub fn is_face_plate(nif: &Nif, geom: &TriGeom) -> bool {
    find_texture(nif, geom).is_some_and(|tex| match tex {
        TextureRef::External { name, .. }
        | TextureRef::Internal { name, .. }
        | TextureRef::Cube { name, .. } => {
            name.eq_ignore_ascii_case("1.tga")
        }
    })
}

pub fn find_alpha<'a>(nif: &'a Nif, geom: &TriGeom) -> Option<&'a fiesta_nif::Alpha> {
    for &property in &geom.av.properties {
        if let Some(Block::Alpha(alpha)) = block_ref(nif, property) {
            return Some(alpha);
        }
    }
    None
}

/// Build a material with the Fiesta detail slot. `hair_dye` selects the
/// `base * detail * 2` form (`HairColorInfo` textures are 1x1 colours centred
/// on 0.5); everything else uses the 0.5-neutral map form.
pub fn detail_material(
    base: StandardMaterial,
    detail: Option<Image>,
    images: &mut Assets<Image>,
    hair_dye: bool,
) -> MapMaterial {
    let (detail_strength, detail_offset, detail_gain) = if detail.is_some() && hair_dye {
        (1.0, 0.0, 2.0)
    } else if detail.is_some() {
        (1.0, 0.5, 1.0)
    } else {
        (0.0, 0.5, 1.0)
    };
    MapMaterial {
        base,
        extension: MapDetail {
            detail_texture: detail.map(|image| images.add(image)),
            params: MapDetailParams {
                detail_strength,
                detail_uv_set: 0,
                detail_offset,
                detail_gain,
                ..Default::default()
            },
            render_state: Default::default(),
            ..Default::default()
        },
    }
}

/// `Account_SvList_US.tga` -> `Account_SvList.tga` for the documented
/// locale-variant texture fallback (F2 / `TEXTURE_LOCALE_VARIANT`).
fn strip_locale_suffix(name: &str) -> Option<String> {
    let (stem, ext) = name.rsplit_once('.')?;
    let (base, suffix) = stem.rsplit_once('_')?;
    if suffix.len() == 2 && suffix.chars().all(|c| c.is_ascii_uppercase()) {
        Some(format!("{base}.{ext}"))
    } else {
        None
    }
}

/// Static `NiTexturingProperty::TexDesc` transform as an affine UV map.
/// Translation is in UV units, scale/rotation pivot around `center`.
/// `transform_method` is not interpreted; it is noted as an open gap.
pub fn tex_desc_transform(desc: &fiesta_nif::TexDesc) -> Affine2 {
    if !desc.has_transform {
        return Affine2::IDENTITY;
    }
    let center = Vec2::new(desc.center.0, desc.center.1);
    let scale = Vec2::new(desc.scale.0, desc.scale.1);
    let translation = Vec2::new(desc.translation.0, desc.translation.1);
    Affine2::from_translation(translation)
        * Affine2::from_translation(center)
        * Affine2::from_angle(desc.rotation)
        * Affine2::from_scale(scale)
        * Affine2::from_translation(-center)
}

fn address_modes(clamp_mode: u32) -> (ImageAddressMode, ImageAddressMode) {
    // Gamebryo `TexDesc.flags`: bit 0 wraps S when set, bit 1 wraps T when
    // set. An unset bit clamps the axis. The authored sky/water flags 0xC3
    // set both wrap bits (plus alpha flags), so those planes tile.
    let u = if clamp_mode & 0x01 != 0 {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    let v = if clamp_mode & 0x02 != 0 {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    (u, v)
}

/// Authored Gamebryo `TexFilterMode` to Bevy sampler components.
///
/// 0/3 nearest, 1/5 bilinear with nearest mips, 2 trilinear, 4 nearest
/// magnification with linear mips, 6 anisotropic (capped at 8). An unknown
/// mode falls back to trilinear, never to Bevy's nearest default.
pub fn sampler_filters(
    filter_mode: u32,
) -> (ImageFilterMode, ImageFilterMode, ImageFilterMode, u16) {
    match filter_mode {
        0 | 3 => (
            ImageFilterMode::Nearest,
            ImageFilterMode::Nearest,
            ImageFilterMode::Nearest,
            1,
        ),
        1 | 5 => (
            ImageFilterMode::Linear,
            ImageFilterMode::Linear,
            ImageFilterMode::Nearest,
            1,
        ),
        2 => (
            ImageFilterMode::Linear,
            ImageFilterMode::Linear,
            ImageFilterMode::Linear,
            1,
        ),
        4 => (
            ImageFilterMode::Nearest,
            ImageFilterMode::Nearest,
            ImageFilterMode::Linear,
            1,
        ),
        6 => (
            ImageFilterMode::Linear,
            ImageFilterMode::Linear,
            ImageFilterMode::Linear,
            8,
        ),
        other => {
            bevy::log::warn!(
                "texture sampler: unknown Gamebryo filter mode {other}; using trilinear (SHADER-009)"
            );
            (
                ImageFilterMode::Linear,
                ImageFilterMode::Linear,
                ImageFilterMode::Linear,
                1,
            )
        }
    }
}

pub fn apply_sampler(image: &mut Image, clamp_mode: u32, filter_mode: u32) {
    let (u, v) = address_modes(clamp_mode);
    let (mag_filter, min_filter, mipmap_filter, anisotropy_clamp) =
        sampler_filters(filter_mode);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: u,
        address_mode_v: v,
        address_mode_w: v,
        mag_filter,
        min_filter,
        mipmap_filter,
        anisotropy_clamp,
        ..default()
    });
}

/// Authored `NiTextureEffect` sampler; same filter mapping as regular
/// textures, with the effect's own clamp mode.
pub fn apply_effect_sampler(image: &mut Image, clamp_mode: u32, filter_mode: u32) {
    apply_sampler(image, clamp_mode, filter_mode);
}

pub fn load_texture(
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    texture: &TextureRef,
) -> Option<Image> {
    match texture {
        TextureRef::External {
            name,
            clamp_mode,
            filter_mode,
        } => {
            let Some(path) = resolve_texture_roots(roots, nif_path, name) else {
                // Documented fallback (F2 / TEXTURE_LOCALE_VARIANT): a
                // missing regional variant such as `Account_SvList_US.tga`
                // falls back to the base texture when that base file exists.
                if let Some(base) = strip_locale_suffix(name) {
                    if let Some(path) = resolve_texture_roots(roots, nif_path, &base) {
                        println!(
                            "texture locale fallback: {name} -> {} ({})",
                            path.display(),
                            FallbackReason::TextureLocaleVariant
                        );
                        let mut image = load_image(&path)?;
                        generate_mip_chain(&mut image);
                        apply_sampler(&mut image, *clamp_mode, *filter_mode);
                        return Some(image);
                    }
                }
                println!(
                    "texture missing: {name} (referenced by {})",
                    nif_path.display()
                );
                return None;
            };
            println!("texture: {}", path.display());
            let mut image = load_image(&path)?;
            generate_mip_chain(&mut image);
            apply_sampler(&mut image, *clamp_mode, *filter_mode);
            Some(image)
        }
        TextureRef::Internal {
            index,
            name,
            clamp_mode,
            filter_mode,
        } => {
            let Some(Block::PixelData(pixel_data)) = block_ref(nif, *index) else {
                return None;
            };
            let mip = pixel_data.mipmaps.first()?;
            println!(
                "embedded texture: format={} {}x{} mips={}",
                pixel_data.format.pixel_format,
                mip.width,
                mip.height,
                pixel_data.mipmaps.len()
            );
            let mut image = pixel_data_to_image(nif, pixel_data)?;
            apply_sampler(&mut image, *clamp_mode, *filter_mode);
            dump_texture(name, *index, &image);
            Some(image)
        }
        TextureRef::Cube {
            index,
            name,
            clamp_mode,
            filter_mode,
        } => {
            let Some(Block::PixelData(pixel_data)) = block_ref(nif, *index) else {
                return None;
            };
            // The 2D material path cannot bind a cube view. Keep face 0 as a
            // marked fallback; `load_cube_texture` serves cube-aware callers.
            println!(
                "cube texture in 2D slot: {name} ({}), using face 0",
                FallbackReason::TextureCubeConsumer
            );
            let mut image = pixel_data_face_image(nif, pixel_data, 0, 6)?;
            apply_sampler(&mut image, *clamp_mode, *filter_mode);
            dump_texture(name, *index, &image);
            Some(image)
        }
    }
}

/// Generates a box-filtered mip chain for an external RGBA8 image. The
/// original archive ships DDS mips, but `image::open` exposes only level 0;
/// regenerating keeps minification smooth for TGA/DDS/BMP alike. RGB is
/// alpha-weighted so transparent texels do not bleed dark fringes into
/// clouds and foliage. Averaging happens in the stored sRGB space, a marked
/// approximation of the original GPU filter.
pub fn generate_mip_chain(image: &mut Image) {
    if image.texture_descriptor.mip_level_count > 1 {
        return;
    }
    if image.texture_descriptor.format != TextureFormat::Rgba8UnormSrgb {
        return;
    }
    let Some(base) = image.data.clone() else {
        return;
    };
    let mut width = image.width();
    let mut height = image.height();
    if width == 0 || height == 0 {
        return;
    }
    let mut levels = vec![(width, height, base.clone())];
    let mut current = base;
    while width > 1 || height > 1 {
        let next_width = (width / 2).max(1);
        let next_height = (height / 2).max(1);
        let next = downsample_rgba(&current, width, height, next_width, next_height);
        levels.push((next_width, next_height, next.clone()));
        current = next;
        width = next_width;
        height = next_height;
    }
    let mut data = Vec::with_capacity(levels.iter().map(|(_, _, level)| level.len()).sum());
    for (_, _, level) in &levels {
        data.extend_from_slice(level);
    }
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels.len() as u32;
    image.data_order = TextureDataOrder::LayerMajor;
}

fn downsample_rgba(
    source: &[u8],
    width: u32,
    height: u32,
    next_width: u32,
    next_height: u32,
) -> Vec<u8> {
    let mut out = Vec::with_capacity((next_width * next_height * 4) as usize);
    for y in 0..next_height {
        let y0 = (y * height / next_height) as usize;
        let y1 = (((y + 1) * height / next_height).max(y0 as u32 + 1) as usize).min(height as usize);
        for x in 0..next_width {
            let x0 = (x * width / next_width) as usize;
            let x1 =
                (((x + 1) * width / next_width).max(x0 as u32 + 1) as usize).min(width as usize);
            let mut sum = [0u32; 4];
            let mut weighted = [0u32; 3];
            let mut alpha_sum = 0u32;
            let mut count = 0u32;
            for py in y0..y1 {
                for px in x0..x1 {
                    let offset = (py * width as usize + px) * 4;
                    let pixel = &source[offset..offset + 4];
                    let alpha = pixel[3] as u32;
                    sum[0] += pixel[0] as u32;
                    sum[1] += pixel[1] as u32;
                    sum[2] += pixel[2] as u32;
                    sum[3] += alpha;
                    weighted[0] += pixel[0] as u32 * alpha;
                    weighted[1] += pixel[1] as u32 * alpha;
                    weighted[2] += pixel[2] as u32 * alpha;
                    alpha_sum += alpha;
                    count += 1;
                }
            }
            let rgb = if alpha_sum > 0 {
                [
                    ((weighted[0] + alpha_sum / 2) / alpha_sum) as u8,
                    ((weighted[1] + alpha_sum / 2) / alpha_sum) as u8,
                    ((weighted[2] + alpha_sum / 2) / alpha_sum) as u8,
                ]
            } else {
                [
                    ((sum[0] + count / 2) / count) as u8,
                    ((sum[1] + count / 2) / count) as u8,
                    ((sum[2] + count / 2) / count) as u8,
                ]
            };
            out.extend_from_slice(&[
                rgb[0],
                rgb[1],
                rgb[2],
                ((sum[3] + count / 2) / count) as u8,
            ]);
        }
    }
    out
}

/// Loads a six-face `NiSourceCubeMap` as a Bevy cube texture. 2D material
/// slots must not use this image; `load_texture` keeps their face-0 fallback.
pub fn load_cube_texture(
    nif: &Nif,
    _nif_path: &Path,
    _roots: &[PathBuf],
    texture: &TextureRef,
) -> Option<Image> {
    let TextureRef::Cube {
        index,
        name,
        clamp_mode,
        filter_mode,
    } = texture
    else {
        return None;
    };
    let Some(Block::PixelData(pixel_data)) = block_ref(nif, *index) else {
        return None;
    };
    if pixel_data.num_faces != 6 {
        return None;
    }
    let mut image = pixel_data_to_image(nif, pixel_data)?;
    apply_sampler(&mut image, *clamp_mode, *filter_mode);
    println!(
        "embedded cube texture: {name} faces=6 mips={} {}x{}",
        pixel_data.mipmaps.len(),
        image.width(),
        image.height()
    );
    Some(image)
}

pub fn load_texture_desc(
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    desc: &fiesta_nif::TexDesc,
) -> Option<Image> {
    let texture = texture_from_desc(nif, desc)?;
    load_texture(nif, nif_path, roots, &texture)
}

/// Decodes one texture once per NIF build and reuses the asset handle. A panel
/// has many shapes that share the same texture; without this cache every shape
/// decodes and uploads another copy of it.
pub fn load_texture_cached(
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    cache: &mut HashMap<TextureRef, Handle<Image>>,
    images: &mut Assets<Image>,
    texture: &TextureRef,
) -> Option<Handle<Image>> {
    if let Some(handle) = cache.get(texture) {
        return Some(handle.clone());
    }
    let image = load_texture(nif, nif_path, roots, texture)?;
    let handle = images.add(image);
    cache.insert(texture.clone(), handle.clone());
    Some(handle)
}

pub fn load_texture_desc_cached(
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    cache: &mut HashMap<TextureRef, Handle<Image>>,
    images: &mut Assets<Image>,
    desc: Option<&fiesta_nif::TexDesc>,
) -> Option<Handle<Image>> {
    let desc = desc?;
    let texture = texture_from_desc(nif, desc)?;
    load_texture_cached(nif, nif_path, roots, cache, images, &texture)
}

pub fn dump_texture(name: &str, index: i32, image: &Image) {
    let Some(dir) = std::env::var_os("NIF_DUMP_TEXTURES") else {
        return;
    };
    let Some(data) = image.data.as_ref() else {
        return;
    };
    let width = image.texture_descriptor.size.width;
    let height = image.texture_descriptor.size.height;
    let Some(buffer) = image::RgbaImage::from_raw(width, height, data.clone()) else {
        return;
    };
    let safe = name.replace(['\\', '/', ':'], "_");
    let file = if safe.is_empty() {
        format!("{index:05}.png")
    } else {
        format!("{index:05}_{safe}.png")
    };
    let path = PathBuf::from(dir).join(file);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    if let Err(err) = buffer.save(&path) {
        eprintln!("dump texture {}: {err}", path.display());
    }
}

pub fn pixel_data_to_uncompressed_image(
    pixel_data: &fiesta_nif::PixelData,
    mip: &fiesta_nif::MipMap,
) -> Option<Image> {
    let rgba = pixel_data_uncompressed_rgba(pixel_data, mip, 0)?;
    image_from_levels(vec![(mip.width, mip.height, rgba)])
}

fn image_from_levels(levels: Vec<(u32, u32, Vec<u8>)>) -> Option<Image> {
    let &(width, height, _) = levels.first()?;
    let mut data = Vec::with_capacity(levels.iter().map(|(_, _, rgba)| rgba.len()).sum());
    for (_, _, rgba) in &levels {
        data.extend_from_slice(rgba);
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels.len() as u32;
    image.data_order = TextureDataOrder::LayerMajor;
    image.data = Some(data);
    Some(image)
}

fn pixel_data_palette_rgba(
    nif: &Nif,
    pixel_data: &fiesta_nif::PixelData,
    mip: &fiesta_nif::MipMap,
    base_offset: usize,
) -> Option<Vec<u8>> {
    if pixel_data.format.bits_per_pixel != 8 {
        return None;
    }
    let Block::Palette(palette) = block_ref(nif, pixel_data.palette)? else {
        return None;
    };
    let count = (mip.width * mip.height) as usize;
    let offset = base_offset + mip.offset as usize;
    let indices = pixel_data.data.get(offset..offset + count)?;
    let mut rgba = Vec::with_capacity(count * 4);
    for index in indices {
        let entry = palette.entries.get(*index as usize)?;
        rgba.extend_from_slice(entry);
    }
    Some(rgba)
}

fn pixel_data_uncompressed_rgba(
    pixel_data: &fiesta_nif::PixelData,
    mip: &fiesta_nif::MipMap,
    base_offset: usize,
) -> Option<Vec<u8>> {
    let bpp = pixel_data.format.bits_per_pixel;
    if bpp != 24 && bpp != 32 {
        return None;
    }

    let bytes_per_pixel = (bpp / 8) as usize;
    let width = mip.width as usize;
    let height = mip.height as usize;
    let size = width * height * bytes_per_pixel;
    let offset = base_offset + mip.offset as usize;
    if offset + size > pixel_data.data.len() {
        return None;
    }
    let data = &pixel_data.data[offset..offset + size];

    let (red_mask, green_mask, blue_mask, alpha_mask) =
        if pixel_data.format.red_mask == 0
            && pixel_data.format.green_mask == 0
            && pixel_data.format.blue_mask == 0
        {
            if bpp == 32 {
                (0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000)
            } else {
                (0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0)
            }
        } else {
            (
                pixel_data.format.red_mask,
                pixel_data.format.green_mask,
                pixel_data.format.blue_mask,
                pixel_data.format.alpha_mask,
            )
        };

    let extract = |value: u32, mask: u32, default: u8| -> u8 {
        if mask == 0 {
            return default;
        }
        let shift = mask.trailing_zeros();
        let bits = mask.count_ones();
        let raw = (value & mask) >> shift;
        if bits >= 32 {
            return raw as u8;
        }
        let max = (1u32 << bits) - 1;
        ((raw * 255 + max / 2) / max) as u8
    };

    let mut rgba = Vec::with_capacity(width * height * 4);
    for pixel in data.chunks_exact(bytes_per_pixel) {
        let value = u32::from_le_bytes([
            pixel[0],
            pixel[1],
            pixel[2],
            if bytes_per_pixel == 4 { pixel[3] } else { 0 },
        ]);
        rgba.push(extract(value, red_mask, 0));
        rgba.push(extract(value, green_mask, 0));
        rgba.push(extract(value, blue_mask, 0));
        rgba.push(extract(value, alpha_mask, 255));
    }
    Some(rgba)
}

fn pixel_data_compressed_rgba(
    pixel_data: &fiesta_nif::PixelData,
    mip: &fiesta_nif::MipMap,
    base_offset: usize,
) -> Option<Vec<u8>> {
    let (fourcc, block_size) = match pixel_data.format.pixel_format {
        4 => (*b"DXT1", 8u32),
        5 => (*b"DXT3", 16u32),
        6 => (*b"DXT5", 16u32),
        _ => return None,
    };

    let blocks_x = mip.width.div_ceil(4);
    let blocks_y = mip.height.div_ceil(4);
    let size = blocks_x * blocks_y * block_size;
    let offset = base_offset + mip.offset as usize;
    if offset + size as usize > pixel_data.data.len() {
        return None;
    }
    let data = &pixel_data.data[offset..offset + size as usize];

    if pixel_data.format.pixel_format == 4 {
        // DXT1 carries a 1-bit punch-through alpha in its three-colour mode.
        // The image crate's DXT1 path decodes RGB only, so banners and
        // foliage cut-outs come out as opaque black rectangles.
        return fiesta_image::decode_dxt1_rgba(data, mip.width, mip.height).ok();
    }

    let mut dds = Vec::with_capacity(128 + data.len());
    dds.extend_from_slice(b"DDS ");
    dds.extend_from_slice(&124u32.to_le_bytes());
    dds.extend_from_slice(&0x81007u32.to_le_bytes());
    dds.extend_from_slice(&mip.height.to_le_bytes());
    dds.extend_from_slice(&mip.width.to_le_bytes());
    dds.extend_from_slice(&size.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&1u32.to_le_bytes());
    for _ in 0..11 {
        dds.extend_from_slice(&0u32.to_le_bytes());
    }
    dds.extend_from_slice(&32u32.to_le_bytes());
    dds.extend_from_slice(&0x4u32.to_le_bytes());
    dds.extend_from_slice(&fourcc);
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0x1000u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(&0u32.to_le_bytes());
    dds.extend_from_slice(data);

    let image = image::load_from_memory_with_format(&dds, image::ImageFormat::Dds).ok()?;
    Some(image.to_rgba8().into_raw())
}

fn pixel_data_rgba_mip(
    nif: &Nif,
    pixel_data: &fiesta_nif::PixelData,
    mip: &fiesta_nif::MipMap,
    base_offset: usize,
) -> Option<Vec<u8>> {
    if pixel_data.palette >= 0 && pixel_data.format.bits_per_pixel == 8 {
        pixel_data_palette_rgba(nif, pixel_data, mip, base_offset)
    } else if matches!(pixel_data.format.pixel_format, 0 | 1 | 2 | 3) {
        pixel_data_uncompressed_rgba(pixel_data, mip, base_offset)
    } else {
        pixel_data_compressed_rgba(pixel_data, mip, base_offset)
    }
}

fn pixel_data_face_image(
    nif: &Nif,
    pixel_data: &fiesta_nif::PixelData,
    face: usize,
    faces: usize,
) -> Option<Image> {
    let face_bytes = if faces > 1 {
        if pixel_data.data.len() % faces != 0 {
            return None;
        }
        pixel_data.data.len() / faces
    } else {
        pixel_data.data.len()
    };
    let base_offset = face * face_bytes;
    let mut levels = Vec::with_capacity(pixel_data.mipmaps.len());
    for (level, mip) in pixel_data.mipmaps.iter().enumerate() {
        let Some(rgba) = pixel_data_rgba_mip(nif, pixel_data, mip, base_offset) else {
            if level == 0 {
                return None;
            }
            // A corrupt authored tail mip must not hide a valid base level;
            // keep the prefix chain and record the shorter upload.
            break;
        };
        let expected = (mip.width * mip.height * 4) as usize;
        if rgba.len() != expected {
            if level == 0 {
                return None;
            }
            break;
        }
        levels.push((mip.width, mip.height, rgba));
    }
    image_from_levels(levels)
}

/// Decodes an embedded `NiPixelData`: 2D for one face, a Bevy cube texture
/// for six faces. Other face counts are typed `None`; no silent 2D fallback.
pub fn pixel_data_to_image(nif: &Nif, pixel_data: &fiesta_nif::PixelData) -> Option<Image> {
    let faces = pixel_data.num_faces.max(1) as usize;
    if faces == 1 {
        return pixel_data_face_image(nif, pixel_data, 0, 1);
    }
    if faces != 6 || pixel_data.data.len() % 6 != 0 {
        return None;
    }
    let first = pixel_data.mipmaps.first()?;
    let face_bytes = pixel_data.data.len() / 6;
    let mut data = Vec::new();
    for face in 0..6 {
        for mip in &pixel_data.mipmaps {
            let rgba = pixel_data_rgba_mip(nif, pixel_data, mip, face * face_bytes)?;
            let expected = (mip.width * mip.height * 4) as usize;
            if rgba.len() != expected {
                return None;
            }
            data.extend_from_slice(&rgba);
        }
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: first.width,
            height: first.height,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = pixel_data.mipmaps.len() as u32;
    image.data_order = TextureDataOrder::LayerMajor;
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image.data = Some(data);
    Some(image)
}

pub fn resolve_texture_roots(roots: &[PathBuf], nif: &Path, file: &str) -> Option<PathBuf> {
    let file = file.replace('\\', "/");
    // A NIF stores the authored base name. The archive moves the same file
    // around, so the name is tried as authored and with the two packaging
    // prefixes that appear throughout reschar: `_S_` (shared) and `_C_`
    // (class). Both are visible in HairInfo model and texture columns, and
    // those columns omit the file extension.
    let mut bases = vec![file.clone()];
    // Hair NIFs name the 1x1 dye file with a CP949 suffix the archive
    // dropped: `25detail_<korean>.tga` on disk is `25detail.tga`. The bytes
    // decode as replacement characters, so only the ASCII `detail` prefix is
    // reliable.
    if let Some(index) = file.to_ascii_lowercase().find("detail") {
        let end = index + "detail".len();
        if file[end..].starts_with('_') {
            let ext = Path::new(&file)
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("tga");
            bases.push(format!("{}.{ext}", &file[..end]));
        }
    }
    if Path::new(&file).extension().is_none() {
        for ext in ["dds", "tga", "png"] {
            bases.push(format!("{file}.{ext}"));
        }
    }
    let mut names = Vec::new();
    for base in bases {
        names.push(base.clone());
        names.push(format!("_S_{base}"));
        names.push(format!("_C_{base}"));
    }
    let is_menu = nif.components().any(|component| {
        component
            .as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case("resmenu")
    });
    let mut exact = Vec::new();
    let mut dirs = Vec::new();
    if let Some(dir) = nif.parent() {
        // `1.tga` is a face plate name, not a real file; the class folders
        // already ship `fighter-m-face000.dds` next to the set.
        if file.eq_ignore_ascii_case("1.tga") {
            exact.push(dir.join("fighter-m-face000.dds"));
        }
        dirs.push(dir.to_path_buf());
    }
    for root in roots {
        let reschar = root.join("reschar");
        dirs.push(root.clone());
        dirs.push(reschar.join("Common"));
        dirs.push(reschar.join("Common").join("M"));
        dirs.push(reschar.join("Common").join("F"));
        // Detail layers (`25detail.tga`, `01detail.tga`) have their own
        // folder; the NIFs reference them by bare name.
        dirs.push(reschar.join("HDetail"));
        dirs.push(root.join("resmap").join("fieldTexture"));
        dirs.push(root.join("resmenu"));
        dirs.push(root.join("resmenu").join("common"));
        dirs.push(root.join("resmenu").join("game"));
    }

    if let Some(path) = exact.into_iter().find(|path| path.is_file()) {
        return Some(path);
    }
    for dir in &dirs {
        for name in &names {
            let path = dir.join(name);
            if path.is_file() {
                return Some(path);
            }
        }
    }

    // Menu textures never live in `reschar`; scanning that tree would only
    // delay the first menu frame and still miss the file.
    if is_menu {
        return None;
    }
    // Last resort: the file lives in another class folder than the one the
    // part was loaded from (`elf-f-hair000.dds` ships in every class folder,
    // while the shared hair NIF sits in `Common/M`).
    for root in roots {
        for name in &names {
            if let Some(path) = index_lookup(root, name) {
                return Some(path);
            }
        }
    }
    None
}

pub fn load_image(path: &Path) -> Option<Image> {
    let image = image::open(path).ok()?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();

    Some(Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    ))
}


pub fn index_lookup(root: &Path, file: &str) -> Option<PathBuf> {
    static INDEX: OnceLock<Mutex<Option<(PathBuf, HashMap<String, PathBuf>)>>> = OnceLock::new();
    let cache = INDEX.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().ok()?;
    let stale = guard
        .as_ref()
        .map(|(cached, _)| cached.as_path() != root)
        .unwrap_or(true);
    if stale {
        let mut map = HashMap::new();
        collect_textures(&root.join("reschar"), &mut map);
        *guard = Some((root.to_path_buf(), map));
    }
    guard
        .as_ref()?
        .1
        .get(&file.to_ascii_lowercase())
        .cloned()
}

pub fn collect_textures(dir: &Path, out: &mut HashMap<String, PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_textures(&path, out);
            continue;
        }
        let is_texture = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                ext.eq_ignore_ascii_case("dds")
                    || ext.eq_ignore_ascii_case("tga")
                    || ext.eq_ignore_ascii_case("png")
            });
        if !is_texture {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        out.entry(name.to_ascii_lowercase()).or_insert(path);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        address_modes, apply_effect_sampler, apply_sampler, generate_mip_chain,
        pixel_data_to_image, sampler_filters, strip_locale_suffix, tex_desc_transform,
        texture_from_desc, texture_slot_desc, texture_slot_trace, TextureRef, TextureSlot,
    };
    use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler};
    use bevy::prelude::*;
    use fiesta_nif::{
        Block, MipMap, Nif, NifHeader, Palette, PixelData, PixelFormatInfo, SourceTexture, TexDesc,
        Texturing, VERSION_20_0_0_4,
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

    #[test]
    fn authored_filter_mode_is_carried_by_the_texture_ref() {
        let nif = test_nif(vec![Block::SourceTexture(SourceTexture {
            use_external: 1,
            file_name: "cloud.dds".to_string(),
            ..Default::default()
        })]);
        let desc = TexDesc {
            source: 0,
            clamp_mode: 1,
            filter_mode: 2,
            ..Default::default()
        };
        match texture_from_desc(&nif, &desc).expect("texture ref") {
            TextureRef::External {
                name,
                clamp_mode,
                filter_mode,
            } => {
                assert_eq!(name, "cloud.dds");
                assert_eq!(clamp_mode, 1);
                assert_eq!(filter_mode, 2);
            }
            TextureRef::Internal { .. } | TextureRef::Cube { .. } => {
                panic!("expected an external texture")
            }
        }
    }

    fn desc(uv_set: u32) -> TexDesc {
        TexDesc {
            uv_set,
            ..Default::default()
        }
    }

    #[test]
    fn every_authored_texture_slot_has_a_typed_descriptor() {
        let mut texturing = Texturing::default();
        texturing.base_texture = Some(desc(0));
        texturing.dark_texture = Some(desc(1));
        texturing.detail_texture = Some(desc(2));
        texturing.gloss_texture = Some(desc(3));
        texturing.glow_texture = Some(desc(4));
        texturing.bump_texture = Some(desc(5));
        texturing.decal_textures = vec![Some(desc(6)), None, None, None];
        texturing.shader_textures = vec![fiesta_nif::ShaderTexDesc {
            texture: Some(desc(7)),
            map_id: 1,
        }];

        for (slot, uv_set) in [
            (TextureSlot::Base, 0),
            (TextureSlot::Dark, 1),
            (TextureSlot::Detail, 2),
            (TextureSlot::Gloss, 3),
            (TextureSlot::Glow, 4),
            (TextureSlot::Bump, 5),
            (TextureSlot::Decal(0), 6),
            (TextureSlot::Shader(0), 7),
        ] {
            let desc = texture_slot_desc(&texturing, slot).expect("slot descriptor");
            assert_eq!(desc.uv_set, uv_set, "{slot:?}");
        }
        assert_eq!(TextureSlot::Base.index(), 0);
        assert_eq!(TextureSlot::Dark.index(), 1);
        assert_eq!(TextureSlot::Detail.index(), 2);
        assert_eq!(TextureSlot::Gloss.index(), 3);
        assert_eq!(TextureSlot::Glow.index(), 4);
        assert_eq!(TextureSlot::Bump.index(), 5);
        assert_eq!(TextureSlot::Decal(3).index(), 9);
        assert_eq!(TextureSlot::Shader(0).index(), 10);
        assert_eq!(TextureSlot::Shader(2).index(), 12);
        assert_eq!(TextureSlot::from_index(0), Some(TextureSlot::Base));
        assert_eq!(TextureSlot::from_index(5), Some(TextureSlot::Bump));
        assert_eq!(TextureSlot::from_index(9), Some(TextureSlot::Decal(3)));
        assert_eq!(TextureSlot::from_index(12), Some(TextureSlot::Shader(2)));
        assert_eq!(TextureSlot::from_index(13), None);
        assert!(texture_slot_desc(&texturing, TextureSlot::Decal(1)).is_none());
    }

    #[test]
    fn locale_suffix_maps_to_the_base_texture() {
        assert_eq!(
            strip_locale_suffix("Account_SvList_US.tga").as_deref(),
            Some("Account_SvList.tga")
        );
        assert_eq!(strip_locale_suffix("Login.tga"), None);
        assert_eq!(strip_locale_suffix("ServerName_03.tga"), None);
        assert_eq!(strip_locale_suffix("skin_de.tga"), None);
    }

    #[test]
    fn address_modes_follow_the_wrap_bits() {
        use bevy::image::ImageAddressMode::{ClampToEdge, Repeat};
        assert_eq!(address_modes(0), (ClampToEdge, ClampToEdge));
        assert_eq!(address_modes(1), (Repeat, ClampToEdge));
        assert_eq!(address_modes(2), (ClampToEdge, Repeat));
        assert_eq!(address_modes(3), (Repeat, Repeat));
        // The authored sky/water flags set both wrap bits plus unrelated
        // alpha flags (0xC3); those planes tile.
        assert_eq!(address_modes(0xC3), (Repeat, Repeat));
    }

    #[test]
    fn filter_modes_map_to_the_authored_sampler() {
        assert_eq!(
            sampler_filters(0),
            (
                ImageFilterMode::Nearest,
                ImageFilterMode::Nearest,
                ImageFilterMode::Nearest,
                1
            )
        );
        assert_eq!(
            sampler_filters(1),
            (
                ImageFilterMode::Linear,
                ImageFilterMode::Linear,
                ImageFilterMode::Nearest,
                1
            )
        );
        assert_eq!(
            sampler_filters(2),
            (
                ImageFilterMode::Linear,
                ImageFilterMode::Linear,
                ImageFilterMode::Linear,
                1
            )
        );
        assert_eq!(
            sampler_filters(3),
            (
                ImageFilterMode::Nearest,
                ImageFilterMode::Nearest,
                ImageFilterMode::Nearest,
                1
            )
        );
        assert_eq!(
            sampler_filters(4),
            (
                ImageFilterMode::Nearest,
                ImageFilterMode::Nearest,
                ImageFilterMode::Linear,
                1
            )
        );
        assert_eq!(
            sampler_filters(5),
            (
                ImageFilterMode::Linear,
                ImageFilterMode::Linear,
                ImageFilterMode::Nearest,
                1
            )
        );
        assert_eq!(
            sampler_filters(6),
            (
                ImageFilterMode::Linear,
                ImageFilterMode::Linear,
                ImageFilterMode::Linear,
                8
            )
        );
        assert_eq!(
            sampler_filters(99),
            (
                ImageFilterMode::Linear,
                ImageFilterMode::Linear,
                ImageFilterMode::Linear,
                1
            ),
            "unknown mode falls back to trilinear, never nearest"
        );
    }

    #[test]
    fn sampler_applies_every_clamp_mode_and_the_filter() {
        for (clamp, expected_u, expected_v) in [
            (
                0,
                ImageAddressMode::ClampToEdge,
                ImageAddressMode::ClampToEdge,
            ),
            (1, ImageAddressMode::Repeat, ImageAddressMode::ClampToEdge),
            (2, ImageAddressMode::ClampToEdge, ImageAddressMode::Repeat),
            (3, ImageAddressMode::Repeat, ImageAddressMode::Repeat),
        ] {
            let mut image = Image::default();
            apply_sampler(&mut image, clamp, 2);
            let ImageSampler::Descriptor(desc) = &image.sampler else {
                panic!("expected a descriptor sampler");
            };
            assert_eq!(desc.address_mode_u, expected_u, "clamp {clamp}");
            assert_eq!(desc.address_mode_v, expected_v, "clamp {clamp}");
            assert_eq!(desc.address_mode_w, expected_v, "clamp {clamp}");
            assert_eq!(desc.mipmap_filter, ImageFilterMode::Linear);
        }
    }

    #[test]
    fn embedded_pixel_data_keeps_the_authored_mip_chain() {
        let format = PixelFormatInfo {
            pixel_format: 1,
            bits_per_pixel: 32,
            red_mask: 0x00ff_0000,
            green_mask: 0x0000_ff00,
            blue_mask: 0x0000_00ff,
            alpha_mask: 0xff00_0000,
            ..Default::default()
        };
        let mut data = Vec::new();
        for _ in 0..4 {
            data.extend_from_slice(&[255, 0, 0, 255]);
        }
        data.extend_from_slice(&[0, 255, 0, 128]);
        let pixel_data = PixelData {
            format,
            num_mipmaps: 2,
            mipmaps: vec![
                MipMap {
                    width: 2,
                    height: 2,
                    offset: 0,
                },
                MipMap {
                    width: 1,
                    height: 1,
                    offset: 16,
                },
            ],
            data,
            ..Default::default()
        };
        let nif = test_nif(Vec::new());
        let image = pixel_data_to_image(&nif, &pixel_data).expect("embedded image");
        assert_eq!(image.texture_descriptor.mip_level_count, 2);
        assert_eq!(image.width(), 2);
        assert_eq!(image.height(), 2);
        assert_eq!(image.data.as_ref().map(Vec::len), Some(20));
        assert_eq!(
            &image.data.as_ref().unwrap()[16..20],
            &[0, 255, 0, 128]
        );
    }

    #[test]
    fn external_mip_chain_is_generated_with_alpha_weighting() {
        let mut data = Vec::new();
        for _ in 0..2 {
            for _ in 0..2 {
                data.extend_from_slice(&[255, 0, 0, 255]);
            }
        }
        let mut image = Image::new(
            bevy::render::render_resource::Extent3d {
                width: 2,
                height: 2,
                depth_or_array_layers: 1,
            },
            bevy::render::render_resource::TextureDimension::D2,
            data,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::MAIN_WORLD,
        );
        generate_mip_chain(&mut image);
        assert_eq!(image.texture_descriptor.mip_level_count, 2);
        assert_eq!(image.data.as_ref().map(Vec::len), Some(16 + 4));
        assert_eq!(&image.data.as_ref().unwrap()[16..20], &[255, 0, 0, 255]);
    }

    #[test]
    fn real_cloud_or_foliage_texture_uses_mips_and_linear_filtering() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping real texture test");
            return;
        };
        let path = std::path::PathBuf::from(root).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping real texture test", path.display());
            return;
        };
        let Ok(nif) = fiesta_nif::parse(&data) else {
            eprintln!("{} unparsable: skipping real texture test", path.display());
            return;
        };
        let source = nif.blocks.iter().find_map(|block| {
            let Block::SourceTexture(source) = block else {
                return None;
            };
            let lower = source.file_name.to_ascii_lowercase();
            let wanted = ["reaf", "leaf", "cloud", "sky"]
                .iter()
                .any(|needle| lower.contains(needle));
            (wanted && source.use_external == 0 && source.pixel_data >= 0).then_some(source)
        });
        let Some(source) = source else {
            eprintln!("no embedded cloud/foliage source in LoginBackground");
            return;
        };
        let texture = TextureRef::Internal {
            index: source.pixel_data,
            name: source.file_name.clone(),
            clamp_mode: 3,
            filter_mode: 2,
        };
        let image = super::load_texture(&nif, &path, &[], &texture).expect("real texture");
        assert!(
            image.texture_descriptor.mip_level_count > 1,
            "{} must keep its authored mip chain",
            source.file_name
        );
        let ImageSampler::Descriptor(sampler) = &image.sampler else {
            panic!("expected a descriptor sampler");
        };
        assert_eq!(sampler.mag_filter, ImageFilterMode::Linear);
        assert_eq!(sampler.min_filter, ImageFilterMode::Linear);
        assert_eq!(sampler.mipmap_filter, ImageFilterMode::Linear);
        eprintln!(
            "real texture {} mips={} size={}x{}",
            source.file_name,
            image.texture_descriptor.mip_level_count,
            image.width(),
            image.height()
        );
    }

    #[test]
    fn real_png_decodes_to_rgba() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping PNG test");
            return;
        };
        let path = std::path::PathBuf::from(root).join("resmenu/Collect/Max/Ape01.png");
        let image = super::load_image(&path).expect("real PNG decode");
        let width = image.width();
        let height = image.height();
        assert!(width > 0 && height > 0);
        assert_eq!(
            image.texture_descriptor.format,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb
        );
        let data = image.data.as_ref().expect("RGBA bytes");
        assert_eq!(data.len(), (width * height * 4) as usize);
        assert!(
            data.chunks_exact(4).any(|pixel| pixel[3] < 255),
            "Ape01.png must keep its alpha channel"
        );
    }

    #[test]
    fn indexed_pixel_data_uses_the_authored_palette() {
        let palette = Palette {
            has_alpha: 1,
            entries: vec![[255, 0, 0, 255], [0, 255, 0, 128], [0, 0, 255, 0]],
        };
        let pixel_data = PixelData {
            format: PixelFormatInfo {
                pixel_format: 2,
                bits_per_pixel: 8,
                ..Default::default()
            },
            palette: 0,
            num_mipmaps: 1,
            mipmaps: vec![MipMap {
                width: 2,
                height: 1,
                offset: 0,
            }],
            data: vec![0, 1],
            num_pixels: 2,
            num_faces: 1,
            ..Default::default()
        };
        let nif = test_nif(vec![
            Block::Palette(palette),
            Block::PixelData(pixel_data.clone()),
        ]);
        let image = pixel_data_to_image(&nif, &pixel_data).expect("palette image");
        assert_eq!(image.texture_descriptor.mip_level_count, 1);
        assert_eq!(
            image.data.as_deref(),
            Some([255, 0, 0, 255, 0, 255, 0, 128].as_slice())
        );
    }

    #[test]
    fn real_indexed_palette_texture_decodes() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping palette fixture");
            return;
        };
        let path = std::path::PathBuf::from(root).join("resmap/field/Urg/filddoll.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping palette fixture", path.display());
            return;
        };
        let Ok(nif) = fiesta_nif::parse(&data) else {
            eprintln!("{} unparsable: skipping palette fixture", path.display());
            return;
        };
        let (_, pixel_data) = nif
            .blocks
            .iter()
            .enumerate()
            .find_map(|(index, block)| match block {
                Block::PixelData(pixel_data)
                    if pixel_data.palette >= 0
                        && pixel_data.format.bits_per_pixel == 8
                        && pixel_data.mipmaps.len() > 1 =>
                {
                    Some((index, pixel_data))
                }
                _ => None,
            })
            .expect("indexed palette pixel data");
        let image = pixel_data_to_image(&nif, pixel_data).expect("palette fixture image");
        assert!(image.width() > 1 && image.height() > 1);
        assert!(image.texture_descriptor.mip_level_count > 1);
        let Block::Palette(palette) =
            crate::map_animation::block_ref(&nif, pixel_data.palette).expect("palette block")
        else {
            panic!("palette ref is not NiPalette");
        };
        let first = pixel_data.data.first().copied().expect("first index") as usize;
        let expected = palette.entries.get(first).expect("palette entry");
        assert_eq!(
            &image.data.as_ref().expect("RGBA bytes")[0..4],
            expected.as_slice()
        );
    }

    #[test]
    fn real_cube_map_uploads_all_six_faces_and_mips() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping cube-map fixture");
            return;
        };
        let path =
            std::path::PathBuf::from(root).join("resmap/field/UrgSwa01/UrgSwa_swamp.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping cube-map fixture", path.display());
            return;
        };
        let Ok(nif) = fiesta_nif::parse(&data) else {
            eprintln!("{} unparsable: skipping cube-map fixture", path.display());
            return;
        };
        let (index, pixel_data) = nif
            .blocks
            .iter()
            .enumerate()
            .find_map(|(index, block)| match block {
                Block::PixelData(pixel_data) if pixel_data.num_faces == 6 => {
                    Some((index, pixel_data))
                }
                _ => None,
            })
            .expect("six-face cube source");
        let texture = TextureRef::Cube {
            index: index as i32,
            name: "cube".to_string(),
            clamp_mode: 3,
            filter_mode: 2,
        };
        let image = super::load_cube_texture(&nif, &path, &[], &texture).expect("cube image");
        assert_eq!(
            image.texture_descriptor.dimension,
            bevy::render::render_resource::TextureDimension::D2
        );
        assert_eq!(image.texture_descriptor.size.depth_or_array_layers, 6);
        assert!(image.texture_view_descriptor.is_some_and(|view| {
            view.dimension == Some(bevy::render::render_resource::TextureViewDimension::Cube)
        }));
        assert_eq!(
            image.texture_descriptor.mip_level_count,
            pixel_data.mipmaps.len() as u32
        );
        let expected = pixel_data
            .mipmaps
            .iter()
            .map(|mip| (mip.width * mip.height * 4) as usize)
            .sum::<usize>()
            * 6;
        assert_eq!(image.data.as_ref().map(Vec::len), Some(expected));
        let face_bytes = expected / 6;
        let data = image.data.as_ref().expect("cube bytes");
        assert_ne!(
            &data[0..face_bytes],
            &data[face_bytes..face_bytes * 2],
            "six faces must not repeat face 0"
        );
        let ImageSampler::Descriptor(sampler) = &image.sampler else {
            panic!("expected a cube sampler");
        };
        assert_eq!(sampler.mipmap_filter, ImageFilterMode::Linear);

        // The 2D material path keeps a marked face-0 fallback.
        let fallback = super::load_texture(&nif, &path, &[], &texture).expect("2D fallback");
        assert_eq!(
            fallback.texture_descriptor.dimension,
            bevy::render::render_resource::TextureDimension::D2
        );
        assert_eq!(fallback.width(), pixel_data.mipmaps[0].width);
    }

    #[test]
    fn non_six_face_cube_source_is_typed_none() {
        let pixel_data = PixelData {
            format: PixelFormatInfo {
                pixel_format: 4,
                ..Default::default()
            },
            num_mipmaps: 1,
            mipmaps: vec![MipMap {
                width: 4,
                height: 4,
                offset: 0,
            }],
            data: vec![0; 8],
            num_pixels: 8,
            num_faces: 3,
            ..Default::default()
        };
        let nif = test_nif(Vec::new());
        assert!(pixel_data_to_image(&nif, &pixel_data).is_none());
    }

    #[test]
    fn effect_sampler_maps_filter_and_clamp() {
        let mut image = Image::default();
        apply_effect_sampler(&mut image, 0, 2);
        let ImageSampler::Descriptor(desc) = &image.sampler else {
            panic!("expected a descriptor sampler");
        };
        assert_eq!(desc.address_mode_u, ImageAddressMode::ClampToEdge);
        assert_eq!(desc.address_mode_v, ImageAddressMode::ClampToEdge);
        assert_eq!(desc.mag_filter, ImageFilterMode::Linear);
        assert_eq!(desc.min_filter, ImageFilterMode::Linear);
        assert_eq!(desc.mipmap_filter, ImageFilterMode::Linear);
        assert_eq!(desc.anisotropy_clamp, 1);

        apply_effect_sampler(&mut image, 3, 6);
        let ImageSampler::Descriptor(desc) = &image.sampler else {
            panic!("expected a descriptor sampler");
        };
        assert_eq!(desc.address_mode_u, ImageAddressMode::Repeat);
        assert_eq!(desc.address_mode_v, ImageAddressMode::Repeat);
        assert_eq!(desc.mipmap_filter, ImageFilterMode::Linear);
        assert_eq!(desc.anisotropy_clamp, 8);
    }

    #[test]
    fn tex_desc_transform_pivots_and_translates() {
        let desc = fiesta_nif::TexDesc {
            has_transform: true,
            translation: (0.1, 0.2),
            scale: (2.0, 3.0),
            rotation: 0.0,
            center: (0.5, 0.5),
            ..Default::default()
        };
        let point = tex_desc_transform(&desc).transform_point2(Vec2::new(0.5, 0.5));
        assert!((point.x - 0.6).abs() < 1e-5);
        assert!((point.y - 0.7).abs() < 1e-5);
    }

    #[test]
    fn texture_slot_trace_reports_slots_uv_sets_and_transforms() {
        use fiesta_nif::{NifHeader, SourceTexture, VERSION_20_0_0_4};

        let nif = Nif {
            header: NifHeader {
                magic: "Gamebryo File Format, Version 20.0.0.4".to_string(),
                version: VERSION_20_0_0_4,
                legacy: false,
                legacy_101: false,
                endian: 1,
                user_version: 0,
                num_blocks: 1,
                block_types: vec!["NiSourceTexture".to_string()],
                block_type_index: vec![0],
                groups: Vec::new(),
                header_len: 0,
            },
            blocks: vec![Block::SourceTexture(SourceTexture {
                use_external: 1,
                file_name: "tex/base.dds".to_string(),
                ..Default::default()
            })],
            block_offsets: vec![0],
            footer: Vec::new(),
            roots: vec![0],
        };
        let texturing = Texturing {
            base: Default::default(),
            apply_mode: 0,
            texture_count: 1,
            base_texture: Some(TexDesc {
                source: 0,
                clamp_mode: 2,
                filter_mode: 1,
                uv_set: 1,
                has_transform: true,
                translation: (0.1, 0.2),
                scale: (1.0, 1.0),
                rotation: 0.0,
                transform_method: 0,
                center: (0.0, 0.0),
            }),
            dark_texture: None,
            detail_texture: None,
            gloss_texture: None,
            glow_texture: None,
            bump_texture: None,
            bump_luma_scale: 0.0,
            bump_luma_offset: 0.0,
            bump_matrix: [1.0, 0.0, 0.0, 1.0],
            decal_textures: Vec::new(),
            shader_textures: Vec::new(),
        };
        let trace = texture_slot_trace(&nif, &texturing);
        assert_eq!(trace.len(), 1);
        let entry = &trace[0];
        assert_eq!(entry.slot, 0);
        assert_eq!(entry.kind, "base");
        assert_eq!(entry.texture, "tex/base.dds");
        assert_eq!(entry.uv_set, 1);
        assert_eq!(entry.clamp_mode, 2);
        assert_eq!(entry.filter_mode, 1);
        assert!(entry.has_transform);
        assert!((entry.matrix[0] - 1.0).abs() < 1e-6);
        assert!((entry.matrix[3] - 1.0).abs() < 1e-6);
        assert!((entry.translation[0] - 0.1).abs() < 1e-6);
        assert!((entry.translation[1] - 0.2).abs() < 1e-6);
    }

    #[test]
    fn real_login_nif_texture_slots_match_the_authored_property() {
        use fiesta_nif::Block;
        use std::path::Path;

        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping texture slot trace");
            return;
        };
        let path = Path::new(&root).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping texture slot trace", path.display());
            return;
        };
        let Ok(nif) = fiesta_nif::parse(&data) else {
            eprintln!("{} unparsable: skipping texture slot trace", path.display());
            return;
        };
        let mut checked = 0;
        for block in &nif.blocks {
            let (Block::TriStrips(geom) | Block::TriShape(geom)) = block else {
                continue;
            };
            let Some(texturing) = crate::texture::find_texturing(&nif, geom) else {
                continue;
            };
            let trace = texture_slot_trace(&nif, texturing);
            if trace.is_empty() {
                continue;
            }
            for entry in &trace {
                assert!(!entry.texture.is_empty(), "slot {} has no texture", entry.slot);
                let slot = TextureSlot::from_index(entry.slot)
                    .unwrap_or_else(|| panic!("trace slot {} is not a texture slot", entry.slot));
                let desc = texture_slot_desc(texturing, slot)
                    .unwrap_or_else(|| panic!("slot {} has no descriptor", entry.slot));
                assert_eq!(entry.uv_set, desc.uv_set, "slot {} uv set", entry.slot);
                assert_eq!(entry.clamp_mode, desc.clamp_mode, "slot {} clamp", entry.slot);
                assert_eq!(entry.filter_mode, desc.filter_mode, "slot {} filter", entry.slot);
            }
            checked += 1;
            break;
        }
        assert!(checked > 0, "login NIF has a texturing property");
    }
}
