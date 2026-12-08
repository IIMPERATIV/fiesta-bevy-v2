use crate::NifError;

/// Little-endian cursor over a byte slice.
#[derive(Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    pub legacy_101: bool,
    /// Some 10.1.0.0 geometry blocks carry the `NiGeometryData` Group ID
    /// field, some do not. `None` selects the layout from the block bytes;
    /// tests can pin a variant with `Some(false)`/`Some(true)`.
    pub geometry_101_group_id: Option<bool>,
    /// Strings that could not be decoded as UTF-8. Fiesta stores Korean
    /// names as CP949 in NIFs, so the bytes are kept lossily but the gap is
    /// counted and reported by the audit instead of being silently swallowed.
    pub invalid_strings: usize,
    /// Set when a 10.1 keyframe body has float data where the scale count
    /// should be. The measured trailing skip differs for that variant.
    pub keyframe_scale_desync: bool,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            legacy_101: false,
            geometry_101_group_id: None,
            invalid_strings: 0,
            keyframe_scale_desync: false,
        }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    pub fn data(&self) -> &'a [u8] {
        self.data
    }

    pub fn seek(&mut self, pos: usize) -> Result<(), NifError> {
        if pos > self.data.len() {
            return Err(NifError::Eof {
                wanted: 0,
                at: pos,
                len: self.data.len(),
            });
        }
        self.pos = pos;
        Ok(())
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8], NifError> {
        let end = self.pos.checked_add(n).ok_or(NifError::Eof {
            wanted: n,
            at: self.pos,
            len: self.data.len(),
        })?;
        if end > self.data.len() {
            return Err(NifError::Eof {
                wanted: n,
                at: self.pos,
                len: self.data.len(),
            });
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    pub fn u8(&mut self) -> Result<u8, NifError> {
        Ok(self.take(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16, NifError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn u32(&mut self) -> Result<u32, NifError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn i32(&mut self) -> Result<i32, NifError> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn f32(&mut self) -> Result<f32, NifError> {
        let b = self.take(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Length-prefixed string (`u32` byte count, then raw bytes).
    pub fn string(&mut self) -> Result<String, NifError> {
        let n = self.u32()? as usize;
        if n > 1_000_000 {
            return Err(NifError::StringTooLong(n));
        }
        let bytes = self.take(n)?;
        match std::str::from_utf8(bytes) {
            Ok(text) => Ok(text.to_owned()),
            Err(_) => {
                self.invalid_strings += 1;
                Ok(String::from_utf8_lossy(bytes).into_owned())
            }
        }
    }

    /// Reads up to `max` bytes until a newline, consuming the newline.
    pub fn line(&mut self, max: usize) -> Result<String, NifError> {
        let start = self.pos;
        let limit = start.saturating_add(max).min(self.data.len());
        for i in start..limit {
            if self.data[i] == b'\n' {
                let bytes = &self.data[start..i];
                let text = match std::str::from_utf8(bytes) {
                    Ok(text) => text.to_owned(),
                    Err(_) => {
                        self.invalid_strings += 1;
                        String::from_utf8_lossy(bytes).into_owned()
                    }
                };
                self.pos = i + 1;
                return Ok(text);
            }
        }
        Err(NifError::HeaderLineTooLong(max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_string_is_counted_not_swallowed() {
        let bytes = [3, 0, 0, 0, b'a', 0xFF, b'b'];
        let mut reader = Reader::new(&bytes);
        let text = reader.string().unwrap();
        assert_eq!(reader.invalid_strings, 1);
        assert!(text.contains('a'));
        assert_eq!(reader.pos(), bytes.len());
    }

    #[test]
    fn valid_string_is_not_counted() {
        let bytes = [3, 0, 0, 0, b'a', b'b', b'c'];
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.string().unwrap(), "abc");
        assert_eq!(reader.invalid_strings, 0);
    }
}
