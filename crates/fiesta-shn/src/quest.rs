//! QuestData container reader (F1.5).
//!
//! Measured from all three shipped copies. These files are **not** SHN
//! tables: no crypt header, no rolling XOR, no column/row records. The
//! declared length in the SHN header slot is meaningless here. A four-byte
//! global prefix is followed by variable-size records; each record carries
//! an index block and NUL-terminated quest script strings. The size walker
//! ends exactly at the file size in all three copies, which is the evidence
//! that this layout is correct.

use crate::ShnEncoding;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuestHeaderKind {
    U32,
    U16,
}

impl QuestHeaderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::U32 => "u32",
            Self::U16 => "u16",
        }
    }
}

#[derive(Clone, Debug)]
pub struct QuestRecord {
    pub offset: usize,
    pub size: usize,
    pub index: u32,
    pub id1: u32,
    pub id2: u32,
    pub flags: u32,
    pub extra: u32,
    /// Extracted script text, CRLF normalised to LF.
    pub script: String,
}

#[derive(Clone, Debug)]
pub struct QuestDataFile {
    pub kind: QuestHeaderKind,
    pub records: Vec<QuestRecord>,
    pub consumed: usize,
    /// First eight bytes, as an identity hint only. This is not a digest.
    pub first_bytes: [u8; 8],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum QuestError {
    TooShort { len: usize },
    BadRecordSize { offset: usize, size: usize },
    Unconsumed { consumed: usize, len: usize },
}

impl std::fmt::Display for QuestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort { len } => write!(f, "QuestData too short: {len} bytes"),
            Self::BadRecordSize { offset, size } => {
                write!(f, "bad QuestData record size {size} at {offset:#x}")
            }
            Self::Unconsumed { consumed, len } => {
                write!(f, "QuestData walker ended at {consumed}, file is {len}")
            }
        }
    }
}

impl std::error::Error for QuestError {}

const SCRIPTS: &[&[u8]] = &[
    b"SAY ", b"IF ", b"GOTO ", b"END", b"ACCEPT", b"DONE", b"LINK ", b"CREATE_",
    b"DELETE_", b"GET_", b"SET_", b":MARK", b":SUCCESS", b":FALSE", b";",
];

const WORDS: &[&str] = &[
    "SAY ", "IF ", "END", "ACCEPT", "DONE", "LINK ", ":", ";", "CREATE_", "DELETE_", "GET_",
    "SET_", "GOTO ", "VAR",
];

fn read_u32(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

fn read_u16(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(data[at..at + 2].try_into().unwrap())
}

/// Extract the readable part of one record body. The heuristic is measured
/// from the shipped scripts, not invented: a NUL-terminated segment counts
/// only when it begins at a known script keyword and contains a known
/// command word. Binary pointer fields before the text are skipped.
fn extract_script(body: &[u8]) -> String {
    let mut parts = Vec::new();
    let mut at = 0;
    while at < body.len() {
        let Some(end) = body[at..].iter().position(|&byte| byte == 0) else {
            break;
        };
        let end = at + end;
        let mut raw = &body[at..end];
        let first_keyword = SCRIPTS
            .iter()
            .filter_map(|keyword| find_subslice(raw, keyword))
            .min();
        if let Some(start) = first_keyword {
            raw = &raw[start..];
        }
        if raw.len() >= 3
            && raw.iter().all(|byte| {
                *byte == 13 || *byte == 10 || (0x20..0x7F).contains(byte) || *byte >= 0x80
            })
        {
            let text = ShnEncoding::Cp949.decode(raw);
            if !text.contains('\u{fffd}') && WORDS.iter().any(|word| text.contains(word)) {
                parts.push(text.replace("\r\n", "\n"));
            }
        }
        at = end + 1;
    }
    parts.join("\n")
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Parse a QuestData container. Unlike `parse_shn`, this accepts raw bytes
/// and does not try to decrypt them.
pub fn parse_quest_data(data: &[u8]) -> Result<QuestDataFile, QuestError> {
    if data.len() < 36 {
        return Err(QuestError::TooShort { len: data.len() });
    }

    let mut kind = None;
    let mut records = Vec::new();
    let mut pos = 4usize; // four-byte global prefix
    while pos + 32 <= data.len() {
        let size = read_u32(data, pos) as usize;
        if size < 32 || pos + size > data.len() {
            return Err(QuestError::BadRecordSize { offset: pos, size });
        }
        let raw_index = read_u32(data, pos + 4);
        let variant = *kind.get_or_insert_with(|| {
            if raw_index <= 0x10000 {
                QuestHeaderKind::U32
            } else {
                QuestHeaderKind::U16
            }
        });
        let (index, id1, id2, flags, extra) = match variant {
            QuestHeaderKind::U32 => (
                read_u32(data, pos + 4),
                read_u32(data, pos + 8),
                read_u32(data, pos + 12),
                read_u32(data, pos + 16),
                read_u32(data, pos + 20),
            ),
            QuestHeaderKind::U16 => (
                read_u16(data, pos + 4) as u32,
                read_u16(data, pos + 6) as u32,
                read_u16(data, pos + 8) as u32,
                read_u16(data, pos + 10) as u32,
                read_u16(data, pos + 12) as u32,
            ),
        };
        let body = &data[pos + 32..pos + size];
        records.push(QuestRecord {
            offset: pos,
            size,
            index,
            id1,
            id2,
            flags,
            extra,
            script: extract_script(body),
        });
        pos += size;
    }

    if pos != data.len() {
        return Err(QuestError::Unconsumed {
            consumed: pos,
            len: data.len(),
        });
    }

    let mut first_bytes = [0u8; 8];
    for (index, byte) in data.iter().take(8).enumerate() {
        first_bytes[index] = *byte;
    }

    Ok(QuestDataFile {
        kind: kind.unwrap_or(QuestHeaderKind::U32),
        records,
        consumed: pos,
        first_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(index: u32, script: &str) -> Vec<u8> {
        let mut body = vec![0u8; 32];
        body[0..4].copy_from_slice(&index.to_le_bytes());
        let text = format!("SAY {script}\r\nEND\0");
        body.extend_from_slice(text.as_bytes());
        // `size` counts the size word itself, like the shipped records.
        let total = 4 + body.len();
        let mut out = (total as u32).to_le_bytes().to_vec();
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn walks_records_exactly_to_end() {
        let mut data = 1u32.to_le_bytes().to_vec();
        data.extend_from_slice(&record(7, "hello"));
        data.extend_from_slice(&record(8, "world"));
        let parsed = parse_quest_data(&data).unwrap();
        assert_eq!(parsed.kind, QuestHeaderKind::U32);
        assert_eq!(parsed.records.len(), 2);
        assert_eq!(parsed.consumed, data.len());
        assert!(parsed.records[0].script.contains("SAY hello"));
        assert_eq!(parsed.records[1].index, 8);
    }

    #[test]
    fn unconsumed_tail_is_an_error() {
        let mut data = 1u32.to_le_bytes().to_vec();
        data.extend_from_slice(&record(7, "hello"));
        data.extend_from_slice(&[0u8; 8]);
        assert_eq!(
            parse_quest_data(&data).unwrap_err(),
            QuestError::Unconsumed {
                consumed: data.len() - 8,
                len: data.len(),
            }
        );
    }

    #[test]
    fn short_input_is_typed() {
        assert_eq!(
            parse_quest_data(&[0; 8]).unwrap_err(),
            QuestError::TooShort { len: 8 }
        );
    }
}
