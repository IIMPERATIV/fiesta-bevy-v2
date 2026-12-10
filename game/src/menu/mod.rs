//! The account screen (menu build).
//!
//! Clean-room against the 2015 client evidence (`docs/tasks/ui/Done/F4-login-account-screen.md`):
//! the composition comes from the authored `resmenu/account` assets, the
//! placement from the measured client, and the engine crates provide parsing
//! and scene building. No old project code.

mod account;
mod assets;
mod charselect;
mod decor;
mod font;
mod layout;
mod message;
mod options;
mod panels;
mod particle_fixture;
mod particles;
mod scene;
mod startup;
mod transition;

pub use account::LoginEvent;
pub use assets::{MenuProfile, required_relative_paths};
pub use layout::CANVAS;
pub use particle_fixture::{ParticleFixtureArgs, run_particle_fixture};

use std::path::PathBuf;

use bevy::camera::ScalingMode;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, block_on, poll_once};
use fiesta_runtime::map_animation::MapAnimations;
use fiesta_runtime::material::MapMaterial;
use fiesta_runtime::scene_events::AccountReady;
use fiesta_runtime::scene_light::{
    SCENE_OUTPUT_DEBAND, SCENE_OUTPUT_EXPOSURE, SCENE_OUTPUT_TONEMAPPING,
};

use assets::{MenuAssetId, MenuAssetMap};
use startup::{Startup, StartupPhase};

/// Client roots the menu resolves authored assets against.
#[derive(Resource, Clone, Debug)]
pub struct ClientRoots(pub Vec<PathBuf>);

/// Marks every entity the menu owns.
#[derive(Component)]
pub struct MenuRoot;

/// The account screen: background scene, authored panels, decorations and
/// typed text.
pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<account::Account>()
            .init_resource::<account::AccountText>()
            .init_resource::<account::Caret>()
            .init_resource::<options::Options>()
            .init_resource::<options::OptionsText>()
            .init_resource::<options::Dropdown>()
            .init_resource::<message::Messages>()
            .init_resource::<message::MessageText>()
            .init_resource::<transition::TransitionFade>()
            .init_resource::<charselect::CharSelect>()
            .insert_resource(charselect::CharacterStore::from_env())
            .add_message::<charselect::CharSelectEvent>()
            .init_resource::<panels::Panels>()
            .init_resource::<decor::Decor>()
            .init_resource::<scene::Background>()
            .init_resource::<MapAnimations>()
            .add_message::<LoginEvent>()
            .add_message::<message::MessageOutcome>()
            .add_message::<AccountReady>()
            .add_systems(Startup, setup_startup)
            .add_systems(
                Update,
                (
                    (
                        build_account,
                        spawn_menu_text,
                        startup::tick,
                        account::sound_test_hook,
                        startup::show_error,
                        startup::fit,
                        account::env_hooks,
                        charselect::build,
                        account::sync_ambience,
                        options::display_test_hook,
                        decor::stretch_vignette,
                        decor::anchor_license,
                        panels::anchor_input_panel,
                        panels::anchor_top_right_panels,
                        scene::fit_background_fov,
                    )
                        .chain(),
                    (
                        message::drain_script,
                        message::keyboard,
                        options::keyboard,
                        account::keyboard,
                        message::pointer,
                        options::pointer,
                        account::pointer,
                        account::sync_text,
                        charselect::keyboard,
                        charselect::pointer,
                        charselect::sync_text,
                        options::sync_text,
                        message::sync_text,
                    )
                        .chain(),
                    (
                        transition::drive_fade,
                        account::present,
                        decor::present,
                        charselect::present,
                        charselect::fit,
                        transition::present_fade,
                        scene::animate,
                        charselect::animate,
                        scene::drive_particles,
                        scene::drive_authored_effects,
                        account::flow,
                        charselect::flow,
                    )
                        .chain(),
                )
                    .chain(),
            );
    }
}

/// Layer of the screen-space panels and licence strips.
const UI_LAYER: usize = 1;
/// Layer of the vignette. It has its own camera before the UI camera, so the
/// darkround edges always render behind the panels and licence strips.
const VIGNETTE_LAYER: usize = 3;

