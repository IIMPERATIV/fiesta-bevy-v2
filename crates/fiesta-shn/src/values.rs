//! Typed authored values (M5.4).
//!
//! The authored numbers from `MobInfo` and `MapInfo` are carried with an
//! explicit unit state. Only the map spawn point (`RegenX/RegenY`) has a
//! proven unit: map world coordinates with the axis mapping `(x, y)` ->
//! Bevy `(x, z = -y)` (D0061). Every other value is `Unit::Open`: the raw
//! cell is carried unchanged and no conversion exists (D0061 boundary,
//! D0067 project rule).
//!
//! Extraction is strict on purpose: a missing column, a missing row or a
//! column/value type other than the authored one is a loud `ValuesError`,
//! never a default. The old `numeric() -> Option<f64>` lookups swallowed
//! exactly that error class.

use std::fmt;

use crate::{ShnTable, ShnType, ShnValue};

/// Unit state of an authored value (D0061, M5.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// Map world units of the SHMD/NIF coordinate space. Proven only for
    /// `MapInfo.RegenX/RegenY` (D0061).
    World,
    /// No original reference. The raw value is carried unchanged: no
    /// conversion, no constant, no wiring into gameplay (D0061/D0067).
    Open,
}

impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::World => "world",
            Self::Open => "open",
        })
    }
}

/// Where a value comes from: table and column as named in `SHN_INVENTORY`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    pub table: &'static str,
    pub column: &'static str,
}

/// Common surface for typed authored values (used by the `--debug` output).
pub trait AuthoredValue {
    fn unit(&self) -> Unit;
    fn source(&self) -> Source;
}

/// One authored cell as `u32` (all M5.4 fields are SHN type U32). `raw` is
/// never converted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthoredU32 {
    raw: u32,
    unit: Unit,
    source: Source,
}

impl AuthoredU32 {
    pub fn new(raw: u32, unit: Unit, source: Source) -> Self {
        Self { raw, unit, source }
    }

    pub fn raw(self) -> u32 {
        self.raw
    }

    /// Raw value as `f64`, for consumers that do math in the raw unit only.
    pub fn as_f64(self) -> f64 {
        self.raw as f64
    }
}

impl AuthoredValue for AuthoredU32 {
    fn unit(&self) -> Unit {
        self.unit
    }

    fn source(&self) -> Source {
        self.source
    }
}

/// Fiesta ground point of a map (`MapInfo.RegenX/RegenY`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapPoint {
    pub x: u32,
    pub y: u32,
}

impl MapPoint {
    pub fn new(x: u32, y: u32) -> Self {
        Self { x, y }
    }

    /// Ground plane in Bevy world coordinates, proven (D0061):
    /// Fiesta `(x, y)` -> Bevy `(x, z = -y)`.
    pub fn bevy_ground(self) -> [f32; 2] {
        [self.x as f32, -(self.y as f32)]
    }

    /// Bevy world point `[x, height, -y]`; the height comes from the terrain
    /// sampler, never from SHN.
    pub fn bevy_position(self, height: f32) -> [f32; 3] {
        [self.x as f32, height, -(self.y as f32)]
    }
}

impl AuthoredValue for MapPoint {
    fn unit(&self) -> Unit {
        Unit::World
    }

    fn source(&self) -> Source {
        Source {
            table: "MapInfo",
            column: "RegenX/RegenY",
        }
    }
}

/// `MobInfo` row, authored values only. Key is `InxName` (ASCII).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobValues {
    pub inx_name: String,
    pub walk_speed: AuthoredU32,
    pub run_speed: AuthoredU32,
    pub size: AuthoredU32,
    pub absolute_size: AuthoredU32,
}

/// `MapInfo` row, authored values only. Key is `MapName` (ASCII).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapValues {
    pub map_name: String,
    pub regen: MapPoint,
    pub sight: AuthoredU32,
}

/// Loud errors instead of silent `None` cascades (M5.4 rule 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValuesError {
    MissingTable(String),
    MissingColumn {
        table: String,
        column: String,
    },
    MissingRow {
        table: String,
        key_column: String,
        key: String,
    },
    WrongType {
        table: String,
        column: String,
        found: ShnType,
    },
    NotNumeric {
        table: String,
        column: String,
        row: usize,
    },
}

impl fmt::Display for ValuesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingTable(table) => write!(f, "SHN table {table} is missing"),
            Self::MissingColumn { table, column } => {
                write!(f, "SHN table {table} has no column {column}")
            }
            Self::MissingRow {
                table,
                key_column,
                key,
            } => write!(f, "SHN table {table} has no row with {key_column} = {key}"),
            Self::WrongType {
                table,
                column,
                found,
            } => write!(
                f,
                "SHN table {table} column {column} has type {found:?}, expected the authored type"
            ),
            Self::NotNumeric { table, column, row } => write!(
                f,
                "SHN table {table} column {column} row {row} is not a U32 value"
            ),
        }
    }
}

