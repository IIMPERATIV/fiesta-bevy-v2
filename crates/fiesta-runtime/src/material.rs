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
pub struct MapDetail {
    #[texture(100)]
    #[sampler(101)]
    pub detail_texture: Option<Handle<Image>>,
    #[uniform(102)]
    pub params: MapDetailParams,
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
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if layout.0.contains(Mesh::ATTRIBUTE_UV_1) {
            if let Some(fragment) = descriptor.fragment.as_mut() {
                fragment.shader_defs.push("DETAIL_UV_B".into());
            }
        }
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
