//! Fiesta detail-map material (F3.1).
//!
//! This is the first Bevy integration moved out of `game/src/main.rs`. The
//! parser and link layers have no Bevy dependency; this crate is where Bevy
//! resources, plugins and components start to live.

use bevy::{
    asset::{load_internal_asset, uuid_handle},
    pbr::{
        ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
    },
    prelude::*,
    render::{
        mesh::MeshVertexBufferLayoutRef,
        render_resource::{
            AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        },
    },
    shader::{Shader, ShaderRef},
};

use crate::render_state::{RenderState, RenderStateKey};
use fiesta_links::{FallbackReason, ValueSource};

/// Material with the Fiesta detail-map slot, used by maps and by hair dye.
///
/// The base texture uses UV0. The detail texture uses its own UV set, usually
/// UV1 for maps and UV0 for hair, and is combined with the base colour before
/// Bevy applies vertex colours, alpha and lighting. Map details use the
/// 0.5-neutral form `offset 0.5, gain 1`; hair dye textures are 1x1 colours
/// centred on 0.5 and use `offset 0, gain 2` so a mid-grey dye leaves the base
/// unchanged (D0075).
pub type MapMaterial = ExtendedMaterial<StandardMaterial, MapDetail>;

pub const MAP_DETAIL_SHADER: Handle<Shader> =
    uuid_handle!("6f1d8a0e-2b7c-4c1e-9d3a-8b5f0c2e7a41");

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
#[bind_group_data(RenderStateKey)]
pub struct MapDetail {
    #[texture(100)]
    #[sampler(101)]
    pub detail_texture: Option<Handle<Image>>,
    #[texture(103)]
    #[sampler(104)]
    pub dark_texture: Option<Handle<Image>>,
    #[texture(105)]
    #[sampler(106)]
    pub gloss_texture: Option<Handle<Image>>,
    #[texture(107)]
    #[sampler(108)]
    pub glow_texture: Option<Handle<Image>>,
    #[texture(109)]
    #[sampler(110)]
    pub bump_texture: Option<Handle<Image>>,
    #[texture(111)]
    #[sampler(112)]
    pub decal0_texture: Option<Handle<Image>>,
    #[texture(113)]
    #[sampler(114)]
    pub decal1_texture: Option<Handle<Image>>,
    #[texture(115)]
    #[sampler(116)]
    pub decal2_texture: Option<Handle<Image>>,
    #[texture(117)]
    #[sampler(118)]
    pub decal3_texture: Option<Handle<Image>>,
    #[texture(119)]
    #[sampler(120)]
    pub shader0_texture: Option<Handle<Image>>,
    #[texture(121)]
    #[sampler(122)]
    pub shader1_texture: Option<Handle<Image>>,
    #[texture(123)]
    #[sampler(124)]
    pub shader2_texture: Option<Handle<Image>>,
    #[texture(125)]
    #[sampler(126)]
    pub effect_texture: Option<Handle<Image>>,
    /// Authored `Glass` environment cube (`NiSourceCubeMap`). The 2D material
    /// slots keep their face-0 fallback; the glass path samples the cube.
    #[texture(127, dimension = "cube")]
    #[sampler(128)]
    pub env_cube_texture: Option<Handle<Image>>,
    /// Authored `Glass` rainbow strip (`Rainbow.tga`).
    #[texture(129)]
    #[sampler(130)]
    pub rainbow_texture: Option<Handle<Image>>,
    /// Authored toon ramp (`ressystem/CarToonShade.bmp`). Toon-marked shapes
    /// sample it at the first directional light's `N dot L`.
    #[texture(131)]
    #[sampler(132)]
    pub toon_ramp_texture: Option<Handle<Image>>,
    #[uniform(102)]
    pub params: MapDetailParams,
    /// Authored Ni render-state properties for pipeline specialization.
    pub render_state: RenderState,
}

