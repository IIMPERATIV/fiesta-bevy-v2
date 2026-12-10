//! SHADER-008 in-game post-process stack.
//!
//! One typed [`ScenePostProcess`] component owns the modern non-vanilla
//! stages (Bloom, ColorGrading, Vignette, ChromaticAberration, FilmGrain,
//! DepthOfField, MotionBlur), the tonemapping choice and one authored
//! [`ScreenEffect`]. The component is attached to the 3D scene camera only;
//! UI, vignette and screen-space cameras keep their output policy.
//!
//! Every aesthetic value is a marked `VISUAL_SIGNOFF_OPEN` fallback: the user
//! requested this preset and has not calibrated a final look yet. Authored
//! effects are selected by shader role, never by a map or screen name.

use bevy::{
    asset::{load_internal_asset, uuid_handle},
    core_pipeline::fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
    post_process::{
        dof::{DepthOfField, DepthOfFieldMode},
        effect_stack::{ChromaticAberration, Vignette},
        motion_blur::MotionBlur,
    },
    prelude::*,
    render::{
        extract_component::ExtractComponent,
        render_resource::ShaderType,
        view::{ColorGrading, ColorGradingGlobal, ColorGradingSection, DebandDither, Tonemapping},
        RenderApp,
    },
    shader::{Shader, ShaderRef},
};
use fiesta_links::{FallbackReason, ValueSource};

use crate::screen_effect::ScreenEffect;
use crate::scene_light::SCENE_OUTPUT_EXPOSURE;
use crate::shader_library::ShaderRole;

/// The modern stages are a user-requested visual extension. None of these
/// values has an authored NIF link, so every stage carries the same stable
/// fallback reason until the user signs off a look.
const PRESET_REASON: FallbackReason = FallbackReason::VisualSignoffOpen;

pub const SCENE_BLOOM_SHADER: Handle<Shader> =
    uuid_handle!("5f2a7c41-9b3d-4e68-a1c2-7d9e0b4f6a58");
pub const FILM_GRAIN_SHADER: Handle<Shader> =
    uuid_handle!("4e9b2d10-7c3a-4f68-8d21-6b5e0c9a3f47");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostMode {
    Off,
    Bloom,
    Grade,
    Full,
}

