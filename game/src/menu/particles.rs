//! NIF particle systems of the account scene.
//!
//! Recipes come from `fiesta_runtime::nif_particles` (emitter, birth rate,
//! gravity, fade, colour keys and the authored seed particles). This module
//! runs a small CPU simulation: emitters emit at their authored rate, box
//! emitters spawn inside their volume, local-space systems follow their node,
//! world-space systems stay in world space, and the soft sprite is oriented
//! toward the camera. It owns no scene-specific constants.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use fiesta_nif::Nif;
use fiesta_runtime::map_animation::{ColorTrack, FloatTrack};
use fiesta_runtime::nif_particles::{
    apply_bomb, apply_drag, gravity_acceleration, grow_fade_scale, initialize_rotation,
    particle_recipe, resolve_collision, spawn_children, update_rotation, BombModifier, BoolTrack,
    Collider, DragModifier, GravityModifier, GrowFadeModifier, MeshEmitter, ParticleEmitter,
    ParticleRecipe, ParticleState, RotationModifier, SpawnModifier,
};
use fiesta_runtime::nif_query::{is_particle_system, rot_z_up};

use super::MenuRoot;

/// Hard cap per system so a bad recipe cannot spam the scene.
const MAX_PER_SYSTEM: usize = 96;

/// One live particle, in emitter-local space (or world space when the system
/// is authored as world-space).
struct Particle {
    state: ParticleState,
    entity: Entity,
    material: Handle<StandardMaterial>,
}

/// One authored particle system and its live particles.
pub struct Cloud {
    particles: Vec<Particle>,
    node: usize,
    world_space: bool,
    gravity_axis: Vec3,
    gravity_strength: f32,
    gravity_strength_track: Option<FloatTrack>,
    gravity_active: Option<BoolTrack>,
    fade_time: f32,
    color_track: Option<ColorTrack>,
    base_color: [f32; 4],
    emitter: ParticleEmitter,
    mesh_emitter: Option<MeshEmitter>,
    emitter_speed: Option<FloatTrack>,
    emitter_initial_radius: Option<FloatTrack>,
    emitter_life_span: Option<FloatTrack>,
    emitter_declination_var: Option<FloatTrack>,
    emitter_planar_angle_var: Option<FloatTrack>,
    birth_rate: FloatTrack,
    emitter_visibility: Option<BoolTrack>,
    emitter_active: Option<BoolTrack>,
    spawn: Option<SpawnModifier>,
    spawn_on_death: bool,
    rotation: Option<RotationModifier>,
    drag: Option<DragModifier>,
    bomb: Option<BombModifier>,
    gravity_modifier: Option<GravityModifier>,
    grow_fade: Option<GrowFadeModifier>,
    colliders: Vec<Collider>,
    accumulator: f32,
    rng: u32,
    trace_timer: f32,
    seed_size: f32,
    world: Mat4,
    mesh: Handle<Mesh>,
    sprite: Handle<Image>,
}

/// Spawns every particle system of `nif` at its node's authored world.
pub fn spawn_systems(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    nif: &Nif,
    worlds: &[Mat4],
    _parents: &[Option<usize>],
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
        if std::env::var_os("MENU_TRACE_PARTICLES").is_some() {
            println!(
                "particle system {index}: seeds={} rate0={:.1} life={:.2} speed={:.2} mesh={} mesh_particles={} mesh_templates={}",
                recipe.seeds.len(),
                recipe.birth_rate.eval(0.0),
                recipe.emitter.life,
                recipe.emitter.speed,
                recipe.mesh_emitter.is_some(),
                recipe.mesh_particles,
                recipe
                    .mesh_update
                    .as_ref()
                    .map(|update| update.templates.len())
                    .unwrap_or(0)
            );
        }
        // The particle system is a node in the animated graph, so its own
        // transform (and any transform controller on it) places the emitter.
        let node = index;
        let world = orient * worlds.get(node).copied().unwrap_or(Mat4::IDENTITY);
        let world_space = recipe.world_space;
        if let Some(cloud) = spawn_cloud(
            commands,
            meshes,
            materials,
            images,
            &sprite,
            &recipe,
            world,
            node,
            world_space,
        ) {
            clouds.push(cloud);
        }
    }

    clouds
}

