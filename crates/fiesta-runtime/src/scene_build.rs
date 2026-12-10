//! NIF scene-part construction (F3.10).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::math::Affine2;
use bevy::prelude::*;
use fiesta_nif::{AvObject, Block, BoundingVolume, GeometryData, Nif, TriGeom};

use crate::block_ref;
use crate::map_animation::{
    FloatTrack, MapAlphaAnimation, MapAnimations, MapColorAnimation, MapFlipAnimation, MapMorph,
    MapUvAnimation, MaterialColorField, NodeAnimation, Point3Track, UvAuthored,
};
use crate::material::{
    AuthoredMaterial, MapDetail, MapDetailParams, MapMaterial, PBR_DEFAULT_REFLECTANCE, SlotUv,
};
use crate::mesh::{MeshBuilder, make_mesh};
use crate::render_state::RenderState;
use crate::scene_graph::*;
use crate::shader_dispatch::{
    resolve_shader_decision, ShaderBlend as ShaderBlendDecision, ShaderDecision,
};
use crate::skin;
use crate::skin::{SkinPart, build_skeleton, build_skin_part_from, skin_positions};
use crate::texture::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CollisionVolume {
    pub min: Vec3,
    pub max: Vec3,
    pub mode: fiesta_nif::CollisionMode,
    pub propagation: fiesta_nif::PropagationMode,
    /// Present for `USE_OBB` volumes whose authored box survived the world
    /// transform as an oriented box.
    pub obb: Option<Obb>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obb {
    pub center: Vec3,
    pub axes: [Vec3; 3],
    pub extent: Vec3,
}

impl CollisionVolume {
    /// Converts an authored-root-space volume into Bevy world space through
    /// the NIF-P11.0 frame API. `CollisionWorld` uses this at the gameplay
    /// boundary; the scene collection itself stays authored.
    pub fn to_bevy(self) -> Self {
        let corners = [
            Vec3::new(self.min.x, self.min.y, self.min.z),
            Vec3::new(self.max.x, self.min.y, self.min.z),
            Vec3::new(self.min.x, self.max.y, self.min.z),
            Vec3::new(self.max.x, self.max.y, self.min.z),
            Vec3::new(self.min.x, self.min.y, self.max.z),
            Vec3::new(self.max.x, self.min.y, self.max.z),
            Vec3::new(self.min.x, self.max.y, self.max.z),
            Vec3::new(self.max.x, self.max.y, self.max.z),
        ];
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for corner in corners {
            let bevy = crate::frame::GbVec3::from_array(corner.to_array()).to_bevy_point();
            min = min.min(bevy);
            max = max.max(bevy);
        }
        let obb = self.obb.map(|obb| Obb {
            center: crate::frame::GbVec3::from_array(obb.center.to_array()).to_bevy_point(),
            axes: obb.axes.map(|axis| {
                crate::frame::GbVec3::from_array(axis.to_array()).to_bevy_direction()
            }),
            extent: obb.extent,
        });
        Self {
            min,
            max,
            obb,
            ..self
        }
    }
}

/// A `NiCollisionData` mode whose collision shape has no faithful consumer.
/// The volume is not collected and the caller can surface the typed reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollisionError {
    TriangleMesh { target: usize },
    NiBound { target: usize },
    UnknownMode { target: usize, mode: u32 },
    NoBoundingVolume { target: usize },
    ObbShape { target: usize },
    ObbBounds { target: usize },
    ObbTransform { target: usize },
    HalfSpace { target: usize },
}

#[derive(Clone, Debug, Default)]
pub struct CollisionCollection {
    pub volumes: Vec<CollisionVolume>,
    pub errors: Vec<CollisionError>,
    pub skips: CollisionSkips,
    /// `USE_OBB` blocks without an authored BV whose volume was derived from
    /// the target geometry's authored bounds.
    pub derived_obb: usize,
}

/// Counted, non-error collision decisions. The compiler cannot reach these
/// through `continue` without a trace.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CollisionSkips {
    /// Blocks without an authored bounding volume. `USE_OBB` may still derive
    /// a volume from the target bounds; the count records the authored gap.
    pub no_bounding_volume: usize,
    pub missing_world: usize,
    pub disabled: usize,
    pub no_test: usize,
    pub half_space: usize,
}

/// Always-on scene-build decisions that would otherwise be silent. Counts are
/// deterministic per file; per-part detail stays behind the trace envs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SceneBuildCounters {
    pub lod_skips: usize,
    pub culled: usize,
    pub no_parent_world: usize,
    pub template_fallbacks: usize,
    pub unknown_mode_fallbacks: usize,
    /// Authored-shader names/slots that produced a typed fallback.
    pub shader_fallbacks: usize,
    /// Authored texture descriptions whose decode/load failed. Counted so
    /// a missing non-base slot (detail/dark/gloss/glow/…) is visible in
    /// the summary instead of silently falling back to neutral.
    pub texture_load_failures: usize,
}

impl SceneBuildCounters {
    /// Add another build's decisions. A map aggregates one entry per unique
    /// NIF, so instanced placements do not multiply the counts.
    pub fn accumulate(&mut self, other: &Self) {
        self.lod_skips += other.lod_skips;
        self.culled += other.culled;
        self.no_parent_world += other.no_parent_world;
        self.template_fallbacks += other.template_fallbacks;
        self.unknown_mode_fallbacks += other.unknown_mode_fallbacks;
        self.shader_fallbacks += other.shader_fallbacks;
        self.texture_load_failures += other.texture_load_failures;
    }
}

#[derive(Clone)]
pub struct CachedPart {
    pub name: String,
    pub mesh: Handle<Mesh>,
    pub material: Handle<MapMaterial>,
    pub parent_world: Mat4,
    pub node: usize,
    pub shape: usize,
    /// Authored depth-first scene order, used for sort-adjust subtrees.
    pub order: usize,
    pub base_positions: Vec<[f32; 3]>,
    pub base_normals: Vec<[f32; 3]>,
    /// `(NiLODNode group, authored child level)`.
    pub lod: Option<(usize, usize)>,
    pub skin: Option<SkinPart>,
    /// `NiAVObject.flags & 0x0001` (APP_CULLED): spawn hidden unless the
    /// runtime or a visibility controller shows it.
    pub culled: bool,
    /// Authored `Line` shader shape: spawn a normal-expansion outline hull.
    pub outline: bool,
    pub local_min: Vec3,
    pub local_max: Vec3,
    /// Authored-shader decision this part's material was built from.
    pub shader: ShaderDecision,
}

pub type CachedNif = (
    Vec<CachedPart>,
    Option<Arc<NodeAnimation>>,
    CollisionCollection,
);

/// One CPU-side scene description produced by [`prepare_scene`].
///
/// It owns built meshes, decoded images and material descriptors with image
/// indices instead of Bevy handles. It has no `Assets`, `Commands`, `World` or
/// `Entity` access, is `Send + 'static` and can be built on a worker thread.
#[derive(Default)]
pub struct ScenePlan {
    pub meshes: Vec<Mesh>,
    pub images: Vec<Image>,
    pub materials: Vec<MaterialPlan>,
    pub parts: Vec<PlanPart>,
    pub morphs: Vec<PlanMorph>,
    pub uvs: Vec<PlanUvAnimation>,
    pub flips: Vec<PlanFlipAnimation>,
    pub alphas: Vec<PlanAlphaAnimation>,
    pub colors: Vec<PlanColorAnimation>,
    pub animation: Option<Arc<NodeAnimation>>,
    pub collision: CollisionCollection,
    pub counters: SceneBuildCounters,
    /// Authored shader roles resolved by the dispatch decision, in first-seen
    /// order. SHADER-008 consumes this instead of rescanning NIF names.
    pub shader_roles: Vec<crate::shader_library::ShaderRole>,
}

/// Material values with image indices. [`apply_scene`] resolves the indices to
/// `Handle<Image>` and inserts the resulting `MapMaterial`.
#[derive(Clone)]
pub struct MaterialPlan {
    pub base_texture: Option<u32>,
    pub base_color: Color,
    pub emissive: LinearRgba,
    pub uv_transform: Affine2,
    pub unlit: bool,
    pub fog_enabled: bool,
    pub metallic: f32,
    pub perceptual_roughness: f32,
    pub reflectance: f32,
    pub alpha_mode: AlphaMode,
    pub detail_texture: Option<u32>,
    pub dark_texture: Option<u32>,
    pub gloss_texture: Option<u32>,
    pub glow_texture: Option<u32>,
    pub bump_texture: Option<u32>,
    pub decal_textures: [Option<u32>; 4],
    pub shader_textures: [Option<u32>; 3],
    pub effect_texture: Option<u32>,
    /// `Glass` environment cube and rainbow strip. The cube is a separate
    /// image from the 2D face-0 fallback in `shader_textures`.
    pub env_cube_texture: Option<u32>,
    pub rainbow_texture: Option<u32>,
    /// Authored global toon ramp for `NsPgToonExtraData` shapes.
    pub toon_ramp_texture: Option<u32>,
    pub params: MapDetailParams,
    pub render_state: RenderState,
    /// Typed authored-shader decision this material was built from.
    pub shader: ShaderDecision,
}

/// [`CachedPart`] with plan indices instead of asset handles.
#[derive(Clone)]
pub struct PlanPart {
    pub name: String,
    pub mesh: u32,
    pub material: u32,
    pub parent_world: Mat4,
    pub node: usize,
    pub shape: usize,
    pub order: usize,
    pub base_positions: Vec<[f32; 3]>,
    pub base_normals: Vec<[f32; 3]>,
    pub lod: Option<(usize, usize)>,
    pub skin: Option<SkinPart>,
    pub culled: bool,
    pub outline: bool,
    pub local_min: Vec3,
    pub local_max: Vec3,
}

pub struct PlanMorph {
    pub mesh: u32,
    pub base_positions: Vec<[f32; 3]>,
    pub targets: Vec<Vec<[f32; 3]>>,
    pub tracks: Vec<FloatTrack>,
}

#[derive(Clone)]
pub struct PlanUvAnimation {
    pub material: u32,
    pub slot: u32,
    pub shader_map: bool,
    pub operation: u32,
    pub track: FloatTrack,
    pub authored: UvAuthored,
}

#[derive(Clone)]
pub struct PlanFlipAnimation {
    pub material: u32,
    pub slot: u32,
    pub sources: Vec<Option<u32>>,
    pub track: FloatTrack,
}

#[derive(Clone)]
pub struct PlanAlphaAnimation {
    pub material: u32,
    pub track: FloatTrack,
}

#[derive(Clone)]
pub struct PlanColorAnimation {
    pub material: u32,
    pub field: MaterialColorField,
    pub track: Point3Track,
}

/// Flags for one scene preparation. `bone_lod_level` selects a
/// `NiBoneLODController` level; `runtime_lod` keeps every authored range-LOD
/// child and tags it for runtime selection.
#[derive(Clone, Copy, Debug, Default)]
pub struct SceneBuildOptions {
    pub lit: bool,
    pub water: bool,
    pub sky: bool,
    pub bone_lod_level: Option<usize>,
    pub runtime_lod: bool,
}

/// Inserts a prepared plan into Bevy and resolves every plan index to a handle.
///
/// This is the only scene-build step that touches `Assets`; it performs no NIF
/// parsing, mesh construction or texture decode.
pub fn apply_scene(
    plan: ScenePlan,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
) -> CachedNif {
    let image_handles: Vec<Handle<Image>> = plan
        .images
        .into_iter()
        .map(|image| images.add(image))
        .collect();
    let resolve_image = |index: Option<u32>| {
        index.map(|index| {
            image_handles
                .get(index as usize)
                .cloned()
                .unwrap_or_default()
        })
    };
    let shader_decisions: Vec<ShaderDecision> = plan
        .materials
        .iter()
        .map(|material| material.shader.clone())
        .collect();
    let material_handles: Vec<Handle<MapMaterial>> = plan
        .materials
        .into_iter()
        .map(|material| {
            let decals = material.decal_textures.map(&resolve_image);
            let shaders = material.shader_textures.map(&resolve_image);
            materials.add(MapMaterial {
                base: StandardMaterial {
                    base_color_texture: resolve_image(material.base_texture),
                    base_color: material.base_color,
                    emissive: material.emissive,
                    uv_transform: material.uv_transform,
                    unlit: material.unlit,
                    fog_enabled: material.fog_enabled,
                    metallic: material.metallic,
                    perceptual_roughness: material.perceptual_roughness,
                    reflectance: material.reflectance,
                    alpha_mode: material.alpha_mode,
                    cull_mode: None,
                    ..default()
                },
                extension: MapDetail {
                    detail_texture: resolve_image(material.detail_texture),
                    dark_texture: resolve_image(material.dark_texture),
                    gloss_texture: resolve_image(material.gloss_texture),
                    glow_texture: resolve_image(material.glow_texture),
                    bump_texture: resolve_image(material.bump_texture),
                    decal0_texture: decals[0].clone(),
                    decal1_texture: decals[1].clone(),
                    decal2_texture: decals[2].clone(),
                    decal3_texture: decals[3].clone(),
                    shader0_texture: shaders[0].clone(),
                    shader1_texture: shaders[1].clone(),
                    shader2_texture: shaders[2].clone(),
                    effect_texture: resolve_image(material.effect_texture),
                    env_cube_texture: resolve_image(material.env_cube_texture),
                    rainbow_texture: resolve_image(material.rainbow_texture),
                    toon_ramp_texture: resolve_image(material.toon_ramp_texture),
                    params: material.params,
                    render_state: material.render_state,
                },
            })
        })
        .collect();
    let mesh_handles: Vec<Handle<Mesh>> = plan
        .meshes
        .into_iter()
        .map(|mesh| meshes.add(mesh))
        .collect();
    let resolve_mesh = |index: u32| {
        mesh_handles
            .get(index as usize)
            .cloned()
            .unwrap_or_default()
    };
    let resolve_material = |index: u32| {
        material_handles
            .get(index as usize)
            .cloned()
            .unwrap_or_default()
    };

    for morph in plan.morphs {
        animations.morphs.push(MapMorph {
            mesh: resolve_mesh(morph.mesh),
            base_positions: morph.base_positions,
            targets: morph.targets,
            tracks: morph.tracks,
        });
    }
    for uv in plan.uvs {
        animations.uvs.push(MapUvAnimation {
            material: resolve_material(uv.material),
            slot: uv.slot,
            shader_map: uv.shader_map,
            operation: uv.operation,
            track: uv.track,
            authored: uv.authored,
        });
    }
    for flip in plan.flips {
        animations.flips.push(MapFlipAnimation {
            material: resolve_material(flip.material),
            slot: flip.slot,
            sources: flip.sources.into_iter().map(&resolve_image).collect(),
            track: flip.track,
        });
    }
    for alpha in plan.alphas {
        animations.alphas.push(MapAlphaAnimation {
            material: resolve_material(alpha.material),
            track: alpha.track,
        });
    }
    for color in plan.colors {
        animations.colors.push(MapColorAnimation {
            material: resolve_material(color.material),
            field: color.field,
            track: color.track,
        });
    }
    let parts = plan
        .parts
        .into_iter()
        .map(|part| CachedPart {
            name: part.name,
            mesh: resolve_mesh(part.mesh),
            material: resolve_material(part.material),
            parent_world: part.parent_world,
            node: part.node,
            shape: part.shape,
            order: part.order,
            base_positions: part.base_positions,
            base_normals: part.base_normals,
            lod: part.lod,
            skin: part.skin,
            culled: part.culled,
            outline: part.outline,
            local_min: part.local_min,
            local_max: part.local_max,
            shader: shader_decisions[part.material as usize].clone(),
        })
        .collect();
    (parts, plan.animation, plan.collision)
}

