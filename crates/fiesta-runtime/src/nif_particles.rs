//! Particle data extraction from NIF scenes (F3.15).
//!
//! `NiParticleSystem` blocks and their modifiers are file data: emitter
//! parameters, gravity, grow/fade time, colour keys and the authored initial
//! particles. The simulation and the rendering stay in the game; this module
//! only reads the authored values so no scene code matches blocks.

use bevy::prelude::{Mat4, Vec3};
use fiesta_nif::{Block, Nif};

use crate::map_animation::ColorTrack;

/// Authored emitter parameters from `NiPSysBoxEmitter`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ParticleEmitter {
    pub speed: f32,
    pub speed_var: f32,
    pub declination: f32,
    pub declination_var: f32,
    pub planar_angle: f32,
    pub planar_angle_var: f32,
    pub initial_radius: f32,
    pub radius_var: f32,
    pub life: f32,
    pub life_var: f32,
    pub box_width: f32,
    pub box_height: f32,
    pub box_depth: f32,
}

/// One initial particle as authored in the system data.
#[derive(Clone, Copy, Debug)]
pub struct ParticleSeed {
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: f32,
}

/// Everything one particle system needs before the first frame.
#[derive(Clone, Debug)]
pub struct ParticleRecipe {
    pub seeds: Vec<ParticleSeed>,
    pub emitter: ParticleEmitter,
    pub gravity: Vec3,
    pub gravity_strength: f32,
    pub fade_time: f32,
    /// Authored `NiPSysColorModifier` curve, keyed by particle age.
    pub color_track: Option<ColorTrack>,
    /// `NiParticleSystem.world_space`: particles are authored in world space.
    pub world_space: bool,
    /// `NiPSysEmitterCtlr` birth rate (particles per second). Zero means the
    /// system only has its authored seed particles.
    pub birth_rate: f32,
    /// First authored vertex colour, RGBA. White when the system has none.
    pub base_color: [f32; 4],
}

fn block_ref(nif: &Nif, index: i32) -> Option<&Block> {
    if index < 0 {
        None
    } else {
        nif.blocks.get(index as usize)
    }
}

/// Reads one particle system. `None` when the index is not a particle system
/// or its `PSysData` block is missing, so the caller skips the placement.
pub fn particle_recipe(nif: &Nif, system_index: usize) -> Option<ParticleRecipe> {
    let Some(Block::ParticleSystem(system)) = nif.blocks.get(system_index) else {
        return None;
    };
    let Some(Block::PSysData(data)) = block_ref(nif, system.geom.data) else {
        return None;
    };
    if std::env::var_os("MENU_TRACE_PARTICLES").is_some() {
        let types: Vec<&str> = system
            .modifiers
            .iter()
            .map(|&m| {
                if m >= 0 {
                    nif.blocks
                        .get(m as usize)
                        .map(|b| b.type_name())
                        .unwrap_or("?")
                } else {
                    "-"
                }
            })
            .collect();
        println!("particle system {system_index} modifiers: {types:?}");
    }

    let mut emitter = ParticleEmitter {
        life: 1.0,
        ..Default::default()
    };
    let mut gravity = Vec3::ZERO;
    let mut gravity_strength = 0.0;
    let mut fade_time = 0.0;
    let mut color_track = None;
    let mut birth_rate = 0.0;

    for &modifier in &system.modifiers {
        match block_ref(nif, modifier) {
            Some(Block::PSysBoxEmitter(box_emitter)) => {
                emitter.speed = box_emitter.base.base.speed;
                emitter.speed_var = box_emitter.base.base.speed_variation;
                emitter.declination = box_emitter.base.base.declination;
                emitter.declination_var = box_emitter.base.base.declination_variation;
                emitter.planar_angle = box_emitter.base.base.planar_angle;
                emitter.planar_angle_var = box_emitter.base.base.planar_angle_variation;
                emitter.initial_radius = box_emitter.base.base.initial_radius;
                emitter.radius_var = box_emitter.base.base.radius_variation;
                emitter.life = box_emitter.base.base.life_span;
                emitter.life_var = box_emitter.base.base.life_span_variation;
                emitter.box_width = box_emitter.width;
                emitter.box_height = box_emitter.height;
                emitter.box_depth = box_emitter.depth;
            }
            Some(Block::PSysGravityModifier(gravity_mod)) => {
                gravity = Vec3::new(
                    gravity_mod.gravity_axis.x,
                    gravity_mod.gravity_axis.y,
                    gravity_mod.gravity_axis.z,
                );
                gravity_strength = gravity_mod.strength;
            }
            Some(Block::PSysGrowFadeModifier(grow_fade)) => {
                fade_time = grow_fade.fade_time;
            }
            Some(Block::PSysEmitterCtlr(controller)) => {
                if let Some(Block::FloatInterpolator(interpolator)) =
                    block_ref(nif, controller.interpolator)
                {
                    birth_rate = interpolator.value;
                    if let Some(Block::FloatData(data)) = block_ref(nif, interpolator.data) {
                        if let Some(key) = data.keys.first() {
                            birth_rate = key.value;
                        }
                    }
                }
            }
            Some(Block::PSysRotationModifier(_)) => {}
            Some(Block::PSysColorModifier(color_mod)) => {
                if let Some(Block::ColorData(color_data)) = block_ref(nif, color_mod.data) {
                    color_track = ColorTrack::from_color_data(color_data);
                }
            }
            _ => {}
        }
    }

    // Birth rate is a separate `NiPSysEmitterCtlr` controller targeting the
    // system, not a modifier in `ParticleSystem::modifiers`.
    for (index, block) in nif.blocks.iter().enumerate() {
        if let Block::PSysEmitterCtlr(controller) = block {
            if controller.base.target != system_index as i32 {
                continue;
            }
            if let Some(Block::FloatInterpolator(interpolator)) =
                block_ref(nif, controller.interpolator)
            {
                birth_rate = interpolator.value;
                if let Some(Block::FloatData(data)) = block_ref(nif, interpolator.data) {
                    if let Some(key) = data.keys.first() {
                        birth_rate = key.value;
                    }
                }
            }
            let _ = index;
        }
    }

    let count = data.geom.vertices.len().max(1);
    let mut seeds = Vec::with_capacity(count);
    for i in 0..count {
        let pos = data
            .geom
            .vertices
            .get(i)
            .map(|v| Vec3::new(v.x, v.y, v.z))
            .unwrap_or(Vec3::ZERO);
        let info = data.particle_info.get(i);
        let vel = info
            .map(|info| Vec3::new(info.velocity.x, info.velocity.y, info.velocity.z))
            .unwrap_or(Vec3::ZERO);
        let age = info.map(|info| info.age).unwrap_or(0.0);
        let life = info
            .map(|info| info.life_span)
            .filter(|life| *life > 0.0)
            .unwrap_or(emitter.life.max(0.1));
        seeds.push(ParticleSeed {
            pos,
            vel,
            age,
            life,
            size: data.sizes.get(i).copied().unwrap_or(1.0),
        });
    }

    let base_color = data
        .geom
        .colors
        .first()
        .map(|color| [color.r, color.g, color.b, color.a])
        .unwrap_or([1.0, 1.0, 1.0, 1.0]);

    Some(ParticleRecipe {
        seeds,
        emitter,
        gravity,
        gravity_strength,
        fade_time,
        color_track,
        world_space: system.world_space != 0,
        birth_rate,
        base_color,
    })
}

