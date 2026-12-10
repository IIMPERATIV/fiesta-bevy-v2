//! Authored scene lights (F4/login).
//!
//! `LoginBackground.nif` ships one ambient, one directional and one spot
//! light. D0088 says authored lights are evaluated, not replaced; this module
//! turns them into Bevy values and keeps the unit mapping a visible fallback.

use bevy::camera::Exposure;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::prelude::*;
use fiesta_links::ValueSource;
use fiesta_nif::{Block, Color3, Nif};

use crate::map_animation::NodeGraph;
use crate::material::MaskedLight;

/// Bevy's default `Exposure::BLENDER` is EV100 9.7. A white Lambertian
/// surface at 1000 lux produces ~0.318 pre-tonemap radiance, a bright but
/// unclipped value. That exposure calibration replaces the old
/// `NO_AUTHORED_UNIT` fallback for the authored 0..1 dimmer.
///
/// Gamebryo's fixed-function path has no physical unit either; this value is
/// the reproducible mapping from the client's 0..1 dimmer to Bevy's light
/// units, not a claim that the client uses lux.
pub const LIGHT_LUX_PER_DIMMER: ValueSource<f32> = ValueSource::Measured {
    value: 1000.0,
    evidence: "Bevy Exposure::BLENDER EV100 9.7 exposure calibration; 1000 lux/dimmer",
};

/// The 2013 client wrote sRGB directly to the D3D9 framebuffer; no filmic
/// operator is proven. Every menu 3D camera uses this output policy. Bevy's
/// PBR exposure is applied in the material shader, so this only removes the
/// filmic curve.
pub const SCENE_OUTPUT_TONEMAPPING: Tonemapping = Tonemapping::None;

/// Exposure the [`LIGHT_LUX_PER_DIMMER`] calibration is defined against.
pub const SCENE_OUTPUT_EXPOSURE: Exposure = Exposure::BLENDER;

/// Bevy's post-process deband dither is not authored by the client and has no
/// effect without tonemapping. Keep it off so `Tonemapping::None` is clean.
pub const SCENE_OUTPUT_DEBAND: DebandDither = DebandDither::Disabled;

/// Distance at which the authored attenuation and Bevy's inverse-square are
/// matched exactly. The error grows away from this point.
pub const ATTENUATION_REFERENCE_DISTANCE: f32 = 1.0;

/// Distance where the authored attenuation reaches one percent. A pure
/// constant attenuation never reaches it; Bevy needs a finite cluster radius,
/// so that case uses this marked cap.
pub const UNBOUNDED_LIGHT_RANGE: f32 = 1000.0;

/// Gamebryo `NiPointLight` attenuation: `1 / (c + l*d + q*d^2)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointAttenuation {
    pub constant: f32,
    pub linear: f32,
    pub quadratic: f32,
}

impl PointAttenuation {
    pub fn new(constant: f32, linear: f32, quadratic: f32) -> Self {
        let mut value = Self {
            constant: constant.max(0.0),
            linear: linear.max(0.0),
            quadratic: quadratic.max(0.0),
        };
        if value.constant == 0.0 && value.linear == 0.0 && value.quadratic == 0.0 {
            value.constant = 1.0;
        }
        value
    }

    pub fn factor(self, distance: f32) -> f32 {
        let d = distance.max(0.0);
        let denominator = self.constant + self.linear * d + self.quadratic * d * d;
        1.0 / denominator.max(1e-6)
    }

    /// Distance at which the factor falls to one percent of the constant
    /// term. Solved from `c + l*d + q*d^2 = 100*c`.
    pub fn range(self) -> f32 {
        if self.quadratic > 0.0 {
            let c = 99.0 * self.constant;
            let discriminant = self.linear * self.linear + 4.0 * self.quadratic * c;
            let distance = (-self.linear + discriminant.sqrt()) / (2.0 * self.quadratic);
            distance.max(0.01)
        } else if self.linear > 0.0 {
            (99.0 * self.constant / self.linear).max(0.01)
        } else {
            UNBOUNDED_LIGHT_RANGE
        }
    }

    /// Bevy points use inverse-square at a fixed range. Matching the authored
    /// factor at one metre keeps near-field intensity comparable; the curve
    /// away from that point remains a documented approximation.
    pub fn reference_scale(self) -> f32 {
        self.factor(ATTENUATION_REFERENCE_DISTANCE) * ATTENUATION_REFERENCE_DISTANCE.powi(2)
    }

