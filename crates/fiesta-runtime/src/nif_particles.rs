//! Particle data extraction from NIF scenes (F3.15).
//!
//! `NiParticleSystem` blocks and their modifiers are file data: emitter
//! parameters, gravity, grow/fade time, colour keys and the authored initial
//! particles. The simulation and the rendering stay in the game; this module
//! only reads the authored values so no scene code matches blocks.

use bevy::prelude::{AlphaMode, Mat4, Quat, Vec3};
use fiesta_nif::{Block, BlockRef, BoolKey, MeshParticleData, Nif, PSysCtlrKind, TimeController};

use crate::map_animation::{ColorTrack, FloatTrack, block_ref, cycle_controller_time};
use crate::mesh::MeshBuilder;
use crate::render_state::RenderState;
use crate::scene_graph::av_matrix;
use crate::texture::{TextureRef, find_texture};

/// Authored emitter parameters from `NiPSysBoxEmitter` / volume emitters.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ParticleShape {
    /// No authored volume block; the historical radius fallback applies.
    #[default]
    Point,
    Box {
        width: f32,
        height: f32,
        depth: f32,
    },
    Sphere {
        radius: f32,
    },
    Cylinder {
        radius: f32,
        height: f32,
    },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ParticleEmitter {
    pub speed: f32,
    pub speed_var: f32,
    pub declination: f32,
    pub declination_var: f32,
    pub planar_angle: f32,
    pub planar_angle_var: f32,
    pub initial_radius: f32,
    pub radius_var: f32,
    pub initial_color: [f32; 4],
    pub life: f32,
    pub life_var: f32,
    pub shape: ParticleShape,
    /// `NiPSysVolumeEmitter.Emitter Object` relative to the particle system,
    /// or identity when absent. Volume samples and velocity are authored in
    /// this object's local space.
    pub object: Mat4,
}

/// Gamebryo's volume sampling for one emitter. The closure is called in the
/// same order as the client: shape coordinates first, then the caller's
/// velocity/radius/life draws.
pub fn sample_emitter_position(
    shape: ParticleShape,
    fallback_radius: f32,
    mut unit: impl FnMut() -> f32,
) -> Vec3 {
    match shape {
        ParticleShape::Point => {
            let radius = fallback_radius.max(0.5);
            let angle = unit() * std::f32::consts::TAU;
            let z = unit() * 2.0 - 1.0;
            let r = (1.0 - z * z).sqrt();
            Vec3::new(r * angle.cos(), r * angle.sin(), z) * radius
        }
        ParticleShape::Box {
            width,
            height,
            depth,
        } => {
            let width = width.abs();
            let height = height.abs();
            let depth = depth.abs();
            if width + height + depth > 1e-4 {
                Vec3::new(
                    (unit() - 0.5) * width,
                    (unit() - 0.5) * height,
                    (unit() - 0.5) * depth,
                )
            } else {
                // An authored zero-size box is a point emitter at the volume
                // centre. The emitter radius is the particle size (the client
                // writes it into `NiPSysData.sizes`), not a spawn volume, so
                // reusing it here scattered births across a ball as wide as
                // the smoke puffs themselves. Only a system with no volume
                // block at all (`ParticleShape::Point`) keeps the historical
                // radius fallback.
                Vec3::ZERO
            }
        }
        ParticleShape::Sphere { radius } => {
            let radius = radius * unit();
            let phi = unit() * std::f32::consts::TAU;
            let theta = unit() * std::f32::consts::TAU;
            let sin_theta = theta.sin();
            Vec3::new(
                radius * sin_theta * phi.cos(),
                radius * sin_theta * phi.sin(),
                radius * theta.cos(),
            )
        }
        ParticleShape::Cylinder { radius, height } => {
            let radius = radius * unit();
            let phi = unit() * std::f32::consts::TAU;
            let z = height * (unit() - 0.5);
            Vec3::new(radius * phi.cos(), radius * phi.sin(), z)
        }
    }
}

/// One initial particle as authored in the system data.
#[derive(Clone, Copy, Debug)]
pub struct ParticleSeed {
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    pub radius: f32,
    pub generation: u16,
    /// `NiParticlesData.rotations` (quaternion) converted to an axis.
    pub rotation_axis: Option<Vec3>,
    /// `NiParticlesData.rotation_angles`, or the quaternion angle.
    pub rotation_angle: Option<f32>,
    /// `NiPSysData.rotation_speeds`.
    pub rotation_speed: Option<f32>,
}

/// One authored emitter mesh in particle-system space.
#[derive(Clone, Debug, Default)]
pub struct MeshSurface {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    /// Authored emission axis transformed into particle-system space.
    pub emission_axis: Vec3,
}

/// `NiPSysMeshEmitter` data. Positions, normals and the emission axis are
/// relative to the particle system, not the scene root.
#[derive(Clone, Debug, Default)]
pub struct MeshEmitter {
    pub surfaces: Vec<MeshSurface>,
    /// Raw `NiPSysMeshEmitter.initial_velocity_type`.
    pub velocity_type: u32,
    /// Raw `NiPSysMeshEmitter.emission_type`.
    pub emission_type: u32,
}

/// One sampled mesh-emitter position, surface normal and emission axis.
#[derive(Clone, Copy, Debug)]
pub struct MeshSample {
    pub position: Vec3,
    pub normal: Vec3,
    pub axis: Vec3,
}

impl MeshEmitter {
    /// Gamebryo's mesh emission: pick a mesh, then a vertex/face/edge
    /// according to the authored emission type.
    pub fn sample(&self, mut unit: impl FnMut() -> f32) -> Option<MeshSample> {
        if self.surfaces.is_empty() {
            return None;
        }
        let surface_index =
            ((unit() * self.surfaces.len() as f32) as usize).min(self.surfaces.len() - 1);
        let surface = &self.surfaces[surface_index];
        if surface.positions.is_empty() {
            return None;
        }
        let vertex = |index: usize| surface.positions[index.min(surface.positions.len() - 1)];
        let normal = |index: usize| surface.normals.get(index).copied().unwrap_or(Vec3::Z);
        let triangle_at = |index: usize| surface.triangles.get(index).copied().unwrap_or([0, 0, 0]);

        let (position, sampled_normal) = match self.emission_type {
            0 => {
                let index = ((unit() * (surface.positions.len() - 1) as f32) as usize)
                    .min(surface.positions.len() - 1);
                (vertex(index), normal(index))
            }
            1 | 3 => {
                if surface.triangles.is_empty() {
                    let index = (unit() * (surface.positions.len() - 1) as f32) as usize;
                    (vertex(index), normal(index))
                } else {
                    let mut index = ((unit() * surface.triangles.len() as f32) as usize)
                        .min(surface.triangles.len() - 1);
                    let mut tri = triangle_at(index);
                    for _ in 0..6 {
                        if tri[0] != tri[1] && tri[0] != tri[2] && tri[1] != tri[2] {
                            break;
                        }
                        index = (index + 1) % surface.triangles.len();
                        tri = triangle_at(index);
                    }
                    let a = vertex(tri[0] as usize);
                    let b = vertex(tri[1] as usize);
                    let c = vertex(tri[2] as usize);
                    let mut position = (a + b + c) / 3.0;
                    if self.emission_type == 3 {
                        let dir1 = b - a;
                        let dir2 = c - a;
                        position = a + unit().sqrt() * (unit() * dir2 - dir1) + dir1;
                    }
                    let n = (normal(tri[0] as usize)
                        + normal(tri[1] as usize)
                        + normal(tri[2] as usize))
                        / 3.0;
                    (position, n)
                }
            }
            2 | 4 => {
                if surface.triangles.is_empty() {
                    let index = (unit() * (surface.positions.len() - 1) as f32) as usize;
                    (vertex(index), normal(index))
                } else {
                    let tri = triangle_at(
                        ((unit() * surface.triangles.len() as f32) as usize)
                            .min(surface.triangles.len() - 1),
                    );
                    let edge = ((unit() * 3.0) as usize).min(2);
                    let (a_index, b_index) = match edge {
                        0 => (tri[0] as usize, tri[1] as usize),
                        1 => (tri[1] as usize, tri[2] as usize),
                        _ => (tri[2] as usize, tri[0] as usize),
                    };
                    let a = vertex(a_index);
                    let b = vertex(b_index);
                    let position = if self.emission_type == 4 {
                        a + (b - a) * unit()
                    } else {
                        (a + b) / 2.0
                    };
                    (position, (normal(a_index) + normal(b_index)) / 2.0)
                }
            }
            _ => {
                let index = (unit() * (surface.positions.len() - 1) as f32) as usize;
                (vertex(index), normal(index))
            }
        };

        Some(MeshSample {
            position,
            normal: sampled_normal.normalize_or_zero(),
            axis: surface.emission_axis,
        })
    }
}

/// Pool and template state of a `NiMeshParticleSystem`.
#[derive(Clone, Debug, Default)]
pub struct MeshUpdate {
    pub templates: Vec<BlockRef>,
    /// `NiMeshPSysData.particle_meshes`; a node whose shape children are the
    /// template fallback when the update modifier carries no template list.
    pub particle_meshes: Option<BlockRef>,
    pub default_pool_size: u32,
    pub fill_pools_on_load: bool,
    pub generation_pool_sizes: Vec<u32>,
}

/// One mesh particle's transform after `NiPSysMeshUpdateModifier::Update`.
#[derive(Clone, Copy, Debug)]
pub struct MeshParticleTransform {
    pub mesh: usize,
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: f32,
    pub age: f32,
}

/// Gamebryo's mesh-particle update: generation selects the template, the
/// particle position/rotation/size/radius drive the clone.
#[allow(clippy::too_many_arguments)]
pub fn mesh_particle_transform(
    mesh_count: usize,
    generation: u16,
    position: Vec3,
    rotation_angle: f32,
    rotation_axis: Vec3,
    size: f32,
    radius: f32,
    age: f32,
) -> Option<MeshParticleTransform> {
    if mesh_count == 0 {
        return None;
    }
    let mesh = (generation as usize).min(mesh_count - 1);
    Some(MeshParticleTransform {
        mesh,
        translation: position,
        rotation: Quat::from_axis_angle(rotation_axis.normalize_or_zero(), rotation_angle),
        scale: size * radius,
        age,
    })
}

/// Authored geometry of one mesh-particle template.
#[derive(Clone, Debug)]
pub struct MeshTemplate {
    pub block: usize,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub texture: Option<TextureRef>,
    /// `NiMaterialProperty.diffuse` (RGBA), white when absent.
    pub diffuse: [f32; 4],
    pub alpha_blend: bool,
    /// Full authored alpha/depth/stencil/cull state for the template material.
    pub render_state: RenderState,
}

