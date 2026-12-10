//! P3.4 synthetic and real-NIF particle matrix.
//!
//! Each family gets a fixed-seed, fixed-step synthetic recipe. The expected
//! state is the P3.0 reference trace. Real-NIF cases use the same stepper as a
//! corpus smoke layer; they are not visual sign-off.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use bevy::prelude::{Mat4, Vec3};
use fiesta_nif::FloatKey;
use fiesta_runtime::map_animation::FloatTrack;
use fiesta_runtime::nif_particles::{
    BombModifier, Collider, ColliderKind, DragModifier, GravityModifier, GrowFadeModifier,
    LoopReset, MeshEmitter, MeshSurface, MeshUpdate, ParticleBoundUpdate, ParticleEmitter,
    ParticleRecipe, ParticleSeed, ParticleShape, ParticleState, PsysUpdate, SpawnModifier,
    apply_bomb, apply_drag, gravity_acceleration, grow_fade_scale, mesh_particle_transform,
    particle_recipe, particle_system_world,
};
use fiesta_runtime::nif_query::rot_z_up;
use fiesta_runtime::particle_sim::{ParticleSim, ParticleTrace, PARTICLE_TRACE_SEED};

fn base_recipe() -> ParticleRecipe {
    ParticleRecipe {
        data: Default::default(),
        seeds: Vec::new(),
        size_default: None,
        radius_default: None,
        emitter: ParticleEmitter {
            life: 5.0,
            initial_radius: 0.1,
            initial_color: [1.0; 4],
            ..Default::default()
        },
        mesh_emitter: None,
        mesh_particles: false,
        mesh_update: None,
        spawn: None,
        rotation: None,
        drag: None,
        bomb: None,
        gravity_modifier: None,
        grow_fade: None,
        colliders: Vec::new(),
        spawn_on_death: false,
        gravity: Vec3::ZERO,
        gravity_strength: 0.0,
        fade_time: 0.0,
        color_track: None,
        world_space: false,
        emitter_base_active: true,
        update_clock: None,
        position_modifier: true,
        bound_update: None,
        birth_rate: FloatTrack::default(),
        emitter_visibility: None,
        emitter_active: None,
        emitter_speed: None,
        emitter_initial_radius: None,
        emitter_life_span: None,
        emitter_declination_var: None,
        emitter_planar_angle_var: None,
        gravity_strength_track: None,
        gravity_active: None,
        initial_rot_angle: None,
        initial_rot_speed: None,
        rotation_active: None,
        drag_active: None,
        bomb_active: None,
        collider_active: None,
        reset_on_loop: None,
        texture: None,
        base_color: [1.0; 4],
        additive: false,
    }
}

fn constant(value: f32) -> FloatTrack {
    FloatTrack {
        keys: vec![FloatKey {
            time: 0.0,
            value,
            ..Default::default()
        }],
        interpolation: 1,
        bspline: None,
        start_time: 0.0,
        stop_time: 60.0,
        frequency: 1.0,
        phase: 0.0,
        cycle_flags: 0,
    }
}

fn seed(pos: Vec3, vel: Vec3, life: f32) -> ParticleSeed {
    ParticleSeed {
        pos,
        vel,
        age: 0.0,
        life,
        size: 1.0,
        radius: 1.0,
        generation: 0,
        rotation_axis: None,
        rotation_angle: None,
        rotation_speed: None,
    }
}

fn run(recipe: ParticleRecipe, steps: usize, dt: f32) -> Vec<ParticleTrace> {
    let mut sim = ParticleSim::new(recipe.clone(), Mat4::IDENTITY, PARTICLE_TRACE_SEED);
    let mut time = 0.0;
    for _ in 0..steps {
        time += dt;
        sim.step(dt, time);
    }
    sim.trace()
}

#[derive(Clone, Copy, Debug)]
struct Expected {
    pos: [f32; 3],
    vel: [f32; 3],
    age: f32,
    life: f32,
    size: f32,
    color: [f32; 4],
    axis: [f32; 3],
    angle: f32,
}

