//! Single value surface for authored, measured and fallback values (F2.0).
//!
//! `fiesta-shn::values` keeps the typed SHN raw value (`AuthoredU32` with
//! `Unit` and `Source`). This module wraps that raw value in
//! `ValueSource<T>` from `fiesta-core`, so the game layer sees exactly one
//! carrier and no naked calibration constants.

pub use fiesta_shn::values::{
    map_values, mob_values, AuthoredU32, AuthoredValue, MapPoint, MapValues, MobValues, Source,
    Unit, ValuesError,
};

use fiesta_core::{FallbackReason, ValueSource};

/// Wrap a typed SHN cell as an authored link. `link` is the authored field
/// name from `SHN_INVENTORY`, for example `MapInfo.RegenX`.
pub fn authored(value: AuthoredU32, link: &'static str) -> ValueSource<AuthoredU32> {
    ValueSource::Authored { value, link }
}

/// A value with a reproducible measurement, not an asset field.
pub fn measured<T>(value: T, evidence: &'static str) -> ValueSource<T> {
    ValueSource::Measured { value, evidence }
}

/// A value without an authored link. The reason is part of the value and
/// travels with it into the report; it is never a silent default.
pub fn fallback<T>(value: T, reason: FallbackReason) -> ValueSource<T> {
    ValueSource::Fallback { value, reason }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_source_preserves_all_three_variants() {
        let cell = AuthoredU32::new(
            5323,
            Unit::World,
            Source {
                table: "MapInfo",
                column: "RegenX",
            },
        );
        let source = authored(cell, "MapInfo.RegenX");
        assert_eq!(source.value().raw(), 5323);
        assert_eq!(source, ValueSource::Authored {
            value: cell,
            link: "MapInfo.RegenX",
        });
        assert_eq!(measured(45.5f32, "D0048-D0051").value(), 45.5);
        assert_eq!(
            fallback(170.0f32, FallbackReason::NoAuthoredUnit).value(),
            170.0
        );
    }

    #[test]
    fn authored_cell_still_carries_unit_and_source() {
        let cell = AuthoredU32::new(
            30,
            Unit::Open,
            Source {
                table: "MobInfo",
                column: "WalkSpeed",
            },
        );
        let source = authored(cell, "MobInfo.WalkSpeed");
        let value = source.value();
        assert_eq!(value.unit(), Unit::Open);
        assert_eq!(value.source().table, "MobInfo");
        assert_eq!(value.source().column, "WalkSpeed");
    }

    #[test]
    fn fallback_reason_travels_with_the_value() {
        let source = fallback(0.067f32, FallbackReason::NoAuthoredUnit);
        match source {
            ValueSource::Fallback { reason, .. } => {
                assert_eq!(reason, FallbackReason::NoAuthoredUnit);
                assert_eq!(reason.as_str(), "NO_AUTHORED_UNIT");
            }
            _ => panic!("expected fallback"),
        }
    }
}
