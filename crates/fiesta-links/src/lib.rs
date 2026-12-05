//! Authored data links for the Fiesta port (F2).
//!
//! This is layer L2: it knows SHN tables, asset roots and authored
//! references, but nothing about Bevy, rendering or gameplay systems. Every
//! value it returns is a `ValueSource<T>`: authored, measured, or an explicit
//! fallback with a stable reason. No silent default and no Bevy dependency.

pub mod action;
pub mod character;
pub mod font;
pub mod item;
pub mod map;
pub mod root;
pub mod settings;
pub mod values;

pub use fiesta_core::{FallbackReason, ValueSource};
pub use action::{ActionInfo, ActionLinks};
pub use character::{CharacterLinks, CLASS_NAMES};
pub use font::FontStyleLink;
pub use item::{ItemIcon, ItemLinks};
pub use map::MapLinks;
pub use root::AssetRoot;
pub use values::{
    authored, fallback, measured, AuthoredU32, AuthoredValue, MapPoint, MapValues, MobValues,
    Source, Unit, ValuesError, map_values, mob_values,
};

/// Typed failure of a link lookup. A missing row, column or table is never
/// reported as a successful default value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LinkError {
    Values(values::ValuesError),
    MissingManifest,
    MissingTable(&'static str),
    MissingColumn {
        table: &'static str,
        column: &'static str,
    },
    MissingRow {
        table: &'static str,
        selector: String,
    },
    AmbiguousRoot {
        table: &'static str,
    },
    InvalidLink {
        table: &'static str,
        detail: String,
    },
}

impl std::fmt::Display for LinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Values(err) => write!(f, "{err}"),
            Self::MissingManifest => write!(f, "no readable maps/manifest.ini found"),
            Self::MissingTable(table) => write!(f, "missing SHN table {table}"),
            Self::MissingColumn { table, column } => {
                write!(f, "missing column {column} in SHN table {table}")
            }
            Self::MissingRow { table, selector } => {
                write!(f, "no row for {selector:?} in SHN table {table}")
            }
            Self::AmbiguousRoot { table } => {
                write!(f, "ambiguous client/server root for SHN table {table}")
            }
            Self::InvalidLink { table, detail } => {
                write!(f, "invalid link in {table}: {detail}")
            }
        }
    }
}

impl std::error::Error for LinkError {}

impl LinkError {
    pub fn into_values(self) -> Option<values::ValuesError> {
        match self {
            Self::Values(err) => Some(err),
            _ => None,
        }
    }
}

impl From<values::ValuesError> for LinkError {
    fn from(err: values::ValuesError) -> Self {
        Self::Values(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_errors_name_the_failure() {
        let err = LinkError::MissingColumn {
            table: "ChrBasicEquip",
            column: "MSetNo",
        };
        assert_eq!(err.to_string(), "missing column MSetNo in SHN table ChrBasicEquip");
        assert_eq!(
            LinkError::MissingRow {
                table: "MapInfo",
                selector: "Rou".into(),
            }
            .to_string(),
            "no row for \"Rou\" in SHN table MapInfo"
        );
    }
}