/// Template block indices for a mesh-particle system. The explicit
/// `NiPSysMeshUpdateModifier.meshes` list wins; otherwise the
/// `NiMeshPSysData.particle_meshes` node's shape children are used.
pub fn mesh_template_blocks(nif: &Nif, recipe: &ParticleRecipe) -> Vec<usize> {
    let Some(update) = recipe.mesh_update.as_ref() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for &template in &update.templates {
        collect_mesh_template(nif, template, 0, &mut out);
    }
    if out.is_empty() {
        if let Some(reference) = update.particle_meshes {
            collect_mesh_template(nif, reference, 0, &mut out);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn collect_mesh_template(nif: &Nif, reference: BlockRef, depth: usize, out: &mut Vec<usize>) {
    if depth > 8 || reference < 0 {
        return;
    }
    match nif.blocks.get(reference as usize) {
        Some(Block::TriShape(_)) | Some(Block::TriStrips(_)) => out.push(reference as usize),
        Some(Block::Node(node)) => {
            for &child in &node.children {
                collect_mesh_template(nif, child, depth + 1, out);
            }
        }
        _ => {}
    }
}

/// Builds one authored template's geometry and material inputs.
pub fn mesh_template(nif: &Nif, index: usize) -> Option<MeshTemplate> {
    let block = nif.blocks.get(index)?;
    let geom = match block {
        Block::TriShape(geom) | Block::TriStrips(geom) => geom,
        _ => return None,
    };
    let mut builder = MeshBuilder::default();
    match block {
        Block::TriShape(geom) => {
            let Block::TriShapeData(data) = block_ref(nif, geom.data)? else {
                return None;
            };
            let base = builder.add_geometry(&data.geom, &geom.av, true);
            builder.add_triangles(base, &data.triangles);
        }
        Block::TriStrips(geom) => {
            let Block::TriStripsData(data) = block_ref(nif, geom.data)? else {
                return None;
            };
            let base = builder.add_geometry(&data.geom, &geom.av, true);
            builder.add_strips(base, &data.strip_lengths, &data.points);
        }
        _ => return None,
    }
    if builder.positions.is_empty() || builder.indices.is_empty() {
        return None;
    }
    let render_state = RenderState::from_properties(nif, &geom.av.properties);
    let diffuse = match crate::scene_build::find_material_index(nif, geom) {
        Some(index) => match block_ref(nif, index as i32) {
            Some(Block::Material(material)) => [
                material.diffuse.r,
                material.diffuse.g,
                material.diffuse.b,
                material.alpha,
            ],
            _ => [1.0; 4],
        },
        None => [1.0; 4],
    };
    Some(MeshTemplate {
        block: index,
        positions: builder.positions,
        normals: builder.normals,
        uvs: builder.uvs,
        indices: builder.indices,
        texture: find_texture(nif, geom),
        diffuse,
        alpha_blend: render_state.alpha_mode() == AlphaMode::Blend,
        render_state,
    })
}

pub fn mesh_templates(nif: &Nif, recipe: &ParticleRecipe) -> Vec<MeshTemplate> {
    mesh_template_blocks(nif, recipe)
        .into_iter()
        .filter_map(|index| mesh_template(nif, index))
        .collect()
}

/// Live particle state used by the runtime modifier helpers.
#[derive(Clone, Copy, Debug)]
pub struct ParticleState {
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    pub radius: f32,
    pub rotation_angle: f32,
    pub rotation_axis: Vec3,
    pub rotation_speed: f32,
    pub generation: u16,
}

impl Default for ParticleState {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
            age: 0.0,
            life: 1.0,
            size: 1.0,
            radius: 1.0,
            rotation_angle: 0.0,
            rotation_axis: Vec3::Y,
            rotation_speed: 0.0,
            generation: 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SpawnModifier {
    pub num_spawn_generations: u16,
    pub percentage_spawned: f32,
    pub min_num_to_spawn: u16,
    pub max_num_to_spawn: u16,
    pub spawn_speed_variation: f32,
    pub spawn_dir_variation: f32,
    pub life_span: f32,
    pub life_span_variation: f32,
}

#[derive(Clone, Debug, Default)]
pub struct RotationModifier {
    pub rotation_speed: f32,
    pub rotation_speed_variation: f32,
    pub rotation_angle: f32,
    pub rotation_angle_variation: f32,
    pub random_rot_speed_sign: bool,
    pub random_axis: bool,
    pub axis: Vec3,
}

/// Applies the initial-rotation controller tracks to the authored modifier.
pub fn rotation_at(
    modifier: &RotationModifier,
    initial_angle: Option<&FloatTrack>,
    initial_speed: Option<&FloatTrack>,
    time: f32,
) -> RotationModifier {
    let mut rotation = modifier.clone();
    if let Some(track) = initial_angle {
        rotation.rotation_angle = track.eval(time);
    }
    if let Some(track) = initial_speed {
        rotation.rotation_speed = track.eval(time);
    }
    rotation
}

/// Authored `NiPSysResetOnLoopCtlr` cycle. The controller time wrap is the
/// reset boundary.
#[derive(Clone, Copy, Debug, Default)]
pub struct LoopReset {
    pub start_time: f32,
    pub stop_time: f32,
    pub frequency: f32,
    pub phase: f32,
    pub flags: u16,
}

impl LoopReset {
    pub fn position(&self, time: f32) -> f32 {
        cycle_controller_time(
            time,
            self.start_time,
            self.stop_time,
            self.frequency,
            self.phase,
            self.flags,
        )
    }

    pub fn wrapped(previous: Option<f32>, current: f32) -> bool {
        previous.is_some_and(|previous| current + 1.0e-4 < previous)
    }
}

#[derive(Clone, Debug, Default)]
pub struct DragModifier {
    pub position: Vec3,
    pub axis: Vec3,
    pub percentage: f32,
    pub range: f32,
    pub range_falloff: f32,
}

#[derive(Clone, Debug, Default)]
pub struct BombModifier {
    pub position: Vec3,
    pub axis: Vec3,
    pub decay: f32,
    pub delta_v: f32,
    /// 0 none, 1 linear, 2 exponential.
    pub decay_type: u32,
    /// 0 spherical, 1 planar, 2 cylindrical.
    pub symmetry_type: u32,
}

#[derive(Clone, Debug, Default)]
pub struct GravityModifier {
    pub position: Vec3,
    pub axis: Vec3,
    pub decay: f32,
    pub strength: f32,
    /// 0 planar, 1 spherical.
    pub force_type: u32,
    pub turbulence: f32,
    pub turbulence_scale: f32,
}

/// Authored `NiPSysGravityModifier.Force Type`, confirmed from the 2015
/// client dispatch at `0x8452d0` (`FORCE_PLANAR = 0`, `FORCE_SPHERICAL = 1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GravityForce {
    #[default]
    Planar,
    Spherical,
    /// Any other authored value. The client returns without applying a force.
    Unknown,
}

impl GravityModifier {
    pub fn force(&self) -> GravityForce {
        match self.force_type {
            0 => GravityForce::Planar,
            1 => GravityForce::Spherical,
            _ => GravityForce::Unknown,
        }
    }
}

/// Confirmed at `0x8452d3`: the authored strength is multiplied by the
/// double constant `1.6` at `0x9c1cc8` before it becomes acceleration.
pub const GRAVITY_STRENGTH_SCALE: f32 = 1.6;
/// Confirmed at `0x84542d`..`0x84543e` and the double constant `500.0` at
/// `0x98d028`. Turbulence is a per-axis acceleration.
pub const GRAVITY_TURBULENCE_SCALE: f32 = 500.0;

#[derive(Clone, Debug, Default)]
pub struct GrowFadeModifier {
    pub grow_time: f32,
    pub grow_generation: u16,
    pub fade_time: f32,
    pub fade_generation: u16,
}

#[derive(Clone, Debug)]
pub enum ColliderKind {
    Planar {
        position: Vec3,
        normal: Vec3,
        x_axis: Vec3,
        y_axis: Vec3,
        half_width: f32,
        half_height: f32,
    },
    Spherical {
        center: Vec3,
        radius: f32,
    },
}

#[derive(Clone, Debug)]
pub struct Collider {
    pub kind: ColliderKind,
    pub bounce: f32,
    pub spawn_on_collide: bool,
    pub die_on_collide: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ColliderHit {
    pub position: Vec3,
    pub normal: Vec3,
    pub die_on_collide: bool,
    pub spawn_on_collide: bool,
}

pub fn initialize_rotation(
    state: &mut ParticleState,
    modifier: &RotationModifier,
    mut unit: impl FnMut() -> f32,
) {
    if modifier.random_axis {
        let phi = unit() * std::f32::consts::PI;
        let z = phi.cos();
        let hypot = (1.0 - z * z).max(0.0).sqrt();
        let theta = unit() * std::f32::consts::TAU;
        state.rotation_axis = Vec3::new(hypot * theta.cos(), hypot * theta.sin(), z);
    } else {
        state.rotation_axis = modifier.axis.normalize_or_zero();
    }
    state.rotation_angle =
        modifier.rotation_angle + modifier.rotation_angle_variation * (unit() * 2.0 - 1.0);
    let mut speed =
        modifier.rotation_speed + modifier.rotation_speed_variation * (unit() * 2.0 - 1.0);
    if modifier.random_rot_speed_sign && unit() < 0.5 {
        speed = -speed;
    }
    state.rotation_speed = speed;
}

pub fn update_rotation(state: &mut ParticleState, dt: f32) {
    state.rotation_angle += dt * state.rotation_speed;
    while state.rotation_angle > std::f32::consts::TAU {
        state.rotation_angle -= std::f32::consts::TAU;
    }
    if state.rotation_angle > 10.0 * std::f32::consts::PI {
        state.rotation_angle = 0.0;
    }
}

pub fn apply_drag(state: &mut ParticleState, drag: &DragModifier, dt: f32) {
    if drag.percentage <= 0.0 {
        return;
    }
    let distance = (state.position - drag.position).length();
    if distance > drag.range && distance >= drag.range_falloff {
        return;
    }
    let mut percentage = drag.percentage;
    if distance > drag.range {
        let difference = distance - drag.range;
        let span = drag.range_falloff - drag.range;
        if span <= 1.0e-6 {
            return;
        }
        percentage *= 1.0 - difference / span;
    }
    let axis = drag.axis.normalize_or_zero();
    let axis_sq = axis.length_squared();
    if axis_sq <= 1.0e-8 {
        return;
    }
    let projected = state.velocity.dot(axis);
    let delta_t = (dt / (1.0 / 60.0)).max(0.0);
    if percentage * delta_t > 1.0 {
        state.velocity -= axis * (projected / axis_sq);
    } else {
        state.velocity -= axis * (percentage * delta_t * projected / axis_sq);
    }
}

pub fn apply_bomb(state: &mut ParticleState, bomb: &BombModifier, dt: f32) {
    let direction = state.position - bomb.position;
    let distance = direction.length();
    if distance <= 1.0e-6 {
        return;
    }
    if bomb.decay_type != 0 && distance > bomb.decay {
        return;
    }
    let force = match bomb.symmetry_type {
        1 => {
            let sign = if bomb.axis.dot(direction) < 0.0 {
                -1.0
            } else {
                1.0
            };
            bomb.axis.normalize_or_zero() * sign
        }
        2 => {
            let axis = bomb.axis.normalize_or_zero();
            let projected = axis * direction.dot(axis);
            (direction - projected).normalize_or_zero()
        }
        _ => direction / distance,
    };
    let decay = match bomb.decay_type {
        1 => (bomb.decay - distance) / bomb.decay.max(1.0e-6),
        2 => (-distance / bomb.decay.max(1.0e-6)).exp(),
        _ => 1.0,
    };
    state.velocity += force * (bomb.delta_v * decay * dt);
}

pub fn gravity_acceleration(
    gravity: &GravityModifier,
    state: &ParticleState,
    mut unit: impl FnMut() -> f32,
) -> Vec3 {
    let force = gravity.force();
    if force == GravityForce::Unknown {
        // The client's force-type dispatch returns without touching the
        // particle velocity for values other than 0 and 1.
        return Vec3::ZERO;
    }
    let axis = gravity.axis.normalize_or_zero();
    let delta = state.position - gravity.position;
    let (direction, distance) = match force {
        GravityForce::Planar => (axis, axis.dot(delta).abs()),
        GravityForce::Spherical => {
            let distance = delta.length();
            (delta.normalize_or_zero(), distance)
        }
        GravityForce::Unknown => unreachable!(),
    };
    let mut strength = gravity.strength * GRAVITY_STRENGTH_SCALE;
    if gravity.decay != 0.0 {
        // Confirmed: `exp(-decay * distance)`, with the planar distance
        // measured along the axis and the spherical distance as the radius.
        strength *= (-gravity.decay * distance).exp();
    }
    let mut acceleration = direction * strength;
    if gravity.turbulence != 0.0 {
        // The client draws three uniforms even when the scale is zero.
        let scale = gravity.turbulence * gravity.turbulence_scale * GRAVITY_TURBULENCE_SCALE;
        acceleration += Vec3::new(unit() * 2.0 - 1.0, unit() * 2.0 - 1.0, unit() * 2.0 - 1.0)
            * scale;
    }
    acceleration
}

pub fn grow_fade_scale(modifier: &GrowFadeModifier, state: &ParticleState) -> f32 {
    let grow = if state.generation == modifier.grow_generation
        && modifier.grow_time != 0.0
        && state.age < modifier.grow_time
    {
        state.age / modifier.grow_time
    } else {
        1.0
    };
    let time_left = state.life - state.age;
    let fade = if state.generation == modifier.fade_generation
        && modifier.fade_time != 0.0
        && time_left < modifier.fade_time
    {
        time_left / modifier.fade_time
    } else {
        1.0
    };
    grow.min(fade).max(1.0e-4)
}

pub fn spawn_children(
    parent: &ParticleState,
    spawn: &SpawnModifier,
    mut unit: impl FnMut() -> f32,
) -> Vec<ParticleState> {
    if parent.generation >= spawn.num_spawn_generations || unit() > spawn.percentage_spawned {
        return Vec::new();
    }
    let variation = unit()
        * (spawn
            .max_num_to_spawn
            .saturating_sub(spawn.min_num_to_spawn)) as f32;
    let mut count = spawn.min_num_to_spawn + variation.round() as u16;
    if count == 0 {
        count = 1;
    }
    let mut children = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let life = spawn.life_span + spawn.life_span_variation * (unit() * 2.0 - 1.0);
        let direction = Vec3::new(unit() * 2.0 - 1.0, unit() * 2.0 - 1.0, unit() * 2.0 - 1.0)
            .normalize_or_zero();
        let speed = parent.velocity.length() + spawn.spawn_speed_variation * (unit() - 0.5);
        let mut velocity = parent.velocity + direction * (speed * spawn.spawn_dir_variation);
        if velocity.length_squared() < 1.0e-8 {
            velocity = parent.velocity;
        }
        children.push(ParticleState {
            position: parent.position,
            velocity,
            age: 0.0,
            life: life.max(0.1),
            size: parent.size,
            radius: parent.radius,
            rotation_angle: parent.rotation_angle,
            rotation_axis: parent.rotation_axis,
            rotation_speed: parent.rotation_speed,
            generation: parent.generation + 1,
        });
    }
    children
}

/// Couples the contact tangential speed to the particle's rotation. This is a
/// runtime rolling assumption (no public Gamebryo formula); the authored
/// rotation modifier remains in effect until the first contact.
fn couple_rolling(state: &mut ParticleState, normal: Vec3) {
    let normal_speed = state.velocity.dot(normal);
    let tangent = state.velocity - normal * normal_speed;
    let speed = tangent.length();
    if speed <= 1.0e-4 {
        return;
    }
    let axis = tangent.cross(normal).normalize_or_zero();
    if axis.length_squared() <= 1.0e-8 {
        return;
    }
    state.rotation_axis = axis;
    state.rotation_speed = speed / state.radius.max(1.0e-4);
}

/// Authored contact response of `NiPSysCollider` (`ResolveCollider`, vtable
/// `+0x40` at `0x840290`).
///
/// The first contact in a frame reflects fully and then scales the *whole*
/// velocity by the authored `Bounce` (`NiPSysCollider +0x8`); the tangential
/// speed is damped with it. Repeated contacts in the same frame only remove
/// the normal component. The runtime resolves one contact per fixed step, so
/// every resolved contact is that first branch. This is what lets the leaves
/// lie on the floor instead of sliding along it forever.
fn resolve_contact_velocity(state: &mut ParticleState, normal: Vec3, bounce: f32) {
    let vn = state.velocity.dot(normal);
    if vn >= 0.0 {
        return;
    }
    state.velocity -= normal * (2.0 * vn);
    state.velocity *= bounce.clamp(0.0, 1.0);
    couple_rolling(state, normal);
}

pub fn resolve_collision(
    state: &mut ParticleState,
    previous: Vec3,
    colliders: &[Collider],
) -> Option<ColliderHit> {
    for collider in colliders {
        match &collider.kind {
            ColliderKind::Planar {
                position,
                normal,
                x_axis,
                y_axis,
                half_width,
                half_height,
            } => {
                let d0 = normal.dot(previous - *position);
                let d1 = normal.dot(state.position - *position);
                if d0 * d1 > 0.0 || (d0 - d1).abs() <= 1.0e-9 {
                    continue;
                }
                let t = (d0 / (d0 - d1)).clamp(0.0, 1.0);
                let hit = previous.lerp(state.position, t);
                let local = hit - *position;
                if local.dot(*x_axis).abs() > *half_width || local.dot(*y_axis).abs() > *half_height
                {
                    continue;
                }
                let oriented = if d0 >= 0.0 { *normal } else { -*normal };
                resolve_contact_velocity(state, oriented, collider.bounce);
                // Small separation so the next step has a crossed plane to
                // resolve; otherwise the particle can remain exactly on the
                // plane with t=0 and never advance tangentially.
                state.position = hit + oriented * 1.0e-3;
                return Some(ColliderHit {
                    position: hit,
                    normal: oriented,
                    die_on_collide: collider.die_on_collide,
                    spawn_on_collide: collider.spawn_on_collide,
                });
            }
            ColliderKind::Spherical { center, radius } => {
                let direction = state.position - previous;
                let offset = previous - *center;
                let a = direction.length_squared();
                if a <= 1.0e-9 {
                    continue;
                }
                let b = 2.0 * offset.dot(direction);
                let c = offset.length_squared() - radius * radius;
                let discriminant = b * b - 4.0 * a * c;
                if discriminant < 0.0 {
                    continue;
                }
                let root = discriminant.sqrt();
                let t1 = (-b - root) / (2.0 * a);
                let t2 = (-b + root) / (2.0 * a);
                let t = if (0.0..=1.0).contains(&t1) {
                    t1
                } else if (0.0..=1.0).contains(&t2) {
                    t2
                } else {
                    continue;
                };
                let hit = previous + direction * t;
                let mut normal = (hit - *center).normalize_or_zero();
                if state.velocity.dot(normal) > 0.0 {
                    normal = -normal;
                }
                let vn = state.velocity.dot(normal);
                if vn < 0.0 {
                    resolve_contact_velocity(state, normal, collider.bounce);
                }
                state.position = hit + normal * 1.0e-3;
                return Some(ColliderHit {
                    position: hit,
                    normal,
                    die_on_collide: collider.die_on_collide,
                    spawn_on_collide: collider.spawn_on_collide,
                });
            }
        }
    }
    None
}

/// Authored `NiPSysUpdateCtlr` clock. The controller defines when the
/// particle system update is sampled; it carries no interpolator.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PsysUpdate {
    pub start_time: f32,
    pub stop_time: f32,
    pub frequency: f32,
    pub phase: f32,
    pub flags: u16,
}

impl PsysUpdate {
    /// Samples the authored controller time for the particle update.
    pub fn sample(&self, time: f32) -> f32 {
        cycle_controller_time(
            time,
            self.start_time,
            self.stop_time,
            self.frequency,
            self.phase,
            self.flags,
        )
    }
}

/// Authored `NiPSysBoundUpdateModifier.update_skip`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParticleBoundUpdate {
    pub update_skip: u16,
}

/// Authored pool counts and the saved live-particle count from `NiPSysData`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParticleDataSummary {
    /// `NiPSysData.Num Active`: live particles in the saved snapshot.
    pub active: usize,
    /// `NiParticlesData.Num Vertices`: pool capacity.
    pub allocated: usize,
    /// Alias for `allocated`, kept explicit for the recipe dump.
    pub pool: usize,
    pub num_added_particles: u16,
    pub added_particles_base: u16,
}

