//! Authored scene lights (F4/login).
//!
//! `LoginBackground.nif` ships one ambient, one directional and one spot
//! light. D0088 says authored lights are evaluated, not replaced; this module
//! turns them into Bevy values and keeps the unit mapping a visible fallback.

use bevy::prelude::*;
use fiesta_links::{FallbackReason, ValueSource};
use fiesta_nif::{Block, Color3, Nif};

/// `NiLight.dimmer` is 0..1 with no measured photometric unit (U3 family).
pub const LIGHT_LUX_PER_DIMMER: ValueSource<f32> = ValueSource::Fallback {
    value: 1000.0,
    reason: FallbackReason::NoAuthoredUnit,
};

#[derive(Clone, Debug)]
pub enum SceneLight {
    Ambient {
        color: Color,
        brightness: f32,
    },
    Directional {
        color: Color,
        illuminance: f32,
        rotation: Quat,
    },
    Point {
        color: Color,
        intensity: f32,
        position: Vec3,
    },
    Spot {
        color: Color,
        intensity: f32,
        position: Vec3,
        rotation: Quat,
        outer_angle: f32,
    },
}

fn linear(color: Color3) -> Color {
    Color::linear_rgb(color.r, color.g, color.b)
}

fn scaled(color: Color3, dimmer: f32) -> (Color, f32) {
    let dimmer = dimmer.clamp(0.0, 8.0);
    (linear(color), dimmer * LIGHT_LUX_PER_DIMMER.value())
}

/// Reads every authored light with its node placement. `orient` converts the
/// NIF z-up basis to Bevy.
pub fn authored_lights(nif: &Nif, orient: Quat) -> Vec<SceneLight> {
    let mut out = Vec::new();
    for (index, block) in nif.blocks.iter().enumerate() {
        let world = crate::nif_query::parent_world_of(nif, index).unwrap_or(Mat4::IDENTITY);
        let matrix = Mat4::from_quat(orient) * world;
        match block {
            Block::AmbientLight(light) => {
                let (color, brightness) = scaled(light.ambient, light.dimmer);
                out.push(SceneLight::Ambient { color, brightness });
            }
            Block::DirectionalLight(light) => {
                let (color, illuminance) = scaled(light.diffuse, light.dimmer);
                out.push(SceneLight::Directional {
                    color,
                    illuminance,
                    rotation: Quat::from_mat4(&matrix),
                });
            }
            Block::PointLight(light) => {
                let (color, intensity) = scaled(light.light.diffuse, light.light.dimmer);
                out.push(SceneLight::Point {
                    color,
                    intensity,
                    position: matrix.w_axis.truncate(),
                });
            }
            Block::SpotLight(light) => {
                let (color, intensity) =
                    scaled(light.point.light.diffuse, light.point.light.dimmer);
                out.push(SceneLight::Spot {
                    color,
                    intensity,
                    position: matrix.w_axis.truncate(),
                    rotation: Quat::from_mat4(&matrix),
                    // Gamebryo stores the cutoff in radians.
                    outer_angle: light.cutoff_angle.clamp(0.01, std::f32::consts::PI),
                });
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn login_nif() -> Option<Nif> {
        let Ok(value) = std::env::var("FIESTA_CLIENT_DIR") else {
            return None;
        };
        let path = std::path::PathBuf::from(value).join("resmenu/account/LoginBackground.nif");
        let data = std::fs::read(&path).ok()?;
        fiesta_nif::parse(&data).ok()
    }

    #[test]
    fn authored_lights_are_read() {
        let Some(nif) = login_nif() else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping light test");
            return;
        };
        let lights = authored_lights(&nif, Quat::IDENTITY);
        let ambient = lights
            .iter()
            .filter(|light| matches!(light, SceneLight::Ambient { .. }))
            .count();
        let directional = lights
            .iter()
            .filter(|light| matches!(light, SceneLight::Directional { .. }))
            .count();
        assert_eq!(ambient, 1);
        assert_eq!(directional, 1);
        assert_eq!(lights.len(), 3, "ambient + directional + spot");
    }
}
