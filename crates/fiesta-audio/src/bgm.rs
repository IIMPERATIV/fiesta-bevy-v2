//! Map BGM playlist from `ressystem\MapViewInfo.shn` (M8.3,
//! `docs/specs/M8.3.md` 2.1/3.1).
//!
//! The table is a *View* table: `BGM_Name_01..03`, `BGMDlyTime` and `BGMVol`
//! are its only audio fields. Values are taken verbatim; the two readings no
//! data link settles are marked T1 (volume scale) and T2 (delay unit).

use std::path::{Path, PathBuf};

use fiesta_shn::{ShnEncoding, ShnTable, ShnValue};

use crate::error::AudioError;
use crate::index::SoundIndex;

/// BGM playlist of one map from `MapViewInfo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BgmPlaylist {
    pub map_key: String,
    pub tracks: [Option<String>; 3],
    pub delay_raw: u16,
    pub volume_raw: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgmRefState {
    Resolved,
    ResolvedStem,
    Unresolved,
    Skipped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BgmTrack {
    pub index: usize,
    pub reference: String,
    pub resolved: Option<PathBuf>,
    pub state: BgmRefState,
    pub gain: f32,
}

const COLUMNS: [(&str, u32); 6] = [
    ("MapName", 9),
    ("BGM_Name_01", 9),
    ("BGM_Name_02", 9),
    ("BGM_Name_03", 9),
    ("BGMDlyTime", 2),
    ("BGMVol", 3),
];

/// Interpret one parsed `MapViewInfo` row selected by `map_key`
/// (`MapName`, fallback `MapFolderName`). Missing or mistyped columns and a
/// missing row are errors; the row-less case cannot be `Ok(None)` here
/// because the signature returns a playlist (M8.3 3.1).
pub fn load_bgm(map_key: &str, table: &ShnTable) -> Result<BgmPlaylist, AudioError> {
    let mut at = [0usize; COLUMNS.len()];
    for (slot, (name, code)) in COLUMNS.iter().enumerate() {
        let column = find_column(table, name, *code)?;
        at[slot] = column;
    }
    let folder_column = table.column("MapFolderName");

    let row = table
        .rows
        .iter()
        .position(|row| row_text(row, at[0]).eq_ignore_ascii_case(map_key))
        .or_else(|| {
            folder_column.and_then(|folder| {
                table
                    .rows
                    .iter()
                    .position(|row| row_text(row, folder).eq_ignore_ascii_case(map_key))
            })
        })
        .ok_or_else(|| AudioError::Io(format!("MapViewInfo has no row for {map_key}")))?;
    let row = &table.rows[row];

    Ok(BgmPlaylist {
        map_key: row_text(row, at[0]),
        tracks: [
            optional_string(row, at[1], "BGM_Name_01")?,
            optional_string(row, at[2], "BGM_Name_02")?,
            optional_string(row, at[3], "BGM_Name_03")?,
        ],
        delay_raw: match value(row, at[4], "BGMDlyTime")? {
            ShnValue::U16(delay) => *delay,
            _ => {
                return Err(AudioError::TableColumn {
                    table: "MapViewInfo",
                    column: "BGMDlyTime",
                })
            }
        },
        volume_raw: match value(row, at[5], "BGMVol")? {
            ShnValue::U32(volume) => *volume,
            _ => {
                return Err(AudioError::TableColumn {
                    table: "MapViewInfo",
                    column: "BGMVol",
                })
            }
        },
    })
}

/// Read `<ressystem>/MapViewInfo.shn` and select the row for `map_key`.
/// Missing directory, file or row is `Ok(None)` (map without BGM).
pub fn load_bgm_file(
    ressystem: &Path,
    map_key: &str,
    encoding: ShnEncoding,
) -> Result<Option<BgmPlaylist>, AudioError> {
    let path = ressystem.join("MapViewInfo.shn");
    if !path.is_file() {
        return Ok(None);
    }
    let data = std::fs::read(&path)
        .map_err(|err| AudioError::Io(format!("{}: {err}", path.display())))?;
    let table = fiesta_shn::parse_shn_with_encoding(&data, "MapViewInfo", encoding)
        .map_err(|err| AudioError::Io(format!("{}: {err}", path.display())))?;
    match load_bgm(map_key, &table) {
        Ok(playlist) => Ok(Some(playlist)),
        Err(AudioError::Io(message)) if message.starts_with("MapViewInfo has no row for ") => {
            Ok(None)
        }
        Err(err) => Err(err),
    }
}

/// One [`BgmTrack`] per track field, order 01..03; empty fields stay in the
/// list as [`BgmRefState::Skipped`] for report fidelity (like `plan_ambience`).
pub fn plan_bgm(playlist: &BgmPlaylist, index: &SoundIndex) -> Vec<BgmTrack> {
    let mut tracks = Vec::new();
    for (field, file) in playlist.tracks.iter().enumerate() {
        let (reference, state, resolved) = match file {
            None => (String::new(), BgmRefState::Skipped, None),
            Some(reference) => match index.resolve(reference) {
                Some(path) => {
                    let state = if index.candidates(reference).is_empty() {
                        BgmRefState::ResolvedStem
                    } else {
                        BgmRefState::Resolved
                    };
                    (reference.clone(), state, Some(path))
                }
                None => (reference.clone(), BgmRefState::Unresolved, None),
            },
        };
        tracks.push(BgmTrack {
            index: field,
            reference,
            resolved,
            state,
            gain: bgm_gain(playlist.volume_raw),
        });
    }
    tracks
}

/// T1: `BGMVol` measures 75 and 90; the unit is not proven, so the raw
/// value is normalised onto the linear gain domain here.
pub fn bgm_gain(volume_raw: u32) -> f32 {
    // TWEAK (M8.3): T1 BGMVol-Skala - Einheit unbelegt (M5.4-Grenze), Gain 0..1.
    (volume_raw as f32 / 100.0).min(1.0)
}

/// T2: `BGMDlyTime` measures 1000 and 10000; seconds would be absurd, so the
/// raw value is read as milliseconds here.
pub fn bgm_delay_secs(delay_raw: u16) -> f32 {
    // TWEAK (M8.3): T2 BGMDlyTime-Lesart - Millisekunden, Einheit nicht belegt.
    delay_raw as f32 / 1000.0
}

fn find_column(
    table: &ShnTable,
    name: &'static str,
    code: u32,
) -> Result<usize, AudioError> {
    let Some(column) = table.column(name) else {
        return Err(AudioError::TableColumn {
            table: "MapViewInfo",
            column: name,
        });
    };
    if table.columns[column].code != code {
        return Err(AudioError::TableColumn {
            table: "MapViewInfo",
            column: name,
        });
    }
    Ok(column)
}

fn value<'a>(
    row: &'a fiesta_shn::ShnRow,
    index: usize,
    column: &'static str,
) -> Result<&'a ShnValue, AudioError> {
    row.values.get(index).ok_or(AudioError::TableColumn {
        table: "MapViewInfo",
        column,
    })
}

