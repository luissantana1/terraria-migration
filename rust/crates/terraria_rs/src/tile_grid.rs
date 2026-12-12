//! Native shadow storage for Terraria's tile grid.
//!
//! C# remains authoritative in this stage. Rust allocates the buffer once, and the rewritten
//! `Tile` setters write through to the stable pointer returned by [`trs_tile_grid_allocate`].
//! The oracle then asks Rust to hash a region and compares that with the C# objects. This proves
//! that the write-through seam is complete before any gameplay reader is moved to native state.

use crate::liquid::{self, Command, Entry, State, Tile, TileStore};
use crate::liquid_bridge::{TrsLiquidCommand, TrsLiquidEntry, TrsLiquidState};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock};

pub const OK: i32 = 0;
pub const BAD_ARGUMENT: i32 = 1;
pub const WRONG_SIZE: i32 = 2;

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

/// One authoritative native-grid change returned to the managed compatibility layer.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileChange {
    pub index: i32,
    pub record: TileRecord,
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LiquidDelta {
    pub x: i32,
    pub y: i32,
    pub liquid: u8,
    pub liquid_type: u8,
    pub reserved: [u8; 2],
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LiquidPumpDelta {
    pub x: i32,
    pub y: i32,
    pub liquid: u8,
    pub liquid_type: u8,
    pub flags: u8,
    pub reserved: u8,
}

/// Packed projection of the fields read by `Collision.EmptyTile` for one player.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmptyTilePlayer {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub active: u8,
    pub dead: u8,
    pub ghost: u8,
    pub reserved: u8,
}

/// Packed projection of the fields read by `Collision.EmptyTile` for one NPC.
/// Flags: bit 0 active.
#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmptyTileNpc {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub flags: u8,
    pub reserved: [u8; 3],
}

const DATA_OFFSETS: [i32; 9] = [0, 2, 4, 5, 7, 8, 9, 10, 12];
pub const DATA_SIZE: i32 = 14;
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
    fn root_for(&self, index: usize) -> usize {
        self.alias_root.get(&index).copied().unwrap_or(index)
    }

    fn members_for(&self, index: usize) -> Vec<usize> {
        let root = self.root_for(index);
        self.alias_groups
            .get(&root)
            .map(|members| members.iter().copied().collect())
            .unwrap_or_else(|| vec![index])
    }

    fn write_native(&mut self, index: usize, record: TileRecord) -> Result<(), i32> {
        if index >= self.records.len() {
            return Err(BAD_ARGUMENT);
        }
        for member in self.members_for(index) {
            self.records[member] = record;
            self.dirty.insert(member, record);
        }
        Ok(())
    }

    fn bind_alias(&mut self, index: usize, canonical: usize) -> Result<(), i32> {
        if index >= self.records.len() || canonical >= self.records.len() {
            return Err(BAD_ARGUMENT);
        }
        let root = self.root_for(canonical);
        if self.alias_root.contains_key(&index) || self.alias_groups.contains_key(&index) {
            return Err(BAD_ARGUMENT);
        }
        let mut members = self.alias_groups.remove(&root).unwrap_or_else(|| {
            let mut value = BTreeSet::new();
            value.insert(root);
            value
        });
        members.insert(index);
        let new_root = *members.iter().next().unwrap();
        let record = self.records[canonical];
        for member in members.iter().copied() {
            self.alias_root.insert(member, new_root);
            self.records[member] = record;
        }
        self.alias_groups.insert(new_root, members);
        Ok(())
    }

    fn unbind_alias(&mut self, index: usize) -> Result<(), i32> {
        if index >= self.records.len() {
            return Err(BAD_ARGUMENT);
        }
        let root = self.root_for(index);
        let Some(mut members) = self.alias_groups.remove(&root) else {
            self.alias_root.remove(&index);
            return Ok(());
        };
        members.remove(&index);
        self.alias_root.remove(&index);
        for member in members.iter().copied() {
            self.alias_root.remove(&member);
        }
        if members.len() > 1 {
            let new_root = *members.iter().next().unwrap();
            for member in members.iter().copied() {
                self.alias_root.insert(member, new_root);
            }
            self.alias_groups.insert(new_root, members);
        }
        Ok(())
    }
}

static GRID: OnceLock<Mutex<Option<Grid>>> = OnceLock::new();

pub(crate) fn grid() -> &'static Mutex<Option<Grid>> {
    GRID.get_or_init(|| Mutex::new(None))
}

pub(crate) fn projectile_tile_presence_wall(x:i32,y:i32)->Result<(u8,u16),i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Ok((0,0))}
    let tile=grid.records[x as usize*grid.height+y as usize];Ok((tile.present,tile.wall))
}

pub(crate) fn projectile_tile_active_type(x:i32,y:i32)->Result<(bool,u16),i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Ok((false,0))}
    let tile=grid.records[x as usize*grid.height+y as usize];Ok((tile.present!=0&&tile.s_header&0x20!=0,tile.tile_type))
}

// Grappling-hook view of one cell: (nactive, type, Main.tileSolid[type], halfBrick, frameY). Out of range reads as an
// empty tile, like a null `Main.tile` entry that the hook code replaces with `new Tile()`.
pub(crate) fn projectile_hook_tile(x:i32,y:i32)->Result<(bool,u16,bool,bool,i16),i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Ok((false,0,false,false,0))}
    let tile=grid.records[x as usize*grid.height+y as usize];if tile.present==0{return Ok((false,0,false,false,0))}
    let nactive=tile.s_header&0x20!=0&&tile.s_header&0x40==0;let solid=grid.solid.get(tile.tile_type as usize).copied().unwrap_or(0)!=0;
    Ok((nactive,tile.tile_type,solid,tile.s_header&0x400!=0,tile.frame_y))
}

// `tile.nactive() && Main.tileSolid[type] && !Main.tileSolidTop[type]`; None outside the grid (pristine would throw).
pub(crate) fn projectile_tile_solid_not_top(x:i32,y:i32)->Result<Option<bool>,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Ok(None)}
    let tile=grid.records[x as usize*grid.height+y as usize];if tile.present==0{return Ok(None)}
    let nactive=tile.s_header&0x20!=0&&tile.s_header&0x40==0;let t=tile.tile_type as usize;
    Ok(Some(nactive&&grid.solid.get(t).copied().unwrap_or(0)!=0&&grid.solid_top.get(t).copied().unwrap_or(0)==0))
}

// One cell as (active, type, slope), or None outside the grid (pristine's null `Main.tile` entry).
pub(crate) fn projectile_tile_cell(x:i32,y:i32)->Result<Option<(bool,u16,u8)>,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Ok(None)}
    let tile=grid.records[x as usize*grid.height+y as usize];if tile.present==0{return Ok(None)}
    Ok(Some((tile.s_header&0x20!=0,tile.tile_type,((tile.s_header&0x7000)>>12)as u8)))
}

// ABI 26 CutTiles: one cell as (active, type, wall, frameX), or None outside the grid or for a null `Main.tile` entry.
pub(crate) fn projectile_cut_cell(x:i32,y:i32)->Result<Option<(bool,u16,u16,i16)>,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Ok(None)}
    let tile=grid.records[x as usize*grid.height+y as usize];if tile.present==0{return Ok(None)}
    Ok(Some((tile.s_header&0x20!=0,tile.tile_type,tile.wall,tile.frame_x)))
}

// One cell for WorldGen.InAPlaceWithWind: (present, liquid, wall). Out of range reads as absent.
pub(crate) fn projectile_wind_cell(x:i32,y:i32)->Result<(bool,u8,u16),i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Ok((false,0,0))}
    let tile=grid.records[x as usize*grid.height+y as usize];Ok((tile.present!=0,tile.liquid,tile.wall))
}

pub(crate) fn projectile_tile_liquid(x:i32,y:i32)->Result<(bool,u8,u8),i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Ok((false,0,0))}
    let tile=grid.records[x as usize*grid.height+y as usize];Ok((tile.present!=0,tile.liquid,(tile.b_header>>5)&3))
}

// P27 fishing: one cell of a pond scan as (liquid, liquidType, WorldGen.SolidTile), or None outside the grid or for a null
// `Main.tile` entry. SolidTile is only evaluated when the cell holds liquid (pristine's `&&` order).
pub(crate) fn projectile_fishing_cell(x:i32,y:i32)->Result<Option<(u8,u8,bool)>,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Ok(None)}
    let tile=grid.records[x as usize*grid.height+y as usize];if tile.present==0{return Ok(None)}
    let solid=if tile.liquid>0{worldgen_solid_tile(grid,WG_SOLID_TILE,x,y,false,grid.width as i32,grid.height as i32)?}else{false};
    Ok(Some((tile.liquid,(tile.b_header>>5)&3,solid)))
}
// WorldGen.SolidTile(x, y) on the native grid.
pub(crate) fn projectile_worldgen_solid_tile(x:i32,y:i32)->Result<bool,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    worldgen_solid_tile(grid,WG_SOLID_TILE,x,y,false,grid.width as i32,grid.height as i32)
}
// P27-010: any WorldGen.SolidTile* predicate (WG_SOLID_TILE_*) on the native grid, world-sized.
pub(crate) fn projectile_worldgen_solid(predicate:i32,x:i32,y:i32)->Result<bool,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    worldgen_solid_tile(grid,predicate,x,y,false,grid.width as i32,grid.height as i32)
}
// A present tile that is active (or nactive), solid, not solid-top, and not the given type.
pub(crate) fn projectile_tile_solid_block(x:i32,y:i32,nactive:bool,except:u16)->Result<bool,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Err(-5)}
    let tile=grid.records[x as usize*grid.height+y as usize];if tile.present==0{return Ok(false)}
    let on=tile.s_header&0x20!=0&&(!nactive||tile.s_header&0x40==0);let t=tile.tile_type as usize;
    Ok(on&&tile.tile_type!=except&&grid.solid.get(t).copied().unwrap_or(0)!=0&&grid.solid_top.get(t).copied().unwrap_or(0)==0)
}

// Main.tile[x, y] (throwing outside the grid): (present, active, inActive, halfBrick, slope, TileID.Sets.Platforms[type]).
pub(crate) fn projectile_tile_bits(x:i32,y:i32)->Result<(bool,bool,bool,bool,i32,bool),i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Err(-5)}let tile=grid.records[x as usize*grid.height+y as usize];
    if tile.present==0{return Ok((false,false,false,false,0,false))}
    Ok((true,tile.s_header&0x20!=0,tile.s_header&0x40!=0,tile.s_header&0x400!=0,((tile.s_header&0x7000)>>12)as i32,grid.platforms.get(tile.tile_type as usize).copied().unwrap_or(0)!=0))
}
// P27 golf (BallCollision / GolfHelper): one cell, or None outside the grid or for a null `Main.tile` entry.
#[derive(Clone,Copy,Debug,Default)]
pub(crate) struct GolfCell{pub(crate) active:bool,pub(crate) nactive:bool,pub(crate) tile_type:u16,pub(crate) slope:u8,pub(crate) half:bool,pub(crate) frame_y:i16,pub(crate) liquid:u8,pub(crate) liquid_type:u8,pub(crate) solid:bool,pub(crate) solid_top:bool}
pub(crate) fn projectile_golf_cell(x:i32,y:i32)->Result<Option<GolfCell>,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Ok(None)}
    let tile=grid.records[x as usize*grid.height+y as usize];if tile.present==0{return Ok(None)}let t=tile.tile_type as usize;
    Ok(Some(GolfCell{active:tile.s_header&0x20!=0,nactive:tile.s_header&0x60==0x20,tile_type:tile.tile_type,slope:((tile.s_header&0x7000)>>12)as u8,half:tile.s_header&0x400!=0,frame_y:tile.frame_y,
        liquid:tile.liquid,liquid_type:(tile.b_header>>5)&3,solid:grid.solid.get(t).copied().unwrap_or(0)!=0,solid_top:grid.solid_top.get(t).copied().unwrap_or(0)!=0}))
}
// Collision.IsWorldPointSolid(point, treatPlatformsAsNonSolid) on the native grid.
pub(crate) fn projectile_world_point_solid(x:f32,y:f32,platforms_open:bool,max_tiles_x:i32,max_tiles_y:i32)->Result<bool,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    is_world_point_solid(grid,x,y,platforms_open,max_tiles_x,max_tiles_y,grid.solid.len()as i32)
}
// Framing.GetTileSafely(x, y).blockType(): 1 half brick, slope + 1 for slopes, 0 otherwise (absent or out of range too).
pub(crate) fn projectile_tile_block_type(x:i32,y:i32)->Result<i32,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Ok(0)}let tile=grid.records[x as usize*grid.height+y as usize];if tile.present==0{return Ok(0)}
    if tile.s_header&0x400!=0{return Ok(1)}let slope=((tile.s_header&0x7000)>>12)as i32;Ok(if slope>0{slope+1}else{0})
}
// Collision.WalkDownSlope on the native grid: (position, velocity).
pub(crate) fn projectile_walk_down_slope(px:f32,py:f32,vx:f32,vy:f32,width:i32,height:i32,gravity:f32,max_x:i32,max_y:i32)->Result<(f32,f32,f32,f32),i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};walk_down_slope(grid,px,py,vx,vy,width,height,gravity,max_x,max_y)
}
pub(crate) fn projectile_full_solid_at(x: i32, y: i32) -> Result<bool, i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else {
        return Err(BAD_ARGUMENT);
    };
    if x < 0 || y < 0 || x as usize >= grid.width || y as usize >= grid.height {
        return Ok(false);
    }
    let tile = grid.records[x as usize * grid.height + y as usize];
    if tile.present == 0 {
        return Ok(false);
    }
    let Some(&solid) = grid.solid.get(tile.tile_type as usize) else {
        return Ok(false);
    };
    let Some(&solid_top) = grid.solid_top.get(tile.tile_type as usize) else {
        return Ok(false);
    };
    let active = tile.s_header & 0x20 != 0;
    let inactive = tile.s_header & 0x40 != 0;
    let half_brick = tile.s_header & 0x400 != 0;
    let slope = (tile.s_header & 0x7000) >> 12;
    Ok(active && !inactive && solid != 0 && solid_top == 0 && !half_brick && slope == 0)
}

/// Reproduces the vertical solid-tile searches used when a lightning-aura sentry
/// first expands its hit box.  The returned tuple is `(center_y, height)`; `None`
/// means the 500-tile downward search did not find a supporting tile.
pub(crate) fn projectile_lightning_aura_bounds(
    center_x: f32,
    center_y: f32,
    maximum_height_tiles: i32,
) -> Result<Option<(f32, i32)>, i32> {
    if maximum_height_tiles <= 0 {
        return Err(BAD_ARGUMENT);
    }
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return Err(BAD_ARGUMENT) };
    let origin_x = (center_x as i32) / 16;
    let origin_y = (center_y as i32) / 16;
    let solid = |x: i32, y: i32| -> bool {
        if x < 0 || y < 0 || x as usize >= grid.width || y as usize >= grid.height {
            return false;
        }
        let tile = grid.records[x as usize * grid.height + y as usize];
        if tile.present == 0 || tile.s_header & 0x20 == 0 || tile.s_header & 0x40 != 0 {
            return false;
        }
        grid.solid.get(tile.tile_type as usize).copied().unwrap_or(0) != 0
    };
    let mut floor_y = None;
    for offset in 0..500 {
        let y = origin_y + offset;
        if solid(origin_x, y) {
            floor_y = Some(y);
            break;
        }
    }
    let Some(floor_y) = floor_y else { return Ok(None) };
    let mut ceiling_y = None;
    for offset in 0..maximum_height_tiles {
        let y = floor_y - 1 - offset;
        if solid(origin_x, y) {
            ceiling_y = Some(y);
            break;
        }
    }
    let ceiling_y = ceiling_y.unwrap_or(origin_y - maximum_height_tiles - 1);
    let floor = grid.records[origin_x as usize * grid.height + floor_y as usize];
    let half_brick_offset = if floor.s_header & 0x400 != 0 { 8.0 } else { 0.0 };
    let new_center_y = floor_y as f32 * 16.0 + half_brick_offset;
    let raw_height = (new_center_y - ceiling_y as f32 * 16.0) as i32;
    let height = raw_height
        .min(maximum_height_tiles * 16)
        .max(if maximum_height_tiles == 14 { 8 * 16 } else { 4 * 16 })
        * 2;
    Ok(Some((new_center_y, height)))
}

fn projectile_type385_spawn_tile_in(grid: &Grid, center_x: f32, center_y: f32) -> Result<(i32, i32), i32> {
    if grid.width < 21 || grid.height < 121 || !center_x.is_finite() || !center_y.is_finite() {
        return Err(BAD_ARGUMENT);
    }
    let max_x = grid.width as i32;
    let max_y = grid.height as i32;
    let x = ((center_x / 16.0) as i32).clamp(10, max_x - 10);
    let start_y = ((center_y / 16.0) as i32).clamp(10, max_y - 110);
    let mut result_y = start_y + 15;
    for y in start_y..start_y + 100 {
        let tile = grid.records[x as usize * grid.height + y as usize];
        if tile.present == 0 || tile.s_header & 0x20 == 0 {
            continue;
        }
        let solid = grid.solid.get(tile.tile_type as usize).copied().unwrap_or(0) != 0;
        if solid || tile.liquid != 0 {
            result_y = y;
            break;
        }
    }
    Ok((x, result_y))
}

pub(crate) fn projectile_type385_spawn_tile(center_x: f32, center_y: f32) -> Result<(i32, i32), i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else {
        return Err(BAD_ARGUMENT);
    };
    projectile_type385_spawn_tile_in(grid, center_x, center_y)
}

fn rectangles_intersect(
    left_x: i32,
    left_y: i32,
    left_width: i32,
    left_height: i32,
    right_x: i32,
    right_y: i32,
    right_width: i32,
    right_height: i32,
) -> bool {
    right_x < left_x.wrapping_add(left_width)
        && left_x < right_x.wrapping_add(right_width)
        && right_y < left_y.wrapping_add(left_height)
        && left_y < right_y.wrapping_add(right_height)
}

pub(crate) fn empty_tile(
    grid: &Grid,
    x: i32,
    y: i32,
    ignore_tiles: bool,
    players: &[EmptyTilePlayer],
    npcs: &[EmptyTileNpc],
) -> Result<bool, i32> {
    if x < 0 || y < 0 || x as usize >= grid.width || y as usize >= grid.height {
        return Err(BAD_ARGUMENT);
    }
    let tile = grid.records[x as usize * grid.height + y as usize];
    if tile.present == 0 {
        return Err(BAD_ARGUMENT);
    }
    if !ignore_tiles && tile.s_header & 0x20 != 0 {
        return Ok(false);
    }
    let tile_x = x.wrapping_mul(16);
    let tile_y = y.wrapping_mul(16);
    for player in players.iter().copied() {
        if player.active != 0
            && player.dead == 0
            && player.ghost == 0
            && rectangles_intersect(
                tile_x,
                tile_y,
                16,
                16,
                player.x,
                player.y,
                player.width,
                player.height,
            )
        {
            return Ok(false);
        }
    }
    for npc in npcs.iter().copied() {
        if npc.flags & 1 != 0
            && rectangles_intersect(tile_x, tile_y, 16, 16, npc.x, npc.y, npc.width, npc.height)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Native implementation of `Collision.EmptyTile`. Entity arrays retain their original order and
/// include the state flags so Rust owns the filtering as well as rectangle intersection.
#[no_mangle]
pub extern "C" fn trs_empty_tile(
    x: i32,
    y: i32,
    ignore_tiles: i32,
    players: *const EmptyTilePlayer,
    player_count: i32,
    npcs: *const EmptyTileNpc,
    npc_count: i32,
    out_result: *mut i32,
) -> i32 {
    if crate::ffi_slice::is_bad(players, player_count as i32) { return BAD_ARGUMENT; }
    if crate::ffi_slice::is_bad(npcs, npc_count as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if out_result.is_null()
            || (ignore_tiles != 0 && ignore_tiles != 1)
            || player_count < 0
            || npc_count < 0
            || (player_count > 0 && players.is_null())
            || (npc_count > 0 && npcs.is_null())
        {
            return BAD_ARGUMENT;
        }
        let players = if player_count == 0 {
            &[]
        } else {
            unsafe { crate::ffi_slice::slice(players, player_count as usize) }
        };
        let npcs = if npc_count == 0 {
            &[]
        } else {
            unsafe { crate::ffi_slice::slice(npcs, npc_count as usize) }
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match empty_tile(grid, x, y, ignore_tiles != 0, players, npcs) {
            Ok(result) => {
                unsafe { *out_result = i32::from(result) };
                OK
            }
            Err(status) => status,
        }
    })
}

/// Reports the packed offsets of the nine C# data fields and the data size (14 bytes).
#[no_mangle]
pub extern "C" fn trs_tile_layout(out: *mut i32, cap: i32) -> i32 {
    if out.is_null() || cap < DATA_OFFSETS.len() as i32 {
        return -1;
    }
    for (i, offset) in DATA_OFFSETS.iter().enumerate() {
        unsafe { *out.add(i) = *offset };
    }
    DATA_SIZE
}

/// Allocates or clears the Rust-owned grid and returns a stable pointer to its first record.
/// The vector is never resized while C# holds this pointer.
#[no_mangle]
pub extern "C" fn trs_tile_grid_allocate(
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
            records: vec![TileRecord::default(); len],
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

/// Registers that `index` and `canonical` are references to the same managed Tile object.
#[no_mangle]
pub extern "C" fn trs_tile_grid_bind_alias(index: i32, canonical: i32) -> i32 {
    crate::guard(|| {
        if index < 0 || canonical < 0 || index == canonical {
            return BAD_ARGUMENT;
        }
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_mut() else {
            return BAD_ARGUMENT;
        };
        match grid.bind_alias(index as usize, canonical as usize) {
            Ok(()) => OK,
            Err(status) => status,
        }
    })
}

/// Detaches one slot from its alias group without changing its current record.
#[no_mangle]
pub extern "C" fn trs_tile_grid_unbind_alias(index: i32) -> i32 {
    crate::guard(|| {
        if index < 0 {
            return BAD_ARGUMENT;
        }
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_mut() else {
            return BAD_ARGUMENT;
        };
        match grid.unbind_alias(index as usize) {
            Ok(()) => OK,
            Err(status) => status,
        }
    })
}

/// Transactionally replaces a native record and every aliased copy. This is also the controlled
/// injection surface used by the ownership laboratory.
#[no_mangle]
pub extern "C" fn trs_tile_grid_native_write(index: i32, record: *const TileRecord) -> i32 {
    crate::guard(|| {
        if index < 0 || record.is_null() {
            return BAD_ARGUMENT;
        }
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_mut() else {
            return BAD_ARGUMENT;
        };
        match grid.write_native(index as usize, unsafe { *record }) {
            Ok(()) => OK,
            Err(status) => status,
        }
    })
}

/// Drains native changes in deterministic index order. Capacity failure reports the required
/// count and leaves the journal untouched.
#[no_mangle]
pub extern "C" fn trs_tile_grid_drain_changes(
    output: *mut TileChange,
    capacity: i32,
    out_count: *mut i32,
) -> i32 {
    if crate::ffi_slice::is_bad(output, capacity as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if capacity < 0 || out_count.is_null() || (capacity > 0 && output.is_null()) {
            return BAD_ARGUMENT;
        }
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_mut() else {
            return BAD_ARGUMENT;
        };
        unsafe { *out_count = grid.dirty.len() as i32 };
        if grid.dirty.len() > capacity as usize {
            return WRONG_SIZE;
        }
        if !grid.dirty.is_empty() {
            let out = unsafe { crate::ffi_slice::slice_mut(output, capacity as usize) };
            for (slot, (&index, &record)) in out.iter_mut().zip(grid.dirty.iter()) {
                *slot = TileChange {
                    index: index as i32,
                    record,
                };
            }
        }
        grid.dirty.clear();
        OK
    })
}

/// Copies the remaining immutable rule tables read by `Collision`.
#[no_mangle]
pub extern "C" fn trs_tile_grid_set_collision_completion_rules(
    conveyor: *const i8,
    ignored_step: *const u8,
    bleeding: *const u8,
    suffocate: *const u8,
    immediate: *const i32,
    hot: *const u8,
    len: i32,
) -> i32 {
    if crate::ffi_slice::is_bad(conveyor, len) { return BAD_ARGUMENT; }
    if crate::ffi_slice::is_bad(ignored_step, len) { return BAD_ARGUMENT; }
    if crate::ffi_slice::is_bad(bleeding, len) { return BAD_ARGUMENT; }
    if crate::ffi_slice::is_bad(suffocate, len) { return BAD_ARGUMENT; }
    if crate::ffi_slice::is_bad(immediate, len) { return BAD_ARGUMENT; }
    if crate::ffi_slice::is_bad(hot, len) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if len <= 0
            || conveyor.is_null()
            || ignored_step.is_null()
            || bleeding.is_null()
            || suffocate.is_null()
            || immediate.is_null()
            || hot.is_null()
        {
            return BAD_ARGUMENT;
        }
        let n = len as usize;
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_mut() else {
            return BAD_ARGUMENT;
        };
        g.conveyor_direction = unsafe { crate::ffi_slice::slice(conveyor, n) }.to_vec();
        g.ignored_by_npc_step_up = unsafe { crate::ffi_slice::slice(ignored_step, n) }.to_vec();
        g.touch_damage_bleeding = unsafe { crate::ffi_slice::slice(bleeding, n) }.to_vec();
        g.suffocate = unsafe { crate::ffi_slice::slice(suffocate, n) }.to_vec();
        g.touch_damage_immediate = unsafe { crate::ffi_slice::slice(immediate, n) }.to_vec();
        g.touch_damage_hot = unsafe { crate::ffi_slice::slice(hot, n) }.to_vec();
        OK
    })
}

