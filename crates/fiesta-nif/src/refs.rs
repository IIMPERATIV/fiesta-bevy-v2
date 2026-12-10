//! Authored block references and root reachability.
//!
//! A NIF block can parse correctly and still never participate in the file:
//! only blocks reachable from the trailer roots are part of the authored
//! graph. The corpus audit uses this walk to separate reachable blocks from
//! orphans instead of counting parsed blocks as if they were all applied.
//!
//! The walk is structural. It follows every `BlockRef` the parser stores,
//! including refs nested in owned sub-structs (`AvObject`, `DynamicEffect`,
//! `ControllerSequence`, `BoneLodController`). A new typed block with a ref
//! field must be added to [`block_references`]; the exhaustive match makes
//! that a compile error rather than a silent reachability gap.

use crate::blocks::{
    AvObject, BlendInterpolator, Block, BlockRef, BoneLodController, Camera, CollisionData,
    ControlledBlock, ControllerManager, ControllerSequence, DynamicEffect, FlipController,
    GeomMorpherController, GeometryData, Light, LookAtInterpolator, MultiTargetTransformController,
    Node, ObjectNet, PSysAgeDeathModifier, PSysBombModifier, PSysCollider,
    PSysColliderManager, PSysColorModifier, PSysDragModifier, PSysEmitter, PSysEmitterCtlr,
    PSysGravityModifier, PSysMeshEmitter, PSysMeshUpdateModifier, PSysModifier, PSysVolumeEmitter,
    ParticleSystem, PathInterpolator, PixelData, Point3Interpolator, Portal, Room, RoomGroup,
    SkinInstance, TexDesc, Texturing, TimeController, TransformController,
    TransformInterpolator, TriGeom,
};
use crate::file::Nif;

fn push(out: &mut Vec<BlockRef>, reference: BlockRef) {
    if reference >= 0 {
        out.push(reference);
    }
}

fn push_all(out: &mut Vec<BlockRef>, references: &[BlockRef]) {
    out.extend(references.iter().copied().filter(|reference| *reference >= 0));
}

fn object_net(out: &mut Vec<BlockRef>, base: &ObjectNet) {
    push_all(out, &base.extra_data);
    push(out, base.controller);
}

fn av_object(out: &mut Vec<BlockRef>, av: &AvObject) {
    object_net(out, &av.base);
    push_all(out, &av.properties);
    push(out, av.collision);
}

fn node(out: &mut Vec<BlockRef>, node: &Node) {
    av_object(out, &node.av);
    push_all(out, &node.children);
    push_all(out, &node.effects);
}

fn tri_geom(out: &mut Vec<BlockRef>, geom: &TriGeom) {
    av_object(out, &geom.av);
    push(out, geom.data);
    push(out, geom.skin);
}

fn tex_desc(out: &mut Vec<BlockRef>, desc: &TexDesc) {
    push(out, desc.source);
}

fn texturing(out: &mut Vec<BlockRef>, texturing: &Texturing) {
    object_net(out, &texturing.base);
    for desc in [
        texturing.base_texture.as_ref(),
        texturing.dark_texture.as_ref(),
        texturing.detail_texture.as_ref(),
        texturing.gloss_texture.as_ref(),
        texturing.glow_texture.as_ref(),
        texturing.bump_texture.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        tex_desc(out, desc);
    }
    for desc in texturing.decal_textures.iter().flatten() {
        tex_desc(out, desc);
    }
    for shader in &texturing.shader_textures {
        if let Some(desc) = shader.texture.as_ref() {
            tex_desc(out, desc);
        }
    }
}

fn geometry(out: &mut Vec<BlockRef>, geom: &GeometryData) {
    push(out, geom.additional);
}

fn time_controller(out: &mut Vec<BlockRef>, base: &TimeController) {
    push(out, base.next);
    push(out, base.target);
}

fn transform_controller(out: &mut Vec<BlockRef>, controller: &TransformController) {
    time_controller(out, &controller.base);
    push(out, controller.interpolator);
}

fn blend_interpolator(out: &mut Vec<BlockRef>, blend: &BlendInterpolator) {
    for item in &blend.items {
        push(out, item.interpolator);
    }
    push(out, blend.single_interpolator);
}

