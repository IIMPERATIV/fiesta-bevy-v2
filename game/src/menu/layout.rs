//! Canvas geometry and panel placements for the account screen.
//!
//! Every number is either measured from the running 2015 client at
//! 1024x768 (`docs/specs/F4-login.md` §3) or a marked fallback. Nothing is
//! a bare calibrated constant.

use bevy::prelude::*;
use fiesta_links::{FallbackReason, ValueSource};

/// The authored UI canvas in design pixels, origin top-left, +Y down.
/// The 2015 account framework scales this layout to the window
/// (float constant `0x3F47EF9E` = 800/1024 in `Fiesta.bin`).
pub const CANVAS: Vec2 = Vec2::new(1024.0, 768.0);

/// `LoginInputPanel` origin. Measured: the `ID` and `Password` field boxes
/// sit at client pixels (775..931, 485..509) and (775..931, 564..588); the
/// NIF field centres are (120, 61.5) and (120, 140.5); the 79 px spacing
/// equals the NIF difference, so the scale is 1:1.
pub const INPUT_ORIGIN: ValueSource<Vec2> = ValueSource::Measured {
    value: Vec2::new(731.5, 435.5),
    evidence: "2015 client screenshot 1024x768; field centres + NIF rects",
};

/// `LoginServerList` (the world-select book) origin. The world select needs
/// a login server to observe, so the centred placement stays a marked
/// fallback (U7).
pub const SERVER_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(166.5, 131.0),
    reason: FallbackReason::UiPlacementUnproven,
};

/// `Exit` (`WorldSelectExitWin`) dialog origin, 108x75 of authored scroll
/// art. Not observable offline: marked fallback (U7).
pub const EXIT_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(420.0, 320.0),
    reason: FallbackReason::UiPlacementUnproven,
};

/// `SpawnAppsButton` (`SpawnAppsWin`) origin. The running 2015 client loads
/// the window but does not show it on the account screen; it stays hidden
/// and gated, with a marked fallback placement.
pub const SPAWN_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(16.0, 730.0),
    reason: FallbackReason::UiPlacementUnproven,
};

/// The publisher bar band at the bottom of the screen (measured: the 2015
/// client draws its bar from y 715 to the canvas edge).
pub const BAR_TOP: f32 = 715.0;

/// Maps a canvas point (top-left origin, +Y down) to window pixels. The
/// canvas is centred in the window and drawn 1:1.
pub fn canvas_to_window(window: Vec2, point: Vec2) -> Vec2 {
    Vec2::new(
        window.x * 0.5 + point.x - CANVAS.x * 0.5,
        window.y * 0.5 + point.y - CANVAS.y * 0.5,
    )
}

/// Inverse of [`canvas_to_window`].
pub fn window_to_canvas(window: Vec2, point: Vec2) -> Vec2 {
    Vec2::new(
        point.x - window.x * 0.5 + CANVAS.x * 0.5,
        point.y - window.y * 0.5 + CANVAS.y * 0.5,
    )
}

/// The world position of one canvas point. Canvas and NIF shapes share the
/// same screen space (+Y down); the ortho camera is rolled 180 degrees so
/// that +Y reads downward without negating any geometry.
pub fn canvas_to_world(point: Vec2, z: f32) -> Vec3 {
    Vec3::new(point.x, point.y, z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvas_window_mapping_round_trips() {
        let window = Vec2::new(1280.0, 720.0);
        for point in [Vec2::ZERO, Vec2::new(731.5, 435.5), CANVAS] {
            let screen = canvas_to_window(window, point);
            let back = window_to_canvas(window, screen);
            assert!((back - point).length() < 1e-4, "{point:?}");
        }
    }

    #[test]
    fn measured_input_origin_is_not_a_fallback() {
        assert_eq!(INPUT_ORIGIN.value(), Vec2::new(731.5, 435.5));
        assert!(matches!(INPUT_ORIGIN, ValueSource::Measured { .. }));
    }

    #[test]
    fn canvas_maps_to_world_without_negation() {
        assert_eq!(canvas_to_world(Vec2::new(10.0, 20.0), 0.0), Vec3::new(10.0, 20.0, 0.0));
    }
}
