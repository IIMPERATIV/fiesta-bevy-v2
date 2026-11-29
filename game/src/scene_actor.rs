//! M9.1: class models from the menu-scene KFMs (`CharSelectAni`,
//! `CharCreateAni`) on their authored scene anchors.
//!
//! The KFM names the model (`nif_file_name`), the scene NIF names the slot
//! anchor (`Avatar0`..`Avatar5`, `Avatar01`), and the KF file name carries the
//! slot and phase (`..._Avatar_3_ActiveEndPose.kf`). All three are authored
//! links (D0067); nothing here is calibrated per class or per scene.

use bevy::prelude::*;
use fiesta_nif::{Block, Kfm, KfmAnimation, Nif};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use fiesta_runtime::animation::{AnimationController, KfmPlayback};
use fiesta_runtime::skin::{build_skeleton, build_skin_part, skin_positions, Skeleton};
use crate::{
    add_attachment, alpha_mode_for, attachment_link_locals, av_matrix, block_ref,
    class_sex_from_dir, detail_material, find_texture, hair_detail_image, hair_keep_shapes,
    hair_skip_set, is_face_plate, is_hair_texture, load_image, load_texture, make_mesh,
    rot_z_up, transform_from_matrix, MapMaterial, MeshBuilder, Part, ShnGameData,
    TextureRef,
};

/// Phases of `CharSelectAni` (`..._Avatar_<slot>_<phase>.kf`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AvatarPhase {
    Pose,
    ActivePose,
    ActiveEndPose,
    Endtoreturn,
}

/// Phases of `CharCreateAni` (`_Avatar_CreatePose`, `_Avatar_CreateSelect`,
/// idle = `NorStd`/`CobStd`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatePhase {
    CreatePose,
    CreateSelect,
    Idle,
}

/// Authored scene anchors from `selectBack.nif` / `CreatBack.nif`.
#[derive(Clone, Debug, Default)]
pub struct SceneAnchors {
    /// `Avatar<N>` / `Avatar01` -> slot 0.
    pub avatar: HashMap<usize, Mat4>,
    pub pick: HashMap<usize, Mat4>,
    /// `AvataMove<N>` (authored spelling).
    pub move_targets: HashMap<usize, Mat4>,
    /// `RandomMove<N>`.
    pub random_move: Vec<Mat4>,
}

/// Marker for the empty root entity of a scene actor, so `despawn_scene`
/// clears it with the rest of the menu scene.
#[derive(Component)]
pub struct SceneActorRoot;

/// One class model in a menu scene: parts, skeleton and its own
/// `AnimationController` (same playback path as the character preview).
pub struct SceneActor {
    pub root: Entity,
    pub parts: Vec<Part>,
    pub skeleton: Skeleton,
    pub playback: KfmPlayback,
    /// Authored anchor transform, applied unchanged.
    pub anchor: Mat4,
    pub slot: usize,
}

#[derive(Resource, Default)]
pub struct SceneActors {
    pub actors: Vec<SceneActor>,
}

/// Reads the anchor nodes from a scene NIF (name match, D0067).
pub fn scene_anchors(nif: &Nif) -> SceneAnchors {
    let worlds = node_worlds(nif);
    let mut out = SceneAnchors::default();
    for (index, block) in nif.blocks.iter().enumerate() {
        let Block::Node(node) = block else {
            continue;
        };
        let Some(world) = worlds.get(index).copied().flatten() else {
            continue;
        };
        let name = node.av.base.name.as_str();
        if let Some(rest) = name.strip_prefix("Avatar") {
            if let Some(slot) = rest.strip_suffix("_pick") {
                if let Ok(slot) = slot.parse::<usize>() {
                    out.pick.insert(slot, world);
                }
            } else if rest == "01" {
                // `CreatBack.nif` names its single-model anchor `Avatar01`.
                out.avatar.entry(0).or_insert(world);
            } else if let Ok(slot) = rest.parse::<usize>() {
                out.avatar.insert(slot, world);
            }
        } else if let Some(rest) = name.strip_prefix("AvataMove") {
            if let Ok(slot) = rest.parse::<usize>() {
                out.move_targets.insert(slot, world);
            }
        } else if let Some(rest) = name.strip_prefix("RandomMove") {
            if rest.parse::<usize>().is_ok() {
                out.random_move.push(world);
            }
        }
    }
    out
}

