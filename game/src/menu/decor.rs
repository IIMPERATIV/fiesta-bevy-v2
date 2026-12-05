//! Account-screen decorations: the authored vignette and publisher bar.
//!
//! `darkround.tga` is authored 1024x768 with a transparent centre (alpha up
//! to 209): the vignette is deterministic from the texture. The 2015
//! `Publisher.tga` (512x32) carries the gamigo mark and the left copyright
//! line; `aragon.tga` (512x32) carries the right OnsOn copyright line and
//! mark. Both keep their authored scale, side by side, and move together so
//! the band stays at the bottom-right window corner. There is no black band
//! behind them; the scene shows through.
//! `age12.tga` is fully transparent in the 2015 install and is not drawn.

use std::path::{Path, PathBuf};

use bevy::math::{Affine2, Mat2};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use fiesta_links::ValueSource;
use fiesta_runtime::texture::load_image;

use super::layout;
use super::MenuRoot;

/// Entities of the decoration layer.
#[derive(Resource, Default)]
pub struct Decor {
    pub entities: Vec<Entity>,
    /// The authored vignette quad and its texture size. The quad is scaled to
    /// the window instead of the 1024x768 canvas so the dark edges reach every
    /// window border, including 16:9 and wider aspects.
    pub vignette: Option<(Entity, Vec2)>,
    /// The authored publisher/aragon strip pair. It moves as one unit so its
    /// right and bottom edges stay on the window corner.
    pub license: Vec<Entity>,
    /// World offset already applied to `license`.
    pub license_offset: Vec2,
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
/// The same margin is used on the right edge on windows with spare width.
pub const LICENSE_MARGIN: f32 = 18.0;

/// World-space anchor for the licence pair. At the authored 4:3 size there is
/// no horizontal slack, so the pair stays at the authored edge. On wider
/// windows it insets by `LICENSE_MARGIN`, making the right and bottom screen
/// margins equal.
pub fn license_anchor_offset(window: Vec2) -> Vec2 {
    let base = layout::anchor_offset(window);
    let horizontal_slack = ((window.x - layout::CANVAS.x) * 0.5).max(0.0);
    base - Vec2::new(horizontal_slack.min(LICENSE_MARGIN), 0.0)
}

/// Keeps the authored publisher/aragon pair at the bottom-right window corner.
/// The 4:3 composition and the authored texture scale stay untouched; only the
/// pair's world position follows the window delta.
pub fn anchor_license(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut decor: ResMut<Decor>,
    mut transforms: Query<&mut Transform>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let target = license_anchor_offset(Vec2::new(window.width(), window.height()));
    let delta = target - decor.license_offset;
    if delta.length_squared() < 1e-6 {
        return;
    }
    for entity in &decor.license {
        if let Ok(mut transform) = transforms.get_mut(*entity) {
            transform.translation.x += delta.x;
            transform.translation.y += delta.y;
        }
    }
    decor.license_offset = target;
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
    roots: &[PathBuf],
) -> Decor {
    let mut entities = Vec::new();
    let mut vignette = None;
    let mut license = Vec::new();

    for (file, origin, z) in [
        ("darkround.tga", VIGNETTE_ORIGIN.value(), 20.0),
        ("Publisher.tga", PUBLISHER_ORIGIN.value(), 5.0),
        ("aragon.tga", ONSON_ORIGIN.value(), 4.0),
    ] {
        let Some(texture) = load_texture(roots, file) else {
            eprintln!("menu decor: texture missing account/{file}");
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
        if file == "darkround.tga" {
            vignette = Some((entity, size));
        }
        if file == "Publisher.tga" || file == "aragon.tga" {
            license.push(entity);
        }
        entities.push(entity);
    }

    Decor {
        entities,
        vignette,
        license,
        license_offset: Vec2::ZERO,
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

/// Loads one `resmenu/account` texture through the client roots.
fn load_texture(roots: &[PathBuf], file: &str) -> Option<Image> {
    let joined = Path::new("resmenu").join("account").join(file);
    for root in roots {
        let candidate = root.join(&joined);
        if candidate.is_file() {
            return load_image(&candidate);
        }
    }
    None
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
    fn licence_band_keeps_equal_right_and_bottom_margins() {
        assert_eq!(
            license_anchor_offset(Vec2::new(1024.0, 768.0)),
            Vec2::ZERO
        );
        assert_eq!(
            license_anchor_offset(Vec2::new(1280.0, 720.0)),
            Vec2::new(110.0, -24.0)
        );
        assert_eq!(
            license_anchor_offset(Vec2::new(1920.0, 1080.0)),
            Vec2::new(430.0, 156.0)
        );
    }
}
