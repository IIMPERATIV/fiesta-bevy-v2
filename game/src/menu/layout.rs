//! Canvas geometry and placements of the account screen.
//!
//! Measured values carry their derivation; everything unobservable is a
//! marked `UiPlacementUnproven` fallback. No bare calibrated constants.

use bevy::prelude::*;
use fiesta_links::{FallbackReason, ValueSource};

/// The authored UI canvas in design pixels, origin top-left, +Y down.
/// The client scales this layout (constant `0x3F47EF9E` = 800/1024).
pub const CANVAS: Vec2 = Vec2::new(1024.0, 768.0);

/// `LoginInputPanel` origin. Measured on the running 2015 client at
/// 1024x768: the `ID` and `Password` boxes sit at (775..931, 485..509) and
/// (775..931, 564..588); the NIF field centres are (120, 61.5) and
/// (120, 140.5); the 79 px spacing equals the NIF difference (1:1 scale).
pub const INPUT_ORIGIN: ValueSource<Vec2> = ValueSource::Measured {
    value: Vec2::new(731.5, 435.5),
    evidence: "2015 client screenshot 1024x768; field centres + NIF rects",
};

/// `LoginServerList` (the world-select book). The world select needs a login
/// server to observe: marked fallback.
pub const SERVER_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(166.5, 131.0),
    reason: FallbackReason::UiPlacementUnproven,
};

/// `Exit` (`WorldSelectExitWin`) dialog. Not observable offline: fallback.
pub const EXIT_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(420.0, 320.0),
    reason: FallbackReason::UiPlacementUnproven,
};

/// `SpawnAppsButton` (`SpawnAppsWin`). Loaded by the account framework but
/// not shown on the authored screen: fallback and gated.
pub const SPAWN_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(16.0, 730.0),
    reason: FallbackReason::UiPlacementUnproven,
};

/// `Option.nif` (`108x75` authored bounds) at the top-right screen edge.
/// The 2015 DE profile does not ship the file; the COMPACT capture still puts
/// the button in the empty top-right corner. No client capture shows the exact
/// anchor, so the flush placement stays a marked fallback.
pub const OPTION_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(916.0, 0.0),
    reason: FallbackReason::UiPlacementUnproven,
};

/// `OptionSet.nif` (`185x129` authored bounds), centred on the canvas. The
/// original anchor is not observable without opening the client dialog.
pub const OPTION_SET_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(419.5, 319.5),
    reason: FallbackReason::UiPlacementUnproven,
};

/// `Common/MessageWin.nif` (`200x85` authored bounds), centred on the canvas.
/// The original prompt anchor is not observable offline.
pub const MESSAGE_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(412.0, 341.5),
    reason: FallbackReason::UiPlacementUnproven,
};

/// World-space shift that keeps a canvas-anchored element's right and bottom
/// margins on a resized window. The UI camera is centred, so the world shift
/// is half the window/canvas delta.
pub fn anchor_offset(window: Vec2) -> Vec2 {
    (window - CANVAS) * 0.5
}

/// Canvas point to window pixels: the canvas is centred, drawn 1:1.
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

/// World position of one canvas point. Canvas and NIF shapes share the same
/// screen space (+Y down); the ortho camera is rolled 180 degrees so +Y
/// reads downward without negating any geometry.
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
    fn measured_input_origin_is_typed() {
        assert_eq!(INPUT_ORIGIN.value(), Vec2::new(731.5, 435.5));
        assert!(matches!(INPUT_ORIGIN, ValueSource::Measured { .. }));
    }

    #[test]
    fn option_and_message_anchors_are_marked_fallbacks() {
        assert_eq!(OPTION_ORIGIN.value(), Vec2::new(916.0, 0.0));
        assert_eq!(OPTION_SET_ORIGIN.value(), Vec2::new(419.5, 319.5));
        assert_eq!(MESSAGE_ORIGIN.value(), Vec2::new(412.0, 341.5));
        for origin in [OPTION_ORIGIN, OPTION_SET_ORIGIN, MESSAGE_ORIGIN] {
            assert!(matches!(origin, ValueSource::Fallback { .. }));
        }
    }

    #[test]
    fn canvas_maps_to_world_without_negation() {
        assert_eq!(
            canvas_to_world(Vec2::new(10.0, 20.0), 0.0),
            Vec3::new(10.0, 20.0, 0.0)
        );
    }

    #[test]
    fn anchor_offset_keeps_the_4_3_padding_on_wide_windows() {
        assert_eq!(anchor_offset(CANVAS), Vec2::ZERO);
        assert_eq!(
            anchor_offset(Vec2::new(1280.0, 720.0)),
            Vec2::new(128.0, -24.0)
        );
        assert_eq!(
            anchor_offset(Vec2::new(1920.0, 1080.0)),
            Vec2::new(448.0, 156.0)
        );
    }

    #[test]
    fn anchored_point_keeps_its_right_and_bottom_margin() {
        let point = Vec2::new(1000.0, 750.0);
        let wide_window = Vec2::new(1280.0, 720.0);
        let wide_point = point + anchor_offset(wide_window);
        let wide_screen = canvas_to_window(wide_window, wide_point);
        assert_eq!(wide_window - wide_screen, CANVAS - point);
    }
}
