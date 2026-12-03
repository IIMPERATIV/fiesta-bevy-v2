//! Account-screen decorations: the authored vignette overlay and the
//! publisher bar.
//!
//! The 2015 client loads `darkround`, `publisher`, `aragon`, `age12` and two
//! `logo` textures through `%sAccount\%s.tga`. The vignette is the full
//! canvas (its texture is authored 1024x768 with a transparent centre); the
//! bar band is the measured strip at the bottom of the 2015 screen. The
//! corpus's own `aragon.tga` carries the copyright line and the publisher
//! logo; the original bar logos (`logo01`/`logo02`) are absent from every
//! install, so the bar art is a marked placement fallback.

use std::path::{Path, PathBuf};

use bevy::math::{Affine2, Mat2};
use bevy::prelude::*;
use fiesta_links::{FallbackReason, ValueSource};
use fiesta_runtime::texture::load_image;

use super::layout;
use super::MenuRoot;

/// Entities of the decoration layer.
#[derive(Resource, Default)]
pub struct Decor {
    pub entities: Vec<Entity>,
}

/// The vignette covers the canvas; its texture is authored 1024x768.
pub const VIGNETTE_ORIGIN: ValueSource<Vec2> = ValueSource::Measured {
    value: Vec2::ZERO,
    evidence: "darkround.tga is authored 1024x768 = the canvas",
};

/// Publisher strip (`aragon.tga`, 512x64) bottom-centre. The original bar
/// uses `logo01`/`logo02`, which no install ships: marked fallback.
pub const STRIP_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(256.0, 704.0),
    reason: FallbackReason::UiPlacementUnproven,
};

/// Age badge (`age12.tga`, 32x16) at the measured bar corner.
pub const BADGE_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(960.0, 738.0),
    reason: FallbackReason::UiPlacementUnproven,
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

    // The measured bar band: the 2015 client draws its bottom strip from
    // y = 715 to the canvas edge.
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
        ("aragon.tga", STRIP_ORIGIN.value(), 5.0),
        ("age12.tga", BADGE_ORIGIN.value(), 4.0),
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