impl PostMode {
    pub fn from_env() -> Self {
        // The user-requested stack is on by default; FIESTA_POST=off returns
        // to the ungraded signed-off look. DepthOfField and MotionBlur stay
        // opt-in (FIESTA_DOF / FIESTA_MOTION) because their prepasses
        // flickered on the animated menu camera; see `from_env` below.
        match std::env::var("FIESTA_POST").as_deref() {
            Ok("off") => Self::Off,
            Ok("bloom") => Self::Bloom,
            Ok("grade") => Self::Grade,
            _ => Self::Full,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Bloom => "bloom",
            Self::Grade => "grade",
            Self::Full => "full",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutlineMode {
    Off,
    Authored,
    Forced,
}

impl OutlineMode {
    pub fn from_env() -> Self {
        // Temporarily off by default; FIESTA_OUTLINE=authored restores the
        // authored-Line path, FIESTA_OUTLINE=1 forces it for inspection.
        match std::env::var("FIESTA_OUTLINE").as_deref() {
            Ok("authored") => Self::Authored,
            Ok("1") | Ok("forced") => Self::Forced,
            _ => Self::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Authored => "authored",
            Self::Forced => "forced",
        }
    }
}

/// One typed preset. Cloneable so the sync system can insert the Bevy
/// components without consuming the source of truth.
#[derive(Component, Clone)]
pub struct ScenePostProcess {
    pub mode: PostMode,
    pub bloom: Option<SceneBloom>,
    pub color_grading: Option<ColorGrading>,
    pub vignette: Option<Vignette>,
    pub chromatic_aberration: Option<ChromaticAberration>,
    pub film_grain: Option<FilmGrain>,
    pub depth_of_field: Option<DepthOfField>,
    pub motion_blur: Option<MotionBlur>,
    pub tonemapping: Tonemapping,
    /// The authored screen effect (GlowScreen/Grayscale/SpectralGlow).
    pub authored: Option<ScreenEffect>,
    pub authored_source: &'static str,
    pub outline: OutlineMode,
    pub trace: bool,
}

impl Default for ScenePostProcess {
    fn default() -> Self {
        Self::from_env()
    }
}

impl ScenePostProcess {
    /// Reads the A/B switches. The default is the full user-requested preset.
    pub fn from_env() -> Self {
        let mode = PostMode::from_env();
        // Graded modes need a real tonemapping transform: `None` disables
        // grading, exposure and dither in Bevy. An explicit `none` still
        // selects the raw A/B path; unset follows the preset mode.
        let tonemapping = match std::env::var("FIESTA_TONEMAP").as_deref() {
            Ok("none") => Tonemapping::None,
            Ok("tony") => Tonemapping::TonyMcMapface,
            Ok("linear") => Tonemapping::Linear,
            _ if mode == PostMode::Off => Tonemapping::None,
            _ => Tonemapping::Linear,
        };
        let (authored, authored_source) = match std::env::var("FIESTA_POST_EFFECT").as_deref() {
            Ok("glow") => (Some(ScreenEffect::glow()), "forced:glow"),
            Ok("grayscale") => (Some(ScreenEffect::grayscale()), "forced:grayscale"),
            Ok("spectral") => (Some(ScreenEffect::spectral_glow()), "forced:spectral"),
            _ => (None, "none"),
        };
        let mut preset = Self::from_config(mode, tonemapping, authored, authored_source);
        // DepthOfField and MotionBlur are prepass stages that flickered
        // on/off on the animated menu camera (measured 2026-12-10: the
        // `full` capture toggles between discrete brightness states while
        // `grade` without them is stable). They stay available as opt-in
        // stages instead of riding along in every Full preset.
        if std::env::var_os("FIESTA_DOF").is_none() {
            preset.depth_of_field = None;
        }
        if std::env::var_os("FIESTA_MOTION").is_none() {
            preset.motion_blur = None;
        }
        preset
    }

    /// Typed constructor used by tests and by callers that already resolved
    /// the switches. It applies the same stage selection as `from_env`.
    pub fn from_config(
        mode: PostMode,
        tonemapping: Tonemapping,
        authored: Option<ScreenEffect>,
        authored_source: &'static str,
    ) -> Self {
        let off = |name: &str| std::env::var_os(name).is_some();
        let bloom = matches!(mode, PostMode::Bloom | PostMode::Grade | PostMode::Full)
            .then(bloom_stage)
            .filter(|_| !off("FIESTA_NO_BLOOM"));
        let graded = matches!(mode, PostMode::Grade | PostMode::Full);
        let full = mode == PostMode::Full;
        Self {
            mode,
            bloom,
            color_grading: graded
                .then(color_grading_stage)
                .filter(|_| !off("FIESTA_NO_GRADING")),
            vignette: graded.then(vignette_stage).filter(|_| !off("FIESTA_NO_VIGNETTE")),
            // Film grain and chromatic aberration are opt-in only: the
            // user removed them from the default look (2026-12-10). The
            // stages stay typed and switchable for A/B inspection.
            chromatic_aberration: graded
                .then(chromatic_aberration_stage)
                .filter(|_| std::env::var_os("FIESTA_CA").is_some()),
            film_grain: graded
                .then(film_grain_stage)
                .filter(|_| std::env::var_os("FIESTA_GRAIN").is_some()),
            depth_of_field: full
                .then(depth_of_field_stage)
                .filter(|_| !off("FIESTA_NO_DOF")),
            motion_blur: full
                .then(motion_blur_stage)
                .filter(|_| !off("FIESTA_NO_MOTION")),
            tonemapping,
            authored,
            authored_source,
            outline: OutlineMode::from_env(),
            trace: std::env::var_os("FIESTA_POST_TRACE").is_some(),
        }
    }

    /// Selects an authored screen effect from the composed scene's shader
    /// roles. An explicit `FIESTA_POST_EFFECT` force wins over authored data.
    /// Authored effects are scene content, not part of the modern preset,
    /// so they attach even when the preset mode is Off.
    pub fn with_authored_roles(mut self, roles: &[ShaderRole]) -> Self {
        if self.authored.is_some() {
            return self;
        }
        for role in roles {
            if let Some(effect) = ScreenEffect::from_role(*role) {
                self.authored = Some(effect);
                self.authored_source = role_label(*role);
                return self;
            }
        }
        self
    }

    pub fn trace(&self) -> String {
        let tonemap = match self.tonemapping {
            Tonemapping::None => "None",
            Tonemapping::Linear => "Linear",
            Tonemapping::TonyMcMapface => "TonyMcMapface",
            _ => "other",
        };
        let grading = match (&self.color_grading, self.tonemapping) {
            (Some(_), Tonemapping::None) => "requested(disabled by None)",
            (Some(_), _) => "on",
            (None, _) => "off",
        };
        let stage = |enabled: bool| if enabled { "on" } else { "off" };
        let line = format!(
            "post: preset={} tonemap={} bloom={} grading={} vignette={} ca={} grain={} dof={} motion={} authored={} outline={} source=VISUAL_SIGNOFF_OPEN",
            self.mode.label(),
            tonemap,
            stage(self.bloom.is_some()),
            grading,
            stage(self.vignette.is_some()),
            stage(self.chromatic_aberration.is_some()),
            stage(self.film_grain.is_some()),
            stage(self.depth_of_field.is_some()),
            stage(self.motion_blur.is_some()),
            self.authored_source,
            self.outline.label(),
        );
        let mut out = line;
        out.push_str("\npost authored candidates: haze=none(no effect/mask) dof2015=none(MaskMap01 absent) afterimage=none(no effect; not motion blur)");
        out
    }
}

fn bloom_stage() -> SceneBloom {
    let source: ValueSource<SceneBloom> = ValueSource::Fallback {
        value: SceneBloom {
            intensity: BLOOM_INTENSITY.value(),
            threshold: BLOOM_THRESHOLD.value(),
            soft_knee: BLOOM_SOFT_KNEE.value(),
            radius: BLOOM_RADIUS.value(),
            composite_mode: BLOOM_COMPOSITE_ADDITIVE,
            _padding: Vec3::ZERO,
        },
        reason: PRESET_REASON,
    };
    source.value_ref().clone()
}

fn color_grading_stage() -> ColorGrading {
    // Contrast calibration against the original-client terrace capture
    // (2026-12-10, user-supplied hex samples + side-by-side): the
    // original runs a wider spread — brighter highlights (sky, water,
    // white furniture) with deeper shadows — while the port sat flat
    // in the middle. Exposure and highlight gain go up, shadow gain
    // stays down, midtones stay near the measured stone targets
    // (statue #B9A686, ledge #938876). Still a `VISUAL_SIGNOFF_OPEN`
    // fallback until the user signs off the look.
    let section = |saturation: f32, contrast: f32, gamma: f32, gain: f32, lift: f32| {
        ColorGradingSection {
            saturation,
            contrast,
            gamma,
            gain,
            lift,
        }
    };
    let source: ValueSource<ColorGrading> = ValueSource::Fallback {
        value: ColorGrading {
            global: ColorGradingGlobal {
                exposure: 0.05,
                temperature: 0.0,
                tint: 0.0,
                hue: 0.0,
                post_saturation: 1.12,
                midtones_range: 0.2..0.7,
            },
            shadows: section(1.1, 1.25, 1.0, 0.5, -0.04),
            midtones: section(1.12, 1.08, 1.0, 0.92, 0.0),
            highlights: section(1.0, 1.15, 1.0, 1.5, 0.0),
        },
        reason: PRESET_REASON,
    };
    source.value_ref().clone()
}

fn vignette_stage() -> Vignette {
    let source: ValueSource<Vignette> = ValueSource::Fallback {
        value: Vignette {
            intensity: 0.3,
            radius: 0.8,
            smoothness: 5.0,
            roundness: 1.0,
            center: Vec2::new(0.5, 0.5),
            edge_compensation: 1.0,
            color: Color::BLACK,
        },
        reason: PRESET_REASON,
    };
    source.value_ref().clone()
}

fn chromatic_aberration_stage() -> ChromaticAberration {
    let source: ValueSource<ChromaticAberration> = ValueSource::Fallback {
        value: ChromaticAberration {
            color_lut: None,
            intensity: 0.002,
            max_samples: 4,
        },
        reason: PRESET_REASON,
    };
    source.value_ref().clone()
}

fn depth_of_field_stage() -> DepthOfField {
    let source: ValueSource<DepthOfField> = ValueSource::Fallback {
        value: DepthOfField {
            mode: DepthOfFieldMode::Gaussian,
            focal_distance: 800.0,
            sensor_height: 0.01866,
            aperture_f_stops: 2.8,
            max_circle_of_confusion_diameter: 8.0,
            max_depth: 20_000.0,
        },
        reason: PRESET_REASON,
    };
    source.value_ref().clone()
}

fn motion_blur_stage() -> MotionBlur {
    let source: ValueSource<MotionBlur> = ValueSource::Fallback {
        value: MotionBlur {
            shutter_angle: 0.5,
            // Per-direction sample count; 1 was a degenerate pass that
            // darkened moving pixels without blur.
            samples: 8,
        },
        reason: PRESET_REASON,
    };
    source.value_ref().clone()
}

fn film_grain_stage() -> FilmGrain {
    FilmGrain::default()
}

fn role_label(role: ShaderRole) -> &'static str {
    match role {
        ShaderRole::GlowScreen => "authored:GlowScreen",
        ShaderRole::Grayscale => "authored:Grayscale",
        ShaderRole::SpectralGlow => "authored:SpectralGlow",
        _ => "authored",
    }
}

// Starting calibration, measured against the login capture: the previous
// 0.9 threshold at 0.04 intensity was invisible on the clamped LDR output.
// Still `VISUAL_SIGNOFF_OPEN` fallbacks until the user calibrates the look.
pub const BLOOM_INTENSITY: ValueSource<f32> = ValueSource::Fallback {
    value: 1.1,
    reason: PRESET_REASON,
};
pub const BLOOM_THRESHOLD: ValueSource<f32> = ValueSource::Fallback {
    value: 0.75,
    reason: PRESET_REASON,
};
pub const BLOOM_SOFT_KNEE: ValueSource<f32> = ValueSource::Fallback {
    value: 0.2,
    reason: PRESET_REASON,
};
pub const BLOOM_RADIUS: ValueSource<f32> = ValueSource::Fallback {
    value: 2.0,
    reason: PRESET_REASON,
};
/// `0` energy-conserving, `1` additive. Additive matches the old-school
/// prefiltered look the preset targets.
pub const BLOOM_COMPOSITE_ADDITIVE: u32 = 1;

/// Bloom without Bevy's `Hdr` requirement. Bevy's `Bloom` camera component
/// requires `Hdr`; on the menu's multi-camera composite that turns the 3D
/// scene black on this Bevy/wgpu build. This fullscreen pass implements the
/// same typed controls (intensity, threshold, soft knee, radius, composite
/// mode) in the existing `FullscreenMaterial` path.
#[derive(Component, ExtractComponent, Clone, Copy, Debug, ShaderType)]
#[extract_app(RenderApp)]
pub struct SceneBloom {
    pub intensity: f32,
    pub threshold: f32,
    pub soft_knee: f32,
    pub radius: f32,
    pub composite_mode: u32,
    pub _padding: Vec3,
}

impl Default for SceneBloom {
    fn default() -> Self {
        bloom_stage()
    }
}

impl FullscreenMaterial for SceneBloom {
    fn fragment_shader() -> ShaderRef {
        SCENE_BLOOM_SHADER.into()
    }
}

/// Registers the bloom fullscreen pass.
pub struct SceneBloomPlugin;

impl Plugin for SceneBloomPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FullscreenMaterialPlugin::<SceneBloom>::default());
        load_internal_asset!(
            app,
            SCENE_BLOOM_SHADER,
            "scene_bloom.wesl",
            Shader::from_wesl
        );
    }
}