/// World-space bounds of every particle system's authored seeds. Falls back
/// to the system node origin when the data has no vertices.
pub fn particle_bounds(nif: &Nif, worlds: &[Mat4]) -> Option<(Vec3, Vec3)> {
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let mut found = false;
    for (index, block) in nif.blocks.iter().enumerate() {
        let Block::ParticleSystem(system) = block else {
            continue;
        };
        let world = worlds.get(index).copied().unwrap_or(Mat4::IDENTITY);
        let data = if system.geom.data >= 0 {
            match nif.blocks.get(system.geom.data as usize) {
                Some(Block::PSysData(data)) => Some(data),
                _ => None,
            }
        } else {
            None
        };
        if let Some(data) = data {
            for vertex in &data.geom.vertices {
                let point = world.transform_point3(Vec3::new(vertex.x, vertex.y, vertex.z));
                min = min.min(point);
                max = max.max(point);
                found = true;
            }
        } else {
            let point = world.w_axis.truncate();
            min = min.min(point);
            max = max.max(point);
            found = true;
        }
    }
    found.then_some((min, max))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_of_range_system_is_not_a_recipe() {
        let Ok(value) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping particle test");
            return;
        };
        let path = std::path::PathBuf::from(value).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping particle test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("login background parses");
        assert!(particle_recipe(&nif, nif.blocks.len()).is_none());
    }

    #[test]
    fn login_particles_keep_their_authored_color_track() {
        let Ok(value) = std::env::var("FIESTA_CLIENT_DIR")
            .or_else(|_| std::env::var("FIESTA_CLIENT"))
        else {
            eprintln!("FIESTA_CLIENT_DIR/FIESTA_CLIENT unset: skipping particle test");
            return;
        };
        let compact = value.to_ascii_lowercase().contains("compact");
        let path = std::path::PathBuf::from(value).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping particle test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("login background parses");
        let track = nif
            .blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| matches!(block, Block::ParticleSystem(_)))
            .find_map(|(index, _)| particle_recipe(&nif, index)?.color_track)
            .expect("login background has a coloured particle system");
        assert!(!track.keys.is_empty());
        // Both measured corpora author every NiColorData as linear.
        assert_eq!(track.interpolation, 1);
        if compact {
            // Reference curve from COMPACT LoginBackground.nif node 981.
            let at_025 = track.eval(0.25);
            let at_075 = track.eval(0.75);
            assert!((at_025[0] - 0.500).abs() < 1e-3, "{at_025:?}");
            assert!((at_025[1] - 0.259).abs() < 1e-3, "{at_025:?}");
            assert!((at_025[2] - 0.841).abs() < 1e-3, "{at_025:?}");
            assert!((at_025[3] - 0.500).abs() < 1e-3, "{at_025:?}");
            assert!((at_075[0] - 0.024).abs() < 1e-3, "{at_075:?}");
            assert!((at_075[1] - 0.759).abs() < 1e-3, "{at_075:?}");
            assert!((at_075[2] - 0.500).abs() < 1e-3, "{at_075:?}");
            assert!((at_075[3] - 1.000).abs() < 1e-3, "{at_075:?}");
        }
    }
}
