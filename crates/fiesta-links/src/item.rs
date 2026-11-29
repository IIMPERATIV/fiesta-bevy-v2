//! Item view links from `ItemViewInfo` (F2.4).
//!
//! No item is loaded or rendered here. This exposes the authored icon and
//! model links so later slices do not have to read raw SHN rows again.

use fiesta_shn::ShnRegistry;

use crate::{LinkError, character::shn_row_text};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ItemIcon {
    pub inx_name: String,
    pub icon_file: String,
    pub icon_index: u32,
    pub sub_icon_file: String,
    pub sub_icon_index: u32,
    pub link_file: String,
    pub texture_file: String,
    pub mset_no: u32,
    pub fset_no: u32,
}

#[derive(Clone, Debug)]
pub struct ItemLinks<'a> {
    registry: &'a ShnRegistry,
}

impl<'a> ItemLinks<'a> {
    pub fn new(registry: &'a ShnRegistry) -> Self {
        Self { registry }
    }

    /// Look up one `ItemViewInfo` row by `InxName`, case-insensitive.
    pub fn icon(&self, inx_name: &str) -> Result<ItemIcon, LinkError> {
        let table = self
            .registry
            .table("ItemViewInfo")
            .ok_or(LinkError::MissingTable("ItemViewInfo"))?;
        let columns = [
            "InxName",
            "IconFile",
            "IconIndex",
            "SubIconFile",
            "SubIconIndex",
            "LinkFile",
            "TextureFile",
            "MSetNo",
            "FSetNo",
        ];
        let mut indices = Vec::with_capacity(columns.len());
        for name in columns {
            indices.push(
                table
                    .column(name)
                    .ok_or(LinkError::MissingColumn { table: "ItemViewInfo", column: name })?,
            );
        }
        let row = table
            .rows
            .iter()
            .find(|row| shn_row_text(row, indices[0]).eq_ignore_ascii_case(inx_name))
            .ok_or_else(|| LinkError::MissingRow {
                table: "ItemViewInfo",
                selector: inx_name.to_string(),
            })?;
        let number = |index: usize| -> Result<u32, LinkError> {
            crate::character::shn_row_number(row, index)
                .map(|value| value as u32)
                .ok_or(LinkError::InvalidLink {
                    table: "ItemViewInfo",
                    detail: "expected a numeric authored column".into(),
                })
        };
        let text = |index: usize| shn_row_text(row, index).to_string();
        Ok(ItemIcon {
            inx_name: text(0),
            icon_file: text(1),
            icon_index: number(2)?,
            sub_icon_file: text(3),
            sub_icon_index: number(4)?,
            link_file: text(5),
            texture_file: text(6),
            mset_no: number(7)?,
            fset_no: number(8)?,
        })
    }
}