impl std::error::Error for ValuesError {}

/// Extract one `MobInfo` row by `InxName` (`eq_ignore_ascii_case`).
///
/// Required columns: `InxName:Str`, `WalkSpeed:U32`, `RunSpeed:U32`,
/// `Size:U32`, `AbsoluteSize:U32`. Every deviation is a `ValuesError`,
/// never a default. The unit of all four numbers is `Unit::Open` (D0061).
pub fn mob_values(table: &ShnTable, inx_name: &str) -> Result<MobValues, ValuesError> {
    const TABLE: &str = "MobInfo";
    let (row, inx_name) = find_row(table, TABLE, "InxName", inx_name)?;
    Ok(MobValues {
        inx_name,
        walk_speed: open_value(table, TABLE, row, "WalkSpeed")?,
        run_speed: open_value(table, TABLE, row, "RunSpeed")?,
        size: open_value(table, TABLE, row, "Size")?,
        absolute_size: open_value(table, TABLE, row, "AbsoluteSize")?,
    })
}

/// Extract one `MapInfo` row by `MapName` (`eq_ignore_ascii_case`).
///
/// Required columns: `MapName:Str`, `RegenX:U32`, `RegenY:U32`, `Sight:U32`.
/// `RegenX/RegenY` are map world coordinates (proven, D0061); `Sight` stays
/// `Unit::Open`.
pub fn map_values(table: &ShnTable, map_name: &str) -> Result<MapValues, ValuesError> {
    const TABLE: &str = "MapInfo";
    let (row, map_name) = find_row(table, TABLE, "MapName", map_name)?;
    let regen = MapPoint::new(
        u32_value(table, TABLE, row, "RegenX")?,
        u32_value(table, TABLE, row, "RegenY")?,
    );
    Ok(MapValues {
        map_name,
        regen,
        sight: open_value(table, TABLE, row, "Sight")?,
    })
}

/// Resolve a `u32` cell by column name and check the authored type.
fn u32_value(
    table: &ShnTable,
    table_name: &'static str,
    row: usize,
    column: &'static str,
) -> Result<u32, ValuesError> {
    let index = column_index(table, table_name, column, ShnType::U32)?;
    match table.rows[row].values.get(index) {
        Some(ShnValue::U32(value)) => Ok(*value),
        _ => Err(ValuesError::NotNumeric {
            table: table_name.to_string(),
            column: column.to_string(),
            row,
        }),
    }
}

/// A `u32` cell with the fixed open unit state of this slice.
fn open_value(
    table: &ShnTable,
    table_name: &'static str,
    row: usize,
    column: &'static str,
) -> Result<AuthoredU32, ValuesError> {
    Ok(AuthoredU32::new(
        u32_value(table, table_name, row, column)?,
        Unit::Open,
        Source {
            table: table_name,
            column,
        },
    ))
}

/// Column lookup plus authored type check.
fn column_index(
    table: &ShnTable,
    table_name: &'static str,
    column: &'static str,
    expected: ShnType,
) -> Result<usize, ValuesError> {
    let index = table
        .column(column)
        .ok_or_else(|| ValuesError::MissingColumn {
            table: table_name.to_string(),
            column: column.to_string(),
        })?;
    let found = table.columns[index].kind;
    if found != expected {
        return Err(ValuesError::WrongType {
            table: table_name.to_string(),
            column: column.to_string(),
            found,
        });
    }
    Ok(index)
}

