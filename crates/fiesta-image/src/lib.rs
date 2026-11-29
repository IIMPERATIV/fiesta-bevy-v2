//! Pure image decoders for Fiesta assets (F1).
//!
//! No Bevy, no filesystem, no colour management. Bytes in, RGBA bytes out
//! or a typed error. The DXT1 routine was measured against embedded
//! `NiPixelData` in NIFs (D0022), including its alpha behaviour when the two
//! endpoint colours are stored in the reversed order.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImageError {
    TooShort { needed: usize, available: usize },
    InvalidDimensions,
}

impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooShort { needed, available } => {
                write!(f, "DXT1 needs {needed} bytes, got {available}")
            }
            Self::InvalidDimensions => write!(f, "invalid DXT1 dimensions"),
        }
    }
}

impl std::error::Error for ImageError {}

/// Unpack a 5:6:5 RGB endpoint into 8-bit RGB.
pub fn rgb565(value: u16) -> [u8; 3] {
    let r = ((value >> 11) & 0x1F) as u32;
    let g = ((value >> 5) & 0x3F) as u32;
    let b = (value & 0x1F) as u32;
    [
        ((r * 255 + 15) / 31) as u8,
        ((g * 255 + 31) / 63) as u8,
        ((b * 255 + 15) / 31) as u8,
    ]
}

/// Decode a DXT1 block stream into tightly packed RGBA8.
///
/// Four-by-four blocks are stored row-major. When `c0 > c1` the two
/// interpolated colours are used; otherwise the second interpolation is
/// transparent black (the authored DXT1 alpha case).
pub fn decode_dxt1_rgba(data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, ImageError> {
    if width == 0 || height == 0 {
        return Err(ImageError::InvalidDimensions);
    }
    let blocks_x = width.div_ceil(4);
    let blocks_y = height.div_ceil(4);
    let needed = (blocks_x * blocks_y * 8) as usize;
    if data.len() < needed {
        return Err(ImageError::TooShort {
            needed,
            available: data.len(),
        });
    }

    let mut out = vec![0u8; (width * height * 4) as usize];
    for by in 0..blocks_y {
        for bx in 0..blocks_x {
            let base = ((by * blocks_x + bx) * 8) as usize;
            let c0 = u16::from_le_bytes([data[base], data[base + 1]]);
            let c1 = u16::from_le_bytes([data[base + 2], data[base + 3]]);
            let bits = u32::from_le_bytes([
                data[base + 4],
                data[base + 5],
                data[base + 6],
                data[base + 7],
            ]);
            let p0 = rgb565(c0);
            let p1 = rgb565(c1);
            let mut colors = [[0u8; 4]; 4];
            colors[0] = [p0[0], p0[1], p0[2], 255];
            colors[1] = [p1[0], p1[1], p1[2], 255];
            if c0 > c1 {
                colors[2] = [
                    ((p0[0] as u32 * 2 + p1[0] as u32) / 3) as u8,
                    ((p0[1] as u32 * 2 + p1[1] as u32) / 3) as u8,
                    ((p0[2] as u32 * 2 + p1[2] as u32) / 3) as u8,
                    255,
                ];
                colors[3] = [
                    ((p0[0] as u32 + p1[0] as u32 * 2) / 3) as u8,
                    ((p0[1] as u32 + p1[1] as u32 * 2) / 3) as u8,
                    ((p0[2] as u32 + p1[2] as u32 * 2) / 3) as u8,
                    255,
                ];
            } else {
                colors[2] = [
                    ((p0[0] as u32 + p1[0] as u32) / 2) as u8,
                    ((p0[1] as u32 + p1[1] as u32) / 2) as u8,
                    ((p0[2] as u32 + p1[2] as u32) / 2) as u8,
                    255,
                ];
                colors[3] = [0, 0, 0, 0];
            }

            for i in 0..16u32 {
                let index = ((bits >> (i * 2)) & 0x3) as usize;
                let x = bx * 4 + (i % 4);
                let y = by * 4 + (i / 4);
                if x < width && y < height {
                    let offset = ((y * width + x) * 4) as usize;
                    out[offset..offset + 4].copy_from_slice(&colors[index]);
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb565_extremes() {
        assert_eq!(rgb565(0), [0, 0, 0]);
        assert_eq!(rgb565(0xFFFF), [255, 255, 255]);
        assert_eq!(rgb565(0xF800), [255, 0, 0]);
        assert_eq!(rgb565(0x07E0), [0, 255, 0]);
        assert_eq!(rgb565(0x001F), [0, 0, 255]);
    }

    #[test]
    fn four_by_four_block_decodes_to_sixty_four_rgba_bytes() {
        // c0 = white, c1 = black, every index selects c0.
        let block = [0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        let out = decode_dxt1_rgba(&block, 4, 4).unwrap();
        assert_eq!(out.len(), 64);
        assert_eq!(&out[0..4], &[255, 255, 255, 255]);
    }

    #[test]
    fn reversed_endpoints_produce_transparent_black() {
        // c0 < c1: index 3 is transparent black in DXT1.
        let block = [0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
        let out = decode_dxt1_rgba(&block, 4, 4).unwrap();
        assert_eq!(&out[12..16], &[0, 0, 0, 0]);
    }

    #[test]
    fn short_input_is_a_typed_error() {
        let err = decode_dxt1_rgba(&[0; 4], 4, 4).unwrap_err();
        assert_eq!(
            err,
            ImageError::TooShort {
                needed: 8,
                available: 4
            }
        );
    }

    #[test]
    fn zero_dimension_is_rejected() {
        assert_eq!(
            decode_dxt1_rgba(&[], 0, 4).unwrap_err(),
            ImageError::InvalidDimensions
        );
    }
}
