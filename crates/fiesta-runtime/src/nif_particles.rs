//! Particle data extraction from NIF scenes (F3.15).
//!
//! `NiParticleSystem` blocks and their modifiers are file data: emitter
//! parameters, gravity, grow/fade time, colour keys and the authored initial
//! particles. The simulation and the rendering stay in the game; this module
//! only reads the authored values so no scene code matches blocks.

use bevy::prelude::{Mat4, Vec3};
use fiesta_nif::{Block, BoolKey, Nif, PSysCtlrKind, TimeController};

use crate::map_animation::{block_ref, cycle_controller_time, ColorTrack, FloatTrack};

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
    /// Full `NiPSysEmitterCtlr` birth-rate curve (particles per second).
    /// An empty track means the system only has its authored seed particles.
    pub birth_rate: FloatTrack,
    /// `NiPSysEmitterCtlr.visibility_interpolator` (EmitterActive).
    pub emitter_visibility: Option<BoolTrack>,
    /// `NiPSysModifierActiveCtlr` on the emitter modifier.
    pub emitter_active: Option<BoolTrack>,
    /// Emitter parameter controllers, sampled at the particle clock.
    pub emitter_speed: Option<FloatTrack>,
    pub emitter_initial_radius: Option<FloatTrack>,
    pub emitter_life_span: Option<FloatTrack>,
    pub emitter_declination_var: Option<FloatTrack>,
    pub emitter_planar_angle_var: Option<FloatTrack>,
    /// `NiPSysGravityStrengthCtlr`, and active state of that gravity modifier.
    pub gravity_strength_track: Option<FloatTrack>,
    pub gravity_active: Option<BoolTrack>,
    /// First authored vertex colour, RGBA. White when the system has none.
    pub base_color: [f32; 4],
}

/// Step track for `NiBoolInterpolator`-based modifier/visibility controllers.
#[derive(Clone, Debug, Default)]
pub struct BoolTrack {
    pub keys: Vec<BoolKey>,
    pub start_time: f32,
    pub stop_time: f32,
    pub frequency: f32,
    pub phase: f32,
    pub cycle_flags: u16,
}

impl BoolTrack {
    pub fn from_interpolator(nif: &Nif, interpolator: i32, base: &TimeController) -> Option<Self> {
        let (value, mut keys) = match block_ref(nif, interpolator)? {
            Block::BoolInterpolator(interpolator) => {
                let keys = match block_ref(nif, interpolator.data) {
                    Some(Block::BoolData(data)) => data.keys.clone(),
                    _ => Vec::new(),
                };
                (interpolator.value != 0, keys)
            }
            _ => return None,
        };
        if keys.is_empty() {
            let start = if base.start_time.is_finite() && base.start_time.abs() < 1.0e6 {
                base.start_time
            } else {
                0.0
            };
            keys.push(BoolKey {
                time: start,
                value: u8::from(value),
                ..Default::default()
            });
        }
        Some(Self {
            keys,
            start_time: base.start_time,
            stop_time: base.stop_time,
            frequency: base.frequency,
            phase: base.phase,
            cycle_flags: base.flags,
        })
    }

    pub fn sample(&self, time: f32) -> bool {
        if self.keys.is_empty() {
            return true;
        }
        let t = cycle_controller_time(
            time,
            self.start_time,
            self.stop_time,
            self.frequency,
            self.phase,
            self.cycle_flags,
        );
        let mut value = self.keys[0].value != 0;
        for key in &self.keys {
            if key.time <= t {
                value = key.value != 0;
            } else {
                break;
            }
        }
        value
    }
}

