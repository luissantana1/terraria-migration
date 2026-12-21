//! Plan 72, 10b-7: `PressurePlateHelper` (pristine GameContent/PressurePlateHelper.cs) natively: the weighted pressure plates.
//!
//! The pressed table is a .NET `Dictionary<Point, bool[255]>` in vanilla, and its enumeration order decides the order of the
//! wiring pokes (`Update`, `ResetPlayer`) and of the world save. That order is insertion order until an entry is removed; a removed
//! slot goes on a last-in-first-out free list and the next new key takes it. [`PlateTable`] keeps those slot rules, so the order
//! is vanilla's. The tiles are read from the native grid (`tile_grid`). The poke itself (`Wiring.HitSwitch`, the send) is the
//! host's ([`op::POKE`]).

use std::sync::{Mutex, OnceLock};

/// The host operations.
pub mod op {
    /// `PokeLocation(x, y)` when `netMode != 1`: `Wiring.blockPlayerTeleportationForOneIteration = true`, `Wiring.HitSwitch`,
    /// `NetMessage.SendData(59, ...)`.
    pub const POKE: i32 = 1;
}

pub trait PlateHost {
    fn op(&mut self, op: i32, x: i32, y: i32) -> i32;
}

/// The world values the helper reads.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlateWorld {
    pub net_mode: i32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
}

/// A player as `UpdatePlayerPosition` reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlatePlayer {
    pub who_am_i: i32,
    pub position_x: f32,
    pub position_y: f32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Debug)]
struct Entry {
    key: (i32, i32),
    pressed: [bool; 255],
    used: bool,
    next_free: i32,
}

/// .NET's `Dictionary` slot rules: entries in slot order, a removed slot pushed on the free list, a new key in the last freed slot.
#[derive(Clone, Debug, Default)]
pub struct PlateTable {
    entries: Vec<Entry>,
    free_list: i32,
    free_count: i32,
}

impl PlateTable {
    pub fn new() -> Self {
        PlateTable { entries: Vec::new(), free_list: -1, free_count: 0 }
    }

    fn find(&self, key: (i32, i32)) -> Option<usize> {
        self.entries.iter().position(|e| e.used && e.key == key)
    }

    pub fn contains(&self, key: (i32, i32)) -> bool {
        self.find(key).is_some()
    }

    /// Adds `key` with nothing pressed (`dict[key] = new bool[255]` or `Add`): a freed slot first, else a new one at the end.
    pub fn insert(&mut self, key: (i32, i32)) -> usize {
        if let Some(i) = self.find(key) {
            self.entries[i].pressed = [false; 255];
            return i;
        }
        let entry = Entry { key, pressed: [false; 255], used: true, next_free: -1 };
        if self.free_count > 0 {
            let i = self.free_list as usize;
            self.free_list = self.entries[i].next_free;
            self.free_count -= 1;
            self.entries[i] = entry;
            i
        } else {
            self.entries.push(entry);
            self.entries.len() - 1
        }
    }

    pub fn remove(&mut self, key: (i32, i32)) -> bool {
        let Some(i) = self.find(key) else { return false };
        self.entries[i].used = false;
        self.entries[i].next_free = self.free_list;
        self.free_list = i as i32;
        self.free_count += 1;
        true
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.free_list = -1;
        self.free_count = 0;
    }

    /// The keys in enumeration order.
    pub fn keys(&self) -> Vec<(i32, i32)> {
        self.entries.iter().filter(|e| e.used).map(|e| e.key).collect()
    }

