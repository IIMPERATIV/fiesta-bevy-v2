//! RIFF/WAVE container reader (`ressound`).
//!
//! The container carries its own format in the `fmt ` chunk, so every value is
//! taken verbatim from the file (D0067). The measured corpus in
//! `docs/specs/M8.1.md` 2.1/2.2 has `fmt ` chunks of 16, 18, 20 and 40 bytes,
//! PCM plus Microsoft GSM 6.10 (`0x0031`), and a few unknown metadata chunks
//! (`scot`, `iXML`, `bext`, ...). Nothing here normalises sample rates or
//! guesses missing fields.

use std::ops::Range;

use crate::error::AudioError;
use crate::{AudioCodec, SoundContainer, SoundKind};

const WAVE_FORMAT_PCM: u16 = 0x0001;
const WAVE_FORMAT_GSM610: u16 = 0x0031;

/// Parsed `fmt ` chunk. Field names follow RIFF/WAVE (`wFormatTag`,
/// `nChannels`, `nSamplesPerSec`, ...).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavFormat {
    pub format_tag: u16,
    pub channels: u16,
    pub sample_rate: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    /// `fmt.cbSize`, only read when the `fmt ` chunk is at least 18 bytes.
    pub cb_size: u16,
    /// `fmt.wSamplesPerBlock` extension, only present for GSM 6.10.
    pub samples_per_block: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavChunk {
    pub id: [u8; 4],
    pub size: u32,
    /// Byte range of the chunk payload in the parsed slice.
    pub body: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavFile {
    pub format: WavFormat,
    /// All chunks in file order, including `fmt ` and `data`.
    pub chunks: Vec<WavChunk>,
    /// `fact.dwSampleLength`.
    pub fact_samples: Option<u32>,
}

impl WavFile {
    pub fn data_chunk(&self) -> Option<&WavChunk> {
        self.chunks.iter().find(|chunk| &chunk.id == b"data")
    }

    /// True when the first `data` chunk is empty or missing. The corpus has
    /// three such placeholders (`s_title.wav`, `FemaleVoice\19_01.wav`,
    /// `MaleVoice\19_01.wav`), M8.1 2.2.
    pub fn is_empty(&self) -> bool {
        self.data_chunk().map(|chunk| chunk.size == 0).unwrap_or(true)
    }
}

impl SoundContainer for WavFile {
    fn kind(&self) -> SoundKind {
        SoundKind::Wav
    }

    fn codec(&self) -> AudioCodec {
        match self.format.format_tag {
            WAVE_FORMAT_PCM => AudioCodec::Pcm {
                bits_per_sample: self.format.bits_per_sample,
            },
            WAVE_FORMAT_GSM610 => match self.format.samples_per_block {
                Some(samples_per_block) => AudioCodec::Gsm610 { samples_per_block },
                // A 0x0031 fmt chunk without wSamplesPerBlock is not
                // confidently GSM 6.10. Report the tag instead of inventing
                // the 320 that every measured file carries.
                None => AudioCodec::Unknown {
                    format_tag: WAVE_FORMAT_GSM610,
                },
            },
            format_tag => AudioCodec::Unknown { format_tag },
        }
    }
}

/// Parse one RIFF/WAVE buffer. Chunk boundaries and the `fmt ` payload are
/// read exactly as stored; unknown chunks are kept in `chunks` and skipped.
pub fn parse_wav(data: &[u8]) -> Result<WavFile, AudioError> {
    if data.len() < 12 {
        return Err(AudioError::TooShort {
            what: "RIFF header",
            len: data.len(),
        });
    }
    if &data[0..4] != b"RIFF" {
        return Err(AudioError::NotRiff {
            found: [data[0], data[1], data[2], data[3]],
        });
    }
    if &data[8..12] != b"WAVE" {
        return Err(AudioError::NotWave);
    }

    let mut chunks = Vec::new();
    let mut format = None;
    let mut fact_samples = None;
    let mut pos = 12usize;
    while pos + 8 <= data.len() {
        let id = [data[pos], data[pos + 1], data[pos + 2], data[pos + 3]];
        let size = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap());
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(size as usize);
        if body_end > data.len() {
            // A known chunk must fit. An unknown header behind the last
            // complete chunk is trailing junk: `ressound\IceBoltLEA1Snd.wav`
            // ends with 12 such bytes after a complete `data` chunk, and the
            // riff size field covers the whole file (M8.1 2.2).
            if id == *b"fmt " || id == *b"data" || id == *b"fact" {
                return Err(AudioError::ChunkOverrun {
                    at: pos,
                    wanted: size as usize,
                    len: data.len(),
                });
            }
            break;
        }
        chunks.push(WavChunk {
            id,
            size,
            body: body_start..body_end,
        });
        if id == *b"fmt " && format.is_none() {
            format = Some(parse_fmt(&data[body_start..body_end])?);
        } else if id == *b"fact" && size >= 4 {
            fact_samples = Some(u32::from_le_bytes(
                data[body_start..body_start + 4].try_into().unwrap(),
            ));
        }
        // RIFF chunks are word aligned: an odd payload is followed by one pad
        // byte that is not part of the chunk.
        pos = body_end + ((size as usize) & 1);
    }

    let format = format.ok_or(AudioError::NoFormatChunk)?;
    Ok(WavFile {
        format,
        chunks,
        fact_samples,
    })
}

