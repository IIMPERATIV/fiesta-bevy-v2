//! Generic particle pipeline for NIF effect scenes.
//!
//! `NiParticleSystem` / `NiMeshParticleSystem` blocks share one parser
//! variant. This module reads the particle data, emitters and modifiers,
//! simulates particles on the CPU and renders one camera-facing quad per
//! particle into a dynamic mesh.

use bevy::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::render::render_resource::PrimitiveTopology;

use fiesta_nif::{
    Block, Color4, Nif,
};

fn block_ref(nif: &Nif, index: i32) -> Option<&Block> {
    if index < 0 {
        None
    } else {
        nif.blocks.get(index as usize)
    }
}

#[derive(Clone, Copy)]
struct ParticleState {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

#[derive(Clone)]
struct EmitterParams {
    speed: f32,
    speed_var: f32,
    declination: f32,
    declination_var: f32,
    planar_angle: f32,
    planar_angle_var: f32,
    initial_radius: f32,
    radius_var: f32,
    life: f32,
    life_var: f32,
    box_width: f32,
    box_height: f32,
    box_depth: f32,
}

/// One particle system extracted from a NIF.
#[derive(Component)]
pub struct ParticleCloud {
    particles: Vec<ParticleState>,
    emitter: EmitterParams,
    gravity: Vec3,
    gravity_strength: f32,
    fade_time: f32,
    color_keys: Vec<(f32, Color4)>,
    base_color: Color,
    mesh: Handle<Mesh>,
}

const QUAD_INDICES: [u32; 6] = [0, 1, 2, 0, 2, 3];

pub fn spawn_particle_clouds(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    nif: &Nif,
    system_index: usize,
    transform: Mat4,
) -> Vec<Entity> {
    let mut entities = Vec::new();

    let Some(Block::ParticleSystem(system)) = nif.blocks.get(system_index) else {
        return entities;
    };
    let Some(Block::PSysData(data)) = block_ref(nif, system.geom.data) else {
        return entities;
    };

    {
        let mut emitter = EmitterParams {
            speed: 0.0,
            speed_var: 0.0,
            declination: 0.0,
            declination_var: 0.0,
            planar_angle: 0.0,
            planar_angle_var: 0.0,
            initial_radius: 0.0,
            radius_var: 0.0,
            life: 1.0,
            life_var: 0.0,
            box_width: 0.0,
            box_height: 0.0,
            box_depth: 0.0,
        };
        let mut gravity = Vec3::ZERO;
        let mut gravity_strength = 0.0;
        let mut fade_time = 0.0;
        let mut color_keys: Vec<(f32, Color4)> = Vec::new();

        for &modifier in &system.modifiers {
            match block_ref(nif, modifier) {
                Some(Block::PSysBoxEmitter(box_emitter)) => {
                    emitter.speed = box_emitter.base.base.speed;
                    emitter.speed_var = box_emitter.base.base.speed_variation;
                    emitter.declination = box_emitter.base.base.declination;
                    emitter.declination_var = box_emitter.base.base.declination_variation;
                    emitter.planar_angle = box_emitter.base.base.planar_angle;
                    emitter.planar_angle_var = box_emitter.base.base.planar_angle_variation;
                    emitter.initial_radius = box_emitter.base.base.initial_radius;
                    emitter.radius_var = box_emitter.base.base.radius_variation;
                    emitter.life = box_emitter.base.base.life_span;
                    emitter.life_var = box_emitter.base.base.life_span_variation;
                    emitter.box_width = box_emitter.width;
                    emitter.box_height = box_emitter.height;
                    emitter.box_depth = box_emitter.depth;
                }
                Some(Block::PSysGravityModifier(gravity_mod)) => {
                    gravity = Vec3::new(
                        gravity_mod.gravity_axis.x,
                        gravity_mod.gravity_axis.y,
                        gravity_mod.gravity_axis.z,
                    );
                    gravity_strength = gravity_mod.strength;
                }
                Some(Block::PSysGrowFadeModifier(grow_fade)) => {
                    fade_time = grow_fade.fade_time;
                }
                Some(Block::PSysRotationModifier(_)) => {}
                Some(Block::PSysColorModifier(color_mod)) => {
                    if let Some(Block::ColorData(color_data)) =
                        block_ref(nif, color_mod.data)
                    {
                        color_keys = color_data
                            .keys
                            .iter()
                            .map(|key| (key.time, key.value))
                            .collect();
                    }
                }
                _ => {}
            }
        }

        let initial_positions: Vec<Vec3> = data
            .geom
            .vertices
            .iter()
            .map(|v| Vec3::new(v.x, v.y, v.z))
            .collect();
        let num = initial_positions.len().max(1);
        let mut particles = Vec::with_capacity(num);
        for i in 0..num {
            let pos = initial_positions.get(i).copied().unwrap_or(Vec3::ZERO);
            let info = data.particle_info.get(i);
            let vel = info
                .map(|info| Vec3::new(info.velocity.x, info.velocity.y, info.velocity.z))
                .unwrap_or(Vec3::ZERO);
            let age = info.map(|info| info.age).unwrap_or(0.0);
            let life = info
                .map(|info| info.life_span)
                .filter(|life| *life > 0.0)
                .unwrap_or(emitter.life.max(0.1));
            particles.push(ParticleState {
                pos,
                vel,
                age,
                life,
                size: data.sizes.get(i).copied().unwrap_or(1.0),
            });
        }

        let base_color = data
            .geom
            .colors
            .first()
            .map(|color| Color::srgba(color.r, color.g, color.b, color.a))
            .unwrap_or(Color::WHITE);

        let mesh = meshes.add(particle_mesh(num));
        let material = materials.add(StandardMaterial {
            base_color,
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        });
        let entity = commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                Transform::from_matrix(transform),
                ParticleCloud {
                    particles,
                    emitter,
                    gravity,
                    gravity_strength,
                    fade_time,
                    color_keys,
                    base_color,
                    mesh,
                },
            ))
            .id();
        entities.push(entity);
    }

    entities
}