fn controlled_block(out: &mut Vec<BlockRef>, block: &ControlledBlock) {
    push(out, block.interpolator);
    push(out, block.controller);
    push(out, block.string_palette);
}

fn controller_sequence(out: &mut Vec<BlockRef>, sequence: &ControllerSequence) {
    for block in &sequence.controlled_blocks {
        controlled_block(out, block);
    }
    push(out, sequence.text_keys);
    push(out, sequence.manager);
    push(out, sequence.string_palette);
}

fn controller_manager(out: &mut Vec<BlockRef>, manager: &ControllerManager) {
    time_controller(out, &manager.base);
    push_all(out, &manager.sequences);
    push(out, manager.object_palette);
}

fn dynamic_effect(out: &mut Vec<BlockRef>, effect: &DynamicEffect) {
    av_object(out, &effect.av);
    push_all(out, &effect.affected_nodes);
}

fn light(out: &mut Vec<BlockRef>, light: &Light) {
    dynamic_effect(out, &light.effect);
}

fn psys_modifier(out: &mut Vec<BlockRef>, modifier: &PSysModifier) {
    push(out, modifier.target);
}

fn psys_emitter(out: &mut Vec<BlockRef>, emitter: &PSysEmitter) {
    psys_modifier(out, &emitter.base);
}

fn psys_volume_emitter(out: &mut Vec<BlockRef>, emitter: &PSysVolumeEmitter) {
    psys_emitter(out, &emitter.base);
    push(out, emitter.emitter_object);
}

fn psys_collider(out: &mut Vec<BlockRef>, collider: &PSysCollider) {
    push(out, collider.spawn_modifier);
    push(out, collider.parent);
    push(out, collider.next_collider);
    push(out, collider.collider_object);
}

fn bone_lod_controller(out: &mut Vec<BlockRef>, controller: &BoneLodController) {
    time_controller(out, &controller.base);
    for group in &controller.node_groups {
        push_all(out, &group.nodes);
    }
    for group in &controller.shape_groups {
        for info in &group.infos {
            push(out, info.shape);
            push(out, info.skin_instance);
        }
    }
    push_all(out, &controller.shape_group_refs);
}

fn camera(out: &mut Vec<BlockRef>, camera: &Camera) {
    av_object(out, &camera.av);
    push(out, camera.scene);
    push_all(out, &camera.screen_polygons);
    push_all(out, &camera.screen_textures);
}

