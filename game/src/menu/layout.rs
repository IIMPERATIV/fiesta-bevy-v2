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

/// The authored book fold inside `LoginServerList.nif`. `Panel01` spans
/// 0..624 canvas pixels and maps `Account_SvList.tga` UV 0.002..0.611; the
/// dark page spine sits at texture x=306. The fold is the visual centre, not
/// the texture bounds centre.
pub const SERVER_FOLD_X: ValueSource<f32> = ValueSource::Measured {
    value: 306.0,
    evidence: "Account_SvList.tga page spine x=306; Panel01 0..624 at UV 0.002..0.611",
};

/// Vertical placement of the server book. The world select needs a login
/// server to observe: marked fallback.
pub const SERVER_ORIGIN_Y: ValueSource<f32> = ValueSource::Fallback {
    value: 131.0,
    reason: FallbackReason::UiPlacementUnproven,
};

/// Origin that puts the authored book fold on the canvas centre.
pub fn server_origin() -> Vec2 {
    Vec2::new(
        CANVAS.x * 0.5 - SERVER_FOLD_X.value(),
        SERVER_ORIGIN_Y.value(),
    )
}

/// `Exit.nif` (`108x75` authored bounds) is the exit scroll. It is the top
/// scroll of the right-edge stack.
pub const EXIT_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(916.0, 0.0),
    reason: FallbackReason::UiPlacementUnproven,
};

/// Gap between the two authored scrolls in the right-edge stack.
pub const SCROLL_STACK_GAP: f32 = 4.0;

/// `SpawnAppsButton` (`SpawnAppsWin`). Loaded by the account framework but
/// not shown on the authored screen: fallback and gated.
pub const SPAWN_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(16.0, 730.0),
    reason: FallbackReason::UiPlacementUnproven,
};

/// `Option.nif` (`108x75` authored bounds) sits below the exit scroll.
pub const OPTION_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(916.0, 75.0 + SCROLL_STACK_GAP),
    reason: FallbackReason::UiPlacementUnproven,
};

/// `OptionSet.nif` (`185x129` authored bounds) opens below the Option scroll,
/// right-aligned to the screen edge. The exact gap is inferred from the
/// authored scroll stack and stays a marked fallback.
pub const OPTION_SET_ORIGIN: ValueSource<Vec2> = ValueSource::Fallback {
    value: Vec2::new(
        CANVAS.x - 185.0,
        75.0 + SCROLL_STACK_GAP + 75.0 + SCROLL_STACK_GAP,
    ),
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

/// World-space shift that keeps a top-right anchored element on the window
/// corner. The UI camera is centred, so the x shift is half the window/canvas
/// delta and the y shift is its negative.
pub fn top_right_anchor_offset(window: Vec2) -> Vec2 {
    let offset = anchor_offset(window);
    Vec2::new(offset.x, -offset.y)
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
        assert_eq!(OPTION_ORIGIN.value(), Vec2::new(916.0, 79.0));
        assert_eq!(OPTION_SET_ORIGIN.value(), Vec2::new(839.0, 158.0));
        assert_eq!(MESSAGE_ORIGIN.value(), Vec2::new(412.0, 341.5));
        for origin in [OPTION_ORIGIN, OPTION_SET_ORIGIN, MESSAGE_ORIGIN] {
            assert!(matches!(origin, ValueSource::Fallback { .. }));
        }
    }

    #[test]
    fn exit_and_option_scrolls_stack_at_the_top_right_edge() {
        let exit = EXIT_ORIGIN.value();
        let option = OPTION_ORIGIN.value();
        assert_eq!(exit.x, CANVAS.x - 108.0);
        assert_eq!(option.x, exit.x);
        assert_eq!(exit.y, 0.0);
        assert_eq!(option.y, exit.y + 75.0 + SCROLL_STACK_GAP);
        assert!(matches!(EXIT_ORIGIN, ValueSource::Fallback { .. }));
    }

    #[test]
    fn option_set_opens_below_the_option_scroll() {
        let option = OPTION_ORIGIN.value();
        let set = OPTION_SET_ORIGIN.value();
        assert_eq!(set.x + 185.0, CANVAS.x);
        assert_eq!(set.y, option.y + 75.0 + SCROLL_STACK_GAP);
    }

    #[test]
    fn top_right_anchor_follows_the_window_corner() {
        assert_eq!(top_right_anchor_offset(CANVAS), Vec2::ZERO);
        assert_eq!(
            top_right_anchor_offset(Vec2::new(1280.0, 720.0)),
            Vec2::new(128.0, 24.0)
        );
        assert_eq!(
            top_right_anchor_offset(Vec2::new(1920.0, 1080.0)),
            Vec2::new(448.0, -156.0)
        );
    }

    #[test]
    fn server_book_fold_is_the_canvas_centre() {
        let origin = server_origin();
        assert!((origin.x + SERVER_FOLD_X.value() - CANVAS.x * 0.5).abs() < 1.0e-4);
        assert_eq!(origin.y, SERVER_ORIGIN_Y.value());
        assert!(matches!(SERVER_FOLD_X, ValueSource::Measured { .. }));
        assert!(matches!(SERVER_ORIGIN_Y, ValueSource::Fallback { .. }));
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