fn setup_startup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut std_materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut fonts: ResMut<Assets<Font>>,
    roots: Res<ClientRoots>,
    profile: Option<Res<MenuProfile>>,
) {
    let profile = profile
        .map(|profile| (*profile).clone())
        .unwrap_or_else(|| MenuProfile::default_from_roots(roots.0.clone()));
    let assets = MenuAssetMap::from_profile(&profile);
    if std::env::var_os("MENU_ASSET_TRACE").is_some() {
        println!(
            "menu assets: {} registered IDs in profile {} ({}, locale {})",
            MenuAssetId::ALL.len(),
            profile.id,
            profile.label,
            profile.locale.as_deref().unwrap_or("?")
        );
    }
    let font_library = font::FontLibrary::load(&assets, &mut fonts);
    let startup = startup::spawn(
        &mut commands,
        &mut meshes,
        &mut std_materials,
        &mut images,
        &assets,
    );
    commands.insert_resource(profile);
    commands.insert_resource(assets);
    commands.insert_resource(font_library);
    commands.insert_resource(startup);
}

#[allow(clippy::too_many_arguments)]
fn build_account(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MapMaterial>>,
    mut std_materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut animations: ResMut<MapAnimations>,
    mut panels: ResMut<panels::Panels>,
    mut background: ResMut<scene::Background>,
    mut decor: ResMut<decor::Decor>,
    assets: Res<MenuAssetMap>,
    roots: Res<ClientRoots>,
    mut startup: ResMut<Startup>,
) {
    if startup.done || startup.frames_visible == 0 || startup.phase == StartupPhase::Error {
        return;
    }
    // User-requested 0% hold: no asset task, no stage advance, just the splash.
    if startup.holding() {
        return;
    }
    let roots = roots.0.clone();
    let scene_layer = RenderLayers::layer(0);
    let ui_layer = RenderLayers::layer(UI_LAYER);
    let vignette_layer = RenderLayers::layer(VIGNETTE_LAYER);
    let trace = std::env::var_os("MENU_STARTUP_TRACE").is_some();
    let stage_started = std::time::Instant::now();
    let stage_before = startup.stage;

    match startup.stage {
        0 => {
            // Resolve the account inputs, then read and parse every NIF off the
            // main thread. The splash keeps rendering while the task runs.
            let ids = [
                MenuAssetId::AccountBackground,
                MenuAssetId::AccountLoginPanel,
                MenuAssetId::AccountServerList,
                MenuAssetId::AccountExit,
                MenuAssetId::AccountSpawnApps,
                MenuAssetId::AccountOption,
                MenuAssetId::AccountOptionSet,
                MenuAssetId::MessageWindow,
            ];
            let mut requests = Vec::with_capacity(ids.len());
            for id in ids {
                match assets.resolve(id) {
                    Ok(asset) => requests.push((id, asset.path)),
                    Err(error) if id.is_required() => {
                        startup.fail(error.to_string());
                        return;
                    }
                    Err(error) => {
                        eprintln!("menu: optional asset skipped: {error}");
                    }
                }
            }
            let scene_roots = roots.clone();
            let task = AsyncComputeTaskPool::get().spawn(async move {
                let parsed = requests
                    .into_iter()
                    .map(|(id, path)| {
                        let parsed = fiesta_runtime::nif_loader::read_nif(&path)
                            .map(|nif| (path, nif))
                            .map_err(|error| error.to_string());
                        (id, parsed)
                    })
                    .collect::<Vec<_>>();
                let background = parsed
                    .iter()
                    .find(|(id, _)| *id == MenuAssetId::AccountBackground)
                    .and_then(|(_, result)| result.as_ref().ok())
                    .map(|(path, nif)| {
                        let started = std::time::Instant::now();
                        let plan = scene::prepare(nif, path, &scene_roots);
                        if trace {
                            println!(
                                "startup: scene::prepare took {:.1} ms",
                                started.elapsed().as_secs_f64() * 1000.0
                            );
                        }
                        Ok(plan)
                    });
                startup::AccountBuild { parsed, background }
            });
            startup.assets_task = Some(task);
            startup.phase = StartupPhase::Loading;
            startup.stage = 1;
            if trace {
                println!("startup: account NIF parse task started");
            }
        }
        1 => {
            // Poll without blocking. The next checkpoint only fires once every
            // account NIF is parsed.
            let Some(task) = startup.assets_task.as_mut() else {
                return;
            };
            let Some(results) = block_on(poll_once(task)) else {
                return;
            };
            startup.assets_task = None;
            if let Some((id, Err(message))) =
                results.parsed.iter().find(|(_, result)| result.is_err())
            {
                startup.fail(format!("{}: {message}", id.as_str()));
                return;
            }
            startup.parsed = results.parsed;
            startup.background = results.background;
            // The background plan owns everything the scene needs; the parsed
            // 21 MB NIF is not used again and must not stay resident.
            startup
                .parsed
                .retain(|(id, _)| *id != MenuAssetId::AccountBackground);
            if startup.pinned.is_none() {
                startup.progress = startup::STARTUP_STEPS[0];
            }
            startup.stage = 2;
            if trace {
                println!(
                    "startup: account NIFs parsed, progress={:.0}",
                    startup.progress
                );
            }
        }
        2 => {
            // Checkpoint 20: the background scene, lights and cameras.
            let Some(background_plan) = startup.background.take() else {
                startup.fail("account background missing after parse".to_string());
                return;
            };
            let plan = match background_plan {
                Ok(plan) => plan,
                Err(message) => {
                    startup.fail(format!("account background prepare: {message}"));
                    return;
                }
            };
            let apply_started = std::time::Instant::now();
            *background = scene::apply(
                plan,
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut animations,
                &mut std_materials,
            );
            if trace {
                println!(
                    "startup: scene::apply took {:.1} ms",
                    apply_started.elapsed().as_secs_f64() * 1000.0
                );
            }
            if let Some(camera) = background.camera {
                commands.entity(camera).insert(scene_layer);
            }

            // Vignette camera. It renders before the UI camera, so darkround
            // never covers authored panels or licence strips.
            commands.spawn((
                Camera3d::default(),
                SCENE_OUTPUT_TONEMAPPING,
                SCENE_OUTPUT_EXPOSURE,
                SCENE_OUTPUT_DEBAND,
                Projection::Orthographic(OrthographicProjection {
                    scaling_mode: ScalingMode::WindowSize,
                    scale: 1.0,
                    near: 0.1,
                    far: 2000.0,
                    ..OrthographicProjection::default_2d()
                }),
                Camera {
                    order: 1,
                    clear_color: ClearColorConfig::None,
                    ..default()
                },
                Transform::from_translation(layout::canvas_to_world(CANVAS * 0.5, -1000.0))
                    .with_rotation(Quat::from_rotation_x(std::f32::consts::PI)),
                RenderLayers::layer(VIGNETTE_LAYER),
                MenuRoot,
            ));

            // Screen-space camera: canvas drawn 1:1, centred, rolled 180
            // degrees for the +Y-down authored space.
            commands.spawn((
                Camera3d::default(),
                SCENE_OUTPUT_TONEMAPPING,
                SCENE_OUTPUT_EXPOSURE,
                SCENE_OUTPUT_DEBAND,
                Projection::Orthographic(OrthographicProjection {
                    scaling_mode: ScalingMode::WindowSize,
                    scale: 1.0,
                    near: 0.1,
                    far: 2000.0,
                    ..OrthographicProjection::default_2d()
                }),
                Camera {
                    order: 2,
                    clear_color: ClearColorConfig::None,
                    ..default()
                },
                Transform::from_translation(layout::canvas_to_world(CANVAS * 0.5, -1000.0))
                    .with_rotation(Quat::from_rotation_x(std::f32::consts::PI)),
                ui_layer.clone(),
                MenuRoot,
            ));

            // Bevy UI camera for the typed text.
            commands.spawn((
                Camera2d,
                Camera {
                    order: 3,
                    clear_color: ClearColorConfig::None,
                    ..default()
                },
                MenuRoot,
            ));

            if startup.pinned.is_none() {
                startup.progress = startup::STARTUP_STEPS[1];
            }
            startup.stage = 3;
            if trace {
                println!(
                    "startup: background built, progress={:.0}",
                    startup.progress
                );
            }
        }
        3..=9 => {
            // Checkpoint 70: the authored account and overlay panels, one per
            // frame. Optional COMPACT-only assets may be absent from a profile.
            let specs = [
                (
                    MenuAssetId::AccountLoginPanel,
                    layout::INPUT_ORIGIN.value(),
                    -10.0,
                    0usize,
                ),
                (
                    MenuAssetId::AccountServerList,
                    layout::server_origin(),
                    -20.0,
                    1,
                ),
                (
                    MenuAssetId::AccountExit,
                    layout::EXIT_ORIGIN.value(),
                    -30.0,
                    2,
                ),
                (
                    MenuAssetId::AccountSpawnApps,
                    layout::SPAWN_ORIGIN.value(),
                    -15.0,
                    3,
                ),
                (
                    MenuAssetId::AccountOption,
                    layout::OPTION_ORIGIN.value(),
                    -40.0,
                    4,
                ),
                (
                    MenuAssetId::AccountOptionSet,
                    layout::OPTION_SET_ORIGIN.value(),
                    -60.0,
                    5,
                ),
                (
                    MenuAssetId::MessageWindow,
                    layout::MESSAGE_ORIGIN.value(),
                    -70.0,
                    6,
                ),
            ];
            let index = startup.stage - 3;
            let (id, origin, z, slot) = specs[index];
            let Some((path, nif)) = startup.take_parsed(id) else {
                if id.is_required() {
                    startup.fail(format!("{} missing from parsed account", id.as_str()));
                    return;
                }
                if trace {
                    println!("startup: optional panel {} not built", id.as_str());
                }
                startup.stage = index + 4;
                if startup.stage == 10 {
                    if startup.pinned.is_none() {
                        startup.progress = startup::STARTUP_STEPS[2];
                    }
                    if trace {
                        println!("startup: panels built, progress={:.0}", startup.progress);
                    }
                }
                return;
            };
            let panel = panels::spawn_panel(
                &mut commands,
                &mut meshes,
                &mut materials,
                &mut images,
                &mut animations,
                &nif,
                &path,
                &roots,
                origin,
                z,
            );
            for shape in &panel.shapes {
                commands.entity(shape.entity).insert(ui_layer.clone());
            }
            if std::env::var_os("MENU_UI_TRACE").is_some() {
                println!(
                    "menu panel: {} at ({:.1},{:.1}) bounds ({:.1},{:.1})..({:.1},{:.1}) shapes={}",
                    panel.file,
                    panel.origin.x,
                    panel.origin.y,
                    panel.min.x,
                    panel.min.y,
                    panel.max.x,
                    panel.max.y,
                    panel.shapes.len()
                );
            }
            match slot {
                0 => panels.input = Some(panel),
                1 => panels.server = Some(panel),
                2 => panels.exit = Some(panel),
                3 => panels.spawn = Some(panel),
                4 => panels.option = Some(panel),
                5 => panels.options = Some(panel),
                _ => panels.message = Some(panel),
            }
            startup.stage = index + 4;
            if startup.stage == 10 {
                if startup.pinned.is_none() {
                    startup.progress = startup::STARTUP_STEPS[2];
                }
                if trace {
                    println!("startup: panels built, progress={:.0}", startup.progress);
                }
            } else if trace {
                println!("startup: panel {}/{} built", index + 1, specs.len());
            }
        }
        10 => {
            // Checkpoint 90: decor and licence textures.
            let spawned = decor::spawn(
                &mut commands,
                &mut meshes,
                &mut std_materials,
                &mut images,
                &assets,
            );
            let vignette_entity = spawned.vignette.map(|(entity, _)| entity);
            for entity in &spawned.entities {
                if Some(*entity) == vignette_entity {
                    continue;
                }
                commands.entity(*entity).insert(ui_layer.clone());
            }
            if let Some(entity) = vignette_entity {
                commands.entity(entity).insert(vignette_layer.clone());
            }
            *decor = spawned;
            if startup.pinned.is_none() {
                startup.progress = startup::STARTUP_STEPS[3];
            }
            startup.stage = 11;
            if trace {
                println!("startup: decor built, progress={:.0}", startup.progress);
            }
        }
        11 => {
            // Checkpoint 100: the text spawn system runs next in the chain.
            if startup.pinned.is_none() {
                startup.progress = startup::STARTUP_STEPS[4];
            }
            startup.stage = 12;
            if trace {
                println!("startup: account ready, progress={:.0}", startup.progress);
            }
        }
        _ => {}
    }
    if trace && startup.stage != stage_before {
        println!(
            "startup: stage {} took {:.1} ms",
            stage_before,
            stage_started.elapsed().as_secs_f64() * 1000.0
        );
    }
}