/// Every authored block reference stored directly or indirectly in `block`.
///
/// Null refs (`-1`) are dropped; the result keeps authored order and may
/// contain duplicates. The match is exhaustive on purpose: adding a typed
/// block with a ref field cannot silently bypass the reachability walk.
pub fn block_references(block: &Block) -> Vec<BlockRef> {
    let mut out = Vec::new();
    match block {
        Block::Node(value) => node(&mut out, value),
        Block::TriStrips(value) | Block::TriShape(value) => tri_geom(&mut out, value),
        Block::TriStripsData(value) => geometry(&mut out, &value.geom),
        Block::TriShapeData(value) => geometry(&mut out, &value.geom),
        Block::Material(value) => object_net(&mut out, &value.base),
        Block::ZBuffer(value) => object_net(&mut out, &value.base),
        Block::VertexColor(value) => object_net(&mut out, &value.base),
        Block::Texturing(value) => texturing(&mut out, value),
        Block::SourceTexture(value) => {
            object_net(&mut out, &value.base);
            push(&mut out, value.pixel_data);
        }
        Block::Alpha(value) => object_net(&mut out, &value.base),
        Block::Stencil(value) => object_net(&mut out, &value.base),
        Block::CollisionData(value) => {
            let CollisionData { target, .. } = value;
            push(&mut out, *target);
        }
        Block::TransformController(value) | Block::KeyframeController(value) => {
            transform_controller(&mut out, value);
        }
        Block::AlphaController(value) => {
            time_controller(&mut out, &value.base);
            push(&mut out, value.interpolator);
        }
        Block::VisController(value) => {
            time_controller(&mut out, &value.base);
            push(&mut out, value.interpolator);
        }
        Block::TextureTransformController(value) => {
            time_controller(&mut out, &value.base);
            push(&mut out, value.interpolator);
        }
        Block::FlipController(value) => {
            let FlipController { base, interpolator, sources, .. } = value;
            time_controller(&mut out, base);
            push(&mut out, *interpolator);
            push_all(&mut out, sources);
        }
        Block::BillboardNode(value) => node(&mut out, &value.node),
        Block::LodNode(value) => {
            node(&mut out, &value.node);
            push(&mut out, value.lod_data);
        }
        Block::SortAdjustNode(value) => node(&mut out, &value.node),
        Block::RoomGroup(value) => {
            let RoomGroup { node: base, shell, rooms } = value;
            node(&mut out, base);
            push(&mut out, *shell);
            push_all(&mut out, rooms);
        }
        Block::PixelData(value) => {
            let PixelData { palette, .. } = value;
            push(&mut out, *palette);
        }
        Block::TransformInterpolator(value) => {
            let TransformInterpolator { data, .. } = value;
            push(&mut out, *data);
        }
        Block::FloatInterpolator(value) => push(&mut out, value.data),
        Block::BoolInterpolator(value) => push(&mut out, value.data),
        Block::BlendFloatInterpolator(value) => blend_interpolator(&mut out, &value.base),
        Block::BlendBoolInterpolator(value) => blend_interpolator(&mut out, &value.base),
        Block::BlendAccumTransformInterpolator(value) => {
            blend_interpolator(&mut out, &value.base);
        }
        Block::PathInterpolator(value) => {
            let PathInterpolator { path_data, percent_data, .. } = value;
            push(&mut out, *path_data);
            push(&mut out, *percent_data);
        }
        Block::MultiTargetTransformController(value) => {
            let MultiTargetTransformController { base, extra_targets } = value;
            time_controller(&mut out, base);
            push_all(&mut out, extra_targets);
        }
        Block::SkinInstance(value) => {
            let SkinInstance { data, partition, skeleton_root, bones } = value;
            push(&mut out, *data);
            push(&mut out, *partition);
            push(&mut out, *skeleton_root);
            push_all(&mut out, bones);
        }
        Block::MaterialColorController(value) => {
            time_controller(&mut out, &value.base);
            push(&mut out, value.interpolator);
        }
        Block::TextureEffect(value) => {
            dynamic_effect(&mut out, &value.effect);
            push(&mut out, value.source_texture);
        }
        Block::DirectionalLight(value) | Block::AmbientLight(value) => {
            light(&mut out, value);
        }
        Block::PointLight(value) => light(&mut out, &value.light),
        Block::SpotLight(value) => light(&mut out, &value.point.light),
        Block::Room(value) => {
            let Room { node: base, in_portals, out_portals, fixtures, .. } = value;
            node(&mut out, base);
            push_all(&mut out, in_portals);
            push_all(&mut out, out_portals);
            push_all(&mut out, fixtures);
        }
        Block::Point3Interpolator(value) => {
            let Point3Interpolator { data, .. } = value;
            push(&mut out, *data);
        }
        Block::BoneLodController(value) => bone_lod_controller(&mut out, value),
        Block::Camera(value) => camera(&mut out, value),
        Block::Portal(value) => {
            let Portal { av, adjoint, .. } = value;
            av_object(&mut out, av);
            push(&mut out, *adjoint);
        }
        Block::ControllerSequence(value) => controller_sequence(&mut out, value),
        Block::BSplineCompTransformInterpolator(value) => {
            push(&mut out, value.spline_data);
            push(&mut out, value.basis_data);
        }
        Block::BSplineCompFloatInterpolator(value) => {
            push(&mut out, value.spline_data);
            push(&mut out, value.basis_data);
        }
        Block::BSplineCompPoint3Interpolator(value) => {
            push(&mut out, value.spline_data);
            push(&mut out, value.basis_data);
        }
        Block::ControllerManager(value) => controller_manager(&mut out, value),
        Block::PSysBombModifier(value) => {
            let PSysBombModifier { base, bomb_object, .. } = value;
            psys_modifier(&mut out, base);
            push(&mut out, *bomb_object);
        }
        Block::GeomMorpherController(value) => {
            let GeomMorpherController { base, data, interpolators, .. } = value;
            time_controller(&mut out, base);
            push(&mut out, *data);
            push_all(&mut out, interpolators);
        }
        Block::ParticleSystem(value) => {
            let ParticleSystem { geom, modifiers, .. } = value;
            tri_geom(&mut out, geom);
            push_all(&mut out, modifiers);
        }
        Block::PSysData(value) => {
            geometry(&mut out, &value.geom);
            if let Some(mesh) = value.mesh.as_ref() {
                push(&mut out, mesh.particle_meshes);
            }
        }
        Block::PSysEmitterCtlr(value) => {
            let PSysEmitterCtlr { base, interpolator, visibility_interpolator, .. } = value;
            time_controller(&mut out, base);
            push(&mut out, *interpolator);
            push(&mut out, *visibility_interpolator);
        }
        Block::PSysUpdateCtlr(value) | Block::PSysResetOnLoopCtlr(value) => {
            time_controller(&mut out, value);
        }
        Block::PSysAgeDeathModifier(value) => {
            let PSysAgeDeathModifier { base, spawn_modifier, .. } = value;
            psys_modifier(&mut out, base);
            push(&mut out, *spawn_modifier);
        }
        Block::PSysBoundUpdateModifier(value) => psys_modifier(&mut out, &value.base),
        Block::PSysColorModifier(value) => {
            let PSysColorModifier { base, data } = value;
            psys_modifier(&mut out, base);
            push(&mut out, *data);
        }
        Block::PSysGrowFadeModifier(value) => psys_modifier(&mut out, &value.base),
        Block::PSysSpawnModifier(value) => psys_modifier(&mut out, &value.base),
        Block::PSysPositionModifier(value) => psys_modifier(&mut out, value),
        Block::PSysBoxEmitter(value) => psys_volume_emitter(&mut out, &value.base),
        Block::PSysSphereEmitter(value) => psys_volume_emitter(&mut out, &value.base),
        Block::PSysCylinderEmitter(value) => psys_volume_emitter(&mut out, &value.base),
        Block::PSysGravityModifier(value) => {
            let PSysGravityModifier { base, gravity_object, .. } = value;
            psys_modifier(&mut out, base);
            push(&mut out, *gravity_object);
        }
        Block::PSysRotationModifier(value) => psys_modifier(&mut out, &value.base),
        Block::PSysColliderManager(value) => {
            let PSysColliderManager { base, collider } = value;
            psys_modifier(&mut out, base);
            push(&mut out, *collider);
        }
        Block::PSysMeshEmitter(value) => {
            let PSysMeshEmitter { base, emitter_meshes, .. } = value;
            psys_emitter(&mut out, base);
            push_all(&mut out, emitter_meshes);
        }
        Block::PSysMeshUpdateModifier(value) => {
            let PSysMeshUpdateModifier { base, meshes } = value;
            psys_modifier(&mut out, base);
            push_all(&mut out, meshes);
        }
        Block::PSysDragModifier(value) => {
            let PSysDragModifier { base, drag_object, .. } = value;
            psys_modifier(&mut out, base);
            push(&mut out, *drag_object);
        }
        Block::PSysPlanarCollider(value) => psys_collider(&mut out, &value.base),
        Block::PSysSphericalCollider(value) => psys_collider(&mut out, value),
        Block::LookAtInterpolator(value) => {
            let LookAtInterpolator {
                look_at,
                translation_interpolator,
                roll_interpolator,
                scale_interpolator,
                ..
            } = value;
            push(&mut out, *look_at);
            push(&mut out, *translation_interpolator);
            push(&mut out, *roll_interpolator);
            push(&mut out, *scale_interpolator);
        }
        Block::AvObjectPalette(value) => {
            push(&mut out, value.scene);
            for (_, reference) in &value.objects {
                push(&mut out, *reference);
            }
        }
        // Typed blocks without any block reference, plus raw preserved bytes.
        // Kept as an explicit list so a new variant forces a decision above.
        Block::StringExtra(_)
        | Block::ShaderExtra(_)
        | Block::ToonExtra(_)
        | Block::TextKeyExtra(_)
        | Block::IntegerExtra(_)
        | Block::BooleanExtra(_)
        | Block::Specular(_)
        | Block::Dither(_)
        | Block::Fog(_)
        | Block::RangeLodData(_)
        | Block::Shade(_)
        | Block::IntegersExtra(_)
        | Block::FloatExtra(_)
        | Block::Palette(_)
        | Block::TransformData(_)
        | Block::FloatData(_)
        | Block::PosData(_)
        | Block::BoolData(_)
        | Block::SkinData(_)
        | Block::SkinPartition(_)
        | Block::BSplineData(_)
        | Block::BSplineBasisData(_)
        | Block::MorphData(_)
        | Block::PSysEmitterCtlrData(_)
        | Block::ColorExtra(_)
        | Block::StringPalette(_)
        | Block::ColorData(_)
        | Block::Opaque(..) => {}
    }
    out
}

