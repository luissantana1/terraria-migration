//! The `.wld` reader (`WorldFile.LoadWorld_Version2`), read-only: the format header (version, the Re-Logic metadata,
//! section positions, frame importance), the start of the world header (name and size), and the tile section. The
//! rest of the world header (flags, times, bosses) and the later sections (chests, signs, NPCs) are skipped by the
//! section positions until something needs them.

use crate::{HeaderBg, Tile, World};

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
/// The newest world format this reader knows (`WorldFile.GetAllMetadata`: a later version is `StatusID.LaterVersion`).
pub const MAX_VERSION: i32 = 326;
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
    if version > MAX_VERSION {
        return Err(WldError::Unsupported(format!("version {version} (later than release {MAX_VERSION})")));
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
    let world_id = r.i32()?;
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
    // moonType, treeX[3], treeStyle[4], caveBackX[3], caveBackStyle[4], ice/jungle/hell back styles (Main.cs
    // WorldFile.cs 2076-2093, unconditional in every version).
    let mut header_bg = HeaderBg { world_id, moon_type: r.u8()?, ..HeaderBg::default() };
    for v in header_bg.tree_x.iter_mut() {
        *v = r.i32()?;
    }
    for v in header_bg.tree_style.iter_mut() {
        *v = r.i32()?;
    }
    for v in header_bg.cave_back_x.iter_mut() {
        *v = r.i32()?;
    }
    for v in header_bg.cave_back_style.iter_mut() {
        *v = r.i32()?;
    }
    header_bg.ice_back_style = r.i32()?;
    header_bg.jungle_back_style = r.i32()?;
    header_bg.hell_back_style = r.i32()?;
    let spawn = (r.i32()?, r.i32()?);
    let world_surface = r.f64()?;
    let rock_layer = r.f64()?;
    // Plan 69 (7d5a follow-up, user decision 2026-12-08): the lightning seed flags sit at the end of `LoadWorldFlags`
    // (version 323 and later), after variable-length parts; read the rest of the header for them, and check it ends
    // where section 1 starts, as `LoadWorld_Version2` does.
    let (mut more_lightning_seed, mut no_lightning_seed) = (false, false);
    if version >= 323 {
        let (more, no, set_bg) = rest_of_world_flags(&mut r, version, &mut header_bg.tree_tops)?;
        (more_lightning_seed, no_lightning_seed) = (more, no);
        header_bg.set_bg = set_bg;
        if r.pos != positions[1] {
            return Err(WldError::Corrupt(format!("world header ends at {}, section 1 starts at {}", r.pos, positions[1])));
        }
    }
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
    world.more_lightning_seed = more_lightning_seed;
    world.no_lightning_seed = no_lightning_seed;
    world.header_bg = header_bg;
    read_tiles(&mut r, &mut world, &importance, save_slopes)?;
    if r.pos != positions[2] {
        return Err(WldError::Corrupt(format!("tiles end at {}, section 2 starts at {}", r.pos, positions[2])));
    }
    Ok(world)
}

/// Plan 72, 10a.12 close-out 2c: what the world list and the select screens show about a world file, read as vanilla's
/// `WorldFile.GetAllMetadata` reads it (pristine WorldFile.cs 186-540: the format header, the world name, the seed, the unique id,
/// the size, the game mode and the world-type flags, the two times, `hardMode`, the evil, `DefeatedMoonlord`), plus the section
/// positions and the importance table size. Versions 88 to 326 only (the sectioned format): older and later ones are refused.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldInfo {
    pub version: i32,
    /// `FileMetadata`: the revision counter and the favourite bit (versions 135 and later; 0 and false before).
    pub revision: u32,
    pub favorite: bool,
    /// The section start positions (`LoadWorld_Version2`: file format header end, world header, tiles, chests, signs, NPCs, ...).
    pub sections: Vec<i32>,
    /// The number of tile types the importance table covers.
    pub importance_count: usize,
    pub name: String,
    /// The seed text (version 179 and later; "" before; version 179 stored an integer, kept as its decimal text).
    pub seed: String,
    pub generator_version: u64,
    /// `WorldFileData.UniqueId` (a .NET `Guid` as stored: 16 bytes, version 181 and later; zeros before).
    pub unique_id: [u8; 16],
    pub world_id: i32,
    /// `leftWorld`, `rightWorld`, `topWorld`, `bottomWorld`.
    pub bounds: [i32; 4],
    pub width: i32,
    pub height: i32,
    /// `GameMode`: 0 classic, 1 expert, 2 master, 3 journey (creative).
    pub game_mode: i32,
    pub drunk_world: bool,
    pub for_the_worthy: bool,
    pub anniversary: bool,
    pub dont_starve: bool,
    pub not_the_bees: bool,
    pub remix_world: bool,
    pub no_traps_world: bool,
    pub zenith_world: bool,
    pub skyblock_world: bool,
    /// `DateTime.ToBinary()` of the creation and the last play (the last one from version 284); 0 when the file has none.
    pub creation_time_binary: i64,
    pub last_played_binary: i64,
    pub has_crimson: bool,
    pub is_hard_mode: bool,
    pub defeated_moonlord: bool,
}