pub use crate::material::srgb_channel_to_linear;

pub fn vertex_colors(geom: &GeometryData) -> Option<Vec<[f32; 4]>> {
    if geom.colors.len() != geom.vertices.len() {
        return None;
    }
    Some(
        geom.colors
            .iter()
            .map(|color| {
                [
                    srgb_channel_to_linear(color.r),
                    srgb_channel_to_linear(color.g),
                    srgb_channel_to_linear(color.b),
                    color.a,
                ]
            })
            .collect(),
    )
}

pub fn position_bounds(positions: &[[f32; 3]]) -> (Vec3, Vec3) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for position in positions {
        let point = Vec3::from_array(*position);
        min = min.min(point);
        max = max.max(point);
    }
    (min, max)
}

pub fn vertex_color_mode_props(nif: &Nif, props: &[i32]) -> Option<u32> {
    for &prop in props {
        if let Some(Block::VertexColor(color)) = block_ref(nif, prop) {
            return Some(color.vertex_mode);
        }
    }
    None
}

pub fn vertex_color_mode_block(nif: &Nif, index: usize) -> Option<u32> {
    match nif.blocks.get(index)? {
        Block::TriShape(geom) => vertex_color_mode_props(nif, &geom.av.properties),
        Block::TriStrips(geom) => vertex_color_mode_props(nif, &geom.av.properties),
        _ => None,
    }
}

pub fn collect_subtree(nif: &Nif, index: usize, out: &mut HashSet<usize>) {
    if !out.insert(index) {
        return;
    }
    if let Some(Block::Node(node)) = nif.blocks.get(index) {
        for &child in &node.children {
            if child >= 0 {
                collect_subtree(nif, child as usize, out);
            }
        }
    }
}

fn authored_order(nif: &Nif) -> HashMap<usize, usize> {
    fn visit(nif: &Nif, index: usize, order: &mut HashMap<usize, usize>, next: &mut usize) {
        order.entry(index).or_insert(*next);
        *next += 1;
        if let Some((_, children)) = nif.blocks.get(index).and_then(node_parts) {
            for &child in children {
                if child >= 0 {
                    visit(nif, child as usize, order, next);
                }
            }
        }
    }
    let mut order = HashMap::new();
    let mut next = 0;
    let roots: Vec<usize> = if nif.roots.is_empty() {
        (!nif.blocks.is_empty()).then_some(0).into_iter().collect()
    } else {
        nif.roots
            .iter()
            .filter(|&&root| root >= 0)
            .map(|&root| root as usize)
            .collect()
    };
    for root in roots {
        visit(nif, root, &mut order, &mut next);
    }
    order
}

pub fn lod_skip_set(nif: &Nif) -> HashSet<usize> {
    let mut skip = HashSet::new();
    for block in &nif.blocks {
        if let Block::LodNode(lod) = block {
            // Fiesta names LODs _00 (highest) through _02 (lowest); the last
            // child is the high-detail mesh.
            let keep = lod.node.children.len().saturating_sub(1);
            for (i, &child) in lod.node.children.iter().enumerate() {
                if i != keep && child >= 0 {
                    collect_subtree(nif, child as usize, &mut skip);
                }
            }
        }
    }
    skip
}

pub fn collect_worlds(
    nif: &Nif,
    index: usize,
    parent: Mat4,
    inherited_vertex_mode: Option<u32>,
    skip: &HashSet<usize>,
    worlds: &mut [Option<Mat4>],
    vertex_modes: &mut [Option<u32>],
) {
    if skip.contains(&index) {
        return;
    }
    let Some(block) = nif.blocks.get(index) else {
        return;
    };
    match block {
        Block::Node(node) => visit_node(
            nif,
            node,
            index,
            parent,
            inherited_vertex_mode,
            skip,
            worlds,
            vertex_modes,
        ),
        Block::BillboardNode(node) => visit_node(
            nif,
            &node.node,
            index,
            parent,
            inherited_vertex_mode,
            skip,
            worlds,
            vertex_modes,
        ),
        Block::LodNode(node) => visit_node(
            nif,
            &node.node,
            index,
            parent,
            inherited_vertex_mode,
            skip,
            worlds,
            vertex_modes,
        ),
        Block::SortAdjustNode(node) => visit_node(
            nif,
            &node.node,
            index,
            parent,
            inherited_vertex_mode,
            skip,
            worlds,
            vertex_modes,
        ),
        Block::TriShape(_) | Block::TriStrips(_) => {
            worlds[index] = Some(parent);
            vertex_modes[index] = vertex_color_mode_block(nif, index).or(inherited_vertex_mode);
        }
        _ => {}
    }
}

pub fn build_nif_parts(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    lit: bool,
    water: bool,
    sky: bool,
) -> CachedNif {
    build_nif_parts_with_bone_lod(
        meshes, materials, images, animations, nif, nif_path, roots, lit, water, sky, None, false,
    )
}

/// Builds every authored range-LOD child and tags each part with its group and
/// level; the caller switches visibility from [`crate::nif_query::LodSelection`].
#[allow(clippy::too_many_arguments)]
pub fn build_nif_parts_runtime_lod(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    lit: bool,
    water: bool,
    sky: bool,
) -> CachedNif {
    build_nif_parts_with_bone_lod(
        meshes, materials, images, animations, nif, nif_path, roots, lit, water, sky, None, true,
    )
}

/// `build_nif_parts` with an explicit `NiBoneLODController` level. `None`
/// keeps the authored default level; a runtime may pass a level chosen from
/// distance with [`crate::nif_query::BoneLod::level_for_distance`].
#[allow(clippy::too_many_arguments)]
pub fn build_nif_parts_with_bone_lod(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    animations: &mut MapAnimations,
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    lit: bool,
    water: bool,
    sky: bool,
    bone_lod_level: Option<usize>,
    runtime_lod: bool,
) -> CachedNif {
    let plan = prepare_scene_with_options(
        nif,
        nif_path,
        roots,
        SceneBuildOptions {
            lit,
            water,
            sky,
            bone_lod_level,
            runtime_lod,
        },
    );
    apply_scene(plan, meshes, materials, images, animations)
}

/// Pure CPU-side scene preparation. Builds meshes, decodes images and creates
/// material descriptors, but never touches Bevy `Assets`, `Commands`, `World`
/// or `Entity`. The result is `Send + 'static`.
pub fn prepare_scene(
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    lit: bool,
    water: bool,
    sky: bool,
) -> ScenePlan {
    prepare_scene_with_options(
        nif,
        nif_path,
        roots,
        SceneBuildOptions {
            lit,
            water,
            sky,
            ..Default::default()
        },
    )
}

/// Decodes one texture into the plan's image list, deduplicated by
/// [`TextureRef`]. This is the CPU-side counterpart of
/// [`crate::texture::load_texture_cached`].
fn load_texture_plan_cached(
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    cache: &mut HashMap<TextureRef, u32>,
    images: &mut Vec<Image>,
    texture: &TextureRef,
) -> Option<u32> {
    if let Some(&index) = cache.get(texture) {
        return Some(index);
    }
    let image = load_texture(nif, nif_path, roots, texture)?;
    let index = images.len() as u32;
    images.push(image);
    cache.insert(texture.clone(), index);
    Some(index)
}

/// Detail-map modulation (`APPLY_MODULATE`): `factor = offset +
/// detail * gain` in linear space, neutral at detail 0.5 when gain is 2.
/// The previous 0.5/1.0 pair compressed the authored atlas shading
/// (measured on the charselect terrace, 2026-12-10); the current
/// -0.2/2.4 pair is the user's panel calibration from the same date,
/// still a `VISUAL_SIGNOFF_OPEN` calibration. Env overrides exist for
/// the tuning captures only.
fn detail_formula() -> (f32, f32) {
    let parse = |key: &str, fallback: f32| {
        std::env::var(key)
            .ok()
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| value.is_finite())
            .unwrap_or(fallback)
    };
    (
        parse("FIESTA_DETAIL_OFFSET", -0.2),
        parse("FIESTA_DETAIL_GAIN", 2.4),
    )
}

fn load_texture_desc_plan(
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    cache: &mut HashMap<TextureRef, u32>,
    images: &mut Vec<Image>,
    desc: Option<&fiesta_nif::TexDesc>,
    label: &str,
    failures: &mut usize,
) -> Option<u32> {
    let desc = desc?;
    let trace = label == "detail" && std::env::var_os("FIESTA_DETAIL_TRACE").is_some();
    let Some(texture) = texture_from_desc(nif, desc) else {
        *failures += 1;
        if trace {
            eprintln!(
                "detail-trace: slot=detail desc source={} UNRESOLVED (texture_from_desc=None)",
                desc.source
            );
        }
        return None;
    };
    let loaded = load_texture_plan_cached(nif, nif_path, roots, cache, images, &texture);
    if trace {
        let name = match &texture {
            TextureRef::External { name, .. }
            | TextureRef::Internal { name, .. }
            | TextureRef::Cube { name, .. } => name.as_str(),
        };
        match loaded {
            Some(index) => {
                let size = images[index as usize].texture_descriptor.size;
                eprintln!(
                    "detail-trace: slot=detail name={} {}x{} loaded",
                    name, size.width, size.height
                );
            }
            None => eprintln!("detail-trace: slot=detail name={} LOAD_FAILED", name),
        }
    }
    if loaded.is_none() {
        *failures += 1;
    }
    loaded
}

/// Authored two-texture blend selected by the geometry shader name and its
/// `Texture1Index`/`Texture2Index`/`AlphaBlendMapIndex`/`DetailIndex`
/// integer extras. The indices address shader-map slots 0..2.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ShaderBlend {
    mode: u32,
    texture1: u32,
    texture2: u32,
    alpha: u32,
    detail: u32,
}

fn blend_from_decision(decision: &ShaderDecision) -> ShaderBlend {
    match decision.blend {
        ShaderBlendDecision::Alpha(slots) => ShaderBlend {
            mode: MapDetailParams::BLEND_ALPHA_TEXTURE,
            texture1: slots.texture1,
            texture2: slots.texture2,
            alpha: slots.alpha,
            detail: 0,
        },
        ShaderBlendDecision::VertexAlpha(slots) => ShaderBlend {
            mode: MapDetailParams::BLEND_VERTEX_ALPHA,
            texture1: slots.texture1,
            texture2: slots.texture2,
            alpha: 0,
            detail: slots.detail,
        },
        ShaderBlendDecision::Terrain { slots, no_lighting } => ShaderBlend {
            mode: if no_lighting {
                MapDetailParams::TERRAIN_BASE
            } else {
                MapDetailParams::TERRAIN_ALPHA
            },
            texture1: slots.texture1,
            texture2: 0,
            alpha: slots.alpha,
            detail: 0,
        },
        ShaderBlendDecision::None => ShaderBlend::default(),
    }
}

fn integer_extras(nif: &fiesta_nif::Nif, refs: &[i32]) -> Vec<(String, u32)> {
    refs.iter()
        .filter_map(|&reference| match block_ref(nif, reference) {
            Some(Block::IntegerExtra(extra)) => Some((extra.name.clone(), extra.value)),
            _ => None,
        })
        .collect()
}

fn float_extras(nif: &fiesta_nif::Nif, refs: &[i32]) -> Vec<(String, f32)> {
    refs.iter()
        .filter_map(|&reference| match block_ref(nif, reference) {
            Some(Block::FloatExtra(extra)) => Some((extra.name.clone(), extra.value)),
            _ => None,
        })
        .collect()
}

fn color_extras(nif: &fiesta_nif::Nif, refs: &[i32]) -> Vec<(String, [f32; 4])> {
    refs.iter()
        .filter_map(|&reference| match block_ref(nif, reference) {
            Some(Block::ColorExtra(extra)) => Some((
                extra.name.clone(),
                [
                    extra.color.r,
                    extra.color.g,
                    extra.color.b,
                    extra.color.a,
                ],
            )),
            _ => None,
        })
        .collect()
}

/// Load the client's global toon ramp (`ressystem/CarToonShade.bmp`). It is
/// an authored system texture, not a per-shape map. A missing file leaves the
/// toon materials on the normal map path; the registry keeps the typed gap.
fn load_toon_ramp(roots: &[PathBuf], images: &mut Vec<Image>) -> Option<u32> {
    for root in roots {
        let path = root.join("ressystem/CarToonShade.bmp");
        let Some(mut image) = crate::texture::load_image(&path) else {
            continue;
        };
        crate::texture::apply_sampler(&mut image, 0, 2);
        println!("toon ramp: {}", path.display());
        let index = images.len() as u32;
        images.push(image);
        return Some(index);
    }
    None
}

