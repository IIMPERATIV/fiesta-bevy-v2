//! Deterministic particle probe for NIF-P3.0.
//!
//! Usage:
//! `cargo run -p fiesta-runtime --example particle_probe -- <nif> <system> \
//!    [--steps N] [--dt S] [--seed N] [--fields]`
//!
//! The probe never opens a window. It loads the authored recipe, runs the
//! fixed-seed runtime stepper and writes the final per-particle state as CSV.

use std::collections::HashSet;
use std::path::PathBuf;

use bevy::prelude::Mat4;
use fiesta_runtime::nif_particles::{particle_field_statuses, particle_recipe};
use fiesta_runtime::nif_query::rot_z_up;
use fiesta_runtime::particle_sim::{ParticleSim, PARTICLE_TRACE_SEED};

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(nif_path) = args.next().map(PathBuf::from) else {
        eprintln!(
            "usage: particle_probe <nif> <system> [--steps N] [--dt S] [--seed N] [--fields]"
        );
        std::process::exit(2);
    };
    let Some(system_index) = args.next().and_then(|value| value.parse::<usize>().ok()) else {
        eprintln!("particle_probe: system index required");
        std::process::exit(2);
    };
    let mut steps = 60usize;
    let mut dt = 1.0 / 60.0;
    let mut seed = PARTICLE_TRACE_SEED;
    let mut fields = false;
    let mut recipe_dump = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--steps" => steps = args.next().and_then(|value| value.parse().ok()).unwrap_or(steps),
            "--dt" => dt = args.next().and_then(|value| value.parse().ok()).unwrap_or(dt),
            "--seed" => {
                seed = args
                    .next()
                    .and_then(|value| u32::from_str_radix(value.trim_start_matches("0x"), 16).ok())
                    .unwrap_or(seed)
            }
            "--fields" => fields = true,
            "--recipe" => recipe_dump = true,
            other => {
                eprintln!("particle_probe: unknown argument {other}");
                std::process::exit(2);
            }
        }
    }

    let data = match std::fs::read(&nif_path) {
        Ok(data) => data,
        Err(error) => {
            eprintln!("read {}: {error}", nif_path.display());
            std::process::exit(2);
        }
    };
    let nif = match fiesta_nif::parse(&data) {
        Ok(nif) => nif,
        Err(error) => {
            eprintln!("parse {}: {error}", nif_path.display());
            std::process::exit(2);
        }
    };
    if fields {
        for field in particle_field_statuses(&nif, system_index) {
            println!("{} {:?}", field.name, field.status);
        }
        return;
    }
    let Some(recipe) = particle_recipe(&nif, system_index) else {
        eprintln!("particle_probe: block {system_index} is not a particle system");
        std::process::exit(2);
    };
    if recipe_dump {
        eprintln!(
            "recipe: data={:?} seeds={} birth={:?} visibility={:?} active={:?} shape={:?} color={:?} world_space={}",
            recipe.data,
            recipe.seeds.len(),
            recipe.birth_rate,
            recipe.emitter_visibility,
            recipe.emitter_active,
            recipe.emitter.shape,
            recipe.base_color,
            recipe.world_space
        );
        eprintln!("gravity_modifier: {:?}", recipe.gravity_modifier);
        eprintln!(
            "color_track: {:?} fade_time={} grow_fade={:?}",
            recipe.color_track, recipe.fade_time, recipe.grow_fade
        );
        eprintln!(
            "emitter: {:?} gravity={:?} position_modifier={} colliders={:?} spawn_on_death={} die_on_collide={} update_clock={:?}",
            recipe.emitter,
            recipe.gravity,
            recipe.position_modifier,
            recipe.colliders,
            recipe.spawn_on_death,
            recipe.colliders.iter().any(|collider| collider.die_on_collide),
            recipe.update_clock
        );
        for (index, template) in
            fiesta_runtime::nif_particles::mesh_templates(&nif, &recipe)
                .iter()
                .enumerate()
        {
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for p in &template.positions {
                for axis in 0..3 {
                    min[axis] = min[axis].min(p[axis]);
                    max[axis] = max[axis].max(p[axis]);
                }
            }
            eprintln!(
                "template {index}: block={} verts={} min={min:?} max={max:?}",
                template.block,
                template.positions.len()
            );
        }
        return;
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
        * fiesta_runtime::nif_particles::particle_system_world(
            &nif,
            system_index,
            &worlds,
            &graph.parents,
        );
    let mut recipe = recipe;
    fiesta_runtime::nif_particles::rotate_world_forces(&mut recipe, rot_z_up());

    let mut sim = ParticleSim::new(recipe, world, seed);
    let mut time = 0.0f32;
    for _ in 0..steps {
        time += dt;
        sim.step(dt, time);
    }
    println!("index,px,py,pz,vx,vy,vz,age,life,size,r,g,b,a,axis_x,axis_y,axis_z,angle");
    for particle in sim.trace() {
        let p = particle.position;
        let v = particle.velocity;
        let a = particle.color;
        let axis = particle.rotation_axis;
        println!(
            "{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6}",
            particle.index,
            p.x,
            p.y,
            p.z,
            v.x,
            v.y,
            v.z,
            particle.age,
            particle.life,
            particle.size,
            a[0],
            a[1],
            a[2],
            a[3],
            axis.x,
            axis.y,
            axis.z,
            particle.rotation_angle
        );
    }
}
