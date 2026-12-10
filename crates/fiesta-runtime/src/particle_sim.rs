//! Deterministic particle stepping for the trace probe and the live menu.
//!
//! This module owns every particle state transition. Rendering stays in
//! `game`: [`ParticleHost`] receives index-based birth/death/update events
//! and mirrors them into entities, while the formulas, RNG, accumulator and
//! collision state live here. The headless probe and the live path therefore
//! execute the same code.

use bevy::camera::primitives::{Frustum, Sphere};
use bevy::prelude::{Mat4, Vec3};

use crate::map_animation::cycle_controller_time;
use crate::nif_particles::{
    apply_bomb, apply_drag, gravity_acceleration, grow_fade_scale, initialize_rotation,
    resolve_collision, rotation_at, sample_emitter_position, spawn_children, update_rotation,
    Collider, LoopReset, ParticleEmitter, ParticleRecipe, ParticleState,
};

/// Default probe seed. The Gamebryo client does not expose its process RNG
/// seed, so this is a marked harness seed, not authored data.
pub const PARTICLE_TRACE_SEED: u32 = 0x9E37_79B9;
/// Matches the render-side pool cap used by the account scene.
pub const MAX_TRACE_PARTICLES: usize = 96;
/// Float tolerance for the fractional birth accumulator.
pub const BIRTH_EPSILON: f32 = 1.0e-4;

/// Fixed-step accumulator for the live particle systems. The render delta is
/// only accumulated; the simulation never receives it. `alpha` is the
/// remainder inside the current step and is for render interpolation only.
#[derive(Clone, Copy, Debug)]
pub struct FixedStepClock {
    step: f32,
    accumulator: f32,
    time: f32,
    max_steps: usize,
}

impl FixedStepClock {
    pub const DEFAULT_MAX_STEPS: usize = 8;

    pub fn new(step: f32) -> Self {
        Self {
            step: step.max(1.0e-5),
            accumulator: 0.0,
            time: 0.0,
            max_steps: Self::DEFAULT_MAX_STEPS,
        }
    }

    /// Changes the hitch cap. When a frame is longer than `max_steps`, the
    /// excess is dropped instead of creating a catch-up spiral.
    pub fn with_max_steps(mut self, max_steps: usize) -> Self {
        self.max_steps = max_steps.max(1);
        self
    }

    pub fn step(&self) -> f32 {
        self.step
    }

    /// Simulated time: the number of completed steps times `step`.
    pub fn time(&self) -> f32 {
        self.time
    }

    /// Fraction of the current step that has not been simulated yet. Render
    /// code may interpolate between the previous and current state with it.
    pub fn alpha(&self) -> f32 {
        (self.accumulator / self.step).clamp(0.0, 1.0)
    }

    /// Adds one render delta and returns how many fixed steps are due.
    pub fn advance(&mut self, elapsed: f32) -> usize {
        if elapsed <= 0.0 {
            return 0;
        }
        self.accumulator += elapsed;
        let due = ((self.accumulator + BIRTH_EPSILON) / self.step).floor().max(0.0) as usize;
        if due > self.max_steps {
            // A long hitch: drop the backlog, keep at most one step.
            self.accumulator = self.accumulator.min(self.step);
            self.max_steps
        } else {
            self.accumulator = (self.accumulator - due as f32 * self.step).max(0.0);
            due
        }
    }

    /// Advances the simulation clock by exactly one step.
    pub fn next_time(&mut self) -> f32 {
        self.time += self.step;
        self.time
    }

    pub fn reset(&mut self) {
        self.accumulator = 0.0;
        self.time = 0.0;
    }
}

/// One particle line of a deterministic trace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleTrace {
    pub index: usize,
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    pub color: [f32; 4],
    pub rotation_axis: Vec3,
    pub rotation_angle: f32,
}

/// Render-side hooks for the live particle path.
///
/// The simulation owns every state transition. A host mirrors the index-based
/// birth/death/update events into render objects. Implementations must keep
/// their own list aligned with [`ParticleSim::particles`]: `died` is followed
/// by an immediate shift, `born`/`spawned` append at the end.
pub trait ParticleHost {
    /// Called before a newly emitted particle is appended. The host may adjust
    /// the state (for example, a mesh template's support offset).
    fn born(&mut self, _recipe: &ParticleRecipe, _state: &mut ParticleState, _time: f32) {}

    /// Called after the sim removed the particle at `index`.
    fn died(&mut self, _index: usize) {}

    /// Called after the state transition and before the sim stores it. The
    /// host may adjust the state and mirrors it into the render object.
    fn updated(
        &mut self,
        _recipe: &ParticleRecipe,
        _index: usize,
        _previous: &ParticleState,
        _state: &mut ParticleState,
        _contact_normal: Option<Vec3>,
    ) {
    }

    /// Called for a spawned child before it is appended.
    fn spawned(&mut self, _recipe: &ParticleRecipe, _state: &mut ParticleState) {}
}

