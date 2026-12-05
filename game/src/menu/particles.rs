//! NIF particle systems of the account scene.
//!
//! Recipes come from `fiesta_runtime::nif_particles` (emitter, birth rate,
//! gravity, fade, colour keys and the authored seed particles). This module
//! runs a small CPU simulation: emitters emit at their authored rate, box
//! emitters spawn inside their volume, local-space systems follow their node,
//! world-space systems stay in world space, and the soft sprite is oriented
//! toward the camera. It owns no scene-specific constants.

use std::path::{Path, PathBuf};

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use fiesta_nif::Nif;
use fiesta_runtime::map_animation::{ColorTrack, FloatTrack};
use fiesta_runtime::nif_particles::{
    BombModifier, BoolTrack, Collider, DragModifier, GravityModifier, GrowFadeModifier, LoopReset,
    MeshEmitter, MeshTemplate, ParticleEmitter, ParticleRecipe, ParticleState, RotationModifier,
    SpawnModifier, apply_bomb, apply_drag, gravity_acceleration, grow_fade_scale,
    initialize_rotation, mesh_particle_transform, mesh_templates, particle_recipe,
    resolve_collision, rotation_at, sample_emitter_position, spawn_children, update_rotation,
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
    mesh: Handle<Mesh>,
    /// Template material colour; white for sprite particles.
    tint: [f32; 4],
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
    additive: bool,
    emitter: ParticleEmitter,
    update_clock: Option<fiesta_runtime::nif_particles::PsysUpdate>,
    position_modifier: bool,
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
    initial_rot_angle: Option<FloatTrack>,
    initial_rot_speed: Option<FloatTrack>,
    rotation_active: Option<BoolTrack>,
    drag: Option<DragModifier>,
    drag_active: Option<BoolTrack>,
    bomb: Option<BombModifier>,
    bomb_active: Option<BoolTrack>,
    gravity_modifier: Option<GravityModifier>,
    grow_fade: Option<GrowFadeModifier>,
    colliders: Vec<Collider>,
    collider_active: Option<BoolTrack>,
    reset_on_loop: Option<LoopReset>,
    reset_position: Option<f32>,
    accumulator: f32,
    rng: u32,
    trace_timer: f32,
    seed_size: f32,
    parent: Option<usize>,
    system_local: Mat4,
    world: Mat4,
    mesh_particles: bool,
    sprite_mesh: Handle<Mesh>,
    sprite: Handle<Image>,
    template_meshes: Vec<Handle<Mesh>>,
    template_materials: Vec<Handle<StandardMaterial>>,
    template_tints: Vec<[f32; 4]>,
}

