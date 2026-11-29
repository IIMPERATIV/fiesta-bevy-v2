//! Structural reader for Miles `.mco` files (F1).
//!
//! Measured from all three shipped files in `Client/ressystem`:
//! `Option.mco` (61 bytes), `KeyMapping.mco` (244) and
//! `OptionSound.mco` (24). Every one starts with three little-endian
//! `u16` words; the third word is zero in all three. Nothing else about
//! the semantics is proven, so this crate reads only the header and reports
//! the payload length. It does not guess fields, key codes or option values.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct McoHeader {
    /// First word. Measured values: 5, 6 and 0x07DD. Meaning unknown.
    pub word0: u16,
    /// Second word. Measured values 0x1803, 0x1403 and 0x1407. Meaning unknown.
    pub word1: u16,
    /// Third word. Measured value zero in all shipped files.
    pub word2: u16,
    /// Bytes after the six-byte header.
    pub payload_len: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum McoError {
    TooShort { available: usize },
}

impl std::fmt::Display for McoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort { available } => {
                write!(f, "MCO header needs 6 bytes, got {available}")
            }
        }
    }
}

impl std::error::Error for McoError {}

/// Read the measured three-word header. A short file is a typed error.
pub fn parse_mco(data: &[u8]) -> Result<McoHeader, McoError> {
    if data.len() < 6 {
        return Err(McoError::TooShort {
            available: data.len(),
        });
    }
    let word = |at: usize| u16::from_le_bytes([data[at], data[at + 1]]);
    Ok(McoHeader {
        word0: word(0),
        word1: word(2),
        word2: word(4),
        payload_len: data.len() - 6,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_sound_header() {
        let bytes = [0x06, 0x00, 0x03, 0x14, 0x00, 0x00];
        assert_eq!(
            parse_mco(&bytes).unwrap(),
            McoHeader {
                word0: 6,
                word1: 0x1403,
                word2: 0,
                payload_len: 0,
            }
        );
    }

    #[test]
    fn option_header_with_payload() {
        let bytes = [0x05, 0x00, 0x03, 0x18, 0x00, 0x00, 0xFF];
        let header = parse_mco(&bytes).unwrap();
        assert_eq!(header.word0, 5);
        assert_eq!(header.word1, 0x1803);
        assert_eq!(header.word2, 0);
        assert_eq!(header.payload_len, 1);
    }

    #[test]
    fn keymapping_header() {
        let bytes = [0xDD, 0x07, 0x07, 0x14, 0x00, 0x00];
        let header = parse_mco(&bytes).unwrap();
        assert_eq!(header.word0, 0x07DD);
        assert_eq!(header.word1, 0x1407);
        assert_eq!(header.word2, 0);
    }

    #[test]
    fn short_header_is_a_typed_error() {
        assert_eq!(
            parse_mco(&[0; 5]).unwrap_err(),
            McoError::TooShort { available: 5 }
        );
    }
}