impl From<&MapDetail> for RenderStateKey {
    fn from(material: &MapDetail) -> Self {
        material.render_state.key()
    }
}

/// Per-slot UV transform. Slot indices follow the authored texture slots:
/// 0 base, 1 dark, 2 detail, 3 gloss, 4 glow, 5 bump, 6 decal 0.
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct SlotUv {
    /// Column-major 2x2 matrix.
    pub matrix: Vec4,
    pub translation: Vec2,
    pub uv_set: u32,
    pub _padding: u32,
}

impl Default for SlotUv {
    fn default() -> Self {
        Self {
            matrix: Vec4::new(1.0, 0.0, 0.0, 1.0),
            translation: Vec2::ZERO,
            uv_set: 0,
            _padding: 0,
        }
    }
}

impl SlotUv {
    pub fn from_affine(transform: bevy::math::Affine2, uv_set: u32) -> Self {
        let matrix = transform.matrix2.to_cols_array();
        Self {
            matrix: Vec4::from_array(matrix),
            translation: transform.translation,
            uv_set,
            _padding: 0,
        }
    }
}

/// Upper bound for lights with a non-empty `DynamicEffect.affected_nodes`
/// list. Each record is 80 bytes; eight records keep the material uniform
/// small while covering authored scene-graph masks.
pub const MAX_MASKED_LIGHTS: usize = 8;

/// A light whose authored `affected_nodes` list is non-empty. Bevy clusters
/// lights per view, so such a light cannot be expressed as a `PointLight`,
/// `SpotLight` or `DirectionalLight`; the authored material path evaluates it
/// per part instead.
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct MaskedLight {
    /// `xyz` is the world position for point and spot lights, `w` the range.
    pub position_range: Vec4,
    /// `xyz` is the authored light direction (light to scene), `w` is the
    /// kind: 0 ambient, 1 directional, 2 point, 3 spot.
    pub direction_kind: Vec4,
    /// Diffuse radiance after the dimmer and attenuation reference scale.
    pub color: Vec4,
    /// `rgb` is the specular radiance, `w` is the cosine of the spot outer
    /// angle.
    pub specular_cone: Vec4,
    /// `x` is the cosine of the spot inner angle.
    pub cone_inner: Vec4,
}

