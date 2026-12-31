//! The world as data (PLATFORM_ARCHITECTURE.md §6.2; plans/67-world-layers.md): vanilla's [`Tile`], the [`World`]
//! grid, the `.wld` reader and (step 5c) the framing port. A plain library: the client draws from it, and the
//! simulation can use it for edits later.

pub mod ambient_scan;
pub mod draw;
pub mod frame;
pub mod idset;
pub mod light;
pub mod map_colour;
pub mod map_file;
pub mod map_tables_gen;
pub mod map_option;
pub mod map_render;
pub mod map_world;
pub mod rng;
pub mod scene_metrics;
pub mod scene_metrics_music;
pub mod scene_metrics_scan;
pub mod tables;
pub mod tile;
pub mod wld;
pub mod aes;
pub mod plr;

#[cfg(test)]
mod scene_metrics_tests;

pub use tile::Tile;

/// The pictures that shine over the tiles of mods: `Images/Glow_{this + n}`.
pub const OWN_GLOWS: u16 = 20_000;

/// The tile grid, column-major like vanilla's `Main.tile[x, y]`: index `x * height + y`.
#[derive(Clone, Debug)]
pub struct World {
    pub name: String,
    pub width: usize,
    pub height: usize,
    pub tiles: Vec<Tile>,
    /// The file format version (`WorldFile._versionNumber`).
    pub version: i32,
    /// `Main.worldSurface` and `Main.rockLayer`, in tiles (framing reads the rock layer).
    pub world_surface: f64,
    pub rock_layer: f64,
    pub spawn: (i32, i32),
    /// `Main.tenthAnniversaryWorld` (`LoadWorldFlags`, file version 238 and later; the projectile draws of 12, 728 and
    /// 955 read it: plan 69, 7d3a).
    pub tenth_anniversary_world: bool,
    /// `Main.moreLightningSeed` and `Main.noLightningSeed` (the end of `LoadWorldFlags`, file version 323 and later;
    /// `Projectile.GetLightningColor` of 1091 reads both: plan 69, 7d5a follow-up).
    pub more_lightning_seed: bool,
    pub no_lightning_seed: bool,
    /// The world header's background rows (plan 69, 7f2): `Main.moonType`, the tree and cave columns and styles, the
    /// ice, jungle and hell styles, `Main.worldID`, and the `WorldGen.setBG` bytes.
    pub header_bg: HeaderBg,
    /// Tiles and walls of mods, by their place in `tiles`: their own numbers (0: vanilla's), where `tiles` has the ones they are like (plan 82, 14c-3a).
    pub own: std::collections::HashMap<u32, (u16, u16)>,
    /// The light of the tiles of mods from `VANILLA_TILE_COUNT` on; `None`: as those they are like.
    pub own_lights: Vec<Option<[f32; 3]>>,
    /// The kind of pylon a tile of a mod is, or 0, and the size of its crystal (one of the 8 pictures).
    pub own_pylons: Vec<(u8, [i32; 2])>,
    /// The same tiles: left of which frame they give it (0: everywhere), and whether something shines over them (`Images/Glow_{OWN_GLOWS + n}`).
    pub own_looks: Vec<(i32, bool)>,
}

/// The background rows of the world header (`WorldFile.LoadWorldFlags`, plan 69, 7f2). Vanilla reads them as `Main`
/// statics; the file holds them as these values. `treeX` and `caveBackX` have three entries in the file (their fourth
/// entry is not in the file, and nothing reads it).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct HeaderBg {
    /// `Main.worldID`.
    pub world_id: i32,
    /// `Main.moonType`.
    pub moon_type: u8,
    pub tree_x: [i32; 3],
    pub tree_style: [i32; 4],
    pub cave_back_x: [i32; 3],
    pub cave_back_style: [i32; 4],
    pub ice_back_style: i32,
    pub jungle_back_style: i32,
    pub hell_back_style: i32,
    /// `WorldGen.TreeTops`'s variations by area (`TreeTopsInfo.AreaId`, 0-12: forest 1-4, corruption, jungle, snow,
    /// hallow, crimson, desert, ocean, glowing mushroom, underworld), read from the header of file version 211 and
    /// later; zeros before that (plan 72, 10a.4).
    pub tree_tops: [i32; 13],
    /// `WorldGen.setBG(0..12, style)` as the file holds them (the `setBG` bytes 0-7 after the Cobalt, Mythril and
    /// Adamantite tiers, then 8, 9 and 10-12). Read for file versions 323 and later, the path that reaches the end of
    /// the header; `None` before that (the header's end is not checked there, so these bytes are not read).
    pub set_bg: Option<[u8; 13]>,
}

