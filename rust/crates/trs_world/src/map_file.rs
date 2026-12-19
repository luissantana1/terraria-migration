//! The `.map` file (plan 70 part 8f3b; decisions 117, 122, 124): vanilla's save and load of the discovered map.
//!
//! Sources (pristine tree):
//! - `Map/MapHelper.cs` 3031-3359 `SaveMap` / `InternalSaveMap`: the writer.
//! - `Map/MapHelper.cs` 3786-4067 `LoadMapVersion2`: the reader. `WorldMap.Load` (Map/WorldMap.cs 177-233) sends every file
//!   with release 326 and no bit 15 here (`num <= 326`, `num > 91`, `num >= 93` for the deflate stream). This is the
//!   reader of the current file, not a legacy one: the writer and the reader agree on the bytes (see "Header").
//! - `Map/WorldMap.cs` 177-255 `Load`, `TryGetMapPath`, `Save`; 256-298 `Clear`, `ClearEdges` (the methods are in
//!   `map_world.rs`).
//! - `IO/FileMetadata.cs`: the 20-byte metadata block.
//!
//! Header (the bytes of a file written by [`encode_map`], all little-endian):
//! - `i32` release: the literal 326 (`curRelease`). Bit 15 (0x8000) is the compressed flag of vanilla's zlib-chunk
//!   variant (`LoadMapVersionCompressed`, 3382-3622); no writer in the pristine tree sets it, so a flagged file is
//!   refused ([`MapFileError::CompressedChunkVariant`]), and releases other than 326 are refused
//!   ([`MapFileError::UnsupportedRelease`]: no legacy loaders, decision 117).
//! - `FileMetadata` (20 bytes): 7 bytes `relogic` (the `0x6369676F6C6572` signature, no length prefix), one byte
//!   file type (`FileType.Map` = 1), `u32` revision (incremented before every write, so the saved revision is the
//!   loaded one plus one), `u64` favourite flag (bit 0).
//! - .NET `BinaryWriter.Write(string)`: a 7-bit encoded length, then UTF-8 bytes: the world name.
//! - `i32` world id, `i32` maxTilesY, `i32` maxTilesX (the reader refuses a file whose id or size differs from the
//!   loaded world: "Map meta-data is invalid.").
//! - six `i16`: tile types (`TileID.Count`, 754), wall types (`WallID.Count`, 367), liquid types (4), sky entries
//!   (256), dirt entries (256), rock entries (256).
//! - bit array of the tile types: `ceil(754 / 8)` bytes, bit `i` is bit `i % 8` of byte `i / 8` (LSB first), set when
//!   the type has more than one option. Then the same for the walls (`ceil(367 / 8)` bytes).
//! - one `u8` option count for each tile type whose bit is set, then one for each wall whose bit is set.
//! - the tile records: ONE raw deflate stream (.NET `DeflateStream`, no zlib header) for the whole world, row by row
//!   (`y` outer, `x` inner). The 16 KB buffer of the writer is only a staging buffer (flushed at 4096 bytes); the
//!   stream has no chunk framing. The compressed bytes come from flate2 and differ from .NET's; the decompressed
//!   records equal vanilla's (checked by the tests against hand-computed records).
//!
//! Tile records (`b3` the flag byte): bit 0 = a `b4` byte follows (the colour and the liquid bit), bits 1-3 = the type
//! class (0 skip run of dark tiles, 1 tile, 2 wall, 3-5 liquid 0-2, 6 sky or underworld, 7 dirt or rock), bit 4 = the
//! type is two bytes, bit 5 = a light byte follows, bits 6-7 = the run length is one byte (0x40) or two (0x80).
//!
//! Caller duties (not in this module): the save is skipped when `Main.mapEnabled` is off or the cloud-save check fails;
//! the load needs the world's `worldSurface` and `rockLayer` (the file does not store them; vanilla reads `Main`);
//! on a load error vanilla copies the file to `<name>.map.bad` and clears the copy; the copy is cleared at world
//! generation (`WorldMap.Clear`); the player folder and the file name come from the player and world data.
//!
//! Known vanilla behaviours reproduced on purpose (decision 124 does not cover them):
//! - A tile with light 18 or less is saved as a run of "dark" tiles with no type; it loads as an empty tile.
//! - A sky entry is saved without its light byte, and the reader gives it light 255.
//! - A run with a light byte that reaches the end of a row: the writer writes no light bytes for it (its `num6` stays
//!   0), but the reader reads one per run tile. Vanilla's own files can desynchronise there; the port writes the same
//!   bytes, and the loader reads as vanilla does.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;

use crate::map_colour::{calc_sky_gradient, MapTables, MapTile};
use crate::map_world::WorldMap;

/// The release the writer stores (`InternalSaveMap`'s literal 326, `Main.curRelease`).
pub const MAP_RELEASE: i32 = 326;
/// Bit 15 of the first int: vanilla's zlib-chunk variant (not ported).
pub const COMPRESSED_FLAG: i32 = 0x8000;
/// `FileType.Map`.
pub const FILE_TYPE_MAP: u8 = 1;
/// The signature bytes `0x6369676F6C6572` read little-endian: `relogic`.
pub const SIGNATURE: &[u8; 7] = b"relogic";
/// The length of `FileMetadata` in the file (`FileMetadata.SIZE`).
pub const METADATA_LEN: usize = 20;
/// `tilePosition` (MapHelper.cs 1716): the first tile entry.
const TILE_POSITION: u16 = 1;
/// The writer's literal liquid count (`(short)4`).
const LIQUID_TYPES: i16 = 4;
/// The writer's literal sky, dirt and rock counts (`(short)256`).
const GRADIENT_ENTRIES: i16 = 256;
/// The suffix length of a player file path, `.plr` (`Substring(0, Length - 4)`).
const PLR_SUFFIX_LEN: usize = 4;

/// `FileMetadata`: the revision and the favourite flag. The file type is always `Map`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapFileMetadata {
    pub revision: u32,
    pub is_favorite: bool,
}

impl MapFileMetadata {
    fn write(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(SIGNATURE);
        out.push(FILE_TYPE_MAP);
        out.extend_from_slice(&self.revision.to_le_bytes());
        out.extend_from_slice(&u64::from(self.is_favorite).to_le_bytes());
    }

    /// `FileMetadata.IncrementAndWrite`: the revision goes up (unchecked, as C#) before the block is written.
    pub fn increment_and_write(&mut self, out: &mut Vec<u8>) {
        self.revision = self.revision.wrapping_add(1);
        self.write(out);
    }

    fn read(r: &mut Reader) -> Result<Self, MapFileError> {
        if r.bytes(7)? != SIGNATURE {
            return Err(MapFileError::NotRelogicFile);
        }
        let found = r.u8()?;
        if found != FILE_TYPE_MAP {
            return Err(MapFileError::WrongFileType { found });
        }
        let revision = r.u32()?;
        let favourite = r.u64()?;
        Ok(Self { revision, is_favorite: favourite & 1 == 1 })
    }
}

/// What the loader needs from the loaded world (`Main.worldID`, `maxTilesX`, `maxTilesY`, `worldSurface`, `rockLayer`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapLoadContext {
    pub world_id: i32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub world_surface: f64,
    pub rock_layer: f64,
}

