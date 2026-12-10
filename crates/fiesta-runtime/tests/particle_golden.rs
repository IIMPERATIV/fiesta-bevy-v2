//! Golden traces for the P3.0 deterministic particle probe.
//!
//! `ParticleSim` is also the live menu stepper (`ParticleSim::step_with`);
//! these traces therefore pin the path the player sees, not a dead probe.
//! The NIF files stay in the client corpus; the trace text is checked in.
//! Set `FIESTA_CLIENT_DIR` to run the comparison; without a corpus the test
//! skips, matching the other real-fixture tests in this workspace.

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

fn run_trace(path: &Path, system: usize, steps: usize, dt: f32) -> Option<Vec<ParticleTrace>> {
    let data = std::fs::read(path).ok()?;
    let nif = fiesta_nif::parse(&data).ok()?;
    let mut recipe = particle_recipe(&nif, system)?;
    fiesta_runtime::nif_particles::rotate_world_forces(&mut recipe, rot_z_up());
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
    let mut time = 0.0f32;
    for _ in 0..steps {
        time += dt;
        sim.step(dt, time);
    }
    Some(sim.trace())
}

fn golden(name: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden/particles")
            .join(name),
    )
    .unwrap_or_else(|error| panic!("read golden {name}: {error}"))
}

fn compare(name: &str, actual: &[ParticleTrace], tolerance: f32) {
    let text = golden(name);
    let mut lines = text.lines();
    assert!(
        lines.next().is_some_and(|line| line.starts_with("index,")),
        "{name}: missing CSV header"
    );
    let mut expected = Vec::new();
    for line in lines.filter(|line| !line.trim().is_empty()) {
        let columns: Vec<f32> = line
            .split(',')
            .skip(1)
            .map(|value| value.parse().expect("golden float"))
            .collect();
        assert_eq!(columns.len(), 17, "{name}: column count");
        expected.push(columns);
    }
    assert_eq!(actual.len(), expected.len(), "{name}: particle count");
    for (particle, expected) in actual.iter().zip(expected) {
        let values = [
            particle.position.x,
            particle.position.y,
            particle.position.z,
            particle.velocity.x,
            particle.velocity.y,
            particle.velocity.z,
            particle.age,
            particle.life,
            particle.size,
            particle.color[0],
            particle.color[1],
            particle.color[2],
            particle.color[3],
            particle.rotation_axis.x,
            particle.rotation_axis.y,
            particle.rotation_axis.z,
            particle.rotation_angle,
        ];
        for (column, (actual, expected)) in values.iter().zip(expected).enumerate() {
            assert!(
                (actual - expected).abs() <= tolerance,
                "{name}: particle {} column {column}: {actual} != {expected}",
                particle.index
            );
        }
    }
}

fn write_golden(path: &Path, system: usize, steps: usize, dt: f32, name: &str) {
    let actual = run_trace(path, system, steps, dt).expect("fixture trace");
    let mut out = String::from(
        "index,px,py,pz,vx,vy,vz,age,life,size,r,g,b,a,axis_x,axis_y,axis_z,angle\n",
    );
    for particle in &actual {
        out.push_str(&particle.index.to_string());
        for value in [
            particle.position.x,
            particle.position.y,
            particle.position.z,
            particle.velocity.x,
            particle.velocity.y,
            particle.velocity.z,
            particle.age,
            particle.life,
            particle.size,
            particle.color[0],
            particle.color[1],
            particle.color[2],
            particle.color[3],
            particle.rotation_axis.x,
            particle.rotation_axis.y,
            particle.rotation_axis.z,
            particle.rotation_angle,
        ] {
            out.push_str(&format!(",{value:.6}"));
        }
        out.push('\n');
    }
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/particles")
        .join(name);
    std::fs::write(&target, out).unwrap();
    println!("wrote {}", target.display());
}

#[test]
#[ignore = "regenerates the checked-in golden traces"]
fn regenerate_particle_goldens() {
    let root = corpus_root().expect("FIESTA_CLIENT_DIR");
    write_golden(
        &root.join("resmenu/account/LoginBackground.nif"),
        981,
        60,
        1.0 / 60.0,
        "login_981_60.csv",
    );
    write_golden(
        &root.join("reseffect/PrdctSucc.nif"),
        32,
        10,
        1.0 / 60.0,
        "prdctsucc_32_10.csv",
    );
}

#[test]
fn login_particle_golden_trace_is_stable() {    let Some(root) = corpus_root() else {
        eprintln!("FIESTA_CLIENT_DIR unset: skipping particle golden trace");
        return;
    };
    let path = root.join("resmenu/account/LoginBackground.nif");
    let Some(actual) = run_trace(&path, 981, 60, 1.0 / 60.0) else {
        eprintln!("{} missing: skipping particle golden trace", path.display());
        return;
    };
    compare("login_981_60.csv", &actual, 1.0e-4);
}

#[test]
fn particle_probe_is_deterministic_for_a_fixed_seed() {
    let Some(root) = corpus_root() else {
        eprintln!("FIESTA_CLIENT_DIR unset: skipping particle determinism test");
        return;
    };
    let path = root.join("resmenu/account/LoginBackground.nif");
    let Some(first) = run_trace(&path, 981, 60, 1.0 / 60.0) else {
        eprintln!("{} missing: skipping particle determinism test", path.display());
        return;
    };
    let second = run_trace(&path, 981, 60, 1.0 / 60.0).expect("same fixture");
    assert_eq!(first, second);
}

#[test]
fn effect_particle_golden_trace_is_stable() {
    let Some(root) = corpus_root() else {
        eprintln!("FIESTA_CLIENT_DIR unset: skipping particle golden trace");
        return;
    };
    let path = root.join("reseffect/PrdctSucc.nif");
    let Some(actual) = run_trace(&path, 32, 10, 1.0 / 60.0) else {
        eprintln!("{} missing: skipping particle golden trace", path.display());
        return;
    };
    compare("prdctsucc_32_10.csv", &actual, 1.0e-4);
}
