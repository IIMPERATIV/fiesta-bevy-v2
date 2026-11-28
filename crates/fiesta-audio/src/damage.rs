//! `DamageSoundInfo` reader (M8.3, `docs/specs/M8.3.md` 2.2/3.2).
//!
//! Column 0 is named `acDmgSndMapByArmorType`; columns 1-10 are nameless in
//! the shipped table. The row/column semantics (armor x weapon?) is **not
//! proven**, so the grid is kept raw and only resolved through D5. Which
//! cell applies to a hit is M6.3.

use std::path::PathBuf;

use fiesta_shn::{ShnTable, ShnType, ShnValue};

use crate::ambience::SoundRefState;
use crate::error::AudioError;
use crate::index::SoundIndex;

pub const DAMAGE_ANCHOR: &str = "acDmgSndMapByArmorType";
pub const DAMAGE_CELLS: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamageSoundRow {
    pub index: usize,
    /// Column 0 `acDmgSndMapByArmorType`, trimmed raw value (`-` stays `-`).
    pub armor_key: String,
    /// Columns 1-10 in file order; `""` for an empty `-` cell.
    pub cells: [String; DAMAGE_CELLS],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamageSoundTable {
    pub rows: Vec<DamageSoundRow>,
}

/// Interpret one parsed `DamageSoundInfo`: 11 string columns exactly
/// (M8.3 2.2). A different shape is an error, not a guess.
pub fn load_damage(table: &ShnTable) -> Result<DamageSoundTable, AudioError> {
    if table.columns.len() != 1 + DAMAGE_CELLS {
        return Err(AudioError::TableColumn {
            table: "DamageSoundInfo",
            column: DAMAGE_ANCHOR,
        });
    }
    for (index, column) in table.columns.iter().enumerate() {
        // The shipped table uses SHN type 24 (also a fixed string); M8.3 2.2
        // does not fix a type code here, so validate the string kind.
        if column.kind != ShnType::Str {
            return Err(AudioError::TableColumn {
                table: "DamageSoundInfo",
                column: if index == 0 { DAMAGE_ANCHOR } else { "cells" },
            });
        }
    }
    if !table.columns[0].name.eq_ignore_ascii_case(DAMAGE_ANCHOR) {
        return Err(AudioError::TableColumn {
            table: "DamageSoundInfo",
            column: DAMAGE_ANCHOR,
        });
    }

    let mut rows = Vec::with_capacity(table.rows.len());
    for (index, row) in table.rows.iter().enumerate() {
        let mut cells: [String; DAMAGE_CELLS] = std::array::from_fn(|_| String::new());
        let mut armor_key = String::new();
        for (column, value) in row.values.iter().enumerate() {
            let ShnValue::Str(text) = value else {
                return Err(AudioError::TableColumn {
                    table: "DamageSoundInfo",
                    column: if column == 0 { DAMAGE_ANCHOR } else { "cells" },
                });
            };
            let text = text.trim();
            if column == 0 {
                armor_key = text.to_string();
            } else {
                cells[column - 1] = if text.is_empty() || text == "-" {
                    String::new()
                } else {
                    text.to_string()
                };
            }
        }
        rows.push(DamageSoundRow {
            index,
            armor_key,
            cells,
        });
    }
    Ok(DamageSoundTable { rows })
}

#[derive(Debug, Clone, PartialEq)]
pub struct DamageSoundRef {
    pub row: usize,
    pub cell: usize,
    pub reference: String,
    pub resolved: Option<PathBuf>,
    pub state: SoundRefState,
}

/// Every filled value in row order, resolved through the shared D5 rule.
/// `cell` is the SHN column index: 0 = `acDmgSndMapByArmorType` (also a
/// sound key, see the shipped rows), 1..=10 = the nameless cells. Empty
/// cells produce no entry; unresolved keys stay unresolved.
pub fn plan_damage(table: &DamageSoundTable, index: &SoundIndex) -> Vec<DamageSoundRef> {
    let mut refs = Vec::new();
    for row in &table.rows {
        let mut push = |cell: usize, reference: &str| {
            if reference.is_empty() || reference == "-" {
                return;
            }
            let (resolved, state) = match index.resolve(reference) {
                Some(path) => {
                    let state = if index.candidates(reference).is_empty() {
                        SoundRefState::ResolvedStem
                    } else {
                        SoundRefState::Resolved
                    };
                    (Some(path), state)
                }
                None => (None, SoundRefState::Unresolved),
            };
            refs.push(DamageSoundRef {
                row: row.index,
                cell,
                reference: reference.to_string(),
                resolved,
                state,
            });
        };
        push(0, &row.armor_key);
        for (cell, reference) in row.cells.iter().enumerate() {
            push(cell + 1, reference);
        }
    }
    refs
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiesta_shn::{ShnColumn, ShnEncoding, ShnRow, ShnType};

    fn column(name: &str) -> ShnColumn {
        ShnColumn {
            name: name.to_string(),
            code: 24,
            kind: ShnType::Str,
            length: 32,
        }
    }

    fn table(rows: Vec<Vec<String>>) -> ShnTable {
        let mut columns = vec![column(DAMAGE_ANCHOR)];
        for index in 1..=DAMAGE_CELLS {
            columns.push(column(&format!("cell{index}")));
        }
        ShnTable {
            name: "DamageSoundInfo".to_string(),
            header: 0,
            record_length: 354,
            encoding: ShnEncoding::Cp949,
            columns,
            rows: rows
                .into_iter()
                .map(|cells| ShnRow {
                    marker: 354,
                    values: cells
                        .into_iter()
                        .map(ShnValue::Str)
                        .collect(),
                })
                .collect(),
            tail: Vec::new(),
        }
    }

    fn cells(armor: &str, values: &[&str; DAMAGE_CELLS]) -> Vec<String> {
        let mut out = vec![armor.to_string()];
        out.extend(values.iter().map(|value| (*value).to_string()));
        out
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "fiesta-damage-{}-{name}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn loads_grid_cells_verbatim() {
        let empty = ["-"; DAMAGE_CELLS];
        let table = table(vec![cells("Cloth", &empty)]);
        let damage = load_damage(&table).unwrap();
        assert_eq!(damage.rows.len(), 1);
        assert_eq!(damage.rows[0].index, 0);
        assert_eq!(damage.rows[0].armor_key, "Cloth");
        assert_eq!(damage.rows[0].cells, [""; DAMAGE_CELLS]);
    }

    #[test]
    fn wrong_shape_is_an_error() {
        let mut table = table(vec![cells("Cloth", &["-"; DAMAGE_CELLS])]);
        table.columns.remove(3);
        assert!(matches!(
            load_damage(&table),
            Err(AudioError::TableColumn {
                table: "DamageSoundInfo",
                ..
            })
        ));
    }

    #[test]
    fn planning_resolves_filled_cells() {
        let dir = TempDir::new("plan");
        std::fs::write(dir.0.join("DmgSwordHard.wav"), b"x").unwrap();
        let index = SoundIndex::build(&dir.0).unwrap();
        let mut values = ["-"; DAMAGE_CELLS];
        values[0] = "DmgSwordHard";
        values[1] = "DmgSwordSpecial";
        let table = table(vec![cells("Cloth", &values)]);
        let damage = load_damage(&table).unwrap();
        let refs = plan_damage(&damage, &index);
        assert_eq!(refs.len(), 3);
        assert_eq!(refs[0].cell, 0);
        assert_eq!(refs[0].reference, "Cloth");
        assert_eq!(refs[0].state, SoundRefState::Unresolved);
        assert_eq!(refs[1].cell, 1);
        assert_eq!(refs[1].reference, "DmgSwordHard");
        assert_eq!(refs[1].state, SoundRefState::ResolvedStem);
        assert_eq!(refs[1].resolved, Some(PathBuf::from("DmgSwordHard.wav")));
        assert_eq!(refs[2].cell, 2);
        assert_eq!(refs[2].reference, "DmgSwordSpecial");
        assert_eq!(refs[2].state, SoundRefState::Unresolved);
        assert_eq!(refs[2].resolved, None);
    }
}