fn particle_mesh(count: usize) -> Mesh {
    let positions = vec![[0.0; 3]; count * 4];
    let normals = vec![[0.0, 1.0, 0.0]; count * 4];
    let uvs = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]].repeat(count);
    let colors = vec![[1.0, 1.0, 1.0, 1.0]; count * 4];
    let mut indices = Vec::with_capacity(count * 6);
    for i in 0..count {
        let base = (i * 4) as u32;
        for &offset in &QUAD_INDICES {
            indices.push(base + offset);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(bevy::render::mesh::Indices::U32(indices));
    mesh
}

fn particle_spawn(
    emitter: &EmitterParams,
    rng: &mut u32,
) -> (Vec3, Vec3, f32, f32) {
    let r1 = rng_f32(rng);
    let r2 = rng_f32(rng);
    let r3 = rng_f32(rng);
    let pos = Vec3::new(
        (r1 - 0.5) * emitter.box_width,
        (r2 - 0.5) * emitter.box_height,
        (r3 - 0.5) * emitter.box_depth,
    );
    let declination = emitter.declination + (rng_f32(rng) - 0.5) * 2.0 * emitter.declination_var;
    let planar = emitter.planar_angle + (rng_f32(rng) - 0.5) * 2.0 * emitter.planar_angle_var;
    let speed = emitter.speed + (rng_f32(rng) - 0.5) * 2.0 * emitter.speed_var;
    let dir = Vec3::new(
        declination.sin() * planar.cos(),
        declination.cos(),
        declination.sin() * planar.sin(),
    );
    let vel = dir * speed;
    let life = (emitter.life + (rng_f32(rng) - 0.5) * 2.0 * emitter.life_var).max(0.05);
    let size = emitter.initial_radius + (rng_f32(rng) - 0.5) * 2.0 * emitter.radius_var;
    (pos, vel, life, size)
}

fn rng_f32(state: &mut u32) -> f32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    (x & 0x00FF_FFFF) as f32 / 16_777_216.0
}

pub fn update_particle_clouds(
    time: Res<Time>,
    mut clouds: Query<&mut ParticleCloud>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Query<&Transform, With<Camera3d>>,
    mut rng: Local<u32>,
) {
    let dt = time.delta_secs();
    let Ok(camera_transform) = camera.single() else {
        return;
    };
    let camera_pos = camera_transform.translation;
    if *rng == 0 {
        *rng = 0x9E37_79B9;
    }

    for mut cloud in clouds.iter_mut() {
        let ParticleCloud {
            particles,
            emitter,
            gravity,
            gravity_strength,
            fade_time,
            color_keys,
            base_color,
            mesh,
            ..
        } = &mut *cloud;

        for particle in particles.iter_mut() {
            particle.age += dt;
            if particle.age > particle.life {
                let (pos, vel, life, size) = particle_spawn(emitter, &mut *rng);
                particle.pos = pos;
                particle.vel = vel;
                particle.age = 0.0;
                particle.life = life;
                if size > 0.0 {
                    particle.size = size;
                }
            }
            particle.vel += *gravity * *gravity_strength * dt;
            particle.pos += particle.vel * dt;
        }

        let Some(mut mesh) = meshes.get_mut(mesh) else {
            continue;
        };
        let mut positions = Vec::with_capacity(particles.len() * 4);
        let mut colors = Vec::with_capacity(particles.len() * 4);
        for particle in particles.iter() {
            let to_camera = (camera_pos - particle.pos).normalize_or_zero();
            let right = to_camera.cross(Vec3::Y).normalize_or_zero();
            let up = right.cross(to_camera);
            let half = particle.size * 0.5;
            let r = right * half;
            let u = up * half;
            positions.push((particle.pos - r - u).to_array());
            positions.push((particle.pos + r - u).to_array());
            positions.push((particle.pos + r + u).to_array());
            positions.push((particle.pos - r + u).to_array());

            let fade = if *fade_time > 0.0 {
                1.0 - (particle.age / particle.life).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let alpha = fade
                * color_keys
                    .first()
                    .map(|(_, color)| color.a)
                    .unwrap_or(1.0);
            let linear = base_color.to_linear();
            for _ in 0..4 {
                colors.push([linear.red, linear.green, linear.blue, alpha]);
            }
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    }
}

