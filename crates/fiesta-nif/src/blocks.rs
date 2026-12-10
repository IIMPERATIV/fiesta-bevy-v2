use crate::NifError;
use crate::reader::Reader;

pub type BlockRef = i32;

const MAX_ITEMS: usize = 4_000_000;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat33 {
    pub m: [f32; 9],
}

impl Default for Mat33 {
    fn default() -> Self {
        Self {
            m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Color3 {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Color4 {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[derive(Debug, Clone, Default)]
pub struct ObjectNet {
    pub name: String,
    pub extra_data: Vec<BlockRef>,
    pub controller: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct AvObject {
    pub base: ObjectNet,
    pub flags: u16,
    pub translation: Vec3,
    pub rotation: Mat33,
    pub scale: f32,
    pub properties: Vec<BlockRef>,
    pub collision: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct Node {
    pub av: AvObject,
    pub children: Vec<BlockRef>,
    pub effects: Vec<BlockRef>,
}

#[derive(Debug, Clone)]
pub struct TriGeom {
    pub av: AvObject,
    pub data: BlockRef,
    pub skin: BlockRef,
    pub shader: Option<(String, i32)>,
}

#[derive(Debug, Clone)]
pub struct Material {
    pub base: ObjectNet,
    pub ambient: Color3,
    pub diffuse: Color3,
    pub specular: Color3,
    pub emissive: Color3,
    pub glossiness: f32,
    pub alpha: f32,
}

#[derive(Debug, Clone, Default)]
pub struct ZBuffer {
    pub base: ObjectNet,
    pub flags: u16,
    pub function: u32,
}

#[derive(Debug, Clone, Default)]
pub struct VertexColor {
    pub base: ObjectNet,
    pub flags: u16,
    pub vertex_mode: u32,
    pub lighting_mode: u32,
}

#[derive(Debug, Clone, Default)]
pub struct TexDesc {
    pub source: BlockRef,
    pub clamp_mode: u32,
    pub filter_mode: u32,
    pub uv_set: u32,
    pub has_transform: bool,
    pub translation: (f32, f32),
    pub scale: (f32, f32),
    pub rotation: f32,
    pub transform_method: u32,
    pub center: (f32, f32),
}

#[derive(Debug, Clone, Default)]
pub struct ShaderTexDesc {
    pub texture: Option<TexDesc>,
    pub map_id: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Texturing {
    pub base: ObjectNet,
    pub apply_mode: u32,
    pub texture_count: u32,
    pub base_texture: Option<TexDesc>,
    pub dark_texture: Option<TexDesc>,
    pub detail_texture: Option<TexDesc>,
    pub gloss_texture: Option<TexDesc>,
    pub glow_texture: Option<TexDesc>,
    pub bump_texture: Option<TexDesc>,
    pub bump_luma_scale: f32,
    pub bump_luma_offset: f32,
    pub bump_matrix: [f32; 4],
    /// Decal slots 0..=3, only the ones allowed by `texture_count`.
    pub decal_textures: Vec<Option<TexDesc>>,
    pub shader_textures: Vec<ShaderTexDesc>,
}

#[derive(Debug, Clone, Default)]
pub struct SourceTexture {
    pub base: ObjectNet,
    pub use_external: u8,
    pub file_name: String,
    pub pixel_data: BlockRef,
    pub pixel_layout: u32,
    pub use_mipmaps: u32,
    pub alpha_format: u32,
    pub is_static: u8,
    pub direct_render: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Alpha {
    pub base: ObjectNet,
    pub flags: u16,
    pub threshold: u8,
}

#[derive(Debug, Clone, Default)]
pub struct StringExtra {
    pub name: String,
    pub value: String,
}

/// Fiesta's `NPTR_ISShader_v2` property: shader library, shader name and the
/// measured 40-byte constant payload. Field names are positional because the
/// client shader semantics are not proven.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ShaderConstants {
    pub byte0: u8,
    pub word1: u32,
    pub word2: u32,
    pub word3: u32,
    pub byte4: u8,
    pub float5: f32,
    pub float6: f32,
    pub word7: u32,
    pub float8: f32,
    pub byte9: u8,
    pub byte10: u8,
    pub float11: f32,
    pub float12: f32,
}

#[derive(Debug, Clone, Default)]
pub struct ShaderExtra {
    pub library: String,
    pub shader: String,
    pub constants: ShaderConstants,
}

/// Zero-length `NsPgToonExtraData` marker on toon-shaded shapes.
#[derive(Debug, Clone, Default)]
pub struct ToonExtra;

#[derive(Debug, Clone, Default)]
pub struct TextKey {
    pub time: f32,
    pub value: String,
}

#[derive(Debug, Clone, Default)]
pub struct TextKeyExtra {
    pub name: String,
    pub keys: Vec<TextKey>,
}

#[derive(Debug, Clone, Default)]
pub struct IntegerExtra {
    pub name: String,
    pub value: u32,
}

#[derive(Debug, Clone, Default)]
pub struct BooleanExtra {
    pub name: String,
    pub value: u8,
}

#[derive(Debug, Clone, Default)]
pub struct Stencil {
    pub base: ObjectNet,
    pub enabled: u8,
    pub function: u32,
    pub reference: u32,
    pub mask: u32,
    pub fail_action: u32,
    pub z_fail_action: u32,
    pub pass_action: u32,
    pub draw_mode: u32,
}

#[derive(Debug, Clone, Default)]
pub struct BoundingVolume {
    pub kind: u32,
    pub sphere: Option<(Vec3, f32)>,
    pub box_bv: Option<(Vec3, [Vec3; 3], Vec3)>,
    pub capsule: Option<(Vec3, Vec3, f32, f32)>,
    pub union_bv: Vec<BoundingVolume>,
    pub half_space: Option<(Vec3, f32, Vec3)>,
}

/// Gamebryo `NiCollisionData::CollisionMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CollisionMode {
    #[default]
    UseObb,
    UseTri,
    UseAbv,
    NoTest,
    UseNiBound,
    Unknown(u32),
}

impl CollisionMode {
    pub fn from_u32(value: u32) -> Self {
        match value {
            0 => Self::UseObb,
            1 => Self::UseTri,
            2 => Self::UseAbv,
            3 => Self::NoTest,
            4 => Self::UseNiBound,
            other => Self::Unknown(other),
        }
    }

    pub fn as_u32(self) -> u32 {
        match self {
            Self::UseObb => 0,
            Self::UseTri => 1,
            Self::UseAbv => 2,
            Self::NoTest => 3,
            Self::UseNiBound => 4,
            Self::Unknown(value) => value,
        }
    }
}

/// Gamebryo `NiCollisionData::PropagationMode`. It controls whether a
/// collision result bubbles to the parent collision object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PropagationMode {
    #[default]
    OnSuccess,
    OnFailure,
    Always,
    Never,
    Unknown(u32),
}

impl PropagationMode {
    pub fn from_u32(value: u32) -> Self {
        match value {
            0 => Self::OnSuccess,
            1 => Self::OnFailure,
            2 => Self::Always,
            3 => Self::Never,
            other => Self::Unknown(other),
        }
    }

    pub fn as_u32(self) -> u32 {
        match self {
            Self::OnSuccess => 0,
            Self::OnFailure => 1,
            Self::Always => 2,
            Self::Never => 3,
            Self::Unknown(value) => value,
        }
    }

    /// Whether a collision event with this result should reach the parent
    /// collision object. The flat NIF world query exposes the flag to gameplay
    /// instead of silently aggregating it.
    pub fn propagates(self, hit: bool) -> bool {
        match self {
            Self::OnSuccess => hit,
            Self::OnFailure => !hit,
            Self::Always => true,
            Self::Never | Self::Unknown(_) => false,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CollisionData {
    pub target: BlockRef,
    pub propagation: PropagationMode,
    pub collision_mode: CollisionMode,
    pub bounding_volume: Option<BoundingVolume>,
}

#[derive(Debug, Clone, Default)]
pub struct TimeController {
    pub next: BlockRef,
    pub flags: u16,
    pub frequency: f32,
    pub phase: f32,
    pub start_time: f32,
    pub stop_time: f32,
    pub target: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct TransformController {
    pub base: TimeController,
    pub interpolator: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct AlphaController {
    pub base: TimeController,
    pub interpolator: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct VisController {
    pub base: TimeController,
    pub interpolator: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct TextureTransformController {
    pub base: TimeController,
    pub interpolator: BlockRef,
    pub shader_map: bool,
    pub texture_slot: u32,
    pub operation: u32,
}

#[derive(Debug, Clone, Default)]
pub struct FlipController {
    pub base: TimeController,
    pub interpolator: BlockRef,
    pub texture_slot: u32,
    pub sources: Vec<BlockRef>,
}

#[derive(Debug, Clone)]
pub struct BillboardNode {
    pub node: Node,
    pub mode: u16,
}

#[derive(Debug, Clone)]
pub struct LodNode {
    pub node: Node,
    pub switch_flags: u16,
    pub index: u32,
    pub lod_data: BlockRef,
}

#[derive(Debug, Clone)]
pub struct SortAdjustNode {
    pub node: Node,
    pub sorting_mode: u32,
}

#[derive(Debug, Clone)]
pub struct RoomGroup {
    pub node: Node,
    pub shell: BlockRef,
    pub rooms: Vec<BlockRef>,
}

#[derive(Debug, Clone, Default)]
pub struct Specular {
    pub base: ObjectNet,
    pub flags: u16,
}

#[derive(Debug, Clone, Default)]
pub struct Dither {
    pub base: ObjectNet,
    pub flags: u16,
}

#[derive(Debug, Clone, Default)]
pub struct Fog {
    pub base: ObjectNet,
    pub flags: u16,
    pub depth: f32,
    pub color: Color3,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MipMap {
    pub width: u32,
    pub height: u32,
    pub offset: u32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PixelChannel {
    pub kind: u32,
    pub convention: u32,
    pub bits: u8,
    pub signed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PixelFormatInfo {
    pub pixel_format: u32,
    pub bits_per_pixel: u8,
    pub renderer_hint: u32,
    pub extra_data: u32,
    pub flags: u8,
    pub tiling: u32,
    pub red_mask: u32,
    pub green_mask: u32,
    pub blue_mask: u32,
    pub alpha_mask: u32,
    pub channels: [PixelChannel; 4],
}

#[derive(Debug, Clone, Default)]
pub struct PixelData {
    pub format: PixelFormatInfo,
    pub palette: BlockRef,
    pub num_mipmaps: u32,
    pub bytes_per_pixel: u32,
    pub mipmaps: Vec<MipMap>,
    pub num_pixels: u32,
    pub num_faces: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct RangeLodData {
    pub center: Vec3,
    pub levels: Vec<(f32, f32)>,
}

#[derive(Debug, Clone, Default)]
pub struct TransformInterpolator {
    pub translation: Vec3,
    pub rotation: [f32; 4],
    pub scale: f32,
    pub data: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct FloatInterpolator {
    pub value: f32,
    pub data: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct BoolInterpolator {
    pub value: u8,
    pub data: BlockRef,
    /// True for `NiBoolTimelineInterpolator`: the payload is the same as the
    /// plain bool interpolator, but the type keeps its sequence-reset hook.
    pub timeline: bool,
}

/// One entry of `NiBlendInterpolator::InterpArrayItem`.
#[derive(Debug, Clone, Default)]
pub struct BlendItem {
    pub interpolator: BlockRef,
    pub weight: f32,
    pub normalized_weight: f32,
    pub priority: i8,
    pub ease_spinner: f32,
}

/// Serialized `NiBlendInterpolator` base. Manager-controlled interpolators
/// serialize only flags, array size and weight threshold; their children are
/// supplied by the controller manager.
#[derive(Debug, Clone, Default)]
pub struct BlendInterpolator {
    pub flags: u8,
    pub array_size: u8,
    pub weight_threshold: f32,
    pub items: Vec<BlendItem>,
    pub single_interpolator: BlockRef,
}

impl BlendInterpolator {
    pub fn manager_controlled(&self) -> bool {
        self.flags & 0x01 != 0
    }

    pub fn only_highest_weight(&self) -> bool {
        self.flags & 0x02 != 0
    }
}

#[derive(Debug, Clone, Default)]
pub struct BlendFloatInterpolator {
    pub base: BlendInterpolator,
    pub value: f32,
}

#[derive(Debug, Clone, Default)]
pub struct BlendBoolInterpolator {
    pub base: BlendInterpolator,
    pub value: u8,
}

/// Fiesta's custom accumulation transform blend. The 232-byte payload is
/// preserved as 58 floats because its per-field client semantics are not
/// proven.
#[derive(Debug, Clone, Default)]
pub struct BlendAccumTransformInterpolator {
    pub base: BlendInterpolator,
    pub payload: Vec<f32>,
}

#[derive(Debug, Clone, Default)]
pub struct PathInterpolator {
    pub flags: u16,
    pub bank_dir: i32,
    pub max_bank_angle: f32,
    pub smoothing: f32,
    pub follow_axis: i16,
    pub path_data: BlockRef,
    pub percent_data: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct MultiTargetTransformController {
    pub base: TimeController,
    pub extra_targets: Vec<BlockRef>,
}

#[derive(Debug, Clone, Default)]
pub struct BoneData {
    pub rotation: Mat33,
    pub translation: Vec3,
    pub scale: f32,
    pub bound_center: Vec3,
    pub bound_radius: f32,
    pub weights: Vec<(u16, f32)>,
}

#[derive(Debug, Clone, Default)]
pub struct SkinData {
    pub rotation: Mat33,
    pub translation: Vec3,
    pub scale: f32,
    pub bones: Vec<BoneData>,
}

#[derive(Debug, Clone, Default)]
pub struct SkinInstance {
    pub data: BlockRef,
    pub partition: BlockRef,
    pub skeleton_root: BlockRef,
    pub bones: Vec<BlockRef>,
}

#[derive(Debug, Clone, Default)]
pub struct MaterialColorController {
    pub base: TimeController,
    pub interpolator: BlockRef,
    pub target_color: u16,
}

#[derive(Debug, Clone, Default)]
pub struct DynamicEffect {
    pub av: AvObject,
    pub switch_state: u8,
    pub affected_nodes: Vec<BlockRef>,
}

#[derive(Debug, Clone, Default)]
pub struct TextureEffect {
    pub effect: DynamicEffect,
    pub projection: Mat33,
    pub projection_translation: Vec3,
    pub filtering: u32,
    pub clamping: u32,
    pub texture_type: u32,
    pub coord_gen: u32,
    pub source_texture: BlockRef,
    pub enable_plane: u8,
    pub plane_normal: Vec3,
    pub plane_constant: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Light {
    pub effect: DynamicEffect,
    pub dimmer: f32,
    pub ambient: Color3,
    pub diffuse: Color3,
    pub specular: Color3,
}

#[derive(Debug, Clone, Default)]
pub struct Room {
    pub node: Node,
    pub walls: Vec<(Vec3, f32)>,
    pub in_portals: Vec<BlockRef>,
    pub out_portals: Vec<BlockRef>,
    pub fixtures: Vec<BlockRef>,
}

#[derive(Debug, Clone, Default)]
pub struct Shade {
    pub base: ObjectNet,
    pub flags: u16,
}

#[derive(Debug, Clone, Default)]
pub struct IntegersExtra {
    pub name: String,
    pub values: Vec<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct FloatExtra {
    pub name: String,
    pub value: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Palette {
    pub has_alpha: u8,
    pub entries: Vec<[u8; 4]>,
}

#[derive(Debug, Clone, Default)]
pub struct FloatKey {
    pub time: f32,
    pub value: f32,
    pub forward: Option<f32>,
    pub backward: Option<f32>,
    pub tbc: Option<(f32, f32, f32)>,
}

#[derive(Debug, Clone, Default)]
pub struct Vec3Key {
    pub time: f32,
    pub value: Vec3,
    pub forward: Option<Vec3>,
    pub backward: Option<Vec3>,
    pub tbc: Option<(f32, f32, f32)>,
}

#[derive(Debug, Clone, Default)]
pub struct QuatKey {
    pub time: f32,
    pub value: [f32; 4],
    pub tbc: Option<(f32, f32, f32)>,
}

#[derive(Debug, Clone, Default)]
pub struct BoolKey {
    pub time: f32,
    pub value: u8,
    pub forward: Option<u8>,
    pub backward: Option<u8>,
    pub tbc: Option<(f32, f32, f32)>,
}

#[derive(Debug, Clone, Default)]
pub struct KeyframeData {
    pub rotation_type: u32,
    /// Per-axis key type when `rotation_type == 4` (XYZ rotations).
    pub xyz_rotation_types: [u32; 3],
    pub quaternion_keys: Vec<QuatKey>,
    pub xyz_rotations: Vec<Vec<FloatKey>>,
    pub translation_type: u32,
    pub translations: Vec<Vec3Key>,
    pub scale_type: u32,
    pub scales: Vec<FloatKey>,
}

#[derive(Debug, Clone, Default)]
pub struct FloatData {
    /// Raw `NiKeyType` value: 1 linear, 2 Bezier, 3 TBC, 5 step/constant.
    pub interpolation: u32,
    pub keys: Vec<FloatKey>,
}

#[derive(Debug, Clone, Default)]
pub struct PosData {
    /// Raw `NiKeyType` value: 1 linear, 2 Bezier, 3 TBC, 5 step/constant.
    pub interpolation: u32,
    pub keys: Vec<Vec3Key>,
}

#[derive(Debug, Clone, Default)]
pub struct BoolData {
    pub keys: Vec<BoolKey>,
}

#[derive(Debug, Clone, Default)]
pub struct Point3Interpolator {
    pub value: Vec3,
    pub data: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct SkinPartition {
    pub num_vertices: u16,
    pub num_triangles: u16,
    pub num_bones: u16,
    pub num_strips: u16,
    pub num_weights_per_vertex: u16,
    pub bones: Vec<u16>,
    pub vertex_map: Vec<u16>,
    pub vertex_weights: Vec<Vec<f32>>,
    pub strip_lengths: Vec<u16>,
    pub strips: Vec<u16>,
    pub triangles: Vec<[u16; 3]>,
    pub bone_indices: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, Default)]
pub struct SkinPartitionBlock {
    pub partitions: Vec<SkinPartition>,
}

#[derive(Debug, Clone, Default)]
pub struct NodeSet {
    pub nodes: Vec<BlockRef>,
}

#[derive(Debug, Clone, Default)]
pub struct SkinInfo {
    pub shape: BlockRef,
    pub skin_instance: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct SkinInfoSet {
    pub infos: Vec<SkinInfo>,
}

#[derive(Debug, Clone, Default)]
pub struct BoneLodController {
    pub base: TimeController,
    pub lod: u32,
    pub num_lods: u32,
    pub num_node_groups: u32,
    pub node_groups: Vec<NodeSet>,
    pub shape_groups: Vec<SkinInfoSet>,
    pub shape_group_refs: Vec<BlockRef>,
}

#[derive(Debug, Clone, Default)]
pub struct PointLight {
    pub light: Light,
    pub constant_attenuation: f32,
    pub linear_attenuation: f32,
    pub quadratic_attenuation: f32,
}

#[derive(Debug, Clone, Default)]
pub struct SpotLight {
    pub point: PointLight,
    pub cutoff_angle: f32,
    pub exponent: f32,
    pub inner_spot_angle: f32,
}

/// NiCamera in Fiesta's 20.0.0.4 character sets. Layout verified against
/// `Fighter-m/set200.nif` block 47: the 140-byte block ends exactly where the
/// next NiNode starts. The fields are parsed but not evaluated; these cameras
/// belong to the original character-select/equipment preview scene.
#[derive(Debug, Clone, Default)]
pub struct Camera {
    pub av: AvObject,
    pub flags: u16,
    pub frustum: [f32; 6],
    pub orthographic: bool,
    pub viewport: [f32; 4],
    pub lod_adjust: f32,
    pub scene: BlockRef,
    pub screen_polygons: Vec<BlockRef>,
    pub screen_textures: Vec<BlockRef>,
}

#[derive(Debug, Clone, Default)]
pub struct Portal {
    pub av: AvObject,
    pub portal_flags: u16,
    pub plane_count: u16,
    pub vertices: Vec<Vec3>,
    pub adjoint: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct ColorExtra {
    pub name: String,
    pub color: Color4,
}

#[derive(Debug, Clone, Default)]
pub struct StringPalette {
    pub palette: String,
    pub length: u32,
}

#[derive(Debug, Clone, Default)]
pub struct ControlledBlock {
    pub interpolator: BlockRef,
    pub controller: BlockRef,
    pub string_palette: BlockRef,
    pub node_name_offset: u32,
    pub property_type_offset: u32,
    pub controller_type_offset: u32,
    pub controller_id_offset: u32,
    pub interpolator_id_offset: u32,
}

#[derive(Debug, Clone, Default)]
pub struct ControllerSequence {
    pub name: String,
    pub controlled_blocks: Vec<ControlledBlock>,
    pub array_grow_by: u32,
    pub weight: f32,
    pub text_keys: BlockRef,
    pub cycle_type: u32,
    pub frequency: f32,
    pub start_time: f32,
    pub stop_time: f32,
    pub manager: BlockRef,
    pub accum_root_name: String,
    pub string_palette: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct BSplineData {
    pub float_control_points: Vec<f32>,
    pub compact_control_points: Vec<i16>,
}

#[derive(Debug, Clone, Default)]
pub struct BSplineBasisData {
    pub num_control_points: u32,
}

#[derive(Debug, Clone, Default)]
pub struct BSplineCompTransformInterpolator {
    pub start_time: f32,
    pub stop_time: f32,
    pub spline_data: BlockRef,
    pub basis_data: BlockRef,
    pub translation: Vec3,
    pub rotation: [f32; 4],
    pub scale: f32,
    pub translation_handle: u32,
    pub rotation_handle: u32,
    pub scale_handle: u32,
    pub translation_offset: f32,
    pub translation_half_range: f32,
    pub rotation_offset: f32,
    pub rotation_half_range: f32,
    pub scale_offset: f32,
    pub scale_half_range: f32,
}

/// `NiBSplineCompFloatInterpolator` (nif.xml): spline interpolator plus the
/// compact control-point range. Pure structure, no semantic interpretation.
#[derive(Debug, Clone, Default)]
pub struct BSplineCompFloatInterpolator {
    pub start_time: f32,
    pub stop_time: f32,
    pub spline_data: BlockRef,
    pub basis_data: BlockRef,
    pub value: f32,
    pub handle: u32,
    pub float_offset: f32,
    pub float_half_range: f32,
}

/// `NiBSplineCompPoint3Interpolator` (nif.xml): same base with a Vector3
/// value and a position range.
#[derive(Debug, Clone, Default)]
pub struct BSplineCompPoint3Interpolator {
    pub start_time: f32,
    pub stop_time: f32,
    pub spline_data: BlockRef,
    pub basis_data: BlockRef,
    pub value: Vec3,
    pub handle: u32,
    pub position_offset: f32,
    pub position_half_range: f32,
}

/// `NiControllerManager` (nif.xml): cumulative flag, sequence refs, palette.
#[derive(Debug, Clone, Default)]
pub struct ControllerManager {
    pub base: TimeController,
    pub cumulative: bool,
    pub sequences: Vec<BlockRef>,
    pub object_palette: BlockRef,
}

/// `NiPSysBombModifier` (nif.xml): particle modifier with a bomb target.
#[derive(Debug, Clone, Default)]
pub struct PSysBombModifier {
    pub base: PSysModifier,
    pub bomb_object: BlockRef,
    pub bomb_axis: Vec3,
    pub decay: f32,
    pub delta_v: f32,
    pub decay_type: u32,
    pub symmetry_type: u32,
}

#[derive(Debug, Clone, Default)]
pub struct GeometryData {
    pub group_id: i32,
    pub vertices: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub tangents: Vec<Vec3>,
    pub bitangents: Vec<Vec3>,
    pub bound_center: Vec3,
    pub bound_radius: f32,
    pub colors: Vec<Color4>,
    /// One set of `(u, v)` pairs per UV set.
    pub uvs: Vec<Vec<(f32, f32)>>,
    pub consistency: u16,
    pub additional: BlockRef,
    pub num_triangles: u16,
}

#[derive(Debug, Clone)]
pub struct TriStripsData {
    pub geom: GeometryData,
    pub strip_lengths: Vec<u16>,
    pub points: Vec<u16>,
}

#[derive(Debug, Clone)]
pub struct TriShapeData {
    pub geom: GeometryData,
    pub triangle_points: u32,
    pub triangles: Vec<[u16; 3]>,
    pub match_groups: Vec<Vec<u16>>,
}

#[derive(Debug, Clone, Default)]
pub struct MorphTarget {
    pub frame_name: String,
    pub legacy_weight: f32,
    pub vectors: Vec<Vec3>,
}

#[derive(Debug, Clone, Default)]
pub struct MorphData {
    pub num_morphs: u32,
    pub num_vertices: u32,
    pub relative_targets: u8,
    pub morphs: Vec<MorphTarget>,
}

#[derive(Debug, Clone, Default)]
pub struct GeomMorpherController {
    pub base: TimeController,
    pub morpher_flags: u16,
    pub data: BlockRef,
    pub always_update: u8,
    pub interpolators: Vec<BlockRef>,
}

#[derive(Debug, Clone, Default)]
pub struct ParticleInfo {
    pub velocity: Vec3,
    pub age: f32,
    pub life_span: f32,
    pub last_update: f32,
    pub spawn_generation: u16,
    pub code: u16,
}

#[derive(Debug, Clone, Default)]
pub struct MeshParticleData {
    pub default_pool_size: u32,
    pub fill_pools_on_load: bool,
    pub generation_pool_sizes: Vec<u32>,
    pub particle_meshes: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct PSysData {
    pub geom: GeometryData,
    /// Present for `NiMeshPSysData`; the mesh-particle pool/template state.
    pub mesh: Option<MeshParticleData>,
    pub has_radii: bool,
    pub radii: Vec<f32>,
    pub num_active: u16,
    pub has_sizes: bool,
    pub sizes: Vec<f32>,
    pub has_rotations: bool,
    pub rotations: Vec<[f32; 4]>,
    pub has_rotation_angles: bool,
    pub rotation_angles: Vec<f32>,
    pub has_rotation_axes: bool,
    pub rotation_axes: Vec<Vec3>,
    pub particle_info: Vec<ParticleInfo>,
    pub has_rotation_speeds: bool,
    pub rotation_speeds: Vec<f32>,
    pub num_added_particles: u16,
    pub added_particles_base: u16,
}

#[derive(Debug, Clone)]
pub struct ParticleSystem {
    pub geom: TriGeom,
    pub world_space: u8,
    pub modifiers: Vec<BlockRef>,
    /// True for `NiMeshParticleSystem`; particles render as authored meshes
    /// instead of sprites.
    pub mesh_particles: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PSysCtlrKind {
    #[default]
    Emitter,
    ModifierActive,
    GravityStrength,
    EmitterInitialRadius,
    EmitterSpeed,
    EmitterLifeSpan,
    InitialRotSpeed,
    EmitterDeclinationVar,
    EmitterPlanarAngleVar,
    InitialRotAngle,
}

impl PSysCtlrKind {
    pub fn type_name(self) -> &'static str {
        match self {
            Self::Emitter => "NiPSysEmitterCtlr",
            Self::ModifierActive => "NiPSysModifierActiveCtlr",
            Self::GravityStrength => "NiPSysGravityStrengthCtlr",
            Self::EmitterInitialRadius => "NiPSysEmitterInitialRadiusCtlr",
            Self::EmitterSpeed => "NiPSysEmitterSpeedCtlr",
            Self::EmitterLifeSpan => "NiPSysEmitterLifeSpanCtlr",
            Self::InitialRotSpeed => "NiPSysInitialRotSpeedCtlr",
            Self::EmitterDeclinationVar => "NiPSysEmitterDeclinationVarCtlr",
            Self::EmitterPlanarAngleVar => "NiPSysEmitterPlanarAngleVarCtlr",
            Self::InitialRotAngle => "NiPSysInitialRotAngleCtlr",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct PSysEmitterCtlr {
    pub kind: PSysCtlrKind,
    pub base: TimeController,
    pub interpolator: BlockRef,
    pub modifier_name: String,
    pub visibility_interpolator: BlockRef,
}

/// Deprecated pre-10.2 emitter controller data. The birth-rate curve uses
/// float keys; the active-state curve uses linear byte keys.
#[derive(Debug, Clone, Default)]
pub struct PSysEmitterCtlrData {
    pub birth_rate_keys: Vec<FloatKey>,
    pub active_keys: Vec<BoolKey>,
}

#[derive(Debug, Clone, Default)]
pub struct PSysModifier {
    pub name: String,
    pub order: u32,
    pub target: BlockRef,
    pub active: u8,
}

#[derive(Debug, Clone, Default)]
pub struct PSysAgeDeathModifier {
    pub base: PSysModifier,
    pub spawn_on_death: u8,
    pub spawn_modifier: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct PSysBoundUpdateModifier {
    pub base: PSysModifier,
    pub update_skip: u16,
}

#[derive(Debug, Clone, Default)]
pub struct PSysColorModifier {
    pub base: PSysModifier,
    pub data: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct PSysGrowFadeModifier {
    pub base: PSysModifier,
    pub grow_time: f32,
    pub grow_generation: u16,
    pub fade_time: f32,
    pub fade_generation: u16,
}

#[derive(Debug, Clone, Default)]
pub struct PSysSpawnModifier {
    pub base: PSysModifier,
    pub num_spawn_generations: u16,
    pub percentage_spawned: f32,
    pub min_num_to_spawn: u16,
    pub max_num_to_spawn: u16,
    pub spawn_speed_variation: f32,
    pub spawn_dir_variation: f32,
    pub life_span: f32,
    pub life_span_variation: f32,
}

#[derive(Debug, Clone, Default)]
pub struct PSysEmitter {
    pub base: PSysModifier,
    pub speed: f32,
    pub speed_variation: f32,
    pub declination: f32,
    pub declination_variation: f32,
    pub planar_angle: f32,
    pub planar_angle_variation: f32,
    pub initial_color: Color4,
    pub initial_radius: f32,
    pub radius_variation: f32,
    pub life_span: f32,
    pub life_span_variation: f32,
}

#[derive(Debug, Clone, Default)]
pub struct PSysVolumeEmitter {
    pub base: PSysEmitter,
    pub emitter_object: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct PSysBoxEmitter {
    pub base: PSysVolumeEmitter,
    pub width: f32,
    pub height: f32,
    pub depth: f32,
}

#[derive(Debug, Clone, Default)]
pub struct PSysSphereEmitter {
    pub base: PSysVolumeEmitter,
    pub radius: f32,
}

#[derive(Debug, Clone, Default)]
pub struct PSysCylinderEmitter {
    pub base: PSysVolumeEmitter,
    pub radius: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Default)]
pub struct PSysGravityModifier {
    pub base: PSysModifier,
    pub gravity_object: BlockRef,
    pub gravity_axis: Vec3,
    pub decay: f32,
    pub strength: f32,
    pub force_type: u32,
    pub turbulence: f32,
    pub turbulence_scale: f32,
}

#[derive(Debug, Clone, Default)]
pub struct PSysRotationModifier {
    pub base: PSysModifier,
    pub rotation_speed: f32,
    pub rotation_speed_variation: f32,
    pub rotation_angle: f32,
    pub rotation_angle_variation: f32,
    pub random_rot_speed_sign: bool,
    pub random_axis: bool,
    pub axis: Vec3,
}

#[derive(Debug, Clone, Default)]
pub struct PSysColliderManager {
    pub base: PSysModifier,
    pub collider: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct PSysMeshEmitter {
    pub base: PSysEmitter,
    pub emitter_meshes: Vec<BlockRef>,
    pub initial_velocity_type: u32,
    pub emission_type: u32,
    pub emission_axis: Vec3,
}

#[derive(Debug, Clone, Default)]
pub struct PSysMeshUpdateModifier {
    pub base: PSysModifier,
    pub meshes: Vec<BlockRef>,
}

#[derive(Debug, Clone, Default)]
pub struct PSysDragModifier {
    pub base: PSysModifier,
    pub drag_object: BlockRef,
    pub drag_axis: Vec3,
    pub percentage: f32,
    pub range: f32,
    pub range_falloff: f32,
}

#[derive(Debug, Clone, Default)]
pub struct PSysCollider {
    pub bounce: f32,
    pub spawn_on_collide: bool,
    pub die_on_collide: bool,
    pub spawn_modifier: BlockRef,
    pub parent: BlockRef,
    pub next_collider: BlockRef,
    pub collider_object: BlockRef,
    /// `NiPSysSphericalCollider.radius`; zero for planar colliders.
    pub radius: f32,
}

#[derive(Debug, Clone, Default)]
pub struct PSysPlanarCollider {
    pub base: PSysCollider,
    pub width: f32,
    pub height: f32,
    pub x_axis: Vec3,
    pub y_axis: Vec3,
}

#[derive(Debug, Clone, Default)]
pub struct LookAtInterpolator {
    pub flags: u16,
    pub look_at: BlockRef,
    pub look_at_name: String,
    pub translation: Vec3,
    pub rotation: [f32; 4],
    pub scale: f32,
    pub translation_interpolator: BlockRef,
    pub roll_interpolator: BlockRef,
    pub scale_interpolator: BlockRef,
}

#[derive(Debug, Clone, Default)]
pub struct ColorKey {
    pub time: f32,
    pub value: Color4,
    pub forward: Option<Color4>,
    pub backward: Option<Color4>,
    pub tbc: Option<(f32, f32, f32)>,
}

#[derive(Debug, Clone, Default)]
pub struct ColorData {
    /// Raw `NiKeyType` value: 1 linear, 2 Bezier, 3 TBC, 5 step/constant.
    pub interpolation: u32,
    pub keys: Vec<ColorKey>,
}

/// `NiDefaultAVObjectPalette`: a scene ref followed by named object refs.
/// The name/ref pairs are stored inline, not in a string palette.
#[derive(Debug, Clone, Default)]
pub struct AvObjectPalette {
    pub scene: BlockRef,
    pub objects: Vec<(String, BlockRef)>,
}

#[derive(Debug, Clone)]
pub enum Block {
    Node(Node),
    TriStrips(TriGeom),
    TriShape(TriGeom),
    TriStripsData(TriStripsData),
    TriShapeData(TriShapeData),
    Material(Material),
    ZBuffer(ZBuffer),
    VertexColor(VertexColor),
    Texturing(Texturing),
    SourceTexture(SourceTexture),
    Alpha(Alpha),
    StringExtra(StringExtra),
    ShaderExtra(ShaderExtra),
    ToonExtra(ToonExtra),
    TextKeyExtra(TextKeyExtra),
    IntegerExtra(IntegerExtra),
    BooleanExtra(BooleanExtra),
    Stencil(Stencil),
    CollisionData(CollisionData),
    TransformController(TransformController),
    KeyframeController(TransformController),
    AlphaController(AlphaController),
    VisController(VisController),
    TextureTransformController(TextureTransformController),
    FlipController(FlipController),
    BillboardNode(BillboardNode),
    LodNode(LodNode),
    SortAdjustNode(SortAdjustNode),
    RoomGroup(RoomGroup),
    Specular(Specular),
    Dither(Dither),
    Fog(Fog),
    PixelData(PixelData),
    RangeLodData(RangeLodData),
    TransformInterpolator(TransformInterpolator),
    FloatInterpolator(FloatInterpolator),
    BoolInterpolator(BoolInterpolator),
    BlendFloatInterpolator(BlendFloatInterpolator),
    BlendBoolInterpolator(BlendBoolInterpolator),
    BlendAccumTransformInterpolator(BlendAccumTransformInterpolator),
    PathInterpolator(PathInterpolator),
    MultiTargetTransformController(MultiTargetTransformController),
    SkinInstance(SkinInstance),
    SkinData(SkinData),
    MaterialColorController(MaterialColorController),
    TextureEffect(TextureEffect),
    DirectionalLight(Light),
    Room(Room),
    Shade(Shade),
    IntegersExtra(IntegersExtra),
    FloatExtra(FloatExtra),
    Palette(Palette),
    TransformData(KeyframeData),
    FloatData(FloatData),
    PosData(PosData),
    BoolData(BoolData),
    Point3Interpolator(Point3Interpolator),
    SkinPartition(SkinPartitionBlock),
    BoneLodController(BoneLodController),
    Camera(Camera),
    PointLight(PointLight),
    SpotLight(SpotLight),
    AmbientLight(Light),
    Portal(Portal),
    ColorExtra(ColorExtra),
    StringPalette(StringPalette),
    ControllerSequence(ControllerSequence),
    BSplineData(BSplineData),
    BSplineBasisData(BSplineBasisData),
    BSplineCompTransformInterpolator(BSplineCompTransformInterpolator),
    BSplineCompFloatInterpolator(BSplineCompFloatInterpolator),
    BSplineCompPoint3Interpolator(BSplineCompPoint3Interpolator),
    ControllerManager(ControllerManager),
    PSysBombModifier(PSysBombModifier),
    GeomMorpherController(GeomMorpherController),
    MorphData(MorphData),
    ParticleSystem(ParticleSystem),
    PSysData(PSysData),
    PSysEmitterCtlr(PSysEmitterCtlr),
    PSysEmitterCtlrData(PSysEmitterCtlrData),
    PSysUpdateCtlr(TimeController),
    PSysResetOnLoopCtlr(TimeController),
    PSysAgeDeathModifier(PSysAgeDeathModifier),
    PSysBoundUpdateModifier(PSysBoundUpdateModifier),
    PSysColorModifier(PSysColorModifier),
    PSysGrowFadeModifier(PSysGrowFadeModifier),
    PSysSpawnModifier(PSysSpawnModifier),
    PSysPositionModifier(PSysModifier),
    PSysBoxEmitter(PSysBoxEmitter),
    PSysSphereEmitter(PSysSphereEmitter),
    PSysCylinderEmitter(PSysCylinderEmitter),
    PSysGravityModifier(PSysGravityModifier),
    PSysRotationModifier(PSysRotationModifier),
    PSysColliderManager(PSysColliderManager),
    PSysMeshEmitter(PSysMeshEmitter),
    PSysMeshUpdateModifier(PSysMeshUpdateModifier),
    PSysDragModifier(PSysDragModifier),
    PSysPlanarCollider(PSysPlanarCollider),
    PSysSphericalCollider(PSysCollider),
    LookAtInterpolator(LookAtInterpolator),
    ColorData(ColorData),
    AvObjectPalette(AvObjectPalette),
    /// Proprietary or version-specific block whose bytes are preserved but
    /// not interpreted. Accounting stays complete without inventing fields.
    Opaque(&'static str, Vec<u8>),
}

impl Block {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Node(_) => "NiNode",
            Self::TriStrips(_) => "NiTriStrips",
            Self::TriShape(_) => "NiTriShape",
            Self::TriStripsData(_) => "NiTriStripsData",
            Self::TriShapeData(_) => "NiTriShapeData",
            Self::Material(_) => "NiMaterialProperty",
            Self::ZBuffer(_) => "NiZBufferProperty",
            Self::VertexColor(_) => "NiVertexColorProperty",
            Self::Texturing(_) => "NiTexturingProperty",
            Self::SourceTexture(_) => "NiSourceTexture",
            Self::Alpha(_) => "NiAlphaProperty",
            Self::StringExtra(_) => "NiStringExtraData",
            Self::ShaderExtra(_) => "NPTR_ISShader_v2",
            Self::ToonExtra(_) => "NsPgToonExtraData",
            Self::TextKeyExtra(_) => "NiTextKeyExtraData",
            Self::IntegerExtra(_) => "NiIntegerExtraData",
            Self::BooleanExtra(_) => "NiBooleanExtraData",
            Self::Stencil(_) => "NiStencilProperty",
            Self::CollisionData(_) => "NiCollisionData",
            Self::TransformController(_) => "NiTransformController",
            Self::KeyframeController(_) => "NiKeyframeController",
            Self::AlphaController(_) => "NiAlphaController",
            Self::VisController(_) => "NiVisController",
            Self::TextureTransformController(_) => "NiTextureTransformController",
            Self::FlipController(_) => "NiFlipController",
            Self::BillboardNode(_) => "NiBillboardNode",
            Self::LodNode(_) => "NiLODNode",
            Self::SortAdjustNode(_) => "NiSortAdjustNode",
            Self::RoomGroup(_) => "NiRoomGroup",
            Self::Specular(_) => "NiSpecularProperty",
            Self::Dither(_) => "NiDitherProperty",
            Self::Fog(_) => "NiFogProperty",
            Self::PixelData(_) => "NiPixelData",
            Self::RangeLodData(_) => "NiRangeLODData",
            Self::TransformInterpolator(_) => "NiTransformInterpolator",
            Self::FloatInterpolator(_) => "NiFloatInterpolator",
            Self::BoolInterpolator(interpolator) => {
            if interpolator.timeline {
                "NiBoolTimelineInterpolator"
            } else {
                "NiBoolInterpolator"
            }
        }
            Self::BlendFloatInterpolator(_) => "NiBlendFloatInterpolator",
            Self::BlendBoolInterpolator(_) => "NiBlendBoolInterpolator",
            Self::BlendAccumTransformInterpolator(_) => "NiBlendAccumTransformInterpolator",
            Self::PathInterpolator(_) => "NiPathInterpolator",
            Self::MultiTargetTransformController(_) => "NiMultiTargetTransformController",
            Self::SkinInstance(_) => "NiSkinInstance",
            Self::SkinData(_) => "NiSkinData",
            Self::MaterialColorController(_) => "NiMaterialColorController",
            Self::TextureEffect(_) => "NiTextureEffect",
            Self::DirectionalLight(_) => "NiDirectionalLight",
            Self::Room(_) => "NiRoom",
            Self::Shade(_) => "NiShadeProperty",
            Self::IntegersExtra(_) => "NiIntegersExtraData",
            Self::FloatExtra(_) => "NiFloatExtraData",
            Self::Palette(_) => "NiPalette",
            Self::TransformData(_) => "NiTransformData",
            Self::FloatData(_) => "NiFloatData",
            Self::PosData(_) => "NiPosData",
            Self::BoolData(_) => "NiBoolData",
            Self::Point3Interpolator(_) => "NiPoint3Interpolator",
            Self::SkinPartition(_) => "NiSkinPartition",
            Self::BoneLodController(_) => "NiBoneLODController",
            Self::Camera(_) => "NiCamera",
            Self::PointLight(_) => "NiPointLight",
            Self::SpotLight(_) => "NiSpotLight",
            Self::AmbientLight(_) => "NiAmbientLight",
            Self::Portal(_) => "NiPortal",
            Self::ColorExtra(_) => "NiColorExtraData",
            Self::StringPalette(_) => "NiStringPalette",
            Self::ControllerSequence(_) => "NiControllerSequence",
            Self::BSplineData(_) => "NiBSplineData",
            Self::BSplineBasisData(_) => "NiBSplineBasisData",
            Self::BSplineCompTransformInterpolator(_) => "NiBSplineCompTransformInterpolator",
            Self::BSplineCompFloatInterpolator(_) => "NiBSplineCompFloatInterpolator",
            Self::BSplineCompPoint3Interpolator(_) => "NiBSplineCompPoint3Interpolator",
            Self::ControllerManager(_) => "NiControllerManager",
            Self::PSysBombModifier(_) => "NiPSysBombModifier",
            Self::GeomMorpherController(_) => "NiGeomMorpherController",
            Self::MorphData(_) => "NiMorphData",
            Self::ParticleSystem(system) => {
                if system.mesh_particles {
                    "NiMeshParticleSystem"
                } else {
                    "NiParticleSystem"
                }
            }
            Self::PSysData(data) => {
                if data.mesh.is_some() {
                    "NiMeshPSysData"
                } else {
                    "NiPSysData"
                }
            }
            Self::PSysEmitterCtlr(controller) => controller.kind.type_name(),
            Self::PSysEmitterCtlrData(_) => "NiPSysEmitterCtlrData",
            Self::PSysUpdateCtlr(_) => "NiPSysUpdateCtlr",
            Self::PSysResetOnLoopCtlr(_) => "NiPSysResetOnLoopCtlr",
            Self::PSysAgeDeathModifier(_) => "NiPSysAgeDeathModifier",
            Self::PSysBoundUpdateModifier(_) => "NiPSysBoundUpdateModifier",
            Self::PSysColorModifier(_) => "NiPSysColorModifier",
            Self::PSysGrowFadeModifier(_) => "NiPSysGrowFadeModifier",
            Self::PSysSpawnModifier(_) => "NiPSysSpawnModifier",
            Self::PSysPositionModifier(_) => "NiPSysPositionModifier",
            Self::PSysBoxEmitter(_) => "NiPSysBoxEmitter",
            Self::PSysSphereEmitter(_) => "NiPSysSphereEmitter",
            Self::PSysCylinderEmitter(_) => "NiPSysCylinderEmitter",
            Self::PSysGravityModifier(_) => "NiPSysGravityModifier",
            Self::PSysRotationModifier(_) => "NiPSysRotationModifier",
            Self::PSysColliderManager(_) => "NiPSysColliderManager",
            Self::PSysMeshEmitter(_) => "NiPSysMeshEmitter",
            Self::PSysMeshUpdateModifier(_) => "NiPSysMeshUpdateModifier",
            Self::PSysDragModifier(_) => "NiPSysDragModifier",
            Self::PSysPlanarCollider(_) => "NiPSysPlanarCollider",
            Self::PSysSphericalCollider(_) => "NiPSysSphericalCollider",
            Self::LookAtInterpolator(_) => "NiLookAtInterpolator",
            Self::ColorData(_) => "NiColorData",
            Self::AvObjectPalette(_) => "NiDefaultAVObjectPalette",
            Self::Opaque(name, _) => name,
        }
    }
}

pub fn parse_block(
    reader: &mut Reader<'_>,
    index: u32,
    type_name: &str,
    legacy: bool,
    legacy_101: bool,
    has_phase: bool,
) -> Result<Block, NifError> {
    let _ = (legacy, legacy_101);

    match type_name {
        "NPTR_ISShader_v2" => Ok(Block::ShaderExtra(read_shader_extra(reader)?)),
        "NsPgToonExtraData" => Ok(Block::ToonExtra(ToonExtra)),
        "NiBlendFloatInterpolator" => Ok(Block::BlendFloatInterpolator(
            read_blend_float_interpolator(reader)?,
        )),
        "NiBlendBoolInterpolator" => Ok(Block::BlendBoolInterpolator(
            read_blend_bool_interpolator(reader)?,
        )),
        "NiBlendAccumTransformInterpolator" => Ok(Block::BlendAccumTransformInterpolator(
            read_blend_accum_transform_interpolator(reader)?,
        )),
        "NiDefaultAVObjectPalette" => Ok(Block::AvObjectPalette(read_av_palette(reader)?)),
        "NiNode" => Ok(Block::Node(read_node(reader, legacy_101)?)),
        "NiTriStrips" | "NiTriShape" => {
            let geom = read_trigeom(reader, legacy_101)?;
            if type_name == "NiTriStrips" {
                Ok(Block::TriStrips(geom))
            } else {
                Ok(Block::TriShape(geom))
            }
        }
        "NiTriStripsData" => Ok(Block::TriStripsData(read_tristrips_data(
            reader,
            legacy,
            legacy_101,
        )?)),
        "NiTriShapeData" => Ok(Block::TriShapeData(read_trishape_data(
            reader,
            legacy,
            legacy_101,
        )?)),
        "NiMaterialProperty" => Ok(Block::Material(read_material(reader, legacy_101)?)),
        "NiZBufferProperty" => Ok(Block::ZBuffer(read_zbuffer(reader, legacy_101)?)),
        "NiVertexColorProperty" => Ok(Block::VertexColor(read_vertex_color(
            reader,
            legacy_101,
        )?)),
        "NiTexturingProperty" => Ok(Block::Texturing(read_texturing(
            reader,
            legacy,
            legacy_101,
        )?)),
        "NiSourceTexture" => Ok(Block::SourceTexture(read_source_texture(
            reader,
            legacy_101,
        )?)),
        "NiSourceCubeMap" => Ok(Block::SourceTexture(read_source_texture(
            reader,
            legacy_101,
        )?)),
        "NiAlphaProperty" => Ok(Block::Alpha(read_alpha(reader, legacy_101)?)),
        "NiStringExtraData" => Ok(Block::StringExtra(read_string_extra(
            reader,
            legacy_101,
        )?)),
        "NiTextKeyExtraData" => Ok(Block::TextKeyExtra(read_text_key_extra(reader)?)),
        "NiIntegerExtraData" => Ok(Block::IntegerExtra(read_integer_extra(reader)?)),
        "NiBooleanExtraData" => Ok(Block::BooleanExtra(read_boolean_extra(reader)?)),
        "NiStencilProperty" => Ok(Block::Stencil(read_stencil(reader, legacy_101)?)),
        "NiCollisionData" => Ok(Block::CollisionData(read_collision(
            reader,
            legacy_101,
        )?)),
        "NiTransformController" => Ok(Block::TransformController(read_transform_controller(reader)?)),
        "NiKeyframeController" => Ok(Block::KeyframeController(read_keyframe_controller(reader)?)),
        "NiAlphaController" => Ok(Block::AlphaController(read_alpha_controller(reader)?)),
        "NiVisController" => Ok(Block::VisController(read_vis_controller(reader)?)),
        "NiTextureTransformController" => Ok(Block::TextureTransformController(
            read_texture_transform_controller(reader, legacy_101)?,
        )),
        "NiFlipController" => Ok(Block::FlipController(read_flip_controller(
            reader,
            legacy_101,
        )?)),
        "NiBillboardNode" => Ok(Block::BillboardNode(read_billboard_node(
            reader,
            legacy_101,
        )?)),
        "NiLODNode" => Ok(Block::LodNode(read_lod_node(reader, legacy_101)?)),
        "NiSortAdjustNode" => Ok(Block::SortAdjustNode(read_sort_adjust_node(
            reader,
            legacy_101,
        )?)),
        "NiSpecularProperty" => Ok(Block::Specular(read_specular(reader)?)),
        "NiDitherProperty" => Ok(Block::Dither(read_dither(reader)?)),
        "NiFogProperty" => Ok(Block::Fog(read_fog(reader)?)),
        "NiPixelData" => Ok(Block::PixelData(read_pixel_data(
            reader,
            legacy,
            legacy_101,
        )?)),
        "NiRangeLODData" => Ok(Block::RangeLodData(read_range_lod_data(reader)?)),
        "NiTransformInterpolator" => Ok(Block::TransformInterpolator(
            read_transform_interpolator(reader)?,
        )),
        "NiFloatInterpolator" => Ok(Block::FloatInterpolator(read_float_interpolator(reader)?)),
        "NiBoolInterpolator" => Ok(Block::BoolInterpolator(read_bool_interpolator(reader)?)),
        "NiBoolTimelineInterpolator" => {
            let mut interpolator = read_bool_interpolator(reader)?;
            interpolator.timeline = true;
            Ok(Block::BoolInterpolator(interpolator))
        }
        "NiPathInterpolator" => Ok(Block::PathInterpolator(read_path_interpolator(reader)?)),
        "NiMultiTargetTransformController" => Ok(Block::MultiTargetTransformController(
            read_multi_target_controller(reader)?,
        )),
        "NiSkinInstance" => Ok(Block::SkinInstance(read_skin_instance(reader)?)),
        "NiSkinData" => Ok(Block::SkinData(read_skin_data(reader)?)),
        "NiMaterialColorController" => Ok(Block::MaterialColorController(
            read_material_color_controller(reader, legacy_101)?,
        )),
        "NiTextureEffect" => {
            let effect = read_texture_effect(reader, legacy && !legacy_101)?;
            if legacy_101 {
                reader.take(7)?;
            }
            Ok(Block::TextureEffect(effect))
        }
        "NiDirectionalLight" => Ok(Block::DirectionalLight(read_light(reader)?)),
        "NiRoomGroup" => Ok(Block::RoomGroup(read_room_group(reader, legacy_101)?)),
        "NiRoom" => Ok(Block::Room(read_room(reader, legacy_101)?)),
        "NiShadeProperty" => Ok(Block::Shade(read_shade(reader)?)),
        "NiIntegersExtraData" => Ok(Block::IntegersExtra(read_integers_extra(reader)?)),
        "NiFloatExtraData" => Ok(Block::FloatExtra(read_float_extra(reader)?)),
        "NiPalette" => Ok(Block::Palette(read_palette(reader)?)),
        "NiTransformData" => Ok(Block::TransformData(read_keyframe_data(reader, legacy_101)?)),
        "NiKeyframeData" => Ok(Block::TransformData(read_keyframe_data(
            reader,
            legacy_101,
        )?)),
        "NiFloatData" => Ok(Block::FloatData(read_float_data(reader)?)),
        "NiPosData" => Ok(Block::PosData(read_pos_data(reader)?)),
        "NiBoolData" => Ok(Block::BoolData(read_bool_data(reader)?)),
        "NiPoint3Interpolator" => Ok(Block::Point3Interpolator(read_point3_interpolator(reader)?)),
        "NiLookAtInterpolator" => Ok(Block::LookAtInterpolator(read_look_at_interpolator(
            reader,
        )?)),
        "NiSkinPartition" => Ok(Block::SkinPartition(read_skin_partition(reader)?)),
        "NiBoneLODController" => Ok(Block::BoneLodController(read_bone_lod_controller(reader)?)),
        "NiCamera" => Ok(Block::Camera(read_camera(reader)?)),
        "NiPointLight" => Ok(Block::PointLight(read_point_light(reader)?)),
        "NiSpotLight" => Ok(Block::SpotLight(read_spot_light(reader)?)),
        "NiAmbientLight" => Ok(Block::AmbientLight(read_light(reader)?)),
        "NiPortal" => Ok(Block::Portal(read_portal(reader)?)),
        "NiColorExtraData" => Ok(Block::ColorExtra(read_color_extra(reader)?)),
        "NiStringPalette" => Ok(Block::StringPalette(read_string_palette(reader)?)),
        "NiControllerSequence" => Ok(Block::ControllerSequence(read_controller_sequence(
            reader, has_phase,
        )?)),
        "NiBSplineData" => Ok(Block::BSplineData(read_bspline_data(reader)?)),
        "NiBSplineBasisData" => Ok(Block::BSplineBasisData(read_bspline_basis_data(reader)?)),
        "NiBSplineCompTransformInterpolator" => Ok(Block::BSplineCompTransformInterpolator(
            read_bspline_comp_transform_interpolator(reader)?,
        )),
        "NiBSplineCompFloatInterpolator" => Ok(Block::BSplineCompFloatInterpolator(
            read_bspline_comp_float_interpolator(reader)?,
        )),
        "NiBSplineCompPoint3Interpolator" => Ok(Block::BSplineCompPoint3Interpolator(
            read_bspline_comp_point3_interpolator(reader)?,
        )),
        "NiControllerManager" => Ok(Block::ControllerManager(read_controller_manager(reader)?)),
        "NiPSysBombModifier" => Ok(Block::PSysBombModifier(read_psys_bomb_modifier(reader)?)),
        "NiGeomMorpherController" => Ok(Block::GeomMorpherController(
            read_geom_morpher_controller(reader)?,
        )),
        "NiMorphData" => Ok(Block::MorphData(read_morph_data(reader)?)),
        "NiParticleSystem" => Ok(Block::ParticleSystem(read_particle_system(
            reader,
            legacy_101,
        )?)),
        "NiMeshParticleSystem" => {
            let mut system = read_particle_system(reader, legacy_101)?;
            system.mesh_particles = true;
            Ok(Block::ParticleSystem(system))
        }
        "NiPSysData" => Ok(Block::PSysData(read_psys_data(
            reader,
            legacy,
            legacy_101,
        )?)),
        "NiMeshPSysData" => {
            let mut data = read_psys_data(reader, legacy, legacy_101)?;
            let default_pool_size = reader.u32()?;
            let fill_pools_on_load = reader.u8()? != 0;
            let count = checked_count(reader)?;
            let mut generation_pool_sizes = Vec::with_capacity(count);
            for _ in 0..count {
                generation_pool_sizes.push(reader.u32()?);
            }
            let particle_meshes = reader.i32()?;
            data.mesh = Some(MeshParticleData {
                default_pool_size,
                fill_pools_on_load,
                generation_pool_sizes,
                particle_meshes,
            });
            Ok(Block::PSysData(data))
        }
        "NiPSysEmitterCtlr" => Ok(Block::PSysEmitterCtlr(read_psys_emitter_ctlr(reader)?)),
        "NiPSysEmitterCtlrData" => Ok(Block::PSysEmitterCtlrData(
            read_psys_emitter_ctlr_data(reader)?,
        )),
        "NiPSysModifierActiveCtlr" => Ok(Block::PSysEmitterCtlr(read_psys_modifier_ctlr(
            reader,
            PSysCtlrKind::ModifierActive,
        )?)),
        "NiPSysGravityStrengthCtlr" => Ok(Block::PSysEmitterCtlr(read_psys_modifier_ctlr(
            reader,
            PSysCtlrKind::GravityStrength,
        )?)),
        "NiPSysEmitterInitialRadiusCtlr" => Ok(Block::PSysEmitterCtlr(
            read_psys_modifier_ctlr(reader, PSysCtlrKind::EmitterInitialRadius)?,
        )),
        "NiPSysEmitterSpeedCtlr" => Ok(Block::PSysEmitterCtlr(read_psys_modifier_ctlr(
            reader,
            PSysCtlrKind::EmitterSpeed,
        )?)),
        "NiPSysEmitterLifeSpanCtlr" => Ok(Block::PSysEmitterCtlr(read_psys_modifier_ctlr(
            reader,
            PSysCtlrKind::EmitterLifeSpan,
        )?)),
        "NiPSysInitialRotSpeedCtlr" => Ok(Block::PSysEmitterCtlr(read_psys_modifier_ctlr(
            reader,
            PSysCtlrKind::InitialRotSpeed,
        )?)),
        "NiPSysEmitterDeclinationVarCtlr" => Ok(Block::PSysEmitterCtlr(
            read_psys_modifier_ctlr(reader, PSysCtlrKind::EmitterDeclinationVar)?,
        )),
        "NiPSysEmitterPlanarAngleVarCtlr" => Ok(Block::PSysEmitterCtlr(
            read_psys_modifier_ctlr(reader, PSysCtlrKind::EmitterPlanarAngleVar)?,
        )),
        "NiPSysInitialRotAngleCtlr" => Ok(Block::PSysEmitterCtlr(read_psys_modifier_ctlr(
            reader,
            PSysCtlrKind::InitialRotAngle,
        )?)),
        "NiPSysUpdateCtlr" => Ok(Block::PSysUpdateCtlr(read_time_controller(reader)?)),
        "NiPSysResetOnLoopCtlr" => Ok(Block::PSysResetOnLoopCtlr(read_time_controller(
            reader,
        )?)),
        "NiPSysAgeDeathModifier" => Ok(Block::PSysAgeDeathModifier(
            read_psys_age_death_modifier(reader)?,
        )),
        "NiPSysBoundUpdateModifier" => Ok(Block::PSysBoundUpdateModifier(
            read_psys_bound_update_modifier(reader)?,
        )),
        "NiPSysColorModifier" => Ok(Block::PSysColorModifier(read_psys_color_modifier(reader)?)),
        "NiPSysGrowFadeModifier" => Ok(Block::PSysGrowFadeModifier(
            read_psys_grow_fade_modifier(reader)?,
        )),
        "NiPSysSpawnModifier" => Ok(Block::PSysSpawnModifier(read_psys_spawn_modifier(reader)?)),
        "NiPSysPositionModifier" => Ok(Block::PSysPositionModifier(read_psys_modifier(reader)?)),
        "NiPSysBoxEmitter" => Ok(Block::PSysBoxEmitter(read_psys_box_emitter(reader, legacy)?)),
        "NiPSysSphereEmitter" => {
            let base = read_psys_volume_emitter(reader, legacy)?;
            let radius = reader.f32()?;
            Ok(Block::PSysSphereEmitter(PSysSphereEmitter { base, radius }))
        }
        "NiPSysCylinderEmitter" => {
            let base = read_psys_volume_emitter(reader, legacy)?;
            let radius = reader.f32()?;
            let height = reader.f32()?;
            Ok(Block::PSysCylinderEmitter(PSysCylinderEmitter {
                base,
                radius,
                height,
            }))
        }
        "NiPSysGravityModifier" => {
            let modifier = read_psys_gravity_modifier(reader)?;
            Ok(Block::PSysGravityModifier(modifier))
        }
        "NiPSysRotationModifier" => Ok(Block::PSysRotationModifier(
            read_psys_rotation_modifier(reader, legacy && !legacy_101)?,
        )),
        "NiPSysColliderManager" => Ok(Block::PSysColliderManager(
            read_psys_collider_manager(reader)?,
        )),
        "NiPSysMeshEmitter" => Ok(Block::PSysMeshEmitter(read_psys_mesh_emitter(reader, legacy)?)),
        "NiPSysMeshUpdateModifier" => Ok(Block::PSysMeshUpdateModifier(
            read_psys_mesh_update_modifier(reader)?,
        )),
        "NiPSysDragModifier" => Ok(Block::PSysDragModifier(read_psys_drag_modifier(reader)?)),
        "NiPSysPlanarCollider" => Ok(Block::PSysPlanarCollider(
            read_psys_planar_collider(reader)?,
        )),
        "NiPSysSphericalCollider" => {
            let mut base = read_psys_collider(reader)?;
            base.radius = reader.f32()?;
            Ok(Block::PSysSphericalCollider(base))
        }
        "NiColorData" => Ok(Block::ColorData(read_color_data(reader)?)),
        other => Err(NifError::UnsupportedBlock {
            index,
            type_name: other.to_string(),
            offset: reader.pos(),
        }),
    }
}

fn read_object_net(reader: &mut Reader<'_>) -> Result<ObjectNet, NifError> {
    let name = reader.string()?;
    let count = checked_count(reader)?;
    let mut extra_data = Vec::with_capacity(count);
    for _ in 0..count {
        extra_data.push(reader.i32()?);
    }
    let controller = reader.i32()?;
    if reader.legacy_101 && controller == 0 {
        // A zero controller ref in 10.1 is followed by one more u32 before
        // the owning block's fields. Measured from the 10.1 corpus; a
        // missing (-1) or explicit controller has no such field.
        reader.u32()?;
    }
    Ok(ObjectNet {
        name,
        extra_data,
        controller,
    })
}

fn read_av_object(reader: &mut Reader<'_>) -> Result<AvObject, NifError> {
    let base = read_object_net(reader)?;
    let flags = reader.u16()?;
    let translation = vec3(reader)?;
    let rotation = mat33(reader)?;
    let scale = reader.f32()?;
    let count = checked_count(reader)?;
    let mut properties = Vec::with_capacity(count);
    for _ in 0..count {
        properties.push(reader.i32()?);
    }
    let collision = reader.i32()?;
    Ok(AvObject {
        base,
        flags,
        translation,
        rotation,
        scale,
        properties,
        collision,
    })
}

fn read_node(reader: &mut Reader<'_>, _legacy_101: bool) -> Result<Node, NifError> {
    let av = read_av_object(reader)?;
    let count = checked_count(reader)?;
    let mut children = Vec::with_capacity(count);
    for _ in 0..count {
        children.push(reader.i32()?);
    }
    let count = checked_count(reader)?;
    let mut effects = Vec::with_capacity(count);
    for _ in 0..count {
        effects.push(reader.i32()?);
    }
    Ok(Node {
        av,
        children,
        effects,
    })
}

fn read_trigeom(reader: &mut Reader<'_>, legacy_101: bool) -> Result<TriGeom, NifError> {
    let av = read_av_object(reader)?;
    let data = reader.i32()?;
    let skin = reader.i32()?;
    let has_shader = reader.u8()? != 0;
    let shader = if has_shader {
        Some((reader.string()?, reader.i32()?))
    } else {
        None
    };
    let _ = legacy_101;
    Ok(TriGeom {
        av,
        data,
        skin,
        shader,
    })
}

fn read_material(reader: &mut Reader<'_>, _legacy_101: bool) -> Result<Material, NifError> {
    let base = read_object_net(reader)?;
    let ambient = color3(reader)?;
    let diffuse = color3(reader)?;
    let specular = color3(reader)?;
    let emissive = color3(reader)?;
    let glossiness = reader.f32()?;
    let alpha = reader.f32()?;
    Ok(Material {
        base,
        ambient,
        diffuse,
        specular,
        emissive,
        glossiness,
        alpha,
    })
}

fn read_zbuffer(reader: &mut Reader<'_>, _legacy_101: bool) -> Result<ZBuffer, NifError> {
    let base = read_object_net(reader)?;
    let flags = reader.u16()?;
    let function = reader.u32()?;
    Ok(ZBuffer {
        base,
        flags,
        function,
    })
}

fn read_vertex_color(
    reader: &mut Reader<'_>,
    _legacy_101: bool,
) -> Result<VertexColor, NifError> {
    let base = read_object_net(reader)?;
    let flags = reader.u16()?;
    let vertex_mode = reader.u32()?;
    let lighting_mode = reader.u32()?;
    Ok(VertexColor {
        base,
        flags,
        vertex_mode,
        lighting_mode,
    })
}

fn read_texturing(
    reader: &mut Reader<'_>,
    legacy: bool,
    legacy_101: bool,
) -> Result<Texturing, NifError> {
    let base = read_object_net(reader)?;
    let apply_mode = reader.u32()?;
    let texture_count = reader.u32()?;

    let read_slot = |reader: &mut Reader<'_>| -> Result<Option<TexDesc>, NifError> {
        if reader.u8()? != 0 {
            Ok(Some(read_texdesc(reader, legacy)?))
        } else {
            Ok(None)
        }
    };

    let base_texture = read_slot(reader)?;
    let dark_texture = read_slot(reader)?;
    let detail_texture = read_slot(reader)?;
    let gloss_texture = read_slot(reader)?;
    let glow_texture = read_slot(reader)?;

    let mut bump_texture = None;
    let mut bump_luma_scale = 0.0;
    let mut bump_luma_offset = 0.0;
    let mut bump_matrix = [0.0f32; 4];
    if texture_count > 5 {
        bump_texture = read_slot(reader)?;
        if bump_texture.is_some() {
            bump_luma_scale = reader.f32()?;
            bump_luma_offset = reader.f32()?;
            for value in &mut bump_matrix {
                *value = reader.f32()?;
            }
        }
    }

    let mut decal_textures = Vec::new();
    for slot in 0..4u32 {
        if texture_count > 6 + slot {
            decal_textures.push(read_slot(reader)?);
        }
    }

    let count = checked_count(reader)?;
    let mut shader_textures = Vec::with_capacity(count);
    for _ in 0..count {
        let has_map = reader.u8()? != 0;
        let (texture, map_id) = if has_map {
            (Some(read_texdesc(reader, legacy)?), reader.u32()?)
        } else {
            (None, 0)
        };
        shader_textures.push(ShaderTexDesc { texture, map_id });
    }

    let _ = legacy_101;

    Ok(Texturing {
        base,
        apply_mode,
        texture_count,
        base_texture,
        dark_texture,
        detail_texture,
        gloss_texture,
        glow_texture,
        bump_texture,
        bump_luma_scale,
        bump_luma_offset,
        bump_matrix,
        decal_textures,
        shader_textures,
    })
}

fn read_texdesc(reader: &mut Reader<'_>, legacy: bool) -> Result<TexDesc, NifError> {
    let source = reader.i32()?;
    let clamp_mode = reader.u32()?;
    let filter_mode = reader.u32()?;
    let uv_set = reader.u32()?;
    if legacy {
        // PS2 L and PS2 K exist up to 10.4.0.1.
        let _ps2_l = reader.u16()?;
        let _ps2_k = reader.u16()?;
    }
    let has_transform = reader.u8()? != 0;

    let mut desc = TexDesc {
        source,
        clamp_mode,
        filter_mode,
        uv_set,
        has_transform,
        ..Default::default()
    };

    if has_transform {
        desc.translation = (reader.f32()?, reader.f32()?);
        desc.scale = (reader.f32()?, reader.f32()?);
        desc.rotation = reader.f32()?;
        desc.transform_method = reader.u32()?;
        desc.center = (reader.f32()?, reader.f32()?);
    }

    Ok(desc)
}

fn read_source_texture(
    reader: &mut Reader<'_>,
    legacy_101: bool,
) -> Result<SourceTexture, NifError> {
    let base = read_object_net(reader)?;
    let use_external = reader.u8()?;
    let file_name = reader.string()?;
    let pixel_data = reader.i32()?;
    let pixel_layout = reader.u32()?;
    let use_mipmaps = reader.u32()?;
    let alpha_format = reader.u32()?;
    let is_static = reader.u8()?;
    let direct_render = if legacy_101 {
        false
    } else {
        reader.u8()? != 0
    };
    Ok(SourceTexture {
        base,
        use_external,
        file_name,
        pixel_data,
        pixel_layout,
        use_mipmaps,
        alpha_format,
        is_static,
        direct_render,
    })
}

fn read_alpha(reader: &mut Reader<'_>, _legacy_101: bool) -> Result<Alpha, NifError> {
    let base = read_object_net(reader)?;
    let flags = reader.u16()?;
    let threshold = reader.u8()?;
    Ok(Alpha {
        base,
        flags,
        threshold,
    })
}

fn read_string_extra(
    reader: &mut Reader<'_>,
    legacy_101: bool,
) -> Result<StringExtra, NifError> {
    let name = reader.string()?;
    let value = reader.string()?;
    let _ = legacy_101;
    Ok(StringExtra { name, value })
}

fn read_shader_extra(reader: &mut Reader<'_>) -> Result<ShaderExtra, NifError> {
    let library = reader.string()?;
    let shader = reader.string()?;
    let constants = ShaderConstants {
        byte0: reader.u8()?,
        word1: reader.u32()?,
        word2: reader.u32()?,
        word3: reader.u32()?,
        byte4: reader.u8()?,
        float5: reader.f32()?,
        float6: reader.f32()?,
        word7: reader.u32()?,
        float8: reader.f32()?,
        byte9: reader.u8()?,
        byte10: reader.u8()?,
        float11: reader.f32()?,
        float12: reader.f32()?,
    };
    Ok(ShaderExtra {
        library,
        shader,
        constants,
    })
}

fn read_text_key_extra(reader: &mut Reader<'_>) -> Result<TextKeyExtra, NifError> {
    let name = reader.string()?;
    let count = checked_count(reader)?;
    let mut keys = Vec::with_capacity(count);
    for _ in 0..count {
        keys.push(TextKey {
            time: reader.f32()?,
            value: reader.string()?,
        });
    }
    Ok(TextKeyExtra { name, keys })
}

fn read_integer_extra(reader: &mut Reader<'_>) -> Result<IntegerExtra, NifError> {
    Ok(IntegerExtra {
        name: reader.string()?,
        value: reader.u32()?,
    })
}

fn read_boolean_extra(reader: &mut Reader<'_>) -> Result<BooleanExtra, NifError> {
    Ok(BooleanExtra {
        name: reader.string()?,
        value: reader.u8()?,
    })
}

fn read_stencil(reader: &mut Reader<'_>, _legacy_101: bool) -> Result<Stencil, NifError> {
    Ok(Stencil {
        base: read_object_net(reader)?,
        enabled: reader.u8()?,
        function: reader.u32()?,
        reference: reader.u32()?,
        mask: reader.u32()?,
        fail_action: reader.u32()?,
        z_fail_action: reader.u32()?,
        pass_action: reader.u32()?,
        draw_mode: reader.u32()?,
    })
}

fn read_collision(reader: &mut Reader<'_>, _legacy_101: bool) -> Result<CollisionData, NifError> {
    let target = reader.i32()?;
    let propagation = reader.u32()?;
    let collision_mode = reader.u32()?;
    let use_abv = reader.u8()?;
    let bounding_volume = if use_abv == 1 {
        Some(read_bounding_volume(reader, 0)?)
    } else {
        None
    };
    Ok(CollisionData {
        target,
        propagation: PropagationMode::from_u32(propagation),
        collision_mode: CollisionMode::from_u32(collision_mode),
        bounding_volume,
    })
}

fn read_bounding_volume(
    reader: &mut Reader<'_>,
    depth: u32,
) -> Result<BoundingVolume, NifError> {
    if depth > 8 {
        return Err(NifError::TooManyItems(depth));
    }

    let kind = reader.u32()?;
    let mut volume = BoundingVolume {
        kind,
        ..Default::default()
    };

    match kind {
        0 => {
            volume.sphere = Some((vec3(reader)?, reader.f32()?));
        }
        1 => {
            let center = vec3(reader)?;
            let axis = [vec3(reader)?, vec3(reader)?, vec3(reader)?];
            let extent = vec3(reader)?;
            volume.box_bv = Some((center, axis, extent));
        }
        2 => {
            let center = vec3(reader)?;
            let origin = vec3(reader)?;
            let extent = reader.f32()?;
            let radius = reader.f32()?;
            volume.capsule = Some((center, origin, extent, radius));
        }
        4 => {
            let count = checked_count(reader)?;
            let mut list = Vec::with_capacity(count);
            for _ in 0..count {
                list.push(read_bounding_volume(reader, depth + 1)?);
            }
            volume.union_bv = list;
        }
        5 => {
            let normal = vec3(reader)?;
            let constant = reader.f32()?;
            let center = vec3(reader)?;
            volume.half_space = Some((normal, constant, center));
        }
        other => return Err(NifError::UnsupportedBoundingVolume(other)),
    }

    Ok(volume)
}

fn read_time_controller(reader: &mut Reader<'_>) -> Result<TimeController, NifError> {
    Ok(TimeController {
        next: reader.i32()?,
        flags: reader.u16()?,
        frequency: reader.f32()?,
        phase: reader.f32()?,
        start_time: reader.f32()?,
        stop_time: reader.f32()?,
        target: reader.i32()?,
    })
}

fn read_transform_controller(reader: &mut Reader<'_>) -> Result<TransformController, NifError> {
    Ok(TransformController {
        base: read_time_controller(reader)?,
        interpolator: reader.i32()?,
    })
}

fn read_keyframe_controller(reader: &mut Reader<'_>) -> Result<TransformController, NifError> {
    Ok(TransformController {
        base: read_time_controller(reader)?,
        // Legacy controller stores the NiKeyframeData ref directly.
        interpolator: reader.i32()?,
    })
}

fn read_alpha_controller(reader: &mut Reader<'_>) -> Result<AlphaController, NifError> {
    Ok(AlphaController {
        base: read_time_controller(reader)?,
        interpolator: reader.i32()?,
    })
}

fn read_vis_controller(reader: &mut Reader<'_>) -> Result<VisController, NifError> {
    Ok(VisController {
        base: read_time_controller(reader)?,
        interpolator: reader.i32()?,
    })
}

fn read_texture_transform_controller(
    reader: &mut Reader<'_>,
    legacy_101: bool,
) -> Result<TextureTransformController, NifError> {
    let base = read_time_controller(reader)?;
    if legacy_101 {
        // 10.1.0.0 orders the fields shader map, slot, operation, data. The
        // interpolator reference only exists from 10.1.0.104 onwards.
        let shader_map = reader.u8()? != 0;
        let texture_slot = reader.u32()?;
        let operation = reader.u32()?;
        let data = reader.i32()?;
        return Ok(TextureTransformController {
            base,
            interpolator: data,
            shader_map,
            texture_slot,
            operation,
        });
    }
    Ok(TextureTransformController {
        base,
        interpolator: reader.i32()?,
        shader_map: reader.u8()? != 0,
        texture_slot: reader.u32()?,
        operation: reader.u32()?,
    })
}

fn read_flip_controller(
    reader: &mut Reader<'_>,
    legacy_101: bool,
) -> Result<FlipController, NifError> {
    let base = read_time_controller(reader)?;
    // 10.1.0.0 stores the texture slot, flip start time and delta directly.
    // The interpolator reference replaced them in 10.1.0.104, which is what
    // Fiesta's 20.x files use.
    let (interpolator, texture_slot) = if legacy_101 {
        let texture_slot = reader.u32()?;
        let _start_time = reader.f32()?;
        let _delta = reader.f32()?;
        (-1, texture_slot)
    } else {
        (reader.i32()?, reader.u32()?)
    };
    let count = checked_count(reader)?;
    let mut sources = Vec::with_capacity(count);
    for _ in 0..count {
        sources.push(reader.i32()?);
    }
    Ok(FlipController {
        base,
        interpolator,
        texture_slot,
        sources,
    })
}

fn read_billboard_node(
    reader: &mut Reader<'_>,
    legacy_101: bool,
) -> Result<BillboardNode, NifError> {
    Ok(BillboardNode {
        node: read_node(reader, legacy_101)?,
        mode: reader.u16()?,
    })
}

fn read_lod_node(reader: &mut Reader<'_>, legacy_101: bool) -> Result<LodNode, NifError> {
    let node = read_node(reader, legacy_101)?;
    let switch_flags = reader.u16()?;
    let index = reader.u32()?;
    let lod_data = reader.i32()?;
    Ok(LodNode {
        node,
        switch_flags,
        index,
        lod_data,
    })
}

fn read_sort_adjust_node(
    reader: &mut Reader<'_>,
    legacy_101: bool,
) -> Result<SortAdjustNode, NifError> {
    Ok(SortAdjustNode {
        node: read_node(reader, legacy_101)?,
        sorting_mode: reader.u32()?,
    })
}

fn read_room_group(reader: &mut Reader<'_>, legacy_101: bool) -> Result<RoomGroup, NifError> {
    let node = read_node(reader, legacy_101)?;
    let shell = reader.i32()?;
    let count = checked_count(reader)?;
    let mut rooms = Vec::with_capacity(count);
    for _ in 0..count {
        rooms.push(reader.i32()?);
    }
    Ok(RoomGroup {
        node,
        shell,
        rooms,
    })
}

fn read_specular(reader: &mut Reader<'_>) -> Result<Specular, NifError> {
    Ok(Specular {
        base: read_object_net(reader)?,
        flags: reader.u16()?,
    })
}

fn read_dither(reader: &mut Reader<'_>) -> Result<Dither, NifError> {
    Ok(Dither {
        base: read_object_net(reader)?,
        flags: reader.u16()?,
    })
}

fn read_fog(reader: &mut Reader<'_>) -> Result<Fog, NifError> {
    Ok(Fog {
        base: read_object_net(reader)?,
        flags: reader.u16()?,
        depth: reader.f32()?,
        color: color3(reader)?,
    })
}

fn read_pixel_data(
    reader: &mut Reader<'_>,
    legacy: bool,
    legacy_101: bool,
) -> Result<PixelData, NifError> {
    let format = read_pixel_format_info(reader, legacy, legacy_101)?;
    let palette = reader.i32()?;
    let num_mipmaps = reader.u32()?;
    if num_mipmaps > 64 {
        return Err(NifError::TooManyItems(num_mipmaps));
    }
    let bytes_per_pixel = reader.u32()?;
    let mut mipmaps = Vec::with_capacity(num_mipmaps as usize);
    for _ in 0..num_mipmaps {
        mipmaps.push(MipMap {
            width: reader.u32()?,
            height: reader.u32()?,
            offset: reader.u32()?,
        });
    }
    let num_pixels = reader.u32()?;
    let num_faces = if legacy { 1 } else { reader.u32()? };
    let len = (num_pixels as u64).saturating_mul(num_faces as u64);
    if len > 256 * 1024 * 1024 {
        return Err(NifError::TooManyItems(num_pixels));
    }
    let data = reader.take(len as usize)?.to_vec();
    Ok(PixelData {
        format,
        palette,
        num_mipmaps,
        bytes_per_pixel,
        mipmaps,
        num_pixels,
        num_faces,
        data,
    })
}

fn read_pixel_format_info(
    reader: &mut Reader<'_>,
    legacy: bool,
    legacy_101: bool,
) -> Result<PixelFormatInfo, NifError> {
    if legacy {
        // NetImmerse 10.x stores explicit channel masks and an 8-byte
        // "fast compare" blob instead of the 20.x renderer fields.
        let pixel_format = reader.u32()?;
        if legacy_101 {
            reader.u32()?;
        }
        let red_mask = reader.u32()?;
        let green_mask = reader.u32()?;
        let blue_mask = reader.u32()?;
        let alpha_mask = reader.u32()?;
        let bits_per_pixel = reader.u32()?;
        for _ in 0..8 {
            let _fast_compare = reader.u8()?;
        }
        let tiling = reader.u32()?;
        return Ok(PixelFormatInfo {
            pixel_format,
            bits_per_pixel: bits_per_pixel.min(255) as u8,
            renderer_hint: 0,
            extra_data: 0,
            flags: 0,
            tiling,
            red_mask,
            green_mask,
            blue_mask,
            alpha_mask,
            channels: [PixelChannel::default(); 4],
        });
    }

    let pixel_format = reader.u32()?;
    let bits_per_pixel = reader.u8()?;
    let renderer_hint = reader.u32()?;
    let extra_data = reader.u32()?;
    let flags = reader.u8()?;
    let tiling = reader.u32()?;

    let mut channels = [PixelChannel::default(); 4];
    for channel in &mut channels {
        channel.kind = reader.u32()?;
        channel.convention = reader.u32()?;
        channel.bits = reader.u8()?;
        channel.signed = reader.u8()? != 0;
    }

    let mut red_mask = 0u32;
    let mut green_mask = 0u32;
    let mut blue_mask = 0u32;
    let mut alpha_mask = 0u32;
    let mut shift = 0u32;
    for channel in &channels {
        if channel.bits == 0 {
            continue;
        }
        let bits = channel.bits as u32;
        let mask = if bits >= 32 {
            u32::MAX
        } else {
            ((1u32 << bits) - 1) << shift
        };
        match channel.kind {
            0 => red_mask = mask,
            1 => green_mask = mask,
            2 => blue_mask = mask,
            3 => alpha_mask = mask,
            _ => {}
        }
        shift = shift.saturating_add(bits);
    }

    Ok(PixelFormatInfo {
        pixel_format,
        bits_per_pixel,
        renderer_hint,
        extra_data,
        flags,
        tiling,
        red_mask,
        green_mask,
        blue_mask,
        alpha_mask,
        channels,
    })
}

fn read_range_lod_data(reader: &mut Reader<'_>) -> Result<RangeLodData, NifError> {
    let center = vec3(reader)?;
    let count = checked_count(reader)?;
    let mut levels = Vec::with_capacity(count);
    for _ in 0..count {
        levels.push((reader.f32()?, reader.f32()?));
    }
    Ok(RangeLodData { center, levels })
}

fn read_transform_interpolator(
    reader: &mut Reader<'_>,
) -> Result<TransformInterpolator, NifError> {
    let translation = vec3(reader)?;
    let rotation = [
        reader.f32()?,
        reader.f32()?,
        reader.f32()?,
        reader.f32()?,
    ];
    let scale = reader.f32()?;
    let data = reader.i32()?;
    Ok(TransformInterpolator {
        translation,
        rotation,
        scale,
        data,
    })
}

fn read_float_interpolator(reader: &mut Reader<'_>) -> Result<FloatInterpolator, NifError> {
    Ok(FloatInterpolator {
        value: reader.f32()?,
        data: reader.i32()?,
    })
}

fn read_bool_interpolator(reader: &mut Reader<'_>) -> Result<BoolInterpolator, NifError> {
    Ok(BoolInterpolator {
        value: reader.u8()?,
        data: reader.i32()?,
        timeline: false,
    })
}

fn read_blend_base(reader: &mut Reader<'_>) -> Result<BlendInterpolator, NifError> {
    let flags = reader.u8()?;
    let array_size = reader.u8()?;
    let weight_threshold = reader.f32()?;
    let mut base = BlendInterpolator {
        flags,
        array_size,
        weight_threshold,
        ..Default::default()
    };
    if flags & 0x01 == 0 {
        // Non-manager-controlled interpolators serialize the full state and
        // their child interpolator links.
        let _interp_count = reader.u8()?;
        let _single_idx = reader.u8()?;
        let _high_priority = reader.u8()? as i8;
        let _next_high_priority = reader.u8()? as i8;
        let _single_time = reader.f32()?;
        let _high_sum = reader.f32()?;
        let _next_high_sum = reader.f32()?;
        let _high_ease_spinner = reader.f32()?;
        for _ in 0..array_size {
            base.items.push(BlendItem {
                interpolator: reader.i32()?,
                weight: reader.f32()?,
                normalized_weight: reader.f32()?,
                priority: reader.u8()? as i8,
                ease_spinner: reader.f32()?,
            });
        }
        base.single_interpolator = reader.i32()?;
    }
    Ok(base)
}

fn read_blend_float_interpolator(
    reader: &mut Reader<'_>,
) -> Result<BlendFloatInterpolator, NifError> {
    Ok(BlendFloatInterpolator {
        base: read_blend_base(reader)?,
        value: reader.f32()?,
    })
}

fn read_blend_bool_interpolator(
    reader: &mut Reader<'_>,
) -> Result<BlendBoolInterpolator, NifError> {
    Ok(BlendBoolInterpolator {
        base: read_blend_base(reader)?,
        value: reader.u8()?,
    })
}

fn read_blend_accum_transform_interpolator(
    reader: &mut Reader<'_>,
) -> Result<BlendAccumTransformInterpolator, NifError> {
    let base = read_blend_base(reader)?;
    let mut payload = Vec::with_capacity(58);
    for _ in 0..58 {
        payload.push(reader.f32()?);
    }
    Ok(BlendAccumTransformInterpolator { base, payload })
}

fn read_path_interpolator(reader: &mut Reader<'_>) -> Result<PathInterpolator, NifError> {
    Ok(PathInterpolator {
        flags: reader.u16()?,
        bank_dir: reader.i32()?,
        max_bank_angle: reader.f32()?,
        smoothing: reader.f32()?,
        follow_axis: i16::from_le_bytes([reader.u8()?, reader.u8()?]),
        path_data: reader.i32()?,
        percent_data: reader.i32()?,
    })
}

fn read_multi_target_controller(
    reader: &mut Reader<'_>,
) -> Result<MultiTargetTransformController, NifError> {
    let base = read_time_controller(reader)?;
    let count = reader.u16()? as usize;
    let mut extra_targets = Vec::with_capacity(count);
    for _ in 0..count {
        extra_targets.push(reader.i32()?);
    }
    Ok(MultiTargetTransformController {
        base,
        extra_targets,
    })
}

fn read_skin_instance(reader: &mut Reader<'_>) -> Result<SkinInstance, NifError> {
    let data = reader.i32()?;
    let partition = reader.i32()?;
    let skeleton_root = reader.i32()?;
    let count = checked_count(reader)?;
    let mut bones = Vec::with_capacity(count);
    for _ in 0..count {
        bones.push(reader.i32()?);
    }
    Ok(SkinInstance {
        data,
        partition,
        skeleton_root,
        bones,
    })
}

fn read_skin_data(reader: &mut Reader<'_>) -> Result<SkinData, NifError> {
    let rotation = mat33(reader)?;
    let translation = vec3(reader)?;
    let scale = reader.f32()?;
    let count = checked_count(reader)?;
    let has_weights = reader.u8()? != 0;

    let mut bones = Vec::with_capacity(count);
    for _ in 0..count {
        let rotation = mat33(reader)?;
        let translation = vec3(reader)?;
        let scale = reader.f32()?;
        let bound_center = vec3(reader)?;
        let bound_radius = reader.f32()?;
        let num_vertices = reader.u16()? as usize;
        let mut weights = Vec::with_capacity(if has_weights { num_vertices } else { 0 });
        if has_weights {
            for _ in 0..num_vertices {
                weights.push((reader.u16()?, reader.f32()?));
            }
        }
        bones.push(BoneData {
            rotation,
            translation,
            scale,
            bound_center,
            bound_radius,
            weights,
        });
    }

    Ok(SkinData {
        rotation,
        translation,
        scale,
        bones,
    })
}

fn read_material_color_controller(
    reader: &mut Reader<'_>,
    legacy_101: bool,
) -> Result<MaterialColorController, NifError> {
    let base = read_time_controller(reader)?;
    let interpolator = reader.i32()?;
    let target_color = reader.u16()?;
    let _ = legacy_101;
    Ok(MaterialColorController {
        base,
        interpolator,
        target_color,
    })
}

fn read_dynamic_effect(reader: &mut Reader<'_>) -> Result<DynamicEffect, NifError> {
    let av = read_av_object(reader)?;
    let switch_state = reader.u8()?;
    let count = checked_count(reader)?;
    let mut affected_nodes = Vec::with_capacity(count);
    for _ in 0..count {
        affected_nodes.push(reader.i32()?);
    }
    Ok(DynamicEffect {
        av,
        switch_state,
        affected_nodes,
    })
}

fn read_texture_effect(
    reader: &mut Reader<'_>,
    legacy_102: bool,
) -> Result<TextureEffect, NifError> {
    let effect = read_dynamic_effect(reader)?;
    let projection = mat33(reader)?;
    let projection_translation = vec3(reader)?;
    let filtering = reader.u32()?;
    let clamping = reader.u32()?;
    let texture_type = reader.u32()?;
    let coord_gen = reader.u32()?;
    let source_texture = reader.i32()?;
    let enable_plane = reader.u8()?;
    let plane_normal = vec3(reader)?;
    let plane_constant = reader.f32()?;
    if legacy_102 {
        // Both 10.2 files that carry this block end it with four more bytes
        // before the following NiSourceTexture. Consumed, not interpreted.
        reader.u32()?;
    }
    Ok(TextureEffect {
        effect,
        projection,
        projection_translation,
        filtering,
        clamping,
        texture_type,
        coord_gen,
        source_texture,
        enable_plane,
        plane_normal,
        plane_constant,
    })
}

fn read_light(reader: &mut Reader<'_>) -> Result<Light, NifError> {
    Ok(Light {
        effect: read_dynamic_effect(reader)?,
        dimmer: reader.f32()?,
        ambient: color3(reader)?,
        diffuse: color3(reader)?,
        specular: color3(reader)?,
    })
}

fn read_room(reader: &mut Reader<'_>, legacy_101: bool) -> Result<Room, NifError> {
    let node = read_node(reader, legacy_101)?;

    let count = checked_count(reader)?;
    let mut walls = Vec::with_capacity(count);
    for _ in 0..count {
        walls.push((vec3(reader)?, reader.f32()?));
    }

    let count = checked_count(reader)?;
    let mut in_portals = Vec::with_capacity(count);
    for _ in 0..count {
        in_portals.push(reader.i32()?);
    }

    let count = checked_count(reader)?;
    let mut out_portals = Vec::with_capacity(count);
    for _ in 0..count {
        out_portals.push(reader.i32()?);
    }

    let count = checked_count(reader)?;
    let mut fixtures = Vec::with_capacity(count);
    for _ in 0..count {
        fixtures.push(reader.i32()?);
    }

    Ok(Room {
        node,
        walls,
        in_portals,
        out_portals,
        fixtures,
    })
}

fn read_shade(reader: &mut Reader<'_>) -> Result<Shade, NifError> {
    Ok(Shade {
        base: read_object_net(reader)?,
        flags: reader.u16()?,
    })
}

fn read_integers_extra(reader: &mut Reader<'_>) -> Result<IntegersExtra, NifError> {
    let name = reader.string()?;
    let count = checked_count(reader)?;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        values.push(reader.u32()?);
    }
    Ok(IntegersExtra { name, values })
}

fn read_float_extra(reader: &mut Reader<'_>) -> Result<FloatExtra, NifError> {
    Ok(FloatExtra {
        name: reader.string()?,
        value: reader.f32()?,
    })
}

fn read_palette(reader: &mut Reader<'_>) -> Result<Palette, NifError> {
    let has_alpha = reader.u8()?;
    let num_entries = reader.u32()?;
    let count = if num_entries == 16 { 16 } else { 256 };
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        entries.push([reader.u8()?, reader.u8()?, reader.u8()?, reader.u8()?]);
    }
    Ok(Palette { has_alpha, entries })
}

fn read_tbc(reader: &mut Reader<'_>) -> Result<(f32, f32, f32), NifError> {
    Ok((reader.f32()?, reader.f32()?, reader.f32()?))
}

fn read_key_count(reader: &mut Reader<'_>) -> Result<(usize, u32), NifError> {
    let count = checked_count(reader)?;
    let interpolation = if count != 0 { reader.u32()? } else { 0 };
    Ok((count, interpolation))
}

fn read_float_keys_typed(
    reader: &mut Reader<'_>,
) -> Result<(u32, Vec<FloatKey>), NifError> {
    let (count, interpolation) = read_key_count(reader)?;
    let mut keys = Vec::with_capacity(count);
    for _ in 0..count {
        let time = reader.f32()?;
        let value = reader.f32()?;
        let (forward, backward) = if interpolation == 2 {
            (Some(reader.f32()?), Some(reader.f32()?))
        } else {
            (None, None)
        };
        let tbc = if interpolation == 3 {
            Some(read_tbc(reader)?)
        } else {
            None
        };
        keys.push(FloatKey {
            time,
            value,
            forward,
            backward,
            tbc,
        });
    }
    Ok((interpolation, keys))
}

fn read_vec3_keys_typed(
    reader: &mut Reader<'_>,
) -> Result<(u32, Vec<Vec3Key>), NifError> {
    let (count, interpolation) = read_key_count(reader)?;
    let mut keys = Vec::with_capacity(count);
    for _ in 0..count {
        let time = reader.f32()?;
        let value = vec3(reader)?;
        let (forward, backward) = if interpolation == 2 {
            (Some(vec3(reader)?), Some(vec3(reader)?))
        } else {
            (None, None)
        };
        let tbc = if interpolation == 3 {
            Some(read_tbc(reader)?)
        } else {
            None
        };
        keys.push(Vec3Key {
            time,
            value,
            forward,
            backward,
            tbc,
        });
    }
    Ok((interpolation, keys))
}

fn read_bool_keys(reader: &mut Reader<'_>) -> Result<Vec<BoolKey>, NifError> {
    let (count, interpolation) = read_key_count(reader)?;
    let mut keys = Vec::with_capacity(count);
    for _ in 0..count {
        let time = reader.f32()?;
        let value = reader.u8()?;
        let (forward, backward) = if interpolation == 2 {
            (Some(reader.u8()?), Some(reader.u8()?))
        } else {
            (None, None)
        };
        let tbc = if interpolation == 3 {
            Some(read_tbc(reader)?)
        } else {
            None
        };
        keys.push(BoolKey {
            time,
            value,
            forward,
            backward,
            tbc,
        });
    }
    Ok(keys)
}

fn read_keyframe_data(
    reader: &mut Reader<'_>,
    legacy_101: bool,
) -> Result<KeyframeData, NifError> {
    let num_rotation_keys = checked_count(reader)?;
    let mut rotation_type = 0;
    let mut xyz_rotation_types = [0u32; 3];
    let mut quaternion_keys = Vec::new();
    let mut xyz_rotations = Vec::new();

    if num_rotation_keys != 0 {
        rotation_type = reader.u32()?;
        if rotation_type != 4 {
            quaternion_keys.reserve(num_rotation_keys);
            for _ in 0..num_rotation_keys {
                let time = reader.f32()?;
                let value = [
                    reader.f32()?,
                    reader.f32()?,
                    reader.f32()?,
                    reader.f32()?,
                ];
                let tbc = if rotation_type == 3 {
                    Some(read_tbc(reader)?)
                } else {
                    None
                };
                quaternion_keys.push(QuatKey { time, value, tbc });
            }
        } else {
            if legacy_101 {
                // 10.1 NiKeyframeData stores an extra rotation order float.
                let _order = reader.f32()?;
            }
            for slot in &mut xyz_rotation_types {
                let (kind, keys) = read_float_keys_typed(reader)?;
                *slot = kind;
                xyz_rotations.push(keys);
            }
        }
    }

    let (translation_type, translations) = read_vec3_keys_typed(reader)?;
    let (scale_type, scales) = read_float_keys_typed(reader)?;

    Ok(KeyframeData {
        rotation_type,
        xyz_rotation_types,
        quaternion_keys,
        xyz_rotations,
        translation_type,
        translations,
        scale_type,
        scales,
    })
}

fn read_float_data(reader: &mut Reader<'_>) -> Result<FloatData, NifError> {
    let (interpolation, keys) = read_float_keys_typed(reader)?;
    Ok(FloatData {
        interpolation,
        keys,
    })
}

fn read_pos_data(reader: &mut Reader<'_>) -> Result<PosData, NifError> {
    let (interpolation, keys) = read_vec3_keys_typed(reader)?;
    Ok(PosData {
        interpolation,
        keys,
    })
}

fn read_bool_data(reader: &mut Reader<'_>) -> Result<BoolData, NifError> {
    Ok(BoolData {
        keys: read_bool_keys(reader)?,
    })
}

fn read_point3_interpolator(reader: &mut Reader<'_>) -> Result<Point3Interpolator, NifError> {
    Ok(Point3Interpolator {
        value: vec3(reader)?,
        data: reader.i32()?,
    })
}

fn read_look_at_interpolator(
    reader: &mut Reader<'_>,
) -> Result<LookAtInterpolator, NifError> {
    Ok(LookAtInterpolator {
        flags: reader.u16()?,
        look_at: reader.i32()?,
        look_at_name: reader.string()?,
        translation: vec3(reader)?,
        rotation: [
            reader.f32()?,
            reader.f32()?,
            reader.f32()?,
            reader.f32()?,
        ],
        scale: reader.f32()?,
        translation_interpolator: reader.i32()?,
        roll_interpolator: reader.i32()?,
        scale_interpolator: reader.i32()?,
    })
}

fn read_skin_partition(reader: &mut Reader<'_>) -> Result<SkinPartitionBlock, NifError> {
    let count = checked_count(reader)?;
    let mut partitions = Vec::with_capacity(count);
    for _ in 0..count {
        partitions.push(read_single_skin_partition(reader)?);
    }
    Ok(SkinPartitionBlock { partitions })
}

fn read_single_skin_partition(reader: &mut Reader<'_>) -> Result<SkinPartition, NifError> {
    let num_vertices = reader.u16()?;
    let num_triangles = reader.u16()?;
    let num_bones = reader.u16()?;
    let num_strips = reader.u16()?;
    let num_weights = reader.u16()?;

    if num_vertices as usize * num_weights as usize > MAX_ITEMS {
        return Err(NifError::TooManyItems(
            num_vertices as u32 * num_weights as u32,
        ));
    }

    let mut bones = Vec::with_capacity(num_bones as usize);
    for _ in 0..num_bones {
        bones.push(reader.u16()?);
    }

    let has_vertex_map = reader.u8()? != 0;
    let mut vertex_map = Vec::new();
    if has_vertex_map {
        vertex_map.reserve(num_vertices as usize);
        for _ in 0..num_vertices {
            vertex_map.push(reader.u16()?);
        }
    }

    let has_vertex_weights = reader.u8()? != 0;
    let mut vertex_weights = Vec::new();
    if has_vertex_weights {
        vertex_weights.reserve(num_vertices as usize);
        for _ in 0..num_vertices {
            let mut weights = Vec::with_capacity(num_weights as usize);
            for _ in 0..num_weights {
                weights.push(reader.f32()?);
            }
            vertex_weights.push(weights);
        }
    }

    let mut strip_lengths = Vec::with_capacity(num_strips as usize);
    let mut total_strip_points = 0usize;
    for _ in 0..num_strips {
        let len = reader.u16()?;
        total_strip_points += len as usize;
        strip_lengths.push(len);
    }
    if total_strip_points > MAX_ITEMS {
        return Err(NifError::TooManyItems(total_strip_points as u32));
    }

    // Fiesta stores Has Faces even though nif.xml marks it calculated.
    let has_faces = reader.u8()? != 0;
    let mut strips = Vec::new();
    let mut triangles = Vec::new();

    if has_faces {
        if num_strips != 0 {
            strips.reserve(total_strip_points);
            for _ in 0..total_strip_points {
                strips.push(reader.u16()?);
            }
        } else {
            triangles.reserve(num_triangles as usize);
            for _ in 0..num_triangles {
                triangles.push([reader.u16()?, reader.u16()?, reader.u16()?]);
            }
        }
    }

    let has_bone_indices = reader.u8()? != 0;
    let mut bone_indices = Vec::new();
    if has_bone_indices {
        bone_indices.reserve(num_vertices as usize);
        for _ in 0..num_vertices {
            let mut indices = Vec::with_capacity(num_weights as usize);
            for _ in 0..num_weights {
                indices.push(reader.u8()?);
            }
            bone_indices.push(indices);
        }
    }

    Ok(SkinPartition {
        num_vertices,
        num_triangles,
        num_bones,
        num_strips,
        num_weights_per_vertex: num_weights,
        bones,
        vertex_map,
        vertex_weights,
        strip_lengths,
        strips,
        triangles,
        bone_indices,
    })
}

fn read_bone_lod_controller(reader: &mut Reader<'_>) -> Result<BoneLodController, NifError> {
    let base = read_time_controller(reader)?;
    let lod = reader.u32()?;
    let num_lods = checked_count(reader)?;
    let num_node_groups = reader.u32()?;

    let mut node_groups = Vec::with_capacity(num_lods);
    for _ in 0..num_lods {
        let count = checked_count(reader)?;
        let mut nodes = Vec::with_capacity(count);
        for _ in 0..count {
            nodes.push(reader.i32()?);
        }
        node_groups.push(NodeSet { nodes });
    }

    let num_shape_groups = checked_count(reader)?;
    let mut shape_groups = Vec::with_capacity(num_shape_groups);
    for _ in 0..num_shape_groups {
        let count = checked_count(reader)?;
        let mut infos = Vec::with_capacity(count);
        for _ in 0..count {
            infos.push(SkinInfo {
                shape: reader.i32()?,
                skin_instance: reader.i32()?,
            });
        }
        shape_groups.push(SkinInfoSet { infos });
    }

    let count = checked_count(reader)?;
    let mut shape_group_refs = Vec::with_capacity(count);
    for _ in 0..count {
        shape_group_refs.push(reader.i32()?);
    }

    Ok(BoneLodController {
        base,
        lod,
        num_lods: num_lods as u32,
        num_node_groups,
        node_groups,
        shape_groups,
        shape_group_refs,
    })
}

fn read_camera(reader: &mut Reader<'_>) -> Result<Camera, NifError> {
    let av = read_av_object(reader)?;
    let flags = reader.u16()?;
    let mut frustum = [0.0f32; 6];
    for value in &mut frustum {
        *value = reader.f32()?;
    }
    let orthographic = reader.u8()? != 0;
    let mut viewport = [0.0f32; 4];
    for value in &mut viewport {
        *value = reader.f32()?;
    }
    let lod_adjust = reader.f32()?;
    let scene = reader.i32()?;
    let polygon_count = checked_count(reader)?;
    let mut screen_polygons = Vec::with_capacity(polygon_count);
    for _ in 0..polygon_count {
        screen_polygons.push(reader.i32()?);
    }
    let texture_count = checked_count(reader)?;
    let mut screen_textures = Vec::with_capacity(texture_count);
    for _ in 0..texture_count {
        screen_textures.push(reader.i32()?);
    }
    Ok(Camera {
        av,
        flags,
        frustum,
        orthographic,
        viewport,
        lod_adjust,
        scene,
        screen_polygons,
        screen_textures,
    })
}

fn read_point_light(reader: &mut Reader<'_>) -> Result<PointLight, NifError> {
    Ok(PointLight {
        light: read_light(reader)?,
        constant_attenuation: reader.f32()?,
        linear_attenuation: reader.f32()?,
        quadratic_attenuation: reader.f32()?,
    })
}

fn read_spot_light(reader: &mut Reader<'_>) -> Result<SpotLight, NifError> {
    // Fiesta's 20.0.0.4 spot lights carry cutoff angle and exponent. The
    // inner spot angle only appears in later Gamebryo versions; reading it
    // here shifted the next block by 4 bytes (D0078).
    Ok(SpotLight {
        point: read_point_light(reader)?,
        cutoff_angle: reader.f32()?,
        exponent: reader.f32()?,
        inner_spot_angle: 0.0,
    })
}

fn read_portal(reader: &mut Reader<'_>) -> Result<Portal, NifError> {
    let av = read_av_object(reader)?;
    let portal_flags = reader.u16()?;
    let plane_count = reader.u16()?;
    let num_vertices = reader.u16()? as usize;
    let mut vertices = Vec::with_capacity(num_vertices);
    for _ in 0..num_vertices {
        vertices.push(vec3(reader)?);
    }
    let adjoint = reader.i32()?;
    Ok(Portal {
        av,
        portal_flags,
        plane_count,
        vertices,
        adjoint,
    })
}

fn read_color_extra(reader: &mut Reader<'_>) -> Result<ColorExtra, NifError> {
    Ok(ColorExtra {
        name: reader.string()?,
        color: color4(reader)?,
    })
}

fn read_string_palette(reader: &mut Reader<'_>) -> Result<StringPalette, NifError> {
    Ok(StringPalette {
        palette: reader.string()?,
        length: reader.u32()?,
    })
}

fn read_controller_sequence(
    reader: &mut Reader<'_>,
    has_phase: bool,
) -> Result<ControllerSequence, NifError> {
    let name = reader.string()?;
    let count = checked_count(reader)?;
    let array_grow_by = reader.u32()?;

    let mut controlled_blocks = Vec::with_capacity(count);
    for _ in 0..count {
        controlled_blocks.push(ControlledBlock {
            interpolator: reader.i32()?,
            controller: reader.i32()?,
            string_palette: reader.i32()?,
            node_name_offset: reader.u32()?,
            property_type_offset: reader.u32()?,
            controller_type_offset: reader.u32()?,
            controller_id_offset: reader.u32()?,
            interpolator_id_offset: reader.u32()?,
        });
    }

    let weight = reader.f32()?;
    let text_keys = reader.i32()?;
    let cycle_type = reader.u32()?;
    let frequency = reader.f32()?;
    // nif.xml: Phase exists from 10.1.0.106 until 10.4.0.1. Our 10.2 KFs
    // carry it; skipping it shifted every later field by four bytes and made
    // the accumulation-root string length read 0xFFFFFFFF.
    if has_phase {
        reader.f32()?;
    }
    let start_time = reader.f32()?;
    let stop_time = reader.f32()?;
    let manager = reader.i32()?;
    let accum_root_name = reader.string()?;
    let string_palette = reader.i32()?;

    Ok(ControllerSequence {
        name,
        controlled_blocks,
        array_grow_by,
        weight,
        text_keys,
        cycle_type,
        frequency,
        start_time,
        stop_time,
        manager,
        accum_root_name,
        string_palette,
    })
}

fn read_bspline_comp_float_interpolator(
    reader: &mut Reader<'_>,
) -> Result<BSplineCompFloatInterpolator, NifError> {
    Ok(BSplineCompFloatInterpolator {
        start_time: reader.f32()?,
        stop_time: reader.f32()?,
        spline_data: reader.i32()?,
        basis_data: reader.i32()?,
        value: reader.f32()?,
        handle: reader.u32()?,
        float_offset: reader.f32()?,
        float_half_range: reader.f32()?,
    })
}

fn read_bspline_comp_point3_interpolator(
    reader: &mut Reader<'_>,
) -> Result<BSplineCompPoint3Interpolator, NifError> {
    Ok(BSplineCompPoint3Interpolator {
        start_time: reader.f32()?,
        stop_time: reader.f32()?,
        spline_data: reader.i32()?,
        basis_data: reader.i32()?,
        value: vec3(reader)?,
        handle: reader.u32()?,
        position_offset: reader.f32()?,
        position_half_range: reader.f32()?,
    })
}

fn read_controller_manager(reader: &mut Reader<'_>) -> Result<ControllerManager, NifError> {
    let base = read_time_controller(reader)?;
    let cumulative = reader.u8()? != 0;
    let count = checked_count(reader)?;
    let sequences = (0..count).map(|_| reader.i32()).collect::<Result<Vec<_>, _>>()?;
    Ok(ControllerManager {
        base,
        cumulative,
        sequences,
        object_palette: reader.i32()?,
    })
}

fn read_bspline_data(reader: &mut Reader<'_>) -> Result<BSplineData, NifError> {
    let count = checked_count(reader)?;
    let mut float_control_points = Vec::with_capacity(count);
    for _ in 0..count {
        float_control_points.push(reader.f32()?);
    }

    let count = checked_count(reader)?;
    let mut compact_control_points = Vec::with_capacity(count);
    for _ in 0..count {
        compact_control_points.push(i16::from_le_bytes([reader.u8()?, reader.u8()?]));
    }

    Ok(BSplineData {
        float_control_points,
        compact_control_points,
    })
}

fn read_bspline_basis_data(reader: &mut Reader<'_>) -> Result<BSplineBasisData, NifError> {
    Ok(BSplineBasisData {
        num_control_points: reader.u32()?,
    })
}

fn read_bspline_comp_transform_interpolator(
    reader: &mut Reader<'_>,
) -> Result<BSplineCompTransformInterpolator, NifError> {
    Ok(BSplineCompTransformInterpolator {
        start_time: reader.f32()?,
        stop_time: reader.f32()?,
        spline_data: reader.i32()?,
        basis_data: reader.i32()?,
        translation: vec3(reader)?,
        rotation: [
            reader.f32()?,
            reader.f32()?,
            reader.f32()?,
            reader.f32()?,
        ],
        scale: reader.f32()?,
        translation_handle: reader.u32()?,
        rotation_handle: reader.u32()?,
        scale_handle: reader.u32()?,
        translation_offset: reader.f32()?,
        translation_half_range: reader.f32()?,
        rotation_offset: reader.f32()?,
        rotation_half_range: reader.f32()?,
        scale_offset: reader.f32()?,
        scale_half_range: reader.f32()?,
    })
}

/// Picks the 10.1 geometry layout from the block bytes. The group-id variant
/// has `Group ID` at +0, `Num Vertices` at +4 and `Has Vertices` at +8; the
/// schema variant has `Num Vertices` at +0 and `Has Vertices` at +4. A valid
/// `Has Vertices` is 0 or 1 and a non-zero vertex count is required when the
/// array is present. This is a per-block serialization check, not a per-asset
/// branch.
fn geometry_101_group_variant(reader: &Reader<'_>) -> bool {
    let data = reader.data();
    let pos = reader.pos();
    let u16_at = |offset: usize| -> Option<u16> {
        data.get(offset..offset + 2)
            .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
    };
    let byte_at = |offset: usize| -> Option<u8> { data.get(offset).copied() };
    let group_num = u16_at(pos + 4).unwrap_or(0) as usize;
    let group_has = byte_at(pos + 8).unwrap_or(2);
    let no_group_num = u16_at(pos).unwrap_or(0) as usize;
    let no_group_has = byte_at(pos + 4).unwrap_or(2);
    let group_ok = group_has == 1 && group_num > 0;
    let no_group_ok = no_group_has == 1 && no_group_num > 0;
    match (group_ok, no_group_ok) {
        (true, false) => true,
        (false, true) => false,
        // Both readings look possible: use the larger vertex array. A group
        // block whose Group ID is small otherwise looks like a one-vertex
        // schema block.
        (true, true) => group_num >= no_group_num,
        (false, false) => true,
    }
}

fn read_geometry_data_common(
    reader: &mut Reader<'_>,
    legacy: bool,
    legacy_101: bool,
) -> Result<(GeometryData, usize), NifError> {
    // Fiesta's 10.1 files come in two geometry variants: builds with the
    // Group ID field and builds without it. Both report version 10.1.0.0, so
    // the file parser tries the no-group layout first and falls back to the
    // group layout when the body does not parse end to end.
    // Fiesta's 10.1 geometry blocks come in two variants: with the Group ID
    // field and without it. Both report version 10.1.0.0, so the layout is
    // selected per block from the serialized flags. A test can pin it.
    let group_id = if !legacy || !legacy_101 {
        reader.i32()?
    } else {
        let group = reader
            .geometry_101_group_id
            .unwrap_or_else(|| geometry_101_group_variant(reader));
        if group {
            reader.i32()?
        } else {
            0
        }
    };
    let num_vertices = reader.u16()? as usize;
    let _keep_flags = reader.u8()?;
    let _compress_flags = reader.u8()?;

    let has_vertices = reader.u8()? != 0;
    let mut vertices = Vec::with_capacity(if has_vertices { num_vertices } else { 0 });
    if has_vertices {
        for _ in 0..num_vertices {
            vertices.push(vec3(reader)?);
        }
    }

    let data_flags = reader.u16()?;

    let has_normals = reader.u8()? != 0;
    let mut normals = Vec::with_capacity(if has_normals { num_vertices } else { 0 });
    if has_normals {
        for _ in 0..num_vertices {
            normals.push(vec3(reader)?);
        }
    }

    let mut tangents = Vec::new();
    let mut bitangents = Vec::new();
    if has_normals && (data_flags & 4096) != 0 {
        tangents.reserve(num_vertices);
        bitangents.reserve(num_vertices);
        for _ in 0..num_vertices {
            tangents.push(vec3(reader)?);
        }
        for _ in 0..num_vertices {
            bitangents.push(vec3(reader)?);
        }
    }

    let bound_center = vec3(reader)?;
    let bound_radius = reader.f32()?;

    let has_colors = reader.u8()? != 0;
    let mut colors = Vec::with_capacity(if has_colors { num_vertices } else { 0 });
    if has_colors {
        for _ in 0..num_vertices {
            colors.push(color4(reader)?);
        }
    }

    let uv_sets = (data_flags & 63) as usize;
    let mut uvs = Vec::with_capacity(uv_sets);
    for _ in 0..uv_sets {
        let mut set = Vec::with_capacity(num_vertices);
        for _ in 0..num_vertices {
            set.push((reader.f32()?, reader.f32()?));
        }
        uvs.push(set);
    }

    let consistency = reader.u16()?;
    let additional = if legacy { -1 } else { reader.i32()? };

    Ok((
        GeometryData {
            group_id,
            vertices,
            normals,
            tangents,
            bitangents,
            bound_center,
            bound_radius,
            colors,
            uvs,
            consistency,
            additional,
            num_triangles: 0,
        },
        num_vertices,
    ))
}

fn read_geometry_data(
    reader: &mut Reader<'_>,
    legacy: bool,
    legacy_101: bool,
) -> Result<GeometryData, NifError> {
    let (mut geom, _) = read_geometry_data_common(reader, legacy, legacy_101)?;
    geom.num_triangles = reader.u16()?;
    Ok(geom)
}

fn read_tristrips_data(
    reader: &mut Reader<'_>,
    legacy: bool,
    legacy_101: bool,
) -> Result<TriStripsData, NifError> {
    let geom = read_geometry_data(reader, legacy, legacy_101)?;

    let num_strips = reader.u16()? as usize;
    let mut strip_lengths = Vec::with_capacity(num_strips);
    let mut total_points = 0usize;
    for _ in 0..num_strips {
        let len = reader.u16()?;
        total_points += len as usize;
        strip_lengths.push(len);
    }
    if total_points > MAX_ITEMS {
        return Err(NifError::TooManyItems(total_points as u32));
    }

    let has_points = reader.u8()? != 0;
    let mut points = Vec::with_capacity(if has_points { total_points } else { 0 });
    if has_points {
        for _ in 0..total_points {
            points.push(reader.u16()?);
        }
    }
    Ok(TriStripsData {
        geom,
        strip_lengths,
        points,
    })
}

fn read_trishape_data(
    reader: &mut Reader<'_>,
    legacy: bool,
    legacy_101: bool,
) -> Result<TriShapeData, NifError> {
    let geom = read_geometry_data(reader, legacy, legacy_101)?;
    let triangle_points = reader.u32()?;

    let num_triangles = geom.num_triangles as usize;
    let has_triangles = reader.u8()? != 0;
    let mut triangles = Vec::with_capacity(if has_triangles { num_triangles } else { 0 });
    if has_triangles {
        for _ in 0..num_triangles {
            triangles.push([reader.u16()?, reader.u16()?, reader.u16()?]);
        }
    }

    let num_match_groups = reader.u16()? as usize;
    let mut match_groups = Vec::with_capacity(num_match_groups);
    let mut total_indices = 0usize;
    for _ in 0..num_match_groups {
        let count = reader.u16()? as usize;
        total_indices += count;
        if total_indices > MAX_ITEMS {
            return Err(NifError::TooManyItems(total_indices as u32));
        }
        let mut indices = Vec::with_capacity(count);
        for _ in 0..count {
            indices.push(reader.u16()?);
        }
        match_groups.push(indices);
    }

    Ok(TriShapeData {
        geom,
        triangle_points,
        triangles,
        match_groups,
    })
}

fn read_geom_morpher_controller(
    reader: &mut Reader<'_>,
) -> Result<GeomMorpherController, NifError> {
    let base = read_time_controller(reader)?;
    let morpher_flags = reader.u16()?;
    let data = reader.i32()?;
    let always_update = reader.u8()?;
    let count = checked_count(reader)?;
    let mut interpolators = Vec::with_capacity(count);
    for _ in 0..count {
        interpolators.push(reader.i32()?);
    }
    Ok(GeomMorpherController {
        base,
        morpher_flags,
        data,
        always_update,
        interpolators,
    })
}

fn read_morph_data(reader: &mut Reader<'_>) -> Result<MorphData, NifError> {
    let num_morphs = reader.u32()?;
    let num_vertices = reader.u32()?;
    let relative_targets = reader.u8()?;

    let morph_count = num_morphs as usize;
    if morph_count > MAX_ITEMS {
        return Err(NifError::TooManyItems(num_morphs));
    }
    let vertex_count = num_vertices as usize;
    if vertex_count > MAX_ITEMS {
        return Err(NifError::TooManyItems(num_vertices));
    }

    let mut morphs = Vec::with_capacity(morph_count);
    for _ in 0..morph_count {
        let frame_name = reader.string()?;
        let legacy_weight = reader.f32()?;
        let mut vectors = Vec::with_capacity(vertex_count);
        for _ in 0..vertex_count {
            vectors.push(vec3(reader)?);
        }
        morphs.push(MorphTarget {
            frame_name,
            legacy_weight,
            vectors,
        });
    }

    Ok(MorphData {
        num_morphs,
        num_vertices,
        relative_targets,
        morphs,
    })
}

fn read_particle_system(
    reader: &mut Reader<'_>,
    legacy_101: bool,
) -> Result<ParticleSystem, NifError> {
    let geom = read_trigeom(reader, legacy_101)?;
    let world_space = reader.u8()?;
    let count = checked_count(reader)?;
    let mut modifiers = Vec::with_capacity(count);
    for _ in 0..count {
        modifiers.push(reader.i32()?);
    }
    Ok(ParticleSystem {
        geom,
        world_space,
        modifiers,
        mesh_particles: false,
    })
}

fn read_psys_data(
    reader: &mut Reader<'_>,
    legacy: bool,
    legacy_101: bool,
) -> Result<PSysData, NifError> {
    let (geom, num_vertices) = read_geometry_data_common(reader, legacy, legacy_101)?;

    let has_radii = reader.u8()? != 0;
    let mut radii = Vec::with_capacity(if has_radii { num_vertices } else { 0 });
    if has_radii {
        for _ in 0..num_vertices {
            radii.push(reader.f32()?);
        }
    }

    let num_active = reader.u16()?;

    let has_sizes = reader.u8()? != 0;
    let mut sizes = Vec::with_capacity(if has_sizes { num_vertices } else { 0 });
    if has_sizes {
        for _ in 0..num_vertices {
            sizes.push(reader.f32()?);
        }
    }

    let has_rotations = reader.u8()? != 0;
    let mut rotations = Vec::with_capacity(if has_rotations { num_vertices } else { 0 });
    if has_rotations {
        for _ in 0..num_vertices {
            rotations.push([
                reader.f32()?,
                reader.f32()?,
                reader.f32()?,
                reader.f32()?,
            ]);
        }
    }

    let has_rotation_angles = !legacy && reader.u8()? != 0;
    let mut rotation_angles = Vec::with_capacity(if has_rotation_angles { num_vertices } else { 0 });
    if has_rotation_angles {
        for _ in 0..num_vertices {
            rotation_angles.push(reader.f32()?);
        }
    }

    let has_rotation_axes = !legacy && reader.u8()? != 0;
    let mut rotation_axes = Vec::with_capacity(if has_rotation_axes { num_vertices } else { 0 });
    if has_rotation_axes {
        for _ in 0..num_vertices {
            rotation_axes.push(vec3(reader)?);
        }
    }

    let mut particle_info = Vec::with_capacity(num_vertices);
    for _ in 0..num_vertices {
        let velocity = vec3(reader)?;
        if legacy {
            // Pre-10.3.0.5 NiParticleInfo carries a rotation axis that was
            // dropped later. Gamebryo ignores the value, so do we.
            let _rotation_axis = vec3(reader)?;
        }
        particle_info.push(ParticleInfo {
            velocity,
            age: reader.f32()?,
            life_span: reader.f32()?,
            last_update: reader.f32()?,
            spawn_generation: reader.u16()?,
            code: reader.u16()?,
        });
    }

    let has_rotation_speeds = !legacy && reader.u8()? != 0;
    let mut rotation_speeds = Vec::with_capacity(if has_rotation_speeds {
        num_vertices
    } else {
        0
    });
    if has_rotation_speeds {
        for _ in 0..num_vertices {
            rotation_speeds.push(reader.f32()?);
        }
    }

    let num_added_particles = reader.u16()?;
    let added_particles_base = reader.u16()?;

    Ok(PSysData {
        geom,
        mesh: None,
        has_radii,
        radii,
        num_active,
        has_sizes,
        sizes,
        has_rotations,
        rotations,
        has_rotation_angles,
        rotation_angles,
        has_rotation_axes,
        rotation_axes,
        particle_info,
        has_rotation_speeds,
        rotation_speeds,
        num_added_particles,
        added_particles_base,
    })
}

fn read_psys_emitter_ctlr(reader: &mut Reader<'_>) -> Result<PSysEmitterCtlr, NifError> {
    Ok(PSysEmitterCtlr {
        kind: PSysCtlrKind::Emitter,
        base: read_time_controller(reader)?,
        interpolator: reader.i32()?,
        modifier_name: reader.string()?,
        visibility_interpolator: reader.i32()?,
    })
}

/// `NiPSysEmitterCtlrData`: one float `KeyGroup` (birth rate) followed by the
/// linear byte active-state keys.
fn read_psys_emitter_ctlr_data(
    reader: &mut Reader<'_>,
) -> Result<PSysEmitterCtlrData, NifError> {
    let birth_rate_keys = read_float_key_group(reader)?;
    let active_count = checked_count(reader)?;
    let mut active_keys = Vec::with_capacity(active_count);
    for _ in 0..active_count {
        active_keys.push(BoolKey {
            time: reader.f32()?,
            value: reader.u8()?,
            forward: None,
            backward: None,
            tbc: None,
        });
    }
    Ok(PSysEmitterCtlrData {
        birth_rate_keys,
        active_keys,
    })
}

fn read_float_key_group(reader: &mut Reader<'_>) -> Result<Vec<FloatKey>, NifError> {
    let count = checked_count(reader)?;
    if count == 0 {
        return Ok(Vec::new());
    }
    let interpolation = reader.u32()?;
    let mut keys = Vec::with_capacity(count);
    for _ in 0..count {
        let time = reader.f32()?;
        let value = reader.f32()?;
        let (forward, backward) = if interpolation == 2 {
            (Some(reader.f32()?), Some(reader.f32()?))
        } else {
            (None, None)
        };
        let tbc = if interpolation == 3 {
            Some((reader.f32()?, reader.f32()?, reader.f32()?))
        } else {
            None
        };
        keys.push(FloatKey {
            time,
            value,
            forward,
            backward,
            tbc,
        });
    }
    Ok(keys)
}

fn read_psys_modifier_ctlr(
    reader: &mut Reader<'_>,
    kind: PSysCtlrKind,
) -> Result<PSysEmitterCtlr, NifError> {
    Ok(PSysEmitterCtlr {
        kind,
        base: read_time_controller(reader)?,
        interpolator: reader.i32()?,
        modifier_name: reader.string()?,
        visibility_interpolator: -1,
    })
}

fn read_psys_modifier(reader: &mut Reader<'_>) -> Result<PSysModifier, NifError> {
    Ok(PSysModifier {
        name: reader.string()?,
        order: reader.u32()?,
        target: reader.i32()?,
        active: reader.u8()?,
    })
}

fn read_psys_bomb_modifier(reader: &mut Reader<'_>) -> Result<PSysBombModifier, NifError> {
    Ok(PSysBombModifier {
        base: read_psys_modifier(reader)?,
        bomb_object: reader.i32()?,
        bomb_axis: vec3(reader)?,
        decay: reader.f32()?,
        delta_v: reader.f32()?,
        decay_type: reader.u32()?,
        symmetry_type: reader.u32()?,
    })
}

fn read_psys_age_death_modifier(
    reader: &mut Reader<'_>,
) -> Result<PSysAgeDeathModifier, NifError> {
    Ok(PSysAgeDeathModifier {
        base: read_psys_modifier(reader)?,
        spawn_on_death: reader.u8()?,
        spawn_modifier: reader.i32()?,
    })
}

fn read_psys_bound_update_modifier(
    reader: &mut Reader<'_>,
) -> Result<PSysBoundUpdateModifier, NifError> {
    Ok(PSysBoundUpdateModifier {
        base: read_psys_modifier(reader)?,
        update_skip: reader.u16()?,
    })
}

fn read_psys_color_modifier(reader: &mut Reader<'_>) -> Result<PSysColorModifier, NifError> {
    Ok(PSysColorModifier {
        base: read_psys_modifier(reader)?,
        data: reader.i32()?,
    })
}

fn read_psys_grow_fade_modifier(
    reader: &mut Reader<'_>,
) -> Result<PSysGrowFadeModifier, NifError> {
    Ok(PSysGrowFadeModifier {
        base: read_psys_modifier(reader)?,
        grow_time: reader.f32()?,
        grow_generation: reader.u16()?,
        fade_time: reader.f32()?,
        fade_generation: reader.u16()?,
    })
}

fn read_psys_spawn_modifier(reader: &mut Reader<'_>) -> Result<PSysSpawnModifier, NifError> {
    Ok(PSysSpawnModifier {
        base: read_psys_modifier(reader)?,
        num_spawn_generations: reader.u16()?,
        percentage_spawned: reader.f32()?,
        min_num_to_spawn: reader.u16()?,
        max_num_to_spawn: reader.u16()?,
        spawn_speed_variation: reader.f32()?,
        spawn_dir_variation: reader.f32()?,
        life_span: reader.f32()?,
        life_span_variation: reader.f32()?,
    })
}

fn read_psys_emitter(
    reader: &mut Reader<'_>,
    legacy: bool,
) -> Result<PSysEmitter, NifError> {
    Ok(PSysEmitter {
        base: read_psys_modifier(reader)?,
        speed: reader.f32()?,
        speed_variation: reader.f32()?,
        declination: reader.f32()?,
        declination_variation: reader.f32()?,
        planar_angle: reader.f32()?,
        planar_angle_variation: reader.f32()?,
        initial_color: color4(reader)?,
        initial_radius: reader.f32()?,
        // NiPSysEmitter stores radius variation only from 10.3.0.2 on.
        radius_variation: if legacy { 0.0 } else { reader.f32()? },
        life_span: reader.f32()?,
        life_span_variation: reader.f32()?,
    })
}

fn read_psys_volume_emitter(
    reader: &mut Reader<'_>,
    legacy: bool,
) -> Result<PSysVolumeEmitter, NifError> {
    Ok(PSysVolumeEmitter {
        base: read_psys_emitter(reader, legacy)?,
        emitter_object: reader.i32()?,
    })
}

fn read_psys_box_emitter(
    reader: &mut Reader<'_>,
    legacy: bool,
) -> Result<PSysBoxEmitter, NifError> {
    Ok(PSysBoxEmitter {
        base: read_psys_volume_emitter(reader, legacy)?,
        width: reader.f32()?,
        height: reader.f32()?,
        depth: reader.f32()?,
    })
}

fn read_psys_gravity_modifier(reader: &mut Reader<'_>) -> Result<PSysGravityModifier, NifError> {
    Ok(PSysGravityModifier {
        base: read_psys_modifier(reader)?,
        gravity_object: reader.i32()?,
        gravity_axis: vec3(reader)?,
        decay: reader.f32()?,
        strength: reader.f32()?,
        force_type: reader.u32()?,
        turbulence: reader.f32()?,
        turbulence_scale: reader.f32()?,
    })
}

fn read_psys_rotation_modifier(
    reader: &mut Reader<'_>,
    legacy_102: bool,
) -> Result<PSysRotationModifier, NifError> {
    let base = read_psys_modifier(reader)?;
    let rotation_speed = reader.f32()?;
    if legacy_102 {
        // Measured from all eight 10.2 NIFs that carry this block: the body
        // ends after rotation speed, one axis flag and the axis. The three
        // variation/angle floats and the random-sign byte of 20.x are absent,
        // so reading the 20.x layout consumed 13 bytes too many and desynced
        // the following NiPSysPositionModifier string length.
        let random_axis = reader.u8()? != 0;
        Ok(PSysRotationModifier {
            base,
            rotation_speed,
            rotation_speed_variation: 0.0,
            rotation_angle: 0.0,
            rotation_angle_variation: 0.0,
            random_rot_speed_sign: false,
            random_axis,
            axis: vec3(reader)?,
        })
    } else {
        Ok(PSysRotationModifier {
            base,
            rotation_speed,
            rotation_speed_variation: reader.f32()?,
            rotation_angle: reader.f32()?,
            rotation_angle_variation: reader.f32()?,
            random_rot_speed_sign: reader.u8()? != 0,
            random_axis: reader.u8()? != 0,
            axis: vec3(reader)?,
        })
    }
}

fn read_psys_collider_manager(
    reader: &mut Reader<'_>,
) -> Result<PSysColliderManager, NifError> {
    Ok(PSysColliderManager {
        base: read_psys_modifier(reader)?,
        collider: reader.i32()?,
    })
}

fn read_psys_mesh_emitter(
    reader: &mut Reader<'_>,
    legacy: bool,
) -> Result<PSysMeshEmitter, NifError> {
    let base = read_psys_emitter(reader, legacy)?;
    let count = checked_count(reader)?;
    let mut emitter_meshes = Vec::with_capacity(count);
    for _ in 0..count {
        emitter_meshes.push(reader.i32()?);
    }
    Ok(PSysMeshEmitter {
        base,
        emitter_meshes,
        initial_velocity_type: reader.u32()?,
        emission_type: reader.u32()?,
        emission_axis: vec3(reader)?,
    })
}

fn read_psys_mesh_update_modifier(
    reader: &mut Reader<'_>,
) -> Result<PSysMeshUpdateModifier, NifError> {
    let base = read_psys_modifier(reader)?;
    let count = checked_count(reader)?;
    let mut meshes = Vec::with_capacity(count);
    for _ in 0..count {
        meshes.push(reader.i32()?);
    }
    Ok(PSysMeshUpdateModifier { base, meshes })
}

fn read_psys_drag_modifier(reader: &mut Reader<'_>) -> Result<PSysDragModifier, NifError> {
    Ok(PSysDragModifier {
        base: read_psys_modifier(reader)?,
        drag_object: reader.i32()?,
        drag_axis: vec3(reader)?,
        percentage: reader.f32()?,
        range: reader.f32()?,
        range_falloff: reader.f32()?,
    })
}

fn read_psys_collider(reader: &mut Reader<'_>) -> Result<PSysCollider, NifError> {
    Ok(PSysCollider {
        bounce: reader.f32()?,
        spawn_on_collide: reader.u8()? != 0,
        die_on_collide: reader.u8()? != 0,
        spawn_modifier: reader.i32()?,
        parent: reader.i32()?,
        next_collider: reader.i32()?,
        collider_object: reader.i32()?,
        radius: 0.0,
    })
}

fn read_psys_planar_collider(reader: &mut Reader<'_>) -> Result<PSysPlanarCollider, NifError> {
    Ok(PSysPlanarCollider {
        base: read_psys_collider(reader)?,
        width: reader.f32()?,
        height: reader.f32()?,
        x_axis: vec3(reader)?,
        y_axis: vec3(reader)?,
    })
}

fn read_color_data(reader: &mut Reader<'_>) -> Result<ColorData, NifError> {
    let num_keys = checked_count(reader)?;
    let mut keys = Vec::with_capacity(num_keys);
    if num_keys == 0 {
        return Ok(ColorData {
            interpolation: 0,
            keys,
        });
    }

    let interpolation = reader.u32()?;
    for _ in 0..num_keys {
        let time = reader.f32()?;
        let value = color4(reader)?;
        let (forward, backward, tbc) = match interpolation {
            2 => (Some(color4(reader)?), Some(color4(reader)?), None),
            3 => (
                None,
                None,
                Some((reader.f32()?, reader.f32()?, reader.f32()?)),
            ),
            _ => (None, None, None),
        };
        keys.push(ColorKey {
            time,
            value,
            forward,
            backward,
            tbc,
        });
    }

    Ok(ColorData {
        interpolation,
        keys,
    })
}

fn read_av_palette(reader: &mut Reader<'_>) -> Result<AvObjectPalette, NifError> {
    let scene = reader.i32()?;
    let count = checked_count(reader)?;
    let mut objects = Vec::with_capacity(count);
    for _ in 0..count {
        let name = reader.string()?;
        objects.push((name, reader.i32()?));
    }
    Ok(AvObjectPalette { scene, objects })
}

fn checked_count(reader: &mut Reader<'_>) -> Result<usize, NifError> {
    let count = reader.u32()? as usize;
    if count > MAX_ITEMS {
        return Err(NifError::TooManyItems(count as u32));
    }
    Ok(count)
}

fn vec3(reader: &mut Reader<'_>) -> Result<Vec3, NifError> {
    Ok(Vec3 {
        x: reader.f32()?,
        y: reader.f32()?,
        z: reader.f32()?,
    })
}

fn mat33(reader: &mut Reader<'_>) -> Result<Mat33, NifError> {
    let mut m = [0.0f32; 9];
    for value in &mut m {
        *value = reader.f32()?;
    }
    Ok(Mat33 { m })
}

fn color3(reader: &mut Reader<'_>) -> Result<Color3, NifError> {
    Ok(Color3 {
        r: reader.f32()?,
        g: reader.f32()?,
        b: reader.f32()?,
    })
}

fn color4(reader: &mut Reader<'_>) -> Result<Color4, NifError> {
    Ok(Color4 {
        r: reader.f32()?,
        g: reader.f32()?,
        b: reader.f32()?,
        a: reader.f32()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_modifier_102_reads_short_body() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&3u32.to_le_bytes());
        bytes.extend_from_slice(b"abc");
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&2i32.to_le_bytes());
        bytes.push(1);
        bytes.extend_from_slice(&6.28f32.to_le_bytes());
        bytes.push(1);
        bytes.extend_from_slice(&1.0f32.to_le_bytes());
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
        let expected = bytes.len();

        let mut reader = Reader::new(&bytes);
        let modifier = read_psys_rotation_modifier(&mut reader, true).unwrap();
        assert_eq!(reader.pos(), expected);
        assert_eq!(modifier.rotation_speed, 6.28);
        assert!(modifier.random_axis);
        assert!(!modifier.random_rot_speed_sign);
    }

    #[test]
    fn av_palette_reads_named_refs() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&0i32.to_le_bytes());
        bytes.extend_from_slice(&2u32.to_le_bytes());
        for (name, reference) in [("a", 3i32), ("b", 4)] {
            bytes.extend_from_slice(&(name.len() as u32).to_le_bytes());
            bytes.extend_from_slice(name.as_bytes());
            bytes.extend_from_slice(&reference.to_le_bytes());
        }
        let expected = bytes.len();

        let mut reader = Reader::new(&bytes);
        let palette = read_av_palette(&mut reader).unwrap();
        assert_eq!(reader.pos(), expected);
        assert_eq!(palette.scene, 0);
        assert_eq!(palette.objects, vec![("a".into(), 3), ("b".into(), 4)]);
    }

    #[test]
    fn blend_interpolators_decode_both_serialized_forms() {
        let float = [
            0x01, 0x02, 0x00, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0x7F, 0xFF,
        ];
        let mut reader = Reader::new(&float);
        let block = parse_block(
            &mut reader,
            0,
            "NiBlendFloatInterpolator",
            false,
            false,
            false,
        )
        .unwrap();
        assert_eq!(reader.pos(), 10);
        match block {
            Block::BlendFloatInterpolator(interpolator) => {
                assert!(interpolator.base.manager_controlled());
                assert_eq!(interpolator.base.array_size, 2);
                assert_eq!(interpolator.base.weight_threshold, 0.0);
                assert!(interpolator.base.items.is_empty());
            }
            _ => panic!("expected BlendFloatInterpolator"),
        }

        let bool_bytes = [0x01, 0x02, 0x00, 0x00, 0x00, 0x00, 0x02];
        let mut reader = Reader::new(&bool_bytes);
        let block = parse_block(
            &mut reader,
            0,
            "NiBlendBoolInterpolator",
            false,
            false,
            false,
        )
        .unwrap();
        assert_eq!(reader.pos(), 7);
        assert!(matches!(block, Block::BlendBoolInterpolator(_)));

        let mut accum = vec![0x01, 0x02, 0x00, 0x00, 0x00, 0x00];
        for value in 0..58u32 {
            accum.extend_from_slice(&(value as f32).to_le_bytes());
        }
        assert_eq!(accum.len(), 238);
        let mut reader = Reader::new(&accum);
        let block = parse_block(
            &mut reader,
            0,
            "NiBlendAccumTransformInterpolator",
            false,
            false,
            false,
        )
        .unwrap();
        assert_eq!(reader.pos(), 238);
        match block {
            Block::BlendAccumTransformInterpolator(interpolator) => {
                assert_eq!(interpolator.payload.len(), 58);
                assert_eq!(interpolator.payload[57], 57.0);
            }
            _ => panic!("expected BlendAccumTransformInterpolator"),
        }

        // Non-manager-controlled form: full base state and one child item.
        let mut full = Vec::new();
        full.extend_from_slice(&[0x00, 0x01]);
        full.extend_from_slice(&0.5f32.to_le_bytes());
        full.extend_from_slice(&[1, 0, 0, 0]);
        full.extend_from_slice(&0.0f32.to_le_bytes());
        full.extend_from_slice(&1.0f32.to_le_bytes());
        full.extend_from_slice(&0.0f32.to_le_bytes());
        full.extend_from_slice(&1.0f32.to_le_bytes());
        full.extend_from_slice(&(-1i32).to_le_bytes());
        full.extend_from_slice(&1.0f32.to_le_bytes());
        full.extend_from_slice(&1.0f32.to_le_bytes());
        full.extend_from_slice(&[0]);
        full.extend_from_slice(&1.0f32.to_le_bytes());
        full.extend_from_slice(&(-1i32).to_le_bytes());
        full.extend_from_slice(&2.5f32.to_le_bytes());
        let mut reader = Reader::new(&full);
        let block = parse_block(
            &mut reader,
            0,
            "NiBlendFloatInterpolator",
            false,
            false,
            false,
        )
        .unwrap();
        match block {
            Block::BlendFloatInterpolator(interpolator) => {
                assert!(!interpolator.base.manager_controlled());
                assert_eq!(interpolator.base.items.len(), 1);
                assert_eq!(interpolator.base.items[0].interpolator, -1);
                assert_eq!(interpolator.base.items[0].weight, 1.0);
                assert_eq!(interpolator.value, 2.5);
            }
            _ => panic!("expected BlendFloatInterpolator"),
        }
    }

    #[test]
    fn real_blend_interpolators_decode_the_manager_controlled_layout() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping blend fixture");
            return;
        };
        let path = std::path::PathBuf::from(&root).join("reschar/Helga/Helga.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping blend fixture", path.display());
            return;
        };
        let nif = crate::parse(&data).expect("blend fixture parses");
        let mut floats = 0;
        let mut bools = 0;
        let mut accum = 0;
        for block in &nif.blocks {
            match block {
                Block::BlendFloatInterpolator(interpolator) => {
                    floats += 1;
                    assert!(interpolator.base.manager_controlled());
                    assert_eq!(interpolator.base.array_size, 2);
                }
                Block::BlendBoolInterpolator(interpolator) => {
                    bools += 1;
                    assert!(interpolator.base.manager_controlled());
                    assert_eq!(interpolator.base.array_size, 2);
                }
                Block::BlendAccumTransformInterpolator(interpolator) => {
                    accum += 1;
                    assert!(interpolator.base.manager_controlled());
                    assert_eq!(interpolator.base.array_size, 2);
                    assert_eq!(interpolator.payload.len(), 58);
                }
                _ => {}
            }
        }
        assert_eq!((floats, bools, accum), (1, 1, 1));

        let path = std::path::PathBuf::from(&root).join("reschar/EglackMad/EglackMad.nif");
        let data = std::fs::read(&path).expect("second blend fixture");
        let nif = crate::parse(&data).expect("second blend fixture parses");
        assert!(nif.blocks.iter().any(
            |block| matches!(
                block,
                Block::BlendAccumTransformInterpolator(interpolator)
                    if interpolator.base.manager_controlled()
                        && interpolator.payload.len() == 58
            )
        ));
    }

    #[test]
    fn shader_extra_and_toon_marker_are_typed() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&7u32.to_le_bytes());
        bytes.extend_from_slice(b"NPTR_IS");
        bytes.extend_from_slice(&6u32.to_le_bytes());
        bytes.extend_from_slice(b"PTSEV2");
        bytes.push(1);
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.push(0);
        bytes.extend_from_slice(&1.0f32.to_le_bytes());
        bytes.extend_from_slice(&0.001f32.to_le_bytes());
        bytes.extend_from_slice(&0x00CA_4008u32.to_le_bytes());
        bytes.extend_from_slice(&800.0f32.to_le_bytes());
        bytes.push(1);
        bytes.push(1);
        bytes.extend_from_slice(&40.0f32.to_le_bytes());
        bytes.extend_from_slice(&800.0f32.to_le_bytes());
        assert_eq!(bytes.len(), 61);
        let mut reader = Reader::new(&bytes);
        let block =
            parse_block(&mut reader, 0, "NPTR_ISShader_v2", false, false, false).unwrap();
        assert_eq!(reader.pos(), 61);
        match block {
            Block::ShaderExtra(extra) => {
                assert_eq!(extra.library, "NPTR_IS");
                assert_eq!(extra.shader, "PTSEV2");
                assert_eq!(extra.constants.byte0, 1);
                assert_eq!(extra.constants.word1, 1);
                assert_eq!(extra.constants.word2, 0);
                assert_eq!(extra.constants.word3, 0);
                assert_eq!(extra.constants.byte4, 0);
                assert_eq!(extra.constants.float5, 1.0);
                assert!((extra.constants.float6 - 0.001).abs() < 1e-6);
                assert_eq!(extra.constants.word7, 0x00CA_4008);
                assert_eq!(extra.constants.float8, 800.0);
                assert_eq!(extra.constants.byte9, 1);
                assert_eq!(extra.constants.byte10, 1);
                assert_eq!(extra.constants.float11, 40.0);
                assert_eq!(extra.constants.float12, 800.0);
            }
            _ => panic!("expected ShaderExtra"),
        }

        let mut reader = Reader::new(&[]);
        let block =
            parse_block(&mut reader, 0, "NsPgToonExtraData", false, false, false).unwrap();
        assert_eq!(reader.pos(), 0);
        assert!(matches!(block, Block::ToonExtra(_)));
    }

    #[test]
    fn bool_timeline_interpolator_keeps_its_type_flag() {
        let bytes = [1u8, 0, 0, 0, 0];
        let mut reader = Reader::new(&bytes);
        let block = parse_block(
            &mut reader,
            0,
            "NiBoolTimelineInterpolator",
            false,
            false,
            false,
        )
        .unwrap();
        assert_eq!(reader.pos(), 5);
        assert_eq!(block.type_name(), "NiBoolTimelineInterpolator");
        match block {
            Block::BoolInterpolator(interpolator) => {
                assert!(interpolator.timeline);
                assert_eq!(interpolator.value, 1);
                assert_eq!(interpolator.data, 0);
            }
            _ => panic!("expected BoolInterpolator"),
        }

        let mut reader = Reader::new(&[0u8, 0, 0, 0, 0]);
        let block = parse_block(
            &mut reader,
            0,
            "NiBoolInterpolator",
            false,
            false,
            false,
        )
        .unwrap();
        assert_eq!(block.type_name(), "NiBoolInterpolator");
        match block {
            Block::BoolInterpolator(interpolator) => assert!(!interpolator.timeline),
            _ => panic!("expected BoolInterpolator"),
        }
    }

    #[test]
    fn legacy_101_geometry_layout_is_selectable() {
        let mut body = Vec::new();
        body.extend_from_slice(&0u16.to_le_bytes()); // num vertices
        body.extend_from_slice(&[0, 0, 0]); // keep, compress, has vertices
        body.extend_from_slice(&0u16.to_le_bytes()); // data flags
        body.push(0); // has normals
        body.extend_from_slice(&[0u8; 16]); // bounding sphere
        body.push(0); // has colors
        body.extend_from_slice(&0u16.to_le_bytes()); // consistency
        body.extend_from_slice(&0u16.to_le_bytes()); // num triangles

        let mut reader = Reader::new(&body);
        reader.legacy_101 = true;
        reader.geometry_101_group_id = Some(false);
        let geom = read_geometry_data(&mut reader, true, true).unwrap();
        assert_eq!(geom.group_id, 0);
        assert_eq!(reader.pos(), body.len());

        let mut with_group = Vec::new();
        with_group.extend_from_slice(&7i32.to_le_bytes());
        with_group.extend_from_slice(&body);
        let mut reader = Reader::new(&with_group);
        reader.legacy_101 = true;
        reader.geometry_101_group_id = Some(true);
        let geom = read_geometry_data(&mut reader, true, true).unwrap();
        assert_eq!(geom.group_id, 7);
        assert_eq!(reader.pos(), with_group.len());
    }

    #[test]
    fn psys_emitter_ctlr_data_reads_float_and_active_keys() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
        bytes.extend_from_slice(&2.5f32.to_le_bytes());
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
        bytes.push(1);
        bytes.extend_from_slice(&1.0f32.to_le_bytes());
        bytes.push(0);
        let expected = bytes.len();

        let mut reader = Reader::new(&bytes);
        let data = read_psys_emitter_ctlr_data(&mut reader).unwrap();
        assert_eq!(reader.pos(), expected);
        assert_eq!(data.birth_rate_keys.len(), 1);
        assert_eq!(data.birth_rate_keys[0].value, 2.5);
        assert!(data.birth_rate_keys[0].forward.is_none());
        assert_eq!(data.active_keys.len(), 2);
        assert_eq!(data.active_keys[0].time, 0.0);
        assert_eq!(data.active_keys[0].value, 1);
        assert_eq!(data.active_keys[1].time, 1.0);
        assert_eq!(data.active_keys[1].value, 0);
    }

    #[test]
    fn psys_emitter_ctlr_data_reads_tbc_birth_rate_keys() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&3u32.to_le_bytes());
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
        bytes.extend_from_slice(&1.0f32.to_le_bytes());
        for value in [0.1f32, 0.2, 0.3] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&0u32.to_le_bytes());
        let expected = bytes.len();

        let mut reader = Reader::new(&bytes);
        let data = read_psys_emitter_ctlr_data(&mut reader).unwrap();
        assert_eq!(reader.pos(), expected);
        assert_eq!(data.birth_rate_keys[0].tbc, Some((0.1, 0.2, 0.3)));
        assert!(data.active_keys.is_empty());
    }

    #[test]
    fn psys_emitter_ctlr_data_block_is_typed() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&0u32.to_le_bytes()); // birth rate keys
        bytes.extend_from_slice(&0u32.to_le_bytes()); // active keys
        let mut reader = Reader::new(&bytes);
        let block = parse_block(
            &mut reader,
            0,
            "NiPSysEmitterCtlrData",
            true,
            true,
            false,
        )
        .unwrap();
        assert_eq!(block.type_name(), "NiPSysEmitterCtlrData");
        match block {
            Block::PSysEmitterCtlrData(data) => {
                assert!(data.birth_rate_keys.is_empty());
                assert!(data.active_keys.is_empty());
            }
            _ => panic!("expected PSysEmitterCtlrData"),
        }
    }

    #[test]
    fn transform_keyframe_layouts_pin_20_quaternion_and_101_euler() {
        // 20.0: one quaternion key, one translation key, one scale key.
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1u32.to_le_bytes()); // rotation key count
        bytes.extend_from_slice(&1u32.to_le_bytes()); // rotation type
        bytes.extend_from_slice(&0.5f32.to_le_bytes()); // time
        for value in [0.25f32, 0.5, 0.75, 1.0] {
            bytes.extend_from_slice(&value.to_le_bytes()); // w, x, y, z
        }
        bytes.extend_from_slice(&1u32.to_le_bytes()); // translation count
        bytes.extend_from_slice(&1u32.to_le_bytes()); // translation interpolation
        bytes.extend_from_slice(&0.5f32.to_le_bytes());
        for value in [1.0f32, 2.0, 3.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&1u32.to_le_bytes()); // scale count
        bytes.extend_from_slice(&1u32.to_le_bytes()); // scale interpolation
        bytes.extend_from_slice(&0.5f32.to_le_bytes());
        bytes.extend_from_slice(&4.0f32.to_le_bytes());
        let expected = bytes.len();
        let mut reader = Reader::new(&bytes);
        let data = read_keyframe_data(&mut reader, false).unwrap();
        assert_eq!(reader.pos(), expected);
        assert_eq!(data.rotation_type, 1);
        assert_eq!(data.quaternion_keys[0].value, [0.25, 0.5, 0.75, 1.0]);
        assert_eq!(
            (
                data.translations[0].value.x,
                data.translations[0].value.y,
                data.translations[0].value.z,
            ),
            (1.0, 2.0, 3.0)
        );
        assert_eq!(data.scales[0].value, 4.0);

        // 10.1: Euler rotation type 4 has an extra rotation_order float before
        // the three Euler channels. The three channels are empty here.
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&1u32.to_le_bytes()); // rotation key count
        bytes.extend_from_slice(&4u32.to_le_bytes()); // XYZ_ROTATE
        bytes.extend_from_slice(&0.0f32.to_le_bytes()); // rotation_order
        for _ in 0..3 {
            bytes.extend_from_slice(&0u32.to_le_bytes()); // empty channel
        }
        bytes.extend_from_slice(&0u32.to_le_bytes()); // translation count
        bytes.extend_from_slice(&0u32.to_le_bytes()); // scale count
        let expected = bytes.len();
        let mut reader = Reader::new(&bytes);
        let data = read_keyframe_data(&mut reader, true).unwrap();
        assert_eq!(reader.pos(), expected);
        assert_eq!(data.rotation_type, 4);
        assert_eq!(data.xyz_rotation_types, [0, 0, 0]);
        assert!(data.quaternion_keys.is_empty());
    }

    #[test]
    fn collision_layout_is_shared_between_20_and_10_1() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&7i32.to_le_bytes()); // target
        bytes.extend_from_slice(&1u32.to_le_bytes()); // PropagationMode::OnFailure
        bytes.extend_from_slice(&2u32.to_le_bytes()); // CollisionMode::UseAbv
        bytes.push(1); // has bounding volume
        bytes.extend_from_slice(&1u32.to_le_bytes()); // kind 1 = box
        for value in [1.0f32, 2.0, 3.0] {
            bytes.extend_from_slice(&value.to_le_bytes()); // center
        }
        for value in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
            bytes.extend_from_slice(&value.to_le_bytes()); // axes
        }
        for value in [4.0f32, 5.0, 6.0] {
            bytes.extend_from_slice(&value.to_le_bytes()); // extent
        }

        for legacy_101 in [false, true] {
            let mut reader = Reader::new(&bytes);
            reader.legacy_101 = legacy_101;
            let block = parse_block(
                &mut reader,
                0,
                "NiCollisionData",
                false,
                legacy_101,
                false,
            )
            .unwrap();
            assert_eq!(reader.pos(), bytes.len());
            let Block::CollisionData(data) = block else {
                panic!("expected NiCollisionData");
            };
            assert_eq!(data.target, 7);
            assert_eq!(data.propagation, PropagationMode::OnFailure);
            assert_eq!(data.collision_mode, CollisionMode::UseAbv);
            let bv = data.bounding_volume.expect("authored box");
            assert_eq!(bv.kind, 1);
            let (center, axes, extent) = bv.box_bv.expect("box payload");
            assert_eq!((center.x, center.y, center.z), (1.0, 2.0, 3.0));
            assert_eq!((axes[0].x, axes[1].y, axes[2].z), (1.0, 1.0, 1.0));
            assert_eq!((extent.x, extent.y, extent.z), (4.0, 5.0, 6.0));
        }
    }
}