impl Default for MaskedLight {
    fn default() -> Self {
        Self {
            position_range: Vec4::ZERO,
            direction_kind: Vec4::ZERO,
            color: Vec4::ZERO,
            specular_cone: Vec4::ZERO,
            cone_inner: Vec4::ZERO,
        }
    }
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct MapDetailParams {
    pub detail_strength: f32,
    pub detail_uv_set: u32,
    pub detail_offset: f32,
    pub detail_gain: f32,
    /// Column-major 2x2 texture transform for the animated detail UV.
    pub detail_uv_matrix: Vec4,
    pub detail_uv_translation: Vec2,
    pub _padding: Vec2,
    /// `NiMaterialProperty.ambient` in RGB. `w` is the legacy-lighting flag:
    /// 1 applies the authored ambient/specular/emissive model, 0 keeps the
    /// existing PBR behaviour (hair dye and other non-NIF materials).
    pub ambient_color: Vec4,
    /// `NiMaterialProperty.specular` in RGB; `w` is the authored gloss power.
    pub specular_color: Vec4,
    /// `NiMaterialProperty.emissive` in RGB, alpha unused. The legacy shader
    /// multiplies it by the base texture, matching the D3D fixed-function
    /// lighting result.
    pub emissive_color: Vec4,
    /// `x` bump luma scale, `y` bump luma offset, `z` bump strength, `w`
    /// unused.
    pub texture_params: Vec4,
    /// `RenderState::shader_flags`: bit 0 specular enabled, bit 1 flat
    /// shading, bit 2 dither.
    pub render_flags: u32,
    /// Authored `NiAlphaProperty` test function; 8 disables the test.
    pub alpha_test_function: u32,
    /// Authored test reference in 0..1.
    pub alpha_test_reference: f32,
    /// Authored texture-slot bits. Low bits select slots; bits 16..19 hold
    /// the authored `NiTexturingProperty.apply_mode`.
    pub texture_flags: u32,
    pub decal_count: u32,
    pub shader_count: u32,
    /// Authored alpha/vertex-colour blend family: 0 none, 1
    /// `AlphaTextureBlender`, 2 `VCAlphaTextureBlender`.
    pub blend_mode: u32,
    /// Shader-map index (0..2) for `Texture1`.
    pub blend_texture1: u32,
    /// Shader-map index (0..2) for `Texture2`.
    pub blend_texture2: u32,
    /// Shader-map index (0..2) for the alpha selector.
    pub blend_alpha: u32,
    /// Shader-map index (0..2) for the VCAlpha detail map.
    pub blend_detail: u32,
    /// 0 base, 1 dark, 2 detail, 3 gloss, 4 glow, 5 bump, 6..9 decal 0..3,
    /// 10..12 shader maps 0..2.
    pub slot_uv: [SlotUv; 13],
    /// `x` coordinate generation, `y` texture type, `z` plane enable, `w`
    /// supported flag.
    pub effect_params: Vec4,
    pub effect_projection: [Vec4; 3],
    pub effect_translation: Vec4,
    pub effect_plane: Vec4,
    /// Number of valid records in `masked_lights`.
    pub masked_light_count: u32,
    /// Bit `i` selects `masked_lights[i]` for this part.
    pub masked_light_mask: u32,
    pub _padding2: Vec2,
    pub masked_lights: [MaskedLight; MAX_MASKED_LIGHTS],
    /// `Glass` authored constants: `rgb` base colour, `w` enabled flag.
    pub glass_base_color: Vec4,
    /// `x` refraction scale, `y` reflection scale, `z` index-of-refraction
    /// ratio, `w` ambient.
    pub glass_scales: Vec4,
    /// `x` rainbow spread, `y` rainbow scale, `zw` padding.
    pub glass_rainbow: Vec4,
}

impl MapDetailParams {
    pub const TEXTURE_DARK: u32 = 1 << 0;
    pub const TEXTURE_GLOSS: u32 = 1 << 1;
    pub const TEXTURE_GLOW: u32 = 1 << 2;
    pub const TEXTURE_BUMP: u32 = 1 << 3;
    pub const TEXTURE_DECAL0: u32 = 1 << 4;
    pub const TEXTURE_DECAL1: u32 = 1 << 5;
    pub const TEXTURE_DECAL2: u32 = 1 << 6;
    pub const TEXTURE_DECAL3: u32 = 1 << 7;
    pub const TEXTURE_SHADER0: u32 = 1 << 8;
    pub const TEXTURE_SHADER1: u32 = 1 << 9;
    pub const TEXTURE_SHADER2: u32 = 1 << 10;
    pub const TEXTURE_BASE_FROM_SHADER: u32 = 1 << 11;
    pub const TEXTURE_EFFECT: u32 = 1 << 12;
    pub const APPLY_MODE_SHIFT: u32 = 16;

    /// No authored two-texture blend.
    pub const BLEND_NONE: u32 = 0;
    /// `AlphaTextureBlender`: mix `Texture1`/`Texture2` by `AlphaBlendMap`
    /// alpha.
    pub const BLEND_ALPHA_TEXTURE: u32 = 1;
    /// `VCAlphaTextureBlender`: mix `Texture1`/`Texture2` by vertex alpha,
    /// then apply the authored detail map.
    pub const BLEND_VERTEX_ALPHA: u32 = 2;
    /// `PgTerrain`: `Texture1 * vertex colour`, alpha multiplied by the
    /// authored `AlphaBlendMap`.
    pub const TERRAIN_ALPHA: u32 = 3;
    /// `PgTerrain_NL`: `Texture1 * vertex colour` without the alpha stage.
    pub const TERRAIN_BASE: u32 = 4;

