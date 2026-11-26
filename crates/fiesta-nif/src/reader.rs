use crate::NifError;

/// Little-endian cursor over a byte slice.
#[derive(Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    pub legacy_101: bool,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            legacy_101: false,
        }
    }

    pub fn pos(&self) -> usize {
        self.pos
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
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }

    /// Reads up to `max` bytes until a newline, consuming the newline.
    pub fn line(&mut self, max: usize) -> Result<String, NifError> {
        let start = self.pos;
        let limit = start.saturating_add(max).min(self.data.len());
        for i in start..limit {
            if self.data[i] == b'\n' {
                let text = String::from_utf8_lossy(&self.data[start..i]).into_owned();
                self.pos = i + 1;
                return Ok(text);
            }
        }
        Err(NifError::HeaderLineTooLong(max))
    }
}
