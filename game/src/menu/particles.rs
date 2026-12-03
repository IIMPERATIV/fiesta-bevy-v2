//! NIF particle systems of the account scene.
//!
//! The authored recipes (`fiesta_runtime::nif_particles`) provide seeds,
//! emitter shape, gravity, fade time and colour keys; the simulation and the
//! rendering are written here. Sprites use a generated soft disc, so a
//! missing texture cannot turn the clouds black (the old failure mode).

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use fiesta_nif::Nif;
use fiesta_runtime::nif_particles::{ParticleRecipe, particle_recipe};
use fiesta_runtime::nif_query::{is_particle_system, rot_z_up};

use super::MenuRoot;

/// Hard cap per system so a bad recipe cannot spam the scene.
const MAX_PER_SYSTEM: usize = 64;

/// One live particle.
struct Particle {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    entity: Entity,
    material: Handle<StandardMaterial>,
}

/// One authored particle system and its live particles.
pub struct Cloud {
    particles: Vec<Particle>,
    gravity: Vec3,
    fade_time: f32,
    color_keys: Vec<(f32, fiesta_nif::Color4)>,
    base_color: [f32; 4],
}

/// Spawns every particle system of `nif` at its node's authored world.
pub fn spawn_systems(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    nif: &Nif,
    worlds: &[Mat4],
    parents: &[Option<usize>],
) -> Vec<Cloud> {
    let Some(sprite) = soft_sprite(images) else {
        return Vec::new();
    };
    let orient = Mat4::from_quat(rot_z_up());
    let mut clouds = Vec::new();

    for (index, block) in nif.blocks.iter().enumerate() {
        if !is_particle_system(block) {
            continue;
        }
        let Some(recipe) = particle_recipe(nif, index) else {
            continue;
        };
        let node = parents.get(index).copied().flatten().unwrap_or(0);
        let world = orient * worlds.get(node).copied().unwrap_or(Mat4::IDENTITY);
        if let Some(cloud) = spawn_cloud(commands, meshes, materials, &sprite, &recipe, world) {
            clouds.push(cloud);
        }
    }

    clouds
}

fn spawn_cloud(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    sprite: &Handle<Image>,
    recipe: &ParticleRecipe,
    world: Mat4,
) -> Option<Cloud> {
    if recipe.seeds.is_empty() {
        return None;
    }
    let rotation = world.to_scale_rotation_translation().1;
    let mesh = meshes.add(Rectangle::new(1.0, 1.0));
    let mut particles = Vec::new();

    for seed in recipe.seeds.iter().take(MAX_PER_SYSTEM) {
        let pos = world.transform_point3(Vec3::new(seed.pos.x, seed.pos.y, seed.pos.z));
        let vel = rotation * seed.vel;
        let life = seed.life.max(0.1);
        let size = seed.size.max(1.0) * 4.0;
        let material = materials.add(sprite_material(sprite, &recipe.base_color));
        let entity = commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(pos).with_scale(Vec3::splat(size)),
                MenuRoot,
            ))
            .id();
        particles.push(Particle {
            pos,
            vel,
            age: seed.age.clamp(0.0, life),
            life,
            entity,
            material,
        });
    }

    Some(Cloud {
        particles,
        gravity: Vec3::new(recipe.gravity.x, recipe.gravity.y, recipe.gravity.z)
            * recipe.gravity_strength,
        fade_time: recipe.fade_time,
        color_keys: recipe.color_keys.clone(),
        base_color: recipe.base_color,
    })
}

/// Advances every cloud, respawning particles at the end of their life.
pub fn animate_clouds(
    clouds: &mut [Cloud],
    transforms: &mut Query<&mut Transform>,
    materials: &mut Assets<StandardMaterial>,
    dt: f32,
) {
    for cloud in clouds {
        for particle in &mut cloud.particles {
            particle.age += dt;
            if particle.age > particle.life {
                particle.age = 0.0;
            }
            particle.vel += cloud.gravity * dt;
            particle.pos += particle.vel * dt;

            if let Ok(mut transform) = transforms.get_mut(particle.entity) {
                transform.translation = particle.pos;
            }
            let alpha = fade(particle.age, particle.life, cloud.fade_time)
                * color_at(&cloud.color_keys, particle.age, cloud.base_color)[3];
            if let Some(mut material) = materials.get_mut(&particle.material) {
                material.base_color.set_alpha(alpha);
            }
        }
    }
}

fn fade(age: f32, life: f32, fade_time: f32) -> f32 {
    let fade = fade_time.max(0.001);
    let in_alpha = (age / fade).clamp(0.0, 1.0);
    let out_alpha = ((life - age) / fade).clamp(0.0, 1.0);
    in_alpha.min(out_alpha)
}

fn color_at(keys: &[(f32, fiesta_nif::Color4)], age: f32, base: [f32; 4]) -> [f32; 4] {
    if keys.is_empty() {
        return base;
    }
    let mut current = base;
    for (time, color) in keys {
        if age >= *time {
            current = [color.r, color.g, color.b, color.a];
        } else {
            break;
        }
    }
    current
}

fn sprite_material(sprite: &Handle<Image>, base: &[f32; 4]) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(base[0], base[1], base[2], base[3]),
        base_color_texture: Some(sprite.clone()),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        ..default()
    }
}

/// Generated soft disc with a radial alpha falloff.
fn soft_sprite(images: &mut Assets<Image>) -> Option<Handle<Image>> {
    let size = 64u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    let center = (size as f32 - 1.0) * 0.5;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let distance = (dx * dx + dy * dy).sqrt() / center;
            let alpha = (1.0 - distance).clamp(0.0, 1.0);
            let alpha = (alpha * alpha * 255.0) as u8;
            data.extend_from_slice(&[255, 255, 255, alpha]);
        }
    }
    Some(images.add(Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_ramps_in_and_out() {
        assert_eq!(fade(0.0, 4.0, 1.0), 0.0);
        assert_eq!(fade(0.5, 4.0, 1.0), 0.5);
        assert_eq!(fade(2.0, 4.0, 1.0), 1.0);
        assert_eq!(fade(4.0, 4.0, 1.0), 0.0);
    }

    #[test]
    fn colour_keys_are_sampled_by_age() {
        let keys = vec![
            (0.0, fiesta_nif::Color4 { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }),
            (2.0, fiesta_nif::Color4 { r: 0.0, g: 1.0, b: 0.0, a: 1.0 }),
        ];
        assert_eq!(color_at(&keys, 1.0, [0.0; 4])[0], 1.0);
        assert_eq!(color_at(&keys, 3.0, [0.0; 4])[1], 1.0);
    }
}
