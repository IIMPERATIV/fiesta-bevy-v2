//! Authored shader inventory and runtime mapping (SHADER-001).
//!
//! The client's `shader/` directory contains Gamebryo `.NSB`/`.NSF` files,
//! DirectX 9 `.fx` effects, `.hlsl` source and `.vsh` vertex shaders. Bevy
//! cannot load those artefacts, so this module records the authored names and
//! maps them to the runtime material path or to a typed missing capability.
//!
//! The registry is keyed by authored name and role, never by file path or
//! scene name. [`SHADER_FILES`] is the separate file inventory used to prove
//! that every local shader artefact has a role.

/// Material family an authored shader belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShaderRole {
    /// `AlphaTextureBlender` / `AlphaTextureBlender11`: two textures blended
    /// by the alpha of a third map.
    AlphaBlend,
    /// `VCAlphaTextureBlender`: two textures blended by vertex-colour alpha,
    /// followed by a detail map.
    VertexAlphaBlend,
    /// `PgTerrain` / `PgTerrain_NL`: terrain base plus alpha-blend map.
    Terrain,
    /// `FxSkinning*` base/detail/dark/gloss character materials.
    Skinning,
    /// `FxSkinningShadow`: the skinned shadow pass.
    SkinningShadow,
    /// `NPToon` / `NPAniToon` / `NsPgToon*`: toon shading.
    Toon,
    /// `NPLine` / `NPAniLine` / `PgLine` / `PgAniLine`: line rendering.
    Line,
    /// `ComplexGlassT`: transparent environment/rainbow glass.
    Glass,
    /// `FxGlowScreenEffect` and its downsample/blur passes.
    GlowScreen,
    /// `FxSkinning_Greyscale` / `FxNoSkinning_Greyscale`.
    Grayscale,
    /// `FxSkinning_SpactralGlow` / `FxNoSkinning_SpactralGlow` and the
    /// dark/gloss variants in `SpactralGlow.fx`.
    SpectralGlow,
}

/// The runtime path an authored shader is mapped to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShaderTarget {
    /// The existing `MapMaterial`/`map_detail.wesl` extension.
    MapMaterial,
    /// Bevy's `StandardMaterial` (including its built-in skinning and shadow
    /// passes).
    StandardMaterial,
    /// A dedicated `MaterialExtension` shader.
    MaterialExtension,
    /// A Bevy post-process pass.
    PostProcess,
}

/// A shader capability that is not implemented yet. The task ID is the
/// follow-up work order; the reason is the stable fallback ID used by traces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShaderGap {
    TerrainMaterial,
    SkinningAndShadow,
    ToonAndLine,
    Glass,
    ScreenEffect,
}

impl ShaderGap {
    pub const fn task(self) -> &'static str {
        match self {
            Self::TerrainMaterial => "SHADER-004",
            Self::SkinningAndShadow => "SHADER-003",
            Self::ToonAndLine => "SHADER-005",
            Self::Glass => "SHADER-006",
            Self::ScreenEffect => "SHADER-007",
        }
    }

    pub const fn reason(self) -> &'static str {
        match self {
            Self::TerrainMaterial => "SHADER_TERRAIN_MISSING",
            Self::SkinningAndShadow => "SHADER_SKINNING_MISSING",
            Self::ToonAndLine => "SHADER_TOON_LINE_MISSING",
            Self::Glass => "SHADER_GLASS_MISSING",
            Self::ScreenEffect => "SHADER_SCREEN_EFFECT_MISSING",
        }
    }
}

/// How far the mapped runtime path has progressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShaderStatus {
    /// The target exists and is used, but authored semantics are still being
    /// closed by the follow-up task.
    Partial,
    /// The target does not exist yet; the gap is explicit.
    Missing(ShaderGap),
}

/// One registry row, keyed by authored name and role.
#[derive(Debug, Clone, Copy)]
pub struct ShaderEntry {
    pub role: ShaderRole,
    /// Authored shader or technique names that select this role. Lookups are
    /// case-insensitive; the spellings are the ones shipped in the client.
    pub authored_names: &'static [&'static str],
    pub target: ShaderTarget,
    pub status: ShaderStatus,
    /// Follow-up port task.
    pub follow_up: &'static str,
    /// Required authored texture inputs.
    pub textures: &'static [&'static str],
    /// Required authored uniforms or constants.
    pub uniforms: &'static [&'static str],
    /// Required authored render state.
    pub render_state: &'static [&'static str],
}