    /// Bevy's inverse-square factor with the authored intensity scaled so
    /// both curves meet exactly at `reference_distance`.
    pub fn bevy_factor(self, distance: f32, reference_distance: f32) -> f32 {
        let distance = distance.max(0.01);
        let reference = reference_distance.max(0.01);
        let range = self.range();
        let range_sq = (distance / range).powi(2);
        let falloff = (1.0 - range_sq * range_sq).clamp(0.0, 1.0);
        self.factor(reference) * reference.powi(2) * falloff * falloff / distance.powi(2)
    }

    /// Relative error between the authored curve and Bevy's inverse-square
    /// approximation at one distance.
    pub fn relative_error(self, distance: f32, reference_distance: f32) -> f32 {
        let authored = self.factor(distance);
        if authored <= 1.0e-9 {
            return 0.0;
        }
        ((self.bevy_factor(distance, reference_distance) - authored).abs() / authored)
            .max(0.0)
    }

    /// Maximum relative error over `[start, end]`, sampled uniformly.
    pub fn max_relative_error(self, start: f32, end: f32, samples: usize) -> f32 {
        if samples == 0 || end <= start {
            return 0.0;
        }
        let mut worst = 0.0f32;
        for index in 0..=samples {
            let t = index as f32 / samples as f32;
            let distance = start + (end - start) * t;
            worst = worst.max(self.relative_error(distance, ATTENUATION_REFERENCE_DISTANCE));
        }
        worst
    }
}

/// Bevy has no spot exponent. Derive an inner angle from the authored power:
/// exponent 1 keeps the whole cone, higher powers sharpen the core. An
/// authored inner angle wins when the file actually carries one.
pub fn spot_inner_angle(cutoff: f32, exponent: f32, authored_inner: f32) -> f32 {
    let outer = cutoff.clamp(0.01, std::f32::consts::FRAC_PI_2 - 1e-3);
    if authored_inner > 0.0 {
        return authored_inner.min(outer);
    }
    let power = exponent.clamp(1.0, 32.0);
    outer * (1.0 - 1.0 / power)
}

#[derive(Clone, Debug)]
pub enum SceneLight {
    Ambient {
        color: Color,
        brightness: f32,
        specular: Color,
        affected_nodes: Vec<usize>,
    },
    Directional {
        color: Color,
        illuminance: f32,
        rotation: Quat,
        specular: Color,
        affected_nodes: Vec<usize>,
    },
    Point {
        color: Color,
        intensity: f32,
        position: Vec3,
        range: f32,
        specular: Color,
        affected_nodes: Vec<usize>,
    },
    Spot {
        color: Color,
        intensity: f32,
        position: Vec3,
        rotation: Quat,
        range: f32,
        inner_angle: f32,
        outer_angle: f32,
        specular: Color,
        affected_nodes: Vec<usize>,
    },
}

impl SceneLight {
    pub fn color(&self) -> Color {
        match self {
            Self::Ambient { color, .. }
            | Self::Directional { color, .. }
            | Self::Point { color, .. }
            | Self::Spot { color, .. } => *color,
        }
    }

    pub fn specular(&self) -> Color {
        match self {
            Self::Ambient { specular, .. }
            | Self::Directional { specular, .. }
            | Self::Point { specular, .. }
            | Self::Spot { specular, .. } => *specular,
        }
    }

    /// An empty affected-node list means all-scene.
    pub fn affected_nodes(&self) -> &[usize] {
        match self {
            Self::Ambient { affected_nodes, .. }
            | Self::Directional { affected_nodes, .. }
            | Self::Point { affected_nodes, .. }
            | Self::Spot { affected_nodes, .. } => affected_nodes,
        }
    }
}

fn linear(color: Color3) -> Color {
    Color::linear_rgb(color.r, color.g, color.b)
}

/// Debug calibration for the ambient term: the authored Max-default
/// ambient (dimmer 1.0 = 1000 lux here) lifts shade interiors far past
/// the original client's ratio against its directional lights, which
/// flattens the terrace/stair shading. `FIESTA_AMBIENT_SCALE` scales the
/// ambient brightness only while tuning; the calibrated constant lands
/// here once measured against the original-client captures.
fn ambient_scale() -> f32 {
    std::env::var("FIESTA_AMBIENT_SCALE")
        .ok()
        .and_then(|value| value.parse::<f32>().ok())
        .filter(|value| value.is_finite() && *value > 0.0)
        .unwrap_or(1.0)
}

