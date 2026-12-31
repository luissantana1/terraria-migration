//! A grid of tile records and vanilla's collision on it (movement, slopes, line of sight), for the client: it fills the grid with the tiles near the
//! camera. The game has its own (`trs_game`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock};

pub(crate) const OK: i32 = 0;
pub(crate) const BAD_ARGUMENT: i32 = 1;
pub(crate) const WRONG_SIZE: i32 = 2;

/// The nine data fields in `Terraria.Tile`, in declaration order. The final two bytes make each
/// grid slot 16 bytes: `present` distinguishes a null C# array slot and `reserved` is fixed zero.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileRecord {
    pub tile_type: u16,
    pub wall: u16,
    pub liquid: u8,
    pub s_header: u16,
    pub b_header: u8,
    pub b_header2: u8,
    pub b_header3: u8,
    pub frame_x: i16,
    pub frame_y: i16,
    pub present: u8,
    pub reserved: u8,
}

pub const RECORD_SIZE: i32 = 16;

pub(crate) struct Grid {
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) records: Vec<TileRecord>,
    pub(crate) solid: Vec<u8>,
    pub(crate) solid_top: Vec<u8>,
    pub(crate) platforms: Vec<u8>,
    pub(crate) no_attach: Vec<u8>,
    pub(crate) closed_doors: Vec<u8>,
    pub(crate) wall_house: Vec<u8>,
    pub(crate) conveyor_direction: Vec<i8>,
    pub(crate) ignored_by_npc_step_up: Vec<u8>,
    pub(crate) touch_damage_bleeding: Vec<u8>,
    pub(crate) suffocate: Vec<u8>,
    pub(crate) touch_damage_immediate: Vec<i32>,
    pub(crate) touch_damage_hot: Vec<u8>,
    pub(crate) platform_frame_width: i32,
    /// Sparse alias topology. Ordinary slots have no entry. A group is stored under its lowest
    /// member and every member maps back to that root.
    pub(crate) alias_root: BTreeMap<usize, usize>,
    pub(crate) alias_groups: BTreeMap<usize, BTreeSet<usize>>,
    /// Latest record for every native mutation not yet imported by the managed compatibility
    /// handles. BTreeMap gives deterministic x-major index order and coalesces repeated writes.
    pub(crate) dirty: BTreeMap<usize, TileRecord>,
}

impl Grid {

}

static GRID: OnceLock<Mutex<Option<Grid>>> = OnceLock::new();

pub(crate) fn grid() -> &'static Mutex<Option<Grid>> {
    GRID.get_or_init(|| Mutex::new(None))
}

/// Allocates or clears the Rust-owned grid and returns a stable pointer to its first record.
/// The vector is never resized while C# holds this pointer.
/// So many places without a tile. The system gives memory only for what is written: a window knows a small part of its world.
fn no_tiles(len: usize) -> Vec<TileRecord> {
    let layout = std::alloc::Layout::array::<TileRecord>(len).expect("a world fits into memory");
    if layout.size() == 0 {
        return Vec::new();
    }
    // SAFETY: room for `len` records from the allocator of `Vec`; a record is numbers only, and all zero is its default.
    unsafe {
        let p = std::alloc::alloc_zeroed(layout) as *mut TileRecord;
        if p.is_null() {
            std::alloc::handle_alloc_error(layout);
        }
        Vec::from_raw_parts(p, len, len)
    }
}

/// Writes the tiles of a rectangle (ends exclusive, cut to the world). False without a grid.
pub fn write_tiles(x0: i32, y0: i32, x1: i32, y1: i32, tile: impl Fn(i32, i32) -> TileRecord) -> bool {
    let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_mut() else { return false };
    let (y0, y1) = (y0.max(0), y1.min(g.height as i32));
    for x in x0.max(0)..x1.min(g.width as i32) {
        for y in y0..y1 {
            g.records[x as usize * g.height + y as usize] = tile(x, y);
        }
    }
    true
}

pub fn trs_tile_grid_allocate(
    width: i32,
    height: i32,
    record_size: i32,
    out_records: *mut *mut TileRecord,
) -> i32 {
    crate::guard(|| {
        if width <= 0 || height <= 0 || out_records.is_null() {
            return BAD_ARGUMENT;
        }
        if record_size != RECORD_SIZE {
            return WRONG_SIZE;
        }
        let Some(len) = (width as usize).checked_mul(height as usize) else {
            return BAD_ARGUMENT;
        };
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        *lock = Some(Grid {
            width: width as usize,
            height: height as usize,
            records: no_tiles(len),
            solid: Vec::new(),
            solid_top: Vec::new(),
            platforms: Vec::new(),
            no_attach: Vec::new(),
            closed_doors: Vec::new(),
            wall_house: Vec::new(),
            conveyor_direction: Vec::new(),
            ignored_by_npc_step_up: Vec::new(),
            touch_damage_bleeding: Vec::new(),
            suffocate: Vec::new(),
            touch_damage_immediate: Vec::new(),
            touch_damage_hot: Vec::new(),
            platform_frame_width: 0,
            alias_root: BTreeMap::new(),
            alias_groups: BTreeMap::new(),
            dirty: BTreeMap::new(),
        });
        let ptr = lock.as_mut().unwrap().records.as_mut_ptr();
        unsafe { *out_records = ptr };
        OK
    })
}

