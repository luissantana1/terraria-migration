//! The world as data (PLATFORM_ARCHITECTURE.md §6.2; plans/67-world-layers.md): vanilla's [`Tile`], the [`World`]
//! grid, the `.wld` reader and (step 5c) the framing port. A plain library: the client draws from it, and the
//! simulation can use it for edits later.

pub mod draw;
pub mod frame;
pub mod idset;
pub mod light;
pub mod rng;
pub mod tables;
pub mod tile;
pub mod wld;

pub use tile::Tile;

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
}

impl World {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            name: String::new(),
            width,
            height,
            tiles: vec![Tile::default(); width * height],
            version: 0,
            world_surface: height as f64 * 0.3,
            rock_layer: height as f64 * 0.4,
            spawn: (width as i32 / 2, height as i32 / 3),
            tenth_anniversary_world: false,
            more_lightning_seed: false,
            no_lightning_seed: false,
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
