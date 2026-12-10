//! Explicit per-type translation manifest for the NIF audit.
//!
//! `Decode` is what the parser produces. `Eval`/`Apply` are what the runtime
//! actually does with those fields, not what the parser preserved. `Verify`
//! names the strongest evidence currently available. Anything not proven is
//! deliberately `None`/`Partial`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decode {
    Typed,
    Opaque,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    None,
    Input,
    Partial,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[allow(dead_code)]
pub enum Verify {
    None,
    Unit,
    Visual,
    Client,
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub decode: Decode,
    pub eval: Stage,
    pub apply: Stage,
    pub verify: Verify,
    pub evidence: &'static str,
    pub note: &'static str,
}

const fn t(
    eval: Stage,
    apply: Stage,
    verify: Verify,
    evidence: &'static str,
    note: &'static str,
) -> Spec {
    Spec {
        decode: Decode::Typed,
        eval,
        apply,
        verify,
        evidence,
        note,
    }
}

/// Every serialized type the parser knows (the 116-type registry: 113 shipped
/// corpus types, two BSpline variants with no corpus instances, and
/// `NiPSysEmitterCtlrData` from Shine 2005).
pub const ALL_TYPES: &[&str] = &[
    "NiAlphaController",
    "NiAlphaProperty",
    "NiAmbientLight",
    "NiBSplineBasisData",
    "NiBSplineCompFloatInterpolator",
    "NiBSplineCompPoint3Interpolator",
    "NiBSplineCompTransformInterpolator",
    "NiBSplineData",
    "NiBillboardNode",
    "NiBlendAccumTransformInterpolator",
    "NiBlendBoolInterpolator",
    "NiBlendFloatInterpolator",
    "NiBoneLODController",
    "NiBoolData",
    "NiBoolInterpolator",
    "NiBoolTimelineInterpolator",
    "NiBooleanExtraData",
    "NiCamera",
    "NiCollisionData",
    "NiColorData",
    "NiColorExtraData",
    "NiControllerManager",
    "NiControllerSequence",
    "NiDefaultAVObjectPalette",
    "NiDirectionalLight",
    "NiDitherProperty",
    "NiFlipController",
    "NiFloatData",
    "NiFloatExtraData",
    "NiFloatInterpolator",
    "NiFogProperty",
    "NiGeomMorpherController",
    "NiIntegerExtraData",
    "NiIntegersExtraData",
    "NiKeyframeController",
    "NiKeyframeData",
    "NiLODNode",
    "NiLookAtInterpolator",
    "NiMaterialColorController",
    "NiMaterialProperty",
    "NiMeshPSysData",
    "NiMeshParticleSystem",
    "NiMorphData",
    "NiMultiTargetTransformController",
    "NiNode",
    "NiPSysAgeDeathModifier",
    "NiPSysBombModifier",
    "NiPSysBoundUpdateModifier",
    "NiPSysBoxEmitter",
    "NiPSysColliderManager",
    "NiPSysColorModifier",
    "NiPSysCylinderEmitter",
    "NiPSysData",
    "NiPSysDragModifier",
    "NiPSysEmitterCtlr",
    "NiPSysEmitterCtlrData",
    "NiPSysEmitterDeclinationVarCtlr",
    "NiPSysEmitterInitialRadiusCtlr",
    "NiPSysEmitterLifeSpanCtlr",
    "NiPSysEmitterPlanarAngleVarCtlr",
    "NiPSysEmitterSpeedCtlr",
    "NiPSysGravityModifier",
    "NiPSysGravityStrengthCtlr",
    "NiPSysGrowFadeModifier",
    "NiPSysInitialRotAngleCtlr",
    "NiPSysInitialRotSpeedCtlr",
    "NiPSysMeshEmitter",
    "NiPSysMeshUpdateModifier",
    "NiPSysModifierActiveCtlr",
    "NiPSysPlanarCollider",
    "NiPSysPositionModifier",
    "NiPSysResetOnLoopCtlr",
    "NiPSysRotationModifier",
    "NiPSysSpawnModifier",
    "NiPSysSphereEmitter",
    "NiPSysSphericalCollider",
    "NiPSysUpdateCtlr",
    "NiPalette",
    "NiParticleSystem",
    "NiPathInterpolator",
    "NiPixelData",
    "NiPoint3Interpolator",
    "NiPointLight",
    "NiPortal",
    "NiPosData",
    "NiRangeLODData",
    "NiRoom",
    "NiRoomGroup",
    "NiShadeProperty",
    "NiSkinData",
    "NiSkinInstance",
    "NiSkinPartition",
    "NiSortAdjustNode",
    "NiSourceCubeMap",
    "NiSourceTexture",
    "NiSpecularProperty",
    "NiSpotLight",
    "NiStencilProperty",
    "NiStringExtraData",
    "NiStringPalette",
    "NiTextKeyExtraData",
    "NiTextureEffect",
    "NiTextureTransformController",
    "NiTexturingProperty",
    "NiTransformController",
    "NiTransformData",
    "NiTransformInterpolator",
    "NiTriShape",
    "NiTriShapeData",
    "NiTriStrips",
    "NiTriStripsData",
    "NiVertexColorProperty",
    "NiVisController",
    "NiZBufferProperty",
    "NPTR_ISShader_v2",
    "NsPgToonExtraData",
];

