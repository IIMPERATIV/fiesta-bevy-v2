//! Account-screen decorations: the authored vignette and publisher bar.
//!
//! `darkround.tga` is authored 1024x768 with a transparent centre (alpha up
//! to 209): the vignette is deterministic from the texture. The bar band is
//! measured on the 2015 screen (y 715..768). The 2015 `Publisher.tga` (512x32)
//! carries the gamigo mark and the left copyright line; `aragon.tga` (512x32)
//! carries the right OnsOn copyright line and mark. Both are placed at their
//! authored scale, side by side: Publisher at x=0, aragon at x=512.
//! `age12.tga` is fully transparent in the 2015 install and is not drawn.

use std::path::{Path, PathBuf};

use bevy::math::{Affine2, Mat2};
use bevy::prelude::*;
use fiesta_links::ValueSource;
use fiesta_runtime::texture::load_image;

use super::layout;
use super::MenuRoot;

/// Entities of the decoration layer.
#[derive(Resource, Default)]
pub struct Decor {
    pub entities: Vec<Entity>,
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

    // The measured bar band.
    entities.push(quad(
        commands,
        meshes,
        materials,
        Vec2::new(layout::CANVAS.x * 0.5, (layout::BAR_TOP + layout::CANVAS.y) * 0.5),
        Vec2::new(layout::CANVAS.x, layout::CANVAS.y - layout::BAR_TOP),
        Color::srgb(0.0, 0.0, 0.0),
        None,
        10.0,
    ));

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
        entities.push(quad(
            commands,
            meshes,
            materials,
            origin + size * 0.5,
            size,
            Color::WHITE,
            Some(handle),
            z,
        ));
    }

    Decor { entities }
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
