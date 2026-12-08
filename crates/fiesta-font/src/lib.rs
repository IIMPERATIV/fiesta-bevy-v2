//! Pure TrueType `name` table reader (F1).
//!
//! Used only to match an authored font family from `FontSet.shn` against a
//! font in the client folder or on the OS. No rasterisation, no Bevy, no I/O.

/// One family/subfamily pair from a TTF `name` table.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct TtfFaceName {
    pub family: String,
    pub subfamily: String,
}

/// Family names from a TTF `name` table (name IDs 1 and 16).
///
/// Out-of-range table records and short strings yield no name rather than a
/// panic. That matches the measured behaviour of the original resolver.
pub fn ttf_family_names(data: &[u8]) -> Vec<String> {
    find_name_table(data)
        .map(ttf_family_names_from_table)
        .unwrap_or_default()
}

/// Family names from a `name` table slice.
pub fn ttf_family_names_from_table(table: &[u8]) -> Vec<String> {
    name_records(table)
        .into_iter()
        .filter(|record| record.name_id == 1 || record.name_id == 16)
        .map(|record| record.text)
        .collect()
}

/// Family/subfamily pairs from a TTF `name` table.
///
/// Name IDs 1/16 are the family and 2/17 the subfamily. The records are
/// paired per `(platform, encoding, language)` group, so an English family is
/// not combined with a localised subfamily.
pub fn ttf_face_names(data: &[u8]) -> Vec<TtfFaceName> {
    find_name_table(data)
        .map(ttf_face_names_from_table)
        .unwrap_or_default()
}

/// Family/subfamily pairs from a `name` table slice.
pub fn ttf_face_names_from_table(table: &[u8]) -> Vec<TtfFaceName> {
    let records = name_records(table);
    let mut keys: Vec<(u16, u16, u16)> = records
        .iter()
        .map(|record| (record.platform, record.encoding, record.language))
        .collect();
    keys.sort_unstable();
    keys.dedup();

    let mut faces = Vec::new();
    for (platform, encoding, language) in keys {
        let group = |ids: &[u16]| {
            records
                .iter()
                .filter(|record| {
                    record.platform == platform
                        && record.encoding == encoding
                        && record.language == language
                        && ids.contains(&record.name_id)
                })
                .map(|record| record.text.clone())
                .collect::<Vec<_>>()
        };
        let families = group(&[1, 16]);
        let subfamilies = group(&[2, 17]);
        for family in &families {
            if subfamilies.is_empty() {
                faces.push(TtfFaceName {
                    family: family.clone(),
                    subfamily: String::new(),
                });
            } else {
                for subfamily in &subfamilies {
                    faces.push(TtfFaceName {
                        family: family.clone(),
                        subfamily: subfamily.clone(),
                    });
                }
            }
        }
    }
    faces.sort();
    faces.dedup();
    faces
}

/// Locates the `name` table and returns the table slice (not the file).
fn find_name_table(data: &[u8]) -> Option<&[u8]> {
    if data.len() < 12 {
        return None;
    }
    let num_tables = be16(data, 4) as usize;
    for index in 0..num_tables {
        let record = 12 + index * 16;
        if record + 16 > data.len() {
            break;
        }
        if data.get(record..record + 4) != Some(b"name") {
            continue;
        }
        let offset = be32(data, record + 8) as usize;
        let length = be32(data, record + 12) as usize;
        if offset >= data.len() {
            return None;
        }
        let end = offset
            .checked_add(length)
            .filter(|end| *end <= data.len() && length > 0)
            .unwrap_or(data.len());
        return data.get(offset..end);
    }
    None
}

struct NameRecord {
    platform: u16,
    encoding: u16,
    language: u16,
    name_id: u16,
    text: String,
}