fn parse_fmt(body: &[u8]) -> Result<WavFormat, AudioError> {
    if body.len() < 16 {
        return Err(AudioError::TooShort {
            what: "fmt chunk",
            len: body.len(),
        });
    }
    let format_tag = u16::from_le_bytes(body[0..2].try_into().unwrap());
    let samples_per_block = if format_tag == WAVE_FORMAT_GSM610 && body.len() >= 20 {
        Some(u16::from_le_bytes(body[18..20].try_into().unwrap()))
    } else {
        None
    };
    Ok(WavFormat {
        format_tag,
        channels: u16::from_le_bytes(body[2..4].try_into().unwrap()),
        sample_rate: u32::from_le_bytes(body[4..8].try_into().unwrap()),
        avg_bytes_per_sec: u32::from_le_bytes(body[8..12].try_into().unwrap()),
        block_align: u16::from_le_bytes(body[12..14].try_into().unwrap()),
        bits_per_sample: u16::from_le_bytes(body[14..16].try_into().unwrap()),
        cb_size: if body.len() >= 18 {
            u16::from_le_bytes(body[16..18].try_into().unwrap())
        } else {
            0
        },
        samples_per_block,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a RIFF/WAVE buffer from chunk id/payload pairs. Odd payloads get
    /// the one-byte RIFF pad.
    fn riff(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut body = Vec::new();
        for (id, payload) in chunks {
            body.extend_from_slice(*id);
            body.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            body.extend_from_slice(payload);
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

    fn fmt_pcm(channels: u16, rate: u32, bits: u16) -> Vec<u8> {
        let block_align = channels * bits / 8;
        let avg_bytes = rate * block_align as u32;
        let mut out = Vec::new();
        out.extend_from_slice(&WAVE_FORMAT_PCM.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&avg_bytes.to_le_bytes());
        out.extend_from_slice(&block_align.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out
    }

    fn fmt_with_tail(base: Vec<u8>, cb_size: u16, tail: &[u8]) -> Vec<u8> {
        let mut out = base;
        out.extend_from_slice(&cb_size.to_le_bytes());
        out.extend_from_slice(tail);
        out
    }

    #[test]
    fn parses_pcm_fmt16() {
        let data = riff(&[
            (b"fmt ", fmt_pcm(2, 44100, 16)),
            (b"data", vec![0u8; 16]),
        ]);
        let wav = parse_wav(&data).unwrap();
        assert_eq!(wav.format.format_tag, WAVE_FORMAT_PCM);
        assert_eq!(wav.format.channels, 2);
        assert_eq!(wav.format.sample_rate, 44100);
        assert_eq!(wav.format.avg_bytes_per_sec, 176400);
        assert_eq!(wav.format.block_align, 4);
        assert_eq!(wav.format.bits_per_sample, 16);
        assert_eq!(wav.format.cb_size, 0);
        assert_eq!(wav.format.samples_per_block, None);
        assert_eq!(wav.codec(), AudioCodec::Pcm { bits_per_sample: 16 });
        assert_eq!(wav.chunks.len(), 2);
        assert_eq!(wav.data_chunk().unwrap().body, 44..60);
    }

    #[test]
    fn parses_padded_fmt18_and_fmt40() {
        let fmt18 = fmt_with_tail(fmt_pcm(1, 22050, 16), 0, &[]);
        assert_eq!(fmt18.len(), 18);
        let wav = parse_wav(&riff(&[
            (b"fmt ", fmt18),
            (b"data", vec![0u8; 4]),
        ]))
        .unwrap();
        assert_eq!(wav.codec(), AudioCodec::Pcm { bits_per_sample: 16 });
        assert_eq!(wav.format.cb_size, 0);

        let fmt40 = fmt_with_tail(fmt_pcm(1, 22050, 16), 0, &[0u8; 22]);
        assert_eq!(fmt40.len(), 40);
        let wav = parse_wav(&riff(&[
            (b"fmt ", fmt40),
            (b"data", vec![0u8; 4]),
        ]))
        .unwrap();
        assert_eq!(wav.codec(), AudioCodec::Pcm { bits_per_sample: 16 });
        assert_eq!(wav.format.cb_size, 0);
    }

    #[test]
    fn parses_gsm610_fmt20() {
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&WAVE_FORMAT_GSM610.to_le_bytes());
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&44100u32.to_le_bytes());
        fmt.extend_from_slice(&8957u32.to_le_bytes());
        fmt.extend_from_slice(&65u16.to_le_bytes());
        fmt.extend_from_slice(&0u16.to_le_bytes());
        fmt.extend_from_slice(&2u16.to_le_bytes());
        fmt.extend_from_slice(&320u16.to_le_bytes());
        assert_eq!(fmt.len(), 20);
        let wav = parse_wav(&riff(&[
            (b"fmt ", fmt),
            (b"fact", 72320u32.to_le_bytes().to_vec()),
            (b"data", vec![0u8; 65]),
        ]))
        .unwrap();
        assert_eq!(wav.format.format_tag, WAVE_FORMAT_GSM610);
        assert_eq!(wav.format.samples_per_block, Some(320));
        assert_eq!(wav.codec(), AudioCodec::Gsm610 { samples_per_block: 320 });
        assert_eq!(wav.fact_samples, Some(72320));
    }

    #[test]
    fn odd_chunks_are_padded_and_unknown_chunks_are_kept() {
        let data = riff(&[
            (b"fmt ", fmt_pcm(1, 22050, 16)),
            (b"junk", vec![0xAA, 0xBB, 0xCC]),
            (b"fact", 7u32.to_le_bytes().to_vec()),
            (b"data", vec![0u8; 8]),
        ]);
        let wav = parse_wav(&data).unwrap();
        let ids: Vec<[u8; 4]> = wav.chunks.iter().map(|chunk| chunk.id).collect();
        assert_eq!(ids, [*b"fmt ", *b"junk", *b"fact", *b"data"]);
        assert_eq!(wav.fact_samples, Some(7));
        assert_eq!(wav.data_chunk().unwrap().size, 8);
        // 12 header + 24 fmt + (8 + 3 + 1 pad) junk + 12 fact + 8 data header.
        assert_eq!(wav.data_chunk().unwrap().body.start, 68);
    }

    #[test]
    fn empty_data_chunk_is_a_placeholder() {
        let wav = parse_wav(&riff(&[
            (b"fmt ", fmt_pcm(2, 44100, 16)),
            (b"fact", 0u32.to_le_bytes().to_vec()),
            (b"data", Vec::new()),
        ]))
        .unwrap();
        assert!(wav.is_empty());
        assert_eq!(wav.codec(), AudioCodec::Pcm { bits_per_sample: 16 });
    }

    #[test]
    fn non_riff_buffer_is_rejected() {
        let mut data = vec![0u8; 12];
        data[0..4].copy_from_slice(b"MThd");
        data[8..12].copy_from_slice(b"WAVE");
        assert_eq!(
            parse_wav(&data),
            Err(AudioError::NotRiff {
                found: *b"MThd"
            })
        );
    }

    #[test]
    fn trailing_junk_after_data_is_tolerated() {
        let mut data = riff(&[
            (b"fmt ", fmt_pcm(1, 22050, 16)),
            (b"data", vec![0u8; 16]),
        ]);
        // IceBoltLEA1Snd.wav shape: 12 bytes after the complete data chunk
        // that decode to a bogus chunk header.
        data.extend_from_slice(&[
            0xF6, 0xFF, 0xF6, 0xFF, 0xF8, 0xFF, 0xF6, 0xFF, 0xF8, 0xFF, 0xF6, 0xFF,
        ]);
        let wav = parse_wav(&data).unwrap();
        assert_eq!(wav.data_chunk().unwrap().size, 16);
    }

    #[test]
    fn truncated_known_chunk_is_an_error() {
        let mut data = riff(&[(b"fmt ", fmt_pcm(1, 22050, 16))]);
        data.extend_from_slice(b"data");
        data.extend_from_slice(&1000u32.to_le_bytes());
        data.extend_from_slice(&[0u8; 4]);
        assert!(matches!(
            parse_wav(&data),
            Err(AudioError::ChunkOverrun { .. })
        ));
    }
}
