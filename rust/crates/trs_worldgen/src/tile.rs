//! `Main.tile` during generation: one flat grid, column by column like vanilla's `[x, y]`. The methods of `Terraria.Tile` are translated
//! (generated/tile.rs); this file holds only the data.

use crate::rt::Var;
use std::ops::Deref;

/// The fields of `Terraria.Tile`, 14 bytes.
#[derive(Default)]
#[repr(C)]
pub struct Tile {
    pub type_: Var<u16>,
    pub wall: Var<u16>,
    pub s_tile_header: Var<u16>,
    pub frame_x: Var<i16>,
    pub frame_y: Var<i16>,
    pub liquid: Var<u8>,
    pub b_tile_header: Var<u8>,
    pub b_tile_header2: Var<u8>,
    pub b_tile_header3: Var<u8>,
}

/// A tile's values, as compared with vanilla's.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct TileData {
    pub type_: u16,
    pub wall: u16,
    pub header: u16,
    pub frame_x: i16,
    pub frame_y: i16,
    pub liquid: u8,
    pub b1: u8,
    pub b2: u8,
    pub b3: u8,
}

impl Tile {
    pub fn data(&self) -> TileData {
        TileData {
            type_: self.type_.get(),
            wall: self.wall.get(),
            header: self.s_tile_header.get(),
            frame_x: self.frame_x.get(),
            frame_y: self.frame_y.get(),
            liquid: self.liquid.get(),
            b1: self.b_tile_header.get(),
            b2: self.b_tile_header2.get(),
            b3: self.b_tile_header3.get(),
        }
    }
    pub fn set_data(&self, d: TileData) {
        self.type_.set(d.type_);
        self.wall.set(d.wall);
        self.s_tile_header.set(d.header);
        self.frame_x.set(d.frame_x);
        self.frame_y.set(d.frame_y);
        self.liquid.set(d.liquid);
        self.b_tile_header.set(d.b1);
        self.b_tile_header2.set(d.b2);
        self.b_tile_header3.set(d.b3);
    }
}

/// A C# reference to a tile of the grid, null by default.
#[derive(Clone, Copy, Default)]
pub struct TileRef<'a>(Option<&'a Tile>);

impl<'a> TileRef<'a> {
    pub fn new(t: &'a Tile) -> Self {
        TileRef(Some(t))
    }
    #[inline(always)]
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
    pub fn same(&self, o: &Self) -> bool {
        match (self.0, o.0) {
            (None, None) => true,
            (Some(a), Some(b)) => std::ptr::eq(a, b),
            _ => false,
        }
    }
}
impl Deref for TileRef<'_> {
    type Target = Tile;
    #[inline(always)]
    fn deref(&self) -> &Tile {
        match self.0 {
            Some(t) => t,
            None => crate::rt::throw("NullReferenceException: a tile"),
        }
    }
}

/// A tile in a field of an object. Objects have no lifetime, so it is given back only together with the generator that owns the tile.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct HeldTile(Option<std::ptr::NonNull<Tile>>);

impl HeldTile {
    pub fn new(t: TileRef<'_>) -> Self {
        HeldTile(t.0.map(Into::into))
    }
    #[inline(always)]
    pub fn tile<G>(self, _: &G) -> TileRef<'_> {
        // SAFETY: tiles are in the grid or in `LooseTiles`; both keep them in place as long as the generator lives. The objects of one generator
        // never meet another one.
        TileRef(self.0.map(|t| unsafe { t.as_ref() }))
    }
}

/// Tiles outside the world (`new Tile()` in a local variable). They live as long as the generator.
#[derive(Default)]
pub struct LooseTiles(std::cell::UnsafeCell<Vec<Box<Tile>>>);

impl LooseTiles {
    pub fn add(&self) -> TileRef<'_> {
        // SAFETY: not `Sync`, and the borrow ends here. The boxes never move or go away while `self` lives, so the reference stays good.
        let all = unsafe { &mut *self.0.get() };
        all.push(Box::default());
        let t: *const Tile = &**all.last().unwrap();
        TileRef(Some(unsafe { &*t }))
    }
}

pub struct Grid {
    width: i32,
    height: i32,
    tiles: Box<[Tile]>,
    /// Vanilla's array has the size of the largest world: past the edge of a smaller one a place is null until something puts a tile there.
    edge: LooseEdge,
}
type LooseEdge = std::cell::UnsafeCell<std::collections::HashMap<(i32, i32), Box<Tile>>>;
/// `new Tile[maxTilesX, maxTilesY]` with the values the program starts with.
const ARRAY: (i32, i32) = (8401, 2401);

