//! NIF-P3.6 update-order and bounds traces.
//!
//! Fixed 60 Hz samples for the six LoginBackground systems named by the task.
//! Bounds are checked against the sampled particle positions, not a screenshot.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use bevy::prelude::Mat4;
use fiesta_runtime::nif_particles::{
    ColliderKind, mesh_template, particle_recipe, particle_system_world,
};
use fiesta_runtime::nif_query::rot_z_up;
use fiesta_runtime::particle_sim::{ParticleSim, ParticleTrace, PARTICLE_TRACE_SEED};

fn corpus_root() -> Option<PathBuf> {
    std::env::var("FIESTA_CLIENT_DIR")
        .ok()
        .map(PathBuf::from)
        .filter(|root| root.is_dir())
}

fn load(path: &Path) -> Option<fiesta_nif::Nif> {
    let data = std::fs::read(path).ok()?;
    fiesta_nif::parse(&data).ok()
}

fn sample(nif: &fiesta_nif::Nif, system: usize, time: f32) -> Vec<ParticleTrace> {
    let recipe = particle_recipe(nif, system).expect("particle recipe");
    let graph = fiesta_runtime::scene_graph::build_node_graph(nif);
    let mut worlds = vec![None; nif.blocks.len()];
    let mut vertex_modes = vec![None; nif.blocks.len()];
    fiesta_runtime::scene_build::collect_worlds(
        nif,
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
        * particle_system_world(nif, system, &worlds, &graph.parents);
    let mut sim = ParticleSim::new(recipe, world, PARTICLE_TRACE_SEED);
    let steps = (time * 60.0).round().max(0.0) as usize;
    let dt = 1.0 / 60.0;
    for step in 1..=steps {
        sim.step(dt, step as f32 * dt);
    }
    sim.trace()
}

fn sample_with_bounds(
    nif: &fiesta_nif::Nif,
    _path: &Path,
    system: usize,
    time: f32,
) -> (Vec<ParticleTrace>, Option<(bevy::prelude::Vec3, bevy::prelude::Vec3)>) {
    let recipe = particle_recipe(nif, system).expect("particle recipe");
    let graph = fiesta_runtime::scene_graph::build_node_graph(nif);
    let mut worlds = vec![None; nif.blocks.len()];
    let mut vertex_modes = vec![None; nif.blocks.len()];
    fiesta_runtime::scene_build::collect_worlds(
        nif,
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
        * particle_system_world(nif, system, &worlds, &graph.parents);
    let mut sim = ParticleSim::new(recipe, world, PARTICLE_TRACE_SEED);
    let steps = (time * 60.0).round().max(0.0) as usize;
    let dt = 1.0 / 60.0;
    for step in 1..=steps {
        sim.step(dt, step as f32 * dt);
    }
    eprintln!(
        "update trace system {system} t={time:.3} particles={} bounds={:?} clock={:?}",
        sim.particles.len(),
        sim.bounds,
        sim.recipe.update_clock
    );
    (sim.trace(), sim.bounds)
}

#[test]
fn leaf_planar_collision_keeps_tangential_travel() {
    let Some(root) = corpus_root() else {
        eprintln!("FIESTA_CLIENT_DIR unset: skipping leaf rolling trace");
        return;
    };
    let path = root.join("resmenu/account/LoginBackground.nif");
    let Some(nif) = load(&path) else {
        eprintln!("{} missing: skipping leaf rolling trace", path.display());
        return;
    };
    let recipe = particle_recipe(&nif, 830).expect("leaf recipe");
    assert_eq!(recipe.colliders.len(), 1, "leaf planar collider chain");
    let collider = &recipe.colliders[0];
    assert!((collider.bounce - 0.5).abs() < 1.0e-6, "authored bounce");
    match collider.kind {
        ColliderKind::Planar {
            half_width,
            half_height,
            ..
        } => {
            assert!((half_width - 568.3423).abs() < 0.01);
            assert!((half_height - 326.71103).abs() < 0.01);
        }
        _ => panic!("leaf collider must be planar"),
    }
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
        * particle_system_world(&nif, 830, &worlds, &graph.parents);
    let mut sim = ParticleSim::new(recipe, world, PARTICLE_TRACE_SEED);
    let mut first_contact: Option<(bevy::prelude::Vec3, u32)> = None;
    let mut first_contact_velocity_z = 0.0f32;
    let mut travel_after_contact = 0.0f32;
    let mut rolling_speed = 0.0f32;
    for step in 1..=3600 {
        let before = sim.contact_count;
        sim.step(1.0 / 60.0, step as f32 / 60.0);
        if sim.contact_count > before && first_contact.is_none() {
            if let Some(particle) = sim.particles.first() {
                first_contact = Some((particle.position, step));
                first_contact_velocity_z = particle.velocity.z;
            }
        }
        if let Some((position, _)) = first_contact {
            if let Some(particle) = sim.particles.first() {
                travel_after_contact = travel_after_contact.max(
                    (particle.position - position).length(),
                );
                rolling_speed = rolling_speed.max(particle.rotation_speed);
            }
        }
    }
    eprintln!(
        "leaf rolling contacts={} first={first_contact:?} vz_after={first_contact_velocity_z:.3} travel_after_contact={travel_after_contact:.3} rotation_speed={rolling_speed:.3} particles={}",
        sim.contact_count,
        sim.particles.len()
    );
    assert!(
        sim.contact_count >= 2,
        "leaf must contact the planar collider repeatedly"
    );
    assert!(
        first_contact_velocity_z > 0.0,
        "authored bounce must reverse the normal component"
    );
    assert!(
        travel_after_contact > 0.5,
        "leaf must keep moving tangentially after contact"
    );
    assert!(
        rolling_speed > 0.0,
        "contact must couple tangential speed to rotation"
    );
}

#[test]
fn leaf_mesh_template_carries_the_authored_alpha_test() {
    let Some(root) = corpus_root() else {
        eprintln!("FIESTA_CLIENT_DIR unset: skipping leaf material trace");
        return;
    };
    let path = root.join("resmenu/account/LoginBackground.nif");
    let Some(nif) = load(&path) else {
        eprintln!("{} missing: skipping leaf material trace", path.display());
        return;
    };
    let template = mesh_template(&nif, 849).expect("leaf mesh template");
    let alpha = template.render_state.alpha_test.expect("authored alpha test");
    assert_eq!(alpha.function, 6, "TEST_GREATER_EQUAL");
    assert!((alpha.reference - 150.0 / 255.0).abs() < 1.0e-6);
    assert!(!template.alpha_blend, "leaf uses a masked test, not blend");
    assert!(template.texture.is_some(), "leaf base texture");
    assert!(
        template
            .render_state
            .stencil
            .is_some_and(|stencil| !stencil.enabled),
        "leaf stencil is authored disabled"
    );
    eprintln!(
        "leaf template block={} alpha_fn={} ref={:.6} triangles={}",
        template.block,
        alpha.function,
        alpha.reference,
        template.indices.len() / 3
    );
}

#[test]
fn emitter_lifecycle_follows_the_authored_parent_world() {
    let Some(root) = corpus_root() else {
        eprintln!("FIESTA_CLIENT_DIR unset: skipping emitter lifecycle trace");
        return;
    };
    let path = root.join("resmenu/account/LoginBackground.nif");
    let Some(nif) = load(&path) else {
        eprintln!("{} missing: skipping emitter lifecycle trace", path.display());
        return;
    };
    let graph = fiesta_runtime::scene_graph::build_node_graph(&nif);
    let parents = graph.parents.clone();
    let animation = fiesta_runtime::scene_graph::build_node_animation(&nif, &path, graph)
        .expect("node animation");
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
    let static_worlds: Vec<Mat4> = worlds
        .into_iter()
        .map(|world| world.unwrap_or(Mat4::IDENTITY))
        .collect();
    let orient = Mat4::from_quat(rot_z_up());

    let make_sim = |system: usize| {
        let recipe = particle_recipe(&nif, system).expect("recipe");
        let world = orient * particle_system_world(&nif, system, &static_worlds, &parents);
        ParticleSim::new(recipe, world, PARTICLE_TRACE_SEED)
    };

    let mut feather = make_sim(1364);
    let mut feather_worlds = Vec::new();
    for step in 1..=1380 {
        let time = step as f32 / 60.0;
        let animated = animation.worlds(time);
        feather.set_world(
            orient * particle_system_world(&nif, 1364, &animated, &parents),
        );
        feather.step(1.0 / 60.0, time);
        for sample in [22.4f32, 22.5, 22.6, 23.0] {
            if (step as f32 / 60.0 - sample).abs() < 1.0e-3 {
                feather_worlds.push((time, feather.emitted, feather.particles.len()));
            }
        }
    }
    eprintln!("feather lifecycle {feather_worlds:?}");
    let at_224 = feather_worlds.iter().find(|(time, _, _)| (*time - 22.4).abs() < 0.01);
    let at_225 = feather_worlds.iter().find(|(time, _, _)| (*time - 22.5).abs() < 0.01);
    let at_226 = feather_worlds.iter().find(|(time, _, _)| (*time - 22.6).abs() < 0.01);
    let at_230 = feather_worlds.iter().find(|(time, _, _)| (*time - 23.0).abs() < 0.01);
    assert!(at_224.is_some_and(|(_, emitted, live)| *emitted > 0 && *live > 0));
    assert!(at_225.is_some());
    assert!(at_226.is_some_and(|(_, emitted, live)| *emitted == at_225.unwrap().1 && *live > 0));
    assert!(at_230.is_some_and(|(_, emitted, live)| *emitted == at_225.unwrap().1 && *live > 0));

    let mut sky = make_sim(1976);
    let initial_world = sky.world.transform_point3(bevy::prelude::Vec3::ZERO);
    for step in 1..=60 {
        let time = step as f32 / 60.0;
        let animated = animation.worlds(time);
        sky.set_world(orient * particle_system_world(&nif, 1976, &animated, &parents));
        sky.step(1.0 / 60.0, time);
    }
    assert!(!sky.particles.is_empty());
    let current_world = sky.world.transform_point3(bevy::prelude::Vec3::ZERO);
    assert!(
        (current_world - initial_world).length() > 1.0,
        "1976 parent world must move with its path"
    );
    let mut mesh_sky = make_sim(1908);
    for step in 1..=30 {
        let time = step as f32 / 60.0;
        let animated = animation.worlds(time);
        mesh_sky.set_world(
            orient * particle_system_world(&nif, 1908, &animated, &parents),
        );
        mesh_sky.step(1.0 / 60.0, time);
    }
    assert!(!mesh_sky.particles.is_empty());
}

#[test]
fn login_particle_update_traces_and_bounds() {
    let Some(root) = corpus_root() else {
        eprintln!("FIESTA_CLIENT_DIR unset: skipping update trace");
        return;
    };
    let path = root.join("resmenu/account/LoginBackground.nif");
    let Some(nif) = load(&path) else {
        eprintln!("{} missing: skipping update trace", path.display());
        return;
    };

    let cases = [
        (981usize, 0.5f32),
        (981, 5.0),
        (1183, 0.25),
        (830, 13.333),
        (1364, 22.5),
        (1364, 5.0),
        (1908, 0.5),
        (1976, 1.0),
        (830, 63.333),
        (981, 63.333),
        (1183, 63.333),
        (1364, 63.333),
        (1908, 63.333),
        (1976, 63.333),
    ];
    for (system, time) in cases {
        let (trace, bounds) = sample_with_bounds(&nif, &path, system, time);
        if let Some(bounds) = bounds {
            for particle in &trace {
                assert!(
                    particle.position.x >= bounds.0.x
                        && particle.position.y >= bounds.0.y
                        && particle.position.z >= bounds.0.z
                        && particle.position.x <= bounds.1.x
                        && particle.position.y <= bounds.1.y
                        && particle.position.z <= bounds.1.z,
                    "system {system} particle outside bounds at t={time}"
                );
            }
        }
    }

    assert!(!sample(&nif, 981, 0.5).is_empty());
    assert!(
        !sample(&nif, 981, 5.0).is_empty(),
        "981 visibility loops every second"
    );
    assert!(!sample(&nif, 1183, 0.25).is_empty());
    assert!(!sample(&nif, 830, 13.333).is_empty());
    assert!(!sample(&nif, 1364, 22.5).is_empty());
    assert!(sample(&nif, 1364, 5.0).is_empty());
    assert!(!sample(&nif, 1908, 0.5).is_empty());
    assert!(!sample(&nif, 1976, 1.0).is_empty());

    let first = sample(&nif, 1364, 22.5);
    let second = sample(&nif, 1364, 22.5);
    assert_eq!(first, second);
    let end_first = sample(&nif, 1364, 63.333);
    let end_second = sample(&nif, 1364, 63.333);
    assert_eq!(end_first, end_second);
}