fn node_worlds(nif: &Nif) -> Vec<Option<Mat4>> {
    let mut out = vec![None; nif.blocks.len()];
    let roots: Vec<usize> = if nif.roots.is_empty() {
        vec![0]
    } else {
        nif.roots
            .iter()
            .filter(|&&root| root >= 0)
            .map(|&root| root as usize)
            .collect()
    };
    for root in roots {
        walk_worlds(nif, root, Mat4::IDENTITY, &mut out);
    }
    out
}

fn walk_worlds(nif: &Nif, index: usize, parent: Mat4, out: &mut [Option<Mat4>]) {
    if index >= out.len() || out[index].is_some() {
        return;
    }
    let Some(Block::Node(node)) = nif.blocks.get(index) else {
        return;
    };
    let world = parent * av_matrix(&node.av);
    out[index] = Some(world);
    for &child in &node.children {
        if child >= 0 {
            walk_worlds(nif, child as usize, world, out);
        }
    }
}

/// KFM entry by KF file name (substring, case-insensitive). This is the only
/// event-code lookup path: the KF name is the authored link (D0067).
pub fn animation_by_kf_name<'a>(
    kfm: &'a Kfm,
    pattern: &str,
) -> Option<&'a KfmAnimation> {
    let needle = pattern.to_ascii_lowercase();
    kfm.animations
        .iter()
        .find(|animation| animation.kf_file_name.to_ascii_lowercase().contains(&needle))
}

fn avatar_phase_matches(name: &str, phase: AvatarPhase) -> bool {
    let name = name.to_ascii_lowercase();
    match phase {
        AvatarPhase::Endtoreturn => name.contains("endtoreturn"),
        // `ActoiveEndPose` and `ActivePoseEndPose` are shipped spellings.
        AvatarPhase::ActiveEndPose => name.contains("endpose"),
        AvatarPhase::ActivePose => name.contains("activepose") && !name.contains("endpose"),
        AvatarPhase::Pose => {
            name.ends_with("pose.kf") && !name.contains("active") && !name.contains("end")
        }
    }
}

/// Slot/phase -> event code via the KF file names. No code arithmetic.
pub fn avatar_event_code(kfm: &Kfm, slot: usize, phase: AvatarPhase) -> Option<i32> {
    let slot_tag = format!("avatar_{slot}_");
    kfm.animations
        .iter()
        .find(|animation| {
            let name = animation.kf_file_name.to_ascii_lowercase();
            name.contains(&slot_tag) && avatar_phase_matches(&animation.kf_file_name, phase)
        })
        .map(|animation| animation.event_code)
}

/// `CharCreateAni`: phase -> event code via the KF file names.
pub fn create_event_code(kfm: &Kfm, phase: CreatePhase) -> Option<i32> {
    let animation = match phase {
        CreatePhase::CreatePose => animation_by_kf_name(kfm, "createpose"),
        CreatePhase::CreateSelect => animation_by_kf_name(kfm, "createselect"),
        CreatePhase::Idle => animation_by_kf_name(kfm, "norstd")
            .or_else(|| animation_by_kf_name(kfm, "cobstd")),
    }?;
    Some(animation.event_code)
}

/// Model path from the KFM (`nif_file_name`, relative to the KFM folder).
pub fn kfm_model_path(kfm: &Kfm, kfm_dir: &Path) -> PathBuf {
    // Authored KFM paths use Windows separators even when the host is Linux.
    // Normalise before building a Path so `..` components are real parents.
    let authored = kfm.nif_file_name.replace('\\', "/");
    let raw = Path::new(&authored);
    let windows_absolute = authored.as_bytes().get(1) == Some(&b':');
    if raw.is_absolute() || windows_absolute {
        PathBuf::from(&authored)
    } else {
        kfm_dir.join(raw)
    }
}

/// Resting clip for the scene: `Avatar_<slot>_Pose`, else the idle clip, else
/// the start clip. Used as the controller's return target, so the authored
/// text-key successor (e.g. `Endtoreturn`) can fire before it loops.
fn scene_return_code(kfm: &Kfm, slot: usize) -> i32 {
    if let Some(code) = avatar_event_code(kfm, slot, AvatarPhase::Pose) {
        return code;
    }
    if let Some(animation) = animation_by_kf_name(kfm, "norstd")
        .or_else(|| animation_by_kf_name(kfm, "cobstd"))
    {
        return animation.event_code;
    }
    kfm.animations.first().map(|animation| animation.event_code).unwrap_or(0)
}