/// Copies Terraria's type-indexed collision rules once. They are immutable during gameplay, but
/// live outside each Tile record and therefore have to cross the boundary separately.
pub fn trs_tile_grid_set_solid_rules(
    solid: *const u8,
    solid_top: *const u8,
    len: i32,
) -> i32 {
    if crate::ffi_slice::is_bad(solid, len as i32) { return BAD_ARGUMENT; }
    if crate::ffi_slice::is_bad(solid_top, len as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if solid.is_null() || solid_top.is_null() || len <= 0 {
            return BAD_ARGUMENT;
        }
        let solid = unsafe { crate::ffi_slice::slice(solid, len as usize) };
        let solid_top = unsafe { crate::ffi_slice::slice(solid_top, len as usize) };
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_mut() else {
            return BAD_ARGUMENT;
        };
        grid.solid.clear();
        grid.solid.extend_from_slice(solid);
        grid.solid_top.clear();
        grid.solid_top.extend_from_slice(solid_top);
        OK
    })
}

/// Copies the platform classification and the frame width used by
/// `WorldGen.PlatformProperTopFrame`. Both values are immutable after Terraria's tile metadata
/// has been initialized.
pub fn trs_tile_grid_set_platform_rules(
    platforms: *const u8,
    len: i32,
    platform_frame_width: i32,
) -> i32 {
    if crate::ffi_slice::is_bad(platforms, len as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if platforms.is_null() || len <= 0 || platform_frame_width <= 0 {
            return BAD_ARGUMENT;
        }
        let platforms = unsafe { crate::ffi_slice::slice(platforms, len as usize) };
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_mut() else {
            return BAD_ARGUMENT;
        };
        grid.platforms.clear();
        grid.platforms.extend_from_slice(platforms);
        grid.platform_frame_width = platform_frame_width;
        OK
    })
}

/// Copies Terraria's immutable `Main.tileNoAttach` classification.
pub fn trs_tile_grid_set_no_attach_rules(no_attach: *const u8, len: i32) -> i32 {
    if crate::ffi_slice::is_bad(no_attach, len as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if no_attach.is_null() || len <= 0 {
            return BAD_ARGUMENT;
        }
        let no_attach = unsafe { crate::ffi_slice::slice(no_attach, len as usize) };
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_mut() else {
            return BAD_ARGUMENT;
        };
        grid.no_attach.clear();
        grid.no_attach.extend_from_slice(no_attach);
        OK
    })
}

/// Copies `TileID.Sets.ForAdvancedCollision.ClosedDoors`, used by `TileCollision`.
pub fn trs_tile_grid_set_closed_door_rules(closed_doors: *const u8, len: i32) -> i32 {
    if crate::ffi_slice::is_bad(closed_doors, len as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if closed_doors.is_null() || len <= 0 {
            return BAD_ARGUMENT;
        }
        let rules = unsafe { crate::ffi_slice::slice(closed_doors, len as usize) };
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_mut() else {
            return BAD_ARGUMENT;
        };
        grid.closed_doors.clear();
        grid.closed_doors.extend_from_slice(rules);
        OK
    })
}

fn line_tile(grid: &Grid, x: i32, y: i32) -> Option<TileRecord> {
    if x < 0 || y < 0 || x as usize >= grid.width || y as usize >= grid.height {
        return None;
    }
    let tile = grid.records[x as usize * grid.height + y as usize];
    (tile.present != 0).then_some(tile)
}

fn line_blocking(grid: &Grid, tile: TileRecord) -> Option<bool> {
    let ty = tile.tile_type as usize;
    Some(
        tile.s_header & 0x40 == 0
            && tile.s_header & 0x20 != 0
            && *grid.solid.get(ty)? != 0
            && *grid.solid_top.get(ty)? == 0,
    )
}

fn line_full_blocking(grid: &Grid, tile: TileRecord) -> Option<bool> {
    Some(line_blocking(grid, tile)? && tile.s_header & 0x7000 == 0 && tile.s_header & 0x400 == 0)
}