/// Film Grain is not a Bevy 0.20 component; it is a real fullscreen material.
#[derive(Component, ExtractComponent, Clone, Copy, Debug, ShaderType)]
#[extract_app(RenderApp)]
pub struct FilmGrain {
    pub intensity: f32,
    pub size: f32,
    pub time: f32,
    pub speed: f32,
}

pub const FILM_GRAIN_INTENSITY: ValueSource<f32> = ValueSource::Fallback {
    value: 0.012,
    reason: PRESET_REASON,
};
pub const FILM_GRAIN_SIZE: ValueSource<f32> = ValueSource::Fallback {
    value: 1.0,
    reason: PRESET_REASON,
};
pub const FILM_GRAIN_SPEED: ValueSource<f32> = ValueSource::Fallback {
    value: 8.0,
    reason: PRESET_REASON,
};

impl Default for FilmGrain {
    fn default() -> Self {
        Self {
            intensity: FILM_GRAIN_INTENSITY.value(),
            size: FILM_GRAIN_SIZE.value(),
            time: 0.0,
            speed: FILM_GRAIN_SPEED.value(),
        }
    }
}

impl FullscreenMaterial for FilmGrain {
    fn fragment_shader() -> ShaderRef {
        FILM_GRAIN_SHADER.into()
    }
}