fn float_track(nif: &Nif, interpolator: i32, base: &TimeController) -> Option<FloatTrack> {
    let track = FloatTrack::from_interpolator(nif, interpolator, base)?;
    if track.keys.iter().any(|key| !key.value.is_finite()) {
        return None;
    }
    Some(track)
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
    let mut emitter_name = String::new();
    let mut gravity_name = String::new();
    let mut gravity = Vec3::ZERO;
    let mut gravity_strength = 0.0;
    let mut fade_time = 0.0;
    let mut color_track = None;
    let mut birth_rate = FloatTrack::default();
    let mut emitter_visibility = None;
    let mut emitter_active = None;
    let mut emitter_speed = None;
    let mut emitter_initial_radius = None;
    let mut emitter_life_span = None;
    let mut emitter_declination_var = None;
    let mut emitter_planar_angle_var = None;
    let mut gravity_strength_track = None;
    let mut gravity_active = None;

    for &modifier in &system.modifiers {
        match block_ref(nif, modifier) {
            Some(Block::PSysBoxEmitter(box_emitter)) => {
                emitter_name = box_emitter.base.base.base.name.clone();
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
                gravity_name = gravity_mod.base.name.clone();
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
            Some(Block::PSysRotationModifier(_)) => {}
            Some(Block::PSysColorModifier(color_mod)) => {
                if let Some(Block::ColorData(color_data)) = block_ref(nif, color_mod.data) {
                    color_track = ColorTrack::from_color_data(color_data);
                }
            }
            _ => {}
        }
    }

    // Emitter and modifier controllers live beside the system, not in its
    // modifier list. Gamebryo resolves them by target system and modifier
    // name.
    for block in &nif.blocks {
        let Block::PSysEmitterCtlr(controller) = block else {
            continue;
        };
        if controller.base.target != system_index as i32 {
            continue;
        }
        let targets_emitter = !emitter_name.is_empty() && controller.modifier_name == emitter_name;
        let targets_gravity = !gravity_name.is_empty() && controller.modifier_name == gravity_name;
        match controller.kind {
            PSysCtlrKind::Emitter if targets_emitter => {
                if let Some(track) = float_track(nif, controller.interpolator, &controller.base) {
                    birth_rate = track;
                }
                if let Some(track) = BoolTrack::from_interpolator(
                    nif,
                    controller.visibility_interpolator,
                    &controller.base,
                ) {
                    emitter_visibility = Some(track);
                }
            }
            PSysCtlrKind::EmitterSpeed if targets_emitter => {
                emitter_speed = float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::EmitterInitialRadius if targets_emitter => {
                emitter_initial_radius =
                    float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::EmitterLifeSpan if targets_emitter => {
                emitter_life_span = float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::EmitterDeclinationVar if targets_emitter => {
                emitter_declination_var =
                    float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::EmitterPlanarAngleVar if targets_emitter => {
                emitter_planar_angle_var =
                    float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::GravityStrength if targets_gravity => {
                gravity_strength_track =
                    float_track(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::ModifierActive if targets_emitter => {
                emitter_active =
                    BoolTrack::from_interpolator(nif, controller.interpolator, &controller.base);
            }
            PSysCtlrKind::ModifierActive if targets_gravity => {
                gravity_active =
                    BoolTrack::from_interpolator(nif, controller.interpolator, &controller.base);
            }
            _ => {}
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
        emitter_visibility,
        emitter_active,
        emitter_speed,
        emitter_initial_radius,
        emitter_life_span,
        emitter_declination_var,
        emitter_planar_angle_var,
        gravity_strength_track,
        gravity_active,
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
    use fiesta_nif::{
        AvObject, BoolData, BoolInterpolator, FloatData, FloatInterpolator, FloatKey, NifHeader,
        ObjectNet, PSysBoxEmitter, PSysData, PSysEmitter, PSysEmitterCtlr, PSysGravityModifier,
        PSysModifier, PSysVolumeEmitter, ParticleSystem, TriGeom, VERSION_20_0_0_4,
    };

    fn test_nif(blocks: Vec<Block>) -> Nif {
        let count = blocks.len();
        Nif {
            header: NifHeader {
                magic: "Gamebryo File Format".to_string(),
                version: VERSION_20_0_0_4,
                legacy: false,
                legacy_101: false,
                endian: 1,
                user_version: 0,
                num_blocks: count as u32,
                block_types: Vec::new(),
                block_type_index: Vec::new(),
                groups: Vec::new(),
                header_len: 0,
            },
            blocks,
            block_offsets: vec![0; count],
            footer: Vec::new(),
            roots: vec![0],
        }
    }

    fn float_key(time: f32, value: f32) -> FloatKey {
        FloatKey {
            time,
            value,
            ..Default::default()
        }
    }

    fn float_curve(data: i32, keys: Vec<FloatKey>) -> Vec<Block> {
        vec![
            Block::FloatInterpolator(FloatInterpolator { value: 0.0, data }),
            Block::FloatData(FloatData {
                interpolation: 1,
                keys,
            }),
        ]
    }

    fn controller(
        kind: PSysCtlrKind,
        interpolator: i32,
        visibility: i32,
        modifier_name: &str,
    ) -> Block {
        Block::PSysEmitterCtlr(PSysEmitterCtlr {
            kind,
            base: TimeController {
                target: 0,
                flags: 0x000C,
                frequency: 1.0,
                start_time: 0.0,
                stop_time: 2.0,
                ..Default::default()
            },
            interpolator,
            modifier_name: modifier_name.to_string(),
            visibility_interpolator: visibility,
        })
    }

    #[test]
    fn synthetic_emitter_controller_samples_the_full_birth_curve() {
        let mut blocks = vec![
            Block::ParticleSystem(ParticleSystem {
                geom: TriGeom {
                    av: AvObject {
                        base: ObjectNet {
                            name: "sys".to_string(),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    data: 1,
                    skin: -1,
                    shader: None,
                },
                world_space: 0,
                modifiers: vec![2, 11],
            }),
            Block::PSysData(PSysData::default()),
            Block::PSysBoxEmitter(PSysBoxEmitter {
                base: PSysVolumeEmitter {
                    base: PSysEmitter {
                        base: PSysModifier {
                            name: "NiPSysBoxEmitter:0".to_string(),
                            target: 0,
                            active: 1,
                            ..Default::default()
                        },
                        speed: 1.0,
                        life_span: 2.0,
                        ..Default::default()
                    },
                    emitter_object: -1,
                },
                width: 4.0,
                height: 2.0,
                depth: 1.0,
            }),
            controller(PSysCtlrKind::Emitter, 4, 9, "NiPSysBoxEmitter:0"),
        ];
        blocks.extend(float_curve(
            5,
            vec![float_key(0.0, 2.0), float_key(2.0, 6.0)],
        ));
        blocks.push(controller(
            PSysCtlrKind::EmitterSpeed,
            7,
            -1,
            "NiPSysBoxEmitter:0",
        ));
        blocks.extend(float_curve(
            8,
            vec![float_key(0.0, 0.0), float_key(2.0, 20.0)],
        ));
        blocks.push(Block::BoolInterpolator(BoolInterpolator {
            value: 0,
            data: 10,
        }));
        blocks.push(Block::BoolData(BoolData {
            keys: vec![
                BoolKey {
                    time: 0.0,
                    value: 0,
                    ..Default::default()
                },
                BoolKey {
                    time: 1.0,
                    value: 1,
                    ..Default::default()
                },
                BoolKey {
                    time: 2.0,
                    value: 0,
                    ..Default::default()
                },
            ],
        }));
        blocks.push(Block::PSysGravityModifier(PSysGravityModifier {
            base: PSysModifier {
                name: "NiPSysGravityModifier:8".to_string(),
                target: 0,
                active: 1,
                ..Default::default()
            },
            gravity_axis: fiesta_nif::Vec3 {
                x: 0.0,
                y: 0.0,
                z: -1.0,
            },
            strength: 1.0,
            ..Default::default()
        }));
        blocks.push(controller(
            PSysCtlrKind::EmitterLifeSpan,
            13,
            -1,
            "NiPSysBoxEmitter:0",
        ));
        blocks.extend(float_curve(
            14,
            vec![float_key(0.0, 2.0), float_key(2.0, 4.0)],
        ));
        blocks.push(controller(
            PSysCtlrKind::GravityStrength,
            16,
            -1,
            "NiPSysGravityModifier:8",
        ));
        blocks.extend(float_curve(
            17,
            vec![float_key(0.0, 1.0), float_key(2.0, 3.0)],
        ));
        blocks.push(controller(
            PSysCtlrKind::ModifierActive,
            19,
            -1,
            "NiPSysBoxEmitter:0",
        ));
        blocks.push(Block::BoolInterpolator(BoolInterpolator {
            value: 0,
            data: 20,
        }));
        blocks.push(Block::BoolData(BoolData {
            keys: vec![
                BoolKey {
                    time: 0.0,
                    value: 1,
                    ..Default::default()
                },
                BoolKey {
                    time: 1.0,
                    value: 0,
                    ..Default::default()
                },
                BoolKey {
                    time: 2.0,
                    value: 1,
                    ..Default::default()
                },
            ],
        }));
        blocks.push(controller(
            PSysCtlrKind::ModifierActive,
            22,
            -1,
            "NiPSysGravityModifier:8",
        ));
        blocks.push(Block::BoolInterpolator(BoolInterpolator {
            value: 0,
            data: 23,
        }));
        blocks.push(Block::BoolData(BoolData {
            keys: vec![
                BoolKey {
                    time: 0.0,
                    value: 0,
                    ..Default::default()
                },
                BoolKey {
                    time: 1.0,
                    value: 1,
                    ..Default::default()
                },
                BoolKey {
                    time: 2.0,
                    value: 0,
                    ..Default::default()
                },
            ],
        }));
        let nif = test_nif(blocks);
        let recipe = particle_recipe(&nif, 0).expect("particle recipe");
        assert!((recipe.birth_rate.eval(0.0) - 2.0).abs() < 1.0e-6);
        assert!((recipe.birth_rate.eval(1.0) - 4.0).abs() < 1.0e-6);
        assert!((recipe.birth_rate.eval(2.0) - 6.0).abs() < 1.0e-6);
        let speed = recipe.emitter_speed.expect("speed controller");
        assert!((speed.eval(1.0) - 10.0).abs() < 1.0e-6);
        let life = recipe.emitter_life_span.expect("life span controller");
        assert!((life.eval(1.0) - 3.0).abs() < 1.0e-6);
        let gravity = recipe
            .gravity_strength_track
            .expect("gravity strength controller");
        assert!((gravity.eval(1.0) - 2.0).abs() < 1.0e-6);
        let visibility = recipe.emitter_visibility.expect("visibility controller");
        assert!(!visibility.sample(0.0));
        assert!(visibility.sample(1.0));
        assert!(!visibility.sample(2.0));
        let emitter_active = recipe.emitter_active.expect("emitter active controller");
        assert!(emitter_active.sample(0.5));
        assert!(!emitter_active.sample(1.5));
        let gravity_active = recipe.gravity_active.expect("gravity active controller");
        assert!(!gravity_active.sample(0.5));
        assert!(gravity_active.sample(1.5));
    }

    #[test]
    fn real_emitter_parameter_controllers_update_the_recipe() {
        let Ok(value) =
            std::env::var("FIESTA_CLIENT_DIR").or_else(|_| std::env::var("FIESTA_CLIENT"))
        else {
            eprintln!("FIESTA_CLIENT_DIR/FIESTA_CLIENT unset: skipping parameter test");
            return;
        };
        let path = std::path::PathBuf::from(value).join("reseffect/SuccubusHeal_ground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping parameter test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("SuccubusHeal_ground parses");
        let recipe = particle_recipe(&nif, 13).expect("particle recipe");
        let at = 1.15;
        assert!(
            (recipe.birth_rate.eval(at) - 45.0).abs() < 1.0,
            "birth {}",
            recipe.birth_rate.eval(at)
        );
        assert!((recipe.emitter_speed.as_ref().expect("speed curve").eval(at) - 30.0).abs() < 1.0);
        assert!(
            (recipe
                .emitter_initial_radius
                .as_ref()
                .expect("radius curve")
                .eval(at)
                - 17.5)
                .abs()
                < 1.0
        );
        assert!(
            (recipe
                .emitter_declination_var
                .as_ref()
                .expect("declination curve")
                .eval(at)
                - 0.218)
                .abs()
                < 0.01
        );
        let planar = recipe
            .emitter_planar_angle_var
            .as_ref()
            .expect("planar curve");
        assert!((planar.eval(at)).abs() < 1.0e-5);
        let visibility = recipe
            .emitter_visibility
            .as_ref()
            .expect("visibility curve");
        assert!(visibility.sample(1.5));
        assert!(!visibility.sample(1.8));
    }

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
        let Ok(value) =
            std::env::var("FIESTA_CLIENT_DIR").or_else(|_| std::env::var("FIESTA_CLIENT"))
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
