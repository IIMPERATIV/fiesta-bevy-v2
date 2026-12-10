//! Debug-only post-processing panel (SHADER-008 calibration).
//!
//! Toggle with F9 (or start open with `FIESTA_POST_DEBUG=1`). Sliders write
//! straight into the live `ScenePostProcess` component of the 3D scene
//! camera, so the shared preset sync reapplies the merged pass each frame.
//! Detail offset/gain are material parameters baked at prepare time, so
//! they are applied to every `MapMaterial` asset live instead.
//!
//! "Copy values" prints the current settings as `key=value` lines (and
//! copies them to the clipboard where supported) so the calibrated
//! numbers can be handed back for the permanent preset code.

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection, Tonemapping};
use bevy_egui::{
    EguiContexts, EguiGlobalSettings, EguiPlugin, EguiPrimaryContextPass, PrimaryEguiContext, egui,
};

use fiesta_runtime::material::MapMaterial;
use fiesta_runtime::post_process::{SceneBloom, ScenePostProcess};

#[derive(Resource)]
struct PostDebugState {
    open: bool,
    detail_offset: f32,
    detail_gain: f32,
    applied_offset: f32,
    applied_gain: f32,
    ctx_warned: bool,
}

impl Default for PostDebugState {
    fn default() -> Self {
        // Mirror the scene_build defaults so the sliders start where the
        // scene was prepared with.
        let parse = |key: &str, fallback: f32| {
            std::env::var(key)
                .ok()
                .and_then(|value| value.parse::<f32>().ok())
                .filter(|value| value.is_finite())
                .unwrap_or(fallback)
        };
        Self {
            open: std::env::var_os("FIESTA_POST_DEBUG").is_some(),
            detail_offset: parse("FIESTA_DETAIL_OFFSET", -0.2),
            detail_gain: parse("FIESTA_DETAIL_GAIN", 2.4),
            applied_offset: parse("FIESTA_DETAIL_OFFSET", -0.2),
            applied_gain: parse("FIESTA_DETAIL_GAIN", 2.4),
            ctx_warned: false,
        }
    }
}

pub struct PostDebugPlugin;

impl Plugin for PostDebugPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(EguiPlugin::default())
            // The automatic primary context binds to the first camera
            // created (the menu startup camera) and dies when that camera
            // is despawned at AccountReady. Take manual ownership: one
            // dedicated egui camera for the app lifetime instead.
            .insert_resource(EguiGlobalSettings {
                auto_create_primary_context: false,
                ..Default::default()
            })
            .init_resource::<PostDebugState>()
            .add_systems(Startup, spawn_egui_camera)
            .add_systems(Update, toggle_panel)
            .add_systems(EguiPrimaryContextPass, panel_ui);
    }
}

