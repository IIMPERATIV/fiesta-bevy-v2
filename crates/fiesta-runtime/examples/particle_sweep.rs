//! Corpus sweep for NIF-P3.10.
//!
//! Discovers every `NiParticleSystem` / `NiMeshParticleSystem` by block type,
//! runs the deterministic P3.0 stepper on each recipe and writes a generic
//! coverage report. The sweep never selects a system by block index or node
//! name; indices are only used to iterate the parsed block table.
//!
//! Usage:
//! `cargo run -p fiesta-runtime --example particle_sweep -- \
//!    --corpus COMPACT <dir> --corpus LEGACY <dir> --report <md>`

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use bevy::prelude::{Mat4, Vec3};
use fiesta_runtime::nif_particles::{
    ColliderKind, ParticleRecipe, ParticleShape, mesh_templates, particle_recipe,
    particle_system_world,
};
use fiesta_runtime::nif_query::rot_z_up;
use fiesta_runtime::particle_sim::{ParticleSim, ParticleTrace, PARTICLE_TRACE_SEED};

#[derive(Default)]
struct Counts {
    files: usize,
    parse_failed: usize,
    systems: usize,
    probed: usize,
    skipped: usize,
    errors: usize,
    empty: usize,
    bounds_failures: usize,
    non_finite: usize,
    trace_hash: u64,
    emitter: BTreeMap<&'static str, usize>,
    modifiers: BTreeMap<&'static str, usize>,
    controllers: BTreeMap<&'static str, usize>,
    colliders: BTreeMap<&'static str, usize>,
    mesh_alpha: BTreeMap<String, usize>,
    mesh_cull: BTreeMap<String, usize>,
    mesh_pool: BTreeMap<&'static str, usize>,
    box_probed: usize,
    box_skipped: usize,
    box_errors: usize,
    box_object: usize,
    box_trace_hash: u64,
    box_extents: BTreeMap<&'static str, usize>,
    skips: BTreeMap<&'static str, usize>,
    skip_detail: Vec<String>,
    budget_detail: Vec<String>,
    errors_detail: Vec<String>,
}

fn main() {
    let mut corpora = Vec::new();
    let mut report = PathBuf::from("docs/generated/PARTICLE_SWEEP.md");
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--corpus" => {
                let Some(label) = args.next() else {
                    fail("--corpus needs a label");
                };
                let Some(root) = args.next() else {
                    fail("--corpus needs a directory");
                };
                corpora.push((label, PathBuf::from(root)));
            }
            "--report" => {
                if let Some(path) = args.next() {
                    report = PathBuf::from(path);
                }
            }
            other => fail(&format!("unknown argument {other}")),
        }
    }
    if corpora.is_empty() {
        fail("at least one --corpus LABEL DIR is required");
    }

    let mut results = Vec::new();
    for (label, root) in corpora {
        if !root.is_dir() {
            fail(&format!("corpus root missing: {}", root.display()));
        }
        results.push((label, sweep(&root)));
    }

    let output = render(&results);
    if let Some(parent) = report.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(error) = std::fs::write(&report, &output) {
        fail(&format!("write {}: {error}", report.display()));
    }
    println!("particle sweep: {}", report.display());
    for (label, counts) in &results {
        println!(
            "{label}: files={} systems={} probed={} skipped={} errors={}",
            counts.files, counts.systems, counts.probed, counts.skipped, counts.errors
        );
        if counts.errors > 0 {
            std::process::exit(1);
        }
    }
}

fn fail(message: &str) -> ! {
    eprintln!("particle_sweep: {message}");
    std::process::exit(2);
}

fn walk(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, files);
        } else if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("nif"))
        {
            files.push(path);
        }
    }
}

fn system_modifiers(
    nif: &fiesta_nif::Nif,
    system: &fiesta_nif::ParticleSystem,
) -> Vec<&'static str> {
    let mut modifiers = Vec::new();
    for &modifier in &system.modifiers {
        if let Some(block) = nif.blocks.get(modifier as usize) {
            modifiers.push(block.type_name());
        }
    }
    modifiers
}