    pub fn len(&self) -> usize {
        self.entries.iter().filter(|e| e.used).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn pressed_mut(&mut self, key: (i32, i32)) -> Option<&mut [bool; 255]> {
        let i = self.find(key)?;
        Some(&mut self.entries[i].pressed)
    }
}

/// The helper's statics.
#[derive(Debug)]
pub struct Plates {
    pub table: PlateTable,
    pub needs_first_update: bool,
    pub player_last_position: [(f32, f32); 255],
}

impl Default for Plates {
    fn default() -> Self {
        Plates { table: PlateTable::new(), needs_first_update: false, player_last_position: [(0.0, 0.0); 255] }
    }
}

/// A tile as the helper tests it: active and of type 428 (the weighted pressure plate).
pub trait PlateTiles {
    fn is_plate(&self, x: i32, y: i32) -> bool;
}

/// `Collision.GetTilesIn(topLeft, bottomRight)`: columns, then rows, clamped (rows to `maxTilesY - 40`).
fn tiles_in(top_left: (f32, f32), bottom_right: (f32, f32), w: &PlateWorld) -> Vec<(i32, i32)> {
    let p1 = ((top_left.0 as i32) >> 4, (top_left.1 as i32) >> 4);
    let p2 = ((bottom_right.0 as i32) >> 4, (bottom_right.1 as i32) >> 4);
    let num = p1.0.clamp(0, w.max_tiles_x - 1);
    let num2 = p1.1.clamp(0, w.max_tiles_y - 40);
    let num3 = p2.0.clamp(0, w.max_tiles_x - 1);
    let num4 = p2.1.clamp(0, w.max_tiles_y - 40);
    let mut out = Vec::new();
    for i in num..=num3 {
        for j in num2..=num4 {
            out.push((i, j));
        }
    }
    out
}

/// XNA's `Rectangle.Intersects` on (x, y, w, h).
fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0 + a.2 && a.0 < b.0 + b.2 && b.1 < a.1 + a.3 && a.1 < b.1 + b.3
}

/// XNA's `Rectangle.Inflate(-1, -1)`.
fn shrink(r: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    (r.0 + 1, r.1 + 1, r.2 - 2, r.3 - 2)
}

/// `pressurePlateBounds` at tile `p`: 16 wide, 10 tall, at the tile's bottom.
fn plate_bounds(p: (i32, i32)) -> (i32, i32, i32, i32) {
    (p.0 * 16, p.1 * 16 + 16 - 10, 16, 10)
}

impl Plates {
    fn poke(w: &PlateWorld, h: &mut dyn PlateHost, p: (i32, i32)) {
        if w.net_mode != 1 {
            h.op(op::POKE, p.0, p.1);
        }
    }

    /// `Update`.
    pub fn update(&mut self, w: &PlateWorld, h: &mut dyn PlateHost) {
        if w.net_mode == 1 || !self.needs_first_update {
            return;
        }
        for key in self.table.keys() {
            Self::poke(w, h, key);
        }
        self.table.clear();
        self.needs_first_update = false;
    }

    /// `Reset`.
    pub fn reset(&mut self) {
        self.table.clear();
        self.player_last_position = [(0.0, 0.0); 255];
    }

    /// `ResetPlayer`: every pressed plate released for `player`, in enumeration order (vanilla takes the keys first).
    pub fn reset_player(&mut self, player: i32, w: &PlateWorld, h: &mut dyn PlateHost) {
        for key in self.table.keys() {
            self.move_away_from(key, player, w, h);
        }
    }

    /// `DestroyPlate`.
    pub fn destroy_plate(&mut self, location: (i32, i32), w: &PlateWorld, h: &mut dyn PlateHost) {
        if self.table.remove(location) {
            Self::poke(w, h, location);
        }
    }

    fn move_into(&mut self, location: (i32, i32), player: i32, w: &PlateWorld, h: &mut dyn PlateHost) {
        if let Some(p) = self.table.pressed_mut(location) {
            p[player as usize] = true;
            return;
        }
        self.table.insert(location);
        if let Some(p) = self.table.pressed_mut(location) {
            p[player as usize] = true;
        }
        Self::poke(w, h, location);
    }

    fn move_away_from(&mut self, location: (i32, i32), player: i32, w: &PlateWorld, h: &mut dyn PlateHost) {
        let Some(p) = self.table.pressed_mut(location) else { return };
        p[player as usize] = false;
        if !p.iter().any(|&b| b) {
            self.table.remove(location);
            Self::poke(w, h, location);
        }
    }