fn scaled(color: Color3, dimmer: f32) -> (Color, f32) {
    let dimmer = dimmer.clamp(0.0, 8.0);
    (linear(color), dimmer * LIGHT_LUX_PER_DIMMER.value())
}

fn affected_nodes(light: &fiesta_nif::Light) -> Vec<usize> {
    light
        .effect
        .affected_nodes
        .iter()
        .filter(|&&node| node >= 0)
        .map(|&node| node as usize)
        .collect()
}

/// Reads every authored light with its node placement. `orient` converts the
/// NIF z-up basis to Bevy.
pub fn authored_lights(nif: &Nif, orient: Quat) -> Vec<SceneLight> {
    let mut out = Vec::new();
    let graph = crate::scene_graph::build_node_graph(nif);
    for (index, block) in nif.blocks.iter().enumerate() {
        if crate::nif_query::effective_hidden(nif, &graph.parents, index) {
            continue;
        }
        let world = crate::nif_query::parent_world_of(nif, index).unwrap_or(Mat4::IDENTITY);
        // The light node's own transform carries its authored direction
        // and placement (the Max default directionals in `selectBack`
        // rotate -63 degrees pitch); composing only the parent world
        // silently straightened every light to the parent orientation.
        // Each arm below extends `world` with its own `av_matrix`.
        let matrix = Mat4::from_quat(orient) * world;
        match block {
            Block::AmbientLight(light) => {
                let (color, brightness) = scaled(light.ambient, light.dimmer);
                let brightness = brightness * ambient_scale();
                out.push(SceneLight::Ambient {
                    color,
                    brightness,
                    specular: linear(light.specular),
                    affected_nodes: affected_nodes(light),
                });
            }
            Block::DirectionalLight(light) => {
                let (color, illuminance) = scaled(light.diffuse, light.dimmer);
                let matrix = matrix * crate::scene_graph::av_matrix(&light.effect.av);
                // Gamebryo lights emit along their local +Z; Bevy lights
                // along -Z. The local Y-flip aligns the two conventions
                // (measured: without it the included own rotation points
                // the Max default lights up into the sky).
                let rotation =
                    Quat::from_mat4(&matrix) * Quat::from_rotation_y(std::f32::consts::PI);
                out.push(SceneLight::Directional {
                    color,
                    illuminance,
                    rotation,
                    specular: linear(light.specular),
                    affected_nodes: affected_nodes(light),
                });
            }
            Block::PointLight(light) => {
                let matrix = matrix * crate::scene_graph::av_matrix(&light.light.effect.av);
                let (color, intensity) = scaled(light.light.diffuse, light.light.dimmer);
                let attenuation = PointAttenuation::new(
                    light.constant_attenuation,
                    light.linear_attenuation,
                    light.quadratic_attenuation,
                );
                out.push(SceneLight::Point {
                    color,
                    intensity: intensity * attenuation.reference_scale(),
                    position: matrix.w_axis.truncate(),
                    range: attenuation.range(),
                    specular: linear(light.light.specular),
                    affected_nodes: affected_nodes(&light.light),
                });
            }
            Block::SpotLight(light) => {
                let matrix = matrix * crate::scene_graph::av_matrix(&light.point.light.effect.av);
                let (color, intensity) =
                    scaled(light.point.light.diffuse, light.point.light.dimmer);
                let attenuation = PointAttenuation::new(
                    light.point.constant_attenuation,
                    light.point.linear_attenuation,
                    light.point.quadratic_attenuation,
                );
                // Gamebryo stores the cutoff in radians. Bevy requires
                // outer_angle < PI/2.
                let outer_angle = light
                    .cutoff_angle
                    .clamp(0.01, std::f32::consts::FRAC_PI_2 - 1e-3);
                // Same +Z-to--Z alignment as the directional arm above.
                let rotation =
                    Quat::from_mat4(&matrix) * Quat::from_rotation_y(std::f32::consts::PI);
                out.push(SceneLight::Spot {
                    color,
                    intensity: intensity * attenuation.reference_scale(),
                    position: matrix.w_axis.truncate(),
                    rotation,
                    range: attenuation.range(),
                    inner_angle: spot_inner_angle(
                        light.cutoff_angle,
                        light.exponent,
                        light.inner_spot_angle,
                    ),
                    outer_angle,
                    specular: linear(light.point.light.specular),
                    affected_nodes: affected_nodes(&light.point.light),
                });
            }
            _ => {}
        }
    }
    out
}