/// Authored shader registry. The order is the report order, not a priority.
pub const SHADER_LIBRARY: &[ShaderEntry] = &[
    ShaderEntry {
        role: ShaderRole::AlphaBlend,
        authored_names: &["AlphaTextureBlender", "AlphaTextureBlender11"],
        target: ShaderTarget::MapMaterial,
        status: ShaderStatus::Partial,
        follow_up: "SHADER-002",
        textures: &["Texture1", "Texture2", "AlphaBlendMap"],
        uniforms: &["WorldViewProj", "lights"],
        render_state: &["alpha_blend", "alpha_test", "texture_slots", "lighting"],
    },
    ShaderEntry {
        role: ShaderRole::VertexAlphaBlend,
        authored_names: &["VCAlphaTextureBlender"],
        target: ShaderTarget::MapMaterial,
        status: ShaderStatus::Partial,
        follow_up: "SHADER-002",
        textures: &["Texture1", "Texture2", "Detail"],
        uniforms: &["WorldViewProj", "lights"],
        render_state: &[
            "vertex_color_alpha",
            "texture_slots",
            "alpha_blend_disabled",
            "alpha_test_disabled",
        ],
    },
    ShaderEntry {
        role: ShaderRole::Terrain,
        authored_names: &["PgTerrain", "PgTerrain_NL"],
        target: ShaderTarget::MapMaterial,
        status: ShaderStatus::Missing(ShaderGap::TerrainMaterial),
        follow_up: "SHADER-004",
        textures: &["Texture1", "AlphaBlendMap"],
        uniforms: &["WorldViewProj", "lights"],
        render_state: &["alpha_blend", "color_vertex", "lighting", "no_lighting_variant"],
    },
    ShaderEntry {
        role: ShaderRole::Skinning,
        authored_names: &[
            "FxSkinningBaseMap",
            "FxSkinningBaseMap_NoPixelShader",
            "FxSkinningBaseMapWithOutLine",
            "FxSkinningHairDetailMap",
            "FxSkinningHairDetailMap_NoPixelShader",
            "FxSkinningDMWithOutLine",
        ],
        target: ShaderTarget::StandardMaterial,
        status: ShaderStatus::Partial,
        follow_up: "SHADER-003",
        textures: &["BaseMap", "DarkMap", "DetailMap", "DecalMap", "GlossMap", "ReflectionMap"],
        uniforms: &[
            "WorldViewProj",
            "lights",
            "material",
            "g_fSoftSkin",
            "g_fHairSkin",
            "g_fLambSkin",
        ],
        render_state: &["skinning", "vertex_color", "alpha_test", "alpha_blend", "outline"],
    },
    ShaderEntry {
        role: ShaderRole::SkinningShadow,
        authored_names: &["FxSkinningShadow", "FxSkinningShadow_NoPixelShader"],
        target: ShaderTarget::StandardMaterial,
        status: ShaderStatus::Partial,
        follow_up: "SHADER-003",
        textures: &["BaseMap"],
        uniforms: &["WorldViewProj", "lights"],
        render_state: &["skinning", "shadow_pass", "alpha_test"],
    },
    ShaderEntry {
        role: ShaderRole::Toon,
        authored_names: &["NPToon", "NPAniToon", "NsPgToonAni", "NsPgToonNoAni"],
        target: ShaderTarget::MaterialExtension,
        status: ShaderStatus::Missing(ShaderGap::ToonAndLine),
        follow_up: "SHADER-005",
        textures: &["toon_ramp"],
        uniforms: &["WorldViewProj", "line_color", "light_direction"],
        render_state: &["toon_ramp", "single_light", "vertex_color"],
    },
    ShaderEntry {
        role: ShaderRole::Line,
        authored_names: &["NPLine", "NPAniLine", "PgLine", "PgAniLine"],
        target: ShaderTarget::MaterialExtension,
        status: ShaderStatus::Missing(ShaderGap::ToonAndLine),
        follow_up: "SHADER-005",
        textures: &[],
        uniforms: &["WorldViewProj", "line_color", "line_size", "ambient"],
        render_state: &["line_expansion", "vertex_color"],
    },
    ShaderEntry {
        role: ShaderRole::Glass,
        authored_names: &["Glass", "ComplexGlassT"],
        target: ShaderTarget::MaterialExtension,
        status: ShaderStatus::Missing(ShaderGap::Glass),
        follow_up: "SHADER-006",
        textures: &["EnvMap", "RainbowMap"],
        uniforms: &[
            "WorldViewProj",
            "InvWorldView",
            "baseColor",
            "refractionScale",
            "reflectionScale",
            "indexOfRefractionRatio",
            "ambient",
            "rainbowSpread",
            "rainbowScale",
        ],
        render_state: &["transparent", "reflection", "refraction"],
    },
    ShaderEntry {
        role: ShaderRole::GlowScreen,
        authored_names: &[
            "FxGlowScreenEffect",
            "FxDownScale4x4Filter",
            "FxDownScale4x4Filter_BasicFilter",
            "FxDownScale2x2Filter",
            "FxDownScale2x2Filter_BasicFilter",
            "FxBlurringFilter",
            "FxBlurringFilter_BasicFilter",
            "FxGlownessBlurringFilter",
            "FxGlownessBlurringFilter_BasicFilter",
        ],
        target: ShaderTarget::PostProcess,
        status: ShaderStatus::Missing(ShaderGap::ScreenEffect),
        follow_up: "SHADER-007",
        textures: &["SourceMap", "GlowMap"],
        uniforms: &[
            "g_fDownScaleOffsets",
            "g_fSampleOffsets",
            "g_fSampleWeights",
            "g_fGlowness",
            "g_fBlendFactor",
            "g_ScreenSift",
        ],
        render_state: &["screen_effect"],
    },
    ShaderEntry {
        role: ShaderRole::Grayscale,
        authored_names: &["FxSkinning_Greyscale", "FxNoSkinning_Greyscale", "Grayscale"],
        target: ShaderTarget::PostProcess,
        status: ShaderStatus::Missing(ShaderGap::ScreenEffect),
        follow_up: "SHADER-007",
        textures: &["BaseMap"],
        uniforms: &["WorldViewProj"],
        render_state: &["screen_effect", "skinning_variant"],
    },
    ShaderEntry {
        role: ShaderRole::SpectralGlow,
        authored_names: &[
            "FxSkinning_SpactralGlow",
            "FxNoSkinning_SpactralGlow",
            "FxSkinningDarkMap",
            "FxSkinningDarkMap_PerVertex",
            "FxSkinningDarkMap_NoPixelShader",
            "FxSkinningGlossMap",
            "FxSkinningGlossMap_PerVertex",
            "FxSkinningGlossMap_OnlyBasemap",
            "FxSkinningGlossMap_OnlyBasemap_NoPixelShader",
            "SpactralGlow",
            "SpectralGlow",
        ],
        target: ShaderTarget::PostProcess,
        status: ShaderStatus::Missing(ShaderGap::ScreenEffect),
        follow_up: "SHADER-007",
        textures: &["BaseMap", "DarkMap", "GlossMap"],
        uniforms: &["WorldViewProj", "lights", "g_fTime"],
        render_state: &["screen_effect", "skinning_variant"],
    },
];

