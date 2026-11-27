//! M9.1: fonts from `FontSet.shn` + the shipped/installed font files.
//!
//! `FontSet.shn` is the authored style registry: `FS_Index`, `FS_FontName`,
//! `FS_Size`, `FS_Bold`, `FS_Italic`, `FS_Outline`, `FS_R`, `FS_G`, `FS_B`.
//! `FS_FontName` is an OS family name (`verdana`, `Lucida Sans Demibold
//! Italic`), not a file name, so the family is resolved to a file through the
//! client folder first and the OS font folder second (D0067: the family name
//! is the authored link).

use bevy::prelude::*;
use bevy::text::Font;
use fiesta_shn::ShnTable;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// One row of `FontSet.shn` (field names as in the table).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontStyle {
    pub index: String,
    pub family: String,
    /// `FS_Size`. TWEAK (M9.1): U5 - the unit (px vs. pt) is not proven; the
    /// renderer uses it as pixels 1:1.
    pub size: u32,
    pub bold: bool,
    pub italic: bool,
    /// `FS_Outline` is parsed and kept, but not rendered: neither row in the
    /// shipped table sets it, so there is no authored sample to match.
    pub outline: bool,
    pub color: [u8; 3],
}

#[derive(Resource, Default)]
pub struct FontSet {
    pub styles: HashMap<String, FontStyle>,
    pub fonts: HashMap<String, Handle<Font>>,
}

/// Resolution of `FS_FontName` to a font file. A trait so tests do not need
/// the OS font folder.
pub trait FontResolver {
    fn resolve(&self, client: &Path, family: &str) -> Option<PathBuf>;
}

/// 1. `client/ressystem/<family>.ttf` (authored file name, e.g. `rod`).
pub struct ClientFontResolver;

impl FontResolver for ClientFontResolver {
    fn resolve(&self, client: &Path, family: &str) -> Option<PathBuf> {
        let dir = client.join("ressystem");
        let direct = dir.join(format!("{family}.ttf"));
        if direct.is_file() {
            return Some(direct);
        }
        let entries = std::fs::read_dir(&dir).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("ttf"))
                .unwrap_or(false)
            {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or_default();
            if stem.eq_ignore_ascii_case(family) {
                return Some(path);
            }
        }
        None
    }
}

/// 2. `%WINDIR%\Fonts`: exact stem first (`verdana.ttf`), then the family
/// name read from the TTF `name` table (`Lucida Sans Demibold Italic`).
pub struct OsFontResolver;

impl FontResolver for OsFontResolver {
    fn resolve(&self, _client: &Path, family: &str) -> Option<PathBuf> {
        let dir = std::env::var_os("WINDIR")
            .or_else(|| std::env::var_os("SystemRoot"))
            .map(PathBuf::from)?
            .join("Fonts");
        let direct = dir.join(format!("{family}.ttf"));
        if direct.is_file() {
            return Some(direct);
        }
        let entries = std::fs::read_dir(&dir).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("ttf"))
                .unwrap_or(false)
            {
                continue;
            }
            let Ok(data) = std::fs::read(&path) else {
                continue;
            };
            if ttf_family_names(&data)
                .iter()
                .any(|name| name.eq_ignore_ascii_case(family))
            {
                return Some(path);
            }
        }
        None
    }
}

/// 3. Fallback to a shipped file. TWEAK (M9.1): U4 - the `font.ini` semantics
/// are not proven, so a family that neither the client nor the OS resolves
/// falls back to `ressystem\rod.ttf` instead of rendering nothing.
pub struct FallbackFontResolver<R: FontResolver> {
    pub inner: R,
    pub fallback: PathBuf,
}

impl<R: FontResolver> FontResolver for FallbackFontResolver<R> {
    fn resolve(&self, client: &Path, family: &str) -> Option<PathBuf> {
        self.inner
            .resolve(client, family)
            .or_else(|| self.fallback.is_file().then(|| self.fallback.clone()))
    }
}

/// Tries `first`, then `second` (client fonts before OS fonts).
pub struct ChainFontResolver<A: FontResolver, B: FontResolver> {
    pub first: A,
    pub second: B,
}

impl<A: FontResolver, B: FontResolver> FontResolver for ChainFontResolver<A, B> {
    fn resolve(&self, client: &Path, family: &str) -> Option<PathBuf> {
        self.first
            .resolve(client, family)
            .or_else(|| self.second.resolve(client, family))
    }
}