#[allow(clippy::too_many_arguments)]
fn spawn_cloud(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    _images: &mut Assets<Image>,
    sprite: &Handle<Image>,
    recipe: &ParticleRecipe,
    world: Mat4,
    node: usize,
    world_space: bool,
) -> Option<Cloud> {
    if recipe.seeds.is_empty() && !recipe.birth_rate.keys.iter().any(|key| key.value > 0.0) {
        return None;
    }
    let mesh = meshes.add(Rectangle::new(1.0, 1.0));
    let mut particles = Vec::new();
    let seed_size = recipe
        .seeds
        .iter()
        .map(|seed| seed.size)
        .find(|size| *size > 0.01)
        .unwrap_or(1.0);

    for (seed_index, seed) in recipe.seeds.iter().take(MAX_PER_SYSTEM).enumerate() {
        let local = Vec3::new(seed.pos.x, seed.pos.y, seed.pos.z);
        let life = seed.life.max(0.1);
        let size = seed.size.max(seed_size).max(0.5);
        let mut state = ParticleState {
            position: local,
            velocity: Vec3::new(seed.vel.x, seed.vel.y, seed.vel.z),
            age: seed.age.clamp(0.0, life),
            life,
            size,
            radius: if seed.radius > 0.01 {
                seed.radius
            } else {
                recipe.emitter.initial_radius.max(0.5)
            },
            generation: seed.generation,
            ..Default::default()
        };
        if let Some(rotation) = &recipe.rotation {
            let mut rng = 0x9E37_79B9u32.wrapping_add(seed_index as u32);
            initialize_rotation(&mut state, rotation, || next_unit(&mut rng));
        }
        let material = materials.add(sprite_material(sprite, &recipe.base_color));
        let position = if world_space {
            Mat4::from_quat(rot_z_up()).transform_point3(local)
        } else {
            world.transform_point3(local)
        };
        let entity = commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(position)
                    .with_scale(Vec3::splat(size * state.radius * 4.0)),
                MenuRoot,
            ))
            .id();
        particles.push(Particle {
            state,
            entity,
            material,
        });
    }

    if std::env::var_os("MENU_TRACE_PARTICLES").is_some() {
        let first = recipe.seeds.first().map(|seed| {
            let local = Vec3::new(seed.pos.x, seed.pos.y, seed.pos.z);
            if world_space {
                local
            } else {
                world.transform_point3(local)
            }
        });
        println!(
            "cloud {node} world_space={world_space} world={:?} first={first:?}",
            world.w_axis.truncate()
        );
    }
    Some(Cloud {
        particles,
        node,
        world_space,
        gravity_axis: Vec3::new(recipe.gravity.x, recipe.gravity.y, recipe.gravity.z),
        gravity_strength: recipe.gravity_strength,
        gravity_strength_track: recipe.gravity_strength_track.clone(),
        gravity_active: recipe.gravity_active.clone(),
        fade_time: recipe.fade_time,
        color_track: recipe.color_track.clone(),
        base_color: recipe.base_color,
        emitter: recipe.emitter,
        mesh_emitter: recipe.mesh_emitter.clone(),
        emitter_speed: recipe.emitter_speed.clone(),
        emitter_initial_radius: recipe.emitter_initial_radius.clone(),
        emitter_life_span: recipe.emitter_life_span.clone(),
        emitter_declination_var: recipe.emitter_declination_var.clone(),
        emitter_planar_angle_var: recipe.emitter_planar_angle_var.clone(),
        birth_rate: recipe.birth_rate.clone(),
        emitter_visibility: recipe.emitter_visibility.clone(),
        emitter_active: recipe.emitter_active.clone(),
        spawn: recipe.spawn.clone(),
        spawn_on_death: recipe.spawn_on_death,
        rotation: recipe.rotation.clone(),
        drag: recipe.drag.clone(),
        bomb: recipe.bomb.clone(),
        gravity_modifier: recipe.gravity_modifier.clone(),
        grow_fade: recipe.grow_fade.clone(),
        colliders: recipe.colliders.clone(),
        accumulator: 0.0,
        rng: 0x9E37_79B9,
        trace_timer: 0.0,
        seed_size,
        world,
        mesh,
        sprite: sprite.clone(),
    })
}