/// [`prepare_scene`] with explicit LOD options.
pub fn prepare_scene_with_options(
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    options: SceneBuildOptions,
) -> ScenePlan {
    let SceneBuildOptions {
        lit,
        water: _,
        sky,
        bone_lod_level,
        runtime_lod,
    } = options;
    let mut plan = ScenePlan::default();
    let mut shader_roles = Vec::new();
    let skip = if runtime_lod {
        HashSet::new()
    } else {
        lod_skip_set(nif)
    };
    let mut counters = SceneBuildCounters {
        lod_skips: if runtime_lod { 0 } else { skip.len() },
        ..Default::default()
    };
    let graph = build_node_graph(nif);
    let lod_map = crate::nif_query::lod_shape_map(nif);
    let authored_order = authored_order(nif);
    let bone_lod = crate::nif_query::BoneLod::from_nif(nif);
    let bone_lod_level = bone_lod_level
        .or_else(|| bone_lod.as_ref().map(|lod| lod.default_level))
        .unwrap_or(0);
    let texture_effect = crate::texture_effect::load_texture_effect(nif, nif_path, roots);
    if std::env::var_os("NIF_TRACE_SHADER_EXTRAS").is_some() {
        for entry in crate::nif_extras::shader_extra_trace(nif) {
            println!(
                "shader_extra library={} shader={}",
                entry.library, entry.shader
            );
            for field in &entry.fields {
                println!("  +{:#04x} {:<3} {}", field.offset, field.kind, field.value);
            }
        }
    }
    if std::env::var_os("NIF_TRACE_TEXTURE_EFFECTS").is_some() {
        for entry in crate::texture_effect::texture_effect_trace(nif) {
            println!(
                "texture_effect coord={} type={} filter={} clamp={} plane={:?}/{} affected={} supported={} reason={}",
                entry.coord_gen,
                entry.texture_type,
                entry.filtering,
                entry.clamping,
                entry.plane,
                entry.plane_enable,
                entry.affected_nodes,
                entry.supported,
                entry.reason
            );
        }
    }
    let effect_texture = texture_effect.as_ref().map(|effect| {
        let index = plan.images.len() as u32;
        plan.images.push(effect.image.clone());
        index
    });
    let effect_projection = texture_effect
        .as_ref()
        .map(|effect| effect.projection)
        .unwrap_or_else(|| MapDetailParams::default().effect_projection);
    let has_skins = nif.blocks.iter().any(|block| match block {
        Block::TriShape(geom) | Block::TriStrips(geom) => geom.skin >= 0,
        _ => false,
    });
    let skeleton = has_skins.then(|| build_skeleton(nif));
    let audit_placements = std::env::var_os("NIF_AUDIT_PLACEMENTS").is_some();
    let mut texture_handles: HashMap<TextureRef, u32> = HashMap::new();
    let mut out = Vec::new();
    let mut morph_controllers = HashMap::new();
    let mut uv_controllers: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut flip_controllers: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut alpha_controllers = HashMap::new();
    let mut color_controllers: HashMap<usize, Vec<usize>> = HashMap::new();
    for (controller_index, block) in nif.blocks.iter().enumerate() {
        match block {
            Block::GeomMorpherController(controller) if controller.base.target >= 0 => {
                morph_controllers.insert(controller.base.target as usize, controller_index);
            }
            Block::TextureTransformController(controller) if controller.base.target >= 0 => {
                uv_controllers
                    .entry(controller.base.target as usize)
                    .or_default()
                    .push(controller_index);
            }
            Block::FlipController(controller) if controller.base.target >= 0 => {
                flip_controllers
                    .entry(controller.base.target as usize)
                    .or_default()
                    .push(controller_index);
            }
            Block::AlphaController(controller) if controller.base.target >= 0 => {
                alpha_controllers.insert(controller.base.target as usize, controller_index);
            }
            Block::MaterialColorController(controller) if controller.base.target >= 0 => {
                color_controllers
                    .entry(controller.base.target as usize)
                    .or_default()
                    .push(controller_index);
            }
            _ => {}
        }
    }
    let mut worlds = vec![None; nif.blocks.len()];
    let mut vertex_modes = vec![None; nif.blocks.len()];
    if !nif.blocks.is_empty() {
        collect_worlds(
            nif,
            0,
            Mat4::IDENTITY,
            None,
            &skip,
            &mut worlds,
            &mut vertex_modes,
        );
    }

    for (index, block) in nif.blocks.iter().enumerate() {
        if skip.contains(&index) {
            if std::env::var_os("NIF_TRACE_SKIP_PARTS").is_some() {
                eprintln!("skip part {index}: LOD/visibility skip");
            }
            continue;
        }
        if let Block::TriShape(geom) | Block::TriStrips(geom) = block {
            if geom.av.flags & 0x0001 != 0 {
                counters.culled += 1;
                if std::env::var_os("NIF_TRACE_SKIP_PARTS").is_some() {
                    eprintln!(
                        "build part {index} {}: APP_CULLED (spawned hidden)",
                        geom.av.base.name
                    );
                }
            }
        }

        let (geom, geometry, triangles_ref, strips_ref) = match block {
            Block::TriShape(geom) => {
                let Some(Block::TriShapeData(data)) = block_ref(nif, geom.data) else {
                    continue;
                };
                (geom, &data.geom, Some(data.triangles.as_slice()), None)
            }
            Block::TriStrips(geom) => {
                let Some(Block::TriStripsData(data)) = block_ref(nif, geom.data) else {
                    continue;
                };
                (
                    geom,
                    &data.geom,
                    None,
                    Some((data.strip_lengths.as_slice(), data.points.as_slice())),
                )
            }
            _ => continue,
        };

        let mut builder = MeshBuilder::default();
        let skinned_geometry = geom.skin >= 0;
        let base = builder.add_geometry(geometry, &geom.av, !skinned_geometry);
        if skinned_geometry && std::env::var_os("NIF_TRACE_BOUNDS").is_some() {
            if let Some((min, max)) = builder.bounds() {
                println!(
                    "skin bounds {}: min=({:.1},{:.1},{:.1}) max=({:.1},{:.1},{:.1}) geom_t=({:.1},{:.1},{:.1})",
                    geom.av.base.name,
                    min.x,
                    min.y,
                    min.z,
                    max.x,
                    max.y,
                    max.z,
                    geom.av.translation.x,
                    geom.av.translation.y,
                    geom.av.translation.z
                );
            }
        }
        if let Some(tris) = triangles_ref {
            builder.add_triangles(base, tris);
        } else if let Some((lengths, points)) = strips_ref {
            builder.add_strips(base, lengths, points);
        }

        let MeshBuilder {
            positions,
            normals,
            uvs,
            uvs1,
            indices,
        } = builder;

        if positions.is_empty() {
            continue;
        }

        let vertex_count = positions.len();
        let mut normals = normals;
        if normals.len() != vertex_count {
            normals = vec![[0.0, 0.0, 1.0]; vertex_count];
        }
        let mut uvs = uvs;
        if uvs.len() != vertex_count {
            uvs = vec![[0.0, 0.0]; vertex_count];
        }
        let mut uvs1 = uvs1;
        if uvs1.len() != vertex_count {
            uvs1 = uvs.clone();
        }

        let texturing = find_texturing(nif, geom);
        if std::env::var_os("NIF_TRACE_TEXTURES").is_some() {
            if let Some(texturing) = texturing {
                for entry in crate::texture::texture_slot_trace(nif, texturing) {
                    println!(
                        "texture slot={} kind={} texture={} uv_set={} clamp={} filter={} transform={:?} translation={:?}",
                        entry.slot,
                        entry.kind,
                        entry.texture,
                        entry.uv_set,
                        entry.clamp_mode,
                        entry.filter_mode,
                        entry.matrix,
                        entry.translation
                    );
                }
            }
        }
        let base_desc = find_authored_base_texture_desc(nif, geom);
        let detail_desc = find_detail_texture_desc(nif, geom);
        let slot_desc = |slot: TextureSlot| {
            texturing
                .and_then(|texturing| texture_slot_desc(texturing, slot))
                .filter(|desc| texture_from_desc(nif, desc).is_some())
        };
        let dark_desc = slot_desc(TextureSlot::Dark);
        let gloss_desc = slot_desc(TextureSlot::Gloss);
        let glow_desc = slot_desc(TextureSlot::Glow);
        let bump_desc = slot_desc(TextureSlot::Bump);
        let decal_descs = [
            slot_desc(TextureSlot::Decal(0)),
            slot_desc(TextureSlot::Decal(1)),
            slot_desc(TextureSlot::Decal(2)),
            slot_desc(TextureSlot::Decal(3)),
        ];
        // Shader map 0 is a dedicated channel. Fiesta ground and water meshes
        // without a base map keep their colour there; it is not routed
        // through the base descriptor. Toon ramps are sampled by NdotL,
        // ordinary shader maps go through the authored apply mode.
        let shader_descs = [0usize, 1, 2].map(|index| {
            texturing
                .and_then(|texturing| texturing.shader_textures.get(index))
                .and_then(|shader| shader.texture.as_ref())
                .filter(|desc| texture_from_desc(nif, desc).is_some())
        });
        let bump_matrix = texturing
            .map(|texturing| texturing.bump_matrix)
            .unwrap_or([1.0, 0.0, 0.0, 1.0]);
        let slot_affines = [
            slot_affine(base_desc),
            slot_affine(dark_desc),
            slot_affine(detail_desc),
            slot_affine(gloss_desc),
            slot_affine(glow_desc),
            bump_affine(bump_desc, bump_matrix),
            slot_affine(decal_descs[0]),
            slot_affine(decal_descs[1]),
            slot_affine(decal_descs[2]),
            slot_affine(decal_descs[3]),
            slot_affine(shader_descs[0]),
            slot_affine(shader_descs[1]),
            slot_affine(shader_descs[2]),
        ];
        let slot_uv = [
            SlotUv::from_affine(slot_affines[0], slot_uv_set(base_desc)),
            SlotUv::from_affine(slot_affines[1], slot_uv_set(dark_desc)),
            SlotUv::from_affine(slot_affines[2], slot_uv_set(detail_desc)),
            SlotUv::from_affine(slot_affines[3], slot_uv_set(gloss_desc)),
            SlotUv::from_affine(slot_affines[4], slot_uv_set(glow_desc)),
            SlotUv::from_affine(slot_affines[5], slot_uv_set(bump_desc)),
            SlotUv::from_affine(slot_affines[6], slot_uv_set(decal_descs[0])),
            SlotUv::from_affine(slot_affines[7], slot_uv_set(decal_descs[1])),
            SlotUv::from_affine(slot_affines[8], slot_uv_set(decal_descs[2])),
            SlotUv::from_affine(slot_affines[9], slot_uv_set(decal_descs[3])),
            SlotUv::from_affine(slot_affines[10], slot_uv_set(shader_descs[0])),
            SlotUv::from_affine(slot_affines[11], slot_uv_set(shader_descs[1])),
            SlotUv::from_affine(slot_affines[12], slot_uv_set(shader_descs[2])),
        ];
        let authored_uv = UvAuthored {
            base: slot_affines[0],
            detail: slot_affines[2],
            slots: slot_affines,
        };
        let base_texture = load_texture_desc_plan(
            nif,
            nif_path,
            roots,
            &mut texture_handles,
            &mut plan.images,
            base_desc,
            "base",
            &mut counters.texture_load_failures,
        );
        let detail_texture = load_texture_desc_plan(
            nif,
            nif_path,
            roots,
            &mut texture_handles,
            &mut plan.images,
            detail_desc,
            "detail",
            &mut counters.texture_load_failures,
        );
        let dark_texture = load_texture_desc_plan(
            nif,
            nif_path,
            roots,
            &mut texture_handles,
            &mut plan.images,
            dark_desc,
            "dark",
            &mut counters.texture_load_failures,
        );
        let gloss_texture = load_texture_desc_plan(
            nif,
            nif_path,
            roots,
            &mut texture_handles,
            &mut plan.images,
            gloss_desc,
            "gloss",
            &mut counters.texture_load_failures,
        );
        let glow_texture = load_texture_desc_plan(
            nif,
            nif_path,
            roots,
            &mut texture_handles,
            &mut plan.images,
            glow_desc,
            "glow",
            &mut counters.texture_load_failures,
        );
        let bump_texture = load_texture_desc_plan(
            nif,
            nif_path,
            roots,
            &mut texture_handles,
            &mut plan.images,
            bump_desc,
            "bump",
            &mut counters.texture_load_failures,
        );
        let decal_textures = decal_descs.map(|desc| {
            load_texture_desc_plan(
                nif,
                nif_path,
                roots,
                &mut texture_handles,
                &mut plan.images,
                desc,
                "decal",
                &mut counters.texture_load_failures,
            )
        });
        let shader_textures = shader_descs.map(|desc| {
            load_texture_desc_plan(
                nif,
                nif_path,
                roots,
                &mut texture_handles,
                &mut plan.images,
                desc,
                "shader",
                &mut counters.texture_load_failures,
            )
        });
        let shader_name = geom.shader.as_ref().map(|(name, _)| name.as_str());
        let extras = integer_extras(nif, &geom.av.base.extra_data);
        let toon_marker = crate::nif_extras::has_toon_marker(nif, index);
        let toon_extra = crate::nif_extras::shader_extra(nif, index)
            .is_some_and(crate::nif_extras::is_toon_shader);
        let decision = resolve_shader_decision(
            shader_name,
            &extras,
            [
                shader_textures[0].is_some(),
                shader_textures[1].is_some(),
                shader_textures[2].is_some(),
            ],
            toon_marker,
            toon_extra,
        );
        if let Some(role) = decision.role {
            if !shader_roles.contains(&role) {
                shader_roles.push(role);
            }
        }
        if decision.fallback.is_some() {
            counters.shader_fallbacks += 1;
        }
        let blend = blend_from_decision(&decision);
        if std::env::var_os("NIF_TRACE_SHADER_BLEND").is_some()
            && (shader_name.is_some() || !extras.is_empty())
        {
            println!(
                "shader_decision {} name={:?} role={:?} target={:?} fallback={:?} blend_mode={} t1={} t2={} alpha={} detail={}",
                nif_path.display(),
                decision.authored_name,
                decision.role,
                decision.target,
                decision.reason(),
                blend.mode,
                blend.texture1,
                blend.texture2,
                blend.alpha,
                blend.detail
            );
        }
        let glass_shader = decision.glass;
        let line_shader = decision.line;
        let floats = float_extras(nif, &geom.av.base.extra_data);
        let colors = color_extras(nif, &geom.av.base.extra_data);
        let read_float = |key: &str, fallback: f32| {
            floats
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(key))
                .map(|(_, value)| *value)
                .unwrap_or(fallback)
        };
        let read_int = |key: &str, fallback: u32| {
            extras
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(key))
                .map(|(_, value)| *value)
                .unwrap_or(fallback)
        };
        let env_index = read_int("EnvMapIndex", 0) as usize;
        let rainbow_index = read_int("RainbowMapIndex", 1) as usize;
        let env_cube_texture = if glass_shader {
            shader_descs
                .get(env_index)
                .copied()
                .flatten()
                .and_then(|desc| crate::texture::texture_from_desc(nif, desc))
                .and_then(|texture| {
                    crate::texture::load_cube_texture(nif, nif_path, roots, &texture)
                })
                .map(|image| {
                    let index = plan.images.len() as u32;
                    plan.images.push(image);
                    index
                })
        } else {
            None
        };
        let rainbow_texture = if glass_shader {
            shader_textures.get(rainbow_index).copied().flatten()
        } else {
            None
        };
        let glass_base = colors
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case("baseColor"))
            .map(|(_, value)| *value)
            .unwrap_or([1.0, 1.0, 1.0, 1.0]);
        let glass_scales = Vec4::new(
            read_float("refractionScale", 1.0),
            read_float("reflectionScale", 1.0),
            read_float("indexOfRefractionRatio", 1.14),
            read_float("ambient", 0.2),
        );
        let glass_rainbow = Vec4::new(
            read_float("rainbowSpread", 0.18),
            read_float("rainbowScale", 0.2),
            0.0,
            0.0,
        );
        let toon_ramp_texture = if decision.toon {
            // The ramp lives in the authored shader-map slot the shape
            // selected (`ToonRampIndex` for skinning shapes, slot 0 for the
            // `NsPgToon*` name path); marker-only toon shapes keep the
            // shared authored ramp, which is also the fallback when the
            // selected slot is unbound.
            let from_slot = decision.toon_ramp_indexed
                || decision.role == Some(crate::shader_library::ShaderRole::Toon);
            let slot_texture = if from_slot {
                let slot = decision.toon_ramp_slot as usize;
                shader_textures.get(slot).copied().flatten()
            } else {
                None
            };
            slot_texture.or_else(|| load_toon_ramp(roots, &mut plan.images))
        } else {
            None
        };
        if std::env::var_os("NIF_TRACE_GLASS").is_some() && glass_shader {
            println!(
                "glass {} env_index={} env_cube={} rainbow_index={} rainbow={} base={:?} scales={:?} rainbow=({}, {})",
                nif_path.display(),
                env_index,
                env_cube_texture.is_some(),
                rainbow_index,
                rainbow_texture.is_some(),
                glass_base,
                glass_scales,
                glass_rainbow.x,
                glass_rainbow.y,
            );
        }
        if std::env::var_os("NIF_TRACE_TOON").is_some() && decision.toon {
            println!(
                "toon {} role={:?} marker={} ramp={}",
                nif_path.display(),
                decision.role,
                decision.toon,
                toon_ramp_texture.is_some(),
            );
        }

        let base_uv_set = base_desc.map(|desc| desc.uv_set).unwrap_or(0);
        let detail_uv_set = detail_desc.map(|desc| desc.uv_set).unwrap_or(0);
        if base_uv_set != 0 {
            println!("base texture uses UV{base_uv_set}: {}", nif_path.display());
        }
        let has_base = base_texture.is_some();
        let has_detail = detail_texture.is_some();
        let mut texture_flags = 0u32;
        if dark_texture.is_some() {
            texture_flags |= MapDetailParams::TEXTURE_DARK;
        }
        if gloss_texture.is_some() {
            texture_flags |= MapDetailParams::TEXTURE_GLOSS;
        }
        if glow_texture.is_some() {
            texture_flags |= MapDetailParams::TEXTURE_GLOW;
        }
        if bump_texture.is_some() {
            texture_flags |= MapDetailParams::TEXTURE_BUMP;
        }
        let decal_bits = [
            MapDetailParams::TEXTURE_DECAL0,
            MapDetailParams::TEXTURE_DECAL1,
            MapDetailParams::TEXTURE_DECAL2,
            MapDetailParams::TEXTURE_DECAL3,
        ];
        for (bit, image) in decal_bits.iter().zip(&decal_textures) {
            if image.is_some() {
                texture_flags |= *bit;
            }
        }
        let shader_bits = [
            MapDetailParams::TEXTURE_SHADER0,
            MapDetailParams::TEXTURE_SHADER1,
            MapDetailParams::TEXTURE_SHADER2,
        ];
        for (bit, image) in shader_bits.iter().zip(&shader_textures) {
            if image.is_some() {
                texture_flags |= *bit;
            }
        }
        if shader_textures[0].is_some() && base_desc.is_none() {
            texture_flags |= MapDetailParams::TEXTURE_BASE_FROM_SHADER;
        }
        if effect_texture.is_some() {
            texture_flags |= MapDetailParams::TEXTURE_EFFECT;
        }
        texture_flags |= (texturing
            .map(|texturing| texturing.apply_mode)
            .unwrap_or(2)
            .min(0xF))
            << MapDetailParams::APPLY_MODE_SHIFT;
        if blend.mode != MapDetailParams::BLEND_NONE {
            // The two-texture blend replaces the base composition; the dark
            // slot is not part of the authored alpha shader.
            texture_flags &= !MapDetailParams::TEXTURE_DARK;
        }
        let decal_count = decal_textures
            .iter()
            .filter(|image| image.is_some())
            .count() as u32;
        let shader_count = shader_textures
            .iter()
            .filter(|image| image.is_some())
            .count() as u32;

        let vertex_mode = vertex_color_mode_props(nif, &geom.av.properties).or(vertex_modes[index]);
        let use_vertex_colors = vertex_mode.map(|mode| mode != 0).unwrap_or(true);
        let vertex_color_values = vertex_colors(geometry);
        let has_vertex_colors = use_vertex_colors && vertex_color_values.is_some();
        let colors = if use_vertex_colors {
            vertex_color_values.unwrap_or_else(|| vec![[1.0, 1.0, 1.0, 1.0]; vertex_count])
        } else {
            vec![[1.0, 1.0, 1.0, 1.0]; vertex_count]
        };
        let color_first = colors.first().copied().unwrap_or([0.0; 4]);
        let uv_first = uvs.first().copied().unwrap_or([0.0, 0.0]);
        let uv_last = uvs.last().copied().unwrap_or([0.0, 0.0]);
        let morph_base_positions = morph_controllers
            .contains_key(&index)
            .then(|| positions.clone());
        let base_positions = positions.clone();
        let base_normals = normals.clone();
        let skin = skeleton.as_ref().and_then(|_| {
            let skin_instance = bone_lod
                .as_ref()
                .and_then(|lod| lod.skin_instance(bone_lod_level, index as i32))
                .unwrap_or(geom.skin);
            build_skin_part_from(nif, skin_instance, vertex_count, &geom.av.base.name)
        });
        let (local_min, local_max) = if audit_placements {
            match (skin.as_ref(), skeleton.as_ref()) {
                (Some(skin), Some(skeleton)) => {
                    let (bind_positions, _) =
                        skin_positions(skin, &skeleton.worlds, &base_positions, &base_normals);
                    position_bounds(&bind_positions)
                }
                _ => position_bounds(&base_positions),
            }
        } else {
            (Vec3::ZERO, Vec3::ZERO)
        };
        let mut mesh = make_mesh(positions, normals, uvs, indices);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uvs1);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);

        let material = find_material(nif, geom);
        let legacy_lighting = material.is_some() && !sky && lit;
        let authored = material
            .map(|material| AuthoredMaterial::from_nif(material, legacy_lighting))
            .unwrap_or_else(AuthoredMaterial::fallback);
        // Gamebryo properties are inherited down the node chain; the shape's
        // own list wins over its ancestors. Depth/stencil/vertex-colour state
        // must follow the same rule as the geometry.
        let mut render_properties = Vec::new();
        let mut ancestors = Vec::new();
        let mut cursor = graph.parents.get(index).copied().flatten();
        while let Some(node) = cursor {
            ancestors.push(node);
            cursor = graph.parents.get(node).copied().flatten();
        }
        for &node in ancestors.iter().rev() {
            if let Some(Block::Node(value)) = nif.blocks.get(node) {
                render_properties.extend_from_slice(&value.av.properties);
            }
        }
        render_properties.extend_from_slice(&geom.av.properties);
        let render_state = RenderState::from_properties(nif, &render_properties);
        if std::env::var_os("NIF_TRACE_RENDER_STATE").is_some() {
            let name = format!(
                "{}#{}",
                nif_path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("nif"),
                index
            );
            println!("{}", render_state.trace(&name));
        }
        let material_color = if has_vertex_colors {
            Color::WHITE
        } else {
            authored.diffuse
        };
        let alpha_mode = render_state.alpha_mode();

        if std::env::var_os("NIF_TRACE_SANCTUARY").is_some()
            && nif_path
                .file_name()
                .map(|name| name.eq_ignore_ascii_case("sanctuary.nif"))
                .unwrap_or(false)
        {
            let source_name = |desc: Option<&fiesta_nif::TexDesc>| {
                desc.and_then(|desc| match block_ref(nif, desc.source) {
                    Some(Block::SourceTexture(source)) => Some(source.file_name.clone()),
                    _ => None,
                })
            };
            println!(
                "sanctuary {}: base={:?} loaded={} detail={:?} loaded={} uv0={:?}..{:?} colors={} use={} mode={:?} first_color={:?} material={:?}",
                geom.av.base.name,
                source_name(base_desc),
                has_base,
                source_name(detail_desc),
                has_detail,
                uv_first,
                uv_last,
                vertex_count,
                use_vertex_colors,
                vertex_mode,
                color_first,
                material_color
            );
        }

        let detail_matrix = authored_uv.detail.matrix2.to_cols_array();
        let emissive_lighting = render_state
            .vertex_color
            .is_some_and(|vertex| vertex.lighting_mode == 0);
        let plan_material = plan.materials.len() as u32;
        plan.materials.push(MaterialPlan {
            base_texture,
            base_color: material_color,
            emissive: authored.emissive,
            uv_transform: authored_uv.base,
            unlit: !lit || sky || emissive_lighting,
            fog_enabled: render_state.fog_enabled.unwrap_or(!sky),
            // Authored materials use the legacy ambient/specular terms in
            // `map_detail.wesl`. Disable Bevy's dielectric specular and
            // indirect ambient so they are not counted twice.
            metallic: 0.0,
            perceptual_roughness: authored.perceptual_roughness,
            reflectance: if legacy_lighting {
                0.0
            } else {
                PBR_DEFAULT_REFLECTANCE
            },
            alpha_mode,
            detail_texture,
            dark_texture,
            gloss_texture,
            glow_texture,
            bump_texture,
            decal_textures,
            shader_textures,
            effect_texture,
            env_cube_texture,
            rainbow_texture,
            toon_ramp_texture,
            shader: decision.clone(),
            params: MapDetailParams {
                detail_strength: if has_detail
                    && blend.mode == MapDetailParams::BLEND_NONE
                {
                    1.0
                } else {
                    0.0
                },
                detail_uv_set: detail_uv_set.min(1),
                detail_offset: detail_formula().0,
                detail_gain: detail_formula().1,
                // Raw-space detail modulation (see map_detail.wesl);
                // FIESTA_DETAIL_RAW=0 falls back to the linear form.
                _padding: Vec2::new(
                    match std::env::var("FIESTA_DETAIL_RAW").as_deref() {
                        Ok("0") => 0.0,
                        _ => 1.0,
                    },
                    0.0,
                ),
                detail_uv_matrix: Vec4::from_array(detail_matrix),
                detail_uv_translation: authored_uv.detail.translation,
                ambient_color: authored.ambient,
                specular_color: authored.specular,
                emissive_color: authored.emissive_color,
                texture_params: Vec4::new(
                    texturing
                        .map(|texturing| texturing.bump_luma_scale)
                        .unwrap_or(1.0),
                    texturing
                        .map(|texturing| texturing.bump_luma_offset)
                        .unwrap_or(0.0),
                    1.0,
                    if decision.toon {
                        1.0
                    } else {
                        0.0
                    },
                ),
                render_flags: render_state.shader_flags(),
                alpha_test_function: render_state
                    .alpha_test
                    .map(|test| test.function)
                    .unwrap_or(8),
                alpha_test_reference: render_state
                    .alpha_test
                    .map(|test| test.reference)
                    .unwrap_or(0.0),
                texture_flags,
                decal_count,
                shader_count,
                blend_mode: blend.mode,
                blend_texture1: blend.texture1,
                blend_texture2: blend.texture2,
                blend_alpha: blend.alpha,
                blend_detail: blend.detail,
                slot_uv,
                effect_params: texture_effect
                    .as_ref()
                    .map(|effect| effect.params())
                    .unwrap_or(Vec4::ZERO),
                effect_projection,
                effect_translation: texture_effect
                    .as_ref()
                    .map(|effect| effect.translation)
                    .unwrap_or(Vec4::ZERO),
                effect_plane: texture_effect
                    .as_ref()
                    .map(|effect| effect.plane)
                    .unwrap_or(Vec4::ZERO),
                glass_base_color: if glass_shader {
                    Vec4::new(glass_base[0], glass_base[1], glass_base[2], 1.0)
                } else {
                    Vec4::new(1.0, 1.0, 1.0, 0.0)
                },
                glass_scales,
                glass_rainbow,
                ..Default::default()
            },
            render_state,
        });

        let Some(parent_world) = worlds[index] else {
            counters.no_parent_world += 1;
            if std::env::var_os("NIF_TRACE_SKIP_PARTS").is_some() {
                eprintln!("skip part {} {}: no parent world", index, geom.av.base.name);
            }
            continue;
        };
        if std::env::var_os("NIF_SKIN_CHECK").is_some() && geom.skin >= 0 {
            if let Some(skeleton) = skeleton.as_ref() {
                skin::check_skin_bind(
                    nif,
                    geom,
                    skeleton,
                    parent_world * av_matrix(&geom.av),
                    &format!("{}:{}", nif_path.display(), geom.av.base.name),
                );
            }
        }
        let mesh_index = plan.meshes.len() as u32;
        plan.meshes.push(mesh);

        if let Some(base_positions) = morph_base_positions {
            if let Some(&controller_index) = morph_controllers.get(&index) {
                if let Some(Block::GeomMorpherController(controller)) =
                    nif.blocks.get(controller_index)
                {
                    if let Some((base_positions, targets, tracks)) =
                        build_morph_data(nif, controller, &base_positions, geometry, &geom.av)
                    {
                        plan.morphs.push(PlanMorph {
                            mesh: mesh_index,
                            base_positions,
                            targets,
                            tracks,
                        });
                    }
                }
            }
        }

        if let Some(property_index) = find_texturing_index(nif, geom) {
            if let Some(controller_indices) = uv_controllers.get(&property_index) {
                for &controller_index in controller_indices {
                    if let Some(Block::TextureTransformController(controller)) =
                        nif.blocks.get(controller_index)
                    {
                        if let Some(track) = FloatTrack::from_interpolator(
                            nif,
                            controller.interpolator,
                            &controller.base,
                        ) {
                            plan.uvs.push(PlanUvAnimation {
                                material: plan_material,
                                slot: controller.texture_slot,
                                shader_map: controller.shader_map,
                                operation: controller.operation,
                                track,
                                authored: authored_uv,
                            });
                        }
                    }
                }
            }
        }

        if let Some(property_index) = find_texturing_index(nif, geom) {
            if let Some(controller_indices) = flip_controllers.get(&property_index) {
                for &controller_index in controller_indices {
                    let Some(Block::FlipController(controller)) = nif.blocks.get(controller_index)
                    else {
                        continue;
                    };
                    let Some(slot) = TextureSlot::from_index(controller.texture_slot) else {
                        continue;
                    };
                    let Some(desc) =
                        texturing.and_then(|texturing| texture_slot_desc(texturing, slot))
                    else {
                        continue;
                    };
                    let Some(track) = FloatTrack::from_interpolator(
                        nif,
                        controller.interpolator,
                        &controller.base,
                    ) else {
                        continue;
                    };
                    let sources: Vec<Option<u32>> = controller
                        .sources
                        .iter()
                        .map(|&source_ref| {
                            texture_ref_from_source(
                                nif,
                                source_ref,
                                desc.clamp_mode,
                                desc.filter_mode,
                            )
                            .and_then(|texture| {
                                load_texture_plan_cached(
                                    nif,
                                    nif_path,
                                    roots,
                                    &mut texture_handles,
                                    &mut plan.images,
                                    &texture,
                                )
                            })
                        })
                        .collect();
                    if sources.iter().all(|source| source.is_none()) {
                        continue;
                    }
                    plan.flips.push(PlanFlipAnimation {
                        material: plan_material,
                        slot: controller.texture_slot,
                        sources,
                        track,
                    });
                }
            }
        }

        if let Some(material_index) = find_material_index(nif, geom) {
            if let Some(&controller_index) = alpha_controllers.get(&material_index) {
                if let Some(Block::AlphaController(controller)) = nif.blocks.get(controller_index) {
                    if let Some(track) = FloatTrack::from_interpolator(
                        nif,
                        controller.interpolator,
                        &controller.base,
                    ) {
                        plan.alphas.push(PlanAlphaAnimation {
                            material: plan_material,
                            track,
                        });
                    }
                }
            }
            if let Some(controller_indices) = color_controllers.get(&material_index) {
                for &controller_index in controller_indices {
                    let Some(Block::MaterialColorController(controller)) =
                        nif.blocks.get(controller_index)
                    else {
                        continue;
                    };
                    let Some(field) = MaterialColorField::from_raw(controller.target_color) else {
                        continue;
                    };
                    if let Some(track) = Point3Track::from_interpolator(
                        nif,
                        controller.interpolator,
                        &controller.base,
                    ) {
                        plan.colors.push(PlanColorAnimation {
                            material: plan_material,
                            field,
                            track,
                        });
                    }
                }
            }
        }

        out.push(PlanPart {
            name: geom.av.base.name.clone(),
            mesh: mesh_index,
            material: plan_material,
            parent_world,
            node: graph.parents.get(index).copied().flatten().unwrap_or(0),
            shape: index,
            order: authored_order.get(&index).copied().unwrap_or(index),
            base_positions,
            base_normals,
            lod: lod_map.get(&index).copied(),
            skin,
            culled: crate::nif_query::effective_hidden(nif, &graph.parents, index),
            outline: line_shader,
            local_min,
            local_max,
        });
        if std::env::var_os("NIF_TRACE_PARTS").is_some() {
            let bounds = out
                .last()
                .map(|part| position_bounds(&part.base_positions))
                .unwrap_or((Vec3::ZERO, Vec3::ZERO));
            println!(
                "part {index} {} node={} t=({:.1},{:.1},{:.1}) local_min=({:.1},{:.1},{:.1}) local_max=({:.1},{:.1},{:.1})",
                geom.av.base.name,
                graph.parents.get(index).copied().flatten().unwrap_or(0),
                parent_world.w_axis.x,
                parent_world.w_axis.y,
                parent_world.w_axis.z,
                bounds.0.x,
                bounds.0.y,
                bounds.0.z,
                bounds.1.x,
                bounds.1.y,
                bounds.1.z
            );
        }
    }

    let animation = build_node_animation(nif, nif_path, graph).map(Arc::new);
    if std::env::var_os("NIF_SKIN_CHECK").is_some() {
        if let (Some(animation), Some(skeleton)) = (&animation, &skeleton) {
            let worlds = animation.worlds(0.0);
            let mut max = 0.0f32;
            for part in &out {
                if let Some(skin) = &part.skin {
                    for &bone in &skin.bones {
                        if let (Some(world), Some(bind)) =
                            (worlds.get(bone), skeleton.bind_world.get(bone))
                        {
                            max = max.max(skin::identity_deviation(&(*world * bind.inverse())));
                        }
                    }
                }
            }
            println!("animation bind {}: max={max:.6}", nif_path.display());
            let worlds2 = animation.worlds(2.0);
            let mut rows = Vec::new();
            for part in &out {
                if let Some(skin) = &part.skin {
                    for &bone in &skin.bones {
                        if let (Some(world), Some(bind)) =
                            (worlds2.get(bone), skeleton.bind_world.get(bone))
                        {
                            let name = skeleton
                                .name_to_node
                                .iter()
                                .find(|&(_, &node)| node == bone)
                                .map(|(name, _)| name.as_str())
                                .unwrap_or("?");
                            rows.push((skin::identity_deviation(&(*world * bind.inverse())), name));
                        }
                    }
                }
            }
            rows.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (deviation, name) in rows.iter().take(6) {
                println!("  bone {name}: t2_deviation={deviation:.4}");
            }
        }
    }
    out.sort_by_key(|part| part.order);
    let volumes = collect_collision_volumes(nif, &worlds);
    ScenePlan {
        meshes: plan.meshes,
        images: plan.images,
        materials: plan.materials,
        parts: out,
        morphs: plan.morphs,
        uvs: plan.uvs,
        flips: plan.flips,
        alphas: plan.alphas,
        colors: plan.colors,
        animation,
        collision: volumes,
        counters,
        shader_roles,
    }
}