fn advance_film_grain_time(mut grains: Query<&mut FilmGrain>, time: Res<Time>) {
    for mut grain in &mut grains {
        grain.time += time.delta_secs() * grain.speed;
    }
}

/// Registers the film-grain pass.
pub struct FilmGrainPlugin;

impl Plugin for FilmGrainPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FullscreenMaterialPlugin::<FilmGrain>::default())
            .add_systems(Update, advance_film_grain_time);
        load_internal_asset!(
            app,
            FILM_GRAIN_SHADER,
            "film_grain.wesl",
            Shader::from_wesl
        );
    }
}

/// Shader handle for the merged scene post pass.
pub const SCENE_POST_SHADER: Handle<Shader> = uuid_handle!("8c1d5e72-3a94-4b6f-9d20-5e7a1c3b8f46");

/// Flag bits for `ScenePostPass::flags`, mirrored in `scene_post.wesl`.
pub const POST_FLAG_BLOOM: u32 = 1;
pub const POST_FLAG_GRAIN: u32 = 2;
pub const POST_FLAG_VIGNETTE: u32 = 4;
pub const POST_FLAG_CA: u32 = 8;
pub const POST_FLAG_SCREEN: u32 = 16;

/// The merged fullscreen pass: bloom, authored screen effect, vignette,
/// chromatic aberration and film grain in one shader, applied in a fixed
/// order on the sampled source. Stacking separate `FullscreenMaterial`
/// passes made the effective stage set frame-dependent (measured on the
/// menu camera, 2026-12-10: discrete brightness states toggling in
/// irregular bursts), so the game path uses this single pass instead.
/// Field order is the WGSL uniform layout; do not reorder.
#[derive(Component, ExtractComponent, Clone, Copy, Debug, ShaderType)]
#[extract_app(RenderApp)]
pub struct ScenePostPass {
    pub bloom_intensity: f32,
    pub bloom_threshold: f32,
    pub bloom_soft_knee: f32,
    pub bloom_radius: f32,
    pub grain_intensity: f32,
    pub grain_size: f32,
    pub grain_time: f32,
    pub screen_mode: u32,
    pub screen_amount: f32,
    pub screen_threshold: f32,
    pub screen_intensity: f32,
    pub screen_time: f32,
    pub vignette_intensity: f32,
    pub vignette_radius: f32,
    pub vignette_smoothness: f32,
    pub vignette_roundness: f32,
    pub ca_intensity: f32,
    pub vignette_center_x: f32,
    pub vignette_center_y: f32,
    pub edge_compensation: f32,
    pub flags: u32,
    pub grain_speed: f32,
    pub screen_speed: f32,
    pub _pad: f32,
    pub tint: Vec4,
}

