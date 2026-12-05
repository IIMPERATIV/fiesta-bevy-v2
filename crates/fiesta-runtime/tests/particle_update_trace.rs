//! NIF-P3.6 update-order and bounds traces.
//!
//! Fixed 60 Hz samples for the six LoginBackground systems named by the task.
//! Bounds are checked against the sampled particle positions, not a screenshot.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use bevy::prelude::Mat4;
use fiesta_runtime::nif_particles::{particle_recipe, particle_system_world};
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
