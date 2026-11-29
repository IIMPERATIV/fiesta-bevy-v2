//! Map data links (F2.3).
//!
//! `MapInfo` values come back typed through `fiesta-shn::values`. `TownPortal`
//! and `MapLinkPoint` are exposed as records for later navigation work; the
//! game does not consume them yet, so no behaviour is invented here.
//!
//! BGM links deliberately stay in `fiesta-audio`: that crate already reads
//! `MapViewInfo` and owns the ambience/BGM interpretation. Adding a second
//! reader here would create exactly the duplicated topic this phase is meant
//! to remove.

use fiesta_core::{FallbackReason, ValueSource};
use fiesta_shn::{ShnRegistry, ShnTable};

use crate::{LinkError, values::MapValues};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PropKind {
    /// Name says decoration: walk-through, no collider.
    Decor,
    /// A real prop that needs a collider on a walkable bit.
    Collider,
    /// `horse`, `elderinground` and `sanctuary` name cases. Their meaning is
    /// measured, not authored in a SHN column.
    Special,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TownPortalLink {
    pub index: u8,
    pub min_level: u8,
    pub group: u8,
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapLinkEdge {
    pub from: u32,
    pub to: u32,
    pub weight: u32,
    pub one_way: u16,
}

#[derive(Clone, Debug)]
pub struct MapLinks<'a> {
    registry: &'a ShnRegistry,
}

impl<'a> MapLinks<'a> {
    pub fn new(registry: &'a ShnRegistry) -> Self {
        Self { registry }
    }

    /// Typed `MapInfo` row. `RegenX/RegenY` carry `Unit::World`, `Sight`
    /// stays `Unit::Open`. A missing table, column or row is a loud error.
    pub fn map_values(&self, map: &str) -> Result<MapValues, LinkError> {
        let table = self
            .registry
            .table("MapInfo")
            .ok_or(LinkError::MissingTable("MapInfo"))?;
        Ok(crate::values::map_values(table, map)?)
    }

    pub fn portals(&self, map: &str) -> Result<Vec<TownPortalLink>, LinkError> {
        let table = self
            .registry
            .table("TownPortal")
            .ok_or(LinkError::MissingTable("TownPortal"))?;
        let (name_i, index_i, level_i, group_i, x_i, y_i) = (
            column(table, "TownPortal", "MapName")?,
            column(table, "TownPortal", "Index")?,
            column(table, "TownPortal", "MinLevel")?,
            column(table, "TownPortal", "TP_GroupNo")?,
            column(table, "TownPortal", "X")?,
            column(table, "TownPortal", "Y")?,
        );
        let mut out = Vec::new();
        for row in &table.rows {
            if !crate::character::shn_row_text(row, name_i).eq_ignore_ascii_case(map) {
                continue;
            }
            out.push(TownPortalLink {
                index: number(row, index_i)? as u8,
                min_level: number(row, level_i)? as u8,
                group: number(row, group_i)? as u8,
                x: number(row, x_i)? as u32,
                y: number(row, y_i)? as u32,
            });
        }
        Ok(out)
    }

    /// All 16,851 authored navigation edges. No pathfinding is done here.
    pub fn links(&self) -> Result<Vec<MapLinkEdge>, LinkError> {
        let table = self
            .registry
            .table("MapLinkPoint")
            .ok_or(LinkError::MissingTable("MapLinkPoint"))?;
        let (from_i, to_i, weight_i, one_way_i) = (
            column(table, "MapLinkPoint", "MLP_FromID")?,
            column(table, "MapLinkPoint", "MLP_ToID")?,
            column(table, "MapLinkPoint", "MLP_Weight")?,
            column(table, "MapLinkPoint", "MLP_OneWay_Street")?,
        );
        let mut out = Vec::with_capacity(table.rows.len());
        for row in &table.rows {
            out.push(MapLinkEdge {
                from: number(row, from_i)? as u32,
                to: number(row, to_i)? as u32,
                weight: number(row, weight_i)? as u32,
                one_way: number(row, one_way_i)? as u16,
            });
        }
        Ok(out)
    }
}

fn column(table: &ShnTable, table_name: &'static str, name: &'static str) -> Result<usize, LinkError> {
    table
        .column(name)
        .ok_or(LinkError::MissingColumn { table: table_name, column: name })
}

fn number(row: &fiesta_shn::ShnRow, index: usize) -> Result<f64, LinkError> {
    crate::character::shn_row_number(row, index)
        .ok_or(LinkError::InvalidLink {
            table: "",
            detail: "expected a numeric authored column".into(),
        })
}

/// Classify a placed prop. The decoration list and both size thresholds are
/// measured rules from map porting, not SHN columns, so this is a marked
/// fallback. `Special` covers the `horse`, `elderinground` and `sanctuary`
/// cases that also have no authored field.
pub fn classify_prop(path: &str, min: [f32; 3], max: [f32; 3]) -> ValueSource<PropKind> {
    const DECOR: &[&str] = &[
        "grass",
        "flower",
        "butter",
        "buttrerfly",
        "smallstone",
        "banner",
        "rope",
        "leaf",
        "bush",
        "weed",
        "mushroom",
        "butterfly",
    ];
    let lower = path.to_ascii_lowercase();
    if lower.contains("elderinground")
        || lower.contains("horse")
        || lower.contains("sanctuary")
    {
        return ValueSource::Fallback {
            value: PropKind::Special,
            reason: FallbackReason::PropColliderHeuristic,
        };
    }
    if DECOR.iter().any(|tag| lower.contains(tag)) {
        return ValueSource::Fallback {
            value: PropKind::Decor,
            reason: FallbackReason::PropColliderHeuristic,
        };
    }
    let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
    let collider = size[0].max(size[2]) >= 100.0 || size[1] >= 250.0;
    ValueSource::Fallback {
        value: if collider {
            PropKind::Collider
        } else {
            PropKind::Decor
        },
        reason: FallbackReason::PropColliderHeuristic,
    }
}

/// Backwards-compatible surface for the game's collider check. The decision
/// now comes from `classify_prop`, with a visible fallback reason.
pub fn prop_is_collider(path: &str, min: [f32; 3], max: [f32; 3]) -> bool {
    matches!(
        classify_prop(path, min, max).value(),
        PropKind::Collider
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decor_is_walk_through() {
        let kind = classify_prop("grass01.nif", [0.0; 3], [300.0, 300.0, 300.0]);
        assert_eq!(kind.value(), PropKind::Decor);
        assert_eq!(
            kind.value_ref(),
            &PropKind::Decor
        );
    }

    #[test]
    fn large_prop_is_a_collider() {
        assert!(prop_is_collider("tree01.nif", [0.0; 3], [300.0, 10.0, 10.0]));
        assert!(!prop_is_collider("pebble.nif", [0.0; 3], [10.0, 10.0, 10.0]));
    }

    #[test]
    fn special_names_are_marked_not_authored() {
        let source = classify_prop("horse1.nif", [0.0; 3], [300.0; 3]);
        match source {
            ValueSource::Fallback { reason, value } => {
                assert_eq!(value, PropKind::Special);
                assert_eq!(reason, FallbackReason::PropColliderHeuristic);
            }
            _ => panic!("name heuristics are never authored links"),
        }
    }
}