fn spawn_egui_camera(mut commands: Commands) {
    commands.spawn((
        Camera2d,
        PrimaryEguiContext,
        Camera {
            order: 100,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        // Renders nothing itself; only the egui pass draws through it.
        RenderLayers::none(),
    ));
}

fn toggle_panel(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<PostDebugState>,
) {
    if keys.just_pressed(KeyCode::F9) || keys.just_pressed(KeyCode::Insert) {
        state.open = !state.open;
        eprintln!("post_debug: toggled open={}", state.open);
    }
}

fn panel_ui(
    mut contexts: EguiContexts,
    mut state: ResMut<PostDebugState>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut presets: Query<(Entity, &mut ScenePostProcess)>,
) {
    if !state.open {
        return;
    }
    // Detail formula changes apply to every prepared material at once.
    if state.detail_offset != state.applied_offset || state.detail_gain != state.applied_gain {
        for (_, material) in materials.iter_mut() {
            material.extension.params.detail_offset = state.detail_offset;
            material.extension.params.detail_gain = state.detail_gain;
        }
        state.applied_offset = state.detail_offset;
        state.applied_gain = state.detail_gain;
    }

    let ctx = match contexts.ctx_mut() {
        Ok(ctx) => ctx,
        Err(err) => {
            if !state.ctx_warned {
                state.ctx_warned = true;
                eprintln!("post_debug: egui primary context unavailable: {err:?}");
            }
            return;
        }
    };
    // Several cameras carry a preset (account + charselect backgrounds).
    // Edit the most recently spawned one — that is the camera rendering
    // the current screen — then mirror the result onto all of them so
    // every scene camera follows the panel.
    let mut all: Vec<_> = presets.iter_mut().collect();
    let target_idx = all
        .iter()
        .enumerate()
        .max_by_key(|(_, (entity, _))| entity.index())
        .map(|(index, _)| index);
    let mut preset = target_idx.map(|index| &mut *all[index].1);
    let mut open = state.open;
    egui::Window::new("Post Debug (F9/Insert)")
        .open(&mut open)
        .show(ctx, |ui| {
            ui.heading("Tonemapping / exposure");
            let Some(preset) = preset.as_deref_mut() else {
                ui.label("No ScenePostProcess camera in this scene.");
                detail_controls(ui, &mut state);
                return;
            };
            egui::ComboBox::from_label("Tonemap")
                .selected_text(format!("{:?}", preset.tonemapping))
                .show_ui(ui, |ui| {
                    ui.radio_value(&mut preset.tonemapping, Tonemapping::None, "None");
                    ui.radio_value(&mut preset.tonemapping, Tonemapping::Linear, "Linear");
                    ui.radio_value(
                        &mut preset.tonemapping,
                        Tonemapping::TonyMcMapface,
                        "TonyMcMapface",
                    );
                });

            let grading_on = preset.color_grading.is_some();
            let mut grading_on = grading_on;
            if ui.checkbox(&mut grading_on, "ColorGrading").changed() {
                preset.color_grading = grading_on.then(|| {
                    ColorGrading::with_identical_sections(
                        ColorGradingGlobal::default(),
                        ColorGradingSection::default(),
                    )
                });
            }
            if let Some(grading) = &mut preset.color_grading {
                ui.add(egui::Slider::new(&mut grading.global.exposure, -1.0..=1.0).text("Exposure"));
                ui.add(
                    egui::Slider::new(&mut grading.global.post_saturation, 0.0..=2.0)
                        .text("Saturation"),
                );
                section_controls(ui, "Shadows", &mut grading.shadows);
                section_controls(ui, "Midtones", &mut grading.midtones);
                section_controls(ui, "Highlights", &mut grading.highlights);
            }

            ui.separator();
            ui.heading("Bloom");
            let mut bloom_on = preset.bloom.is_some();
            if ui.checkbox(&mut bloom_on, "Bloom").changed() {
                preset.bloom = bloom_on.then(SceneBloom::default);
            }
            if let Some(bloom) = &mut preset.bloom {
                ui.add(egui::Slider::new(&mut bloom.threshold, 0.0..=1.5).text("Threshold"));
                ui.add(egui::Slider::new(&mut bloom.intensity, 0.0..=3.0).text("Intensity"));
                ui.add(egui::Slider::new(&mut bloom.soft_knee, 0.0..=1.0).text("Soft knee"));
                ui.add(egui::Slider::new(&mut bloom.radius, 0.0..=6.0).text("Radius"));
            }

            ui.separator();
            ui.heading("Detail map (material)");
            detail_controls(ui, &mut state);

            if ui.button("Reset to env preset").clicked() {
                *preset = ScenePostProcess::from_env();
            }
            if ui.button("Copy values").clicked() {
                let text = values_text(preset, &state);
                println!("POSTDEBUG_VALUES\n{text}");
                ctx.copy_text(text);
            }
        });
    state.open = open;
    if let Some(edited) = preset.as_deref().cloned() {
        for (index, (_, other)) in all.iter_mut().enumerate() {
            if Some(index) != target_idx {
                **other = edited.clone();
            }
        }
    }
}

fn detail_controls(ui: &mut egui::Ui, state: &mut PostDebugState) {
    ui.add(egui::Slider::new(&mut state.detail_offset, -0.5..=0.5).text("Detail offset"));
    ui.add(egui::Slider::new(&mut state.detail_gain, 0.0..=4.0).text("Detail gain"));
}

fn section_controls(ui: &mut egui::Ui, label: &str, section: &mut ColorGradingSection) {
    ui.label(label);
    ui.add(egui::Slider::new(&mut section.saturation, 0.0..=2.0).text("Saturation"));
    ui.add(egui::Slider::new(&mut section.contrast, 0.5..=2.0).text("Contrast"));
    ui.add(egui::Slider::new(&mut section.gamma, 0.5..=2.0).text("Gamma"));
    ui.add(egui::Slider::new(&mut section.gain, 0.0..=2.0).text("Gain"));
    ui.add(egui::Slider::new(&mut section.lift, -0.2..=0.2).text("Lift"));
}

fn values_text(preset: &ScenePostProcess, state: &PostDebugState) -> String {
    let mut out = format!(
        "tonemap={:?} detail_offset={:.3} detail_gain={:.3}\n",
        preset.tonemapping, state.detail_offset, state.detail_gain
    );
    if let Some(grading) = &preset.color_grading {
        out += &format!(
            "exposure={:.3} post_saturation={:.3}\n",
            grading.global.exposure, grading.global.post_saturation
        );
        for (name, section) in [
            ("shadows", &grading.shadows),
            ("midtones", &grading.midtones),
            ("highlights", &grading.highlights),
        ] {
            out += &format!(
                "{name}: saturation={:.3} contrast={:.3} gamma={:.3} gain={:.3} lift={:.3}\n",
                section.saturation, section.contrast, section.gamma, section.gain, section.lift
            );
        }
    } else {
        out += "grading=off\n";
    }
    match &preset.bloom {
        Some(bloom) => {
            out += &format!(
                "bloom: threshold={:.3} intensity={:.3} soft_knee={:.3} radius={:.3}\n",
                bloom.threshold, bloom.intensity, bloom.soft_knee, bloom.radius
            );
        }
        None => out += "bloom=off\n",
    }
    out
}
