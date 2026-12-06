//! The world as data (PLATFORM_ARCHITECTURE.md §6.2; plans/67-world-layers.md): vanilla's [`Tile`], the [`World`]
//! grid, the `.wld` reader and (step 5c) the framing port. A plain library: the client draws from it, and the
//! simulation can use it for edits later.

pub mod idset;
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
}

impl World {
    pub fn new(width: usize, height: usize) -> Self {
        Self { name: String::new(), width, height, tiles: vec![Tile::default(); width * height], version: 0 }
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