const WHITE: [f32; 4] = [1.0; 4];
const UP: [f32; 3] = [0.0, 1.0, 0.0];

fn assert_case(name: &str, recipe: ParticleRecipe, steps: usize, dt: f32, expected: &[Expected]) {
    let trace = run(recipe, steps, dt);
    assert_eq!(trace.len(), expected.len(), "{name}: particle count");
    for (index, (particle, want)) in trace.iter().zip(expected).enumerate() {
        let close = |actual: f32, expected: f32| (actual - expected).abs() <= 1.0e-4;
        assert_eq!(particle.index, index, "{name}: index");
        assert!(
            close(particle.position.x, want.pos[0])
                && close(particle.position.y, want.pos[1])
                && close(particle.position.z, want.pos[2]),
            "{name}: particle {index} position {:?} != {:?}",
            particle.position,
            want.pos
        );
        assert!(
            close(particle.velocity.x, want.vel[0])
                && close(particle.velocity.y, want.vel[1])
                && close(particle.velocity.z, want.vel[2]),
            "{name}: particle {index} velocity {:?} != {:?}",
            particle.velocity,
            want.vel
        );
        assert!(close(particle.age, want.age), "{name}: age");
        assert!(close(particle.life, want.life), "{name}: life");
        assert!(close(particle.size, want.size), "{name}: size");
        for (actual, expected) in particle.color.iter().zip(want.color) {
            assert!(close(*actual, expected), "{name}: colour");
        }
        assert!(
            close(particle.rotation_axis.x, want.axis[0])
                && close(particle.rotation_axis.y, want.axis[1])
                && close(particle.rotation_axis.z, want.axis[2]),
            "{name}: rotation axis {:?} != {:?}",
            particle.rotation_axis,
            want.axis
        );
        assert!(close(particle.rotation_angle, want.angle), "{name}: angle");
    }
}

fn expected(
    pos: [f32; 3],
    vel: [f32; 3],
    age: f32,
    life: f32,
    size: f32,
    color: [f32; 4],
) -> Expected {
    Expected {
        pos,
        vel,
        age,
        life,
        size,
        color,
        axis: UP,
        angle: 0.0,
    }
}

#[test]
fn box_emitter_synthetic_trace() {
    let mut recipe = base_recipe();
    recipe.emitter.shape = ParticleShape::Box {
        width: 2.0,
        height: 2.0,
        depth: 2.0,
    };
    recipe.birth_rate = constant(1.0);
    assert_case(
        "box",
        recipe,
        1,
        1.0,
        &[expected(
            [-0.478_001_7, 0.821_472_17, -0.503_142_24],
            [0.0; 3],
            1.0,
            5.0,
            0.1,
            WHITE,
        )],
    );
}

#[test]
fn sphere_and_cylinder_synthetic_traces() {
    let mut sphere = base_recipe();
    sphere.emitter.shape = ParticleShape::Sphere { radius: 5.0 };
    sphere.birth_rate = constant(1.0);
    assert_case(
        "sphere",
        sphere,
        1,
        1.0,
        &[expected(
            [1.105_013, -0.694_114_15, 0.012_882_133],
            [0.0; 3],
            1.0,
            5.0,
            0.1,
            WHITE,
        )],
    );

    let mut cylinder = base_recipe();
    cylinder.emitter.shape = ParticleShape::Cylinder {
        radius: 3.0,
        height: 4.0,
    };
    cylinder.birth_rate = constant(1.0);
    assert_case(
        "cylinder",
        cylinder,
        1,
        1.0,
        &[expected(
            [0.663_040_04, -0.416_488_74, -1.006_284_5],
            [0.0; 3],
            1.0,
            5.0,
            0.1,
            WHITE,
        )],
    );
}

