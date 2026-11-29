//! Font style links from `FontSet.shn` (F2.4).
//!
//! Only the table interpretation lives here. Font file resolution stays in
//! `game/src/fonts.rs` because it needs Bevy handles and the OS font folder.

use fiesta_shn::ShnTable;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FontStyleLink {
    pub index: String,
    pub family: String,
    /// `FS_Size` in raw authored units. Whether that is px or pt is not
    /// proven; the consumer must keep the fallback marked.
    pub size: u32,
    pub bold: bool,
    pub italic: bool,
    pub outline: bool,
    pub color: [u8; 3],
}

/// Read all authored styles. An empty `FS_Index` is not a style and is
/// skipped; every other field is taken verbatim from its column.
pub fn styles(table: &ShnTable) -> Vec<FontStyleLink> {
    let mut out = Vec::with_capacity(table.rows.len());
    for row in 0..table.rows.len() {
        let text = |column: &str| {
            table
                .value(row, column)
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_string()
        };
        let number = |column: &str| {
            table
                .value(row, column)
                .and_then(|value| value.as_f64())
                .unwrap_or(0.0)
        };
        let index = text("FS_Index");
        if index.is_empty() {
            continue;
        }
        out.push(FontStyleLink {
            index,
            family: text("FS_FontName"),
            size: number("FS_Size").clamp(0.0, u32::MAX as f64) as u32,
            bold: number("FS_Bold") != 0.0,
            italic: number("FS_Italic") != 0.0,
            outline: number("FS_Outline") != 0.0,
            color: [
                number("FS_R").clamp(0.0, 255.0) as u8,
                number("FS_G").clamp(0.0, 255.0) as u8,
                number("FS_B").clamp(0.0, 255.0) as u8,
            ],
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiesta_shn::{ShnColumn, ShnRow, ShnTable, ShnType, ShnValue};

    fn table(rows: Vec<Vec<ShnValue>>) -> ShnTable {
        let names = [
            "FS_Index", "FS_FontName", "FS_Size", "FS_Bold", "FS_Italic",
            "FS_Outline", "FS_R", "FS_G", "FS_B",
        ];
        ShnTable {
            name: "FontSet".into(),
            header: 0,
            record_length: 0,
            encoding: fiesta_shn::ShnEncoding::Cp949,
            columns: names
                .iter()
                .map(|name| ShnColumn {
                    name: (*name).into(),
                    code: 0,
                    kind: ShnType::Str,
                    length: 0,
                })
                .collect(),
            rows: rows.into_iter().map(|values| ShnRow { marker: 0, values }).collect(),
            tail: Vec::new(),
        }
    }

    #[test]
    fn reads_one_style_verbatim() {
        let values: Vec<ShnValue> = vec![
            ShnValue::Str("HUD".into()),
            ShnValue::Str("verdana".into()),
            ShnValue::U8(12),
            ShnValue::U8(1),
            ShnValue::U8(0),
            ShnValue::U8(0),
            ShnValue::U8(255),
            ShnValue::U8(128),
            ShnValue::U8(0),
        ];
        let parsed = styles(&table(vec![values]));
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].index, "HUD");
        assert_eq!(parsed[0].size, 12);
        assert!(parsed[0].bold);
        assert_eq!(parsed[0].color, [255, 128, 0]);
    }
}
