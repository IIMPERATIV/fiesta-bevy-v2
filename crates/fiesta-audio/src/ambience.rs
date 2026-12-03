//! `ressystem\AmbienceSound\*.shn` interpretation and map ambience planning
//! (M8.2, see `docs/formats/audio.md`).
//!
//! The table schema is fixed by the shipped table: `acName | acFileName1..3 |
//! fCenterX/Y | fRadiusX/Y | fAngle | dwVolume | eSoundType`, record length
//! 158 B. Every value is taken verbatim; the only marked rules are T1 (gain
//! scale) and T2 (zone shape), both documented at the code that implements
//! them.

use std::path::{Path, PathBuf};

use fiesta_shn::{ShnEncoding, ShnRow, ShnTable, ShnValue};

use crate::error::AudioError;
use crate::index::SoundIndex;

/// Zone of an `AmbienceSound` row, in map coordinates (same space as
/// `MapInfo.RegenX/Y`, M8.2 2.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundZone {
    pub center: [f32; 2],
    pub radius: [f32; 2],
    pub angle_deg: f32,
}

impl SoundZone {
    /// Zone test. The authored fields are used as-is; the two readings that
    /// no data link settles are marked T2 (M8.2 6).
    pub fn contains(&self, map_point: [f32; 2]) -> bool {
        let dx = map_point[0] - self.center[0];
        let dy = map_point[1] - self.center[1];
        // TWEAK (M8.2): T2 Zonenshape - fRadiusY == 0 is read as a circle with
        // fRadiusX (2293 of 2363 rows). An ellipse with a zero axis would
        // degenerate to a line; the original shape semantics are not proven.
        if self.radius[1] == 0.0 {
            return dx * dx + dy * dy <= self.radius[0] * self.radius[0];
        }
        // TWEAK (M8.2): T2 Zonenshape - fAngle is read in degrees, positive =
        // counter-clockwise in map space (value range -88..117 excludes
        // radians; the sign convention is not proven, M8.2 6 T2).
        let angle = -self.angle_deg.to_radians();
        let (sin, cos) = angle.sin_cos();
        let px = dx * cos - dy * sin;
        let py = dx * sin + dy * cos;
        let rx = self.radius[0];
        let ry = self.radius[1];
        (px * px) / (rx * rx) + (py * py) / (ry * ry) <= 1.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmbienceRow {
    pub index: usize,
    pub name: String,
    pub files: [Option<String>; 3],
    pub zone: SoundZone,
    pub volume: u32,
    pub sound_type: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmbienceTable {
    pub map_key: String,
    pub rows: Vec<AmbienceRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundRefState {
    Resolved,
    ResolvedStem,
    Unresolved,
    Skipped,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmbienceSound {
    pub row_index: usize,
    pub name: String,
    pub reference: String,
    pub resolved: Option<PathBuf>,
    pub state: SoundRefState,
    pub zone: SoundZone,
    pub gain: f32,
    pub sound_type: u32,
}

/// Column order and SHN type codes of the AmbienceSound schema (M8.2 2.1).
const COLUMNS: [(&str, u32); 11] = [
    ("acName", 9),
    ("acFileName1", 9),
    ("acFileName2", 9),
    ("acFileName3", 9),
    ("fCenterX", 5),
    ("fCenterY", 5),
    ("fRadiusX", 5),
    ("fRadiusY", 5),
    ("fAngle", 5),
    ("dwVolume", 3),
    ("eSoundType", 11),
];

/// Interpret one parsed AmbienceSound table. Missing or mistyped columns are
/// an error (`AudioError::AmbienceColumn`); no silent defaults (M8.2 DL1).
pub fn load_ambience(map_key: &str, table: &ShnTable) -> Result<AmbienceTable, AudioError> {
    let mut at = [0usize; COLUMNS.len()];
    for (slot, (name, code)) in COLUMNS.iter().enumerate() {
        let Some(column) = table.column(name) else {
            return Err(AudioError::AmbienceColumn { column: name });
        };
        if table.columns[column].code != *code {
            return Err(AudioError::AmbienceColumn { column: name });
        }
        at[slot] = column;
    }

    let mut rows = Vec::with_capacity(table.rows.len());
    for (index, row) in table.rows.iter().enumerate() {
        let files = [
            optional_string(row, at[1], "acFileName1")?,
            optional_string(row, at[2], "acFileName2")?,
            optional_string(row, at[3], "acFileName3")?,
        ];
        rows.push(AmbienceRow {
            index,
            name: text(row, at[0], "acName")?,
            files,
            zone: SoundZone {
                center: [
                    number(row, at[4], "fCenterX")? as f32,
                    number(row, at[5], "fCenterY")? as f32,
                ],
                radius: [
                    number(row, at[6], "fRadiusX")? as f32,
                    number(row, at[7], "fRadiusY")? as f32,
                ],
                angle_deg: number(row, at[8], "fAngle")? as f32,
            },
            volume: integer(row, at[9], "dwVolume")?,
            sound_type: integer(row, at[10], "eSoundType")?,
        });
    }
    Ok(AmbienceTable {
        map_key: map_key.to_string(),
        rows,
    })
}

/// Find `<ambience_dir>/<map_key>.shn` case-insensitively and parse it. A
/// missing directory or file is `Ok(None)`: the map simply has no ambience
/// (M8.2 DL2).
pub fn load_ambience_file(
    ambience_dir: &Path,
    map_key: &str,
    encoding: ShnEncoding,
) -> Result<Option<AmbienceTable>, AudioError> {
    if !ambience_dir.is_dir() {
        return Ok(None);
    }
    let wanted = format!("{map_key}.shn");
    let entries = std::fs::read_dir(ambience_dir)
        .map_err(|err| AudioError::Io(format!("{}: {err}", ambience_dir.display())))?;
    for entry in entries {
        let entry = entry.map_err(|err| AudioError::Io(err.to_string()))?;
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if !name.eq_ignore_ascii_case(&wanted) {
            continue;
        }
        let data = std::fs::read(&path)
            .map_err(|err| AudioError::Io(format!("{}: {err}", path.display())))?;
        let table = fiesta_shn::parse_shn_with_encoding(&data, map_key, encoding)
            .map_err(|err| AudioError::Io(format!("{}: {err}", path.display())))?;
        return Ok(Some(load_ambience(map_key, &table)?));
    }
    Ok(None)
}

/// One [`AmbienceSound`] per row and file field, order FileName1..3. Empty
/// fields stay in the list as [`SoundRefState::Skipped`] for report fidelity;
/// unresolved names stay unresolved and are never repaired (M8.2 DL3/DL8).
pub fn plan_ambience(table: &AmbienceTable, index: &SoundIndex) -> Vec<AmbienceSound> {
    let mut sounds = Vec::new();
    for row in &table.rows {
        // TWEAK (M8.2): T5 Dateischichten - acFileName1..3 laufen parallel als
        // Loops; kein Feld beschreibt Wechsel/Rotation/Intervall, die
        // Parallel-Lesart benutzt alle belegten Felder ohne erfundenes Timing.
        for file in &row.files {
            let (reference, state, resolved) = match file {
                None => (String::new(), SoundRefState::Skipped, None),
                Some(reference) => match index.resolve(reference) {
                    Some(path) => {
                        let state = if index.candidates(reference).is_empty() {
                            SoundRefState::ResolvedStem
                        } else {
                            SoundRefState::Resolved
                        };
                        (reference.clone(), state, Some(path))
                    }
                    None => (reference.clone(), SoundRefState::Unresolved, None),
                },
            };
            sounds.push(AmbienceSound {
                row_index: row.index,
                name: row.name.clone(),
                reference,
                resolved,
                state,
                zone: row.zone,
                gain: row_gain(row.volume),
                sound_type: row.sound_type,
            });
        }
    }
    sounds
}

/// T1: the measured `dwVolume` range is 10..100; the unit is not proven, so
/// the raw value is normalised onto the linear gain domain here.
pub fn row_gain(volume: u32) -> f32 {
    // TWEAK (M8.2): T1 dwVolume-Skala - Einheit unbelegt (M5.4), Gain 0..1.
    (volume as f32 / 100.0).min(1.0)
}

/// D0061 map -> Bevy mapping: Fiests `(x, y)` becomes `(x, height, -y)`.
pub fn map_to_world(map_point: [f32; 2], height: f32) -> [f32; 3] {
    [map_point[0], height, -map_point[1]]
}

/// Inverse of [`map_to_world`] on the ground plane.
pub fn world_to_map(world: [f32; 3]) -> [f32; 2] {
    [world[0], -world[2]]
}

fn value<'a>(row: &'a ShnRow, index: usize, column: &'static str) -> Result<&'a ShnValue, AudioError> {
    row.values
        .get(index)
        .ok_or(AudioError::AmbienceColumn { column })
}

fn text(row: &ShnRow, index: usize, column: &'static str) -> Result<String, AudioError> {
    match value(row, index, column)? {
        ShnValue::Str(text) => Ok(text.trim().to_string()),
        _ => Err(AudioError::AmbienceColumn { column }),
    }
}

fn optional_string(
    row: &ShnRow,
    index: usize,
    column: &'static str,
) -> Result<Option<String>, AudioError> {
    let text = text(row, index, column)?;
    if text.is_empty() || text == "-" {
        Ok(None)
    } else {
        Ok(Some(text))
    }
}

fn number(row: &ShnRow, index: usize, column: &'static str) -> Result<f64, AudioError> {
    match value(row, index, column)? {
        ShnValue::F32(value) => Ok(*value as f64),
        _ => Err(AudioError::AmbienceColumn { column }),
    }
}

fn integer(row: &ShnRow, index: usize, column: &'static str) -> Result<u32, AudioError> {
    match value(row, index, column)? {
        ShnValue::U32(value) => Ok(*value),
        _ => Err(AudioError::AmbienceColumn { column }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiesta_shn::ShnType;

    fn table(rows: Vec<Vec<ShnValue>>) -> ShnTable {
        let columns = COLUMNS
            .iter()
            .map(|(name, code)| fiesta_shn::ShnColumn {
                name: (*name).to_string(),
                code: *code,
                kind: match code {
                    9 => ShnType::Str,
                    5 => ShnType::F32,
                    _ => ShnType::U32,
                },
                length: match code {
                    9 => 32,
                    _ => 4,
                },
            })
            .collect();
        ShnTable {
            name: "Adl".to_string(),
            header: 0,
            record_length: 158,
            encoding: ShnEncoding::Cp949,
            columns,
            rows: rows
                .into_iter()
                .map(|values| ShnRow { marker: 158, values })
                .collect(),
            tail: Vec::new(),
        }
    }

    fn row(
        name: &str,
        f1: &str,
        f2: &str,
        f3: &str,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        angle: f32,
        volume: u32,
        sound_type: u32,
    ) -> Vec<ShnValue> {
        vec![
            ShnValue::Str(name.to_string()),
            ShnValue::Str(f1.to_string()),
            ShnValue::Str(f2.to_string()),
            ShnValue::Str(f3.to_string()),
            ShnValue::F32(cx),
            ShnValue::F32(cy),
            ShnValue::F32(rx),
            ShnValue::F32(ry),
            ShnValue::F32(angle),
            ShnValue::U32(volume),
            ShnValue::U32(sound_type),
        ]
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "fiesta-ambience-{}-{name}",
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

    #[test]
    fn loads_every_column_verbatim() {
        let table = table(vec![row(
            "Home", "Bera.mp3", "-", "-", 11832.0, 12797.0, 4087.0, 0.0, 0.0, 10, 1,
        )]);
        let ambience = load_ambience("Adl", &table).unwrap();
        assert_eq!(ambience.map_key, "Adl");
        assert_eq!(ambience.rows.len(), 1);
        let row = &ambience.rows[0];
        assert_eq!(row.index, 0);
        assert_eq!(row.name, "Home");
        assert_eq!(row.files, [Some("Bera.mp3".to_string()), None, None]);
        assert_eq!(row.zone.center, [11832.0, 12797.0]);
        assert_eq!(row.zone.radius, [4087.0, 0.0]);
        assert_eq!(row.zone.angle_deg, 0.0);
        assert_eq!(row.volume, 10);
        assert_eq!(row.sound_type, 1);
    }

    #[test]
    fn missing_or_mistyped_column_is_an_error() {
        let mut table = table(vec![row(
            "Home", "Bera.mp3", "-", "-", 1.0, 2.0, 3.0, 0.0, 0.0, 10, 1,
        )]);
        table.columns[9].code = 5; // dwVolume declared as f32
        assert_eq!(
            load_ambience("Adl", &table),
            Err(AudioError::AmbienceColumn { column: "dwVolume" })
        );
        table.columns.remove(3); // acFileName3 gone
        assert_eq!(
            load_ambience("Adl", &table),
            Err(AudioError::AmbienceColumn {
                column: "acFileName3"
            })
        );
    }

    #[test]
    fn finds_table_files_case_insensitively() {
        let dir = TempDir::new("lookup");
        std::fs::write(dir.0.join("Eld.shn"), b"not parsed here").unwrap();
        // The test only proves the name lookup: a bogus payload must be
        // reported as an I/O error, not silently skipped.
        assert!(matches!(
            load_ambience_file(&dir.0, "eld", ShnEncoding::Cp949),
            Err(AudioError::Io(_))
        ));
        assert_eq!(
            load_ambience_file(&dir.0, "rou", ShnEncoding::Cp949).unwrap(),
            None
        );
    }

    #[test]
    fn missing_directory_is_no_ambience() {
        let dir = TempDir::new("missing");
        let ghost = dir.0.join("does-not-exist");
        assert_eq!(
            load_ambience_file(&ghost, "eld", ShnEncoding::Cp949).unwrap(),
            None
        );
    }

    #[test]
    fn circle_zone_uses_radius_x() {
        let zone = SoundZone {
            center: [0.0, 0.0],
            radius: [500.0, 0.0],
            angle_deg: 0.0,
        };
        assert!(zone.contains([499.0, 0.0]));
        assert!(zone.contains([500.0, 0.0]));
        assert!(!zone.contains([501.0, 0.0]));
        assert!(!zone.contains([0.0, 501.0]));
    }

    #[test]
    fn rotated_ellipse_uses_degrees() {
        let zone = SoundZone {
            center: [0.0, 0.0],
            radius: [1242.0, 866.0],
            angle_deg: -8.0,
        };
        // The major-axis endpoint of the rotated ellipse: inside only with
        // the rotated frame, and only when -8 is read as degrees.
        assert!(zone.contains([1225.0, -172.0]));
        // Mirror across the major axis: outside.
        assert!(!zone.contains([1225.0, 172.0]));
        // Without the rotation the first point is already outside.
        let unrotated = SoundZone {
            angle_deg: 0.0,
            ..zone
        };
        assert!(!unrotated.contains([1225.0, -172.0]));
    }

    #[test]
    fn gain_scales_volume_and_clamps() {
        assert!((row_gain(10) - 0.10).abs() < 1e-6);
        assert!((row_gain(70) - 0.70).abs() < 1e-6);
        assert!((row_gain(100) - 1.0).abs() < 1e-6);
        assert!((row_gain(150) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn map_and_world_roundtrip() {
        assert_eq!(map_to_world([5323.0, 4501.0], 744.0), [5323.0, 744.0, -4501.0]);
        assert_eq!(world_to_map([5323.0, 744.0, -4501.0]), [5323.0, 4501.0]);
    }

    #[test]
    fn planning_resolves_d5_states_in_field_order() {
        let dir = TempDir::new("plan");
        std::fs::create_dir_all(dir.0.join("Interface")).unwrap();
        std::fs::write(dir.0.join("Bera.mp3"), b"x").unwrap();
        std::fs::write(dir.0.join("sfx_river.wav"), b"x").unwrap();
        let index = SoundIndex::build(&dir.0).unwrap();
        let table = table(vec![row(
            "zone",
            "Bera.mp3",
            "SFX_River.mp3",
            "-",
            0.0,
            0.0,
            1.0,
            0.0,
            0.0,
            100,
            1,
        )]);
        let ambience = load_ambience("Adl", &table).unwrap();
        let plan = plan_ambience(&ambience, &index);
        assert_eq!(plan.len(), 3);
        assert_eq!(plan[0].reference, "Bera.mp3");
        assert_eq!(plan[0].state, SoundRefState::Resolved);
        assert_eq!(plan[0].resolved, Some(PathBuf::from("Bera.mp3")));
        assert_eq!(plan[1].state, SoundRefState::ResolvedStem);
        assert_eq!(plan[1].resolved, Some(PathBuf::from("sfx_river.wav")));
        assert_eq!(plan[2].state, SoundRefState::Skipped);
        assert_eq!(plan[2].resolved, None);
        assert_eq!(plan[0].gain, 1.0);

        let unknown = AmbienceTable {
            map_key: "Adl".to_string(),
            rows: vec![AmbienceRow {
                index: 0,
                name: "x".to_string(),
                files: [Some("SFX_EldPriDn01W.mp3".to_string()), None, None],
                zone: SoundZone {
                    center: [0.0, 0.0],
                    radius: [1.0, 0.0],
                    angle_deg: 0.0,
                },
                volume: 100,
                sound_type: 0,
            }],
        };
        let plan = plan_ambience(&unknown, &index);
        assert_eq!(plan[0].state, SoundRefState::Unresolved);
        assert_eq!(plan[0].resolved, None);
    }

    #[test]
    fn shell_link_and_empty_wav_are_recognised() {
        let mut link = vec![0u8; 76];
        link[0..4].copy_from_slice(&[0x4C, 0x00, 0x00, 0x00]);
        link[4..20].copy_from_slice(&[
            0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x46,
        ]);
        assert!(crate::is_shell_link(&link));
        assert!(!crate::is_shell_link(b"RIFF....WAVE"));

        let mut fmt = Vec::new();
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&2u16.to_le_bytes());
        fmt.extend_from_slice(&44100u32.to_le_bytes());
        fmt.extend_from_slice(&176400u32.to_le_bytes());
        fmt.extend_from_slice(&4u16.to_le_bytes());
        fmt.extend_from_slice(&16u16.to_le_bytes());
        let mut body = Vec::new();
        for (id, payload) in [(b"fmt ", fmt), (b"data", Vec::new())] {
            body.extend_from_slice(id);
            body.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            body.extend_from_slice(&payload);
        }
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&((body.len() as u32) + 4).to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(&body);
        assert!(crate::parse_wav(&wav).unwrap().is_empty());
    }
}