/// Spawns every particle system of `nif` at its node's authored world.
#[allow(clippy::too_many_arguments)]
pub fn spawn_systems(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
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
        // The particle system's parent node carries the authored/animated
        // emitter placement; its own AV transform is applied as well.
        let node = index;
        let parent = parents.get(index).copied().flatten();
        let system_local = fiesta_runtime::nif_particles::particle_system_local(nif, index);
        let world = orient
            * fiesta_runtime::nif_particles::particle_system_world(nif, index, worlds, parents);
        let world_space = recipe.world_space;
        if let Some(cloud) = spawn_cloud(
            commands,
            meshes,
            materials,
            images,
            nif,
            nif_path,
            roots,
            &sprite,
            &recipe,
            world,
            node,
            parent,
            system_local,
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
    images: &mut Assets<Image>,
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    sprite: &Handle<Image>,
    recipe: &ParticleRecipe,
    world: Mat4,
    node: usize,
    parent: Option<usize>,
    system_local: Mat4,
    world_space: bool,
) -> Option<Cloud> {
    if recipe.seeds.is_empty() && !recipe.birth_rate.keys.iter().any(|key| key.value > 0.0) {
        return None;
    }
    let sprite = recipe
        .texture
        .as_ref()
        .and_then(|texture| fiesta_runtime::texture::load_texture(nif, nif_path, roots, texture))
        .map(|image| images.add(image))
        .unwrap_or_else(|| sprite.clone());
    let sprite_mesh = meshes.add(Rectangle::new(1.0, 1.0));
    let mut template_meshes = Vec::new();
    let mut template_materials = Vec::new();
    let mut template_tints = Vec::new();
    if recipe.mesh_particles {
        for template in mesh_templates(nif, recipe) {
            let material = mesh_template_material(&template, nif, nif_path, roots, images);
            template_tints.push(template.diffuse);
            template_materials.push(materials.add(material));
            template_meshes.push(meshes.add(fiesta_runtime::mesh::make_mesh(
                template.positions,
                template.normals,
                template.uvs,
                template.indices,
            )));
        }
        if template_meshes.is_empty() {
            eprintln!(
                "menu particles: mesh system {node} has no resolvable template; using sprites"
            );
        }
    }
    let mesh_particles = recipe.mesh_particles && !template_meshes.is_empty();
    let mut particles = Vec::new();
    let seed_size = recipe
        .seeds
        .iter()
        .map(|seed| seed.size)
        .find(|size| *size > 0.01)
        .unwrap_or(1.0);

    for (seed_index, seed) in recipe.seeds.iter().take(MAX_PER_SYSTEM).enumerate() {
        let local = Vec3::new(seed.pos.x, seed.pos.y, seed.pos.z);
        let velocity = Vec3::new(seed.vel.x, seed.vel.y, seed.vel.z);
        let life = seed.life.max(0.1);
        let size = seed.size.max(seed_size).max(0.5);
        let mut state = ParticleState {
            position: if world_space {
                world.transform_point3(local)
            } else {
                local
            },
            velocity: if world_space {
                world.transform_vector3(velocity)
            } else {
                velocity
            },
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
            let rotation = rotation_at(
                rotation,
                recipe.initial_rot_angle.as_ref(),
                recipe.initial_rot_speed.as_ref(),
                0.0,
            );
            let mut rng = 0x9E37_79B9u32.wrapping_add(seed_index as u32);
            initialize_rotation(&mut state, &rotation, || next_unit(&mut rng));
        }
        if let Some(axis) = seed.rotation_axis {
            state.rotation_axis = axis;
        }
        if let Some(angle) = seed.rotation_angle {
            state.rotation_angle = angle;
        }
        if let Some(speed) = seed.rotation_speed {
            state.rotation_speed = speed;
        }
        if world_space {
            state.rotation_axis = world
                .transform_vector3(state.rotation_axis)
                .normalize_or_zero();
        }
        particles.push(particle_entity(
            commands,
            materials,
            &state,
            mesh_particles,
            &sprite_mesh,
            &sprite,
            &recipe.base_color,
            &template_meshes,
            &template_materials,
            &template_tints,
            world,
            world_space,
            recipe.additive,
            None,
        ));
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
            "cloud {node} world_space={world_space} mesh_particles={mesh_particles} templates={} world={:?} first={first:?}",
            template_meshes.len(),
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
        additive: recipe.additive,
        emitter: recipe.emitter,
        update_clock: recipe.update_clock,
        position_modifier: recipe.position_modifier,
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
        initial_rot_angle: recipe.initial_rot_angle.clone(),
        initial_rot_speed: recipe.initial_rot_speed.clone(),
        rotation_active: recipe.rotation_active.clone(),
        drag: recipe.drag.clone(),
        drag_active: recipe.drag_active.clone(),
        bomb: recipe.bomb.clone(),
        bomb_active: recipe.bomb_active.clone(),
        gravity_modifier: recipe.gravity_modifier.clone(),
        grow_fade: recipe.grow_fade.clone(),
        colliders: recipe.colliders.clone(),
        collider_active: recipe.collider_active.clone(),
        reset_on_loop: recipe.reset_on_loop,
        reset_position: None,
        accumulator: 0.0,
        rng: 0x9E37_79B9,
        trace_timer: 0.0,
        seed_size,
        parent,
        system_local,
        world,
        mesh_particles,
        sprite_mesh,
        sprite: sprite.clone(),
        template_meshes,
        template_materials,
        template_tints,
    })
}

fn mesh_blend_mode(state: &fiesta_runtime::render_state::RenderState) -> AlphaMode {
    if state.alpha_blend.is_some() || state.alpha_blend_gap {
        AlphaMode::Blend
    } else {
        AlphaMode::Opaque
    }
}