fn recipe_controllers(recipe: &ParticleRecipe) -> Vec<&'static str> {
    let mut controllers = Vec::new();
    if recipe.birth_rate.keys.iter().any(|key| key.value > 0.0) {
        controllers.push("NiPSysEmitterCtlr.birth");
    }
    if recipe.emitter_visibility.is_some() {
        controllers.push("NiPSysEmitterCtlr.visibility");
    }
    if recipe.emitter_active.is_some() {
        controllers.push("NiPSysEmitterCtlr.active");
    }
    for (present, name) in [
        (recipe.emitter_speed.is_some(), "NiPSysEmitterSpeedCtlr"),
        (
            recipe.emitter_initial_radius.is_some(),
            "NiPSysEmitterInitialRadiusCtlr",
        ),
        (
            recipe.emitter_life_span.is_some(),
            "NiPSysEmitterLifeSpanCtlr",
        ),
        (
            recipe.emitter_declination_var.is_some(),
            "NiPSysEmitterDeclinationVarCtlr",
        ),
        (
            recipe.emitter_planar_angle_var.is_some(),
            "NiPSysEmitterPlanarAngleVarCtlr",
        ),
        (
            recipe.gravity_strength_track.is_some(),
            "NiPSysGravityStrengthCtlr",
        ),
        (
            recipe.initial_rot_angle.is_some(),
            "NiPSysInitialRotAngleCtlr",
        ),
        (
            recipe.initial_rot_speed.is_some(),
            "NiPSysInitialRotSpeedCtlr",
        ),
        (recipe.gravity_active.is_some(), "NiPSysModifierActiveCtlr"),
        (recipe.reset_on_loop.is_some(), "NiPSysResetOnLoopCtlr"),
        (recipe.update_clock.is_some(), "NiPSysUpdateCtlr"),
    ] {
        if present {
            controllers.push(name);
        }
    }
    controllers
}

fn box_extent_family(shape: ParticleShape) -> &'static str {
    let ParticleShape::Box {
        width,
        height,
        depth,
    } = shape
    else {
        return "none";
    };
    let (x, y, z) = (width.abs() > 1.0e-4, height.abs() > 1.0e-4, depth.abs() > 1.0e-4);
    match (x, y, z) {
        (false, false, false) => "zero",
        (true, false, false) => "x",
        (false, true, false) => "y",
        (false, false, true) => "z",
        (true, true, false) => "xy-plane",
        (true, false, true) => "xz-plane",
        (false, true, true) => "yz-plane",
        (true, true, true) => "full",
    }
}

fn emitter_family(recipe: &ParticleRecipe) -> &'static str {
    if recipe.mesh_emitter.is_some() {
        return "mesh";
    }
    match recipe.emitter.shape {
        ParticleShape::Box { .. } => "box",
        ParticleShape::Sphere { .. } => "sphere",
        ParticleShape::Cylinder { .. } => "cylinder",
        ParticleShape::Point => "point",
    }
}

fn run_trace(
    nif: &fiesta_nif::Nif,
    system_index: usize,
    recipe: ParticleRecipe,
    worlds: &[Mat4],
    parents: &[Option<usize>],
    time: f32,
) -> Option<(Vec<ParticleTrace>, Option<(Vec3, Vec3)>)> {
    let world = Mat4::from_quat(rot_z_up())
        * particle_system_world(nif, system_index, worlds, parents);
    let mut sim = ParticleSim::new(recipe, world, PARTICLE_TRACE_SEED);
    let steps = (time * 60.0).round() as usize;
    for step in 1..=steps {
        sim.step(1.0 / 60.0, step as f32 / 60.0);
    }
    Some((sim.trace(), sim.bounds))
}

fn birth_budget(recipe: &ParticleRecipe) -> f32 {
    let mut budget = 0.0;
    for step in 1..=3800 {
        let end = step as f32 / 60.0;
        let start = end - 1.0 / 60.0;
        let midpoint = end - 1.0 / 120.0;
        let visibility = recipe
            .emitter_visibility
            .as_ref()
            .map_or(1.0, |track| track.active_fraction(start, end));
        let modifier_active = recipe
            .emitter_active
            .as_ref()
            .map_or(1.0, |track| track.active_fraction(start, end));
        let active = visibility.min(modifier_active);
        if active > 0.0 {
            budget += recipe.birth_rate.eval(midpoint).max(0.0) * active / 60.0;
        }
    }
    budget
}

fn run_birth_trace(
    nif: &fiesta_nif::Nif,
    system_index: usize,
    recipe: ParticleRecipe,
    worlds: &[Mat4],
    parents: &[Option<usize>],
) -> Option<(Vec<ParticleTrace>, Option<(Vec3, Vec3)>, f32)> {
    let world = Mat4::from_quat(rot_z_up())
        * particle_system_world(nif, system_index, worlds, parents);
    let mut sim = ParticleSim::new(recipe, world, PARTICLE_TRACE_SEED);
    // Start at the clip origin and run one full authored clip (63.333 s at
    // 60 Hz). Starting at the peak birth key would skip the earlier stable
    // emission window; a low authored birth rate (for example 4/min) needs the
    // whole clip before the accumulator reaches its first particle.
    for step in 1..=3800 {
        let time = step as f32 / 60.0;
        sim.step(1.0 / 60.0, time);
        if !sim.particles.is_empty() {
            return Some((sim.trace(), sim.bounds, time));
        }
    }
    Some((sim.trace(), sim.bounds, 3800.0 / 60.0))
}