fn clamp_hit_coordinate(value: i32, maximum: i32, bottom_margin: i32) -> i32 {
    if value <= 1 {
        1
    } else if value >= maximum - bottom_margin {
        maximum - bottom_margin
    } else {
        value
    }
}

/// Exact tile walk used by the integer `Collision.CanHit` overload.
fn can_hit(
    grid: &Grid,
    position1_x: i32,
    position1_y: i32,
    width1: i32,
    height1: i32,
    position2_x: i32,
    position2_y: i32,
    width2: i32,
    height2: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<bool, i32> {
    if max_tiles_x <= 2
        || max_tiles_y <= 41
        || max_tiles_x as usize > grid.width
        || max_tiles_y as usize > grid.height
        || grid.solid.is_empty()
        || grid.solid.len() != grid.solid_top.len()
    {
        return Err(BAD_ARGUMENT);
    }
    let mut x = clamp_hit_coordinate(position1_x.wrapping_add(width1 / 2) / 16, max_tiles_x, 0);
    let mut y = clamp_hit_coordinate(position1_y.wrapping_add(height1 / 2) / 16, max_tiles_y, 40);
    let target_x = clamp_hit_coordinate(position2_x.wrapping_add(width2 / 2) / 16, max_tiles_x, 0);
    let target_y =
        clamp_hit_coordinate(position2_y.wrapping_add(height2 / 2) / 16, max_tiles_y, 40);
    loop {
        let dx = (x - target_x).abs();
        let dy = (y - target_y).abs();
        if x == target_x && y == target_y {
            return Ok(true);
        }
        if dx > dy {
            x += if x >= target_x { -1 } else { 1 };
            let Some(above) = line_tile(grid, x, y - 1) else {
                return Ok(false);
            };
            let Some(below) = line_tile(grid, x, y + 1) else {
                return Ok(false);
            };
            let Some(above_blocking) = line_full_blocking(grid, above) else {
                return Ok(false);
            };
            let Some(below_blocking) = line_full_blocking(grid, below) else {
                return Ok(false);
            };
            if above_blocking && below_blocking {
                return Ok(false);
            }
        } else {
            y += if y >= target_y { -1 } else { 1 };
            let Some(left) = line_tile(grid, x - 1, y) else {
                return Ok(false);
            };
            let Some(right) = line_tile(grid, x + 1, y) else {
                return Ok(false);
            };
            let Some(left_blocking) = line_full_blocking(grid, left) else {
                return Ok(false);
            };
            let Some(right_blocking) = line_full_blocking(grid, right) else {
                return Ok(false);
            };
            if left_blocking && right_blocking {
                return Ok(false);
            }
        }
        let Some(tile) = line_tile(grid, x, y) else {
            return Ok(false);
        };
        let Some(blocking) = line_blocking(grid, tile) else {
            return Ok(false);
        };
        if blocking {
            return Ok(false);
        }
    }
}

pub(crate) fn projectile_can_hit(
    position1_x: i32,
    position1_y: i32,
    width1: i32,
    height1: i32,
    position2_x: i32,
    position2_y: i32,
    width2: i32,
    height2: i32,
) -> Result<bool, i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else {
        return Err(BAD_ARGUMENT);
    };
    can_hit(
        grid,
        position1_x,
        position1_y,
        width1,
        height1,
        position2_x,
        position2_y,
        width2,
        height2,
        grid.width as i32,
        grid.height as i32,
    )
}

const MOVEMENT_TILE: i32 = 0;
const MOVEMENT_NO_SLOPE: i32 = 1;

