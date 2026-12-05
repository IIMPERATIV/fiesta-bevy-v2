//! The account screen (menu build).
//!
//! Clean-room against the 2015 client evidence (`docs/tasks/ui/Done/F4-login-account-screen.md`):
//! the composition comes from the authored `resmenu/account` assets, the
//! placement from the measured client, and the engine crates provide parsing
//! and scene building. No old project code.

mod account;
mod assets;
mod decor;
mod layout;
mod panels;
mod particle_fixture;
mod particles;
mod scene;
mod startup;

pub use account::LoginEvent;
pub use assets::{MenuProfile, required_relative_paths};
pub use layout::CANVAS;
pub use particle_fixture::{ParticleFixtureArgs, run_particle_fixture};

use std::path::PathBuf;

use bevy::camera::ScalingMode;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

use fiesta_runtime::map_animation::MapAnimations;
use fiesta_runtime::material::MapMaterial;
use fiesta_runtime::nif_loader::read_nif;

use assets::{MenuAssetId, MenuAssetMap};
use startup::Startup;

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
            .init_resource::<panels::Panels>()
            .init_resource::<decor::Decor>()
            .init_resource::<scene::Background>()
            .init_resource::<MapAnimations>()
            .add_message::<LoginEvent>()
            .add_systems(Startup, setup_startup)
            .add_systems(
                Update,
                (
                    build_account,
                    startup::tick,
                    startup::fit,
                    account::env_hooks,
                    decor::stretch_vignette,
                    decor::anchor_license,
                    panels::anchor_input_panel,
                    scene::fit_background_fov,
                    account::keyboard,
                    account::pointer,
                    account::sync_text,
                    account::present,
                    scene::animate,
                    scene::drive_particles,
                    scene::drive_authored_effects,
                    account::flow,
                )
                    .chain(),
            );
    }
}

/// Layer of the screen-space panels and decorations.
const UI_LAYER: usize = 1;

fn setup_startup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut std_materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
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
    let startup = startup::spawn(
        &mut commands,
        &mut meshes,
        &mut std_materials,
        &mut images,
        &assets,
    );
    commands.insert_resource(profile);
    commands.insert_resource(assets);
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
    mut text: ResMut<account::AccountText>,
    mut decor: ResMut<decor::Decor>,
    assets: Res<MenuAssetMap>,
    roots: Res<ClientRoots>,
    mut startup: ResMut<Startup>,
) {
    if startup.done || startup.frames_visible == 0 {
        return;
    }
    let roots = roots.0.clone();
    let scene_layer = RenderLayers::layer(0);
    let ui_layer = RenderLayers::layer(UI_LAYER);

    match startup.stage {
        0 => {
            // Checkpoint 10: the account background is resolved and parsed.
            match assets.resolve(MenuAssetId::AccountBackground) {
                Ok(asset) => match read_nif(&asset.path) {
                    Ok(nif) => startup.background = Some((asset.path, nif)),
                    Err(error) => eprintln!("menu: {}: {error}", asset.id.as_str()),
                },
                Err(error) => eprintln!("menu: {error}"),
            }
            if startup.pinned.is_none() {
                startup.progress = startup::STARTUP_STEPS[0];
            }
            startup.stage = 1;
            if std::env::var_os("MENU_STARTUP_TRACE").is_some() {
                println!("startup: background loaded, progress={:.0}", startup.progress);
            }
        }
        1 => {
            // Checkpoint 20: geometry, lights, camera and UI cameras.
            if let Some((path, nif)) = startup.background.take() {
                *background = scene::spawn(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                    &mut animations,
                    &mut std_materials,
                    &nif,
                    &path,
                    &roots,
                );
                if let Some(camera) = background.camera {
                    commands.entity(camera).insert(scene_layer);
                }
            }

            // Screen-space camera: canvas drawn 1:1, centred, rolled 180
            // degrees for the +Y-down authored space.
            commands.spawn((
                Camera3d::default(),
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
                ui_layer.clone(),
                MenuRoot,
            ));

            // Bevy UI camera for the typed text.
            commands.spawn((
                Camera2d,
                Camera {
                    order: 2,
                    clear_color: ClearColorConfig::None,
                    ..default()
                },
                MenuRoot,
            ));

            if startup.pinned.is_none() {
                startup.progress = startup::STARTUP_STEPS[1];
            }
            startup.stage = 2;
            if std::env::var_os("MENU_STARTUP_TRACE").is_some() {
                println!("startup: background built, progress={:.0}", startup.progress);
            }
        }
        2 => {
            // Checkpoint 70: the four authored account panels.
            for (id, origin, z, slot) in [
                (
                    MenuAssetId::AccountLoginPanel,
                    layout::INPUT_ORIGIN.value(),
                    -10.0,
                    0usize,
                ),
                (
                    MenuAssetId::AccountServerList,
                    layout::SERVER_ORIGIN.value(),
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
            ] {
                let asset = match assets.resolve(id) {
                    Ok(asset) => asset,
                    Err(error) => {
                        eprintln!("menu: {error}");
                        continue;
                    }
                };
                let Ok(nif) = read_nif(&asset.path) else {
                    eprintln!("menu: {} does not parse", id.as_str());
                    continue;
                };
                let panel = panels::spawn_panel(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &mut images,
                    &mut animations,
                    &nif,
                    &asset.path,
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
                    _ => panels.spawn = Some(panel),
                }
            }
            if startup.pinned.is_none() {
                startup.progress = startup::STARTUP_STEPS[2];
            }
            startup.stage = 3;
            if std::env::var_os("MENU_STARTUP_TRACE").is_some() {
                println!("startup: panels built, progress={:.0}", startup.progress);
            }
        }
        3 => {
            // Checkpoint 90: decor and licence textures.
            let spawned = decor::spawn(
                &mut commands,
                &mut meshes,
                &mut std_materials,
                &mut images,
                &assets,
            );
            for entity in &spawned.entities {
                commands.entity(*entity).insert(ui_layer.clone());
            }
            *decor = spawned;
            if startup.pinned.is_none() {
                startup.progress = startup::STARTUP_STEPS[3];
            }
            startup.stage = 4;
            if std::env::var_os("MENU_STARTUP_TRACE").is_some() {
                println!("startup: decor built, progress={:.0}", startup.progress);
            }
        }
        4 => {
            // Checkpoint 100: typed text and the reveal.
            account::spawn_text(&mut commands, &mut text);
            if startup.pinned.is_none() {
                startup.progress = startup::STARTUP_STEPS[4];
            }
            startup.stage = 5;
            if std::env::var_os("MENU_STARTUP_TRACE").is_some() {
                println!("startup: account ready, progress={:.0}", startup.progress);
            }
            if startup.pinned.is_none() {
                startup::finish(&mut commands, &mut startup);
            }
        }
        _ => {}
    }
}
