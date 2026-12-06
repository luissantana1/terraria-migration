//! XNB containers (XNA 4.0, versions 4 and 5): the header, LZX decompression with XNB's block framing, the type
//! reader table and the primary object's reader. Every read is bounds-checked; bad input is an error, never a panic.
//!
//! Layout: `"XNB"`, platform byte, version, flags (0x80 = LZX, 0x40 = LZ4, 0x01 = HiDef), total file size (u32), and
//! when compressed the body's decompressed size (u32). The body holds the type reader count (7-bit int), each reader's
//! name and version, the shared resource count, then the primary object: a 1-based reader index and its data.

use crate::AssetError;

const FLAG_LZX: u8 = 0x80;
const FLAG_LZ4: u8 = 0x40;
const HEADER: usize = 10;

/// A little-endian cursor over a byte slice.
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], AssetError> {
        if n > self.remaining() {
            return Err(AssetError::Truncated);
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    pub fn u8(&mut self) -> Result<u8, AssetError> {
        Ok(self.bytes(1)?[0])
    }

    pub fn bool(&mut self) -> Result<bool, AssetError> {
        Ok(self.u8()? != 0)
    }

    pub fn u16(&mut self) -> Result<u16, AssetError> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }

    pub fn u32(&mut self) -> Result<u32, AssetError> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    pub fn i32(&mut self) -> Result<i32, AssetError> {
        Ok(i32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    pub fn f32(&mut self) -> Result<f32, AssetError> {
        Ok(f32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    /// A count that must be non-negative and fit in what is left at `min_size` bytes per element.
    pub fn count(&mut self, min_size: usize) -> Result<usize, AssetError> {
        let n = self.i32()?;
        if n < 0 || (n as usize).saturating_mul(min_size) > self.remaining() {
            return Err(AssetError::Corrupt(format!("count {n}")));
        }
        Ok(n as usize)
    }

    /// .NET's 7-bit encoded int (`BinaryReader.Read7BitEncodedInt`).
    pub fn int7(&mut self) -> Result<u32, AssetError> {
        let mut value = 0u32;
        for shift in (0..35).step_by(7) {
            let b = self.u8()?;
            value |= ((b & 0x7F) as u32) << shift;
            if b & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(AssetError::Corrupt("7-bit int too long".into()))
    }

    /// A .NET string: 7-bit byte length, then UTF-8.
    pub fn string(&mut self) -> Result<String, AssetError> {
        let n = self.int7()? as usize;
        let b = self.bytes(n)?;
        String::from_utf8(b.to_vec()).map_err(|_| AssetError::Corrupt("string is not UTF-8".into()))
    }

    /// `BinaryReader.ReadChar` with UTF-8: one code point, 1-4 bytes.
    pub fn char(&mut self) -> Result<char, AssetError> {
        let first = self.u8()?;
        let len = match first {
            0x00..=0x7F => 1,
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            _ => return Err(AssetError::Corrupt("bad UTF-8 char".into())),
        };
        let mut buf = [first, 0, 0, 0];
        for b in buf.iter_mut().take(len).skip(1) {
            *b = self.u8()?;
        }
        std::str::from_utf8(&buf[..len])
            .ok()
            .and_then(|s| s.chars().next())
            .ok_or_else(|| AssetError::Corrupt("bad UTF-8 char".into()))
    }
}

/// A decoded XNB: the reader table and the body positioned at the primary object.
pub struct Xnb {
    pub readers: Vec<String>,
    body: Vec<u8>,
    start: usize,
}

impl Xnb {
    pub fn parse(file: &[u8]) -> Result<Self, AssetError> {
        let mut r = Reader::new(file);
        if r.bytes(3)? != b"XNB" {
            return Err(AssetError::Corrupt("not an XNB file".into()));
        }
        let _platform = r.u8()?;
        let version = r.u8()?;
        if version != 4 && version != 5 {
            return Err(AssetError::Unsupported(format!("XNB version {version}")));
        }
        let flags = r.u8()?;
        let size = r.u32()? as usize;
        if size != file.len() {
            return Err(AssetError::Corrupt(format!("header says {size} bytes, file has {}", file.len())));
        }
        let body = if flags & FLAG_LZX != 0 {
            let out = r.u32()? as usize;
            decompress_lzx(&file[HEADER + 4..], out)?
        } else if flags & FLAG_LZ4 != 0 {
            return Err(AssetError::Unsupported("LZ4-compressed XNB".into()));
        } else {
            file[HEADER..].to_vec()
        };
        let mut r = Reader::new(&body);
        let n = r.int7()? as usize;
        if n > 256 {
            return Err(AssetError::Corrupt(format!("{n} type readers")));
        }
        let mut readers = Vec::with_capacity(n);
        for _ in 0..n {
            let name = r.string()?;
            let _version = r.i32()?;
            // "Microsoft.Xna.Framework.Content.Texture2DReader, Microsoft.Xna.Framework.Graphics, Version=..." and
            // generic ones, "...Content.ListReader`1[[Microsoft.Xna.Framework.Rectangle, ...]]": keep the type's own
            // short name ("Texture2DReader", "ListReader`1").
            let short = name.split([',', '[']).next().unwrap_or("").trim();
            readers.push(short.rsplit('.').next().unwrap_or(short).to_string());
        }
        if r.int7()? != 0 {
            return Err(AssetError::Unsupported("shared resources".into()));
        }
        let start = r.position();
        Ok(Self { readers, body, start })
    }

    /// The primary object's reader name (short, e.g. `Texture2DReader`) and a reader over its data.
    pub fn primary(&self) -> Result<(&str, Reader<'_>), AssetError> {
        let mut r = Reader::new(&self.body[self.start..]);
        let name = self.reader_name(&mut r)?;
        Ok((name, r))
    }

    /// Reads a 1-based reader index and returns that reader's name.
    pub fn reader_name(&self, r: &mut Reader<'_>) -> Result<&str, AssetError> {
        let index = r.int7()? as usize;
        if index == 0 {
            return Err(AssetError::Corrupt("null object".into()));
        }
        self.readers.get(index - 1).map(String::as_str).ok_or_else(|| AssetError::Corrupt(format!("reader {index}")))
    }
}

/// XNB's LZX stream: blocks of `[size:u16 BE]` (32 KiB output) or `[0xFF][frame:u16 BE][size:u16 BE]`, a 64 KiB
/// window, decoded with `lzxd`.
pub fn decompress_lzx(data: &[u8], out_len: usize) -> Result<Vec<u8>, AssetError> {
    let mut lzx = lzxd::Lzxd::new(lzxd::WindowSize::KB64);
    let mut out = Vec::with_capacity(out_len.min(256 << 20));
    let mut pos = 0;
    while pos < data.len() && out.len() < out_len {
        let hi = data[pos];
        let (frame, block, header) = if hi == 0xFF {
            let h = data.get(pos..pos + 5).ok_or(AssetError::Truncated)?;
            (u16::from_be_bytes([h[1], h[2]]) as usize, u16::from_be_bytes([h[3], h[4]]) as usize, 5)
        } else {
            let h = data.get(pos..pos + 2).ok_or(AssetError::Truncated)?;
            (0x8000, u16::from_be_bytes([h[0], h[1]]) as usize, 2)
        };
        pos += header;
        if block == 0 || frame == 0 {
            break;
        }
        let chunk = data.get(pos..pos + block).ok_or(AssetError::Truncated)?;
        pos += block;
        let frame = frame.min(out_len - out.len());
        let decoded = lzx.decompress_next(chunk, frame).map_err(|e| AssetError::Corrupt(format!("LZX: {e}")))?;
        out.extend_from_slice(decoded);
    }
    if out.len() != out_len {
        return Err(AssetError::Corrupt(format!("LZX gave {} of {out_len} bytes", out.len())));
    }
    Ok(out)
}

/// Builds an uncompressed XNB around `body` (reader table and object), for tests.
pub fn build_uncompressed(readers: &[&str], object: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    write_int7(&mut body, readers.len() as u32);
    for r in readers {
        let name = format!("Microsoft.Xna.Framework.Content.{r}, Microsoft.Xna.Framework.Graphics, Version=4.0.0.0");
        write_int7(&mut body, name.len() as u32);
        body.extend_from_slice(name.as_bytes());
        body.extend_from_slice(&0i32.to_le_bytes());
    }
    write_int7(&mut body, 0);
    body.extend_from_slice(object);
    let mut file = b"XNBw\x05\x00".to_vec();
    file.extend_from_slice(&((HEADER + body.len()) as u32).to_le_bytes());
    file.extend_from_slice(&body);
    file
}

pub fn write_int7(out: &mut Vec<u8>, mut v: u32) {
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn int7_and_strings() {
        for v in [0u32, 1, 127, 128, 300, 16383, 16384, u32::MAX] {
            let mut b = Vec::new();
            write_int7(&mut b, v);
            assert_eq!(Reader::new(&b).int7().unwrap(), v);
        }
        let mut b = Vec::new();
        write_int7(&mut b, 5);
        b.extend_from_slice(b"hello");
        assert_eq!(Reader::new(&b).string().unwrap(), "hello");
        assert!(matches!(Reader::new(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x01]).int7(), Err(AssetError::Corrupt(_))));
    }

    #[test]
    fn utf8_chars() {
        let s = "aé€😀";
        let mut r = Reader::new(s.as_bytes());
        let got: Vec<char> = (0..4).map(|_| r.char().unwrap()).collect();
        assert_eq!(got, s.chars().collect::<Vec<_>>());
        assert!(Reader::new(&[0xFF]).char().is_err());
        assert!(Reader::new(&[0xE2, 0x82]).char().is_err());
    }

    #[test]
    fn header_checks() {
        let ok = build_uncompressed(&["Int32Reader"], &[1, 42, 0, 0, 0]);
        let x = Xnb::parse(&ok).unwrap();
        assert_eq!(x.readers, ["Int32Reader"]);
        let (name, mut r) = x.primary().unwrap();
        assert_eq!(name, "Int32Reader");
        assert_eq!(r.i32().unwrap(), 42);

        let mut bad = ok.clone();
        bad[0] = b'Y';
        assert!(Xnb::parse(&bad).is_err());
        let mut bad = ok.clone();
        bad[4] = 3;
        assert!(matches!(Xnb::parse(&bad), Err(AssetError::Unsupported(_))));
        let mut bad = ok.clone();
        bad[5] = FLAG_LZ4;
        assert!(matches!(Xnb::parse(&bad), Err(AssetError::Unsupported(_))));
        // Every truncation is an error, never a panic.
        for n in 0..ok.len() {
            assert!(Xnb::parse(&ok[..n]).is_err(), "truncated to {n}");
        }
    }

    /// An LZX stream made of one uncompressed block (block type 3), framed as XNB frames it.
    #[test]
    fn lzx_uncompressed_block() {
        let payload: Vec<u8> = (0..1000u32).map(|i| (i * 7 % 251) as u8).collect();
        let chunk = lzx_stored_chunk(&payload);
        let mut framed = vec![0xFF];
        framed.extend_from_slice(&(payload.len() as u16).to_be_bytes());
        framed.extend_from_slice(&(chunk.len() as u16).to_be_bytes());
        framed.extend_from_slice(&chunk);
        assert_eq!(decompress_lzx(&framed, payload.len()).unwrap(), payload);
        assert!(decompress_lzx(&framed[..framed.len() - 10], payload.len()).is_err());
        assert!(decompress_lzx(&framed, payload.len() + 1).is_err());
    }

    /// LZX bit stream for one uncompressed block: the E8 translation bit (0), block type 3 (3 bits), the 24-bit
    /// size, padding to 16 bits, R0..R2 (12 bytes), then the raw bytes. Bits are read as 16-bit little-endian words,
    /// most significant bit first.
    pub(crate) fn lzx_stored_chunk(payload: &[u8]) -> Vec<u8> {
        let mut bits: Vec<bool> = Vec::new();
        let mut put = |v: u32, n: u32| {
            for i in (0..n).rev() {
                bits.push((v >> i) & 1 == 1);
            }
        };
        put(0, 1);
        put(3, 3);
        put(payload.len() as u32, 24);
        while bits.len() % 16 != 0 {
            bits.push(false);
        }
        let mut out = Vec::new();
        for word in bits.chunks(16) {
            let mut w = 0u16;
            for &b in word {
                w = (w << 1) | b as u16;
            }
            out.extend_from_slice(&w.to_le_bytes());
        }
        for r in [1u32, 1, 1] {
            out.extend_from_slice(&r.to_le_bytes());
        }
        out.extend_from_slice(payload);
        if payload.len() % 2 == 1 {
            out.push(0);
        }
        out
    }
}
