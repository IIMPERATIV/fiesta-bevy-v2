//! Account-screen decorations: the authored vignette and publisher bar.
//!
//! `darkround.tga` is authored 1024x768 with a transparent centre (alpha up
//! to 209): the vignette is deterministic from the texture. The 2015
//! `Publisher.tga` carries the gamigo mark and is anchored to the left screen
//! edge; `aragon.tga` carries the OnsOn/gamigo copyright and is anchored to
//! the right screen edge. Both keep the authored bottom padding and their own
//! texture scale. There is no black band behind them; the scene shows through.
//! `age12.tga` is fully transparent in the 2015 install and is not drawn.

use bevy::math::{Affine2, Mat2};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fiesta_links::ValueSource;
use fiesta_runtime::texture::load_image;

use super::assets::{MenuAssetId, MenuAssetMap};
use super::account::{Account, Screen};
use super::layout;
use super::MenuRoot;

/// Which screen corner a licence strip belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LicenseAnchor {
    Left,
    Right,
}

/// One authored licence strip with the quad size the screen anchor needs.
#[derive(Clone, Debug)]
pub struct LicenseStrip {
    pub entity: Entity,
    pub size: Vec2,
    pub anchor: LicenseAnchor,
}

/// Entities of the decoration layer.
#[derive(Resource, Default)]
pub struct Decor {
    pub entities: Vec<Entity>,
    /// The authored vignette quad and its texture size. The quad is scaled to
    /// the window instead of the 1024x768 canvas so the dark edges reach every
    /// window border, including 16:9 and wider aspects.
    pub vignette: Option<(Entity, Vec2)>,
    /// Publisher (left) and aragon (right) strips, each anchored to its own
    /// window corner.
    pub license: Vec<LicenseStrip>,
}

/// Scale that turns the authored vignette quad into a window-filling quad.
/// Window and texture sizes are in the same 1:1 UI pixels.
pub fn vignette_scale(window: Vec2, texture: Vec2) -> Vec2 {
    Vec2::new(
        window.x / texture.x.max(1.0),
        window.y / texture.y.max(1.0),
    )
}

/// Keeps `darkround.tga` locked to the current window edges. The UI camera is
/// 1:1 pixels, so this is a direct window/texture ratio and stretches with the
/// window aspect.
pub fn stretch_vignette(
    windows: Query<&Window, With<PrimaryWindow>>,
    decor: Res<Decor>,
    mut transforms: Query<&mut Transform>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Some((entity, texture_size)) = decor.vignette else {
        return;
    };
    let Ok(mut transform) = transforms.get_mut(entity) else {
        return;
    };
    let scale = vignette_scale(Vec2::new(window.width(), window.height()), texture_size);
    let scale = Vec3::new(scale.x, scale.y, 1.0);
    if transform.scale != scale {
        transform.scale = scale;
    }
}

/// Authored bottom padding of the 2015 licence band: `CANVAS.y - (718 + 32)`.
pub const LICENSE_MARGIN: f32 = 18.0;

/// Screen-space centre of one licence strip. Publisher is left-bound to the
/// left screen edge; aragon is right-bound to the right screen edge. Both keep
/// the authored bottom padding, using their own texture height.
pub fn license_screen_center(
    window: Vec2,
    size: Vec2,
    anchor: LicenseAnchor,
) -> Vec2 {
    let x = match anchor {
        LicenseAnchor::Left => size.x * 0.5,
        LicenseAnchor::Right => window.x - size.x * 0.5,
    };
    Vec2::new(x, window.y - LICENSE_MARGIN - size.y * 0.5)
}

/// Anchors each licence strip to its own screen corner. The vignette is on a
/// separate camera/layer, so these strips always render in front of it.
pub fn anchor_license(
    windows: Query<&Window, With<PrimaryWindow>>,
    decor: Res<Decor>,
    mut transforms: Query<&mut Transform>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let window_size = Vec2::new(window.width(), window.height());
    for strip in &decor.license {
        let center = license_screen_center(window_size, strip.size, strip.anchor);
        let canvas = layout::window_to_canvas(window_size, center);
        if let Ok(mut transform) = transforms.get_mut(strip.entity) {
            let z = transform.translation.z;
            transform.translation = layout::canvas_to_world(canvas, z);
        }
    }
}

/// Vignette covers the canvas; the texture is authored 1024x768.
pub const VIGNETTE_ORIGIN: ValueSource<Vec2> = ValueSource::Measured {
    value: Vec2::ZERO,
    evidence: "darkround.tga is authored 1024x768 = the canvas",
};

/// Left publisher strip (`Publisher.tga`, 512x32) at the measured bar top.
pub const PUBLISHER_ORIGIN: ValueSource<Vec2> = ValueSource::Measured {
    value: Vec2::new(0.0, 718.0),
    evidence: "2015 Publisher.tga 512x32; reference bar top 715, baseline 718",
};

