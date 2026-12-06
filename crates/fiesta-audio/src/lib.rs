//! Reader for Fiesta Online audio containers (`ressound`) and the Miles
//! Sound System provider plugins (`miles`).
//!
//! Scope is the audio reader (`docs/formats/audio.md`): read RIFF/WAVE and MP3
//! containers at chunk/frame level, identify the codec, identify the nine MSS
//! RIB providers, and resolve authored sound references by file name. Decoding
//! and playback are separate tasks. The crate has no external dependencies
//! and does not touch Bevy.

mod ambience;
mod bgm;
mod damage;
mod error;
mod index;
mod miles;
mod mp3;
mod resample;
mod wav;

pub use error::AudioError;
pub use index::SoundIndex;
pub use miles::{MilesFile, MilesProviderKind, parse_miles_pe};
pub use mp3::{Id3v2Tag, Mp3File, Mp3FrameHeader, MpegLayer, MpegVersion, parse_mp3};
pub use resample::{resample_pcm16, resample_wav_pcm16};
pub use wav::{WavChunk, WavFile, WavFormat, parse_wav};
pub use ambience::{
    AmbienceRow, AmbienceSound, AmbienceTable, SoundRefState, SoundZone, load_ambience,
    load_ambience_file, map_to_world, plan_ambience, row_gain, world_to_map,
};
pub use bgm::{
    BgmPlaylist, BgmRefState, BgmTrack, bgm_delay_secs, bgm_gain, load_bgm, load_bgm_file,
    plan_bgm,
};
pub use damage::{
    DamageSoundRef, DamageSoundRow, DamageSoundTable, load_damage, plan_damage,
};

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioCodec {
    Pcm { bits_per_sample: u16 },
    Gsm610 { samples_per_block: u16 },
    MpegLayer3,
    Unknown { format_tag: u16 },
}

impl fmt::Display for AudioCodec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pcm { bits_per_sample } => write!(f, "pcm{bits_per_sample}"),
            Self::Gsm610 { .. } => f.write_str("gsm610"),
            Self::MpegLayer3 => f.write_str("mp3"),
            Self::Unknown { format_tag } => write!(f, "tag0x{format_tag:04X}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundKind {
    Wav,
    Mp3,
    Miles(MilesProviderKind),
    Foreign,
}

