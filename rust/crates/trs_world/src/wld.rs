//! The `.wld` reader (`WorldFile.LoadWorld_Version2`), read-only: the format header (version, the Re-Logic metadata,
//! section positions, frame importance), the start of the world header (name and size), and the tile section. The
//! rest of the world header (flags, times, bosses) and the later sections (chests, signs, NPCs) are skipped by the
//! section positions until something needs them.

use crate::{Tile, World};

#[derive(Debug, Clone, PartialEq)]
pub enum WldError {
    Io(String),
    Truncated,
    Unsupported(String),
    Corrupt(String),
}

impl std::fmt::Display for WldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WldError::Io(e) => write!(f, "I/O: {e}"),
            WldError::Truncated => f.write_str("truncated world file"),
            WldError::Unsupported(e) => write!(f, "unsupported world file: {e}"),
            WldError::Corrupt(e) => write!(f, "corrupt world file: {e}"),
        }
    }
}

impl std::error::Error for WldError {}

/// Versions 88 and later use the sectioned format (`LoadWorld_Version2`); older ones are not read.
pub const MIN_VERSION: i32 = 88;
/// `FileMetadata`'s magic: "relogic" in the low 56 bits.
const MAGIC: u64 = 27981915666277746;
const FILE_TYPE_WORLD: u8 = 2;

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], WldError> {
        if n > self.data.len() - self.pos {
            return Err(WldError::Truncated);
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, WldError> {
        Ok(self.bytes(1)?[0])
    }
    fn i16(&mut self) -> Result<i16, WldError> {
        Ok(i16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }
    fn u16(&mut self) -> Result<u16, WldError> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, WldError> {
        Ok(i32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }
    fn f64(&mut self) -> Result<f64, WldError> {
        Ok(f64::from_le_bytes(self.bytes(8)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, WldError> {
        Ok(u64::from_le_bytes(self.bytes(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String, WldError> {
        let mut len = 0usize;
        for shift in (0..35).step_by(7) {
            let b = self.u8()?;
            len |= ((b & 0x7F) as usize) << shift;
            if b & 0x80 == 0 {
                let s = self.bytes(len)?;
                return String::from_utf8(s.to_vec()).map_err(|_| WldError::Corrupt("string is not UTF-8".into()));
            }
        }
        Err(WldError::Corrupt("string length".into()))
    }
}

/// Reads a world file with vanilla's `TileID.Sets.SaveSlopes`.
pub fn load(path: &std::path::Path) -> Result<World, WldError> {
    let data = std::fs::read(path).map_err(|e| WldError::Io(format!("{}: {e}", path.display())))?;
    read(&data, &|ty| crate::tables::tile_sets::SAVE_SLOPES.has(ty as u32))
}

/// Reads a world. `save_slopes(type)` is `TileID.Sets.SaveSlopes` (solid tiles and `NonSolidSaveSlopes`): slope bits
/// in the file only apply to those types, as in `LoadWorldTiles`.
pub fn read(data: &[u8], save_slopes: &dyn Fn(u16) -> bool) -> Result<World, WldError> {
    let mut r = Reader { data, pos: 0 };
    let version = r.i32()?;
    if version < MIN_VERSION {
        return Err(WldError::Unsupported(format!("version {version} (before release 88)")));
    }
    if version >= 135 {
        let meta = r.u64()?;
        if meta & 0x00FF_FFFF_FFFF_FFFF != MAGIC {
            return Err(WldError::Corrupt("not a Re-Logic file".into()));
        }
        if (meta >> 56) as u8 != FILE_TYPE_WORLD {
            return Err(WldError::Corrupt(format!("file type {}, not a world", meta >> 56)));
        }
        let _revision = r.bytes(4)?;
        let _favorite = r.u64()?;
    }
    let n = r.i16()?;
    if n < 3 {
        return Err(WldError::Corrupt(format!("{n} section positions")));
    }
    let positions: Vec<usize> = (0..n).map(|_| r.i32().map(|p| p as usize)).collect::<Result<_, _>>()?;
    let count = r.u16()? as usize;
    let mut importance = vec![false; count];
    let (mut byte, mut bit) = (0u8, 128u8);
    for flag in importance.iter_mut() {
        if bit == 128 {
            byte = r.u8()?;
            bit = 1;
        } else {
            bit <<= 1;
        }
        *flag = byte & bit == bit;
    }
    if r.pos != positions[0] {
        return Err(WldError::Corrupt(format!("header ends at {}, section 0 starts at {}", r.pos, positions[0])));
    }

    // World header: only what the reader needs; the section positions skip the rest.
    let name = r.string()?;
    if version >= 179 {
        if version == 179 {
            r.i32()?;
        } else {
            r.string()?;
        }
        r.u64()?;
    }
    if version >= 181 {
        r.bytes(16)?;
    }
    let _world_id = r.i32()?;
    let _bounds = r.bytes(16)?;
    let height = r.i32()?;
    let width = r.i32()?;
    if !(1..=20000).contains(&width) || !(1..=20000).contains(&height) {
        return Err(WldError::Corrupt(format!("size {width}x{height}")));
    }
    // `LoadWorldFlags` up to the spawn point and the layers.
    let mut tenth_anniversary_world = false;
    if version >= 209 {
        r.i32()?;
        // `drunkWorld` (222), `getGoodWorld` (227), `tenthAnniversaryWorld` (238), then five more flags.
        let flags = [222, 227, 238, 239, 241, 249, 266, 267, 302].iter().filter(|&&v| version >= v).count();
        let bytes = r.bytes(flags)?;
        if version >= 238 {
            tenth_anniversary_world = bytes[2] != 0;
        }
    } else {
        if version >= 112 {
            r.u8()?;
        }
        if version == 208 {
            r.u8()?;
        }
    }
    if version >= 141 {
        r.u64()?;
    }
    if version >= 284 {
        r.u64()?;
    }
    // moonType, treeX[3], treeStyle[4], caveBackX[3], caveBackStyle[4], ice/jungle/hell back styles.
    r.bytes(1 + 4 * (3 + 4 + 3 + 4 + 3))?;
    let spawn = (r.i32()?, r.i32()?);
    let world_surface = r.f64()?;
    let rock_layer = r.f64()?;
    if positions[1] > data.len() {
        return Err(WldError::Truncated);
    }
    r.pos = positions[1];

    let mut world = World::new(width as usize, height as usize);
    world.name = name;
    world.version = version;
    world.spawn = spawn;
    world.world_surface = world_surface;
    world.rock_layer = rock_layer;
    world.tenth_anniversary_world = tenth_anniversary_world;
    read_tiles(&mut r, &mut world, &importance, save_slopes)?;
    if r.pos != positions[2] {
        return Err(WldError::Corrupt(format!("tiles end at {}, section 2 starts at {}", r.pos, positions[2])));
    }
    Ok(world)
}

/// `LoadWorldTiles`: per column, top to bottom, a header byte and up to three more, then the fields they announce
/// and a run length of identical tiles below.
fn read_tiles(r: &mut Reader<'_>, w: &mut World, importance: &[bool], save_slopes: &dyn Fn(u16) -> bool) -> Result<(), WldError> {
    let height = w.height;
    for x in 0..w.width {
        let mut y = 0;
        while y < height {
            let mut t = Tile::default();
            let h1 = r.u8()?;
            let h2 = if h1 & 1 != 0 { r.u8()? } else { 0 };
            let h3 = if h2 & 1 != 0 { r.u8()? } else { 0 };
            let h4 = if h3 & 1 != 0 { r.u8()? } else { 0 };
            if h1 & 2 != 0 {
                t.set_active(true);
                let ty = if h1 & 0x20 != 0 {
                    let lo = r.u8()? as u16;
                    ((r.u8()? as u16) << 8) | lo
                } else {
                    r.u8()? as u16
                };
                t.tile_type = ty;
                let important = *importance
                    .get(ty as usize)
                    .ok_or_else(|| WldError::Corrupt(format!("tile type {ty} beyond the importance table")))?;
                if important {
                    t.frame_x = r.i16()?;
                    t.frame_y = r.i16()?;
                    if ty == 144 {
                        t.frame_y = 0;
                    }
                } else {
                    t.frame_x = -1;
                    t.frame_y = -1;
                }
                if h3 & 8 != 0 {
                    t.set_color(r.u8()?);
                }
            }
            if h1 & 4 != 0 {
                t.wall = r.u8()? as u16;
                if h3 & 0x10 != 0 {
                    t.set_wall_color(r.u8()?);
                }
            }
            let liquid = (h1 & 0x18) >> 3;
            if liquid != 0 {
                t.liquid = r.u8()?;
                if h3 & 0x80 != 0 {
                    t.set_liquid_type(crate::tile::LIQUID_SHIMMER);
                } else if liquid > 1 {
                    t.set_liquid_type(if liquid == 2 { crate::tile::LIQUID_LAVA } else { crate::tile::LIQUID_HONEY });
                }
            }
            if h2 > 1 {
                t.set_wire(h2 & 2 != 0);
                t.set_wire2(h2 & 4 != 0);
                t.set_wire3(h2 & 8 != 0);
                let shape = (h2 & 0x70) >> 4;
                if shape != 0 && save_slopes(t.tile_type) {
                    if shape == 1 {
                        t.set_half_brick(true);
                    } else {
                        t.set_slope(shape - 1);
                    }
                }
            }
            if h3 > 1 {
                t.set_actuator(h3 & 2 != 0);
                t.set_in_active(h3 & 4 != 0);
                t.set_wire4(h3 & 0x20 != 0);
                if h3 & 0x40 != 0 {
                    t.wall |= (r.u8()? as u16) << 8;
                }
            }
            if h4 > 1 {
                t.set_invisible_block(h4 & 2 != 0);
                t.set_invisible_wall(h4 & 4 != 0);
                t.set_fullbright_block(h4 & 8 != 0);
                t.set_fullbright_wall(h4 & 0x10 != 0);
            }
            let run = match (h1 & 0xC0) >> 6 {
                0 => 0,
                1 => r.u8()? as usize,
                _ => r.i16()? as u16 as usize,
            };
            if y + run >= height {
                return Err(WldError::Corrupt(format!("run of {run} past the bottom at column {x}, row {y}")));
            }
            let base = x * height;
            for k in 0..=run {
                w.tiles[base + y + k] = t;
            }
            y += run + 1;
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A sectioned world file: version 279, metadata, 3 positions, importance with type 5 frame-important, a header,
    /// then the given tile bytes.
    pub(crate) fn build(width: i32, height: i32, tiles: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&279i32.to_le_bytes());
        out.extend_from_slice(&(MAGIC | ((FILE_TYPE_WORLD as u64) << 56)).to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&3i16.to_le_bytes());
        let pos_at = out.len();
        out.extend_from_slice(&[0; 12]);
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(&[0b0010_0000, 0]);
        let p0 = out.len();
        let name = b"Test";
        out.push(name.len() as u8);
        out.extend_from_slice(name);
        out.push(1);
        out.push(b'1');
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&[0; 16]);
        out.extend_from_slice(&7i32.to_le_bytes());
        out.extend_from_slice(&[0; 16]);
        out.extend_from_slice(&height.to_le_bytes());
        out.extend_from_slice(&width.to_le_bytes());
        // Version 279: game mode, 8 world flags (222..267), creation time; then the fixed block, spawn and layers.
        out.extend_from_slice(&0i32.to_le_bytes());
        out.extend_from_slice(&[0; 8]);
        out.extend_from_slice(&0u64.to_le_bytes());
        out.extend_from_slice(&[0; 1 + 4 * 17]);
        out.extend_from_slice(&3i32.to_le_bytes());
        out.extend_from_slice(&1i32.to_le_bytes());
        out.extend_from_slice(&1.5f64.to_le_bytes());
        out.extend_from_slice(&2.5f64.to_le_bytes());
        out.extend_from_slice(b"rest-of-the-header-is-skipped");
        let p1 = out.len();
        out.extend_from_slice(tiles);
        let p2 = out.len();
        for (i, p) in [p0, p1, p2].iter().enumerate() {
            out[pos_at + 4 * i..pos_at + 4 * i + 4].copy_from_slice(&(*p as i32).to_le_bytes());
        }
        out
    }

    #[test]
    fn reads_tiles_runs_and_flags() {
        // 2 columns × 4 rows.
        // Column 0: a dirt tile (type 0) with a 3-tile run.
        // Column 1: type 5 (frame-important, frames 18, 36), wall 300 (two bytes), painted 7; then water 255 with
        // half brick bits (type 0 is solid here) and a run of 1; then an empty tile.
        let mut t = Vec::new();
        t.extend_from_slice(&[0b0100_0010, 0, 3]);
        // h1: active, wall, has h2; h2: has h3; h3: paint (8), wall high byte (0x40).
        t.extend_from_slice(&[0b0000_0111, 0b0000_0001, 0b0100_1000, 5]);
        t.extend_from_slice(&18i16.to_le_bytes());
        t.extend_from_slice(&36i16.to_le_bytes());
        t.extend_from_slice(&[7, 300u16 as u8, (300u16 >> 8) as u8]);
        // Water (liquid 1 → 0x08), active dirt, h2 with half brick (shape 1 → 0x10), run 1.
        t.extend_from_slice(&[0b0100_1011, 0b0001_0000, 0, 255, 1]);
        t.extend_from_slice(&[0]);
        let file = build(2, 4, &t);
        let w = read(&file, &|ty| ty == 0).unwrap();
        assert_eq!((w.name.as_str(), w.width, w.height, w.version), ("Test", 2, 4, 279));
        assert_eq!((w.spawn, w.world_surface, w.rock_layer), ((3, 1), 1.5, 2.5));
        for y in 0..4 {
            let d = w.tile(0, y);
            assert!(d.active() && d.tile_type == 0 && d.frame_x == -1);
        }
        let a = w.tile(1, 0);
        assert_eq!((a.tile_type, a.frame_x, a.frame_y, a.wall, a.color()), (5, 18, 36, 300, 7));
        for y in 1..3 {
            let b = w.tile(1, y);
            assert!(b.active() && b.half_brick());
            assert_eq!((b.liquid, b.liquid_type()), (255, 0));
        }
        assert!(!w.tile(1, 3).active());
    }

    #[test]
    fn slope_bits_follow_save_slopes() {
        // A 1×4 world: an active type-0 tile whose second header byte says shape 3 (slope 2), then three empty
        // tiles.
        let file = build(1, 4, &[0b0000_0011, 0b0011_0000, 0, 0, 0, 0]);
        let sloped = read(&file, &|_| true).unwrap();
        assert_eq!(sloped.tile(0, 0).slope(), 2);
        let flat = read(&file, &|_| false).unwrap();
        assert_eq!(flat.tile(0, 0).slope(), 0);
    }

    #[test]
    fn bad_files_are_errors() {
        let t = [0b1100_0010u8, 0, 3, 0];
        let file = build(1, 4, &t);
        assert!(read(&file, &|_| true).is_ok());
        for n in 0..file.len() {
            assert!(read(&file[..n], &|_| true).is_err(), "truncated to {n}");
        }
        // A run past the bottom.
        let file = build(1, 4, &[0b0100_0010, 0, 9]);
        assert!(matches!(read(&file, &|_| true), Err(WldError::Corrupt(_))));
        let mut old = build(1, 4, &t);
        old[0..4].copy_from_slice(&87i32.to_le_bytes());
        assert!(matches!(read(&old, &|_| true), Err(WldError::Unsupported(_))));
    }
}