fn name_records(table: &[u8]) -> Vec<NameRecord> {
    let mut records = Vec::new();
    if table.len() < 6 {
        return records;
    }
    let count = be16(table, 2) as usize;
    let string_offset = be16(table, 4) as usize;
    for index in 0..count {
        let record = 6 + index * 12;
        if record + 12 > table.len() {
            break;
        }
        let platform = be16(table, record);
        let encoding = be16(table, record + 2);
        let language = be16(table, record + 4);
        let name_id = be16(table, record + 6);
        let length = be16(table, record + 8) as usize;
        let string_start = string_offset.saturating_add(be16(table, record + 10) as usize);
        let Some(bytes) = table.get(string_start..string_start.saturating_add(length)) else {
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
            records.push(NameRecord {
                platform,
                encoding,
                language,
                name_id,
                text,
            });
        }
    }
    records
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

    /// One `name` table at offset 28 with UTF-16BE name records.
    fn synthetic_ttf(records: &[(u16, &str)]) -> Vec<u8> {
        let strings_len: usize = records.iter().map(|(_, text)| text.len() * 2).sum();
        let table_len = 6 + records.len() * 12 + strings_len;
        let mut data = vec![0u8; 28 + table_len];
        data[0..4].copy_from_slice(&[0, 1, 0, 0]);
        data[4..6].copy_from_slice(&1u16.to_be_bytes());
        data[12..16].copy_from_slice(b"name");
        data[20..24].copy_from_slice(&28u32.to_be_bytes());
        data[24..28].copy_from_slice(&(table_len as u32).to_be_bytes());
        // name table: format 0, count, string offset
        data[28 + 2..28 + 4].copy_from_slice(&(records.len() as u16).to_be_bytes());
        data[28 + 4..28 + 6].copy_from_slice(&((6 + records.len() * 12) as u16).to_be_bytes());
        let mut text_at = 28 + 6 + records.len() * 12;
        let storage_start = text_at;
        for (index, (name_id, name)) in records.iter().enumerate() {
            let record = 28 + 6 + index * 12;
            data[record..record + 2].copy_from_slice(&3u16.to_be_bytes()); // Windows
            data[record + 2..record + 4].copy_from_slice(&1u16.to_be_bytes()); // Unicode BMP
            data[record + 6..record + 8].copy_from_slice(&name_id.to_be_bytes());
            data[record + 8..record + 10].copy_from_slice(&(name.len() as u16 * 2).to_be_bytes());
            data[record + 10..record + 12]
                .copy_from_slice(&((text_at - storage_start) as u16).to_be_bytes());
            for (char_index, ch) in name.chars().enumerate() {
                data[text_at + char_index * 2..text_at + char_index * 2 + 2]
                    .copy_from_slice(&(ch as u16).to_be_bytes());
            }
            text_at += name.len() * 2;
        }
        data
    }

    #[test]
    fn reads_family_name() {
        assert_eq!(
            ttf_family_names(&synthetic_ttf(&[(1, "Arial")])),
            vec!["Arial"]
        );
    }

    #[test]
    fn reads_family_and_subfamily() {
        let data = synthetic_ttf(&[(1, "Lucida Sans"), (2, "Demibold Italic")]);
        assert_eq!(
            ttf_face_names(&data),
            vec![TtfFaceName {
                family: "Lucida Sans".into(),
                subfamily: "Demibold Italic".into(),
            }]
        );
    }

    #[test]
    fn family_without_subfamily_still_yields_a_face() {
        let data = synthetic_ttf(&[(1, "Verdana")]);
        assert_eq!(
            ttf_face_names(&data),
            vec![TtfFaceName {
                family: "Verdana".into(),
                subfamily: String::new(),
            }]
        );
    }

    #[test]
    fn short_input_yields_no_names() {
        assert!(ttf_family_names(&[0; 4]).is_empty());
        assert!(ttf_face_names(&[0; 4]).is_empty());
    }

    #[test]
    fn missing_name_table_yields_no_names() {
        assert!(ttf_family_names(&[0; 32]).is_empty());
        assert!(ttf_face_names(&[0; 32]).is_empty());
    }
}