/// Find a row by an ASCII string key; returns the row index and the authored
/// key text. Missing rows are a `ValuesError::MissingRow`.
fn find_row(
    table: &ShnTable,
    table_name: &'static str,
    key_column: &'static str,
    key: &str,
) -> Result<(usize, String), ValuesError> {
    let index = column_index(table, table_name, key_column, ShnType::Str)?;
    for (row_index, row) in table.rows.iter().enumerate() {
        if let Some(ShnValue::Str(text)) = row.values.get(index) {
            if text.eq_ignore_ascii_case(key) {
                return Ok((row_index, text.clone()));
            }
        }
    }
    Err(ValuesError::MissingRow {
        table: table_name.to_string(),
        key_column: key_column.to_string(),
        key: key.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ShnColumn, ShnEncoding, ShnRow};

    fn column(name: &str, kind: ShnType) -> ShnColumn {
        let length = match kind {
            ShnType::Str => 16,
            ShnType::U32 => 4,
            ShnType::U16 => 2,
            _ => 1,
        };
        ShnColumn {
            name: name.to_string(),
            code: 0,
            kind,
            length,
        }
    }

    fn table(name: &str, columns: Vec<ShnColumn>, rows: Vec<Vec<ShnValue>>) -> ShnTable {
        ShnTable {
            name: name.to_string(),
            header: 0,
            record_length: 0,
            encoding: ShnEncoding::Cp949,
            columns,
            rows: rows
                .into_iter()
                .map(|values| ShnRow { marker: 0, values })
                .collect(),
            tail: Vec::new(),
        }
    }

    fn mob_table(absolute_size: Option<ShnValue>) -> ShnTable {
        let mut columns = vec![
            column("InxName", ShnType::Str),
            column("WalkSpeed", ShnType::U32),
            column("RunSpeed", ShnType::U32),
            column("Size", ShnType::U32),
        ];
        let mut row = vec![
            ShnValue::Str("Slime".to_string()),
            ShnValue::U32(30),
            ShnValue::U32(104),
            ShnValue::U32(1000),
        ];
        if let Some(value) = absolute_size {
            columns.push(column("AbsoluteSize", ShnType::U32));
            row.push(value);
        }
        table("MobInfo", columns, vec![row])
    }

    #[test]
    fn map_point_bevy_ground_negates_y() {
        let point = MapPoint::new(5323, 4501);
        assert_eq!(point.bevy_ground(), [5323.0, -4501.0]);
        assert_eq!(point.bevy_position(744.0), [5323.0, 744.0, -4501.0]);
        assert_eq!(point.unit(), Unit::World);
    }

    #[test]
    fn mob_values_units_are_open() {
        let table = mob_table(Some(ShnValue::U32(200)));
        let values = mob_values(&table, "Slime").expect("row");
        assert_eq!(values.inx_name, "Slime");
        assert_eq!(values.walk_speed.raw(), 30);
        assert_eq!(values.run_speed.raw(), 104);
        assert_eq!(values.size.raw(), 1000);
        assert_eq!(values.absolute_size.raw(), 200);
        for (field, column) in [
            (&values.walk_speed, "WalkSpeed"),
            (&values.run_speed, "RunSpeed"),
            (&values.size, "Size"),
            (&values.absolute_size, "AbsoluteSize"),
        ] {
            assert_eq!(field.unit(), Unit::Open);
            assert_eq!(
                field.source(),
                Source {
                    table: "MobInfo",
                    column
                }
            );
        }
    }

    #[test]
    fn map_values_regen_is_world_sight_open() {
        let table = table(
            "MapInfo",
            vec![
                column("MapName", ShnType::Str),
                column("RegenX", ShnType::U32),
                column("RegenY", ShnType::U32),
                column("Sight", ShnType::U32),
            ],
            vec![vec![
                ShnValue::Str("Rou".to_string()),
                ShnValue::U32(5323),
                ShnValue::U32(4501),
                ShnValue::U32(1600),
            ]],
        );
        let values = map_values(&table, "Rou").expect("row");
        assert_eq!(values.regen, MapPoint::new(5323, 4501));
        assert_eq!(values.regen.unit(), Unit::World);
        assert_eq!(values.sight.raw(), 1600);
        assert_eq!(values.sight.unit(), Unit::Open);
        assert_eq!(
            values.sight.source(),
            Source {
                table: "MapInfo",
                column: "Sight"
            }
        );
    }

    #[test]
    fn missing_column_is_loud() {
        let table = mob_table(None);
        let error = mob_values(&table, "Slime").expect_err("AbsoluteSize is required");
        assert_eq!(
            error,
            ValuesError::MissingColumn {
                table: "MobInfo".to_string(),
                column: "AbsoluteSize".to_string(),
            }
        );
    }

    #[test]
    fn wrong_type_is_loud() {
        let table = table(
            "MobInfo",
            vec![
                column("InxName", ShnType::Str),
                column("WalkSpeed", ShnType::Str),
                column("RunSpeed", ShnType::U32),
                column("Size", ShnType::U32),
                column("AbsoluteSize", ShnType::U32),
            ],
            vec![vec![
                ShnValue::Str("Slime".to_string()),
                ShnValue::Str("30".to_string()),
                ShnValue::U32(104),
                ShnValue::U32(1000),
                ShnValue::U32(200),
            ]],
        );
        let error = mob_values(&table, "Slime").expect_err("WalkSpeed must be U32");
        assert_eq!(
            error,
            ValuesError::WrongType {
                table: "MobInfo".to_string(),
                column: "WalkSpeed".to_string(),
                found: ShnType::Str,
            }
        );
    }

    #[test]
    fn missing_row_is_loud() {
        let table = mob_table(Some(ShnValue::U32(200)));
        let error = mob_values(&table, "NoSuchMob").expect_err("row must exist");
        assert_eq!(
            error,
            ValuesError::MissingRow {
                table: "MobInfo".to_string(),
                key_column: "InxName".to_string(),
                key: "NoSuchMob".to_string(),
            }
        );
    }

    #[test]
    fn key_lookup_is_ascii_case_insensitive() {
        let table = mob_table(Some(ShnValue::U32(200)));
        let values = mob_values(&table, "sLiMe").expect("case-insensitive key");
        assert_eq!(values.inx_name, "Slime");
    }
}