pub fn visit_node(
    nif: &Nif,
    node: &fiesta_nif::Node,
    index: usize,
    parent: Mat4,
    inherited_vertex_mode: Option<u32>,
    skip: &HashSet<usize>,
    worlds: &mut [Option<Mat4>],
    vertex_modes: &mut [Option<u32>],
) {
    let world = parent * av_matrix(&node.av);
    worlds[index] = Some(world);
    let vertex_mode = vertex_color_mode_props(nif, &node.av.properties).or(inherited_vertex_mode);
    vertex_modes[index] = vertex_mode;
    for &child in &node.children {
        if child < 0 {
            continue;
        }
        let child = child as usize;
        if skip.contains(&child) {
            continue;
        }
        match nif.blocks.get(child) {
            Some(Block::TriShape(_) | Block::TriStrips(_)) => {
                worlds[child] = Some(world);
                vertex_modes[child] = vertex_color_mode_block(nif, child).or(vertex_mode);
            }
            _ => collect_worlds(nif, child, world, vertex_mode, skip, worlds, vertex_modes),
        }
    }
}

/// Morph targets and tracks without an asset handle. Shared by the plan
/// builder and [`build_morph_animation`].
pub fn build_morph_data(
    nif: &Nif,
    controller: &fiesta_nif::GeomMorpherController,
    base_positions: &[[f32; 3]],
    geometry: &GeometryData,
    av: &AvObject,
) -> Option<(Vec<[f32; 3]>, Vec<Vec<[f32; 3]>>, Vec<FloatTrack>)> {
    let Some(Block::MorphData(data)) = block_ref(nif, controller.data) else {
        return None;
    };
    if geometry.vertices.len() < base_positions.len() {
        return None;
    }

    let mut targets = Vec::new();
    for morph in &data.morphs {
        if morph.vectors.len() < base_positions.len() {
            continue;
        }
        let mut target = Vec::with_capacity(base_positions.len());
        for (i, vector) in morph.vectors.iter().take(base_positions.len()).enumerate() {
            let delta = if data.relative_targets != 0 {
                *vector
            } else {
                let base = geometry.vertices[i];
                fiesta_nif::Vec3 {
                    x: vector.x - base.x,
                    y: vector.y - base.y,
                    z: vector.z - base.z,
                }
            };
            target.push(transform_vector(av, delta));
        }
        targets.push(target);
    }

    let tracks: Vec<FloatTrack> = controller
        .interpolators
        .iter()
        .map(|&interpolator| {
            FloatTrack::from_interpolator(nif, interpolator, &controller.base).unwrap_or_default()
        })
        .collect();
    let count = targets.len().min(tracks.len());
    if count == 0 {
        return None;
    }
    targets.truncate(count);
    let tracks = tracks.into_iter().take(count).collect();

    Some((base_positions.to_vec(), targets, tracks))
}