pub(crate) fn tile_collision(
    grid: &Grid,
    mode: i32,
    position_x: f32,
    position_y: f32,
    velocity_x: f32,
    velocity_y: f32,
    width: i32,
    height: i32,
    fall_through: bool,
    fall2: bool,
    grav_dir: i32,
    ignore_doors: bool,
    ignore_aetherium_platforms: bool,
    hoik: bool,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<(f32, f32, bool, bool), i32> {
    if !(MOVEMENT_TILE..=MOVEMENT_NO_SLOPE).contains(&mode)
        || max_tiles_x <= 0
        || max_tiles_y < 40
        || max_tiles_x as usize > grid.width
        || max_tiles_y as usize > grid.height
        || grid.solid.is_empty()
        || grid.solid.len() != grid.solid_top.len()
        || (mode == MOVEMENT_TILE
            && (grid.platforms.len() != grid.solid.len()
                || grid.closed_doors.len() != grid.solid.len()))
    {
        return Err(BAD_ARGUMENT);
    }
    let clamp = |v: i32, lo: i32, hi: i32| v.max(lo).min(hi);
    let start_x = clamp((position_x / 16.0) as i32 - 1, 0, max_tiles_x - 1);
    let end_x = clamp(
        ((position_x + width as f32) / 16.0) as i32 + 2,
        0,
        max_tiles_x - 1,
    );
    let start_y = clamp((position_y / 16.0) as i32 - 1, 0, max_tiles_y - 40);
    let end_y = clamp(
        ((position_y + height as f32) / 16.0) as i32 + 2,
        0,
        max_tiles_y - 40,
    );
    let next_x = position_x + velocity_x;
    let next_y = position_y + velocity_y;
    let mut result_x = velocity_x;
    let mut result_y = velocity_y;
    let mut side_x = -1;
    let mut side_y = -1;
    let mut vertical_x = -1;
    let mut vertical_y = -1;
    let mut nearest_y = ((end_y + 3) * 16) as f32;
    let mut up = false;
    let mut down = false;
    for x in start_x..end_x {
        for y in start_y..end_y {
            let tile = grid.records[x as usize * grid.height + y as usize];
            if tile.present == 0
                || tile.s_header & 0x20 == 0
                || (mode == MOVEMENT_TILE && tile.s_header & 0x40 != 0)
            {
                continue;
            }
            let ty = tile.tile_type as usize;
            let Some(&solid) = grid.solid.get(ty) else {
                return Err(BAD_ARGUMENT);
            };
            let solid_top = grid.solid_top[ty] != 0;
            let mut collides = solid != 0 || (solid_top && tile.frame_y == 0);
            if mode == MOVEMENT_TILE {
                if ignore_doors && grid.closed_doors[ty] != 0 {
                    collides = false;
                }
                if ignore_aetherium_platforms && ty == 19 && tile.frame_y / 18 == 50 {
                    collides = false;
                }
            }
            if !collides {
                continue;
            }
            let tile_x = (x * 16) as f32;
            let mut tile_y = (y * 16) as f32;
            let mut tile_height = 16.0;
            if tile.s_header & 0x400 != 0 {
                tile_y += 8.0;
                tile_height -= 8.0;
            }
            if next_x + width as f32 <= tile_x
                || next_x >= tile_x + 16.0
                || next_y + height as f32 <= tile_y
                || next_y >= tile_y + tile_height
            {
                continue;
            }
            let slope = i32::from((tile.s_header & 0x7000) >> 12);
            let mut top_slope = false;
            if mode == MOVEMENT_TILE {
                let mut skip = false;
                if slope > 2 {
                    if slope == 3 && position_y + velocity_x.abs() >= tile_y && position_x >= tile_x
                    {
                        skip = true;
                    }
                    if slope == 4
                        && position_y + velocity_x.abs() >= tile_y
                        && position_x + width as f32 <= tile_x + 16.0
                    {
                        skip = true;
                    }
                } else if slope > 0 {
                    top_slope = true;
                    if slope == 1
                        && position_y + height as f32 - velocity_x.abs() <= tile_y + tile_height
                        && position_x >= tile_x
                    {
                        skip = true;
                    }
                    if slope == 2
                        && position_y + height as f32 - velocity_x.abs() <= tile_y + tile_height
                        && position_x + width as f32 <= tile_x + 16.0
                    {
                        skip = true;
                    }
                }
                if skip {
                    continue;
                }
            }
            if position_y + height as f32 <= tile_y {
                down = true;
                if ((!solid_top || !fall_through) || !(velocity_y <= 1.0 || fall2))
                    && nearest_y > tile_y
                {
                    vertical_x = x;
                    vertical_y = y;
                    if tile_height < 16.0 {
                        vertical_y += 1;
                    }
                    if vertical_x != side_x && !top_slope {
                        result_y = tile_y - (position_y + height as f32)
                            + if mode == MOVEMENT_TILE && grav_dir == -1 {
                                -0.01
                            } else {
                                0.0
                            };
                        nearest_y = tile_y;
                    }
                }
            } else if position_x + width as f32 <= tile_x && !solid_top {
                let blocked_by_hoik = if mode == MOVEMENT_TILE && hoik && x >= 1 {
                    let neighbor = grid.records[(x - 1) as usize * grid.height + y as usize];
                    let s = if neighbor.present == 0 {
                        0
                    } else {
                        (neighbor.s_header & 0x7000) >> 12
                    };
                    s == 2 || s == 4
                } else {
                    false
                };
                if !blocked_by_hoik {
                    side_x = x;
                    side_y = y;
                    if side_y != vertical_y {
                        result_x = tile_x - (position_x + width as f32);
                    }
                    if vertical_x == side_x {
                        result_y = velocity_y;
                    }
                }
            } else if position_x >= tile_x + 16.0 && !solid_top {
                let blocked_by_hoik = if mode == MOVEMENT_TILE && hoik {
                    let neighbor = grid.records[(x + 1) as usize * grid.height + y as usize];
                    let s = if neighbor.present == 0 {
                        0
                    } else {
                        (neighbor.s_header & 0x7000) >> 12
                    };
                    s == 1 || s == 3
                } else {
                    false
                };
                if !blocked_by_hoik {
                    side_x = x;
                    side_y = y;
                    if side_y != vertical_y {
                        result_x = tile_x + 16.0 - position_x;
                    }
                    if vertical_x == side_x {
                        result_y = velocity_y;
                    }
                }
            } else if position_y >= tile_y + tile_height && !solid_top {
                up = true;
                vertical_x = x;
                vertical_y = y;
                result_y = tile_y + tile_height - position_y
                    + if mode == MOVEMENT_NO_SLOPE || grav_dir == 1 {
                        0.01
                    } else {
                        0.0
                    };
                if vertical_y == side_y {
                    result_x = velocity_x;
                }
            }
        }
    }
    Ok((result_x, result_y, up, down))
}

pub(crate) fn slope_collision(
    grid: &Grid,
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    width: i32,
    height: i32,
    _gravity: f32,
    fall: bool,
    ignore_aetherium: bool,
    max_x: i32,
    max_y: i32,
) -> Result<([f32; 4], bool, bool, bool, bool, bool), i32> {
    if max_x <= 0
        || max_y < 40
        || max_x as usize > grid.width
        || max_y as usize > grid.height
        || grid.solid.is_empty()
        || grid.solid.len() != grid.solid_top.len()
        || grid.solid.len() != grid.platforms.len()
        || grid.closed_doors.len() != grid.solid.len()
    {
        return Err(BAD_ARGUMENT);
    }
    let clamp = |v: i32, lo: i32, hi: i32| v.max(lo).min(hi);
    let x0 = clamp((px / 16.0) as i32 - 1, 0, max_x - 1);
    let x1 = clamp(((px + width as f32) / 16.0) as i32 + 2, 0, max_x - 1);
    let y0 = clamp((py / 16.0) as i32 - 1, 0, max_y - 40);
    let y1 = clamp(((py + height as f32) / 16.0) as i32 + 2, 0, max_y - 40);
    let mut pos_x = px;
    let mut pos_y = py;
    let mut vel_x = vx;
    let mut vel_y = vy;
    let mut low = py;
    let mut high = py;
    let mut bits = [false; 5];
    let mut stair = false;
    let mut stair_fall = false;
    for x in x0..x1 {
        for y in y0..y1 {
            let t = grid.records[x as usize * grid.height + y as usize];
            if t.present == 0 || t.s_header & 0x60 != 0x20 {
                continue;
            }
            let ty = t.tile_type as usize;
            let mut solid = grid.solid[ty] != 0;
            if grid.solid_top[ty] != 0 && t.frame_y == 0 {
                solid = true;
            }
            if ignore_aetherium && ty == 19 && t.frame_y / 18 == 50 {
                solid = false;
            }
            if !solid {
                continue;
            }
            let tx = (x * 16) as f32;
            let mut tyf = (y * 16) as f32;
            let mut th = 16.0;
            if t.s_header & 0x400 != 0 {
                tyf += 8.0;
                th -= 8.0;
            }
            if px + width as f32 <= tx
                || px >= tx + 16.0
                || py + height as f32 <= tyf
                || py >= tyf + th
            {
                continue;
            }
            let platform = grid.platforms[ty] != 0;
            let slope = i32::from((t.s_header & 0x7000) >> 12);
            let mut allowed = true;
            if platform {
                if vy < 0.0 {
                    allowed = false;
                }
                if py + (height as f32) < (y * 16) as f32
                    || py + (height as f32) - (1.0 + vx.abs()) > (y * 16 + 16) as f32
                {
                    allowed = false;
                }
                if ((slope == 1 && vx >= 0.0) || (slope == 2 && vx <= 0.0))
                    && (py + height as f32) / 16.0 - 1.0 == y as f32
                {
                    allowed = false;
                }
            }
            if !allowed {
                continue;
            }
            let drop = fall && platform;
            let base_y = (y * 16) as f32;
            if px + width as f32 <= tx
                || px >= tx + 16.0
                || py + height as f32 <= base_y
                || py >= base_y + 16.0
            {
                continue;
            }
            if slope == 3 || slope == 4 {
                let d = if slope == 3 {
                    px - tx
                } else {
                    tx + 16.0 - (px + width as f32)
                };
                if d >= 0.0 {
                    if py <= base_y + 16.0 - d {
                        let delta = base_y + 16.0 - py - d;
                        if py + delta > high {
                            pos_y = py + delta;
                            high = pos_y;
                            if vel_y < 0.0101 {
                                vel_y = 0.0101;
                            }
                            bits[slope as usize] = true;
                        }
                    }
                } else if py > base_y {
                    let target = base_y + 16.0;
                    if pos_y < target {
                        pos_y = target;
                        if vel_y < 0.0101 {
                            vel_y = 0.0101;
                        }
                    }
                }
            }
            if slope != 1 && slope != 2 {
                continue;
            }
            let d = if slope == 1 {
                px - tx
            } else {
                tx + 16.0 - (px + width as f32)
            };
            if d >= 0.0 {
                if py + (height as f32) < base_y + d {
                    continue;
                }
                let delta = base_y - (py + height as f32) + d;
                if py + delta >= low {
                    continue;
                }
                if drop {
                    stair_fall = true;
                    continue;
                }
                stair = platform;
                pos_y = py + delta;
                low = pos_y;
                if vel_y > 0.0 {
                    vel_y = 0.0;
                }
                bits[slope as usize] = true;
                continue;
            }
            if platform && py + height as f32 - 4.0 - vx.abs() > base_y {
                if drop {
                    stair_fall = true;
                }
                continue;
            }
            let target = base_y - height as f32;
            if pos_y <= target {
                continue;
            }
            if drop {
                stair_fall = true;
                continue;
            }
            stair = platform;
            pos_y = target;
            if vel_y > 0.0 {
                vel_y = 0.0;
            }
        }
    }
    let move_y = pos_y - py;
    let (cx, cy, mut up, down) = tile_collision(
        grid,
        MOVEMENT_TILE,
        px,
        py,
        pos_x - px,
        move_y,
        width,
        height,
        false,
        false,
        1,
        false,
        false,
        true,
        max_x,
        max_y,
    )?;
    if cy > move_y {
        let d = move_y - cy;
        pos_y = py + cy;
        if bits[1] {
            pos_x = px - d;
        }
        if bits[2] {
            pos_x = px + d;
        }
        vel_x = 0.0;
        vel_y = 0.0;
        up = false;
    } else if cy < move_y {
        let d = cy - move_y;
        pos_y = py + cy;
        if bits[3] {
            pos_x = px - d;
        }
        if bits[4] {
            pos_x = px + d;
        }
        vel_x = 0.0;
        vel_y = 0.0;
    }
    let _ = cx;
    Ok((
        [pos_x, pos_y, vel_x, vel_y],
        stair,
        stair_fall,
        false,
        up,
        down,
    ))
}

// Item module (plans/59 ABI 38, step 1b): the native reads of `WorldItem` physics. Every one checks the bounds the item
// sees (`Main.maxTilesX/Y` from the packed input) and returns `Err` when the grid is not installed or does not match.

/// Box entry for gore (plan 69, 7b): `Collision.TileCollision(position, velocity, width, height, fallThrough, fall2,
/// gravDir)` with the defaults of the other optional parameters (`ignoreDoors` and `ignoreAetheriumPlatforms` false,
/// `hoik` true), over the held grid. Returns the new velocity. Unlike the entity wrappers above, it takes the box
/// directly. `Err` when no grid is held.
pub fn tile_collision_box(
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    width: i32,
    height: i32,
    fall_through: bool,
    fall2: bool,
    grav_dir: i32,
    max_x: i32,
    max_y: i32,
) -> Result<(f32, f32), i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return Err(BAD_ARGUMENT) };
    let (x, y, _, _) = tile_collision(grid, MOVEMENT_TILE, px, py, vx, vy, width, height, fall_through, fall2, grav_dir, false, false, true, max_x, max_y)?;
    Ok((x, y))
}

