//! MPEG audio container reader (`ressound\*.mp3`).
//!
//! Only the container level is read: the optional ID3v2 tag and the first
//! MPEG frame header. Decoding is M8.2. Bitrate and sample-rate tables are
//! the published MPEG-1/2/2.5 values (ISO/IEC 11172-3), not calibrated
//! numbers; every measured Fiesta file is MPEG-1 Layer III at 44.1 kHz
//! (M8.1 2.1).

use crate::error::AudioError;
use crate::{AudioCodec, SoundContainer, SoundKind};

/// The frame sync is searched in this window after the ID3v2 tag (M8.1 D3).
const SYNC_WINDOW: usize = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpegVersion {
    V1,
    V2,
    V25,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpegLayer {
    Layer1,
    Layer2,
    Layer3,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp3FrameHeader {
    pub version: MpegVersion,
    pub layer: MpegLayer,
    pub bitrate_kbps: u32,
    pub sample_rate: u32,
    /// 0 Stereo, 1 Joint Stereo, 2 Dual Channel, 3 Mono.
    pub channel_mode: u8,
    pub padding: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id3v2Tag {
    /// (Major, Revision) from the tag header.
    pub version: (u8, u8),
    pub flags: u8,
    /// Synchsafe payload size including padding, excluding the 10-byte
    /// header and the optional 10-byte footer.
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp3File {
    pub id3: Option<Id3v2Tag>,
    pub first_frame_at: usize,
    pub first_frame: Option<Mp3FrameHeader>,
}

impl SoundContainer for Mp3File {
    fn kind(&self) -> SoundKind {
        SoundKind::Mp3
    }

    fn codec(&self) -> AudioCodec {
        AudioCodec::MpegLayer3
    }
}

/// Parse the ID3v2 tag (if any) and the first MPEG frame header.
pub fn parse_mp3(data: &[u8]) -> Result<Mp3File, AudioError> {
    let mut id3 = None;
    let mut start = 0usize;
    if data.len() >= 3 && &data[0..3] == b"ID3" {
        if data.len() < 10 {
            return Err(AudioError::TooShort {
                what: "ID3v2 header",
                len: data.len(),
            });
        }
        let version = (data[3], data[4]);
        let flags = data[5];
        let size = synchsafe(&data[6..10]);
        id3 = Some(Id3v2Tag {
            version,
            flags,
            size,
        });
        start = 10usize.saturating_add(size as usize);
        if flags & 0x10 != 0 {
            // An ID3v2.4 footer is another 10 bytes before the first frame.
            start += 10;
        }
    }

    let end = start.saturating_add(SYNC_WINDOW).min(data.len());
    let mut at = start;
    while at + 4 <= end {
        if data[at] == 0xFF && data[at + 1] & 0xE0 == 0xE0 {
            if let Some(first_frame) = decode_frame(&data[at..at + 4]) {
                return Ok(Mp3File {
                    id3,
                    first_frame_at: at,
                    first_frame: Some(first_frame),
                });
            }
        }
        at += 1;
    }
    Err(AudioError::NoFrame)
}

fn synchsafe(bytes: &[u8]) -> u32 {
    ((bytes[0] & 0x7F) as u32) << 21
        | ((bytes[1] & 0x7F) as u32) << 14
        | ((bytes[2] & 0x7F) as u32) << 7
        | (bytes[3] & 0x7F) as u32
}

fn decode_frame(header: &[u8]) -> Option<Mp3FrameHeader> {
    let version = match (header[1] >> 3) & 0x3 {
        0b11 => MpegVersion::V1,
        0b10 => MpegVersion::V2,
        0b00 => MpegVersion::V25,
        _ => return None,
    };
    let layer = match (header[1] >> 1) & 0x3 {
        0b11 => MpegLayer::Layer1,
        0b10 => MpegLayer::Layer2,
        0b01 => MpegLayer::Layer3,
        _ => return None,
    };
    let bitrate_index = (header[2] >> 4) & 0xF;
    let sample_index = (header[2] >> 2) & 0x3;
    let padding = (header[2] >> 1) & 1 == 1;
    let channel_mode = (header[3] >> 6) & 0x3;
    Some(Mp3FrameHeader {
        version,
        layer,
        bitrate_kbps: bitrate_kbps(version, layer, bitrate_index)?,
        sample_rate: sample_rate(version, sample_index)?,
        channel_mode,
        padding,
    })
}

const V1_LAYER1: [u32; 15] = [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448];
const V1_LAYER2: [u32; 15] = [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384];
const V1_LAYER3: [u32; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
const V2_LAYER1: [u32; 15] = [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256];
const V2_LAYER23: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];

fn bitrate_kbps(version: MpegVersion, layer: MpegLayer, index: u8) -> Option<u32> {
    // Index 0 is free format and index 15 is invalid; neither is a number.
    if index == 0 || index >= 15 {
        return None;
    }
    let table = match (version, layer) {
        (MpegVersion::V1, MpegLayer::Layer1) => V1_LAYER1,
        (MpegVersion::V1, MpegLayer::Layer2) => V1_LAYER2,
        (MpegVersion::V1, MpegLayer::Layer3) => V1_LAYER3,
        (_, MpegLayer::Layer1) => V2_LAYER1,
        (_, MpegLayer::Layer2 | MpegLayer::Layer3) => V2_LAYER23,
    };
    Some(table[index as usize])
}

const V1_RATES: [u32; 3] = [44100, 48000, 32000];
const V2_RATES: [u32; 3] = [22050, 24000, 16000];
const V25_RATES: [u32; 3] = [11025, 12000, 8000];

fn sample_rate(version: MpegVersion, index: u8) -> Option<u32> {
    if index >= 3 {
        return None;
    }
    let table = match version {
        MpegVersion::V1 => V1_RATES,
        MpegVersion::V2 => V2_RATES,
        MpegVersion::V25 => V25_RATES,
    };
    Some(table[index as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_id3v2_and_first_frame() {
        let mut data = Vec::new();
        data.extend_from_slice(b"ID3");
        data.extend_from_slice(&[3, 0, 0]);
        data.extend_from_slice(&[0x00, 0x00, 0x07, 0x76]); // synchsafe 1014
        data.extend_from_slice(&vec![0u8; 1014]);
        data.extend_from_slice(&[0xFF, 0xFB, 0xB2, 0x00]);
        assert_eq!(data.len(), 1028);

        let file = parse_mp3(&data).unwrap();
        assert_eq!(
            file.id3,
            Some(Id3v2Tag {
                version: (3, 0),
                flags: 0,
                size: 1014,
            })
        );
        assert_eq!(file.first_frame_at, 1024);
        let frame = file.first_frame.unwrap();
        assert_eq!(frame.version, MpegVersion::V1);
        assert_eq!(frame.layer, MpegLayer::Layer3);
        assert_eq!(frame.bitrate_kbps, 192);
        assert_eq!(frame.sample_rate, 44100);
        assert_eq!(frame.channel_mode, 0);
        // 0xB2 = 1011 0010: bitrate index 11, sample index 0, padding bit 1.
        assert!(frame.padding);
    }

    #[test]
    fn parses_frame_without_id3() {
        let file = parse_mp3(&[0xFF, 0xFB, 0x90, 0x04]).unwrap();
        assert_eq!(file.id3, None);
        assert_eq!(file.first_frame_at, 0);
        let frame = file.first_frame.unwrap();
        assert_eq!(frame.version, MpegVersion::V1);
        assert_eq!(frame.layer, MpegLayer::Layer3);
        assert_eq!(frame.bitrate_kbps, 128);
        assert_eq!(frame.sample_rate, 44100);
    }

    #[test]
    fn no_sync_is_an_error() {
        assert_eq!(parse_mp3(&[0u8; 32]), Err(AudioError::NoFrame));
    }

    #[test]
    fn oversize_id3_size_is_no_frame() {
        let mut data = b"ID3\x03\x00\x00\x7F\x7F\x7F\x7F".to_vec();
        data.extend_from_slice(&[0u8; 32]);
        assert_eq!(parse_mp3(&data), Err(AudioError::NoFrame));
    }

    #[test]
    fn reserved_frame_bits_are_skipped() {
        // 0xFF 0xE1: version 0b00 (V25), layer 0b00 (reserved). The next
        // valid sync at offset 2 must win.
        let data = [0xFF, 0xE1, 0xFF, 0xFB, 0x90, 0x04];
        let file = parse_mp3(&data).unwrap();
        assert_eq!(file.first_frame_at, 2);
        assert_eq!(file.first_frame.unwrap().bitrate_kbps, 128);
    }
}
