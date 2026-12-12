//! `SmartCursorHelper.SmartCursorLookup` (pristine `GameContent/SmartCursorHelper.cs`, 2,950 lines), ported 1:1 for the
//! simulation (plan 70, "8c1 part 7"). Sub-slices: C-L1 entry, usage info, reach, paint lookup, hover check, step order and
//! the write-back; C-L2 pickaxe, axe and hammer steps; C-L3 placement steps (walls, torches, lawn mower, blocks, wires,
//! wrenches, actuators); C-L4 plant, paint and item steps; C-L5 forced target and continuity (platforms).
//!
//! The function is pure over its inputs: the tile grid (`Main.tile`), the facts of [`SmartCursorIn`] and the state it keeps
//! between ticks ([`SmartCursorState`]: `_lockedDesiredDirection`, `_lockedContinuityCoords`). Outputs are
//! [`SmartCursorOut`] (`Main.SmartCursorShowing/X/Y`, `Player.tileTargetX/Y`, `player.poundRelease`). Everything vanilla
//! reads from objects the sim does not hold is an explicit field of [`SmartCursorIn`] (see the plan 70 "8c1 part 7" table
//! of inputs).
//!
//! A C# exception inside the lookup (a null tile, an index outside `Main.tile`) is `Err`: `Player.Update` catches it
//! (25609-25620), so the outputs written up to that point stay, as here.

use crate::content_sets::{main as ms, tile as ts};
use crate::item_record::ItemRecord;
use crate::npc::{NpcPeer, NpcPlayer};
use crate::sim::input::PlayerInput;
use crate::tile_grid::{self, EmptyTileNpc, EmptyTilePlayer, Grid, TrsPoint};

/// A tile slot that is null in `Main.tile` (`NullReferenceException`), an index outside it (`IndexOutOfRangeException`) and
/// a list read past its end (`ArgumentOutOfRangeException`): vanilla throws, `Player.Update` catches.
pub const ERR_NULL: i32 = 1;
pub const ERR_RANGE: i32 = 2;
pub const ERR_ARG: i32 = 3;

type R<T> = Result<T, i32>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    fn new(x: i32, y: i32) -> Self {
        Point { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    fn new(x: f32, y: f32) -> Self {
        Vec2 { x, y }
    }
    fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
    fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
    /// `Vector2.Distance`: `(float)Math.Sqrt(dx * dx + dy * dy)` with the sum in float.
    fn distance(self, o: Vec2) -> f32 {
        let dx = self.x - o.x;
        let dy = self.y - o.y;
        ((dx * dx + dy * dy) as f64).sqrt() as f32
    }
    fn length(self) -> f32 {
        ((self.x * self.x + self.y * self.y) as f64).sqrt() as f32
    }
    fn dot(self, o: Vec2) -> f32 {
        self.x * o.x + self.y * o.y
    }
}

/// `new Vector2(p.X, p.Y) * 16f + Vector2.One * 8f` (a tile's centre; also `Point.ToWorldCoordinates()`).
fn tile_center(p: Point) -> Vec2 {
    Vec2::new(p.x as f32 * 16.0 + 8.0, p.y as f32 * 16.0 + 8.0)
}

/// One tile as `Main.tile[x, y]` holds it (`TileRecord` fields; accessors as `Tile.cs`).
#[derive(Clone, Copy)]
struct T {
    ty: i32,
    wall: i32,
    liquid: i32,
    s: u16,
    b: u8,
    b3: u8,
    fx: i32,
    fy: i32,
}

impl T {
    fn active(&self) -> bool {
        self.s & 0x20 != 0
    }
    fn inactive(&self) -> bool {
        self.s & 0x40 != 0
    }
    fn nactive(&self) -> bool {
        self.s & 0x60 == 0x20
    }
    fn half(&self) -> bool {
        self.s & 0x400 != 0
    }
    fn slope(&self) -> i32 {
        ((self.s & 0x7000) >> 12) as i32
    }
    fn actuator(&self) -> bool {
        self.s & 0x800 != 0
    }
    fn wire(&self) -> bool {
        self.s & 0x80 != 0
    }
    fn wire2(&self) -> bool {
        self.s & 0x100 != 0
    }
    fn wire3(&self) -> bool {
        self.s & 0x200 != 0
    }
    fn wire4(&self) -> bool {
        self.b & 0x80 != 0
    }
    fn color(&self) -> i32 {
        (self.s & 0x1F) as i32
    }
    fn wall_color(&self) -> i32 {
        (self.b & 0x1F) as i32
    }
    fn liquid_type(&self) -> i32 {
        ((self.b & 0x60) >> 5) as i32
    }
    fn lava(&self) -> bool {
        self.b & 0x60 == 0x20
    }
    fn fullbright_block(&self) -> bool {
        self.b3 & 0x80 != 0
    }
    fn invisible_block(&self) -> bool {
        self.b3 & 0x20 != 0
    }
    fn fullbright_wall(&self) -> bool {
        self.s & 0x8000 != 0
    }
    fn invisible_wall(&self) -> bool {
        self.b3 & 0x40 != 0
    }
}

fn set(s: &crate::item::id_sets::IdSet, id: i32) -> bool {
    s.get(id) != 0
}

/// The held item's fields the lookup reads (`Item`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SmartItem {
    pub type_: i32,
    pub create_tile: i32,
    pub create_wall: i32,
    pub tile_wand: i32,
    pub tile_boost: i32,
    pub pick: i32,
    pub axe: i32,
    pub hammer: i32,
    pub place_style: i32,
}

impl SmartItem {
    pub fn from_record(r: &ItemRecord) -> Self {
        SmartItem {
            type_: r.type_,
            create_tile: r.create_tile,
            create_wall: r.create_wall,
            tile_wand: r.tile_wand,
            tile_boost: r.tile_boost,
            pick: r.pick,
            axe: r.axe,
            hammer: r.hammer,
            place_style: r.place_style,
        }
    }
}

/// Another player (`Main.player[k]`) as the lookup reads it: `Boulders` (hitbox), `Collision.EmptyTile` and the netMode 1
/// pickaxe offsets (`HeldItem.pick`, `itemAnimation`, `Center`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Peer {
    pub active: bool,
    pub dead: bool,
    pub ghost: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub held_pick: i32,
    pub item_animation: i32,
    pub center: Vec2,
}

/// Everything the lookup reads, besides the tile grid and its own state.
#[derive(Clone, Debug)]
pub struct SmartCursorIn {
    // Player (`player`).
    pub who_am_i: i32,
    pub active: bool,
    pub dead: bool,
    pub position: Vec2,
    pub width: i32,
    pub height: i32,
    pub direction: i32,
    pub grav_dir: f32,
    pub control_use_item: bool,
    pub pound_release: bool,
    pub actuation_rod_lock: bool,
    pub actuation_rod_lock_setting: bool,
    pub block_range: i32,
    /// `Player.tileTargetX/Y` (statics) and `tileRangeX/Y`.
    pub tile_target_x: i32,
    pub tile_target_y: i32,
    pub tile_range_x: i32,
    pub tile_range_y: i32,
    /// `HeldItem`.
    pub item: SmartItem,
    /// `FindPaintOrCoating()`: `Some((paint, paintCoating))` of the first paint item, `None` for null.
    pub paint_item: Option<(i32, i32)>,
    /// `Main.projectile[grappling[i]].Center` for `i < grapCount` (pixels).
    pub grapple_centers: Vec<Vec2>,
    // Main.
    pub mouse_world: Vec2,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub world_surface: f64,
    pub net_mode: i32,
    pub smart_cursor_is_used: bool,
    pub using_gamepad: bool,
    /// With `using_gamepad`: `navigatorDirections == Zero && both thumbsticks < 0.05` (`Step_Pickaxe_MineSolids`).
    pub gamepad_idle: bool,
    pub day_time: bool,
    pub blood_moon: bool,
    pub moon_phase: i32,
    pub raining: bool,
    pub cloud_alpha: f32,
    pub remix_world: bool,
    pub hard_mode: bool,
    pub time: f64,
    /// `Player.SmartCursorSettings.SmartAxeAfterPickaxe` / `SmartBlocksEnabled`; `WiresUI.Settings.ToolMode` (bit 1 red,
    /// 2 blue, 4 green, 8 yellow, 16 cutter: `MultiToolMode`).
    pub smart_axe_after_pickaxe: bool,
    pub smart_blocks_enabled: bool,
    pub wires_tool_mode: i32,
    /// `Main.player[0..255]` (index = whoAmI; shorter is fine: the rest are inactive) and the NPC rectangles.
    pub peers: Vec<Peer>,
    pub npcs: Vec<EmptyTileNpc>,
    /// `Chest.CanDestroyChest(x, y)` for a chest origin (the chest's items are managed state).
    pub can_destroy_chest: fn(i32, i32) -> bool,
    /// Test harness only: the highest sub-slice whose steps run (C-L1 = 1 .. C-L5 = 5; 9 = all).
    pub slice_limit: u8,
}

/// `SmartCursorHelper`'s private statics (kept between ticks).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SmartCursorState {
    pub locked_desired_direction: Option<Point>,
    pub locked_continuity_coords: Option<Point>,
}

/// `Main.SmartCursorShowing/X/Y`, `Player.tileTargetX/Y` and `player.poundRelease` after the call.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SmartCursorOut {
    pub showing: bool,
    pub x: i32,
    pub y: i32,
    pub tile_target_x: i32,
    pub tile_target_y: i32,
    pub pound_release: bool,
}

/// `SmartCursorUsageInfo` (its `mouse` is mutated by the hammer and pickaxe steps and read by the later ones).
struct Info {
    item: SmartItem,
    mouse: Vec2,
    position: Vec2,
    center: Vec2,
    screen_target_x: i32,
    screen_target_y: i32,
    rsx: i32,
    rex: i32,
    rsy: i32,
    rey: i32,
    paint_lookup: i32,
    paint_coating_lookup: i32,
}

struct Look<'a> {
    grid: &'a Grid,
    inp: &'a SmartCursorIn,
    st: &'a mut SmartCursorState,
    out: &'a mut SmartCursorOut,
    info: Info,
    targets: Vec<Point>,
    points: Vec<Point>,
    endpoints: Vec<Point>,
    grapple_targets: Vec<Point>,
}

fn in_tile_bounds(x: i32, y: i32, sx: i32, sy: i32, ex: i32, ey: i32) -> bool {
    x >= sx && x <= ex && y >= sy && y <= ey
}

fn remove_first(v: &mut Vec<Point>, p: Point) {
    if let Some(i) = v.iter().position(|q| *q == p) {
        v.remove(i);
    }
}