fn mesh_alpha_mode(state: &fiesta_runtime::render_state::RenderState) -> AlphaMode {
    let Some(test) = state.alpha_test else {
        return mesh_blend_mode(state);
    };
    // Gamebryo TestFunction: 0 always, 1 less, 2 equal, 3 less-equal,
    // 4 greater, 5 not-equal, 6 greater-equal, 7 never. Bevy's Mask is
    // greater-equal. The compare is exact for function 6 and for function 4
    // after one 8-bit step; functions that cannot be expressed are surfaced
    // instead of being silently folded into a boolean.
    match test.function {
        0 => mesh_blend_mode(state),
        4 => AlphaMode::Mask((test.reference + 1.0 / 255.0).min(1.0)),
        6 => AlphaMode::Mask(test.reference),
        7 => AlphaMode::Mask(2.0),
        other => {
            warn!(
                "particle mesh alpha test function {other} has no StandardMaterial mapping; using blend"
            );
            mesh_blend_mode(state)
        }
    }
}

fn mesh_cull_mode(
    state: &fiesta_runtime::render_state::RenderState,
) -> Option<bevy::render::render_resource::Face> {
    let stencil = state.stencil?;
    if !stencil.enabled {
        return None;
    }
    match stencil.draw_mode {
        1 => Some(bevy::render::render_resource::Face::Back),
        2 => Some(bevy::render::render_resource::Face::Front),
        _ => None,
    }
}

fn mesh_template_material(
    template: &MeshTemplate,
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    images: &mut Assets<Image>,
) -> StandardMaterial {
    let mut material = StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: mesh_alpha_mode(&template.render_state),
        unlit: true,
        cull_mode: mesh_cull_mode(&template.render_state),
        ..default()
    };
    if let Some(texture) = &template.texture {
        if let Some(image) = fiesta_runtime::texture::load_texture(nif, nif_path, roots, texture) {
            material.base_color_texture = Some(images.add(image));
        }
    }
    material
}

fn instance_material(
    base: &Handle<StandardMaterial>,
    materials: &mut Assets<StandardMaterial>,
) -> Handle<StandardMaterial> {
    match materials.get(base).cloned() {
        Some(material) => materials.add(material),
        None => materials.add(StandardMaterial::default()),
    }
}

fn mesh_template_index(state: &ParticleState, count: usize) -> usize {
    if count == 0 {
        0
    } else {
        (state.generation as usize).min(count - 1)
    }
}

fn mesh_transform(
    mesh_count: usize,
    world: Mat4,
    world_space: bool,
    state: &ParticleState,
    scale_mul: f32,
) -> Transform {
    let Some(local) = mesh_particle_transform(
        mesh_count,
        state.generation,
        state.position,
        state.rotation_angle,
        state.rotation_axis,
        state.size,
        state.radius,
        state.age,
    ) else {
        return Transform::default();
    };
    let local = Mat4::from_scale_rotation_translation(
        Vec3::splat((local.scale * scale_mul).max(0.01)),
        local.rotation,
        local.translation,
    );
    // As in `sprite_transform`, world-space particle positions already carry
    // the render-space emitter world.
    let matrix = if world_space { local } else { world * local };
    fiesta_runtime::transform_from_matrix(matrix)
}

fn sprite_transform(
    world: Mat4,
    world_space: bool,
    state: &ParticleState,
    scale_mul: f32,
    camera: Option<Vec3>,
) -> Transform {
    // World-space particles are already stored in render space: `new_particle`
    // applied the full (oriented) emitter world at birth. Applying the NIF
    // orientation again would mirror them through Y/Z.
    let position = if world_space {
        state.position
    } else {
        world.transform_point3(state.position)
    };
    // `NiPSysEmitter.initial_radius` is the authored particle size; the
    // per-particle `NiParticlesData.sizes` entry is its multiplier. The node
    // world scale applies as well. No extra display multiplier.
    let world_scale = world.to_scale_rotation_translation().0.x.abs().max(0.001);
    let scale = (state.size.max(0.01) * state.radius * world_scale * scale_mul).max(0.01);
    let mut transform = Transform::from_translation(position).with_scale(Vec3::splat(scale));
    if let Some(camera) = camera {
        let direction = camera - position;
        if direction.length_squared() > 1e-6 {
            let direction = direction.normalize();
            let base = Quat::from_rotation_arc(Vec3::Z, direction);
            transform.rotation = Quat::from_axis_angle(direction, state.rotation_angle) * base;
        }
    } else if state.rotation_angle.abs() > 1.0e-5 {
        transform.rotation = Quat::from_axis_angle(
            state.rotation_axis.normalize_or_zero(),
            state.rotation_angle,
        );
    }
    transform
}

