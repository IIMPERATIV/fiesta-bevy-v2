//! Bevy runtime layer for the Fiesta port (F3).
//!
//! Layer L3 owns Bevy resources, components, materials and plugins. It knows
//! nothing about file formats; values arrive through `fiesta-links`.

pub mod animation;
pub mod material;
pub mod skin;

use bevy::prelude::*;

pub use material::{FiestaMaterialPlugin, MAP_DETAIL_SHADER, MapDetail, MapDetailParams, MapMaterial};

/// All Bevy-side pieces that the game app installs. More plugins move here in
/// later F3 slices; the game keeps only app setup and gameplay systems.
pub struct FiestaRuntimePlugin;

impl Plugin for FiestaRuntimePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FiestaMaterialPlugin);
    }
}