fn trace_hash(trace: &[ParticleTrace]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    let mut mix = |value: f32| {
        hash ^= value.to_bits() as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    };
    for particle in trace {
        mix(particle.position.x);
        mix(particle.position.y);
        mix(particle.position.z);
        mix(particle.velocity.x);
        mix(particle.velocity.y);
        mix(particle.velocity.z);
        mix(particle.age);
        mix(particle.life);
        mix(particle.size);
        mix(particle.rotation_angle);
    }
    hash
}

fn sweep(root: &Path) -> Counts {
    let mut counts = Counts::default();
    let mut files = Vec::new();
    walk(root, &mut files);
    files.sort();
    counts.files = files.len();
    for path in files {
        // Relative paths keep the generated report identical across machines.
        let relative = path.strip_prefix(root).unwrap_or(&path);
        let Ok(data) = std::fs::read(&path) else {
            counts.parse_failed += 1;
            counts.errors += 1;
            counts.errors_detail.push(format!("{}: read failed", relative.display()));
            continue;
        };
        let Ok(nif) = fiesta_nif::parse(&data) else {
            counts.parse_failed += 1;
            counts.errors += 1;
            counts.errors_detail.push(format!("{}: parse failed", relative.display()));
            continue;
        };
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
        for (index, block) in nif.blocks.iter().enumerate() {
            let fiesta_nif::Block::ParticleSystem(system) = block else {
                continue;
            };
            counts.systems += 1;
            let Some(recipe) = particle_recipe(&nif, index) else {
                counts.skipped += 1;
                *counts.skips.entry("recipe-missing").or_default() += 1;
                counts
                    .skip_detail
                    .push(format!("{}: system {index} recipe missing", relative.display()));
                continue;
            };
            let family = emitter_family(&recipe);
            let is_box = family == "box";
            *counts.emitter.entry(family).or_default() += 1;
            if family == "box" {
                *counts
                    .box_extents
                    .entry(box_extent_family(recipe.emitter.shape))
                    .or_default() += 1;
                if recipe.emitter.object != Mat4::IDENTITY {
                    counts.box_object += 1;
                }
            }
            let modifiers = system_modifiers(&nif, system);
            for modifier in modifiers {
                *counts.modifiers.entry(modifier).or_default() += 1;
            }
            for controller in recipe_controllers(&recipe) {
                *counts.controllers.entry(controller).or_default() += 1;
            }
            for collider in &recipe.colliders {
                let kind = match collider.kind {
                    ColliderKind::Planar { .. } => "planar",
                    ColliderKind::Spherical { .. } => "spherical",
                };
                *counts.colliders.entry(kind).or_default() += 1;
            }
            if recipe.mesh_particles {
                for template in mesh_templates(&nif, &recipe) {
                    let alpha = template
                        .render_state
                        .alpha_test
                        .map(|test| {
                            format!(
                                "fn{}@{:.0}",
                                test.function,
                                test.reference * 255.0
                            )
                        })
                        .unwrap_or_else(|| "none".to_string());
                    *counts.mesh_alpha.entry(alpha).or_default() += 1;
                    let cull = match template.render_state.stencil {
                        Some(stencil) if stencil.enabled => {
                            format!("draw{}", stencil.draw_mode)
                        }
                        _ => "none".to_string(),
                    };
                    *counts.mesh_cull.entry(cull).or_default() += 1;
                }
            }
            // Pool/data fields: count authored values for every mesh system.
            // The fill flag is classified; it is not a live-particle seed.
            if let Some(mesh) = &recipe.mesh_update {
                *counts.mesh_pool.entry("mesh_psys_data").or_default() += 1;
                *counts
                    .mesh_pool
                    .entry(if mesh.fill_pools_on_load {
                        "fill_pools_on_load=true"
                    } else {
                        "fill_pools_on_load=false"
                    })
                    .or_default() += 1;
                *counts
                    .mesh_pool
                    .entry(if mesh.default_pool_size > 0 {
                        "default_pool_size>0"
                    } else {
                        "default_pool_size=0"
                    })
                    .or_default() += 1;
                *counts
                    .mesh_pool
                    .entry(if mesh.generation_pool_sizes.is_empty() {
                        "generation_pool_sizes=0"
                    } else {
                        "generation_pool_sizes>0"
                    })
                    .or_default() += 1;
            }
            *counts
                .mesh_pool
                .entry(if recipe.data.active > 0 {
                    "num_active>0"
                } else {
                    "num_active=0"
                })
                .or_default() += 1;
            *counts
                .mesh_pool
                .entry(if recipe.data.num_added_particles > 0 {
                    "num_added_particles>0"
                } else {
                    "num_added_particles=0"
                })
                .or_default() += 1;
            *counts
                .mesh_pool
                .entry(if recipe.data.added_particles_base > 0 {
                    "added_particles_base>0"
                } else {
                    "added_particles_base=0"
                })
                .or_default() += 1;

            let has_source = !recipe.seeds.is_empty()
                || recipe.birth_rate.keys.iter().any(|key| key.value > 0.0);
            if !has_source {
                counts.skipped += 1;
                if is_box {
                    counts.box_skipped += 1;
                }
                *counts.skips.entry("no-emitter").or_default() += 1;
                counts.skip_detail.push(format!(
                    "{}: system {index} no seeds and zero birth rate",
                    relative.display()
                ));
                continue;
            }
            let budget = birth_budget(&recipe);
            let birth_tracks = format!(
                "birth={:?} visibility={:?} active={:?} base_active={}",
                recipe.birth_rate,
                recipe.emitter_visibility,
                recipe.emitter_active,
                recipe.emitter_base_active
            );
            let (trace, bounds, probe_time) = if !recipe.seeds.is_empty() {
                let Some((trace, bounds)) = run_trace(
                    &nif,
                    index,
                    recipe,
                    &worlds,
                    &graph.parents,
                    0.0,
                ) else {
                    counts.errors += 1;
                    if is_box {
                        counts.box_errors += 1;
                    }
                    continue;
                };
                (trace, bounds, 0.0)
            } else if budget > 0.0 {
                let Some((trace, bounds, time)) =
                    run_birth_trace(&nif, index, recipe, &worlds, &graph.parents)
                else {
                    counts.errors += 1;
                    if is_box {
                        counts.box_errors += 1;
                    }
                    continue;
                };
                (trace, bounds, time)
            } else {
                counts.skipped += 1;
                if is_box {
                    counts.box_skipped += 1;
                }
                *counts.skips.entry("emitter-never-visible").or_default() += 1;
                counts.skip_detail.push(format!(
                    "{}: system {index} {family} never visible with a positive birth rate",
                    relative.display()
                ));
                continue;
            };
            if trace.is_empty() {
                if budget < 1.0 {
                    // The authored rate is positive but the visible window is
                    // shorter than one whole particle over the clip. No engine
                    // can emit here; this is a typed skip, not a silent empty.
                    counts.skipped += 1;
                    if is_box {
                        counts.box_skipped += 1;
                    }
                    *counts.skips.entry("birth-budget-below-one").or_default() += 1;
                    counts.budget_detail.push(format!(
                        "reference=CLIENT_SPAWN_RULE_UNPROVEN {}: system {index} {family} budget={budget:.6} probe={probe_time:.3}s {birth_tracks}",
                        relative.display()
                    ));
                } else {
                    counts.empty += 1;
                    counts.errors += 1;
                    if is_box {
                        counts.box_errors += 1;
                    }
                    counts.errors_detail.push(format!(
                        "{}: system {index} {family} empty after a full clip at {probe_time:.3}s (budget {budget:.3})",
                        relative.display()
                    ));
                }
                continue;
            }
            counts.probed += 1;
            if is_box {
                counts.box_probed += 1;
                counts.box_trace_hash ^= trace_hash(&trace);
            }
            for particle in &trace {
                if !particle.position.is_finite()
                    || !particle.velocity.is_finite()
                    || !particle.age.is_finite()
                    || !particle.life.is_finite()
                    || !particle.size.is_finite()
                {
                    counts.non_finite += 1;
                    counts.errors += 1;
                    break;
                }
                if let Some((min, max)) = bounds {
                    if particle.position.x < min.x
                        || particle.position.y < min.y
                        || particle.position.z < min.z
                        || particle.position.x > max.x
                        || particle.position.y > max.y
                        || particle.position.z > max.z
                    {
                        counts.bounds_failures += 1;
                        counts.errors += 1;
                        break;
                    }
                }
            }
            counts.trace_hash ^= trace_hash(&trace);
        }
    }
    counts
}

