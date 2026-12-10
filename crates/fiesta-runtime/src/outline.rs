//! Normal-expansion line/outline pass (`NPLine`, `NPAniLine`, `PgLine`,
//! `PgAniLine`).
//!
//! The authored line shaders expand every vertex along its normal by the
//! app-supplied line size and output the line colour. The runtime applies the
//! same generic pass to any mesh, so static and CPU-skinned animated meshes
//! share one path. No `NiLines` block occurs in the audited corpora; the
//! authored line techniques are outline passes over authored geometry.

use bevy::{
    asset::{load_internal_asset, uuid_handle},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        mesh::MeshVertexBufferLayoutRef,
        render_resource::{
            AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        },
    },
    shader::{Shader, ShaderRef},
};
use fiesta_links::{FallbackReason, ValueSource};

pub const OUTLINE_SHADER: Handle<Shader> =
    uuid_handle!("2c8f4a51-6d3e-4b7a-9f10-5a1d2e8c7b63");

/// Line colour has no authored NIF link; the client supplies `c3` from the
/// engine. It stays a marked fallback until an original-client frame fixes it.
pub const OUTLINE_COLOR: ValueSource<[f32; 4]> = ValueSource::Fallback {
    value: [0.02, 0.02, 0.02, 1.0],
    reason: FallbackReason::VisualSignoffOpen,
};

/// Line size has no authored NIF link; the client supplies `c4`. The value is
/// in object-space units, matching the vertex shader's `position += normal *
/// line_size`.
pub const OUTLINE_WIDTH: ValueSource<f32> = ValueSource::Fallback {
    value: 0.08,
    reason: FallbackReason::VisualSignoffOpen,
};

/// Width used by the in-game authored-line/forced-outline path. The menu
/// scene is large, so the user-requested visual preset uses a thicker hull
/// than the per-part default. It stays a marked fallback.
pub const OUTLINE_SCENE_WIDTH: ValueSource<f32> = ValueSource::Fallback {
    value: 0.5,
    reason: FallbackReason::VisualSignoffOpen,
};

/// One shared material for scene-build outline hulls.
pub fn scene_outline_material() -> OutlineMaterial {
    OutlineMaterial {
        params: OutlineParams {
            width: OUTLINE_SCENE_WIDTH.value(),
            ..OutlineParams::default()
        },
    }
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct OutlineParams {
    pub color: Vec4,
    pub width: f32,
    pub _padding: Vec3,
}

impl Default for OutlineParams {
    fn default() -> Self {
        let color = OUTLINE_COLOR.value();
        Self {
            color: Vec4::from_array(color),
            width: OUTLINE_WIDTH.value(),
            _padding: Vec3::ZERO,
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
pub struct OutlineMaterial {
    #[uniform(0)]
    pub params: OutlineParams,
}

impl Material for OutlineMaterial {
    fn vertex_shader() -> ShaderRef {
        OUTLINE_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        OUTLINE_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }

    fn depth_bias(&self) -> f32 {
        0.0
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// The normal-expansion pass renders the back faces; the default mesh
    /// pipeline culls them, so the line material must opt out.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Registers the outline material and its internal shader.
pub struct OutlinePlugin;

impl Plugin for OutlinePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<OutlineMaterial>::default());
        load_internal_asset!(
            app,
            OUTLINE_SHADER,
            "outline.wesl",
            Shader::from_wesl
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{OUTLINE_COLOR, OUTLINE_WIDTH};
    use fiesta_links::{FallbackReason, ValueSource};

    #[test]
    fn outline_constants_are_marked_visual_fallbacks() {
        match OUTLINE_COLOR {
            ValueSource::Fallback { reason, .. } => {
                assert_eq!(reason, FallbackReason::VisualSignoffOpen);
            }
            _ => panic!("line colour must stay a marked fallback"),
        }
        match OUTLINE_WIDTH {
            ValueSource::Fallback { reason, .. } => {
                assert_eq!(reason, FallbackReason::VisualSignoffOpen);
            }
            _ => panic!("line width must stay a marked fallback"),
        }
    }
}
