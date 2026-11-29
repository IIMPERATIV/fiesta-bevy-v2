//! Pure TrueType `name` table reader (F1).
//!
//! Used only to match an authored font family from `FontSet.shn` against a
//! font in the client folder or on the OS. No rasterisation, no Bevy, no I/O.

/// Family names from a TTF `name` table (name IDs 1 and 16).
///
/// Out-of-range table records and short strings yield no name rather than a
/// panic. That matches the measured behaviour of the original resolver.
pub fn ttf_family_names(data: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    if data.len() < 12 {
        return names;
    }
    let num_tables = be16(data, 4) as usize;
    let mut name_table = None;
    for index in 0..num_tables {
        let record = 12 + index * 16;
        if record + 16 > data.len() {
            break;
        }
        if data.get(record..record + 4) == Some(b"name") {
            name_table = Some(be32(data, record + 8) as usize);
        }
    }
    let Some(offset) = name_table else {
        return names;
    };
    if offset + 6 > data.len() {
        return names;
    }
    let count = be16(data, offset + 2) as usize;
    let string_offset = be16(data, offset + 4) as usize;
    for index in 0..count {
        let record = offset + 6 + index * 12;
        if record + 12 > data.len() {
            break;
        }
        let platform = be16(data, record);
        let name_id = be16(data, record + 6);
        let length = be16(data, record + 8) as usize;
        let string_start = offset + string_offset + be16(data, record + 10) as usize;
        if name_id != 1 && name_id != 16 {
            continue;
        }
        let Some(bytes) = data.get(string_start..string_start + length) else {
            continue;
        };
        let text = if platform == 0 || platform == 3 {
            let mut out = String::new();
            let mut at = 0;
            while at + 1 < bytes.len() {
                let code = u16::from_be_bytes([bytes[at], bytes[at + 1]]);
                if code != 0 {
                    out.push(char::from_u32(code as u32).unwrap_or('\u{fffd}'));
                }
                at += 2;
            }
            out
        } else {
            bytes.iter().map(|&byte| byte as char).collect()
        };
        if !text.is_empty() {
            names.push(text);
        }
    }
    names
}

fn be16(data: &[u8], at: usize) -> u16 {
    data.get(at..at + 2)
        .map(|bytes| u16::from_be_bytes([bytes[0], bytes[1]]))
        .unwrap_or(0)
}

fn be32(data: &[u8], at: usize) -> u32 {
    data.get(at..at + 4)
        .map(|bytes| u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One `name` table at offset 28 with a single UTF-16BE family name.
    fn synthetic_ttf(name: &str) -> Vec<u8> {
        let mut data = vec![0u8; 12 + 16 + 6 + 12 + name.len() * 2];
        data[0..4].copy_from_slice(&[0, 1, 0, 0]);
        data[4..6].copy_from_slice(&1u16.to_be_bytes());
        data[12..16].copy_from_slice(b"name");
        data[20..24].copy_from_slice(&28u32.to_be_bytes());
        // name table: format 0, count 1, string offset 18
        data[28 + 2..28 + 4].copy_from_slice(&1u16.to_be_bytes());
        data[28 + 4..28 + 6].copy_from_slice(&18u16.to_be_bytes());
        let record = 28 + 6;
        data[record..record + 2].copy_from_slice(&3u16.to_be_bytes()); // Windows
        data[record + 6..record + 8].copy_from_slice(&1u16.to_be_bytes()); // family
        data[record + 8..record + 10].copy_from_slice(&(name.len() as u16 * 2).to_be_bytes());
        let text = 28 + 6 + 12;
        for (index, ch) in name.chars().enumerate() {
            data[text + index * 2..text + index * 2 + 2]
                .copy_from_slice(&(ch as u16).to_be_bytes());
        }
        data
    }

    #[test]
    fn reads_family_name() {
        assert_eq!(ttf_family_names(&synthetic_ttf("Arial")), vec!["Arial"]);
    }

    #[test]
    fn short_input_yields_no_names() {
        assert!(ttf_family_names(&[0; 4]).is_empty());
    }

    #[test]
    fn missing_name_table_yields_no_names() {
        assert!(ttf_family_names(&[0; 32]).is_empty());
    }
}