/// Everything one particle system needs before the first frame.
#[derive(Clone, Debug, Default)]
pub struct ParticleRecipe {
    pub data: ParticleDataSummary,
    pub seeds: Vec<ParticleSeed>,
    /// First non-zero `NiParticlesData.sizes` entry. The emitter writes the
    /// per-particle radius into this array at `0x84f1bd`; it is the size
    /// default when a saved snapshot has no active seeds.
    pub size_default: Option<f32>,
    /// First non-zero `NiParticlesData.radii` entry. The client writes `1.0`
    /// into this per-particle multiplier array at `0x84f1d2`.
    pub radius_default: Option<f32>,
    pub emitter: ParticleEmitter,
    /// Mesh-surface emitter, preferred over the box volume when present.
    pub mesh_emitter: Option<MeshEmitter>,
    /// True for `NiMeshParticleSystem`.
    pub mesh_particles: bool,
    /// `NiPSysMeshUpdateModifier` templates and pool state.
    pub mesh_update: Option<MeshUpdate>,
    pub spawn: Option<SpawnModifier>,
    pub rotation: Option<RotationModifier>,
    pub drag: Option<DragModifier>,
    pub bomb: Option<BombModifier>,
    pub gravity_modifier: Option<GravityModifier>,
    pub grow_fade: Option<GrowFadeModifier>,
    pub colliders: Vec<Collider>,
    /// `NiPSysAgeDeathModifier.spawn_on_death`.
    pub spawn_on_death: bool,
    pub gravity: Vec3,
    pub gravity_strength: f32,
    pub fade_time: f32,
    /// Authored `NiPSysColorModifier` curve, keyed by particle age.
    pub color_track: Option<ColorTrack>,
    /// `NiParticleSystem.world_space`: particles are authored in world space.
    pub world_space: bool,
    /// Base `NiPSysModifier.Active` on the emitter, before controllers.
    pub emitter_base_active: bool,
    /// Authored `NiPSysUpdateCtlr` clock, when present.
    pub update_clock: Option<PsysUpdate>,
    /// `NiPSysPositionModifier` is present; the runtime integrates position.
    pub position_modifier: bool,
    /// Authored `NiPSysBoundUpdateModifier`, when present.
    pub bound_update: Option<ParticleBoundUpdate>,
    /// Full `NiPSysEmitterCtlr` birth-rate curve (particles per second).
    /// An empty track means the system only has its authored seed particles.
    pub birth_rate: FloatTrack,
    /// `NiPSysEmitterCtlr.visibility_interpolator` (EmitterActive).
    pub emitter_visibility: Option<BoolTrack>,
    /// `NiPSysModifierActiveCtlr` on the emitter modifier.
    pub emitter_active: Option<BoolTrack>,
    /// Emitter parameter controllers, sampled at the particle clock.
    pub emitter_speed: Option<FloatTrack>,
    pub emitter_initial_radius: Option<FloatTrack>,
    pub emitter_life_span: Option<FloatTrack>,
    pub emitter_declination_var: Option<FloatTrack>,
    pub emitter_planar_angle_var: Option<FloatTrack>,
    /// `NiPSysGravityStrengthCtlr`, and active state of that gravity modifier.
    pub gravity_strength_track: Option<FloatTrack>,
    pub gravity_active: Option<BoolTrack>,
    /// Controllers on the rotation modifier.
    pub initial_rot_angle: Option<FloatTrack>,
    pub initial_rot_speed: Option<FloatTrack>,
    pub rotation_active: Option<BoolTrack>,
    /// Active tracks for drag, bomb and collider modifiers.
    pub drag_active: Option<BoolTrack>,
    pub bomb_active: Option<BoolTrack>,
    pub collider_active: Option<BoolTrack>,
    /// `NiPSysResetOnLoopCtlr` cycle.
    pub reset_on_loop: Option<LoopReset>,
    /// Authored base texture on the particle shape (`NiTexturingProperty`).
    /// `None` uses the generated soft-sprite fallback.
    pub texture: Option<TextureRef>,
    /// First authored vertex colour, RGBA. White when the system has none.
    pub base_color: [f32; 4],
    /// `NiAlphaProperty` uses inverse-source-colour / one, an additive glow.
    pub additive: bool,
}

/// Step track for `NiBoolInterpolator`-based modifier/visibility controllers.
#[derive(Clone, Debug, Default)]
pub struct BoolTrack {
    pub keys: Vec<BoolKey>,
    pub start_time: f32,
    pub stop_time: f32,
    pub frequency: f32,
    pub phase: f32,
    pub cycle_flags: u16,
}

impl BoolTrack {
    pub fn from_interpolator(nif: &Nif, interpolator: i32, base: &TimeController) -> Option<Self> {
        let (value, mut keys) = match block_ref(nif, interpolator)? {
            Block::BoolInterpolator(interpolator) => {
                let keys = match block_ref(nif, interpolator.data) {
                    Some(Block::BoolData(data)) => data.keys.clone(),
                    _ => Vec::new(),
                };
                (interpolator.value != 0, keys)
            }
            _ => return None,
        };
        if keys.is_empty() {
            let start = if base.start_time.is_finite() && base.start_time.abs() < 1.0e6 {
                base.start_time
            } else {
                0.0
            };
            keys.push(BoolKey {
                time: start,
                value: u8::from(value),
                ..Default::default()
            });
        }
        Some(Self {
            keys,
            start_time: base.start_time,
            stop_time: base.stop_time,
            frequency: base.frequency,
            phase: base.phase,
            cycle_flags: base.flags,
        })
    }

    pub fn sample(&self, time: f32) -> bool {
        if self.keys.is_empty() {
            return true;
        }
        let t = cycle_controller_time(
            time,
            self.start_time,
            self.stop_time,
            self.frequency,
            self.phase,
            self.cycle_flags,
        );
        let mut value = self.keys[0].value != 0;
        for key in &self.keys {
            if key.time <= t {
                value = key.value != 0;
            } else {
                break;
            }
        }
        value
    }

    /// Fraction of the step interval `[start, end]` where the track is true.
    ///
    /// Some authored effects have a visibility window of a few microseconds
    /// (one original engine tick). A point sample at 60 Hz would miss it;
    /// integrating the authored step keys keeps the birth rate correct.
    pub fn active_fraction(&self, start: f32, end: f32) -> f32 {
        if end <= start {
            return 0.0;
        }
        if self.keys.is_empty() {
            return 1.0;
        }
        let local_start = self.local_time(start);
        let local_end = self.local_time(end);
        let span = self.stop_time - self.start_time;
        let measure = if span <= 1.0e-6 {
            if self.sample((start + end) * 0.5) {
                end - start
            } else {
                0.0
            }
        } else if self.cycle_flags & 0x0004 != 0
            || self.cycle_flags & 0x0002 != 0
            || local_end >= local_start
        {
            // Clamp and ping-pong never cross the start/stop seam within one
            // fixed step; a short loop interval is integrated directly.
            self.true_measure(local_start.min(local_end), local_start.max(local_end))
        } else {
            self.true_measure(local_start, self.stop_time)
                + self.true_measure(self.start_time, local_end)
        };
        (measure / (end - start)).clamp(0.0, 1.0)
    }

    fn local_time(&self, time: f32) -> f32 {
        cycle_controller_time(
            time,
            self.start_time,
            self.stop_time,
            self.frequency,
            self.phase,
            self.cycle_flags,
        )
    }

    fn true_measure(&self, start: f32, end: f32) -> f32 {
        if end <= start {
            return 0.0;
        }
        let mut value = self.keys[0].value != 0;
        for key in &self.keys {
            if key.time <= start {
                value = key.value != 0;
            } else {
                break;
            }
        }
        let mut cursor = start;
        let mut measure = 0.0;
        for key in &self.keys {
            if key.time > start && key.time < end {
                if value {
                    measure += key.time - cursor;
                }
                cursor = key.time;
                value = key.value != 0;
            }
        }
        if value {
            measure += end - cursor;
        }
        measure
    }
}

fn float_track(nif: &Nif, interpolator: i32, base: &TimeController) -> Option<FloatTrack> {
    let track = FloatTrack::from_interpolator(nif, interpolator, base)?;
    if track.keys.iter().any(|key| !key.value.is_finite()) {
        return None;
    }
    Some(track)
}

fn block_worlds(nif: &Nif) -> Vec<Mat4> {
    fn visit(nif: &Nif, index: usize, parent: Mat4, worlds: &mut [Mat4]) {
        let Some(block) = nif.blocks.get(index) else {
            return;
        };
        let local = match block {
            Block::Node(node) => av_matrix(&node.av),
            Block::TriShape(geom) => av_matrix(&geom.av),
            Block::TriStrips(geom) => av_matrix(&geom.av),
            Block::ParticleSystem(system) => av_matrix(&system.geom.av),
            _ => Mat4::IDENTITY,
        };
        let world = parent * local;
        worlds[index] = world;
        if let Block::Node(node) = block {
            for &child in &node.children {
                if child >= 0 {
                    visit(nif, child as usize, world, worlds);
                }
            }
        }
    }

    let mut worlds = vec![Mat4::IDENTITY; nif.blocks.len()];
    if nif.roots.is_empty() {
        if !nif.blocks.is_empty() {
            visit(nif, 0, Mat4::IDENTITY, &mut worlds);
        }
    } else {
        for &root in &nif.roots {
            if root >= 0 {
                visit(nif, root as usize, Mat4::IDENTITY, &mut worlds);
            }
        }
    }
    worlds
}

fn collect_shape_indices(nif: &Nif, index: usize, out: &mut Vec<usize>) {
    match nif.blocks.get(index) {
        Some(Block::TriShape(_) | Block::TriStrips(_)) => out.push(index),
        Some(Block::Node(node)) => {
            for &child in &node.children {
                if child >= 0 {
                    collect_shape_indices(nif, child as usize, out);
                }
            }
        }
        _ => {}
    }
}

fn strip_triangles(strip_lengths: &[u16], points: &[u16]) -> Vec<[u32; 3]> {
    let mut triangles = Vec::new();
    let mut offset = 0usize;
    for &length in strip_lengths {
        let length = length as usize;
        if length < 3 || offset + length > points.len() {
            break;
        }
        for i in 0..length - 2 {
            let (a, b, c) = (
                points[offset + i],
                points[offset + i + 1],
                points[offset + i + 2],
            );
            if i % 2 == 0 {
                triangles.push([a as u32, b as u32, c as u32]);
            } else {
                triangles.push([b as u32, a as u32, c as u32]);
            }
        }
        offset += length;
    }
    triangles
}

fn surface_from_shape(
    nif: &Nif,
    shape_index: usize,
    world: Mat4,
    inverse_system: Mat4,
    base_axis: Vec3,
) -> Option<MeshSurface> {
    let data_ref = match nif.blocks.get(shape_index) {
        Some(Block::TriShape(geom)) => geom.data,
        Some(Block::TriStrips(geom)) => geom.data,
        _ => return None,
    };
    let (positions, normals, triangles) = match block_ref(nif, data_ref)? {
        Block::TriShapeData(data) => (
            data.geom.vertices.clone(),
            data.geom.normals.clone(),
            data.triangles
                .iter()
                .map(|t| [t[0] as u32, t[1] as u32, t[2] as u32])
                .collect::<Vec<_>>(),
        ),
        Block::TriStripsData(data) => (
            data.geom.vertices.clone(),
            data.geom.normals.clone(),
            strip_triangles(&data.strip_lengths, &data.points),
        ),
        _ => return None,
    };
    if positions.is_empty() {
        return None;
    }
    let relative = inverse_system * world;
    let (_, rotation, _) = relative.to_scale_rotation_translation();
    let positions = positions
        .into_iter()
        .map(|v| relative.transform_point3(Vec3::new(v.x, v.y, v.z)))
        .collect::<Vec<_>>();
    let mut normals = normals
        .into_iter()
        .map(|v| (rotation * Vec3::new(v.x, v.y, v.z)).normalize_or_zero())
        .collect::<Vec<_>>();
    if normals.len() != positions.len() {
        normals = vec![Vec3::Z; positions.len()];
    }
    let triangles = triangles
        .into_iter()
        .filter(|t| {
            (t[0] as usize) < positions.len()
                && (t[1] as usize) < positions.len()
                && (t[2] as usize) < positions.len()
                && t[0] != t[1]
                && t[0] != t[2]
                && t[1] != t[2]
        })
        .collect::<Vec<_>>();
    let mut emission_axis = (rotation * base_axis).normalize_or_zero();
    if emission_axis.length_squared() < 1.0e-8 {
        emission_axis = base_axis;
    }
    Some(MeshSurface {
        positions,
        normals,
        triangles,
        emission_axis,
    })
}

fn mesh_surfaces(
    nif: &Nif,
    system_index: usize,
    mesh_refs: &[BlockRef],
    base_axis: Vec3,
) -> Vec<MeshSurface> {
    if mesh_refs.is_empty() {
        return Vec::new();
    }
    let worlds = block_worlds(nif);
    // Mesh samples are always system-relative: `new_particle` applies the
    // emitter world exactly once for world-space systems. Keeping world
    // coordinates here would transform the sample twice (NIF-P3.19).
    let inverse_system = worlds
        .get(system_index)
        .copied()
        .unwrap_or(Mat4::IDENTITY)
        .inverse();
    let mut shapes = Vec::new();
    for &mesh_ref in mesh_refs {
        if mesh_ref >= 0 {
            collect_shape_indices(nif, mesh_ref as usize, &mut shapes);
        }
    }
    shapes.sort_unstable();
    shapes.dedup();
    shapes
        .into_iter()
        .filter_map(|shape| {
            surface_from_shape(
                nif,
                shape,
                worlds.get(shape).copied().unwrap_or(Mat4::IDENTITY),
                inverse_system,
                base_axis,
            )
        })
        .collect()
}

/// Object pose relative to the particle system. World-space systems keep
/// world coordinates because Gamebryo zeroes the system transform for them.
fn object_pose(
    worlds: &[Mat4],
    system_index: usize,
    object: BlockRef,
    world_space: bool,
) -> Option<(Vec3, Quat, f32)> {
    if object < 0 {
        return None;
    }
    let world = worlds.get(object as usize).copied()?;
    let relative = if world_space {
        world
    } else {
        worlds
            .get(system_index)
            .copied()
            .unwrap_or(Mat4::IDENTITY)
            .inverse()
            * world
    };
    let (scale, rotation, translation) = relative.to_scale_rotation_translation();
    Some((translation, rotation, scale.x))
}

/// Reads one particle system. `None` when the index is not a particle system
/// or its `PSysData` block is missing, so the caller skips the placement.
/// `NiPSysVolumeEmitter.Emitter Object` in particle-system space. The world
/// matrices come from the authored node hierarchy; an absent, invalid or
/// non-invertible object falls back to identity.
fn emitter_object_matrix(worlds: &[Mat4], system: usize, object: BlockRef) -> Mat4 {
    if object < 0 {
        return Mat4::IDENTITY;
    }
    let Some(system_world) = worlds.get(system) else {
        return Mat4::IDENTITY;
    };
    let Some(object_world) = worlds.get(object as usize) else {
        return Mat4::IDENTITY;
    };
    system_world
        .try_inverse()
        .map(|inverse| inverse * *object_world)
        .unwrap_or(Mat4::IDENTITY)
}

fn copy_emitter_base(emitter: &mut ParticleEmitter, base: &fiesta_nif::PSysEmitter) -> String {
    emitter.speed = base.speed;
    emitter.speed_var = base.speed_variation;
    emitter.declination = base.declination;
    emitter.declination_var = base.declination_variation;
    emitter.planar_angle = base.planar_angle;
    emitter.planar_angle_var = base.planar_angle_variation;
    emitter.initial_radius = base.initial_radius;
    emitter.radius_var = base.radius_variation;
    emitter.initial_color = [
        base.initial_color.r,
        base.initial_color.g,
        base.initial_color.b,
        base.initial_color.a,
    ];
    emitter.life = base.life_span;
    emitter.life_var = base.life_span_variation;
    base.base.name.clone()
}

