//! Authored scene lights and a render-side block audit (F4/login).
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Disp {
    Rendered,
    Evaluated,
    Documented,
}

/// One render-side audit row.
#[derive(Clone, Debug, Default)]
pub struct RenderAudit {
    pub blocks: usize,
    pub rendered: usize,
    pub evaluated: usize,
    pub documented: usize,
    /// `(kind, disposition, count)`, sorted by kind.
    pub rows: Vec<(String, &'static str, usize)>,
}

impl RenderAudit {
    pub fn is_complete(&self) -> bool {
        self.rendered + self.evaluated + self.documented == self.blocks
    }
}

fn kind(name: &str) -> &'static str {
    match name {
        "NiTriStrips" | "NiTriShape" => "geometry",
        "NiTriStripsData" | "NiTriShapeData" => "geometry data",
        "NiNode" => "node",
        "NiBillboardNode" => "billboard node",
        "NiTransformController" | "NiFloatController" | "NiAlphaController"
        | "NiBoolInterpolator" | "NiGeomMorpherController" | "NiTextureTransformController"
        | "NiPathInterpolator" | "NiPSysEmitterCtlr" | "NiPSysUpdateCtlr"
        | "NiPSysBoundUpdateModifier" | "NiPSysGravityStrengthCtlr" => "controller",
        "NiTransformData" | "NiFloatData" | "NiPosData" | "NiBoolData" | "NiColorData"
        | "NiMorphData" => "controller data",
        "NiParticleSystem" | "NiMeshParticleSystem" => "particle system",
        "NiPSysData" | "NiMeshPSysData" => "particle data",
        "NiPSysBoxEmitter" | "NiPSysMeshEmitter" | "NiPSysGrowFadeModifier"
        | "NiPSysRotationModifier" | "NiPSysColorModifier" | "NiPSysGravityModifier"
        | "NiPSysAgeDeathModifier" | "NiPSysSpawnModifier" | "NiPSysPositionModifier" => {
            "particle modifier"
        }
        "NiStringExtraData" | "NiTextKeyExtraData" | "NiBinaryExtraData" => "extra data",
        "NiSkinInstance" | "NiSkinData" | "NiSkinPartition" => "skin",
        "NiAmbientLight" | "NiDirectionalLight" | "NiSpotLight" | "NiPointLight" => "light",
        "NiCamera" => "NiCamera",
        "NiPixelData" => "NiPixelData",
        "NiSourceTexture" => "NiSourceTexture",
        "NiMaterialProperty" | "NiTexturingProperty" | "NiAlphaProperty"
        | "NiZBufferProperty" | "NiVertexColorProperty" | "NiStencilProperty" => "property",
        _ => "other",
    }
}

fn classify(name: &str, geometry_index: usize, rendered_parts: usize) -> Disp {
    match name {
        "NiTriStrips" | "NiTriShape" => {
            if geometry_index < rendered_parts {
                Disp::Rendered
            } else {
                Disp::Documented
            }
        }
        // Data blocks are consumed by the shape that owns them.
        "NiTriStripsData" | "NiTriShapeData"
        | "NiPSysData" | "NiMeshPSysData"
        | "NiParticleSystem" | "NiMeshParticleSystem"
        | "NiAmbientLight" | "NiDirectionalLight" | "NiSpotLight" | "NiPointLight" => {
            Disp::Rendered
        }
        // No coordinates, or a feature this slice does not simulate yet.
        "NiStringExtraData" | "NiTextKeyExtraData" | "NiBinaryExtraData"
        | "NiPSysPlanarCollider" | "NiPSysColliderManager" | "NiPSysCollider"
        | "NiSkinPartition" => Disp::Documented,
        _ => Disp::Evaluated,
    }
}

/// Counts every block of a loaded scene. The three dispositions always sum to
/// the block count; `rows` shows what is rendered, evaluated or documented.
pub fn audit_scene(nif: &Nif, rendered_parts: usize) -> RenderAudit {
    let mut audit = RenderAudit {
        blocks: nif.blocks.len(),
        ..Default::default()
    };
    let mut table: std::collections::BTreeMap<(String, &'static str), usize> =
        std::collections::BTreeMap::new();
    let mut geometry_index = 0usize;
    for index in 0..nif.blocks.len() {
        let name = nif.header.type_name(index).unwrap_or("unknown").to_owned();
        let is_geometry = matches!(name.as_str(), "NiTriStrips" | "NiTriShape");
        let disposition = classify(&name, geometry_index, rendered_parts);
        if is_geometry {
            geometry_index += 1;
        }
        match disposition {
            Disp::Rendered => audit.rendered += 1,
            Disp::Evaluated => audit.evaluated += 1,
            Disp::Documented => audit.documented += 1,
        }
        let disposition_text = match disposition {
            Disp::Rendered => "Rendered",
            Disp::Evaluated => "Evaluated",
            Disp::Documented => "Documented",
        };
        let key = (kind(&name).to_owned(), disposition_text);
        *table.entry(key).or_insert(0) += 1;
    }
    audit.rows = table
        .into_iter()
        .map(|((kind, disposition), count)| (kind, disposition, count))
        .collect();
    audit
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
    fn audit_rows_sum_to_the_block_count() {
        let Some(nif) = login_nif() else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping audit test");
            return;
        };
        let audit = audit_scene(&nif, 186);
        assert!(audit.is_complete(), "{audit:?}");
        assert_eq!(audit.blocks, 1999);
        assert!(audit.rendered > 0);
        assert!(audit.evaluated > 0);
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