fn clamp(v: i32, lo: i32, hi: i32) -> i32 {
    // `Utils.Clamp(int, min, max)`.
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// `SmartCursorHelper.SmartCursorLookup(player)`. `out` starts as the caller's current statics (`SmartCursorX/Y` and
/// the tile target keep their values unless the lookup finds a target).
pub(crate) fn smart_cursor_lookup(grid: &Grid, inp: &SmartCursorIn, st: &mut SmartCursorState, out: &mut SmartCursorOut) -> R<()> {
    out.showing = false;
    let continuity = using_smart_cursor_with_continuity(inp);
    if !inp.control_use_item || !inp.smart_cursor_is_used || !continuity {
        st.locked_desired_direction = None;
        st.locked_continuity_coords = None;
    }
    if !inp.smart_cursor_is_used {
        return Ok(());
    }
    let item = inp.item;
    let center = Vec2::new(
        inp.position.x + inp.width as f32 / 2.0,
        inp.position.y + inp.height as f32 / 2.0,
    );
    let screen_target_x = clamp(inp.tile_target_x, 10, inp.max_tiles_x - 10);
    let screen_target_y = clamp(inp.tile_target_y, 10, inp.max_tiles_y - 10);
    let mut look = Look {
        grid,
        inp,
        st,
        out,
        info: Info {
            item,
            mouse: inp.mouse_world,
            position: inp.position,
            center,
            screen_target_x,
            screen_target_y,
            rsx: 0,
            rex: 0,
            rsy: 0,
            rey: 0,
            paint_lookup: 0,
            paint_coating_lookup: 0,
        },
        targets: Vec::new(),
        points: Vec::new(),
        endpoints: Vec::new(),
        grapple_targets: Vec::new(),
    };
    look.run()
}

/// `UsingSmartCursorWithContinuity(player)`.
fn using_smart_cursor_with_continuity(inp: &SmartCursorIn) -> bool {
    let held = inp.item;
    if held.create_tile >= 0 {
        return set(&ts::PLATFORMS, held.create_tile);
    }
    false
}

impl<'a> Look<'a> {
    /// `Main.tile[x, y]`: an index outside the array or a null slot throws in vanilla.
    fn t(&self, x: i32, y: i32) -> R<T> {
        match self.tile(x, y)? {
            Some(t) => Ok(t),
            None => Err(ERR_NULL),
        }
    }

    /// `Main.tile[x, y]` as an optional (a null slot is `None`; an index outside the array is an exception).
    fn tile(&self, x: i32, y: i32) -> R<Option<T>> {
        let g = self.grid;
        if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
            return Err(ERR_RANGE);
        }
        let r = g.records[x as usize * g.height + y as usize];
        if r.present == 0 {
            return Ok(None);
        }
        Ok(Some(T {
            ty: r.tile_type as i32,
            wall: r.wall as i32,
            liquid: r.liquid as i32,
            s: r.s_header,
            b: r.b_header,
            b3: r.b_header3,
            fx: r.frame_x as i32,
            fy: r.frame_y as i32,
        }))
    }

    fn active_at(&self, x: i32, y: i32) -> R<bool> {
        Ok(self.t(x, y)?.active())
    }

    fn solid(&self, ty: i32) -> bool {
        usize::try_from(ty).ok().and_then(|i| self.grid.solid.get(i)).map_or(false, |v| *v != 0)
    }

    fn solid_top(&self, ty: i32) -> bool {
        usize::try_from(ty).ok().and_then(|i| self.grid.solid_top.get(i)).map_or(false, |v| *v != 0)
    }

    fn no_attach(&self, ty: i32) -> bool {
        usize::try_from(ty).ok().and_then(|i| self.grid.no_attach.get(i)).map_or(false, |v| *v != 0)
    }

    /// `WorldGen.SolidTile(Tile)`.
    fn solid_tile(&self, t: &T) -> bool {
        t.nactive() && self.solid(t.ty) && !self.solid_top(t.ty) && !t.half() && t.slope() == 0
    }

    /// `WorldGen.SolidTile(int i, int j)` is the same predicate through `Main.tile[i, j]` (null: true).
    fn solid_tile_at(&self, x: i32, y: i32) -> R<bool> {
        match self.tile(x, y)? {
            None => Ok(true),
            Some(t) => Ok(self.solid_tile(&t)),
        }
    }

    /// `WorldGen.SolidTile2(Tile)`.
    fn solid_tile2(&self, t: &T) -> bool {
        t.active() && self.solid(t.ty) && t.slope() == 0 && !t.half() && !t.inactive()
    }

    /// `Collision.EmptyTile(x, y, ignoreTiles)` over every active player and NPC.
    fn empty_tile(&self, x: i32, y: i32, ignore_tiles: bool) -> R<bool> {
        let players: Vec<EmptyTilePlayer> = self
            .inp
            .peers
            .iter()
            .map(|p| EmptyTilePlayer {
                x: p.x,
                y: p.y,
                width: p.width,
                height: p.height,
                active: p.active as u8,
                dead: p.dead as u8,
                ghost: p.ghost as u8,
                reserved: 0,
            })
            .collect();
        tile_grid::empty_tile(self.grid, x, y, ignore_tiles, &players, &self.inp.npcs).map_err(|_| ERR_RANGE)
    }

    /// `WorldGen.EmptyTileCheck(startX, endX, startY, endY, ignoreID)`.
    fn empty_tile_check(&self, sx: i32, ex: i32, sy: i32, ey: i32, ignore_id: i32) -> R<bool> {
        if sx < 0 || ex >= self.inp.max_tiles_x || sy < 0 || ey >= self.inp.max_tiles_y {
            return Ok(false);
        }
        let flag = ignore_id != -1 && set(&ts::COMMON_SAPLING, ignore_id);
        for i in sx..ex + 1 {
            for j in sy..ey + 1 {
                let t = self.t(i, j)?;
                if !t.active() {
                    continue;
                }
                match ignore_id {
                    -1 => return Ok(false),
                    11 => {
                        if t.ty != 11 {
                            return Ok(false);
                        }
                        continue;
                    }
                    71 => {
                        if t.ty != 71 {
                            return Ok(false);
                        }
                        continue;
                    }
                    _ => {}
                }
                if flag && !set(&ts::COMMON_SAPLING, t.ty) {
                    match t.ty {
                        3 | 24 | 32 | 61 | 62 | 69 | 71 | 73 | 74 | 82 | 83 | 84 | 110 | 113 | 184 | 201 | 233 | 352 | 485 | 529 | 530 | 637 | 655 => continue,
                        _ => {}
                    }
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// `WorldGen.CanKillTile(i, j)` (`blockDamaged` is not read here).
    fn can_kill_tile(&self, i: i32, j: i32) -> R<bool> {
        if i < 0 || j < 0 || i >= self.inp.max_tiles_x || j >= self.inp.max_tiles_y {
            return Ok(false);
        }
        let tile = match self.tile(i, j)? {
            None => return Ok(false),
            Some(t) => t,
        };
        if !tile.active() {
            return Ok(false);
        }
        if tile.wall == 350 {
            return Ok(false);
        }
        let tile2 = if j >= 1 { self.tile(i, j - 1)? } else { None };
        if let Some(t2) = tile2 {
            if t2.active() {
                let ty = t2.ty;
                if set(&ts::IS_A_TREE_TRUNK, ty)
                    && tile.ty != ty
                    && (t2.fx != 66 || t2.fy < 0 || t2.fy > 44)
                    && (t2.fx != 88 || t2.fy < 66 || t2.fy > 110)
                    && t2.fy < 198
                {
                    return Ok(false);
                }
                match ty {
                    323 => {
                        if tile.ty != ty && (t2.fx == 66 || t2.fx == 220) {
                            return Ok(false);
                        }
                    }
                    21 | 26 | 72 | 77 | 88 | 467 | 488 => {
                        if tile.ty != ty {
                            return Ok(false);
                        }
                    }
                    80 => {
                        if tile.ty != ty {
                            let num = t2.fx / 18;
                            if (num as u32) <= 1 || ((num - 4) as u32) <= 1 {
                                return Ok(false);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if set(&ts::BOULDERS, tile.ty) && self.check_boulder_chest(i, j)? {
            return Ok(false);
        }
        match tile.ty {
            10 => {
                if is_locked_door(&tile) {
                    return Ok(false);
                }
            }
            235 => {
                let num2 = i - tile.fx % 54 / 18;
                for k in 0..3 {
                    let t3 = self.t(num2 + k, j - 1)?;
                    if t3.active() && self.reason_to_return_early(tile.ty, &t3, true) {
                        return Ok(false);
                    }
                }
            }
            21 | 467 => {
                if !(self.inp.can_destroy_chest)(i - tile.fx / 18 % 2, j - tile.fy / 18) {
                    return Ok(false);
                }
            }
            88 => {
                if !(self.inp.can_destroy_chest)(i - tile.fx / 18 % 3, j - tile.fy / 18) {
                    return Ok(false);
                }
            }
            _ => {}
        }
        Ok(true)
    }

    /// `WorldGen.CheckTileBreakability_HasReasonToReturnEarly(ignoreType, target, scanForContainer)`.
    fn reason_to_return_early(&self, ignore_type: i32, target: &T, scan_for_container: bool) -> bool {
        if ignore_type != target.ty {
            if target.ty == 77 && !self.inp.hard_mode {
                return true;
            }
            if PREVENTS_TILE_REMOVAL_IF_ON_TOP_OF_IT(target.ty) {
                return true;
            }
        }
        if is_locked_door(target) {
            return true;
        }
        scan_for_container && is_a_container(target)
    }

    /// `WorldGen.CheckBoulderChest(i, j)`.
    fn check_boulder_chest(&self, i: i32, j: i32) -> R<bool> {
        let here = self.t(i, j)?;
        let mut num = here.fx / 18 * -1;
        if num < -1 {
            num += 2;
        }
        num += i;
        let mut num2 = here.fy;
        while num2 >= 36 {
            num2 -= 36;
        }
        num2 = j - num2 / 18;
        let ty = here.ty;
        let a = self.t(num, num2 - 1)?;
        let b = self.t(num + 1, num2 - 1)?;
        Ok(self.reason_to_return_early(ty, &a, true) || self.reason_to_return_early(ty, &b, true))
    }
}

fn is_locked_door(t: &T) -> bool {
    if t.ty == 10 && t.fy >= 594 && t.fy <= 646 {
        return t.fx < 54;
    }
    false
}

fn is_a_container(t: &T) -> bool {
    set(&ts::BASIC_DRESSER, t.ty) || t.ty == 470 || t.ty == 475 || set(&ts::BASIC_CHEST, t.ty) || set(&ts::BASIC_CHEST_FAKE, t.ty)
}

#[allow(non_snake_case)]
fn PREVENTS_TILE_REMOVAL_IF_ON_TOP_OF_IT(ty: i32) -> bool {
    set(&ts::PREVENTS_TILE_REMOVAL_IF_ON_TOP_OF_IT, ty)
}


// ---------------------------------------------------------------------------------------------------------------------
// C-L1: the entry (SmartCursorHelper.cs 61-165) and its order of steps.

impl<'a> Look<'a> {
    fn run(&mut self) -> R<()> {
        let inp = self.inp;
        if self.tile(self.info.screen_target_x, self.info.screen_target_y)?.is_none() {
            return Ok(());
        }
        let flag = self.is_hovering_over_an_interactable_tile_that_blocks_smart_cursor()?;
        self.try_finding_paint_in_player_inventory();
        let mut num = self.info.item.tile_boost;
        if self.info.item.create_wall > 0 || self.info.item.create_tile > 0 || self.info.item.tile_wand > 0 {
            num += inp.block_range;
        }
        self.get_tile_region(num);
        self.info.rsx = clamp(self.info.rsx, 10, inp.max_tiles_x - 10);
        self.info.rex = clamp(self.info.rex, 10, inp.max_tiles_x - 10);
        self.info.rsy = clamp(self.info.rsy, 10, inp.max_tiles_y - 10);
        self.info.rey = clamp(self.info.rey, 10, inp.max_tiles_y - 10);
        let i = &self.info;
        if !flag
            || i.screen_target_x < i.rsx
            || i.screen_target_x > i.rex
            || i.screen_target_y < i.rsy
            || i.screen_target_y > i.rey
        {
            self.grapple_targets.clear();
            for c in inp.grapple_centers.iter() {
                self.grapple_targets.push(Point::new(c.x as i32 / 16, c.y as i32 / 16));
            }
            let mut fx = -1;
            let mut fy = -1;
            let lim = inp.slice_limit;
            if !inp.smart_axe_after_pickaxe {
                self.step_axe(&mut fx, &mut fy)?;
            }
            self.step_force_cursor_to_any_minable_thing(&mut fx, &mut fy)?;
            self.step_pickaxe_mine_shinies(&mut fx, &mut fy)?;
            self.step_pickaxe_mine_solids(&mut fx, &mut fy)?;
            if inp.smart_axe_after_pickaxe {
                self.step_axe(&mut fx, &mut fy)?;
            }
            self.step_colored_wrenches(&mut fx, &mut fy)?;
            self.step_multicolor_wrench(&mut fx, &mut fy)?;
            self.step_hammers(&mut fx, &mut fy)?;
            self.step_actuation_rod(&mut fx, &mut fy)?;
            self.step_wire_cutter(&mut fx, &mut fy)?;
            self.step_platforms(&mut fx, &mut fy)?;
            self.step_minecart_tracks(&mut fx, &mut fy)?;
            self.step_walls(&mut fx, &mut fy)?;
            self.step_pumpkin_seeds(&mut fx, &mut fy)?;
            self.step_grass_seeds(&mut fx, &mut fy)?;
            self.step_moss(&mut fx, &mut fy)?;
            self.step_pigronata(&mut fx, &mut fy)?;
            self.step_boulders(&mut fx, &mut fy)?;
            self.step_torch(&mut fx, &mut fy)?;
            self.step_lawn_mower(&mut fx, &mut fy)?;
            self.step_blocks_filling(&mut fx, &mut fy)?;
            self.step_blocks_lines(&mut fx, &mut fy)?;
            self.step_paint_roller(&mut fx, &mut fy)?;
            self.step_paint_brush(&mut fx, &mut fy)?;
            self.step_paint_scrapper(&mut fx, &mut fy)?;
            self.step_acorns(&mut fx, &mut fy)?;
            self.step_gem_corns(&mut fx, &mut fy)?;
            self.step_empty_buckets(&mut fx, &mut fy)?;
            self.step_actuators(&mut fx, &mut fy)?;
            self.step_alchemy_seeds(&mut fx, &mut fy)?;
            self.step_planter_box(&mut fx, &mut fy)?;
            self.step_clay_pots(&mut fx, &mut fy)?;
            self.step_staff_of_regrowth(&mut fx, &mut fy)?;
            let _ = lim;
            if fx != -1 && fy != -1 {
                self.out.x = fx;
                self.out.tile_target_x = fx;
                self.out.y = fy;
                self.out.tile_target_y = fy;
                self.out.showing = true;
            }
            self.grapple_targets.clear();
        }
        Ok(())
    }

    /// `IsHoveringOverAnInteractableTileThatBlocksSmartCursor`.
    fn is_hovering_over_an_interactable_tile_that_blocks_smart_cursor(&self) -> R<bool> {
        let mut result = false;
        let tile = self.t(self.info.screen_target_x, self.info.screen_target_y)?;
        if tile.active() {
            if set(&ts::DISABLE_SMART_CURSOR, tile.ty) {
                result = true;
            }
            if tile.ty == 314 && self.inp.grav_dir == 1.0 {
                result = true;
            }
        }
        Ok(result)
    }

    /// `TryFindingPaintInplayerInventory`.
    fn try_finding_paint_in_player_inventory(&mut self) {
        self.info.paint_lookup = 0;
        self.info.paint_coating_lookup = 0;
        let ty = self.info.item.type_;
        if ty == 1071 || ty == 1543 || ty == 1072 || ty == 1544 {
            if let Some((paint, coating)) = self.inp.paint_item {
                self.info.paint_coating_lookup = coating;
                self.info.paint_lookup = paint;
            }
        }
    }

    /// `TileReachCheckSettings.Simple.GetTileRegion(player, out sx, out sy, out ex, out ey, TB)`.
    fn get_tile_region(&mut self, tb: i32) {
        let inp = self.inp;
        let mut x = inp.tile_range_x;
        let mut y = inp.tile_range_y;
        if x > 20 {
            x = 20;
        }
        if y > 20 {
            y = 20;
        }
        x += tb;
        y += tb;
        self.info.rsx = (inp.position.x / 16.0) as i32 - x;
        self.info.rex = (((inp.position.x + inp.width as f32) / 16.0) as f64).ceil() as i32 - 1 + x;
        self.info.rsy = (inp.position.y / 16.0) as i32 - y;
        self.info.rey = (((inp.position.y + inp.height as f32) / 16.0) as f64).ceil() as i32 - 1 + y;
    }

    /// The common tail of the target steps: the target nearest to `mouse` (the first on a tie), `None` when there is none.
    /// `filter` skips a target (the `EmptyTile` and "not a track" tests); `Some((num, point))` has `num == -1` when every
    /// target was skipped.
    fn nearest(&self, from: Vec2, filter: &dyn Fn(&Self, Point) -> R<bool>) -> R<Option<(f32, Point)>> {
        if self.targets.is_empty() {
            return Ok(None);
        }
        let mut num = -1f32;
        let mut point = self.targets[0];
        for k in 0..self.targets.len() {
            let t = self.targets[k];
            if filter(self, t)? {
                let d = tile_center(t).distance(from);
                if num == -1.0 || d < num {
                    num = d;
                    point = t;
                }
            }
        }
        Ok(Some((num, point)))
    }

    /// Nearest target to the mouse, then the reach test: `focused = point` when it is in the reach box (and, with
    /// `need_found`, when some target passed the filter).
    fn finish_nearest(&mut self, fx: &mut i32, fy: &mut i32, filter: &dyn Fn(&Self, Point) -> R<bool>, need_found: bool) -> R<()> {
        if let Some((num, point)) = self.nearest(self.info.mouse, filter)? {
            let i = &self.info;
            if in_tile_bounds(point.x, point.y, i.rsx, i.rsy, i.rex, i.rey) && (!need_found || num != -1.0) {
                *fx = point.x;
                *fy = point.y;
            }
        }
        self.targets.clear();
        Ok(())
    }
}

fn all(_: &Look, _: Point) -> R<bool> {
    Ok(true)
}

// ---------------------------------------------------------------------------------------------------------------------
// C-L2: the pickaxe, axe and hammer steps (SmartCursorHelper.cs 1546-1732, 2280-2700).

fn sign(v: f32) -> i32 {
    // `Math.Sign(float)`.
    if v > 0.0 {
        1
    } else if v < 0.0 {
        -1
    } else {
        0
    }
}

impl<'a> Look<'a> {
    fn step_pickaxe_mine_shinies(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 2 {
            return Ok(());
        }
        let i = &self.info;
        let (rsx, rsy, rex, rey) = (i.rsx, i.rsy, i.rex, i.rey);
        let item = i.item;
        if item.pick <= 0 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        let mut num = 0;
        for x in rsx..=rex {
            for y in rsy..=rey {
                let tile = self.t(x, y)?;
                self.t(x - 1, y)?;
                self.t(x + 1, y)?;
                self.t(x, y + 1)?;
                if !tile.active() {
                    continue;
                }
                let num2 = ts::SMART_CURSOR_PICKAXE_PRIORITY_OVERRIDE.get(tile.ty);
                if num2 > 0 {
                    if num < num2 {
                        num = num2;
                    }
                    self.targets.push(Point::new(x, y));
                }
            }
        }
        // `_targets2` is empty when the two `foreach` loops run, so nothing is removed.
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_pickaxe_mine_solids(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 2 {
            return Ok(());
        }
        let inp = self.inp;
        let width = inp.width;
        let height = inp.height;
        let grav_dir = inp.grav_dir;
        let position = inp.position;
        let center = self.info.center;
        if self.info.item.pick <= 0 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        if inp.using_gamepad && inp.gamepad_idle {
            self.info.mouse = center.add(Vec2::new((inp.direction * 1000) as f32, 0.0));
        }
        let vector = self.info.mouse.sub(center);
        let mut num = sign(vector.x);
        let mut num2 = sign(vector.y);
        if vector.x.abs() > vector.y.abs() * 3.0 {
            num2 = 0;
            self.info.mouse.y = center.y;
        }
        if vector.y.abs() > vector.x.abs() * 3.0 {
            num = 0;
            self.info.mouse.x = center.x;
        }
        self.points.clear();
        self.endpoints.clear();
        let mut num3 = 1;
        if num2 == -1 && num != 0 {
            num3 = -1;
        }
        let num4 = ((position.x + (width / 2) as f32 + ((width / 2 - 1) * num) as f32) / 16.0) as i32;
        let mut num5 = ((position.y as f64 + 0.1) / 16.0) as i32;
        if num3 == -1 {
            num5 = ((position.y + height as f32 - 1.0) / 16.0) as i32;
        }
        let num6 = width / 16 + if width % 16 != 0 { 1 } else { 0 };
        let num7 = height / 16 + if height % 16 != 0 { 1 } else { 0 };
        if num != 0 {
            for i in 0..num7 {
                if self.tile(num4, num5 + i * num3)?.is_some() {
                    self.points.push(Point::new(num4, num5 + i * num3));
                }
            }
        }
        if num2 != 0 {
            for j in 0..num6 {
                let px = (position.x / 16.0) as i32 + j;
                if self.tile(px, num5)?.is_some() {
                    self.points.push(Point::new(px, num5));
                }
            }
        }
        let mouse = self.info.mouse;
        let num8 = ((mouse.x + ((width / 2 - 1) * num) as f32) / 16.0) as i32;
        let mut num9 = ((mouse.y as f64 + 0.1 - (height / 2 + 1) as f64) / 16.0) as i32;
        if num3 == -1 {
            num9 = ((mouse.y + (height / 2) as f32 - 1.0) / 16.0) as i32;
        }
        if grav_dir == -1.0 && num2 == 0 {
            num9 += 1;
        }
        if grav_dir == 1.0 && num == 0 {
            num9 += 1;
        }
        if num9 < 10 {
            num9 = 10;
        }
        if num9 > inp.max_tiles_y - 10 {
            num9 = inp.max_tiles_y - 10;
        }
        let num10 = width / 16 + if width % 16 != 0 { 1 } else { 0 };
        let num11 = height / 16 + if height % 16 != 0 { 1 } else { 0 };
        if in_world(inp, num8, num9, 40) {
            if num != 0 {
                for k in 0..num11 {
                    if self.tile(num8, num9 + k * num3)?.is_some() {
                        self.endpoints.push(Point::new(num8, num9 + k * num3));
                    }
                }
            }
            if num2 != 0 {
                for l in 0..num10 {
                    let ex = ((mouse.x - (width / 2) as f32) / 16.0) as i32 + l;
                    if self.tile(ex, num9)?.is_some() {
                        self.endpoints.push(Point::new(ex, num9));
                    }
                }
            }
        }
        self.targets.clear();
        let gt: Vec<TrsPoint> = self.grapple_targets.iter().map(|p| TrsPoint { x: p.x, y: p.y }).collect();
        while !self.points.is_empty() && !self.endpoints.is_empty() {
            let item = self.points[0];
            let item2 = self.endpoints[0];
            let (hit, col) = tile_grid::hit_line(
                self.grid,
                item.x,
                item.y,
                item2.x,
                item2.y,
                num * grav_dir as i32,
                -num2 * grav_dir as i32,
                &gt,
                inp.max_tiles_x,
                inp.max_tiles_y,
            )
            .map_err(|_| ERR_RANGE)?;
            if !hit {
                remove_first(&mut self.points, item);
                remove_first(&mut self.endpoints, item2);
                continue;
            }
            let col = Point::new(col.x, col.y);
            if col.x != item2.x || col.y != item2.y {
                self.targets.push(col);
            }
            let tile = self.t(col.x, col.y)?;
            if !tile.inactive() && tile.active() && self.solid(tile.ty) && !self.solid_top(tile.ty) && !self.grapple_targets.contains(&col) {
                self.targets.push(col);
            }
            remove_first(&mut self.points, item);
            remove_first(&mut self.endpoints, item2);
        }
        let mut to_remove: Vec<Point> = Vec::new();
        for m in 0..self.targets.len() {
            let t = self.targets[m];
            if !self.can_kill_tile(t.x, t.y)? {
                to_remove.push(t);
            }
        }
        for t in to_remove {
            remove_first(&mut self.targets, t);
        }
        if !self.targets.is_empty() {
            let mut num12 = -1f32;
            let mut point = self.targets[0];
            let mut value = center;
            if inp.net_mode == 1 {
                let mut num13 = 0;
                let mut num14 = 0;
                let mut num15 = 0;
                let me = Peer { center, ..Peer::default() };
                let dist = |a: Vec2, b: Vec2| a.distance(b);
                for k in 0..(inp.who_am_i.max(0) as usize) {
                    let p = inp.peers.get(k).copied().unwrap_or_default();
                    if p.active && !p.dead && p.held_pick > 0 && p.item_animation > 0 {
                        if dist(me.center, p.center) <= 8.0 {
                            num13 += 1;
                        }
                        if dist(me.center, p.center) <= 80.0 && (p.center.y - center.y).abs() <= 12.0 {
                            num14 += 1;
                        }
                    }
                }
                for k in (inp.who_am_i + 1) as usize..255 {
                    let p = inp.peers.get(k).copied().unwrap_or_default();
                    if p.active && !p.dead && p.held_pick > 0 && p.item_animation > 0 && dist(me.center, p.center) <= 8.0 {
                        num15 += 1;
                    }
                }
                if num13 > 0 {
                    if num13 % 2 == 1 {
                        value.x += 12.0;
                    } else {
                        value.x -= 12.0;
                    }
                    if num14 % 2 == 1 {
                        value.y -= 12.0;
                    }
                }
                if num15 > 0 && num13 == 0 {
                    if num15 % 2 == 1 {
                        value.x -= 12.0;
                    } else {
                        value.x += 12.0;
                    }
                }
            }
            for k in 0..self.targets.len() {
                let d = tile_center(self.targets[k]).distance(value);
                if num12 == -1.0 || d < num12 {
                    num12 = d;
                    point = self.targets[k];
                }
            }
            let i = &self.info;
            if in_tile_bounds(point.x, point.y, i.rsx, i.rsy, i.rex, i.rey) {
                *fx = point.x;
                *fy = point.y;
            }
        }
        self.points.clear();
        self.endpoints.clear();
        self.targets.clear();
        Ok(())
    }

    fn step_axe(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 2 {
            return Ok(());
        }
        let i = &self.info;
        let (rsx, rsy, rex, rey) = (i.rsx, i.rsy, i.rex, i.rey);
        if i.item.axe <= 0 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        let mouse = i.mouse;
        let mut num = -1f32;
        for x in rsx..=rex {
            for y in rsy..=rey {
                if !self.active_at(x, y)? {
                    continue;
                }
                let tile = self.t(x, y)?;
                if !set(&ms::TILE_AXE, tile.ty) || set(&ts::IGNORE_SMART_CURSOR_PRIORITY_AXE, tile.ty) {
                    continue;
                }
                let mut num2 = x;
                let mut k = y;
                let ty = tile.ty;
                let inb = |a: i32, b: i32| in_tile_bounds(a, b, rsx, rsy, rex, rey);
                if set(&ts::IS_A_TREE_TRUNK, ty) {
                    if inb(num2 + 1, k) {
                        let c = self.t(num2, k)?;
                        if c.fy >= 198 && c.fx == 44 {
                            num2 += 1;
                        }
                        let c = self.t(num2, k)?;
                        if c.fx == 66 && c.fy <= 44 {
                            num2 += 1;
                        }
                        let c = self.t(num2, k)?;
                        if c.fx == 44 && c.fy >= 132 && c.fy <= 176 {
                            num2 += 1;
                        }
                    }
                    if inb(num2 - 1, k) {
                        let c = self.t(num2, k)?;
                        if c.fy >= 198 && c.fx == 66 {
                            num2 -= 1;
                        }
                        let c = self.t(num2, k)?;
                        if c.fx == 88 && c.fy >= 66 && c.fy <= 110 {
                            num2 -= 1;
                        }
                        let c = self.t(num2, k)?;
                        if c.fx == 22 && c.fy >= 132 && c.fy <= 176 {
                            num2 -= 1;
                        }
                    }
                    loop {
                        let c = self.t(num2, k)?;
                        if !(c.active() && c.ty == ty && self.t(num2, k + 1)?.ty == ty && inb(num2, k + 1)) {
                            break;
                        }
                        k += 1;
                    }
                }
                if tile.ty == 80 {
                    if inb(num2 + 1, k) {
                        let c = self.t(num2, k)?;
                        if c.fx == 54 {
                            num2 += 1;
                        }
                        let c = self.t(num2, k)?;
                        if c.fx == 108 && c.fy == 36 {
                            num2 += 1;
                        }
                    }
                    if inb(num2 - 1, k) {
                        let c = self.t(num2, k)?;
                        if c.fx == 36 {
                            num2 -= 1;
                        }
                        let c = self.t(num2, k)?;
                        if c.fx == 108 && c.fy == 18 {
                            num2 -= 1;
                        }
                    }
                    loop {
                        let c = self.t(num2, k)?;
                        if !(c.active() && c.ty == 80 && self.t(num2, k + 1)?.ty == 80 && inb(num2, k + 1)) {
                            break;
                        }
                        k += 1;
                    }
                }
                if tile.ty == 323 || tile.ty == 72 {
                    loop {
                        let c = self.t(num2, k)?;
                        let d = self.t(num2, k + 1)?;
                        if !(c.active() && ((c.ty == 323 && d.ty == 323) || (c.ty == 72 && d.ty == 72)) && inb(num2, k + 1)) {
                            break;
                        }
                        k += 1;
                    }
                }
                let num3 = Vec2::new(num2 as f32 * 16.0 + 8.0, k as f32 * 16.0 + 8.0).distance(mouse);
                if num == -1.0 || num3 < num {
                    num = num3;
                    *fx = num2;
                    *fy = k;
                }
            }
        }
        Ok(())
    }

    fn step_hammers(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 2 {
            return Ok(());
        }
        let inp = self.inp;
        let width = inp.width;
        let height = inp.height;
        if self.info.item.hammer > 0 && *fx == -1 && *fy == -1 {
            let center = self.info.center;
            let position = self.info.position;
            let vector = self.info.mouse.sub(center);
            let mut num = sign(vector.x);
            let mut num2 = sign(vector.y);
            if vector.x.abs() > vector.y.abs() * 3.0 {
                num2 = 0;
                self.info.mouse.y = center.y;
            }
            if vector.y.abs() > vector.x.abs() * 3.0 {
                num = 0;
                self.info.mouse.x = center.x;
            }
            self.points.clear();
            self.endpoints.clear();
            let mut num3 = 1;
            if num2 == -1 && num != 0 {
                num3 = -1;
            }
            let num4 = ((position.x + (width / 2) as f32 + ((width / 2 - 1) * num) as f32) / 16.0) as i32;
            let mut num5 = ((position.y as f64 + 0.1) / 16.0) as i32;
            if num3 == -1 {
                num5 = ((position.y + height as f32 - 1.0) / 16.0) as i32;
            }
            let num6 = width / 16 + if width % 16 != 0 { 1 } else { 0 };
            let num7 = height / 16 + if height % 16 != 0 { 1 } else { 0 };
            if num != 0 {
                for i in 0..num7 {
                    if self.tile(num4, num5 + i * num3)?.is_some() {
                        self.points.push(Point::new(num4, num5 + i * num3));
                    }
                }
            }
            if num2 != 0 {
                for j in 0..num6 {
                    let px = (position.x / 16.0) as i32 + j;
                    if self.tile(px, num5)?.is_some() {
                        self.points.push(Point::new(px, num5));
                    }
                }
            }
            let mouse = self.info.mouse;
            let num8 = ((mouse.x + ((width / 2 - 1) * num) as f32) / 16.0) as i32;
            let mut num9 = ((mouse.y as f64 + 0.1 - (height / 2 + 1) as f64) / 16.0) as i32;
            if num3 == -1 {
                num9 = ((mouse.y + (height / 2) as f32 - 1.0) / 16.0) as i32;
            }
            if inp.grav_dir == -1.0 && num2 == 0 {
                num9 += 1;
            }
            if num9 < 10 {
                num9 = 10;
            }
            if num9 > inp.max_tiles_y - 10 {
                num9 = inp.max_tiles_y - 10;
            }
            let num10 = width / 16 + if width % 16 != 0 { 1 } else { 0 };
            let num11 = height / 16 + if height % 16 != 0 { 1 } else { 0 };
            if num != 0 {
                for k in 0..num11 {
                    if self.tile(num8, num9 + k * num3)?.is_some() {
                        self.endpoints.push(Point::new(num8, num9 + k * num3));
                    }
                }
            }
            if num2 != 0 {
                for l in 0..num10 {
                    let ex = ((mouse.x - (width / 2) as f32) / 16.0) as i32 + l;
                    if self.tile(ex, num9)?.is_some() {
                        self.endpoints.push(Point::new(ex, num9));
                    }
                }
            }
            self.targets.clear();
            while !self.points.is_empty() {
                let item = self.points[0];
                // `_endpoints[0]` throws (ArgumentOutOfRange) when the list is shorter.
                let item2 = *self.endpoints.first().ok_or(ERR_ARG)?;
                let item3 = tile_grid::hit_line_wall(self.grid, item.x, item.y, item2.x, item2.y, inp.max_tiles_x, inp.max_tiles_y)
                    .map_err(|_| ERR_RANGE)?;
                let item3 = Point::new(item3.x, item3.y);
                if item3.x == -1 || item3.y == -1 {
                    remove_first(&mut self.points, item);
                    remove_first(&mut self.endpoints, item2);
                    continue;
                }
                if item3.x != item2.x || item3.y != item2.y {
                    self.targets.push(item3);
                }
                self.t(item3.x, item3.y)?;
                if self.hit_wall_substep(item3.x, item3.y)? {
                    self.targets.push(item3);
                }
                remove_first(&mut self.points, item);
                remove_first(&mut self.endpoints, item2);
            }
            if !self.targets.is_empty() {
                let mut num12 = -1f32;
                let mut point = Point::new(-1, -1);
                for m in 0..self.targets.len() {
                    let tm = self.targets[m];
                    let t = self.t(tm.x, tm.y)?;
                    if !t.active() || t.ty != 26 {
                        let d = tile_center(tm).distance(center);
                        if num12 == -1.0 || d < num12 {
                            num12 = d;
                            point = tm;
                        }
                    }
                }
                let i = &self.info;
                if point.x != -1 && in_tile_bounds(point.x, point.y, i.rsx, i.rsy, i.rex, i.rey) {
                    self.out.pound_release = false;
                    *fx = point.x;
                    *fy = point.y;
                }
            }
            self.targets.clear();
            self.points.clear();
            self.endpoints.clear();
        }
        if self.info.item.hammer <= 0 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        for n in rsx..=rex {
            for y in rsy..=rey {
                if self.t(n, y)?.wall > 0 && self.hit_wall_substep(n, y)? {
                    self.targets.push(Point::new(n, y));
                }
            }
        }
        if !self.targets.is_empty() {
            let mouse = self.info.mouse;
            let mut num15 = -1f32;
            let mut point2 = Point::new(-1, -1);
            for k in 0..self.targets.len() {
                let tk = self.targets[k];
                let t = self.t(tk.x, tk.y)?;
                if !t.active() || t.ty != 26 {
                    let d = tile_center(tk).distance(mouse);
                    if num15 == -1.0 || d < num15 {
                        num15 = d;
                        point2 = tk;
                    }
                }
            }
            let i = &self.info;
            if point2.x != -1 && in_tile_bounds(point2.x, point2.y, i.rsx, i.rsy, i.rex, i.rey) {
                self.out.pound_release = false;
                *fx = point2.x;
                *fy = point2.y;
            }
        }
        self.targets.clear();
        Ok(())
    }

    /// `Collision.HitWallSubstep(x, y)` (a null tile in its neighbourhood throws).
    fn hit_wall_substep(&self, x: i32, y: i32) -> R<bool> {
        tile_grid::hit_wall_substep(self.grid, x, y).ok_or(ERR_NULL)
    }
}

// C-L5 (forced target): SmartCursorHelper.cs 2239-2278.
impl<'a> Look<'a> {
    fn step_force_cursor_to_any_minable_thing(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < FORCE_SLICE {
            return Ok(());
        }
        let i = &self.info;
        let (rsx, rsy, rex, rey) = (i.rsx, i.rsy, i.rex, i.rey);
        let mouse = i.mouse;
        let item = i.item;
        if *fx != -1 || *fy != -1 || self.inp.using_gamepad {
            return Ok(());
        }
        let x = (mouse.x / 16.0) as i32;
        let y = (mouse.y / 16.0) as i32;
        if in_tile_bounds(x, y, rsx, rsy, rex, rey) {
            let tile = self.t(x, y)?;
            let mut flag = tile.active() && self.can_kill_tile(x, y)? && (!self.solid(tile.ty) || self.solid_top(tile.ty));
            if flag && set(&ms::TILE_AXE, tile.ty) && item.axe < 1 {
                flag = false;
            }
            if flag && set(&ms::TILE_HAMMER, tile.ty) && item.hammer < 1 {
                flag = false;
            }
            if flag && !set(&ms::TILE_HAMMER, tile.ty) && !set(&ms::TILE_AXE, tile.ty) && item.pick < 1 {
                flag = false;
            }
            if flag {
                *fx = x;
                *fy = y;
            }
        }
        Ok(())
    }
}

/// The sub-slice that runs `Step_ForceCursorToAnyMinableThing`: the pickaxe, axe and hammer states are not equal without it (it runs
/// before them and takes the tile under the mouse), so it lands with C-L2.
const FORCE_SLICE: u8 = 2;

/// The sub-slices ported and green against the battery (the harness runs the states up to it by default).
pub const IMPLEMENTED_SLICE: u8 = 7;

/// `WorldGen.InWorld(x, y, fluff)`.
fn in_world(inp: &SmartCursorIn, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= inp.max_tiles_x - fluff || y < fluff || y >= inp.max_tiles_y - fluff)
}


// ---------------------------------------------------------------------------------------------------------------------
// C-L3: the placement steps (walls, torches, lawn mower, blocks, wires, wrenches, actuators).

const WIRE_RED: i32 = 1;
const WIRE_GREEN: i32 = 2;
const WIRE_BLUE: i32 = 4;
const WIRE_YELLOW: i32 = 8;
const WIRE_CUTTER: i32 = 32;

/// `ItemID.Count`.
const ITEM_COUNT: i32 = 6196;

/// `AllowNormalBlockPlacementBehaviourForItemType`.
fn allow_normal_block_placement_behaviour_for_item_type(item_type: i32) -> bool {
    if item_type < 0 || item_type >= ITEM_COUNT {
        return false;
    }
    if item_type == 213 || item_type == 5295 || crate::item::id_sets::GRASS_SEEDS.get(item_type) != 0 || crate::item::id_sets::MOSS.get(item_type) != 0 {
        return false;
    }
    true
}

/// `WorldGen.IsOpenDoorAnchorFrame(x, y)`.
fn is_open_door_anchor_frame(t: &T) -> bool {
    if !t.active() || t.ty != 11 {
        return false;
    }
    let num = t.fx % 72;
    if num >= 18 {
        return num >= 54;
    }
    true
}

impl<'a> Look<'a> {
    fn step_walls(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 3 {
            return Ok(());
        }
        let inp = self.inp;
        let width = inp.width;
        let height = inp.height;
        if self.info.item.create_wall <= 0 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        let position = self.info.position;
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                if tile.wall == 0 && (!tile.active() || !self.solid(tile.ty) || self.solid_top(tile.ty)) && self.can_hit_not_door_stand(position, width, height, Vec2::new(i as f32 * 16.0, j as f32 * 16.0))? {
                    let mut flag = false;
                    for (a, b) in [(i - 1, j), (i + 1, j), (i, j - 1), (i, j + 1)] {
                        let n = self.t(a, b)?;
                        if n.active() || n.wall > 0 {
                            flag = true;
                        }
                    }
                    if is_open_door_anchor_frame(&self.t(i, j)?) {
                        flag = false;
                    }
                    if flag {
                        self.targets.push(Point::new(i, j));
                    }
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    /// `Collision.CanHitWithCheck(position, width, height, p2, 16, 16, DelegateMethods.NotDoorStand)`.
    fn can_hit_not_door_stand(&self, position: Vec2, width: i32, height: i32, p2: Vec2) -> R<bool> {
        let grid = self.grid;
        let check = |x: i32, y: i32| -> Option<bool> {
            // `Main.tile[x, y] != null && active && type == 11`: frameX >= 18 && frameX < 54 stands in a door.
            let r = if x < 0 || y < 0 || x as usize >= grid.width || y as usize >= grid.height {
                return None;
            } else {
                grid.records[x as usize * grid.height + y as usize]
            };
            if r.present != 0 && r.s_header & 0x20 != 0 && r.tile_type == 11 {
                let fx = r.frame_x as i32;
                return Some(fx >= 18 && fx < 54);
            }
            Some(true)
        };
        tile_grid::can_hit_with_native_check(
            grid,
            position.x,
            position.y,
            width,
            height,
            p2.x,
            p2.y,
            16,
            16,
            self.inp.max_tiles_x,
            self.inp.max_tiles_y,
            &check,
        )
        .map_err(|_| ERR_RANGE)
    }

    fn step_torch(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 3 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        let ty = self.info.item.type_;
        if ty < 0 || ty >= ITEM_COUNT || crate::item::id_sets::TORCHES.get(ty) == 0 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        let flag = crate::item::id_sets::WATER_TORCHES.get(ty) == 0;
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                if (flag && tile.liquid > 0) || (tile.active() && !set(&ts::BREAKABLE_WHEN_PLACING, tile.ty) && (!set(&ms::TILE_CUT, tile.ty) || tile.ty == 82 || tile.ty == 83)) {
                    continue;
                }
                let mut flag2 = false;
                'k: for k in i - 8..=i + 8 {
                    for l in j - 8..=j + 8 {
                        if let Some(t2) = self.tile(k, l)? {
                            if set(&ts::TORCHES, t2.ty) {
                                flag2 = true;
                                break;
                            }
                        }
                    }
                    if flag2 {
                        break 'k;
                    }
                }
                if !flag2 && self.is_valid_spot_for_torch(i, j, &tile)? {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    /// `IsValidSpotForTorch(x, y, tileCache)`.
    fn is_valid_spot_for_torch(&self, x: i32, y: i32, cache: &T) -> R<bool> {
        if cache.wall > 0 {
            return Ok(true);
        }
        if set(&ts::TORCHES, cache.ty) {
            return Ok(false);
        }
        let tree = |ty: i32| ty >= 0 && set(&ts::IS_A_TREE_TRUNK, ty);
        let tile = self.t(x - 1, y)?;
        if tile.active()
            && (tile.slope() == 0 || tile.slope() % 2 != 1)
            && ((self.solid(tile.ty) && !self.no_attach(tile.ty) && !self.solid_top(tile.ty) && !set(&ts::NOT_REALLY_SOLID, tile.ty))
                || set(&ts::IS_BEAM, tile.ty)
                || (tree(tile.ty) && tree(self.t(x - 1, y - 1)?.ty) && tree(self.t(x - 1, y + 1)?.ty)))
        {
            return Ok(true);
        }
        let tile2 = self.t(x + 1, y)?;
        if tile2.active()
            && (tile2.slope() == 0 || tile2.slope() % 2 != 0)
            && ((self.solid(tile2.ty) && !self.no_attach(tile2.ty) && !self.solid_top(tile2.ty) && !set(&ts::NOT_REALLY_SOLID, tile2.ty))
                || set(&ts::IS_BEAM, tile2.ty)
                || (tree(tile2.ty) && tree(self.t(x + 1, y - 1)?.ty) && tree(self.t(x + 1, y + 1)?.ty)))
        {
            return Ok(true);
        }
        let tile3 = self.t(x, y + 1)?;
        if tile3.active()
            && tile3.slope() == 0
            && !tile3.half()
            && ((self.solid(tile3.ty) && !self.solid_top(tile3.ty)) || set(&ts::PLATFORMS, tile3.ty))
            && !set(&ts::NOT_REALLY_SOLID, tile3.ty)
        {
            return Ok(true);
        }
        Ok(false)
    }

    fn step_lawn_mower(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 3 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if self.info.item.type_ != 4049 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                if tile.active() && (tile.ty == 2 || tile.ty == 109) {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    /// `Step_BlocksFilling`: its first test returns when `SmartBlocksEnabled` is off, and its second condition starts with
    /// `SmartBlocksEnabled ||`, so it returns when the setting is on: the step never does anything.
    fn step_blocks_filling(&mut self, _fx: &mut i32, _fy: &mut i32) -> R<()> {
        Ok(())
    }

    fn step_blocks_lines(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 3 {
            return Ok(());
        }
        let item = self.info.item;
        let ty = item.type_;
        if ty < 0
            || ty >= ITEM_COUNT
            || !self.inp.smart_blocks_enabled
            || item.create_tile <= -1
            || !allow_normal_block_placement_behaviour_for_item_type(ty)
            || !self.solid(item.create_tile)
            || self.solid_top(item.create_tile)
            || set(&ms::TILE_FRAME_IMPORTANT, item.create_tile)
            || *fx != -1
            || *fy != -1
        {
            return Ok(());
        }
        self.targets.clear();
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        let (stx, sty) = (self.info.screen_target_x, self.info.screen_target_y);
        let mut flag = false;
        if self.t(stx, sty)?.active() {
            flag = true;
        }
        if !in_tile_bounds(stx, sty, rsx, rsy, rex, rey) {
            flag = true;
        }
        if !flag {
            for i in rsx..=rex {
                for j in rsy..=rey {
                    let tile = self.t(i, j)?;
                    if !tile.active() || set(&ms::TILE_CUT, tile.ty) || set(&ts::BREAKABLE_WHEN_PLACING, tile.ty) {
                        let mut flag2 = false;
                        for (a, b) in [(i - 1, j), (i + 1, j), (i, j - 1), (i, j + 1)] {
                            let n = self.t(a, b)?;
                            if n.active() && self.solid(n.ty) && !self.solid_top(n.ty) {
                                flag2 = true;
                            }
                        }
                        if flag2 {
                            self.targets.push(Point::new(i, j));
                        }
                    }
                }
            }
        }
        let empty = |s: &Self, p: Point| s.empty_tile(p.x, p.y, false);
        self.finish_nearest(fx, fy, &empty, true)
    }

    fn step_actuators(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 3 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if self.info.item.type_ != 849 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                if (tile.wire() || tile.wire2() || tile.wire3() || tile.wire4()) && !tile.actuator() && tile.active() {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_wire_cutter(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 3 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if self.info.item.type_ != 510 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                if tile.wire() || tile.wire2() || tile.wire3() || tile.wire4() || tile.actuator() {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_actuation_rod(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 3 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        let lock = self.inp.actuation_rod_lock;
        let setting = self.inp.actuation_rod_lock_setting;
        if self.info.item.type_ != 3620 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                if tile.active() && tile.actuator() && (!lock || setting == tile.inactive()) {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    /// The wire of colour bit `which` (`wire()`, `wire2()` .. `wire4()` for red, blue, green, yellow) on a tile.
    fn wire_of(t: &T, which: i32) -> bool {
        match which {
            WIRE_RED => t.wire(),
            WIRE_BLUE => t.wire2(),
            WIRE_GREEN => t.wire3(),
            _ => t.wire4(),
        }
    }

    /// The four neighbours without the wire `which`, in the order left, right, up, down.
    fn push_wireless_neighbours(&mut self, i: i32, j: i32, which: i32) -> R<()> {
        for (a, b) in [(i - 1, j), (i + 1, j), (i, j - 1), (i, j + 1)] {
            if !Self::wire_of(&self.t(a, b)?, which) {
                self.targets.push(Point::new(a, b));
            }
        }
        Ok(())
    }

    fn step_colored_wrenches(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 3 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        let ty = self.info.item.type_;
        if (ty != 509 && ty != 850 && ty != 851 && ty != 3612) || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        // 1 red, 2 blue, 3 green, 4 yellow (the item's colour, not the wire bit values).
        let num = match ty {
            509 => 1,
            850 => 2,
            851 => 3,
            _ => 4,
        };
        let which = |n: i32| match n {
            1 => WIRE_RED,
            2 => WIRE_BLUE,
            3 => WIRE_GREEN,
            _ => WIRE_YELLOW,
        };
        let target = self.t(self.info.screen_target_x, self.info.screen_target_y)?;
        let flag = Self::wire_of(&target, which(num));
        if !flag {
            for i in rsx..=rex {
                for j in rsy..=rey {
                    let tile = self.t(i, j)?;
                    if !Self::wire_of(&tile, which(num)) {
                        continue;
                    }
                    self.push_wireless_neighbours(i, j, which(num))?;
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_multicolor_wrench(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 3 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if self.info.item.type_ != 3625 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        let tool_mode_setting = self.inp.wires_tool_mode;
        let mut tool_mode = tool_mode_setting;
        let mut multi = 0;
        let target = self.t(self.info.screen_target_x, self.info.screen_target_y)?;
        if target.wire() {
            multi |= WIRE_RED;
        }
        if target.wire2() {
            multi |= WIRE_BLUE;
        }
        if target.wire3() {
            multi |= WIRE_GREEN;
        }
        if target.wire4() {
            multi |= WIRE_YELLOW;
        }
        tool_mode &= !WIRE_CUTTER;
        let flag = tool_mode == multi;
        let tool_mode = tool_mode_setting;
        if !flag {
            let flag2 = tool_mode & WIRE_RED != 0;
            let flag3 = tool_mode & WIRE_BLUE != 0;
            let flag4 = tool_mode & WIRE_GREEN != 0;
            let flag5 = tool_mode & WIRE_YELLOW != 0;
            let flag6 = tool_mode & WIRE_CUTTER != 0;
            for i in rsx..=rex {
                for j in rsy..=rey {
                    let tile = self.t(i, j)?;
                    if flag6 {
                        if (tile.wire() & flag2) || (tile.wire2() & flag3) || (tile.wire3() & flag4) || (tile.wire4() & flag5) {
                            self.targets.push(Point::new(i, j));
                        }
                    } else {
                        if !(tile.wire() & flag2) && !(tile.wire2() & flag3) && !(tile.wire3() & flag4) && !(tile.wire4() & flag5) {
                            continue;
                        }
                        if flag2 {
                            self.push_wireless_neighbours(i, j, WIRE_RED)?;
                        }
                        if flag3 {
                            self.push_wireless_neighbours(i, j, WIRE_BLUE)?;
                        }
                        if flag4 {
                            self.push_wireless_neighbours(i, j, WIRE_GREEN)?;
                        }
                        if flag5 {
                            self.push_wireless_neighbours(i, j, WIRE_YELLOW)?;
                        }
                    }
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }
}


// ---------------------------------------------------------------------------------------------------------------------
// C-L4: plant, paint and item steps (SmartCursorHelper.cs 224-580, 622-817, 895-1107).

/// `WorldGen.CanCutTile(x, y, context)`.
fn can_cut_tile_at(l: &Look, x: i32, y: i32) -> R<bool> {
    let below = l.tile(x, y + 1)?;
    let here = l.t(x, y)?;
    if let Some(b) = below {
        if here.wall != 350 && b.ty != 78 && b.ty != 380 && b.ty != 579 {
            if here.ty == 254 {
                return Ok(here.fx >= 144);
            }
            return Ok(true);
        }
    }
    Ok(false)
}

impl<'a> Look<'a> {
    /// `!Main.tile[x - 1, y].active() || ...` (the four neighbours, left, below, right, above).
    fn edge_open(&self, i: i32, j: i32) -> R<bool> {
        Ok(!self.active_at(i - 1, j)? || !self.active_at(i, j + 1)? || !self.active_at(i + 1, j)? || !self.active_at(i, j - 1)?)
    }

    fn corner_open(&self, i: i32, j: i32) -> R<bool> {
        Ok(!self.active_at(i - 1, j - 1)? || !self.active_at(i - 1, j + 1)? || !self.active_at(i + 1, j + 1)? || !self.active_at(i + 1, j - 1)?)
    }

    fn step_staff_of_regrowth(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        let ty = self.info.item.type_;
        if (ty != 213 && ty != 5295) || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                let flag = self.edge_open(i, j)?;
                let flag2 = self.corner_open(i, j)?;
                if tile.active() && !tile.inactive() && tile.ty == 0 && (flag || flag2) {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_grass_seeds(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if *fx > -1 || *fy > -1 {
            return Ok(());
        }
        let ty = self.info.item.type_;
        if ty < 0 || ty >= ITEM_COUNT || crate::item::id_sets::GRASS_SEEDS.get(ty) == 0 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                let flag = self.edge_open(i, j)?;
                let flag2 = self.corner_open(i, j)?;
                if tile.active() && !tile.inactive() && (flag || flag2) {
                    let ok = match ty {
                        59 | 2171 => tile.ty == 0 || tile.ty == 59,
                        194 | 195 => tile.ty == 59,
                        5214 => tile.ty == 57,
                        _ => tile.ty == 0,
                    };
                    if ok {
                        self.targets.push(Point::new(i, j));
                    }
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_moss(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if *fx > -1 || *fy > -1 {
            return Ok(());
        }
        let ty = self.info.item.type_;
        if ty < 0 || ty >= ITEM_COUNT || crate::item::id_sets::MOSS.get(ty) == 0 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                let flag = self.edge_open(i, j)?;
                let flag2 = self.corner_open(i, j)?;
                if tile.active() && !tile.inactive() && (flag || flag2) && (tile.ty == 1 || tile.ty == 38) {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    /// `Main.tileCut[t.type] || BreakableWhenPlacing[t.type]` on a tile the caller already knows is read.
    fn cut_or_breakable(&self, ty: i32) -> bool {
        set(&ms::TILE_CUT, ty) || set(&ts::BREAKABLE_WHEN_PLACING, ty)
    }

    fn step_clay_pots(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if self.info.item.create_tile != 78 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        let (stx, sty) = (self.info.screen_target_x, self.info.screen_target_y);
        let mut flag = false;
        if self.t(stx, sty)?.active() {
            flag = true;
        }
        if !in_tile_bounds(stx, sty, rsx, rsy, rex, rey) {
            flag = true;
        }
        if !flag {
            for i in rsx..=rex {
                for j in rsy..=rey {
                    let tile = self.t(i, j)?;
                    let tile2 = self.t(i, j + 1)?;
                    if (!tile.active() || self.cut_or_breakable(tile.ty)) && tile2.nactive() && !tile2.half() && tile2.slope() == 0 && self.solid(tile2.ty) {
                        self.targets.push(Point::new(i, j));
                    }
                }
            }
        }
        let f = |s: &Self, p: Point| s.empty_tile(p.x, p.y, true);
        self.finish_nearest(fx, fy, &f, true)
    }

    fn step_planter_box(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if self.info.item.create_tile != 380 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        let st = self.t(self.info.screen_target_x, self.info.screen_target_y)?;
        let flag = st.active() && st.ty == 380;
        if !flag {
            for i in rsx..=rex {
                for j in rsy..=rey {
                    let tile = self.t(i, j)?;
                    if tile.active() && tile.ty == 380 {
                        let l = self.t(i - 1, j)?;
                        if !l.active() || self.cut_or_breakable(l.ty) {
                            self.targets.push(Point::new(i - 1, j));
                        }
                        let r = self.t(i + 1, j)?;
                        if !r.active() || self.cut_or_breakable(r.ty) {
                            self.targets.push(Point::new(i + 1, j));
                        }
                    }
                }
            }
        }
        self.finish_nearest(fx, fy, &all, true)
    }

    /// `WorldGen.IsAlchemyPlantHarvestable(style, y)`.
    fn is_alchemy_plant_harvestable(&self, style: i32, y: i32) -> bool {
        let inp = self.inp;
        if style == 0 && inp.day_time {
            return true;
        }
        if style == 1 && !inp.day_time {
            return true;
        }
        if style == 3 && !inp.day_time && (inp.blood_moon || inp.moon_phase == 0) {
            return true;
        }
        if style == 4 && (inp.raining || inp.cloud_alpha > 0.0) {
            return true;
        }
        if style == 5 {
            let mut flag = y as f64 > inp.world_surface;
            if inp.remix_world {
                flag = y < inp.max_tiles_y - 350;
            }
            if (!inp.raining || flag) && inp.time > 40500.0 {
                return true;
            }
        }
        false
    }

    /// `WorldGen.IsHarvestableHerbWithSeed(type, style, y)`.
    fn is_harvestable_herb_with_seed(&self, ty: i32, style: i32, y: i32) -> bool {
        match ty {
            83 | 84 => ty == 84 || self.is_alchemy_plant_harvestable(style, y),
            _ => false,
        }
    }

    fn step_alchemy_seeds(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if self.info.item.create_tile != 82 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        let style = self.info.item.place_style;
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                let tile2 = self.t(i, j + 1)?;
                let num = !tile.active()
                    || set(&ts::BREAKABLE_WHEN_PLACING, tile.ty)
                    || (set(&ms::TILE_CUT, tile.ty) && tile.ty != 82 && tile.ty != 83)
                    || self.is_harvestable_herb_with_seed(tile.ty, tile.fx / 18, j);
                let flag = tile2.nactive() && !tile2.half() && tile2.slope() == 0;
                if !num || !flag {
                    continue;
                }
                let b = tile2.ty;
                let base = b == 78 || b == 380;
                let skip = match style {
                    0 => !(base || b == 2 || b == 477 || b == 109 || b == 492) || tile.liquid > 0,
                    1 => !(base || b == 60) || tile.liquid > 0,
                    2 => !(base || b == 0 || b == 59) || tile.liquid > 0,
                    3 => !(base || b == 203 || b == 199 || b == 23 || b == 25) || tile.liquid > 0,
                    4 => !(base || b == 53 || b == 116) || (tile.liquid > 0 && tile.lava()),
                    5 => !(base || b == 57 || b == 633) || (tile.liquid > 0 && !tile.lava()),
                    6 => !(base || b == 147 || b == 161 || b == 163 || b == 164 || b == 200) || (tile.liquid > 0 && tile.lava()),
                    _ => false,
                };
                if skip {
                    continue;
                }
                self.targets.push(Point::new(i, j));
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_empty_buckets(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if self.info.item.type_ != 205 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                if tile.liquid <= 0 {
                    continue;
                }
                let num = tile.liquid_type();
                let mut num2 = 0;
                for k in i - 1..=i + 1 {
                    for l in j - 1..=j + 1 {
                        let n = self.t(k, l)?;
                        if n.liquid_type() == num {
                            num2 += n.liquid;
                        }
                    }
                }
                if num2 > 100 {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_paint_scrapper(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if crate::item::id_sets::IS_PAINT_SCRAPER.get(self.info.item.type_) == 0 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                let mut flag = false;
                if tile.active() {
                    flag |= tile.color() > 0;
                    flag |= tile.ty == 184;
                    flag |= tile.fullbright_block();
                    flag |= tile.invisible_block();
                }
                if tile.wall > 0 {
                    flag |= tile.wall_color() > 0;
                    flag |= tile.fullbright_wall();
                    flag |= tile.invisible_wall();
                }
                if flag {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_paint_brush(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        let ty = self.info.item.type_;
        let (paint, coat) = (self.info.paint_lookup, self.info.paint_coating_lookup);
        if (ty != 1071 && ty != 1543) || (paint == 0 && coat == 0) || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                if tile.active() && ((paint != 0 && tile.color() != paint) || (coat == 1 && !tile.fullbright_block()) || (coat == 2 && !tile.invisible_block())) {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_paint_roller(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        let ty = self.info.item.type_;
        let (paint, coat) = (self.info.paint_lookup, self.info.paint_coating_lookup);
        if (ty != 1072 && ty != 1544) || (paint == 0 && coat == 0) || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j)?;
                if tile.wall > 0
                    && (!tile.active() || !self.solid(tile.ty) || self.solid_top(tile.ty))
                    && ((paint != 0 && tile.wall_color() != paint) || (coat == 1 && !tile.fullbright_wall()) || (coat == 2 && !tile.invisible_wall()))
                {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_boulders(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        let ct = self.info.item.create_tile;
        if ct <= -1 || ct >= TILE_COUNT || !set(&ts::BOULDERS, ct) || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j + 1)?;
                let tile2 = self.t(i + 1, j + 1)?;
                let mut flag = true;
                if !tile2.nactive() || !tile.nactive() {
                    flag = false;
                }
                if tile2.slope() > 0 || tile.slope() > 0 || tile2.half() || tile.half() {
                    flag = false;
                }
                if (!self.solid(tile2.ty) && !set(&ms::TILE_TABLE, tile2.ty)) || (!self.solid(tile.ty) && !set(&ms::TILE_TABLE, tile.ty)) {
                    flag = false;
                }
                if self.no_attach(tile2.ty) || self.no_attach(tile.ty) {
                    flag = false;
                }
                for k in i..=i + 1 {
                    for l in j - 1..=j {
                        let t3 = self.t(k, l)?;
                        if t3.active() && !set(&ms::TILE_CUT, t3.ty) {
                            flag = false;
                        }
                    }
                }
                let (rx, ry) = (i * 16, j * 16 - 16);
                for m in 0..255usize {
                    let p = self.inp.peers.get(m).copied().unwrap_or_default();
                    if p.active && !p.dead && p.x < rx + 32 && rx < p.x + p.width && p.y < ry + 32 && ry < p.y + p.height {
                        flag = false;
                        break;
                    }
                }
                if flag {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_pigronata(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if self.info.item.create_tile != 454 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            let mut j = rsy;
            while j <= rey && !(j as f64 > self.inp.world_surface - 2.0) {
                let mut flag = true;
                for k in i - 2..=i + 1 {
                    for l in j - 1..=j + 2 {
                        let tile = self.t(k, l)?;
                        if l == j - 1 {
                            if !self.solid_tile(&tile) {
                                flag = false;
                            }
                        } else if tile.active() && (!set(&ms::TILE_CUT, tile.ty) || tile.ty == 454) {
                            flag = false;
                        }
                    }
                }
                if flag {
                    self.targets.push(Point::new(i, j));
                }
                j += 1;
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_pumpkin_seeds(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        if self.info.item.create_tile != 254 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        for i in rsx..=rex {
            for j in rsy..=rey {
                let tile = self.t(i, j + 1)?;
                let tile2 = self.t(i + 1, j + 1)?;
                if j as f64 > self.inp.world_surface - 2.0 {
                    break;
                }
                let mut flag = true;
                if !tile2.active() || !tile.active() {
                    flag = false;
                }
                if tile2.slope() > 0 || tile.slope() > 0 || tile2.half() || tile.half() {
                    flag = false;
                }
                let grass = |t: i32| t == 2 || t == 477 || t == 109 || t == 492;
                if !grass(tile2.ty) || !grass(tile.ty) {
                    flag = false;
                }
                for k in i..=i + 1 {
                    for l in j - 1..=j {
                        let t3 = self.t(k, l)?;
                        if t3.active() && (t3.ty < 0 || t3.ty >= TILE_COUNT || self.solid(t3.ty) || !can_cut_tile_at(self, k, l)?) {
                            flag = false;
                        }
                    }
                }
                if flag {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        self.finish_nearest(fx, fy, &all, false)
    }
}

/// `TileID.Count`.
const TILE_COUNT: i32 = 754;


// ---------------------------------------------------------------------------------------------------------------------
// C-L4 (continued): minecart tracks, acorns, gem and vanity corns.

/// `Utils.SafeNormalize(v, UnitY)` (`Vector2.Normalize` scales by `1f / (float)Math.Sqrt(x * x + y * y)`).
fn safe_normalize_unit_y(v: Vec2) -> Vec2 {
    if v.x == 0.0 && v.y == 0.0 || v.x.is_nan() || v.y.is_nan() {
        return Vec2::new(0.0, 1.0);
    }
    let val = 1.0f32 / (((v.x * v.x + v.y * v.y) as f64).sqrt() as f32);
    Vec2::new(v.x * val, v.y * val)
}

impl<'a> Look<'a> {
    fn is_track(&self, x: i32, y: i32) -> R<bool> {
        let t = self.t(x, y)?;
        Ok(t.active() && t.ty == 314)
    }

    /// `!tile.active() || tileCut[type] || BreakableWhenPlacing[type]` at (x, y).
    fn open_for_track(&self, x: i32, y: i32) -> R<bool> {
        let t = self.t(x, y)?;
        Ok(!t.active() || self.cut_or_breakable(t.ty))
    }

    /// The tail of the two track steps: the nearest target that has no track above or below it.
    fn finish_track_targets(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        let f = |s: &Self, p: Point| -> R<bool> { Ok((!s.is_track(p.x, p.y - 1)?) && (!s.is_track(p.x, p.y + 1)?)) };
        self.finish_nearest(fx, fy, &f, true)
    }

    fn step_minecart_tracks(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        let ty = self.info.item.type_;
        let (stx, sty) = (self.info.screen_target_x, self.info.screen_target_y);
        if (ty == 2340 || ty == 2739) && *fx == -1 && *fy == -1 {
            self.targets.clear();
            let value = safe_normalize_unit_y(self.inp.mouse_world.sub(self.info.center));
            let num = value.dot(Vec2::new(0.0, -1.0));
            let flag = num >= 0.5;
            let flag2 = num <= -0.5;
            let num2 = value.dot(Vec2::new(1.0, 0.0));
            let mut flag3 = num2 >= 0.5;
            let mut flag4 = num2 <= -0.5;
            let flag5 = flag & flag4;
            let flag6 = flag & flag3;
            let flag7 = flag2 & flag4;
            let flag8 = flag2 & flag3;
            if flag5 {
                flag4 = false;
            }
            if flag6 {
                flag3 = false;
            }
            if flag7 {
                flag4 = false;
            }
            if flag8 {
                flag3 = false;
            }
            let st = self.t(stx, sty)?;
            let flag9 = st.active() && st.ty == 314;
            if !flag9 {
                for i in rsx..=rex {
                    for j in rsy..=rey {
                        let tile = self.t(i, j)?;
                        if tile.active() && tile.ty == 314 {
                            let flag10 = self.is_track(i + 1, j + 1)?;
                            let flag11 = self.is_track(i + 1, j - 1)?;
                            let flag12 = self.is_track(i - 1, j + 1)?;
                            let flag13 = self.is_track(i - 1, j - 1)?;
                            if flag5 && self.open_for_track(i - 1, j - 1)? && !(!flag10 & flag11) && !flag12 {
                                self.targets.push(Point::new(i - 1, j - 1));
                            }
                            if flag4 && self.open_for_track(i - 1, j)? {
                                self.targets.push(Point::new(i - 1, j));
                            }
                            if flag7 && self.open_for_track(i - 1, j + 1)? && !(!flag11 & flag10) && !flag13 {
                                self.targets.push(Point::new(i - 1, j + 1));
                            }
                            if flag6 && self.open_for_track(i + 1, j - 1)? && !(!flag12 & flag13) && !flag10 {
                                self.targets.push(Point::new(i + 1, j - 1));
                            }
                            if flag3 && self.open_for_track(i + 1, j)? {
                                self.targets.push(Point::new(i + 1, j));
                            }
                            if flag8 && self.open_for_track(i + 1, j + 1)? && !(!flag13 & flag12) && !flag11 {
                                self.targets.push(Point::new(i + 1, j + 1));
                            }
                        }
                    }
                }
            }
            self.finish_track_targets(fx, fy)?;
        }
        if ty != 2492 || *fx != -1 || *fy != -1 {
            return Ok(());
        }
        self.targets.clear();
        let st = self.t(stx, sty)?;
        let flag14 = st.active() && st.ty == 314;
        if !flag14 {
            for l in rsx..=rex {
                for m in rsy..=rey {
                    let tile2 = self.t(l, m)?;
                    if tile2.active() && tile2.ty == 314 {
                        if self.open_for_track(l - 1, m)? {
                            self.targets.push(Point::new(l - 1, m));
                        }
                        if self.open_for_track(l + 1, m)? {
                            self.targets.push(Point::new(l + 1, m));
                        }
                    }
                }
            }
        }
        self.finish_track_targets(fx, fy)
    }

    /// The nine tiles the sapling steps read: (i, j), above, below, left, right, i-2, i+2, i-3, i+3 (in that order).
    fn sapling_tiles(&self, i: i32, j: i32) -> R<[T; 9]> {
        Ok([
            self.t(i, j)?,
            self.t(i, j - 1)?,
            self.t(i, j + 1)?,
            self.t(i - 1, j)?,
            self.t(i + 1, j)?,
            self.t(i - 2, j)?,
            self.t(i + 2, j)?,
            self.t(i - 3, j)?,
            self.t(i + 3, j)?,
        ])
    }

    fn step_acorns(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        let (num, num2, num3) = (9, 14, 20);
        if self.info.item.type_ != 27 || *fx != -1 || *fy != -1 || rsy <= 20 {
            return Ok(());
        }
        self.targets.clear();
        let sapling = |t: &T| t.active() && set(&ts::COMMON_SAPLING, t.ty);
        for i in rsx..=rex {
            for j in rsy..=rey {
                let [tile, tile2, tile3, tile4, tile5, tile6, tile7, tile8, tile9] = self.sapling_tiles(i, j)?;
                if (tile.active() && !self.cut_or_breakable(tile.ty)) || (tile2.active() && !self.cut_or_breakable(tile2.ty)) || !tile3.active() || !self.solid_tile2(&tile3) {
                    continue;
                }
                let flag = sapling(&tile4) || sapling(&tile5);
                let flag2 = flag || sapling(&tile6) || sapling(&tile7) || sapling(&tile8) || sapling(&tile9);
                match tile3.ty {
                    60 => {
                        if !flag2 && self.empty_tile_check(i - 2, i + 2, j - num2 + 1, j, 20)? {
                            self.targets.push(Point::new(i, j));
                        }
                    }
                    2 | 23 | 109 | 147 | 199 | 477 | 492 | 633 | 661 | 662 => {
                        if !flag2 && tile4.liquid == 0 && tile.liquid == 0 && tile5.liquid == 0 && self.empty_tile_check(i - 2, i + 2, j - num + 1, j, 20)? {
                            self.targets.push(Point::new(i, j));
                        }
                    }
                    53 | 112 | 116 | 234 => {
                        if !flag && tile.liquid == 0 && self.empty_tile_check(i, i, j - num3, j, 20)? {
                            self.targets.push(Point::new(i, j));
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut keep = Vec::new();
        for k in 0..self.targets.len() {
            let tk = self.targets[k];
            let mut flag3 = false;
            let mut l = -1;
            while l < 2 {
                let tile10 = self.t(tk.x + l, tk.y + 1)?;
                if tile10.active() && matches!(tile10.ty, 2 | 23 | 53 | 60 | 109 | 112 | 116 | 147 | 199 | 234 | 477 | 492 | 633 | 661 | 662) {
                    flag3 = true;
                }
                l += 2;
            }
            if flag3 {
                keep.push(tk);
            }
        }
        self.targets = keep;
        self.finish_nearest(fx, fy, &all, false)
    }

    fn step_gem_corns(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 4 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        // `GrowTreeSettings.Profiles.TryGetFromItemId`: (is a vanity tree, tree height max, sapling tile type).
        let (vanity, ash, height_max, sapling_type) = match self.info.item.type_ {
            4857 | 4852 | 4856 | 4854 | 4855 | 4853 | 4851 => (false, false, 12, 590),
            4907 => (true, false, 12, 615),
            4871 => (true, false, 12, 595),
            _ => return Ok(()),
        };
        let _ = ash;
        if *fx != -1 || *fy != -1 || rsy <= 20 {
            return Ok(());
        }
        let ground = |ty: i32| -> bool {
            if vanity {
                set(&ts::CONVERSION_GRASS, ty) && ty != 23 && ty != 199
            } else {
                set(&ts::CONVERSION_STONE, ty) || set(&ts::CONVERSION_MOSS, ty)
            }
        };
        self.targets.clear();
        let sapling = |t: &T| t.active() && set(&ts::COMMON_SAPLING, t.ty);
        for i in rsx..=rex {
            for j in rsy..=rey {
                let [tile, tile2, tile3, tile4, tile5, tile6, tile7, tile8, tile9] = self.sapling_tiles(i, j)?;
                if ground(tile3.ty)
                    && (!tile.active() || self.cut_or_breakable(tile.ty))
                    && (!tile2.active() || self.cut_or_breakable(tile2.ty))
                    && !sapling(&tile4)
                    && !sapling(&tile5)
                    && !sapling(&tile6)
                    && !sapling(&tile7)
                    && !sapling(&tile8)
                    && !sapling(&tile9)
                    && tile3.active()
                    && self.solid_tile2(&tile3)
                    && tile4.liquid == 0
                    && tile.liquid == 0
                    && tile5.liquid == 0
                    && self.empty_tile_check(i - 2, i + 2, j - height_max, j, sapling_type)?
                {
                    self.targets.push(Point::new(i, j));
                }
            }
        }
        let mut keep = Vec::new();
        for k in 0..self.targets.len() {
            let tk = self.targets[k];
            let mut flag = false;
            let mut l = -1;
            while l < 2 {
                let tile10 = self.t(tk.x + l, tk.y + 1)?;
                if tile10.active() && ground(tile10.ty) {
                    flag = true;
                }
                l += 2;
            }
            if flag {
                keep.push(tk);
            }
        }
        self.targets = keep;
        self.finish_nearest(fx, fy, &all, false)
    }
}


// ---------------------------------------------------------------------------------------------------------------------
// C-L5: platforms and the continuity lock (SmartCursorHelper.cs 1333-1462).

impl<'a> Look<'a> {
    fn is_platform(&self, x: i32, y: i32) -> R<bool> {
        let t = self.t(x, y)?;
        Ok(t.active() && set(&ts::PLATFORMS, t.ty))
    }

    /// `AllowedForContinuity(x, y, skipsAllowed)`.
    fn allowed_for_continuity(&self, x: i32, y: i32, skips_allowed: i32) -> bool {
        let Some(mut value) = self.st.locked_continuity_coords else {
            return true;
        };
        if x == value.x && y == value.y {
            return true;
        }
        let Some(dir) = self.st.locked_desired_direction else {
            return false;
        };
        for _ in 0..skips_allowed {
            value.x += dir.x;
            value.y += dir.y;
            if x == value.x && y == value.y {
                return true;
            }
        }
        false
    }

    /// `GetDesiredDirectionFrom(offset)`.
    fn get_desired_direction_from(&self, offset: Vec2) -> Point {
        if let Some(d) = self.st.locked_desired_direction {
            return d;
        }
        let two_pi = std::f32::consts::PI * 2.0;
        let mut num = (offset.y as f64).atan2(offset.x as f64) as f32;
        if num < 0.0 {
            num += two_pi;
        }
        let num2 = std::f32::consts::PI / 4.0;
        // `(num + num2 / 2f) % (MathF.PI * 2f) / num2`, cast to int, back to float.
        let r = ((num + num2 / 2.0) % two_pi) / num2;
        let ang = (r as i32) as f32 * num2;
        let v = Vec2::new((ang as f64).cos() as f32 * 1.5, (ang as f64).sin() as f32 * 1.5);
        Point::new(v.x as i32, v.y as i32)
    }

    fn step_platforms(&mut self, fx: &mut i32, fy: &mut i32) -> R<()> {
        if self.inp.slice_limit < 5 {
            return Ok(());
        }
        let (rsx, rsy, rex, rey) = (self.info.rsx, self.info.rsy, self.info.rex, self.info.rey);
        let ct = self.info.item.create_tile;
        if ct < 0 || !set(&ts::PLATFORMS, ct) || *fx != -1 || *fy != -1 || self.is_platform(self.info.screen_target_x, self.info.screen_target_y)? {
            return Ok(());
        }
        self.targets.clear();
        self.points.clear();
        let mouse = self.info.mouse;
        for i in rsx..=rex {
            for j in rsy..=rey {
                let d = self.get_desired_direction_from(mouse.sub(tile_center(Point::new(i, j))));
                let mut flag = !self.is_platform(i, j)?;
                if flag && d.y == 0 && self.t(i, j)?.active() && !self.solid_tile_at(i, j)? && (self.is_platform(i - 1, j)? || self.is_platform(i + 1, j)?) {
                    flag = false;
                }
                if flag {
                    continue;
                }
                let num = if d.x == d.y {
                    2
                } else if d.x == -d.y {
                    1
                } else {
                    0
                };
                if (num == 0 || self.t(i, j)?.slope() != num) && (d.x != 0 || (!self.is_platform(i - 1, j + d.y)? && !self.is_platform(i + 1, j + d.y)?)) {
                    let tile = self.t(i + d.x, j + d.y)?;
                    if (!tile.active() || set(&ms::TILE_CUT, tile.ty)) && self.allowed_for_continuity(i + d.x, j + d.y, 2) {
                        self.targets.push(Point::new(i + d.x, j + d.y));
                        self.points.push(Point::new(d.x, d.y));
                    }
                }
            }
        }
        if !self.targets.is_empty() {
            let mut num2 = -1f32;
            let mut num3 = -1f32;
            let mut point = self.targets[0];
            let mut point2 = self.points[0];
            for k in 0..self.targets.len() {
                let point3 = self.targets[k];
                let point4 = self.points[k];
                let value = mouse.sub(tile_center(point3));
                let num4 = value.length();
                let num5 = value.dot(Vec2::new(point4.x as f32, point4.y as f32));
                if num2 == -1.0 || num4 < num2 || (num4 == num2 && num5 > num3) {
                    num2 = num4;
                    num3 = num5;
                    point = point3;
                    point2 = point4;
                }
            }
            if in_tile_bounds(point.x, point.y, rsx, rsy, rex, rey) {
                *fx = point.x;
                *fy = point.y;
                self.st.locked_desired_direction = Some(Point::new(point2.x, point2.y));
                self.st.locked_continuity_coords = Some(Point::new(*fx, *fy));
            }
        }
        self.targets.clear();
        self.points.clear();
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Steps of the later sub-slices (stubs until their slice lands).

#[allow(unused_variables)]
impl<'a> Look<'a> {
}

// ---------------------------------------------------------------------------------------------------------------------
// The comparison battery (plan 70 8c1 part 7, sub-slice 1): the same fixture file as csharp/common/PortDiag/SmartCursorBattery.cs
// reads, run through the port; the lines are compared with the vanilla lines (csharp/spike/headless/smart_cursor_vanilla.txt,
// made by tools/smart-cursor-battery.sh). `SMART_CURSOR_PORT_OUT=<file>` writes the port's lines, `SMART_CURSOR_VANILLA=<file>`
// names another vanilla file, `SMART_CURSOR_SLICE=<n>` runs the states of the sub-slices up to n (states are named `cN_...`).

// ---------------------------------------------------------------------------------------------------------------------
// The oracle compare entry (plan 70 8c1 part 7): the server's snapshot sweep packs the managed inputs, calls this before the
// vanilla lookup runs, and compares the outputs with the managed values afterwards (csharp/common/PortDiag/SmartCursorOracle.cs).
// The sim keeps its own `SmartCursorState` between calls, like the managed statics.

// ---------------------------------------------------------------------------------------------------------------------
// The sim-side inputs of the lookup and its host queries (plan 70, 8c1 part 12, sub-slices 1 to 3). Nothing here runs in the
// game yet: the lookup still runs in the host (SVC_SMART_CURSOR, case 201011); these are the builders and the driver the
// sim-owned switch will call.

/// `Player.FindPaintOrCoating()` over the native item rows (`inv(k)` = `Player.inventory[k]`, `None` for an empty row or past
/// the table). Vanilla's order: slots 54..58 first, then 0..58; the first with `stack > 0` and `PaintOrCoating`
/// (`paint > 0 || paintCoating > 0`). Returns `(paint, paintCoating)` for [`SmartCursorIn::paint_item`].
pub fn find_paint_or_coating(inv: impl Fn(usize) -> Option<ItemRecord>) -> Option<(i32, i32)> {
    (54..58).chain(0..58).find_map(|k| {
        let r = inv(k)?;
        (r.stack > 0 && (r.paint != 0 || r.paint_coating != 0)).then_some((r.paint as i32, r.paint_coating as i32))
    })
}

/// `Main.player[0..255]` as the lookup reads them, from the native player context rows (`PlayerContext::players`, packed by the
/// host and current after `RepackForLookup`). `Center` is `position + size / 2` as `Entity.Center`. `held_pick` stays 0 here:
/// the driver asks it per call ([`LookupQuery::PeerPick`]).
pub fn peers_from_context(players: &[NpcPlayer]) -> Vec<Peer> {
    players
        .iter()
        .map(|q| Peer {
            active: q.active != 0,
            dead: q.dead != 0,
            ghost: q.ghost != 0,
            x: q.position_x as i32,
            y: q.position_y as i32,
            width: q.width,
            height: q.height,
            held_pick: 0,
            item_animation: q.item_animation,
            center: Vec2::new(q.position_x + q.width as f32 / 2.0, q.position_y + q.height as f32 / 2.0),
        })
        .collect()
}

/// `Main.npc[0..200]` as the lookup reads them (`EmptyTileNpc`: the rectangle, bit 0 of `flags` = active), from the native NPC
/// context rows (`PlayerContext::npcs`).
pub fn npcs_from_context(npcs: &[NpcPeer]) -> Vec<EmptyTileNpc> {
    npcs.iter()
        .map(|n| EmptyTileNpc { x: n.position_x as i32, y: n.position_y as i32, width: n.width, height: n.height, flags: u8::from(n.active != 0), reserved: [0; 3] })
        .collect()
}

/// The host queries of the lookup (plan 70, 8c1 part 12): a chest's `Chest.CanDestroyChest` (SVC_CHEST_CAN_DESTROY, answered
/// 0 or 1) and a peer's `HeldItem.pick` (SVC_SMART_CURSOR with mode 1 and the peer index in i2, answered as an int).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookupQuery {
    Chest(i32, i32),
    PeerPick(usize),
}

thread_local! {
    static CHEST_ANSWERS: std::cell::RefCell<Vec<((i32, i32), bool)>> = const { std::cell::RefCell::new(Vec::new()) };
    static CHEST_MISSES: std::cell::RefCell<Vec<(i32, i32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The `can_destroy_chest` of a driver run: the host's answer for (x, y) when it is known, else a provisional `true` and a miss.
fn chest_answer_or_miss(x: i32, y: i32) -> bool {
    if let Some(v) = CHEST_ANSWERS.with(|a| a.borrow().iter().find(|(p, _)| *p == (x, y)).map(|(_, v)| *v)) {
        return v;
    }
    CHEST_MISSES.with(|m| {
        let mut m = m.borrow_mut();
        if !m.contains(&(x, y)) {
            m.push((x, y));
        }
    });
    true
}

/// The client-kept smart cursor values of one `PlayerInput` (plan 70, 8c1 parts 6 to 10): `SmartAxeAfterPickaxe` and
/// `SmartBlocksEnabled` (`light_bits`), `ToolMode` (`requests` 8-12), `UsingGamepad` and `SmartCursorIsUsed` (`requests` 6, 7)
/// and the gamepad idle flag (`controls` bit 31) go into the lookup's fields.
pub fn apply_input_flags(inp: &mut SmartCursorIn, pi: &PlayerInput) {
    inp.smart_axe_after_pickaxe = pi.smart_axe_after_pickaxe();
    inp.smart_blocks_enabled = pi.smart_blocks_enabled();
    inp.wires_tool_mode = pi.tool_mode();
    inp.using_gamepad = pi.using_gamepad();
    inp.gamepad_idle = pi.gamepad_idle();
    inp.smart_cursor_is_used = pi.smart_cursor_is_used();
}

/// Runs of one lookup before the driver gives up (each run after the first answers the misses of the run before).
const MAX_LOOKUP_RUNS: usize = 64;

/// The lookup with its host queries (plan 70, 8c1 part 12, sub-slice 1). The peers' held picks are asked first, for the peers
/// whose pick the lookup reads (not the local player, active, not dead, `itemAnimation > 0`). A chest the lookup reads that the
/// host has not answered is a miss: the outputs and the state are restored, the chest is asked, and the lookup runs again
/// (yield, answer, re-run, like the other host queries of u1). The answers of one call are not kept after it returns.
pub fn smart_cursor_lookup_with_queries(
    grid: &Grid,
    inp: &SmartCursorIn,
    st: &mut SmartCursorState,
    out: &mut SmartCursorOut,
    host: &mut dyn FnMut(LookupQuery) -> i32,
) -> R<()> {
    let mut inp = inp.clone();
    for k in 0..inp.peers.len() {
        let p = inp.peers[k];
        if k as i32 != inp.who_am_i && p.active && !p.dead && p.item_animation > 0 {
            inp.peers[k].held_pick = host(LookupQuery::PeerPick(k));
        }
    }
    CHEST_ANSWERS.with(|a| a.borrow_mut().clear());
    CHEST_MISSES.with(|m| m.borrow_mut().clear());
    inp.can_destroy_chest = chest_answer_or_miss;
    let (st0, out0) = (*st, *out);
    let mut runs = 0;
    loop {
        runs += 1;
        let result = smart_cursor_lookup(grid, &inp, st, out);
        let misses = CHEST_MISSES.with(|m| std::mem::take(&mut *m.borrow_mut()));
        if misses.is_empty() {
            CHEST_ANSWERS.with(|a| a.borrow_mut().clear());
            return result;
        }
        if runs >= MAX_LOOKUP_RUNS {
            CHEST_ANSWERS.with(|a| a.borrow_mut().clear());
            return Err(ERR_ARG);
        }
        *st = st0;
        *out = out0;
        for (x, y) in misses {
            let v = host(LookupQuery::Chest(x, y)) != 0;
            CHEST_ANSWERS.with(|a| a.borrow_mut().push(((x, y), v)));
        }
    }
}

thread_local! {
    static CHEST_CB: std::cell::Cell<Option<extern "C" fn(i32, i32) -> i32>> = const { std::cell::Cell::new(None) };
}

fn chest_via_callback(x: i32, y: i32) -> bool {
    CHEST_CB.with(|c| c.get()).map(|f| f(x, y) != 0).unwrap_or(true)
}

static ORACLE_STATE: std::sync::Mutex<SmartCursorState> = std::sync::Mutex::new(SmartCursorState { locked_desired_direction: None, locked_continuity_coords: None });

/// Layout of `ints` (see SmartCursorOracle.cs): 0 whoAmI, 1 active, 2 dead, 3 width, 4 height, 5 direction, 6 controlUseItem,
/// 7 poundRelease, 8 ActuationRodLock, 9 ActuationRodLockSetting, 10 blockRange, 11 tileTargetX, 12 tileTargetY, 13 tileRangeX,
/// 14 tileRangeY, 15..23 held item (type, createTile, createWall, tileWand, tileBoost, pick, axe, hammer, placeStyle),
/// 24 paint item present, 25 paint, 26 paintCoating, 27 maxTilesX, 28 maxTilesY, 29 netMode, 30 SmartCursorIsUsed, 31 UsingGamepad,
/// 32 gamepad idle, 33 dayTime, 34 bloodMoon, 35 moonPhase, 36 raining, 37 remixWorld, 38 hardMode, 39 SmartAxeAfterPickaxe,
/// 40 SmartBlocksEnabled, 41 ToolMode, 42 SmartCursorShowing (before), 43 SmartCursorX, 44 SmartCursorY.
/// `floats`: 0 position.x, 1 position.y, 2 gravDir, 3 mouse.x, 4 mouse.y, 5 cloudAlpha. `doubles`: 0 worldSurface, 1 time.
/// `peer_i` (9 per peer): active, dead, ghost, x, y, width, height, heldPick, itemAnimation; `peer_f` (2 per peer): center.
/// `out` (13): showing, x, y, tileTargetX, tileTargetY, poundRelease, lockedSet, lockedX, lockedY, contSet, contX, contY, error.
#[no_mangle]
pub extern "C" fn trs_smart_cursor_lookup(
    ints: *const i32,
    floats: *const f32,
    doubles: *const f64,
    grap: *const f32,
    n_grap: i32,
    peer_i: *const i32,
    peer_f: *const f32,
    n_peer: i32,
    npcs: *const EmptyTileNpc,
    n_npc: i32,
    chest_cb: Option<extern "C" fn(i32, i32) -> i32>,
    out: *mut i32,
) -> i32 {
    crate::guard(|| {
        if ints.is_null() || floats.is_null() || doubles.is_null() || out.is_null() || n_grap < 0 || n_peer < 0 || n_npc < 0 {
            return -1;
        }
        let (iv, fv, dv) = unsafe { (std::slice::from_raw_parts(ints, 45), std::slice::from_raw_parts(floats, 6), std::slice::from_raw_parts(doubles, 2)) };
        let grap_v: Vec<Vec2> = (0..n_grap as usize).map(|k| unsafe { Vec2::new(*grap.add(k * 2), *grap.add(k * 2 + 1)) }).collect();
        let peers: Vec<Peer> = (0..n_peer as usize)
            .map(|k| unsafe {
                let a = |o: usize| *peer_i.add(k * 9 + o);
                Peer {
                    active: a(0) != 0,
                    dead: a(1) != 0,
                    ghost: a(2) != 0,
                    x: a(3),
                    y: a(4),
                    width: a(5),
                    height: a(6),
                    held_pick: a(7),
                    item_animation: a(8),
                    center: Vec2::new(*peer_f.add(k * 2), *peer_f.add(k * 2 + 1)),
                }
            })
            .collect();
        let npc_v: Vec<EmptyTileNpc> = (0..n_npc as usize).map(|k| unsafe { *npcs.add(k) }).collect();
        CHEST_CB.with(|c| c.set(chest_cb));
        let inp = SmartCursorIn {
            who_am_i: iv[0],
            active: iv[1] != 0,
            dead: iv[2] != 0,
            position: Vec2::new(fv[0], fv[1]),
            width: iv[3],
            height: iv[4],
            direction: iv[5],
            grav_dir: fv[2],
            control_use_item: iv[6] != 0,
            pound_release: iv[7] != 0,
            actuation_rod_lock: iv[8] != 0,
            actuation_rod_lock_setting: iv[9] != 0,
            block_range: iv[10],
            tile_target_x: iv[11],
            tile_target_y: iv[12],
            tile_range_x: iv[13],
            tile_range_y: iv[14],
            item: SmartItem { type_: iv[15], create_tile: iv[16], create_wall: iv[17], tile_wand: iv[18], tile_boost: iv[19], pick: iv[20], axe: iv[21], hammer: iv[22], place_style: iv[23] },
            paint_item: if iv[24] != 0 { Some((iv[25], iv[26])) } else { None },
            grapple_centers: grap_v,
            mouse_world: Vec2::new(fv[3], fv[4]),
            max_tiles_x: iv[27],
            max_tiles_y: iv[28],
            world_surface: dv[0],
            net_mode: iv[29],
            smart_cursor_is_used: iv[30] != 0,
            using_gamepad: iv[31] != 0,
            gamepad_idle: iv[32] != 0,
            day_time: iv[33] != 0,
            blood_moon: iv[34] != 0,
            moon_phase: iv[35],
            raining: iv[36] != 0,
            cloud_alpha: fv[5],
            remix_world: iv[37] != 0,
            hard_mode: iv[38] != 0,
            time: dv[1],
            smart_axe_after_pickaxe: iv[39] != 0,
            smart_blocks_enabled: iv[40] != 0,
            wires_tool_mode: iv[41],
            peers,
            npcs: npc_v,
            can_destroy_chest: chest_via_callback,
            slice_limit: IMPLEMENTED_SLICE,
        };
        let mut o = SmartCursorOut { showing: iv[42] != 0, x: iv[43], y: iv[44], tile_target_x: iv[11], tile_target_y: iv[12], pound_release: iv[7] != 0 };
        let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
        let Some(grid) = lock.as_ref() else {
            return -2;
        };
        let mut st = ORACLE_STATE.lock().unwrap_or_else(|e| e.into_inner());
        let err = match smart_cursor_lookup(grid, &inp, &mut st, &mut o) {
            Ok(()) => 0,
            Err(e) => e,
        };
        let pt = |p: Option<Point>| match p {
            Some(p) => (1, p.x, p.y),
            None => (0, 0, 0),
        };
        let (ls, lx, ly) = pt(st.locked_desired_direction);
        let (cs, cx, cy) = pt(st.locked_continuity_coords);
        let r = [o.showing as i32, o.x, o.y, o.tile_target_x, o.tile_target_y, o.pound_release as i32, ls, lx, ly, cs, cx, cy, err];
        for (k, v) in r.iter().enumerate() {
            unsafe { *out.add(k) = *v };
        }
        0
    })
}

#[cfg(test)]
mod battery {
    use super::*;
    use crate::item::defaults::{apply_defaults, DefaultsEnv};
    use crate::tile_grid::TileRecord;
    use std::collections::BTreeMap;

    struct Env;
    impl DefaultsEnv for Env {
        fn item_count(&self) -> i32 {
            6196
        }
        fn proj_hook(&self, _id: i32) -> bool {
            false
        }
        fn variant_condition(&self, _c: u8) -> bool {
            false
        }
        fn infected_seed(&self) -> bool {
            false
        }
        fn is_a_material(&self, _id: i32) -> bool {
            false
        }
        fn dye_armor(&self, _id: i32) -> i32 {
            0
        }
        fn dye_hair(&self, _id: i32) -> i32 {
            -1
        }
    }

    fn table(s: &crate::item::id_sets::IdSet, n: usize) -> Vec<u8> {
        (0..n as i32).map(|i| (s.get(i) != 0) as u8).collect()
    }

    fn scene(w: usize, h: usize, wall_house: &[u8]) -> Grid {
        let n = 754;
        let mut g = crate::tile_grid::tests::empty_grid(w, h);
        g.solid = table(&ms::TILE_SOLID, n);
        g.solid_top = table(&ms::TILE_SOLID_TOP, n);
        g.platforms = table(&ts::PLATFORMS, n);
        g.no_attach = table(&ms::TILE_NO_ATTACH, n);
        g.closed_doors = vec![0; n];
        g.wall_house = wall_house.to_vec();
        g.conveyor_direction = vec![0; n];
        g.ignored_by_npc_step_up = vec![0; n];
        g.touch_damage_bleeding = vec![0; n];
        g.suffocate = vec![0; n];
        g.touch_damage_immediate = vec![0; n];
        g.touch_damage_hot = vec![0; n];
        g
    }

    fn pi(s: &str) -> i32 {
        s.parse().unwrap()
    }

    fn fmt_pt(p: Option<Point>) -> String {
        match p {
            None => "-".to_string(),
            Some(p) => format!("{},{}", p.x, p.y),
        }
    }

    fn fill(g: &mut Grid, t: &[&str], kind: u8) {
        let (x0, y0, x1, y1, a) = (pi(t[1]), pi(t[2]), pi(t[3]), pi(t[4]), pi(t[5]));
        for x in x0..=x1 {
            for y in y0..=y1 {
                let h = g.height;
                let r: &mut TileRecord = &mut g.records[x as usize * h + y as usize];
                let (mut s, mut b, mut b3) = (r.s_header, r.b_header, r.b_header3);
                let _ = &mut b3;
                match kind {
                    0 => {
                        s |= 0x20;
                        r.tile_type = a as u16;
                        r.frame_x = 0;
                        r.frame_y = 0;
                        for f in &t[6..] {
                            if *f == "h" {
                                s |= 0x400;
                            } else if f.len() == 2 && f.starts_with('s') {
                                s = (s & !0x7000) | (((f.as_bytes()[1] - b'0') as u16) << 12);
                            } else if *f == "i" {
                                s |= 0x40;
                            } else if *f == "a" {
                                s |= 0x800;
                            } else if *f == "air" {
                                s &= !0x20;
                            } else if let Some(v) = f.strip_prefix("fx=") {
                                r.frame_x = pi(v) as i16;
                            } else if let Some(v) = f.strip_prefix("fy=") {
                                r.frame_y = pi(v) as i16;
                            } else if let Some(v) = f.strip_prefix("p=") {
                                s = (s & !0x1F) | (pi(v) as u16 & 0x1F);
                            } else {
                                panic!("tile flag {f}");
                            }
                        }
                    }
                    1 => r.wall = a as u16,
                    2 => {
                        r.liquid = a as u8;
                        if t.len() > 6 && t[6] == "l" {
                            b = (b & 0x9F) | 0x20;
                        } else if t.len() > 6 && t[6] == "h" {
                            b = (b & 0x9F) | 0x40;
                        }
                    }
                    _ => match a {
                        1 => s |= 0x80,
                        2 => s |= 0x100,
                        3 => s |= 0x200,
                        _ => b |= 0x80,
                    },
                }
                r.s_header = s;
                r.b_header = b;
            }
        }
    }

    fn no_chest(_: i32, _: i32) -> bool {
        true
    }

    thread_local! {
        /// Part 13: the chest of the current state (x, y, destroyable); `i32::MIN` = no chest in this state.
        static STATE_CHEST: std::cell::Cell<(i32, i32, bool)> = const { std::cell::Cell::new((i32::MIN, i32::MIN, true)) };
    }

    /// `Chest.CanDestroyChest` of the battery's state: the state's answer at its chest, true elsewhere.
    fn state_chest(x: i32, y: i32) -> bool {
        STATE_CHEST.with(|c| {
            let (cx, cy, ok) = c.get();
            if (x, y) == (cx, cy) { ok } else { true }
        })
    }

    /// Runs the fixture; returns (name, line) pairs in file order and the wallhouse table found in `wall_house`.
    /// `through`: run each state through [`smart_cursor_lookup_with_queries`] with the client-kept flags read from `PlayerInput` bits
    /// (the fixture's values are encoded first), the chest as `CanDestroyChest` = true and the picks as the fixture's; logs the queries.
    fn run_fixture(text: &str, wall_house: &[u8], limit: u8, through: Option<&std::cell::RefCell<Vec<LookupQuery>>>) -> Vec<(String, String)> {
        let mut out = Vec::new();
        let mut grid: Option<Grid> = None;
        let mut max = (0, 0);
        let mut surface = 100.0f64;
        let mut st = SmartCursorState::default();
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap();
            let t: Vec<&str> = line.split_whitespace().collect();
            if t.is_empty() {
                continue;
            }
            match t[0] {
                "scene" => {
                    max = (pi(t[1]), pi(t[2]));
                    surface = t.get(3).map_or(100.0, |v| v.parse().unwrap());
                    grid = Some(scene(max.0 as usize, max.1 as usize, wall_house));
                }
                "T" => fill(grid.as_mut().unwrap(), &t, 0),
                "W" => fill(grid.as_mut().unwrap(), &t, 1),
                "L" => fill(grid.as_mut().unwrap(), &t, 2),
                "R" => fill(grid.as_mut().unwrap(), &t, 3),
                "N" => {
                    let g = grid.as_mut().unwrap();
                    let h = g.height;
                    g.records[pi(t[1]) as usize * h + pi(t[2]) as usize].present = 0;
                }
                "S" => {
                    let name = t[1].to_string();
                    let slice = name.strip_prefix('c').and_then(|r| r.chars().next()).and_then(|c| c.to_digit(10)).unwrap_or(1) as u8;
                    if slice > limit {
                        continue;
                    }
                    let kv: BTreeMap<&str, &str> = t[2..].iter().map(|a| a.split_once('=').unwrap()).collect();
                    let get = |k: &str, d: &str| -> String { kv.get(k).map_or(d.to_string(), |v| v.to_string()) };
                    let px = pi(&get("px", "0"));
                    let py = pi(&get("py", "0"));
                    let grav = pi(&get("grav", "1"));
                    let item = pi(&get("item", "0"));
                    let (mx, my) = (pi(&get("mx", "0")), pi(&get("my", "0")));
                    let mut rec = ItemRecord::new_item();
                    apply_defaults(&mut rec, item, &Env).unwrap();
                    let paint = pi(&get("paint", "0"));
                    let paint_item = if paint != 0 {
                        let mut pr = ItemRecord::new_item();
                        apply_defaults(&mut pr, paint, &Env).unwrap();
                        // `FindPaintOrCoating`: the first stack > 0 item with `PaintOrCoating`.
                        if pr.paint != 0 || pr.paint_coating != 0 { Some((pr.paint as i32, pr.paint_coating as i32)) } else { None }
                    } else {
                        None
                    };
                    let mut grapple_centers = Vec::new();
                    if let Some(g) = kv.get("grap") {
                        for c in g.split(';') {
                            let (a, b) = c.split_once(',').unwrap();
                            grapple_centers.push(Vec2::new(pi(a) as f32, pi(b) as f32));
                        }
                    }
                    let mut mouse = Vec2::new(mx as f32, my as f32);
                    let (mut ttx, mut tty) = ((mouse.x / 16.0) as i32, (mouse.y / 16.0) as i32);
                    if let Some(v) = kv.get("tt") {
                        let (a, b) = v.split_once(',').unwrap();
                        ttx = pi(a);
                        tty = pi(b);
                    }
                    let position = Vec2::new(px as f32, py as f32);
                    let mut peers = vec![Peer::default(); 1];
                    peers[0] = Peer { active: true, dead: false, ghost: false, x: px, y: py, width: 20, height: 42, ..Peer::default() };
                    // Part 13 (section c7): netMode 1 peers `peers=x,y,w,h,anim,item;...` (HeldItem = item, its pick is the held pick).
                    if let Some(spec) = kv.get("peers") {
                        for spec in spec.split(';') {
                            let a: Vec<i32> = spec.split(',').map(pi).collect();
                            let mut r = ItemRecord::new_item();
                            apply_defaults(&mut r, a[5], &Env).unwrap();
                            peers.push(Peer {
                                active: true,
                                dead: false,
                                ghost: false,
                                x: a[0],
                                y: a[1],
                                width: a[2],
                                height: a[3],
                                held_pick: r.pick,
                                item_animation: a[4],
                                center: Vec2::new((a[0] + a[2] / 2) as f32, (a[1] + a[3] / 2) as f32),
                            });
                        }
                    }
                    let pad = get("pad", "0") == "1";
                    let idle = get("idle", "1") == "1";
                    let sc_used = if pad { get("scpad", "1") == "1" } else { get("sc", "1") == "1" };
                    let cloud: f32 = get("cloud", "0").parse().unwrap();
                    let net = pi(&get("net", "0"));
                    // `chest=x,y,yes|no`: the chest's destroyability (yes = no items) for the lookup's chest query.
                    let chest_state = match kv.get("chest") {
                        Some(c) => {
                            let a: Vec<&str> = c.split(',').collect();
                            (pi(a[0]), pi(a[1]), a[2] == "yes")
                        }
                        None => (i32::MIN, i32::MIN, true),
                    };
                    STATE_CHEST.with(|c| c.set(chest_state));
                    if get("keep", "0") != "1" {
                        st = SmartCursorState::default();
                    }
                    let repeat = pi(&get("repeat", "1"));
                    let (rx, ry) = (pi(&get("rx", "0")), pi(&get("ry", "0")));
                    let mut o = String::new();
                    for r in 0..repeat {
                        if r > 0 {
                            mouse.x += rx as f32;
                            mouse.y += ry as f32;
                            ttx = (mouse.x / 16.0) as i32;
                            tty = (mouse.y / 16.0) as i32;
                        }
                        let inp = SmartCursorIn {
                            who_am_i: 0,
                            active: true,
                            dead: false,
                            position,
                            width: 20,
                            height: 42,
                            direction: pi(&get("dir", "1")),
                            grav_dir: grav as f32,
                            control_use_item: get("use", "1") == "1",
                            pound_release: get("pound", "0") == "1",
                            actuation_rod_lock: get("rodlock", "0") == "1",
                            actuation_rod_lock_setting: get("rodset", "0") == "1",
                            block_range: pi(&get("blockrange", "0")),
                            tile_target_x: ttx,
                            tile_target_y: tty,
                            tile_range_x: 5,
                            tile_range_y: 3,
                            item: SmartItem::from_record(&rec),
                            paint_item,
                            grapple_centers: grapple_centers.clone(),
                            mouse_world: mouse,
                            max_tiles_x: max.0,
                            max_tiles_y: max.1,
                            world_surface: surface,
                            net_mode: net,
                            smart_cursor_is_used: sc_used,
                            using_gamepad: pad,
                            gamepad_idle: idle,
                            day_time: get("day", "1") == "1",
                            blood_moon: get("blood", "0") == "1",
                            moon_phase: pi(&get("moon", "0")),
                            raining: get("rain", "0") == "1",
                            cloud_alpha: cloud,
                            remix_world: false,
                            hard_mode: get("hard", "0") == "1",
                            time: get("time", "0").parse().unwrap(),
                            smart_axe_after_pickaxe: get("axe", "0") == "1",
                            smart_blocks_enabled: get("blocks", "0") == "1",
                            wires_tool_mode: pi(&get("wires", "1")),
                            peers: peers.clone(),
                            npcs: Vec::new(),
                            can_destroy_chest: state_chest,
                            slice_limit: limit,
                        };
                        let mut res = SmartCursorOut { tile_target_x: ttx, tile_target_y: tty, pound_release: inp.pound_release, ..Default::default() };
                        let r = match through {
                            None => smart_cursor_lookup(grid.as_ref().unwrap(), &inp, &mut st, &mut res),
                            Some(log) => {
                                // The client-kept flags go through the PlayerInput bits (the fixture's values are encoded, then read back).
                                let mut bits = PlayerInput::default();
                                if get("axe", "0") == "1" {
                                    bits.light_bits |= crate::sim::input::LB_SMART_AXE_AFTER_PICKAXE;
                                }
                                if get("blocks", "0") == "1" {
                                    bits.light_bits |= crate::sim::input::LB_SMART_BLOCKS;
                                }
                                bits.requests |= ((pi(&get("wires", "1")) as u32) << crate::sim::input::REQ_TOOL_MODE_SHIFT) & crate::sim::input::REQ_TOOL_MODE_MASK;
                                if sc_used {
                                    bits.requests |= crate::sim::input::REQ_SMART_CURSOR_IS_USED;
                                }
                                if pad {
                                    bits.requests |= crate::sim::input::REQ_USING_GAMEPAD;
                                }
                                if idle {
                                    bits.controls |= crate::sim::input::IN_GAMEPAD_IDLE;
                                }
                                let mut inp_bits = inp.clone();
                                apply_input_flags(&mut inp_bits, &bits);
                                smart_cursor_lookup_with_queries(grid.as_ref().unwrap(), &inp_bits, &mut st, &mut res, &mut |q| {
                                    log.borrow_mut().push(q);
                                    match q {
                                        LookupQuery::Chest(x, y) => i32::from(state_chest(x, y)),
                                        LookupQuery::PeerPick(k) => inp_bits.peers[k].held_pick,
                                    }
                                })
                            }
                        };
                        let err = match r {
                            Ok(()) => String::new(),
                            Err(ERR_NULL) => " throws=NullReferenceException".to_string(),
                            Err(ERR_RANGE) => " throws=IndexOutOfRangeException".to_string(),
                            Err(_) => " throws=ArgumentOutOfRangeException".to_string(),
                        };
                        if !o.is_empty() {
                            o.push_str(" | ");
                        }
                        o.push_str(&format!(
                            "show={} x={} y={} tt={},{} lock={} cont={}{}",
                            res.showing as i32,
                            res.x,
                            res.y,
                            res.tile_target_x,
                            res.tile_target_y,
                            fmt_pt(st.locked_desired_direction),
                            fmt_pt(st.locked_continuity_coords),
                            err
                        ));
                        let _ = res;
                    }
                    out.push((name.clone(), format!("{} {}", name, o)));
                }
                other => panic!("unknown fixture command {other}"),
            }
        }
        out
    }

    fn root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../csharp/spike/headless")
    }

    #[test]
    fn smart_cursor_battery_equals_vanilla() {
        check_battery_against_vanilla(None);
    }

    /// Plan 70, 8c1 part 12 (sub-slice 1): the same battery through the driver; the queries it asked are printed.
    #[test]
    fn smart_cursor_battery_through_the_driver_equals_vanilla() {
        let log = std::cell::RefCell::new(Vec::new());
        check_battery_against_vanilla(Some(&log));
        let chests = log.borrow().iter().filter(|q| matches!(q, LookupQuery::Chest(..))).count();
        let picks = log.borrow().iter().filter(|q| matches!(q, LookupQuery::PeerPick(..))).count();
        eprintln!("smart cursor driver battery: queries {} (chest {chests}, peer pick {picks})", log.borrow().len());
    }

    /// `FindPaintOrCoating`: slots 54..58 are searched before 0..58, and an empty stack does not count.
    #[test]
    fn find_paint_or_coating_searches_the_last_four_slots_first() {
        let item = |stack: i32, paint: u8, coat: u8| {
            let mut r = ItemRecord::new_item();
            r.stack = stack;
            r.paint = paint;
            r.paint_coating = coat;
            Some(r)
        };
        let rows = |k: usize| match k {
            3 => item(1, 5, 0),
            56 => item(2, 0, 7),
            _ => None,
        };
        assert_eq!(find_paint_or_coating(rows), Some((0, 7)));
        let rows_empty_stack = |k: usize| match k {
            3 => item(1, 5, 0),
            56 => item(0, 0, 7),
            _ => None,
        };
        assert_eq!(find_paint_or_coating(rows_empty_stack), Some((5, 0)));
        assert_eq!(find_paint_or_coating(|_| None), None);
    }

    /// The context rows become the lookup's peers and NPC rectangles (vanilla `Entity.Center` = position + size / 2).
    #[test]
    fn context_rows_become_the_lookup_peers_and_npc_rectangles() {
        let mut q = NpcPlayer::default();
        q.active = 1;
        q.position_x = 10.5;
        q.position_y = 20.0;
        q.width = 20;
        q.height = 42;
        q.item_animation = 3;
        let peers = peers_from_context(&[q]);
        assert_eq!(peers.len(), 1);
        assert!(peers[0].active && !peers[0].dead);
        assert_eq!((peers[0].x, peers[0].y, peers[0].width, peers[0].height), (10, 20, 20, 42));
        assert_eq!(peers[0].center, Vec2::new(20.5, 41.0));
        assert_eq!((peers[0].held_pick, peers[0].item_animation), (0, 3));
        let mut n = NpcPeer::default();
        n.active = 1;
        n.position_x = -3.9;
        n.position_y = 7.2;
        n.width = 16;
        n.height = 18;
        let npcs = npcs_from_context(&[n]);
        assert_eq!((npcs[0].x, npcs[0].y, npcs[0].width, npcs[0].height, npcs[0].flags), (-3, 7, 16, 18, 1));
    }

    fn check_battery_against_vanilla(through: Option<&std::cell::RefCell<Vec<LookupQuery>>>) {
        let fixture = std::fs::read_to_string(std::env::var("SMART_CURSOR_FIXTURE").map(std::path::PathBuf::from).unwrap_or_else(|_| root().join("smart_cursor_fixtures.tsv"))).unwrap();
        let vanilla_path = std::env::var("SMART_CURSOR_VANILLA").map(std::path::PathBuf::from).unwrap_or_else(|_| root().join("smart_cursor_vanilla_g.txt"));
        let vanilla = std::fs::read_to_string(&vanilla_path).unwrap_or_default();
        let limit: u8 = std::env::var("SMART_CURSOR_SLICE").ok().and_then(|v| v.parse().ok()).unwrap_or(IMPLEMENTED_SLICE);
        let mut wall_house = vec![0u8; 367];
        let mut vmap: BTreeMap<String, String> = BTreeMap::new();
        for l in vanilla.lines() {
            if let Some(ids) = l.strip_prefix("#wallhouse") {
                for id in ids.split_whitespace() {
                    wall_house[pi(id) as usize] = 1;
                }
            } else if let Some(f) = l.strip_prefix("#item ") {
                // `#item <type> <type> createTile createWall tileWand tileBoost pick axe hammer placeStyle paint paintCoating`
                let v: Vec<i32> = f.split_whitespace().map(pi).collect();
                let mut r = ItemRecord::new_item();
                apply_defaults(&mut r, v[0], &Env).unwrap();
                let got = [r.type_, r.create_tile, r.create_wall, r.tile_wand, r.tile_boost, r.pick, r.axe, r.hammer, r.place_style, r.paint as i32, r.paint_coating as i32];
                assert_eq!(&got[..], &v[1..], "item {} defaults differ from vanilla", v[0]);
            } else if let Some((name, _)) = l.split_once(' ') {
                vmap.insert(name.to_string(), l.to_string());
            }
        }
        let port = run_fixture(&fixture, &wall_house, limit, through);
        if let Ok(p) = std::env::var("SMART_CURSOR_PORT_OUT") {
            let mut s = String::new();
            for (_, l) in &port {
                s.push_str(l);
                s.push('\n');
            }
            std::fs::write(p, s).unwrap();
        }
        if vmap.is_empty() {
            return; // no vanilla file yet: smoke only
        }
        let mut bad = Vec::new();
        for (name, line) in &port {
            match vmap.get(name) {
                Some(v) if v == line => {}
                Some(v) => bad.push(format!("{name}\n  vanilla: {v}\n  port:    {line}")),
                None => bad.push(format!("{name}: no vanilla line")),
            }
        }
        assert!(bad.is_empty(), "{} of {} states differ:\n{}", bad.len(), port.len(), bad.join("\n"));
    }
}