/// Common surface of the three container readers.
pub trait SoundContainer {
    fn kind(&self) -> SoundKind;
    fn codec(&self) -> AudioCodec;
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct WavSignature {
    pub format_tag: u16,
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
}

#[derive(Debug, Clone)]
pub struct SoundEntry {
    /// Path relative to the scanned folder.
    pub path: PathBuf,
    pub bytes: u64,
    pub kind: SoundKind,
    pub codec: AudioCodec,
    pub channels: u16,
    pub sample_rate: u32,
    /// `data` chunk size for WAV, bytes behind the ID3 tag for MP3.
    pub data_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct ScanReport {
    pub entries: Vec<SoundEntry>,
    /// Files with a `.wav` extension, including the one foreign `.wav` file.
    pub wav: usize,
    /// Files with a `.mp3` extension.
    pub mp3: usize,
    pub non_audio: Vec<PathBuf>,
    pub empty_data: Vec<PathBuf>,
    pub wav_signatures: BTreeMap<WavSignature, usize>,
}

#[derive(Debug, Clone)]
pub struct MilesReport {
    /// Path relative to the scanned folder.
    pub files: Vec<(PathBuf, MilesFile)>,
}

/// Walk `dir` recursively and collect every file, sorted by the caller.
pub(crate) fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), AudioError> {
    let entries = std::fs::read_dir(dir).map_err(|err| AudioError::Io(err.to_string()))?;
    for entry in entries {
        let entry = entry.map_err(|err| AudioError::Io(err.to_string()))?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Windows Shell Link header: `4C 00 00 00` and the link CLSID. The corpus
/// has one such file, `ressound\Sample Music.wav` (M8.1 2.2/D6). Public since
/// M8.2 so the playback path can skip it (DL8).
pub fn is_shell_link(data: &[u8]) -> bool {
    const LINK_CLSID: [u8; 16] = [
        0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x46,
    ];
    data.len() >= 20 && data[0..4] == [0x4C, 0x00, 0x00, 0x00] && data[4..20] == LINK_CLSID
}

fn parse_error(path: &Path, error: &AudioError) -> AudioError {
    AudioError::Io(format!("{}: {error}", path.display()))
}

pub fn scan_ressound(ressound: &Path) -> Result<ScanReport, AudioError> {
    let mut files = Vec::new();
    collect_files(ressound, &mut files)?;
    files.sort();
    let mut report = ScanReport {
        entries: Vec::new(),
        wav: 0,
        mp3: 0,
        non_audio: Vec::new(),
        empty_data: Vec::new(),
        wav_signatures: BTreeMap::new(),
    };
    for path in files {
        let data = std::fs::read(&path).map_err(|err| {
            AudioError::Io(format!("{}: {err}", path.display()))
        })?;
        let relative = path.strip_prefix(ressound).unwrap_or(&path).to_path_buf();
        let extension = extension(&path);
        if extension == "wav" {
            report.wav += 1;
        } else if extension == "mp3" {
            report.mp3 += 1;
        }
        let bytes = data.len() as u64;
        if is_shell_link(&data) {
            report.non_audio.push(relative.clone());
            report.entries.push(SoundEntry {
                path: relative,
                bytes,
                kind: SoundKind::Foreign,
                codec: AudioCodec::Unknown { format_tag: 0 },
                channels: 0,
                sample_rate: 0,
                data_bytes: 0,
            });
            continue;
        }
        match extension.as_str() {
            "wav" => {
                let wav = parse_wav(&data).map_err(|err| parse_error(&path, &err))?;
                if wav.is_empty() {
                    report.empty_data.push(relative.clone());
                }
                let signature = WavSignature {
                    format_tag: wav.format.format_tag,
                    channels: wav.format.channels,
                    sample_rate: wav.format.sample_rate,
                    bits_per_sample: wav.format.bits_per_sample,
                };
                *report.wav_signatures.entry(signature).or_insert(0) += 1;
                report.entries.push(SoundEntry {
                    path: relative,
                    bytes,
                    kind: wav.kind(),
                    codec: wav.codec(),
                    channels: wav.format.channels,
                    sample_rate: wav.format.sample_rate,
                    data_bytes: wav
                        .data_chunk()
                        .map(|chunk| chunk.size as u64)
                        .unwrap_or(0),
                });
            }
            "mp3" => {
                let mp3 = parse_mp3(&data).map_err(|err| parse_error(&path, &err))?;
                let frame = mp3.first_frame.as_ref();
                report.entries.push(SoundEntry {
                    path: relative,
                    bytes,
                    kind: mp3.kind(),
                    codec: mp3.codec(),
                    channels: match frame.map(|frame| frame.channel_mode) {
                        Some(3) => 1,
                        Some(_) => 2,
                        None => 0,
                    },
                    sample_rate: frame.map(|frame| frame.sample_rate).unwrap_or(0),
                    data_bytes: (data.len() - mp3.first_frame_at) as u64,
                });
            }
            _ => {
                report.non_audio.push(relative.clone());
                report.entries.push(SoundEntry {
                    path: relative,
                    bytes,
                    kind: SoundKind::Foreign,
                    codec: AudioCodec::Unknown { format_tag: 0 },
                    channels: 0,
                    sample_rate: 0,
                    data_bytes: 0,
                });
            }
        }
    }
    Ok(report)
}

pub fn scan_miles(miles_dir: &Path) -> Result<MilesReport, AudioError> {
    let mut files = Vec::new();
    collect_files(miles_dir, &mut files)?;
    files.sort();
    let mut report = MilesReport { files: Vec::new() };
    for path in files {
        let data = std::fs::read(&path).map_err(|err| {
            AudioError::Io(format!("{}: {err}", path.display()))
        })?;
        let relative = path
            .strip_prefix(miles_dir)
            .unwrap_or(&path)
            .to_path_buf();
        let mut file = parse_miles_pe(&data).map_err(|err| parse_error(&path, &err))?;
        // D4: the authored extension is the authoritative provider kind.
        if let Some(kind) = MilesProviderKind::from_path(&path) {
            file.kind = kind;
        }
        report.files.push((relative, file));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "fiesta-audio-scan-{}-{name}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }

        fn write(&self, name: &str, bytes: &[u8]) {
            std::fs::write(self.0.join(name), bytes).unwrap();
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn pcm_wav(rate: u32, data_len: usize) -> Vec<u8> {
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&rate.to_le_bytes());
        fmt.extend_from_slice(&(rate * 2).to_le_bytes());
        fmt.extend_from_slice(&2u16.to_le_bytes());
        fmt.extend_from_slice(&16u16.to_le_bytes());
        let mut body = Vec::new();
        for (id, payload) in [(b"fmt ", fmt), (b"data", vec![0u8; data_len])] {
            body.extend_from_slice(id);
            body.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            body.extend_from_slice(&payload);
            if payload.len() % 2 == 1 {
                body.push(0);
            }
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((body.len() as u32) + 4).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(&body);
        out
    }

    fn shell_link() -> Vec<u8> {
        let mut data = vec![0u8; 76];
        data[0..4].copy_from_slice(&[0x4C, 0x00, 0x00, 0x00]);
        data[4..20].copy_from_slice(&[
            0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x46,
        ]);
        data
    }

    #[test]
    fn shell_link_magic_is_detected() {
        assert!(is_shell_link(&shell_link()));
        assert!(!is_shell_link(b"RIFF....WAVE"));
    }

    #[test]
    fn scan_classifies_audio_and_foreign_files() {
        let dir = TempDir::new("scan");
        dir.write("one.wav", &pcm_wav(22050, 16));
        dir.write("empty.wav", &pcm_wav(44100, 0));
        dir.write("link.wav", &shell_link());
        dir.write("song.mp3", &[0xFF, 0xFB, 0x90, 0x04, 0, 0, 0, 0]);
        dir.write("notes.dat", b"garbage");

        let report = scan_ressound(dir.path()).unwrap();
        assert_eq!(report.entries.len(), 5);
        assert_eq!(report.wav, 3);
        assert_eq!(report.mp3, 1);
        assert_eq!(
            report.non_audio,
            vec![PathBuf::from("link.wav"), PathBuf::from("notes.dat")]
        );
        assert_eq!(report.empty_data, vec![PathBuf::from("empty.wav")]);
        assert_eq!(
            report.wav_signatures.get(&WavSignature {
                format_tag: 1,
                channels: 1,
                sample_rate: 22050,
                bits_per_sample: 16,
            }),
            Some(&1)
        );
        assert_eq!(
            report.wav_signatures.get(&WavSignature {
                format_tag: 1,
                channels: 1,
                sample_rate: 44100,
                bits_per_sample: 16,
            }),
            Some(&1)
        );
        let link = report
            .entries
            .iter()
            .find(|entry| entry.path == Path::new("link.wav"))
            .unwrap();
        assert_eq!(link.kind, SoundKind::Foreign);
    }
}