/// So many empty places. The system gives the memory of each only when something is written there: a player sees a small part of a world,
/// and what he never came near takes nothing.
pub(crate) fn empty<T: Empty>(n: usize) -> Vec<T> {
    let layout = std::alloc::Layout::array::<T>(n).expect("a world fits into memory");
    if layout.size() == 0 {
        return Vec::new();
    }
    // SAFETY: the memory has the size and alignment of `n` values, all bits zero is one of them (`Empty`), and it comes from the allocator of `Vec`.
    unsafe {
        let p = std::alloc::alloc_zeroed(layout) as *mut T;
        if p.is_null() {
            std::alloc::handle_alloc_error(layout);
        }
        Vec::from_raw_parts(p, n, n)
    }
}
/// # Safety
/// Plain numbers only, and `default()` has all of them zero.
pub(crate) unsafe trait Empty: Copy + Default {}
// SAFETY: all fields are numbers, and the derived default is zero (test `empty_places_are_the_default_ones`).
unsafe impl Empty for Tile {}
unsafe impl Empty for map_colour::MapTile {}

impl World {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            name: String::new(),
            width,
            height,
            tiles: empty(width * height),
            version: 0,
            world_surface: height as f64 * 0.3,
            rock_layer: height as f64 * 0.4,
            spawn: (width as i32 / 2, height as i32 / 3),
            tenth_anniversary_world: false,
            more_lightning_seed: false,
            no_lightning_seed: false,
            header_bg: HeaderBg::default(),
            own: Default::default(),
            own_lights: vec![],
            own_pylons: vec![],
            own_looks: vec![],
        }
    }

    /// The numbers whose pictures the tile and the wall have.
    #[inline]
    pub fn look(&self, x: i32, y: i32) -> (u16, u16) {
        let at = x as usize * self.height + y as usize;
        let t = &self.tiles[at];
        match if self.own.is_empty() { None } else { self.own.get(&(at as u32)) } {
            Some(&(tile, wall)) => (if tile > 0 { tile } else { t.tile_type }, if wall > 0 { wall } else { t.wall }),
            None => (t.tile_type, t.wall),
        }
    }
    /// The number of a tile of a mod.
    pub fn own_at(&self, x: i32, y: i32) -> Option<i32> {
        if x < 0 || y < 0 {
            return None;
        }
        self.own.get(&((x as usize * self.height + y as usize) as u32)).map(|o| i32::from(o.0)).filter(|t| *t > 0)
    }
    /// The pylon of a mod that stands here.
    pub fn own_pylon(&self, x: i32, y: i32) -> Option<(u8, [i32; 2])> {
        let n = usize::try_from(self.own_at(x, y)? - crate::tables::VANILLA_TILE_COUNT as i32).ok()?;
        self.own_pylons.get(n).copied().filter(|p| p.0 > 0)
    }
    pub fn set_own(&mut self, x: i32, y: i32, own: (u16, u16)) {
        let at = (x as usize * self.height + y as usize) as u32;
        if own != (0, 0) {
            self.own.insert(at, own);
        } else if !self.own.is_empty() {
            self.own.remove(&at);
        }
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height
    }

    pub fn tile(&self, x: i32, y: i32) -> &Tile {
        &self.tiles[x as usize * self.height + y as usize]
    }

    pub fn tile_mut(&mut self, x: i32, y: i32) -> &mut Tile {
        &mut self.tiles[x as usize * self.height + y as usize]
    }
}

#[cfg(test)]
mod empty_tests {
    use super::*;

    #[test]
    fn empty_places_are_the_default_ones() {
        assert!(empty::<Tile>(1000).iter().all(|t| *t == Tile::default()));
        assert!(empty::<map_colour::MapTile>(1000).iter().all(|t| *t == map_colour::MapTile::default()));
        assert!(empty::<Tile>(0).is_empty());
    }
}
