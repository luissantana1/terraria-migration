//! `Texture2D`: surface format, size, mip levels. Terraria's textures are `Color` (premultiplied RGBA8); the DXT
//! formats are decoded to RGBA8 in software in case a file uses them. Only the top mip level is kept: pixel art is
//! drawn with nearest sampling and no mips.

use crate::xnb::{Reader, Xnb};
use crate::AssetError;

const COLOR: i32 = 0;
const DXT1: i32 = 4;
const DXT3: i32 = 5;
const DXT5: i32 = 6;

/// Premultiplied RGBA8, row by row from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Only its width and height, of an .xnb or a PNG.
pub fn size_of_file(file: &[u8]) -> Option<[i32; 2]> {
    if file.starts_with(b"\x89PNG") {
        let n = |at: usize| Some(i32::from_be_bytes(file.get(at..at + 4)?.try_into().ok()?));
        return Some([n(16)?, n(20)?]);
    }
    let x = Xnb::parse(file).ok()?;
    let (_, mut r) = x.primary().ok().filter(|p| p.0 == "Texture2DReader")?;
    let _format = r.i32().ok()?;
    Some([r.u32().ok()? as i32, r.u32().ok()? as i32])
}

impl Texture {
    /// A mod's picture may be a PNG instead.
    pub fn from_xnb(file: &[u8]) -> Result<Self, AssetError> {
        if file.starts_with(b"\x89PNG") {
            return Self::from_png(file);
        }
        let x = Xnb::parse(file)?;
        let (name, mut r) = x.primary()?;
        if name != "Texture2DReader" {
            return Err(AssetError::WrongType { expected: "Texture2DReader", found: name.to_string() });
        }
        Self::read(&mut r)
    }

    /// The colours are multiplied with their alpha, as the content's are.
    fn from_png(file: &[u8]) -> Result<Self, AssetError> {
        let bad = |e: png::DecodingError| AssetError::Corrupt(format!("PNG: {e}"));
        let mut d = png::Decoder::new(std::io::Cursor::new(file));
        d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut r = d.read_info().map_err(bad)?;
        let size = r.output_buffer_size().filter(|_| r.info().width <= 16384 && r.info().height <= 16384).ok_or_else(|| AssetError::Corrupt("a PNG that is too large".into()))?;
        let mut b = vec![0; size];
        let info = r.next_frame(&mut b).map_err(bad)?;
        b.truncate(info.buffer_size());
        let mut rgba = match info.color_type {
            png::ColorType::Rgba => b,
            png::ColorType::GrayscaleAlpha => b.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
            c => return Err(AssetError::Unsupported(format!("PNG colours {c:?}"))),
        };
        for p in rgba.chunks_exact_mut(4) {
            let a = p[3] as u32;
            p[..3].iter_mut().for_each(|c| *c = ((*c as u32 * a + 127) / 255) as u8);
        }
        Ok(Self { width: info.width, height: info.height, rgba })
    }

    /// The object data after the reader index (also used inside a `SpriteFont`).
    pub fn read(r: &mut Reader<'_>) -> Result<Self, AssetError> {
        let format = r.i32()?;
        let width = r.u32()?;
        let height = r.u32()?;
        let levels = r.u32()?;
        if width == 0 || height == 0 || width > 16384 || height > 16384 || levels == 0 {
            return Err(AssetError::Corrupt(format!("texture {width}x{height}, {levels} levels")));
        }
        let size = r.u32()? as usize;
        let data = r.bytes(size)?;
        let (w, h) = (width as usize, height as usize);
        let rgba = match format {
            COLOR => {
                if size != w * h * 4 {
                    return Err(AssetError::Corrupt(format!("{size} bytes for {width}x{height} RGBA8")));
                }
                data.to_vec()
            }
            DXT1 | DXT3 | DXT5 => decode_dxt(format, data, w, h)?,
            f => return Err(AssetError::Unsupported(format!("surface format {f}"))),
        };
        // Skip the other mip levels.
        for _ in 1..levels {
            let n = r.u32()? as usize;
            r.bytes(n)?;
        }
        Ok(Self { width, height, rgba })
    }
}