/// Advances every cloud, emitting at the authored rate and respawning at the
/// end of a particle's life.
#[allow(clippy::too_many_arguments)]
pub fn animate_clouds(
    clouds: &mut [Cloud],
    worlds: Option<&[Mat4]>,
    camera: Option<Vec3>,
    time: f32,
    dt: f32,
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    transforms: &mut Query<&mut Transform>,
) {
    let orient = Mat4::from_quat(rot_z_up());
    // Capture-only override: hold the simulation and evaluate the colour
    // curve at one fixed age.
    let color_time_override = std::env::var("MENU_PARTICLE_COLOR_TIME")
        .ok()
        .and_then(|value| value.parse::<f32>().ok());
    for cloud in clouds {
        if let Some(worlds) = worlds {
            if let Some(world) = worlds.get(cloud.node) {
                cloud.world = orient * *world;
            }
        }

        let emitter = cloud.emitter_at(time);
        let birth_rate = cloud.birth_rate.eval(time).max(0.0);
        let visible = cloud
            .emitter_visibility
            .as_ref()
            .map_or(true, |track| track.sample(time));
        let active = visible
            && cloud
                .emitter_active
                .as_ref()
                .map_or(true, |track| track.sample(time));
        if birth_rate > 0.0 && active {
            cloud.accumulator += birth_rate * dt;
            while cloud.accumulator >= 1.0 && cloud.particles.len() < MAX_PER_SYSTEM {
                cloud.accumulator -= 1.0;
                let Some(new) = cloud.new_particle(&emitter) else {
                    break;
                };
                let material = materials.add(sprite_material(&cloud.sprite, &cloud.base_color));
                let entity = commands
                    .spawn((
                        Mesh3d(cloud.mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        Transform::from_translation(Vec3::ZERO),
                        MenuRoot,
                    ))
                    .id();
                cloud.particles.push(Particle {
                    state: new,
                    entity,
                    material,
                });
            }
        }

        let mut new_states = Vec::new();
        for index in 0..cloud.particles.len() {
            let previous_state = cloud.particles[index].state;
            let previous = previous_state.position;
            if previous_state.age + dt > previous_state.life {
                if cloud.spawn_on_death {
                    if let Some(spawn) = &cloud.spawn {
                        let mut rng = cloud.rng;
                        let room = MAX_PER_SYSTEM.saturating_sub(cloud.particles.len());
                        let children =
                            spawn_children(&previous_state, spawn, || next_unit(&mut rng));
                        cloud.rng = rng;
                        new_states.extend(children.into_iter().take(room));
                    }
                }
                if let Some(state) = cloud.new_particle(&emitter) {
                    cloud.particles[index].state = state;
                }
                continue;
            }

            let mut state = previous_state;
            state.age += dt;
            update_rotation(&mut state, dt);

            let gravity_strength = cloud
                .gravity_strength_track
                .as_ref()
                .map(|track| track.eval(time))
                .unwrap_or(cloud.gravity_strength);
            let gravity_active = cloud
                .gravity_active
                .as_ref()
                .map_or(true, |track| track.sample(time));
            let acceleration = if !gravity_active {
                Vec3::ZERO
            } else if let Some(gravity) = &cloud.gravity_modifier {
                let mut rng = cloud.rng;
                let value = gravity_acceleration(gravity, &state, || next_unit(&mut rng));
                cloud.rng = rng;
                value
            } else {
                cloud.gravity_axis * gravity_strength
            };
            if let Some(drag) = &cloud.drag {
                apply_drag(&mut state, drag, dt);
            }
            if let Some(bomb) = &cloud.bomb {
                apply_bomb(&mut state, bomb, dt);
            }
            state.velocity += acceleration * dt;
            state.position += state.velocity * dt;
            if let Some(hit) = resolve_collision(&mut state, previous, &cloud.colliders) {
                if hit.die_on_collide {
                    if let Some(new_state) = cloud.new_particle(&emitter) {
                        state = new_state;
                    }
                }
            }

            let grow = cloud
                .grow_fade
                .as_ref()
                .map(|modifier| grow_fade_scale(modifier, &state))
                .unwrap_or(1.0);
            let scale = (state.size.max(0.5) * state.radius * grow * 4.0).max(0.01);
            let position = if cloud.world_space {
                orient.transform_point3(state.position)
            } else {
                cloud.world.transform_point3(state.position)
            };
            let mut transform =
                Transform::from_translation(position).with_scale(Vec3::splat(scale));
            if let Some(camera) = camera {
                let direction = camera - position;
                if direction.length_squared() > 1e-6 {
                    let direction = direction.normalize();
                    let base = Quat::from_rotation_arc(Vec3::Z, direction);
                    transform.rotation =
                        Quat::from_axis_angle(direction, state.rotation_angle) * base;
                }
            } else if state.rotation_angle.abs() > 1.0e-5 {
                transform.rotation = Quat::from_axis_angle(
                    state.rotation_axis.normalize_or_zero(),
                    state.rotation_angle,
                );
            }
            if scale > 30.0 && std::env::var_os("MENU_TRACE_PARTICLES").is_some() {
                println!(
                    "big particle node={} index={} age={:.3} pos={:?} scale={:.3}",
                    cloud.node, index, state.age, position, scale
                );
            }
            if let Ok(mut current) = transforms.get_mut(cloud.particles[index].entity) {
                *current = transform;
            }
            let color_age = color_time_override.unwrap_or(state.age);
            let color = cloud
                .color_track
                .as_ref()
                .map(|track| track.eval(color_age))
                .unwrap_or(cloud.base_color);
            let alpha = fade(state.age, state.life, cloud.fade_time) * color[3];
            if let Some(mut material) = materials.get_mut(&cloud.particles[index].material) {
                material.base_color = Color::srgba(color[0], color[1], color[2], alpha);
            }
            cloud.particles[index].state = state;
        }

        for state in new_states {
            if cloud.particles.len() >= MAX_PER_SYSTEM {
                break;
            }
            let material = materials.add(sprite_material(&cloud.sprite, &cloud.base_color));
            let position = if cloud.world_space {
                orient.transform_point3(state.position)
            } else {
                cloud.world.transform_point3(state.position)
            };
            let scale = (state.size.max(0.5) * state.radius * 4.0).max(0.01);
            let entity = commands
                .spawn((
                    Mesh3d(cloud.mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(position).with_scale(Vec3::splat(scale)),
                    MenuRoot,
                ))
                .id();
            cloud.particles.push(Particle {
                state,
                entity,
                material,
            });
        }

        if cloud.color_track.is_some() && std::env::var_os("NIF_TRACE_ANIM").is_some() {
            cloud.trace_timer -= dt.max(1.0 / 60.0);
            if cloud.trace_timer <= 0.0 {
                cloud.trace_timer = 0.25;
                if let Some(particle) = cloud.particles.first() {
                    let color_age = color_time_override.unwrap_or(particle.state.age);
                    let color = cloud
                        .color_track
                        .as_ref()
                        .map(|track| track.eval(color_age))
                        .unwrap_or(cloud.base_color);
                    println!(
                        "particle color node={} age={:.3} color_age={:.3} rgba=({:.3},{:.3},{:.3},{:.3})",
                        cloud.node,
                        particle.state.age,
                        color_age,
                        color[0],
                        color[1],
                        color[2],
                        color[3]
                    );
                }
            }
        }
    }
}

impl Cloud {
    /// Applies the authored parameter curves at `time` to the static emitter.
    fn emitter_at(&self, time: f32) -> ParticleEmitter {
        let mut emitter = self.emitter;
        if let Some(track) = &self.emitter_speed {
            emitter.speed = track.eval(time);
        }
        if let Some(track) = &self.emitter_initial_radius {
            emitter.initial_radius = track.eval(time);
        }
        if let Some(track) = &self.emitter_life_span {
            emitter.life = track.eval(time);
        }
        if let Some(track) = &self.emitter_declination_var {
            emitter.declination_var = track.eval(time);
        }
        if let Some(track) = &self.emitter_planar_angle_var {
            emitter.planar_angle_var = track.eval(time);
        }
        emitter
    }

    fn new_particle(&mut self, emitter: &ParticleEmitter) -> Option<ParticleState> {
        let mesh_sample = {
            let mut rng = self.rng;
            let sample = self.mesh_emitter.as_ref().and_then(|mesh| {
                mesh.sample(|| {
                    rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (rng >> 8) as f32 / 16_777_216.0
                })
            });
            self.rng = rng;
            sample
        };
        let (local, vel) = if let Some(sample) = mesh_sample {
            let speed = (emitter.speed + (self.random() - 0.5) * emitter.speed_var).max(0.0);
            let velocity_type = self
                .mesh_emitter
                .as_ref()
                .map(|mesh| mesh.velocity_type)
                .unwrap_or(0);
            let vel = match velocity_type {
                1 => {
                    let random = Vec3::new(
                        self.random() * 2.0 - 1.0,
                        self.random() * 2.0 - 1.0,
                        self.random() * 2.0 - 1.0,
                    )
                    .normalize_or_zero();
                    random * speed
                }
                2 => sample.axis.normalize_or_zero() * speed,
                _ => sample.normal * speed,
            };
            (sample.position, vel)
        } else {
            (
                self.emitter_position(emitter),
                self.emitter_velocity(emitter),
            )
        };
        let life = (emitter.life + (self.random() * 2.0 - 1.0) * emitter.life_var).max(0.1);
        let radius =
            (emitter.initial_radius + (self.random() * 2.0 - 1.0) * emitter.radius_var).max(0.01);
        let mut state = ParticleState {
            position: local,
            velocity: vel,
            age: 0.0,
            life,
            size: self.seed_size,
            radius,
            ..Default::default()
        };
        if let Some(rotation) = &self.rotation {
            let mut rng = self.rng;
            initialize_rotation(&mut state, rotation, || next_unit(&mut rng));
            self.rng = rng;
        }
        Some(state)
    }

    fn emitter_position(&mut self, emitter: &ParticleEmitter) -> Vec3 {
        let width = emitter.box_width.abs();
        let height = emitter.box_height.abs();
        let depth = emitter.box_depth.abs();
        if width + height + depth > 1e-4 {
            Vec3::new(
                (self.random() - 0.5) * width,
                (self.random() - 0.5) * height,
                (self.random() - 0.5) * depth,
            )
        } else {
            let radius = emitter.initial_radius.max(0.5);
            let a = self.random() * std::f32::consts::TAU;
            let z = self.random() * 2.0 - 1.0;
            let r = (1.0 - z * z).sqrt();
            Vec3::new(r * a.cos(), r * a.sin(), z) * radius
        }
    }

    fn emitter_velocity(&mut self, emitter: &ParticleEmitter) -> Vec3 {
        let declination =
            emitter.declination + (self.random() * 2.0 - 1.0) * emitter.declination_var;
        let planar = emitter.planar_angle + (self.random() * 2.0 - 1.0) * emitter.planar_angle_var;
        let speed = (emitter.speed + (self.random() * 2.0 - 1.0) * emitter.speed_var).max(0.0);
        let cos_decl = declination.cos();
        Vec3::new(
            cos_decl * planar.cos(),
            cos_decl * planar.sin(),
            declination.sin(),
        ) * speed
    }

    fn random(&mut self) -> f32 {
        next_unit(&mut self.rng)
    }
}

fn next_unit(rng: &mut u32) -> f32 {
    *rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*rng >> 8) as f32 / 16_777_216.0
}

fn fade(age: f32, life: f32, fade_time: f32) -> f32 {
    let fade = fade_time.max(0.001);
    let in_alpha = (age / fade).clamp(0.0, 1.0);
    let out_alpha = ((life - age) / fade).clamp(0.0, 1.0);
    in_alpha.min(out_alpha)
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
    fn colour_track_is_sampled_by_age() {
        let track = ColorTrack {
            keys: vec![
                fiesta_nif::ColorKey {
                    time: 0.0,
                    value: fiesta_nif::Color4 {
                        r: 1.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    },
                    ..Default::default()
                },
                fiesta_nif::ColorKey {
                    time: 2.0,
                    value: fiesta_nif::Color4 {
                        r: 0.0,
                        g: 1.0,
                        b: 0.0,
                        a: 0.0,
                    },
                    ..Default::default()
                },
            ],
            interpolation: 1,
        };
        let mid = track.eval(1.0);
        assert!((mid[0] - 0.5).abs() < 1e-6, "{mid:?}");
        assert!((mid[1] - 0.5).abs() < 1e-6, "{mid:?}");
        assert!((mid[3] - 0.5).abs() < 1e-6, "{mid:?}");
        assert_eq!(track.eval(3.0), [0.0, 1.0, 0.0, 0.0]);
    }
}