/// Loads the model named by the KFM, builds the skinned parts and the
/// authored hair/face attachments, places it on `anchor` unchanged and starts
/// `start_code` in an `AnimationController`.
#[allow(clippy::too_many_arguments)]
pub fn spawn_scene_actor(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    kfm: &Kfm,
    kfm_dir: &Path,
    client: &Path,
    shn: &ShnGameData,
    anchor: Mat4,
    slot: usize,
    start_code: i32,
) -> Option<SceneActor> {
    let nif_path = kfm_model_path(kfm, kfm_dir);
    let data = match std::fs::read(&nif_path) {
        Ok(data) => data,
        Err(error) => {
            eprintln!("scene actor: read {}: {error}", nif_path.display());
            return None;
        }
    };
    let nif = match fiesta_nif::parse(&data) {
        Ok(nif) => nif,
        Err(error) => {
            eprintln!("scene actor: parse {}: {error}", nif_path.display());
            return None;
        }
    };
    let class_dir = nif_path.parent().unwrap_or_else(|| Path::new("."));
    let is_class = class_sex_from_dir(class_dir).is_some();

    let mut controller = AnimationController::new(
        kfm.clone(),
        kfm_dir.to_path_buf(),
        start_code,
        &[],
        scene_return_code(kfm, slot),
        HashMap::new(),
    )?;
    // Screenshot hook: `MENU_UI_ANIM_TIME` advances the controller once so a
    // given clip state is reproducible (`MENU_SCENE_TIME` only drives the
    // scene clock, not the KFM controllers).
    let frozen_time = std::env::var("MENU_UI_ANIM_TIME")
        .ok()
        .and_then(|value| value.parse::<f32>().ok());
    let mut skeleton = build_skeleton(&nif);
    println!(
        "scene actor: {} start={start_code} return={} duration={:.3} frozen={frozen_time:?}",
        kfm.nif_file_name, controller.return_code, controller.duration
    );
    if let Some(pose) = controller.update(frozen_time.unwrap_or(0.0)) {
        skeleton.reset_locals();
        for (name, xform) in &pose {
            if let Some(&node) = skeleton.name_to_node.get(name) {
                skeleton.locals[node] = *xform;
            }
        }
        skeleton.compute_worlds();
    }

    // Only the authored LOD group renders (D0056), same rule as the preview.
    let active_lod: Option<HashSet<i32>> = nif.blocks.iter().find_map(|block| match block {
        Block::BoneLodController(controller) => controller
            .shape_groups
            .get(controller.lod as usize)
            .or_else(|| controller.shape_groups.first())
            .map(|group| group.infos.iter().map(|info| info.shape).collect()),
        _ => None,
    });

    let hair_styles = if is_class {
        shn.hair_rows_for(class_dir)
            .first()
            .map(|&row| shn.hair_styles(row))
            .unwrap_or_default()
    } else {
        HashSet::new()
    };
    let hair_skip = if is_class {
        hair_skip_set(&nif, &hair_styles)
    } else {
        HashSet::new()
    };
    let hair_keep = if is_class {
        hair_keep_shapes(&nif, &hair_styles)
    } else {
        HashSet::new()
    };
    let face_mesh = if is_class {
        shn.face_mesh(class_dir, 0)
    } else {
        None
    };

    let has_skinned = nif.blocks.iter().any(|block| match block {
        Block::TriShape(geom) | Block::TriStrips(geom) => geom.skin >= 0,
        _ => false,
    });

    // Entity transform: model space (Fiesta z-up) -> scene z-up -> Bevy y-up.
    // The anchor is the authored node transform and is not scaled or rotated
    // beyond that basis change.
    let transform = transform_from_matrix(Mat4::from_quat(rot_z_up()) * anchor);
    let root = commands
        .spawn((
            SceneActorRoot,
            transform.clone(),
            Visibility::Inherited,
        ))
        .id();

    let roots = [client.to_path_buf()];
    let mut parts: Vec<Part> = Vec::new();

    for (index, block) in nif.blocks.iter().enumerate() {
        let (geom, geometry, triangles_ref, strips_ref) = match block {
            Block::TriShape(geom) => {
                let Some(Block::TriShapeData(data)) = block_ref(&nif, geom.data) else {
                    continue;
                };
                (geom, &data.geom, Some(data.triangles.as_slice()), None)
            }
            Block::TriStrips(geom) => {
                let Some(Block::TriStripsData(data)) = block_ref(&nif, geom.data) else {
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

        if hair_skip.contains(&index) {
            continue;
        }
        if face_mesh.is_some() && is_face_plate(&nif, geom) {
            continue;
        }
        if let Some(active) = &active_lod {
            if !active.contains(&(index as i32)) && !hair_keep.contains(&(index as i32)) {
                continue;
            }
        }
        if has_skinned && geom.skin < 0 && !hair_keep.contains(&(index as i32)) {
            continue;
        }

        let mut builder = MeshBuilder::default();
        let apply_transform = geom.skin < 0;
        let base = builder.add_geometry(geometry, &geom.av, apply_transform);
        if let Some(triangles) = triangles_ref {
            builder.add_triangles(base, triangles);
        } else if let Some((lengths, points)) = strips_ref {
            builder.add_strips(base, lengths, points);
        }

        let MeshBuilder {
            positions: base_positions,
            normals: base_normals,
            uvs,
            uvs1: _,
            indices,
        } = builder;

        let skin = if geom.skin >= 0 {
            build_skin_part(&nif, geom, base_positions.len())
        } else {
            None
        };
        let (positions, normals) = if let Some(skin) = &skin {
            skin_positions(skin, &skeleton.worlds, &base_positions, &base_normals)
        } else {
            (base_positions.clone(), base_normals.clone())
        };
        if positions.is_empty() {
            continue;
        }

        let mesh = make_mesh(positions, normals, uvs, indices);
        let texture = find_texture(&nif, geom).and_then(|texture| {
            let placeholder = match &texture {
                TextureRef::External { name, .. } | TextureRef::Internal { name, .. } => {
                    name.eq_ignore_ascii_case("1.tga")
                }
            };
            if placeholder {
                if let Some(face) = shn.face_texture(class_dir, 0) {
                    return load_image(&face);
                }
            }
            load_texture(&nif, &nif_path, &roots, &texture)
        });
        let detail = if is_hair_texture(&nif, geom) {
            // `None` keeps the authored `25detail` default (D0075).
            hair_detail_image(&nif, geom, &nif_path, &roots, shn, None)
        } else {
            None
        };
        let material = materials.add(detail_material(
            StandardMaterial {
                base_color_texture: texture.map(|image| images.add(image)),
                base_color: Color::WHITE,
                unlit: true,
                alpha_mode: alpha_mode_for(&nif, geom),
                cull_mode: None,
                ..default()
            },
            detail,
            images,
            true,
        ));
        let mesh_handle = meshes.add(mesh);
        let entity = commands
            .spawn((
                Mesh3d(mesh_handle.clone()),
                MeshMaterial3d(material),
                transform.clone(),
            ))
            .id();
        parts.push(Part {
            entity,
            visibility_node: None,
            material: None,
            mesh: mesh_handle,
            base_positions,
            base_normals,
            skin,
            rigid: None,
        });
    }

    if parts.is_empty() {
        eprintln!(
            "scene actor: no renderable geometry in {}",
            nif_path.display()
        );
        commands.entity(root).despawn();
        return None;
    }

    // Attachments bind to the authored link nodes of the set NIF (D0067).
    let rig_set = ["set200.nif", "set001.nif"]
        .iter()
        .map(|name| class_dir.join(name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| class_dir.join("set200.nif"));
    let rig_nif = std::fs::read(&rig_set)
        .ok()
        .and_then(|data| fiesta_nif::parse(&data).ok());
    let link_locals = rig_nif
        .as_ref()
        .map(attachment_link_locals)
        .unwrap_or_default();

    let mut attachments: Vec<(PathBuf, &'static str, Option<String>)> = Vec::new();
    if is_class {
        let rows = shn.hair_rows_for(class_dir);
        if let Some(&row) = rows.first() {
            if let Some(selector) = shn.hair_selector(row) {
                attachments.extend(
                    shn.hair_paths(class_dir, &selector)
                        .into_iter()
                        .map(|(path, texture)| (path, "HairLink", Some(texture))),
                );
            }
        }
    }
    if let Some(face) = &face_mesh {
        let texture = shn.face_texture(class_dir, 0).and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        });
        attachments.push((face.clone(), "FaceLink", texture));
    }

    if let Some(&head_node) = skeleton.name_to_node.get("Bip01 Head") {
        for (path, link_name, shn_texture) in &attachments {
            let Some(&link_local) = link_locals.get(*link_name) else {
                eprintln!(
                    "scene actor: {} has no {link_name}",
                    rig_set.display()
                );
                continue;
            };
            let Ok(data) = std::fs::read(path) else {
                eprintln!("scene actor: read attachment {} failed", path.display());
                continue;
            };
            let Ok(attachment) = fiesta_nif::parse(&data) else {
                eprintln!("scene actor: parse attachment {} failed", path.display());
                continue;
            };
            let before = parts.len();
            add_attachment(
                commands,
                meshes,
                materials,
                images,
                &attachment,
                path,
                client,
                head_node,
                &skeleton,
                link_name,
                link_local,
                rig_nif.as_ref(),
                false,
                false,
                shn_texture.as_deref(),
                shn,
                None,
                &mut parts,
            );
            for part in &parts[before..] {
                commands
                    .entity(part.entity)
                    .insert(transform.clone());
                if part.visibility_node.is_some() {
                    // Eyes start transparent; `animate_scene_actors` follows
                    // the authored visibility track through the material
                    // alpha (the specification gives no Visibility query).
                    commands.entity(part.entity).insert(Visibility::Inherited);
                }
            }
        }
    }

    Some(SceneActor {
        root,
        parts,
        skeleton,
        playback: KfmPlayback {
            controller: Some(controller),
            logged: 0,
        },
        anchor,
        slot,
    })
}

/// Advances every scene actor's controller and re-skins its parts. Same
/// `skin_positions` / material path as the character preview.
pub fn animate_scene_actors(
    time: Res<Time>,
    mut actors: ResMut<SceneActors>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
) {
    let dt = time.delta_secs();
    let frozen = std::env::var_os("MENU_UI_ANIM_TIME").is_some();
    for actor in &mut actors.actors {
        let pose = if frozen {
            None
        } else {
            actor
                .playback
                .controller
                .as_mut()
                .and_then(|controller| controller.update(dt))
        };
        let (new_lines, total) = match actor.playback.controller.as_ref() {
            Some(controller) => (
                controller
                    .log
                    .get(actor.playback.logged..)
                    .unwrap_or(&[])
                    .to_vec(),
                controller.log.len(),
            ),
            None => (Vec::new(), actor.playback.logged),
        };
        for line in &new_lines {
            println!("scene kfm: {line}");
        }
        actor.playback.logged = total;
        let Some(pose) = pose else {
            continue;
        };
        let visibility = actor
            .playback
            .controller
            .as_ref()
            .and_then(|controller| controller.current_visibility());

        actor.skeleton.reset_locals();
        for (name, xform) in pose {
            if let Some(&node) = actor.skeleton.name_to_node.get(&name) {
                actor.skeleton.locals[node] = xform;
            }
        }
        actor.skeleton.compute_worlds();

        for part in &actor.parts {
            if let Some(node) = &part.visibility_node {
                let visible = visibility
                    .as_ref()
                    .and_then(|map| map.get(node))
                    .copied()
                    .unwrap_or(false);
                if let Some(handle) = &part.material {
                    if let Some(mut material) = materials.get_mut(handle) {
                        material.base.base_color =
                            Color::srgba(1.0, 1.0, 1.0, if visible { 1.0 } else { 0.0 });
                    }
                }
            }

            let (positions, normals) = if let Some(skin) = &part.skin {
                skin_positions(
                    skin,
                    &actor.skeleton.worlds,
                    &part.base_positions,
                    &part.base_normals,
                )
            } else if let Some(rigid) = &part.rigid {
                crate::rigid_positions(
                    rigid,
                    &actor.skeleton.worlds,
                    &part.base_positions,
                    &part.base_normals,
                )
            } else {
                continue;
            };
            if let Some(mut mesh) = meshes.get_mut(&part.mesh) {
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
                mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal 2.0.0.0b manifest with the given `(event_code, kf_file_name)`
    /// pairs and no transitions (same byte layout as the parser tests).
    fn kfm_bytes(animations: &[(i32, &str)]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b";Gamebryo KFM File Version 2.0.0.0b\n");
        bytes.push(1);
        for text in ["..\\..\\..\\reschar\\Fighter-m\\set200.nif", "Bip01"] {
            bytes.extend_from_slice(&(text.len() as i32).to_le_bytes());
            bytes.extend_from_slice(text.as_bytes());
        }
        bytes.extend_from_slice(&1i32.to_le_bytes());
        bytes.extend_from_slice(&0i32.to_le_bytes());
        bytes.extend_from_slice(&0.25f32.to_le_bytes());
        bytes.extend_from_slice(&0.1f32.to_le_bytes());
        bytes.extend_from_slice(&(animations.len() as i32).to_le_bytes());
        for (code, kf) in animations {
            bytes.extend_from_slice(&code.to_le_bytes());
            bytes.extend_from_slice(&(kf.len() as i32).to_le_bytes());
            bytes.extend_from_slice(kf.as_bytes());
            bytes.extend_from_slice(&0i32.to_le_bytes()); // index
            bytes.extend_from_slice(&0i32.to_le_bytes()); // transitions
        }
        bytes.extend_from_slice(&0i32.to_le_bytes()); // unknown int 3
        bytes
    }

    #[test]
    fn resolves_avatar_slots_and_phases_by_kf_name() {
        let kfm = fiesta_nif::parse_kfm(&kfm_bytes(&[
            (10100010, "Fig-m_Bip01_Avatar_0_Pose.kf"),
            (10101010, "Fig-m_Bip01_Avatar_1_Pose.kf"),
            (10101020, "Fig-m_Bip01_Avatar_1_ActivePose.kf"),
            // Shipped spellings: `ActoiveEndPose`, `ActivePoseEndPose`.
            (10101030, "Fig-m_Bip01_Avatar_1_ActoiveEndPose.kf"),
            (10101031, "Fig-m_Bip01_Avatar_1_ActivePoseEndPose.kf"),
            (1, "Fig-m_Bip01_Avatar_1_Endtoreturn.kf"),
        ]))
        .expect("kfm");
        assert_eq!(avatar_event_code(&kfm, 0, AvatarPhase::Pose), Some(10100010));
        assert_eq!(avatar_event_code(&kfm, 1, AvatarPhase::Pose), Some(10101010));
        assert_eq!(
            avatar_event_code(&kfm, 1, AvatarPhase::ActivePose),
            Some(10101020)
        );
        assert_eq!(
            avatar_event_code(&kfm, 1, AvatarPhase::ActiveEndPose),
            Some(10101030)
        );
        assert_eq!(
            avatar_event_code(&kfm, 1, AvatarPhase::Endtoreturn),
            Some(1)
        );
        assert_eq!(avatar_event_code(&kfm, 3, AvatarPhase::Pose), None);
    }

    #[test]
    fn resolves_create_phases_by_kf_name() {
        let kfm = fiesta_nif::parse_kfm(&kfm_bytes(&[
            (102010, "Fig-m_Bip01_Avatar_CreatePose.kf"),
            (102020, "Fig-m_Bip01_Avatar_CreateSelect.kf"),
            (102030, "Fig-m_NorStd_One_Bip01_NorStd_One.kf"),
        ]))
        .expect("kfm");
        assert_eq!(
            create_event_code(&kfm, CreatePhase::CreatePose),
            Some(102010)
        );
        assert_eq!(
            create_event_code(&kfm, CreatePhase::CreateSelect),
            Some(102020)
        );
        assert_eq!(create_event_code(&kfm, CreatePhase::Idle), Some(102030));
    }

    #[test]
    fn model_path_follows_the_kfm_reference() {
        let kfm = fiesta_nif::parse_kfm(&kfm_bytes(&[])).expect("kfm");
        let dir = Path::new("C:\\client\\resmenu\\charselect\\CharSelectAni");
        let path = kfm_model_path(&kfm, dir);
        let expected = Path::new("reschar").join("Fighter-m").join("set200.nif");
        assert!(path.ends_with(&expected), "got {}", path.display());
    }
}