    /// `UpdatePlayerPosition`.
    pub fn update_player_position(&mut self, pl: &PlatePlayer, w: &PlateWorld, tiles: &dyn PlateTiles, h: &mut dyn PlateHost) {
        let who = pl.who_am_i as usize;
        let last = self.player_last_position[who];
        let size = (pl.width as f32, pl.height as f32);
        let v = (1.0f32, 1.0f32);
        let tiles_a = tiles_in((last.0 + v.0, last.1 + v.1), (last.0 + size.0 - v.0, last.1 + size.1 - v.1), w);
        let tiles_b = tiles_in((pl.position_x + v.0, pl.position_y + v.1), (pl.position_x + size.0 - v.0, pl.position_y + size.1 - v.1), w);
        let hitbox = shrink((pl.position_x as i32, pl.position_y as i32, pl.width, pl.height));
        let hitbox2 = shrink((last.0 as i32, last.1 as i32, pl.width, pl.height));
        for &p in &tiles_a {
            if tiles.is_plate(p.0, p.1) {
                let b = plate_bounds(p);
                if !intersects(hitbox, b) && !tiles_b.contains(&p) {
                    self.move_away_from(p, pl.who_am_i, w, h);
                }
            }
        }
        for &p in &tiles_b {
            if tiles.is_plate(p.0, p.1) {
                let b = plate_bounds(p);
                if intersects(hitbox, b) && (!tiles_a.contains(&p) || !intersects(hitbox2, b)) {
                    self.move_into(p, pl.who_am_i, w, h);
                }
            }
        }
        self.player_last_position[who] = (pl.position_x, pl.position_y);
    }
}

fn plates() -> &'static Mutex<Plates> {
    static PLATES: OnceLock<Mutex<Plates>> = OnceLock::new();
    PLATES.get_or_init(|| Mutex::new(Plates::default()))
}

/// The native grid as the helper reads it (a cell outside the grid or not present is not a plate).
struct GridTiles<'a>(&'a crate::tile_grid::Grid);

impl PlateTiles for GridTiles<'_> {
    fn is_plate(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x as usize >= self.0.width || y as usize >= self.0.height {
            return false;
        }
        let t = self.0.records[x as usize * self.0.height + y as usize];
        t.present != 0 && t.s_header & 0x20 != 0 && t.tile_type == 428
    }
}

pub type HostOp = extern "C" fn(op: i32, x: i32, y: i32) -> i32;

struct FfiHost(HostOp);

impl PlateHost for FfiHost {
    fn op(&mut self, op: i32, x: i32, y: i32) -> i32 {
        (self.0)(op, x, y)
    }
}

fn with<R>(f: impl FnOnce(&mut Plates) -> R) -> Option<R> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut p = plates().lock().unwrap_or_else(|e| e.into_inner());
        f(&mut p)
    }))
    .ok()
}

fn status<R>(r: Option<R>) -> i32 {
    if r.is_some() { 0 } else { 2 }
}

/// The record sizes for the host's layout check: world, player.
#[no_mangle]
pub extern "C" fn trs_plates_layout(out: *mut i32) -> i32 {
    if out.is_null() {
        return 1;
    }
    // SAFETY: the host passes room for two ints.
    unsafe {
        *out = std::mem::size_of::<PlateWorld>() as i32;
        *out.add(1) = std::mem::size_of::<PlatePlayer>() as i32;
    }
    0
}

#[no_mangle]
pub extern "C" fn trs_plates_reset() -> i32 {
    status(with(|p| p.reset()))
}

#[no_mangle]
pub extern "C" fn trs_plates_set_needs_first_update(value: i32) -> i32 {
    status(with(|p| p.needs_first_update = value != 0))
}

#[no_mangle]
pub extern "C" fn trs_plates_update(world: *const PlateWorld, host: Option<HostOp>) -> i32 {
    let (Some(host), false) = (host, world.is_null()) else { return 1 };
    // SAFETY: the host's record for the call.
    let w = unsafe { *world };
    status(with(|p| p.update(&w, &mut FfiHost(host))))
}

#[no_mangle]
pub extern "C" fn trs_plates_reset_player(player: i32, world: *const PlateWorld, host: Option<HostOp>) -> i32 {
    let (Some(host), false) = (host, world.is_null()) else { return 1 };
    if !(0..255).contains(&player) {
        return 1;
    }
    // SAFETY: as above.
    let w = unsafe { *world };
    status(with(|p| p.reset_player(player, &w, &mut FfiHost(host))))
}

#[no_mangle]
pub extern "C" fn trs_plates_destroy(x: i32, y: i32, world: *const PlateWorld, host: Option<HostOp>) -> i32 {
    let (Some(host), false) = (host, world.is_null()) else { return 1 };
    // SAFETY: as above.
    let w = unsafe { *world };
    status(with(|p| p.destroy_plate((x, y), &w, &mut FfiHost(host))))
}