/// Box entry for gore (plan 69, 7b): `Collision.SlopeCollision(position, velocity, width, height, gravity, fall)` with
/// `ignoreAetheriumPlatforms` false, over the held grid. Returns `(x, y, vx, vy)` (vanilla's `Vector4`, position then
/// velocity). `Err` when no grid is held.
pub fn slope_collision_box(
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    width: i32,
    height: i32,
    gravity: f32,
    fall: bool,
    max_x: i32,
    max_y: i32,
) -> Result<[f32; 4], i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return Err(BAD_ARGUMENT) };
    let (out, ..) = slope_collision(grid, px, py, vx, vy, width, height, gravity, fall, false, max_x, max_y)?;
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) static TEST_GRID_LOCK: Mutex<()> = Mutex::new(());

    fn collision_grid() -> Grid {
        let mut records = vec![TileRecord::default(); 8 * 48];
        records[3 * 48 + 4] = TileRecord {
            tile_type: 1,
            s_header: 0x20,
            present: 1,
            ..TileRecord::default()
        };
        Grid {
            width: 8,
            height: 48,
            records,
            solid: vec![0, 1, 1],
            solid_top: vec![0, 0, 1],
            platforms: vec![0, 0, 0],
            no_attach: vec![0, 0, 0],
            closed_doors: vec![0, 0, 0],
            wall_house: vec![0; 4],
            conveyor_direction: vec![0; 3],
            ignored_by_npc_step_up: vec![0; 3],
            touch_damage_bleeding: vec![0; 3],
            suffocate: vec![0; 3],
            touch_damage_immediate: vec![0; 3],
            touch_damage_hot: vec![0; 3],
            platform_frame_width: 18,
            alias_root: BTreeMap::new(),
            alias_groups: BTreeMap::new(),
            dirty: BTreeMap::new(),
        }
    }

    fn line_grid() -> Grid {
        let width = 12;
        let height = 60;
        Grid {
            width,
            height,
            records: vec![
                TileRecord {
                    present: 1,
                    ..Default::default()
                };
                width * height
            ],
            solid: vec![0, 1, 1],
            solid_top: vec![0, 0, 1],
            platforms: vec![0; 3],
            no_attach: vec![0; 3],
            closed_doors: vec![0; 3],
            wall_house: vec![0; 4],
            conveyor_direction: vec![0; 3],
            ignored_by_npc_step_up: vec![0; 3],
            touch_damage_bleeding: vec![0; 3],
            suffocate: vec![0; 3],
            touch_damage_immediate: vec![0; 3],
            touch_damage_hot: vec![0; 3],
            platform_frame_width: 18,
            alias_root: BTreeMap::new(),
            alias_groups: BTreeMap::new(),
            dirty: BTreeMap::new(),
        }
    }

    fn set_line_tile(grid: &mut Grid, x: usize, y: usize, tile_type: u16, header: u16) {
        grid.records[x * grid.height + y] = TileRecord {
            tile_type,
            s_header: header,
            present: 1,
            ..Default::default()
        };
    }

    #[test]
    fn can_hit_walks_clear_lines_and_observes_core_tile_filters() {
        let mut grid = line_grid();
        let args = (3 * 16, 10 * 16, 0, 0, 8 * 16, 10 * 16, 0, 0);
        assert_eq!(
            can_hit(&grid, args.0, args.1, args.2, args.3, args.4, args.5, args.6, args.7, 12, 60),
            Ok(true)
        );
        assert_eq!(
            can_hit(&grid, args.0, args.1, 0, 0, args.0, args.1, 0, 0, 12, 60),
            Ok(true)
        );

        set_line_tile(&mut grid, 5, 10, 1, 0x20);
        assert_eq!(
            can_hit(&grid, args.0, args.1, args.2, args.3, args.4, args.5, args.6, args.7, 12, 60),
            Ok(false)
        );
        set_line_tile(&mut grid, 5, 10, 1, 0x60);
        assert_eq!(
            can_hit(&grid, args.0, args.1, args.2, args.3, args.4, args.5, args.6, args.7, 12, 60),
            Ok(true)
        );
        set_line_tile(&mut grid, 5, 10, 2, 0x20);
        assert_eq!(
            can_hit(&grid, args.0, args.1, args.2, args.3, args.4, args.5, args.6, args.7, 12, 60),
            Ok(true)
        );
        grid.records[5 * grid.height + 10].present = 0;
        assert_eq!(
            can_hit(&grid, args.0, args.1, args.2, args.3, args.4, args.5, args.6, args.7, 12, 60),
            Ok(false)
        );
    }

    #[test]
    fn can_hit_pair_guard_only_rejects_two_full_neighbor_blocks() {
        let mut grid = line_grid();
        set_line_tile(&mut grid, 5, 9, 1, 0x20);
        set_line_tile(&mut grid, 5, 11, 1, 0x20);
        assert_eq!(
            can_hit(&grid, 3 * 16, 10 * 16, 0, 0, 8 * 16, 10 * 16, 0, 0, 12, 60),
            Ok(false)
        );
        grid.records[5 * grid.height + 9].s_header |= 0x400;
        assert_eq!(
            can_hit(&grid, 3 * 16, 10 * 16, 0, 0, 8 * 16, 10 * 16, 0, 0, 12, 60),
            Ok(true)
        );
        grid.records[5 * grid.height + 9].s_header = 0x20 | (1 << 12);
        assert_eq!(
            can_hit(&grid, 3 * 16, 10 * 16, 0, 0, 8 * 16, 10 * 16, 0, 0, 12, 60),
            Ok(true)
        );
    }

    #[test]
    fn tile_collision_covers_floor_wall_ceiling_and_no_slope_offsets() {
        let mut grid = collision_grid();
        grid.records[3 * 48 + 4] = TileRecord::default();
        grid.records[3 * 48 + 4] = TileRecord {
            tile_type: 1,
            s_header: 0x20,
            present: 1,
            ..Default::default()
        };
        assert_eq!(
            tile_collision(
                &grid,
                MOVEMENT_TILE,
                48.0,
                32.0,
                0.0,
                20.0,
                16,
                16,
                false,
                false,
                1,
                false,
                false,
                true,
                8,
                48
            ),
            Ok((0.0, 16.0, false, true))
        );
        assert_eq!(
            tile_collision(
                &grid,
                MOVEMENT_TILE,
                16.0,
                64.0,
                20.0,
                0.0,
                16,
                16,
                false,
                false,
                1,
                false,
                false,
                true,
                8,
                48
            ),
            Ok((16.0, 0.0, false, false))
        );
        assert_eq!(
            tile_collision(
                &grid,
                MOVEMENT_TILE,
                48.0,
                81.0,
                0.0,
                -10.0,
                16,
                16,
                false,
                false,
                1,
                false,
                false,
                true,
                8,
                48
            ),
            Ok((0.0, -0.99, true, false))
        );
        assert_eq!(
            tile_collision(
                &grid,
                MOVEMENT_NO_SLOPE,
                48.0,
                81.0,
                0.0,
                -10.0,
                16,
                16,
                false,
                false,
                1,
                false,
                false,
                false,
                8,
                48
            ),
            Ok((0.0, -0.99, true, false))
        );
    }

}