#[test]
fn box_distribution_family_cases() {
    for (name, width, height, depth) in [
        ("full", 2.0, 2.0, 2.0),
        ("xy-plane", 2.0, 2.0, 0.0),
        ("xz-plane", 2.0, 0.0, 2.0),
        ("zero", 0.0, 0.0, 0.0),
    ] {
        let mut recipe = base_recipe();
        recipe.emitter.shape = ParticleShape::Box {
            width,
            height,
            depth,
        };
        recipe.birth_rate = constant(1.0);
        let trace = run(recipe, 1, 1.0);
        assert_eq!(trace.len(), 1, "{name}: one particle");
        let position = trace[0].position;
        if width + height + depth <= 1.0e-4 {
            assert!(
                position.length() <= 0.5 + 1.0e-5,
                "{name}: point/radius fallback {position:?}"
            );
        } else {
            assert!(
                position.x.abs() <= width * 0.5 + 1.0e-5,
                "{name}: x {position:?} width {width}"
            );
            assert!(position.y.abs() <= height * 0.5 + 1.0e-5, "{name}: y");
            assert!(position.z.abs() <= depth * 0.5 + 1.0e-5, "{name}: z");
        }
    }
}

#[test]
fn mesh_emitter_synthetic_trace() {
    let mut recipe = base_recipe();
    recipe.mesh_emitter = Some(MeshEmitter {
        surfaces: vec![MeshSurface {
            positions: vec![Vec3::ZERO, Vec3::X * 2.0, Vec3::Y * 2.0],
            normals: vec![Vec3::Z; 3],
            triangles: vec![[0, 1, 2]],
            emission_axis: Vec3::X,
        }],
        velocity_type: 0,
        emission_type: 0,
    });
    recipe.birth_rate = constant(1.0);
    assert_case(
        "mesh",
        recipe,
        1,
        1.0,
        &[expected([2.0, 0.0, 0.0], [0.0; 3], 1.0, 5.0, 0.1, WHITE)],
    );
}

#[test]
fn lifetime_and_death_synthetic_trace() {
    let mut recipe = base_recipe();
    recipe.seeds = vec![seed(Vec3::ZERO, Vec3::ZERO, 0.5)];
    recipe.emitter.life = 2.0;
    recipe.birth_rate = constant(1.0);
    // The seed (life 0.5) dies in the first 0.6 s step and leaves the pool.
    // The accumulator is the only emitter, and 1.0/s * 0.6 s has not reached
    // one birth yet, so the trace is empty. (Refilling the dead slot used to
    // double every death into an extra birth.)
    assert_case("lifetime", recipe, 1, 0.6, &[]);
}

#[test]
fn spawn_modifier_synthetic_trace() {
    let mut recipe = base_recipe();
    recipe.seeds = vec![seed(Vec3::ZERO, Vec3::ZERO, 0.1)];
    recipe.birth_rate = constant(1.0);
    recipe.spawn_on_death = true;
    recipe.spawn = Some(SpawnModifier {
        num_spawn_generations: 1,
        percentage_spawned: 1.0,
        min_num_to_spawn: 1,
        max_num_to_spawn: 1,
        spawn_speed_variation: 0.0,
        spawn_dir_variation: 0.0,
        life_span: 2.0,
        life_span_variation: 0.0,
    });
    // The seed (life 0.1) dies in the 0.2 s step: its spawn-on-death child
    // (life 2.0 at the death position) is the only particle. The dead slot
    // itself is not refilled; the accumulator (1.0/s * 0.2 s) has not
    // reached one birth.
    assert_case(
        "spawn",
        recipe,
        1,
        0.2,
        &[expected([0.0; 3], [0.0; 3], 0.0, 2.0, 1.0, WHITE)],
    );
}