/// `UpdatePlayerPosition`; 3 when the native grid is absent.
#[no_mangle]
pub extern "C" fn trs_plates_update_player_position(player: *const PlatePlayer, world: *const PlateWorld, host: Option<HostOp>) -> i32 {
    let (Some(host), false, false) = (host, player.is_null(), world.is_null()) else { return 1 };
    // SAFETY: as above.
    let (pl, w) = unsafe { (*player, *world) };
    if !(0..255).contains(&pl.who_am_i) {
        return 1;
    }
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return 3 };
    let tiles = GridTiles(grid);
    status(with(|p| p.update_player_position(&pl, &w, &tiles, &mut FfiHost(host))))
}

/// The pressed plate count (`SaveWeightedPressurePlates`); -1 on a failure.
#[no_mangle]
pub extern "C" fn trs_plates_count() -> i32 {
    with(|p| p.table.len() as i32).unwrap_or(-1)
}

/// Plate `index` in enumeration order. 0 on success, 1 for a bad index or argument.
#[no_mangle]
pub extern "C" fn trs_plates_key(index: i32, out_x: *mut i32, out_y: *mut i32) -> i32 {
    if out_x.is_null() || out_y.is_null() || index < 0 {
        return 1;
    }
    match with(|p| p.table.keys().get(index as usize).copied()) {
        Some(Some((x, y))) => {
            // SAFETY: the host's ints.
            unsafe {
                *out_x = x;
                *out_y = y;
            }
            0
        }
        _ => 1,
    }
}

/// `LoadWeightedPressurePlates`' `Add(key, new bool[255])`.
#[no_mangle]
pub extern "C" fn trs_plates_load_add(x: i32, y: i32) -> i32 {
    status(with(|p| {
        p.table.insert((x, y));
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Log(Vec<(i32, i32)>);
    impl PlateHost for Log {
        fn op(&mut self, _op: i32, x: i32, y: i32) -> i32 {
            self.0.push((x, y));
            0
        }
    }
    struct Tiles(Vec<(i32, i32)>);
    impl PlateTiles for Tiles {
        fn is_plate(&self, x: i32, y: i32) -> bool {
            self.0.contains(&(x, y))
        }
    }
    fn world() -> PlateWorld {
        PlateWorld { net_mode: 2, max_tiles_x: 1000, max_tiles_y: 1000 }
    }

    #[test]
    fn the_table_reuses_the_last_freed_slot_as_dotnet_does() {
        let mut t = PlateTable::new();
        for k in [(1, 1), (2, 2), (3, 3), (4, 4)] {
            t.insert(k);
        }
        t.remove((2, 2));
        t.remove((3, 3));
        t.insert((9, 9)); // takes slot 2 (the last freed)
        t.insert((8, 8)); // takes slot 1
        t.insert((7, 7)); // appended
        assert_eq!(t.keys(), vec![(1, 1), (8, 8), (9, 9), (4, 4), (7, 7)]);
    }

    #[test]
    fn stepping_on_and_off_a_plate_pokes_twice_and_the_table_empties() {
        let mut p = Plates::default();
        let tiles = Tiles(vec![(10, 20)]);
        let mut h = Log(vec![]);
        // Standing on tile (10, 20): the player's feet at the plate's top (y = 20 * 16 + 6).
        let on = PlatePlayer { who_am_i: 0, position_x: 160.0, position_y: (20 * 16 + 6 - 42 + 5) as f32, width: 20, height: 42 };
        p.update_player_position(&on, &world(), &tiles, &mut h);
        assert_eq!(h.0, vec![(10, 20)]);
        assert!(p.table.contains((10, 20)));
        let off = PlatePlayer { position_x: 800.0, ..on };
        p.update_player_position(&off, &world(), &tiles, &mut h);
        assert_eq!(h.0, vec![(10, 20), (10, 20)]);
        assert!(p.table.is_empty());
    }

    #[test]
    fn the_first_update_after_a_load_pokes_every_loaded_plate_in_order() {
        let mut p = Plates::default();
        p.table.insert((5, 5));
        p.table.insert((6, 6));
        p.needs_first_update = true;
        let mut h = Log(vec![]);
        p.update(&world(), &mut h);
        assert_eq!(h.0, vec![(5, 5), (6, 6)]);
        assert!(p.table.is_empty());
        assert!(!p.needs_first_update);
        p.update(&world(), &mut h);
        assert_eq!(h.0.len(), 2, "only the first update after a load");
    }
}