/// Look up an authored shader or technique name.
///
/// Unknown names return `None`; a consumer must report them instead of
/// silently falling back to a per-asset material.
pub fn lookup(authored_name: &str) -> Option<&'static ShaderEntry> {
    SHADER_LIBRARY.iter().find(|entry| {
        entry
            .authored_names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(authored_name))
    })
}

/// File kind in the client `shader/` directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderFileKind {
    /// `.NSB`: compiled Gamebryo shader.
    CompiledShader,
    /// `.NSF`: Gamebryo shader definition.
    ShaderDefinition,
    /// `.fx`: DirectX 9 Effects file.
    Effect,
    /// `.hlsl`: HLSL source.
    HlslSource,
    /// `.vsh`: vertex shader source/assembly.
    VertexShader,
}

impl ShaderFileKind {
    pub fn from_extension(extension: &str) -> Option<Self> {
        match extension.to_ascii_lowercase().as_str() {
            "nsb" => Some(Self::CompiledShader),
            "nsf" => Some(Self::ShaderDefinition),
            "fx" => Some(Self::Effect),
            "hlsl" => Some(Self::HlslSource),
            "vsh" => Some(Self::VertexShader),
            _ => None,
        }
    }
}

/// One file in the local client `shader/` directory. This table is evidence,
/// not registry keying: the mapping above is keyed by authored name and role.
#[derive(Debug, Clone, Copy)]
pub struct ShaderFile {
    pub file: &'static str,
    pub kind: ShaderFileKind,
    pub role: ShaderRole,
}