#[test]
fn rotation_drag_bomb_and_gravity_synthetic_traces() {
    let mut rotation = base_recipe();
    rotation.seeds = vec![seed(Vec3::ZERO, Vec3::ZERO, 2.0)];
    rotation.seeds[0].rotation_axis = Some(Vec3::Z);
    rotation.seeds[0].rotation_speed = Some(1.0);
    assert_case(
        "rotation",
        rotation,
        1,
        0.5,
        &[Expected {
            pos: [0.0; 3],
            vel: [0.0; 3],
            age: 0.5,
            life: 2.0,
            size: 1.0,
            color: WHITE,
            axis: [0.0, 0.0, 1.0],
            angle: 0.5,
        }],
    );

    let mut drag = base_recipe();
    drag.seeds = vec![seed(Vec3::ZERO, Vec3::X * 10.0, 2.0)];
    drag.drag = Some(DragModifier {
        position: Vec3::ZERO,
        axis: Vec3::X,
        percentage: 0.5,
        range: 100.0,
        range_falloff: 200.0,
    });
    assert_case(
        "drag",
        drag,
        1,
        1.0 / 60.0,
        &[expected(
            [0.083_333_336, 0.0, 0.0],
            [5.0, 0.0, 0.0],
            0.016_666_668,
            2.0,
            1.0,
            WHITE,
        )],
    );

    let mut bomb = base_recipe();
    bomb.seeds = vec![seed(Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO, 2.0)];
    bomb.bomb = Some(BombModifier {
        position: Vec3::ZERO,
        axis: Vec3::Z,
        decay: 0.0,
        delta_v: 10.0,
        decay_type: 0,
        symmetry_type: 0,
    });
    assert_case(
        "bomb",
        bomb,
        1,
        0.5,
        &[expected([3.5, 0.0, 0.0], [5.0, 0.0, 0.0], 0.5, 2.0, 1.0, WHITE)],
    );

    let mut gravity = base_recipe();
    gravity.seeds = vec![seed(Vec3::new(0.0, 0.0, 1.0), Vec3::ZERO, 2.0)];
    gravity.gravity_modifier = Some(GravityModifier {
        position: Vec3::ZERO,
        axis: Vec3::Z,
        decay: 0.0,
        strength: 2.0,
        force_type: 0,
        turbulence: 0.0,
        turbulence_scale: 1.0,
    });
    assert_case(
        "gravity",
        gravity,
        1,
        0.5,
        &[expected([0.0, 0.0, 1.8], [0.0, 0.0, 1.6], 0.5, 2.0, 1.0, WHITE)],
    );
}

#[test]
fn grow_fade_and_colour_synthetic_traces() {
    let modifier = GrowFadeModifier {
        grow_time: 1.0,
        grow_generation: 0,
        fade_time: 1.0,
        fade_generation: 0,
    };
    let mut state = ParticleState {
        age: 0.5,
        life: 2.0,
        ..Default::default()
    };
    assert!((grow_fade_scale(&modifier, &state) - 0.5).abs() < 1.0e-6);
    state.age = 1.5;
    assert!((grow_fade_scale(&modifier, &state) - 0.5).abs() < 1.0e-6);

    let mut recipe = base_recipe();
    recipe.seeds = vec![seed(Vec3::ZERO, Vec3::ZERO, 2.0)];
    recipe.color_track = Some(fiesta_runtime::map_animation::ColorTrack {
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
                time: 1.0,
                value: fiesta_nif::Color4 {
                    r: 0.0,
                    g: 0.0,
                    b: 1.0,
                    a: 1.0,
                },
                ..Default::default()
            },
        ],
        interpolation: 1,
    });
    recipe.seeds[0].age = 1.0;
    assert_case(
        "colour",
        recipe,
        1,
        0.0,
        &[expected(
            [0.0; 3],
            [0.0; 3],
            1.0,
            2.0,
            1.0,
            [0.5, 0.0, 0.5, 1.0],
        )],
    );
}

#[test]
fn emitter_controller_synthetic_trace() {
    let mut recipe = base_recipe();
    recipe.birth_rate = constant(1.0);
    recipe.emitter_speed = Some(constant(2.0));
    recipe.emitter.shape = ParticleShape::Box {
        width: 2.0,
        height: 2.0,
        depth: 2.0,
    };
    assert_case(
        "controller",
        recipe,
        1,
        1.0,
        &[expected(
            [1.521_998_3, 0.821_472_17, -0.503_142_24],
            [2.0, 0.0, 0.0],
            1.0,
            5.0,
            0.1,
            WHITE,
        )],
    );
}

