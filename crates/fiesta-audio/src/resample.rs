//! Band-limited PCM16 resampling for authored one-shots.
//!
//! `rodio`'s mixer converts a source to the output sample rate with linear
//! interpolation. That is fine for ordinary material, but a 22.05 kHz file
//! whose content sits at the Nyquist frequency (the authored
//! `interface\SFX_CLICK.wav` is a 11.025 kHz tone) turns into a triangle wave
//! and folds harmonics back into the audible band (AUDIO-003). This module
//! resamples such files once, before playback, with a windowed-sinc low-pass
//! so the mixer receives material that is already at the playback rate.
//!
//! The reader keeps the authored values; the resampler only changes the
//! container rate of the bytes that are handed to the audio device.

use crate::error::AudioError;
use crate::wav::parse_wav;

const WAVE_FORMAT_PCM: u16 = 0x0001;

/// Half the number of input samples the windowed-sinc kernel spans.
const HALF_WIDTH: f64 = 16.0;

/// Resample a PCM16 WAV buffer to `target_rate`.
///
/// Returns `Ok(None)` when the buffer is already at `target_rate`, is not a
/// WAV, or uses a format this function does not decode. The caller keeps the
/// original bytes in that case. A malformed WAV is reported as an error.
pub fn resample_wav_pcm16(
    data: &[u8],
    target_rate: u32,
) -> Result<Option<Vec<u8>>, AudioError> {
    if target_rate == 0
        || data.len() < 12
        || &data[0..4] != b"RIFF"
        || &data[8..12] != b"WAVE"
    {
        return Ok(None);
    }

    let wav = parse_wav(data)?;
    if wav.format.format_tag != WAVE_FORMAT_PCM
        || wav.format.bits_per_sample != 16
        || wav.format.channels == 0
        || wav.format.sample_rate == target_rate
    {
        return Ok(None);
    }

    let Some(chunk) = wav.data_chunk() else {
        return Ok(None);
    };
    let body = &data[chunk.body.clone()];
    let channels = wav.format.channels as usize;
    if body.is_empty() || body.len() % (channels * 2) != 0 {
        return Ok(None);
    }

    let samples: Vec<i16> = body
        .chunks_exact(2)
        .map(|bytes| i16::from_le_bytes([bytes[0], bytes[1]]))
        .collect();
    let resampled = resample_pcm16(
        &samples,
        channels,
        wav.format.sample_rate,
        target_rate,
    );
    Ok(Some(encode_pcm16_wav(
        &resampled,
        channels,
        target_rate,
    )))
}

/// Resample interleaved PCM16 samples with a Hann-windowed sinc kernel.
///
/// The kernel cutoff is the lower of the two Nyquist frequencies, so
/// downsampling is band-limited and upsampling suppresses interpolation
/// images. The weights are normalised per output frame, which also handles
/// the clipped kernel at the start and end of the buffer.
pub fn resample_pcm16(
    samples: &[i16],
    channels: usize,
    from_rate: u32,
    to_rate: u32,
) -> Vec<i16> {
    if channels == 0
        || from_rate == 0
        || to_rate == 0
        || from_rate == to_rate
        || samples.is_empty()
    {
        return samples.to_vec();
    }
    let frames = samples.len() / channels;
    if frames == 0 {
        return Vec::new();
    }

    let ratio = to_rate as f64 / from_rate as f64;
    let output_frames = ((frames as f64) * ratio).round().max(1.0) as usize;
    let cutoff = ratio.min(1.0);
    let mut output = Vec::with_capacity(output_frames * channels);
    let mut accumulator = vec![0.0f64; channels];

    for frame in 0..output_frames {
        let position = frame as f64 / ratio;
        let center = position.floor() as isize;
        accumulator.fill(0.0);
        let mut norm = 0.0f64;

        let first = center - HALF_WIDTH as isize + 1;
        let last = center + HALF_WIDTH as isize;
        for source in first..=last {
            if source < 0 || source >= frames as isize {
                continue;
            }
            let offset = position - source as f64;
            let window =
                0.5 + 0.5 * (std::f64::consts::PI * offset / HALF_WIDTH).cos();
            let argument = std::f64::consts::PI * cutoff * offset;
            let sinc = if argument.abs() < 1e-9 {
                1.0
            } else {
                argument.sin() / argument
            };
            let weight = sinc * window;
            let base = source as usize * channels;
            for channel in 0..channels {
                accumulator[channel] += samples[base + channel] as f64 * weight;
            }
            norm += weight;
        }

        if norm.abs() < 1e-9 {
            output.extend(std::iter::repeat_n(0, channels));
            continue;
        }
        for channel in 0..channels {
            let value = accumulator[channel] / norm;
            output.push(value.round().clamp(i16::MIN as f64, i16::MAX as f64) as i16);
        }
    }

    output
}