/// Host used by the deterministic traces and any headless call.
pub struct NoopParticleHost;

impl ParticleHost for NoopParticleHost {}

/// A fixed-seed, fixed-step particle simulation over one authored recipe.
pub struct ParticleSim {
    pub recipe: ParticleRecipe,
    pub particles: Vec<ParticleState>,
    pub rng: u32,
    pub world: Mat4,
    pub world_space: bool,
    pub accumulator: f32,
    pub reset_position: Option<f32>,
    /// Last sampled world/object-space bounds, when the authored bound-update
    /// modifier is present.
    pub bounds: Option<(Vec3, Vec3)>,
    /// One increment per resolved collider contact.
    pub contact_count: u32,
    /// Number of particles created by the emitter (including death respawns).
    pub emitted: u32,
    bound_tick: u32,
    /// Per-particle `NiParticlesData.radii` default, the client's size
    /// multiplier for newly born particles.
    size_scale: f32,
    /// Live-particle cap. The probe uses [`MAX_TRACE_PARTICLES`]; the menu
    /// passes the authored pool size.
    pub max_particles: usize,
}

impl ParticleSim {
    pub fn new(recipe: ParticleRecipe, world: Mat4, seed: u32) -> Self {
        Self::with_limit(recipe, world, seed, MAX_TRACE_PARTICLES)
    }

    /// Builds a sim with an explicit live-particle cap. The menu passes the
    /// authored `NiParticlesData` pool size instead of the probe cap.
    pub fn with_limit(
        recipe: ParticleRecipe,
        world: Mat4,
        seed: u32,
        max_particles: usize,
    ) -> Self {
        let max_particles = max_particles.max(1);
        let world_space = recipe.world_space;
        let size_scale = recipe
            .seeds
            .iter()
            .map(|seed| seed.radius)
            .find(|radius| *radius > 0.01)
            .or(recipe.radius_default)
            .unwrap_or(1.0);
        let mut sim = Self {
            recipe,
            particles: Vec::new(),
            rng: seed,
            world,
            world_space,
            accumulator: 0.0,
            reset_position: None,
            bounds: None,
            contact_count: 0,
            emitted: 0,
            bound_tick: 0,
            size_scale,
            max_particles,
        };
        let seeds = sim.recipe.seeds.clone();
        for (seed_index, seed) in seeds.iter().take(sim.max_particles).enumerate() {
            let local = Vec3::new(seed.pos.x, seed.pos.y, seed.pos.z);
            let velocity = Vec3::new(seed.vel.x, seed.vel.y, seed.vel.z);
            let life = seed.life.max(0.1);
            // `NiParticlesData.sizes` is the actual particle size (the emitter
            // writes `initial_radius` into it); `radii` is the per-particle
            // multiplier. Keep the pair in the state as (radius, size).
            let size = if seed.size > 0.01 {
                seed.size
            } else {
                sim.recipe.size_default.unwrap_or(0.5)
            };
            let scale = if seed.radius > 0.01 {
                seed.radius
            } else {
                sim.size_scale
            };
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
                size: scale,
                radius: size,
                generation: seed.generation,
                ..Default::default()
            };
            if let Some(rotation) = &sim.recipe.rotation {
                let rotation = rotation_at(
                    rotation,
                    sim.recipe.initial_rot_angle.as_ref(),
                    sim.recipe.initial_rot_speed.as_ref(),
                    0.0,
                );
                let mut rng = sim.rng.wrapping_add(seed_index as u32);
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
            sim.particles.push(state);
        }
        sim
    }

    /// Updates the animated emitter world used for new world-space births.
    pub fn set_world(&mut self, world: Mat4) {
        self.world = world;
    }

    /// Advances one fixed timestep. `time` is the particle clock, not the
    /// scene clock.
    pub fn step(&mut self, dt: f32, time: f32) {
        self.step_with(dt, time, &mut NoopParticleHost);
    }

