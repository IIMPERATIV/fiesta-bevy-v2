//! Generic screen-space effects: `Grayscale`, `FxGlowScreenEffect` and
//! `SpactralGlow`.
//!
//! The scene selects an effect through [`ScreenEffect`] on its camera; the
//! pass is one fullscreen material with a mode switch. No map, screen or
//! asset name is tested. Parameters are authored where a NIF carries them;
//! the engine-only values stay marked `VISUAL_SIGNOFF_OPEN` fallbacks.

use bevy::{
    asset::{load_internal_asset, uuid_handle},
    core_pipeline::fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
    prelude::*,
    render::{
        extract_component::ExtractComponent,
        render_resource::ShaderType,
        RenderApp,
    },
    shader::{Shader, ShaderRef},
};
use fiesta_links::{FallbackReason, ValueSource};

use crate::shader_library::ShaderRole;

pub const SCREEN_EFFECT_SHADER: Handle<Shader> =
    uuid_handle!("7b3d9e02-4a65-4c81-8f27-1d6c5b0e9a34");

pub const SCREEN_EFFECT_AMOUNT: ValueSource<f32> = ValueSource::Fallback {
    value: 1.0,
    reason: FallbackReason::VisualSignoffOpen,
};
pub const SCREEN_EFFECT_THRESHOLD: ValueSource<f32> = ValueSource::Fallback {
    value: 0.75,
    reason: FallbackReason::VisualSignoffOpen,
};
pub const SCREEN_EFFECT_INTENSITY: ValueSource<f32> = ValueSource::Fallback {
    value: 1.0,
    reason: FallbackReason::VisualSignoffOpen,
};
pub const SCREEN_EFFECT_TINT: ValueSource<[f32; 4]> = ValueSource::Fallback {
    value: [0.9, 0.35, 0.1, 1.0],
    reason: FallbackReason::VisualSignoffOpen,
};

pub const SCREEN_GRAYSCALE: u32 = 0;
pub const SCREEN_GLOW: u32 = 1;
pub const SCREEN_SPECTRAL_GLOW: u32 = 2;

/// Per-camera screen effect. The component is the uniform, so enabling or
/// disabling it is a normal ECS operation, not a shader recompile.
#[derive(Component, ExtractComponent, Clone, Copy, Debug, ShaderType)]
#[extract_app(RenderApp)]
pub struct ScreenEffect {
    pub mode: u32,
    pub amount: f32,
    pub threshold: f32,
    pub intensity: f32,
    pub time: f32,
    pub speed: f32,
    pub _padding: Vec2,
    pub tint: Vec4,
}

impl Default for ScreenEffect {
    fn default() -> Self {
        let tint = SCREEN_EFFECT_TINT.value();
        Self {
            mode: SCREEN_GRAYSCALE,
            amount: SCREEN_EFFECT_AMOUNT.value(),
            threshold: SCREEN_EFFECT_THRESHOLD.value(),
            intensity: SCREEN_EFFECT_INTENSITY.value(),
            time: 0.0,
            speed: 0.0,
            _padding: Vec2::ZERO,
            tint: Vec4::from_array(tint),
        }
    }
}

impl ScreenEffect {
    pub fn grayscale() -> Self {
        Self {
            mode: SCREEN_GRAYSCALE,
            ..default()
        }
    }

    pub fn glow() -> Self {
        Self {
            mode: SCREEN_GLOW,
            ..default()
        }
    }

    pub fn spectral_glow() -> Self {
        Self {
            mode: SCREEN_SPECTRAL_GLOW,
            speed: 2.0,
            ..default()
        }
    }

    /// Select the effect from an authored shader role. This is the generic
    /// scene hook: a caller passes the role it resolved from authored data,
    /// never a map or screen name.
    pub fn from_role(role: ShaderRole) -> Option<Self> {
        match role {
            ShaderRole::Grayscale => Some(Self::grayscale()),
            ShaderRole::GlowScreen => Some(Self::glow()),
            ShaderRole::SpectralGlow => Some(Self::spectral_glow()),
            _ => None,
        }
    }

    pub fn trace(&self) -> String {
        format!(
            "screen_effect mode={} amount={:.3} threshold={:.3} intensity={:.3} time={:.3} speed={:.3} tint=({:.3},{:.3},{:.3}) source=VISUAL_SIGNOFF_OPEN",
            self.mode,
            self.amount,
            self.threshold,
            self.intensity,
            self.time,
            self.speed,
            self.tint.x,
            self.tint.y,
            self.tint.z,
        )
    }
}

impl FullscreenMaterial for ScreenEffect {
    fn fragment_shader() -> ShaderRef {
        SCREEN_EFFECT_SHADER.into()
    }
}

fn advance_screen_effect_time(mut effects: Query<&mut ScreenEffect>, time: Res<Time>) {
    for mut effect in &mut effects {
        if effect.speed != 0.0 {
            effect.time += time.delta_secs() * effect.speed;
        }
    }
}

/// Registers the generic screen-effect pass.
pub struct ScreenEffectPlugin;

impl Plugin for ScreenEffectPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FullscreenMaterialPlugin::<ScreenEffect>::default())
            .add_systems(Update, advance_screen_effect_time);
        load_internal_asset!(
            app,
            SCREEN_EFFECT_SHADER,
            "screen_effect.wesl",
            Shader::from_wesl
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{
        SCREEN_EFFECT_AMOUNT, SCREEN_EFFECT_INTENSITY, SCREEN_EFFECT_THRESHOLD,
        SCREEN_EFFECT_TINT, ScreenEffect,
    };
    use crate::shader_library::ShaderRole;
    use fiesta_links::{FallbackReason, ValueSource};

    #[test]
    fn screen_effect_parameters_are_marked_fallbacks() {
        for source in [
            SCREEN_EFFECT_AMOUNT,
            SCREEN_EFFECT_THRESHOLD,
            SCREEN_EFFECT_INTENSITY,
        ] {
            match source {
                ValueSource::Fallback { reason, .. } => {
                    assert_eq!(reason, FallbackReason::VisualSignoffOpen)
                }
                _ => panic!("screen-effect scalar must stay a fallback"),
            }
        }
        match SCREEN_EFFECT_TINT {
            ValueSource::Fallback { reason, .. } => {
                assert_eq!(reason, FallbackReason::VisualSignoffOpen)
            }
            _ => panic!("screen-effect tint must stay a fallback"),
        }
    }

    #[test]
    fn role_selection_is_generic() {
        assert_eq!(
            ScreenEffect::from_role(ShaderRole::Grayscale).unwrap().mode,
            super::SCREEN_GRAYSCALE
        );
        assert_eq!(
            ScreenEffect::from_role(ShaderRole::GlowScreen).unwrap().mode,
            super::SCREEN_GLOW
        );
        assert_eq!(
            ScreenEffect::from_role(ShaderRole::SpectralGlow)
                .unwrap()
                .mode,
            super::SCREEN_SPECTRAL_GLOW
        );
        assert!(ScreenEffect::from_role(ShaderRole::Glass).is_none());
    }
}