pub const SHADER_FILES: &[ShaderFile] = &[
    ShaderFile { file: "AlphaTextureBlender.NSB", kind: ShaderFileKind::CompiledShader, role: ShaderRole::AlphaBlend },
    ShaderFile { file: "AlphaTextureBlender.NSF", kind: ShaderFileKind::ShaderDefinition, role: ShaderRole::AlphaBlend },
    ShaderFile { file: "AlphaTextureBlender11.NSB", kind: ShaderFileKind::CompiledShader, role: ShaderRole::AlphaBlend },
    ShaderFile { file: "AlphaTextureBlender11.NSF", kind: ShaderFileKind::ShaderDefinition, role: ShaderRole::AlphaBlend },
    ShaderFile { file: "VCAlphaTextureBlender.NSB", kind: ShaderFileKind::CompiledShader, role: ShaderRole::VertexAlphaBlend },
    ShaderFile { file: "VCAlphaTextureBlender.NSF", kind: ShaderFileKind::ShaderDefinition, role: ShaderRole::VertexAlphaBlend },
    ShaderFile { file: "PgTerrain.NSB", kind: ShaderFileKind::CompiledShader, role: ShaderRole::Terrain },
    ShaderFile { file: "PgTerrain.NSF", kind: ShaderFileKind::ShaderDefinition, role: ShaderRole::Terrain },
    ShaderFile { file: "PgTerrain_NL.NSB", kind: ShaderFileKind::CompiledShader, role: ShaderRole::Terrain },
    ShaderFile { file: "Skinning.fx", kind: ShaderFileKind::Effect, role: ShaderRole::Skinning },
    ShaderFile { file: "FxSkinning_Shadow.fx", kind: ShaderFileKind::Effect, role: ShaderRole::SkinningShadow },
    ShaderFile { file: "NPToon.vsh", kind: ShaderFileKind::VertexShader, role: ShaderRole::Toon },
    ShaderFile { file: "NPAniToon.vsh", kind: ShaderFileKind::VertexShader, role: ShaderRole::Toon },
    ShaderFile { file: "NPLine.vsh", kind: ShaderFileKind::VertexShader, role: ShaderRole::Line },
    ShaderFile { file: "NPAniLine.vsh", kind: ShaderFileKind::VertexShader, role: ShaderRole::Line },
    ShaderFile { file: "PgLine.vsh", kind: ShaderFileKind::VertexShader, role: ShaderRole::Line },
    ShaderFile { file: "PgAniLine.vsh", kind: ShaderFileKind::VertexShader, role: ShaderRole::Line },
    ShaderFile { file: "Glass.NSB", kind: ShaderFileKind::CompiledShader, role: ShaderRole::Glass },
    ShaderFile { file: "Glass.hlsl", kind: ShaderFileKind::HlslSource, role: ShaderRole::Glass },
    ShaderFile { file: "FxGlowScreenEffect.fx", kind: ShaderFileKind::Effect, role: ShaderRole::GlowScreen },
    ShaderFile { file: "Grayscale.fx", kind: ShaderFileKind::Effect, role: ShaderRole::Grayscale },
    ShaderFile { file: "SpactralGlow.fx", kind: ShaderFileKind::Effect, role: ShaderRole::SpectralGlow },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn inventory_covers_the_client_shader_directory() {
        assert_eq!(SHADER_FILES.len(), 22);
        let extensions: HashSet<&str> = SHADER_FILES
            .iter()
            .map(|file| file.file.rsplit('.').next().unwrap())
            .collect();
        assert_eq!(
            extensions,
            HashSet::from(["NSB", "NSF", "fx", "hlsl", "vsh"])
        );
        for file in SHADER_FILES {
            let extension = file.file.rsplit('.').next().unwrap();
            assert_eq!(
                ShaderFileKind::from_extension(extension),
                Some(file.kind),
                "{} extension kind",
                file.file
            );
        }
    }

    #[test]
    fn registry_names_are_unique_and_resolve_case_insensitively() {
        let mut names = HashSet::new();
        for entry in SHADER_LIBRARY {
            assert!(!entry.authored_names.is_empty(), "{:?}", entry.role);
            assert!(entry.follow_up.starts_with("SHADER-"), "{:?}", entry.role);
            for name in entry.authored_names {
                assert!(names.insert(name.to_ascii_lowercase()), "duplicate {name}");
                let mapped = lookup(name).expect("name resolves");
                assert_eq!(mapped.role, entry.role);
                let upper = lookup(&name.to_ascii_uppercase()).expect("upper-case name resolves");
                assert_eq!(upper.role, entry.role);
            }
        }
        assert!(lookup("not-a-shader").is_none());
    }

    #[test]
    fn every_role_has_a_file_and_a_registry_row() {
        let file_roles: HashSet<ShaderRole> =
            SHADER_FILES.iter().map(|file| file.role).collect();
        let entry_roles: HashSet<ShaderRole> =
            SHADER_LIBRARY.iter().map(|entry| entry.role).collect();
        assert_eq!(file_roles, entry_roles);
    }

    #[test]
    fn task_spellings_and_gaps_are_explicit() {
        assert_eq!(lookup("SpectralGlow").unwrap().role, ShaderRole::SpectralGlow);
        assert_eq!(lookup("SpactralGlow").unwrap().role, ShaderRole::SpectralGlow);
        assert_eq!(lookup("Glass").unwrap().role, ShaderRole::Glass);
        for entry in SHADER_LIBRARY {
            if let ShaderStatus::Missing(gap) = entry.status {
                assert_eq!(gap.task(), entry.follow_up);
                assert!(!gap.reason().is_empty());
            }
        }
    }
}