/// The gore box wrappers (`tile_collision_box`, `slope_collision_box`) over the held grid: each equals the grid function
/// it wraps with the gore defaults, and a falling box stops on a solid floor tile.
#[cfg(test)]
mod box_wrapper_tests {
    use super::tests::TEST_GRID_LOCK;
    use super::*;

    #[test]
    fn box_wrappers_match_the_grid_functions_and_stop_on_a_floor() {
        let _guard = TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut ptr = std::ptr::null_mut();
        assert_eq!(trs_tile_grid_allocate(8, 48, RECORD_SIZE, &mut ptr), OK);
        // One solid floor tile at (3, 4): x 48..64, y 64..80 in world pixels (type 1, active, no slope).
        unsafe {
            *ptr.add(3 * 48 + 4) = TileRecord { tile_type: 1, s_header: 0x20, present: 1, ..TileRecord::default() };
        }
        let solid = [0u8, 1, 0];
        assert_eq!(trs_tile_grid_set_solid_rules(solid.as_ptr(), [0u8, 0, 0].as_ptr(), 3), OK);
        assert_eq!(trs_tile_grid_set_platform_rules(solid.as_ptr(), 3, 18), OK);
        assert_eq!(trs_tile_grid_set_closed_door_rules(solid.as_ptr(), 3), OK);

        // A 16 x 16 box resting just above the floor, falling at 4: the floor stops it.
        let (px, py, vx, vy) = (48.0f32, 48.0f32, 0.0f32, 4.0f32);
        let stopped = tile_collision_box(px, py, vx, vy, 16, 16, false, false, 1, 8, 48).unwrap();
        assert_eq!(stopped, (0.0, 0.0), "a box falling onto the floor loses its downward speed");
        // A box in the air keeps its velocity.
        let free = tile_collision_box(200.0, 48.0, vx, vy, 16, 16, false, false, 1, 8, 48).unwrap();
        assert_eq!(free, (vx, vy));

        // Each wrapper equals the grid function it wraps, with the gore defaults (doors and aetherium platforms off).
        // The grid functions on the same grid (the lock is released before the wrappers take it).
        let cases = [(px, py), (200.0, 48.0), (40.0, 60.0)];
        let direct: Vec<((f32, f32), [f32; 4])> = {
            let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
            let g = lock.as_ref().unwrap();
            cases
                .iter()
                .map(|&(x, y)| {
                    let t = tile_collision(g, MOVEMENT_TILE, x, y, vx, vy, 16, 16, false, false, 1, false, false, true, 8, 48).unwrap();
                    let s = slope_collision(g, x, y, vx, vy, 16, 16, 0.0, false, false, 8, 48).unwrap().0;
                    ((t.0, t.1), s)
                })
                .collect()
        };
        for (&(x, y), (tv, sv)) in cases.iter().zip(direct) {
            assert_eq!(tile_collision_box(x, y, vx, vy, 16, 16, false, false, 1, 8, 48).unwrap(), tv);
            assert_eq!(slope_collision_box(x, y, vx, vy, 16, 16, 0.0, false, 8, 48).unwrap(), sv);
        }
        // A box in the air: the slope entry returns the position and the velocity unchanged.
        assert_eq!(slope_collision_box(200.0, 48.0, vx, vy, 16, 16, 0.0, false, 8, 48).unwrap(), [200.0, 48.0, vx, vy]);
    }
}