impl Grid {
    pub fn new(width: i32, height: i32) -> Self {
        Grid { width, height, tiles: (0..width as usize * height as usize).map(|_| Tile::default()).collect(), edge: Default::default() }
    }
    pub fn width(&self) -> i32 {
        self.width
    }
    pub fn height(&self) -> i32 {
        self.height
    }
    /// `Main.tile[x, y]`. Past the edge of the world null or what `make` put there; outside vanilla's array it throws.
    #[inline(always)]
    pub fn at(&self, x: i32, y: i32) -> TileRef<'_> {
        if x as u32 >= self.width as u32 || y as u32 >= self.height as u32 {
            return self.past_edge(x, y);
        }
        // SAFETY: both coordinates were checked, and the grid has width * height tiles.
        TileRef(Some(unsafe { self.tiles.get_unchecked(x as usize * self.height as usize + y as usize) }))
    }
    /// `Main.tile[x, y] = new Tile()`, as vanilla writes it where it found null. Every place of the world has a tile already.
    pub fn make(&self, x: i32, y: i32) -> TileRef<'_> {
        let t = self.at(x, y);
        if !t.is_null() {
            return t;
        }
        // SAFETY: not `Sync`, and the borrow ends here.
        unsafe { &mut *self.edge.get() }.entry((x, y)).or_default();
        self.at(x, y)
    }
    #[cold]
    #[inline(never)]
    fn past_edge(&self, x: i32, y: i32) -> TileRef<'_> {
        if x < 0 || y < 0 || x >= ARRAY.0 || y >= ARRAY.1 {
            outside(x, y);
        }
        // SAFETY: the boxes never move or go away while `self` lives, so the reference stays good when the map grows.
        TileRef(unsafe { &*self.edge.get() }.get(&(x, y)).map(|t| unsafe { &*(&**t as *const Tile) }))
    }
    pub fn column(&self, x: i32) -> &[Tile] {
        let h = self.height as usize;
        &self.tiles[x as usize * h..(x as usize + 1) * h]
    }
}

#[cold]
#[inline(never)]
fn outside(x: i32, y: i32) -> ! {
    crate::rt::throw(&format!("IndexOutOfRangeException: tile {x}, {y}"))
}

/// `WorldGenerator.HashWorld`: vanilla's fingerprint of the saved part of every tile.
pub fn hash_world(columns: impl Iterator<Item = Vec<TileData>>, frame_important: &[bool], save_slopes: &[bool]) -> u32 {
    let mix = |h: u32, v: u32| (h ^ v).rotate_left(13).wrapping_mul(5).wrapping_add(3864292196);
    columns.fold(0, |h, c| mix(h, c.iter().fold(0, |h, t| mix(h, saved_bits(t, frame_important, save_slopes)))))
}

/// `TileSnapshot.TileStruct.From(tile).GetHashCode()`.
fn saved_bits(t: &TileData, frame_important: &[bool], save_slopes: &[bool]) -> u32 {
    let (mut type_, mut header, mut fx, mut fy, mut b1) = (t.type_, t.header, 0i16, 0i16, t.b1);
    if header & 0x20 == 0 {
        type_ = 0;
        header &= 35808;
    } else {
        if frame_important[type_ as usize] {
            (fx, fy) = (t.frame_x, t.frame_y);
        }
        if header & 0x7400 != 0 && !save_slopes[type_ as usize] {
            header &= 35839;
        }
    }
    if t.wall == 0 {
        b1 &= 224;
    }
    if t.liquid == 0 {
        b1 &= 159;
    }
    let wall = t.wall | (((t.b3 & 0xE0) as u16) << 8);
    let word = |lo: u16, hi: u16| lo as u32 | (hi as u32) << 16;
    word(type_, wall) ^ word(header, fx as u16) ^ word(fy as u16, u16::from_le_bytes([t.liquid, b1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_is_14_bytes_and_the_grid_checks_both_coordinates() {
        assert_eq!(std::mem::size_of::<Tile>(), 14);
        let g = Grid::new(3, 4);
        g.at(2, 3).wall.set(7);
        assert_eq!(g.column(2)[3].data().wall, 7);
        // Inside the block of memory, outside the world.
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g.at(0, 5).wall.get())).is_err());
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g.at(-1, 0).wall.get())).is_err());
    }

    #[test]
    fn past_the_edge_of_a_small_world_a_place_is_null_until_it_is_made() {
        let g = Grid::new(3, 4);
        assert!(g.at(3, 0).is_null() && g.at(0, 4).is_null() && g.at(8400, 2400).is_null());
        g.make(0, 4).wall.set(7);
        (5..500).for_each(|y| assert!(!g.make(0, y).is_null()));
        assert_eq!(g.at(0, 4).wall.get(), 7);
        g.at(2, 3).wall.set(9);
        assert_eq!(g.make(2, 3).wall.get(), 9, "a tile of the world stays");
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g.at(0, 2401).is_null())).is_err());
    }

    #[test]
    fn the_hash_ignores_what_the_save_leaves_out() {
        let bits = |t: TileData| saved_bits(&t, &[false, true], &[false, false]);
        let off = TileData { type_: 5, frame_x: 18, ..Default::default() };
        assert_eq!(bits(off), 0, "an inactive tile's type and frame");
        let on = TileData { type_: 1, header: 0x20, frame_x: 18, ..Default::default() };
        assert_ne!(bits(on), bits(TileData { frame_x: 36, ..on }), "an important frame");
        let plain = TileData { type_: 0, ..on };
        assert_eq!(bits(plain), bits(TileData { frame_x: 36, ..plain }), "a frame the game computes again");
    }
}
