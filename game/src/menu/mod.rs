//! The account/menu screen, written clean-room against the 2015 client.
//!
//! Nothing here reuses the old menu layer. The composition comes from the
//! authored `resmenu/account` assets, the placement from the measured client
//! (`docs/specs/F4-login.md` §3), and the engine crates provide parsing and
//! scene building. This module owns composition, state, input and the two
//! app-facing events (`LoginEvent::Join` / `Quit`).

mod account;
mod decor;
mod layout;
mod panels;
mod particles;
mod scene;

pub use account::LoginEvent;
pub use layout::CANVAS;

use std::path::PathBuf;

use bevy::camera::ScalingMode;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;

use fiesta_runtime::map_animation::MapAnimations;
use fiesta_runtime::material::MapMaterial;
use fiesta_runtime::nif_loader::read_nif;

use crate::AppMode;

/// Client roots the menu resolves authored assets against.
#[derive(Resource, Clone, Debug)]
pub struct ClientRoots(pub Vec<PathBuf>);

/// Marks every entity the menu owns, so leaving the screen despawns it.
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
            .add_message::<LoginEvent>()
            .add_systems(OnEnter(AppMode::Menu), setup)
            .add_systems(
                Update,
                (
                    account::env_hooks,
                    account::keyboard,
                    account::pointer,
                    account::sync_text,
                    account::present,
                    scene::animate,
                    scene::drive_particles,
                    scene::drive_authored_effects,
                )
                    .chain()
                    .run_if(in_state(AppMode::Menu)),
            )
            .add_systems(OnExit(AppMode::Menu), cleanup);
    }
}

/// Layer of the screen-space panels and decorations.
const UI_LAYER: usize = 1;

fn setup(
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
    roots: Res<ClientRoots>,
) {
    let roots = roots.0.clone();

    // Two layers: the authored 3D scene, and the screen-space UI on top of
    // it. The panel camera draws the canvas 1:1, centred in the window.
    let scene_layer = RenderLayers::layer(0);
    let ui_layer = RenderLayers::layer(UI_LAYER);

    if let Some(path) = asset(&roots, "LoginBackground.nif") {
        if let Ok(nif) = read_nif(&path) {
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
    }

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
        // Canvas and NIF shapes are screen space (+Y down): roll the camera
        // 180 degrees instead of negating every geometry.
        Transform::from_translation(layout::canvas_to_world(CANVAS * 0.5, -1000.0))
            .with_rotation(Quat::from_rotation_x(std::f32::consts::PI)),
        ui_layer.clone(),
        MenuRoot,
    ));

    // Bevy UI nodes (typed text) render to the plain 2D camera.
    commands.spawn((
        Camera2d,
        Camera {
            order: 2,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        MenuRoot,
    ));

    for (file, origin, z, slot) in [
        ("LoginInputPanel.nif", layout::INPUT_ORIGIN.value(), -10.0, 0usize),
        ("LoginServerList.nif", layout::SERVER_ORIGIN.value(), -20.0, 1),
        ("Exit.nif", layout::EXIT_ORIGIN.value(), -30.0, 2),
        ("SpawnAppsButton.nif", layout::SPAWN_ORIGIN.value(), -15.0, 3),
    ] {
        let Some(path) = asset(&roots, file) else {
            eprintln!("menu: account/{file} not found");
            continue;
        };
        let Ok(nif) = read_nif(&path) else {
            eprintln!("menu: account/{file} does not parse");
            continue;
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
            _ => panels.spawn = Some(panel),
        }
    }

    let spawned = decor::spawn(
        &mut commands,
        &mut meshes,
        &mut std_materials,
        &mut images,
        &roots,
    );
    for entity in &spawned.entities {
        commands.entity(*entity).insert(ui_layer.clone());
    }
    *decor = spawned;
    account::spawn_text(&mut commands, &mut text);
}

/// Despawns everything the menu owns.
fn cleanup(mut commands: Commands, roots: Query<Entity, With<MenuRoot>>) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}

/// Resolves one authored account asset through the client roots.
fn asset(roots: &[PathBuf], file: &str) -> Option<std::path::PathBuf> {
    let joined = std::path::Path::new("resmenu").join("account").join(file);
    roots
        .iter()
        .map(|root| root.join(&joined))
        .find(|candidate| candidate.is_file())
}
