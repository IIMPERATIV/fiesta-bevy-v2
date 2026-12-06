//! Typed scene lifecycle events (GAME-004).

use bevy::prelude::*;

/// The account scene is fully built, the splash is gone and the screen is
/// interactive. Audio and UI consumers wait for this instead of starting
/// during the splash.
#[derive(Message, Clone, Copy, Debug, Default)]
pub struct AccountReady;