#[test]
fn emitter_controller_curves_and_gates_are_applied() {
    let mut recipe = base_recipe();
    recipe.birth_rate = constant(100.0);
    recipe.emitter_speed = Some(constant(2.0));
    recipe.emitter_life_span = Some(constant(3.0));
    recipe.emitter_initial_radius = Some(constant(0.5));
    recipe.emitter_declination_var = Some(constant(0.1));
    recipe.emitter_planar_angle_var = Some(constant(0.2));
    recipe.emitter.shape = ParticleShape::Box {
        width: 2.0,
        height: 2.0,
        depth: 2.0,
    };
    let trace = run(recipe, 1, 0.01);
    assert_eq!(trace.len(), 1);
    let particle = &trace[0];
    assert!((particle.life - 3.0).abs() < 1.0e-5);
    assert!((particle.size - 0.5).abs() < 1.0e-5);
    assert!((particle.velocity.length() - 2.0).abs() < 1.0e-5);
    assert!(particle.position.x.abs() <= 1.1);
    assert!(particle.position.y.abs() <= 1.1);
    assert!(particle.position.z.abs() <= 1.1);

    let mut gated = base_recipe();
    gated.birth_rate = constant(1.0);
    gated.emitter_visibility = Some(fiesta_runtime::nif_particles::BoolTrack {
        keys: vec![fiesta_nif::BoolKey {
            time: 0.0,
            value: 0,
            ..Default::default()
        }],
        start_time: 0.0,
        stop_time: 10.0,
        frequency: 1.0,
        phase: 0.0,
        cycle_flags: 0,
    });
    assert!(run(gated, 1, 1.0).is_empty());

    let mut inactive = base_recipe();
    inactive.birth_rate = constant(1.0);
    inactive.emitter_active = Some(fiesta_runtime::nif_particles::BoolTrack {
        keys: vec![fiesta_nif::BoolKey {
            time: 0.0,
            value: 0,
            ..Default::default()
        }],
        start_time: 0.0,
        stop_time: 10.0,
        frequency: 1.0,
        phase: 0.0,
        cycle_flags: 0,
    });
    assert!(run(inactive, 1, 1.0).is_empty());
}

#[test]
fn mesh_update_synthetic_trace() {
    let transform =
        mesh_particle_transform(3, 5, Vec3::new(1.0, 2.0, 3.0), 0.5, Vec3::Z, 2.0, 0.5, 1.5)
            .expect("mesh particle transform");
    assert_eq!(transform.mesh, 2);
    assert_eq!(transform.translation, Vec3::new(1.0, 2.0, 3.0));
    assert!((transform.scale - 1.0).abs() < 1.0e-6);
    assert!((transform.age - 1.5).abs() < 1.0e-6);
    let expected = bevy::prelude::Quat::from_rotation_z(0.5) * Vec3::X;
    assert!((transform.rotation * Vec3::X - expected).length() < 1.0e-5);
}