/// The runtime disposition of one serialized type.
pub fn spec(name: &str) -> Option<Spec> {
    Some(match name {
        // Scene graph and spatial structure.
        "NiNode" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "scene_graph::build_node_graph; map_animation::NodeAnimation::worlds",
            "World accumulation and parent propagation are covered by node/look-at tests.",
        ),
        "NiBillboardNode" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "nif_query::billboard_info; menu::scene billboard loop",
            "Modes 0..4 use the authored camera/aim/up behavior; billboardUp and the zMode10/11 emitter billboard marker are read from UserPropBuffer. billboardCenter/billboardRigid variants remain metadata.",
        ),
        "NiLODNode" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "nif_query::lod_groups/lod_level_for_distance; scene_build::build_nif_parts_runtime_lod; menu::scene",
            "Every authored child is built and tagged; the runtime switches visibility at the authored NiRangeLODData distances. NiLODNode.switch_flags and index are typed but not used.",
        ),
        "NiSortAdjustNode" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "nif_query::sort_adjust_order; scene_build::authored_order",
            "The authored subtree order is applied to cached parts; the sorting mode is exposed. Bevy's transparent queue can still depth-sort equal items.",
        ),
        "NiCamera" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "scene_camera::SceneCamera::extract/sample; scene_camera::CameraViewport/to_bevy; scene_camera::SceneCamera::lod_distance/contains_node; menu::scene::fit_background_fov",
            "Frustum and rail/aim are consumed. Both corpora author viewport 0,1,1,0, Camera Flags 0, LODAdjust 1.0 and no scene reference. A non-default viewport maps to Bevy Camera.viewport, LODAdjust multiplies LOD distances, and the scene reference filters the rendered subtree. Camera Flags is obsolete in nif.xml and carried as typed CameraFlags; screen polygon/texture arrays are deprecated and empty in both corpora.",
        ),
        "NiPortal" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "nif_query::room_graph/RoomGraph::visible",
            "Portal vertices, active flag and adjoint links drive the authored room traversal; only camera-facing active portals propagate.",
        ),
        "NiRoom" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "nif_query::room_graph/RoomInfo::room_contains",
            "World wall planes and fixture links are resolved; the authored inward half-spaces contain-test rooms.",
        ),
        "NiRoomGroup" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "nif_query::room_graph/RoomGraph::visible",
            "Room membership and shell selection follow the authored group; a group shell is visible only when no room is.",
        ),
        "NiRangeLODData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "nif_query::lod_groups/lod_level_for_distance",
            "Authored near/far ranges drive LOD visibility selection.",
        ),
        "NiDefaultAVObjectPalette" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "scene_graph::sequence_node_map",
            "Manager palettes resolve sequence node names before the scene-graph name fallback; the selected clip and its text events are printed by manager_trace. Corpus managers: 2 COMPACT / 3 LEGACY; every authored sequence node resolves through its palette.",
        ),
        "NiCollisionData" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "fiesta-nif::CollisionMode/PropagationMode; scene_build::collect_collision_volumes; scene_build::CollisionVolume::contains/sweep; collision::CollisionWorld",
            "CollisionMode and PropagationMode are typed on every volume. Both corpora: USE_OBB 17348/16819 (no authored BV; every target is a NiTriShape or NiTriStrips, so the box is derived from the target geometry bounds through the NIF-P11.0 frame), USE_ABV 7264/7162 (all with a BV, all PROPAGATE_NEVER), NOTEST 2158/2110. NOTEST is skipped; USE_ABV answers its authored AABB; USE_OBB answers the authored box when present and the derived target box otherwise. A target without geometry bounds becomes CollisionError::ObbBounds. USE_TRI, USE_NIBOUND and unknown modes are typed errors, never AABBs. Every collection skip is counted on CollisionWorld::skips; propagation is carried on each hit; the flat query has no parent aggregation.",
        ),

        // Geometry, textures, skins.
        "NiTriShape" | "NiTriStrips" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "scene_build::build_nif_parts; mesh::make_mesh",
            "Geometry, UVs and vertex colours are rendered; material semantics are audited separately.",
        ),
        "NiTriShapeData" | "NiTriStripsData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "mesh::MeshBuilder::add_geometry/add_triangles/add_strips",
            "Consumed by the owning shape; topology conversion covered by mesh tests. Gamebryo 10.1.0.0 has two measured geometry variants: the no-Group-ID schema layout (`DarkVallyWaterFall.nif`, 8853 vertices) and the Fiesta build layout with Group ID. The layout is selected per block from the serialized Has Vertices / Num Vertices flags; no per-asset branch.",
        ),
        "NiSkinInstance" | "NiSkinData" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "skin::build_skin_part/skin_positions",
            "Bones and inverse-bind matrices drive per-frame skinning.",
        ),
        "NiSkinPartition" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "skin::build_skin_part_from (partition path); skin::partition_coverage; examples/skin_partition_sweep",
            "The runtime builds per-vertex influences from the authored partition bone palette and weights; the first covering partition wins for duplicated boundary vertices, and NiSkinData is the fallback for uncovered vertices. Corpus sweep 2026-12-08: 12,001/12,874 partitions, 1,772,014/1,752,094 partition vertices, 0 uncovered, 0 runtime mismatches; the old global path would have differed on 24,339/25,410 vertices. Rigid partitions (num_weights == 0) do not occur in either corpus.",
        ),
        "NiPixelData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "texture::pixel_data_to_image",
            "Uncompressed formats 0..3 and compressed formats 4..6 (DXT1/DXT3/DXT5) decode per mip. Indexed 8-bit data with a NiPalette ref resolves through the palette; an invalid index is a typed None. Six-face data uploads as a Bevy cube view (2D slots use face 0 with TEXTURE_CUBE_CONSUMER). The authored mip chain is uploaded; a corrupt tail mip truncates the chain without hiding level 0.",
        ),
        "NiSourceTexture" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "texture::load_texture/load_texture_desc/load_cube_texture",
            "External and embedded textures are loaded for the base, dark, detail, gloss, glow, bump, decal, shader-map and texture-effect paths. The authored filter mode is carried through TextureRef and applied to the Bevy sampler; external TGA/DDS/BMP/PNG textures get a generated box-filtered mip chain. Six-face sources are a typed Cube carrier.",
        ),
        "NiSourceCubeMap" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "texture::load_cube_texture; texture::pixel_data_to_image",
            "Two six-face sources decode all faces and mips into a Bevy cube view. Ordinary 2D material slots keep face 0 as a marked TEXTURE_CUBE_CONSUMER fallback. The Glass material samples the authored cube through MapDetail::env_cube_texture (SHADER-006); the separate NiTextureEffect shader still has no cube sampler, so that consumer stage stays partial.",
        ),
        "NiPalette" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "texture::pixel_data_palette_rgba",
            "Indexed 8-bit NiPixelData resolves through the palette entries to RGBA8. The corpus has 13 palette refs; the 1x1 dye textures and the filddoll 256x256 indexed texture exercise the path. A missing block or out-of-range index is a typed None.",
        ),

        // Materials and render properties.
        "NiMaterialProperty" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "material::AuthoredMaterial; scene_build::build_nif_parts; map_detail.wesl",
            "Ambient, diffuse, specular, emissive, glossiness and alpha map to MapMaterial/MapDetailParams. All four colour channels use one sRGB-to-linear transfer (`material::srgb_channel_to_linear`), so the diffuse/ambient/specular/emissive balance stays linear. Gloss maps to perceptual roughness with (2/(p+2))^0.25 and to the Blinn-Phong power.",
        ),
        "NiTexturingProperty" => t(
            Stage::Partial,
            Stage::Partial,
            Verify::Visual,
            "texture::find_texturing/texture_slot_desc; scene_build::build_nif_parts; map_detail.wesl",
            "Base, dark, detail, gloss, glow, bump, decals 0..3 and shader slots 0..2 are consumed. TexDesc clamp mode and filter mode reach the Bevy sampler for every slot; filter modes 0..6 are mapped and an unknown mode falls back to trilinear with a typed warning naming SHADER-009. The per-slot trace is `NIF_TRACE_TEXTURES` (`texture_slot_trace`). Carrier: SHADER-009 owns the authored shader dispatch; UV2 and additional shader stages remain gaps owned by SHADER-009.",
        ),
        "NiAlphaProperty" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "render_state::RenderState::from_blocks/alpha_mode; map_detail.wesl::alpha_test_pass; material::MapDetailParams",
            "All 12 AlphaFunction values and 8 TestFunction values are typed; factors 0..10 map to a Bevy BlendState, factor 11 is an explicit gap, and the authored test function/reference reaches the shader discard.",
        ),
        "NiVertexColorProperty" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "scene_build::vertex_color_mode_props; vertex_colors; render_state::VertexColorState",
            "Vertex colour mode selects whether mesh colours are used; lighting mode 0 (emissive) maps to an unlit material and lighting mode 1 keeps lit shading. Corpus counts (COMPACT / LEGACY): vertex mode 17353/16841 (0), 1819/1820 (1), 787/750 (2); lighting mode 9005/8800 (0), 10954/10611 (1). Every authored mode reaches the material and the per-shape trace is NIF_TRACE_RENDER_STATE.",
        ),
        "NiZBufferProperty" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "render_state::RenderState::from_blocks; render_state::zbuffer_compare; render_state::RenderStateKey::apply",
            "Depth test/write/function map to the material pipeline. Gamebryo uses standard Z and Bevy renders reverse-Z, so ordered compares are mirrored; the mapping is unit-tested for every authored function and printed by NIF_TRACE_RENDER_STATE.",
        ),
        "NiStencilProperty" => t(
            Stage::Partial,
            Stage::Partial,
            Verify::Visual,
            "render_state::RenderState::from_blocks; render_state::stencil_state; render_state::RenderState::cull_mode",
            "Draw mode maps to the pipeline cull mode. Bevy's 3D pass uses Depth32Float with no stencil aspect, so compare, reference, masks and actions are applied only when the target format has a stencil aspect and are otherwise kept typed; the authored values are printed by NIF_TRACE_RENDER_STATE. This is a documented Bevy pass limitation, not a silent drop. Re-entry: a Bevy 3D target with a stencil aspect; carrier: SHADER-008.",
        ),
        "NiDitherProperty" => t(
            Stage::Partial,
            Stage::Partial,
            Verify::Visual,
            "render_state::RenderState::shader_flags; map_detail.wesl ordered 4x4 Bayer",
            "Enable maps to a shader dither (ordered 4x4 Bayer). The exact Gamebryo dither matrix is not reproduced; the authored bit and the shader flag are printed by NIF_TRACE_RENDER_STATE. Carrier: SHADER-008 (visual stack); a binary matrix anchor would replace the Bayer approximation.",
        ),
        "NiFogProperty" => t(
            Stage::Partial,
            Stage::Partial,
            Verify::Visual,
            "render_state::RenderState::from_blocks; scene_build::build_nif_parts (fog_enabled)",
            "Enable maps to StandardMaterial.fog_enabled. Authored fog colour and depth are typed and printed by NIF_TRACE_RENDER_STATE, but Bevy has no per-material fog colour/depth slot; that is the remaining documented engine gap. Carrier: GAME-014/MAP-006 once a per-material fog path exists.",
        ),
        "NiSpecularProperty" => t(
            Stage::Partial,
            Stage::Partial,
            Verify::Visual,
            "render_state::RenderState::shader_flags; map_detail.wesl authored_specular",
            "Enable masks the authored specular term on the legacy path; PBR fallback materials keep Bevy specular. The authored legacy specular is scaled by the documented 0.5 fallback until an original-client frame exists (NIF-P8.6); the enable and shader flag are printed by NIF_TRACE_RENDER_STATE. Carrier: SHADER-008 for the PBR specular calibration.",
        ),
        "NiShadeProperty" => t(
            Stage::Partial,
            Stage::Partial,
            Verify::Visual,
            "render_state::RenderState::shader_flags; map_detail.wesl face-normal path",
            "Hard shading derives a face normal from world-position derivatives; smooth shading keeps vertex normals. The authored bit and shader flag are printed by NIF_TRACE_RENDER_STATE. Carrier: SHADER-008 for the derivative-vs-authored normal calibration.",
        ),
        "NiTextureEffect" => t(
            Stage::Partial,
            Stage::Partial,
            Verify::Visual,
            "texture_effect::load_texture_effect; texture_effect::texture_effect_trace; texture::apply_effect_sampler; map_detail.wesl effect_uv",
            "Sphere/world environment effects, the authored sampler modes, projection and the clipping plane are consumed. NIF_TRACE_TEXTURE_EFFECTS classifies every block: projected light/shadow/fog types, cube-map coordinate generation (never sampled as 2D), non-empty affected-node lists and invalid 0x30000000 blocks are typed, named gaps, not panics. Carrier: SHADER-009/IMAGE-001 for the cube-coordinate sampler.",
        ),

        // Extra data and palettes.
        "NiStringExtraData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "nif_extras::user_props/billboard_up/z_mode/extra_keys",
            "UserPropBuffer is parsed into typed lines; billboardUp drives billboard modes and zMode10/11 marks emitter billboards. Physics keys feed PhysicsProps and collision filtering; all other keys are classified as metadata in NIF_EXTRAS.md.",
        ),
        "NiTextKeyExtraData" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "map_animation::SequenceClip::text_events_between; NodeAnimation::text_events",
            "Sequence text keys fire at authored times, including loop repeats, and are exposed as a typed event stream by NodeAnimation::text_events and manager_trace. The NIF-side event surface is complete; gameplay rules can subscribe without changing the parser or sampler.",
        ),
        "NiIntegerExtraData"
        | "NiIntegersExtraData"
        | "NiBooleanExtraData"
        | "NiFloatExtraData"
        | "NiColorExtraData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "nif_extras::extra_keys/classify_key",
            "Every observed key is classified; these types carry authored metadata and are listed in NIF_EXTRAS.md.",
        ),
        "NiStringPalette" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "skin::palette_string; scene_graph::sequence_clip",
            "Resolves KF controlled-block names and NIF sequence node/controller names. All 28 COMPACT / 32 LEGACY sequences resolve their controlled-block names through the palette.",
        ),

        // Node animation and controllers.
        "NiTransformController" | "NiKeyframeController" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "scene_graph::build_node_animation; map_animation::NodeTrack::sample",
            "Transform channels are applied with authored timing and cycle flags; legacy KF uses the same track; managed NIFs suppress loose controllers in favour of the selected sequence.",
        ),
        "NiVisController" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "map_animation::VisTrack; NodeAnimation::visible",
            "Visibility keys and ancestor propagation are applied.",
        ),
        "NiAlphaController" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "scene_build::build_nif_parts; menu::scene::drive_authored_effects",
            "Float track drives material opacity; the authored alpha mode is preserved.",
        ),
        "NiTextureTransformController" => t(
            Stage::Partial,
            Stage::Partial,
            Verify::Unit,
            "map_animation::compose_uv_channels; map_animation::apply_uv_animations; material::SlotUv",
            "Slots 0..6, decals 6..9 and shader maps 10..12 compose onto the authored per-slot transform; `NiTextureTransformController.shader_map` addresses shader map 0..2 as material slots 10..12. Base uses StandardMaterial.uv_transform, the other slots use MapDetailParams.slot_uv. The per-slot trace is `NIF_TRACE_TEXTURES` (`texture_slot_trace`). UV2 selection reaches SlotUv.uv_set but the current Bevy material path does not sample a second UV channel; carrier: SHADER-009 (authored shader dispatch) owns the shader consumer.",
        ),
        "NiFlipController" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "map_animation::MapFlipAnimation/apply_flip_animations; scene_build flip controller association",
            "Float index selects the authored source list with Gamebryo rounding and updates the authored texture slot on MapMaterial/MapDetailParams.",
        ),
        "NiMaterialColorController" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "scene_build::build_nif_parts; map_animation::apply_color_animations",
            "Measured 2026-12-03: 2,129 COMPACT / 2,012 Legacy controllers. All four fields are applied: diffuse (199/196), emissive (1,831/1,722), ambient (69/66) and specular (30/28). Every standalone source is NiPoint3Interpolator+NiPosData; no NiColorData or NiColorInterpolator source exists.",
        ),
        "NiMultiTargetTransformController" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "scene_graph::build_node_animation multi-target copy; tests::multi_target_controller_copies_the_base_track_to_extra_nodes",
            "Copies the controlled track to every authored extra target; the behavioral fixture pins the copy on both extra targets.",
        ),
        "NiLookAtInterpolator" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "map_animation::LookAtTrack/apply_look_at; scene_graph::build_node_animation",
            "Flip and X/Y/Z look axes, parent-relative aim, roll and scale are evaluated. The render camera still uses its separate sample.",
        ),
        "NiPathInterpolator" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "fiesta-runtime::path; scene_graph::path_node_track",
            "Percentage keys, constant-velocity arc length, follow axis, flip, curvature banking and authored smoothing are applied.",
        ),
        "NiGeomMorpherController" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "scene_build::build_morph_animation; menu::scene::drive_authored_effects",
            "Morph targets and weights are applied; no dedicated morph behavior test.",
        ),
        "NiBoneLODController" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "nif_query::BoneLod; skin::build_skin_part_from; scene_build::build_nif_parts_with_bone_lod",
            "Runtime selects a level from a caller threshold table; node groups and per-level skin instances resolve. Scene LOD nodes use the separate NiLODNode path.",
        ),
        "NiControllerManager" => t(
            Stage::Partial,
            Stage::Partial,
            Verify::Unit,
            "scene_graph::build_sequence_managers; map_animation::NodeAnimation::worlds_with; map_animation::NodeAnimation::manager_trace",
            "One authored clip per manager is selected and played with the authored weight, fade and text events; manager_trace reports the choice. Measured in the gate corpora: 2 COMPACT / 3 LEGACY managers, all cumulative=true, 28/32 sequences with a non-empty accum_root. The port intentionally selects exactly one sequence per manager; `only_the_first_playback_per_manager_is_applied` pins that a second playback is ignored, so no second active sequence can contribute and cumulative accumulation is unobservable by design. The flag and accum_root are typed and traced. Re-entry: a future stateful multi-clip player with a measured transition rule.",
        ),
        "NiControllerSequence" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "scene_graph::sequence_clip; map_animation::SequenceClip/SequencePlayback; skin::load_kf/eval_kf",
            "KF and NIF sequences select transform tracks with authored weight, cycle and text keys; compressed BSpline transforms play through NodeTrack. Particle emitter controllers are consumed by the particle recipe on the particle clock, not by sequence clips. Manager-level accumulation is owned separately by NIF-P11.5.",
        ),
        "NiBlendAccumTransformInterpolator" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "fiesta-nif::BlendAccumTransformInterpolator; map_animation::blend_transform/accumulate_transform",
            "The base and 58-float concrete payload are decoded; weighted transform blending and accumulation are tested. Manager-controlled corpus instances carry no serialized child list.",
        ),
        "NiBlendBoolInterpolator" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "fiesta-nif::BlendBoolInterpolator; map_animation::blend_bool/normalized_blend_weights",
            "The full serialized base and concrete bool value are decoded; weighted bool blending with the authored threshold and only-highest flag is tested.",
        ),
        "NiBlendFloatInterpolator" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "fiesta-nif::BlendFloatInterpolator; map_animation::blend_float/normalized_blend_weights",
            "The full serialized base and concrete float value are decoded; normalized weighted float blending with the authored threshold and only-highest flag is tested.",
        ),

        // Interpolators and data.
        "NiTransformInterpolator" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "scene_graph::build_node_animation",
            "Static transform plus TransformData keys; BSpline variant is separate.",
        ),
        "NiTransformData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "map_animation::NodeTrack::sample; map_animation::sample_vec3_keys/sample_float_keys/sample_quat_keys; scene_graph::build_node_animation",
            "Translation, quaternion, euler and scale channels sample linear, quadratic, TBC and step with the per-channel authored key type. XYZ Euler keys compose X then Y then Z (Rz * Ry * Rx), not Bevy's default XYZ order. QuatKey stores no forward/backward tangents, so quadratic quaternions derive neighbour tangents.",
        ),
        "NiFloatInterpolator" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "map_animation::FloatTrack::from_interpolator; nif_particles",
            "Consumed by supported float controllers; generic float controllers without a consumer are not applied.",
        ),
        "NiBoolInterpolator" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "map_animation::VisTrack::sample",
            "Boolean keys are step-sampled for visibility.",
        ),
        "NiBoolTimelineInterpolator" => t(
            Stage::Partial,
            Stage::Partial,
            Verify::Unit,
            "fiesta-nif preserves the timeline flag on BoolInterpolator/VisTrack; scene_graph::tests::bool_timeline_interpolator_reaches_the_vis_track",
            "The timeline variant keeps its type flag and the same authored step keys; the stateless sampler is identical to NiBoolInterpolator. The behavioral fixture pins the flag on the VisTrack and the sampled visible state. The sequence-start reset hook has no player consumer, a documented no-op traced by the flag. Carrier: NIF-P11.5 owns the stateful controller playback.",
        ),
        "NiPoint3Interpolator" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "scene_graph path/look-at keys; map_animation::Point3Track",
            "Consumed by path/look-at tracks and material-colour controllers; a present non-NiPosData source is rejected instead of becoming a constant.",
        ),
        "NiFloatData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "map_animation::FloatTrack; scene_camera::float_keys/sample_roll",
            "FloatTrack consumers preserve the authored key mode and sample linear/Bezier/TCB/step with Gamebryo tangents, including the exact step switch at the next key; path, look-at roll and camera roll use the same key-mode sampler. No stateless consumer remains on the float path.",
        ),
        "NiBoolData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "map_animation::VisTrack::sample",
            "Step keys match boolean semantics.",
        ),
        "NiPosData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "scene_camera::point3_keys/sample; scene_graph path/look-at keys; map_animation::Point3Track",
            "Point3Track and the camera rail/aim keep the authored interpolation and sample linear/Bezier/TBC/step with Gamebryo tangents; the path consumer uses the authored mode. No stateless point consumer remains.",
        ),
        "NiColorData" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "nif_particles::particle_recipe; map_animation::ColorTrack; menu::particles",
            "Measured 2026-12-03: 6,724 COMPACT / 6,652 Legacy instances, all interpolation mode 1 (linear), all referenced by NiPSysColorModifier. The particle path samples them through ColorTrack; no material-colour controller uses NiColorData.",
        ),
        "NiKeyframeData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "skin::eval_transform_interpolator; map_animation::sample_vec3_keys/sample_float_keys/sample_quat_keys",
            "Legacy KF channels use the same authored key types as NIF transforms: linear, quadratic, TBC and step for translation, quaternion, euler and scale.",
        ),
        "NiMorphData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Visual,
            "scene_build::build_morph_animation",
            "Morph targets are consumed by the morpher controller.",
        ),
        "NiBSplineBasisData" | "NiBSplineData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "fiesta-runtime::bspline::sample_float/sample_point3/sample_transform",
            "Control-point count, compact/float control points and signed-short quantisation ranges feed the cubic evaluator.",
        ),
        "NiBSplineCompTransformInterpolator"
        | "NiBSplineCompFloatInterpolator"
        | "NiBSplineCompPoint3Interpolator" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "fiesta-runtime::bspline::Transform/Float/Point3; scene_graph::bspline_node_track; skin::eval_bspline_interpolator",
            "Compressed transform, float and point3 channels evaluate handles, offsets, half-ranges and control points. Invalid handles keep the authored base value.",
        ),

        // Particle systems.
        "NiParticleSystem" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "nif_particles::particle_recipe/particle_field_statuses; particle_sim::ParticleSim::step_with; menu::particles host",
            "Box and mesh emitters, seed positions/velocities/ages/lives/sizes/radii/rotation, gravity, fade, colour, birth rate, rotation controllers, spawn, drag, bomb, grow/fade and planar/spherical colliders are simulated as camera-facing sprites. World-space systems are birthed through the current animated parent-node world every frame and are not oriented twice; the authored Initial Radius times the per-particle size and node scale sets the sprite size. Emission integrates the authored visibility/active tracks over each step, so one-tick windows and the 22.333..22.5 s feather window stop at the authored keys; existing particles finish their life instead of respawning outside the window. The authored NiAlphaProperty blend mode (additive inverse-source-colour/one for the login sparks, alpha blend for feathers) and colour curve are applied. Authored base textures (Ball/feather/...) are loaded; the generated soft disc is only the missing-texture fallback. The P3.0 probe and golden traces record the deterministic per-particle state; the P3.7 leaf trace records repeated planar contact with preserved tangential travel; P3.10 sweeps every system in both corpora. The field report classifies every authored field. Mesh systems use the P8.10 mesh path.",
        ),
        "NiMeshParticleSystem" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "nif_particles::mesh_templates; menu::particles mesh path",
            "Authored template geometry is built and spawned as mesh entities; generation selects the template and the per-particle translation/rotation/scale follows NiPSysMeshUpdateModifier. Each MeshTemplate carries the full authored RenderState. The leaf template 849 uses alpha test function 6 at reference 150/255, mapped exactly to Bevy Mask; function 4 maps to Mask(reference + 1/255), which is exact for 8-bit alpha; stencil draw mode drives cull front/back and a disabled stencil keeps cull_mode None. The LoginBackground mesh system exercises the path; an unresolvable template falls back to the sprite path with a warning.",
        ),
        "NiPSysData" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "nif_particles::particle_recipe/ParticleSeed",
            "`Num Active` bounds the live seed list; the remaining pool vertices are capacity, not particles. Seed positions, velocities, ages, lives, sizes, radii, generations and authored rotation axes/angles/speeds are consumed. Quaternion rotations convert to axis-angle; the rotation modifier remains the fallback for missing fields.",
        ),
        "NiMeshPSysData" => t(
            Stage::Full,
            Stage::Partial,
            Verify::Unit,
            "nif_particles::MeshUpdate.particle_meshes/mesh_templates",
            "Template refs and particle_meshes are consumed; generation selects the rendered template and particle_meshes resolves the template node's shape children when the update list is empty. Default/generation pool sizes and fill-on-load are classified as pool capacity/allocation (P3.16/P3.18) and are not live-particle seeds. System 830 authors fill_pools_on_load=false; no per-file seed is added. Carrier: NIF-P11.1 kept the pool-capacity fields explicit; consuming them as seeds would invent particles.",
        ),
        "NiPSysBoxEmitter" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "nif_particles::particle_recipe/ParticleShape::Box; sample_emitter_position; emitter_object_matrix",
            "Width, height and depth are sampled independently per axis, including flat planes. Only an all-zero box falls back to the point/radius rule, marked Partial in the field report. `NiPSysVolumeEmitter.Emitter Object` is resolved relative to the particle system and transforms the sample and initial velocity.",
        ),
        "NiPSysSphereEmitter" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "nif_particles::particle_recipe/ParticleShape::Sphere; sample_emitter_position",
            "The authored radius, PSysEmitter base parameters and relative Emitter Object transform drive Gamebryo-compatible volume samples; the LetterWing fixture covers the shape.",
        ),
        "NiPSysCylinderEmitter" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "nif_particles::particle_recipe/ParticleShape::Cylinder; sample_emitter_position",
            "The authored radius/height, PSysEmitter base parameters and relative Emitter Object transform drive Gamebryo-compatible volume samples; the ItemEffect071 fixture covers the shape.",
        ),
        "NiPSysMeshEmitter" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "nif_particles::MeshEmitter/mesh_surfaces; menu::particles",
            "Authored vertices, normals, triangles, emission type and axis are sampled in particle-system space; velocity type controls the initial direction.",
        ),
        "NiPSysMeshUpdateModifier" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "nif_particles::MeshUpdate/mesh_templates/mesh_particle_transform",
            "Template refs and particle_meshes feed the mesh-particle render path; generation selects the template and the per-particle translation/rotation and `sizes * radii` scale follow the confirmed client update (0x840e60). Default/generation pool sizes and fill-on-load are classified, not consumed as live seeds.",
        ),
        "NiPSysEmitterCtlr" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "nif_particles::particle_recipe/BoolTrack",
            "The full birth-rate curve is sampled at the step midpoint and the EmitterActive visibility track is integrated over the step (`BoolTrack::active_fraction`), so a one-tick authored window is not lost at 60 Hz. The full 63.333 s clip is traced; systems whose authored visible budget is below one particle are typed skips in the corpus sweep, never silent empty traces.",
        ),
        "NiPSysEmitterCtlrData" => t(
            Stage::Input,
            Stage::None,
            Verify::Unit,
            "blocks::PSysEmitterCtlrData",
            "Deprecated pre-10.2 emitter controller data: float birth-rate keys (linear/quadratic/TBC) and linear byte active keys are typed. No runtime consumer by design; all six instances in Shine 2005 `DarkVallyWaterFall.nif` parse and validate. The live replacement is NiPSysEmitterCtlr/ControllerManager.",
        ),
        "NiPSysGravityModifier" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "nif_particles::gravity_acceleration; menu::particles",
            "Axis, `strength * 1.6`, force type 0 (planar) / 1 (spherical), `exp(-decay * distance)` and `500`-scale turbulence are applied in particle-system space; other force types apply no force. Confirmed from the 2015 client at 0x8451f0/0x8452d3 and frozen by the fixed-seed traces (P3.17/P3.18).",
        ),
        "NiPSysGrowFadeModifier" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "nif_particles::grow_fade_scale; menu::particles",
            "Grow time and fade time are applied per authored generation.",
        ),
        "NiPSysColorModifier" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "nif_particles::particle_recipe; menu::particles",
            "The referenced NiColorData is kept as a ColorTrack and sampled by particle age with the authored key mode; alpha and fade are applied separately.",
        ),
        "NiPSysAgeDeathModifier" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "nif_particles::spawn_children; menu::particles",
            "Age/death and spawn-on-death secondary particles are applied. Respawn happens only while the emitter is active; after the authored window the particle is removed when its life ends.",
        ),
        "NiPSysSpawnModifier" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "nif_particles::spawn_children; menu::particles",
            "Generation limit, spawn percentage/count, life and speed/direction variation drive secondary particles.",
        ),
        "NiPSysRotationModifier" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "nif_particles::initialize_rotation/update_rotation/rotation_at; menu::particles",
            "Initial angle/speed, variations, random axis/sign, the authored seed rotation and the initial-rotation controller tracks drive each particle's rotation.",
        ),
        "NiPSysDragModifier" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "nif_particles::apply_drag; menu::particles",
            "Projected drag along the authored axis with range and falloff is applied.",
        ),
        "NiPSysBombModifier" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "nif_particles::apply_bomb; menu::particles",
            "Spherical/planar/cylindrical force, decay and delta-v are applied.",
        ),
        "NiPSysColliderManager" | "NiPSysPlanarCollider" | "NiPSysSphericalCollider" => t(
            Stage::Partial,
            Stage::Full,
            Verify::Unit,
            "nif_particles::Collider/resolve_collision; menu::particles",
            "Planar and spherical colliders, the authored chain, bounce, die/spawn flags and the object/plane transform are applied in particle-system space. The normal component is reflected with the authored bounce while the tangential component is preserved; contact couples tangential speed to rotation (documented assumption) and applies die/spawn exactly once per contact. The leaf system 830 trace records repeated contact and continued tangential travel over 60 s.",
        ),
        "NiPSysPositionModifier" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "particle_sim::ParticleSim::step; tests/particle_matrix.rs",
            "The modifier gates particle position integration on the particle clock; synthetic and real-NIF traces cover the integrated state.",
        ),
        "NiPSysBoundUpdateModifier" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "particle_sim::ParticleSim.bounds/bounds_intersect_frustum; menu::particles bounds_culled; tests/particle_update_trace.rs",
            "Pool bounds are refreshed every authored update_skip step and cover the sampled positions. The live path tests the authored AABB as a conservative world-space sphere against the camera frustum: only a fully disjoint cloud is hidden, an intersecting cloud renders exactly as before. The always-on `particle bounds cull: culled=N visible=M` summary changes when the set changes; a missing bound or frustum keeps the cloud visible.",
        ),
        "NiPSysUpdateCtlr" => t(
            Stage::Input,
            Stage::Partial,
            Verify::Unit,
            "nif_particles::PsysUpdate; particle_sim::ParticleSim::step; tests::update_clock_gates_the_particle_time",
            "The controller clock is sampled before the emitter/modifier phase on the live menu path. Gate corpora: 8,940 COMPACT / 8,753 LEGACY controllers, every one start=stop=0; the `psys_update.start_ne_stop` counter is 0 in both. The clamp-gate fixture starts at 1.0 and proves the live path emits before the uninstrumented 0.75 s birth key; the type stays partial because no corpus instance exercises the gate.",
        ),
        "NiPSysEmitterDeclinationVarCtlr"
        | "NiPSysEmitterInitialRadiusCtlr"
        | "NiPSysEmitterLifeSpanCtlr"
        | "NiPSysEmitterPlanarAngleVarCtlr"
        | "NiPSysEmitterSpeedCtlr"
        | "NiPSysGravityStrengthCtlr" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "nif_particles::particle_recipe; menu::particles",
            "The authored float curve is matched to its emitter/gravity modifier by name and sampled at the particle clock.",
        ),
        "NiPSysModifierActiveCtlr" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "nif_particles::particle_recipe/BoolTrack; menu::particles",
            "Emitter, gravity, rotation, drag, bomb and collider-manager active tracks gate their modifiers by authored modifier name. Emission uses the interval active fraction; the other modifiers sample the particle clock at the step.",
        ),
        "NiPSysInitialRotAngleCtlr" | "NiPSysInitialRotSpeedCtlr" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "nif_particles::particle_recipe/rotation_at; menu::particles",
            "Both float controllers target the rotation modifier by name and override its initial angle/speed at the particle clock time.",
        ),
        "NiPSysResetOnLoopCtlr" => t(
            Stage::Full,
            Stage::Full,
            Verify::Unit,
            "fiesta-nif::Block::PSysResetOnLoopCtlr; nif_particles::LoopReset; menu::particles",
            "The block is typed separately, its controller cycle is sampled and a cycle wrap clears particle ages and the birth accumulator.",
        ),

        // Lights.
        "NiAmbientLight" | "NiDirectionalLight" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "scene_light::authored_lights; scene_light::LIGHT_LUX_PER_DIMMER; scene_light::SceneLight::specular/affects_node/masked_light; material::MaskedLight; map_detail.wesl::masked_lighting",
            "Colour and dimmer use the measured 1000 lux/dimmer calibration. Both corpora author specular == diffuse for every light, so the light colour is the authored specular light colour in the lit path. A non-empty affected-node list is carried as a node mask and evaluated per part by the authored material shader; the public Bevy light path only has one light list per view. Client pixel frame for the photometric calibration remains P8.6.",
        ),
        "NiPointLight" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "scene_light::authored_lights; scene_light::PointAttenuation; scene_light::SceneLight::specular/affects_node/masked_light; material::MaskedLight; map_detail.wesl::masked_lighting",
            "Constant/linear/quadratic attenuation derive the Bevy range and intensity scale; the inverse-square curve meets the authored curve at 1 m with a tested near-field bound and a documented wide-field error. Authored specular is carried; the corpora keep it equal to diffuse. Non-empty affected-node lists use the per-part material mask. Client pixel frame pending.",
        ),
        "NiSpotLight" => t(
            Stage::Full,
            Stage::Full,
            Verify::Visual,
            "scene_light::authored_lights; scene_light::PointAttenuation; scene_light::spot_inner_angle; scene_light::SceneLight::specular/affects_node/masked_light; material::MaskedLight; map_detail.wesl::masked_lighting",
            "Cutoff maps to outer angle and exponent derives the inner angle; an authored inner angle wins when present. Authored specular is carried; the corpora keep it equal to diffuse. Non-empty affected-node lists use the per-part material mask. Client pixel frame pending.",
        ),
        "NPTR_ISShader_v2" => t(
            Stage::Partial,
            Stage::Partial,
            Verify::Unit,
            "fiesta-nif::ShaderExtra; nif_extras::shader_extra/is_toon_shader; nif_extras::shader_extra_trace; scene_build toon flag",
            "The 61-byte payload is decoded as NPTR_IS/PTSEV2 plus a 40-byte constant struct; every constant field is typed with offset/type/value and printed by NIF_TRACE_SHADER_EXTRAS. The shader pair sets the toon material flag. No client-binary or corpus consumer was found for the constants, so they are a documented reference and never change material behavior. Carrier: SHADER-009 owns the authored shader dispatch and constant census.",
        ),
        "NsPgToonExtraData" => t(
            Stage::Input,
            Stage::Full,
            Verify::Unit,
            "fiesta-nif::ToonExtra; nif_extras::has_toon_marker; scene_build toon flag",
            "Zero-length marker; presence sets the toon material flag.",
        ),

        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_registered_type_has_a_spec() {
        for name in ALL_TYPES {
            assert!(spec(name).is_some(), "{name} has no manifest entry");
        }
    }

    #[test]
    fn registry_has_no_duplicates() {
        let unique: BTreeSet<_> = ALL_TYPES.iter().copied().collect();
        assert_eq!(unique.len(), ALL_TYPES.len());
    }

    #[test]
    fn used_stages_cite_evidence() {
        for name in ALL_TYPES {
            let spec = spec(name).expect("spec");
            if spec.eval > Stage::None || spec.apply > Stage::None {
                assert!(
                    !spec.evidence.is_empty() && spec.evidence != "-",
                    "{name} is used without a code evidence reference"
                );
            }
        }
    }

    #[test]
    fn blend_interpolators_are_typed() {
        for name in [
            "NiBlendAccumTransformInterpolator",
            "NiBlendBoolInterpolator",
            "NiBlendFloatInterpolator",
        ] {
            assert_eq!(spec(name).expect("spec").decode, Decode::Typed, "{name}");
        }
    }
}