/// The header of a `.map` file, as read. `tile_stream_left` is set by [`load_map`] (the bytes of the deflate stream
/// after the last record: 0 for a file the writer wrote, so the parse used all of it).
#[derive(Clone, Debug, PartialEq)]
pub struct MapFileHeader {
    pub release: i32,
    pub metadata: MapFileMetadata,
    pub world_name: String,
    pub world_id: i32,
    pub max_tiles_y: i32,
    pub max_tiles_x: i32,
    pub tile_types: i16,
    pub wall_types: i16,
    pub liquid_types: i16,
    pub sky_entries: i16,
    pub dirt_entries: i16,
    pub rock_entries: i16,
    /// The offset of the deflate stream (the first byte after the option counts).
    pub data_offset: usize,
    pub tile_stream_left: Option<usize>,
}

/// Every way a `.map` file is refused or cannot be read. Messages name the version where it matters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapFileError {
    /// The first int is a release other than 326 (older releases use vanilla's legacy loaders, which are not ported;
    /// a newer one, which vanilla skips silently, is an error here).
    UnsupportedRelease { release: i32 },
    /// The first int has bit 15 set: vanilla's zlib-chunk variant, not ported.
    CompressedChunkVariant { release: i32 },
    /// The metadata does not start with `relogic`.
    NotRelogicFile,
    /// The metadata's file type is not `Map`.
    WrongFileType { found: u8 },
    /// Vanilla's "Map meta-data is invalid.": the id or a size of the file differs from the loaded world.
    MetaDataMismatch { file_world_id: i32, file_max_tiles_x: i32, file_max_tiles_y: i32 },
    /// The file ends inside a header field or a tile record.
    Truncated { at: usize },
    /// A value the reader cannot use (a negative count, an entry index outside the table, a record outside the world).
    Malformed(String),
    /// The file could not be read or written.
    Io(String),
}

impl std::fmt::Display for MapFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedRelease { release } => write!(
                f,
                "map file release {release} is not read: only release {MAP_RELEASE} (no legacy loaders)"
            ),
            Self::CompressedChunkVariant { release } => write!(
                f,
                "map file release {release} has the compressed-chunk flag (bit 15); vanilla's zlib-chunk loader is not ported"
            ),
            Self::NotRelogicFile => write!(f, "expected Re-Logic file format"),
            Self::WrongFileType { found } => write!(f, "expected file type Map (1) but found {found}"),
            Self::MetaDataMismatch { file_world_id, file_max_tiles_x, file_max_tiles_y } => write!(
                f,
                "Map meta-data is invalid (file: world id {file_world_id}, {file_max_tiles_x} by {file_max_tiles_y})"
            ),
            Self::Truncated { at } => write!(f, "map file ends early at byte {at}"),
            Self::Malformed(what) => write!(f, "malformed map file: {what}"),
            Self::Io(what) => write!(f, "map file i/o: {what}"),
        }
    }
}

impl std::error::Error for MapFileError {}