/// Spawns the typed text after the final build stage and removes the splash.
/// Kept separate from `build_account` to stay inside Bevy's 16-parameter
/// system limit.
fn spawn_menu_text(
    mut commands: Commands,
    mut startup: ResMut<Startup>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut text: ResMut<account::AccountText>,
    mut caret: ResMut<account::Caret>,
    mut options_text: ResMut<options::OptionsText>,
    mut dropdown: ResMut<options::Dropdown>,
    mut message_text: ResMut<message::MessageText>,
    mut fade: ResMut<transition::TransitionFade>,
    library: Res<font::FontLibrary>,
) {
    if startup.text_spawned || startup.stage != 12 {
        return;
    }
    startup.text_spawned = true;
    account::spawn_text(&mut commands, &mut text, &mut caret, &library);
    options::spawn_text(&mut commands, &mut options_text, &mut dropdown, &library);
    message::spawn_text(&mut commands, &mut message_text, &library);
    transition::spawn_overlay(&mut commands, &mut meshes, &mut materials, &mut fade);
    fade.apply_env();
    if startup.pinned.is_none() {
        // The bar stays at 100% for the user-requested hold; `tick` requests
        // the fade and `drive_fade` calls `startup::finish` while opaque.
        startup.complete_hold_remaining = startup.complete_hold;
        if std::env::var_os("MENU_STARTUP_TRACE").is_some() {
            println!("startup: holding at 100% for {:.1}s", startup.complete_hold);
        }
    }
}
