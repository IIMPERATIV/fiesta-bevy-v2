//! Errors raised while reading one audio container or one Miles provider.
//!
//! The variant list and the field names are fixed by `docs/specs/M8.1.md`
//! section 3; `docs/specs/M8.2.md` 3.1 adds `AmbienceColumn`, and
//! `docs/specs/M8.3.md` 3.2 adds `TableColumn` for the MapViewInfo and
//! DamageSoundInfo readers.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioError {
    TooShort { what: &'static str, len: usize },
    NotRiff { found: [u8; 4] },
    NotWave,
    NoFormatChunk,
    ChunkOverrun { at: usize, wanted: usize, len: usize },
    NoFrame,
    BadPe { reason: &'static str },
    AmbienceColumn { column: &'static str },
    TableColumn { table: &'static str, column: &'static str },
    Io(String),
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort { what, len } => write!(f, "{what} too short ({len} bytes)"),
            Self::NotRiff { found } => write!(
                f,
                "not a RIFF file (found {:?})",
                String::from_utf8_lossy(found)
            ),
            Self::NotWave => write!(f, "RIFF form is not WAVE"),
            Self::NoFormatChunk => write!(f, "WAV has no fmt chunk"),
            Self::ChunkOverrun { at, wanted, len } => write!(
                f,
                "chunk at {at} wants {wanted} bytes, file is {len} bytes"
            ),
            Self::NoFrame => write!(f, "no MPEG frame sync in the first 8 KiB"),
            Self::BadPe { reason } => write!(f, "bad PE container: {reason}"),
            Self::AmbienceColumn { column } => {
                write!(f, "AmbienceSound is missing or mistyping column {column}")
            }
            Self::TableColumn { table, column } => {
                write!(f, "{table} is missing or mistyping column {column}")
            }
            Self::Io(message) => write!(f, "audio I/O error: {message}"),
        }
    }
}

impl std::error::Error for AudioError {}
