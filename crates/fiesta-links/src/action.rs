//! Action links from `ActionViewInfo` (F2.4).

use std::collections::HashMap;

use fiesta_shn::ShnRegistry;

use crate::{LinkError, character::shn_row_text};

/// One row of `ActionViewInfo.shn`: a UI action and its animation codes.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub struct ActionInfo {
    pub event_code: i32,
    pub after_code: i32,
    pub link_index: u16,
}

#[derive(Clone, Debug)]
pub struct ActionLinks<'a> {
    registry: &'a ShnRegistry,
}

impl<'a> ActionLinks<'a> {
    pub fn new(registry: &'a ShnRegistry) -> Self {
        Self { registry }
    }

    /// All 105 actions keyed by lower-case `InxName`. Numeric columns are
    /// read as authored values; a missing column is a loud error, never a
    /// zero-filled action.
    pub fn all(&self) -> Result<HashMap<String, ActionInfo>, LinkError> {
        let table = self
            .registry
            .table("ActionViewInfo")
            .ok_or(LinkError::MissingTable("ActionViewInfo"))?;
        let (name_i, event_i, after_i, link_i) = (
            column(table, "InxName")?,
            column(table, "nEventCode")?,
            column(table, "nAfterCode")?,
            column(table, "LinkActionIndex")?,
        );
        let mut out = HashMap::with_capacity(table.rows.len());
        for row in &table.rows {
            let name = shn_row_text(row, name_i);
            if name.is_empty() {
                continue;
            }
            out.insert(
                name.to_ascii_lowercase(),
                ActionInfo {
                    event_code: number(row, event_i)? as i32,
                    after_code: number(row, after_i)? as i32,
                    link_index: number(row, link_i)? as u16,
                },
            );
        }
        Ok(out)
    }
}

fn column(
    table: &fiesta_shn::ShnTable,
    name: &'static str,
) -> Result<usize, LinkError> {
    table
        .column(name)
        .ok_or(LinkError::MissingColumn { table: "ActionViewInfo", column: name })
}

fn number(row: &fiesta_shn::ShnRow, index: usize) -> Result<f64, LinkError> {
    crate::character::shn_row_number(row, index).ok_or(LinkError::InvalidLink {
        table: "ActionViewInfo",
        detail: "expected a numeric authored column".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_info_is_copy_and_default() {
        let info = ActionInfo::default();
        assert_eq!(info, ActionInfo { event_code: 0, after_code: 0, link_index: 0 });
    }
}