/// Copies Terraria's type-indexed collision rules once. They are immutable during gameplay, but
/// live outside each Tile record and therefore have to cross the boundary separately.
#[no_mangle]
pub extern "C" fn trs_tile_grid_set_solid_rules(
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
#[no_mangle]
pub extern "C" fn trs_tile_grid_set_platform_rules(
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
#[no_mangle]
pub extern "C" fn trs_tile_grid_set_no_attach_rules(no_attach: *const u8, len: i32) -> i32 {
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
#[no_mangle]
pub extern "C" fn trs_tile_grid_set_closed_door_rules(closed_doors: *const u8, len: i32) -> i32 {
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

/// Copies Terraria's immutable `Main.wallHouse` classification for wall-line queries.
#[no_mangle]
pub extern "C" fn trs_tile_grid_set_wall_house_rules(wall_house: *const u8, len: i32) -> i32 {
    if crate::ffi_slice::is_bad(wall_house, len as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if wall_house.is_null() || len <= 0 {
            return BAD_ARGUMENT;
        }
        let rules = unsafe { crate::ffi_slice::slice(wall_house, len as usize) };
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_mut() else {
            return BAD_ARGUMENT;
        };
        grid.wall_house.clear();
        grid.wall_house.extend_from_slice(rules);
        OK
    })
}

fn platform_proper_top_frame(frame_x: i16, frame_width: i32) -> bool {
    let frame = i32::from(frame_x) / frame_width;
    (0..=7).contains(&frame) || (12..=16).contains(&frame) || (25..=26).contains(&frame)
}

const WG_SOLID_TILE: i32 = 0;
const WG_SOLID_TILE_2: i32 = 1;
pub(crate) const WG_SOLID_TILE_3: i32 = 2;
const WG_SOLID_TILE_NO_PLATFORMS: i32 = 3;
const WG_SOLID_TILE_NO_ATTACH: i32 = 4;
pub(crate) const WG_SOLID_TILE_ALLOW_BOTTOM_SLOPE: i32 = 5;
const WG_SOLID_TILE_ALLOW_PLATFORM_TOP_FRAME: i32 = 6;
const WG_SOLID_TILE_ALLOW_TOP_SLOPE: i32 = 7;
const WG_SOLID_TILE_ALLOW_LEFT_SLOPE: i32 = 8;
const WG_SOLID_TILE_ALLOW_RIGHT_SLOPE: i32 = 9;

pub(crate) fn worldgen_solid_tile(
    grid: &Grid,
    predicate: i32,
    x: i32,
    y: i32,
    no_doors: bool,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<bool, i32> {
    if !(WG_SOLID_TILE..=WG_SOLID_TILE_ALLOW_RIGHT_SLOPE).contains(&predicate)
        || max_tiles_x <= 0
        || max_tiles_y <= 0
        || max_tiles_x as usize > grid.width
        || max_tiles_y as usize > grid.height
        || grid.solid.is_empty()
        || grid.solid.len() != grid.solid_top.len()
        || grid.solid.len() != grid.platforms.len()
        || grid.solid.len() != grid.no_attach.len()
        || grid.platform_frame_width <= 0
    {
        return Err(BAD_ARGUMENT);
    }

    let in_world = x >= 0 && x < max_tiles_x && y >= 0 && y < max_tiles_y;
    if !in_world {
        return Ok(matches!(
            predicate,
            WG_SOLID_TILE_NO_PLATFORMS
                | WG_SOLID_TILE_ALLOW_BOTTOM_SLOPE
                | WG_SOLID_TILE_ALLOW_PLATFORM_TOP_FRAME
        ));
    }
    if predicate == WG_SOLID_TILE_3
        && (x < 1 || x >= max_tiles_x - 1 || y < 1 || y >= max_tiles_y - 1)
    {
        return Ok(false);
    }

    let tile = grid.records[x as usize * grid.height + y as usize];
    if tile.present == 0 {
        return Ok(predicate != WG_SOLID_TILE_3);
    }
    let tile_type = tile.tile_type as usize;
    let Some(&solid) = grid.solid.get(tile_type) else {
        return if predicate == WG_SOLID_TILE_3 {
            Err(BAD_ARGUMENT)
        } else {
            Ok(false)
        };
    };
    let solid_top = grid.solid_top[tile_type] != 0;
    let platform = grid.platforms[tile_type] != 0;
    let no_attach = grid.no_attach[tile_type] != 0;
    let active = tile.s_header & 0x20 != 0;
    let inactive = tile.s_header & 0x40 != 0;
    let half_brick = tile.s_header & 0x400 != 0;
    let slope = (tile.s_header & 0x7000) >> 12;
    let top_slope = slope == 1 || slope == 2;
    let bottom_slope = slope == 3 || slope == 4;
    let left_slope = slope == 2 || slope == 4;
    let right_slope = slope == 1 || slope == 3;
    let proper_top_frame = platform_proper_top_frame(tile.frame_x, grid.platform_frame_width);

    Ok(match predicate {
        WG_SOLID_TILE => {
            active
                && !inactive
                && solid != 0
                && !solid_top
                && !half_brick
                && slope == 0
                && !(no_doors && tile_type == 10)
        }
        WG_SOLID_TILE_2 => {
            active
                && solid != 0
                && ((platform && (half_brick || top_slope)) || slope == 0)
                && !half_brick
                && !inactive
        }
        WG_SOLID_TILE_3 => active && !inactive && solid != 0 && !solid_top,
        WG_SOLID_TILE_NO_PLATFORMS => active && !platform && (solid != 0 || solid_top) && !inactive,
        WG_SOLID_TILE_NO_ATTACH => {
            active && solid != 0 && !no_attach && slope == 0 && !half_brick && !inactive
        }
        WG_SOLID_TILE_ALLOW_BOTTOM_SLOPE => {
            active
                && (solid != 0 || solid_top)
                && (!top_slope || (platform && proper_top_frame))
                && !half_brick
                && !inactive
        }
        WG_SOLID_TILE_ALLOW_PLATFORM_TOP_FRAME => {
            active && (!platform || proper_top_frame) && (solid != 0 || solid_top) && !inactive
        }
        WG_SOLID_TILE_ALLOW_TOP_SLOPE => {
            active
                && (solid != 0 || tile_type == 380)
                && ((!platform && !bottom_slope) || (platform && half_brick))
                && !inactive
        }
        WG_SOLID_TILE_ALLOW_LEFT_SLOPE => {
            active && solid != 0 && !half_brick && !right_slope && !platform && !inactive
        }
        WG_SOLID_TILE_ALLOW_RIGHT_SLOPE => {
            active && solid != 0 && !half_brick && !left_slope && !platform && !inactive
        }
        _ => unreachable!(),
    })
}

/// Native dispatcher for the ten coordinate-based `WorldGen.SolidTile*` predicates.
#[no_mangle]
pub extern "C" fn trs_worldgen_solid_tile(
    predicate: i32,
    x: i32,
    y: i32,
    no_doors: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() || (no_doors != 0 && no_doors != 1) {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match worldgen_solid_tile(
            grid,
            predicate,
            x,
            y,
            no_doors != 0,
            max_tiles_x,
            max_tiles_y,
        ) {
            Ok(result) => {
                unsafe { *out_result = i32::from(result) };
                OK
            }
            Err(status) => status,
        }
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

/// Exact single-precision DDA used by `Collision.CanHitLine`.
fn can_hit_line(
    grid: &Grid,
    position1_x: f32,
    position1_y: f32,
    width1: i32,
    height1: i32,
    position2_x: f32,
    position2_y: f32,
    width2: i32,
    height2: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<bool, i32> {
    if !position1_x.is_finite()
        || !position1_y.is_finite()
        || !position2_x.is_finite()
        || !position2_y.is_finite()
        || max_tiles_x <= 2
        || max_tiles_y <= 41
        || max_tiles_x as usize > grid.width
        || max_tiles_y as usize > grid.height
        || grid.solid.is_empty()
        || grid.solid.len() != grid.solid_top.len()
    {
        return Err(BAD_ARGUMENT);
    }

    let mut x = clamp_hit_coordinate(
        ((position1_x + (width1 / 2) as f32) / 16.0) as i32,
        max_tiles_x,
        0,
    );
    let mut y = clamp_hit_coordinate(
        ((position1_y + (height1 / 2) as f32) / 16.0) as i32,
        max_tiles_y,
        40,
    );
    let target_x = clamp_hit_coordinate(
        ((position2_x + (width2 / 2) as f32) / 16.0) as i32,
        max_tiles_x,
        0,
    );
    let target_y = clamp_hit_coordinate(
        ((position2_y + (height2 / 2) as f32) / 16.0) as i32,
        max_tiles_y,
        40,
    );
    let dx = (x - target_x).abs() as f32;
    let dy = (y - target_y).abs() as f32;
    if dx == 0.0 && dy == 0.0 {
        return Ok(true);
    }
    let mut x_rate = 1.0f32;
    let mut y_rate = 1.0f32;
    if dx == 0.0 || dy == 0.0 {
        if dx == 0.0 {
            x_rate = 0.0;
        }
        if dy == 0.0 {
            y_rate = 0.0;
        }
    } else if dx > dy {
        x_rate = dx / dy;
    } else {
        y_rate = dy / dx;
    }
    let mut x_fraction = 0.0f32;
    let mut y_fraction = 0.0f32;
    let mut mode = if y < target_y { 2 } else { 1 };
    let mut x_left = dx as i32;
    let mut y_left = dy as i32;
    let x_step = (target_x - x).signum();
    let y_step = (target_y - y).signum();
    let mut finished = false;
    let mut finished_exact = false;
    loop {
        match mode {
            2 => {
                x_fraction += x_rate;
                let count = x_fraction as i32;
                x_fraction -= count as f32;
                for _ in 0..count {
                    let Some(above) = line_tile(grid, x, y - 1) else {
                        return Ok(false);
                    };
                    let Some(center) = line_tile(grid, x, y) else {
                        return Ok(false);
                    };
                    let Some(below) = line_tile(grid, x, y + 1) else {
                        return Ok(false);
                    };
                    let Some(above_blocking) = line_blocking(grid, above) else {
                        return Ok(false);
                    };
                    let Some(center_blocking) = line_blocking(grid, center) else {
                        return Ok(false);
                    };
                    let Some(below_blocking) = line_blocking(grid, below) else {
                        return Ok(false);
                    };
                    if above_blocking || center_blocking || below_blocking {
                        return Ok(false);
                    }
                    if x_left == 0 && y_left == 0 {
                        finished = true;
                        break;
                    }
                    x += x_step;
                    x_left -= 1;
                    if x_left == 0 && y_left == 0 && count == 1 {
                        finished_exact = true;
                    }
                }
                if y_left != 0 {
                    mode = 1;
                }
            }
            _ => {
                y_fraction += y_rate;
                let count = y_fraction as i32;
                y_fraction -= count as f32;
                for _ in 0..count {
                    let Some(left) = line_tile(grid, x - 1, y) else {
                        return Ok(false);
                    };
                    let Some(center) = line_tile(grid, x, y) else {
                        return Ok(false);
                    };
                    let Some(right) = line_tile(grid, x + 1, y) else {
                        return Ok(false);
                    };
                    let Some(left_blocking) = line_blocking(grid, left) else {
                        return Ok(false);
                    };
                    let Some(center_blocking) = line_blocking(grid, center) else {
                        return Ok(false);
                    };
                    let Some(right_blocking) = line_blocking(grid, right) else {
                        return Ok(false);
                    };
                    if left_blocking || center_blocking || right_blocking {
                        return Ok(false);
                    }
                    if x_left == 0 && y_left == 0 {
                        finished = true;
                        break;
                    }
                    y += y_step;
                    y_left -= 1;
                    if x_left == 0 && y_left == 0 && count == 1 {
                        finished_exact = true;
                    }
                }
                if x_left != 0 {
                    mode = 2;
                }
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
        if finished || finished_exact {
            return Ok(true);
        }
    }
}

pub(crate) fn projectile_can_hit_line(
    position1_x: f32,
    position1_y: f32,
    width1: i32,
    height1: i32,
    position2_x: f32,
    position2_y: f32,
    width2: i32,
    height2: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<bool, i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else {
        return Err(BAD_ARGUMENT);
    };
    can_hit_line(
        grid,
        position1_x,
        position1_y,
        width1,
        height1,
        position2_x,
        position2_y,
        width2,
        height2,
        max_tiles_x,
        max_tiles_y,
    )
}

#[no_mangle]
pub extern "C" fn trs_can_hit(
    p1x: i32,
    p1y: i32,
    w1: i32,
    h1: i32,
    p2x: i32,
    p2y: i32,
    w2: i32,
    h2: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match can_hit(
            grid,
            p1x,
            p1y,
            w1,
            h1,
            p2x,
            p2y,
            w2,
            h2,
            max_tiles_x,
            max_tiles_y,
        ) {
            Ok(result) => {
                unsafe { *out_result = i32::from(result) };
                OK
            }
            Err(status) => status,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_can_hit_line(
    p1x: f32,
    p1y: f32,
    w1: i32,
    h1: i32,
    p2x: f32,
    p2y: f32,
    w2: i32,
    h2: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match can_hit_line(
            grid,
            p1x,
            p1y,
            w1,
            h1,
            p2x,
            p2y,
            w2,
            h2,
            max_tiles_x,
            max_tiles_y,
        ) {
            Ok(result) => {
                unsafe { *out_result = i32::from(result) };
                OK
            }
            Err(status) => status,
        }
    })
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrsPoint {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrsTileContact {
    pub side: i32,
    pub overlap: i32,
    pub x: i32,
    pub y: i32,
    pub slope: i32,
    pub tile_type: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrsRectangle {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TrsCollisionState {
    pub up: i32,
    pub down: i32,
    pub stair: i32,
    pub stair_fall: i32,
    pub sloping: i32,
}

pub const CALLBACK_TAPE_MISMATCH: i32 = 3;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckTapeEntry {
    pub x: i32,
    pub y: i32,
    /// 0 false, 1 true, 2 callback threw and was caught by `CanHitWithCheck`.
    pub outcome: u8,
    pub reserved: [u8; 3],
}

fn tape_finish(result: bool, cursor: usize, tape: &[CheckTapeEntry]) -> Result<bool, i32> {
    if cursor == tape.len() {
        Ok(result)
    } else {
        Err(CALLBACK_TAPE_MISMATCH)
    }
}

fn can_hit_with_check(
    grid: &Grid,
    p1x: f32,
    p1y: f32,
    w1: i32,
    h1: i32,
    p2x: f32,
    p2y: f32,
    w2: i32,
    h2: i32,
    max_x: i32,
    max_y: i32,
    tape: &[CheckTapeEntry],
) -> Result<bool, i32> {
    if !p1x.is_finite()
        || !p1y.is_finite()
        || !p2x.is_finite()
        || !p2y.is_finite()
        || max_x <= 2
        || max_y <= 41
        || max_x as usize > grid.width
        || max_y as usize > grid.height
        || grid.solid.is_empty()
        || grid.solid.len() != grid.solid_top.len()
    {
        return Err(BAD_ARGUMENT);
    }
    let mut x = clamp_hit_coordinate(((p1x + (w1 / 2) as f32) / 16.0) as i32, max_x, 0);
    let mut y = clamp_hit_coordinate(((p1y + (h1 / 2) as f32) / 16.0) as i32, max_y, 40);
    let tx = clamp_hit_coordinate(((p2x + (w2 / 2) as f32) / 16.0) as i32, max_x, 0);
    let ty = clamp_hit_coordinate(((p2y + (h2 / 2) as f32) / 16.0) as i32, max_y, 40);
    let mut cursor = 0usize;
    loop {
        let dx = (x - tx).abs();
        let dy = (y - ty).abs();
        if x == tx && y == ty {
            return tape_finish(true, cursor, tape);
        }
        if dx > dy {
            x += if x >= tx { -1 } else { 1 };
            let Some(above) = line_tile(grid, x, y - 1) else {
                return tape_finish(false, cursor, tape);
            };
            let Some(below) = line_tile(grid, x, y + 1) else {
                return tape_finish(false, cursor, tape);
            };
            let Some(ab) = line_full_blocking(grid, above) else {
                return tape_finish(false, cursor, tape);
            };
            let Some(bb) = line_full_blocking(grid, below) else {
                return tape_finish(false, cursor, tape);
            };
            if ab && bb {
                return tape_finish(false, cursor, tape);
            }
        } else {
            y += if y >= ty { -1 } else { 1 };
            let Some(left) = line_tile(grid, x - 1, y) else {
                return tape_finish(false, cursor, tape);
            };
            let Some(right) = line_tile(grid, x + 1, y) else {
                return tape_finish(false, cursor, tape);
            };
            let Some(lb) = line_full_blocking(grid, left) else {
                return tape_finish(false, cursor, tape);
            };
            let Some(rb) = line_full_blocking(grid, right) else {
                return tape_finish(false, cursor, tape);
            };
            if lb && rb {
                return tape_finish(false, cursor, tape);
            }
        }
        let Some(tile) = line_tile(grid, x, y) else {
            return tape_finish(false, cursor, tape);
        };
        let Some(blocking) = line_blocking(grid, tile) else {
            return tape_finish(false, cursor, tape);
        };
        if blocking {
            return tape_finish(false, cursor, tape);
        }
        let Some(entry) = tape.get(cursor) else {
            return Err(CALLBACK_TAPE_MISMATCH);
        };
        if entry.x != x || entry.y != y || entry.outcome > 2 {
            return Err(CALLBACK_TAPE_MISMATCH);
        }
        cursor += 1;
        if entry.outcome != 1 {
            return tape_finish(false, cursor, tape);
        }
    }
}

/// `Collision.CanHitWithCheck` with the check answered natively (plan 70 8c1 part 7: the smart cursor's `DelegateMethods.NotDoorStand`).
pub(crate) fn can_hit_with_native_check(
    grid: &Grid,
    p1x: f32,
    p1y: f32,
    w1: i32,
    h1: i32,
    p2x: f32,
    p2y: f32,
    w2: i32,
    h2: i32,
    max_x: i32,
    max_y: i32,
    check: &dyn Fn(i32, i32) -> Option<bool>,
) -> Result<bool, i32> {
    if !p1x.is_finite()
        || !p1y.is_finite()
        || !p2x.is_finite()
        || !p2y.is_finite()
        || max_x <= 2
        || max_y <= 41
        || max_x as usize > grid.width
        || max_y as usize > grid.height
        || grid.solid.is_empty()
        || grid.solid.len() != grid.solid_top.len()
    {
        return Err(BAD_ARGUMENT);
    }
    let mut x = clamp_hit_coordinate(((p1x + (w1 / 2) as f32) / 16.0) as i32, max_x, 0);
    let mut y = clamp_hit_coordinate(((p1y + (h1 / 2) as f32) / 16.0) as i32, max_y, 40);
    let tx = clamp_hit_coordinate(((p2x + (w2 / 2) as f32) / 16.0) as i32, max_x, 0);
    let ty = clamp_hit_coordinate(((p2y + (h2 / 2) as f32) / 16.0) as i32, max_y, 40);
    let cursor = 0usize;
    let tape: &[CheckTapeEntry] = &[];
    loop {
        let dx = (x - tx).abs();
        let dy = (y - ty).abs();
        if x == tx && y == ty {
            return tape_finish(true, cursor, tape);
        }
        if dx > dy {
            x += if x >= tx { -1 } else { 1 };
            let Some(above) = line_tile(grid, x, y - 1) else {
                return tape_finish(false, cursor, tape);
            };
            let Some(below) = line_tile(grid, x, y + 1) else {
                return tape_finish(false, cursor, tape);
            };
            let Some(ab) = line_full_blocking(grid, above) else {
                return tape_finish(false, cursor, tape);
            };
            let Some(bb) = line_full_blocking(grid, below) else {
                return tape_finish(false, cursor, tape);
            };
            if ab && bb {
                return tape_finish(false, cursor, tape);
            }
        } else {
            y += if y >= ty { -1 } else { 1 };
            let Some(left) = line_tile(grid, x - 1, y) else {
                return tape_finish(false, cursor, tape);
            };
            let Some(right) = line_tile(grid, x + 1, y) else {
                return tape_finish(false, cursor, tape);
            };
            let Some(lb) = line_full_blocking(grid, left) else {
                return tape_finish(false, cursor, tape);
            };
            let Some(rb) = line_full_blocking(grid, right) else {
                return tape_finish(false, cursor, tape);
            };
            if lb && rb {
                return tape_finish(false, cursor, tape);
            }
        }
        let Some(tile) = line_tile(grid, x, y) else {
            return tape_finish(false, cursor, tape);
        };
        let Some(blocking) = line_blocking(grid, tile) else {
            return tape_finish(false, cursor, tape);
        };
        if blocking {
            return tape_finish(false, cursor, tape);
        }
        // The callback (a throw in the managed check is caught by `CanHitWithCheck` and ends the walk with false).
        match check(x, y) {
            Some(true) => {}
            _ => return Ok(false),
        }
    }
}

#[no_mangle]
pub extern "C" fn trs_can_hit_with_check(
    p1x: f32,
    p1y: f32,
    w1: i32,
    h1: i32,
    p2x: f32,
    p2y: f32,
    w2: i32,
    h2: i32,
    tape: *const CheckTapeEntry,
    tape_count: i32,
    max_x: i32,
    max_y: i32,
    out_result: *mut i32,
) -> i32 {
    if crate::ffi_slice::is_bad(tape, tape_count as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if out_result.is_null() || tape_count < 0 || (tape_count > 0 && tape.is_null()) {
            return BAD_ARGUMENT;
        }
        let tape = if tape_count == 0 {
            &[]
        } else {
            unsafe { crate::ffi_slice::slice(tape, tape_count as usize) }
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match can_hit_with_check(grid, p1x, p1y, w1, h1, p2x, p2y, w2, h2, max_x, max_y, tape) {
            Ok(result) => {
                unsafe {
                    *out_result = result as i32;
                }
                OK
            }
            Err(status) => status,
        }
    })
}

fn ignored(points: &[TrsPoint], x: i32, y: i32) -> bool {
    points.iter().any(|p| p.x == x && p.y == y)
}

pub(crate) fn hit_line(
    grid: &Grid,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    ignore_x: i32,
    ignore_y: i32,
    ignore_targets: &[TrsPoint],
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<(bool, TrsPoint), i32> {
    if max_tiles_x <= 2
        || max_tiles_y <= 41
        || max_tiles_x as usize > grid.width
        || max_tiles_y as usize > grid.height
        || grid.solid.is_empty()
        || grid.solid.len() != grid.solid_top.len()
    {
        return Err(BAD_ARGUMENT);
    }
    let original = TrsPoint { x: x1, y: y1 };
    let mut x = x1.clamp(1, max_tiles_x - 1);
    let mut y = y1.clamp(1, max_tiles_y - 40);
    let target_x = x2.clamp(1, max_tiles_x - 1);
    let target_y = y2.clamp(1, max_tiles_y - 40);
    let dx = (x - target_x).abs() as f32;
    let dy = (y - target_y).abs() as f32;
    if dx == 0.0 && dy == 0.0 {
        return Ok((true, TrsPoint { x, y }));
    }
    let (mut x_rate, mut y_rate) = (1.0f32, 1.0f32);
    if dx == 0.0 || dy == 0.0 {
        if dx == 0.0 {
            x_rate = 0.0;
        }
        if dy == 0.0 {
            y_rate = 0.0;
        }
    } else if dx > dy {
        x_rate = dx / dy;
    } else {
        y_rate = dy / dx;
    }
    let (mut xf, mut yf) = (0.0f32, 0.0f32);
    let mut mode = if y < target_y { 2 } else { 1 };
    let (mut x_left, mut y_left) = (dx as i32, dy as i32);
    let (x_step, y_step) = ((target_x - x).signum(), (target_y - y).signum());
    let (mut finished, mut exact) = (false, false);
    loop {
        match mode {
            2 => {
                xf += x_rate;
                let count = xf as i32;
                xf -= count as f32;
                for _ in 0..count {
                    let Some(above) = line_tile(grid, x, y - 1) else {
                        return Ok((false, TrsPoint { x, y: y - 1 }));
                    };
                    let Some(below) = line_tile(grid, x, y + 1) else {
                        return Ok((false, TrsPoint { x, y: y + 1 }));
                    };
                    let Some(center) = line_tile(grid, x, y) else {
                        return Ok((false, original));
                    };
                    if !ignored(ignore_targets, x, y)
                        && !ignored(ignore_targets, x, y - 1)
                        && !ignored(ignore_targets, x, y + 1)
                    {
                        let Some(above_blocking) = line_blocking(grid, above) else {
                            return Ok((false, original));
                        };
                        let Some(below_blocking) = line_blocking(grid, below) else {
                            return Ok((false, original));
                        };
                        let Some(center_blocking) = line_blocking(grid, center) else {
                            return Ok((false, original));
                        };
                        if ignore_y != -1 && y_step < 0 && above_blocking {
                            return Ok((true, TrsPoint { x, y: y - 1 }));
                        }
                        if ignore_y != 1 && y_step > 0 && below_blocking {
                            return Ok((true, TrsPoint { x, y: y + 1 }));
                        }
                        if center_blocking {
                            return Ok((true, TrsPoint { x, y }));
                        }
                    }
                    if x_left == 0 && y_left == 0 {
                        finished = true;
                        break;
                    }
                    x += x_step;
                    x_left -= 1;
                    if x_left == 0 && y_left == 0 && count == 1 {
                        exact = true;
                    }
                }
                if y_left != 0 {
                    mode = 1;
                }
            }
            _ => {
                yf += y_rate;
                let count = yf as i32;
                yf -= count as f32;
                for _ in 0..count {
                    let Some(left) = line_tile(grid, x - 1, y) else {
                        return Ok((false, TrsPoint { x: x - 1, y }));
                    };
                    let Some(right) = line_tile(grid, x + 1, y) else {
                        return Ok((false, TrsPoint { x: x + 1, y }));
                    };
                    let Some(center) = line_tile(grid, x, y) else {
                        return Ok((false, original));
                    };
                    if !ignored(ignore_targets, x, y)
                        && !ignored(ignore_targets, x - 1, y)
                        && !ignored(ignore_targets, x + 1, y)
                    {
                        let Some(left_blocking) = line_blocking(grid, left) else {
                            return Ok((false, original));
                        };
                        let Some(right_blocking) = line_blocking(grid, right) else {
                            return Ok((false, original));
                        };
                        let Some(center_blocking) = line_blocking(grid, center) else {
                            return Ok((false, original));
                        };
                        if ignore_x != -1 && x_step < 0 && left_blocking {
                            return Ok((true, TrsPoint { x: x - 1, y }));
                        }
                        if ignore_x != 1 && x_step > 0 && right_blocking {
                            return Ok((true, TrsPoint { x: x + 1, y }));
                        }
                        if center_blocking {
                            return Ok((true, TrsPoint { x, y }));
                        }
                    }
                    if x_left == 0 && y_left == 0 {
                        finished = true;
                        break;
                    }
                    y += y_step;
                    y_left -= 1;
                    if x_left == 0 && y_left == 0 && count == 1 {
                        exact = true;
                    }
                }
                if x_left != 0 {
                    mode = 2;
                }
            }
        }
        let Some(tile) = line_tile(grid, x, y) else {
            return Ok((false, TrsPoint { x, y }));
        };
        let Some(blocking) = line_blocking(grid, tile) else {
            return Ok((false, original));
        };
        if !ignored(ignore_targets, x, y) && blocking {
            return Ok((true, TrsPoint { x, y }));
        }
        if finished || exact {
            return Ok((true, TrsPoint { x, y }));
        }
    }
}

fn line_visit_points(
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    max_x: i32,
    max_y: i32,
) -> Result<Vec<TrsPoint>, i32> {
    if max_x <= 2 || max_y <= 41 {
        return Err(BAD_ARGUMENT);
    }
    let mut x = x1.clamp(1, max_x - 1);
    let mut y = y1.clamp(1, max_y - 40);
    let tx = x2.clamp(1, max_x - 1);
    let ty = y2.clamp(1, max_y - 40);
    let dx = (x - tx).abs() as f32;
    let dy = (y - ty).abs() as f32;
    if dx == 0.0 && dy == 0.0 {
        return Ok(Vec::new());
    }
    let (mut xr, mut yr) = (1.0f32, 1.0f32);
    if dx == 0.0 || dy == 0.0 {
        if dx == 0.0 {
            xr = 0.0;
        }
        if dy == 0.0 {
            yr = 0.0;
        }
    } else if dx > dy {
        xr = dx / dy;
    } else {
        yr = dy / dx;
    }
    let (mut xf, mut yf) = (0.0f32, 0.0f32);
    let mut mode = if y < ty { 2 } else { 1 };
    let (mut xl, mut yl) = (dx as i32, dy as i32);
    let (xs, ys) = ((tx - x).signum(), (ty - y).signum());
    let (mut done, mut exact) = (false, false);
    let mut points = Vec::new();
    loop {
        if mode == 2 {
            xf += xr;
            let count = xf as i32;
            xf -= count as f32;
            for _ in 0..count {
                points.push(TrsPoint { x, y });
                if xl == 0 && yl == 0 {
                    done = true;
                    break;
                }
                x += xs;
                xl -= 1;
                if xl == 0 && yl == 0 && count == 1 {
                    exact = true;
                }
            }
            if yl != 0 {
                mode = 1;
            }
        } else {
            yf += yr;
            let count = yf as i32;
            yf -= count as f32;
            for _ in 0..count {
                points.push(TrsPoint { x, y });
                if xl == 0 && yl == 0 {
                    done = true;
                    break;
                }
                y += ys;
                yl -= 1;
                if xl == 0 && yl == 0 && count == 1 {
                    exact = true;
                }
            }
            if xl != 0 {
                mode = 2;
            }
        }
        points.push(TrsPoint { x, y });
        if done || exact {
            return Ok(points);
        }
    }
}

pub(crate) fn hit_wall_substep(grid: &Grid, x: i32, y: i32) -> Option<bool> {
    let tile = line_tile(grid, x, y)?;
    if tile.wall == 0 {
        return Some(false);
    }
    let mut exposed = *grid.wall_house.get(tile.wall as usize)? != 0;
    if !exposed {
        for dx in -1..=1 {
            for dy in -1..=1 {
                if (dx != 0 || dy != 0) && line_tile(grid, x + dx, y + dy)?.wall == 0 {
                    exposed = true;
                }
            }
        }
    }
    if tile.s_header & 0x20 != 0 && exposed {
        let mut surrounded = true;
        for dx in -1..=1 {
            for dy in -1..=1 {
                if dx != 0 || dy != 0 {
                    let neighbor = line_tile(grid, x + dx, y + dy)?;
                    let ty = neighbor.tile_type as usize;
                    let blocking = neighbor.s_header & 0x20 != 0
                        && *grid.solid.get(ty)? != 0
                        && *grid.solid_top.get(ty)? == 0;
                    if !blocking {
                        surrounded = false;
                    }
                }
            }
        }
        if surrounded {
            exposed = false;
        }
    }
    Some(exposed)
}

#[no_mangle]
pub extern "C" fn trs_hit_line(
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    ignore_x: i32,
    ignore_y: i32,
    targets: *const TrsPoint,
    target_count: i32,
    max_x: i32,
    max_y: i32,
    out_result: *mut i32,
    out_x: *mut i32,
    out_y: *mut i32,
) -> i32 {
    if crate::ffi_slice::is_bad(targets, target_count as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if out_result.is_null()
            || out_x.is_null()
            || out_y.is_null()
            || target_count < 0
            || (target_count > 0 && targets.is_null())
        {
            return BAD_ARGUMENT;
        }
        let targets = if target_count == 0 {
            &[]
        } else {
            unsafe { crate::ffi_slice::slice(targets, target_count as usize) }
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match hit_line(
            grid, x1, y1, x2, y2, ignore_x, ignore_y, targets, max_x, max_y,
        ) {
            Ok((result, point)) => {
                unsafe {
                    *out_result = result as i32;
                    *out_x = point.x;
                    *out_y = point.y;
                }
                OK
            }
            Err(status) => status,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_any_wall_on_line(
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    wall_id: u16,
    max_x: i32,
    max_y: i32,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        if max_x as usize > grid.width || max_y as usize > grid.height {
            return BAD_ARGUMENT;
        }
        let points = match line_visit_points(x1, y1, x2, y2, max_x, max_y) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let mut result = false;
        for p in points {
            let Some(tile) = line_tile(grid, p.x, p.y) else {
                break;
            };
            if tile.wall == wall_id {
                result = true;
                break;
            }
        }
        unsafe {
            *out_result = result as i32;
        }
        OK
    })
}

/// `Collision.HitLineWall(x1, y1, x2, y2)` over the grid (the extern below and the smart cursor call this).
pub(crate) fn hit_line_wall(grid: &Grid, x1: i32, y1: i32, x2: i32, y2: i32, max_x: i32, max_y: i32) -> Result<TrsPoint, i32> {
    if max_x as usize > grid.width || max_y as usize > grid.height || grid.wall_house.is_empty() {
        return Err(BAD_ARGUMENT);
    }
    let sx = x1.clamp(1, max_x - 1);
    let sy = y1.clamp(1, max_y - 40);
    let tx = x2.clamp(1, max_x - 1);
    let ty = y2.clamp(1, max_y - 40);
    if sx == tx && sy == ty {
        return Ok(TrsPoint { x: sx, y: sy });
    }
    let points = line_visit_points(x1, y1, x2, y2, max_x, max_y)?;
    let mut answer = TrsPoint { x: tx, y: ty };
    for p in points {
        match hit_wall_substep(grid, p.x, p.y) {
            Some(true) => {
                answer = p;
                break;
            }
            Some(false) => {}
            None => {
                answer = TrsPoint { x: -1, y: -1 };
                break;
            }
        }
    }
    Ok(answer)
}

#[no_mangle]
pub extern "C" fn trs_hit_line_wall(
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    max_x: i32,
    max_y: i32,
    out_x: *mut i32,
    out_y: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_x.is_null() || out_y.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        if max_x as usize > grid.width || max_y as usize > grid.height || grid.wall_house.is_empty()
        {
            return BAD_ARGUMENT;
        }
        let sx = x1.clamp(1, max_x - 1);
        let sy = y1.clamp(1, max_y - 40);
        let tx = x2.clamp(1, max_x - 1);
        let ty = y2.clamp(1, max_y - 40);
        if sx == tx && sy == ty {
            unsafe {
                *out_x = sx;
                *out_y = sy;
            }
            return OK;
        }
        let points = match line_visit_points(x1, y1, x2, y2, max_x, max_y) {
            Ok(v) => v,
            Err(e) => return e,
        };
        let mut answer = TrsPoint { x: tx, y: ty };
        for p in points {
            match hit_wall_substep(grid, p.x, p.y) {
                Some(true) => {
                    answer = p;
                    break;
                }
                Some(false) => {}
                None => {
                    answer = TrsPoint { x: -1, y: -1 };
                    break;
                }
            }
        }
        unsafe {
            *out_x = answer.x;
            *out_y = answer.y;
        }
        OK
    })
}

#[no_mangle]
pub extern "C" fn trs_hit_wall_substep(x: i32, y: i32, out_result: *mut i32) -> i32 {
    crate::guard(|| {
        if out_result.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        let Some(result) = hit_wall_substep(grid, x, y) else {
            return BAD_ARGUMENT;
        };
        unsafe {
            *out_result = result as i32;
        }
        OK
    })
}

#[no_mangle]
pub extern "C" fn trs_hit_specific_wall_substep(
    x: i32,
    y: i32,
    wall_id: u16,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        let Some(tile) = line_tile(grid, x, y) else {
            return BAD_ARGUMENT;
        };
        unsafe {
            *out_result = (tile.wall == wall_id) as i32;
        }
        OK
    })
}

fn is_world_point_solid(
    grid: &Grid,
    position_x: f32,
    position_y: f32,
    treat_platforms_as_non_solid: bool,
    max_tiles_x: i32,
    max_tiles_y: i32,
    tile_id_count: i32,
) -> Result<bool, i32> {
    if max_tiles_x <= 2
        || max_tiles_y <= 2
        || max_tiles_x as usize > grid.width
        || max_tiles_y as usize > grid.height
        || tile_id_count < 0
        || grid.solid.len() != grid.solid_top.len()
        || grid.solid.is_empty()
        || (treat_platforms_as_non_solid
            && (grid.platforms.len() != grid.solid.len()
                || tile_id_count as usize > grid.platforms.len()))
    {
        return Err(BAD_ARGUMENT);
    }

    // XNA's ToTileCoordinates first performs the C# float-to-int conversion, then an arithmetic
    // shift. Rust's finite f32-to-i32 cast has the same truncation behavior. Non-finite and
    // out-of-range values cannot pass the one-tile world margin regardless of the cast sentinel.
    let point_x = (position_x as i32) >> 4;
    let point_y = (position_y as i32) >> 4;
    if point_x < 1 || point_x >= max_tiles_x - 1 || point_y < 1 || point_y >= max_tiles_y - 1 {
        return Ok(false);
    }

    let tile = grid.records[point_x as usize * grid.height + point_y as usize];
    if tile.present == 0 || tile.s_header & 0x20 == 0 || tile.s_header & 0x40 != 0 {
        return Ok(false);
    }
    let tile_type = tile.tile_type as usize;
    let Some(&solid) = grid.solid.get(tile_type) else {
        return Err(BAD_ARGUMENT);
    };
    if solid == 0 {
        return Ok(false);
    }
    if treat_platforms_as_non_solid
        && tile_type > 0
        && tile_type <= tile_id_count as usize
        && (grid.platforms[tile_type] != 0 || tile_type == 380)
    {
        return Ok(false);
    }

    let tile_x = (point_x * 16) as f32;
    let tile_y = (point_y * 16) as f32;
    let block_type = if tile.s_header & 0x400 != 0 {
        1
    } else {
        let slope = i32::from((tile.s_header & 0x7000) >> 12);
        if slope > 0 {
            slope + 1
        } else {
            0
        }
    };
    Ok(match block_type {
        0 => {
            position_x >= tile_x
                && position_x <= tile_x + 16.0
                && position_y >= tile_y
                && position_y <= tile_y + 16.0
        }
        1 => {
            position_x >= tile_x
                && position_x <= tile_x + 16.0
                && position_y >= tile_y + 8.0
                && position_y <= tile_y + 16.0
        }
        2..=5 => {
            // The decompiled range guard joins its four outside-edge comparisons with &&, so it
            // can never reject a point. Preserve that behavior and evaluate the f32 remainders.
            let local_x = position_x % 16.0;
            let local_y = position_y % 16.0;
            match block_type {
                2 => local_y >= local_x,
                3 => local_x + local_y >= 16.0,
                4 => local_x + local_y <= 16.0,
                5 => local_y <= local_x,
                _ => false,
            }
        }
        _ => false,
    })
}

/// Native reader for `Collision.IsWorldPointSolid`.
#[no_mangle]
pub extern "C" fn trs_is_world_point_solid(
    position_x: f32,
    position_y: f32,
    treat_platforms_as_non_solid: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    tile_id_count: i32,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null()
            || (treat_platforms_as_non_solid != 0 && treat_platforms_as_non_solid != 1)
        {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match is_world_point_solid(
            grid,
            position_x,
            position_y,
            treat_platforms_as_non_solid != 0,
            max_tiles_x,
            max_tiles_y,
            tile_id_count,
        ) {
            Ok(result) => {
                unsafe { *out_result = i32::from(result) };
                OK
            }
            Err(status) => status,
        }
    })
}

fn record_liquid_change(
    grid: &mut Grid,
    journal: &mut BTreeMap<usize, TileRecord>,
    x: i32,
    y: i32,
    liquid: u8,
    kind: u8,
) {
    let index = x as usize * grid.height + y as usize;
    for member in grid.members_for(index) {
        journal.entry(member).or_insert(grid.records[member]);
        grid.records[member].liquid = liquid;
        grid.records[member].b_header = (grid.records[member].b_header & !0x60) | ((kind & 3) << 5);
    }
}

fn propagate_alias_changes(grid: &mut Grid, journal: &mut BTreeMap<usize, TileRecord>) {
    let changed: Vec<usize> = journal
        .iter()
        .filter_map(|(&index, original)| (grid.records[index] != *original).then_some(index))
        .collect();
    for index in changed {
        let value = grid.records[index];
        for member in grid.members_for(index) {
            journal.entry(member).or_insert(grid.records[member]);
            grid.records[member] = value;
        }
    }
}

fn liquid_kind(tile: TileRecord) -> u8 {
    (tile.b_header >> 5) & 3
}

fn liquid_bounds(
    grid: &Grid,
    position_x: f32,
    position_y: f32,
    width: i32,
    height: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<(i32, i32, i32, i32), i32> {
    if max_tiles_x <= 0
        || max_tiles_y < 40
        || max_tiles_x as usize > grid.width
        || max_tiles_y as usize > grid.height
    {
        return Err(BAD_ARGUMENT);
    }
    let clamp = |value: i32, min: i32, max: i32| value.max(min).min(max);
    Ok((
        clamp((position_x / 16.0) as i32 - 1, 0, max_tiles_x - 1),
        clamp(
            ((position_x + width as f32) / 16.0) as i32 + 2,
            0,
            max_tiles_x - 1,
        ),
        clamp((position_y / 16.0) as i32 - 1, 0, max_tiles_y - 40),
        clamp(
            ((position_y + height as f32) / 16.0) as i32 + 2,
            0,
            max_tiles_y - 40,
        ),
    ))
}

fn liquid_rect(tile_x: i32, tile_y: i32, liquid: u8) -> (f32, f32, f32, f32) {
    let empty = (256 - liquid as i32) as f32 / 32.0;
    let top = tile_y as f32 * 16.0 + empty * 2.0;
    (
        tile_x as f32 * 16.0,
        top,
        16.0,
        16.0 - (empty * 2.0) as i32 as f32,
    )
}

fn strict_overlap(
    px: f32,
    py: f32,
    width: i32,
    height: i32,
    tx: f32,
    ty: f32,
    tw: f32,
    th: f32,
) -> bool {
    px + width as f32 > tx && px < tx + tw && py + height as f32 > ty && py < ty + th
}

pub(crate) fn wet_collision(
    grid: &Grid,
    position_x: f32,
    position_y: f32,
    width: i32,
    height: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<(bool, bool, bool), i32> {
    let (x0, x1, y0, y1) = liquid_bounds(
        grid,
        position_x,
        position_y,
        width,
        height,
        max_tiles_x,
        max_tiles_y,
    )?;
    let mut sample_width = 10;
    let mut sample_height = height / 2;
    if sample_width > width {
        sample_width = width;
    }
    if sample_height > height {
        sample_height = height;
    }
    let sample_x = position_x + (width / 2) as f32 - (sample_width / 2) as f32;
    let sample_y = position_y + (height / 2) as f32 - (sample_height / 2) as f32;
    for x in x0..x1 {
        for y in y0..y1 {
            let tile = grid.records[x as usize * grid.height + y as usize];
            if tile.present == 0 {
                continue;
            }
            if tile.liquid > 0 {
                let (tx, ty, tw, th) = liquid_rect(x, y, tile.liquid);
                if strict_overlap(
                    sample_x,
                    sample_y,
                    sample_width,
                    sample_height,
                    tx,
                    ty,
                    tw,
                    th,
                ) {
                    let kind = liquid_kind(tile);
                    return Ok((true, kind == 2, kind == 3));
                }
            } else {
                let slope = (tile.s_header & 0x7000) >> 12;
                if tile.s_header & 0x20 == 0 || slope == 0 || y <= 0 {
                    continue;
                }
                let above = grid.records[x as usize * grid.height + (y - 1) as usize];
                if above.present == 0 || above.liquid == 0 {
                    continue;
                }
                if strict_overlap(
                    sample_x,
                    sample_y,
                    sample_width,
                    sample_height,
                    x as f32 * 16.0,
                    y as f32 * 16.0,
                    16.0,
                    16.0,
                ) {
                    let kind = liquid_kind(above);
                    return Ok((true, kind == 2, kind == 3));
                }
            }
        }
    }
    Ok((false, false, false))
}

pub(crate) fn lava_collision(
    grid: &Grid,
    position_x: f32,
    position_y: f32,
    width: i32,
    height: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<bool, i32> {
    let (x0, x1, y0, y1) = liquid_bounds(
        grid,
        position_x,
        position_y,
        width,
        height,
        max_tiles_x,
        max_tiles_y,
    )?;
    for x in x0..x1 {
        for y in y0..y1 {
            let tile = grid.records[x as usize * grid.height + y as usize];
            if tile.present == 0 || tile.liquid == 0 || liquid_kind(tile) != 1 {
                continue;
            }
            let (tx, ty, tw, th) = liquid_rect(x, y, tile.liquid);
            if strict_overlap(position_x, position_y, width, height, tx, ty, tw, th) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub(crate) fn projectile_liquid_contacts(
    position_x: f32,
    position_y: f32,
    width: i32,
    height: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<(bool, bool, bool, bool), i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else {
        return Err(BAD_ARGUMENT);
    };
    let lava = lava_collision(grid, position_x, position_y, width, height, max_tiles_x, max_tiles_y)?;
    let (wet, honey, shimmer) = wet_collision(grid, position_x, position_y, width, height, max_tiles_x, max_tiles_y)?;
    Ok((lava, wet, honey, shimmer))
}

fn drown_collision(
    grid: &Grid,
    position_x: f32,
    position_y: f32,
    width: i32,
    height: i32,
    grav_dir: f32,
    include_slopes: bool,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<bool, i32> {
    if grid.solid.len() != grid.solid_top.len() || grid.solid.is_empty() {
        return Err(BAD_ARGUMENT);
    }
    let (x0, x1, y0, y1) = liquid_bounds(
        grid,
        position_x,
        position_y,
        width,
        height,
        max_tiles_x,
        max_tiles_y,
    )?;
    let mut sample_width = 10;
    let mut sample_height = 12;
    if sample_width > width {
        sample_width = width;
    }
    if sample_height > height {
        sample_height = height;
    }
    let sample_x = position_x + (width / 2) as f32 - (sample_width / 2) as f32;
    let mut sample_y = position_y - 2.0;
    if grav_dir == -1.0 {
        sample_y += (height / 2 - 6) as f32;
    }
    let boundary_y = if grav_dir == 1.0 { y0 } else { y1 - 1 };
    for x in x0..x1 {
        for y in y0..y1 {
            let tile = grid.records[x as usize * grid.height + y as usize];
            if tile.present == 0
                || tile.liquid == 0
                || liquid_kind(tile) == 1
                || liquid_kind(tile) == 3
            {
                continue;
            }
            if y == boundary_y && tile.s_header & 0x20 != 0 {
                let ty = tile.tile_type as usize;
                let (Some(&solid), Some(&solid_top)) = (grid.solid.get(ty), grid.solid_top.get(ty))
                else {
                    return Err(BAD_ARGUMENT);
                };
                let block_type = if tile.s_header & 0x400 != 0 {
                    1
                } else {
                    let slope = (tile.s_header & 0x7000) >> 12;
                    if slope > 0 {
                        slope + 1
                    } else {
                        0
                    }
                };
                if solid != 0 && solid_top == 0 && (!include_slopes || block_type == 0) {
                    continue;
                }
            }
            let (tx, ty, tw, th) = liquid_rect(x, y, tile.liquid);
            if strict_overlap(
                sample_x,
                sample_y,
                sample_width,
                sample_height,
                tx,
                ty,
                tw,
                th,
            ) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn get_water_line(
    grid: &Grid,
    x: i32,
    y: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    iterate: bool,
) -> Result<(bool, f32), i32> {
    if max_tiles_x <= 0
        || max_tiles_y <= 0
        || max_tiles_x as usize > grid.width
        || max_tiles_y as usize > grid.height
    {
        return Err(BAD_ARGUMENT);
    }
    if iterate {
        if x < 0 || x >= max_tiles_x || y < 0 || y >= max_tiles_y {
            return Err(BAD_ARGUMENT);
        }
        let mut yy = y;
        while yy > 0 {
            let tile = grid.records[x as usize * grid.height + yy as usize];
            if tile.present == 0 || tile.liquid == 0 {
                break;
            }
            yy -= 1;
        }
        yy += 1;
        if yy >= max_tiles_y {
            return Err(BAD_ARGUMENT);
        }
        let tile = grid.records[x as usize * grid.height + yy as usize];
        if tile.present != 0 && tile.liquid > 0 {
            let above = grid.records[x as usize * grid.height + (yy - 1) as usize];
            return Ok((true, (yy * 16) as f32 - (above.liquid / 16) as f32));
        }
        return Ok((false, 0.0));
    }
    if x < 10 || y < 10 || x >= max_tiles_x - 10 || y >= max_tiles_y - 10 {
        return Ok((false, 0.0));
    }
    let tile = |yy: i32| grid.records[x as usize * grid.height + yy as usize];
    if tile(y - 2).present != 0 && tile(y - 2).liquid > 0 {
        return Ok((false, 0.0));
    }
    for (yy, base) in [(y - 1, y), (y, y + 1), (y + 1, y + 2)] {
        let at = tile(yy);
        if at.present != 0 && at.liquid > 0 {
            return Ok((true, (base * 16) as f32 - (at.liquid / 16) as f32));
        }
    }
    Ok((false, 0.0))
}

#[no_mangle]
pub extern "C" fn trs_wet_collision(
    position_x: f32,
    position_y: f32,
    width: i32,
    height: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    out_result: *mut i32,
    out_honey: *mut i32,
    out_shimmer: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() || out_honey.is_null() || out_shimmer.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match wet_collision(
            grid,
            position_x,
            position_y,
            width,
            height,
            max_tiles_x,
            max_tiles_y,
        ) {
            Ok((result, honey, shimmer)) => {
                unsafe {
                    *out_result = result as i32;
                    *out_honey = honey as i32;
                    *out_shimmer = shimmer as i32;
                }
                OK
            }
            Err(status) => status,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_lava_collision(
    position_x: f32,
    position_y: f32,
    width: i32,
    height: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match lava_collision(
            grid,
            position_x,
            position_y,
            width,
            height,
            max_tiles_x,
            max_tiles_y,
        ) {
            Ok(result) => {
                unsafe {
                    *out_result = result as i32;
                }
                OK
            }
            Err(status) => status,
        }
    })
}

pub(crate) fn projectile_lava_collision(position_x:f32,position_y:f32,width:i32,height:i32,max_tiles_x:i32,max_tiles_y:i32)->Result<bool,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};lava_collision(grid,position_x,position_y,width,height,max_tiles_x,max_tiles_y)
}

#[no_mangle]
pub extern "C" fn trs_drown_collision(
    position_x: f32,
    position_y: f32,
    width: i32,
    height: i32,
    grav_dir: f32,
    include_slopes: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() || (include_slopes != 0 && include_slopes != 1) {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match drown_collision(
            grid,
            position_x,
            position_y,
            width,
            height,
            grav_dir,
            include_slopes != 0,
            max_tiles_x,
            max_tiles_y,
        ) {
            Ok(result) => {
                unsafe {
                    *out_result = result as i32;
                }
                OK
            }
            Err(status) => status,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_get_water_line(
    x: i32,
    y: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    iterate: i32,
    out_result: *mut i32,
    out_height: *mut f32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() || out_height.is_null() || (iterate != 0 && iterate != 1) {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match get_water_line(grid, x, y, max_tiles_x, max_tiles_y, iterate != 0) {
            Ok((result, height)) => {
                unsafe {
                    *out_result = result as i32;
                    *out_height = height;
                }
                OK
            }
            Err(status) => status,
        }
    })
}

fn water_collision(
    grid: &Grid,
    position_x: f32,
    position_y: f32,
    velocity_x: f32,
    velocity_y: f32,
    width: i32,
    height: i32,
    fall_through: bool,
    lava_walk: bool,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<(f32, f32), i32> {
    let (x0, x1, y0, y1) = liquid_bounds(
        grid,
        position_x,
        position_y,
        width,
        height,
        max_tiles_x,
        max_tiles_y,
    )?;
    let next_x = position_x + velocity_x;
    let next_y = position_y + velocity_y;
    let mut result_y = velocity_y;
    for x in x0..x1 {
        for y in y0..y1 {
            let tile = grid.records[x as usize * grid.height + y as usize];
            if tile.present == 0 || tile.liquid == 0 {
                continue;
            }
            if y <= 0 {
                return Err(BAD_ARGUMENT);
            }
            let above = grid.records[x as usize * grid.height + (y - 1) as usize];
            if above.present == 0 {
                return Err(BAD_ARGUMENT);
            }
            if above.liquid != 0 || (liquid_kind(tile) == 1 && !lava_walk) {
                continue;
            }
            let liquid_height = (tile.liquid as i32 / 32) * 2 + 2;
            let tile_x = (x * 16) as f32;
            let tile_y = (y * 16 + 16 - liquid_height) as f32;
            if next_x + width as f32 > tile_x
                && next_x < tile_x + 16.0
                && next_y + height as f32 > tile_y
                && next_y < tile_y + liquid_height as f32
                && position_y + height as f32 <= tile_y
                && !fall_through
            {
                result_y = tile_y - (position_y + height as f32);
            }
        }
    }
    Ok((velocity_x, result_y))
}

#[no_mangle]
pub extern "C" fn trs_water_collision(
    position_x: f32,
    position_y: f32,
    velocity_x: f32,
    velocity_y: f32,
    width: i32,
    height: i32,
    fall_through: i32,
    fall2: i32,
    lava_walk: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    out_x: *mut f32,
    out_y: *mut f32,
) -> i32 {
    crate::guard(|| {
        if out_x.is_null()
            || out_y.is_null()
            || (fall_through != 0 && fall_through != 1)
            || (fall2 != 0 && fall2 != 1)
            || (lava_walk != 0 && lava_walk != 1)
        {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match water_collision(
            grid,
            position_x,
            position_y,
            velocity_x,
            velocity_y,
            width,
            height,
            fall_through != 0,
            lava_walk != 0,
            max_tiles_x,
            max_tiles_y,
        ) {
            Ok((x, y)) => {
                unsafe {
                    *out_x = x;
                    *out_y = y;
                }
                OK
            }
            Err(status) => status,
        }
    })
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

/// Shared native implementation for `TileCollision` (mode 0) and `noSlopeCollision` (mode 1).
#[no_mangle]
pub extern "C" fn trs_tile_collision(
    mode: i32,
    position_x: f32,
    position_y: f32,
    velocity_x: f32,
    velocity_y: f32,
    width: i32,
    height: i32,
    fall_through: i32,
    fall2: i32,
    grav_dir: i32,
    ignore_doors: i32,
    ignore_aetherium_platforms: i32,
    hoik: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    out_x: *mut f32,
    out_y: *mut f32,
    out_up: *mut i32,
    out_down: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_x.is_null()
            || out_y.is_null()
            || out_up.is_null()
            || out_down.is_null()
            || [
                fall_through,
                fall2,
                ignore_doors,
                ignore_aetherium_platforms,
                hoik,
            ]
            .iter()
            .any(|v| *v != 0 && *v != 1)
            || (mode == MOVEMENT_TILE && grav_dir != -1 && grav_dir != 1)
        {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match tile_collision(
            grid,
            mode,
            position_x,
            position_y,
            velocity_x,
            velocity_y,
            width,
            height,
            fall_through != 0,
            fall2 != 0,
            grav_dir,
            ignore_doors != 0,
            ignore_aetherium_platforms != 0,
            hoik != 0,
            max_tiles_x,
            max_tiles_y,
        ) {
            Ok((x, y, up, down)) => {
                unsafe {
                    *out_x = x;
                    *out_y = y;
                    *out_up = up as i32;
                    *out_down = down as i32;
                }
                OK
            }
            Err(status) => status,
        }
    })
}

fn walk_down_slope(
    grid: &Grid,
    px: f32,
    py: f32,
    vx: f32,
    mut vy: f32,
    width: i32,
    height: i32,
    gravity: f32,
    max_x: i32,
    max_y: i32,
) -> Result<(f32, f32, f32, f32), i32> {
    if max_x <= 0
        || max_y < 42
        || max_x as usize > grid.width
        || max_y as usize > grid.height
        || grid.solid.len() != grid.solid_top.len()
        || grid.solid.is_empty()
    {
        return Err(BAD_ARGUMENT);
    }
    if vy != gravity {
        return Ok((px, py, vx, vy));
    }
    let clamp = |v: i32, lo: i32, hi: i32| v.max(lo).min(hi);
    let x0 = clamp((px / 16.0) as i32, 0, max_x - 1);
    let x1 = clamp(((px + width as f32) / 16.0) as i32, 0, max_x - 1);
    let y0 = clamp(((py + height as f32 + 4.0) / 16.0) as i32, 0, max_y - 42);
    let mut best = ((y0 + 3) * 16) as f32;
    let mut bx = -1;
    let mut by = -1;
    let wanted = if vx < 0.0 { 2 } else { 1 };
    for x in x0..=x1 {
        for y in y0..=y0 + 1 {
            let t = grid.records[x as usize * grid.height + y as usize];
            if t.present == 0 || t.s_header & 0x60 != 0x20 {
                continue;
            }
            let ty = t.tile_type as usize;
            let Some(&solid) = grid.solid.get(ty) else {
                return Err(BAD_ARGUMENT);
            };
            if solid == 0 && grid.solid_top[ty] == 0 {
                continue;
            }
            let mut top = y * 16;
            if t.s_header & 0x400 != 0 {
                top += 8;
            }
            if !rectangles_intersect(
                x * 16,
                y * 16 - 17,
                16,
                16,
                px as i32,
                py as i32,
                width,
                height,
            ) || top as f32 > best
            {
                continue;
            }
            let slope = i32::from((t.s_header & 0x7000) >> 12);
            if best == top as f32 {
                if slope == 0 {
                    continue;
                }
                let previous_is_slope = if bx != -1 && by != -1 {
                    let old = grid.records[bx as usize * grid.height + by as usize];
                    old.present != 0 && old.s_header & 0x7000 != 0
                } else {
                    false
                };
                if !previous_is_slope || slope == wanted {
                    best = top as f32;
                    bx = x;
                    by = y;
                }
            } else {
                best = top as f32;
                bx = x;
                by = y;
            }
        }
    }
    if bx != -1 && by != -1 {
        let t = grid.records[bx as usize * grid.height + by as usize];
        let slope = i32::from((t.s_header & 0x7000) >> 12);
        let tx = (bx * 16) as f32;
        let ty = (by * 16) as f32;
        if slope == 2 {
            let d = tx + 16.0 - (px + width as f32);
            if py + height as f32 >= ty + d && vx < 0.0 {
                vy += vx.abs();
            }
        }
        if slope == 1 {
            let d = px - tx;
            if py + height as f32 >= ty + d && vx > 0.0 {
                vy += vx.abs();
            }
        }
    }
    Ok((px, py, vx, vy))
}

#[no_mangle]
pub extern "C" fn trs_walk_down_slope(
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    width: i32,
    height: i32,
    gravity: f32,
    max_x: i32,
    max_y: i32,
    out: *mut f32,
) -> i32 {
    crate::guard(|| {
        if out.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match walk_down_slope(grid, px, py, vx, vy, width, height, gravity, max_x, max_y) {
            Ok(v) => {
                unsafe {
                    *out = v.0;
                    *out.add(1) = v.1;
                    *out.add(2) = v.2;
                    *out.add(3) = v.3;
                }
                OK
            }
            Err(e) => e,
        }
    })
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

#[no_mangle]
pub extern "C" fn trs_slope_collision(
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    width: i32,
    height: i32,
    gravity: f32,
    fall: i32,
    ignore_aetherium: i32,
    max_x: i32,
    max_y: i32,
    out: *mut f32,
    out_stair: *mut i32,
    out_stair_fall: *mut i32,
    out_sloping: *mut i32,
    out_up: *mut i32,
    out_down: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out.is_null()
            || out_stair.is_null()
            || out_stair_fall.is_null()
            || out_sloping.is_null()
            || out_up.is_null()
            || out_down.is_null()
            || (fall != 0 && fall != 1)
            || (ignore_aetherium != 0 && ignore_aetherium != 1)
        {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match slope_collision(
            grid,
            px,
            py,
            vx,
            vy,
            width,
            height,
            gravity,
            fall != 0,
            ignore_aetherium != 0,
            max_x,
            max_y,
        ) {
            Ok((v, s, sf, sl, u, d)) => {
                unsafe {
                    for (i, n) in v.iter().enumerate() {
                        *out.add(i) = *n;
                    }
                    *out_stair = s as i32;
                    *out_stair_fall = sf as i32;
                    *out_sloping = sl as i32;
                    *out_up = u as i32;
                    *out_down = d as i32;
                }
                OK
            }
            Err(e) => e,
        }
    })
}

#[derive(Clone, Copy, Default)]
pub(crate) struct ComposeState {
    up: bool,
    down: bool,
    stair: bool,
    stair_fall: bool,
    sloping: bool,
}
impl ComposeState {
    /// The `Collision.up` / `down` the last composed call wrote.
    pub(crate) fn up_down(&self) -> (bool, bool) {
        (self.up, self.down)
    }
    fn from_ffi(v: TrsCollisionState) -> Result<Self, i32> {
        if [v.up, v.down, v.stair, v.stair_fall, v.sloping]
            .iter()
            .any(|n| *n != 0 && *n != 1)
        {
            return Err(BAD_ARGUMENT);
        }
        Ok(Self {
            up: v.up != 0,
            down: v.down != 0,
            stair: v.stair != 0,
            stair_fall: v.stair_fall != 0,
            sloping: v.sloping != 0,
        })
    }
    fn ffi(self) -> TrsCollisionState {
        TrsCollisionState {
            up: self.up as i32,
            down: self.down as i32,
            stair: self.stair as i32,
            stair_fall: self.stair_fall as i32,
            sloping: self.sloping as i32,
        }
    }
}

pub(crate) fn compose_tile(
    grid: &Grid,
    s: &mut ComposeState,
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    w: i32,
    h: i32,
    fall: bool,
    fall2: bool,
    grav: i32,
    max_x: i32,
    max_y: i32,
) -> Result<(f32, f32), i32> {
    let (x, y, u, d) = tile_collision(
        grid,
        MOVEMENT_TILE,
        px,
        py,
        vx,
        vy,
        w,
        h,
        fall,
        fall2,
        grav,
        false,
        false,
        true,
        max_x,
        max_y,
    )?;
    s.up = u;
    s.down = d;
    Ok((x, y))
}
fn compose_slope(
    grid: &Grid,
    s: &mut ComposeState,
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    w: i32,
    h: i32,
    gravity: f32,
    fall: bool,
    max_x: i32,
    max_y: i32,
) -> Result<[f32; 4], i32> {
    let (v, st, sf, sl, u, d) = slope_collision(
        grid, px, py, vx, vy, w, h, gravity, fall, false, max_x, max_y,
    )?;
    s.stair = st;
    s.stair_fall = sf;
    s.sloping = sl;
    s.up = u;
    s.down = d;
    Ok(v)
}

pub(crate) fn any_collision(
    grid: &Grid,
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    w: i32,
    h: i32,
    types: Option<&[u8]>,
    even_actuated: bool,
    max_x: i32,
    max_y: i32,
) -> Result<(f32, f32), i32> {
    if max_x <= 0 || max_y < 40 || max_x as usize > grid.width || max_y as usize > grid.height {
        return Err(BAD_ARGUMENT);
    }
    let (mut x0, mut x1, mut y0, mut y1) = (
        ((px / 16.0) as i32) - 1,
        (((px + w as f32) / 16.0) as i32) + 2,
        ((py / 16.0) as i32) - 1,
        (((py + h as f32) / 16.0) as i32) + 2,
    );
    if x0 < 0 {
        x0 = 0
    }
    if x1 > max_x {
        x1 = max_x
    }
    if y0 < 0 {
        y0 = 0
    }
    if y1 > max_y - 40 {
        y1 = max_y - 40
    }
    let (nx, ny) = (px + vx, py + vy);
    let (mut rx, mut ry) = (vx, vy);
    let (mut sx, mut sy, mut vert_x, mut vert_y) = (-1, -1, -1, -1);
    for x in x0..x1 {
        for y in y0..y1 {
            if x < 0 || y < 0 || x >= max_x || y >= max_y {
                return Err(BAD_ARGUMENT);
            }
            let t = grid.records[x as usize * grid.height + y as usize];
            if t.present == 0
                || t.s_header & 0x20 == 0
                || (!even_actuated && t.s_header & 0x40 != 0)
            {
                continue;
            }
            let ty = t.tile_type as usize;
            if let Some(table) = types {
                let Some(&allowed) = table.get(ty) else {
                    return Err(BAD_ARGUMENT);
                };
                if allowed == 0 {
                    continue;
                }
            }
            let tx = (x * 16) as f32;
            let mut top = (y * 16) as f32;
            let mut th = 16.0;
            if t.s_header & 0x400 != 0 {
                top += 8.0;
                th -= 8.0
            }
            if nx + w as f32 <= tx || nx >= tx + 16.0 || ny + h as f32 <= top || ny >= top + th {
                continue;
            }
            if py + h as f32 <= top {
                vert_x = x;
                vert_y = y;
                if vert_x != sx {
                    ry = top - (py + h as f32)
                }
            } else {
                let solid_top = *grid.solid_top.get(ty).ok_or(BAD_ARGUMENT)? != 0;
                if px + w as f32 <= tx && !solid_top {
                    sx = x;
                    sy = y;
                    if sy != vert_y {
                        rx = tx - (px + w as f32)
                    }
                    if vert_x == sx {
                        ry = vy
                    }
                } else if px >= tx + 16.0 && !solid_top {
                    sx = x;
                    sy = y;
                    if sy != vert_y {
                        rx = tx + 16.0 - px
                    }
                    if vert_x == sx {
                        ry = vy
                    }
                } else if py >= top + th && !solid_top {
                    vert_x = x;
                    vert_y = y;
                    ry = top + th - py + 0.01;
                    if vert_y == sy {
                        rx = vx + 0.01
                    }
                }
            }
        }
    }
    Ok((rx, ry))
}

fn advanced_collision(
    grid: &Grid,
    ignored: &[u8],
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    w: i32,
    h: i32,
    fall: bool,
    fall2: bool,
    grav: i32,
    max_x: i32,
    max_y: i32,
) -> Result<(f32, f32, bool, bool), i32> {
    if max_x <= 0
        || max_y < 40
        || max_x as usize > grid.width
        || max_y as usize > grid.height
        || grid.solid.len() != grid.solid_top.len()
    {
        return Err(BAD_ARGUMENT);
    }
    let clamp = |v: i32, lo: i32, hi: i32| v.max(lo).min(hi);
    let x0 = clamp((px / 16.0) as i32 - 1, 0, max_x - 1);
    let x1 = clamp(((px + w as f32) / 16.0) as i32 + 2, 0, max_x - 1);
    let y0 = clamp((py / 16.0) as i32 - 1, 0, max_y - 40);
    let y1 = clamp(((py + h as f32) / 16.0) as i32 + 2, 0, max_y - 40);
    let (nx, ny) = (px + vx, py + vy);
    let (mut rx, mut ry) = (vx, vy);
    let (mut sx, mut sy, mut vert_x, mut vert_y) = (-1, -1, -1, -1);
    let mut nearest = ((y1 + 3) * 16) as f32;
    let (mut up, mut down) = (false, false);
    for x in x0..x1 {
        for y in y0..y1 {
            let t = grid.records[x as usize * grid.height + y as usize];
            if t.present == 0 || t.s_header & 0x20 == 0 || t.s_header & 0x40 != 0 {
                continue;
            }
            let ty = t.tile_type as usize;
            let Some(&skip) = ignored.get(ty) else {
                return Err(BAD_ARGUMENT);
            };
            let solid = *grid.solid.get(ty).ok_or(BAD_ARGUMENT)? != 0;
            let solid_top = grid.solid_top[ty] != 0;
            if skip != 0 || (!solid && (!solid_top || t.frame_y != 0)) {
                continue;
            }
            let tx = (x * 16) as f32;
            let mut top = (y * 16) as f32;
            let mut th = 16.0;
            if t.s_header & 0x400 != 0 {
                top += 8.0;
                th -= 8.0
            }
            if nx + w as f32 <= tx || nx >= tx + 16.0 || ny + h as f32 <= top || ny >= top + th {
                continue;
            }
            let slope = i32::from((t.s_header & 0x7000) >> 12);
            let mut top_slope = false;
            let mut slope_skip = false;
            if slope > 2 {
                if slope == 3 && py + vx.abs() >= top && px >= tx {
                    slope_skip = true
                }
                if slope == 4 && py + vx.abs() >= top && px + w as f32 <= tx + 16.0 {
                    slope_skip = true
                }
            } else if slope > 0 {
                top_slope = true;
                if slope == 1 && py + h as f32 - vx.abs() <= top + th && px >= tx {
                    slope_skip = true
                }
                if slope == 2 && py + h as f32 - vx.abs() <= top + th && px + w as f32 <= tx + 16.0
                {
                    slope_skip = true
                }
            }
            if slope_skip {
                continue;
            }
            if py + h as f32 <= top {
                down = true;
                if ((!solid_top || !fall) || !(vy <= 1.0 || fall2)) && nearest > top {
                    vert_x = x;
                    vert_y = y;
                    if th < 16.0 {
                        vert_y += 1
                    }
                    if vert_x != sx && !top_slope {
                        ry = top - (py + h as f32) + if grav == -1 { -0.01 } else { 0.0 };
                        nearest = top
                    }
                }
            } else if px + w as f32 <= tx && !solid_top {
                if x == 0 {
                    return Err(BAD_ARGUMENT);
                }
                let n = grid.records[(x - 1) as usize * grid.height + y as usize];
                let ns = if n.present == 0 {
                    0
                } else {
                    (n.s_header & 0x7000) >> 12
                };
                if ns != 2 && ns != 4 {
                    sx = x;
                    sy = y;
                    if sy != vert_y {
                        rx = tx - (px + w as f32)
                    }
                    if vert_x == sx {
                        ry = vy
                    }
                }
            } else if px >= tx + 16.0 && !solid_top {
                if x + 1 >= max_x {
                    return Err(BAD_ARGUMENT);
                }
                let n = grid.records[(x + 1) as usize * grid.height + y as usize];
                let ns = if n.present == 0 {
                    0
                } else {
                    (n.s_header & 0x7000) >> 12
                };
                if ns != 1 && ns != 3 {
                    sx = x;
                    sy = y;
                    if sy != vert_y {
                        rx = tx + 16.0 - px
                    }
                    if vert_x == sx {
                        ry = vy
                    }
                }
            } else if py >= top + th && !solid_top {
                up = true;
                vert_x = x;
                vert_y = y;
                ry = top + th - py + if grav == 1 { 0.01 } else { 0.0 };
                if vert_y == sy {
                    rx = vx
                }
            }
        }
    }
    Ok((rx, ry, up, down))
}

#[no_mangle]
pub extern "C" fn trs_any_collision(
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    w: i32,
    h: i32,
    even: i32,
    max_x: i32,
    max_y: i32,
    out_x: *mut f32,
    out_y: *mut f32,
) -> i32 {
    crate::guard(|| {
        if out_x.is_null() || out_y.is_null() || (even != 0 && even != 1) {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match any_collision(g, px, py, vx, vy, w, h, None, even != 0, max_x, max_y) {
            Ok((x, y)) => {
                unsafe {
                    *out_x = x;
                    *out_y = y
                }
                OK
            }
            Err(e) => e,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_any_collision_specific(
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    w: i32,
    h: i32,
    types: *const u8,
    types_len: i32,
    even: i32,
    max_x: i32,
    max_y: i32,
    out_x: *mut f32,
    out_y: *mut f32,
) -> i32 {
    if crate::ffi_slice::is_bad(types, types_len as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if out_x.is_null()
            || out_y.is_null()
            || types_len < 0
            || (types_len > 0 && types.is_null())
            || (even != 0 && even != 1)
        {
            return BAD_ARGUMENT;
        }
        let rules = if types_len == 0 {
            &[][..]
        } else {
            unsafe { crate::ffi_slice::slice(types, types_len as usize) }
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match any_collision(
            g,
            px,
            py,
            vx,
            vy,
            w,
            h,
            Some(rules),
            even != 0,
            max_x,
            max_y,
        ) {
            Ok((x, y)) => {
                unsafe {
                    *out_x = x;
                    *out_y = y
                }
                OK
            }
            Err(e) => e,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_advanced_tile_collision(
    ignored: *const u8,
    ignored_len: i32,
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    w: i32,
    h: i32,
    fall: i32,
    fall2: i32,
    grav: i32,
    max_x: i32,
    max_y: i32,
    out_x: *mut f32,
    out_y: *mut f32,
    out_up: *mut i32,
    out_down: *mut i32,
) -> i32 {
    if crate::ffi_slice::is_bad(ignored, ignored_len as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if out_x.is_null()
            || out_y.is_null()
            || out_up.is_null()
            || out_down.is_null()
            || ignored_len < 0
            || (ignored_len > 0 && ignored.is_null())
            || [fall, fall2].iter().any(|v| *v != 0 && *v != 1)
            || !(grav == -1 || grav == 1)
        {
            return BAD_ARGUMENT;
        }
        let rules = if ignored_len == 0 {
            &[][..]
        } else {
            unsafe { crate::ffi_slice::slice(ignored, ignored_len as usize) }
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match advanced_collision(
            g,
            rules,
            px,
            py,
            vx,
            vy,
            w,
            h,
            fall != 0,
            fall2 != 0,
            grav,
            max_x,
            max_y,
        ) {
            Ok((x, y, u, d)) => {
                unsafe {
                    *out_x = x;
                    *out_y = y;
                    *out_up = u as i32;
                    *out_down = d as i32
                }
                OK
            }
            Err(e) => e,
        }
    })
}

fn tile_collision_steps(
    grid: &Grid,
    s: &mut ComposeState,
    px: f32,
    py: f32,
    dx: f32,
    dy: f32,
    amount: f32,
    w: i32,
    h: i32,
    max_x: i32,
    max_y: i32,
) -> Result<f32, i32> {
    let step = 16.0f32;
    let shifted_x = px + 1.0;
    let sw = w - 1;
    let mut traveled = 0.0f32;
    while traveled < amount {
        let ox = dx * traveled;
        let oy = dy * traveled;
        let pos_x = px + ox;
        let pos_y = py + oy;
        let slope_x = shifted_x + ox;
        let slope_y = py + oy;
        let chunk = step.min(amount - traveled);
        let mx = dx * chunk;
        let my = dy * chunk;
        let v = compose_slope(
            grid, s, slope_x, slope_y, mx, my, sw, h, 0.0, false, max_x, max_y,
        )?;
        if v[0] != slope_x || v[1] != slope_y || v[2] != mx || v[3] != my {
            return Ok(
                traveled + ((v[0] - slope_x).powi(2) + (v[1] - slope_y).powi(2)).sqrt() * -1.0
            );
        }
        let v = compose_slope(
            grid,
            s,
            slope_x + mx,
            slope_y + my,
            mx,
            my,
            sw,
            h,
            0.0,
            false,
            max_x,
            max_y,
        )?;
        if v[0] != slope_x + mx || v[1] != slope_y + my || v[2] != mx || v[3] != my {
            return Ok(traveled + chunk
                - ((v[0] - slope_x - mx).powi(2) + (v[1] - slope_y - my).powi(2)).sqrt());
        }
        let (vx, vy) = compose_tile(
            grid, s, pos_x, pos_y, mx, my, w, h, false, false, 1, max_x, max_y,
        )?;
        if vx != mx || vy != my {
            return Ok(traveled + (vx * vx + vy * vy).sqrt());
        }
        traveled += step;
    }
    Ok(amount)
}

/// `Collision.TryChangingSizeFromBottomCenter(hitbox, tw, th, out changedHitbox)` for native callers holding the grid
/// (plans/61: the mount's dismount and size checks). `flags` are the `Collision` result statics in and out, in the order
/// `up`, `down`, `stair`, `stairFall`, `sloping` (the composed collision calls write them as pristine's do).
pub(crate) fn try_changing_size_from_bottom_center(
    grid: &Grid,
    flags: &mut [bool; 5],
    hit: TrsRectangle,
    tw: i32,
    th: i32,
    max_x: i32,
    max_y: i32,
) -> Result<(bool, TrsRectangle), i32> {
    let mut s = ComposeState { up: flags[0], down: flags[1], stair: flags[2], stair_fall: flags[3], sloping: flags[4] };
    let out = try_change_size(grid, &mut s, hit, tw, th, max_x, max_y)?;
    *flags = [s.up, s.down, s.stair, s.stair_fall, s.sloping];
    Ok(out)
}

fn try_change_size(
    grid: &Grid,
    s: &mut ComposeState,
    hit: TrsRectangle,
    tw: i32,
    th: i32,
    max_x: i32,
    max_y: i32,
) -> Result<(bool, TrsRectangle), i32> {
    let mut r = hit;
    let dh = th - hit.height;
    if dh > 0 {
        let down = tile_collision_steps(
            grid, s, r.x as f32, r.y as f32, 0.0, 1.0, dh as f32, r.width, r.height, max_x, max_y,
        )? as i32;
        let up = tile_collision_steps(
            grid, s, r.x as f32, r.y as f32, 0.0, -1.0, dh as f32, r.width, r.height, max_x, max_y,
        )? as i32;
        if up + down < dh {
            return Ok((false, r));
        }
        let mut a = dh.min(up);
        let mut b = 0;
        let mut left = dh - a - b;
        a += (left).min(up - a);
        left = dh - a - b;
        b += left.min(down - b);
        r.y -= a;
        r.height += a + b;
    } else {
        r.y -= dh;
        r.height = th;
    }
    let dw = tw - hit.width;
    if dw > 0 {
        let right = tile_collision_steps(
            grid, s, r.x as f32, r.y as f32, 1.0, 0.0, dw as f32, r.width, r.height, max_x, max_y,
        )? as i32;
        let left_free = tile_collision_steps(
            grid, s, r.x as f32, r.y as f32, -1.0, 0.0, dw as f32, r.width, r.height, max_x, max_y,
        )? as i32;
        if left_free + right < dw {
            return Ok((false, r));
        }
        let seed = (dw / 2).min(left_free.min(right));
        let (mut a, mut b) = (seed, seed);
        let mut left = dw - a - b;
        a += left.min(left_free - a);
        left = dw - a - b;
        b += left.min(right - b);
        r.x -= a;
        r.width += a + b;
    } else {
        r.x += dw / 2;
        r.width = tw;
    }
    Ok((true, r))
}

fn clear_spot(
    grid: &Grid,
    s: &mut ComposeState,
    px: f32,
    py: f32,
    mag: f32,
    w: i32,
    h: i32,
    fall: bool,
    fall2: bool,
    grav: i32,
    card: bool,
    slopes: bool,
    max_x: i32,
    max_y: i32,
) -> Result<bool, i32> {
    if card {
        for (vx, vy) in [(mag, 0.0), (-mag, 0.0), (0.0, mag), (0.0, -mag)] {
            let got = compose_tile(
                grid,
                s,
                px - vx,
                py - vy,
                vx,
                vy,
                w,
                h,
                fall,
                fall2,
                grav,
                max_x,
                max_y,
            )?;
            if got != (vx, vy) {
                return Ok(false);
            }
        }
    }
    if slopes {
        for (vx, vy) in [(mag, 0.0), (-mag, 0.0), (0.0, mag), (0.0, -mag)] {
            let got = compose_slope(
                grid,
                s,
                px,
                py,
                vx,
                vy,
                w,
                h,
                grav as f32,
                fall,
                max_x,
                max_y,
            )?;
            if got != [px, py, vx, vy] {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn find_direction(
    grid: &Grid,
    s: &mut ComposeState,
    px: f32,
    py: f32,
    w: i32,
    h: i32,
    fall: bool,
    fall2: bool,
    grav: i32,
    max_x: i32,
    max_y: i32,
) -> Result<(bool, i32), i32> {
    for (dir, (vx, vy)) in [(16.0, 0.0), (-16.0, 0.0), (0.0, 16.0), (0.0, -16.0)]
        .into_iter()
        .enumerate()
    {
        if compose_tile(
            grid,
            s,
            px - vx,
            py - vy,
            vx,
            vy,
            w,
            h,
            fall,
            fall2,
            grav,
            max_x,
            max_y,
        )? != (vx, vy)
        {
            return Ok((true, dir as i32));
        }
    }
    Ok((false, -1))
}

fn find_tiles(
    grid: &Grid,
    s: &mut ComposeState,
    dir: i32,
    px: f32,
    py: f32,
    mag: f32,
    w: i32,
    h: i32,
    fall: bool,
    fall2: bool,
    grav: i32,
    card: bool,
    slopes: bool,
    max_x: i32,
    max_y: i32,
) -> Result<Vec<TrsPoint>, i32> {
    if !(0..=3).contains(&dir) {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    if dir >= 2 {
        let (vx, vy) = if dir == 2 { (0.0, mag) } else { (0.0, -mag) };
        let row = ((py + if dir == 2 { h as f32 } else { 0.0 }) as i32) / 16;
        let first = (16.0 - px % 16.0).min(w as f32);
        let mut off = first;
        let mut check = |off: f32, ww: i32, out: &mut Vec<TrsPoint>| -> Result<(), i32> {
            let x = px + off;
            if card
                && compose_tile(
                    grid,
                    s,
                    x - vx,
                    py - vy,
                    vx,
                    vy,
                    ww,
                    h,
                    fall,
                    fall2,
                    grav,
                    max_x,
                    max_y,
                )? != (vx, vy)
            {
                out.push(TrsPoint {
                    x: (x as i32) / 16,
                    y: row,
                });
            } else if slopes {
                let v = compose_slope(
                    grid,
                    s,
                    x,
                    py,
                    vx,
                    vy,
                    ww,
                    h,
                    grav as f32,
                    fall,
                    max_x,
                    max_y,
                )?;
                if v[1] != py || v[2] != vx || v[3] != vy {
                    out.push(TrsPoint {
                        x: (x as i32) / 16,
                        y: row,
                    });
                }
            }
            Ok(())
        };
        check(0.0, first as i32, &mut out)?;
        while off + 16.0 <= (w - 16) as f32 {
            check(off, 16, &mut out)?;
            off += 16.0;
        }
        check(off, w - off as i32, &mut out)?;
    } else {
        let (vx, vy) = if dir == 0 { (mag, 0.0) } else { (-mag, 0.0) };
        let col = ((px + if dir == 0 { w as f32 } else { 0.0 }) as i32) / 16;
        let first = (16.0 - py % 16.0).min(h as f32);
        let mut off = first;
        let mut check = |off: f32, hh: i32, out: &mut Vec<TrsPoint>| -> Result<(), i32> {
            let y = py + off;
            if card
                && compose_tile(
                    grid,
                    s,
                    px - vx,
                    y - vy,
                    vx,
                    vy,
                    w,
                    hh,
                    fall,
                    fall2,
                    grav,
                    max_x,
                    max_y,
                )? != (vx, vy)
            {
                out.push(TrsPoint {
                    x: col,
                    y: (y as i32) / 16,
                });
            } else if slopes {
                let v = compose_slope(
                    grid,
                    s,
                    px,
                    y,
                    vx,
                    vy,
                    w,
                    hh,
                    grav as f32,
                    fall,
                    max_x,
                    max_y,
                )?;
                if v[0] != px || v[2] != vx || v[3] != vy {
                    out.push(TrsPoint {
                        x: col,
                        y: (y as i32) / 16,
                    });
                }
            }
            Ok(())
        };
        check(0.0, first as i32, &mut out)?;
        while off + 16.0 <= (h - 16) as f32 {
            check(off, 16, &mut out)?;
            off += 16.0;
        }
        check(off, h - off as i32, &mut out)?;
    }
    Ok(out)
}

pub(crate) fn build_contacts(
    grid: &Grid,
    px: f32,
    py: f32,
    w: i32,
    h: i32,
    max_x: i32,
    max_y: i32,
) -> Result<Vec<TrsTileContact>, i32> {
    if max_x <= 0
        || max_y < 40
        || max_x as usize > grid.width
        || max_y as usize > grid.height
        || grid.solid.len() != grid.solid_top.len()
    {
        return Err(BAD_ARGUMENT);
    }
    let (px, py) = (px as i32 as f32, py as i32 as f32);
    let clamp = |v: i32, lo: i32, hi: i32| v.max(lo).min(hi);
    let x0 = clamp(((px - 1.0) / 16.0) as i32 - 1, 0, max_x - 1);
    let x1 = clamp(((px + 1.0 + w as f32) / 16.0) as i32 + 1, 0, max_x - 1);
    let y0 = clamp(((py - 1.0) / 16.0) as i32 - 1, 0, max_y - 40);
    let y1 = clamp(((py + 3.0 + h as f32) / 16.0) as i32 + 1, 0, max_y - 40);
    let mut out = Vec::new();
    let mut add = |side: i32, x: i32, y: i32, ty: usize, sl: i32, ov: i32| {
        out.push(TrsTileContact {
            side,
            overlap: ov,
            x,
            y,
            slope: sl,
            tile_type: ty as i32,
        })
    };
    for x in x0..x1 {
        for y in y0..y1 {
            let t = grid.records[x as usize * grid.height + y as usize];
            if t.present == 0 || t.s_header & 0x60 != 0x20 {
                continue;
            }
            let ty = t.tile_type as usize;
            if ty >= grid.solid.len() {
                return Err(BAD_ARGUMENT);
            }
            if !(grid.solid[ty] != 0 || (grid.solid_top[ty] != 0 && t.frame_y == 0)) {
                continue;
            }
            let tx = (x * 16) as f32;
            let mut top = (y * 16) as f32;
            let mut th = 16.0;
            if t.s_header & 0x400 != 0 {
                top += 8.0;
                th -= 8.0;
            }
            let sl = i32::from((t.s_header & 0x7000) >> 12);
            if (px - (tx + 16.0)).abs() < 0.1
                && py + h as f32 > top
                && py < top + th
                && sl != 3
                && sl != 1
            {
                let ov = ((py + h as f32).min(top + th) - py.max(top) + 0.5).max(1.0) as i32;
                add(0, x, y, ty, sl, ov);
            }
            if (px + w as f32 - tx).abs() < 0.1
                && py + h as f32 > top
                && py < top + th
                && sl != 4
                && sl != 2
            {
                let ov = ((py + h as f32).min(top + th) - py.max(top) + 0.5).max(1.0) as i32;
                add(1, x, y, ty, sl, ov);
            }
            if py + 3.0 + h as f32 <= top || py - 1.0 >= top + th {
                continue;
            }
            if px + w as f32 > tx && px < tx + 16.0 {
                let ov = ((px + w as f32).min(tx + 16.0) - px.max(tx) + 0.5).max(1.0) as i32;
                match sl {
                    0 => {
                        if (py - (top + th)).abs() < 0.1 {
                            add(2, x, y, ty, sl, ov)
                        }
                        if (py + h as f32 - top).abs() < 0.1 {
                            add(3, x, y, ty, sl, ov)
                        }
                    }
                    1 => {
                        if (py - (top + th)).abs() < 0.1 {
                            add(2, x, y, ty, sl, ov)
                        }
                        let d = (px - tx).max(0.0);
                        let b = py + h as f32;
                        if b - top > -0.1 && b - (top + d) < 0.1 {
                            add(3, x, y, ty, sl, ov)
                        }
                    }
                    2 => {
                        if (py - (top + th)).abs() < 0.1 {
                            add(2, x, y, ty, sl, ov)
                        }
                        let d = (tx + 16.0 - (px + w as f32)).max(0.0);
                        let b = py + h as f32;
                        if b - top > -0.1 && b - (top + d) < 0.1 {
                            add(3, x, y, ty, sl, ov)
                        }
                    }
                    3 => {
                        let d = (px - tx).max(0.0);
                        if (py - (top + th - d)).abs() < 0.1 {
                            add(2, x, y, ty, sl, ov)
                        }
                        if (py + h as f32 - top).abs() < 0.1 {
                            add(3, x, y, ty, sl, ov)
                        }
                    }
                    4 => {
                        let d = (tx + 16.0 - (px + w as f32)).max(0.0);
                        if (py - (top + th - d)).abs() < 0.1 {
                            add(2, x, y, ty, sl, ov)
                        }
                        if (py + h as f32 - top).abs() < 0.1 {
                            add(3, x, y, ty, sl, ov)
                        }
                    }
                    _ => {}
                }
            } else if px + 3.0 + w as f32 > tx && px - 3.0 < tx + 16.0 && py < top {
                let side = if tx < px { 4 } else { 5 };
                if sl == 0 || sl == 3 || sl == 4 || (sl == 1 && side == 5) || (sl == 2 && side == 4)
                {
                    add(side, x, y, ty, sl, 0);
                }
            }
        }
    }
    Ok(out)
}

fn write_slice<T: Copy>(values: &[T], out: *mut T, cap: i32, count: *mut i32) -> i32 {
    if count.is_null() || cap < 0 {
        return BAD_ARGUMENT;
    }
    unsafe {
        *count = values.len() as i32;
    }
    if values.len() > cap as usize {
        return WRONG_SIZE;
    }
    if !values.is_empty() && out.is_null() {
        return BAD_ARGUMENT;
    }
    if !values.is_empty() {
        unsafe {
            std::ptr::copy_nonoverlapping(values.as_ptr(), out, values.len());
        }
    }
    OK
}

#[no_mangle]
pub extern "C" fn trs_build_tile_contacts(
    px: f32,
    py: f32,
    w: i32,
    h: i32,
    max_x: i32,
    max_y: i32,
    out: *mut TrsTileContact,
    cap: i32,
    count: *mut i32,
) -> i32 {
    crate::guard(|| {
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match build_contacts(g, px, py, w, h, max_x, max_y) {
            Ok(v) => write_slice(&v, out, cap, count),
            Err(e) => e,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_tile_collision_steps(
    px: f32,
    py: f32,
    dx: f32,
    dy: f32,
    amount: f32,
    w: i32,
    h: i32,
    max_x: i32,
    max_y: i32,
    initial: TrsCollisionState,
    out_result: *mut f32,
    out_state: *mut TrsCollisionState,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() || out_state.is_null() {
            return BAD_ARGUMENT;
        }
        let Ok(mut s) = ComposeState::from_ffi(initial) else {
            return BAD_ARGUMENT;
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match tile_collision_steps(g, &mut s, px, py, dx, dy, amount, w, h, max_x, max_y) {
            Ok(v) => {
                unsafe {
                    *out_result = v;
                    *out_state = s.ffi();
                }
                OK
            }
            Err(e) => e,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_try_change_size(
    hit: TrsRectangle,
    tw: i32,
    th: i32,
    max_x: i32,
    max_y: i32,
    initial: TrsCollisionState,
    out_result: *mut i32,
    out_rect: *mut TrsRectangle,
    out_state: *mut TrsCollisionState,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() || out_rect.is_null() || out_state.is_null() {
            return BAD_ARGUMENT;
        }
        let Ok(mut s) = ComposeState::from_ffi(initial) else {
            return BAD_ARGUMENT;
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match try_change_size(g, &mut s, hit, tw, th, max_x, max_y) {
            Ok((v, r)) => {
                unsafe {
                    *out_result = v as i32;
                    *out_rect = r;
                    *out_state = s.ffi();
                }
                OK
            }
            Err(e) => e,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_is_clear_spot(
    px: f32,
    py: f32,
    mag: f32,
    w: i32,
    h: i32,
    fall: i32,
    fall2: i32,
    grav: i32,
    card: i32,
    slopes: i32,
    max_x: i32,
    max_y: i32,
    initial: TrsCollisionState,
    out_result: *mut i32,
    out_state: *mut TrsCollisionState,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null()
            || out_state.is_null()
            || [fall, fall2, card, slopes]
                .iter()
                .any(|v| *v != 0 && *v != 1)
        {
            return BAD_ARGUMENT;
        }
        let Ok(mut s) = ComposeState::from_ffi(initial) else {
            return BAD_ARGUMENT;
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match clear_spot(
            g,
            &mut s,
            px,
            py,
            mag,
            w,
            h,
            fall != 0,
            fall2 != 0,
            grav,
            card != 0,
            slopes != 0,
            max_x,
            max_y,
        ) {
            Ok(v) => {
                unsafe {
                    *out_result = v as i32;
                    *out_state = s.ffi();
                }
                OK
            }
            Err(e) => e,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_find_collision_tiles(
    dir: i32,
    px: f32,
    py: f32,
    mag: f32,
    w: i32,
    h: i32,
    fall: i32,
    fall2: i32,
    grav: i32,
    card: i32,
    slopes: i32,
    max_x: i32,
    max_y: i32,
    initial: TrsCollisionState,
    out: *mut TrsPoint,
    cap: i32,
    count: *mut i32,
    out_state: *mut TrsCollisionState,
) -> i32 {
    crate::guard(|| {
        if out_state.is_null()
            || [fall, fall2, card, slopes]
                .iter()
                .any(|v| *v != 0 && *v != 1)
        {
            return BAD_ARGUMENT;
        }
        let Ok(mut s) = ComposeState::from_ffi(initial) else {
            return BAD_ARGUMENT;
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match find_tiles(
            g,
            &mut s,
            dir,
            px,
            py,
            mag,
            w,
            h,
            fall != 0,
            fall2 != 0,
            grav,
            card != 0,
            slopes != 0,
            max_x,
            max_y,
        ) {
            Ok(v) => {
                let status = write_slice(&v, out, cap, count);
                if status == OK {
                    unsafe {
                        *out_state = s.ffi();
                    }
                }
                status
            }
            Err(e) => e,
        }
    })
}

#[no_mangle]
pub extern "C" fn trs_find_collision_direction(
    px: f32,
    py: f32,
    w: i32,
    h: i32,
    fall: i32,
    fall2: i32,
    grav: i32,
    max_x: i32,
    max_y: i32,
    initial: TrsCollisionState,
    out_result: *mut i32,
    out_dir: *mut i32,
    out_state: *mut TrsCollisionState,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null()
            || out_dir.is_null()
            || out_state.is_null()
            || [fall, fall2].iter().any(|v| *v != 0 && *v != 1)
        {
            return BAD_ARGUMENT;
        }
        let Ok(mut s) = ComposeState::from_ffi(initial) else {
            return BAD_ARGUMENT;
        };
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(g) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match find_direction(
            g,
            &mut s,
            px,
            py,
            w,
            h,
            fall != 0,
            fall2 != 0,
            grav,
            max_x,
            max_y,
        ) {
            Ok((v, d)) => {
                unsafe {
                    *out_result = v as i32;
                    *out_dir = d;
                    *out_state = s.ffi();
                }
                OK
            }
            Err(e) => e,
        }
    })
}

fn liquid_open(grid: &Grid, tile: TileRecord) -> Result<bool, i32> {
    let ty = tile.tile_type as usize;
    let Some(&solid) = grid.solid.get(ty) else {
        return Err(BAD_ARGUMENT);
    };
    Ok(tile.s_header & 0x20 == 0
        || tile.s_header & 0x40 != 0
        || solid == 0
        || grid.solid_top[ty] != 0)
}

struct NativeLiquidStore<'a> {
    width: usize,
    height: usize,
    records: &'a mut [TileRecord],
    solid: &'a [u8],
    solid_top: &'a [u8],
}

impl TileStore for NativeLiquidStore<'_> {
    fn tile(&self, x: i32, y: i32) -> Option<Tile> {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return None;
        }
        let record = self.records[x as usize * self.height + y as usize];
        if record.present == 0 {
            return None;
        }
        let ty = record.tile_type as usize;
        Some(Tile {
            liquid: record.liquid,
            liquid_type: liquid_kind(record),
            active: record.s_header & 0x60 == 0x20,
            solid: *self.solid.get(ty)? != 0,
            solid_top: *self.solid_top.get(ty)? != 0,
            skip_liquid: record.b_header3 & 0x10 != 0,
            checking_liquid: record.b_header3 & 8 != 0,
        })
    }

    fn set_tile(&mut self, x: i32, y: i32, tile: Tile) -> bool {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            return false;
        }
        let record = &mut self.records[x as usize * self.height + y as usize];
        if record.present == 0 {
            return false;
        }
        record.liquid = tile.liquid;
        record.b_header = (record.b_header & !0x60) | ((tile.liquid_type & 3) << 5);
        record.b_header3 = (record.b_header3 & !0x18)
            | if tile.checking_liquid { 8 } else { 0 }
            | if tile.skip_liquid { 0x10 } else { 0 };
        true
    }
}

fn pump_command(command: Command) -> TrsLiquidCommand {
    match command {
        Command::AddWater(x, y) => TrsLiquidCommand {
            kind: 1,
            x,
            y,
            ..Default::default()
        },
        Command::CheckInteraction(x, y, liquid_type) => TrsLiquidCommand {
            kind: 2,
            liquid_type,
            x,
            y,
            ..Default::default()
        },
        Command::RandomRoundUp30(x, y) => TrsLiquidCommand {
            kind: 3,
            x,
            y,
            ..Default::default()
        },
    }
}

/// Processes scheduler-selected entries directly against the native tile mirror until an entry
/// emits host work. The caller applies that ordered command batch and resumes at `cursor`.
/// Capacity failure rolls back the tile journal, entries, and cursor.
#[no_mangle]
pub extern "C" fn trs_liquid_pump_entries(
    entries: *mut TrsLiquidEntry,
    entry_count: i32,
    cursor: *mut i32,
    end: i32,
    state: *const TrsLiquidState,
    deltas: *mut LiquidPumpDelta,
    delta_capacity: i32,
    out_delta_count: *mut i32,
    commands: *mut TrsLiquidCommand,
    command_capacity: i32,
    out_command_count: *mut i32,
    out_processed: *mut i32,
) -> i32 {
    if crate::ffi_slice::is_bad(entries, entry_count as i32) { return BAD_ARGUMENT; }
    if crate::ffi_slice::is_bad(deltas, delta_capacity as i32) { return BAD_ARGUMENT; }
    if crate::ffi_slice::is_bad(commands, command_capacity as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if entries.is_null()
            || cursor.is_null()
            || state.is_null()
            || out_delta_count.is_null()
            || out_command_count.is_null()
            || out_processed.is_null()
            || entry_count < 0
            || end < 0
            || end > entry_count
            || delta_capacity < 0
            || command_capacity < 0
            || (delta_capacity > 0 && deltas.is_null())
            || (command_capacity > 0 && commands.is_null())
        {
            return BAD_ARGUMENT;
        }
        let start = unsafe { *cursor };
        if start < 0 || start > end {
            return BAD_ARGUMENT;
        }
        let raw_state = unsafe { *state };
        let raw_entries = unsafe { crate::ffi_slice::slice_mut(entries, entry_count as usize) };
        let original_entries = raw_entries[start as usize..end as usize].to_vec();
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_mut() else {
            return BAD_ARGUMENT;
        };
        if grid.solid.len() != grid.solid_top.len() {
            return BAD_ARGUMENT;
        }
        let mut journal = BTreeMap::<usize, TileRecord>::new();
        let mut emitted = Vec::<Command>::new();
        let mut at = start;
        while at < end {
            let raw = raw_entries[at as usize];
            if raw.x < 3
                || raw.y < 1
                || raw.x + 3 >= grid.width as i32
                || raw.y + 1 >= grid.height as i32
            {
                break;
            }
            for yy in raw.y - 1..=raw.y + 1 {
                for xx in raw.x - 3..=raw.x + 3 {
                    let index = xx as usize * grid.height + yy as usize;
                    journal.entry(index).or_insert(grid.records[index]);
                }
            }
            let mut entry = Entry {
                x: raw.x,
                y: raw.y,
                kill: raw.kill,
                delay: raw.delay,
            };
            let quick_fall = raw_state.quick_fall != 0;
            let center_index = raw.x as usize * grid.height + raw.y as usize;
            let skip = grid.records[center_index].b_header3 & 0x10 != 0;
            let mut pause_after_entry = false;
            if quick_fall {
                entry.delay = 10;
            }
            if !quick_fall && skip {
                grid.records[center_index].b_header3 &= !0x10;
                pause_after_entry = true;
            } else {
                let mut store = NativeLiquidStore {
                    width: grid.width,
                    height: grid.height,
                    records: &mut grid.records,
                    solid: &grid.solid,
                    solid_top: &grid.solid_top,
                };
                if liquid::update_entry(
                    &mut store,
                    &mut entry,
                    State {
                        underworld_layer: raw_state.underworld_layer,
                        quick_fall,
                        quick_settle: raw_state.quick_settle != 0,
                    },
                    &mut emitted,
                )
                .is_err()
                {
                    break;
                }
                if quick_fall {
                    grid.records[center_index].b_header3 &= !0x10;
                }
            }
            raw_entries[at as usize] = TrsLiquidEntry {
                x: entry.x,
                y: entry.y,
                kill: entry.kill,
                delay: entry.delay,
            };
            at += 1;
            if pause_after_entry || !emitted.is_empty() {
                break;
            }
        }
        propagate_alias_changes(grid, &mut journal);
        let changed: Vec<usize> = journal
            .iter()
            .filter_map(|(&i, original)| (grid.records[i] != *original).then_some(i))
            .collect();
        unsafe {
            *out_delta_count = changed.len() as i32;
            *out_command_count = emitted.len() as i32;
            *out_processed = at - start;
        }
        if changed.len() > delta_capacity as usize || emitted.len() > command_capacity as usize {
            for (i, original) in journal {
                grid.records[i] = original;
            }
            raw_entries[start as usize..end as usize].copy_from_slice(&original_entries);
            unsafe {
                *cursor = start;
            }
            return crate::liquid_bridge::OUTPUT_FULL;
        }
        if !changed.is_empty() {
            let out = unsafe { crate::ffi_slice::slice_mut(deltas, delta_capacity as usize) };
            for (dst, index) in out.iter_mut().zip(changed.iter().copied()) {
                let tile = grid.records[index];
                *dst = LiquidPumpDelta {
                    x: (index / grid.height) as i32,
                    y: (index % grid.height) as i32,
                    liquid: tile.liquid,
                    liquid_type: liquid_kind(tile),
                    flags: ((tile.b_header3 & 0x10 != 0) as u8)
                        | (((tile.b_header3 & 8 != 0) as u8) << 1),
                    reserved: 0,
                };
            }
        }
        if !emitted.is_empty() {
            let out =
                unsafe { crate::ffi_slice::slice_mut(commands, command_capacity as usize) };
            for (dst, command) in out.iter_mut().zip(emitted) {
                *dst = pump_command(command);
            }
        }
        unsafe {
            *cursor = at;
        }
        for index in changed {
            grid.dirty.insert(index, grid.records[index]);
        }
        OK
    })
}

/// Runs the decompiled `SettleWaterAt` core against the native mirror. The interaction with the
/// final cell remains an ordered host command because it can place/frame tiles and send network
/// messages. `commit=0` is transactional shadow mode; all native writes are rolled back.
#[no_mangle]
pub extern "C" fn trs_liquid_quick_settle_at(
    origin_x: i32,
    origin_y: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    generating_or_loading: i32,
    generating_world: i32,
    remix: i32,
    lava_line: i32,
    water_line: i32,
    rock_layer: f64,
    ocean_level: f64,
    beach_distance: i32,
    dungeon_force_water: i32,
    commit: i32,
    deltas: *mut LiquidDelta,
    delta_capacity: i32,
    out_delta_count: *mut i32,
    out_final_x: *mut i32,
    out_final_y: *mut i32,
    out_original_kind: *mut i32,
) -> i32 {
    if crate::ffi_slice::is_bad(deltas, delta_capacity as i32) { return BAD_ARGUMENT; }
    crate::guard(|| {
        if origin_x < 0
            || origin_y < 0
            || max_tiles_x <= 8
            || max_tiles_y <= 8
            || ![
                generating_or_loading,
                generating_world,
                remix,
                dungeon_force_water,
                commit,
            ]
            .iter()
            .all(|v| (0..=1).contains(v))
            || delta_capacity < 0
            || (delta_capacity > 0 && deltas.is_null())
            || out_delta_count.is_null()
            || out_final_x.is_null()
            || out_final_y.is_null()
            || out_original_kind.is_null()
        {
            return BAD_ARGUMENT;
        }
        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_mut() else {
            return BAD_ARGUMENT;
        };
        if max_tiles_x as usize > grid.width
            || max_tiles_y as usize > grid.height
            || grid.solid.len() != grid.solid_top.len()
        {
            return BAD_ARGUMENT;
        }
        let at = |g: &Grid, x: i32, y: i32| g.records[x as usize * g.height + y as usize];
        let original = at(grid, origin_x, origin_y);
        let original_kind = liquid_kind(original);
        unsafe {
            *out_final_x = origin_x;
            *out_final_y = origin_y;
            *out_original_kind = original_kind as i32;
            *out_delta_count = 0;
        }
        if original.liquid == 0 || (original.s_header & 0x20 != 0 && original.tile_type == 379) {
            return OK;
        }
        let mut journal = BTreeMap::new();
        let mut x = origin_x;
        let mut y = origin_y;
        let mut amount = original.liquid as i32;
        let mut kind = original_kind;
        record_liquid_change(grid, &mut journal, origin_x, origin_y, 0, original_kind);
        let mut first_column = true;
        loop {
            let mut below = at(grid, x, y + 1);
            let mut fell = false;
            while y < max_tiles_y - 5
                && below.liquid == 0
                && match liquid_open(grid, below) {
                    Ok(v) => v,
                    Err(e) => {
                        for (i, t) in &journal {
                            grid.records[*i] = *t;
                        }
                        return e;
                    }
                }
            {
                y += 1;
                fell = true;
                first_column = false;
                below = at(grid, x, y + 1);
            }
            if generating_or_loading != 0 && fell && kind != 2 && kind != 3 {
                if remix != 0 {
                    let ocean = y as f64 <= ocean_level
                        && (x < beach_distance || x > max_tiles_x - beach_distance);
                    kind = u8::from(
                        y > lava_line
                            && ((y as f64) < rock_layer - 80.0 || y > max_tiles_y - 350)
                            && !ocean,
                    );
                } else if y > water_line {
                    kind = 1;
                }
                if generating_world != 0 && dungeon_force_water != 0 {
                    kind = 0;
                }
            }
            let mut direction = -1;
            let mut distance = 0;
            let mut chosen_dir = -1;
            let mut chosen_distance = 0;
            let mut right_blocked = false;
            let mut left_blocked = false;
            let mut found_fall = false;
            loop {
                let here_x = x + distance * direction;
                if at(grid, here_x, y).liquid == 0 {
                    chosen_dir = direction;
                    chosen_distance = distance;
                }
                if direction == -1 && here_x < 5 {
                    left_blocked = true;
                } else if direction == 1 && here_x > max_tiles_x - 5 {
                    right_blocked = true;
                }
                below = at(grid, here_x, y + 1);
                if below.liquid != 0 && below.liquid != 255 && liquid_kind(below) == kind {
                    let moved = (255 - below.liquid as i32).min(amount);
                    record_liquid_change(
                        grid,
                        &mut journal,
                        here_x,
                        y + 1,
                        below.liquid + moved as u8,
                        kind,
                    );
                    amount -= moved;
                    if amount == 0 {
                        found_fall = false;
                        break;
                    }
                }
                let below_open = match liquid_open(grid, below) {
                    Ok(v) => v,
                    Err(e) => {
                        for (i, t) in &journal {
                            grid.records[*i] = *t;
                        }
                        return e;
                    }
                };
                if y < max_tiles_y - 5 && below.liquid == 0 && below_open {
                    found_fall = true;
                    break;
                }
                let next = at(grid, x + (distance + 1) * direction, y);
                let next_open = match liquid_open(grid, next) {
                    Ok(v) => v,
                    Err(e) => {
                        for (i, t) in &journal {
                            grid.records[*i] = *t;
                        }
                        return e;
                    }
                };
                if (next.liquid != 0 && (!first_column || direction != 1)) || !next_open {
                    if direction == 1 {
                        right_blocked = true;
                    } else {
                        left_blocked = true;
                    }
                }
                if left_blocked && right_blocked {
                    break;
                }
                if right_blocked {
                    direction = -1;
                    distance += 1;
                } else if left_blocked {
                    if direction == 1 {
                        distance += 1;
                    }
                    direction = 1;
                } else {
                    if direction == 1 {
                        distance += 1;
                    }
                    direction = -direction;
                }
            }
            x += chosen_distance * chosen_dir;
            if amount == 0 || !found_fall {
                break;
            }
            y += 1;
        }
        record_liquid_change(grid, &mut journal, x, y, amount as u8, kind);
        let count = journal.len();
        unsafe {
            *out_delta_count = count as i32;
            *out_final_x = x;
            *out_final_y = y;
        }
        if count > delta_capacity as usize {
            for (i, t) in &journal {
                grid.records[*i] = *t;
            }
            return crate::liquid_bridge::OUTPUT_FULL;
        }
        if count > 0 {
            let output = unsafe { crate::ffi_slice::slice_mut(deltas, delta_capacity as usize) };
            for (slot, (&index, _)) in output.iter_mut().zip(journal.iter()) {
                let xx = (index / grid.height) as i32;
                let yy = (index % grid.height) as i32;
                let tile = grid.records[index];
                *slot = LiquidDelta {
                    x: xx,
                    y: yy,
                    liquid: tile.liquid,
                    liquid_type: liquid_kind(tile),
                    reserved: [0; 2],
                };
            }
        }
        if commit == 0 {
            for (i, t) in &journal {
                grid.records[*i] = *t;
            }
        } else {
            for &index in journal.keys() {
                grid.dirty.insert(index, grid.records[index]);
            }
        }
        OK
    })
}

pub(crate) fn solid_collision(
    grid: &Grid,
    position_x: f32,
    position_y: f32,
    width: i32,
    height: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    accept_top_surfaces: bool,
) -> Result<bool, i32> {
    if max_tiles_x <= 0
        || max_tiles_y < 40
        || max_tiles_x as usize > grid.width
        || max_tiles_y as usize > grid.height
        || grid.solid.len() != grid.solid_top.len()
        || grid.solid.is_empty()
        || (accept_top_surfaces
            && (grid.platforms.len() != grid.solid.len() || grid.platform_frame_width <= 0))
    {
        return Err(BAD_ARGUMENT);
    }
    let clamp = |value: i32, min: i32, max: i32| value.max(min).min(max);
    let x0 = clamp((position_x / 16.0) as i32 - 1, 0, max_tiles_x - 1);
    let x1 = clamp(
        ((position_x + width as f32) / 16.0) as i32 + 2,
        0,
        max_tiles_x - 1,
    );
    let y0 = clamp((position_y / 16.0) as i32 - 1, 0, max_tiles_y - 40);
    let y1 = clamp(
        ((position_y + height as f32) / 16.0) as i32 + 2,
        0,
        max_tiles_y - 40,
    );
    for x in x0..x1 {
        for y in y0..y1 {
            let tile = grid.records[x as usize * grid.height + y as usize];
            if tile.present == 0 || tile.s_header & 0x40 != 0 || tile.s_header & 0x20 == 0 {
                continue;
            }
            let tile_type = tile.tile_type as usize;
            let Some(&solid) = grid.solid.get(tile_type) else {
                return Err(BAD_ARGUMENT);
            };
            let mut collides = solid != 0 && grid.solid_top[tile_type] == 0;
            if accept_top_surfaces {
                if grid.platforms[tile_type] == 0 {
                    collides |= grid.solid_top[tile_type] != 0 && tile.frame_y == 0;
                } else {
                    collides |= platform_proper_top_frame(tile.frame_x, grid.platform_frame_width);
                }
            }
            if !collides {
                continue;
            }
            let tile_x = (x * 16) as f32;
            let mut tile_y = (y * 16) as f32;
            let mut tile_height = 16.0f32;
            if tile.s_header & 0x400 != 0 {
                tile_y += 8.0;
                tile_height -= 8.0;
            }
            if position_x + width as f32 > tile_x
                && position_x < tile_x + 16.0
                && position_y + height as f32 > tile_y
                && position_y < tile_y + tile_height
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

pub(crate) fn projectile_solid_collision(position_x:f32,position_y:f32,width:i32,height:i32,max_tiles_x:i32,max_tiles_y:i32)->Result<bool,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());
    let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    solid_collision(grid,position_x,position_y,width,height,max_tiles_x,max_tiles_y,false)
}

pub(crate) fn projectile_wet_collision(position_x:f32,position_y:f32,width:i32,height:i32,max_tiles_x:i32,max_tiles_y:i32)->Result<bool,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());
    let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    wet_collision(grid,position_x,position_y,width,height,max_tiles_x,max_tiles_y).map(|value|value.0)
}

/// Native reader for the three-argument `Collision.SolidCollision` overload.
#[no_mangle]
pub extern "C" fn trs_solid_collision(
    position_x: f32,
    position_y: f32,
    width: i32,
    height: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match solid_collision(
            grid,
            position_x,
            position_y,
            width,
            height,
            max_tiles_x,
            max_tiles_y,
            false,
        ) {
            Ok(result) => {
                unsafe { *out_result = i32::from(result) };
                OK
            }
            Err(status) => status,
        }
    })
}

/// Native reader for the four-argument `Collision.SolidCollision` overload.
#[no_mangle]
pub extern "C" fn trs_solid_collision_with_top(
    position_x: f32,
    position_y: f32,
    width: i32,
    height: i32,
    accept_top_surfaces: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() || (accept_top_surfaces != 0 && accept_top_surfaces != 1) {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match solid_collision(
            grid,
            position_x,
            position_y,
            width,
            height,
            max_tiles_x,
            max_tiles_y,
            accept_top_surfaces != 0,
        ) {
            Ok(result) => {
                unsafe { *out_result = i32::from(result) };
                OK
            }
            Err(status) => status,
        }
    })
}

fn solid_tiles(
    grid: &Grid,
    start_x: i32,
    end_x: i32,
    start_y: i32,
    end_y: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    allow_top_surfaces: bool,
) -> Result<bool, i32> {
    if max_tiles_x <= 0
        || max_tiles_y < 40
        || max_tiles_x as usize > grid.width
        || max_tiles_y as usize > grid.height
        || grid.solid.len() != grid.solid_top.len()
        || grid.solid.is_empty()
    {
        return Err(BAD_ARGUMENT);
    }
    if start_x < 0 || end_x >= max_tiles_x || start_y < 0 || end_y >= max_tiles_y - 40 {
        return Ok(true);
    }
    for x in start_x..=end_x {
        for y in start_y..=end_y {
            let tile = grid.records[x as usize * grid.height + y as usize];
            if tile.present == 0 {
                return Ok(false);
            }
            if tile.s_header & 0x20 == 0 || tile.s_header & 0x40 != 0 {
                continue;
            }
            let tile_type = tile.tile_type as usize;
            let Some(&solid) = grid.solid.get(tile_type) else {
                return Err(BAD_ARGUMENT);
            };
            let mut collides = solid != 0 && grid.solid_top[tile_type] == 0;
            if allow_top_surfaces {
                collides |= grid.solid_top[tile_type] != 0 && tile.frame_y == 0;
            }
            if collides {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

// Collision.SolidTiles(Vector2 position, int width, int height).
pub(crate) fn projectile_solid_tiles_box(x:f32,y:f32,width:i32,height:i32)->Result<bool,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    solid_tiles(grid,(x/16.0)as i32,((x+width as f32)/16.0)as i32,(y/16.0)as i32,((y+height as f32)/16.0)as i32,grid.width as i32,grid.height as i32,false)
}

/// ABI 31 spawning: one cell of `Main.tile`, or None outside the grid or for a null entry (pristine would throw or
/// read a fresh tile; callers decide).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpawnCell {
    pub active: bool,
    pub nactive: bool,
    pub tile_type: u16,
    pub wall: u16,
    pub liquid: u8,
    /// 0 water, 1 lava, 2 honey, 3 shimmer (`(bTileHeader & 0x60) >> 5`).
    pub liquid_type: u8,
    pub frame_x: i16,
    pub frame_y: i16,
    pub solid: bool,
    pub solid_top: bool,
}

pub(crate) fn npc_spawn_cell(x: i32, y: i32) -> Result<Option<SpawnCell>, i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return Err(BAD_ARGUMENT) };
    if x < 0 || y < 0 || x as usize >= grid.width || y as usize >= grid.height {
        return Ok(None);
    }
    let tile = grid.records[x as usize * grid.height + y as usize];
    if tile.present == 0 {
        return Ok(None);
    }
    let t = tile.tile_type as usize;
    Ok(Some(SpawnCell {
        active: tile.s_header & 0x20 != 0,
        nactive: tile.s_header & 0x60 == 0x20,
        tile_type: tile.tile_type,
        wall: tile.wall,
        liquid: tile.liquid,
        liquid_type: (tile.b_header >> 5) & 3,
        frame_x: tile.frame_x,
        frame_y: tile.frame_y,
        solid: grid.solid.get(t).copied().unwrap_or(0) != 0,
        solid_top: grid.solid_top.get(t).copied().unwrap_or(0) != 0,
    }))
}

/// `WorldGen.SolidTile(x, y)` / `WorldGen.SolidTile3(x, y)` on the native grid (spawning).
pub(crate) fn npc_worldgen_solid_tile(x: i32, y: i32, three: bool) -> Result<bool, i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return Err(BAD_ARGUMENT) };
    worldgen_solid_tile(grid, if three { WG_SOLID_TILE_3 } else { WG_SOLID_TILE }, x, y, false, grid.width as i32, grid.height as i32)
}

/// `Collision.SolidTiles(startX, endX, startY, endY)` on the native grid (spawning).
pub(crate) fn npc_solid_tiles(start_x: i32, end_x: i32, start_y: i32, end_y: i32) -> Result<bool, i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return Err(BAD_ARGUMENT) };
    solid_tiles(grid, start_x, end_x, start_y, end_y, grid.width as i32, grid.height as i32, false)
}

pub(crate) fn projectile_solid_tiles_point(world_x: f32, world_y: f32) -> Result<bool, i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else {
        return Err(BAD_ARGUMENT);
    };
    let x = (world_x as i32) / 16;
    let y = (world_y as i32) / 16;
    solid_tiles(grid, x, x, y, y, grid.width as i32, grid.height as i32, false)
}

pub(crate) fn projectile_flint_surface(x:i32, mut y:i32, ceiling:bool)->Result<Option<i32>,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    let walkable=|x:i32,y:i32|->Result<bool,i32>{if x<0||y<0||x as usize>=grid.width||y as usize>=grid.height{return Ok(false)}let tile=grid.records[x as usize*grid.height+y as usize];if tile.present==0{return Ok(true)}let index=tile.tile_type as usize;let Some(&solid)=grid.solid.get(index)else{return Err(BAD_ARGUMENT)};Ok(tile.s_header&0x20!=0&&tile.s_header&0x40==0&&solid!=0)};
    if ceiling{for _ in 0..10{if y>grid.height as i32-10||!walkable(x,y)?{break}y+=1}for _ in 0..10{if y<10||walkable(x,y)?{break}y-=1}}
    else{for _ in 0..10{if y<10||!walkable(x,y)?{break}y-=1}for _ in 0..10{if y>grid.height as i32-10||walkable(x,y)?{break}y+=1}}
    Ok(if walkable(x,y)?{Some(y)}else{None})
}

pub(crate) fn projectile_tile_collision_basic(position_x:f32,position_y:f32,velocity_x:f32,velocity_y:f32,width:i32,height:i32,max_tiles_x:i32,max_tiles_y:i32)->Result<(f32,f32),i32>{let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};let(x,y,_,_)=tile_collision(grid,MOVEMENT_TILE,position_x,position_y,velocity_x,velocity_y,width,height,false,false,1,false,false,false,max_tiles_x,max_tiles_y)?;Ok((x,y))}

// NPC module (plans/56, N28-003): crate-level entry points for `npc.rs`, one per `Collision` overload the NPC AI uses.
// Defaults follow the C# signatures: TileCollision(fallThrough, fall2, gravDir, ignoreDoors=false,
// ignoreAetheriumPlatforms=false, hoik=true); SlopeCollision(gravity, fall, ignoreAetheriumPlatforms=false).
pub(crate) fn npc_tile_collision(px:f32,py:f32,vx:f32,vy:f32,width:i32,height:i32,fall_through:bool,fall2:bool,grav_dir:i32,max_x:i32,max_y:i32)->Result<(f32,f32,bool,bool),i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    tile_collision(grid,MOVEMENT_TILE,px,py,vx,vy,width,height,fall_through,fall2,grav_dir,false,false,true,max_x,max_y)
}
/// Player module (plans/58): `Collision.TileCollision` with every argument (`Player.TileCollision` passes gravDir and
/// hoik = the hitbox is larger than 16 pixels).
pub(crate) fn player_tile_collision(px:f32,py:f32,vx:f32,vy:f32,width:i32,height:i32,fall_through:bool,fall2:bool,grav_dir:i32,ignore_doors:bool,ignore_aetherium_platforms:bool,hoik:bool,max_x:i32,max_y:i32)->Result<(f32,f32,bool,bool),i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    tile_collision(grid,MOVEMENT_TILE,px,py,vx,vy,width,height,fall_through,fall2,grav_dir,ignore_doors,ignore_aetherium_platforms,hoik,max_x,max_y)
}
pub(crate) fn npc_slope_collision(px:f32,py:f32,vx:f32,vy:f32,width:i32,height:i32,gravity:f32,fall:bool,max_x:i32,max_y:i32)->Result<([f32;4],bool,bool,bool,bool,bool),i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    slope_collision(grid,px,py,vx,vy,width,height,gravity,fall,false,max_x,max_y)
}
pub(crate) fn npc_solid_collision(px:f32,py:f32,width:i32,height:i32,accept_top_surfaces:bool,max_x:i32,max_y:i32)->Result<bool,i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    solid_collision(grid,px,py,width,height,max_x,max_y,accept_top_surfaces)
}
/// `Collision.WetCollision`: (wet, honey, shimmer) -- the last two are the static flags the C# sets.
pub(crate) fn npc_wet_collision(px:f32,py:f32,width:i32,height:i32,max_x:i32,max_y:i32)->Result<(bool,bool,bool),i32>{
    let lock=grid().lock().unwrap_or_else(|e|e.into_inner());let Some(grid)=lock.as_ref()else{return Err(BAD_ARGUMENT)};
    wet_collision(grid,px,py,width,height,max_x,max_y)
}

// Item module (plans/59 ABI 38, step 1b): the native reads of `WorldItem` physics. Every one checks the bounds the item
// sees (`Main.maxTilesX/Y` from the packed input) and returns `Err` when the grid is not installed or does not match.

/// One tile of the grid for an item read: `None` outside the world (`max_x`, `max_y`) or for an absent slot.
pub(crate) fn item_tile_cell(x: i32, y: i32, max_x: i32, max_y: i32) -> Result<Option<SpawnCell>, i32> {
    if x < 0 || y < 0 || x >= max_x || y >= max_y {
        return Ok(None);
    }
    npc_spawn_cell(x, y)
}

/// `Collision.TileCollision(position, velocity, width, height, fallThrough: false, fall2: false, gravDir: 1,
/// ignoreDoors: false, ignoreAetheriumPlatforms: true)` (hoik at its default): the new velocity.
pub(crate) fn item_tile_collision(px: f32, py: f32, vx: f32, vy: f32, width: i32, height: i32, max_x: i32, max_y: i32) -> Result<(f32, f32), i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return Err(BAD_ARGUMENT) };
    let (x, y, _, _) = tile_collision(grid, MOVEMENT_TILE, px, py, vx, vy, width, height, false, false, 1, false, true, true, max_x, max_y)?;
    Ok((x, y))
}

/// `Collision.SlopeCollision(position, velocity, width, height, gravity, fall: false, ignoreAetheriumPlatforms: true)`:
/// `(x, y, vx, vy)`.
pub(crate) fn item_slope_collision(px: f32, py: f32, vx: f32, vy: f32, width: i32, height: i32, gravity: f32, max_x: i32, max_y: i32) -> Result<[f32; 4], i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return Err(BAD_ARGUMENT) };
    let (out, ..) = slope_collision(grid, px, py, vx, vy, width, height, gravity, false, true, max_x, max_y)?;
    Ok(out)
}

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

/// `Wiring.IsHopperInRangeOf`'s tile loop over the inclusive tile box `(x0, y0)..=(x1, y1)` (already clamped): a
/// hopper (21) or a sorting hopper (467) that is active and wired. An absent slot is air (skipped, as `tile != null`).
/// A box outside the grid is a mismatched grid.
pub(crate) fn item_hopper_in_range(x0: i32, y0: i32, x1: i32, y1: i32) -> Result<bool, i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return Err(BAD_ARGUMENT) };
    let any_wire = |t: &TileRecord| {
        let (s, b) = (t.s_header, t.b_header);
        if s & 0x380 == 0 { b & 0x80 != 0 } else { true }
    };
    for i in x0..=x1 {
        for j in y0..=y1 {
            if i < 0 || j < 0 || i as usize >= grid.width || j as usize >= grid.height {
                return Err(BAD_ARGUMENT);
            }
            let tile = grid.records[i as usize * grid.height + j as usize];
            if tile.present == 0 {
                continue;
            }
            let (tile_type, s_header) = (tile.tile_type, tile.s_header);
            if s_header & 0x20 == 0x20 && (tile_type == 21 || tile_type == 467) && any_wire(&tile) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// `Collision.WetCollision` as `(wet, honey, shimmer)` for an item.
pub(crate) fn item_wet_collision(px: f32, py: f32, width: i32, height: i32, max_x: i32, max_y: i32) -> Result<(bool, bool, bool), i32> {
    npc_wet_collision(px, py, width, height, max_x, max_y)
}

/// `Collision.LavaCollision` for an item.
pub(crate) fn item_lava_collision(px: f32, py: f32, width: i32, height: i32, max_x: i32, max_y: i32) -> Result<bool, i32> {
    let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return Err(BAD_ARGUMENT) };
    lava_collision(grid, px, py, width, height, max_x, max_y)
}

/// Native reader for both integer-region `Collision.SolidTiles` overloads.
#[no_mangle]
pub extern "C" fn trs_solid_tiles(
    start_x: i32,
    end_x: i32,
    start_y: i32,
    end_y: i32,
    allow_top_surfaces: i32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() || (allow_top_surfaces != 0 && allow_top_surfaces != 1) {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match solid_tiles(
            grid,
            start_x,
            end_x,
            start_y,
            end_y,
            max_tiles_x,
            max_tiles_y,
            allow_top_surfaces != 0,
        ) {
            Ok(result) => {
                unsafe { *out_result = i32::from(result) };
                OK
            }
            Err(status) => status,
        }
    })
}

fn solid_full_tiles(
    grid: &Grid,
    position_x: f32,
    position_y: f32,
    size_x: f32,
    size_y: f32,
    max_tiles_x: i32,
    max_tiles_y: i32,
) -> Result<bool, i32> {
    if max_tiles_x <= 0
        || max_tiles_y <= 0
        || max_tiles_x as usize > grid.width
        || max_tiles_y as usize > grid.height
        || grid.solid.len() != grid.solid_top.len()
        || grid.solid.is_empty()
    {
        return Err(BAD_ARGUMENT);
    }
    let x0 = ((position_x / 16.0) as i32).max(0);
    let y0 = ((position_y / 16.0) as i32).max(0);
    let x1 = (((position_x + size_x) / 16.0).ceil() as i32).min(max_tiles_x - 1);
    let y1 = (((position_y + size_y) / 16.0).ceil() as i32).min(max_tiles_y - 1);
    for x in x0..x1 {
        for y in y0..y1 {
            let tile = grid.records[x as usize * grid.height + y as usize];
            if tile.present == 0 || tile.s_header & 0x60 != 0x20 {
                continue;
            }
            let is_half_brick = tile.s_header & 0x400 != 0;
            let slope = (tile.s_header & 0x7000) >> 12;
            if is_half_brick || slope != 0 {
                continue;
            }
            let tile_type = tile.tile_type as usize;
            let Some(&solid) = grid.solid.get(tile_type) else {
                return Err(BAD_ARGUMENT);
            };
            if solid != 0 && grid.solid_top[tile_type] == 0 {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Native reader for `Collision.SolidFullTiles`.
#[no_mangle]
pub extern "C" fn trs_solid_full_tiles(
    position_x: f32,
    position_y: f32,
    size_x: f32,
    size_y: f32,
    max_tiles_x: i32,
    max_tiles_y: i32,
    out_result: *mut i32,
) -> i32 {
    crate::guard(|| {
        if out_result.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        match solid_full_tiles(
            grid,
            position_x,
            position_y,
            size_x,
            size_y,
            max_tiles_x,
            max_tiles_y,
        ) {
            Ok(result) => {
                unsafe { *out_result = i32::from(result) };
                OK
            }
            Err(status) => status,
        }
    })
}

/// Hashes exactly the stored 16 bytes for each slot, in x-major/y-minor order. Bounds are strict:
/// an invalid region is a harness error rather than a silently clipped comparison.
#[no_mangle]
pub extern "C" fn trs_tile_grid_hash_region(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    out_hash: *mut u64,
) -> i32 {
    crate::guard(|| {
        if x < 0 || y < 0 || width < 0 || height < 0 || out_hash.is_null() {
            return BAD_ARGUMENT;
        }
        let lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return BAD_ARGUMENT;
        };
        let (x, y, width, height) = (x as usize, y as usize, width as usize, height as usize);
        if x.checked_add(width).is_none_or(|v| v > grid.width)
            || y.checked_add(height).is_none_or(|v| v > grid.height)
        {
            return BAD_ARGUMENT;
        }
        let mut hash = 14_695_981_039_346_656_037u64;
        for xx in x..x + width {
            for yy in y..y + height {
                let record = &grid.records[xx * grid.height + yy];
                let bytes = unsafe {
                    crate::ffi_slice::slice(
                        std::ptr::from_ref(record).cast::<u8>(),
                        RECORD_SIZE as usize,
                    )
                };
                for byte in bytes {
                    hash ^= u64::from(*byte);
                    hash = hash.wrapping_mul(1_099_511_628_211);
                }
            }
        }
        unsafe { *out_hash = hash };
        OK
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) static TEST_GRID_LOCK: Mutex<()> = Mutex::new(());

    /// A grid of `width` x `height` air tiles (present, no header bits), with one tile type of no solidity and no conveyor.
    pub(crate) fn empty_grid(width: usize, height: usize) -> Grid {
        Grid {
            width,
            height,
            records: vec![TileRecord { present: 1, ..TileRecord::default() }; width * height],
            solid: vec![0],
            solid_top: vec![0],
            platforms: vec![0],
            no_attach: vec![0],
            closed_doors: vec![0],
            wall_house: vec![0],
            conveyor_direction: vec![0],
            ignored_by_npc_step_up: vec![0],
            touch_damage_bleeding: vec![0],
            suffocate: vec![0],
            touch_damage_immediate: vec![0],
            touch_damage_hot: vec![0],
            platform_frame_width: 18,
            alias_root: BTreeMap::new(),
            alias_groups: BTreeMap::new(),
            dirty: BTreeMap::new(),
        }
    }

    #[test]
    fn tile_layout_is_exactly_the_nine_decompiled_fields() {
        assert_eq!(DATA_OFFSETS, [0, 2, 4, 5, 7, 8, 9, 10, 12]);
        assert_eq!(DATA_SIZE, 14);
        assert_eq!(std::mem::size_of::<TileRecord>(), 16);
        assert_eq!(std::mem::size_of::<EmptyTilePlayer>(), 20);
        assert_eq!(std::mem::size_of::<EmptyTileNpc>(), 20);
    }

    #[test]
    fn empty_tile_observes_tile_and_entity_occupancy() {
        let mut grid = collision_grid();
        let x = 3;
        let y = 4;
        assert_eq!(empty_tile(&grid, x, y, false, &[], &[]), Ok(false));
        assert_eq!(empty_tile(&grid, x, y, true, &[], &[]), Ok(true));
        grid.records[x as usize * grid.height + y as usize].s_header = 0x60;
        assert_eq!(empty_tile(&grid, x, y, false, &[], &[]), Ok(false));
        grid.records[x as usize * grid.height + y as usize].s_header = 0;

        let overlap = EmptyTilePlayer {
            x: 48,
            y: 64,
            width: 16,
            height: 16,
            active: 1,
            dead: 0,
            ghost: 0,
            reserved: 0,
        };
        assert_eq!(empty_tile(&grid, x, y, false, &[overlap], &[]), Ok(false));
        assert_eq!(
            empty_tile(
                &grid,
                x,
                y,
                false,
                &[EmptyTilePlayer {
                    active: 0,
                    ..overlap
                }],
                &[]
            ),
            Ok(true)
        );
        assert_eq!(
            empty_tile(
                &grid,
                x,
                y,
                false,
                &[EmptyTilePlayer { dead: 1, ..overlap }],
                &[]
            ),
            Ok(true)
        );
        assert_eq!(
            empty_tile(
                &grid,
                x,
                y,
                false,
                &[EmptyTilePlayer {
                    ghost: 1,
                    ..overlap
                }],
                &[]
            ),
            Ok(true)
        );
        let edge = EmptyTilePlayer { x: 64, ..overlap };
        assert_eq!(empty_tile(&grid, x, y, false, &[edge], &[]), Ok(true));
        let negative = EmptyTilePlayer {
            x: -10,
            width: 60,
            ..overlap
        };
        assert_eq!(empty_tile(&grid, x, y, false, &[negative], &[]), Ok(false));
        let overflow = EmptyTilePlayer {
            x: i32::MAX - 4,
            width: 10,
            ..overlap
        };
        assert_eq!(empty_tile(&grid, x, y, false, &[overflow], &[]), Ok(true));

        let npc = EmptyTileNpc {
            x: 48,
            y: 64,
            width: 16,
            height: 16,
            flags: 1,
            reserved: [0; 3],
        };
        assert_eq!(empty_tile(&grid, x, y, false, &[], &[npc]), Ok(false));
        assert_eq!(
            empty_tile(&grid, x, y, false, &[], &[EmptyTileNpc { flags: 0, ..npc }]),
            Ok(true)
        );
    }

    #[test]
    fn empty_tile_rejects_invalid_grid_inputs_and_ffi_arguments() {
        let mut grid = collision_grid();
        assert_eq!(empty_tile(&grid, -1, 4, false, &[], &[]), Err(BAD_ARGUMENT));
        assert_eq!(empty_tile(&grid, 3, 48, false, &[], &[]), Err(BAD_ARGUMENT));
        grid.records[3 * grid.height + 4].present = 0;
        assert_eq!(empty_tile(&grid, 3, 4, false, &[], &[]), Err(BAD_ARGUMENT));

        let _guard = TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut ptr = std::ptr::null_mut();
        assert_eq!(trs_tile_grid_allocate(8, 48, RECORD_SIZE, &mut ptr), OK);
        unsafe {
            *ptr.add(3 * 48 + 4) = TileRecord {
                present: 1,
                ..Default::default()
            };
        }
        let mut result = -1;
        assert_eq!(
            trs_empty_tile(
                3,
                4,
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                0,
                &mut result
            ),
            OK
        );
        assert_eq!(result, 1);
        assert_eq!(
            trs_empty_tile(
                3,
                4,
                2,
                std::ptr::null(),
                0,
                std::ptr::null(),
                0,
                &mut result
            ),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_empty_tile(
                3,
                4,
                0,
                std::ptr::null(),
                1,
                std::ptr::null(),
                0,
                &mut result
            ),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_empty_tile(
                3,
                4,
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
                0,
                std::ptr::null_mut()
            ),
            BAD_ARGUMENT
        );
    }

    #[test]
    fn allocation_exposes_storage_and_region_hash_sees_writes() {
        let _guard = TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut ptr = std::ptr::null_mut();
        assert_eq!(trs_tile_grid_allocate(3, 2, RECORD_SIZE, &mut ptr), OK);
        assert!(!ptr.is_null());
        unsafe {
            *ptr.add(3) = TileRecord {
                tile_type: 42,
                present: 1,
                ..TileRecord::default()
            };
        }
        let mut first = 0;
        let mut second = 0;
        assert_eq!(trs_tile_grid_hash_region(0, 0, 3, 2, &mut first), OK);
        unsafe { (*ptr.add(3)).liquid = 255 };
        assert_eq!(trs_tile_grid_hash_region(0, 0, 3, 2, &mut second), OK);
        assert_ne!(first, second);
    }

    #[test]
    fn allocation_and_hash_reject_invalid_shapes() {
        let _guard = TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut ptr = std::ptr::null_mut();
        assert_eq!(trs_tile_grid_allocate(1, 1, 15, &mut ptr), WRONG_SIZE);
        assert_eq!(trs_tile_grid_allocate(1, 1, RECORD_SIZE, &mut ptr), OK);
        let mut hash = 0;
        assert_eq!(
            trs_tile_grid_hash_region(1, 0, 1, 1, &mut hash),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_tile_grid_hash_region(-1, 0, 1, 1, &mut hash),
            BAD_ARGUMENT
        );
    }

    #[test]
    fn ownership_aliases_propagate_and_unbind_independently() {
        let _guard = TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut ptr = std::ptr::null_mut();
        assert_eq!(trs_tile_grid_allocate(3, 2, RECORD_SIZE, &mut ptr), OK);
        unsafe {
            *ptr.add(1) = TileRecord {
                tile_type: 7,
                present: 1,
                ..Default::default()
            };
        }
        assert_eq!(trs_tile_grid_bind_alias(4, 1), OK);
        let changed = TileRecord {
            tile_type: 88,
            liquid: 123,
            present: 1,
            ..Default::default()
        };
        assert_eq!(trs_tile_grid_native_write(4, &changed), OK);
        assert_eq!(unsafe { *ptr.add(1) }, changed);
        assert_eq!(unsafe { *ptr.add(4) }, changed);
        assert_eq!(trs_tile_grid_unbind_alias(4), OK);
        let independent = TileRecord {
            tile_type: 99,
            present: 1,
            ..Default::default()
        };
        assert_eq!(trs_tile_grid_native_write(1, &independent), OK);
        assert_eq!(unsafe { *ptr.add(1) }, independent);
        assert_eq!(unsafe { *ptr.add(4) }, changed);
    }

    #[test]
    fn ownership_journal_capacity_is_transactional_and_ordered() {
        let _guard = TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut ptr = std::ptr::null_mut();
        assert_eq!(trs_tile_grid_allocate(3, 2, RECORD_SIZE, &mut ptr), OK);
        let first = TileRecord {
            tile_type: 1,
            present: 1,
            ..Default::default()
        };
        let second = TileRecord {
            tile_type: 2,
            present: 1,
            ..Default::default()
        };
        assert_eq!(trs_tile_grid_native_write(4, &second), OK);
        assert_eq!(trs_tile_grid_native_write(1, &first), OK);
        let mut count = 0;
        let mut too_small = [TileChange::default(); 1];
        assert_eq!(
            trs_tile_grid_drain_changes(too_small.as_mut_ptr(), 1, &mut count),
            WRONG_SIZE
        );
        assert_eq!(count, 2);
        let mut output = [TileChange::default(); 2];
        assert_eq!(
            trs_tile_grid_drain_changes(output.as_mut_ptr(), 2, &mut count),
            OK
        );
        assert_eq!(
            output[0],
            TileChange {
                index: 1,
                record: first
            }
        );
        assert_eq!(
            output[1],
            TileChange {
                index: 4,
                record: second
            }
        );
        assert_eq!(
            trs_tile_grid_drain_changes(std::ptr::null_mut(), 0, &mut count),
            OK
        );
        assert_eq!(count, 0);
    }

    #[test]
    fn ownership_exports_reject_invalid_inputs_without_changes() {
        let _guard = TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut ptr = std::ptr::null_mut();
        assert_eq!(trs_tile_grid_allocate(2, 2, RECORD_SIZE, &mut ptr), OK);
        assert_eq!(trs_tile_grid_bind_alias(-1, 0), BAD_ARGUMENT);
        assert_eq!(trs_tile_grid_bind_alias(0, 0), BAD_ARGUMENT);
        assert_eq!(trs_tile_grid_unbind_alias(4), BAD_ARGUMENT);
        assert_eq!(
            trs_tile_grid_native_write(4, &TileRecord::default()),
            BAD_ARGUMENT
        );
        let mut count = 41;
        assert_eq!(
            trs_tile_grid_drain_changes(std::ptr::null_mut(), 1, &mut count),
            BAD_ARGUMENT
        );
        assert_eq!(count, 41);
    }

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

    #[test]
    fn type385_spawn_search_clamps_and_selects_first_active_solid_or_liquid_tile() {
        let mut grid = collision_grid();
        grid.width = 30;
        grid.height = 140;
        grid.records = vec![TileRecord::default(); grid.width * grid.height];
        grid.solid = vec![0, 1, 0];

        assert_eq!(projectile_type385_spawn_tile_in(&grid, -100.0, -100.0), Ok((10, 25)));

        grid.records[10 * grid.height + 12] = TileRecord {
            tile_type: 1,
            s_header: 0x20,
            present: 1,
            ..TileRecord::default()
        };
        assert_eq!(projectile_type385_spawn_tile_in(&grid, -100.0, -100.0), Ok((10, 12)));

        grid.records[10 * grid.height + 11] = TileRecord {
            tile_type: 2,
            liquid: 1,
            s_header: 0x20,
            present: 1,
            ..TileRecord::default()
        };
        assert_eq!(projectile_type385_spawn_tile_in(&grid, -100.0, -100.0), Ok((10, 11)));
        assert_eq!(projectile_type385_spawn_tile_in(&grid, f32::NAN, 0.0), Err(BAD_ARGUMENT));
    }

    fn worldgen_grid() -> Grid {
        let mut grid = collision_grid();
        grid.solid.resize(381, 0);
        grid.solid_top.resize(381, 0);
        grid.platforms.resize(381, 0);
        grid.no_attach.resize(381, 0);
        grid.solid[10] = 1;
        grid.solid_top[3] = 1;
        grid.platforms[2] = 1;
        grid
    }

    #[test]
    fn projectile_solid_probe_matches_tile_object_full_solid_rules() {
        let _guard = TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut test_grid = worldgen_grid();
        let index = 3 * test_grid.height + 4;
        test_grid.records[index] = TileRecord { tile_type: 1, s_header: 0x20, present: 1, ..TileRecord::default() };
        *grid().lock().unwrap_or_else(|e| e.into_inner()) = Some(test_grid);
        assert_eq!(projectile_full_solid_at(3, 4), Ok(true));
        assert_eq!(projectile_full_solid_at(-1, 4), Ok(false));

        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let installed = lock.as_mut().unwrap();
        installed.records[index].s_header |= 0x400;
        drop(lock);
        assert_eq!(projectile_full_solid_at(3, 4), Ok(false));

        let mut lock = grid().lock().unwrap_or_else(|e| e.into_inner());
        let installed = lock.as_mut().unwrap();
        installed.records[index].s_header = 0x20;
        installed.records[index].tile_type = 2;
        drop(lock);
        assert_eq!(projectile_full_solid_at(3, 4), Ok(false));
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
    fn can_hit_line_uses_three_wide_samples_and_blocks_slopes_and_half_bricks() {
        let mut grid = line_grid();
        assert_eq!(
            can_hit_line(&grid, 48.0, 160.0, 0, 0, 128.0, 160.0, 0, 0, 12, 60),
            Ok(true)
        );
        set_line_tile(&mut grid, 5, 9, 1, 0x20 | 0x400);
        assert_eq!(
            can_hit_line(&grid, 48.0, 160.0, 0, 0, 128.0, 160.0, 0, 0, 12, 60),
            Ok(false)
        );
        grid.records[5 * grid.height + 9].s_header = 0x20 | (3 << 12);
        assert_eq!(
            can_hit_line(&grid, 48.0, 160.0, 0, 0, 128.0, 160.0, 0, 0, 12, 60),
            Ok(false)
        );
        grid.records[5 * grid.height + 9].tile_type = 2;
        assert_eq!(
            can_hit_line(&grid, 48.0, 160.0, 0, 0, 128.0, 160.0, 0, 0, 12, 60),
            Ok(true)
        );
        assert_eq!(
            can_hit_line(&grid, 48.0, 160.0, 0, 0, 48.0, 160.0, 0, 0, 12, 60),
            Ok(true)
        );
    }

    #[test]
    fn can_hit_line_follows_the_solid_table_it_is_given() {
        // Plan 70 8c1 part 8: vanilla sets Main.tileSolid[484] after the first rule send (WorldGen), so the solid table
        // must be replaced when the C# side re-sends it. Start (3,10) to (5,11) checks (3,11) first.
        let mut grid = line_grid();
        grid.solid = vec![0; 485];
        grid.solid_top = vec![0; 485];
        set_line_tile(&mut grid, 3, 11, 484, 0x20);
        grid.solid[484] = 0;
        assert_eq!(
            can_hit_line(&grid, 48.0, 160.0, 0, 0, 80.0, 176.0, 0, 0, 12, 60),
            Ok(true)
        );
        grid.solid[484] = 1;
        assert_eq!(
            can_hit_line(&grid, 48.0, 160.0, 0, 0, 80.0, 176.0, 0, 0, 12, 60),
            Ok(false)
        );
    }

    #[test]
    fn line_of_sight_exports_reject_invalid_arguments_without_writing_output() {
        let mut output = 77;
        assert_eq!(
            trs_can_hit(0, 0, 0, 0, 0, 0, 0, 0, 12, 60, std::ptr::null_mut()),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_can_hit_line(f32::NAN, 0.0, 0, 0, 0.0, 0.0, 0, 0, 12, 60, &mut output),
            BAD_ARGUMENT
        );
        assert_eq!(output, 77);
    }

    #[test]
    fn hit_line_reports_collisions_ignored_targets_and_null_coordinates() {
        let mut grid = line_grid();
        let clear = hit_line(&grid, 3, 10, 8, 10, 0, 0, &[], 12, 60).unwrap();
        assert_eq!(clear, (true, TrsPoint { x: 8, y: 10 }));
        set_line_tile(&mut grid, 5, 10, 1, 0x20);
        assert_eq!(
            hit_line(&grid, 3, 10, 8, 10, 0, 0, &[], 12, 60).unwrap(),
            (true, TrsPoint { x: 5, y: 10 })
        );
        let ignored_point = [TrsPoint { x: 5, y: 10 }];
        assert_eq!(
            hit_line(&grid, 3, 10, 8, 10, 0, 0, &ignored_point, 12, 60).unwrap(),
            clear
        );
        grid.records[5 * grid.height + 10].present = 0;
        assert_eq!(
            hit_line(&grid, 3, 10, 8, 10, 0, 0, &[], 12, 60).unwrap(),
            (false, TrsPoint { x: 5, y: 10 })
        );
    }

    #[test]
    fn can_hit_with_check_replays_order_results_and_thrown_callbacks() {
        let grid = line_grid();
        let tape: Vec<_> = (4..=8)
            .map(|x| CheckTapeEntry {
                x,
                y: 10,
                outcome: 1,
                reserved: [0; 3],
            })
            .collect();
        assert_eq!(
            can_hit_with_check(&grid, 48.0, 160.0, 0, 0, 128.0, 160.0, 0, 0, 12, 60, &tape),
            Ok(true)
        );
        let mut stopped = tape[..2].to_vec();
        stopped[1].outcome = 0;
        assert_eq!(
            can_hit_with_check(&grid, 48.0, 160.0, 0, 0, 128.0, 160.0, 0, 0, 12, 60, &stopped),
            Ok(false)
        );
        stopped[1].outcome = 2;
        assert_eq!(
            can_hit_with_check(&grid, 48.0, 160.0, 0, 0, 128.0, 160.0, 0, 0, 12, 60, &stopped),
            Ok(false)
        );
        let mut wrong = tape.clone();
        wrong[0].x += 1;
        assert_eq!(
            can_hit_with_check(&grid, 48.0, 160.0, 0, 0, 128.0, 160.0, 0, 0, 12, 60, &wrong),
            Err(CALLBACK_TAPE_MISMATCH)
        );
        assert_eq!(
            can_hit_with_check(&grid, 48.0, 160.0, 0, 0, 48.0, 160.0, 0, 0, 12, 60, &[]),
            Ok(true)
        );
    }

    #[test]
    fn wall_line_readers_cover_specific_house_exposed_and_enclosed_walls() {
        let mut grid = line_grid();
        grid.wall_house.resize(8, 0);
        grid.records[5 * grid.height + 10].wall = 3;
        assert_eq!(hit_wall_substep(&grid, 5, 10), Some(true));
        let points = line_visit_points(3, 10, 8, 10, 12, 60).unwrap();
        assert!(points.iter().any(|p| p.x == 5 && p.y == 10));
        grid.wall_house[3] = 1;
        for dx in -1..=1 {
            for dy in -1..=1 {
                let index = (5i32 + dx) as usize * grid.height + (10i32 + dy) as usize;
                grid.records[index].wall = 3;
                grid.records[index].tile_type = 1;
                grid.records[index].s_header = 0x20;
            }
        }
        assert_eq!(hit_wall_substep(&grid, 5, 10), Some(false));
        grid.records[4 * grid.height + 10].s_header = 0;
        assert_eq!(hit_wall_substep(&grid, 5, 10), Some(true));
        assert_eq!(
            line_visit_points(5, 10, 5, 10, 12, 60).unwrap(),
            Vec::<TrsPoint>::new()
        );
    }

    #[test]
    fn worldgen_solid_tile_preserves_boundary_and_null_conventions() {
        let mut grid = worldgen_grid();
        let true_outside = [
            WG_SOLID_TILE_NO_PLATFORMS,
            WG_SOLID_TILE_ALLOW_BOTTOM_SLOPE,
            WG_SOLID_TILE_ALLOW_PLATFORM_TOP_FRAME,
        ];
        for predicate in WG_SOLID_TILE..=WG_SOLID_TILE_ALLOW_RIGHT_SLOPE {
            assert_eq!(
                worldgen_solid_tile(&grid, predicate, -1, 4, false, 8, 48),
                Ok(true_outside.contains(&predicate))
            );
            assert_eq!(
                worldgen_solid_tile(&grid, predicate, 8, 4, false, 8, 48),
                Ok(true_outside.contains(&predicate))
            );
        }
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_3, 0, 4, false, 8, 48),
            Ok(false)
        );
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_3, 7, 4, false, 8, 48),
            Ok(false)
        );

        let index = 3 * grid.height + 4;
        grid.records[index] = TileRecord::default();
        for predicate in WG_SOLID_TILE..=WG_SOLID_TILE_ALLOW_RIGHT_SLOPE {
            assert_eq!(
                worldgen_solid_tile(&grid, predicate, 3, 4, false, 8, 48),
                Ok(predicate != WG_SOLID_TILE_3)
            );
        }
    }

    #[test]
    fn worldgen_solid_tile_base_variants_cover_doors_platforms_and_no_attach() {
        let mut grid = worldgen_grid();
        let index = 3 * grid.height + 4;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE, 3, 4, false, 8, 48),
            Ok(true)
        );
        grid.records[index].tile_type = 10;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE, 3, 4, false, 8, 48),
            Ok(true)
        );
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE, 3, 4, true, 8, 48),
            Ok(false)
        );
        grid.records[index].tile_type = 1;
        grid.records[index].s_header = 0x20 | 0x400;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE, 3, 4, false, 8, 48),
            Ok(false)
        );
        grid.records[index].s_header = 0x20 | (1 << 12);
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE, 3, 4, false, 8, 48),
            Ok(false)
        );

        grid.records[index].s_header = 0x20;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_2, 3, 4, false, 8, 48),
            Ok(true)
        );
        grid.records[index].s_header = 0x20 | (1 << 12);
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_2, 3, 4, false, 8, 48),
            Ok(false)
        );
        grid.records[index].tile_type = 2;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_2, 3, 4, false, 8, 48),
            Ok(true)
        );
        grid.records[index].s_header = 0x20 | 0x400;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_2, 3, 4, false, 8, 48),
            Ok(false)
        );

        grid.records[index].tile_type = 1;
        grid.records[index].s_header = 0x20 | 0x400 | (4 << 12);
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_3, 3, 4, false, 8, 48),
            Ok(true)
        );
        grid.records[index].tile_type = 2;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_3, 3, 4, false, 8, 48),
            Ok(false)
        );

        grid.records[index].tile_type = 1;
        grid.records[index].s_header = 0x20;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_NO_PLATFORMS, 3, 4, false, 8, 48),
            Ok(true)
        );
        grid.records[index].tile_type = 2;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_NO_PLATFORMS, 3, 4, false, 8, 48),
            Ok(false)
        );
        grid.records[index].tile_type = 3;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_NO_PLATFORMS, 3, 4, false, 8, 48),
            Ok(true)
        );

        grid.records[index].tile_type = 1;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_NO_ATTACH, 3, 4, false, 8, 48),
            Ok(true)
        );
        grid.no_attach[1] = 1;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_NO_ATTACH, 3, 4, false, 8, 48),
            Ok(false)
        );
    }

    #[test]
    fn worldgen_solid_tile_slope_variants_match_direction_and_platform_frames() {
        let mut grid = worldgen_grid();
        let index = 3 * grid.height + 4;
        grid.records[index].tile_type = 1;
        grid.records[index].s_header = 0x20 | (3 << 12);
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_ALLOW_BOTTOM_SLOPE, 3, 4, false, 8, 48),
            Ok(true)
        );
        grid.records[index].s_header = 0x20 | (1 << 12);
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_ALLOW_BOTTOM_SLOPE, 3, 4, false, 8, 48),
            Ok(false)
        );
        grid.records[index].tile_type = 2;
        grid.records[index].frame_x = 12 * 18;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_ALLOW_BOTTOM_SLOPE, 3, 4, false, 8, 48),
            Ok(true)
        );
        grid.records[index].frame_x = 8 * 18;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_ALLOW_BOTTOM_SLOPE, 3, 4, false, 8, 48),
            Ok(false)
        );
        assert_eq!(
            worldgen_solid_tile(
                &grid,
                WG_SOLID_TILE_ALLOW_PLATFORM_TOP_FRAME,
                3,
                4,
                false,
                8,
                48
            ),
            Ok(false)
        );
        grid.records[index].frame_x = 25 * 18;
        assert_eq!(
            worldgen_solid_tile(
                &grid,
                WG_SOLID_TILE_ALLOW_PLATFORM_TOP_FRAME,
                3,
                4,
                false,
                8,
                48
            ),
            Ok(true)
        );

        grid.records[index].tile_type = 1;
        grid.records[index].s_header = 0x20 | (1 << 12);
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_ALLOW_TOP_SLOPE, 3, 4, false, 8, 48),
            Ok(true)
        );
        grid.records[index].s_header = 0x20 | (3 << 12);
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_ALLOW_TOP_SLOPE, 3, 4, false, 8, 48),
            Ok(false)
        );
        grid.records[index].tile_type = 380;
        grid.records[index].s_header = 0x20;
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_ALLOW_TOP_SLOPE, 3, 4, false, 8, 48),
            Ok(true)
        );

        grid.records[index].tile_type = 1;
        grid.records[index].s_header = 0x20 | (2 << 12);
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_ALLOW_LEFT_SLOPE, 3, 4, false, 8, 48),
            Ok(true)
        );
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_ALLOW_RIGHT_SLOPE, 3, 4, false, 8, 48),
            Ok(false)
        );
        grid.records[index].s_header = 0x20 | (1 << 12);
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_ALLOW_LEFT_SLOPE, 3, 4, false, 8, 48),
            Ok(false)
        );
        assert_eq!(
            worldgen_solid_tile(&grid, WG_SOLID_TILE_ALLOW_RIGHT_SLOPE, 3, 4, false, 8, 48),
            Ok(true)
        );
        grid.records[index].s_header = 0x60;
        for predicate in WG_SOLID_TILE..=WG_SOLID_TILE_ALLOW_RIGHT_SLOPE {
            assert_eq!(
                worldgen_solid_tile(&grid, predicate, 3, 4, false, 8, 48),
                Ok(false)
            );
        }
    }

    #[test]
    fn worldgen_solid_tile_export_rejects_bad_dispatch_arguments() {
        let mut output = 77;
        assert_eq!(
            trs_worldgen_solid_tile(10, 3, 4, 0, 8, 48, &mut output),
            BAD_ARGUMENT
        );
        assert_eq!(output, 77);
        assert_eq!(
            trs_worldgen_solid_tile(0, 3, 4, 2, 8, 48, &mut output),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_worldgen_solid_tile(0, 3, 4, 0, 8, 48, std::ptr::null_mut()),
            BAD_ARGUMENT
        );
    }

    #[test]
    fn world_point_solid_observes_world_margin_and_tile_filters() {
        let mut grid = collision_grid();
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, false, 8, 48, 2),
            Ok(true)
        );
        assert_eq!(
            is_world_point_solid(&grid, 47.999, 64.0, false, 8, 48, 2),
            Ok(false)
        );
        assert_eq!(
            is_world_point_solid(&grid, 63.999, 79.999, false, 8, 48, 2),
            Ok(true)
        );
        assert_eq!(
            is_world_point_solid(&grid, 64.0, 64.0, false, 8, 48, 2),
            Ok(false)
        );
        assert_eq!(
            is_world_point_solid(&grid, 0.0, 64.0, false, 8, 48, 2),
            Ok(false)
        );
        assert_eq!(
            is_world_point_solid(&grid, 7.0 * 16.0, 64.0, false, 8, 48, 2),
            Ok(false)
        );
        assert_eq!(
            is_world_point_solid(&grid, f32::NAN, 64.0, false, 8, 48, 2),
            Ok(false)
        );
        assert_eq!(
            is_world_point_solid(&grid, f32::INFINITY, 64.0, false, 8, 48, 2),
            Ok(false)
        );
        assert_eq!(
            is_world_point_solid(&grid, -16.25, 64.0, false, 8, 48, 2),
            Ok(false)
        );

        let index = 3 * grid.height + 4;
        grid.records[index].present = 0;
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, false, 8, 48, 2),
            Ok(false)
        );
        grid.records[index].present = 1;
        grid.records[index].s_header = 0;
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, false, 8, 48, 2),
            Ok(false)
        );
        grid.records[index].s_header = 0x60;
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, false, 8, 48, 2),
            Ok(false)
        );
        grid.records[index].s_header = 0x20;
        grid.solid[1] = 0;
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, false, 8, 48, 2),
            Ok(false)
        );
    }

    #[test]
    fn world_point_solid_reproduces_half_bricks_and_all_slopes() {
        let mut grid = collision_grid();
        let index = 3 * grid.height + 4;
        grid.records[index].s_header = 0x20 | 0x400;
        assert_eq!(
            is_world_point_solid(&grid, 52.0, 71.999, false, 8, 48, 2),
            Ok(false)
        );
        assert_eq!(
            is_world_point_solid(&grid, 52.0, 72.0, false, 8, 48, 2),
            Ok(true)
        );

        let cases = [
            (1u16, (52.0, 72.0), (60.0, 68.0)), // local y >= local x
            (2u16, (56.0, 72.0), (52.0, 68.0)), // local x + local y >= 16
            (3u16, (52.0, 68.0), (60.0, 72.0)), // local x + local y <= 16
            (4u16, (60.0, 68.0), (52.0, 72.0)), // local y <= local x
        ];
        for (slope, yes, no) in cases {
            grid.records[index].s_header = 0x20 | (slope << 12);
            assert_eq!(
                is_world_point_solid(&grid, yes.0, yes.1, false, 8, 48, 2),
                Ok(true)
            );
            assert_eq!(
                is_world_point_solid(&grid, no.0, no.1, false, 8, 48, 2),
                Ok(false)
            );
        }
        grid.records[index].s_header = 0x20 | (1 << 12);
        assert_eq!(
            is_world_point_solid(&grid, 56.0, 72.0, false, 8, 48, 2),
            Ok(true)
        );
        grid.records[index].s_header = 0x20 | (7 << 12);
        assert_eq!(
            is_world_point_solid(&grid, 56.0, 72.0, false, 8, 48, 2),
            Ok(false)
        );
    }

    #[test]
    fn world_point_solid_filters_platforms_and_special_type_380() {
        let mut grid = collision_grid();
        let index = 3 * grid.height + 4;
        grid.platforms[1] = 1;
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, false, 8, 48, 2),
            Ok(true)
        );
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, true, 8, 48, 2),
            Ok(false)
        );
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, true, 8, 48, 3),
            Ok(false)
        );

        grid.solid.resize(381, 0);
        grid.solid_top.resize(381, 0);
        grid.platforms.resize(381, 0);
        grid.solid[380] = 1;
        grid.records[index].tile_type = 380;
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, false, 8, 48, 380),
            Ok(true)
        );
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, true, 8, 48, 380),
            Ok(false)
        );

        grid.records[index].tile_type = 0;
        grid.solid[0] = 1;
        grid.platforms[0] = 1;
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, true, 8, 48, 380),
            Ok(true)
        );
        grid.records[index].tile_type = 2;
        grid.platforms[2] = 1;
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, true, 8, 48, 1),
            Ok(true)
        );
    }

    #[test]
    fn world_point_solid_rejects_invalid_native_inputs_without_writing_output() {
        let mut grid = collision_grid();
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, false, 9, 48, 2),
            Err(BAD_ARGUMENT)
        );
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, false, 8, 49, 2),
            Err(BAD_ARGUMENT)
        );
        grid.solid.clear();
        assert_eq!(
            is_world_point_solid(&grid, 48.0, 64.0, false, 8, 48, 2),
            Err(BAD_ARGUMENT)
        );
        let mut output = 77;
        assert_eq!(
            trs_is_world_point_solid(48.0, 64.0, 2, 8, 48, 2, &mut output),
            BAD_ARGUMENT
        );
        assert_eq!(output, 77);
        assert_eq!(
            trs_is_world_point_solid(48.0, 64.0, 0, 8, 48, 2, std::ptr::null_mut()),
            BAD_ARGUMENT
        );
    }

    #[test]
    fn solid_collision_observes_strict_edges_and_rule_tables() {
        let grid = collision_grid();
        assert_eq!(
            solid_collision(&grid, 48.0, 64.0, 16, 16, 8, 48, false),
            Ok(true)
        );
        assert_eq!(
            solid_collision(&grid, 48.0, 64.0, 16, 16, 8, 48, true),
            Ok(true)
        );
        assert_eq!(
            solid_collision(&grid, 32.0, 64.0, 16, 16, 8, 48, false),
            Ok(false)
        );
        let mut top = grid;
        top.records[3 * 48 + 4].tile_type = 2;
        assert_eq!(
            solid_collision(&top, 48.0, 64.0, 16, 16, 8, 48, false),
            Ok(false)
        );
    }

    #[test]
    fn solid_collision_handles_half_bricks_and_inactive_tiles() {
        let mut grid = collision_grid();
        grid.records[3 * 48 + 4].s_header |= 0x400;
        assert_eq!(
            solid_collision(&grid, 48.0, 64.0, 16, 8, 8, 48, false),
            Ok(false)
        );
        assert_eq!(
            solid_collision(&grid, 48.0, 64.0, 16, 8, 8, 48, true),
            Ok(false)
        );
        assert_eq!(
            solid_collision(&grid, 48.0, 72.0, 16, 8, 8, 48, false),
            Ok(true)
        );
        grid.records[3 * 48 + 4].s_header |= 0x40;
        assert_eq!(
            solid_collision(&grid, 48.0, 72.0, 16, 8, 8, 48, false),
            Ok(false)
        );
        assert_eq!(
            solid_collision(&grid, 48.0, 72.0, 16, 8, 8, 48, true),
            Ok(false)
        );
    }

    #[test]
    fn top_surfaces_observe_type_and_frame_rules() {
        let mut grid = collision_grid();
        let tile = &mut grid.records[3 * 48 + 4];
        tile.tile_type = 2;
        tile.frame_y = 0;
        assert_eq!(
            solid_collision(&grid, 48.0, 64.0, 16, 16, 8, 48, false),
            Ok(false)
        );
        assert_eq!(
            solid_collision(&grid, 48.0, 64.0, 16, 16, 8, 48, true),
            Ok(true)
        );

        grid.records[3 * 48 + 4].frame_y = 18;
        assert_eq!(
            solid_collision(&grid, 48.0, 64.0, 16, 16, 8, 48, true),
            Ok(false)
        );

        grid.platforms[2] = 1;
        for frame_x in [-1, 0, 7 * 18, 12 * 18, 16 * 18, 25 * 18, 26 * 18] {
            grid.records[3 * 48 + 4].frame_x = frame_x;
            assert_eq!(
                solid_collision(&grid, 48.0, 64.0, 16, 16, 8, 48, true),
                Ok(true)
            );
        }
        for frame_x in [-18, 8 * 18, 11 * 18, 17 * 18, 24 * 18, 27 * 18, i16::MAX] {
            grid.records[3 * 48 + 4].frame_x = frame_x;
            assert_eq!(
                solid_collision(&grid, 48.0, 64.0, 16, 16, 8, 48, true),
                Ok(false)
            );
        }
    }

    #[test]
    fn top_surface_reader_rejects_missing_rules_and_bad_flags() {
        let _guard = TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut grid = collision_grid();
        grid.platforms.clear();
        assert_eq!(
            solid_collision(&grid, 48.0, 64.0, 16, 16, 8, 48, true),
            Err(BAD_ARGUMENT)
        );

        let mut result = 0;
        assert_eq!(
            trs_solid_collision_with_top(0.0, 0.0, 1, 1, 2, 8, 48, &mut result),
            BAD_ARGUMENT
        );
    }

    #[test]
    fn solid_tiles_observes_bounds_inclusive_ranges_and_nulls() {
        let grid = collision_grid();
        assert_eq!(solid_tiles(&grid, -1, 0, 0, 0, 8, 48, false), Ok(true));
        assert_eq!(solid_tiles(&grid, 0, 8, 0, 0, 8, 48, false), Ok(true));
        assert_eq!(solid_tiles(&grid, 0, 0, -1, 0, 8, 48, false), Ok(true));
        assert_eq!(solid_tiles(&grid, 0, 0, 0, 8, 8, 48, false), Ok(true));
        assert_eq!(solid_tiles(&grid, 3, 2, 4, 4, 8, 48, false), Ok(false));
        assert_eq!(solid_tiles(&grid, 2, 3, 4, 4, 8, 48, false), Ok(false));
        assert_eq!(solid_tiles(&grid, 3, 3, 4, 4, 8, 48, false), Ok(true));
    }

    #[test]
    fn solid_tiles_observes_activity_and_top_surface_rules() {
        let mut grid = collision_grid();
        let tile = &mut grid.records[3 * 48 + 4];
        tile.s_header &= !0x20;
        assert_eq!(solid_tiles(&grid, 3, 3, 4, 4, 8, 48, false), Ok(false));
        grid.records[3 * 48 + 4].s_header = 0x20 | 0x40;
        assert_eq!(solid_tiles(&grid, 3, 3, 4, 4, 8, 48, false), Ok(false));
        grid.records[3 * 48 + 4].s_header = 0x20;
        grid.records[3 * 48 + 4].tile_type = 2;
        grid.records[3 * 48 + 4].frame_y = 0;
        assert_eq!(solid_tiles(&grid, 3, 3, 4, 4, 8, 48, false), Ok(false));
        assert_eq!(solid_tiles(&grid, 3, 3, 4, 4, 8, 48, true), Ok(true));
        grid.records[3 * 48 + 4].frame_y = 18;
        assert_eq!(solid_tiles(&grid, 3, 3, 4, 4, 8, 48, true), Ok(false));
    }

    #[test]
    fn solid_full_tiles_requires_an_unsloped_full_block() {
        let mut grid = collision_grid();
        assert_eq!(
            solid_full_tiles(&grid, 48.0, 64.0, 16.0, 16.0, 8, 48),
            Ok(true)
        );
        grid.records[3 * 48 + 4].s_header |= 0x400;
        assert_eq!(
            solid_full_tiles(&grid, 48.0, 64.0, 16.0, 16.0, 8, 48),
            Ok(false)
        );
        grid.records[3 * 48 + 4].s_header &= !0x400;
        for slope in 1..=7 {
            grid.records[3 * 48 + 4].s_header = 0x20 | (slope << 12);
            assert_eq!(
                solid_full_tiles(&grid, 48.0, 64.0, 16.0, 16.0, 8, 48),
                Ok(false)
            );
        }
        grid.records[3 * 48 + 4].s_header = 0x20 | 0x40;
        assert_eq!(
            solid_full_tiles(&grid, 48.0, 64.0, 16.0, 16.0, 8, 48),
            Ok(false)
        );
        grid.records[3 * 48 + 4].s_header = 0x20;
        grid.records[3 * 48 + 4].tile_type = 2;
        assert_eq!(
            solid_full_tiles(&grid, 48.0, 64.0, 16.0, 16.0, 8, 48),
            Ok(false)
        );
    }

    #[test]
    fn solid_full_tiles_observes_clamping_and_zero_size() {
        let grid = collision_grid();
        assert_eq!(
            solid_full_tiles(&grid, 48.0, 64.0, 0.0, 0.0, 8, 48),
            Ok(false)
        );
        assert_eq!(
            solid_full_tiles(&grid, -32.0, -32.0, 16.0, 16.0, 8, 48),
            Ok(false)
        );
        assert_eq!(
            solid_full_tiles(&grid, 47.5, 63.5, 17.0, 17.0, 8, 48),
            Ok(true)
        );
    }

    #[test]
    fn quick_settle_is_transactional_and_falls_to_the_bottom_margin() {
        let _guard = TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut ptr = std::ptr::null_mut();
        assert_eq!(trs_tile_grid_allocate(10, 10, RECORD_SIZE, &mut ptr), OK);
        let solid = [0u8; 4];
        assert_eq!(
            trs_tile_grid_set_solid_rules(solid.as_ptr(), solid.as_ptr(), 4),
            OK
        );
        for x in 0..10 {
            for y in 0..10 {
                unsafe {
                    *ptr.add(x * 10 + y) = TileRecord {
                        present: 1,
                        ..Default::default()
                    };
                }
            }
        }
        unsafe {
            (*ptr.add(4 * 10 + 3)).liquid = 100;
        }
        let mut deltas = [LiquidDelta::default(); 16];
        let (mut count, mut fx, mut fy, mut kind) = (0, 0, 0, 0);
        assert_eq!(
            trs_liquid_quick_settle_at(
                4,
                3,
                10,
                10,
                0,
                0,
                0,
                0,
                0,
                0.0,
                0.0,
                1,
                0,
                0,
                deltas.as_mut_ptr(),
                16,
                &mut count,
                &mut fx,
                &mut fy,
                &mut kind
            ),
            OK
        );
        assert_eq!((fx, fy, count), (6, 5, 2));
        assert_eq!(unsafe { (*ptr.add(4 * 10 + 3)).liquid }, 100);
        assert_eq!(
            trs_liquid_quick_settle_at(
                4,
                3,
                10,
                10,
                0,
                0,
                0,
                0,
                0,
                0.0,
                0.0,
                1,
                0,
                1,
                deltas.as_mut_ptr(),
                16,
                &mut count,
                &mut fx,
                &mut fy,
                &mut kind
            ),
            OK
        );
        assert_eq!(unsafe { (*ptr.add(4 * 10 + 3)).liquid }, 0);
        assert_eq!(unsafe { (*ptr.add(6 * 10 + 5)).liquid }, 100);
    }

    #[test]
    fn liquid_pump_rolls_back_capacity_failure_and_resumes_at_host_work() {
        let _guard = TEST_GRID_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut ptr = std::ptr::null_mut();
        assert_eq!(trs_tile_grid_allocate(10, 10, RECORD_SIZE, &mut ptr), OK);
        let solid = [0u8; 4];
        assert_eq!(
            trs_tile_grid_set_solid_rules(solid.as_ptr(), solid.as_ptr(), 4),
            OK
        );
        for x in 0..10 {
            for y in 0..10 {
                unsafe {
                    *ptr.add(x * 10 + y) = TileRecord {
                        present: 1,
                        ..Default::default()
                    };
                }
            }
        }
        unsafe {
            (*ptr.add(4 * 10 + 3)).liquid = 100;
        }
        let mut entries = [TrsLiquidEntry {
            x: 4,
            y: 3,
            kill: 0,
            delay: 0,
        }];
        let state = TrsLiquidState {
            underworld_layer: 100,
            quick_fall: 1,
            ..Default::default()
        };
        let (mut cursor, mut delta_count, mut command_count, mut processed) = (0, 0, 0, 0);
        assert_eq!(
            trs_liquid_pump_entries(
                entries.as_mut_ptr(),
                1,
                &mut cursor,
                1,
                &state,
                std::ptr::null_mut(),
                0,
                &mut delta_count,
                std::ptr::null_mut(),
                0,
                &mut command_count,
                &mut processed
            ),
            crate::liquid_bridge::OUTPUT_FULL
        );
        assert_eq!((cursor, unsafe { (*ptr.add(4 * 10 + 3)).liquid }), (0, 100));
        let mut deltas = [LiquidPumpDelta::default(); 21];
        let mut commands = [TrsLiquidCommand::default(); 16];
        assert_eq!(
            trs_liquid_pump_entries(
                entries.as_mut_ptr(),
                1,
                &mut cursor,
                1,
                &state,
                deltas.as_mut_ptr(),
                21,
                &mut delta_count,
                commands.as_mut_ptr(),
                16,
                &mut command_count,
                &mut processed
            ),
            OK
        );
        assert_eq!((cursor, processed), (1, 1));
        assert!(delta_count > 0 && command_count > 0);
    }

    fn liquid_contact_grid() -> Grid {
        Grid {
            width: 32,
            height: 80,
            records: vec![
                TileRecord {
                    present: 1,
                    ..Default::default()
                };
                32 * 80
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

    fn set_liquid(grid: &mut Grid, x: usize, y: usize, amount: u8, kind: u8) {
        grid.records[x * grid.height + y] = TileRecord {
            liquid: amount,
            b_header: (kind & 3) << 5,
            present: 1,
            ..Default::default()
        };
    }

    #[test]
    fn liquid_contact_distinguishes_all_liquid_types_and_strict_edges() {
        let mut grid = liquid_contact_grid();
        for (kind, expected) in [
            (0, (true, false, false)),
            (1, (true, false, false)),
            (2, (true, true, false)),
            (3, (true, false, true)),
        ] {
            set_liquid(&mut grid, 12, 20, 255, kind);
            assert_eq!(
                wet_collision(&grid, 192.0, 320.0, 16, 16, 32, 80),
                Ok(expected)
            );
            assert_eq!(
                lava_collision(&grid, 192.0, 320.0, 16, 16, 32, 80),
                Ok(kind == 1)
            );
        }
        set_liquid(&mut grid, 12, 20, 1, 0);
        assert_eq!(
            wet_collision(&grid, 192.0, 323.0, 16, 16, 32, 80),
            Ok((false, false, false))
        );
        assert_eq!(
            wet_collision(&grid, 192.0, 324.0, 16, 16, 32, 80),
            Ok((true, false, false))
        );
        assert_eq!(
            wet_collision(&grid, 208.0, 320.0, 16, 16, 32, 80),
            Ok((false, false, false))
        );
        assert_eq!(
            wet_collision(&grid, 192.0, 320.0, 0, 0, 32, 80),
            Ok((false, false, false))
        );
    }

    #[test]
    fn wet_collision_observes_liquid_above_slopes() {
        let mut grid = liquid_contact_grid();
        set_liquid(&mut grid, 12, 20, 254, 2);
        grid.records[12 * grid.height + 21] = TileRecord {
            s_header: 0x20 | 0x1000,
            present: 1,
            ..Default::default()
        };
        assert_eq!(
            wet_collision(&grid, 192.0, 336.0, 16, 16, 32, 80),
            Ok((true, true, false))
        );
        grid.records[12 * grid.height + 21].s_header = 0x20;
        assert_eq!(
            wet_collision(&grid, 192.0, 336.0, 16, 16, 32, 80),
            Ok((false, false, false))
        );
        grid.records[12 * grid.height + 21].present = 0;
        assert_eq!(
            wet_collision(&grid, 192.0, 336.0, 16, 16, 32, 80),
            Ok((false, false, false))
        );
    }

    #[test]
    fn drown_collision_filters_lava_shimmer_and_boundary_solids() {
        let mut grid = liquid_contact_grid();
        for kind in 0..=3 {
            set_liquid(&mut grid, 12, 20, 255, kind);
            assert_eq!(
                drown_collision(&grid, 192.0, 322.0, 16, 24, -1.0, false, 32, 80),
                Ok(kind == 0 || kind == 2)
            );
        }
        set_liquid(&mut grid, 12, 20, 255, 0);
        grid.records[12 * grid.height + 20].tile_type = 1;
        grid.records[12 * grid.height + 20].s_header = 0x20 | 0x1000;
        assert_eq!(
            drown_collision(&grid, 192.0, 336.0, 16, 16, 1.0, false, 32, 80),
            Ok(false)
        );
        assert_eq!(
            drown_collision(&grid, 192.0, 336.0, 16, 16, 1.0, true, 32, 80),
            Ok(true)
        );
        grid.records[12 * grid.height + 20].s_header = 0x20 | 0x400;
        assert_eq!(
            drown_collision(&grid, 192.0, 336.0, 16, 16, 1.0, true, 32, 80),
            Ok(true)
        );
        grid.records[12 * grid.height + 20].tile_type = 2;
        grid.records[12 * grid.height + 20].s_header = 0x20;
        assert_eq!(
            drown_collision(&grid, 192.0, 336.0, 16, 16, 1.0, false, 32, 80),
            Ok(true)
        );
    }

    #[test]
    fn water_line_preserves_priority_height_and_iterative_scan() {
        let mut grid = liquid_contact_grid();
        set_liquid(&mut grid, 12, 19, 32, 0);
        assert_eq!(
            get_water_line(&grid, 12, 20, 32, 80, false),
            Ok((true, 318.0))
        );
        set_liquid(&mut grid, 12, 18, 1, 0);
        assert_eq!(
            get_water_line(&grid, 12, 20, 32, 80, false),
            Ok((false, 0.0))
        );
        grid.records[12 * grid.height + 18] = TileRecord {
            present: 0,
            ..Default::default()
        };
        grid.records[12 * grid.height + 19] = TileRecord {
            present: 0,
            ..Default::default()
        };
        set_liquid(&mut grid, 12, 20, 254, 3);
        assert_eq!(
            get_water_line(&grid, 12, 20, 32, 80, false),
            Ok((true, 321.0))
        );
        assert_eq!(
            get_water_line(&grid, 12, 9, 32, 80, false),
            Ok((false, 0.0))
        );

        set_liquid(&mut grid, 12, 22, 255, 0);
        set_liquid(&mut grid, 12, 21, 255, 0);
        set_liquid(&mut grid, 12, 20, 255, 0);
        grid.records[12 * grid.height + 19] = TileRecord {
            present: 1,
            ..Default::default()
        };
        assert_eq!(
            get_water_line(&grid, 12, 22, 32, 80, true),
            Ok((true, 320.0))
        );
        grid.records[12 * grid.height + 20].liquid = 0;
        assert_eq!(
            get_water_line(&grid, 12, 22, 32, 80, true),
            Ok((true, 336.0))
        );
    }

    #[test]
    fn liquid_contact_rejects_invalid_native_arguments_without_outputs() {
        let grid = liquid_contact_grid();
        assert_eq!(
            wet_collision(&grid, -100.0, -100.0, 16, 16, 32, 80),
            Ok((false, false, false))
        );
        assert_eq!(
            lava_collision(&grid, 0.0, 0.0, 1, 1, 33, 80),
            Err(BAD_ARGUMENT)
        );
        assert_eq!(
            drown_collision(&grid, 0.0, 0.0, 1, 1, -1.0, false, 32, 39),
            Err(BAD_ARGUMENT)
        );
        assert_eq!(
            get_water_line(&grid, -1, 20, 32, 80, true),
            Err(BAD_ARGUMENT)
        );
        let mut result = 77;
        assert_eq!(
            trs_wet_collision(
                0.0,
                0.0,
                1,
                1,
                12,
                60,
                std::ptr::null_mut(),
                &mut result,
                &mut result
            ),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_lava_collision(0.0, 0.0, 1, 1, 12, 60, std::ptr::null_mut()),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_drown_collision(0.0, 0.0, 1, 1, -1.0, 2, 12, 60, &mut result),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_get_water_line(5, 20, 12, 60, 2, &mut result, std::ptr::null_mut()),
            BAD_ARGUMENT
        );
        assert_eq!(result, 77);
    }

    #[test]
    fn water_collision_lands_on_supported_liquid_surfaces() {
        let mut grid = liquid_contact_grid();
        assert_eq!(
            water_collision(&grid, 192.0, 300.0, 0.0, 10.0, 16, 16, false, true, 32, 80),
            Ok((0.0, 10.0))
        );
        for kind in 0..=3 {
            set_liquid(&mut grid, 12, 20, 255, kind);
            assert_eq!(
                water_collision(&grid, 192.0, 300.0, 0.0, 10.0, 16, 16, false, true, 32, 80),
                Ok((0.0, 4.0))
            );
        }
        assert_eq!(
            water_collision(&grid, 192.0, 300.0, 3.0, 10.0, 16, 16, true, true, 32, 80),
            Ok((3.0, 10.0))
        );
        assert_eq!(
            water_collision(&grid, 208.0, 300.0, 0.0, 10.0, 16, 16, false, true, 32, 80),
            Ok((0.0, 10.0))
        );
    }

    #[test]
    fn water_collision_observes_lava_walk_surface_depth_and_cover() {
        let mut grid = liquid_contact_grid();
        set_liquid(&mut grid, 12, 20, 255, 1);
        assert_eq!(
            water_collision(&grid, 192.0, 300.0, 0.0, 10.0, 16, 16, false, false, 32, 80),
            Ok((0.0, 10.0))
        );
        assert_eq!(
            water_collision(&grid, 192.0, 300.0, 0.0, 10.0, 16, 16, false, true, 32, 80),
            Ok((0.0, 4.0))
        );
        set_liquid(&mut grid, 12, 19, 1, 0);
        assert_eq!(
            water_collision(&grid, 192.0, 300.0, 0.0, 10.0, 16, 16, false, true, 32, 80),
            Ok((0.0, 2.0))
        );
        grid.records[12 * grid.height + 19].liquid = 0;
        set_liquid(&mut grid, 12, 20, 31, 0);
        assert_eq!(
            water_collision(&grid, 192.0, 318.0, 0.0, 2.0, 16, 16, false, true, 32, 80),
            Ok((0.0, 0.0))
        );
    }

    #[test]
    fn water_collision_export_rejects_invalid_flags_without_writing() {
        let (mut x, mut y) = (77.0, 88.0);
        assert_eq!(
            trs_water_collision(0.0, 0.0, 0.0, 0.0, 1, 1, 2, 0, 1, 32, 80, &mut x, &mut y),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_water_collision(0.0, 0.0, 0.0, 0.0, 1, 1, 0, 2, 1, 32, 80, &mut x, &mut y),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_water_collision(0.0, 0.0, 0.0, 0.0, 1, 1, 0, 0, 2, 32, 80, &mut x, &mut y),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_water_collision(
                0.0,
                0.0,
                0.0,
                0.0,
                1,
                1,
                0,
                0,
                1,
                32,
                80,
                std::ptr::null_mut(),
                &mut y
            ),
            BAD_ARGUMENT
        );
        assert_eq!((x, y), (77.0, 88.0));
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

    #[test]
    fn p24_007b_projectile_core_covers_ordinary_wet_and_segmented_motion() {
        let grid=collision_grid();let setup=crate::projectile::ProjectileMovementSetupResult{fall_through:0,collision_width:16,collision_height:16,collision_position_x:48.0,collision_position_y:32.0,..crate::projectile::ProjectileMovementSetupResult::default()};
        let input=crate::projectile::ProjectileMovementCoreInput{setup,max_tiles_x:8,max_tiles_y:48,wet_velocity_x:0.0,wet_velocity_y:20.0};
        let record=crate::projectile::ProjectileRecord{position_x:48.0,position_y:32.0,width:16,height:16,velocity_y:20.0,flags_0:1<<15,..crate::projectile::ProjectileRecord::default()};
        let(next,result)=crate::projectile::movement_core_with_grid(record,input,&grid).unwrap();let velocity_y=next.velocity_y;assert_eq!((velocity_y,result.collided,result.segmented,result.down),(16.0,1,1,0));
        let wet=crate::projectile::ProjectileRecord{wet:1,..record};let(next,result)=crate::projectile::movement_core_with_grid(wet,input,&grid).unwrap();let velocity_y=next.velocity_y;assert_eq!((velocity_y,result.wet_velocity_y,result.collided),(16.0,16.0,1));
        let slow=crate::projectile::ProjectileRecord{velocity_y:8.0,..record};let(next,result)=crate::projectile::movement_core_with_grid(slow,input,&grid).unwrap();let velocity_y=next.velocity_y;assert_eq!((velocity_y,result.segmented,result.collided),(8.0,0,0));
    }

    #[test]
    fn p24_007b_projectile_core_preserves_skip_and_correct_slope_paths() {
        let grid=collision_grid();let setup=crate::projectile::ProjectileMovementSetupResult{collision_width:16,collision_height:16,collision_position_x:48.0,collision_position_y:32.0,..crate::projectile::ProjectileMovementSetupResult::default()};let input=crate::projectile::ProjectileMovementCoreInput{setup,max_tiles_x:8,max_tiles_y:48,..crate::projectile::ProjectileMovementCoreInput::default()};
        let skipped=crate::projectile::ProjectileRecord{projectile_type:466,local_ai:[0.0,1.0,0.0],position_x:48.0,position_y:32.0,width:16,height:16,velocity_y:20.0,flags_0:1<<15,..crate::projectile::ProjectileRecord::default()};let(next,result)=crate::projectile::movement_core_with_grid(skipped,input,&grid).unwrap();let velocity_y=next.velocity_y;assert_eq!((velocity_y,result.collided),(20.0,0));
        let correct=crate::projectile::ProjectileRecord{flags_1:1<<2,projectile_type:1,local_ai:[0.0;3],..skipped};let(next,result)=crate::projectile::movement_core_with_grid(correct,input,&grid).unwrap();let velocity_y=next.velocity_y;assert_eq!((velocity_y,result.sloping),(16.0,0));
    }

    #[test]
    fn movement_collision_preserves_platform_fallthrough_and_walks_down_slopes() {
        let mut grid = collision_grid();
        grid.platforms[2] = 1;
        grid.records[3 * 48 + 4] = TileRecord::default();
        grid.records[3 * 48 + 4] = TileRecord {
            tile_type: 2,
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
                true,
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
        grid.records[3 * 48 + 4] = TileRecord {
            tile_type: 1,
            s_header: 0x20 | (1 << 12),
            present: 1,
            ..Default::default()
        };
        assert_eq!(
            walk_down_slope(&grid, 31.51, 24.0, 1.0, 0.3, 18, 40, 0.3, 8, 48),
            Ok((31.51, 24.0, 1.0, 1.3))
        );
        assert_eq!(
            slope_collision(&grid, 0.0, 0.0, 1.0, 2.0, 16, 16, 0.0, false, false, 8, 48),
            Ok(([0.0, 0.0, 1.0, 2.0], false, false, false, false, false))
        );
    }

    #[test]
    fn movement_exports_reject_invalid_flags_without_partial_outputs() {
        let (mut x, mut y, mut up, mut down) = (7.0, 8.0, 9, 10);
        assert_eq!(
            trs_tile_collision(
                0, 0.0, 0.0, 0.0, 0.0, 1, 1, 2, 0, 1, 0, 0, 1, 8, 48, &mut x, &mut y, &mut up,
                &mut down
            ),
            BAD_ARGUMENT
        );
        assert_eq!((x, y, up, down), (7.0, 8.0, 9, 10));
        assert_eq!(
            trs_walk_down_slope(0.0, 0.0, 0.0, 0.0, 1, 1, 0.0, 8, 48, std::ptr::null_mut()),
            BAD_ARGUMENT
        );
    }

    #[test]
    fn composition_contacts_cover_all_sides_order_slopes_and_half_bricks() {
        let mut grid = collision_grid();
        let cases = [
            ((64.0, 64.0), 0),
            ((32.0, 64.0), 1),
            ((48.0, 80.0), 2),
            ((48.0, 48.0), 3),
            ((64.0, 48.0), 4),
            ((32.0, 48.0), 5),
        ];
        for ((x, y), side) in cases {
            let got = build_contacts(&grid, x, y, 16, 16, 8, 48).unwrap();
            assert!(
                got.iter().any(|v| v.side == side),
                "missing side {side}: {got:?}"
            );
        }
        grid.records[3 * 48 + 4].s_header = 0x20 | 0x400;
        let half = build_contacts(&grid, 48.0, 56.0, 16, 16, 8, 48).unwrap();
        assert!(half.iter().any(|v| v.side == 3 && v.overlap == 16));
        grid.records[3 * 48 + 4].s_header = 0x20 | (1 << 12);
        let slope = build_contacts(&grid, 48.0, 48.0, 16, 16, 8, 48).unwrap();
        assert!(slope.iter().any(|v| v.slope == 1));
        let empty = build_contacts(&grid, 0.0, 0.0, 1, 1, 8, 48).unwrap();
        assert!(empty.is_empty());
    }

    #[test]
    fn composition_steps_and_resize_preserve_exact_distances() {
        let mut grid = collision_grid();
        grid.records[3 * 48 + 4] = TileRecord::default();
        let mut state = ComposeState::default();
        for amount in [8.0, 16.0, 33.0] {
            assert_eq!(
                tile_collision_steps(
                    &grid, &mut state, 16.0, 32.0, 1.0, 0.0, amount, 16, 16, 8, 48
                ),
                Ok(amount)
            );
        }
        assert_eq!(
            try_change_size(
                &grid,
                &mut state,
                TrsRectangle {
                    x: 16,
                    y: 32,
                    width: 16,
                    height: 16
                },
                8,
                8,
                8,
                48
            ),
            Ok((
                true,
                TrsRectangle {
                    x: 12,
                    y: 40,
                    width: 8,
                    height: 8
                }
            ))
        );
        assert_eq!(
            try_change_size(
                &grid,
                &mut state,
                TrsRectangle {
                    x: 16,
                    y: 32,
                    width: 16,
                    height: 16
                },
                32,
                32,
                8,
                48
            ),
            Ok((
                true,
                TrsRectangle {
                    x: 8,
                    y: 16,
                    width: 32,
                    height: 32
                }
            ))
        );
        grid.records[1 * 48 + 2] = TileRecord {
            tile_type: 1,
            s_header: 0x20,
            present: 1,
            ..Default::default()
        };
        grid.records[3 * 48 + 2] = TileRecord {
            tile_type: 1,
            s_header: 0x20,
            present: 1,
            ..Default::default()
        };
        assert_eq!(
            try_change_size(
                &grid,
                &mut state,
                TrsRectangle {
                    x: 32,
                    y: 32,
                    width: 16,
                    height: 16
                },
                64,
                16,
                8,
                48
            )
            .unwrap()
            .0,
            false
        );
    }

    #[test]
    fn composition_clear_search_and_direction_cover_flags_and_segmentation() {
        let mut grid = collision_grid();
        grid.records[3 * 48 + 4] = TileRecord::default();
        let mut state = ComposeState::default();
        assert_eq!(
            clear_spot(
                &grid, &mut state, 32.0, 32.0, 2.0, 8, 8, false, false, 1, true, true, 8, 48
            ),
            Ok(true)
        );
        grid.records[3 * 48 + 3] = TileRecord {
            tile_type: 1,
            s_header: 0x20,
            present: 1,
            ..Default::default()
        };
        assert_eq!(
            clear_spot(
                &grid, &mut state, 48.0, 48.0, 16.0, 16, 16, false, false, 1, true, false, 8, 48
            ),
            Ok(false)
        );
        for dir in 0..4 {
            let found = find_tiles(
                &grid, &mut state, dir, 48.0, 48.0, 16.0, 33, 33, false, false, 1, true, true, 8,
                48,
            )
            .unwrap();
            assert!(found.len() <= 4);
        }
        let found = find_direction(
            &grid, &mut state, 48.0, 48.0, 16, 16, false, false, 1, 8, 48,
        )
        .unwrap();
        assert!(found.0 && (0..=3).contains(&found.1));
        assert_eq!(
            find_tiles(
                &grid, &mut state, 9, 0.0, 0.0, 1.0, 1, 1, false, false, 1, true, true, 8, 48
            ),
            Ok(Vec::new())
        );
    }

    #[test]
    fn composition_packed_layout_and_capacity_are_transactional() {
        assert_eq!(std::mem::size_of::<TrsTileContact>(), 24);
        assert_eq!(std::mem::size_of::<TrsPoint>(), 8);
        assert_eq!(std::mem::size_of::<TrsRectangle>(), 16);
        assert_eq!(std::mem::size_of::<TrsCollisionState>(), 20);
        let values = [TrsPoint { x: 1, y: 2 }, TrsPoint { x: 3, y: 4 }];
        let mut output = [TrsPoint { x: 77, y: 88 }];
        let mut count = -1;
        assert_eq!(
            write_slice(&values, output.as_mut_ptr(), 1, &mut count),
            WRONG_SIZE
        );
        assert_eq!(count, 2);
        assert_eq!(output[0], TrsPoint { x: 77, y: 88 });
        assert_eq!(
            write_slice(&values, std::ptr::null_mut(), 2, &mut count),
            BAD_ARGUMENT
        );
        let mut result = 77.0;
        let mut state = TrsCollisionState {
            up: 7,
            down: 7,
            stair: 7,
            stair_fall: 7,
            sloping: 7,
        };
        assert_eq!(
            trs_tile_collision_steps(
                0.0,
                0.0,
                1.0,
                0.0,
                1.0,
                1,
                1,
                8,
                48,
                state,
                &mut result,
                &mut state
            ),
            BAD_ARGUMENT
        );
        assert_eq!(result, 77.0);
    }

    #[test]
    fn any_collision_covers_floor_walls_ceiling_half_bricks_and_actuation() {
        let mut grid = collision_grid();
        assert_eq!(
            any_collision(&grid, 48.0, 32.0, 0.0, 20.0, 16, 16, None, false, 8, 48),
            Ok((0.0, 16.0))
        );
        assert_eq!(
            any_collision(&grid, 16.0, 64.0, 20.0, 0.0, 16, 16, None, false, 8, 48),
            Ok((16.0, 0.0))
        );
        assert_eq!(
            any_collision(&grid, 48.0, 81.0, 0.0, -10.0, 16, 16, None, false, 8, 48),
            Ok((0.0, -0.99))
        );
        grid.records[3 * 48 + 4].s_header = 0x20 | 0x400;
        assert_eq!(
            any_collision(&grid, 48.0, 40.0, 0.0, 20.0, 16, 16, None, false, 8, 48),
            Ok((0.0, 16.0))
        );
        grid.records[3 * 48 + 4].s_header = 0x20 | 0x40;
        assert_eq!(
            any_collision(&grid, 48.0, 32.0, 0.0, 20.0, 16, 16, None, false, 8, 48),
            Ok((0.0, 20.0))
        );
        assert_eq!(
            any_collision(&grid, 48.0, 32.0, 0.0, 20.0, 16, 16, None, true, 8, 48),
            Ok((0.0, 16.0))
        );
    }

    #[test]
    fn specific_any_collision_uses_caller_rules_and_solid_top_only_for_sides() {
        let mut grid = collision_grid();
        let allow = [0u8, 1, 0];
        let deny = [0u8; 3];
        assert_eq!(
            any_collision(
                &grid,
                48.0,
                32.0,
                0.0,
                20.0,
                16,
                16,
                Some(&allow),
                false,
                8,
                48
            ),
            Ok((0.0, 16.0))
        );
        assert_eq!(
            any_collision(
                &grid,
                48.0,
                32.0,
                0.0,
                20.0,
                16,
                16,
                Some(&deny),
                false,
                8,
                48
            ),
            Ok((0.0, 20.0))
        );
        grid.records[3 * 48 + 4].tile_type = 0;
        assert_eq!(
            any_collision(&grid, 48.0, 32.0, 0.0, 20.0, 16, 16, None, false, 8, 48),
            Ok((0.0, 16.0))
        );
        assert_eq!(
            any_collision(
                &grid,
                48.0,
                32.0,
                0.0,
                20.0,
                16,
                16,
                Some(&[1]),
                false,
                8,
                48
            ),
            Ok((0.0, 16.0))
        );
        grid.records[3 * 48 + 4].tile_type = 2;
        assert_eq!(
            any_collision(
                &grid,
                16.0,
                64.0,
                20.0,
                0.0,
                16,
                16,
                Some(&[0, 0, 1]),
                false,
                8,
                48
            ),
            Ok((20.0, 0.0))
        );
        assert_eq!(
            any_collision(
                &grid,
                48.0,
                32.0,
                0.0,
                20.0,
                16,
                16,
                Some(&[0, 0]),
                false,
                8,
                48
            ),
            Err(BAD_ARGUMENT)
        );
    }

    #[test]
    fn advanced_collision_covers_ignore_platform_gravity_slopes_and_null_neighbors() {
        let mut grid = collision_grid();
        let keep = [0u8; 3];
        let mut ignore = keep;
        ignore[1] = 1;
        assert_eq!(
            advanced_collision(&grid, &keep, 48.0, 32.0, 0.0, 20.0, 16, 16, false, false, 1, 8, 48),
            Ok((0.0, 16.0, false, true))
        );
        assert_eq!(
            advanced_collision(
                &grid, &ignore, 48.0, 32.0, 0.0, 20.0, 16, 16, false, false, 1, 8, 48
            ),
            Ok((0.0, 20.0, false, false))
        );
        assert_eq!(
            advanced_collision(
                &grid, &keep, 48.0, 81.0, 0.0, -10.0, 16, 16, false, false, 1, 8, 48
            ),
            Ok((0.0, -0.99, true, false))
        );
        assert_eq!(
            advanced_collision(
                &grid, &keep, 48.0, 32.0, 0.0, 20.0, 16, 16, false, false, -1, 8, 48
            ),
            Ok((0.0, 15.99, false, true))
        );
        grid.records[3 * 48 + 4].tile_type = 2;
        assert_eq!(
            advanced_collision(&grid, &keep, 48.0, 32.0, 0.0, 20.0, 16, 16, true, false, 1, 8, 48),
            Ok((0.0, 16.0, false, true))
        );
        grid.records[3 * 48 + 4] = TileRecord {
            tile_type: 1,
            s_header: 0x20 | (1 << 12),
            present: 1,
            ..Default::default()
        };
        assert_eq!(
            advanced_collision(&grid, &keep, 48.0, 32.0, 0.0, 20.0, 16, 16, false, false, 1, 8, 48),
            Ok((0.0, 20.0, false, false))
        );
        grid.records[2 * 48 + 4] = TileRecord::default();
        grid.records[3 * 48 + 4] = TileRecord {
            tile_type: 1,
            s_header: 0x20,
            present: 1,
            ..Default::default()
        };
        assert_eq!(
            advanced_collision(&grid, &keep, 16.0, 64.0, 20.0, 0.0, 16, 16, false, false, 1, 8, 48),
            Ok((16.0, 0.0, false, false))
        );
    }

    #[test]
    fn any_advanced_exports_reject_bad_inputs_without_partial_outputs() {
        let (mut x, mut y, mut up, mut down) = (7.0, 8.0, 9, 10);
        let rules = [0u8; 3];
        assert_eq!(
            trs_any_collision(0.0, 0.0, 0.0, 0.0, 1, 1, 2, 8, 48, &mut x, &mut y),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_any_collision_specific(
                0.0,
                0.0,
                0.0,
                0.0,
                1,
                1,
                std::ptr::null(),
                1,
                0,
                8,
                48,
                &mut x,
                &mut y
            ),
            BAD_ARGUMENT
        );
        assert_eq!(
            trs_advanced_tile_collision(
                rules.as_ptr(),
                3,
                0.0,
                0.0,
                0.0,
                0.0,
                1,
                1,
                0,
                0,
                0,
                8,
                48,
                &mut x,
                &mut y,
                &mut up,
                &mut down
            ),
            BAD_ARGUMENT
        );
        assert_eq!((x, y, up, down), (7.0, 8.0, 9, 10));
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