#[test]
fn modifier_parameter_matrix() {
    let mut state = ParticleState {
        position: Vec3::X * 3.0,
        velocity: Vec3::X * 10.0,
        ..Default::default()
    };
    let drag = DragModifier {
        position: Vec3::ZERO,
        axis: Vec3::X,
        percentage: 0.5,
        range: 1.0,
        range_falloff: 2.0,
    };
    let before = state.velocity;
    apply_drag(&mut state, &drag, 1.0 / 60.0);
    assert!((state.velocity - before).length() < 1.0e-6);

    let mut planar_bomb = ParticleState {
        position: Vec3::new(1.0, 0.0, 0.0),
        ..Default::default()
    };
    apply_bomb(
        &mut planar_bomb,
        &BombModifier {
            position: Vec3::ZERO,
            axis: Vec3::Z,
            decay: 10.0,
            delta_v: 4.0,
            decay_type: 1,
            symmetry_type: 1,
        },
        0.5,
    );
    assert!(planar_bomb.velocity.z.abs() > 0.0);
    assert!(planar_bomb.velocity.x.abs() < 1.0e-6);

    let gravity = GravityModifier {
        position: Vec3::ZERO,
        axis: Vec3::Z,
        decay: 0.1,
        strength: 2.0,
        force_type: 1,
        turbulence: 0.5,
        turbulence_scale: 2.0,
    };
    let state = ParticleState {
        position: Vec3::new(0.0, 0.0, 3.0),
        ..Default::default()
    };
    let mut values = [0.0, 0.25, 0.5, 0.75].into_iter();
    let acceleration = gravity_acceleration(&gravity, &state, || values.next().unwrap_or(0.0));
    assert!(acceleration.is_finite());
    assert!(acceleration.length() > 0.0);

    let reset = LoopReset {
        start_time: 0.0,
        stop_time: 1.0,
        frequency: 1.0,
        phase: 0.0,
        flags: 0,
    };
    assert!(LoopReset::wrapped(Some(0.9), 0.1));
    assert!(!LoopReset::wrapped(Some(0.1), 0.2));
    assert!((reset.position(2.25) - 0.25).abs() < 1.0e-5);
}

#[test]
fn update_clock_position_modifier_and_bounds() {
    let clock = PsysUpdate {
        start_time: 0.0,
        stop_time: 1.0,
        frequency: 1.0,
        phase: 0.0,
        flags: 0x0004,
    };
    assert!((clock.sample(2.0) - 1.0).abs() < 1.0e-6);

    let mut recipe = base_recipe();
    recipe.seeds = vec![seed(Vec3::ZERO, Vec3::X, 2.0)];
    recipe.position_modifier = false;
    let still = run(recipe.clone(), 1, 1.0);
    assert_eq!(still[0].position, Vec3::ZERO);

    recipe.position_modifier = true;
    let moved = run(recipe, 1, 1.0);
    assert!((moved[0].position.x - 1.0).abs() < 1.0e-5);

    let mut bounded = base_recipe();
    bounded.seeds = vec![
        seed(Vec3::new(-2.0, 0.0, 0.0), Vec3::ZERO, 2.0),
        seed(Vec3::new(3.0, 1.0, 0.0), Vec3::ZERO, 2.0),
    ];
    bounded.bound_update = Some(ParticleBoundUpdate { update_skip: 1 });
    let mut sim = ParticleSim::new(bounded, Mat4::IDENTITY, PARTICLE_TRACE_SEED);
    sim.step(0.1, 0.1);
    let (min, max) = sim.bounds.expect("bound update");
    assert_eq!(min, Vec3::new(-2.0, 0.0, 0.0));
    assert_eq!(max, Vec3::new(3.0, 1.0, 0.0));
}

#[test]
fn collider_synthetic_traces() {
    let planar = Collider {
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
        die_on_collide: false,
    };
    let mut recipe = base_recipe();
    recipe.seeds = vec![seed(
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.0, 0.0, -10.0),
        2.0,
    )];
    recipe.colliders = vec![planar];
    assert_case(
        "planar",
        recipe,
        1,
        0.2,
        &[expected(
            [0.0, 0.0, 1.0e-3],
            [0.0, 0.0, 10.0],
            0.2,
            2.0,
            1.0,
            WHITE,
        )],
    );

    let spherical = Collider {
        kind: ColliderKind::Spherical {
            center: Vec3::ZERO,
            radius: 1.0,
        },
        bounce: 1.0,
        spawn_on_collide: false,
        die_on_collide: false,
    };
    let mut recipe = base_recipe();
    recipe.seeds = vec![seed(
        Vec3::new(0.0, 0.0, 2.0),
        Vec3::new(0.0, 0.0, -10.0),
        2.0,
    )];
    recipe.colliders = vec![spherical];
    assert_case(
        "spherical",
        recipe,
        1,
        0.2,
        &[expected(
            [0.0, 0.0, 1.0 + 1.0e-3],
            [0.0, 0.0, 10.0],
            0.2,
            2.0,
            1.0,
            WHITE,
        )],
    );
}