    /// Advances one fixed timestep and forwards every render-visible state
    /// change to `host`. The state transition lives here; the host only
    /// mirrors it.
    pub fn step_with(&mut self, dt: f32, time: f32, host: &mut impl ParticleHost) {
        if dt <= 0.0 {
            return;
        }
        // `NiPSysUpdateCtlr` is the authored update clock. It is sampled before
        // the emitter/modifier phase so every track sees the same local time.
        let time = self
            .recipe
            .update_clock
            .map(|clock| clock.sample(time))
            .unwrap_or(time);
        if let Some(reset) = self.recipe.reset_on_loop {
            let current = reset.position(time);
            if LoopReset::wrapped(self.reset_position, current) {
                for particle in &mut self.particles {
                    particle.age = 0.0;
                }
                self.accumulator = 0.0;
            }
            self.reset_position = Some(current);
        }

        let emitter = self.emitter_at(time);
        // `time` is the end of the interval. Emission samples the midpoint so
        // an authored one-frame window at 30 Hz still counts when the harness
        // steps at 60 Hz and the key lands on a frame boundary.
        let interval_start = time - dt;
        let emission_time = time - dt * 0.5;
        let birth_rate = self.recipe.birth_rate.eval(emission_time).max(0.0);
        let visibility = self
            .recipe
            .emitter_visibility
            .as_ref()
            .map_or(1.0, |track| track.active_fraction(interval_start, time));
        let modifier_active = self
            .recipe
            .emitter_active
            .as_ref()
            .map_or(1.0, |track| track.active_fraction(interval_start, time));
        let active_fraction = visibility.min(modifier_active);
        if birth_rate > 0.0 && active_fraction > 0.0 {
            self.accumulator += birth_rate * active_fraction * dt;
            // Two-frame authored windows (30/s over 1/30 s) land one float ULP
            // below 1.0. Treat that as one birth; the epsilon is a numeric
            // tolerance, not an authored rate change.
            while self.accumulator >= 1.0 - BIRTH_EPSILON
                && self.particles.len() < self.max_particles
            {
                self.accumulator = (self.accumulator - 1.0).max(0.0);
                let Some(mut new) = self.new_particle(&emitter, time) else {
                    break;
                };
                host.born(&self.recipe, &mut new, time);
                self.particles.push(new);
            }
        }

        let mut new_states = Vec::new();
        for index in (0..self.particles.len()).rev() {
            let previous_state = self.particles[index];
            let previous = previous_state.position;
            if previous_state.age + dt > previous_state.life {
                if self.recipe.spawn_on_death {
                    if let Some(spawn) = &self.recipe.spawn {
                        let mut rng = self.rng;
                        let room = self.max_particles.saturating_sub(self.particles.len());
                        let children = spawn_children(&previous_state, spawn, || next_unit(&mut rng));
                        self.rng = rng;
                        new_states.extend(children.into_iter().take(room));
                    }
                }
                // A dead particle leaves the pool. The birth-rate accumulator
                // above is the only emitter; refilling the slot here doubled
                // every death into an extra birth and pinned every system at
                // its pool cap. (Same fix the live menu stepper already has.)
                self.particles.remove(index);
                host.died(index);
                continue;
            }

            let mut state = previous_state;
            state.age += dt;
            let rotation_active = self
                .recipe
                .rotation_active
                .as_ref()
                .map_or(true, |track| track.sample(time));
            if rotation_active {
                update_rotation(&mut state, dt);
            }

            let gravity_strength = self
                .recipe
                .gravity_strength_track
                .as_ref()
                .map(|track| track.eval(time))
                .unwrap_or(self.recipe.gravity_strength);
            let gravity_active = self
                .recipe
                .gravity_active
                .as_ref()
                .map_or(true, |track| track.sample(time));
            let acceleration = if !gravity_active {
                Vec3::ZERO
            } else if let Some(gravity) = &self.recipe.gravity_modifier {
                let mut gravity = gravity.clone();
                if self.recipe.gravity_strength_track.is_some() {
                    gravity.strength = gravity_strength;
                }
                let mut rng = self.rng;
                let value = gravity_acceleration(&gravity, &state, || next_unit(&mut rng));
                self.rng = rng;
                value
            } else {
                self.recipe.gravity * gravity_strength
            };
            let drag_active = self
                .recipe
                .drag_active
                .as_ref()
                .map_or(true, |track| track.sample(time));
            if drag_active {
                if let Some(drag) = &self.recipe.drag {
                    apply_drag(&mut state, drag, dt);
                }
            }
            let bomb_active = self
                .recipe
                .bomb_active
                .as_ref()
                .map_or(true, |track| track.sample(time));
            if bomb_active {
                if let Some(bomb) = &self.recipe.bomb {
                    apply_bomb(&mut state, bomb, dt);
                }
            }
            state.velocity += acceleration * dt;
            // `NiPSysPositionModifier` is the authored integration marker.
            if self.recipe.position_modifier {
                state.position += state.velocity * dt;
            }
            let collider_active = self
                .recipe
                .collider_active
                .as_ref()
                .map_or(true, |track| track.sample(time));
            let colliders: &[Collider] = if collider_active {
                &self.recipe.colliders
            } else {
                &[]
            };
            let mut contact_normal = None;
            if let Some(hit) = resolve_collision(&mut state, previous, colliders) {
                self.contact_count = self.contact_count.saturating_add(1);
                contact_normal = Some(hit.normal);
                if hit.spawn_on_collide {
                    if let Some(spawn) = &self.recipe.spawn {
                        let mut rng = self.rng;
                        let room = self.max_particles.saturating_sub(self.particles.len());
                        let children = spawn_children(&state, spawn, || next_unit(&mut rng));
                        self.rng = rng;
                        new_states.extend(children.into_iter().take(room));
                    }
                }
                if hit.die_on_collide {
                    // Collision death leaves the pool, same as an age death.
                    // The birth accumulator is the only emitter; an immediate
                    // respawn here would double the authored rate.
                    self.particles.remove(index);
                    host.died(index);
                    continue;
                }
            }
            host.updated(
                &self.recipe,
                index,
                &previous_state,
                &mut state,
                contact_normal,
            );
            self.particles[index] = state;
        }
        for mut state in new_states {
            if self.particles.len() >= self.max_particles {
                break;
            }
            host.spawned(&self.recipe, &mut state);
            self.particles.push(state);
        }

        // `NiPSysBoundUpdateModifier` refreshes the pool bounds every
        // `update_skip` steps. The bounds are part of the simulation state;
        // render culling must not use a stale value.
        if let Some(bound) = self.recipe.bound_update {
            self.bound_tick = self.bound_tick.wrapping_add(1);
            let skip = u32::from(bound.update_skip.max(1));
            if self.bound_tick % skip == 0 || self.bounds.is_none() {
                self.bounds = particle_bounds(&self.particles);
            }
        }
    }