fn row_text(row: &fiesta_shn::ShnRow, index: usize) -> String {
    row.values
        .get(index)
        .and_then(ShnValue::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn optional_string(
    row: &fiesta_shn::ShnRow,
    index: usize,
    column: &'static str,
) -> Result<Option<String>, AudioError> {
    match value(row, index, column)? {
        ShnValue::Str(text) => {
            let text = text.trim();
            if text.is_empty() || text == "-" {
                Ok(None)
            } else {
                Ok(Some(text.to_string()))
            }
        }
        _ => Err(AudioError::TableColumn {
            table: "MapViewInfo",
            column,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiesta_shn::{ShnColumn, ShnRow, ShnType};

    fn column(name: &str, code: u32) -> ShnColumn {
        ShnColumn {
            name: name.to_string(),
            code,
            kind: match code {
                9 => ShnType::Str,
                2 => ShnType::U16,
                _ => ShnType::U32,
            },
            length: match code {
                9 => 32,
                _ => 4,
            },
        }
    }

    fn table(rows: Vec<Vec<ShnValue>>) -> ShnTable {
        let columns = vec![
            column("ID", 2),
            column("MapName", 9),
            column("BGM_Name_01", 9),
            column("BGM_Name_02", 9),
            column("BGM_Name_03", 9),
            column("BGMDlyTime", 2),
            column("MiniMapScale", 5),
            column("Enlargement", 1),
            column("KingdomMap", 1),
            column("MapFolderName", 9),
            column("MinimapView", 1),
            column("WorldMapView", 1),
            column("Loading", 9),
            column("BGMVol", 3),
        ];
        ShnTable {
            name: "MapViewInfo".to_string(),
            header: 0,
            record_length: 218,
            encoding: ShnEncoding::Cp949,
            columns,
            rows: rows
                .into_iter()
                .map(|values| ShnRow { marker: 218, values })
                .collect(),
            tail: Vec::new(),
        }
    }

    fn row(
        map: &str,
        folder: &str,
        b1: &str,
        b2: &str,
        b3: &str,
        delay: u16,
        volume: u32,
    ) -> Vec<ShnValue> {
        vec![
            ShnValue::U16(0),
            ShnValue::Str(map.to_string()),
            ShnValue::Str(b1.to_string()),
            ShnValue::Str(b2.to_string()),
            ShnValue::Str(b3.to_string()),
            ShnValue::U16(delay),
            ShnValue::F32(1.0),
            ShnValue::U8(1),
            ShnValue::U8(0),
            ShnValue::Str(folder.to_string()),
            ShnValue::U8(1),
            ShnValue::U8(1),
            ShnValue::Str("-".to_string()),
            ShnValue::U32(volume),
        ]
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "fiesta-bgm-{}-{name}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Minimal SHN serializer for the file-loader tests (same container
    /// layout as `fiesta-shn`, M8.1 3/7.2).
    fn wrap(payload: &[u8]) -> Vec<u8> {
        let total = 36 + payload.len();
        let mut out = vec![0u8; 32];
        out.extend_from_slice(&(total as u32).to_le_bytes());
        let mut body = payload.to_vec();
        fiesta_shn::crypt(&mut body);
        out.extend_from_slice(&body);
        out
    }

    fn column_bytes(name: &str, code: u32, length: i32) -> Vec<u8> {
        let mut out = vec![0u8; 48];
        let bytes = name.as_bytes();
        out[..bytes.len()].copy_from_slice(bytes);
        out.extend_from_slice(&code.to_le_bytes());
        out.extend_from_slice(&length.to_le_bytes());
        out
    }

    fn fixed_string(text: &str) -> Vec<u8> {
        let mut out = vec![0u8; 32];
        let bytes = text.as_bytes();
        out[..bytes.len().min(32)].copy_from_slice(&bytes[..bytes.len().min(32)]);
        out
    }

    fn mapview_payload(map: &str, b1: &str, b2: &str, b3: &str, delay: u16, volume: u32) -> Vec<u8> {
        let columns = [
            column_bytes("ID", 2, 2),
            column_bytes("MapName", 9, 12),
            column_bytes("BGM_Name_01", 9, 32),
            column_bytes("BGM_Name_02", 9, 32),
            column_bytes("BGM_Name_03", 9, 32),
            column_bytes("BGMDlyTime", 2, 2),
            column_bytes("MiniMapScale", 5, 4),
            column_bytes("Enlargement", 1, 1),
            column_bytes("KingdomMap", 1, 1),
            column_bytes("MapFolderName", 9, 12),
            column_bytes("MinimapView", 1, 1),
            column_bytes("WorldMapView", 1, 1),
            column_bytes("Loading", 9, 32),
            column_bytes("BGMVol", 3, 4),
        ];
        let mut row = Vec::new();
        row.extend_from_slice(&0u16.to_le_bytes()); // ID
        row.extend_from_slice(&fixed_string(map)[..12]); // MapName
        row.extend_from_slice(&fixed_string(b1));
        row.extend_from_slice(&fixed_string(b2));
        row.extend_from_slice(&fixed_string(b3));
        row.extend_from_slice(&delay.to_le_bytes());
        row.extend_from_slice(&1.0f32.to_le_bytes());
        row.push(1);
        row.push(0);
        row.extend_from_slice(&fixed_string(map)[..12]); // MapFolderName
        row.push(1);
        row.push(1);
        row.extend_from_slice(&fixed_string("-")); // Loading
        row.extend_from_slice(&volume.to_le_bytes());
        assert_eq!(row.len(), 168);

        let record_length = 2 + row.len();
        let mut payload = Vec::new();
        payload.extend_from_slice(&0u32.to_le_bytes());
        payload.extend_from_slice(&1u32.to_le_bytes());
        payload.extend_from_slice(&(record_length as u32).to_le_bytes());
        payload.extend_from_slice(&(columns.len() as u32).to_le_bytes());
        for column in &columns {
            payload.extend_from_slice(column);
        }
        payload.extend_from_slice(&(record_length as u16).to_le_bytes());
        payload.extend_from_slice(&row);
        payload
    }

    #[test]
    fn loads_bgm_row_verbatim() {
        let table = table(vec![row("Adl", "Adl", "Adl.mp3", "Adl_Field.mp3", "-", 10000, 90)]);
        let playlist = load_bgm("adl", &table).unwrap();
        assert_eq!(playlist.map_key, "Adl");
        assert_eq!(
            playlist.tracks,
            [
                Some("Adl.mp3".to_string()),
                Some("Adl_Field.mp3".to_string()),
                None
            ]
        );
        assert_eq!(playlist.delay_raw, 10000);
        assert_eq!(playlist.volume_raw, 90);
    }

    #[test]
    fn binds_by_map_folder_fallback() {
        let table = table(vec![row("Job2_TimeG", "Rou", "Rou.mp3", "-", "-", 10000, 90)]);
        assert_eq!(load_bgm("rou", &table).unwrap().map_key, "Job2_TimeG");
    }

    #[test]
    fn mistyped_column_is_an_error() {
        let mut table = table(vec![row("Rou", "Rou", "Rou.mp3", "-", "-", 10000, 90)]);
        table.columns[13].code = 5; // BGMVol as f32
        assert_eq!(
            load_bgm("Rou", &table),
            Err(AudioError::TableColumn {
                table: "MapViewInfo",
                column: "BGMVol"
            })
        );
    }

    #[test]
    fn missing_row_is_none_for_file_loader() {
        let dir = TempDir::new("norow");
        std::fs::write(
            dir.0.join("MapViewInfo.shn"),
            wrap(&mapview_payload("Rou", "Rou.mp3", "-", "-", 10000, 90)),
        )
        .unwrap();
        assert_eq!(
            load_bgm_file(&dir.0, "Eld", ShnEncoding::Cp949).unwrap(),
            None
        );
    }

    #[test]
    fn file_loader_reads_playlist() {
        let dir = TempDir::new("read");
        std::fs::write(
            dir.0.join("MapViewInfo.shn"),
            wrap(&mapview_payload("Rou", "Rou.mp3", "-", "-", 10000, 90)),
        )
        .unwrap();
        let playlist = load_bgm_file(&dir.0, "rou", ShnEncoding::Cp949)
            .unwrap()
            .unwrap();
        assert_eq!(playlist.tracks[0].as_deref(), Some("Rou.mp3"));
        assert_eq!(playlist.delay_raw, 10000);
        assert_eq!(playlist.volume_raw, 90);
    }

    #[test]
    fn gain_and_delay_follow_the_marked_rules() {
        assert!((bgm_gain(75) - 0.75).abs() < 1e-6);
        assert!((bgm_gain(90) - 0.90).abs() < 1e-6);
        assert!((bgm_gain(150) - 1.0).abs() < 1e-6);
        assert!((bgm_delay_secs(1000) - 1.0).abs() < 1e-6);
        assert!((bgm_delay_secs(10000) - 10.0).abs() < 1e-6);
    }

    #[test]
    fn planning_resolves_d5_and_keeps_order() {
        let dir = TempDir::new("plan");
        std::fs::create_dir_all(dir.0.join("Interface")).unwrap();
        std::fs::write(dir.0.join("Field_DARK03.mp3"), b"x").unwrap();
        std::fs::write(dir.0.join("Interface/SFX_Critical01.wav"), b"x").unwrap();
        std::fs::write(dir.0.join("Interface/KQSpringGetFlag.wav"), b"x").unwrap();
        let index = SoundIndex::build(&dir.0).unwrap();

        // .mp4 typo is rescued by the D5 stem step; E_Hwin stays unresolved.
        let table = table(vec![row(
            "Wedding",
            "Wedding",
            "E_Hwin.mp3",
            "Field_DARK03.mp4",
            "-",
            10000,
            90,
        )]);
        let playlist = load_bgm("Wedding", &table).unwrap();
        let tracks = plan_bgm(&playlist, &index);
        assert_eq!(tracks.len(), 3);
        assert_eq!(tracks[0].state, BgmRefState::Unresolved);
        assert_eq!(tracks[0].resolved, None);
        assert_eq!(tracks[1].state, BgmRefState::ResolvedStem);
        assert_eq!(tracks[1].resolved, Some(PathBuf::from("Field_DARK03.mp3")));
        assert_eq!(tracks[2].state, BgmRefState::Skipped);
        assert_eq!(tracks[1].gain, 0.9);

        // Lua reference forms (M8.3 DL8) resolve through the plain D5 rule.
        assert_eq!(
            index.resolve("interface/SFX_Critical01"),
            Some(PathBuf::from("Interface/SFX_Critical01.wav"))
        );
        assert_eq!(
            index.resolve("KQSpringGetFlag"),
            Some(PathBuf::from("Interface/KQSpringGetFlag.wav"))
        );
    }
}