/// Blocks reachable from the trailer roots, one flag per block index.
///
/// Invalid roots and invalid references are ignored; they are counted by the
/// parser/audit elsewhere. A file without roots has no reachable block.
pub fn reachable_blocks(roots: &[BlockRef], blocks: &[Block]) -> Vec<bool> {
    let mut reached = vec![false; blocks.len()];
    let mut stack: Vec<usize> = roots
        .iter()
        .copied()
        .filter(|root| *root >= 0 && (*root as usize) < blocks.len())
        .map(|root| root as usize)
        .collect();
    while let Some(index) = stack.pop() {
        if reached[index] {
            continue;
        }
        reached[index] = true;
        for reference in block_references(&blocks[index]) {
            let target = reference as usize;
            if reference >= 0 && target < blocks.len() && !reached[target] {
                stack.push(target);
            }
        }
    }
    reached
}

impl Nif {
    /// One flag per block: `true` when a trailer root can reach it.
    pub fn reachable_blocks(&self) -> Vec<bool> {
        reachable_blocks(&self.roots, &self.blocks)
    }

    /// Block indices that no trailer root can reach.
    pub fn orphan_blocks(&self) -> Vec<usize> {
        self.reachable_blocks()
            .into_iter()
            .enumerate()
            .filter_map(|(index, reached)| (!reached).then_some(index))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::{ControlledBlock, TransformInterpolator};

    #[test]
    fn root_reachability_marks_orphans() {
        let mut root = Node::default();
        root.children = vec![1, -1];
        let mut child = Node::default();
        child.children = vec![99];
        let blocks = vec![
            Block::Node(root),
            Block::Node(child),
            Block::Node(Node::default()),
        ];
        let reached = reachable_blocks(&[0], &blocks);
        assert_eq!(reached, vec![true, true, false]);
    }

    #[test]
    fn rootless_file_has_only_orphans() {
        let blocks = vec![Block::Node(Node::default())];
        assert_eq!(reachable_blocks(&[], &blocks), vec![false]);
        assert_eq!(reachable_blocks(&[-1, 7], &blocks), vec![false]);
    }

    #[test]
    fn nested_references_are_followed() {
        // Texturing: base ObjectNet plus base/decal/shader texture slots.
        let mut texturing = Texturing::default();
        texturing.base.controller = 10;
        texturing.base_texture = Some(TexDesc { source: 11, ..TexDesc::default() });
        texturing.decal_textures = vec![Some(TexDesc { source: 12, ..TexDesc::default() })];
        texturing.shader_textures = vec![crate::blocks::ShaderTexDesc {
            texture: Some(TexDesc { source: 13, ..TexDesc::default() }),
            map_id: 1,
        }];
        assert_eq!(block_references(&Block::Texturing(texturing)), vec![10, 11, 12, 13]);

        // ControllerSequence: refs inside owned ControlledBlock values.
        let mut sequence = ControllerSequence::default();
        sequence.controlled_blocks = vec![ControlledBlock {
            interpolator: 20,
            controller: 21,
            string_palette: 22,
            ..ControlledBlock::default()
        }];
        sequence.text_keys = 23;
        sequence.manager = 24;
        sequence.string_palette = 25;
        assert_eq!(
            block_references(&Block::ControllerSequence(sequence)),
            vec![20, 21, 22, 23, 24, 25]
        );

        // TransformInterpolator carries its data block.
        let interpolator = TransformInterpolator { data: 30, ..TransformInterpolator::default() };
        assert_eq!(
            block_references(&Block::TransformInterpolator(interpolator)),
            vec![30]
        );
    }
}