    /// Per-particle state after the last step. Colour is the authored curve
    /// sampled at age, or the base/initial colour when no curve exists.
    pub fn trace(&self) -> Vec<ParticleTrace> {
        self.particles
            .iter()
            .enumerate()
            .map(|(index, state)| ParticleTrace {
                index,
                position: state.position,
                velocity: state.velocity,
                age: state.age,
                life: state.life,
                size: state.radius * state.size,
                color: self
                    .recipe
                    .color_track
                    .as_ref()
                    .map(|track| {
                        let normalized = if state.life > 0.0 {
                            (state.age / state.life).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        track.eval(normalized)
                    })
                    .unwrap_or_else(|| {
                        if self.recipe.base_color[3] > 0.0 {
                            self.recipe.base_color
                        } else {
                            self.recipe.emitter.initial_color
                        }
                    }),
                rotation_axis: state.rotation_axis,
                rotation_angle: state.rotation_angle,
            })
            .collect()
    }

    fn emitter_at(&self, time: f32) -> ParticleEmitter {
        let mut emitter = self.recipe.emitter;
        if let Some(track) = &self.recipe.emitter_speed {
            emitter.speed = track.eval(time);
        }
        if let Some(track) = &self.recipe.emitter_initial_radius {
            emitter.initial_radius = track.eval(time);
        }
        if let Some(track) = &self.recipe.emitter_life_span {
            emitter.life = track.eval(time);
        }
        if let Some(track) = &self.recipe.emitter_declination_var {
            emitter.declination_var = track.eval(time);
        }
        if let Some(track) = &self.recipe.emitter_planar_angle_var {
            emitter.planar_angle_var = track.eval(time);
        }
        emitter
    }

    fn new_particle(&mut self, emitter: &ParticleEmitter, time: f32) -> Option<ParticleState> {
        let mesh_sample = {
            let mut rng = self.rng;
            let sample = self.recipe.mesh_emitter.as_ref().and_then(|mesh| {
                mesh.sample(|| {
                    rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (rng >> 8) as f32 / 16_777_216.0
                })
            });
            self.rng = rng;
            sample
        };
        let (local, velocity) = if let Some(sample) = mesh_sample {
            let speed = (emitter.speed + (self.random() - 0.5) * emitter.speed_var).max(0.0);
            let velocity_type = self
                .recipe
                .mesh_emitter
                .as_ref()
                .map(|mesh| mesh.velocity_type)
                .unwrap_or(0);
            let velocity = match velocity_type {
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
            (sample.position, velocity)
        } else {
            (
                self.emitter_position(emitter),
                self.emitter_velocity(emitter),
            )
        };
        // Volume emitters author the box/sphere/cylinder and velocity in the
        // emitter object's local frame. The matrix is relative to the
        // particle system; world-space births apply the system world later.
        let local = emitter.object.transform_point3(local);
        let velocity = emitter.object.transform_vector3(velocity);
        let life = (emitter.life + (self.random() * 2.0 - 1.0) * emitter.life_var).max(0.1);
        let radius =
            (emitter.initial_radius + (self.random() * 2.0 - 1.0) * emitter.radius_var).max(0.01);
        let mut state = ParticleState {
            position: local,
            velocity,
            age: 0.0,
            life,
            size: self.size_scale,
            radius,
            ..Default::default()
        };
        if let Some(rotation) = &self.recipe.rotation {
            let rotation = rotation_at(
                rotation,
                self.recipe.initial_rot_angle.as_ref(),
                self.recipe.initial_rot_speed.as_ref(),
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
        self.emitted = self.emitted.saturating_add(1);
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

/// Conservative world-space sphere for the authored pool bounds.
///
/// `ParticleSim::bounds` is local to the system for local-space emitters and
/// already in world space for `NiParticleSystem.WorldSpace` systems. The
/// radius is the half-diagonal of the transformed AABB, so the sphere always
/// contains the box and can only cause false positives, never false culls.
pub fn bounds_sphere(bounds: (Vec3, Vec3), world: Mat4, world_space: bool) -> (Vec3, f32) {
    if world_space {
        let center = (bounds.0 + bounds.1) * 0.5;
        return (center, (bounds.1 - bounds.0).length() * 0.5);
    }
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for x in [bounds.0.x, bounds.1.x] {
        for y in [bounds.0.y, bounds.1.y] {
            for z in [bounds.0.z, bounds.1.z] {
                let point = world.transform_point3(Vec3::new(x, y, z));
                min = min.min(point);
                max = max.max(point);
            }
        }
    }
    ((min + max) * 0.5, (max - min).length() * 0.5)
}

/// Whether the authored pool bounds can intersect the view. A missing
/// `Frustum` or empty pool is treated as visible; culling is conservative.
pub fn bounds_intersect_frustum(
    bounds: (Vec3, Vec3),
    world: Mat4,
    world_space: bool,
    frustum: &Frustum,
) -> bool {
    let (center, radius) = bounds_sphere(bounds, world, world_space);
    frustum.intersects_sphere(
        &Sphere {
            center: center.into(),
            radius,
        },
        true,
    )
}

fn particle_bounds(particles: &[ParticleState]) -> Option<(Vec3, Vec3)> {
    let first = particles.first()?;
    let mut min = first.position;
    let mut max = first.position;
    for particle in &particles[1..] {
        min = min.min(particle.position);
        max = max.max(particle.position);
    }
    Some((min, max))
}

fn next_unit(rng: &mut u32) -> f32 {
    *rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*rng >> 8) as f32 / 16_777_216.0
}

/// Authored particle clock wrapped for reset-on-loop probes.
pub fn particle_clock(time: f32, reset: &LoopReset) -> f32 {
    cycle_controller_time(
        time,
        reset.start_time,
        reset.stop_time,
        reset.frequency,
        reset.phase,
        reset.flags,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_animation::FloatTrack;
    use crate::nif_particles::{
        BombModifier, BoolTrack, Collider, ColliderKind, DragModifier, GravityModifier,
        ParticleEmitter, PsysUpdate,
    };
    use fiesta_nif::{BoolKey, FloatKey};

    fn budget_recipe(birth_rate: f32, window: f32) -> ParticleRecipe {
        ParticleRecipe {
            birth_rate: FloatTrack {
                keys: vec![FloatKey {
                    time: 0.0,
                    value: birth_rate,
                    ..Default::default()
                }],
                interpolation: 1,
                bspline: None,
                start_time: 0.0,
                stop_time: 10.0,
                frequency: 1.0,
                phase: 0.0,
                cycle_flags: 12,
            },
            emitter_visibility: Some(BoolTrack {
                keys: vec![
                    BoolKey {
                        time: 0.0,
                        value: 1,
                        ..Default::default()
                    },
                    BoolKey {
                        time: window,
                        value: 0,
                        ..Default::default()
                    },
                ],
                start_time: 0.0,
                stop_time: 10.0,
                frequency: 1.0,
                phase: 0.0,
                cycle_flags: 12,
            }),
            position_modifier: true,
            emitter: ParticleEmitter {
                life: 10.0,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn emitted_over_window(birth_rate: f32, window: f32, dt: f32) -> u32 {
        let mut sim = ParticleSim::new(
            budget_recipe(birth_rate, window),
            Mat4::IDENTITY,
            PARTICLE_TRACE_SEED,
        );
        let steps = (window / dt).ceil() as usize + 2;
        for step in 1..=steps {
            sim.step(dt, step as f32 * dt);
        }
        sim.emitted
    }

    #[test]
    fn gravity_force_types_decay_and_turbulence_match_the_binary() {
        use crate::nif_particles::{GRAVITY_TURBULENCE_SCALE, GravityForce};
        let state = ParticleState {
            position: Vec3::new(3.0, 0.0, 4.0),
            ..Default::default()
        };
        let base = GravityModifier {
            position: Vec3::ZERO,
            axis: Vec3::Z,
            decay: 0.0,
            strength: 2.0,
            force_type: 0,
            turbulence: 0.0,
            turbulence_scale: 0.0,
        };
        assert_eq!(base.force(), GravityForce::Planar);
        let planar = gravity_acceleration(&base, &state, || 0.75);
        assert!((planar - Vec3::Z * 3.2).length() <= 1.0e-6);
        let mut spherical = base.clone();
        spherical.force_type = 1;
        assert_eq!(spherical.force(), GravityForce::Spherical);
        let value = gravity_acceleration(&spherical, &state, || 0.75);
        assert!((value - Vec3::new(0.6, 0.0, 0.8) * 3.2).length() <= 1.0e-6);

        let mut decay = base.clone();
        decay.decay = 0.5;
        let value = gravity_acceleration(&decay, &state, || 0.75);
        assert!(
            (value.z - 3.2 * (-2.0f32).exp()).abs() <= 1.0e-6,
            "planar decay uses abs(dot(axis, delta))"
        );

        let mut turbulence = base.clone();
        turbulence.turbulence = 1.0;
        turbulence.turbulence_scale = 1.0;
        let mut draws = 0;
        let value = gravity_acceleration(&turbulence, &state, || {
            draws += 1;
            0.75
        });
        assert_eq!(draws, 3, "one uniform per axis");
        let jitter = Vec3::splat(0.5 * GRAVITY_TURBULENCE_SCALE);
        assert!((value - (Vec3::Z * 3.2 + jitter)).length() <= 1.0e-6);

        let mut unknown = base.clone();
        unknown.force_type = 2;
        assert_eq!(unknown.force(), GravityForce::Unknown);
        assert_eq!(
            gravity_acceleration(&unknown, &state, || 0.75),
            Vec3::ZERO,
            "the client returns without a force for other force types"
        );
    }

    #[test]
    fn fixed_step_clock_matches_across_render_rates() {
        fn track(value: f32) -> FloatTrack {
            FloatTrack {
                keys: vec![FloatKey {
                    time: 0.0,
                    value,
                    ..Default::default()
                }],
                interpolation: 1,
                bspline: None,
                start_time: 0.0,
                stop_time: 10.0,
                frequency: 1.0,
                phase: 0.0,
                cycle_flags: 12,
            }
        }
        let mut recipe = ParticleRecipe {
            birth_rate: track(12.0),
            position_modifier: true,
            gravity: Vec3::Z,
            gravity_strength: 90.0,
            gravity_modifier: Some(GravityModifier {
                axis: Vec3::Z,
                strength: 90.0,
                force_type: 1,
                decay: 0.15,
                turbulence: 0.5,
                turbulence_scale: 2.0,
                ..Default::default()
            }),
            colliders: vec![Collider {
                kind: ColliderKind::Planar {
                    position: Vec3::new(0.0, 0.0, 4.0),
                    normal: Vec3::Z,
                    x_axis: Vec3::X,
                    y_axis: Vec3::Y,
                    half_width: 8.0,
                    half_height: 8.0,
                },
                bounce: 0.5,
                spawn_on_collide: false,
                die_on_collide: false,
            }],
            drag: Some(DragModifier {
                position: Vec3::ZERO,
                axis: Vec3::Z,
                percentage: 0.25,
                range: 4.0,
                range_falloff: 1.0,
            }),
            bomb: Some(BombModifier {
                position: Vec3::ZERO,
                axis: Vec3::Z,
                decay: 0.5,
                delta_v: 1.0,
                decay_type: 1,
                symmetry_type: 0,
            }),
            ..Default::default()
        };
        recipe.emitter = ParticleEmitter {
            speed: 2.0,
            speed_var: 1.0,
            declination: 0.7,
            life: 3.0,
            initial_radius: 1.5,
            radius_var: 0.5,
            ..Default::default()
        };

        let run = |fps: f32| {
            let mut sim =
                ParticleSim::new(recipe.clone(), Mat4::IDENTITY, PARTICLE_TRACE_SEED);
            let mut clock = FixedStepClock::new(1.0 / 60.0).with_max_steps(usize::MAX);
            let frames = (2.0 * fps).round() as usize;
            for _ in 0..frames {
                let steps = clock.advance(1.0 / fps);
                for _ in 0..steps {
                    sim.step(clock.step(), clock.next_time());
                }
            }
            assert_eq!(sim.emitted, 24, "{fps} fps births stay at 12/s for 2 s");
            assert!(
                (clock.time() - 2.0).abs() <= 1.0e-3,
                "{fps} fps clock reached {}",
                clock.time()
            );
            sim.trace()
        };

        let reference = run(60.0);
        assert!(!reference.is_empty(), "reference trace has particles");
        for fps in [30.0, 144.0] {
            assert_eq!(
                run(fps),
                reference,
                "{fps} fps must produce the same state as 60 fps"
            );
        }
    }

    #[derive(Default)]
    struct MirrorHost {
        states: Vec<ParticleState>,
        births: usize,
        deaths: usize,
        updates: usize,
        spawned: usize,
    }

    impl ParticleHost for MirrorHost {
        fn born(&mut self, _recipe: &ParticleRecipe, state: &mut ParticleState, _time: f32) {
            self.states.push(*state);
            self.births += 1;
        }

        fn died(&mut self, index: usize) {
            self.states.remove(index);
            self.deaths += 1;
        }

        fn updated(
            &mut self,
            _recipe: &ParticleRecipe,
            index: usize,
            _previous: &ParticleState,
            state: &mut ParticleState,
            _contact_normal: Option<Vec3>,
        ) {
            self.states[index] = *state;
            self.updates += 1;
        }

        fn spawned(&mut self, _recipe: &ParticleRecipe, state: &mut ParticleState) {
            self.states.push(*state);
            self.spawned += 1;
        }
    }

    fn assert_mirror(sim: &ParticleSim, host: &MirrorHost) {
        assert_eq!(host.states.len(), sim.particles.len());
        for (hosted, simulated) in host.states.iter().zip(&sim.particles) {
            assert_eq!(hosted.position, simulated.position);
            assert_eq!(hosted.velocity, simulated.velocity);
            assert_eq!(hosted.age, simulated.age);
            assert_eq!(hosted.life, simulated.life);
        }
    }

    #[test]
    fn host_mirror_tracks_births_and_updates() {
        let mut sim = ParticleSim::new(
            budget_recipe(10.0, 1.0),
            Mat4::IDENTITY,
            PARTICLE_TRACE_SEED,
        );
        let mut host = MirrorHost::default();
        for step in 1..=90 {
            sim.step_with(1.0 / 60.0, step as f32 / 60.0, &mut host);
            assert_mirror(&sim, &host);
        }
        assert!(host.births > 0);
        assert!(host.updates > 0);
        assert_eq!(host.deaths, 0);
    }

    #[test]
    fn host_mirror_tracks_collision_death() {
        use crate::nif_particles::{Collider, ColliderKind};

        let mut recipe = budget_recipe(0.0, 1.0);
        recipe.emitter_visibility = None;
        recipe.seeds = vec![crate::nif_particles::ParticleSeed {
            pos: Vec3::new(0.0, 0.0, 1.0),
            vel: Vec3::new(0.0, 0.0, -10.0),
            age: 0.0,
            life: 2.0,
            size: 0.0,
            radius: 1.0,
            generation: 0,
            rotation_axis: None,
            rotation_angle: None,
            rotation_speed: None,
        }];
        recipe.colliders = vec![Collider {
            kind: ColliderKind::Planar {
                position: Vec3::ZERO,
                normal: Vec3::Z,
                x_axis: Vec3::X,
                y_axis: Vec3::Y,
                half_width: 10.0,
                half_height: 10.0,
            },
            bounce: 1.0,
            spawn_on_collide: false,
            die_on_collide: true,
        }];
        let mut sim = ParticleSim::new(recipe, Mat4::IDENTITY, PARTICLE_TRACE_SEED);
        let mut host = MirrorHost::default();
        for state in &sim.particles {
            host.states.push(*state);
        }
        sim.step_with(0.2, 0.2, &mut host);
        assert_eq!(host.deaths, 1);
        assert!(host.states.is_empty());
        assert!(sim.particles.is_empty());
    }

    #[test]
    fn sub_particle_birth_budgets_follow_one_accumulator_rule() {
        for (birth, expected) in [
            (0.042, 0),
            (0.500, 0),
            (0.986, 0),
            (1.000, 1),
            (2.000, 2),
        ] {
            assert_eq!(
                emitted_over_window(birth, 1.0, 1.0 / 60.0),
                expected,
                "60 Hz budget {birth}"
            );
        }
        assert_eq!(emitted_over_window(1.0, 1.0, 1.0 / 30.0), 1, "30 Hz window");
        assert_eq!(
            emitted_over_window(1.0, 1.0, 1.0 / 120.0),
            1,
            "120 Hz window"
        );
        assert_eq!(
            emitted_over_window(0.500, 1.0, 1.0 / 30.0),
            0,
            "sub-particle budget stays empty at a different step"
        );
    }

    #[test]
    fn emitter_object_translation_moves_the_birth_position() {
        let mut recipe = ParticleRecipe {
            birth_rate: FloatTrack {
                keys: vec![FloatKey {
                    time: 0.0,
                    value: 60.0,
                    ..Default::default()
                }],
                interpolation: 1,
                bspline: None,
                start_time: 0.0,
                stop_time: 10.0,
                frequency: 1.0,
                phase: 0.0,
                cycle_flags: 12,
            },
            position_modifier: true,
            ..Default::default()
        };
        recipe.emitter = ParticleEmitter {
            object: Mat4::from_translation(Vec3::new(10.0, 20.0, 30.0)),
            life: 1.0,
            ..Default::default()
        };
        let mut sim = ParticleSim::new(recipe, Mat4::IDENTITY, PARTICLE_TRACE_SEED);
        sim.step(1.0 / 60.0, 1.0 / 60.0);
        let particle = sim.particles.first().expect("object-space birth");
        assert!(
            (particle.position - Vec3::new(10.0, 20.0, 30.0)).length() <= 0.6,
            "emitter object translation must reach the birth position: {:?}",
            particle.position
        );
    }

    #[test]
    fn authored_bounds_cull_only_when_fully_outside_the_view() {
        use bevy::camera::Projection;
        use bevy::prelude::GlobalTransform;

        let projection = Projection::Perspective(bevy::prelude::PerspectiveProjection {
            fov: std::f32::consts::FRAC_PI_2,
            near: 0.1,
            far: 100.0,
            ..Default::default()
        });
        let frustum = projection.compute_frustum(&GlobalTransform::IDENTITY);
        let bounds = (Vec3::splat(-1.0), Vec3::splat(1.0));
        assert!(bounds_intersect_frustum(
            (bounds.0 + Vec3::new(0.0, 0.0, -10.0), bounds.1 + Vec3::new(0.0, 0.0, -10.0)),
            Mat4::IDENTITY,
            true,
            &frustum
        ));
        assert!(!bounds_intersect_frustum(
            (bounds.0 + Vec3::new(0.0, 0.0, 10.0), bounds.1 + Vec3::new(0.0, 0.0, 10.0)),
            Mat4::IDENTITY,
            true,
            &frustum
        ));
        let (center, radius) = bounds_sphere(bounds, Mat4::from_translation(Vec3::new(0.0, 0.0, -10.0)), false);
        assert!((center - Vec3::new(0.0, 0.0, -10.0)).length() < 1.0e-5);
        assert!((radius - 3.0_f32.sqrt()).abs() < 1.0e-5);
    }

    #[test]
    fn update_clock_gates_the_particle_time() {
        let mut recipe = budget_recipe(10.0, 10.0);
        recipe.birth_rate.keys = vec![
            FloatKey {
                time: 0.0,
                value: 0.0,
                ..Default::default()
            },
            FloatKey {
                time: 0.75,
                value: 10.0,
                ..Default::default()
            },
        ];
        recipe.birth_rate.interpolation = 5;
        recipe.update_clock = Some(PsysUpdate {
            start_time: 1.0,
            stop_time: 2.0,
            frequency: 1.0,
            phase: 0.0,
            // CYCLE_CLAMP: before the authored start the particle clock is 1.0.
            flags: 0x0004,
        });

        let mut gated = ParticleSim::new(recipe.clone(), Mat4::IDENTITY, PARTICLE_TRACE_SEED);
        let mut open_recipe = recipe;
        open_recipe.update_clock = None;
        let mut open = ParticleSim::new(open_recipe, Mat4::IDENTITY, PARTICLE_TRACE_SEED);
        for step in 1..=30 {
            let time = step as f32 / 60.0;
            gated.step(1.0 / 60.0, time);
            open.step(1.0 / 60.0, time);
        }
        assert!(
            gated.emitted > 0,
            "clamped update clock samples time 1.0, where the birth rate is 10"
        );
        assert_eq!(
            open.emitted, 0,
            "without the update clock, the 0.75 s rate key is not reached"
        );
    }

    #[test]
    fn two_frame_birth_window_spawns_one_particle() {
        let mut recipe = ParticleRecipe {
            birth_rate: FloatTrack {
                keys: vec![FloatKey {
                    time: 0.0,
                    value: 30.0,
                    ..Default::default()
                }],
                interpolation: 1,
                bspline: None,
                start_time: 0.0,
                stop_time: 10.0,
                frequency: 1.0,
                phase: 0.0,
                cycle_flags: 12,
            },
            emitter_visibility: Some(BoolTrack {
                keys: vec![
                    BoolKey {
                        time: 0.0,
                        value: 0,
                        ..Default::default()
                    },
                    BoolKey {
                        time: 0.5,
                        value: 1,
                        ..Default::default()
                    },
                    BoolKey {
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
            }),
            position_modifier: true,
            ..Default::default()
        };
        recipe.emitter = ParticleEmitter {
            life: 1.0,
            ..Default::default()
        };
        let mut sim = ParticleSim::new(recipe, Mat4::IDENTITY, PARTICLE_TRACE_SEED);
        for step in 1..=40 {
            sim.step(1.0 / 60.0, step as f32 / 60.0);
        }
        assert_eq!(sim.emitted, 1, "authored 30/s over two frames");
        assert_eq!(sim.particles.len(), 1);
    }
}

/// Alpha curve used by the trace colour output.
pub fn particle_alpha(recipe: &ParticleRecipe, state: &ParticleState) -> f32 {
    let fade = recipe.fade_time.max(0.001);
    let in_alpha = (state.age / fade).clamp(0.0, 1.0);
    let out_alpha = ((state.life - state.age) / fade).clamp(0.0, 1.0);
    in_alpha.min(out_alpha)
}

/// Grow/fade scale for trace consumers that need the rendered size.
pub fn particle_scale(recipe: &ParticleRecipe, state: &ParticleState) -> f32 {
    recipe
        .grow_fade
        .as_ref()
        .map(|modifier| grow_fade_scale(modifier, state))
        .unwrap_or(1.0)
}