impl Default for ScenePostPass {
    fn default() -> Self {
        Self {
            bloom_intensity: 0.0,
            bloom_threshold: 0.0,
            bloom_soft_knee: 0.0,
            bloom_radius: 0.0,
            grain_intensity: 0.0,
            grain_size: 1.0,
            grain_time: 0.0,
            screen_mode: 0,
            screen_amount: 0.0,
            screen_threshold: 0.0,
            screen_intensity: 0.0,
            screen_time: 0.0,
            vignette_intensity: 0.0,
            vignette_radius: 0.8,
            vignette_smoothness: 5.0,
            vignette_roundness: 1.0,
            ca_intensity: 0.0,
            vignette_center_x: 0.5,
            vignette_center_y: 0.5,
            edge_compensation: 1.0,
            flags: 0,
            grain_speed: 0.0,
            screen_speed: 0.0,
            _pad: 0.0,
            tint: Vec4::ZERO,
        }
    }
}

impl ScenePostPass {
    /// Folds a typed preset into the merged pass. Returns `None` when no
    /// merged stage is enabled, so the camera carries no pass at all.
    pub fn from_preset(preset: &ScenePostProcess) -> Option<Self> {
        let mut pass = Self::default();
        if let Some(bloom) = &preset.bloom {
            pass.flags |= POST_FLAG_BLOOM;
            pass.bloom_intensity = bloom.intensity;
            pass.bloom_threshold = bloom.threshold;
            pass.bloom_soft_knee = bloom.soft_knee;
            pass.bloom_radius = bloom.radius;
        }
        if let Some(grain) = &preset.film_grain {
            pass.flags |= POST_FLAG_GRAIN;
            pass.grain_intensity = grain.intensity;
            pass.grain_size = grain.size;
            pass.grain_time = grain.time;
            pass.grain_speed = grain.speed;
        }
        if let Some(vignette) = &preset.vignette {
            pass.flags |= POST_FLAG_VIGNETTE;
            pass.vignette_intensity = vignette.intensity;
            pass.vignette_radius = vignette.radius;
            pass.vignette_smoothness = vignette.smoothness;
            pass.vignette_roundness = vignette.roundness;
            pass.vignette_center_x = vignette.center.x;
            pass.vignette_center_y = vignette.center.y;
            pass.edge_compensation = vignette.edge_compensation;
        }
        if let Some(ca) = &preset.chromatic_aberration {
            pass.flags |= POST_FLAG_CA;
            pass.ca_intensity = ca.intensity;
        }
        if let Some(effect) = &preset.authored {
            pass.flags |= POST_FLAG_SCREEN;
            pass.screen_mode = effect.mode;
            pass.screen_amount = effect.amount;
            pass.screen_threshold = effect.threshold;
            pass.screen_intensity = effect.intensity;
            pass.screen_time = effect.time;
            pass.screen_speed = effect.speed;
            pass.tint = effect.tint;
        }
        (pass.flags != 0).then_some(pass)
    }
}

