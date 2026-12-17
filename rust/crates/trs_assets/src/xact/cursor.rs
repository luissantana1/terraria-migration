//! A bounds-checked little-endian cursor over a byte slice, shared by the XSB and XGS readers. Every read past the
//! end is [`AssetError::Truncated`], so a corrupt offset can never panic.

use crate::AssetError;

pub(crate) struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(data: &'a [u8]) -> Cursor<'a> {
        Cursor { data, pos: 0 }
    }

    /// Moves to an absolute offset (the offset may equal the length; the next read then fails).
    pub fn seek(&mut self, off: u64) -> Result<(), AssetError> {
        if off > self.data.len() as u64 {
            return Err(AssetError::Truncated);
        }
        self.pos = off as usize;
        Ok(())
    }

    pub fn skip(&mut self, n: usize) -> Result<(), AssetError> {
        self.take(n).map(|_| ())
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8], AssetError> {
        let end = self.pos.checked_add(n).ok_or(AssetError::Truncated)?;
        let s = self.data.get(self.pos..end).ok_or(AssetError::Truncated)?;
        self.pos = end;
        Ok(s)
    }

    pub fn u8(&mut self) -> Result<u8, AssetError> {
        Ok(self.take(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16, AssetError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn i16(&mut self) -> Result<i16, AssetError> {
        Ok(self.u16()? as i16)
    }

    pub fn u32(&mut self) -> Result<u32, AssetError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn i32(&mut self) -> Result<i32, AssetError> {
        Ok(self.u32()? as i32)
    }

    pub fn f32(&mut self) -> Result<f32, AssetError> {
        Ok(f32::from_bits(self.u32()?))
    }
}

/// A NUL-terminated string at an absolute offset (FAudio reads names with `strlen`); a missing terminator is an error.
pub(crate) fn cstr_at(data: &[u8], off: u64) -> Result<String, AssetError> {
    let off = usize::try_from(off).map_err(|_| AssetError::Truncated)?;
    let tail = data.get(off..).ok_or(AssetError::Truncated)?;
    let n = tail.iter().position(|&b| b == 0).ok_or(AssetError::Corrupt("unterminated string".into()))?;
    Ok(String::from_utf8_lossy(&tail[..n]).into_owned())
}