#[allow(clippy::too_many_arguments)]
fn particle_entity(
    commands: &mut Commands,
    materials: &mut Assets<StandardMaterial>,
    state: &ParticleState,
    mesh_particles: bool,
    sprite_mesh: &Handle<Mesh>,
    sprite: &Handle<Image>,
    base_color: &[f32; 4],
    template_meshes: &[Handle<Mesh>],
    template_materials: &[Handle<StandardMaterial>],
    template_tints: &[[f32; 4]],
    world: Mat4,
    world_space: bool,
    additive: bool,
    camera: Option<Vec3>,
) -> Particle {
    let (mesh, material, tint, transform) = if mesh_particles {
        let template = mesh_template_index(state, template_meshes.len());
        let mesh = template_meshes[template].clone();
        let material = instance_material(&template_materials[template], materials);
        let tint = template_tints.get(template).copied().unwrap_or([1.0; 4]);
        let transform = mesh_transform(template_meshes.len(), world, world_space, state, 1.0);
        (mesh, material, tint, transform)
    } else {
        let mesh = sprite_mesh.clone();
        let material = materials.add(sprite_material(sprite, base_color, additive));
        let transform = sprite_transform(world, world_space, state, 1.0, camera);
        (mesh, material, [1.0; 4], transform)
    };
    let entity = commands
        .spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            transform,
            MenuRoot,
        ))
        .id();
    Particle {
        state: *state,
        entity,
        material,
        mesh,
        tint,
    }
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
            let parent_world = cloud
                .parent
                .and_then(|parent| worlds.get(parent))
                .copied()
                .unwrap_or(Mat4::IDENTITY);
            cloud.world = orient * parent_world * cloud.system_local;
        }

        if let Some(reset) = cloud.reset_on_loop {
            let current = reset.position(time);
            if LoopReset::wrapped(cloud.reset_position, current) {
                for particle in &mut cloud.particles {
                    particle.state.age = 0.0;
                }
                cloud.accumulator = 0.0;
            }
            cloud.reset_position = Some(current);
        }

        // `NiPSysUpdateCtlr` samples the authored update clock before the
        // emitter and modifier phase.
        let time = cloud
            .update_clock
            .map(|clock| clock.sample(time))
            .unwrap_or(time);
        let emitter = cloud.emitter_at(time);
        // `time` is the end of the interval; emission samples the midpoint so
        // one-frame authored windows align with the fixed step.
        let interval_start = time - dt;
        let emission_time = time - dt * 0.5;
        let birth_rate = cloud.birth_rate.eval(emission_time).max(0.0);
        let visibility = cloud
            .emitter_visibility
            .as_ref()
            .map_or(1.0, |track| track.active_fraction(interval_start, time));
        let modifier_active = cloud
            .emitter_active
            .as_ref()
            .map_or(1.0, |track| track.active_fraction(interval_start, time));
        let active_fraction = visibility.min(modifier_active);

        if birth_rate > 0.0 && active_fraction > 0.0 {
            cloud.accumulator += birth_rate * active_fraction * dt;
            while cloud.accumulator >= 1.0 - fiesta_runtime::particle_sim::BIRTH_EPSILON
                && cloud.particles.len() < MAX_PER_SYSTEM
            {
                cloud.accumulator = (cloud.accumulator - 1.0).max(0.0);
                let Some(new) = cloud.new_particle(&emitter, time) else {
                    break;
                };
                let particle = particle_entity(
                    commands,
                    materials,
                    &new,
                    cloud.mesh_particles,
                    &cloud.sprite_mesh,
                    &cloud.sprite,
                    &cloud.base_color,
                    &cloud.template_meshes,
                    &cloud.template_materials,
                    &cloud.template_tints,
                    cloud.world,
                    cloud.world_space,
                    cloud.additive,
                    None,
                );
                cloud.particles.push(particle);
            }
        }

        let mut new_states = Vec::new();
        for index in (0..cloud.particles.len()).rev() {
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
                if birth_rate > 0.0 && active_fraction > 0.0 {
                    if let Some(state) = cloud.new_particle(&emitter, time) {
                        cloud.particles[index].state = state;
                        continue;
                    }
                }
                // Outside the authored emitter window the particle finishes
                // its life and is removed; it must not respawn silently.
                commands
                    .entity(cloud.particles[index].entity)
                    .despawn();
                cloud.particles.remove(index);
                continue;
            }

            let mut state = previous_state;
            state.age += dt;
            let rotation_active = cloud
                .rotation_active
                .as_ref()
                .map_or(true, |track| track.sample(time));
            if rotation_active {
                update_rotation(&mut state, dt);
            }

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
            let drag_active = cloud
                .drag_active
                .as_ref()
                .map_or(true, |track| track.sample(time));
            if drag_active {
                if let Some(drag) = &cloud.drag {
                    apply_drag(&mut state, drag, dt);
                }
            }
            let bomb_active = cloud
                .bomb_active
                .as_ref()
                .map_or(true, |track| track.sample(time));
            if bomb_active {
                if let Some(bomb) = &cloud.bomb {
                    apply_bomb(&mut state, bomb, dt);
                }
            }
            state.velocity += acceleration * dt;
            // `NiPSysPositionModifier` gates the authored integration step.
            if cloud.position_modifier {
                state.position += state.velocity * dt;
            }
            let collider_active = cloud
                .collider_active
                .as_ref()
                .map_or(true, |track| track.sample(time));
            let colliders: &[Collider] = if collider_active {
                &cloud.colliders
            } else {
                &[]
            };
            if let Some(hit) = resolve_collision(&mut state, previous, colliders) {
                if hit.spawn_on_collide {
                    if let Some(spawn) = &cloud.spawn {
                        let mut rng = cloud.rng;
                        let room = MAX_PER_SYSTEM.saturating_sub(cloud.particles.len());
                        let children = spawn_children(&state, spawn, || next_unit(&mut rng));
                        cloud.rng = rng;
                        new_states.extend(children.into_iter().take(room));
                    }
                }
                if hit.die_on_collide {
                    if birth_rate > 0.0 && active_fraction > 0.0 {
                        if let Some(new_state) = cloud.new_particle(&emitter, time) {
                            state = new_state;
                        }
                    } else {
                        commands.entity(cloud.particles[index].entity).despawn();
                        cloud.particles.remove(index);
                        continue;
                    }
                }
            }

            let grow = cloud
                .grow_fade
                .as_ref()
                .map(|modifier| grow_fade_scale(modifier, &state))
                .unwrap_or(1.0);
            let transform = if cloud.mesh_particles {
                let template = mesh_template_index(&state, cloud.template_meshes.len());
                let mesh = cloud.template_meshes[template].clone();
                if cloud.particles[index].mesh != mesh {
                    let material =
                        instance_material(&cloud.template_materials[template], materials);
                    commands
                        .entity(cloud.particles[index].entity)
                        .insert(Mesh3d(mesh.clone()));
                    commands
                        .entity(cloud.particles[index].entity)
                        .insert(MeshMaterial3d(material.clone()));
                    cloud.particles[index].mesh = mesh;
                    cloud.particles[index].material = material;
                    cloud.particles[index].tint = cloud
                        .template_tints
                        .get(template)
                        .copied()
                        .unwrap_or([1.0; 4]);
                }
                mesh_transform(
                    cloud.template_meshes.len(),
                    cloud.world,
                    cloud.world_space,
                    &state,
                    grow,
                )
            } else {
                sprite_transform(cloud.world, cloud.world_space, &state, grow, camera)
            };
            if transform.scale.max_element() > 30.0
                && std::env::var_os("MENU_TRACE_PARTICLES").is_some()
            {
                println!(
                    "big particle node={} index={} age={:.3} pos={:?} scale={:.3}",
                    cloud.node,
                    index,
                    state.age,
                    transform.translation,
                    transform.scale.max_element()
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
            let tint = cloud.particles[index].tint;
            if let Some(mut material) = materials.get_mut(&cloud.particles[index].material) {
                material.base_color = Color::srgba(
                    color[0] * tint[0],
                    color[1] * tint[1],
                    color[2] * tint[2],
                    alpha * tint[3],
                );
            }
            cloud.particles[index].state = state;
        }

        for state in new_states {
            if cloud.particles.len() >= MAX_PER_SYSTEM {
                break;
            }
            let particle = particle_entity(
                commands,
                materials,
                &state,
                cloud.mesh_particles,
                &cloud.sprite_mesh,
                &cloud.sprite,
                &cloud.base_color,
                &cloud.template_meshes,
                &cloud.template_materials,
                &cloud.template_tints,
                cloud.world,
                cloud.world_space,
                cloud.additive,
                camera,
            );
            cloud.particles.push(particle);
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

    fn new_particle(&mut self, emitter: &ParticleEmitter, time: f32) -> Option<ParticleState> {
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
            let rotation = rotation_at(
                rotation,
                self.initial_rot_angle.as_ref(),
                self.initial_rot_speed.as_ref(),
                time,
            );
            let mut rng = self.rng;
            initialize_rotation(&mut state, &rotation, || next_unit(&mut rng));
            self.rng = rng;
        }
        if self.world_space {
            state.position = self.world.transform_point3(state.position);
            state.velocity = self.world.transform_vector3(state.velocity);
            state.rotation_axis = self
                .world
                .transform_vector3(state.rotation_axis)
                .normalize_or_zero();
        }
        Some(state)
    }

    fn emitter_position(&mut self, emitter: &ParticleEmitter) -> Vec3 {
        sample_emitter_position(emitter.shape, emitter.initial_radius, || self.random())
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

fn sprite_material(sprite: &Handle<Image>, base: &[f32; 4], additive: bool) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(base[0], base[1], base[2], base[3]),
        base_color_texture: Some(sprite.clone()),
        alpha_mode: if additive {
            AlphaMode::Add
        } else {
            AlphaMode::Blend
        },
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

    #[test]
    fn leaf_alpha_test_and_cull_state_feed_the_mesh_material() {
        let alpha = fiesta_nif::Alpha {
            flags: 0x1AEC,
            threshold: 150,
            ..Default::default()
        };
        let state = fiesta_runtime::render_state::RenderState::from_blocks(
            None,
            Some(&fiesta_nif::Stencil {
                enabled: 0,
                draw_mode: 3,
                ..Default::default()
            }),
            None,
            None,
            None,
            None,
            Some(&alpha),
        );
        assert_eq!(
            mesh_alpha_mode(&state),
            AlphaMode::Mask(150.0 / 255.0)
        );
        assert_eq!(mesh_cull_mode(&state), None);

        let culled = fiesta_runtime::render_state::RenderState::from_blocks(
            None,
            Some(&fiesta_nif::Stencil {
                enabled: 1,
                draw_mode: 1,
                ..Default::default()
            }),
            None,
            None,
            None,
            None,
            None,
        );
        assert_eq!(
            mesh_cull_mode(&culled),
            Some(bevy::render::render_resource::Face::Back)
        );

        let greater = fiesta_nif::Alpha {
            // test enabled, function 4 (greater), threshold 10
            flags: 0x0200 | (4 << 10),
            threshold: 10,
            ..Default::default()
        };
        let greater = fiesta_runtime::render_state::RenderState::from_blocks(
            None,
            None,
            None,
            None,
            None,
            None,
            Some(&greater),
        );
        assert_eq!(
            mesh_alpha_mode(&greater),
            AlphaMode::Mask(11.0 / 255.0),
            "greater-than is one 8-bit step above the reference"
        );
    }

    #[test]
    fn sprite_material_keeps_blend_and_additive_modes() {
        let sprite = Handle::default();
        let blend = sprite_material(&sprite, &[1.0; 4], false);
        assert_eq!(blend.alpha_mode, AlphaMode::Blend);
        assert_eq!(blend.cull_mode, None);
        let add = sprite_material(&sprite, &[1.0; 4], true);
        assert_eq!(add.alpha_mode, AlphaMode::Add);
        assert_eq!(add.cull_mode, None);
    }

    #[test]
    fn sprite_size_uses_the_authored_radius_and_node_scale() {
        let state = ParticleState {
            size: 1.0,
            radius: 4.0,
            ..Default::default()
        };
        let world = Mat4::from_scale(Vec3::splat(0.5));
        let transform = sprite_transform(world, false, &state, 1.0, None);
        assert!((transform.scale.max_element() - 2.0).abs() < 1e-5);
    }

    #[test]
    fn world_space_sprites_do_not_reapply_the_emitter_world() {
        let state = ParticleState {
            position: Vec3::new(10.0, 20.0, 30.0),
            ..Default::default()
        };
        let world = Mat4::from_translation(Vec3::new(100.0, 200.0, 300.0));
        let transform = sprite_transform(world, true, &state, 1.0, None);
        assert_eq!(transform.translation, Vec3::new(10.0, 20.0, 30.0));
    }
}