pub fn build_morph_animation(
    nif: &Nif,
    controller: &fiesta_nif::GeomMorpherController,
    mesh: Handle<Mesh>,
    base_positions: &[[f32; 3]],
    geometry: &GeometryData,
    av: &AvObject,
) -> Option<MapMorph> {
    let (base_positions, targets, tracks) =
        build_morph_data(nif, controller, base_positions, geometry, av)?;
    Some(MapMorph {
        mesh,
        base_positions,
        targets,
        tracks,
    })
}

fn slot_affine(desc: Option<&fiesta_nif::TexDesc>) -> Affine2 {
    desc.map(tex_desc_transform).unwrap_or(Affine2::IDENTITY)
}

fn bump_affine(desc: Option<&fiesta_nif::TexDesc>, matrix: [f32; 4]) -> Affine2 {
    let Some(desc) = desc else {
        return Affine2::IDENTITY;
    };
    let bump = bevy::math::Mat2::from_cols_array(&matrix);
    let base = tex_desc_transform(desc);
    Affine2::from_mat2_translation(bump * base.matrix2, bump * base.translation)
}

fn slot_uv_set(desc: Option<&fiesta_nif::TexDesc>) -> u32 {
    desc.map(|desc| desc.uv_set).unwrap_or(0)
}

fn find_material<'a>(nif: &'a Nif, geom: &TriGeom) -> Option<&'a fiesta_nif::Material> {
    for &property in &geom.av.properties {
        if let Some(Block::Material(material)) = block_ref(nif, property) {
            return Some(material);
        }
    }
    None
}

pub fn find_material_index(nif: &Nif, geom: &TriGeom) -> Option<usize> {
    for &property in &geom.av.properties {
        if property >= 0 {
            if let Some(Block::Material(_)) = block_ref(nif, property) {
                return Some(property as usize);
            }
        }
    }
    None
}

impl Obb {
    pub fn contains(&self, point: Vec3) -> bool {
        let offset = point - self.center;
        (0..3).all(|axis| offset.dot(self.axes[axis]).abs() <= self.extent[axis] + 1.0e-6)
    }

    /// First crossing of the box expanded by `expand`, as `(t, point,
    /// outward normal)`. A segment starting strictly inside returns `None`;
    /// there is no surface entry and no degenerate zero normal.
    pub fn sweep(&self, from: Vec3, to: Vec3, expand: Vec3) -> Option<(f32, Vec3, Vec3)> {
        let offset = from - self.center;
        let inside = (0..3).all(|axis| {
            offset.dot(self.axes[axis]).abs() < self.extent[axis] + expand[axis].abs()
        });
        if inside {
            return None;
        }
        let direction = to - from;
        let mut enter = 0.0f32;
        let mut exit = 1.0f32;
        let mut normal = Vec3::ZERO;
        for axis in 0..3 {
            let origin = offset.dot(self.axes[axis]);
            let delta = direction.dot(self.axes[axis]);
            let half = self.extent[axis] + expand[axis].abs();
            if delta.abs() < 1.0e-9 {
                if origin < -half || origin > half {
                    return None;
                }
                continue;
            }
            let mut t0 = (-half - origin) / delta;
            let mut t1 = (half - origin) / delta;
            let mut axis_normal = -self.axes[axis];
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
                axis_normal = -axis_normal;
            }
            if t0 > enter {
                enter = t0;
                normal = axis_normal;
            }
            exit = exit.min(t1);
            if enter > exit {
                return None;
            }
        }
        if (0.0..=1.0).contains(&enter) {
            Some((enter, from + direction * enter, normal))
        } else {
            None
        }
    }
}

impl CollisionVolume {
    pub fn contains(&self, point: Vec3) -> bool {
        match self.mode {
            fiesta_nif::CollisionMode::UseAbv => {
                point.cmpge(self.min).all() && point.cmple(self.max).all()
            }
            fiesta_nif::CollisionMode::UseObb => self.obb.is_some_and(|obb| obb.contains(point)),
            _ => false,
        }
    }

    /// First surface crossing. A segment starting inside the expanded volume
    /// returns `None` instead of a zero-normal hit at `t = 0`.
    pub fn sweep(&self, from: Vec3, to: Vec3, expand: Vec3) -> Option<(f32, Vec3, Vec3)> {
        match self.mode {
            fiesta_nif::CollisionMode::UseAbv => sweep_aabb(self.min, self.max, from, to, expand),
            fiesta_nif::CollisionMode::UseObb => {
                self.obb.and_then(|obb| obb.sweep(from, to, expand))
            }
            _ => None,
        }
    }
}

fn sweep_aabb(
    min: Vec3,
    max: Vec3,
    from: Vec3,
    to: Vec3,
    expand: Vec3,
) -> Option<(f32, Vec3, Vec3)> {
    let inside = (0..3).all(|axis| {
        from[axis] > min[axis] - expand[axis] && from[axis] < max[axis] + expand[axis]
    });
    if inside {
        return None;
    }
    let direction = to - from;
    let mut enter = 0.0f32;
    let mut exit = 1.0f32;
    let mut normal = Vec3::ZERO;
    for axis in 0..3 {
        let origin = from[axis];
        let delta = direction[axis];
        let lower = min[axis] - expand[axis];
        let upper = max[axis] + expand[axis];
        if delta.abs() < 1.0e-9 {
            if origin < lower || origin > upper {
                return None;
            }
            continue;
        }
        let mut t0 = (lower - origin) / delta;
        let mut t1 = (upper - origin) / delta;
        let mut axis_normal = -Vec3::from_array([
            (axis == 0) as u8 as f32,
            (axis == 1) as u8 as f32,
            (axis == 2) as u8 as f32,
        ]);
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
            axis_normal = -axis_normal;
        }
        if t0 > enter {
            enter = t0;
            normal = axis_normal;
        }
        exit = exit.min(t1);
        if enter > exit {
            return None;
        }
    }
    if (0.0..=1.0).contains(&enter) {
        Some((enter, from + direction * enter, normal))
    } else {
        None
    }
}

/// Gameplay collision query over the authored scene volumes.
pub fn collision_at(volumes: &[CollisionVolume], point: Vec3) -> Option<usize> {
    volumes.iter().position(|volume| volume.contains(point))
}

/// First authored volume hit by a segment, with the entry point.
pub fn collision_sweep(volumes: &[CollisionVolume], from: Vec3, to: Vec3) -> Option<(usize, Vec3)> {
    let mut best: Option<(usize, f32, Vec3)> = None;
    for (index, volume) in volumes.iter().enumerate() {
        if let Some((enter, point, _)) = volume.sweep(from, to, Vec3::ZERO) {
            if best.map(|(_, t, _)| enter < t).unwrap_or(true) {
                best = Some((index, enter, point));
            }
        }
    }
    best.map(|(index, _, point)| (index, point))
}

/// Collects every `NiCollisionData` with a supported collision mode.
///
/// `USE_ABV` volumes become authored AABBs. `USE_OBB` keeps the authored
/// oriented box when one exists; without an authored BV the box is derived
/// from the target geometry's authored bounds. `NOTEST` is skipped, and every
/// other unsupported shape is a typed error instead of a silent skip.
/// Volumes live in the local space of `cd.target`; [`target_world`] brings
/// them into NIF root space, including the target's own `AvObject` transform.
pub fn collect_collision_volumes(nif: &Nif, worlds: &[Option<Mat4>]) -> CollisionCollection {
    let mut out = CollisionCollection::default();
    for block in &nif.blocks {
        let Block::CollisionData(cd) = block else {
            continue;
        };
        let target = cd.target.max(0) as usize;
        if cd.bounding_volume.is_none() {
            out.skips.no_bounding_volume += 1;
        }
        if crate::nif_extras::physics_props(nif, target).disable_collisions == Some(true) {
            out.skips.disabled += 1;
            continue;
        }
        let Some(world) = target_world(nif, worlds, target) else {
            out.skips.missing_world += 1;
            continue;
        };
        match cd.collision_mode {
            fiesta_nif::CollisionMode::NoTest => {
                out.skips.no_test += 1;
            }
            fiesta_nif::CollisionMode::UseAbv => match cd.bounding_volume.as_ref() {
                Some(bv) if contains_half_space(bv, 0) => {
                    out.skips.half_space += 1;
                    out.errors.push(CollisionError::HalfSpace { target });
                }
                Some(bv) => volume_aabb(bv, world, cd.propagation, &mut out.volumes, 0),
                None => out.errors.push(CollisionError::NoBoundingVolume { target }),
            },
            fiesta_nif::CollisionMode::UseObb => {
                let result = match cd.bounding_volume.as_ref() {
                    Some(bv) => volume_obb(bv, world, cd.propagation),
                    None => derived_obb(nif, target, world, cd.propagation).inspect(|_| {
                        out.derived_obb += 1;
                    }),
                };
                match result {
                    Ok(volume) => out.volumes.push(volume),
                    Err(ObbError::Shape) => {
                        if cd.bounding_volume.is_some() {
                            out.errors.push(CollisionError::ObbShape { target });
                        } else {
                            out.errors.push(CollisionError::ObbBounds { target });
                        }
                    }
                    Err(ObbError::Transform) => {
                        out.errors.push(CollisionError::ObbTransform { target })
                    }
                }
            }
            fiesta_nif::CollisionMode::UseTri => {
                out.errors.push(CollisionError::TriangleMesh { target })
            }
            fiesta_nif::CollisionMode::UseNiBound => {
                out.errors.push(CollisionError::NiBound { target })
            }
            fiesta_nif::CollisionMode::Unknown(mode) => out
                .errors
                .push(CollisionError::UnknownMode { target, mode }),
        }
    }
    out
}