fn decode_dxt(format: i32, data: &[u8], w: usize, h: usize) -> Result<Vec<u8>, AssetError> {
    let block = if format == DXT1 { 8 } else { 16 };
    let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
    if data.len() != bw * bh * block {
        return Err(AssetError::Corrupt(format!("{} bytes for {w}x{h} DXT", data.len())));
    }
    let mut out = vec![0u8; w * h * 4];
    for by in 0..bh {
        for bx in 0..bw {
            let b = &data[(by * bw + bx) * block..][..block];
            let (alpha, color) = if format == DXT1 { (None, b) } else { (Some(&b[..8]), &b[8..]) };
            let c0 = u16::from_le_bytes([color[0], color[1]]);
            let c1 = u16::from_le_bytes([color[2], color[3]]);
            let p0 = rgb565(c0);
            let p1 = rgb565(c1);
            let mix = |a: [u8; 3], b: [u8; 3], wa: u16, wb: u16, d: u16| {
                [0, 1, 2].map(|i| ((a[i] as u16 * wa + b[i] as u16 * wb) / d) as u8)
            };
            let four_color = format != DXT1 || c0 > c1;
            let palette: [[u8; 4]; 4] = if four_color {
                let p2 = mix(p0, p1, 2, 1, 3);
                let p3 = mix(p0, p1, 1, 2, 3);
                [[p0[0], p0[1], p0[2], 255], [p1[0], p1[1], p1[2], 255], [p2[0], p2[1], p2[2], 255], [p3[0], p3[1], p3[2], 255]]
            } else {
                let p2 = mix(p0, p1, 1, 1, 2);
                [[p0[0], p0[1], p0[2], 255], [p1[0], p1[1], p1[2], 255], [p2[0], p2[1], p2[2], 255], [0, 0, 0, 0]]
            };
            let indices = u32::from_le_bytes([color[4], color[5], color[6], color[7]]);
            for py in 0..4 {
                for px in 0..4 {
                    let (x, y) = (bx * 4 + px, by * 4 + py);
                    if x >= w || y >= h {
                        continue;
                    }
                    let i = py * 4 + px;
                    let mut p = palette[((indices >> (2 * i)) & 3) as usize];
                    if let Some(a) = alpha {
                        p[3] = if format == DXT3 {
                            let nib = (u64::from_le_bytes(a.try_into().unwrap()) >> (4 * i)) & 0xF;
                            (nib * 17) as u8
                        } else {
                            dxt5_alpha(a, i)
                        };
                    }
                    out[(y * w + x) * 4..][..4].copy_from_slice(&p);
                }
            }
        }
    }
    Ok(out)
}

fn rgb565(c: u16) -> [u8; 3] {
    let r = ((c >> 11) & 31) as u32;
    let g = ((c >> 5) & 63) as u32;
    let b = (c & 31) as u32;
    [(r * 255 / 31) as u8, (g * 255 / 63) as u8, (b * 255 / 31) as u8]
}

fn dxt5_alpha(a: &[u8], i: usize) -> u8 {
    let (a0, a1) = (a[0] as u32, a[1] as u32);
    let bits = u64::from_le_bytes([a[2], a[3], a[4], a[5], a[6], a[7], 0, 0]);
    let code = ((bits >> (3 * i)) & 7) as u32;
    let v = match code {
        0 => a0,
        1 => a1,
        c if a0 > a1 => ((8 - c) * a0 + (c - 1) * a1) / 7,
        6 => 0,
        7 => 255,
        c => ((6 - c) * a0 + (c - 1) * a1) / 5,
    };
    v as u8
}

/// The bytes of a `Color` texture object (format, size, one level), for tests.
pub fn build_color_object(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    o.extend_from_slice(&COLOR.to_le_bytes());
    o.extend_from_slice(&width.to_le_bytes());
    o.extend_from_slice(&height.to_le_bytes());
    o.extend_from_slice(&1u32.to_le_bytes());
    o.extend_from_slice(&(rgba.len() as u32).to_le_bytes());
    o.extend_from_slice(rgba);
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xnb::build_uncompressed;

    #[test]
    fn color_texture() {
        let px: Vec<u8> = (0..16).collect();
        let mut obj = vec![1];
        obj.extend(build_color_object(2, 2, &px));
        let t = Texture::from_xnb(&build_uncompressed(&["Texture2DReader"], &obj)).unwrap();
        assert_eq!((t.width, t.height), (2, 2));
        assert_eq!(t.rgba, px);
    }

    #[test]
    fn wrong_type_and_bad_sizes() {
        let file = build_uncompressed(&["SoundEffectReader"], &[1, 0, 0, 0, 0]);
        assert!(matches!(Texture::from_xnb(&file), Err(AssetError::WrongType { .. })));
        let mut obj = vec![1];
        obj.extend(build_color_object(2, 2, &[0; 12]));
        assert!(Texture::from_xnb(&build_uncompressed(&["Texture2DReader"], &obj)).is_err());
        let mut obj = vec![1];
        obj.extend(build_color_object(0, 2, &[]));
        assert!(Texture::from_xnb(&build_uncompressed(&["Texture2DReader"], &obj)).is_err());
    }

    #[test]
    fn dxt1_block() {
        // c0 = pure red, c1 = pure blue, indices: row 0 = 0,1,2,3.
        let mut b = Vec::new();
        b.extend_from_slice(&0xF800u16.to_le_bytes());
        b.extend_from_slice(&0x001Fu16.to_le_bytes());
        b.extend_from_slice(&0b11_10_01_00u32.to_le_bytes());
        let out = decode_dxt(DXT1, &b, 4, 1).unwrap();
        assert_eq!(&out[0..4], &[255, 0, 0, 255]);
        assert_eq!(&out[4..8], &[0, 0, 255, 255]);
        assert_eq!(&out[8..12], &[170, 0, 85, 255]);
        assert_eq!(&out[12..16], &[85, 0, 170, 255]);
    }
}