/// Encode interleaved PCM16 samples as a canonical 44-byte RIFF/WAVE file.
fn encode_pcm16_wav(samples: &[i16], channels: usize, sample_rate: u32) -> Vec<u8> {
    let data_len = samples.len() * 2;
    let block_align = (channels * 2) as u16;
    let byte_rate = sample_rate * block_align as u32;
    let mut output = Vec::with_capacity(44 + data_len);
    output.extend_from_slice(b"RIFF");
    output.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    output.extend_from_slice(b"WAVE");
    output.extend_from_slice(b"fmt ");
    output.extend_from_slice(&16u32.to_le_bytes());
    output.extend_from_slice(&WAVE_FORMAT_PCM.to_le_bytes());
    output.extend_from_slice(&(channels as u16).to_le_bytes());
    output.extend_from_slice(&sample_rate.to_le_bytes());
    output.extend_from_slice(&byte_rate.to_le_bytes());
    output.extend_from_slice(&block_align.to_le_bytes());
    output.extend_from_slice(&16u16.to_le_bytes());
    output.extend_from_slice(b"data");
    output.extend_from_slice(&(data_len as u32).to_le_bytes());
    for sample in samples {
        output.extend_from_slice(&sample.to_le_bytes());
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm16_wav(samples: &[i16], channels: u16, rate: u32) -> Vec<u8> {
        encode_pcm16_wav(samples, channels as usize, rate)
    }

    fn decode_pcm16(wav: &[u8]) -> (Vec<i16>, u16, u32) {
        let parsed = parse_wav(wav).unwrap();
        let chunk = parsed.data_chunk().unwrap();
        let body = &wav[chunk.body.clone()];
        let samples = body
            .chunks_exact(2)
            .map(|bytes| i16::from_le_bytes([bytes[0], bytes[1]]))
            .collect();
        (
            samples,
            parsed.format.channels,
            parsed.format.sample_rate,
        )
    }

    /// Goertzel magnitude for one frequency bin.
    fn goertzel(samples: &[f64], rate: f64, frequency: f64) -> f64 {
        let len = samples.len() as f64;
        let bin = (0.5 + len * frequency / rate).floor();
        let omega = 2.0 * std::f64::consts::PI * bin / len;
        let coeff = 2.0 * omega.cos();
        let (mut s1, mut s2) = (0.0, 0.0);
        for &sample in samples {
            let s0 = sample + coeff * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        (s1 * s1 + s2 * s2 - coeff * s1 * s2).sqrt()
    }

    #[test]
    fn doubles_the_frame_count_at_twice_the_rate() {
        let input = vec![100i16; 200];
        let output = resample_pcm16(&input, 1, 22_050, 44_100);
        assert_eq!(output.len(), 400);
    }

    #[test]
    fn dc_survives_the_kernel() {
        let input = vec![1234i16; 2000];
        let output = resample_pcm16(&input, 1, 22_050, 48_000);
        assert_eq!(output.len(), 4354);
        assert!(output.iter().all(|sample| (*sample - 1234).abs() <= 1));
    }

    #[test]
    fn nyquist_tone_does_not_fold_back_into_the_audible_band() {
        // 11.025 kHz at 22.05 kHz is the authored SFX_CLICK.wav case. A linear
        // resampler turns it into a triangle wave and folds the third harmonic
        // into 15 kHz at 48 kHz.
        let input: Vec<i16> = (0..4410)
            .map(|index| if index % 2 == 0 { 10_000 } else { -10_000 })
            .collect();
        let output = resample_pcm16(&input, 1, 22_050, 48_000);
        let floats: Vec<f64> = output.iter().map(|sample| *sample as f64).collect();
        let fundamental = goertzel(&floats, 48_000.0, 11_025.0);
        let alias = goertzel(&floats, 48_000.0, 15_000.0);
        assert!(
            fundamental > alias * 100.0,
            "fundamental {fundamental} alias {alias}"
        );
    }

    #[test]
    fn wav_at_the_target_rate_is_left_alone() {
        let wav = pcm16_wav(&[1, 2, 3, 4], 1, 48_000);
        assert_eq!(resample_wav_pcm16(&wav, 48_000), Ok(None));
    }

    #[test]
    fn non_wav_bytes_are_left_alone() {
        assert_eq!(
            resample_wav_pcm16(b"ID3\x04\x00\x00\x00\x00\x00\x00", 48_000),
            Ok(None)
        );
    }

    #[test]
    fn resampled_wav_round_trips_through_the_reader() {
        let wav = pcm16_wav(&[100; 1108], 1, 22_050);
        let resampled = resample_wav_pcm16(&wav, 48_000).unwrap().unwrap();
        let (samples, channels, rate) = decode_pcm16(&resampled);
        assert_eq!(channels, 1);
        assert_eq!(rate, 48_000);
        assert_eq!(samples.len(), 2412);
        assert!(samples.iter().all(|sample| (*sample - 100).abs() <= 1));
    }
}
