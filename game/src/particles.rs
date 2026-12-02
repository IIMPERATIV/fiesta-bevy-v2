//! Generic particle pipeline for NIF effect scenes.
//!
//! `NiParticleSystem` / `NiMeshParticleSystem` blocks share one parser
//! variant. This module reads the particle data, emitters and modifiers,
//! simulates particles on the CPU and renders one camera-facing quad per
//! particle into a dynamic mesh.

use bevy::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::render::render_resource::PrimitiveTopology;

use fiesta_nif::Nif;
use fiesta_runtime::nif_particles::{ParticleEmitter, particle_recipe};

#[derive(Clone, Copy)]
struct ParticleState {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

/// One particle system extracted from a NIF.
#[derive(Component)]
pub struct ParticleCloud {
    particles: Vec<ParticleState>,
    emitter: ParticleEmitter,
    gravity: Vec3,
    gravity_strength: f32,
    fade_time: f32,
    color_keys: Vec<(f32, fiesta_nif::Color4)>,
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

    let Some(recipe) = particle_recipe(nif, system_index) else {
        return entities;
    };

    {
        let particles: Vec<ParticleState> = recipe
            .seeds
            .iter()
            .map(|seed| ParticleState {
                pos: seed.pos,
                vel: seed.vel,
                age: seed.age,
                life: seed.life,
                size: seed.size,
            })
            .collect();
        let base_color = Color::srgba(
            recipe.base_color[0],
            recipe.base_color[1],
            recipe.base_color[2],
            recipe.base_color[3],
        );

        let mesh = meshes.add(particle_mesh(particles.len().max(1)));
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
                    emitter: recipe.emitter,
                    gravity: recipe.gravity,
                    gravity_strength: recipe.gravity_strength,
                    fade_time: recipe.fade_time,
                    color_keys: recipe.color_keys,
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
    emitter: &ParticleEmitter,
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