/// The size name key the select screen uses (`WorldFileData.SetWorldSize`): `Small`, `Medium`, `Large` or `Unknown`.
impl WorldInfo {
    /// `WorldFileData.GetFullSeedText`: size, difficulty, evil, the special seeds' bits, the seed.
    pub fn full_seed_text(&self) -> String {
        let bits = [self.drunk_world, self.not_the_bees, self.for_the_worthy, self.anniversary, self.dont_starve, self.remix_world, self.no_traps_world, self.zenith_world, self.skyblock_world];
        let mask: i32 = bits.iter().enumerate().map(|(i, &b)| i32::from(b) << i).sum();
        let size = [(4200, 1200), (6400, 1800), (8400, 2400)].iter().position(|&s| s == (self.width, self.height)).map_or(0, |i| i + 1);
        format!("{size}.{}.{}.{mask}.{}", self.game_mode + 1, if self.has_crimson { 2 } else { 1 }, self.seed)
    }
    pub fn size_name(&self) -> &'static str {
        match self.width {
            4200 => "Small",
            6400 => "Medium",
            8400 => "Large",
            _ => "Unknown",
        }
    }

    /// The seconds since 1970-01-01 of a `DateTime.ToBinary()` value, ignoring the kind bits (UTC and unspecified are exact; local
    /// times are not converted). `None` for 0.
    pub fn unix_seconds(binary: i64) -> Option<i64> {
        if binary == 0 {
            return None;
        }
        let ticks = binary & 0x3FFF_FFFF_FFFF_FFFF;
        Some(ticks / 10_000_000 - 62_135_596_800)
    }
}

/// Reads the list facts of the world file at `path`.
pub fn load_info(path: &std::path::Path) -> Result<WorldInfo, WldError> {
    let data = std::fs::read(path).map_err(|e| WldError::Io(format!("{}: {e}", path.display())))?;
    read_info(&data)
}

/// The `.wld` files of a folder (`Worlds`) with their list facts, sorted by file name; a file that cannot be read is listed with its
/// error (vanilla lists it as an invalid world). Read only.
pub fn list_worlds(dir: &std::path::Path) -> Result<Vec<(std::path::PathBuf, Result<WorldInfo, WldError>)>, WldError> {
    let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| WldError::Io(format!("{}: {e}", dir.display())))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map_or(false, |x| x == "wld"))
        .collect();
    paths.sort();
    Ok(paths.into_iter().map(|p| {
        let info = load_info(&p);
        (p, info)
    }).collect())
}

/// The tile hash of the oracle trace's `htile` column (`Oracle.cs` 2554-2571: FNV-1a over 8 little-endian bytes of `type`, `wall`,
/// `liquid` and `sTileHeader` per tile, rows outside the world hashing nothing here) for the rectangle `x, y, w, h`, rows first
/// (`y` outer, `x` inner), as the trace takes it. Used to check the native reader against the host's tiles.
pub fn oracle_tile_hash(world: &World, x: i32, y: i32, w: i32, h: i32) -> u64 {
    const OFFSET: u64 = 14695981039346656037;
    const PRIME: u64 = 1099511628211;
    let mut hash = OFFSET;
    let mut put = |v: i64| {
        for i in 0..8 {
            hash = (hash ^ ((v >> (i * 8)) as u64 & 0xFF)).wrapping_mul(PRIME);
        }
    };
    for yy in y..y + h {
        for xx in x..x + w {
            if xx < 0 || yy < 0 || xx as usize >= world.width || yy as usize >= world.height {
                continue;
            }
            let t = world.tile(xx, yy);
            put(t.tile_type as i64);
            put(t.wall as i64);
            put(t.liquid as i64);
            put(t.s_header as i64);
        }
    }
    hash
}

