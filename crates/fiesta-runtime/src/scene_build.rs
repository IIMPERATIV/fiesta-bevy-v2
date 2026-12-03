//! NIF scene-part construction (F3.10).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::math::Affine2;
use bevy::prelude::*;
use fiesta_nif::{AvObject, Block, BoundingVolume, GeometryData, Nif, TriGeom};

use crate::block_ref;
use crate::map_animation::{FloatTrack, MapAlphaAnimation, MapAnimations, MapColorAnimation, MapMorph, MapUvAnimation, MaterialColorField, NodeAnimation, Point3Track, UvAuthored};
use crate::material::{MapDetail, MapDetailParams, MapMaterial};
use crate::mesh::{make_mesh, MeshBuilder};
use crate::scene_graph::*;
use crate::skin;
use crate::skin::{build_skeleton, build_skin_part, skin_positions, SkinPart};
use crate::texture::*;

#[derive(Clone, Copy, Debug)]
pub struct CollisionVolume {
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Clone)]
pub struct CachedPart {
    pub name: String,
    pub mesh: Handle<Mesh>,
    pub material: Handle<MapMaterial>,
    pub parent_world: Mat4,
    pub node: usize,
    pub base_positions: Vec<[f32; 3]>,
    pub base_normals: Vec<[f32; 3]>,
    pub skin: Option<SkinPart>,
    /// `NiAVObject.flags & 0x0001` (APP_CULLED): spawn hidden unless the
    /// runtime or a visibility controller shows it.
    pub culled: bool,
    pub local_min: Vec3,
    pub local_max: Vec3,
}

pub type CachedNif = (
    Vec<CachedPart>,
    Option<Arc<NodeAnimation>>,
    Vec<CollisionVolume>,
);