/// A union containing a half-space cannot be represented as one AABB. The
/// whole block becomes a typed, counted error instead of dropping the child
/// through the empty-points path.
fn contains_half_space(bv: &BoundingVolume, depth: usize) -> bool {
    if depth > 8 {
        return true;
    }
    bv.kind == 5
        || bv
            .union_bv
            .iter()
            .any(|child| contains_half_space(child, depth + 1))
}

/// World matrix for a collision target in NIF root space.
///
/// `collect_worlds` stores a shape's parent world and applies the shape's own
/// `AvObject` later during part building. Collision must apply it here too, or
/// shapes with a non-identity local transform would query in the wrong space.
fn target_world(nif: &Nif, worlds: &[Option<Mat4>], target: usize) -> Option<Mat4> {
    let world = worlds.get(target).copied().flatten()?;
    match nif.blocks.get(target) {
        Some(Block::TriShape(geom)) | Some(Block::TriStrips(geom)) => {
            Some(world * av_matrix(&geom.av))
        }
        Some(Block::ParticleSystem(system)) => Some(world * av_matrix(&system.geom.av)),
        _ => Some(world),
    }
}

fn data_geometry<'a>(nif: &'a Nif, data: fiesta_nif::BlockRef) -> Option<&'a GeometryData> {
    match block_ref(nif, data)? {
        Block::TriShapeData(value) => Some(&value.geom),
        Block::TriStripsData(value) => Some(&value.geom),
        Block::PSysData(value) => Some(&value.geom),
        _ => None,
    }
}

fn target_local_bounds(nif: &Nif, target: usize) -> Option<(Vec3, Vec3)> {
    let geom = match nif.blocks.get(target)? {
        Block::TriShape(value) | Block::TriStrips(value) => data_geometry(nif, value.data)?,
        Block::ParticleSystem(value) => data_geometry(nif, value.geom.data)?,
        _ => return None,
    };
    if !geom.vertices.is_empty() {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for vertex in &geom.vertices {
            let point = nif_vec3(vertex);
            min = min.min(point);
            max = max.max(point);
        }
        return (min.is_finite() && max.is_finite()).then_some((min, max));
    }
    let radius = geom.bound_radius;
    if !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let center = nif_vec3(&geom.bound_center);
    Some((center - Vec3::splat(radius), center + Vec3::splat(radius)))
}

fn derived_obb(
    nif: &Nif,
    target: usize,
    world: Mat4,
    propagation: fiesta_nif::PropagationMode,
) -> Result<CollisionVolume, ObbError> {
    let (min, max) = target_local_bounds(nif, target).ok_or(ObbError::Shape)?;
    let center = (min + max) * 0.5;
    let extent = (max - min) * 0.5;
    obb_volume(
        center,
        [Vec3::X, Vec3::Y, Vec3::Z],
        extent,
        world,
        propagation,
    )
}

pub fn find_texturing_index(nif: &Nif, geom: &TriGeom) -> Option<usize> {
    for &property in &geom.av.properties {
        if property >= 0 {
            if let Some(Block::Texturing(_)) = block_ref(nif, property) {
                return Some(property as usize);
            }
        }
    }
    None
}

pub fn transform_vector(av: &AvObject, value: fiesta_nif::Vec3) -> [f32; 3] {
    let m = av.rotation.m;
    let scale = if av.scale.is_finite() && av.scale.abs() > 1e-8 {
        av.scale
    } else {
        1.0
    };
    let x = value.x * scale;
    let y = value.y * scale;
    let z = value.z * scale;
    [
        m[0] * x + m[1] * y + m[2] * z,
        m[3] * x + m[4] * y + m[5] * z,
        m[6] * x + m[7] * y + m[8] * z,
    ]
}

pub fn volume_aabb(
    bv: &BoundingVolume,
    world: Mat4,
    propagation: fiesta_nif::PropagationMode,
    out: &mut Vec<CollisionVolume>,
    depth: usize,
) {
    if depth > 8 {
        return;
    }
    let mut points: Vec<Vec3> = Vec::new();
    match bv.kind {
        0 => {
            if let Some((center, radius)) = &bv.sphere {
                let c = nif_vec3(center);
                for sx in [-*radius, *radius] {
                    for sy in [-*radius, *radius] {
                        for sz in [-*radius, *radius] {
                            points.push(c + Vec3::new(sx, sy, sz));
                        }
                    }
                }
            }
        }
        1 => {
            if let Some((center, axes, extent)) = &bv.box_bv {
                let c = nif_vec3(center);
                let ax = [nif_vec3(&axes[0]), nif_vec3(&axes[1]), nif_vec3(&axes[2])];
                for sx in [-1.0, 1.0] {
                    for sy in [-1.0, 1.0] {
                        for sz in [-1.0, 1.0] {
                            points.push(
                                c + ax[0] * extent.x * sx
                                    + ax[1] * extent.y * sy
                                    + ax[2] * extent.z * sz,
                            );
                        }
                    }
                }
            }
        }
        2 => {
            if let Some((center, origin, extent, radius)) = &bv.capsule {
                let c = nif_vec3(center);
                let axis = nif_vec3(origin).normalize_or_zero();
                if axis.length_squared() < 1.0e-8 {
                    // Degenerate authored axis: keep a counted, conservative
                    // box rather than silently dropping the capsule.
                    let d = extent + radius;
                    for sx in [-d, d] {
                        for sy in [-d, d] {
                            for sz in [-d, d] {
                                points.push(c + Vec3::new(sx, sy, sz));
                            }
                        }
                    }
                } else {
                    for end in [-1.0, 1.0] {
                        let endpoint = c + axis * *extent * end;
                        for sx in [-*radius, *radius] {
                            for sy in [-*radius, *radius] {
                                for sz in [-*radius, *radius] {
                                    points.push(endpoint + Vec3::new(sx, sy, sz));
                                }
                            }
                        }
                    }
                }
            }
        }
        4 => {
            for child in &bv.union_bv {
                volume_aabb(child, world, propagation, out, depth + 1);
            }
            return;
        }
        _ => {}
    }
    if points.is_empty() {
        return;
    }
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for point in points {
        let w = world.transform_point3(point);
        min = min.min(w);
        max = max.max(w);
    }
    out.push(CollisionVolume {
        min,
        max,
        mode: fiesta_nif::CollisionMode::UseAbv,
        propagation,
        obb: None,
    });
}

enum ObbError {
    Shape,
    Transform,
}

fn volume_obb(
    bv: &BoundingVolume,
    world: Mat4,
    propagation: fiesta_nif::PropagationMode,
) -> Result<CollisionVolume, ObbError> {
    if bv.kind != 1 {
        return Err(ObbError::Shape);
    }
    let Some((center, axes, extent)) = &bv.box_bv else {
        return Err(ObbError::Shape);
    };
    obb_volume(
        nif_vec3(center),
        [nif_vec3(&axes[0]), nif_vec3(&axes[1]), nif_vec3(&axes[2])],
        nif_vec3(extent),
        world,
        propagation,
    )
}

/// Builds an oriented box from authored local axes and extents. The world
/// transform is applied through the shared frame matrix, so both authored and
/// derived boxes use the same conversion.
fn obb_volume(
    center_local: Vec3,
    axes_local: [Vec3; 3],
    extent_local: Vec3,
    world: Mat4,
    propagation: fiesta_nif::PropagationMode,
) -> Result<CollisionVolume, ObbError> {
    let matrix = Mat3::from_mat4(world);
    let center_world = world.transform_point3(center_local);
    let mut axes_world = [Vec3::ZERO; 3];
    let mut extent_world = Vec3::ZERO;
    for axis in 0..3 {
        let transformed = matrix * axes_local[axis];
        let length = transformed.length();
        if length < 1.0e-8 || !length.is_finite() {
            return Err(ObbError::Transform);
        }
        axes_world[axis] = transformed / length;
        extent_world[axis] = extent_local[axis] * length;
    }
    for first in 0..3 {
        for second in (first + 1)..3 {
            if axes_world[first].dot(axes_world[second]).abs() > 1.0e-4 {
                return Err(ObbError::Transform);
            }
        }
    }
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for sx in [-1.0, 1.0] {
        for sy in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                let corner = center_world
                    + axes_world[0] * extent_world.x * sx
                    + axes_world[1] * extent_world.y * sy
                    + axes_world[2] * extent_world.z * sz;
                min = min.min(corner);
                max = max.max(corner);
            }
        }
    }
    Ok(CollisionVolume {
        min,
        max,
        mode: fiesta_nif::CollisionMode::UseObb,
        propagation,
        obb: Some(Obb {
            center: center_world,
            axes: axes_world,
            extent: extent_world,
        }),
    })
}