pub fn particle_recipe(nif: &Nif, system_index: usize) -> Option<ParticleRecipe> {
    let Some(Block::ParticleSystem(system)) = nif.blocks.get(system_index) else {
        return None;
    };
    let Some(Block::PSysData(data)) = block_ref(nif, system.geom.data) else {
        return None;
    };
    if std::env::var_os("MENU_TRACE_PARTICLES").is_some() {
        println!(
            "particle data {system_index}: active={} vertices={} added={} base={}",
            data.num_active,
            data.geom.vertices.len(),
            data.num_added_particles,
            data.added_particles_base
        );
        let types: Vec<&str> = system
            .modifiers
            .iter()
            .map(|&m| {
                if m >= 0 {
                    nif.blocks
                        .get(m as usize)
                        .map(|b| b.type_name())
                        .unwrap_or("?")
                } else {
                    "-"
                }
            })
            .collect();
        println!("particle system {system_index} modifiers: {types:?}");
    }

    let mut emitter = ParticleEmitter {
        life: 1.0,
        initial_color: [1.0; 4],
        ..Default::default()
    };
    let worlds = block_worlds(nif);
    let world_space = system.world_space != 0;
    let mut emitter_name = String::new();
    let mut emitter_base_active = true;
    let mut position_modifier = false;
    let mut bound_update = None;
    let mut update_clock = None;
    let mut gravity_name = String::new();
    let mut rotation_name = String::new();
    let mut drag_name = String::new();
    let mut bomb_name = String::new();
    let mut collider_name = String::new();
    let mut mesh_emitter = None;
    let mut mesh_update = data.mesh.as_ref().map(|mesh| MeshUpdate {
        templates: Vec::new(),
        particle_meshes: (mesh.particle_meshes >= 0).then_some(mesh.particle_meshes),
        default_pool_size: mesh.default_pool_size,
        fill_pools_on_load: mesh.fill_pools_on_load,
        generation_pool_sizes: mesh.generation_pool_sizes.clone(),
    });
    let mut spawn = None;
    let mut rotation = None;
    let mut drag = None;
    let mut bomb = None;
    let mut gravity_modifier = None;
    let mut grow_fade = None;
    let mut colliders = Vec::new();
    let mut spawn_on_death = false;
    let mut gravity = Vec3::ZERO;
    let mut gravity_strength = 0.0;
    let mut fade_time = 0.0;
    let mut color_track = None;
    let mut birth_rate = FloatTrack::default();
    let mut emitter_visibility = None;
    let mut emitter_active = None;
    let mut emitter_speed = None;
    let mut emitter_initial_radius = None;
    let mut emitter_life_span = None;
    let mut emitter_declination_var = None;
    let mut emitter_planar_angle_var = None;
    let mut gravity_strength_track = None;
    let mut gravity_active = None;
    let mut initial_rot_angle = None;
    let mut initial_rot_speed = None;
    let mut rotation_active = None;
    let mut drag_active = None;
    let mut bomb_active = None;
    let mut collider_active = None;
    let mut reset_on_loop = None;

    for &modifier in &system.modifiers {
        match block_ref(nif, modifier) {
            Some(Block::PSysBoxEmitter(box_emitter)) => {
                emitter_name = copy_emitter_base(&mut emitter, &box_emitter.base.base);
                emitter_base_active = box_emitter.base.base.base.active != 0;
                emitter.shape = ParticleShape::Box {
                    width: box_emitter.width,
                    height: box_emitter.height,
                    depth: box_emitter.depth,
                };
                emitter.object = emitter_object_matrix(
                    &worlds,
                    system_index,
                    box_emitter.base.emitter_object,
                );
            }
            Some(Block::PSysSphereEmitter(sphere)) => {
                emitter_name = copy_emitter_base(&mut emitter, &sphere.base.base);
                emitter_base_active = sphere.base.base.base.active != 0;
                emitter.shape = ParticleShape::Sphere {
                    radius: sphere.radius,
                };
                emitter.object = emitter_object_matrix(
                    &worlds,
                    system_index,
                    sphere.base.emitter_object,
                );
            }
            Some(Block::PSysCylinderEmitter(cylinder)) => {
                emitter_name = copy_emitter_base(&mut emitter, &cylinder.base.base);
                emitter_base_active = cylinder.base.base.base.active != 0;
                emitter.shape = ParticleShape::Cylinder {
                    radius: cylinder.radius,
                    height: cylinder.height,
                };
                emitter.object = emitter_object_matrix(
                    &worlds,
                    system_index,
                    cylinder.base.emitter_object,
                );
            }
            Some(Block::PSysMeshEmitter(mesh)) => {
                emitter_name = copy_emitter_base(&mut emitter, &mesh.base);
                emitter_base_active = mesh.base.base.active != 0;
                let axis = Vec3::new(
                    mesh.emission_axis.x,
                    mesh.emission_axis.y,
                    mesh.emission_axis.z,
                );
                let surfaces = mesh_surfaces(nif, system_index, &mesh.emitter_meshes, axis);
                if !surfaces.is_empty() {
                    mesh_emitter = Some(MeshEmitter {
                        surfaces,
                        velocity_type: mesh.initial_velocity_type,
                        emission_type: mesh.emission_type,
                    });
                }
            }
            Some(Block::PSysGravityModifier(gravity_mod)) => {
                gravity_name = gravity_mod.base.name.clone();
                gravity = Vec3::new(
                    gravity_mod.gravity_axis.x,
                    gravity_mod.gravity_axis.y,
                    gravity_mod.gravity_axis.z,
                );
                gravity_strength = gravity_mod.strength;
                let (position, rotation, _) = object_pose(
                    &worlds,
                    system_index,
                    gravity_mod.gravity_object,
                    world_space,
                )
                .unwrap_or((Vec3::ZERO, Quat::IDENTITY, 1.0));
                gravity_modifier = Some(GravityModifier {
                    position,
                    axis: rotation * gravity,
                    decay: gravity_mod.decay,
                    strength: gravity_mod.strength,
                    force_type: gravity_mod.force_type,
                    turbulence: gravity_mod.turbulence,
                    turbulence_scale: gravity_mod.turbulence_scale,
                });
            }
            Some(Block::PSysGrowFadeModifier(grow)) => {
                fade_time = grow.fade_time;
                grow_fade = Some(GrowFadeModifier {
                    grow_time: grow.grow_time,
                    grow_generation: grow.grow_generation,
                    fade_time: grow.fade_time,
                    fade_generation: grow.fade_generation,
                });
            }
            Some(Block::PSysSpawnModifier(spawn_mod)) => {
                spawn = Some(SpawnModifier {
                    num_spawn_generations: spawn_mod.num_spawn_generations,
                    percentage_spawned: spawn_mod.percentage_spawned,
                    min_num_to_spawn: spawn_mod.min_num_to_spawn,
                    max_num_to_spawn: spawn_mod.max_num_to_spawn,
                    spawn_speed_variation: spawn_mod.spawn_speed_variation,
                    spawn_dir_variation: spawn_mod.spawn_dir_variation,
                    life_span: spawn_mod.life_span,
                    life_span_variation: spawn_mod.life_span_variation,
                });
            }
            Some(Block::PSysRotationModifier(rot)) => {
                rotation_name = rot.base.name.clone();
                rotation = Some(RotationModifier {
                    rotation_speed: rot.rotation_speed,
                    rotation_speed_variation: rot.rotation_speed_variation,
                    rotation_angle: rot.rotation_angle,
                    rotation_angle_variation: rot.rotation_angle_variation,
                    random_rot_speed_sign: rot.random_rot_speed_sign,
                    random_axis: rot.random_axis,
                    axis: Vec3::new(rot.axis.x, rot.axis.y, rot.axis.z),
                });
            }
            Some(Block::PSysDragModifier(drag_mod)) => {
                drag_name = drag_mod.base.name.clone();
                let (position, rotation, _) =
                    object_pose(&worlds, system_index, drag_mod.drag_object, world_space)
                        .unwrap_or((Vec3::ZERO, Quat::IDENTITY, 1.0));
                drag = Some(DragModifier {
                    position,
                    axis: rotation
                        * Vec3::new(
                            drag_mod.drag_axis.x,
                            drag_mod.drag_axis.y,
                            drag_mod.drag_axis.z,
                        ),
                    percentage: drag_mod.percentage,
                    range: drag_mod.range,
                    range_falloff: drag_mod.range_falloff,
                });
            }
            Some(Block::PSysBombModifier(bomb_mod)) => {
                bomb_name = bomb_mod.base.name.clone();
                let (position, rotation, _) =
                    object_pose(&worlds, system_index, bomb_mod.bomb_object, world_space)
                        .unwrap_or((Vec3::ZERO, Quat::IDENTITY, 1.0));
                bomb = Some(BombModifier {
                    position,
                    axis: rotation
                        * Vec3::new(
                            bomb_mod.bomb_axis.x,
                            bomb_mod.bomb_axis.y,
                            bomb_mod.bomb_axis.z,
                        ),
                    decay: bomb_mod.decay,
                    delta_v: bomb_mod.delta_v,
                    decay_type: bomb_mod.decay_type,
                    symmetry_type: bomb_mod.symmetry_type,
                });
            }
            Some(Block::PSysAgeDeathModifier(age_death)) => {
                spawn_on_death = age_death.spawn_on_death != 0;
            }
            Some(Block::PSysColliderManager(manager)) => {
                collider_name = manager.base.name.clone();
                let mut collider_ref = manager.collider;
                let mut guard = 0;
                while collider_ref >= 0 && guard < 32 {
                    guard += 1;
                    let Some(block) = block_ref(nif, collider_ref) else {
                        break;
                    };
                    match block {
                        Block::PSysPlanarCollider(planar) => {
                            let pose = object_pose(
                                &worlds,
                                system_index,
                                planar.base.collider_object,
                                world_space,
                            );
                            let pose_fallback = pose.is_none();
                            let (position, rotation, scale) =
                                pose.unwrap_or((Vec3::ZERO, Quat::IDENTITY, 1.0));
                            let x_axis = rotation
                                * Vec3::new(planar.x_axis.x, planar.x_axis.y, planar.x_axis.z);
                            let y_axis = rotation
                                * Vec3::new(planar.y_axis.x, planar.y_axis.y, planar.y_axis.z);
                            let normal = x_axis.cross(y_axis).normalize_or_zero();
                            if std::env::var_os("NIF_TRACE_COLLIDERS").is_some() {
                                eprintln!(
                                    "particle collider: system={system_index} object={} fallback={pose_fallback} world_space={world_space} position={position:?} normal={normal:?} x_axis={x_axis:?} y_axis={y_axis:?} half_width={} half_height={}",
                                    planar.base.collider_object,
                                    planar.width * 0.5 * scale.abs(),
                                    planar.height * 0.5 * scale.abs(),
                                );
                            }
                            colliders.push(Collider {
                                kind: ColliderKind::Planar {
                                    position,
                                    normal,
                                    x_axis,
                                    y_axis,
                                    half_width: planar.width * 0.5 * scale.abs(),
                                    half_height: planar.height * 0.5 * scale.abs(),
                                },
                                bounce: planar.base.bounce,
                                spawn_on_collide: planar.base.spawn_on_collide,
                                die_on_collide: planar.base.die_on_collide,
                            });
                            collider_ref = planar.base.next_collider;
                        }
                        Block::PSysSphericalCollider(sphere) => {
                            let (center, _, scale) = object_pose(
                                &worlds,
                                system_index,
                                sphere.collider_object,
                                world_space,
                            )
                            .unwrap_or((
                                Vec3::ZERO,
                                Quat::IDENTITY,
                                1.0,
                            ));
                            colliders.push(Collider {
                                kind: ColliderKind::Spherical {
                                    center,
                                    radius: sphere.radius * scale.abs(),
                                },
                                bounce: sphere.bounce,
                                spawn_on_collide: sphere.spawn_on_collide,
                                die_on_collide: sphere.die_on_collide,
                            });
                            collider_ref = sphere.next_collider;
                        }
                        _ => break,
                    }
                }
            }
            Some(Block::PSysMeshUpdateModifier(update)) => {
                let mesh = data
                    .mesh
                    .as_ref()
                    .cloned()
                    .unwrap_or_else(MeshParticleData::default);
                mesh_update = Some(MeshUpdate {
                    templates: update.meshes.clone(),
                    particle_meshes: (mesh.particle_meshes >= 0).then_some(mesh.particle_meshes),
                    default_pool_size: mesh.default_pool_size,
                    fill_pools_on_load: mesh.fill_pools_on_load,
                    generation_pool_sizes: mesh.generation_pool_sizes,
                });
            }
            Some(Block::PSysColorModifier(color_mod)) => {
                if let Some(Block::ColorData(color_data)) = block_ref(nif, color_mod.data) {
                    color_track = ColorTrack::from_color_data(color_data);
                }
            }
            Some(Block::PSysPositionModifier(_)) => position_modifier = true,
            Some(Block::PSysBoundUpdateModifier(bound)) => {
                bound_update = Some(ParticleBoundUpdate {
                    update_skip: bound.update_skip,
                });
            }
            _ => {}
        }
    }

    for block in &nif.blocks {
        match block {
            Block::PSysResetOnLoopCtlr(controller)
                if controller.target == system_index as i32 =>
            {
                reset_on_loop = Some(LoopReset {
                    start_time: controller.start_time,
                    stop_time: controller.stop_time,
                    frequency: controller.frequency,
                    phase: controller.phase,
                    flags: controller.flags,
                });
            }
            Block::PSysUpdateCtlr(controller) if controller.target == system_index as i32 => {
                update_clock = Some(PsysUpdate {
                    start_time: controller.start_time,
                    stop_time: controller.stop_time,
                    frequency: controller.frequency,
                    phase: controller.phase,
                    flags: controller.flags,
                });
            }
            _ => {}
        }
    }

    // Emitter and modifier controllers live beside the system, not in its
    // modifier list. Gamebryo resolves them by target system and modifier
    // name.
    for block in &nif.blocks {
        let Block::PSysEmitterCtlr(controller) = block else {
            continue;
        };
        if controller.base.target != system_index as i32 {
            continue;
        }
        let targets_emitter = !emitter_name.is_empty() && controller.modifier_name == emitter_name;
        let targets_gravity = !gravity_name.is_empty() && controller.modifier_name == gravity_name;
        let targets_rotation =
            !rotation_name.is_empty() && controller.modifier_name == rotation_name;
        let targets_drag = !drag_name.is_empty() && controller.modifier_name == drag_name;
        let targets_bomb = !bomb_name.is_empty() && controller.modifier_name == bomb_name;
        let targets_collider =
            !collider_name.is_empty() && controller.modifier_name == collider_name;
        match controller.kind {
            PSysCtlrKind::Emitter if targets_emitter => {
                if let Some(track) = float_track(nif, controller.interpolator, &controller.base) {
                    birth_rate = track;
                }
                if let Some(track) = BoolTrack::from_interpolator(
                    nif,
                    controller.visibility_interpolator,
                    &controller.base,
                ) {
                    emitter_visibility = Some(track);
                }
            }
            PSysCtlrKind::EmitterSpeed if targets_emitter => {
                emitter_speed = float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::EmitterInitialRadius if targets_emitter => {
                emitter_initial_radius =
                    float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::EmitterLifeSpan if targets_emitter => {
                emitter_life_span = float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::EmitterDeclinationVar if targets_emitter => {
                emitter_declination_var =
                    float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::EmitterPlanarAngleVar if targets_emitter => {
                emitter_planar_angle_var =
                    float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::GravityStrength if targets_gravity => {
                gravity_strength_track =
                    float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::ModifierActive if targets_emitter => {
                emitter_active =
                    BoolTrack::from_interpolator(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::ModifierActive if targets_gravity => {
                gravity_active =
                    BoolTrack::from_interpolator(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::ModifierActive if targets_rotation => {
                rotation_active =
                    BoolTrack::from_interpolator(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::ModifierActive if targets_drag => {
                drag_active =
                    BoolTrack::from_interpolator(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::ModifierActive if targets_bomb => {
                bomb_active =
                    BoolTrack::from_interpolator(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::ModifierActive if targets_collider => {
                collider_active =
                    BoolTrack::from_interpolator(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::InitialRotAngle if targets_rotation => {
                initial_rot_angle = float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::InitialRotSpeed if targets_rotation => {
                initial_rot_speed = float_track(nif, controller.interpolator, &controller.base);
            }
            _ => {}
        }
    }

    // `Num Active` is the number of live particles in the saved snapshot.
    // Vertices beyond it are pool capacity, not particles. Both corpora save
    // the login systems with zero active particles; the birth-rate curve
    // creates the live set.
    let count = (data.num_active as usize).min(data.geom.vertices.len());
    let data_summary = ParticleDataSummary {
        active: data.num_active as usize,
        allocated: data.geom.vertices.len(),
        pool: data.geom.vertices.len(),
        num_added_particles: data.num_added_particles,
        added_particles_base: data.added_particles_base,
    };
    let mut seeds = Vec::with_capacity(count);
    for i in 0..count {
        let pos = data
            .geom
            .vertices
            .get(i)
            .map(|v| Vec3::new(v.x, v.y, v.z))
            .unwrap_or(Vec3::ZERO);
        let info = data.particle_info.get(i);
        let vel = info
            .map(|info| Vec3::new(info.velocity.x, info.velocity.y, info.velocity.z))
            .unwrap_or(Vec3::ZERO);
        let age = info.map(|info| info.age).unwrap_or(0.0);
        let life = info
            .map(|info| info.life_span)
            .filter(|life| *life > 0.0)
            .unwrap_or(emitter.life.max(0.1));
        let quat_rotation = data.rotations.get(i).and_then(|rotation| {
            let rotation = crate::frame::GbQuat::from_wxyz(*rotation).to_bevy_authored();
            if rotation.length_squared() < 1.0e-8 {
                None
            } else {
                let (axis, angle) = rotation.normalize().to_axis_angle();
                Some((axis, angle))
            }
        });
        let rotation_axis = data
            .rotation_axes
            .get(i)
            .map(|axis| Vec3::new(axis.x, axis.y, axis.z))
            .or_else(|| quat_rotation.map(|(axis, _)| axis));
        let rotation_angle = data
            .rotation_angles
            .get(i)
            .copied()
            .or_else(|| quat_rotation.map(|(_, angle)| angle));
        seeds.push(ParticleSeed {
            pos,
            vel,
            age,
            life,
            size: data.sizes.get(i).copied().unwrap_or(1.0),
            radius: data.radii.get(i).copied().unwrap_or(1.0),
            generation: info.map(|info| info.spawn_generation).unwrap_or(0),
            rotation_axis,
            rotation_angle,
            rotation_speed: data.rotation_speeds.get(i).copied(),
        });
    }

    let base_color = data
        .geom
        .colors
        .first()
        .map(|color| [color.r, color.g, color.b, color.a])
        .unwrap_or([1.0, 1.0, 1.0, 1.0]);

    Some(ParticleRecipe {
        data: data_summary,
        seeds,
        size_default: data.sizes.iter().copied().find(|size| *size > 0.01),
        radius_default: data.radii.iter().copied().find(|radius| *radius > 0.01),
        emitter,
        mesh_emitter,
        mesh_particles: system.mesh_particles,
        mesh_update,
        spawn,
        rotation,
        drag,
        bomb,
        gravity_modifier,
        grow_fade,
        colliders,
        spawn_on_death,
        gravity,
        gravity_strength,
        fade_time,
        color_track,
        world_space: system.world_space != 0,
        emitter_base_active,
        update_clock,
        position_modifier,
        bound_update,
        birth_rate,
        emitter_visibility,
        emitter_active,
        emitter_speed,
        emitter_initial_radius,
        emitter_life_span,
        emitter_declination_var,
        emitter_planar_angle_var,
        gravity_strength_track,
        gravity_active,
        initial_rot_angle,
        initial_rot_speed,
        rotation_active,
        drag_active,
        bomb_active,
        collider_active,
        reset_on_loop,
        texture: find_texture(nif, &system.geom),
        base_color,
        additive: system.geom.av.properties.iter().any(|&property| {
            match block_ref(nif, property) {
                Some(Block::Alpha(alpha)) => {
                    let source = (alpha.flags >> 2) & 0x7;
                    let destination = (alpha.flags >> 5) & 0x7;
                    source == 3 && destination == 0
                }
                _ => false,
            }
        }),
    })
}

/// Rotates the world-space forces of a world-space recipe from NIF space
/// into the render space (`rot_z_up`). Particle positions and system-local
/// vectors stay untouched: `new_particle` applies the emitter world once.
///
/// The gravity object and the colliders are authored in NIF world space. A
/// world-space simulation runs in render space, so their axes, positions and
/// normals must follow the scene rotation (NIF-P3.19).
pub fn rotate_world_forces(recipe: &mut ParticleRecipe, rotation: Quat) {
    if !recipe.world_space {
        return;
    }
    if let Some(gravity) = recipe.gravity_modifier.as_mut() {
        gravity.axis = rotation * gravity.axis;
        gravity.position = rotation * gravity.position;
    }
    for collider in &mut recipe.colliders {
        match &mut collider.kind {
            ColliderKind::Planar {
                position,
                normal,
                x_axis,
                y_axis,
                ..
            } => {
                *position = rotation * *position;
                *normal = rotation * *normal;
                *x_axis = rotation * *x_axis;
                *y_axis = rotation * *y_axis;
            }
            ColliderKind::Spherical { center, .. } => {
                *center = rotation * *center;
            }
        }
    }
}


/// Local transform of a particle system's own `NiAVObject`.
pub fn particle_system_local(nif: &Nif, index: usize) -> Mat4 {
    match nif.blocks.get(index) {
        Some(Block::ParticleSystem(system)) => av_matrix(&system.geom.av),
        _ => Mat4::IDENTITY,
    }
}

/// Emitter world in NIF root space: the animated parent node world times the
/// particle system's own local transform.
pub fn particle_system_world(
    nif: &Nif,
    index: usize,
    worlds: &[Mat4],
    parents: &[Option<usize>],
) -> Mat4 {
    let parent_world = parents
        .get(index)
        .copied()
        .flatten()
        .and_then(|parent| worlds.get(parent).copied())
        .unwrap_or(Mat4::IDENTITY);
    parent_world * particle_system_local(nif, index)
}

/// World-space bounds of every particle system's authored seeds. Falls back
/// to the system node origin when the data has no vertices.
pub fn particle_bounds(nif: &Nif, worlds: &[Mat4]) -> Option<(Vec3, Vec3)> {
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let mut found = false;
    for (index, block) in nif.blocks.iter().enumerate() {
        let Block::ParticleSystem(system) = block else {
            continue;
        };
        let world = worlds.get(index).copied().unwrap_or(Mat4::IDENTITY);
        let world_space = system.world_space != 0;
        let data = if system.geom.data >= 0 {
            match nif.blocks.get(system.geom.data as usize) {
                Some(Block::PSysData(data)) => Some(data),
                _ => None,
            }
        } else {
            None
        };
        if let Some(data) = data {
            for vertex in &data.geom.vertices {
                let local = Vec3::new(vertex.x, vertex.y, vertex.z);
                let point = if world_space {
                    local
                } else {
                    world.transform_point3(local)
                };
                min = min.min(point);
                max = max.max(point);
                found = true;
            }
            if let Some(recipe) = particle_recipe(nif, index) {
                if let Some(mesh) = recipe.mesh_emitter {
                    for surface in mesh.surfaces {
                        for position in surface.positions {
                            let point = if world_space {
                                position
                            } else {
                                world.transform_point3(position)
                            };
                            min = min.min(point);
                            max = max.max(point);
                            found = true;
                        }
                    }
                }
            }
        } else {
            let point = world.w_axis.truncate();
            min = min.min(point);
            max = max.max(point);
            found = true;
        }
    }
    found.then_some((min, max))
}

/// Consumption status of one authored particle field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticleFieldStatus {
    /// Read and used by the runtime.
    Applied,
    /// Read, but the runtime formula is approximate or incomplete.
    Partial,
    /// Parsed but not consumed by the runtime.
    Unsupported,
    /// Authored family or array is empty for this system.
    Absent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParticleField {
    pub name: &'static str,
    pub status: ParticleFieldStatus,
}

fn push_fields(
    out: &mut Vec<ParticleField>,
    names: &[&'static str],
    status: ParticleFieldStatus,
) {
    for &name in names {
        out.push(ParticleField { name, status });
    }
}

/// Classifies every authored field of one particle system. The report is the
/// recipe dump used by the P3.0 probe and the field-completeness test.
pub fn particle_field_statuses(nif: &Nif, system_index: usize) -> Vec<ParticleField> {
    let Some(Block::ParticleSystem(system)) = nif.blocks.get(system_index) else {
        return Vec::new();
    };
    let Some(recipe) = particle_recipe(nif, system_index) else {
        return Vec::new();
    };
    let Some(Block::PSysData(data)) = block_ref(nif, system.geom.data) else {
        return Vec::new();
    };
    let mut out = Vec::new();

    push_fields(
        &mut out,
        &[
            "data.num_active",
            "data.pool_size",
            "data.allocated",
        ],
        ParticleFieldStatus::Applied,
    );
    push_fields(
        &mut out,
        &["data.num_added_particles", "data.added_particles_base"],
        // Runtime-only spawn bookkeeping at `NiPSysData +0x64`/`+0x66`.
        // Parsed and classified; the spawn-modifier consumer is unproven.
        ParticleFieldStatus::Partial,
    );
    for (present, name) in [
        (data.has_radii, "data.radii"),
        (data.has_sizes, "data.sizes"),
        (data.has_rotations, "data.rotations"),
        (data.has_rotation_angles, "data.rotation_angles"),
        (data.has_rotation_axes, "data.rotation_axes"),
        (data.has_rotation_speeds, "data.rotation_speeds"),
    ] {
        push_fields(
            &mut out,
            &[name],
            if present {
                ParticleFieldStatus::Applied
            } else {
                ParticleFieldStatus::Absent
            },
        );
    }
    let seed_status = if recipe.seeds.is_empty() {
        ParticleFieldStatus::Absent
    } else {
        ParticleFieldStatus::Applied
    };
    push_fields(
        &mut out,
        &[
            "seed.position",
            "seed.velocity",
            "seed.age",
            "seed.life",
            "seed.size",
            "seed.radius",
            "seed.generation",
            "seed.rotation_axis",
            "seed.rotation_angle",
            "seed.rotation_speed",
        ],
        seed_status,
    );

    push_fields(
        &mut out,
        &[
            "emitter.speed",
            "emitter.speed_variation",
            "emitter.declination",
            "emitter.declination_variation",
            "emitter.planar_angle",
            "emitter.planar_angle_variation",
            "emitter.initial_radius",
            "emitter.radius_variation",
            "emitter.initial_color",
            "emitter.life",
            "emitter.life_variation",
            "emitter.active",
        ],
        ParticleFieldStatus::Applied,
    );
    let velocity_status = match recipe.emitter.shape {
        ParticleShape::Point => ParticleFieldStatus::Partial,
        ParticleShape::Box {
            width,
            height,
            depth,
        } if width + height + depth <= 1.0e-4 => ParticleFieldStatus::Partial,
        _ => ParticleFieldStatus::Applied,
    };
    push_fields(
        &mut out,
        &["emitter.velocity_distribution"],
        velocity_status,
    );
    match recipe.emitter.shape {
        ParticleShape::Box {
            width,
            height,
            depth,
        } => {
            let status = if width + height + depth > 1.0e-4 {
                ParticleFieldStatus::Applied
            } else {
                ParticleFieldStatus::Partial
            };
            push_fields(
                &mut out,
                &["emitter.box.width", "emitter.box.height", "emitter.box.depth"],
                status,
            );
        }
        ParticleShape::Sphere { .. } => push_fields(
            &mut out,
            &["emitter.sphere.radius"],
            ParticleFieldStatus::Applied,
        ),
        ParticleShape::Cylinder { .. } => push_fields(
            &mut out,
            &["emitter.cylinder.radius", "emitter.cylinder.height"],
            ParticleFieldStatus::Applied,
        ),
        ParticleShape::Point => {}
    }
    if recipe.mesh_emitter.is_some() {
        push_fields(
            &mut out,
            &[
                "mesh.surfaces",
                "mesh.emission_axis",
                "mesh.velocity_type",
                "mesh.emission_type",
            ],
            ParticleFieldStatus::Applied,
        );
    }
    if recipe.mesh_update.is_some() {
        push_fields(
            &mut out,
            &["mesh_update.templates", "mesh_update.particle_meshes"],
            ParticleFieldStatus::Applied,
        );
        // `default_pool_size` and the generation sizes are reported as pool
        // capacity; the live runtime caps at its own pool and does not
        // prefill clones. `fill_pools_on_load` has no located consumer in the
        // client binary (P3.18), so it is not a live-particle seed.
        push_fields(
            &mut out,
            &[
                "mesh_update.default_pool_size",
                "mesh_update.generation_pool_sizes",
                "mesh_update.fill_pools_on_load",
            ],
            ParticleFieldStatus::Partial,
        );
    }
    let mut emitter_object = None;
    for &modifier in &system.modifiers {
        let object = match block_ref(nif, modifier) {
            Some(Block::PSysBoxEmitter(emitter)) => Some(emitter.base.emitter_object),
            Some(Block::PSysSphereEmitter(emitter)) => Some(emitter.base.emitter_object),
            Some(Block::PSysCylinderEmitter(emitter)) => Some(emitter.base.emitter_object),
            _ => None,
        };
        if let Some(object) = object.filter(|object| *object >= 0) {
            emitter_object = Some(
                if nif.blocks.get(object as usize).is_some() {
                    ParticleFieldStatus::Applied
                } else {
                    ParticleFieldStatus::Partial
                },
            );
            break;
        }
    }
    if let Some(status) = emitter_object {
        push_fields(&mut out, &["emitter.object"], status);
    }

    if recipe.birth_rate.keys.iter().any(|key| key.value != 0.0) {
        push_fields(
            &mut out,
            &["controller.birth_rate"],
            ParticleFieldStatus::Applied,
        );
    }
    if recipe.emitter_visibility.is_some() {
        push_fields(
            &mut out,
            &["controller.emitter_visibility"],
            ParticleFieldStatus::Applied,
        );
    }
    if recipe.emitter_active.is_some() {
        push_fields(
            &mut out,
            &["controller.emitter_active"],
            ParticleFieldStatus::Applied,
        );
    }
    for (track, name) in [
        (&recipe.emitter_speed, "controller.emitter_speed"),
        (&recipe.emitter_initial_radius, "controller.emitter_radius"),
        (&recipe.emitter_life_span, "controller.emitter_life"),
        (
            &recipe.emitter_declination_var,
            "controller.emitter_declination",
        ),
        (
            &recipe.emitter_planar_angle_var,
            "controller.emitter_planar_angle",
        ),
        (&recipe.gravity_strength_track, "controller.gravity_strength"),
        (&recipe.initial_rot_angle, "controller.initial_rot_angle"),
        (&recipe.initial_rot_speed, "controller.initial_rot_speed"),
    ] {
        if track.is_some() {
            push_fields(&mut out, &[name], ParticleFieldStatus::Applied);
        }
    }
    for (track, name) in [
        (&recipe.gravity_active, "controller.gravity_active"),
        (&recipe.rotation_active, "controller.rotation_active"),
        (&recipe.drag_active, "controller.drag_active"),
        (&recipe.bomb_active, "controller.bomb_active"),
        (&recipe.collider_active, "controller.collider_active"),
    ] {
        if track.is_some() {
            push_fields(&mut out, &[name], ParticleFieldStatus::Applied);
        }
    }
    if recipe.reset_on_loop.is_some() {
        push_fields(
            &mut out,
            &["controller.reset_on_loop"],
            ParticleFieldStatus::Applied,
        );
    }

    let has = |name: &str| {
        system.modifiers.iter().any(|&modifier| {
            block_ref(nif, modifier)
                .map(|block| block.type_name() == name)
                .unwrap_or(false)
        })
    };
    if has("NiPSysSpawnModifier") {
        push_fields(
            &mut out,
            &[
                "spawn.generations",
                "spawn.percentage",
                "spawn.min_count",
                "spawn.max_count",
                "spawn.speed_variation",
                "spawn.direction_variation",
                "spawn.life",
                "spawn.life_variation",
            ],
            ParticleFieldStatus::Applied,
        );
    }
    if has("NiPSysRotationModifier") {
        push_fields(
            &mut out,
            &[
                "rotation.speed",
                "rotation.speed_variation",
                "rotation.angle",
                "rotation.angle_variation",
                "rotation.random_sign",
                "rotation.random_axis",
                "rotation.axis",
            ],
            ParticleFieldStatus::Applied,
        );
    }
    if has("NiPSysDragModifier") {
        push_fields(
            &mut out,
            &[
                "drag.position",
                "drag.axis",
                "drag.percentage",
                "drag.range",
                "drag.range_falloff",
            ],
            ParticleFieldStatus::Applied,
        );
    }
    if has("NiPSysBombModifier") {
        push_fields(
            &mut out,
            &[
                "bomb.position",
                "bomb.axis",
                "bomb.decay",
                "bomb.delta_v",
                "bomb.decay_type",
                "bomb.symmetry_type",
            ],
            ParticleFieldStatus::Applied,
        );
    }
    if has("NiPSysGravityModifier") {
        push_fields(
            &mut out,
            &[
                "gravity.position",
                "gravity.axis",
                "gravity.decay",
                "gravity.strength",
                "gravity.force_type",
                "gravity.turbulence",
                "gravity.turbulence_scale",
            ],
            ParticleFieldStatus::Applied,
        );
    }
    if has("NiPSysGrowFadeModifier") {
        push_fields(
            &mut out,
            &[
                "grow_fade.grow_time",
                "grow_fade.grow_generation",
                "grow_fade.fade_time",
                "grow_fade.fade_generation",
            ],
            ParticleFieldStatus::Applied,
        );
    }
    if has("NiPSysAgeDeathModifier") {
        push_fields(
            &mut out,
            &["age_death.spawn_on_death"],
            ParticleFieldStatus::Applied,
        );
    }
    if has("NiPSysPositionModifier") {
        push_fields(
            &mut out,
            &["position.update"],
            ParticleFieldStatus::Applied,
        );
    }
    if recipe.bound_update.is_some() {
        push_fields(
            &mut out,
            &["bound_update.update_skip"],
            ParticleFieldStatus::Partial,
        );
    }
    if recipe.update_clock.is_some() {
        push_fields(
            &mut out,
            &["update.clock"],
            ParticleFieldStatus::Partial,
        );
    }
    if !recipe.colliders.is_empty() {
        push_fields(
            &mut out,
            &[
                "collider.kind",
                "collider.bounce",
                "collider.spawn_on_collide",
                "collider.die_on_collide",
            ],
            ParticleFieldStatus::Applied,
        );
    }
    if recipe.color_track.is_some() {
        push_fields(&mut out, &["color.track"], ParticleFieldStatus::Applied);
    }
    if recipe.texture.is_some() {
        push_fields(&mut out, &["texture.base"], ParticleFieldStatus::Applied);
    }
    push_fields(
        &mut out,
        &["material.base_color", "material.alpha_mode", "system.world_space"],
        ParticleFieldStatus::Applied,
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiesta_nif::{
        AvObject, BoolData, BoolInterpolator, FloatData, FloatInterpolator, FloatKey, NifHeader,
        ObjectNet, PSysBombModifier, PSysBoxEmitter, PSysColliderManager, PSysData,
        PSysDragModifier, PSysEmitter, PSysEmitterCtlr, PSysGravityModifier, PSysModifier,
        PSysRotationModifier, PSysVolumeEmitter, ParticleSystem, TriGeom, VERSION_20_0_0_4,
    };

    fn test_nif(blocks: Vec<Block>) -> Nif {
        let count = blocks.len();
        Nif {
            header: NifHeader {
                magic: "Gamebryo File Format".to_string(),
                version: VERSION_20_0_0_4,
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

    fn float_key(time: f32, value: f32) -> FloatKey {
        FloatKey {
            time,
            value,
            ..Default::default()
        }
    }

    fn float_curve(data: i32, keys: Vec<FloatKey>) -> Vec<Block> {
        vec![
            Block::FloatInterpolator(FloatInterpolator { value: 0.0, data }),
            Block::FloatData(FloatData {
                interpolation: 1,
                keys,
            }),
        ]
    }

    fn bool_curve(data: i32, keys: Vec<BoolKey>) -> Vec<Block> {
        vec![
            Block::BoolInterpolator(BoolInterpolator { value: 0, data, timeline: false }),
            Block::BoolData(BoolData { keys }),
        ]
    }

    fn controller(
        kind: PSysCtlrKind,
        interpolator: i32,
        visibility: i32,
        modifier_name: &str,
    ) -> Block {
        Block::PSysEmitterCtlr(PSysEmitterCtlr {
            kind,
            base: TimeController {
                target: 0,
                flags: 0x000C,
                frequency: 1.0,
                start_time: 0.0,
                stop_time: 2.0,
                ..Default::default()
            },
            interpolator,
            modifier_name: modifier_name.to_string(),
            visibility_interpolator: visibility,
        })
    }

    #[test]
    fn synthetic_emitter_controller_samples_the_full_birth_curve() {
        let mut blocks = vec![
            Block::ParticleSystem(ParticleSystem {
                geom: TriGeom {
                    av: AvObject {
                        base: ObjectNet {
                            name: "sys".to_string(),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    data: 1,
                    skin: -1,
                    shader: None,
                },
                world_space: 0,
                modifiers: vec![2, 11],
                mesh_particles: false,
            }),
            Block::PSysData(PSysData::default()),
            Block::PSysBoxEmitter(PSysBoxEmitter {
                base: PSysVolumeEmitter {
                    base: PSysEmitter {
                        base: PSysModifier {
                            name: "NiPSysBoxEmitter:0".to_string(),
                            target: 0,
                            active: 1,
                            ..Default::default()
                        },
                        speed: 1.0,
                        life_span: 2.0,
                        ..Default::default()
                    },
                    emitter_object: -1,
                },
                width: 4.0,
                height: 2.0,
                depth: 1.0,
            }),
            controller(PSysCtlrKind::Emitter, 4, 9, "NiPSysBoxEmitter:0"),
        ];
        blocks.extend(float_curve(
            5,
            vec![float_key(0.0, 2.0), float_key(2.0, 6.0)],
        ));
        blocks.push(controller(
            PSysCtlrKind::EmitterSpeed,
            7,
            -1,
            "NiPSysBoxEmitter:0",
        ));
        blocks.extend(float_curve(
            8,
            vec![float_key(0.0, 0.0), float_key(2.0, 20.0)],
        ));
        blocks.push(Block::BoolInterpolator(BoolInterpolator {
            value: 0,
            data: 10,
            timeline: false,
        }));
        blocks.push(Block::BoolData(BoolData {
            keys: vec![
                BoolKey {
                    time: 0.0,
                    value: 0,
                    ..Default::default()
                },
                BoolKey {
                    time: 1.0,
                    value: 1,
                    ..Default::default()
                },
                BoolKey {
                    time: 2.0,
                    value: 0,
                    ..Default::default()
                },
            ],
        }));
        blocks.push(Block::PSysGravityModifier(PSysGravityModifier {
            base: PSysModifier {
                name: "NiPSysGravityModifier:8".to_string(),
                target: 0,
                active: 1,
                ..Default::default()
            },
            gravity_axis: fiesta_nif::Vec3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            },
            strength: 1.0,
            ..Default::default()
        }));
        blocks.push(controller(
            PSysCtlrKind::EmitterLifeSpan,
            13,
            -1,
            "NiPSysBoxEmitter:0",
        ));
        blocks.extend(float_curve(
            14,
            vec![float_key(0.0, 2.0), float_key(2.0, 4.0)],
        ));
        blocks.push(controller(
            PSysCtlrKind::GravityStrength,
            16,
            -1,
            "NiPSysGravityModifier:8",
        ));
        blocks.extend(float_curve(
            17,
            vec![float_key(0.0, 1.0), float_key(2.0, 3.0)],
        ));
        blocks.push(controller(
            PSysCtlrKind::ModifierActive,
            19,
            -1,
            "NiPSysBoxEmitter:0",
        ));
        blocks.push(Block::BoolInterpolator(BoolInterpolator {
            value: 0,
            data: 20,
            timeline: false,
        }));
        blocks.push(Block::BoolData(BoolData {
            keys: vec![
                BoolKey {
                    time: 0.0,
                    value: 1,
                    ..Default::default()
                },
                BoolKey {
                    time: 1.0,
                    value: 0,
                    ..Default::default()
                },
                BoolKey {
                    time: 2.0,
                    value: 1,
                    ..Default::default()
                },
            ],
        }));
        blocks.push(controller(
            PSysCtlrKind::ModifierActive,
            22,
            -1,
            "NiPSysGravityModifier:8",
        ));
        blocks.push(Block::BoolInterpolator(BoolInterpolator {
            value: 0,
            data: 23,
            timeline: false,
        }));
        blocks.push(Block::BoolData(BoolData {
            keys: vec![
                BoolKey {
                    time: 0.0,
                    value: 0,
                    ..Default::default()
                },
                BoolKey {
                    time: 1.0,
                    value: 1,
                    ..Default::default()
                },
                BoolKey {
                    time: 2.0,
                    value: 0,
                    ..Default::default()
                },
            ],
        }));
        let nif = test_nif(blocks);
        let recipe = particle_recipe(&nif, 0).expect("particle recipe");
        assert!((recipe.birth_rate.eval(0.0) - 2.0).abs() < 1.0e-6);
        assert!((recipe.birth_rate.eval(1.0) - 4.0).abs() < 1.0e-6);
        assert!((recipe.birth_rate.eval(2.0) - 6.0).abs() < 1.0e-6);
        let speed = recipe.emitter_speed.expect("speed controller");
        assert!((speed.eval(1.0) - 10.0).abs() < 1.0e-6);
        let life = recipe.emitter_life_span.expect("life span controller");
        assert!((life.eval(1.0) - 3.0).abs() < 1.0e-6);
        let gravity = recipe
            .gravity_strength_track
            .expect("gravity strength controller");
        assert!((gravity.eval(1.0) - 2.0).abs() < 1.0e-6);
        let visibility = recipe.emitter_visibility.expect("visibility controller");
        assert!(!visibility.sample(0.0));
        assert!(visibility.sample(1.0));
        assert!(!visibility.sample(2.0));
        let emitter_active = recipe.emitter_active.expect("emitter active controller");
        assert!(emitter_active.sample(0.5));
        assert!(!emitter_active.sample(1.5));
        let gravity_active = recipe.gravity_active.expect("gravity active controller");
        assert!(!gravity_active.sample(0.5));
        assert!(gravity_active.sample(1.5));
    }

    #[test]
    fn real_emitter_parameter_controllers_update_the_recipe() {
        let Ok(value) =
            std::env::var("FIESTA_CLIENT_DIR").or_else(|_| std::env::var("FIESTA_CLIENT"))
        else {
            eprintln!("FIESTA_CLIENT_DIR/FIESTA_CLIENT unset: skipping parameter test");
            return;
        };
        let path = std::path::PathBuf::from(value).join("reseffect/SuccubusHeal_ground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping parameter test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("SuccubusHeal_ground parses");
        let recipe = particle_recipe(&nif, 13).expect("particle recipe");
        let at = 1.15;
        assert!(
            (recipe.birth_rate.eval(at) - 45.0).abs() < 1.0,
            "birth {}",
            recipe.birth_rate.eval(at)
        );
        assert!((recipe.emitter_speed.as_ref().expect("speed curve").eval(at) - 30.0).abs() < 1.0);
        assert!(
            (recipe
                .emitter_initial_radius
                .as_ref()
                .expect("radius curve")
                .eval(at)
                - 17.5)
                .abs()
                < 1.0
        );
        assert!(
            (recipe
                .emitter_declination_var
                .as_ref()
                .expect("declination curve")
                .eval(at)
                - 0.218)
                .abs()
                < 0.01
        );
        let planar = recipe
            .emitter_planar_angle_var
            .as_ref()
            .expect("planar curve");
        assert!((planar.eval(at)).abs() < 1.0e-5);
        let visibility = recipe
            .emitter_visibility
            .as_ref()
            .expect("visibility curve");
        assert!(visibility.sample(1.5));
        assert!(!visibility.sample(1.8));
    }

    #[test]
    fn mesh_emitter_samples_known_vertices_and_triangles() {
        let surface = MeshSurface {
            positions: vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(0.0, 2.0, 0.0),
            ],
            normals: vec![Vec3::Z; 3],
            triangles: vec![[0, 1, 2]],
            emission_axis: Vec3::X,
        };
        let mut mesh = MeshEmitter {
            surfaces: vec![surface],
            velocity_type: 0,
            emission_type: 0,
        };
        let sample = mesh.sample(|| 0.0).expect("vertex sample");
        assert!((sample.position - Vec3::ZERO).length() < 1.0e-6);

        mesh.emission_type = 1;
        let sample = mesh.sample(|| 0.5).expect("face sample");
        assert!((sample.position - Vec3::new(2.0 / 3.0, 2.0 / 3.0, 0.0)).length() < 1.0e-6);

        mesh.emission_type = 2;
        let sample = mesh.sample(|| 0.5).expect("edge sample");
        assert!((sample.position - Vec3::new(1.0, 1.0, 0.0)).length() < 1.0e-6);

        mesh.emission_type = 3;
        let sample = mesh.sample(|| 0.5).expect("surface sample");
        let expected = Vec3::new(2.0 - 2.0f32.sqrt(), 0.5f32.sqrt(), 0.0);
        assert!((sample.position - expected).length() < 1.0e-5, "{sample:?}");
        assert!((sample.normal - Vec3::Z).length() < 1.0e-6, "{sample:?}");
    }

    #[test]
    fn mesh_update_places_the_generation_template() {
        let transform =
            mesh_particle_transform(3, 5, Vec3::new(1.0, 2.0, 3.0), 0.5, Vec3::Z, 2.0, 0.5, 1.5)
                .expect("mesh transform");
        assert_eq!(transform.mesh, 2);
        assert_eq!(transform.translation, Vec3::new(1.0, 2.0, 3.0));
        assert!((transform.scale - 1.0).abs() < 1.0e-6);
        assert!((transform.age - 1.5).abs() < 1.0e-6);
        let expected = Quat::from_rotation_z(0.5) * Vec3::X;
        assert!((transform.rotation * Vec3::X - expected).length() < 1.0e-5);
    }

    #[test]
    fn real_mesh_emitter_extracts_the_authored_surface() {
        let Ok(value) =
            std::env::var("FIESTA_CLIENT_DIR").or_else(|_| std::env::var("FIESTA_CLIENT"))
        else {
            eprintln!("FIESTA_CLIENT_DIR/FIESTA_CLIENT unset: skipping mesh emitter test");
            return;
        };
        let path = std::path::PathBuf::from(value).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping mesh emitter test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("LoginBackground parses");
        let mesh = nif
            .blocks
            .iter()
            .enumerate()
            .filter_map(|(index, block)| {
                matches!(block, Block::ParticleSystem(_))
                    .then(|| particle_recipe(&nif, index))
                    .flatten()
            })
            .find_map(|recipe| recipe.mesh_emitter)
            .expect("mesh emitter recipe");
        assert!(!mesh.surfaces.is_empty());
        let surface = &mesh.surfaces[0];
        assert!(!surface.positions.is_empty());
        assert!(!surface.triangles.is_empty());
        let sample = mesh.sample(|| 0.25).expect("mesh sample");
        assert!(sample.position.is_finite());
        assert!((sample.normal.length() - 1.0).abs() < 1.0e-3);
    }

    #[test]
    fn real_mesh_particle_system_keeps_pool_and_templates() {
        let Ok(value) =
            std::env::var("FIESTA_CLIENT_DIR").or_else(|_| std::env::var("FIESTA_CLIENT"))
        else {
            eprintln!("FIESTA_CLIENT_DIR/FIESTA_CLIENT unset: skipping mesh particle test");
            return;
        };
        let path = std::path::PathBuf::from(value).join("reschar/AlkemisBook04/AlkemisBook04.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping mesh particle test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("AlkemisBook04 parses");
        let (index, recipe) = nif
            .blocks
            .iter()
            .enumerate()
            .filter_map(|(index, block)| {
                matches!(block, Block::ParticleSystem(_))
                    .then(|| particle_recipe(&nif, index).map(|recipe| (index, recipe)))
                    .flatten()
            })
            .find(|(_, recipe)| recipe.mesh_particles)
            .expect("mesh particle system");
        assert_eq!(nif.blocks[index].type_name(), "NiMeshParticleSystem");
        let update = recipe.mesh_update.as_ref().expect("mesh update modifier");
        assert!(!update.templates.is_empty());
        assert!(update.particle_meshes.is_some());
        let data_index = match &nif.blocks[index] {
            Block::ParticleSystem(system) => system.geom.data,
            _ => unreachable!(),
        };
        assert_eq!(
            nif.blocks[data_index as usize].type_name(),
            "NiMeshPSysData"
        );

        let blocks = mesh_template_blocks(&nif, &recipe);
        assert!(!blocks.is_empty(), "template blocks resolve");
        let templates = mesh_templates(&nif, &recipe);
        assert_eq!(templates.len(), blocks.len());
        for template in &templates {
            assert!(!template.positions.is_empty());
            assert!(!template.indices.is_empty());
            assert!(
                template
                    .indices
                    .iter()
                    .all(|index| (*index as usize) < template.positions.len())
            );
        }
        assert_eq!(templates[0].block, blocks[0]);
    }

    #[test]
    fn real_initial_rotation_controller_targets_the_rotation_modifier() {
        let Ok(value) =
            std::env::var("FIESTA_CLIENT_DIR").or_else(|_| std::env::var("FIESTA_CLIENT"))
        else {
            eprintln!("FIESTA_CLIENT_DIR/FIESTA_CLIENT unset: skipping rotation controller test");
            return;
        };
        let path = std::path::PathBuf::from(value).join("reseffect/PrdctSucc.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!(
                "{} missing: skipping rotation controller test",
                path.display()
            );
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("PrdctSucc parses");
        let mut found = false;
        for (index, block) in nif.blocks.iter().enumerate() {
            if !matches!(block, Block::ParticleSystem(_)) {
                continue;
            }
            let Some(recipe) = particle_recipe(&nif, index) else {
                continue;
            };
            if recipe.rotation.is_some()
                && (recipe.initial_rot_angle.is_some() || recipe.initial_rot_speed.is_some())
            {
                found = true;
                break;
            }
        }
        assert!(
            found,
            "the authored initial-rotation controller must resolve to a rotation modifier"
        );
    }

    #[test]
    fn mesh_particle_data_resolves_templates_without_the_update_list() {
        let Ok(value) =
            std::env::var("FIESTA_CLIENT_DIR").or_else(|_| std::env::var("FIESTA_CLIENT"))
        else {
            eprintln!("FIESTA_CLIENT_DIR/FIESTA_CLIENT unset: skipping mesh particle test");
            return;
        };
        let path = std::path::PathBuf::from(value).join("reschar/AlkemisBook04/AlkemisBook04.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping mesh particle test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("AlkemisBook04 parses");
        let (_, mut recipe) = nif
            .blocks
            .iter()
            .enumerate()
            .filter_map(|(index, block)| {
                matches!(block, Block::ParticleSystem(_))
                    .then(|| particle_recipe(&nif, index).map(|recipe| (index, recipe)))
                    .flatten()
            })
            .find(|(_, recipe)| recipe.mesh_particles)
            .expect("mesh particle system");
        let update = recipe.mesh_update.as_mut().expect("mesh update");
        assert!(update.particle_meshes.is_some());
        update.templates.clear();
        let blocks = mesh_template_blocks(&nif, &recipe);
        assert!(
            !blocks.is_empty(),
            "particle_meshes fallback resolves a node subtree"
        );
    }

    #[test]
    fn rotation_modifier_initialises_and_advances() {
        let modifier = RotationModifier {
            rotation_speed: 2.0,
            rotation_speed_variation: 0.0,
            rotation_angle: 0.0,
            rotation_angle_variation: 0.0,
            random_rot_speed_sign: false,
            random_axis: true,
            axis: Vec3::X,
        };
        let mut state = ParticleState::default();
        initialize_rotation(&mut state, &modifier, || 0.5);
        assert!((state.rotation_axis.length() - 1.0).abs() < 1.0e-5);
        update_rotation(&mut state, 0.25);
        assert!((state.rotation_angle - 0.5).abs() < 1.0e-5);
    }

    fn particle_system_block(data: i32, modifiers: Vec<i32>) -> Block {
        Block::ParticleSystem(ParticleSystem {
            geom: TriGeom {
                av: AvObject::default(),
                data,
                skin: -1,
                shader: None,
            },
            world_space: 0,
            modifiers,
            mesh_particles: false,
        })
    }

    #[test]
    fn psys_data_seed_rotation_and_speed_are_consumed() {
        let mut data = PSysData::default();
        data.num_active = 1;
        data.geom.vertices = vec![fiesta_nif::Vec3::default()];
        data.has_rotation_axes = true;
        data.rotation_axes = vec![fiesta_nif::Vec3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }];
        data.has_rotation_angles = true;
        data.rotation_angles = vec![0.75];
        data.has_rotation_speeds = true;
        data.rotation_speeds = vec![2.5];
        let nif = test_nif(vec![
            particle_system_block(1, Vec::new()),
            Block::PSysData(data),
        ]);
        let recipe = particle_recipe(&nif, 0).expect("recipe");
        let seed = recipe.seeds.first().expect("seed");
        assert_eq!(seed.rotation_axis, Some(Vec3::Z));
        assert!((seed.rotation_angle.unwrap() - 0.75).abs() < 1.0e-6);
        assert!((seed.rotation_speed.unwrap() - 2.5).abs() < 1.0e-6);
    }

    #[test]
    fn psys_data_quaternion_seed_rotation_is_converted() {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let mut data = PSysData::default();
        data.num_active = 1;
        data.geom.vertices = vec![fiesta_nif::Vec3::default()];
        data.has_rotations = true;
        data.rotations = vec![[half, 0.0, 0.0, half]];
        let nif = test_nif(vec![
            particle_system_block(1, Vec::new()),
            Block::PSysData(data),
        ]);
        let recipe = particle_recipe(&nif, 0).expect("recipe");
        let seed = recipe.seeds.first().expect("seed");
        assert!(seed.rotation_axis.unwrap().z > 0.99);
        assert!((seed.rotation_angle.unwrap() - std::f32::consts::FRAC_PI_2).abs() < 1.0e-4);
    }

    #[test]
    fn initial_rotation_controllers_drive_the_rotation_modifier() {
        let mut blocks = vec![
            particle_system_block(1, vec![2]),
            Block::PSysData(PSysData::default()),
            Block::PSysRotationModifier(PSysRotationModifier {
                base: PSysModifier {
                    name: "NiPSysRotationModifier:0".to_string(),
                    target: 0,
                    active: 1,
                    ..Default::default()
                },
                rotation_speed: 1.0,
                rotation_angle: 0.1,
                ..Default::default()
            }),
            controller(
                PSysCtlrKind::InitialRotAngle,
                4,
                -1,
                "NiPSysRotationModifier:0",
            ),
        ];
        blocks.extend(float_curve(
            5,
            vec![float_key(0.0, 0.1), float_key(2.0, 0.9)],
        ));
        blocks.push(controller(
            PSysCtlrKind::InitialRotSpeed,
            7,
            -1,
            "NiPSysRotationModifier:0",
        ));
        blocks.extend(float_curve(
            8,
            vec![float_key(0.0, 1.0), float_key(2.0, 5.0)],
        ));
        let nif = test_nif(blocks);
        let recipe = particle_recipe(&nif, 0).expect("recipe");
        let rotation = recipe.rotation.as_ref().expect("rotation modifier");
        let driven = rotation_at(
            rotation,
            recipe.initial_rot_angle.as_ref(),
            recipe.initial_rot_speed.as_ref(),
            1.0,
        );
        assert!((driven.rotation_angle - 0.5).abs() < 1.0e-6);
        assert!((driven.rotation_speed - 3.0).abs() < 1.0e-6);
    }

    #[test]
    fn modifier_active_tracks_gate_drag_bomb_and_colliders() {
        let mut blocks = vec![
            particle_system_block(1, vec![2, 3, 4]),
            Block::PSysData(PSysData::default()),
            Block::PSysDragModifier(PSysDragModifier {
                base: PSysModifier {
                    name: "NiPSysDragModifier:0".to_string(),
                    target: 0,
                    active: 1,
                    ..Default::default()
                },
                drag_object: -1,
                drag_axis: fiesta_nif::Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                },
                percentage: 1.0,
                range: 10.0,
                range_falloff: 10.0,
            }),
            Block::PSysBombModifier(PSysBombModifier {
                base: PSysModifier {
                    name: "NiPSysBombModifier:0".to_string(),
                    target: 0,
                    active: 1,
                    ..Default::default()
                },
                bomb_object: -1,
                bomb_axis: fiesta_nif::Vec3 {
                    x: 1.0,
                    y: 0.0,
                    z: 0.0,
                },
                decay: 1.0,
                delta_v: 1.0,
                ..Default::default()
            }),
            Block::PSysColliderManager(PSysColliderManager {
                base: PSysModifier {
                    name: "NiPSysColliderManager:0".to_string(),
                    target: 0,
                    active: 1,
                    ..Default::default()
                },
                collider: -1,
            }),
            controller(PSysCtlrKind::ModifierActive, 6, -1, "NiPSysDragModifier:0"),
        ];
        blocks.extend(bool_curve(
            7,
            vec![
                BoolKey {
                    time: 0.0,
                    value: 1,
                    ..Default::default()
                },
                BoolKey {
                    time: 1.0,
                    value: 0,
                    ..Default::default()
                },
            ],
        ));
        blocks.push(controller(
            PSysCtlrKind::ModifierActive,
            9,
            -1,
            "NiPSysBombModifier:0",
        ));
        blocks.extend(bool_curve(
            10,
            vec![
                BoolKey {
                    time: 0.0,
                    value: 1,
                    ..Default::default()
                },
                BoolKey {
                    time: 1.0,
                    value: 0,
                    ..Default::default()
                },
            ],
        ));
        blocks.push(controller(
            PSysCtlrKind::ModifierActive,
            12,
            -1,
            "NiPSysColliderManager:0",
        ));
        blocks.extend(bool_curve(
            13,
            vec![
                BoolKey {
                    time: 0.0,
                    value: 1,
                    ..Default::default()
                },
                BoolKey {
                    time: 1.0,
                    value: 0,
                    ..Default::default()
                },
            ],
        ));
        let nif = test_nif(blocks);
        let recipe = particle_recipe(&nif, 0).expect("recipe");
        for track in [
            recipe.drag_active.as_ref().expect("drag active"),
            recipe.bomb_active.as_ref().expect("bomb active"),
            recipe.collider_active.as_ref().expect("collider active"),
        ] {
            assert!(track.sample(0.5));
            assert!(!track.sample(1.5));
        }
    }

    #[test]
    fn reset_on_loop_is_typed_and_wraps() {
        let nif = test_nif(vec![
            particle_system_block(1, Vec::new()),
            Block::PSysData(PSysData::default()),
            Block::PSysResetOnLoopCtlr(TimeController {
                target: 0,
                flags: 0,
                frequency: 1.0,
                start_time: 0.0,
                stop_time: 1.0,
                ..Default::default()
            }),
        ]);
        let recipe = particle_recipe(&nif, 0).expect("recipe");
        let reset = recipe.reset_on_loop.expect("reset controller");
        let previous = reset.position(0.9);
        let current = reset.position(1.1);
        assert!(LoopReset::wrapped(Some(previous), current));
        assert!(!LoopReset::wrapped(Some(0.1), 0.2));
    }

    #[test]
    fn drag_modifier_removes_the_projected_velocity() {
        let drag = DragModifier {
            position: Vec3::ZERO,
            axis: Vec3::X,
            percentage: 1.0,
            range: 100.0,
            range_falloff: 200.0,
        };
        let mut state = ParticleState {
            velocity: Vec3::new(12.0, 3.0, 0.0),
            ..Default::default()
        };
        apply_drag(&mut state, &drag, 1.0 / 60.0);
        assert!(state.velocity.x.abs() < 1.0e-5);
        assert!((state.velocity.y - 3.0).abs() < 1.0e-5);
    }

    #[test]
    fn bomb_modifier_pushes_away_from_the_origin() {
        let bomb = BombModifier {
            position: Vec3::ZERO,
            axis: Vec3::Z,
            decay: 0.0,
            delta_v: 10.0,
            decay_type: 0,
            symmetry_type: 0,
        };
        let mut state = ParticleState {
            position: Vec3::new(2.0, 0.0, 0.0),
            ..Default::default()
        };
        apply_bomb(&mut state, &bomb, 1.0);
        assert!((state.velocity - Vec3::new(10.0, 0.0, 0.0)).length() < 1.0e-5);
    }

    #[test]
    fn gravity_modifier_applies_decay_and_turbulence() {
        let gravity = GravityModifier {
            position: Vec3::ZERO,
            axis: Vec3::Z,
            decay: 1.0,
            strength: 10.0,
            force_type: 0,
            turbulence: 0.0,
            turbulence_scale: 1.0,
        };
        let state = ParticleState {
            position: Vec3::new(0.0, 0.0, 1.0),
            ..Default::default()
        };
        let acceleration = gravity_acceleration(&gravity, &state, || 0.5);
        assert!(
            (acceleration.z - 16.0 / std::f32::consts::E).abs() < 1.0e-4,
            "strength 10 * 1.6, decay 1 over distance 1"
        );
        let turbulent = GravityModifier {
            turbulence: 2.0,
            turbulence_scale: 1.0,
            ..gravity
        };
        let acceleration = gravity_acceleration(&turbulent, &state, || 1.0);
        assert!(
            (acceleration.x - 1000.0).abs() < 1.0e-4,
            "turbulence 2 * scale 1 * 500, unit 1"
        );
    }

    #[test]
    fn grow_fade_scale_uses_generation_and_age() {
        let modifier = GrowFadeModifier {
            grow_time: 1.0,
            grow_generation: 0,
            fade_time: 2.0,
            fade_generation: 0,
        };
        let state = ParticleState {
            age: 0.5,
            life: 4.0,
            ..Default::default()
        };
        assert!((grow_fade_scale(&modifier, &state) - 0.5).abs() < 1.0e-5);
        let fading = ParticleState {
            age: 3.0,
            life: 4.0,
            ..Default::default()
        };
        assert!((grow_fade_scale(&modifier, &fading) - 0.5).abs() < 1.0e-5);
    }

    #[test]
    fn spawn_modifier_creates_the_next_generation() {
        let spawn = SpawnModifier {
            num_spawn_generations: 1,
            percentage_spawned: 1.0,
            min_num_to_spawn: 1,
            max_num_to_spawn: 1,
            spawn_speed_variation: 0.0,
            spawn_dir_variation: 0.0,
            life_span: 2.0,
            life_span_variation: 0.0,
        };
        let parent = ParticleState {
            position: Vec3::new(1.0, 2.0, 3.0),
            velocity: Vec3::X,
            generation: 0,
            ..Default::default()
        };
        let children = spawn_children(&parent, &spawn, || 0.5);
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].generation, 1);
        assert_eq!(children[0].position, parent.position);
        assert!((children[0].life - 2.0).abs() < 1.0e-5);
    }

    #[test]
    fn planar_collider_stops_a_particle_at_the_plane() {
        let colliders = vec![Collider {
            kind: ColliderKind::Planar {
                position: Vec3::ZERO,
                normal: Vec3::Z,
                x_axis: Vec3::X,
                y_axis: Vec3::Y,
                half_width: 10.0,
                half_height: 10.0,
            },
            bounce: 0.0,
            spawn_on_collide: false,
            die_on_collide: false,
        }];
        let mut state = ParticleState {
            position: Vec3::new(0.0, 0.0, -1.0),
            velocity: Vec3::new(0.0, 0.0, -10.0),
            ..Default::default()
        };
        let hit =
            resolve_collision(&mut state, Vec3::new(0.0, 0.0, 1.0), &colliders).expect("plane hit");
        assert!((hit.position.z).abs() < 1.0e-6);
        assert!((state.position.z - 1.0e-3).abs() < 1.0e-5);
        assert!(state.velocity.z.abs() < 1.0e-6);
        assert!((hit.normal - Vec3::Z).length() < 1.0e-5);
    }

    #[test]
    fn bool_track_integrates_sub_frame_visibility_windows() {
        let frame = 1.0 / 60.0;
        let track = BoolTrack {
            keys: vec![
                fiesta_nif::BoolKey {
                    time: 0.0,
                    value: 0,
                    ..Default::default()
                },
                fiesta_nif::BoolKey {
                    time: 0.5,
                    value: 1,
                    ..Default::default()
                },
                fiesta_nif::BoolKey {
                    time: 0.533_333_36,
                    value: 0,
                    ..Default::default()
                },
            ],
            start_time: 0.0,
            stop_time: 10.0,
            frequency: 1.0,
            phase: 0.0,
            cycle_flags: 12,
        };
        let active: f32 = (1..=40)
            .map(|step| {
                let end = step as f32 * frame;
                track.active_fraction(end - frame, end)
            })
            .sum::<f32>()
            * frame;
        assert!(
            (active - 0.033_333_3).abs() < 1.0e-5,
            "two authored 30 Hz frames stay active: {active}"
        );

        let pulse = BoolTrack {
            keys: vec![
                fiesta_nif::BoolKey {
                    time: 0.0,
                    value: 0,
                    ..Default::default()
                },
                fiesta_nif::BoolKey {
                    time: 0.333_333_34,
                    value: 1,
                    ..Default::default()
                },
                fiesta_nif::BoolKey {
                    time: 0.333_343_36,
                    value: 0,
                    ..Default::default()
                },
            ],
            start_time: 0.0,
            stop_time: 10.0,
            frequency: 1.0,
            phase: 0.0,
            cycle_flags: 8,
        };
        let frame_index = 21.0;
        let end = frame_index * frame;
        let fraction = pulse.active_fraction(end - frame, end);
        assert!(
            (fraction * frame - 1.0e-5).abs() < 1.0e-7,
            "microsecond pulse contributes its authored width: {fraction}"
        );
    }

    #[test]
    fn planar_collider_settles_and_rolls() {
        let colliders = vec![Collider {
            kind: ColliderKind::Planar {
                position: Vec3::ZERO,
                normal: Vec3::Z,
                x_axis: Vec3::X,
                y_axis: Vec3::Y,
                half_width: 10.0,
                half_height: 10.0,
            },
            bounce: 0.5,
            spawn_on_collide: false,
            die_on_collide: false,
        }];
        let mut state = ParticleState {
            position: Vec3::new(0.0, 0.0, -1.0),
            velocity: Vec3::new(5.0, 0.0, -10.0),
            radius: 1.0,
            ..Default::default()
        };
        resolve_collision(&mut state, Vec3::new(0.0, 0.0, 1.0), &colliders).expect("plane hit");
        assert!((state.position.z - 1.0e-3).abs() < 1.0e-5);
        // First contact reflects fully and then scales the whole velocity by
        // the authored bounce, so the tangent settles with it.
        assert!((state.velocity.x - 2.5).abs() < 1.0e-6, "tangent scaled by bounce");
        assert!((state.velocity.z - 5.0).abs() < 1.0e-6, "bounce 0.5");
        assert!((state.rotation_axis - Vec3::NEG_Y).length() < 1.0e-5);
        assert!((state.rotation_speed - 2.5).abs() < 1.0e-5);
    }

    #[test]
    fn spherical_collider_reflects_a_particle() {
        let colliders = vec![Collider {
            kind: ColliderKind::Spherical {
                center: Vec3::ZERO,
                radius: 1.0,
            },
            bounce: 1.0,
            spawn_on_collide: false,
            die_on_collide: false,
        }];
        let mut state = ParticleState {
            position: Vec3::new(0.0, 0.0, -1.5),
            velocity: Vec3::new(0.0, 0.0, -10.0),
            ..Default::default()
        };
        resolve_collision(&mut state, Vec3::new(0.0, 0.0, -0.5), &colliders).expect("sphere hit");
        assert!((state.position.z + 1.0 - 1.0e-3).abs() < 1.0e-5);
        assert!(state.velocity.z > 0.0);
    }

    #[test]
    fn out_of_range_system_is_not_a_recipe() {
        let Ok(value) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping particle test");
            return;
        };
        let path = std::path::PathBuf::from(value).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping particle test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("login background parses");
        assert!(particle_recipe(&nif, nif.blocks.len()).is_none());
    }

    #[test]
    fn login_particles_keep_their_authored_color_track() {
        let Ok(value) =
            std::env::var("FIESTA_CLIENT_DIR").or_else(|_| std::env::var("FIESTA_CLIENT"))
        else {
            eprintln!("FIESTA_CLIENT_DIR/FIESTA_CLIENT unset: skipping particle test");
            return;
        };
        let compact = value.to_ascii_lowercase().contains("compact");
        let path = std::path::PathBuf::from(value).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping particle test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("login background parses");
        let track = nif
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| matches!(block, Block::ParticleSystem(_)))
            .find_map(|(index, _)| particle_recipe(&nif, index)?.color_track)
            .expect("login background has a coloured particle system");
        assert!(!track.keys.is_empty());
        // Both measured corpora author every NiColorData as linear.
        assert_eq!(track.interpolation, 1);
        if compact {
            // Reference curve from COMPACT LoginBackground.nif node 981.
            let at_025 = track.eval(0.25);
            let at_075 = track.eval(0.75);
            assert!((at_025[0] - 0.500).abs() < 1e-3, "{at_025:?}");
            assert!((at_025[1] - 0.259).abs() < 1e-3, "{at_025:?}");
            assert!((at_025[2] - 0.841).abs() < 1e-3, "{at_025:?}");
            assert!((at_025[3] - 0.500).abs() < 1e-3, "{at_025:?}");
            assert!((at_075[0] - 0.024).abs() < 1e-3, "{at_075:?}");
            assert!((at_075[1] - 0.759).abs() < 1e-3, "{at_075:?}");
            assert!((at_075[2] - 0.500).abs() < 1e-3, "{at_075:?}");
            assert!((at_075[3] - 1.000).abs() < 1e-3, "{at_075:?}");
        }
    }

    fn unit_sequence(values: &[f32]) -> impl FnMut() -> f32 {
        let values = values.to_vec();
        let mut index = 0;
        move || {
            let value = values[index % values.len()];
            index += 1;
            value
        }
    }

    #[test]
    fn sphere_and_cylinder_shapes_match_the_authored_sampling() {
        let sphere = sample_emitter_position(
            ParticleShape::Sphere { radius: 4.0 },
            1.0,
            unit_sequence(&[0.5, 0.5, 0.5]),
        );
        assert!(sphere.length() > 1.999 && sphere.length() < 2.001);
        assert!((sphere.z + 2.0).abs() < 1.0e-4);

        let cylinder = sample_emitter_position(
            ParticleShape::Cylinder {
                radius: 4.0,
                height: 10.0,
            },
            1.0,
            unit_sequence(&[0.5, 0.5, 0.5]),
        );
        assert!((cylinder.x + 2.0).abs() < 1.0e-4);
        assert!(cylinder.y.abs() < 1.0e-4);
        assert!(cylinder.z.abs() < 1.0e-4);

        let boxed = sample_emitter_position(
            ParticleShape::Box {
                width: 4.0,
                height: 6.0,
                depth: 8.0,
            },
            1.0,
            unit_sequence(&[0.5, 0.5, 0.5]),
        );
        assert!(boxed.length() < 1.0e-5);
    }

    #[test]
    fn box_axes_use_independent_authored_extents() {
        let x = sample_emitter_position(
            ParticleShape::Box {
                width: 4.0,
                height: 0.0,
                depth: 0.0,
            },
            1.0,
            unit_sequence(&[1.0, 0.0, 0.0]),
        );
        assert!((x.x - 2.0).abs() < 1.0e-5);
        assert!(x.y.abs() < 1.0e-6 && x.z.abs() < 1.0e-6);

        let y = sample_emitter_position(
            ParticleShape::Box {
                width: 0.0,
                height: 6.0,
                depth: 0.0,
            },
            1.0,
            unit_sequence(&[0.0, 1.0, 0.0]),
        );
        assert!((y.y - 3.0).abs() < 1.0e-5);
        assert!(y.x.abs() < 1.0e-6 && y.z.abs() < 1.0e-6);

        let z = sample_emitter_position(
            ParticleShape::Box {
                width: 0.0,
                height: 0.0,
                depth: 8.0,
            },
            1.0,
            unit_sequence(&[0.0, 0.0, 1.0]),
        );
        assert!((z.z - 4.0).abs() < 1.0e-5);
        assert!(z.x.abs() < 1.0e-6 && z.y.abs() < 1.0e-6);
    }

    #[test]
    fn zero_extent_box_emits_from_a_point_not_the_particle_radius() {
        let sample = sample_emitter_position(
            ParticleShape::Box {
                width: 0.0,
                height: 0.0,
                depth: 0.0,
            },
            2.0,
            unit_sequence(&[0.5, 0.5, 0.5]),
        );
        assert_eq!(sample, Vec3::ZERO);
    }

    #[test]
    fn a_missing_volume_block_keeps_the_radius_fallback() {
        let sample =
            sample_emitter_position(ParticleShape::Point, 2.0, unit_sequence(&[0.5, 0.5, 0.5]));
        assert!((sample.length() - 2.0).abs() < 1.0e-4);
    }

    #[test]
    fn emitter_object_matrix_is_relative_to_the_particle_system() {
        let system = Mat4::from_translation(Vec3::new(100.0, 0.0, 0.0));
        let object = Mat4::from_translation(Vec3::new(104.0, 0.0, 0.0));
        let relative = emitter_object_matrix(&[system, object], 0, 1);
        assert!((relative.transform_point3(Vec3::ZERO) - Vec3::new(4.0, 0.0, 0.0)).length() < 1.0e-5);
        assert_eq!(
            emitter_object_matrix(&[system, object], 0, -1),
            Mat4::IDENTITY
        );
    }

    #[test]
    fn sphere_and_cylinder_samples_stay_inside_the_authored_bounds() {
        let sphere = sample_emitter_position(
            ParticleShape::Sphere { radius: 3.0 },
            1.0,
            unit_sequence(&[0.999, 0.999, 0.999]),
        );
        assert!(sphere.length() <= 3.0 + 1.0e-4);

        let cylinder = sample_emitter_position(
            ParticleShape::Cylinder {
                radius: 3.0,
                height: 8.0,
            },
            1.0,
            unit_sequence(&[0.999, 0.999, 0.999]),
        );
        assert!(cylinder.x * cylinder.x + cylinder.y * cylinder.y <= 9.0 + 1.0e-4);
        assert!(cylinder.z.abs() <= 4.0 + 1.0e-4);
    }

    #[test]
    fn real_sphere_and_cylinder_fixtures_keep_their_base_parameters() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping volume emitter fixture");
            return;
        };
        for (relative, want_sphere) in [
            ("reschar/LetterWing/LetterWing.nif", true),
            ("reseffect/ItemEffect071.nif", false),
        ] {
            let path = std::path::PathBuf::from(&root).join(relative);
            let Ok(data) = std::fs::read(&path) else {
                eprintln!(
                    "{} missing: skipping volume emitter fixture",
                    path.display()
                );
                continue;
            };
            let nif = fiesta_nif::parse(&data).expect("volume emitter fixture parses");
            let mut found = false;
            for (index, block) in nif.blocks.iter().enumerate() {
                let Block::ParticleSystem(system) = block else {
                    continue;
                };
                let Some(recipe) = particle_recipe(&nif, index) else {
                    continue;
                };
                let Some(base) =
                    system
                        .modifiers
                        .iter()
                        .find_map(|&modifier| match block_ref(&nif, modifier) {
                            Some(Block::PSysSphereEmitter(emitter)) => Some(&emitter.base.base),
                            Some(Block::PSysCylinderEmitter(emitter)) => Some(&emitter.base.base),
                            _ => None,
                        })
                else {
                    continue;
                };
                let shape_matches = match &recipe.emitter.shape {
                    ParticleShape::Sphere { radius } => want_sphere && *radius > 0.0,
                    ParticleShape::Cylinder { radius, height } => {
                        !want_sphere && *radius > 0.0 && *height > 0.0
                    }
                    _ => false,
                };
                if !shape_matches {
                    continue;
                }
                assert!((recipe.emitter.speed - base.speed).abs() < 1.0e-6);
                assert!((recipe.emitter.speed_var - base.speed_variation).abs() < 1.0e-6);
                assert!((recipe.emitter.declination - base.declination).abs() < 1.0e-6);
                assert!((recipe.emitter.planar_angle - base.planar_angle).abs() < 1.0e-6);
                assert!((recipe.emitter.life - base.life_span).abs() < 1.0e-6);
                found = true;
            }
            assert!(found, "{relative} has a matching volume emitter");
        }
    }

    #[test]
    fn real_particle_systems_keep_their_authored_texture() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping particle texture test");
            return;
        };
        let path = std::path::PathBuf::from(root).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping particle texture test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("login NIF parses");
        let recipe = particle_recipe(&nif, 981).expect("particle recipe");
        let name = match recipe.texture {
            Some(TextureRef::Internal { name, .. })
        | Some(TextureRef::External { name, .. })
        | Some(TextureRef::Cube { name, .. }) => {
                name
            }
            None => panic!("particle system 981 has an authored texture"),
        };
        assert!(name.to_ascii_lowercase().starts_with("ball"));
    }

    #[test]
    fn login_particles_snapshot_only_num_active_entries() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping active-particle test");
            return;
        };
        let path = std::path::PathBuf::from(root).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping active-particle test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("login NIF parses");
        for (index, block) in nif.blocks.iter().enumerate() {
            let Block::ParticleSystem(system) = block else {
                continue;
            };
            let Some(Block::PSysData(data)) = block_ref(&nif, system.geom.data) else {
                continue;
            };
            let recipe = particle_recipe(&nif, index).expect("particle recipe");
            assert_eq!(
                recipe.seeds.len(),
                data.num_active as usize,
                "system {index} must not treat the saved pool as live particles"
            );
        }
    }

    #[test]
    fn reference_particle_fields_are_classified() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping particle field audit");
            return;
        };
        let root = std::path::PathBuf::from(root);
        for (relative, system) in [
            ("resmenu/account/LoginBackground.nif", 981usize),
            ("reseffect/PrdctSucc.nif", 8usize),
        ] {
            let path = root.join(relative);
            let Ok(data) = std::fs::read(&path) else {
                eprintln!("{} missing: skipping particle field audit", path.display());
                continue;
            };
            let nif = fiesta_nif::parse(&data).expect("particle field fixture parses");
            let fields = particle_field_statuses(&nif, system);
            assert!(!fields.is_empty(), "{relative} system {system}");
            let mut names = std::collections::HashSet::new();
            for field in &fields {
                assert!(!field.name.is_empty(), "{relative} system {system}");
                assert!(
                    names.insert(field.name),
                    "{relative} system {system}: duplicate {}",
                    field.name
                );
                assert!(matches!(
                    field.status,
                    ParticleFieldStatus::Applied
                        | ParticleFieldStatus::Partial
                        | ParticleFieldStatus::Unsupported
                        | ParticleFieldStatus::Absent
                ));
            }
            let recipe = particle_recipe(&nif, system).expect("particle recipe");
            assert_eq!(recipe.data.active, recipe.seeds.len());
            assert!(recipe.data.pool >= recipe.data.active);
            assert!(recipe.data.pool > 0);
        }
    }

    #[test]
    fn login_particles_keep_the_authored_blend_mode() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping particle blend test");
            return;
        };
        let path = std::path::PathBuf::from(root).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping particle blend test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("login NIF parses");
        assert!(
            particle_recipe(&nif, 1976)
                .expect("orange emitter")
                .additive,
            "system 1976 authors inverse-source-colour / one"
        );
        assert!(
            !particle_recipe(&nif, 1364)
                .expect("feather emitter")
                .additive,
            "system 1364 must keep its alpha blend"
        );
    }

    #[test]
    fn particle_world_includes_the_animated_parent() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping particle parent test");
            return;
        };
        let path = std::path::PathBuf::from(root).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping particle parent test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("login NIF parses");
        let mut worlds = vec![Mat4::IDENTITY; nif.blocks.len()];
        worlds[1974] = Mat4::from_translation(Vec3::new(10.0, 20.0, 30.0));
        let mut parents = vec![None; nif.blocks.len()];
        parents[1976] = Some(1974);
        let world = particle_system_world(&nif, 1976, &worlds, &parents);
        assert_eq!(world.w_axis.truncate(), Vec3::new(10.0, 20.0, 30.0));
    }
}