impl SceneLight {
    /// Converts a masked light into the per-part material record. The RGB
    /// radiance is premultiplied so the shader can add it with the same 0..1
    /// scale as the authored material terms.
    pub fn masked_light(&self) -> MaskedLight {
        let radiance = |color: Color, intensity: f32| {
            let color = color.to_linear();
            Vec4::new(
                color.red * intensity / LIGHT_LUX_PER_DIMMER.value(),
                color.green * intensity / LIGHT_LUX_PER_DIMMER.value(),
                color.blue * intensity / LIGHT_LUX_PER_DIMMER.value(),
                0.0,
            )
        };
        match *self {
            Self::Ambient {
                color, brightness, ..
            } => MaskedLight {
                color: radiance(color, brightness),
                ..default()
            },
            Self::Directional {
                color,
                illuminance,
                rotation,
                specular,
                ..
            } => MaskedLight {
                direction_kind: (rotation * Vec3::NEG_Z)
                    .normalize_or_zero()
                    .extend(1.0),
                color: radiance(color, illuminance),
                specular_cone: radiance(specular, illuminance),
                ..default()
            },
            Self::Point {
                color,
                intensity,
                position,
                range,
                specular,
                ..
            } => MaskedLight {
                position_range: position.extend(range),
                direction_kind: Vec4::new(0.0, 0.0, 0.0, 2.0),
                color: radiance(color, intensity),
                specular_cone: radiance(specular, intensity),
                ..default()
            },
            Self::Spot {
                color,
                intensity,
                position,
                rotation,
                range,
                inner_angle,
                outer_angle,
                specular,
                ..
            } => MaskedLight {
                position_range: position.extend(range),
                direction_kind: (rotation * Vec3::NEG_Z)
                    .normalize_or_zero()
                    .extend(3.0),
                color: radiance(color, intensity),
                specular_cone: radiance(specular, intensity).with_w(outer_angle.cos()),
                cone_inner: Vec4::new(inner_angle.cos(), 0.0, 0.0, 0.0),
            },
        }
    }

    /// Gamebryo's `DynamicEffect.affected_nodes`: an empty list affects the
    /// whole scene, otherwise the light affects the listed node subtrees.
    pub fn affects_node(&self, graph: &NodeGraph, node: usize) -> bool {
        let affected = self.affected_nodes();
        if affected.is_empty() {
            return true;
        }
        let mut current = Some(node);
        while let Some(index) = current {
            if affected.contains(&index) {
                return true;
            }
            current = graph.parents.get(index).copied().flatten();
        }
        false
    }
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
    fn dimmer_calibration_is_measured() {
        match LIGHT_LUX_PER_DIMMER {
            ValueSource::Measured { value, evidence } => {
                assert_eq!(value, 1000.0);
                assert!(evidence.contains("Exposure"));
            }
            _ => panic!("dimmer must carry a measured renderer calibration"),
        }
    }