#[test]
fn collider_lifecycle_flags_apply_once_per_contact() {
    let planar = |spawn_on_collide, die_on_collide| Collider {
        kind: ColliderKind::Planar {
            position: Vec3::ZERO,
            normal: Vec3::Z,
            x_axis: Vec3::X,
            y_axis: Vec3::Y,
            half_width: 10.0,
            half_height: 10.0,
        },
        bounce: 1.0,
        spawn_on_collide,
        die_on_collide,
    };

    let mut recipe = base_recipe();
    recipe.seeds = vec![seed(
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.0, 0.0, -10.0),
        2.0,
    )];
    recipe.colliders = vec![planar(true, false)];
    recipe.spawn = Some(SpawnModifier {
        num_spawn_generations: 1,
        percentage_spawned: 1.0,
        min_num_to_spawn: 1,
        max_num_to_spawn: 1,
        spawn_speed_variation: 0.0,
        spawn_dir_variation: 0.0,
        life_span: 2.0,
        life_span_variation: 0.0,
    });
    let mut sim = ParticleSim::new(recipe, Mat4::IDENTITY, PARTICLE_TRACE_SEED);
    sim.step(0.2, 0.2);
    assert_eq!(sim.contact_count, 1, "one contact");
    assert_eq!(sim.particles.len(), 2, "one child spawned exactly once");
    for step in 2..=6 {
        sim.step(0.2, step as f32 * 0.2);
    }
    assert_eq!(sim.contact_count, 1, "no repeat contact while moving away");

    let mut recipe = base_recipe();
    recipe.seeds = vec![seed(
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.0, 0.0, -10.0),
        2.0,
    )];
    recipe.colliders = vec![planar(false, true)];
    let mut sim = ParticleSim::new(recipe, Mat4::IDENTITY, PARTICLE_TRACE_SEED);
    sim.step(0.2, 0.2);
    assert_eq!(sim.contact_count, 1);
    assert!(
        sim.particles.is_empty(),
        "die_on_collide without an active emitter removes the particle"
    );
}

fn corpus_root() -> Option<PathBuf> {
    std::env::var("FIESTA_CLIENT_DIR")
        .ok()
        .map(PathBuf::from)
        .filter(|root| root.is_dir())
}

fn run_nif(path: &Path, system: usize, steps: usize, dt: f32) -> Option<Vec<ParticleTrace>> {
    let data = std::fs::read(path).ok()?;
    let nif = fiesta_nif::parse(&data).ok()?;
    let recipe = particle_recipe(&nif, system)?;
    let graph = fiesta_runtime::scene_graph::build_node_graph(&nif);
    let mut worlds = vec![None; nif.blocks.len()];
    let mut vertex_modes = vec![None; nif.blocks.len()];
    fiesta_runtime::scene_build::collect_worlds(
        &nif,
        0,
        Mat4::IDENTITY,
        None,
        &HashSet::new(),
        &mut worlds,
        &mut vertex_modes,
    );
    let worlds: Vec<Mat4> = worlds
        .into_iter()
        .map(|world| world.unwrap_or(Mat4::IDENTITY))
        .collect();
    let world = Mat4::from_quat(rot_z_up())
        * particle_system_world(&nif, system, &worlds, &graph.parents);
    let mut sim = ParticleSim::new(recipe, world, PARTICLE_TRACE_SEED);
    let mut time = 0.0;
    for _ in 0..steps {
        time += dt;
        sim.step(dt, time);
    }
    Some(sim.trace())
}