pub fn nif_vec3(v: &fiesta_nif::Vec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_counters_accumulate_per_unique_build() {
        let mut total = SceneBuildCounters::default();
        total.accumulate(&SceneBuildCounters {
            lod_skips: 2,
            culled: 3,
            no_parent_world: 1,
            template_fallbacks: 4,
            unknown_mode_fallbacks: 5,
            shader_fallbacks: 2,
            texture_load_failures: 7,
        });
        total.accumulate(&SceneBuildCounters {
            lod_skips: 1,
            ..SceneBuildCounters::default()
        });
        assert_eq!(total.lod_skips, 3);
        assert_eq!(total.culled, 3);
        assert_eq!(total.no_parent_world, 1);
        assert_eq!(total.template_fallbacks, 4);
        assert_eq!(total.unknown_mode_fallbacks, 5);
        assert_eq!(total.shader_fallbacks, 2);
        assert_eq!(total.texture_load_failures, 7);
    }

    fn volume(min: Vec3, max: Vec3) -> CollisionVolume {
        CollisionVolume {
            min,
            max,
            mode: fiesta_nif::CollisionMode::UseAbv,
            propagation: fiesta_nif::PropagationMode::OnSuccess,
            obb: None,
        }
    }

    #[test]
    fn authored_volume_answers_point_and_sweep_queries() {
        let volumes = vec![volume(
            Vec3::new(-1.0, -1.0, -1.0),
            Vec3::new(1.0, 1.0, 1.0),
        )];
        assert_eq!(collision_at(&volumes, Vec3::ZERO), Some(0));
        assert_eq!(collision_at(&volumes, Vec3::new(2.0, 0.0, 0.0)), None);
        let (index, point) = collision_sweep(
            &volumes,
            Vec3::new(-3.0, 0.0, 0.0),
            Vec3::new(3.0, 0.0, 0.0),
        )
        .expect("sweep hit");
        assert_eq!(index, 0);
        assert!((point.x + 1.0).abs() < 1.0e-5);
    }

    fn collision_fixture(disable: &str) -> Nif {
        let node = |name: &str, extra_data: Vec<i32>| {
            Block::Node(fiesta_nif::Node {
                av: fiesta_nif::AvObject {
                    base: fiesta_nif::ObjectNet {
                        name: name.to_string(),
                        extra_data,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                children: Vec::new(),
                effects: Vec::new(),
            })
        };
        let blocks = vec![
            node("prop", Vec::new()),
            node("collider", vec![3]),
            Block::CollisionData(fiesta_nif::CollisionData {
                target: 1,
                collision_mode: fiesta_nif::CollisionMode::UseAbv,
                propagation: fiesta_nif::PropagationMode::Never,
                bounding_volume: Some(fiesta_nif::BoundingVolume {
                    kind: 1,
                    box_bv: Some((
                        fiesta_nif::Vec3 {
                            x: 0.0,
                            y: 0.0,
                            z: 0.0,
                        },
                        [
                            fiesta_nif::Vec3 {
                                x: 1.0,
                                y: 0.0,
                                z: 0.0,
                            },
                            fiesta_nif::Vec3 {
                                x: 0.0,
                                y: 1.0,
                                z: 0.0,
                            },
                            fiesta_nif::Vec3 {
                                x: 0.0,
                                y: 0.0,
                                z: 1.0,
                            },
                        ],
                        fiesta_nif::Vec3 {
                            x: 1.0,
                            y: 1.0,
                            z: 1.0,
                        },
                    )),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            Block::StringExtra(fiesta_nif::StringExtra {
                name: "UserPropBuffer".to_string(),
                value: format!("Disable_Collisions = {disable}"),
            }),
        ];
        let count = blocks.len();
        Nif {
            header: fiesta_nif::NifHeader {
                magic: "Gamebryo File Format".to_string(),
                version: fiesta_nif::VERSION_20_0_0_4,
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

    fn mode_fixture(
        mode: fiesta_nif::CollisionMode,
        propagation: fiesta_nif::PropagationMode,
        axes: [fiesta_nif::Vec3; 3],
    ) -> Nif {
        let blocks = vec![
            Block::Node(fiesta_nif::Node::default()),
            Block::CollisionData(fiesta_nif::CollisionData {
                target: 0,
                collision_mode: mode,
                propagation,
                bounding_volume: Some(fiesta_nif::BoundingVolume {
                    kind: 1,
                    box_bv: Some((
                        fiesta_nif::Vec3 {
                            x: 0.0,
                            y: 0.0,
                            z: 0.0,
                        },
                        axes,
                        fiesta_nif::Vec3 {
                            x: 1.0,
                            y: 1.0,
                            z: 1.0,
                        },
                    )),
                    ..Default::default()
                }),
            }),
        ];
        let count = blocks.len();
        Nif {
            header: fiesta_nif::NifHeader {
                magic: "Gamebryo File Format".to_string(),
                version: fiesta_nif::VERSION_20_0_0_4,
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

    fn identity_axes() -> [fiesta_nif::Vec3; 3] {
        [
            fiesta_nif::Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            fiesta_nif::Vec3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            fiesta_nif::Vec3 {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
        ]
    }

    fn rotated_axes() -> [fiesta_nif::Vec3; 3] {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        [
            fiesta_nif::Vec3 {
                x: half,
                y: 0.0,
                z: -half,
            },
            fiesta_nif::Vec3 {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            fiesta_nif::Vec3 {
                x: half,
                y: 0.0,
                z: half,
            },
        ]
    }

    #[test]
    fn observed_collision_modes_answer_the_authored_query() {
        let worlds = vec![Some(Mat4::IDENTITY), Some(Mat4::IDENTITY)];
        let abv = collect_collision_volumes(
            &mode_fixture(
                fiesta_nif::CollisionMode::UseAbv,
                fiesta_nif::PropagationMode::Always,
                identity_axes(),
            ),
            &worlds,
        );
        assert!(abv.errors.is_empty());
        assert_eq!(abv.volumes.len(), 1);
        assert_eq!(abv.volumes[0].mode, fiesta_nif::CollisionMode::UseAbv);
        assert!(abv.volumes[0].contains(Vec3::new(1.0, 0.0, 1.0)));

        let obb = collect_collision_volumes(
            &mode_fixture(
                fiesta_nif::CollisionMode::UseObb,
                fiesta_nif::PropagationMode::Never,
                rotated_axes(),
            ),
            &worlds,
        );
        assert!(obb.errors.is_empty());
        assert_eq!(obb.volumes.len(), 1);
        assert_eq!(obb.volumes[0].mode, fiesta_nif::CollisionMode::UseObb);
        // The rotated unit box has an AABB reaching sqrt(2), but the corner
        // point lies outside the authored oriented box.
        assert!(obb.volumes[0].contains(Vec3::new(0.0, 0.0, 1.2)));
        assert!(!obb.volumes[0].contains(Vec3::new(1.0, 0.0, 1.0)));
        let (_, entry, normal) = obb.volumes[0]
            .sweep(
                Vec3::new(0.0, 0.0, -3.0),
                Vec3::new(0.0, 0.0, 3.0),
                Vec3::ZERO,
            )
            .expect("oriented volume sweep");
        assert!(entry.z < 0.0);
        assert!(normal.z < 0.0);

        let no_test = collect_collision_volumes(
            &mode_fixture(
                fiesta_nif::CollisionMode::NoTest,
                fiesta_nif::PropagationMode::Never,
                identity_axes(),
            ),
            &worlds,
        );
        assert!(no_test.volumes.is_empty());
        assert!(no_test.errors.is_empty());
    }

    #[test]
    fn unsupported_collision_modes_are_typed_errors() {
        let worlds = vec![Some(Mat4::IDENTITY), Some(Mat4::IDENTITY)];
        let tri = collect_collision_volumes(
            &mode_fixture(
                fiesta_nif::CollisionMode::UseTri,
                fiesta_nif::PropagationMode::Never,
                identity_axes(),
            ),
            &worlds,
        );
        assert!(tri.volumes.is_empty());
        assert_eq!(tri.errors, vec![CollisionError::TriangleMesh { target: 0 }]);

        let nibound = collect_collision_volumes(
            &mode_fixture(
                fiesta_nif::CollisionMode::UseNiBound,
                fiesta_nif::PropagationMode::Never,
                identity_axes(),
            ),
            &worlds,
        );
        assert!(nibound.volumes.is_empty());
        assert_eq!(nibound.errors, vec![CollisionError::NiBound { target: 0 }]);
    }

    #[test]
    fn propagation_is_carried_on_the_hit() {
        let worlds = vec![Some(Mat4::IDENTITY), Some(Mat4::IDENTITY)];
        let collection = collect_collision_volumes(
            &mode_fixture(
                fiesta_nif::CollisionMode::UseAbv,
                fiesta_nif::PropagationMode::Never,
                identity_axes(),
            ),
            &worlds,
        );
        let world = crate::collision::CollisionWorld::new(collection.volumes);
        let hit = world
            .sweep(Vec3::new(0.0, 0.0, -3.0), Vec3::new(0.0, 0.0, 3.0))
            .expect("authored volume hit");
        assert_eq!(hit.propagation, fiesta_nif::PropagationMode::Never);
        assert!(!hit.propagation.propagates(true));
        assert!(fiesta_nif::PropagationMode::Always.propagates(true));
        assert!(fiesta_nif::PropagationMode::Always.propagates(false));
        assert!(!fiesta_nif::PropagationMode::OnSuccess.propagates(false));
        assert!(!fiesta_nif::PropagationMode::OnFailure.propagates(true));
    }

    #[test]
    fn disable_collisions_prop_removes_the_authored_volume() {
        let worlds = vec![Some(Mat4::IDENTITY), Some(Mat4::IDENTITY), None, None];
        assert_eq!(
            collect_collision_volumes(&collision_fixture("0"), &worlds)
                .volumes
                .len(),
            1
        );
        assert!(
            collect_collision_volumes(&collision_fixture("1"), &worlds)
                .volumes
                .is_empty()
        );
    }

    #[test]
    fn real_flip_controller_is_attached_to_the_part_material() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping flip scene fixture");
            return;
        };
        let path = PathBuf::from(&root).join("reschar/ChristmasTree/ChristmasTree.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping flip scene fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("flip scene fixture parses");
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<MapMaterial>::default();
        let mut images = Assets::<Image>::default();
        let mut animations = MapAnimations::default();
        build_nif_parts(
            &mut meshes,
            &mut materials,
            &mut images,
            &mut animations,
            &nif,
            &path,
            &[PathBuf::from(root)],
            false,
            false,
            false,
        );
        assert!(!animations.flips.is_empty(), "flip channels were built");
        assert!(
            animations.flips.iter().any(|flip| flip.sources.len() >= 2),
            "a flip has multiple authored sources"
        );
        assert!(
            animations
                .flips
                .iter()
                .any(|flip| flip.sources.iter().any(|source| source.is_some())),
            "a flip source resolved to an image"
        );
    }

    fn fnv1a(bytes: &[u8], mut hash: u64) -> u64 {
        for byte in bytes {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
        }
        hash
    }

    fn digest_str(hash: u64, value: &str) -> u64 {
        let hash = fnv1a(value.as_bytes(), hash);
        fnv1a(&[0xFF], hash)
    }

    fn digest_f32(hash: u64, value: f32) -> u64 {
        fnv1a(&value.to_bits().to_le_bytes(), hash)
    }

    fn digest_usize(hash: u64, value: usize) -> u64 {
        fnv1a(&(value as u64).to_le_bytes(), hash)
    }

    fn digest_shader(hash: u64, decision: &ShaderDecision) -> u64 {
        if decision.authored_name.is_none()
            && decision.role.is_none()
            && decision.fallback.is_none()
            && !decision.toon
            && !decision.glass
            && !decision.line
        {
            return hash;
        }
        let mut hash = digest_str(hash, decision.authored_name.as_deref().unwrap_or(""));
        hash = digest_usize(hash, decision.role.map(|role| role as usize).unwrap_or(999));
        hash = digest_usize(hash, decision.target as usize);
        let (kind, slots) = match decision.blend {
            ShaderBlendDecision::None => (0usize, crate::shader_dispatch::ShaderSlots::default()),
            ShaderBlendDecision::Alpha(slots) => (1, slots),
            ShaderBlendDecision::VertexAlpha(slots) => (2, slots),
            ShaderBlendDecision::Terrain { slots, no_lighting } => {
                (if no_lighting { 4 } else { 3 }, slots)
            }
        };
        hash = digest_usize(hash, kind);
        for value in [slots.texture1, slots.texture2, slots.alpha, slots.detail] {
            hash = digest_usize(hash, value as usize);
        }
        hash = digest_usize(hash, decision.toon as usize);
        hash = digest_usize(hash, decision.glass as usize);
        hash = digest_usize(hash, decision.line as usize);
        digest_str(hash, decision.reason().unwrap_or(""))
    }

    fn scene_digest(
        parts: &[CachedPart],
        animation: &Option<Arc<NodeAnimation>>,
        collision: &CollisionCollection,
        meshes: &Assets<Mesh>,
        materials: &Assets<MapMaterial>,
    ) -> u64 {
        let mut hash = 0xCBF2_9CE4_8422_2325u64;
        hash = digest_usize(hash, parts.len());
        for part in parts {
            hash = digest_str(hash, &part.name);
            hash = digest_usize(hash, part.node);
            hash = digest_usize(hash, part.shape);
            hash = digest_usize(hash, part.order);
            hash = digest_usize(hash, part.culled as usize);
            hash = digest_shader(hash, &part.shader);
            hash = digest_usize(hash, part.lod.map(|lod| lod.0 * 16 + lod.1).unwrap_or(999));
            for value in part.parent_world.to_cols_array() {
                hash = digest_f32(hash, value);
            }
            for value in part
                .local_min
                .to_array()
                .into_iter()
                .chain(part.local_max.to_array())
            {
                hash = digest_f32(hash, value);
            }
            hash = digest_usize(hash, part.base_positions.len());
            for value in part
                .base_positions
                .first()
                .into_iter()
                .chain(part.base_positions.last())
            {
                for channel in value {
                    hash = digest_f32(hash, *channel);
                }
            }
            if let Some(mesh) = meshes.get(&part.mesh) {
                if let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                {
                    hash = digest_usize(hash, positions.len());
                    for value in positions.first().into_iter().chain(positions.last()) {
                        for channel in value {
                            hash = digest_f32(hash, *channel);
                        }
                    }
                }
                if let Some(bevy::mesh::VertexAttributeValues::Float32x2(uvs)) =
                    mesh.attribute(Mesh::ATTRIBUTE_UV_0)
                {
                    hash = digest_usize(hash, uvs.len());
                    for value in uvs.first().into_iter().chain(uvs.last()) {
                        for channel in value {
                            hash = digest_f32(hash, *channel);
                        }
                    }
                }
            }
            if let Some(material) = materials.get(&part.material) {
                let color = material.base.base_color.to_srgba();
                for channel in [color.red, color.green, color.blue, color.alpha] {
                    hash = digest_f32(hash, channel);
                }
                hash = digest_f32(hash, material.base.reflectance);
                hash = digest_f32(hash, material.base.perceptual_roughness);
                hash = digest_usize(hash, material.base.unlit as usize);
                hash = digest_usize(hash, material.base.fog_enabled as usize);
                hash = digest_usize(hash, material.extension.params.texture_flags as usize);
                hash = digest_usize(hash, material.extension.params.decal_count as usize);
                hash = digest_usize(hash, material.extension.params.shader_count as usize);
                for slot in &material.extension.params.slot_uv {
                    for value in slot.matrix.to_array() {
                        hash = digest_f32(hash, value);
                    }
                    hash = digest_f32(hash, slot.translation.x);
                    hash = digest_f32(hash, slot.translation.y);
                    hash = digest_usize(hash, slot.uv_set as usize);
                }
            }
        }
        hash = digest_usize(
            hash,
            animation
                .as_ref()
                .map(|animation| animation.tracks.len())
                .unwrap_or(0),
        );
        hash = digest_usize(hash, collision.volumes.len());
        hash = digest_usize(hash, collision.errors.len());
        hash
    }

    #[test]
    fn compact_login_background_scene_digest_matches_the_pre_split_reference() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping login background digest");
            return;
        };
        if !root.to_ascii_lowercase().contains("compact") {
            eprintln!("login background digest is recorded for the COMPACT corpus only");
            return;
        }
        let path = PathBuf::from(&root).join("resmenu/account/loginbackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!(
                "{} missing: skipping login background digest",
                path.display()
            );
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("login background parses");
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<MapMaterial>::default();
        let mut images = Assets::<Image>::default();
        let mut animations = MapAnimations::default();
        let (parts, animation, collision) = build_nif_parts_runtime_lod(
            &mut meshes,
            &mut materials,
            &mut images,
            &mut animations,
            &nif,
            &path,
            &[PathBuf::from(root)],
            true,
            false,
            false,
        );
        let digest = scene_digest(&parts, &animation, &collision, &meshes, &materials);
        println!(
            "login background digest: parts={} materials={} images={} digest={digest:#018x}",
            parts.len(),
            materials.len(),
            images.len()
        );
        assert_eq!(
            digest, 0x1564_7afe_6b6a_6082,
            "pre-split LoginBackground digest (216 parts, 217 materials, 30 images)"
        );
    }

    fn synthetic_quad() -> Nif {
        use fiesta_nif::{AvObject, GeometryData, Node, ObjectNet, TriGeom, TriShapeData, Vec3};
        let positions = vec![
            Vec3 {
                x: -1.0,
                y: 0.0,
                z: 0.0,
            },
            Vec3 {
                x: 1.0,
                y: 0.0,
                z: 0.0,
            },
            Vec3 {
                x: 1.0,
                y: 2.0,
                z: 0.0,
            },
            Vec3 {
                x: -1.0,
                y: 2.0,
                z: 0.0,
            },
        ];
        let normals = vec![
            Vec3 {
                x: 0.0,
                y: 0.0,
                z: 1.0
            };
            4
        ];
        let uvs = vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let blocks = vec![
            Block::Node(Node {
                av: AvObject {
                    base: ObjectNet {
                        name: "root".to_string(),
                        ..Default::default()
                    },
                    translation: Vec3 {
                        x: 3.0,
                        y: 0.0,
                        z: 0.0,
                    },
                    ..Default::default()
                },
                children: vec![1],
                effects: Vec::new(),
            }),
            Block::TriShape(TriGeom {
                av: AvObject {
                    base: ObjectNet {
                        name: "quad".to_string(),
                        ..Default::default()
                    },
                    properties: vec![2],
                    ..Default::default()
                },
                data: 3,
                skin: -1,
                shader: None,
            }),
            Block::Material(fiesta_nif::Material {
                base: Default::default(),
                ambient: Default::default(),
                diffuse: fiesta_nif::Color3 {
                    r: 0.5,
                    g: 0.25,
                    b: 0.125,
                },
                specular: Default::default(),
                emissive: Default::default(),
                glossiness: 10.0,
                alpha: 1.0,
            }),
            Block::TriShapeData(TriShapeData {
                geom: GeometryData {
                    vertices: positions,
                    normals,
                    uvs: vec![uvs],
                    consistency: 1,
                    ..Default::default()
                },
                triangle_points: 4,
                triangles: vec![[0, 1, 2], [0, 2, 3]],
                match_groups: Vec::new(),
            }),
        ];
        let count = blocks.len();
        Nif {
            header: fiesta_nif::NifHeader {
                magic: "Gamebryo File Format".to_string(),
                version: fiesta_nif::VERSION_20_0_0_4,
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
    fn scene_plan_is_send_and_static() {
        fn assert_send_static<T: Send + 'static>() {}
        assert_send_static::<ScenePlan>();
        assert_send_static::<MaterialPlan>();
        assert_send_static::<PlanPart>();
    }

    #[test]
    fn synthetic_plan_and_asset_paths_produce_the_same_scene() {
        let nif = synthetic_quad();
        let path = PathBuf::from("synthetic_quad.nif");
        let mut asset_meshes = Assets::<Mesh>::default();
        let mut asset_materials = Assets::<MapMaterial>::default();
        let mut asset_images = Assets::<Image>::default();
        let mut asset_animations = MapAnimations::default();
        let (asset_parts, asset_animation, asset_collision) = build_nif_parts(
            &mut asset_meshes,
            &mut asset_materials,
            &mut asset_images,
            &mut asset_animations,
            &nif,
            &path,
            &[],
            true,
            false,
            false,
        );

        let plan = prepare_scene(&nif, &path, &[], true, false, false);
        let mut plan_meshes = Assets::<Mesh>::default();
        let mut plan_materials = Assets::<MapMaterial>::default();
        let mut plan_images = Assets::<Image>::default();
        let mut plan_animations = MapAnimations::default();
        let (plan_parts, plan_animation, plan_collision) = apply_scene(
            plan,
            &mut plan_meshes,
            &mut plan_materials,
            &mut plan_images,
            &mut plan_animations,
        );

        assert_eq!(asset_parts.len(), 1);
        assert_eq!(plan_parts.len(), 1);
        assert_eq!(asset_parts[0].name, plan_parts[0].name);
        assert_eq!(asset_parts[0].parent_world, plan_parts[0].parent_world);
        assert_eq!(asset_parts[0].base_positions, plan_parts[0].base_positions);
        assert_eq!(
            scene_digest(
                &asset_parts,
                &asset_animation,
                &asset_collision,
                &asset_meshes,
                &asset_materials,
            ),
            scene_digest(
                &plan_parts,
                &plan_animation,
                &plan_collision,
                &plan_meshes,
                &plan_materials,
            )
        );
    }

    #[test]
    fn real_toon_shader_sets_the_material_flag() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping toon scene fixture");
            return;
        };
        let path = PathBuf::from(&root).join("resitem/Female/Hat_Antler00.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping toon scene fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("toon scene fixture parses");
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<MapMaterial>::default();
        let mut images = Assets::<Image>::default();
        let mut animations = MapAnimations::default();
        build_nif_parts_runtime_lod(
            &mut meshes,
            &mut materials,
            &mut images,
            &mut animations,
            &nif,
            &path,
            &[PathBuf::from(root)],
            false,
            false,
            false,
        );
        assert!(
            materials
                .iter()
                .any(|(_, material)| material.extension.params.texture_params.w > 0.5),
            "a toon shader or marker set the material flag"
        );
    }

    #[test]
    fn shader_blend_uses_authored_indices_and_rejects_missing_slots() {
        let extras = vec![
            ("Texture1Index".to_string(), 0),
            ("Texture2Index".to_string(), 1),
            ("AlphaBlendMapIndex".to_string(), 2),
        ];
        let decision = resolve_shader_decision(
            Some("AlphaTextureBlender"),
            &extras,
            [true; 3],
            false,
            false,
        );
        let blend = blend_from_decision(&decision);
        assert_eq!(blend.mode, MapDetailParams::BLEND_ALPHA_TEXTURE);
        assert_eq!((blend.texture1, blend.texture2, blend.alpha), (0, 1, 2));

        let vertex_extras = vec![
            ("Texture1Index".to_string(), 0),
            ("Texture2Index".to_string(), 1),
            ("DetailIndex".to_string(), 2),
        ];
        let decision = resolve_shader_decision(
            Some("VCAlphaTextureBlender"),
            &vertex_extras,
            [true; 3],
            false,
            false,
        );
        let vertex = blend_from_decision(&decision);
        assert_eq!(vertex.mode, MapDetailParams::BLEND_VERTEX_ALPHA);
        assert_eq!((vertex.texture1, vertex.texture2, vertex.detail), (0, 1, 2));

        let decision = resolve_shader_decision(
            Some("AlphaTextureBlender"),
            &extras,
            [true, false, true],
            false,
            false,
        );
        assert_eq!(blend_from_decision(&decision), ShaderBlend::default());
        assert_eq!(decision.reason(), Some("SHADER_SLOT_UNBOUND"));

        let decision =
            resolve_shader_decision(Some("UnrelatedShader"), &extras, [true; 3], false, false);
        assert_eq!(blend_from_decision(&decision), ShaderBlend::default());
        assert_eq!(decision.reason(), Some("SHADER_NAME_UNKNOWN"));
    }

    #[test]
    fn real_alpha_texture_blender_material_carries_the_authored_slots() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping alpha blend fixture");
            return;
        };
        let path = PathBuf::from(&root).join("resmap/field/BFGate01/BFGate01.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping alpha blend fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("alpha blend fixture parses");
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<MapMaterial>::default();
        let mut images = Assets::<Image>::default();
        let mut animations = MapAnimations::default();
        build_nif_parts_runtime_lod(
            &mut meshes,
            &mut materials,
            &mut images,
            &mut animations,
            &nif,
            &path,
            &[PathBuf::from(root)],
            false,
            false,
            false,
        );
        let mut checked = false;
        for (_, material) in materials.iter() {
            let params = &material.extension.params;
            if params.blend_mode == MapDetailParams::BLEND_ALPHA_TEXTURE {
                assert_eq!(
                    (params.blend_texture1, params.blend_texture2, params.blend_alpha),
                    (0, 1, 2),
                    "BFGate01 authored shader-map indices"
                );
                checked = true;
            }
        }
        assert!(checked, "BFGate01 has an AlphaTextureBlender11 part");
    }

    #[test]
    fn hidden_av_objects_keep_their_authored_flag() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping hidden-object fixture");
            return;
        };
        let path = PathBuf::from(&root).join("reschar/AdlGuardNell/AdlGuardNell.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping hidden-object fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("hidden-object fixture parses");
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<MapMaterial>::default();
        let mut images = Assets::<Image>::default();
        let mut animations = MapAnimations::default();
        let (parts, _, _) = build_nif_parts_runtime_lod(
            &mut meshes,
            &mut materials,
            &mut images,
            &mut animations,
            &nif,
            &path,
            &[PathBuf::from(root)],
            false,
            false,
            false,
        );
        let hidden: Vec<&str> = parts
            .iter()
            .filter(|part| part.culled)
            .map(|part| part.name.as_str())
            .collect();
        assert_eq!(hidden.len(), 5, "{hidden:?}");
        assert!(hidden.contains(&"Bone"), "{hidden:?}");
        assert!(hidden.contains(&"Biped Object"), "{hidden:?}");
        assert!(
            parts
                .iter()
                .any(|part| part.name.starts_with("AdlGuardNell") && !part.culled),
            "the visible body must not be culled"
        );

        let graph = crate::scene_graph::build_node_graph(&nif);
        let visible_shape = parts
            .iter()
            .find(|part| !part.culled)
            .expect("visible part")
            .shape;
        let hidden_shape = parts
            .iter()
            .find(|part| part.culled)
            .expect("hidden part")
            .shape;
        assert!(!crate::nif_query::effective_hidden(
            &nif,
            &graph.parents,
            visible_shape
        ));
        assert!(crate::nif_query::effective_hidden(
            &nif,
            &graph.parents,
            hidden_shape
        ));
        let mut inherited = graph.parents.clone();
        inherited[visible_shape] = Some(hidden_shape);
        assert!(
            crate::nif_query::effective_hidden(&nif, &inherited, visible_shape),
            "a visible child under a hidden parent must be culled"
        );
    }

    #[test]
    fn terrain_shader_selects_the_lit_and_nl_modes() {
        let extras = vec![
            ("Texture1Index".to_string(), 0u32),
            ("AlphaBlendMapIndex".to_string(), 1u32),
        ];
        let decision =
            resolve_shader_decision(Some("PgTerrain"), &extras, [true, true, false], false, false);
        let alpha = blend_from_decision(&decision);
        assert_eq!(alpha.mode, MapDetailParams::TERRAIN_ALPHA);
        assert_eq!((alpha.texture1, alpha.alpha), (0, 1));
        let decision = resolve_shader_decision(
            Some("PgTerrain_NL"),
            &extras,
            [true, false, false],
            false,
            false,
        );
        let base_only = blend_from_decision(&decision);
        assert_eq!(base_only.mode, MapDetailParams::TERRAIN_BASE);
        assert_eq!(base_only.texture1, 0);
        let decision =
            resolve_shader_decision(Some("PgTerrain"), &extras, [false, true, false], false, false);
        assert_eq!(blend_from_decision(&decision).mode, MapDetailParams::BLEND_NONE);
        assert_eq!(decision.reason(), Some("SHADER_SLOT_UNBOUND"));
    }

    #[test]
    fn real_terrain_material_carries_the_authored_alpha_map() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping terrain fixture");
            return;
        };
        let path = PathBuf::from(&root).join("resmap/field/ArkDn01/Yak_ground_Pgterrain.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping terrain fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("terrain fixture parses");
        let plan = prepare_scene_with_options(
            &nif,
            &path,
            &[PathBuf::from(root)],
            SceneBuildOptions {
                lit: true,
                ..Default::default()
            },
        );
        let material = plan
            .materials
            .iter()
            .find(|material| material.params.blend_mode == MapDetailParams::TERRAIN_ALPHA)
            .expect("PgTerrain material");
        assert_eq!(material.params.blend_texture1, 0);
        assert_eq!(material.params.blend_alpha, 1);
        assert_ne!(
            material.params.texture_flags & MapDetailParams::TEXTURE_SHADER0,
            0
        );
    }

    #[test]
    fn real_toon_material_carries_the_authored_ramp() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping toon fixture");
            return;
        };
        let path = PathBuf::from(&root).join("resitem/Female/Hat_Antler00.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping toon fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("toon fixture parses");
        let plan = prepare_scene_with_options(
            &nif,
            &path,
            &[PathBuf::from(root)],
            SceneBuildOptions {
                lit: true,
                ..Default::default()
            },
        );
        let material = plan
            .materials
            .iter()
            .find(|material| material.params.texture_params.w > 0.5)
            .expect("toon material");
        assert!(
            material.toon_ramp_texture.is_some(),
            "the authored CarToonShade ramp must be bound"
        );
    }

    #[test]
    fn real_glass_material_carries_the_cube_and_authored_constants() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping glass fixture");
            return;
        };
        let path =
            PathBuf::from(&root).join("resmap/field/UrgSwa01/UrgSwa_swamp.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping glass fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("glass fixture parses");
        let plan = prepare_scene_with_options(
            &nif,
            &path,
            &[PathBuf::from(root)],
            SceneBuildOptions {
                lit: true,
                ..Default::default()
            },
        );
        let material = plan
            .materials
            .iter()
            .find(|material| material.params.glass_base_color.w > 0.5)
            .expect("glass material");
        assert!(material.env_cube_texture.is_some(), "embedded cube map");
        assert!(material.rainbow_texture.is_some(), "authored Rainbow.tga");
        assert!((material.params.glass_scales.x - 0.0).abs() < 1e-6);
        assert!((material.params.glass_scales.y - 1.0).abs() < 1e-6);
        assert!((material.params.glass_scales.z + 200.0).abs() < 1e-6);
        assert!((material.params.glass_rainbow.y - 1.0).abs() < 1e-6);
    }

    #[test]
    fn real_vertex_alpha_blend_material_carries_the_authored_slots() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping vertex alpha fixture");
            return;
        };
        let path = PathBuf::from(&root).join("reschar/SirenStatue/SirenStatue.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping vertex alpha fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("vertex alpha fixture parses");
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<MapMaterial>::default();
        let mut images = Assets::<Image>::default();
        let mut animations = MapAnimations::default();
        build_nif_parts_runtime_lod(
            &mut meshes,
            &mut materials,
            &mut images,
            &mut animations,
            &nif,
            &path,
            &[PathBuf::from(root)],
            false,
            false,
            false,
        );
        let mut checked = false;
        for (_, material) in materials.iter() {
            let params = &material.extension.params;
            if params.blend_mode == MapDetailParams::BLEND_VERTEX_ALPHA {
                assert_eq!(
                    (params.blend_texture1, params.blend_texture2, params.blend_detail),
                    (0, 1, 2),
                    "SirenStatue authored shader-map indices"
                );
                checked = true;
            }
        }
        assert!(checked, "SirenStatue has a VCAlphaTextureBlender part");
    }

    fn test_nif(blocks: Vec<Block>) -> Nif {
        let count = blocks.len();
        Nif {
            header: fiesta_nif::NifHeader {
                magic: "Gamebryo File Format".to_string(),
                version: fiesta_nif::VERSION_20_0_0_4,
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
    fn bv_less_use_obb_derives_from_target_geometry_bounds() {
        let mut av = fiesta_nif::AvObject::default();
        av.translation = fiesta_nif::Vec3 {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        };
        let vertices = vec![
            fiesta_nif::Vec3 { x: -1.0, y: -2.0, z: -3.0 },
            fiesta_nif::Vec3 { x: 1.0, y: 2.0, z: 3.0 },
        ];
        let nif = test_nif(vec![
            Block::Node(fiesta_nif::Node {
                children: vec![1],
                ..Default::default()
            }),
            Block::TriShape(TriGeom {
                av,
                data: 2,
                skin: -1,
                shader: None,
            }),
            Block::TriShapeData(fiesta_nif::TriShapeData {
                geom: GeometryData {
                    vertices,
                    ..Default::default()
                },
                triangle_points: 0,
                triangles: Vec::new(),
                match_groups: Vec::new(),
            }),
            Block::CollisionData(fiesta_nif::CollisionData {
                target: 1,
                collision_mode: fiesta_nif::CollisionMode::UseObb,
                propagation: fiesta_nif::PropagationMode::OnSuccess,
                bounding_volume: None,
            }),
        ]);
        let mut worlds = vec![None; 4];
        worlds[0] = Some(Mat4::IDENTITY);
        worlds[1] = Some(Mat4::IDENTITY);
        let collection = collect_collision_volumes(&nif, &worlds);
        assert_eq!(collection.skips.no_bounding_volume, 1);
        assert_eq!(collection.derived_obb, 1);
        assert!(collection.errors.is_empty());
        let volume = collection.volumes[0];
        assert_eq!(volume.mode, fiesta_nif::CollisionMode::UseObb);
        assert!((volume.min - Vec3::new(9.0, -2.0, -3.0)).length() < 1.0e-5);
        assert!((volume.max - Vec3::new(11.0, 2.0, 3.0)).length() < 1.0e-5);
        let obb = volume.obb.expect("derived OBB");
        assert!((obb.center - Vec3::new(10.0, 0.0, 0.0)).length() < 1.0e-5);
    }

    #[test]
    fn union_with_a_half_space_is_a_counted_typed_error() {
        let nif = test_nif(vec![
            Block::Node(fiesta_nif::Node::default()),
            Block::CollisionData(fiesta_nif::CollisionData {
                target: 0,
                collision_mode: fiesta_nif::CollisionMode::UseAbv,
                propagation: fiesta_nif::PropagationMode::OnSuccess,
                bounding_volume: Some(fiesta_nif::BoundingVolume {
                    kind: 4,
                    union_bv: vec![fiesta_nif::BoundingVolume {
                        kind: 5,
                        half_space: Some((
                            fiesta_nif::Vec3 { x: 0.0, y: 1.0, z: 0.0 },
                            0.0,
                            fiesta_nif::Vec3::default(),
                        )),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
            }),
        ]);
        let mut worlds = vec![None; 2];
        worlds[0] = Some(Mat4::IDENTITY);
        let collection = collect_collision_volumes(&nif, &worlds);
        assert_eq!(collection.skips.half_space, 1);
        assert!(collection.volumes.is_empty());
        assert_eq!(
            collection.errors,
            vec![CollisionError::HalfSpace { target: 0 }]
        );
    }

    #[test]
    fn bv_less_use_obb_without_target_geometry_is_a_typed_error() {
        let nif = test_nif(vec![
            Block::Node(fiesta_nif::Node::default()),
            Block::CollisionData(fiesta_nif::CollisionData {
                target: 0,
                collision_mode: fiesta_nif::CollisionMode::UseObb,
                propagation: fiesta_nif::PropagationMode::OnSuccess,
                bounding_volume: None,
            }),
        ]);
        let mut worlds = vec![None; 2];
        worlds[0] = Some(Mat4::IDENTITY);
        let collection = collect_collision_volumes(&nif, &worlds);
        assert_eq!(collection.skips.no_bounding_volume, 1);
        assert_eq!(collection.derived_obb, 0);
        assert_eq!(
            collection.errors,
            vec![CollisionError::ObbBounds { target: 0 }]
        );
    }
}