impl FullscreenMaterial for ScenePostPass {
    fn fragment_shader() -> ShaderRef {
        SCENE_POST_SHADER.into()
    }
}

fn advance_scene_post_time(mut passes: Query<&mut ScenePostPass>, time: Res<Time>) {
    for mut pass in &mut passes {
        if pass.flags & POST_FLAG_GRAIN != 0 {
            pass.grain_time += time.delta_secs() * pass.grain_speed;
        }
        if pass.flags & POST_FLAG_SCREEN != 0 {
            pass.screen_time += time.delta_secs() * pass.screen_speed;
        }
    }
}

/// Registers the merged scene post pass.
pub struct ScenePostPassPlugin;

impl Plugin for ScenePostPassPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FullscreenMaterialPlugin::<ScenePostPass>::default())
            .add_systems(Update, advance_scene_post_time);
        load_internal_asset!(
            app,
            SCENE_POST_SHADER,
            "scene_post.wesl",
            Shader::from_wesl
        );
    }
}

/// Applies the typed preset to the scene camera and removes stages that are
/// disabled. `Changed<ScenePostProcess>` keeps this cheap after startup.
fn sync_scene_post_process(
    mut commands: Commands,
    query: Query<(Entity, &ScenePostProcess), Changed<ScenePostProcess>>,
) {
    for (entity, preset) in &query {
        let mut entity = commands.entity(entity);
        // One merged pass instead of stacked fullscreen materials; remove
        // the legacy per-stage components so an upgraded camera cannot run
        // both paths at once.
        entity.remove::<SceneBloom>();
        entity.remove::<FilmGrain>();
        entity.remove::<ScreenEffect>();
        entity.remove::<Vignette>();
        entity.remove::<ChromaticAberration>();
        if let Some(pass) = ScenePostPass::from_preset(preset) {
            entity.insert(pass);
        } else {
            entity.remove::<ScenePostPass>();
        }
        if preset.tonemapping == Tonemapping::None {
            entity.remove::<ColorGrading>();
            entity.insert(DebandDither::Disabled);
        } else {
            if let Some(grading) = &preset.color_grading {
                entity.insert(grading.clone());
            } else {
                entity.remove::<ColorGrading>();
            }
            entity.insert(SCENE_OUTPUT_EXPOSURE);
            entity.insert(DebandDither::Enabled);
        }
        if let Some(dof) = preset.depth_of_field {
            entity.insert(dof);
        } else {
            entity.remove::<DepthOfField>();
        }
        if let Some(motion) = &preset.motion_blur {
            entity.insert(motion.clone());
        } else {
            entity.remove::<MotionBlur>();
        }
        entity.insert(preset.tonemapping);
    }
}