    pub fn with_apply_mode(mut self, mode: u32) -> Self {
        self.texture_flags = (self.texture_flags & 0xFFFF) | ((mode & 0xF) << Self::APPLY_MODE_SHIFT);
        self
    }

    pub fn apply_mode(&self) -> u32 {
        (self.texture_flags >> Self::APPLY_MODE_SHIFT) & 0xF
    }
}

impl Default for MapDetailParams {
    fn default() -> Self {
        Self {
            detail_strength: 0.0,
            detail_uv_set: 0,
            detail_offset: 0.5,
            detail_gain: 1.0,
            detail_uv_matrix: Vec4::new(1.0, 0.0, 0.0, 1.0),
            detail_uv_translation: Vec2::ZERO,
            _padding: Vec2::ZERO,
            ambient_color: Vec4::ZERO,
            specular_color: Vec4::new(1.0, 1.0, 1.0, 10.0),
            emissive_color: Vec4::ZERO,
            texture_params: Vec4::new(1.0, 0.0, 1.0, 0.0),
            render_flags: 1,
            alpha_test_function: 8,
            alpha_test_reference: 0.0,
            texture_flags: 0,
            decal_count: 0,
            shader_count: 0,
            blend_mode: Self::BLEND_NONE,
            blend_texture1: 0,
            blend_texture2: 1,
            blend_alpha: 2,
            blend_detail: 2,
            slot_uv: [SlotUv::default(); 13],
            effect_params: Vec4::ZERO,
            effect_projection: [
                Vec4::new(1.0, 0.0, 0.0, 0.0),
                Vec4::new(0.0, 1.0, 0.0, 0.0),
                Vec4::new(0.0, 0.0, 1.0, 0.0),
            ],
            effect_translation: Vec4::ZERO,
            effect_plane: Vec4::ZERO,
            masked_light_count: 0,
            masked_light_mask: 0,
            _padding2: Vec2::ZERO,
            masked_lights: [MaskedLight::default(); MAX_MASKED_LIGHTS],
            glass_base_color: Vec4::new(1.0, 1.0, 1.0, 0.0),
            glass_scales: Vec4::new(1.0, 1.0, 1.14, 0.2),
            glass_rainbow: Vec4::new(0.18, 0.2, 0.0, 0.0),
        }
    }
}

/// Mirror of `map_detail.wesl::AUTHORED_SPECULAR_SCALE`.
///
/// The authored `NiMaterialProperty.specular` colour and glossiness are read
/// from every NIF; this global scale is the only non-authored factor on top.
/// User decision 2026-12-11: 0.0 (Shine off while calibrating the rest
/// of the look; previously 0.25 from 2026-12-08, before that 0.5). It
/// stays a marked fallback with the stable `VISUAL_SIGNOFF_OPEN` reason
/// until an original-client frame fixes the intensity. The shader
/// constant is the runtime consumer; a unit test keeps both values in
/// sync. No per-asset scale exists.
pub const AUTHORED_SPECULAR_SCALE: ValueSource<f32> = ValueSource::Fallback {
    value: 0.0,
    reason: FallbackReason::VisualSignoffOpen,
};

/// Bevy's `StandardMaterial::default().reflectance`. Non-authored materials
/// keep this PBR default; authored legacy materials set `0.0` so Bevy's
/// dielectric specular is not counted twice next to `map_detail.wesl`.
pub const PBR_DEFAULT_REFLECTANCE: f32 = 0.5;

/// Gamebryo gloss (`NiMaterialProperty.glossiness`, a Blinn-Phong power) to
/// Bevy perceptual roughness.
///
/// The standard Blinn-Phong/GGX conversion is `alpha = sqrt(2 / (p + 2))`.
/// Bevy squares `perceptual_roughness` to obtain `alpha`, so the perceptual
/// value is `alpha.sqrt() = (2 / (p + 2)).powf(0.25)`.
///
/// This mapping remains a documented Assumption (`VISUAL_SIGNOFF_OPEN`,
/// NIF-P9.10): no public Gamebryo source or original-client frame proves the
/// exponent. It is a formula, not a per-asset constant.
pub fn gloss_to_perceptual_roughness(glossiness: f32) -> f32 {
    let power = glossiness.max(1.0);
    ((2.0 / (power + 2.0)).sqrt()).sqrt().clamp(0.04, 1.0)
}

/// Converts one authored sRGB channel to linear.
///
/// NIF `NiMaterialProperty` colours are authored in sRGB, while the detail
/// shader computes in linear light. The vertex-colour path already uses this
/// conversion; material channels must follow the same rule or the diffuse /
/// ambient / specular / emissive balance is wrong.
pub fn srgb_channel_to_linear(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// Authored `NiMaterialProperty` channels prepared for `MapMaterial`.
#[derive(Clone, Debug)]
pub struct AuthoredMaterial {
    pub diffuse: Color,
    pub emissive: LinearRgba,
    pub ambient: Vec4,
    pub specular: Vec4,
    pub emissive_color: Vec4,
    pub perceptual_roughness: f32,
}

/// Debug calibration for the emissive term: exported materials carry
/// near-white emissive almost everywhere (42/46 in `selectBack.nif`),
/// which cannot be real incandescence — the original client shows no
/// such flat floor. `FIESTA_EMISSIVE_SCALE` scales the term while the
/// correct gate (glow-texture presence) is measured.
fn emissive_scale() -> f32 {
    std::env::var("FIESTA_EMISSIVE_SCALE")
        .ok()
        .and_then(|value| value.parse::<f32>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0)
        .unwrap_or(1.0)
}

impl AuthoredMaterial {
    pub fn from_nif(material: &fiesta_nif::Material, legacy: bool) -> Self {
        let emissive_scale = emissive_scale();
        Self {
            diffuse: Color::srgba(
                material.diffuse.r,
                material.diffuse.g,
                material.diffuse.b,
                material.alpha,
            ),
            // Bevy adds emissive untextured. Fiesta's fixed-function path
            // multiplies it by the base texture, so the legacy path carries it
            // in `emissive_color` and leaves StandardMaterial black.
            emissive: if legacy {
                LinearRgba::rgb(0.0, 0.0, 0.0)
            } else {
                LinearRgba::rgb(
                    srgb_channel_to_linear(material.emissive.r) * emissive_scale,
                    srgb_channel_to_linear(material.emissive.g) * emissive_scale,
                    srgb_channel_to_linear(material.emissive.b) * emissive_scale,
                )
            },
            ambient: Vec4::new(
                srgb_channel_to_linear(material.ambient.r),
                srgb_channel_to_linear(material.ambient.g),
                srgb_channel_to_linear(material.ambient.b),
                if legacy { 1.0 } else { 0.0 },
            ),
            specular: Vec4::new(
                srgb_channel_to_linear(material.specular.r),
                srgb_channel_to_linear(material.specular.g),
                srgb_channel_to_linear(material.specular.b),
                material.glossiness.max(1.0),
            ),
            emissive_color: Vec4::new(
                srgb_channel_to_linear(material.emissive.r) * emissive_scale,
                srgb_channel_to_linear(material.emissive.g) * emissive_scale,
                srgb_channel_to_linear(material.emissive.b) * emissive_scale,
                0.0,
            ),
            perceptual_roughness: gloss_to_perceptual_roughness(material.glossiness),
        }
    }

    pub fn fallback() -> Self {
        Self {
            diffuse: Color::WHITE,
            emissive: LinearRgba::rgb(0.0, 0.0, 0.0),
            ambient: Vec4::ZERO,
            specular: Vec4::new(1.0, 1.0, 1.0, 10.0),
            emissive_color: Vec4::ZERO,
            perceptual_roughness: 1.0,
        }
    }
}

impl MaterialExtension for MapDetail {
    fn fragment_shader() -> ShaderRef {
        MAP_DETAIL_SHADER.into()
    }

    /// `in.uv_b` only exists when the mesh layout carries UV1. Maps author
    /// detail on UV1; hair NIFs only ship UV0 and would fail shader
    /// validation on an unconditional `uv_b` access.
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if layout.0.contains(Mesh::ATTRIBUTE_UV_1) {
            if let Some(fragment) = descriptor.fragment.as_mut() {
                fragment.shader_defs.push("DETAIL_UV_B".into());
            }
        }
        key.bind_group_data.apply(descriptor);
        Ok(())
    }
}

/// Registers the material and its internal shader. The game no longer needs
/// to know the shader UUID or the `wesl` file path.
pub struct FiestaMaterialPlugin;

impl Plugin for FiestaMaterialPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<MapMaterial>::default());
        load_internal_asset!(app, MAP_DETAIL_SHADER, "map_detail.wesl", Shader::from_wesl);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_specular_scale_is_the_user_signed_off_value() {
        assert!((AUTHORED_SPECULAR_SCALE.value() - 0.0).abs() < 1e-6);
        match AUTHORED_SPECULAR_SCALE {
            ValueSource::Fallback { reason, .. } => {
                assert_eq!(reason, FallbackReason::VisualSignoffOpen);
            }
            _ => panic!("specular scale must stay a marked fallback"),
        }
        assert!(
            include_str!("map_detail.wesl")
                .contains("const AUTHORED_SPECULAR_SCALE: f32 = 0.0;"),
            "map_detail.wesl must use the same specular scale"
        );
    }

    #[test]
    fn non_legacy_reflectance_is_the_bevy_pbr_default() {
        assert!(
            (StandardMaterial::default().reflectance - PBR_DEFAULT_REFLECTANCE).abs() < 1e-6
        );
    }

    #[test]
    fn gloss_maps_to_a_monotonic_perceptual_roughness() {
        let gloss_10 = gloss_to_perceptual_roughness(10.0);
        let gloss_1 = gloss_to_perceptual_roughness(1.0);
        let gloss_100 = gloss_to_perceptual_roughness(100.0);
        assert!((gloss_10 - 0.63894).abs() < 1e-4, "{gloss_10}");
        assert!(gloss_1 > gloss_10);
        assert!(gloss_10 > gloss_100);
        assert!(gloss_100 >= 0.04);
        assert!(gloss_1 <= 1.0);
    }

    #[test]
    fn default_params_do_not_enable_the_legacy_path() {
        let params = MapDetailParams::default();
        assert_eq!(params.ambient_color, Vec4::ZERO);
        assert_eq!(params.specular_color, Vec4::new(1.0, 1.0, 1.0, 10.0));
        assert_eq!(params.emissive_color, Vec4::ZERO);
    }

    fn sample_material() -> fiesta_nif::Material {
        fiesta_nif::Material {
            ambient: fiesta_nif::Color3 {
                r: 0.1,
                g: 0.2,
                b: 0.3,
            },
            diffuse: fiesta_nif::Color3 {
                r: 0.4,
                g: 0.5,
                b: 0.6,
            },
            specular: fiesta_nif::Color3 {
                r: 0.7,
                g: 0.8,
                b: 0.9,
            },
            emissive: fiesta_nif::Color3 {
                r: 0.11,
                g: 0.22,
                b: 0.33,
            },
            glossiness: 10.0,
            alpha: 0.5,
            base: fiesta_nif::ObjectNet::default(),
        }
    }

    #[test]
    fn authored_material_maps_every_static_channel() {
        let material = sample_material();
        let linear = srgb_channel_to_linear;
        let legacy = AuthoredMaterial::from_nif(&material, true);
        assert_eq!(legacy.diffuse, Color::srgba(0.4, 0.5, 0.6, 0.5));
        assert_eq!(
            legacy.ambient,
            Vec4::new(linear(0.1), linear(0.2), linear(0.3), 1.0)
        );
        assert_eq!(
            legacy.specular,
            Vec4::new(linear(0.7), linear(0.8), linear(0.9), 10.0)
        );
        assert_eq!(legacy.emissive, LinearRgba::rgb(0.0, 0.0, 0.0));
        assert_eq!(
            legacy.emissive_color,
            Vec4::new(linear(0.11), linear(0.22), linear(0.33), 0.0)
        );
        assert!((legacy.perceptual_roughness - 0.63894).abs() < 1e-4);

        let standard = AuthoredMaterial::from_nif(&material, false);
        assert_eq!(standard.ambient.w, 0.0);
        assert_eq!(
            standard.emissive,
            LinearRgba::rgb(linear(0.11), linear(0.22), linear(0.33))
        );
    }

    #[test]
    fn authored_channels_share_the_srgb_to_linear_rule() {
        assert!((srgb_channel_to_linear(0.0) - 0.0).abs() < 1e-6);
        assert!((srgb_channel_to_linear(1.0) - 1.0).abs() < 1e-6);
        assert!((srgb_channel_to_linear(0.5) - 0.21404114).abs() < 1e-6);
        // Diffuse goes through Color::srgba; its linear value must match the
        // same transfer function used for the Vec4 channels.
        let material = sample_material();
        let authored = AuthoredMaterial::from_nif(&material, true);
        let diffuse = authored.diffuse.to_linear();
        assert!((diffuse.red - srgb_channel_to_linear(material.diffuse.r)).abs() < 1e-6);
        assert!((diffuse.green - srgb_channel_to_linear(material.diffuse.g)).abs() < 1e-6);
        assert!((diffuse.blue - srgb_channel_to_linear(material.diffuse.b)).abs() < 1e-6);
        for (authored, raw) in [
            (authored.ambient.x, material.ambient.r),
            (authored.ambient.y, material.ambient.g),
            (authored.ambient.z, material.ambient.b),
            (authored.specular.x, material.specular.r),
            (authored.specular.y, material.specular.g),
            (authored.specular.z, material.specular.b),
            (authored.emissive_color.x, material.emissive.r),
            (authored.emissive_color.y, material.emissive.g),
            (authored.emissive_color.z, material.emissive.b),
        ] {
            assert!((authored - srgb_channel_to_linear(raw)).abs() < 1e-6);
        }
    }

    #[test]
    fn texture_slot_flags_and_apply_mode_are_packed() {
        let mut params = MapDetailParams::default();
        params.texture_flags = MapDetailParams::TEXTURE_DARK
            | MapDetailParams::TEXTURE_GLOW
            | MapDetailParams::TEXTURE_DECAL0;
        params = params.with_apply_mode(1);
        assert_eq!(
            params.texture_flags & 0xFFFF,
            MapDetailParams::TEXTURE_DARK
                | MapDetailParams::TEXTURE_GLOW
                | MapDetailParams::TEXTURE_DECAL0
        );
        assert_eq!(params.apply_mode(), 1);
        params = params.with_apply_mode(2);
        assert_eq!(params.apply_mode(), 2);
        assert_eq!(
            params.texture_flags & 0xFFFF,
            MapDetailParams::TEXTURE_DARK
                | MapDetailParams::TEXTURE_GLOW
                | MapDetailParams::TEXTURE_DECAL0
        );
    }

    #[test]
    fn slot_uv_preserves_the_authored_affine_transform() {
        let affine = bevy::math::Affine2::from_translation(Vec2::new(0.25, -0.5));
        let slot = SlotUv::from_affine(affine, 1);
        assert_eq!(slot.uv_set, 1);
        assert_eq!(slot.translation, Vec2::new(0.25, -0.5));
        assert_eq!(slot.matrix, Vec4::new(1.0, 0.0, 0.0, 1.0));
    }
}