#[test]
fn real_nif_smoke_matrix() {
    let Some(root) = corpus_root() else {
        eprintln!("FIESTA_CLIENT_DIR unset: skipping real-NIF particle matrix");
        return;
    };
    let cases = [
        ("box", "resmenu/account/LoginBackground.nif", 981usize, 60usize),
        ("sphere", "reseffect/DiceBettingStart.nif", 7, 60),
        ("cylinder", "reseffect/ItemEffect071.nif", 44, 10),
        ("mesh", "resmenu/account/LoginBackground.nif", 830, 800),
        ("drag", "reseffect/AdlF_Loussier_Skill01_N.nif", 44, 20),
        ("bomb", "reseffect/MultiBloodShotReadyBow1st.nif", 20, 10),
        ("gravity", "resmenu/account/LoginBackground.nif", 1976, 10),
        ("growfade", "reseffect/PrdctSucc.nif", 32, 10),
        ("colour", "resmenu/account/LoginBackground.nif", 981, 60),
        ("controller", "reseffect/SuccubusHeal_ground.nif", 13, 60),
        ("planar", "resmenu/account/LoginBackground.nif", 830, 800),
        ("spherical", "reseffect/Ghostknight_Attack.nif", 41, 50),
    ];
    for (family, relative, system, steps) in cases {
        let path = root.join(relative);
        let Some(trace) = run_nif(&path, system, steps, 1.0 / 60.0) else {
            eprintln!("{family}: {} system {system} missing", path.display());
            continue;
        };
        assert!(!trace.is_empty(), "{family}: no particles in {relative}");
        for particle in &trace {
            assert!(
                particle.position.is_finite()
                    && particle.velocity.is_finite()
                    && particle.age.is_finite()
                    && particle.life.is_finite()
                    && particle.size.is_finite(),
                "{family}: non-finite particle state"
            );
        }
    }

    let mesh_path = root.join("reschar/AlkemisBook04/AlkemisBook04.nif");
    let data = std::fs::read(&mesh_path).expect("mesh fixture");
    let nif = fiesta_nif::parse(&data).expect("mesh fixture parses");
    let mesh = nif
        .blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| {
            matches!(block, fiesta_nif::Block::ParticleSystem(_))
                .then(|| particle_recipe(&nif, index))
                .flatten()
        })
        .find(|recipe| recipe.mesh_particles)
        .expect("real mesh-particle recipe");
    assert!(mesh.mesh_update.is_some());
}

#[test]
fn mesh_pool_seeds_are_snapshot_only_and_fill_flag_does_not_seed() {
    let pool = MeshUpdate {
        templates: Vec::new(),
        particle_meshes: None,
        default_pool_size: 2,
        fill_pools_on_load: false,
        generation_pool_sizes: vec![2],
    };
    let mut seeded = base_recipe();
    seeded.mesh_particles = true;
    seeded.mesh_update = Some(pool.clone());
    seeded.seeds = vec![ParticleSeed {
        pos: Vec3::ZERO,
        vel: Vec3::X,
        age: 0.0,
        life: 5.0,
        size: 1.0,
        radius: 1.0,
        generation: 0,
        rotation_axis: None,
        rotation_angle: None,
        rotation_speed: None,
    }];
    let sim = ParticleSim::new(seeded, Mat4::IDENTITY, PARTICLE_TRACE_SEED);
    assert_eq!(sim.particles.len(), 1, "saved pool snapshot is reproduced");
    assert_eq!(sim.trace()[0].size, 1.0, "sizes * radii is applied once");

    let mut filled = base_recipe();
    filled.mesh_particles = true;
    filled.mesh_update = Some(MeshUpdate {
        fill_pools_on_load: true,
        default_pool_size: 4,
        generation_pool_sizes: vec![4],
        ..pool
    });
    let mut sim = ParticleSim::new(filled, Mat4::IDENTITY, PARTICLE_TRACE_SEED);
    for step in 1..=60 {
        sim.step(1.0 / 60.0, step as f32 / 60.0);
    }
    assert!(sim.particles.is_empty(), "fill_pools_on_load is not a live seed");
    assert_eq!(sim.emitted, 0, "no emitter budget without a birth rate");
}