/// Adds the preset sync and the merged scene post pass. The older
/// per-effect plugins (`SceneBloomPlugin`, `FilmGrainPlugin`,
/// `ScreenEffectPlugin`) stay available for examples but are not stacked
/// on the game camera: separate fullscreen passes made the effective
/// stage set frame-dependent.
pub struct ScenePostProcessPlugin;

impl Plugin for ScenePostProcessPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ScenePostPassPlugin)
            .add_systems(Update, sync_scene_post_process);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_stages_follow_the_typed_mode() {
        let full = ScenePostProcess::from_config(
            PostMode::Full,
            Tonemapping::TonyMcMapface,
            None,
            "none",
        );
        assert!(full.bloom.is_some());
        assert!(full.color_grading.is_some());
        assert!(full.vignette.is_some());
        // Grain and CA are opt-in now (user removed them from the look).
        assert!(full.chromatic_aberration.is_none());
        assert!(full.film_grain.is_none());
        assert!(full.depth_of_field.is_some());
        assert!(full.motion_blur.is_some());

        let bloom =
            ScenePostProcess::from_config(PostMode::Bloom, Tonemapping::Linear, None, "none");
        assert!(bloom.bloom.is_some());
        assert!(bloom.color_grading.is_none());
        assert!(bloom.depth_of_field.is_none());

        let off =
            ScenePostProcess::from_config(PostMode::Off, Tonemapping::None, None, "none");
        assert!(off.bloom.is_none());
        assert!(off.color_grading.is_none());
    }

    #[test]
    fn forced_authored_effect_wins_over_scene_roles() {
        let preset = ScenePostProcess::from_config(
            PostMode::Full,
            Tonemapping::Linear,
            Some(ScreenEffect::grayscale()),
            "forced:grayscale",
        );
        assert_eq!(preset.authored_source, "forced:grayscale");
        assert_eq!(
            preset.authored.unwrap().mode,
            crate::screen_effect::SCREEN_GRAYSCALE
        );
    }

    #[test]
    fn authored_roles_select_the_first_screen_effect() {
        let preset = ScenePostProcess::from_config(
            PostMode::Full,
            Tonemapping::Linear,
            None,
            "none",
        )
        .with_authored_roles(&[ShaderRole::Grayscale, ShaderRole::GlowScreen]);
        assert_eq!(preset.authored_source, "authored:Grayscale");
        assert_eq!(
            preset.authored.unwrap().mode,
            crate::screen_effect::SCREEN_GRAYSCALE
        );
    }

    #[test]
    fn authored_roles_attach_even_when_preset_is_off() {
        let preset = ScenePostProcess::from_config(PostMode::Off, Tonemapping::None, None, "none")
            .with_authored_roles(&[ShaderRole::GlowScreen]);
        assert_eq!(preset.authored_source, "authored:GlowScreen");
        assert_eq!(
            preset.authored.unwrap().mode,
            crate::screen_effect::SCREEN_GLOW
        );
    }

    #[test]
    fn merged_pass_folds_preset_stages_into_one_component() {
        let preset = ScenePostProcess::from_config(
            PostMode::Full,
            Tonemapping::Linear,
            Some(ScreenEffect::grayscale()),
            "forced:grayscale",
        );
        let pass = ScenePostPass::from_preset(&preset).expect("full preset has stages");
        assert_ne!(pass.flags & POST_FLAG_BLOOM, 0);
        assert_eq!(pass.flags & POST_FLAG_GRAIN, 0);
        assert_ne!(pass.flags & POST_FLAG_VIGNETTE, 0);
        assert_eq!(pass.flags & POST_FLAG_CA, 0);
        assert_ne!(pass.flags & POST_FLAG_SCREEN, 0);
        assert_eq!(pass.screen_mode, crate::screen_effect::SCREEN_GRAYSCALE);

        let off =
            ScenePostProcess::from_config(PostMode::Off, Tonemapping::None, None, "none");
        assert!(ScenePostPass::from_preset(&off).is_none());
    }

    #[test]
    fn tonemap_none_trace_marks_grading_disabled() {
        let preset = ScenePostProcess::from_config(
            PostMode::Full,
            Tonemapping::None,
            None,
            "none",
        );
        assert!(preset.trace().contains("tonemap=None"));
        assert!(preset.trace().contains("disabled by None"));
    }
}