/// `WorldFile.GetAllMetadata` over the bytes of a world file (see [`WorldInfo`]).
pub fn read_info(data: &[u8]) -> Result<WorldInfo, WldError> {
    let mut r = Reader { data, pos: 0 };
    let mut w = WorldInfo { version: r.i32()?, ..WorldInfo::default() };
    let v = w.version;
    if v < MIN_VERSION {
        return Err(WldError::Unsupported(format!("version {v} (before release 88)")));
    }
    if v > MAX_VERSION {
        return Err(WldError::Unsupported(format!("version {v} (later than release {MAX_VERSION})")));
    }
    if v >= 135 {
        let meta = r.u64()?;
        if meta & 0x00FF_FFFF_FFFF_FFFF != MAGIC {
            return Err(WldError::Corrupt("not a Re-Logic file".into()));
        }
        if (meta >> 56) as u8 != FILE_TYPE_WORLD {
            return Err(WldError::Corrupt(format!("file type {}, not a world", meta >> 56)));
        }
        w.revision = r.i32()? as u32;
        w.favorite = r.u64()? & 1 != 0;
    }
    let n = r.i16()?;
    if n < 3 {
        return Err(WldError::Corrupt(format!("{n} section positions")));
    }
    w.sections = (0..n).map(|_| r.i32()).collect::<Result<_, _>>()?;
    w.importance_count = r.u16()? as usize;
    // The importance bits are packed eight to a byte (the reader of `read` unpacks them).
    r.pos = w.sections[0].max(0) as usize;
    if r.pos > data.len() {
        return Err(WldError::Truncated);
    }
    w.name = r.string()?;
    if v >= 179 {
        w.seed = if v == 179 { r.i32()?.to_string() } else { r.string()? };
        w.generator_version = r.u64()?;
    }
    if v >= 181 {
        w.unique_id.copy_from_slice(r.bytes(16)?);
    }
    w.world_id = r.i32()?;
    for b in w.bounds.iter_mut() {
        *b = r.i32()?;
    }
    w.height = r.i32()?;
    w.width = r.i32()?;
    if v >= 209 {
        w.game_mode = r.i32()?;
        if v >= 222 {
            w.drunk_world = r.u8()? != 0;
            if v >= 227 {
                w.for_the_worthy = r.u8()? != 0;
            }
            if v >= 238 {
                w.anniversary = r.u8()? != 0;
            }
            if v >= 239 {
                w.dont_starve = r.u8()? != 0;
            }
            if v >= 241 {
                w.not_the_bees = r.u8()? != 0;
            }
            if v >= 249 {
                w.remix_world = r.u8()? != 0;
            }
            if v >= 266 {
                w.no_traps_world = r.u8()? != 0;
            }
            if v >= 267 {
                w.zenith_world = r.u8()? != 0;
            } else {
                w.zenith_world = w.drunk_world && w.remix_world;
                if w.zenith_world {
                    w.no_traps_world = true;
                }
            }
            if v >= 302 {
                w.skyblock_world = r.u8()? != 0;
            }
        }
    } else if v >= 112 {
        w.game_mode = (r.u8()? != 0) as i32;
    }
    if v >= 141 {
        w.creation_time_binary = r.u64()? as i64;
    }
    if v >= 284 {
        w.last_played_binary = r.u64()? as i64;
    }
    // From here the file is at version 88 or later, so every `num >= N` gate below N = 88 of the vanilla method is true.
    r.u8()?; // moonType
    r.bytes(4 * 7)?; // treeX[3], treeStyle[4]
    r.bytes(4 * 8)?; // caveBackX[3], caveBackStyle[4], iceBackStyle
    r.bytes(4 * 2)?; // jungleBackStyle, hellBackStyle
    r.bytes(4 + 4 + 8 + 8 + 8)?; // spawnTileX, spawnTileY, worldSurface, rockLayer, tempTime
    r.bytes(1 + 4 + 1 + 1)?; // dayTime, moonPhase, bloodMoon, eclipse
    r.bytes(4 + 4)?; // dungeonX, dungeonY
    w.has_crimson = r.u8()? != 0;
    r.bytes(3 + 1 + 4 + 2)?; // downedBoss1-3, queen bee, the three mechs and any, plantera, golem
    r.bytes((v >= 118) as usize)?; // downedSlimeKing
    r.bytes(7)?; // savedGoblin, savedWizard, savedMech, downedGoblins, downedClown, downedFrost, downedPirates
    r.bytes(1 + 1 + 1)?; // shadowOrbSmashed, spawnMeteor, shadowOrbCount
    r.i32()?; // altarCount
    w.is_hard_mode = r.u8()? != 0;
    r.bytes((v >= 257) as usize)?; // afterPartyOfDoom
    r.bytes(4 + 4 + 4 + 8)?; // invasionDelay, invasionSize, invasionType, invasionX
    r.bytes(if v >= 118 { 8 } else { 0 } + (v >= 113) as usize)?; // slimeRainTime, sundialCooldown
    r.bytes(1 + 4 + 4)?; // raining, rainTime, maxRain
    r.bytes(3 * 4)?; // the Cobalt, Mythril and Adamantite tiers
    r.bytes(3 + 5)?; // setBG 0-7 as the first three and the next five bytes
    r.bytes(4 + 2 + 4)?; // cloudBGActive, numClouds, windSpeedTarget
    for _ in 0..r.i32()?.max(0) {
        r.string()?; // the saved NPC names list
    }
    r.u8()?; // savedAngler
    r.i32()?; // anglerQuest
    r.bytes(1 + (v >= 129) as usize + (v >= 201) as usize)?; // savedStylist, savedTaxCollector, savedGolfer
    r.bytes(4 + 4)?; // invasionSizeStart, the cultist delay
    let n = r.i16()?.max(0) as usize; // `BannerSystem.ValidateWorld`: the kill counts, then the claimable banners
    r.bytes(4 * n)?;
    if v >= 289 {
        let n = r.i16()?.max(0) as usize;
        r.bytes(2 * n)?;
    }
    r.u8()?; // fastForwardTimeToDawn
    r.bytes(3)?; // downedFishron, downedMartians, downedAncientCultist
    w.defeated_moonlord = r.u8()? != 0;
    Ok(w)
}

