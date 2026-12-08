use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NifError {
    Eof {
        wanted: usize,
        at: usize,
        len: usize,
    },
    HeaderLineTooLong(usize),
    BadMagic(String),
    InvalidVersionString(String),
    VersionMismatch {
        header: u32,
        binary: u32,
    },
    UnsupportedVersion(u32),
    BigEndian,
    TooManyBlocks(u32),
    TooManyBlockTypes(u16),
    TooManyGroups(u32),
    TooManyItems(u32),
    StringTooLong(usize),
    InvalidString,
    BlockTypeIndexOutOfRange {
        index: u16,
        types: u16,
    },
    UnsupportedBlock {
        index: u32,
        type_name: String,
        offset: usize,
    },
    UnsupportedBoundingVolume(u32),
    BlockEndMismatch {
        at: usize,
        expected: usize,
    },
    BadFooter(Vec<u8>),
    /// A legacy footer with an extra field before the root count. Decoded
    /// when the 4-byte prefix is followed by a valid root list; otherwise the
    /// measured 10.1 payload is kept as this typed residual.
    LegacyFooterExtraField {
        offset: usize,
        bytes: Vec<u8>,
    },
    NoValidLayout,
}

impl fmt::Display for NifError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Eof { wanted, at, len } => {
                write!(f, "unexpected end of file: wanted {wanted} bytes at {at}, file is {len}")
            }
            Self::HeaderLineTooLong(max) => {
                write!(f, "no newline in the first {max} bytes")
            }
            Self::BadMagic(text) => write!(f, "not a NIF file: {text:?}"),
            Self::InvalidVersionString(text) => write!(f, "cannot parse version {text:?}"),
            Self::VersionMismatch { header, binary } => write!(
                f,
                "version mismatch: header string says 0x{header:08X}, binary says 0x{binary:08X}"
            ),
            Self::UnsupportedVersion(v) => write!(
                f,
                "unsupported NIF version 0x{v:08X} ({}.{}.{}.{})",
                (v >> 24) & 0xff,
                (v >> 16) & 0xff,
                (v >> 8) & 0xff,
                v & 0xff
            ),
            Self::BigEndian => write!(f, "big-endian NIF files are not supported"),
            Self::TooManyBlocks(n) => write!(f, "implausible block count: {n}"),
            Self::TooManyBlockTypes(n) => write!(f, "implausible block type count: {n}"),
            Self::TooManyGroups(n) => write!(f, "implausible group count: {n}"),
            Self::TooManyItems(n) => write!(f, "implausible item count: {n}"),
            Self::StringTooLong(n) => write!(f, "implausible string length: {n}"),
            Self::InvalidString => write!(f, "string is not valid UTF-8"),
            Self::BlockTypeIndexOutOfRange { index, types } => {
                write!(f, "block type index {index} out of range (only {types} types)")
            }
            Self::UnsupportedBlock {
                index,
                type_name,
                offset,
            } => write!(
                f,
                "unsupported block {index} of type {type_name} at offset {offset}"
            ),
            Self::UnsupportedBoundingVolume(kind) => {
                write!(f, "unsupported bounding volume kind {kind}")
            }
            Self::BlockEndMismatch { at, expected } => write!(
                f,
                "block parsing ended at {at}, expected {expected} (file length minus footer)"
            ),
            Self::BadFooter(bytes) => write!(
                f,
                "unexpected NIF footer ({} bytes) {:02X?}",
                bytes.len(),
                &bytes[..bytes.len().min(16)]
            ),
            Self::LegacyFooterExtraField { offset, bytes } => write!(
                f,
                "legacy NIF footer with an extra field at {offset} ({} bytes) {:02X?}",
                bytes.len(),
                &bytes[..bytes.len().min(16)]
            ),
            Self::NoValidLayout => write!(f, "neither header layout fits the file"),
        }
    }
}

impl std::error::Error for NifError {}