    #[test]
    fn point_attenuation_maps_constant_linear_and_quadratic_terms() {
        let constant = PointAttenuation::new(1.0, 0.0, 0.0);
        assert_eq!(constant.range(), UNBOUNDED_LIGHT_RANGE);
        assert_eq!(constant.factor(10.0), 1.0);
        assert_eq!(constant.reference_scale(), 1.0);

        let linear = PointAttenuation::new(1.0, 0.1, 0.0);
        assert!((linear.range() - 990.0).abs() < 1e-3);
        assert!((linear.factor(10.0) - 0.5).abs() < 1e-6);

        let quadratic = PointAttenuation::new(1.0, 0.0, 0.01);
        assert!((quadratic.range() - (99.0f32 / 0.01).sqrt()).abs() < 1e-3);
        assert!((quadratic.factor(10.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn attenuation_error_is_bounded_near_the_reference_distance() {
        for attenuation in [
            PointAttenuation::new(1.0, 0.0, 0.0),
            PointAttenuation::new(1.0, 0.1, 0.0),
            PointAttenuation::new(1.0, 0.0, 0.01),
        ] {
            assert!(attenuation.relative_error(1.0, 1.0) < 1.0e-5);
            let near = attenuation.max_relative_error(0.9, 1.1, 20);
            assert!(near < 0.25, "near-reference error {near}");
            // The approximation is intentionally documented, not silently
            // claimed exact away from the calibration point.
            let wide = attenuation.max_relative_error(1.0, 50.0, 100);
            assert!(wide.is_finite() && wide > 0.0);
        }
    }

    #[test]
    fn spot_inner_angle_uses_exponent_or_authored_inner() {
        let cutoff = 0.8;
        let flat = spot_inner_angle(cutoff, 1.0, 0.0);
        let sharp = spot_inner_angle(cutoff, 4.0, 0.0);
        assert!(flat < sharp);
        assert!(sharp < cutoff);
        assert!((spot_inner_angle(cutoff, 4.0, 0.3) - 0.3).abs() < 1e-6);
        assert!(spot_inner_angle(cutoff, 4.0, 0.9) <= cutoff);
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
        // Ambient lights have no specular term. The measured corpora author
        // specular equal to diffuse for the other three kinds, so the lit path
        // uses the light colour as the authored specular light colour.
        for light in &lights {
            if !matches!(light, SceneLight::Ambient { .. }) {
                assert_eq!(light.specular(), light.color());
            }
            assert!(light.affected_nodes().is_empty());
        }
    }

    #[test]
    fn non_white_specular_and_a_node_mask_survive_the_mapping() {
        let light = SceneLight::Point {
            color: Color::linear_rgb(0.733, 0.882, 0.933),
            intensity: 1.0,
            position: Vec3::ZERO,
            range: 10.0,
            specular: Color::linear_rgb(0.4, 0.0, 1.0),
            affected_nodes: vec![1],
        };
        assert_eq!(light.specular(), Color::linear_rgb(0.4, 0.0, 1.0));
        assert_eq!(light.affected_nodes(), &[1]);

        let graph = NodeGraph {
            parents: vec![None, Some(0), Some(1), None],
            children: vec![vec![1], vec![2], Vec::new(), Vec::new()],
            locals: vec![Mat4::IDENTITY; 4],
            nodes: vec![true, true, true, true],
        };
        // Node 1 and its child 2 are masked; node 0 (the parent) and node 3
        // (an unrelated root) are not.
        assert!(!light.affects_node(&graph, 0));
        assert!(light.affects_node(&graph, 1));
        assert!(light.affects_node(&graph, 2));
        assert!(!light.affects_node(&graph, 3));

        let mut all_scene = light.clone();
        if let SceneLight::Point { affected_nodes, .. } = &mut all_scene {
            affected_nodes.clear();
        }
        for node in 0..4 {
            assert!(all_scene.affects_node(&graph, node));
        }
    }

    #[test]
    fn masked_light_records_carry_the_authored_fields() {
        let light = SceneLight::Spot {
            color: Color::linear_rgb(0.5, 0.25, 1.0),
            intensity: 1000.0,
            position: Vec3::new(1.0, 2.0, 3.0),
            rotation: Quat::IDENTITY,
            range: 10.0,
            inner_angle: 0.2,
            outer_angle: 0.5,
            specular: Color::linear_rgb(0.4, 0.0, 1.0),
            affected_nodes: vec![1],
        };
        let masked = light.masked_light();
        assert_eq!(masked.position_range, Vec4::new(1.0, 2.0, 3.0, 10.0));
        assert_eq!(masked.direction_kind, Vec4::new(0.0, 0.0, -1.0, 3.0));
        assert!((masked.color.x - 0.5).abs() < 1e-6);
        assert!((masked.color.y - 0.25).abs() < 1e-6);
        assert!((masked.color.z - 1.0).abs() < 1e-6);
        assert!((masked.specular_cone.x - 0.4).abs() < 1e-6);
        assert!((masked.specular_cone.z - 1.0).abs() < 1e-6);
        assert!((masked.specular_cone.w - 0.5f32.cos()).abs() < 1e-6);
        assert!((masked.cone_inner.x - 0.2f32.cos()).abs() < 1e-6);
    }

    #[test]
    fn scene_output_policy_is_identity_with_blender_exposure() {
        assert_eq!(SCENE_OUTPUT_TONEMAPPING, Tonemapping::None);
        assert!((SCENE_OUTPUT_EXPOSURE.ev100 - Exposure::EV100_BLENDER).abs() < 1e-6);
        assert_eq!(SCENE_OUTPUT_DEBAND, DebandDither::Disabled);
    }
}