impl FontSet {
    /// Builds the styles from the `FontSet` table (columns from spec 2.5).
    pub fn from_shn(table: &ShnTable) -> Self {
        let mut styles = HashMap::new();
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
            let style = FontStyle {
                index: index.clone(),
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
            };
            styles.insert(index, style);
        }
        Self {
            styles,
            fonts: HashMap::new(),
        }
    }

    pub fn style(&self, index: &str) -> Option<&FontStyle> {
        self.styles.get(index).or_else(|| {
            self.styles
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(index))
                .map(|(_, style)| style)
        })
    }

    /// Loads (and caches) the font file for a family.
    pub fn font(
        &mut self,
        fonts: &mut Assets<Font>,
        client: &Path,
        resolver: &dyn FontResolver,
        family: &str,
    ) -> Option<Handle<Font>> {
        if let Some(handle) = self.fonts.get(family) {
            return Some(handle.clone());
        }
        let path = resolver.resolve(client, family)?;
        let data = std::fs::read(&path).ok()?;
        let handle = fonts.add(Font::from_bytes(data));
        println!("font: {} -> {}", family, path.display());
        self.fonts.insert(family.to_string(), handle.clone());
        Some(handle)
    }
}

/// Parses `font.ini` pairs (`verdana 1`, `verdana 0`). Stored and logged only;
/// the semantics are not proven (spec U4).
pub fn parse_font_ini(text: &str) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let mut words: Vec<&str> = parts.by_ref().collect();
        let Some(last) = words.last() else {
            continue;
        };
        let Ok(value) = last.parse::<u32>() else {
            continue;
        };
        let name = words[..words.len() - 1].join(" ");
        if name.is_empty() {
            continue;
        }
        words.clear();
        out.push((name, value));
    }
    out
}

/// Family names from a TTF `name` table (name IDs 1 and 16). Only used to
/// match an authored family string against the installed fonts.
fn ttf_family_names(data: &[u8]) -> Vec<String> {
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
        if !matches!(name_id, 1 | 16) {
            continue;
        }
        let Some(bytes) = data.get(string_start..string_start + length) else {
            continue;
        };
        let text = if platform == 0 || platform == 3 {
            let mut out = String::new();
            let mut index = 0;
            while index + 1 < bytes.len() {
                let code = u16::from_be_bytes([bytes[index], bytes[index + 1]]);
                if code != 0 {
                    out.push(char::from_u32(code as u32).unwrap_or('\u{fffd}'));
                }
                index += 2;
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
    use fiesta_shn::{ShnColumn, ShnEncoding, ShnRow, ShnType, ShnValue};

    fn column(name: &str, kind: ShnType) -> ShnColumn {
        ShnColumn {
            name: name.to_string(),
            code: 0,
            kind,
            length: 0,
        }
    }

    #[test]
    fn parses_font_ini_pairs() {
        let pairs = parse_font_ini("verdana 1\n\n; comment\nverdana 0\n");
        assert_eq!(
            pairs,
            vec![("verdana".to_string(), 1), ("verdana".to_string(), 0)]
        );
    }

    #[test]
    fn reads_fontset_columns() {
        let columns = vec![
            column("FS_Index", ShnType::Str),
            column("FS_FontName", ShnType::Str),
            column("FS_Size", ShnType::U32),
            column("FS_Bold", ShnType::U8),
            column("FS_Italic", ShnType::U8),
            column("FS_Outline", ShnType::U8),
            column("FS_R", ShnType::U8),
            column("FS_G", ShnType::U8),
            column("FS_B", ShnType::U8),
        ];
        let row = |index: &str, family: &str, size: u32| ShnRow {
            marker: 1,
            values: vec![
                ShnValue::Str(index.to_string()),
                ShnValue::Str(family.to_string()),
                ShnValue::U32(size),
                ShnValue::U8(0),
                ShnValue::U8(0),
                ShnValue::U8(0),
                ShnValue::U8(10),
                ShnValue::U8(20),
                ShnValue::U8(30),
            ],
        };
        let table = ShnTable {
            name: "FontSet".to_string(),
            header: 0,
            record_length: 0,
            encoding: ShnEncoding::Cp949,
            columns,
            rows: vec![
                row("FS_NamePanel", "verdana", 25),
                row("FS_GM", "Lucida Sans Demibold Italic", 18),
            ],
            tail: Vec::new(),
        };

        let set = FontSet::from_shn(&table);
        let style = set.style("FS_NamePanel").expect("style");
        assert_eq!(style.family, "verdana");
        assert_eq!(style.size, 25);
        assert_eq!(style.color, [10, 20, 30]);
        assert_eq!(set.style("fs_gm").expect("case-insensitive").size, 18);
        assert!(set.style("FS_Missing").is_none());
    }
}