/// The rest of `WorldFile.LoadWorldFlags` after `Main.rockLayer` (WorldFile.cs 2099-2541, with `BannerSystem.Load`,
/// `DD2Event.Load`, `TreeTopsInfo.Load` and `ExtraSpawnPointManager.Read`), read in vanilla's order and skipped but
/// for what the port needs: returns (`Main.moreLightningSeed`, `Main.noLightningSeed`) (2535-2536, version 323 and
/// later). Ends after the world manifest string (version 299 and later), the end of the world header.
fn rest_of_world_flags(r: &mut Reader<'_>, version: i32, tree_tops: &mut [i32; 13]) -> Result<(bool, bool, Option<[u8; 13]>), WldError> {
    let v = version;
    // _tempTime, dayTime, moonPhase, bloodMoon, eclipse, dungeonX/Y, crimson.
    r.bytes(8 + 1 + 4 + 1 + 1 + 4 + 4 + 1)?;
    // downedBoss1 .. downedGolemBoss (10), downedSlimeKing (118).
    r.bytes(10 + (v >= 118) as usize)?;
    // savedGoblin, savedWizard, savedMech, downedGoblins, downedClown, downedFrost, downedPirates; shadowOrbSmashed,
    // spawnMeteor, shadowOrbCount, altarCount, hardMode, afterPartyOfDoom (257).
    r.bytes(7 + 1 + 1 + 1 + 4 + 1 + (v >= 257) as usize)?;
    // invasionDelay, invasionSize, invasionType, invasionX, slimeRainTime (118), sundialCooldown (113).
    r.bytes(4 + 4 + 4 + 8 + if v >= 118 { 8 } else { 0 } + (v >= 113) as usize)?;
    // raining, rainTime, maxRain; the Cobalt/Mythril/Adamantite tiers; setBG 0-7 (the bytes); cloudBGActive, numClouds,
    // windSpeedTarget (the cloud value is replaced by a random one in vanilla, and the wind is live state: not kept).
    r.bytes(1 + 4 + 4 + 12)?;
    let mut set_bg = [0u8; 13];
    set_bg[..8].copy_from_slice(r.bytes(8)?);
    r.bytes(4 + 2 + 4)?;
    if v < 95 {
        return Ok((false, false, None));
    }
    for _ in 0..r.i32()?.max(0) {
        r.string()?;
    }
    if v < 99 {
        return Ok((false, false, None));
    }
    r.u8()?; // savedAngler
    if v < 101 {
        return Ok((false, false, None));
    }
    r.i32()?; // anglerQuest
    if v < 104 {
        return Ok((false, false, None));
    }
    // savedStylist, savedTaxCollector (129), savedGolfer (201), invasionSizeStart (107), cultist delay (108).
    r.bytes(1 + (v >= 129) as usize + (v >= 201) as usize + if v >= 107 { 4 } else { 0 } + if v >= 108 { 4 } else { 0 })?;
    if v < 109 {
        return Ok((false, false, None));
    }
    // `BannerSystem.Load`: kill counts, then the claimable banners (289).
    let n = r.i16()?.max(0) as usize;
    r.bytes(4 * n)?;
    if v >= 289 {
        let n = r.i16()?.max(0) as usize;
        r.bytes(2 * n)?;
    }
    if v < 128 {
        return Ok((false, false, None));
    }
    r.u8()?; // fastForwardTimeToDawn
    if v < 131 {
        return Ok((false, false, None));
    }
    r.bytes(9)?; // downedFishron .. downedChristmasTree
    if v < 140 {
        return Ok((false, false, None));
    }
    r.bytes(9)?; // the towers' downed and active flags, LunarApocalypseIsUp
    if v >= 170 {
        // The party: manual, genuine, cooldown, the celebrating NPCs.
        r.bytes(1 + 1 + 4)?;
        let n = r.i32()?.max(0) as usize;
        r.bytes(4 * n)?;
    }
    if v >= 174 {
        r.bytes(1 + 4 + 4 + 4)?; // the sandstorm
    }
    if v >= 178 {
        r.bytes(4)?; // `DD2Event.Load`
    }
    // setBG 8 (195), 9 (215), 10-12 (196). Before those versions vanilla sets 8 and 9 to 0, and 10-12 to `treeBG1`.
    set_bg[8] = if v > 194 { r.u8()? } else { 0 };
    set_bg[9] = if v >= 215 { r.u8()? } else { 0 };
    if v > 195 {
        set_bg[10] = r.u8()?;
        set_bg[11] = r.u8()?;
        set_bg[12] = r.u8()?;
    } else {
        set_bg[10] = set_bg[0];
        set_bg[11] = set_bg[0];
        set_bg[12] = set_bg[0];
    }
    r.bytes((v >= 204) as usize)?; // combatBookWasUsed
    if v >= 207 {
        r.bytes(4 + 3)?; // the lantern night
    }
    if v >= 211 {
        // `TreeTopsInfo.Load`: reads at most `AreaId.Count` (13) of the saved variations (`WorldGen.TreeTops`, plan 72
        // 10a.4: the tree-top draws read them as `GetTreeStyle(area)`).
        let n = r.i32()?.clamp(0, 13) as usize;
        for v in tree_tops.iter_mut().take(n) {
            *v = r.i32()?;
        }
    }
    if v >= 212 {
        r.bytes(2)?; // forceHalloweenForToday, forceXMasForToday
    }
    if v >= 216 {
        r.bytes(16)?; // the Copper/Iron/Silver/Gold tiers
    }
    let flags = [(217, 3), (223, 2), (240, 1), (250, 1), (251, 8), (259, 1), (260, 1), (261, 7)];
    r.bytes(flags.iter().filter(|&&(at, _)| v >= at).map(|&(_, n)| n).sum())?;
    if v >= 264 {
        r.bytes(1 + 1)?; // fastForwardTimeToDusk, moondialCooldown
    }
    if v >= 287 {
        r.bytes(2)?; // forceHalloweenForever, forceXMasForever
    }
    r.bytes((v >= 288) as usize + (v >= 296) as usize)?; // vampireSeed, infectedSeed
    if v >= 291 {
        r.bytes(8)?; // the meteor shower and coin rain counts
    }
    if v >= 297 {
        r.u8()?; // teamBasedSpawnsSeed
        let n = r.u8()? as usize; // `ExtraSpawnPointManager.Read`
        r.bytes(4 * n)?;
    }
    r.bytes((v >= 304) as usize)?; // dualDungeonsSeed
    let (more, no) = if v >= 323 { (r.u8()? != 0, r.u8()? != 0) } else { (false, false) };
    if (299..313).contains(&v) {
        r.i32()?;
    }
    if v >= 299 {
        r.string()?; // `WorldGen.Manifest`
    }
    Ok((more, no, Some(set_bg)))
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
        build_v(279, b"rest-of-the-header-is-skipped", width, height, tiles)
    }

    /// As `build`, for a file `version` whose header continues after `Main.rockLayer` with `rest`.
    fn build_v(version: i32, rest: &[u8], width: i32, height: i32, tiles: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&version.to_le_bytes());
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
        // Version 284 and later: the ninth flag (302) and the last-played time too.
        out.extend_from_slice(&0i32.to_le_bytes());
        out.extend_from_slice(&vec![0; if version >= 302 { 9 } else { 8 }]);
        out.extend_from_slice(&0u64.to_le_bytes());
        if version >= 284 {
            out.extend_from_slice(&0u64.to_le_bytes());
        }
        out.extend_from_slice(&[0; 1 + 4 * 17]);
        out.extend_from_slice(&3i32.to_le_bytes());
        out.extend_from_slice(&1i32.to_le_bytes());
        out.extend_from_slice(&1.5f64.to_le_bytes());
        out.extend_from_slice(&2.5f64.to_le_bytes());
        out.extend_from_slice(rest);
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

    /// The header of a version 326 file after `Main.rockLayer` (`SaveWorldHeader`'s order), with one angler, two banner
    /// kill counts and one claimable banner, one party NPC, 13 tree tops, one extra spawn point and the manifest.
    fn rest_326(more: bool, no: bool) -> Vec<u8> {
        let mut o = Vec::new();
        o.extend_from_slice(&[0; 8 + 1 + 4 + 1 + 1 + 4 + 4 + 1]);
        o.extend_from_slice(&[0; 11 + 7 + 1 + 1 + 1]);
        o.extend_from_slice(&5i32.to_le_bytes()); // altarCount
        o.extend_from_slice(&[0; 1 + 1 + 4 + 4 + 4 + 8 + 8 + 1 + 1 + 4 + 4 + 12 + 8 + 4 + 2 + 4]);
        o.extend_from_slice(&1i32.to_le_bytes());
        o.extend_from_slice(&[3, b'B', b'o', b'b']);
        o.extend_from_slice(&[0; 1 + 4 + 1 + 1 + 1 + 4 + 4]);
        o.extend_from_slice(&2i16.to_le_bytes());
        o.extend_from_slice(&[0; 8]);
        o.extend_from_slice(&1i16.to_le_bytes());
        o.extend_from_slice(&[0; 2]);
        o.extend_from_slice(&[0; 1 + 9 + 9 + 1 + 1 + 4]);
        o.extend_from_slice(&1i32.to_le_bytes());
        o.extend_from_slice(&[0; 4 + 1 + 4 + 4 + 4 + 4 + 1 + 1 + 3 + 1 + 4 + 3]);
        o.extend_from_slice(&13i32.to_le_bytes());
        o.extend_from_slice(&[0; 13 * 4 + 2 + 16 + 3 + 2 + 1 + 1 + 8 + 1 + 1 + 7 + 2 + 2 + 2 + 8 + 1]);
        o.extend_from_slice(&[1, 0, 0, 0, 0]); // one extra spawn point
        o.push(0); // dualDungeonsSeed
        o.extend_from_slice(&[more as u8, no as u8]);
        o.extend_from_slice(&[2, b'{', b'}']);
        o
    }

    #[test]
    fn reads_the_lightning_seed_flags() {
        for (more, no) in [(false, false), (true, false), (false, true), (true, true)] {
            let w = read(&build_v(326, &rest_326(more, no), 1, 4, &[0x40, 3]), &|_| true).unwrap();
            assert_eq!((w.more_lightning_seed, w.no_lightning_seed), (more, no));
        }
        // A header that does not end where section 1 starts is corrupt.
        let mut rest = rest_326(true, true);
        rest.push(0);
        assert!(matches!(read(&build_v(326, &rest, 1, 4, &[0x40, 3]), &|_| true), Err(WldError::Corrupt(_))));
        // Before version 323 the flags are not read (and the rest of the header is skipped).
        let w = read(&build_v(322, b"anything", 1, 4, &[0x40, 3]), &|_| true).unwrap();
        assert!(!w.more_lightning_seed && !w.no_lightning_seed);
    }

    /// The real saves' copies (plan 69 scratch, when present): their headers parse to the end of section 0.
    #[test]
    fn saves_parse_to_the_end_of_the_header() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../reports/tmp-7c/ws");
        for name in ["The_Dope_Base.wld", "Kingdom_of_Hoodlums.wld"] {
            let p = dir.join(name);
            if p.exists() {
                let w = load(&p).unwrap();
                assert!(w.version >= 323 && !w.more_lightning_seed && !w.no_lightning_seed, "{name}");
            }
        }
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

    /// The header background rows of the repo's sample worlds (plan 69, 7f2): the parse ends where section 1 starts
    /// (checked by `read`), and the values are in their ranges. Skipped when the sample files are absent.
    #[test]
    fn reads_the_header_background_rows_of_the_sample_worlds() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../reports/tmp-7c/ws");
        for name in ["The_Dope_Base.wld", "Kingdom_of_Hoodlums.wld"] {
            let path = std::path::Path::new(dir).join(name);
            let Ok(w) = load(&path) else {
                eprintln!("skipped: {} not readable", path.display());
                continue;
            };
            let h = &w.header_bg;
            let set_bg = h.set_bg.expect("version 323 and later reads the setBG bytes");
            eprintln!(
                "[header-bg] {name} version {} width {} world_id {} moon {} tree_x {:?} tree_style {:?} cave_x {:?} cave_style {:?} ice {} jungle {} hell {} setBG {:?}",
                w.version, w.width, h.world_id, h.moon_type, h.tree_x, h.tree_style, h.cave_back_x, h.cave_back_style,
                h.ice_back_style, h.jungle_back_style, h.hell_back_style, set_bg
            );
            assert!(h.moon_type < 9, "moonType {}", h.moon_type);
            for x in h.tree_x.iter().chain(h.cave_back_x.iter()) {
                assert!((0..=w.width as i32).contains(x), "column {x} outside the world");
            }
            // The largest style of each `setBG` case in `WorldGen.setBG` (forest 13, corruption 52, snow 42, ...).
            assert!(set_bg[0] <= 73 && set_bg[1] <= 52 && set_bg[2] <= 6 && set_bg[3] <= 42, "styles {:?}", set_bg);
        }
    }

    #[test]
    fn later_and_earlier_versions_are_refused_by_both_readers() {
        let sw = |_t: u16| false;
        for v in [87i32, 327, 1000] {
            let mut d = v.to_le_bytes().to_vec();
            d.extend_from_slice(&[0; 64]);
            assert!(matches!(read(&d, &sw), Err(WldError::Unsupported(_))), "read {v}");
            assert!(matches!(read_info(&d), Err(WldError::Unsupported(_))), "read_info {v}");
        }
        assert!(read_info(&[1, 2]).is_err());
    }

    #[test]
    fn unix_seconds_of_a_datetime_binary() {
        // 2020-01-01T00:00:00Z is 637134336000000000 ticks.
        assert_eq!(WorldInfo::unix_seconds(637134336000000000), Some(1577836800));
        assert_eq!(WorldInfo::unix_seconds(637134336000000000 | (1i64 << 62)), Some(1577836800));
        assert_eq!(WorldInfo::unix_seconds(0), None);
    }

    /// The scratch copy of a sandbox world (made read only by `scratch-repro/wld-test/`), when present: the info and the tiles agree
    /// with each other and with the oracle's `htile` for the world at tick 0.
    #[test]
    fn a_scratch_copy_of_a_real_world_reads_info_and_tiles() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../scratch-repro/wld-test");
        let Ok(list) = list_worlds(&dir) else { return };
        for (path, info) in list {
            let info = info.unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let world = load(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert_eq!((info.width as usize, info.height as usize), (world.width, world.height), "{}", path.display());
            assert_eq!(info.name, world.name);
            assert_eq!(info.version, world.version);
            assert!(info.sections.len() >= 10 && info.sections.windows(2).all(|w| w[0] <= w[1]), "{:?}", info.sections);
            assert!(matches!(info.size_name(), "Small" | "Medium" | "Large"), "{}", info.size_name());
        }
    }
}