pub fn srgb_channel_to_linear(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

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
            vertex_modes[index] =
                vertex_color_mode_block(nif, index).or(inherited_vertex_mode);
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
    let skip = lod_skip_set(nif);
    let graph = build_node_graph(nif);
    let has_skins = nif.blocks.iter().any(|block| match block {
        Block::TriShape(geom) | Block::TriStrips(geom) => geom.skin >= 0,
        _ => false,
    });
    let skeleton = has_skins.then(|| build_skeleton(nif));
    let audit_placements = std::env::var_os("NIF_AUDIT_PLACEMENTS").is_some();
    let mut out = Vec::new();
    let mut morph_controllers = HashMap::new();
    let mut uv_controllers: HashMap<usize, Vec<usize>> = HashMap::new();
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
            if geom.av.flags & 0x0001 != 0
                && std::env::var_os("NIF_TRACE_SKIP_PARTS").is_some()
            {
                eprintln!(
                    "build part {index} {}: APP_CULLED (spawned hidden)",
                    geom.av.base.name
                );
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

        let base_desc = find_texture_desc(nif, geom);
        let detail_desc = find_detail_texture_desc(nif, geom);
        let authored = UvAuthored {
            base: base_desc
                .map(crate::texture::tex_desc_transform)
                .unwrap_or(Affine2::IDENTITY),
            detail: detail_desc
                .map(crate::texture::tex_desc_transform)
                .unwrap_or(Affine2::IDENTITY),
        };
        let base_texture =
            base_desc.and_then(|desc| load_texture_desc(nif, nif_path, roots, desc));
        let detail_texture =
            detail_desc.and_then(|desc| load_texture_desc(nif, nif_path, roots, desc));
        let base_uv_set = base_desc.map(|desc| desc.uv_set).unwrap_or(0);
        let detail_uv_set = detail_desc.map(|desc| desc.uv_set).unwrap_or(0);
        if base_uv_set != 0 {
            println!(
                "base texture uses UV{base_uv_set}: {}",
                nif_path.display()
            );
        }
        let has_base = base_texture.is_some();
        let has_detail = detail_texture.is_some();

        let vertex_mode = vertex_color_mode_props(nif, &geom.av.properties)
            .or(vertex_modes[index]);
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
        let skin = skeleton
            .as_ref()
            .and_then(|_| build_skin_part(nif, geom, vertex_count));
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
        let metal = !sky && lit && looks_like_metal(nif, geom);
        let (reflectance, roughness) = if !sky && lit && water {
            (0.50, 0.18)
        } else if metal {
            (0.55, 0.35)
        } else {
            (0.0, 1.0)
        };
        let material_color = if has_base || has_vertex_colors {
            Color::WHITE
        } else {
            material
                .map(|material| {
                    Color::srgba(
                        material.diffuse.r,
                        material.diffuse.g,
                        material.diffuse.b,
                        material.alpha,
                    )
                })
                .unwrap_or(Color::WHITE)
        };
        let alpha_mode = alpha_mode_for(nif, geom);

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

        let detail_matrix = authored.detail.matrix2.to_cols_array();
        let material = materials.add(MapMaterial {
            base: StandardMaterial {
                base_color_texture: base_texture.map(|image| images.add(image)),
                base_color: material_color,
                uv_transform: authored.base,
                unlit: !lit || sky,
                fog_enabled: !sky,
                // Fiesta's exporter writes white specular and gloss 10 on
                // nearly every map material, including foliage. Keep generic
                // map materials diffuse-only, but give water and detected
                // metal a restrained specular response in the lit pass.
                metallic: 0.0,
                perceptual_roughness: roughness,
                reflectance,
                alpha_mode,
                cull_mode: None,
                ..default()
            },
            extension: MapDetail {
                detail_texture: detail_texture.map(|image| images.add(image)),
                params: MapDetailParams {
                    detail_strength: if has_detail { 1.0 } else { 0.0 },
                    detail_uv_set: detail_uv_set.min(1),
                    detail_offset: 0.5,
                    detail_gain: 1.0,
                    detail_uv_matrix: Vec4::from_array(detail_matrix),
                    detail_uv_translation: authored.detail.translation,
                    ..Default::default()
                },
            },
        });

        let Some(parent_world) = worlds[index] else {
            if std::env::var_os("NIF_TRACE_SKIP_PARTS").is_some() {
                eprintln!(
                    "skip part {} {}: no parent world",
                    index, geom.av.base.name
                );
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
        let mesh_handle = meshes.add(mesh);

        if let Some(base_positions) = morph_base_positions {
            if let Some(&controller_index) = morph_controllers.get(&index) {
                if let Some(Block::GeomMorpherController(controller)) =
                    nif.blocks.get(controller_index)
                {
                    if let Some(morph) = build_morph_animation(
                        nif,
                        controller,
                        mesh_handle.clone(),
                        &base_positions,
                        geometry,
                        &geom.av,
                    ) {
                        animations.morphs.push(morph);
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
                            animations.uvs.push(MapUvAnimation {
                                material: material.clone(),
                                slot: controller.texture_slot,
                                shader_map: controller.shader_map,
                                operation: controller.operation,
                                track,
                                authored,
                            });
                        }
                    }
                }
            }
        }

        if let Some(material_index) = find_material_index(nif, geom) {
            if let Some(&controller_index) = alpha_controllers.get(&material_index) {
                if let Some(Block::AlphaController(controller)) = nif.blocks.get(controller_index) {
                    if let Some(track) =
                        FloatTrack::from_interpolator(nif, controller.interpolator, &controller.base)
                    {
                        animations.alphas.push(MapAlphaAnimation {
                            material: material.clone(),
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
                    if !field.has_renderer_mapping()
                        && std::env::var_os("NIF_TRACE_MATERIAL_COLOR").is_some()
                    {
                        eprintln!(
                            "material colour gap {}: controller[{}] field {:?} has no renderer mapping",
                            nif_path.display(),
                            controller_index,
                            field
                        );
                    }
                    if let Some(track) =
                        Point3Track::from_interpolator(nif, controller.interpolator, &controller.base)
                    {
                        animations.colors.push(MapColorAnimation {
                            material: material.clone(),
                            field,
                            track,
                        });
                    }
                }
            }
        }

        out.push(CachedPart {
            name: geom.av.base.name.clone(),
            mesh: mesh_handle,
            material,
            parent_world,
            node: graph.parents.get(index).copied().flatten().unwrap_or(0),
            base_positions,
            base_normals,
            skin,
            culled: geom.av.flags & 0x0001 != 0,
            local_min,
            local_max,
        });
        if std::env::var_os("NIF_TRACE_PARTS").is_some() {
            println!(
                "part {index} {} node={} t=({:.1},{:.1},{:.1})",
                geom.av.base.name,
                graph.parents.get(index).copied().flatten().unwrap_or(0),
                parent_world.w_axis.x,
                parent_world.w_axis.y,
                parent_world.w_axis.z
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
                            max = max.max(skin::identity_deviation(
                                &(*world * bind.inverse()),
                            ));
                        }
                    }
                }
            }
            println!(
                "animation bind {}: max={max:.6}",
                nif_path.display()
            );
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
    let volumes = collect_collision_volumes(nif, &worlds);
    (out, animation, volumes)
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
    let vertex_mode =
        vertex_color_mode_props(nif, &node.av.properties).or(inherited_vertex_mode);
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
            _ => collect_worlds(
                nif,
                child,
                world,
                vertex_mode,
                skip,
                worlds,
                vertex_modes,
            ),
        }
    }
}

pub fn build_morph_animation(
    nif: &Nif,
    controller: &fiesta_nif::GeomMorpherController,
    mesh: Handle<Mesh>,
    base_positions: &[[f32; 3]],
    geometry: &GeometryData,
    av: &AvObject,
) -> Option<MapMorph> {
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

    Some(MapMorph {
        mesh,
        base_positions: base_positions.to_vec(),
        targets,
        tracks,
    })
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

pub fn looks_like_metal(nif: &Nif, geom: &TriGeom) -> bool {
    const KEYWORDS: &[&str] = &[
        "metal", "iron", "steel", "gold", "silver", "bronze", "copper", "brass",
        "armor", "sword", "shield", "chain", "anvil", "cannon", "gear", "pipe",
        "rail", "lock", "coin",
    ];

    let material_name = find_material(nif, geom)
        .map(|material| material.base.name.to_ascii_lowercase())
        .unwrap_or_default();
    let texture_name = find_texture_desc(nif, geom)
        .and_then(|desc| match block_ref(nif, desc.source) {
            Some(Block::SourceTexture(source)) => {
                Some(source.file_name.to_ascii_lowercase())
            }
            _ => None,
        })
        .unwrap_or_default();

    KEYWORDS
        .iter()
        .any(|keyword| material_name.contains(keyword) || texture_name.contains(keyword))
}


/// Collects every `NiCollisionData` that actually carries a bounding volume
/// (`use_abv == 1`, i.e. `bounding_volume.is_some()`; `mode=0/3` have no
/// volume bytes at all). Volumes live in the local space of `cd.target`, so
/// `worlds[target]` is the matrix that brings them into NIF root space.
pub fn collect_collision_volumes(nif: &Nif, worlds: &[Option<Mat4>]) -> Vec<CollisionVolume> {
    let mut out = Vec::new();
    for block in &nif.blocks {
        let Block::CollisionData(cd) = block else {
            continue;
        };
        let Some(bv) = cd.bounding_volume.as_ref() else {
            continue;
        };
        let Some(world) = worlds.get(cd.target.max(0) as usize).copied().flatten() else {
            continue;
        };
        volume_aabb(bv, world, &mut out, 0);
    }
    out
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
            if let Some((center, _origin, extent, radius)) = &bv.capsule {
                let c = nif_vec3(center);
                let d = extent + radius;
                for sx in [-d, d] {
                    for sy in [-d, d] {
                        for sz in [-d, d] {
                            points.push(c + Vec3::new(sx, sy, sz));
                        }
                    }
                }
            }
        }
        4 => {
            for child in &bv.union_bv {
                volume_aabb(child, world, out, depth + 1);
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
    out.push(CollisionVolume { min, max });
}


pub fn nif_vec3(v: &fiesta_nif::Vec3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}