fn table<K: Ord + std::fmt::Display>(
    out: &mut String,
    title: &str,
    map: &BTreeMap<K, usize>,
) {
    out.push_str(&format!("### {title}\n\n| Family | Count |\n|---|---:|\n"));
    for (name, count) in map {
        out.push_str(&format!("| `{name}` | {count} |\n"));
    }
    out.push('\n');
}

fn render(results: &[(String, Counts)]) -> String {
    let mut out = String::from(
        "# Particle corpus sweep\n\nGenerated by `cargo run -p fiesta-runtime --example particle_sweep`. Do not edit by hand.\n\nEvery `NiParticleSystem` / `NiMeshParticleSystem` is discovered by block type. Seeded systems are traced at t=0; birth-rate systems run the authored 63.333 s clip at fixed 60 Hz steps and report the first live particle. A positive birth rate whose authored visible budget is below one particle per clip is listed under `birth-budget-below-one` with its birth, visibility, active and cycle tracks. The original client spawn-on-activation rule is unproven (no capture); those entries are reference gaps, not `verified-no-particle`. The runtime uses one accumulator rule for every system and does not seed or spawn at activation.\n\nMesh pool fields are classified `Partial` (P3.16): `default_pool_size` and `generation_pool_sizes` are pool capacity, `fill_pools_on_load` is mesh-clone allocation with no located live-particle consumer, and `num_added_particles` / `added_particles_base` are runtime spawn bookkeeping. None of them seeds a live particle; `num_active` is the saved snapshot count.\n\n",
    );
    out.push_str("| Corpus | Files | Parse failed | Systems | Probed | Skipped | Errors | Empty traces | Non-finite | Bounds failures | Trace hash |\n");
    out.push_str("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|\n");
    for (label, counts) in results {
        out.push_str(&format!(
            "| {label} | {} | {} | {} | {} | {} | {} | {} | {} | {} | `{:016x}` |\n",
            counts.files,
            counts.parse_failed,
            counts.systems,
            counts.probed,
            counts.skipped,
            counts.errors,
            counts.empty,
            counts.non_finite,
            counts.bounds_failures,
            counts.trace_hash
        ));
    }
    out.push('\n');
    for (label, counts) in results {
        out.push_str(&format!("## {label}\n\n"));
        table(&mut out, "Emitters", &counts.emitter);
        out.push_str("### Box emitter coverage\n\n| Metric | Count |\n|---|---:|\n");
        out.push_str(&format!("| probed | {} |\n", counts.box_probed));
        out.push_str(&format!("| typed skips | {} |\n", counts.box_skipped));
        out.push_str(&format!("| errors | {} |\n", counts.box_errors));
        out.push_str(&format!("| resolved emitter objects | {} |\n", counts.box_object));
        out.push_str(&format!(
            "| trace hash | `{:016x}` |\n\n",
            counts.box_trace_hash
        ));
        table(&mut out, "Box extent distributions", &counts.box_extents);
        table(&mut out, "Modifiers", &counts.modifiers);
        table(&mut out, "Controllers", &counts.controllers);
        table(&mut out, "Colliders", &counts.colliders);
        table(&mut out, "Mesh template alpha tests", &counts.mesh_alpha);
        table(&mut out, "Mesh template cull state", &counts.mesh_cull);
        table(&mut out, "Mesh pool and NiPSysData fields (P3.16)", &counts.mesh_pool);
        if !counts.skips.is_empty() {
            table(&mut out, "Typed skips", &counts.skips);
        }
        if !counts.budget_detail.is_empty() {
            out.push_str("### Birth-budget-below-one reference (client spawn rule unproven)\n\n");
            for line in counts.budget_detail.iter().take(20) {
                out.push_str(&format!("- {line}\n"));
            }
            if counts.budget_detail.len() > 20 {
                out.push_str(&format!("- ... {} more\n", counts.budget_detail.len() - 20));
            }
            out.push('\n');
        }
        if !counts.skip_detail.is_empty() {
            out.push_str("### Typed skip detail\n\n");
            for skip in counts.skip_detail.iter().take(40) {
                out.push_str(&format!("- {skip}\n"));
            }
            if counts.skip_detail.len() > 40 {
                out.push_str(&format!("- ... {} more\n", counts.skip_detail.len() - 40));
            }
            out.push('\n');
        }
        if !counts.errors_detail.is_empty() {
            out.push_str("### Errors\n\n");
            for error in counts.errors_detail.iter().take(40) {
                out.push_str(&format!("- {error}\n"));
            }
            if counts.errors_detail.len() > 40 {
                out.push_str(&format!(
                    "- ... {} more\n",
                    counts.errors_detail.len() - 40
                ));
            }
            out.push('\n');
        }
    }
    out
}