/// A cursor over the file bytes (little-endian, as `BinaryReader`).
struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn bytes(&mut self, n: usize) -> Result<&'a [u8], MapFileError> {
        let end = self.pos.checked_add(n).filter(|&e| e <= self.data.len()).ok_or(MapFileError::Truncated { at: self.pos })?;
        let out = &self.data[self.pos..end];
        self.pos = end;
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, MapFileError> {
        Ok(self.bytes(1)?[0])
    }

    fn i16(&mut self) -> Result<i16, MapFileError> {
        let b = self.bytes(2)?;
        Ok(i16::from_le_bytes([b[0], b[1]]))
    }

    fn u16(&mut self) -> Result<u16, MapFileError> {
        let b = self.bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn i32(&mut self) -> Result<i32, MapFileError> {
        let b = self.bytes(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u32(&mut self) -> Result<u32, MapFileError> {
        let b = self.bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64, MapFileError> {
        let b = self.bytes(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(u64::from_le_bytes(a))
    }

    /// `BinaryReader.ReadString`: a 7-bit encoded length, then the UTF-8 bytes.
    fn string(&mut self) -> Result<String, MapFileError> {
        let mut len: u32 = 0;
        let mut shift = 0;
        loop {
            let b = self.u8()?;
            len |= u32::from(b & 0x7F) << shift;
            if b & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift > 28 {
                return Err(MapFileError::Malformed("string length prefix".into()));
            }
        }
        let raw = self.bytes(len as usize)?;
        Ok(String::from_utf8_lossy(raw).into_owned())
    }
}

/// `BinaryWriter.Write(string)`: the 7-bit encoded UTF-8 length, then the bytes.
fn write_string(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let mut v = bytes.len() as u32;
    loop {
        if v < 0x80 {
            out.push(v as u8);
            break;
        }
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.extend_from_slice(bytes);
}

/// The bit array of `InternalSaveMap` (bit `i` in byte `i / 8`, LSB first; a partial last byte is written).
fn pack_bits(out: &mut Vec<u8>, bits: &[bool]) {
    for chunk in bits.chunks(8) {
        let mut b = 0u8;
        for (k, &on) in chunk.iter().enumerate() {
            if on {
                b |= 1 << k;
            }
        }
        out.push(b);
    }
}

/// The positions of the map entries (`MapHelper` statics), as the writer and the reader use them.
struct Positions {
    wall: u16,
    liquid: u16,
    sky: u16,
    dirt: u16,
    rock: u16,
    hell: u16,
}

impl Positions {
    fn of(t: &MapTables) -> Self {
        // `wallPosition` is `wallRangeStart` (both are set right after the tile loop, MapHelper.cs 1735 and 1740).
        Self {
            wall: t.wall_range_start,
            liquid: t.liquid_position,
            sky: t.sky_position,
            dirt: t.dirt_position,
            rock: t.rock_position,
            hell: t.hell_position,
        }
    }
}

/// The tile records of `InternalSaveMap` (3054-3359), row by row. Literal: `num3` is the C# loop variable (the `for`
/// adds one after the run is added).
fn encode_tile_records(map: &WorldMap, p: &Positions) -> Vec<u8> {
    let w = map.width() as i32;
    let h = map.height() as i32;
    let mut out = Vec::new();
    for j in 0..h {
        let mut i: i32 = 0;
        while i < w {
            let mt = *map.tile(i, j);
            let mut b4: u8 = 0;
            let mut flag = true;
            let mut flag2 = true;
            let mut num4: i32 = 0;
            let mut num5: i32 = 0;
            let mut num6: i32 = 0;
            let mut num7: u8 = 0;
            let mut num8: u16 = 0;
            let b6: u8;
            if mt.light <= 18 {
                flag = false;
                flag2 = false;
                let mut num9 = i + 1;
                let mut num10 = w - i - 1;
                while num10 > 0 && map.tile(num9, j).light <= 18 {
                    num4 += 1;
                    num10 -= 1;
                    num9 += 1;
                }
                b6 = 0;
            } else {
                b6 = mt.color();
                num8 = mt.tile_type;
                if num8 < p.wall {
                    num7 = 1;
                    num8 = num8.wrapping_sub(TILE_POSITION);
                } else if num8 < p.liquid {
                    num7 = 2;
                    num8 = num8.wrapping_sub(p.wall);
                } else if num8 < p.sky {
                    let mut num11 = i32::from(num8) - i32::from(p.liquid);
                    if num11 == 3 {
                        b4 |= 0x40;
                        num11 = 0;
                    }
                    num7 = (3 + num11) as u8;
                    flag = false;
                } else if num8 < p.dirt {
                    num7 = 6;
                    flag2 = false;
                    flag = false;
                } else if num8 < p.hell {
                    num7 = 7;
                    num8 = if num8 >= p.rock { num8 - p.rock } else { num8 - p.dirt };
                } else {
                    num7 = 6;
                    flag = false;
                }
                if mt.light == 255 {
                    flag2 = false;
                }
                if flag2 {
                    num5 = i + 1;
                    let mut num9 = i + 1;
                    let mut num10 = w - i - 1;
                    while num10 > 0 {
                        if mt.equals_without_light(map.tile(num9, j)) {
                            num10 -= 1;
                            num4 += 1;
                            num9 += 1;
                            continue;
                        }
                        num6 = num9;
                        break;
                    }
                } else {
                    let mut num9 = i + 1;
                    let mut num10 = w - i - 1;
                    while num10 > 0 && mt.equals(map.tile(num9, j)) {
                        num10 -= 1;
                        num4 += 1;
                        num9 += 1;
                    }
                }
            }
            if b6 > 0 {
                b4 |= b6 << 1;
            }
            // `b5` is always 0 in the writer, so the `b4 |= 1` of the C# code never runs.
            let mut b3: u8 = 0;
            if b4 != 0 {
                b3 |= 1;
            }
            b3 |= num7 << 1;
            if flag && num8 > 255 {
                b3 |= 0x10;
            }
            if flag2 {
                b3 |= 0x20;
            }
            if num4 > 0 {
                b3 |= if num4 <= 255 { 0x40 } else { 0x80 };
            }
            out.push(b3);
            if b4 != 0 {
                out.push(b4);
            }
            if flag {
                out.push(num8 as u8);
                if num8 > 255 {
                    out.push((num8 >> 8) as u8);
                }
            }
            if flag2 {
                out.push(mt.light);
            }
            if num4 > 0 {
                out.push(num4 as u8);
                if num4 > 255 {
                    out.push((num4 >> 8) as u8);
                }
            }
            for k in num5..num6 {
                out.push(map.tile(k, j).light);
            }
            i += num4 + 1;
        }
    }
    out
}

/// `InternalSaveMap`: the whole `.map` file for `map`, as bytes. `meta` is incremented (`IncrementAndWrite`), as the
/// vanilla writer does to `Main.MapFileMetadata`. The tables must be the vanilla tables (their lengths are checked).
pub fn encode_map(
    map: &WorldMap,
    tables: &MapTables,
    meta: &mut MapFileMetadata,
    world_name: &str,
    world_id: i32,
) -> Result<Vec<u8>, MapFileError> {
    if tables.tile_option_counts.len() != tables.tile_count as usize || tables.wall_option_counts.len() != tables.wall_count as usize {
        return Err(MapFileError::Malformed("the option tables do not match TileID.Count and WallID.Count".into()));
    }
    let max_x = i32::try_from(map.width()).map_err(|_| MapFileError::Malformed("width".into()))?;
    let max_y = i32::try_from(map.height()).map_err(|_| MapFileError::Malformed("height".into()))?;
    let mut out = Vec::new();
    out.extend_from_slice(&MAP_RELEASE.to_le_bytes());
    meta.increment_and_write(&mut out);
    write_string(&mut out, world_name);
    out.extend_from_slice(&world_id.to_le_bytes());
    out.extend_from_slice(&max_y.to_le_bytes());
    out.extend_from_slice(&max_x.to_le_bytes());
    out.extend_from_slice(&(tables.tile_count as i16).to_le_bytes());
    out.extend_from_slice(&(tables.wall_count as i16).to_le_bytes());
    out.extend_from_slice(&LIQUID_TYPES.to_le_bytes());
    for _ in 0..3 {
        out.extend_from_slice(&GRADIENT_ENTRIES.to_le_bytes());
    }
    let tile_bits: Vec<bool> = tables.tile_option_counts.iter().map(|&c| c != 1).collect();
    let wall_bits: Vec<bool> = tables.wall_option_counts.iter().map(|&c| c != 1).collect();
    pack_bits(&mut out, &tile_bits);
    pack_bits(&mut out, &wall_bits);
    for &c in tables.tile_option_counts.iter().filter(|&&c| c != 1) {
        out.push(c as u8);
    }
    for &c in tables.wall_option_counts.iter().filter(|&&c| c != 1) {
        out.push(c as u8);
    }
    let records = encode_tile_records(map, &Positions::of(tables));
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&records).map_err(|e| MapFileError::Io(e.to_string()))?;
    let deflated = enc.finish().map_err(|e| MapFileError::Io(e.to_string()))?;
    out.extend_from_slice(&deflated);
    Ok(out)
}

/// The prefix of the file (everything before the deflate stream), with the per-type option counts as stored.
struct Prefix {
    header: MapFileHeader,
    tile_counts: Vec<u8>,
    wall_counts: Vec<u8>,
}

fn non_negative(v: i16, what: &str) -> Result<usize, MapFileError> {
    usize::try_from(v).map_err(|_| MapFileError::Malformed(format!("negative {what} count {v}")))
}

fn read_prefix(r: &mut Reader, ctx: Option<&MapLoadContext>) -> Result<Prefix, MapFileError> {
    let raw = r.i32()?;
    if raw & COMPRESSED_FLAG != 0 {
        return Err(MapFileError::CompressedChunkVariant { release: raw & !COMPRESSED_FLAG });
    }
    if raw != MAP_RELEASE {
        return Err(MapFileError::UnsupportedRelease { release: raw });
    }
    let metadata = MapFileMetadata::read(r)?;
    let world_name = r.string()?;
    let world_id = r.i32()?;
    let max_tiles_y = r.i32()?;
    let max_tiles_x = r.i32()?;
    if let Some(c) = ctx {
        if world_id != c.world_id || max_tiles_x != c.max_tiles_x || max_tiles_y != c.max_tiles_y {
            return Err(MapFileError::MetaDataMismatch {
                file_world_id: world_id,
                file_max_tiles_x: max_tiles_x,
                file_max_tiles_y: max_tiles_y,
            });
        }
    }
    let tile_types = r.i16()?;
    let wall_types = r.i16()?;
    let liquid_types = r.i16()?;
    let sky_entries = r.i16()?;
    let dirt_entries = r.i16()?;
    let rock_entries = r.i16()?;
    let n_tiles = non_negative(tile_types, "tile")?;
    let n_walls = non_negative(wall_types, "wall")?;
    let tile_bits = unpack_bits(r, n_tiles)?;
    let wall_bits = unpack_bits(r, n_walls)?;
    let tile_counts = read_counts(r, &tile_bits)?;
    let wall_counts = read_counts(r, &wall_bits)?;
    let header = MapFileHeader {
        release: raw,
        metadata,
        world_name,
        world_id,
        max_tiles_y,
        max_tiles_x,
        tile_types,
        wall_types,
        liquid_types,
        sky_entries,
        dirt_entries,
        rock_entries,
        data_offset: r.pos,
        tile_stream_left: None,
    };
    Ok(Prefix { header, tile_counts, wall_counts })
}

fn unpack_bits(r: &mut Reader, n: usize) -> Result<Vec<bool>, MapFileError> {
    let mut bits = Vec::with_capacity(n);
    for chunk in 0..n.div_ceil(8) {
        let b = r.u8()?;
        for k in 0..8 {
            let i = chunk * 8 + k;
            if i < n {
                bits.push(b & (1 << k) != 0);
            }
        }
    }
    Ok(bits)
}

fn read_counts(r: &mut Reader, bits: &[bool]) -> Result<Vec<u8>, MapFileError> {
    bits.iter().map(|&on| if on { r.u8() } else { Ok(1) }).collect()
}

/// `MapTables`-free parse of the header: the release, the metadata, the name, the ids and sizes, the counts and the
/// deflate offset. No world check (use [`load_map`] for that).
pub fn read_header(bytes: &[u8]) -> Result<MapFileHeader, MapFileError> {
    let mut r = Reader::new(bytes);
    Ok(read_prefix(&mut r, None)?.header)
}

/// The option index of every stored tile or wall entry, built as `LoadMapVersion2` builds `array5` (3830-3930): the
/// stored counts say which options exist, and the blocks follow in the order tiles, walls, liquid, sky, dirt, rock,
/// hell. Returns the table and the block starts `num14` (tiles), `num17` (walls), `num20` (liquid), `num21` (sky),
/// `num22` (dirt), `num23` (rock), `num24` (hell).
struct OptionTable {
    arr: Vec<u16>,
    num14: u16,
    num17: u16,
    num20: u16,
    num21: u16,
    num22: u16,
    num23: u16,
    num24: u16,
}

fn set_entry(arr: &mut [u16], idx: u16, v: u16) -> Result<(), MapFileError> {
    match arr.get_mut(idx as usize) {
        Some(slot) => {
            *slot = v;
            Ok(())
        }
        None => Err(MapFileError::Malformed(format!("option index {idx} outside the table"))),
    }
}

fn build_option_table(tables: &MapTables, prefix: &Prefix) -> Result<OptionTable, MapFileError> {
    let h = &prefix.header;
    let n_tiles = non_negative(h.tile_types, "tile")?;
    let n_walls = non_negative(h.wall_types, "wall")?;
    let n_liquid = non_negative(h.liquid_types, "liquid")?;
    let n_sky = non_negative(h.sky_entries, "sky")?;
    let n_dirt = non_negative(h.dirt_entries, "dirt")?;
    let n_rock = non_negative(h.rock_entries, "rock")?;
    let stored_tiles: usize = prefix.tile_counts.iter().map(|&c| c as usize).sum();
    let stored_walls: usize = prefix.wall_counts.iter().map(|&c| c as usize).sum();
    let size = stored_tiles + stored_walls + n_liquid + n_sky + n_dirt + n_rock + 2;
    let mut arr = vec![0u16; size];
    let mut num12: u16 = 1;
    let mut num13: u16 = 1;
    let num14 = num13;
    for i in 0..tables.tile_count as usize {
        if i < n_tiles {
            let num15 = prefix.tile_counts[i] as usize;
            let num16 = tables.tile_option_counts[i].max(0) as usize;
            for j in 0..num16 {
                if j < num15 {
                    set_entry(&mut arr, num13, num12)?;
                    num13 = num13.wrapping_add(1);
                }
                num12 = num12.wrapping_add(1);
            }
        } else {
            num12 = num12.wrapping_add(tables.tile_option_counts[i].max(0) as u16);
        }
    }
    let num17 = num13;
    for i in 0..tables.wall_count as usize {
        if i < n_walls {
            let num18 = prefix.wall_counts[i] as usize;
            let num19 = tables.wall_option_counts[i].max(0) as usize;
            for k in 0..num19 {
                if k < num18 {
                    set_entry(&mut arr, num13, num12)?;
                    num13 = num13.wrapping_add(1);
                }
                num12 = num12.wrapping_add(1);
            }
        } else {
            num12 = num12.wrapping_add(tables.wall_option_counts[i].max(0) as u16);
        }
    }
    let num20 = num13;
    for i in 0..4 {
        if i < n_liquid {
            set_entry(&mut arr, num13, num12)?;
            num13 = num13.wrapping_add(1);
        }
        num12 = num12.wrapping_add(1);
    }
    let num21 = num13;
    for i in 0..256 {
        if i < n_sky {
            set_entry(&mut arr, num13, num12)?;
            num13 = num13.wrapping_add(1);
        }
        num12 = num12.wrapping_add(1);
    }
    let num22 = num13;
    for i in 0..256 {
        if i < n_dirt {
            set_entry(&mut arr, num13, num12)?;
            num13 = num13.wrapping_add(1);
        }
        num12 = num12.wrapping_add(1);
    }
    let num23 = num13;
    for i in 0..256 {
        if i < n_rock {
            set_entry(&mut arr, num13, num12)?;
            num13 = num13.wrapping_add(1);
        }
        num12 = num12.wrapping_add(1);
    }
    let num24 = num13;
    set_entry(&mut arr, num13, num12)?;
    Ok(OptionTable { arr, num14, num17, num20, num21, num22, num23, num24 })
}

/// `Main.Map.SetTile`, with the C# indexer's exception as an error.
fn set_checked(map: &mut WorldMap, x: i32, y: i32, t: MapTile) -> Result<(), MapFileError> {
    if !map.in_bounds(x, y) {
        return Err(MapFileError::Malformed(format!("tile record at ({x}, {y}) is outside the world")));
    }
    map.set_tile(x, y, t);
    Ok(())
}

/// `WorldMap.Load` for the current file, from bytes: `LoadMapVersion2` for release 326 (3786-4067). Tiles the file does
/// not name (the dark runs) are left as they are, as vanilla leaves them; the caller clears the copy first when it
/// starts from nothing (vanilla's `Clear` at world generation). Vanilla's `ClearEdges` is not applied here; see
/// [`load_map_file`]. On error the copy may be partly written (vanilla's catch copies the file aside and clears).
pub fn load_map(map: &mut WorldMap, tables: &MapTables, bytes: &[u8], ctx: &MapLoadContext) -> Result<MapFileHeader, MapFileError> {
    if tables.tile_option_counts.len() != tables.tile_count as usize || tables.wall_option_counts.len() != tables.wall_count as usize {
        return Err(MapFileError::Malformed("the option tables do not match TileID.Count and WallID.Count".into()));
    }
    if map.width() as i64 != i64::from(ctx.max_tiles_x) || map.height() as i64 != i64::from(ctx.max_tiles_y) {
        return Err(MapFileError::Malformed("the copy is not the size of the loaded world".into()));
    }
    let mut r = Reader::new(bytes);
    let prefix = read_prefix(&mut r, Some(ctx))?;
    let opt = build_option_table(tables, &prefix)?;
    let h = &prefix.header;
    let num7 = i32::from(h.sky_entries);
    let raw = {
        let mut raw = Vec::new();
        DeflateDecoder::new(&bytes[r.pos..])
            .read_to_end(&mut raw)
            .map_err(|e| MapFileError::Malformed(format!("tile stream: {e}")))?;
        raw
    };
    let mut rr = Reader::new(&raw);
    let surface = ctx.world_surface;
    let rock_layer = ctx.rock_layer;
    for l in 0..ctx.max_tiles_y {
        let mut m: i32 = 0;
        while m < ctx.max_tiles_x {
            let b3 = rr.u8()?;
            let b4 = if b3 & 1 == 1 { rr.u8()? } else { 0 };
            if b4 & 1 == 1 {
                rr.u8()?;
            }
            let b5 = (b3 & 0x0E) >> 1;
            let flag = matches!(b5, 1 | 2 | 7);
            let mut num26: u16 = if flag {
                if b3 & 0x10 != 0x10 {
                    u16::from(rr.u8()?)
                } else {
                    rr.u16()?
                }
            } else {
                0
            };
            let b6: u8 = if b3 & 0x20 != 0x20 { 255 } else { rr.u8()? };
            let mut num27: i32 = match (b3 & 0xC0) >> 6 {
                1 => i32::from(rr.u8()?),
                2 => i32::from(rr.i16()?),
                _ => 0,
            };
            match b5 {
                0 => {
                    m += num27;
                    m += 1;
                    continue;
                }
                1 => num26 = num26.wrapping_add(opt.num14),
                2 => num26 = num26.wrapping_add(opt.num17),
                3..=5 => {
                    let mut num28 = i32::from(b5) - 3;
                    if b4 & 0x40 == 0x40 {
                        num28 = 3;
                    }
                    num26 = num26.wrapping_add((i32::from(opt.num20) + num28) as u16);
                }
                6 => {
                    num26 = if !((l as f64) < surface) {
                        opt.num24
                    } else {
                        num26.wrapping_add(calc_sky_gradient(opt.num21, num7, l, surface) as u16)
                    };
                }
                _ => {
                    num26 = if !((l as f64) < rock_layer) {
                        num26.wrapping_add(opt.num23)
                    } else {
                        num26.wrapping_add(opt.num22)
                    };
                }
            }
            let entry = *opt
                .arr
                .get(num26 as usize)
                .ok_or_else(|| MapFileError::Malformed(format!("tile entry index {num26} outside the table")))?;
            let mut tile = MapTile::create(entry, b6, (b4 >> 1) & 0x1F);
            set_checked(map, m, l, tile)?;
            if b6 == 255 {
                while num27 > 0 {
                    m += 1;
                    set_checked(map, m, l, tile)?;
                    num27 -= 1;
                }
            } else {
                while num27 > 0 {
                    m += 1;
                    tile = tile.with_light(rr.u8()?);
                    set_checked(map, m, l, tile)?;
                    num27 -= 1;
                }
            }
            m += 1;
        }
    }
    let mut out = prefix.header;
    out.tile_stream_left = Some(raw.len() - rr.pos);
    Ok(out)
}

/// The file I/O of the `.map` file, with an explicit path (no lookup of the user's folders).
pub struct MapFileIo;

impl MapFileIo {
    /// Reads the whole file.
    pub fn read(path: &Path) -> io::Result<Vec<u8>> {
        fs::read(path)
    }

    /// Writes the file, creating its folder first (`Utils.TryCreatingDirectory`).
    pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            if !dir.as_os_str().is_empty() {
                trs_saveguard::create_dir_all(dir)?;
            }
        }
        trs_saveguard::write(path, bytes)
    }
}

/// `WorldMap.Load` for a path that is already resolved: nothing is loaded when the file does not exist (`Ok(None)`);
/// otherwise the file is read and loaded, and the black edges are cleared (`ClearEdges`) as vanilla does after a read.
pub fn load_map_file(
    map: &mut WorldMap,
    tables: &MapTables,
    path: &Path,
    ctx: &MapLoadContext,
) -> Result<Option<MapFileHeader>, MapFileError> {
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = MapFileIo::read(path).map_err(|e| MapFileError::Io(e.to_string()))?;
    let header = load_map(map, tables, &bytes, ctx)?;
    map.clear_edges();
    Ok(Some(header))
}

/// `WorldMap.Save` (`InternalSaveMap`) to an explicit path.
pub fn save_map_file(
    map: &WorldMap,
    tables: &MapTables,
    meta: &mut MapFileMetadata,
    world_name: &str,
    world_id: i32,
    path: &Path,
) -> Result<(), MapFileError> {
    let bytes = encode_map(map, tables, meta, world_name, world_id)?;
    MapFileIo::write(path, &bytes).map_err(|e| MapFileError::Io(e.to_string()))
}

/// The player folder of `TryGetMapPath`: the player file path without its last four characters (`.plr`). `None` when
/// the path is not UTF-8 or is shorter than the suffix (vanilla would throw).
pub fn player_folder(player_path: &Path) -> Option<PathBuf> {
    let s = player_path.to_str()?;
    if s.len() < PLR_SUFFIX_LEN || !s.is_char_boundary(s.len() - PLR_SUFFIX_LEN) {
        return None;
    }
    Some(PathBuf::from(&s[..s.len() - PLR_SUFFIX_LEN]))
}

/// `player folder / <MapFileName>.map`.
pub fn map_file_path(player_path: &Path, map_file_name: &str) -> Option<PathBuf> {
    Some(player_folder(player_path)?.join(format!("{map_file_name}.map")))
}

/// `player folder / <WorldId>.map`: the fallback when `UseGuidAsMapName` is set and the named file is missing.
pub fn guid_map_file_path(player_path: &Path, world_id: &str) -> Option<PathBuf> {
    Some(player_folder(player_path)?.join(format!("{world_id}.map")))
}

/// `WorldMap.TryGetMapPath`: the named file, or with `use_guid_as_map_name` the GUID file when the named one does not
/// exist. Returns the chosen path and whether that path exists (vanilla's return value). `exists` is the caller's check,
/// so nothing here touches the disk.
pub fn try_get_map_path(
    player_path: &Path,
    map_file_name: &str,
    use_guid_as_map_name: bool,
    world_id: &str,
    exists: impl Fn(&Path) -> bool,
) -> Option<(PathBuf, bool)> {
    let mut path = map_file_path(player_path, map_file_name)?;
    if use_guid_as_map_name && !exists(&path) {
        path = guid_map_file_path(player_path, world_id)?;
    }
    let found = exists(&path);
    Some((path, found))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map_colour::MapTables;

    fn tables() -> MapTables {
        MapTables::vanilla()
    }

    fn ctx(w: i32, h: i32) -> MapLoadContext {
        MapLoadContext { world_id: 0x1234_5678, max_tiles_x: w, max_tiles_y: h, world_surface: 15.0, rock_layer: 20.0 }
    }

    /// A map of `w` by `h` tiles, every tile `t`.
    fn filled(w: usize, h: usize, t: MapTile) -> WorldMap {
        let mut m = WorldMap::new(w, h);
        for x in 0..w as i32 {
            for y in 0..h as i32 {
                m.set_tile(x, y, t);
            }
        }
        m
    }

    /// The bytes of the deflate stream of `records`, as the reader sees them.
    fn deflate(records: &[u8]) -> Vec<u8> {
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        enc.write_all(records).unwrap();
        enc.finish().unwrap()
    }

    fn inflate(bytes: &[u8]) -> Vec<u8> {
        let mut raw = Vec::new();
        DeflateDecoder::new(bytes).read_to_end(&mut raw).unwrap();
        raw
    }

    fn records_of(map: &WorldMap) -> Vec<u8> {
        encode_tile_records(map, &Positions::of(&tables()))
    }

    // Header bytes, computed by hand from InternalSaveMap for a 3 by 2 world named "Test", id 0x12345678, revision 0
    // (the writer makes it 1).
    fn hand_header() -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&[0x46, 0x01, 0x00, 0x00]); // 326
        v.extend_from_slice(b"relogic");
        v.push(0x01); // Map
        v.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]); // revision 0 + 1
        v.extend_from_slice(&[0; 8]); // favourite
        v.extend_from_slice(&[0x04, b'T', b'e', b's', b't']); // name, 7-bit length 4
        v.extend_from_slice(&[0x78, 0x56, 0x34, 0x12]); // world id
        v.extend_from_slice(&[0x02, 0x00, 0x00, 0x00]); // maxTilesY 2
        v.extend_from_slice(&[0x03, 0x00, 0x00, 0x00]); // maxTilesX 3
        v.extend_from_slice(&[0xF2, 0x02]); // 754 tile types
        v.extend_from_slice(&[0x6F, 0x01]); // 367 wall types
        v.extend_from_slice(&[0x04, 0x00]); // 4 liquid types
        v.extend_from_slice(&[0x00, 0x01, 0x00, 0x01, 0x00, 0x01]); // 256 sky, dirt, rock
        v
    }

    #[test]
    fn header_bytes_match_the_hand_built_layout() {
        let t = tables();
        let map = WorldMap::new(3, 2);
        let mut meta = MapFileMetadata::default();
        let bytes = encode_map(&map, &t, &mut meta, "Test", 0x1234_5678).unwrap();
        let want = hand_header();
        assert_eq!(&bytes[..want.len()], &want[..]);
        assert_eq!(meta.revision, 1, "IncrementAndWrite raises the revision before the block is written");
        // 95 tile bytes, 46 wall bytes, then one count byte per set bit (the bits follow the option counts).
        let h = read_header(&bytes).unwrap();
        assert_eq!(h.data_offset, want.len() + 95 + 46 + t.tile_option_counts.iter().filter(|&&c| c != 1).count()
            + t.wall_option_counts.iter().filter(|&&c| c != 1).count());
    }

    #[test]
    fn header_reads_back_the_release_metadata_name_and_sizes() {
        let map = WorldMap::new(3, 2);
        let mut meta = MapFileMetadata { revision: 411, is_favorite: true };
        let bytes = encode_map(&map, &tables(), &mut meta, "Test", 77).unwrap();
        let h = read_header(&bytes).unwrap();
        assert_eq!(h.release, 326);
        assert_eq!(h.metadata, MapFileMetadata { revision: 412, is_favorite: true });
        assert_eq!((h.world_name.as_str(), h.world_id, h.max_tiles_x, h.max_tiles_y), ("Test", 77, 3, 2));
        assert_eq!((h.tile_types, h.wall_types, h.liquid_types, h.sky_entries, h.dirt_entries, h.rock_entries), (754, 367, 4, 256, 256, 256));
    }

    #[test]
    fn long_names_use_the_seven_bit_length_prefix_in_two_bytes() {
        let name = "a".repeat(200);
        let mut meta = MapFileMetadata::default();
        let bytes = encode_map(&WorldMap::new(1, 1), &tables(), &mut meta, &name, 1).unwrap();
        // release 4 + metadata 20, then the length 200 as 0xC8 0x01 (200 & 0x7F | 0x80, then 200 >> 7).
        assert_eq!(&bytes[24..26], &[0xC8, 0x01]);
        assert_eq!(read_header(&bytes).unwrap().world_name, name);
    }

    #[test]
    fn tile_records_of_three_equal_light_255_tiles_by_hand() {
        // Entry 1 is the first tile type (Dirt, one option): num7 = 1, num8 = 0, light 255 (no light byte), a run of 2.
        let t = tables();
        assert_eq!(t.tile_lookup[0], 1, "precondition: type 0 is entry 1");
        let map = filled(3, 2, MapTile::create(1, 255, 0));
        // b3 = 0x02 (class 1) | 0x40 (run, one byte); no b4 (colour 0); type byte 0; run byte 2.
        assert_eq!(records_of(&map), vec![0x42, 0x00, 0x02, 0x42, 0x00, 0x02]);
    }

    #[test]
    fn tile_records_with_light_200_carry_the_light_byte_and_no_run_light_at_the_row_end() {
        // Light 200: flag2 (0x20) and the light byte; the run covers the rest of the row, so the writer's num6 stays 0 and
        // no run light bytes are written (the vanilla behaviour, see the module comment).
        let map = filled(3, 1, MapTile::create(1, 200, 0));
        assert_eq!(records_of(&map), vec![0x62, 0x00, 0xC8, 0x02]);
    }

    #[test]
    fn a_light_run_before_a_different_tile_writes_its_light_bytes() {
        // [A(200), A(200), B(255)] with B of another type (entry 2, type 1): the run of A stops at B, so num6 = 2 and
        // one run light byte (the light of the second A).
        let a = MapTile::create(1, 200, 0);
        let b = MapTile::create(2, 255, 0);
        let mut map = WorldMap::new(3, 1);
        map.set_tile(0, 0, a);
        map.set_tile(1, 0, a);
        map.set_tile(2, 0, b);
        // A: b3 0x62 (light byte, run one byte 0x40), type 0, light 0xC8, run 1, run light 0xC8.
        // B: b3 0x02, type 1 (no light byte: light 255, no run at the row end).
        assert_eq!(records_of(&map), vec![0x62, 0x00, 0xC8, 0x01, 0xC8, 0x02, 0x01]);
    }

    #[test]
    fn dark_tiles_are_a_typeless_run() {
        // Light 10 (18 or less): class 0, flag byte 0x40, run byte 2 (three dark tiles in a row).
        let map = filled(3, 1, MapTile::create(1, 10, 0));
        assert_eq!(records_of(&map), vec![0x40, 0x02]);
    }

    #[test]
    fn a_type_entry_above_255_writes_two_type_bytes() {
        let t = tables();
        // The first tile entry above 256 whose type is a plain tile (entry - 1 > 255).
        let entry = (1..t.wall_range_start).find(|&e| e - 1 > 255).expect("a tile entry above 256");
        let mut map = WorldMap::new(1, 1);
        map.set_tile(0, 0, MapTile::create(entry, 255, 0));
        let v = entry - 1;
        // b3 = 0x02 | 0x10 (two-byte type); no light byte (255); no run.
        assert_eq!(records_of(&map), vec![0x12, (v & 0xFF) as u8, (v >> 8) as u8]);
    }

    #[test]
    fn liquid_type_three_sets_the_0x40_bit_and_no_type_byte() {
        let t = tables();
        let liquid3 = t.liquid_position + 3;
        let map = filled(1, 1, MapTile::create(liquid3, 255, 0));
        // num7 = 3 (class 3, 0x06), b4 = 0x40 (so b3 bit 0 = 0x01), no type byte, flag2 false: [0x07, 0x40].
        assert_eq!(records_of(&map), vec![0x07, 0x40]);
    }

    #[test]
    fn a_full_round_trip_keeps_what_vanilla_keeps() {
        let t = tables();
        let (w, h) = (40usize, 30usize);
        let mut map = WorldMap::new(w, h);
        let ws = 15.0;
        let rock = 20.0;
        let mut seed: u32 = 12345;
        let mut next = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) & 0x7FFF
        };
        let tile_entries: Vec<u16> = (0..t.tile_count as usize)
            .filter(|&k| t.tile_option_counts[k] > 0)
            .map(|k| t.tile_lookup[k])
            .filter(|&e| e > 0)
            .take(12)
            .collect();
        let wall_entries: Vec<u16> = (0..t.wall_count as usize).filter(|&k| t.wall_option_counts[k] > 0).map(|k| t.wall_lookup[k]).take(6).collect();
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let pick = next() as usize;
                let tile = if x == w as i32 - 1 {
                    // The last column is always dark, so no light-carrying run reaches the end of a row (see the module note).
                    MapTile::create(tile_entries[0], 5, 0)
                } else if (y as f64) < ws {
                    match pick % 4 {
                        0 => MapTile::create(tile_entries[pick % tile_entries.len()], 100 + (pick % 150) as u8, (pick % 32) as u8),
                        1 => MapTile::create(wall_entries[pick % wall_entries.len()], 200, (pick % 32) as u8),
                        2 => MapTile::create(sky_entry(&t, y, ws), 255, 0),
                        _ => MapTile::create(t.liquid_position + (pick % 4) as u16, 130, 0),
                    }
                } else if (y as f64) < rock {
                    match pick % 3 {
                        0 => MapTile::create(tile_entries[pick % tile_entries.len()], 255, (pick % 32) as u8),
                        1 => MapTile::create(t.dirt_position + (pick % 4) as u16, 255, 0),
                        _ => MapTile::create(t.liquid_position + (pick % 4) as u16, 90, 0),
                    }
                } else if y == h as i32 - 1 {
                    MapTile::create(t.hell_position, 200, 0)
                } else {
                    match pick % 3 {
                        0 => MapTile::create(tile_entries[pick % tile_entries.len()], 120, (pick % 32) as u8),
                        1 => MapTile::create(t.rock_position + (pick % 4) as u16, 255, 0),
                        _ => MapTile::create(wall_entries[pick % wall_entries.len()], 40, 0),
                    }
                };
                map.set_tile(x, y, tile);
            }
        }
        let mut meta = MapFileMetadata::default();
        let bytes = encode_map(&map, &t, &mut meta, "Round", 0x1234_5678).unwrap();
        let mut back = WorldMap::new(w, h);
        let c = MapLoadContext { world_id: 0x1234_5678, max_tiles_x: w as i32, max_tiles_y: h as i32, world_surface: ws, rock_layer: rock };
        let header = load_map(&mut back, &t, &bytes, &c).unwrap();
        assert_eq!(header.tile_stream_left, Some(0), "the parse uses the whole stream");
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let orig = *map.tile(x, y);
                let got = *back.tile(x, y);
                if orig.light <= 18 {
                    assert!(got.equals(&MapTile::default()), "dark tile at ({x}, {y}) loads empty");
                } else {
                    assert!(got.equals(&orig), "tile at ({x}, {y}): wrote {orig:?}, read {got:?}");
                }
            }
        }
    }

    /// The sky gradient entry of row `y` (what the reader rebuilds for a sky tile above the surface).
    fn sky_entry(t: &MapTables, y: i32, ws: f64) -> u16 {
        calc_sky_gradient(t.sky_position, 256, y, ws) as u16
    }

    #[test]
    fn a_sky_tile_loads_with_light_255_as_vanilla_reads_it() {
        let t = tables();
        let mut map = WorldMap::new(1, 1);
        map.set_tile(0, 0, MapTile::create(sky_entry(&t, 0, 15.0), 200, 0));
        let mut meta = MapFileMetadata::default();
        let bytes = encode_map(&map, &t, &mut meta, "S", 9).unwrap();
        let mut back = WorldMap::new(1, 1);
        let c = MapLoadContext { world_id: 9, max_tiles_x: 1, max_tiles_y: 1, world_surface: 15.0, rock_layer: 20.0 };
        load_map(&mut back, &t, &bytes, &c).unwrap();
        assert_eq!(back.tile(0, 0).light, 255, "the writer drops the light of a sky entry");
        assert_eq!(back.tile(0, 0).tile_type, sky_entry(&t, 0, 15.0));
    }

    #[test]
    fn a_dark_tile_loads_empty() {
        let t = tables();
        let mut map = WorldMap::new(2, 1);
        map.set_tile(0, 0, MapTile::create(1, 10, 0));
        map.set_tile(1, 0, MapTile::create(1, 10, 0));
        let mut meta = MapFileMetadata::default();
        let bytes = encode_map(&map, &t, &mut meta, "D", 9).unwrap();
        let mut back = WorldMap::new(2, 1);
        let c = MapLoadContext { world_id: 9, max_tiles_x: 2, max_tiles_y: 1, world_surface: 15.0, rock_layer: 20.0 };
        load_map(&mut back, &t, &bytes, &c).unwrap();
        assert!(back.tile(0, 0).equals(&MapTile::default()));
        assert!(!back.is_revealed(1, 0));
    }

    /// A small valid file (3 by 2, dirt tiles at light 255) and its context.
    fn small_file() -> (Vec<u8>, MapLoadContext) {
        let t = tables();
        let map = filled(3, 2, MapTile::create(1, 255, 0));
        let mut meta = MapFileMetadata::default();
        let bytes = encode_map(&map, &t, &mut meta, "Small", 0x1234_5678).unwrap();
        (bytes, ctx(3, 2))
    }

    fn load_err(bytes: &[u8], c: &MapLoadContext) -> MapFileError {
        let t = tables();
        let mut m = WorldMap::new(c.max_tiles_x as usize, c.max_tiles_y as usize);
        load_map(&mut m, &t, bytes, c).unwrap_err()
    }

    #[test]
    fn an_older_release_is_refused_with_its_number() {
        let (mut bytes, c) = small_file();
        bytes[0..4].copy_from_slice(&300i32.to_le_bytes());
        assert_eq!(load_err(&bytes, &c), MapFileError::UnsupportedRelease { release: 300 });
        assert!(MapFileError::UnsupportedRelease { release: 300 }.to_string().contains("300"));
    }

    #[test]
    fn a_newer_release_is_refused_too() {
        let (mut bytes, c) = small_file();
        bytes[0..4].copy_from_slice(&327i32.to_le_bytes());
        assert_eq!(load_err(&bytes, &c), MapFileError::UnsupportedRelease { release: 327 });
    }

    #[test]
    fn the_compressed_chunk_flag_is_refused() {
        let (mut bytes, c) = small_file();
        bytes[0..4].copy_from_slice(&(326 | COMPRESSED_FLAG).to_le_bytes());
        assert_eq!(load_err(&bytes, &c), MapFileError::CompressedChunkVariant { release: 326 });
    }

    #[test]
    fn a_file_that_is_not_relogic_is_refused() {
        let (mut bytes, c) = small_file();
        bytes[4] = b'x';
        assert_eq!(load_err(&bytes, &c), MapFileError::NotRelogicFile);
    }

    #[test]
    fn a_file_of_another_type_is_refused() {
        let (mut bytes, c) = small_file();
        bytes[11] = 2; // the type byte after "relogic"
        assert_eq!(load_err(&bytes, &c), MapFileError::WrongFileType { found: 2 });
    }

    #[test]
    fn a_different_world_id_is_refused_as_vanilla_refuses_it() {
        let (bytes, mut c) = small_file();
        c.world_id += 1;
        assert!(matches!(load_err(&bytes, &c), MapFileError::MetaDataMismatch { .. }));
    }

    #[test]
    fn a_different_world_size_is_refused_as_vanilla_refuses_it() {
        let (bytes, c) = small_file();
        let wider = MapLoadContext { max_tiles_x: 4, ..c };
        let mut m = WorldMap::new(4, 2);
        let err = load_map(&mut m, &tables(), &bytes, &wider).unwrap_err();
        assert_eq!(err, MapFileError::MetaDataMismatch { file_world_id: 0x1234_5678, file_max_tiles_x: 3, file_max_tiles_y: 2 });
    }

    #[test]
    fn a_copy_of_another_size_is_refused() {
        let (bytes, c) = small_file();
        let mut m = WorldMap::new(5, 2);
        assert!(matches!(load_map(&mut m, &tables(), &bytes, &c), Err(MapFileError::Malformed(_))));
    }

    #[test]
    fn a_header_cut_short_is_truncated() {
        let (bytes, c) = small_file();
        assert!(matches!(load_err(&bytes[..30], &c), MapFileError::Truncated { .. }));
    }

    #[test]
    fn a_stream_cut_short_is_an_error() {
        let (bytes, c) = small_file();
        let cut = &bytes[..bytes.len() - 3];
        let mut m = WorldMap::new(3, 2);
        assert!(load_map(&mut m, &tables(), cut, &c).is_err());
    }

    #[test]
    fn a_stream_that_ends_inside_the_records_is_truncated() {
        let t = tables();
        let (bytes, c) = small_file();
        let data_offset = read_header(&bytes).unwrap().data_offset;
        let mut short = bytes[..data_offset].to_vec();
        short.extend_from_slice(&deflate(&[0x42])); // one flag byte, then nothing
        let mut m = WorldMap::new(3, 2);
        assert!(matches!(load_map(&mut m, &t, &short, &c), Err(MapFileError::Truncated { .. })));
    }

    #[test]
    fn the_stream_round_trips_to_the_records() {
        let map = filled(3, 2, MapTile::create(1, 255, 0));
        let records = records_of(&map);
        assert_eq!(inflate(&deflate(&records)), records);
    }

    /// A temp folder that is removed when the guard is dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            let dir = std::env::temp_dir().join(format!("trs_map_{tag}_{}_{nanos}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_saved_file_loads_back_from_a_temp_folder() {
        let t = tables();
        let guard = TempDir::new("roundtrip");
        let path = guard.0.join("nested").join("World.map");
        // 100 by 100, so the interior survives ClearEdges (the 40-tile border is cleared after a load, as vanilla does).
        let map = filled(100, 100, MapTile::create(1, 255, 0));
        let mut meta = MapFileMetadata::default();
        save_map_file(&map, &t, &mut meta, "Disk", 5, &path).unwrap();
        assert!(path.is_file());
        let mut back = WorldMap::new(100, 100);
        let c = MapLoadContext { world_id: 5, max_tiles_x: 100, max_tiles_y: 100, world_surface: 1.0, rock_layer: 2.0 };
        let header = load_map_file(&mut back, &t, &path, &c).unwrap().expect("the file exists");
        assert_eq!(header.metadata.revision, 1);
        assert!(back.tile(50, 50).equals(&MapTile::create(1, 255, 0)));
        assert!(back.tile(0, 0).equals(&MapTile::default()), "the border is cleared after a load");
    }

    #[test]
    fn a_missing_file_loads_nothing() {
        let guard = TempDir::new("missing");
        let mut back = WorldMap::new(2, 2);
        let c = MapLoadContext { world_id: 1, max_tiles_x: 2, max_tiles_y: 2, world_surface: 1.0, rock_layer: 2.0 };
        assert_eq!(load_map_file(&mut back, &tables(), &guard.0.join("none.map"), &c).unwrap(), None);
    }

    #[test]
    fn a_corrupt_file_is_an_error_and_is_left_alone() {
        let guard = TempDir::new("corrupt");
        let path = guard.0.join("bad.map");
        fs::write(&path, b"not a map").unwrap();
        let mut back = WorldMap::new(2, 2);
        let c = MapLoadContext { world_id: 1, max_tiles_x: 2, max_tiles_y: 2, world_surface: 1.0, rock_layer: 2.0 };
        assert!(load_map_file(&mut back, &tables(), &path, &c).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"not a map");
    }

    #[test]
    fn the_player_folder_drops_plr() {
        assert_eq!(player_folder(Path::new("/w/Players/a2.plr")), Some(PathBuf::from("/w/Players/a2")));
        assert_eq!(player_folder(Path::new("a.p")), None);
    }

    #[test]
    fn the_named_map_file_is_used_when_it_exists() {
        let p = Path::new("/w/Players/a2.plr");
        let exists = |q: &Path| q == Path::new("/w/Players/a2/Kingdom.map");
        let (path, found) = try_get_map_path(p, "Kingdom", true, "guid", exists).unwrap();
        assert_eq!(path, PathBuf::from("/w/Players/a2/Kingdom.map"));
        assert!(found);
    }

    #[test]
    fn the_guid_map_file_is_the_fallback_when_the_named_one_is_missing() {
        let p = Path::new("/w/Players/a2.plr");
        let exists = |q: &Path| q == Path::new("/w/Players/a2/guid-1.map");
        let (path, found) = try_get_map_path(p, "Kingdom", true, "guid-1", exists).unwrap();
        assert_eq!(path, PathBuf::from("/w/Players/a2/guid-1.map"));
        assert!(found);
        let (path, found) = try_get_map_path(p, "Kingdom", false, "guid-1", |_| false).unwrap();
        assert_eq!(path, PathBuf::from("/w/Players/a2/Kingdom.map"));
        assert!(!found, "without the GUID rule the named path is the answer");
    }

    /// The two real vanilla `.map` files of the sandbox: copied into a temp folder, read from the copies only.
    /// Skipped when the sandbox folder is not there (set `TRS_MAP_SANDBOX_DIR` to point at another copy).
    fn sandbox_copies(guard: &TempDir) -> Vec<PathBuf> {
        let dir = std::env::var_os("TRS_MAP_SANDBOX_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache/ref-sandbox-1/Players/a2")));
        let Some(dir) = dir else { return Vec::new() };
        let mut out = Vec::new();
        for name in ["8351db41-ee2c-4372-8a2c-a398d05c2cf5.map", "d39206a0-e235-4cfe-b696-0b607271214a.map"] {
            let src = dir.join(name);
            if src.is_file() {
                let dst = guard.0.join(name);
                fs::copy(&src, &dst).unwrap();
                out.push(dst);
            }
        }
        out
    }

    #[test]
    fn the_real_sandbox_files_have_the_current_header_and_parse_to_the_end() {
        let t = tables();
        let guard = TempDir::new("sandbox");
        let copies = sandbox_copies(&guard);
        if copies.is_empty() {
            eprintln!("sandbox .map files not found; skipped");
            return;
        }
        for path in copies {
            let bytes = MapFileIo::read(&path).unwrap();
            let h = read_header(&bytes).unwrap();
            assert_eq!(h.release, 326);
            assert_eq!((h.tile_types, h.wall_types, h.liquid_types), (754, 367, 4));
            // The file's world size and id are used as the caller's world: this checks the parse, not the match with the
            // sandbox world (the loader refuses a file of another world by design).
            let c = MapLoadContext {
                world_id: h.world_id,
                max_tiles_x: h.max_tiles_x,
                max_tiles_y: h.max_tiles_y,
                world_surface: 300.0,
                rock_layer: 600.0,
            };
            let mut m = WorldMap::new(h.max_tiles_x as usize, h.max_tiles_y as usize);
            let header = load_map(&mut m, &t, &bytes, &c).unwrap();
            assert_eq!(header.tile_stream_left, Some(0), "{}: the records use the whole stream", path.display());
            // The writer's header of this copy equals the file's (the bit arrays and option counts are vanilla's): only
            // the revision differs, by one.
            let mut meta = header.metadata;
            let rewritten = encode_map(&m, &t, &mut meta, &header.world_name, header.world_id).unwrap();
            let off = header.data_offset;
            let mut want = bytes[..off].to_vec();
            want[12..16].copy_from_slice(&(header.metadata.revision + 1).to_le_bytes());
            assert_eq!(&rewritten[..off], &want[..], "{}: header bytes equal vanilla's", path.display());
        }
    }
}