/// Right copyright strip (`aragon.tga`, 512x32) beside the publisher strip.
pub const ONSON_ORIGIN: ValueSource<Vec2> = ValueSource::Measured {
    value: Vec2::new(512.0, 718.0),
    evidence: "2015 aragon.tga 512x32; reference right copyright starts x=584",
};

/// Spawns the decoration layer over the scene and under the panels.
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    assets: &MenuAssetMap,
) -> Decor {
    let mut entities = Vec::new();
    let mut vignette = None;
    let mut license = Vec::new();

    for (id, origin, z, anchor) in [
        (
            MenuAssetId::AccountVignette,
            VIGNETTE_ORIGIN.value(),
            20.0,
            None,
        ),
        (
            MenuAssetId::AccountPublisher,
            PUBLISHER_ORIGIN.value(),
            5.0,
            Some(LicenseAnchor::Left),
        ),
        (
            MenuAssetId::AccountAragon,
            ONSON_ORIGIN.value(),
            4.0,
            Some(LicenseAnchor::Right),
        ),
    ] {
        let asset = match assets.resolve(id) {
            Ok(asset) => asset,
            Err(error) => {
                eprintln!("menu decor: {error}");
                continue;
            }
        };
        let Some(texture) = load_image(&asset.path) else {
            eprintln!("menu decor: {} is not a readable texture", asset.path.display());
            continue;
        };
        let size = Vec2::new(texture.width() as f32, texture.height() as f32);
        let handle = images.add(texture);
        let entity = quad(
            commands,
            meshes,
            materials,
            origin + size * 0.5,
            size,
            Color::WHITE,
            Some(handle),
            z,
        );
        if id == MenuAssetId::AccountVignette {
            vignette = Some((entity, size));
        }
        if let Some(anchor) = anchor {
            license.push(LicenseStrip {
                entity,
                size,
                anchor,
            });
        }
        entities.push(entity);
    }

    Decor {
        entities,
        vignette,
        license,
    }
}

/// One textured canvas quad at `z` (smaller z draws on top).
#[allow(clippy::too_many_arguments)]
fn quad(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    center: Vec2,
    size: Vec2,
    color: Color,
    texture: Option<Handle<Image>>,
    z: f32,
) -> Entity {
    let mesh: Mesh = Rectangle::new(size.x, size.y).into();
    // The UI camera is rolled 180 degrees for the +Y-down canvas; the image
    // sampler already flips vertically, so flip V here to read as authored.
    let flip_v = Affine2::from_mat2_translation(
        Mat2::from_cols(Vec2::new(1.0, 0.0), Vec2::new(0.0, -1.0)),
        Vec2::new(0.0, 1.0),
    );
    commands
        .spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: color,
                base_color_texture: texture,
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                cull_mode: None,
                uv_transform: flip_v,
                ..default()
            })),
            Transform::from_translation(layout::canvas_to_world(center, z)),
            MenuRoot,
        ))
        .id()
}



/// Hides the login vignette and licence strips on the character-select screen.
pub fn present(
    account: Res<Account>,
    decor: Res<Decor>,
    mut visibilities: Query<&mut Visibility>,
) {
    let on = account.screen != Screen::CharacterSelect;
    if let Some((entity, _)) = decor.vignette {
        set_visibility(&mut visibilities, entity, on);
    }
    for strip in &decor.license {
        set_visibility(&mut visibilities, strip.entity, on);
    }
}

fn set_visibility(
    visibilities: &mut Query<&mut Visibility>,
    entity: Entity,
    on: bool,
) {
    if let Ok(mut visibility) = visibilities.get_mut(entity) {
        *visibility = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vignette_scales_to_each_window_edge() {
        let texture = Vec2::new(1024.0, 768.0);
        assert_eq!(
            vignette_scale(Vec2::new(1024.0, 768.0), texture),
            Vec2::ONE
        );
        assert_eq!(
            vignette_scale(Vec2::new(1280.0, 720.0), texture),
            Vec2::new(1.25, 0.9375)
        );
        assert_eq!(
            vignette_scale(Vec2::new(800.0, 450.0), texture),
            Vec2::new(0.78125, 0.5859375)
        );
    }

    #[test]
    fn licence_strips_use_the_left_and_right_screen_edges() {
        let window = Vec2::new(1024.0, 768.0);
        let strip = Vec2::new(512.0, 32.0);
        assert_eq!(
            license_screen_center(window, strip, LicenseAnchor::Left),
            Vec2::new(256.0, 734.0)
        );
        assert_eq!(
            license_screen_center(window, strip, LicenseAnchor::Right),
            Vec2::new(768.0, 734.0)
        );

        let compact_strip = Vec2::new(512.0, 64.0);
        assert_eq!(
            license_screen_center(
                Vec2::new(1920.0, 1080.0),
                compact_strip,
                LicenseAnchor::Right
            ),
            Vec2::new(1664.0, 1030.0)
        );
    }
}
