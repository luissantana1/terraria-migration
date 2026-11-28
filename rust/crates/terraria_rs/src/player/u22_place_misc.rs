//! ABI 33 unit 22 `place_misc`. **Ported** (all 15 entries admitted).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_PLACE_WALLS` (352): `PlaceThing_Walls()`
//! * `PLAYER_ENTRY_PLACE_LOCK_CHEST` (353): `PlaceThing_LockChest()`
//! * `PLAYER_ENTRY_PLACE_ITEM_IN_EXTRACTINATOR` (354): `PlaceThing_ItemInExtractinator(ref ItemCheckContext context)`
//! * `PLAYER_ENTRY_PLACE_XMAS_TREE_TOPS` (355): `PlaceThing_XMasTreeTops()`
//! * `PLAYER_ENTRY_PLACE_CANNON_BALL` (356): `PlaceThing_CannonBall()`
//! * `PLAYER_ENTRY_PLACE_PAINT_SCRAPER` (357): `PlaceThing_PaintScraper()`
//! * `PLAYER_ENTRY_PLACE_PAINT_ROLLER` (358): `PlaceThing_PaintRoller()`
//! * `PLAYER_ENTRY_PLACE_PAINTBRUSH` (359): `PlaceThing_Paintbrush()`
//! * `PLAYER_ENTRY_BLOCK_PLACEMENT_FOR_ASSORTED_THINGS` (360): `PlaceThing_Tiles_BlockPlacementForAssortedThings(bool canPlace) -> bool`
//! * `PLAYER_ENTRY_CHECK_ROPE_USABILITY` (361): `PlaceThing_Tiles_CheckRopeUsability(bool canUse) -> bool`
//! * `PLAYER_ENTRY_CHECK_WAND_USABILITY` (362): `PlaceThing_Tiles_CheckWandUsability(bool canUse) -> bool`
//! * `PLAYER_ENTRY_CHECK_FLEXIBLE_WAND` (363): `PlaceThing_Tiles_CheckFlexibleWand(bool canUse) -> bool`
//! * `PLAYER_ENTRY_CHECK_GAMEPAD_TORCH_USABILITY` (364): `PlaceThing_Tiles_CheckGamepadTorchUsability(bool canUse) -> bool`
//! * `PLAYER_ENTRY_TRY_PAINTING` (365): `TryPainting(int x, int y, bool paintingAWall = false, bool applyItemAnimation = true)`
//! * `PLAYER_ENTRY_SHOOT_FROM_CANNON` (366): `ShootFromCannon(int x, int y)`
//!
//! Source (pristine Player.cs, ~1027 lines): PlaceThing_Tiles_BlockPlacementForAssortedThings 41442-41766, PlaceThing_Tiles_CheckRopeUsability 41912-41952, PlaceThing_Tiles_CheckFlexibleWand 41954-41959, TryGetFlexibleWandAvailableUsageCount 41961-41979, PlaceThing_Tiles_CheckWandUsability 41981-41997, PlaceThing_Tiles_CheckGamepadTorchUsability 41999-42007, PlaceThing_Walls 39997-40031, PlaceThing_Walls_FillEmptySpace 40033-40112, PlaceThing_TryReplacingWalls 40217-40230, PlaceThing_ValidWallForReplacement 40232-40240, PlaceThing_LockChest 42009-42069, PlaceThing_ItemInExtractinator 42071-42104, TryGettingItemTraderFromBlock 42106-42114, PlaceThing_XMasTreeTops 42116-42199, PlaceThing_CannonBall 42201-42213, PlaceThing_PaintScraper 42215-42227, PlaceThing_PaintScraper_LongMoss 42229-42275, PlaceThing_PaintScraper_TryScraping 42277-42296, PlaceThing_PaintRoller 42298-42314, PlaceThing_Paintbrush 42316-42332, FindPaintOrCoating 42334-42351, TryPainting 42353-42367, ApplyCoating 42369-42399, ApplyPaint 42401-42431, ShootFromCannon 42433-42477, ExtractinatorUse 42479-42486, DropItemFromExtractinator 42488-42496.
//!
//! Ids: presentation and service `player_unit_id(22, 0..=999)` = 222000..=222999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit22PlaceMisc.cs` (`PresentationUnit22` / `ServiceUnit22`).
//!
//! # How the unit reads the world
//!
//! * `Main.tile` is the native tile grid (`tile_grid::grid()`, kept in step by the managed write-through). A null cell or
//!   an index outside the grid where pristine dereferences it is `PLAYER_ERR_GRID` (the managed body then throws or runs
//!   as pristine would). `Main.tileSolid`, `tileSolidTop`, `tileNoAttach` and `TileID.Sets.Platforms` are the grid's
//!   rule tables.
//! * The other per-tile-type tables (`Main.tileRope`, `tileTable`, `tileMoss`, `tileAlch`, `tileCut`, `TileID.Sets.IsBeam`,
//!   `BreakableWhenPlacing`, `IsADripTile`, `IsVine`, `Torches`, `IsAContainer`, `IsATreeTrunk`) come from service
//!   [`U22_TILE_FACTS`], cached per entry call in `state.locals` (type, bits pairs). Code that reads them runs as a pure
//!   *stage*: a stage that meets a type it has no facts for records it, finishes with a placeholder, and is then thrown
//!   away and run again after the facts arrive (phase [`PHASE_FACTS`]). Stages change nothing until they complete, and
//!   facts are static, so the result is pristine's.
//! * WorldGen operations (decision 1 of plan 58; tile-grid code to port with the tile-grid module) are TILE_OP
//!   (`KillTile`, `SendTileSquare`) or services of this unit (below). `IsInTileInteractionRange` (Simple),
//!   `SolidTileNoAttach`, `IsTileLoaded`, `IsTreeType`, `IsFitToPlaceFlowerIn`, `FindPaintOrCoating` and
//!   `TryGettingItemTraderFromBlock` are ported here.
//!
//! # Service ids (all `SERVICE`; i1.. arguments, answers in `bool_value` / `int_value` / `ints`)
//!
//! | id | managed code |
//! |----|--------------|
//! | 222100 | tile-type facts: i1..i7 = tile types (-1 unused) -> ints[k] = `U22_F_*` bits of type i(k+1) (0 = out of range) |
//! | 222101 | `WorldGen.PlaceWall(i1, i2, i3)` |
//! | 222102 | `WorldGen.NearFriendlyWall(i1, i2) && WorldGen.ReplaceWall(i1, i2, (ushort)i3)` -> bool |
//! | 222103 | `WorldGen.SlopeTile(i1, i2)` |
//! | 222104 | `WorldGen.IsAlchemyPlantHarvestable(i1 style, i2 y)` -> bool |
//! | 222105 | `WorldGen.IsHarvestableHerbWithSeed(i1 type, i2 style, i3 y)` -> bool |
//! | 222106 | `WorldGen.BunnyCannonCanFire()` -> bool |
//! | 222107 | `WorldGen.ShootFromCannon(i1, i2, i3 angle, i4 ammo, i5 damage, f0 knockBack, i6 owner, i7 fromWire)` |
//! | 222110 | `WorldGen.paintTile(i1, i2, (byte)i3, broadCast: true)` -> bool |
//! | 222111 | `WorldGen.paintCoatTile(i1, i2, (byte)i3, broadcast: true)` -> bool |
//! | 222112 | `WorldGen.paintWall(i1, i2, (byte)i3, broadCast: true)` -> bool |
//! | 222113 | `WorldGen.paintCoatWall(i1, i2, (byte)i3, broadcast: true)` -> bool |
//! | 222120 | `WorldGen.checkXmasTreeDrop(i1, i2, i3 obj)` -> int |
//! | 222121 | `WorldGen.dropXmasTree(i1, i2, i3 obj)` |
//! | 222122 | `WorldGen.setXmasTree(i1, i2, i3 obj, i4 style)` |
//! | 222130 | `Chest.Lock(i1, i2)` -> bool |
//! | 222140 | long moss drop: `Item.RequestNewItem(WorldGen.GetItemSource_FromTileBreak(i1, i2), new Point(i1, i2).ToWorldCoordinates(), i3, 1, 0, ReserveForLocalPlayer)` |
//! | 222150 | `ItemTrader.ChlorophyteExtractinator.TryGetTradeOption(inventory[selectedItem], out option)` -> bool; ints[0] = TakingItemStack, ints[1] = GivingItemType, ints[2] = GivingItemStack |
//! | 222151 | `DropItemFromExtractinator(i1 itemType, i2 stack)` (private, reflection) |
//! | 222152 | `ExtractinatorUse(i1 extractType, i2 blockType)` (private, reflection; the drop roll draws `Main.rand` in C#) |
//! | 222160 | `inventory[selectedItem].GetFlexibleTileWand()?.TryGetPlacementOption(this, FlexibleWandRandomSeed, FlexibleWandCycleOffset, ..)` -> int_value -1 (no wand) / 0 / 1 |
//! | 222161 | input facts -> int_value bits: 1 `PlayerInput.UsingGamepad`, 2 `Main.SmartCursorIsUsed`, 4 `Main.SmartCursorShowing` |
//!
//! Other commands: SOUND (`SoundEngine.PlaySound(7)`), NET_SEND (`NetMessage.SendData` 17, 52, 159), TILE_OP 0
//! (`WorldGen.KillTile(x, y)`) and 2 (`NetMessage.SendTileSquare(-1, x, y)`), CALLs `PLAYER_CALL_ITEM_SET_DEFAULTS`,
//! `PLAYER_CALL_ITEM_TURN_TO_AIR`, `PLAYER_CALL_INVENTORY_NEW_ITEM`, and the entry CALLs `TryPainting` (365, this unit),
//! `ShootFromCannon` (366, this unit) and `TryReplantingHerbs` (331, unit 20).

use super::item_use::{apply_item_time, apply_item_time_mult, item_time_is_zero};
use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED && (PLAYER_ENTRY_PLACE_WALLS..=PLAYER_ENTRY_SHOOT_FROM_CANNON).contains(&entry)
}

// Service ids (module comment).
pub const U22_TILE_FACTS: i32 = player_unit_id(22, 100);
pub const U22_PLACE_WALL: i32 = player_unit_id(22, 101);
pub const U22_REPLACE_WALL: i32 = player_unit_id(22, 102);
pub const U22_SLOPE_TILE: i32 = player_unit_id(22, 103);
pub const U22_ALCH_HARVESTABLE: i32 = player_unit_id(22, 104);
pub const U22_HERB_WITH_SEED: i32 = player_unit_id(22, 105);
pub const U22_BUNNY_CANNON_CAN_FIRE: i32 = player_unit_id(22, 106);
pub const U22_SHOOT_FROM_CANNON: i32 = player_unit_id(22, 107);
pub const U22_PAINT_TILE: i32 = player_unit_id(22, 110);
pub const U22_PAINT_COAT_TILE: i32 = player_unit_id(22, 111);
pub const U22_PAINT_WALL: i32 = player_unit_id(22, 112);
pub const U22_PAINT_COAT_WALL: i32 = player_unit_id(22, 113);
pub const U22_XMAS_CHECK_DROP: i32 = player_unit_id(22, 120);
pub const U22_XMAS_DROP: i32 = player_unit_id(22, 121);
pub const U22_XMAS_SET: i32 = player_unit_id(22, 122);
pub const U22_CHEST_LOCK: i32 = player_unit_id(22, 130);
pub const U22_LONG_MOSS_DROP: i32 = player_unit_id(22, 140);
pub const U22_EXTRACTINATOR_TRADE: i32 = player_unit_id(22, 150);
pub const U22_EXTRACTINATOR_DROP: i32 = player_unit_id(22, 151);
pub const U22_EXTRACTINATOR_USE: i32 = player_unit_id(22, 152);
pub const U22_FLEXIBLE_WAND: i32 = player_unit_id(22, 160);
pub const U22_INPUT_FACTS: i32 = player_unit_id(22, 161);

// Tile-type fact bits (service U22_TILE_FACTS).
pub const U22_F_VALID: i32 = 1 << 0; // 0 <= type < TileID.Count
pub const U22_F_ROPE: i32 = 1 << 1; // Main.tileRope
pub const U22_F_TABLE: i32 = 1 << 2; // Main.tileTable
pub const U22_F_MOSS: i32 = 1 << 3; // Main.tileMoss
pub const U22_F_ALCH: i32 = 1 << 4; // Main.tileAlch
pub const U22_F_CUT: i32 = 1 << 5; // Main.tileCut
pub const U22_F_BEAM: i32 = 1 << 6; // TileID.Sets.IsBeam
pub const U22_F_BREAKABLE: i32 = 1 << 7; // TileID.Sets.BreakableWhenPlacing
pub const U22_F_DRIP: i32 = 1 << 8; // TileID.Sets.IsADripTile
pub const U22_F_VINE: i32 = 1 << 9; // TileID.Sets.IsVine
pub const U22_F_TORCH: i32 = 1 << 10; // TileID.Sets.Torches
pub const U22_F_CONTAINER: i32 = 1 << 11; // TileID.Sets.IsAContainer
pub const U22_F_TREE: i32 = 1 << 12; // TileID.Sets.IsATreeTrunk (WorldGen.IsTreeType)

/// The phase that stores a tile-facts answer and resumes the stage that asked (`extra[15]`).
const PHASE_FACTS: u16 = 900;
/// Facts cache: `locals[0]` = count, then (type, bits) pairs.
const FACTS_MAX: usize = 15;
/// Missing types of the pending facts request: `extra[8..15]` (-1 unused).
const FACTS_PENDING: usize = 8;
const FACTS_RESUME: usize = 15;
/// Bound on the phase steps of one advance (a bug guard; every loop is bounded).
const STEP_GUARD: usize = 4096;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let mut host = host;
    if state.phase == PHASE_FACTS {
        let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
        store_facts(state, h)?;
        host = None;
    }
    match state.args.kind as i32 {
        PLAYER_ENTRY_PLACE_WALLS => place_walls(state, host, ctx),
        PLAYER_ENTRY_PLACE_LOCK_CHEST => lock_chest(state, host, ctx),
        PLAYER_ENTRY_PLACE_ITEM_IN_EXTRACTINATOR => item_in_extractinator(state, host, ctx),
        PLAYER_ENTRY_PLACE_XMAS_TREE_TOPS => xmas_tree_tops(state, host, ctx),
        PLAYER_ENTRY_PLACE_CANNON_BALL => cannon_ball(state, host, ctx),
        PLAYER_ENTRY_PLACE_PAINT_SCRAPER => paint_scraper(state, host, ctx, rng),
        PLAYER_ENTRY_PLACE_PAINT_ROLLER => paint_roller(state, host, ctx, false),
        PLAYER_ENTRY_PLACE_PAINTBRUSH => paint_roller(state, host, ctx, true),
        PLAYER_ENTRY_BLOCK_PLACEMENT_FOR_ASSORTED_THINGS => block_placement(state, host, ctx),
        PLAYER_ENTRY_CHECK_ROPE_USABILITY => check_rope_usability(state, host, ctx),
        PLAYER_ENTRY_CHECK_WAND_USABILITY => check_wand_usability(state, ctx),
        PLAYER_ENTRY_CHECK_FLEXIBLE_WAND => check_flexible_wand(state, host, ctx),
        PLAYER_ENTRY_CHECK_GAMEPAD_TORCH_USABILITY => check_gamepad_torch(state, host, ctx),
        PLAYER_ENTRY_TRY_PAINTING => try_painting(state, host, ctx),
        PLAYER_ENTRY_SHOOT_FROM_CANNON => shoot_from_cannon(state, host, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Tile reads (the native grid).

/// One `Main.tile` cell (`Tile` accessors over the packed headers).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Tl {
    s: u16,
    b: u8,
    b3: u8,
    tile_type: u16,
    wall: u16,
    frame_x: i16,
    frame_y: i16,
}

impl Tl {
    fn active(&self) -> bool {
        self.s & 0x20 == 0x20
    }
    fn nactive(&self) -> bool {
        self.s & 0x60 == 0x20
    }
    fn inactive(&self) -> bool {
        self.s & 0x40 == 0x40
    }
    fn half_brick(&self) -> bool {
        self.s & 0x400 == 0x400
    }
    fn slope(&self) -> u8 {
        ((self.s & 0x7000) >> 12) as u8
    }
    fn color(&self) -> u8 {
        (self.s & 0x1F) as u8
    }
    fn fullbright_wall(&self) -> bool {
        self.s & 0x8000 == 0x8000
    }
    fn wall_color(&self) -> u8 {
        self.b & 0x1F
    }
    fn lava(&self) -> bool {
        self.b & 0x60 == 0x20
    }
    fn invisible_block(&self) -> bool {
        self.b3 & 0x20 == 0x20
    }
    fn invisible_wall(&self) -> bool {
        self.b3 & 0x40 == 0x40
    }
    fn fullbright_block(&self) -> bool {
        self.b3 & 0x80 == 0x80
    }
    fn ty(&self) -> i32 {
        self.tile_type as i32
    }
}

enum Read {
    /// Outside `Main.tile` (C# throws `IndexOutOfRangeException`).
    Out,
    /// A null cell.
    Null,
    Tile(Tl),
}

fn read(x: i32, y: i32) -> Result<Read, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
        return Ok(Read::Out);
    }
    let t = g.records[x as usize * g.height + y as usize];
    if t.present == 0 {
        return Ok(Read::Null);
    }
    Ok(Read::Tile(Tl { s: t.s_header, b: t.b_header, b3: t.b_header3, tile_type: t.tile_type, wall: t.wall, frame_x: t.frame_x, frame_y: t.frame_y }))
}

/// `Main.tile[x, y]` dereferenced: a null cell or an index outside the grid is an error (C# throws).
fn tile(x: i32, y: i32) -> Result<Tl, i32> {
    match read(x, y)? {
        Read::Tile(t) => Ok(t),
        _ => Err(PLAYER_ERR_GRID),
    }
}

/// `Main.tile[x, y]` compared with null (an index outside the grid throws).
fn tile_opt(x: i32, y: i32) -> Result<Option<Tl>, i32> {
    match read(x, y)? {
        Read::Tile(t) => Ok(Some(t)),
        Read::Null => Ok(None),
        Read::Out => Err(PLAYER_ERR_GRID),
    }
}

#[derive(Clone, Copy)]
enum Rule {
    Solid,
    SolidTop,
    Platforms,
    NoAttach,
}

/// `Main.tileSolid` / `tileSolidTop` / `TileID.Sets.Platforms` / `Main.tileNoAttach` `[t]` from the grid's rule tables (an
/// index outside them throws in C#: an error).
fn rule(which: Rule, t: i32) -> Result<bool, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    let i = usize::try_from(t).map_err(|_| PLAYER_ERR_GRID)?;
    let table = match which {
        Rule::Solid => &g.solid,
        Rule::SolidTop => &g.solid_top,
        Rule::Platforms => &g.platforms,
        Rule::NoAttach => &g.no_attach,
    };
    Ok(*table.get(i).ok_or(PLAYER_ERR_GRID)? != 0)
}

fn solid(t: i32) -> Result<bool, i32> {
    rule(Rule::Solid, t)
}

fn platforms(t: i32) -> Result<bool, i32> {
    rule(Rule::Platforms, t)
}

/// `WorldGen.SolidTileNoAttach(i, j)` (pristine WorldGen.cs 71287): a null cell is solid; anything that throws inside
/// its `try` (an index outside the grid or the rule tables) is `false`.
fn solid_tile_no_attach(x: i32, y: i32) -> Result<bool, i32> {
    match read(x, y)? {
        Read::Out => Ok(false),
        Read::Null => Ok(true),
        Read::Tile(t) => {
            if !t.active() {
                return Ok(false);
            }
            let s = rule(Rule::Solid, t.ty()).unwrap_or(false);
            if !s {
                return Ok(false);
            }
            let na = match rule(Rule::NoAttach, t.ty()) {
                Ok(v) => v,
                Err(_) => return Ok(false),
            };
            Ok(!na && t.slope() == 0 && !t.half_brick() && !t.inactive())
        }
    }
}

/// `WorldGen.IsTileLoaded(x, y)`: `InWorld(x, y)` and the cell is not null.
fn is_tile_loaded(input: &PlayerWorldInput, x: i32, y: i32) -> Result<bool, i32> {
    if x < 0 || x >= input.max_tiles_x || y < 0 || y >= input.max_tiles_y {
        return Ok(false);
    }
    match read(x, y)? {
        Read::Tile(_) => Ok(true),
        Read::Null => Ok(false),
        Read::Out => Err(PLAYER_ERR_GRID),
    }
}

/// `WorldGen.IsFitToPlaceFlowerIn(x, y, typeAttemptedToPlace)` (pristine WorldGen.cs 58834).
fn is_fit_to_place_flower_in(input: &PlayerWorldInput, x: i32, y: i32, attempted: i32) -> Result<bool, i32> {
    if y < 1 || y > input.max_tiles_y - 1 {
        return Ok(false);
    }
    let t = tile(x, y + 1)?;
    if t.active() && t.slope() == 0 && !t.half_brick() {
        let ty = t.ty();
        if ((ty != 2 && ty != 78 && ty != 380 && ty != 477 && ty != 579) || attempted != 3)
            && ((ty != 23 && ty != 661) || attempted != 24)
            && ((ty != 109 && ty != 492) || attempted != 110)
            && ((ty != 199 && ty != 662) || attempted != 201)
        {
            if ty == 633 {
                return Ok(attempted == 637);
            }
            return Ok(false);
        }
        return Ok(true);
    }
    Ok(false)
}

/// `IsInTileInteractionRange(x, y, TileReachCheckSettings.Simple, tb)` (pristine 32331 and TileReachCheckSettings).
fn in_interaction_range(state: &PlayerState, x: i32, y: i32, tb: i32) -> bool {
    let (mut rx, mut ry) = (state.statics.tile_range_x, state.statics.tile_range_y);
    if rx > 20 {
        rx = 20;
    }
    if ry > 20 {
        ry = 20;
    }
    rx += tb;
    ry += tb;
    let r = &state.record;
    let (px, py, w, h) = (r.position_x, r.position_y, r.width, r.height);
    let lx = (px / 16.0) as i32 - rx;
    let hx = (((px + w as f32) / 16.0) as f64).ceil() as i32 - 1 + rx;
    let ly = (py / 16.0) as i32 - ry;
    let hy = (((py + h as f32) / 16.0) as f64).ceil() as i32 - 1 + ry;
    !(x < lx || x > hx || y < ly || y > hy)
}

// ---------------------------------------------------------------------------------------------------------------------
// Tile-type facts and pure stages.

struct Facts {
    cache: [(i32, i32); FACTS_MAX],
    n: usize,
    missing: [i32; 7],
    m: usize,
}

impl Facts {
    fn load(state: &PlayerState) -> Self {
        let locals = state.locals;
        let n = (locals[0].max(0) as usize).min(FACTS_MAX);
        let mut cache = [(0, 0); FACTS_MAX];
        for (k, c) in cache.iter_mut().enumerate().take(n) {
            *c = (locals[1 + 2 * k], locals[2 + 2 * k]);
        }
        Self { cache, n, missing: [-1; 7], m: 0 }
    }

    fn bits(&mut self, t: i32) -> Option<i32> {
        if let Some(&(_, b)) = self.cache[..self.n].iter().find(|(ty, _)| *ty == t) {
            return Some(b);
        }
        if !self.missing[..self.m].contains(&t) && self.m < self.missing.len() {
            self.missing[self.m] = t;
            self.m += 1;
        }
        // Past 7 missing types the rest wait for the next round (the stage runs again after this batch).
        None
    }

    /// `Table[t]` for a fact table: a negative or out-of-range index throws in C# (an error); an unknown type answers
    /// `false` and is fetched before the stage is run again.
    fn get(&mut self, t: i32, bit: i32) -> Result<bool, i32> {
        if t < 0 {
            return Err(PLAYER_ERR_TABLE);
        }
        match self.bits(t) {
            Some(b) if b & U22_F_VALID == 0 => Err(PLAYER_ERR_TABLE),
            Some(b) => Ok(b & bit != 0),
            None => Ok(false),
        }
    }

    /// `t >= 0 && t < TileID.Count` (no throw).
    fn valid(&mut self, t: i32) -> bool {
        t >= 0 && self.bits(t).is_some_and(|b| b & U22_F_VALID != 0)
    }

    fn complete(&self) -> bool {
        self.m == 0
    }
}

/// Run a pure stage; when it met unknown tile types, ask for their facts and run it again at `phase` afterwards.
fn run_stage<T>(state: &mut PlayerState, phase: u16, stage: impl FnOnce(&PlayerState, &mut Facts) -> Result<T, i32>) -> Result<Result<T, PlayerCommand>, i32> {
    let mut facts = Facts::load(state);
    let result = stage(state, &mut facts);
    if facts.complete() {
        return Ok(Ok(result?));
    }
    if facts.n + facts.m > FACTS_MAX {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    let mut c = service(U22_TILE_FACTS);
    for k in 0..7 {
        let t = facts.missing[k];
        c.ints[1 + k] = t;
        state.extra[FACTS_PENDING + k] = t;
    }
    state.extra[FACTS_RESUME] = phase as i32;
    Ok(Err(yield_at(state, PHASE_FACTS, c)?))
}

macro_rules! stage {
    ($state:expr, $phase:expr, $body:expr) => {
        match run_stage($state, $phase, $body)? {
            Ok(v) => v,
            Err(c) => return Ok(c),
        }
    };
}

/// Store a tile-facts answer in the cache and go back to the stage that asked.
fn store_facts(state: &mut PlayerState, h: &PlayerHostResult) -> Result<(), i32> {
    let mut n = state.locals[0].max(0) as usize;
    let ints = h.ints;
    for (k, &bits) in ints.iter().enumerate().take(7) {
        let t = state.extra[FACTS_PENDING + k];
        if t < 0 {
            continue;
        }
        if n >= FACTS_MAX {
            return Err(PLAYER_ERR_BAD_STATE);
        }
        state.locals[1 + 2 * n] = t;
        state.locals[2 + 2 * n] = bits;
        n += 1;
    }
    state.locals[0] = n as i32;
    state.phase = u16::try_from(state.extra[FACTS_RESUME]).map_err(|_| PLAYER_ERR_BAD_STATE)?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------
// Command helpers.

fn svc(id: i32, args: &[i32]) -> PlayerCommand {
    let mut c = service(id);
    for (k, v) in args.iter().enumerate().take(7) {
        c.ints[1 + k] = *v;
    }
    c
}

/// `NetMessage.SendData(msg, -1, -1, null, number, number2, number3, number4)`.
fn net_send(msg: i32, number: i32, n2: f32, n3: f32, n4: f32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = msg;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c.floats[0] = n2;
    c.floats[1] = n3;
    c.floats[2] = n4;
    c
}

/// `WorldGen.KillTile(x, y)`.
fn kill_tile(x: i32, y: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_TILE_OP);
    c.ints[0] = 0;
    c.ints[1] = x;
    c.ints[2] = y;
    c
}

/// `NetMessage.SendTileSquare(-1, x, y)` (size 1).
fn send_tile_square(x: i32, y: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_TILE_OP);
    c.ints[0] = 2;
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = 1;
    c
}

/// `SoundEngine.PlaySound(type)` (x = y = -1, Style 1, volume 1, pitch 0).
fn sound(t: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
    c.ints[0] = t;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = 1;
    c.floats[0] = 1.0;
    c
}

fn call_try_painting(x: i32, y: i32, wall: bool, anim: bool) -> Result<PlayerCommand, i32> {
    OutWriter::call_entry(PLAYER_ENTRY_TRY_PAINTING).int(x).int(y).bool(wall).bool(anim).build()
}

fn call_set_defaults(row: i32, t: i32) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).int(row).int(t).build()
}

fn held(state: &PlayerState, ctx: &PlayerContext) -> Result<PlayerItemRow, i32> {
    ctx.item(held_row(state)).ok_or(PLAYER_ERR_TABLE)
}

fn target(state: &PlayerState) -> (i32, i32) {
    (state.statics.tile_target_x, state.statics.tile_target_y)
}

fn answer(h: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    h.ok_or(PLAYER_ERR_BAD_STATE)
}

/// `ItemTimeIsZero && itemAnimation > 0 && controlUseItem`.
fn using_now(r: &PlayerRecord) -> bool {
    item_time_is_zero(r) && r.item_animation > 0 && r.control_use_item != 0
}

/// `autoPaint && builderAccStatus[3] == 0`.
fn auto_paint(r: &PlayerRecord) -> bool {
    let b = r.builder_acc_status;
    r.auto_paint != 0 && b[3] == 0
}

/// `ApplyItemTime(inventory[selectedItem], multiplier)`.
fn apply_held_time(state: &mut PlayerState, ctx: &PlayerContext, multiplier: f32) -> Result<(), i32> {
    let item = held(state, ctx)?.record;
    apply_item_time_mult(&mut state.record, &item, multiplier);
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------
// 352 PlaceThing_Walls (39997) with PlaceThing_TryReplacingWalls (40217) and PlaceThing_Walls_FillEmptySpace (40033).

/// `Main.tile[x, y]` has neither a block nor a wall.
fn bare(x: i32, y: i32) -> Result<bool, i32> {
    let t = tile(x, y)?;
    Ok(!t.active() && t.wall == 0)
}

fn place_walls(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut host = host;
    for _ in 0..STEP_GUARD {
        let h = host.take();
        let (tx, ty) = target(state);
        match state.phase {
            0 => {
                let item = held(state, ctx)?.record;
                if item.create_wall < 0 || !in_interaction_range(state, tx, ty, item.tile_boost + state.record.block_range) {
                    return finish(state, done());
                }
                state.record.cursor_item_icon_enabled = 1;
                if !using_now(&state.record) || (bare(tx + 1, ty)? && bare(tx - 1, ty)? && bare(tx, ty + 1)? && bare(tx, ty - 1)?) || tile(tx, ty)?.wall as i32 == item.create_wall {
                    return finish(state, done());
                }
                let b = state.record.builder_acc_status;
                if b[10] == 0 {
                    // PlaceThing_TryReplacingWalls(canUse: true); PlaceThing_ValidWallForReplacement.
                    let r = &state.record;
                    if r.item_animation > 0 && item_time_is_zero(r) && r.control_use_item != 0 && {
                        let t = tile(tx, ty)?;
                        t.wall > 0 && t.wall != 350
                    } {
                        return yield_at(state, 1, svc(U22_REPLACE_WALL, &[tx, ty, item.create_wall as u16 as i32]));
                    }
                }
                state.phase = 10;
            }
            1 => {
                if answer(h)?.bool_value != 0 {
                    let ws = state.record.wall_speed;
                    apply_held_time(state, ctx, ws)?;
                    let wall = held(state, ctx)?.record.create_wall;
                    return yield_at(state, 2, net_send(17, 22, tx as f32, ty as f32, wall as f32));
                }
                state.phase = 10;
            }
            2 => {
                if auto_paint(&state.record) {
                    return yield_at(state, 3, call_try_painting(tx, ty, true, false)?);
                }
                return finish(state, done());
            }
            3 => return finish(state, done()),
            10 => {
                let wall = held(state, ctx)?.record.create_wall;
                return yield_at(state, 11, svc(U22_PLACE_WALL, &[tx, ty, wall]));
            }
            11 => {
                let wall = held(state, ctx)?.record.create_wall;
                if tile(tx, ty)?.wall as i32 != wall {
                    return finish(state, done());
                }
                let ws = state.record.wall_speed;
                apply_held_time(state, ctx, ws)?;
                if state.input.net_mode == 1 {
                    let wall = held(state, ctx)?.record.create_wall;
                    return yield_at(state, 12, net_send(17, 3, tx as f32, ty as f32, wall as f32));
                }
                state.phase = 12;
            }
            // PlaceThing_Walls_FillEmptySpace.
            12 => {
                let item = held(state, ctx)?.record;
                if item.stack <= 1 {
                    state.phase = 30;
                    continue;
                }
                state.scratch[0] = 0;
                state.scratch[1] = item.create_wall;
                state.phase = 21;
            }
            21 => {
                let i = state.scratch[0];
                if i >= 4 {
                    state.phase = 30;
                    continue;
                }
                let create_wall = state.scratch[1];
                let (mut num, mut num2) = (tx, ty);
                match i {
                    0 => num -= 1,
                    1 => num += 1,
                    2 => num2 -= 1,
                    _ => num2 += 1,
                }
                if tile(num, num2)?.wall != 0 {
                    state.scratch[0] += 1;
                    continue;
                }
                let mut num3 = 0;
                for j in 0..4 {
                    let (mut num4, mut num5) = (num, num2);
                    match j {
                        0 => num4 -= 1,
                        1 => num4 += 1,
                        2 => num5 -= 1,
                        _ => num5 += 1,
                    }
                    if tile(num4, num5)?.wall as i32 == create_wall {
                        num3 += 1;
                    }
                }
                if num3 != 4 {
                    state.scratch[0] += 1;
                    continue;
                }
                state.scratch[2] = num;
                state.scratch[3] = num2;
                return yield_at(state, 22, svc(U22_PLACE_WALL, &[num, num2, create_wall]));
            }
            22 => {
                let (num, num2, create_wall) = (state.scratch[2], state.scratch[3], state.scratch[1]);
                if tile(num, num2)?.wall as i32 != create_wall {
                    state.scratch[0] += 1;
                    state.phase = 21;
                    continue;
                }
                let row = held_row(state);
                let mut item = held(state, ctx)?.record;
                item.stack -= 1;
                set_item(state, ctx, row, item)?;
                if item.stack == 0 {
                    return yield_at(state, 23, call_set_defaults(row, 0)?);
                }
                state.phase = 23;
            }
            23 => {
                if state.input.net_mode == 1 {
                    let (num, num2, create_wall) = (state.scratch[2], state.scratch[3], state.scratch[1]);
                    return yield_at(state, 24, net_send(17, 3, num as f32, num2 as f32, create_wall as f32));
                }
                state.phase = 24;
            }
            24 => {
                if auto_paint(&state.record) {
                    let (num, num2) = (state.scratch[2], state.scratch[3]);
                    return yield_at(state, 25, call_try_painting(num, num2, true, false)?);
                }
                state.phase = 25;
            }
            25 => {
                state.scratch[0] += 1;
                state.phase = 21;
            }
            30 => {
                if auto_paint(&state.record) {
                    return yield_at(state, 31, call_try_painting(tx, ty, true, false)?);
                }
                return finish(state, done());
            }
            31 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

// ---------------------------------------------------------------------------------------------------------------------
// 353 PlaceThing_LockChest (42009).

fn lock_chest(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut host = host;
    for _ in 0..STEP_GUARD {
        let h = host.take();
        let (tx, ty) = target(state);
        match state.phase {
            0 => {
                let found = stage!(state, 0, |s: &PlayerState, f: &mut Facts| -> Result<Option<(i32, i32)>, i32> {
                    let t = tile(tx, ty)?;
                    let item = held(s, ctx)?.record;
                    if !t.active() || item.type_ != 5328 || !f.get(t.ty(), U22_F_CONTAINER)? || t.ty() == 88 || !in_interaction_range(s, tx, ty, item.tile_boost + s.record.block_range) || !using_now(&s.record) {
                        return Ok(None);
                    }
                    // Framing.GetTileSafely: the same (non-null) cell.
                    let num = t.frame_x as i32 / 36;
                    match t.ty() {
                        21 => {
                            if !matches!(num, 1 | 3 | 18 | 19 | 20 | 21 | 22 | 35 | 37 | 39) {
                                return Ok(None);
                            }
                        }
                        467 => {
                            if num != 12 {
                                return Ok(None);
                            }
                        }
                        _ => {}
                    }
                    if item.stack <= 0 {
                        return Ok(None);
                    }
                    let mut num2 = t.frame_x as i32 / 18;
                    while num2 > 1 {
                        num2 -= 2;
                    }
                    num2 = tx - num2;
                    let num3 = ty - t.frame_y as i32 / 18;
                    Ok(Some((num2, num3)))
                });
                let Some((num2, num3)) = found else { return finish(state, done()) };
                state.scratch[0] = num2;
                state.scratch[1] = num3;
                return yield_at(state, 1, svc(U22_CHEST_LOCK, &[num2, num3]));
            }
            1 => {
                if answer(h)?.bool_value == 0 {
                    return finish(state, done());
                }
                let row = held_row(state);
                let mut item = held(state, ctx)?.record;
                item.stack -= 1;
                set_item(state, ctx, row, item)?;
                if item.stack <= 0 {
                    return yield_at(state, 2, OutWriter::call(PLAYER_CALL_INVENTORY_NEW_ITEM).int(row).build()?);
                }
                state.phase = 2;
            }
            2 => {
                if state.input.net_mode == 1 {
                    let who = state.record.who_am_i;
                    return yield_at(state, 3, net_send(52, who, 3.0, state.scratch[0] as f32, state.scratch[1] as f32));
                }
                return finish(state, done());
            }
            3 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

// ---------------------------------------------------------------------------------------------------------------------
// 354 PlaceThing_ItemInExtractinator (42071) with TryGettingItemTraderFromBlock (42106); ExtractinatorUse and
// DropItemFromExtractinator are services.

fn item_in_extractinator(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut host = host;
    // scratch: 0 TakingItemStack, 1 GivingItemType, 2 GivingItemStack, 4 extractinator mode, 5 block type, 7 context;
    // scratch_f[0] the item-time multiplier.
    let out = |state: &mut PlayerState| -> Result<PlayerCommand, i32> {
        let context = state.scratch[7] != 0;
        finish(state, OutWriter::done().bool(context).build()?)
    };
    for _ in 0..STEP_GUARD {
        let h = host.take();
        let (tx, ty) = target(state);
        match state.phase {
            0 => {
                state.scratch[7] = ArgReader::args(state).bool()? as i32;
                let t = tile(tx, ty)?;
                let item = held(state, ctx)?.record;
                if !t.active() || !in_interaction_range(state, tx, ty, item.tile_boost + state.record.block_range) || !using_now(&state.record) {
                    return out(state);
                }
                let mut num = 1.0f32;
                if t.ty() == 642 {
                    num *= 0.33;
                }
                state.scratch_f[0] = num;
                state.scratch[5] = t.ty();
                // TryGettingItemTraderFromBlock: only the chlorophyte extractinator trades.
                if t.ty() == 642 {
                    return yield_at(state, 1, svc(U22_EXTRACTINATOR_TRADE, &[642]));
                }
                state.phase = 2;
            }
            1 => {
                let a = answer(h)?;
                if a.bool_value == 0 {
                    state.phase = 2;
                    continue;
                }
                let ints = a.ints;
                state.scratch[0] = ints[0];
                state.scratch[1] = ints[1];
                state.scratch[2] = ints[2];
                return yield_at(state, 3, sound(7));
            }
            3 => {
                let num = state.scratch_f[0];
                apply_held_time(state, ctx, num)?;
                state.scratch[7] = 1;
                let row = held_row(state);
                let mut item = held(state, ctx)?.record;
                item.stack -= state.scratch[0];
                set_item(state, ctx, row, item)?;
                if item.stack <= 0 {
                    return yield_at(state, 4, OutWriter::call(PLAYER_CALL_ITEM_TURN_TO_AIR).int(row).build()?);
                }
                state.phase = 4;
            }
            4 => return yield_at(state, 5, svc(U22_EXTRACTINATOR_DROP, &[state.scratch[1], state.scratch[2]])),
            5 => return out(state),
            2 => {
                let row = held(state, ctx)?;
                let block = state.scratch[5];
                if row.extractinator_mode >= 0 && (block == 219 || block == 642) {
                    let num = state.scratch_f[0];
                    apply_held_time(state, ctx, num)?;
                    state.scratch[4] = row.extractinator_mode;
                    return yield_at(state, 6, sound(7));
                }
                return out(state);
            }
            6 => return yield_at(state, 7, svc(U22_EXTRACTINATOR_USE, &[state.scratch[4], state.scratch[5]])),
            7 => return out(state),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

// ---------------------------------------------------------------------------------------------------------------------
// 355 PlaceThing_XMasTreeTops (42116).

fn xmas_tree_tops(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let (tx, ty) = target(state);
    match state.phase {
        0 => {
            let item = held(state, ctx)?.record;
            let t = item.type_;
            if t < 1874 || t > 1905 {
                return finish(state, done());
            }
            let tl = tile(tx, ty)?;
            if !tl.active() || tl.ty() != 171 || !in_interaction_range(state, tx, ty, item.tile_boost + state.record.block_range) || !using_now(&state.record) {
                return finish(state, done());
            }
            let (obj, style) = if (1874..=1877).contains(&t) {
                (0, t - 1873)
            } else if (1878..=1883).contains(&t) {
                (1, t - 1877)
            } else if (1884..=1894).contains(&t) {
                (2, t - 1883)
            } else {
                (3, t - 1894)
            };
            state.scratch[0] = obj;
            state.scratch[1] = style;
            yield_at(state, 1, svc(U22_XMAS_CHECK_DROP, &[tx, ty, obj]))
        }
        1 => {
            if answer(host)?.int_value == state.scratch[1] {
                return finish(state, done());
            }
            let item = held(state, ctx)?.record;
            apply_item_time(&mut state.record, &item);
            yield_at(state, 2, svc(U22_XMAS_DROP, &[tx, ty, state.scratch[0]]))
        }
        2 => yield_at(state, 3, svc(U22_XMAS_SET, &[tx, ty, state.scratch[0], state.scratch[1]])),
        3 => {
            let tl = tile(tx, ty)?;
            let (mut num, mut num2) = (tx, ty);
            if tl.frame_x < 10 {
                num -= tl.frame_x as i32;
                num2 -= tl.frame_y as i32;
            }
            yield_at(state, 4, send_tile_square(num, num2))
        }
        4 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 356 PlaceThing_CannonBall (42201).

fn cannon_ball(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let _ = host;
    match state.phase {
        0 => {
            let row = held(state, ctx)?;
            let (tx, ty) = target(state);
            if row.set(PLAYER_ITEM_SET_TORCHES) && in_interaction_range(state, tx, ty, row.record.tile_boost + state.record.block_range) {
                let t = tile(tx, ty)?;
                if t.active() && t.ty() == 209 && (t.frame_x as i32) / 72 < 3 {
                    return yield_at(state, 1, OutWriter::call_entry(PLAYER_ENTRY_SHOOT_FROM_CANNON).int(tx).int(ty).build()?);
                }
            }
            finish(state, done())
        }
        1 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 357 PlaceThing_PaintScraper (42215) with _TryScraping (42277) and _LongMoss (42229).

fn paint_scraper(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let mut host = host;
    for _ in 0..STEP_GUARD {
        let h = host.take();
        // scratch: 0 x, 1 y, 2 frameX.
        let (x, y) = (state.scratch[0], state.scratch[1]);
        match state.phase {
            0 => {
                let row = held(state, ctx)?;
                let (tx, ty) = target(state);
                if !(row.set(PLAYER_ITEM_SET_IS_PAINT_SCRAPER) && in_interaction_range(state, tx, ty, row.record.tile_boost + state.record.block_range)) {
                    return finish(state, done());
                }
                state.scratch[0] = tx;
                state.scratch[1] = ty;
                let Some(t) = tile_opt(tx, ty)? else { return finish(state, done()) };
                // PlaceThing_PaintScraper_TryScraping.
                let wall_paint = t.wall > 0 && (t.wall_color() > 0 || t.invisible_wall() || t.fullbright_wall());
                let block_paint = t.active() && (t.color() > 0 || t.invisible_block() || t.fullbright_block());
                if !wall_paint && !block_paint {
                    state.phase = 10;
                    continue;
                }
                state.record.cursor_item_icon_enabled = 1;
                if using_now(&state.record) {
                    return yield_at(state, 1, svc(U22_PAINT_TILE, &[tx, ty, 0]));
                }
                state.phase = 10;
            }
            1 | 2 | 3 | 4 => {
                let ok = answer(h)?.bool_value != 0;
                let phase = state.phase;
                if ok {
                    let m = if phase <= 2 { state.record.tile_speed } else { state.record.wall_speed };
                    apply_held_time(state, ctx, m)?;
                    state.phase = 10;
                    continue;
                }
                match phase {
                    1 => return yield_at(state, 2, svc(U22_PAINT_COAT_TILE, &[x, y, 0])),
                    2 => return yield_at(state, 3, svc(U22_PAINT_WALL, &[x, y, 0])),
                    3 => return yield_at(state, 4, svc(U22_PAINT_COAT_WALL, &[x, y, 0])),
                    _ => state.phase = 10,
                }
            }
            // PlaceThing_PaintScraper_LongMoss.
            10 => {
                let t = tile(x, y)?;
                if t.ty() != 184 {
                    return finish(state, done());
                }
                state.record.cursor_item_icon_enabled = 1;
                if !using_now(&state.record) {
                    return finish(state, done());
                }
                state.scratch[2] = t.frame_x as i32;
                return yield_at(state, 11, kill_tile(x, y));
            }
            11 => {
                if tile(x, y)?.active() {
                    return finish(state, done());
                }
                let item = held(state, ctx)?.record;
                apply_item_time(&mut state.record, &item);
                if state.input.net_mode == 1 {
                    return yield_at(state, 12, net_send(17, 0, x as f32, y as f32, 0.0));
                }
                state.phase = 12;
            }
            12 => {
                if rng.next_max(9).map_err(|_| PLAYER_ERR_RNG)? == 0 {
                    let frame_x = state.scratch[2];
                    let t = match frame_x / 22 {
                        6 => 4377,
                        7 => 4378,
                        8 => 4389,
                        9 => 5127,
                        10 => 5128,
                        _ => 4349 + frame_x / 22,
                    };
                    return yield_at(state, 13, svc(U22_LONG_MOSS_DROP, &[x, y, t]));
                }
                return finish(state, done());
            }
            13 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

// ---------------------------------------------------------------------------------------------------------------------
// 358 PlaceThing_PaintRoller (42298) and 359 PlaceThing_Paintbrush (42316).

fn paint_roller(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, brush: bool) -> Result<PlayerCommand, i32> {
    let _ = host;
    match state.phase {
        0 => {
            let item = held(state, ctx)?.record;
            let (a, b) = if brush { (1071, 1543) } else { (1072, 1544) };
            let (tx, ty) = target(state);
            if (item.type_ != a && item.type_ != b) || !in_interaction_range(state, tx, ty, item.tile_boost + state.record.block_range) {
                return finish(state, done());
            }
            let Some(t) = tile_opt(tx, ty)? else { return finish(state, done()) };
            let hit = if brush { t.active() } else { t.wall > 0 };
            if hit {
                state.record.cursor_item_icon_enabled = 1;
                if using_now(&state.record) {
                    return yield_at(state, 1, call_try_painting(tx, ty, !brush, true)?);
                }
            }
            finish(state, done())
        }
        1 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 365 TryPainting (42353) with FindPaintOrCoating (42334), ApplyCoating (42369) and ApplyPaint (42401).

/// `FindPaintOrCoating()`: the row of the first paint or coating with a stack (54..58 first), or `None`.
fn find_paint_or_coating(ctx: &PlayerContext) -> Result<Option<i32>, i32> {
    for i in (54..58).chain(0..58) {
        let it = ctx.item_record(i).ok_or(PLAYER_ERR_TABLE)?;
        if it.stack > 0 && (it.paint > 0 || it.paint_coating > 0) {
            return Ok(Some(i));
        }
    }
    Ok(None)
}

fn try_painting(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut host = host;
    let mut a = ArgReader::args(state);
    let (x, y, wall, anim) = (a.int()?, a.int()?, a.bool()?, a.bool()?);
    for _ in 0..STEP_GUARD {
        let h = host.take();
        // scratch[0] = the paint item's row.
        let row = state.scratch[0];
        match state.phase {
            0 => {
                let Some(r) = find_paint_or_coating(ctx)? else { return finish(state, done()) };
                state.scratch[0] = r;
                let item = ctx.item_record(r).ok_or(PLAYER_ERR_TABLE)?;
                if item.paint_coating != 0 {
                    let id = if wall { U22_PAINT_COAT_WALL } else { U22_PAINT_COAT_TILE };
                    return yield_at(state, 1, svc(id, &[x, y, item.paint_coating as i32]));
                }
                state.phase = 3;
            }
            1 | 4 => {
                let next = state.phase + 1;
                if answer(h)?.bool_value == 0 {
                    if state.phase == 1 {
                        state.phase = 3;
                        continue;
                    }
                    return finish(state, done());
                }
                let mut item = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
                item.stack -= 1;
                set_item(state, ctx, row, item)?;
                if item.stack <= 0 {
                    return yield_at(state, next, call_set_defaults(row, 0)?);
                }
                state.phase = next;
            }
            2 | 5 => {
                if anim {
                    let m = if wall { state.record.wall_speed } else { state.record.tile_speed };
                    apply_held_time(state, ctx, m)?;
                }
                if state.phase == 5 {
                    return finish(state, done());
                }
                state.phase = 3;
            }
            3 => {
                let item = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
                if item.paint == 0 {
                    return finish(state, done());
                }
                let paint = item.paint;
                let t = tile(x, y)?;
                if wall {
                    if t.wall_color() != paint {
                        return yield_at(state, 4, svc(U22_PAINT_WALL, &[x, y, paint as i32]));
                    }
                } else if t.color() != paint {
                    return yield_at(state, 4, svc(U22_PAINT_TILE, &[x, y, paint as i32]));
                }
                return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

// ---------------------------------------------------------------------------------------------------------------------
// 366 ShootFromCannon (42433).

fn shoot_from_cannon(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut host = host;
    let mut a = ArgReader::args(state);
    let (x, y) = (a.int()?, a.int()?);
    for _ in 0..STEP_GUARD {
        let h = host.take();
        match state.phase {
            0 => {
                if state.record.cannon_cooldown > 0 {
                    return finish(state, done());
                }
                let num2 = tile(x, y)?.frame_x as i32 / 72;
                let _ = held(state, ctx)?.record.type_;
                let num = num2 + 1;
                state.scratch[0] = num;
                if num <= 0 {
                    return finish(state, done());
                }
                if num == 2 {
                    return yield_at(state, 1, svc(U22_BUNNY_CANNON_CAN_FIRE, &[]));
                }
                state.phase = 2;
            }
            1 => {
                if answer(h)?.bool_value == 0 {
                    return finish(state, done());
                }
                state.phase = 2;
            }
            2 => {
                let num = state.scratch[0];
                state.record.cursor_item_icon_enabled = 1;
                if !using_now(&state.record) {
                    return finish(state, done());
                }
                let t = tile(x, y)?;
                let mut num3 = t.frame_x as i32 / 18;
                let mut num5 = 0;
                while num3 >= 4 {
                    num3 -= 4;
                }
                num3 = x - num3;
                let mut num6 = t.frame_y as i32 / 18;
                while num6 >= 3 {
                    num5 += 1;
                    num6 -= 3;
                }
                num6 = y - num6;
                state.record.cannon_cooldown = 20;
                let damage = match num {
                    1 => 300,
                    2 => 350,
                    _ => 0,
                };
                let mut c = svc(U22_SHOOT_FROM_CANNON, &[num3, num6, num5, num, damage, state.input.my_player, 0]);
                c.floats[0] = 8.0;
                return yield_at(state, 3, c);
            }
            3 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

// ---------------------------------------------------------------------------------------------------------------------
// 360 PlaceThing_Tiles_BlockPlacementForAssortedThings (41442).

/// The `if .. else if` chain up to the torch branch's slope fix: (staff bonus set, canPlace, torch attach pending,
/// the tile to slope).
struct Head {
    staff_set: bool,
    can_place: bool,
    torch: bool,
    slope: Option<(i32, i32)>,
}

fn block_head(s: &PlayerState, ctx: &PlayerContext, f: &mut Facts) -> Result<Head, i32> {
    let held_item = held(s, ctx)?.record;
    let staff_set = held_item.type_ == 213 || held_item.type_ == 5295;
    let flag = staff_set || s.record.staff_of_regrowth_bonus != 0;
    let mut can = s.args.ints[0] != 0;
    let (tx, ty) = target(s);
    let ct = held_item.create_tile;
    let mut head = Head { staff_set, can_place: can, torch: false, slope: None };
    if flag {
        let t = tile(tx, ty)?;
        if t.ty() == 0 || t.ty() == 1 || t.ty() == 38 {
            can = true;
        }
    } else if ct == 2 || ct == 109 {
        let t = tile(tx, ty)?;
        if t.nactive() && t.ty() == 0 {
            can = true;
        }
    } else if ct >= 0 && f.get(ct, U22_F_MOSS)? {
        let t = tile(tx, ty)?;
        if t.nactive() && (t.ty() == 1 || t.ty() == 38) {
            can = true;
        }
    } else if ct == 23 || ct == 199 {
        let t = tile(tx, ty)?;
        if t.nactive() && (t.ty() == 0 || t.ty() == 59) {
            can = true;
        }
    } else if ct == 227 {
        can = true;
    } else if f.get(ct, U22_F_DRIP)? {
        let t = tile(tx, ty - 1)?;
        if t.nactive() && solid(t.ty())? && !rule(Rule::SolidTop, t.ty())? {
            can = true;
        }
    } else if ct == 60 || ct == 70 || ct == 661 || ct == 662 {
        let t = tile(tx, ty)?;
        if t.nactive() && t.ty() == 59 {
            can = true;
        }
    } else if ct == 633 {
        let t = tile(tx, ty)?;
        if t.nactive() && t.ty() == 57 {
            can = true;
        }
    } else if f.get(ct, U22_F_TORCH)? || ct == 136 {
        if tile(tx, ty)?.wall > 0 {
            can = true;
        } else {
            head.torch = true;
            if !solid_tile_no_attach(tx, ty + 1)? && !solid_tile_no_attach(tx - 1, ty)? && !solid_tile_no_attach(tx + 1, ty)? {
                let sloped = |x: i32, y: i32| -> Result<bool, i32> {
                    let t = tile(x, y)?;
                    Ok(t.half_brick() || t.slope() != 0)
                };
                if !solid_tile_no_attach(tx, ty + 1)? && sloped(tx, ty + 1)? {
                    if !platforms(tile(tx, ty + 1)?.ty())? {
                        head.slope = Some((tx, ty + 1));
                    }
                } else if !solid_tile_no_attach(tx, ty + 1)? && !solid_tile_no_attach(tx - 1, ty)? && sloped(tx - 1, ty)? {
                    if !platforms(tile(tx - 1, ty)?.ty())? {
                        head.slope = Some((tx - 1, ty));
                    }
                } else if !solid_tile_no_attach(tx, ty + 1)? && !solid_tile_no_attach(tx + 1, ty)? && sloped(tx + 1, ty)? && !platforms(tile(tx + 1, ty)?.ty())? {
                    head.slope = Some((tx + 1, ty));
                }
            }
        }
    } else if matches!(ct, 78 | 98 | 100 | 173 | 174 | 324) {
        let t = tile(tx, ty + 1)?;
        if t.nactive() && (solid(t.ty())? || f.get(t.ty(), U22_F_TABLE)?) {
            can = true;
        }
    } else if ct == 419 {
        let t = tile(tx, ty + 1)?;
        if t.active() && (t.ty() == 419 || (held_item.place_style != 2 && t.ty() == 420)) {
            can = true;
        }
    } else if matches!(ct, 13 | 29 | 33 | 49 | 50 | 103) {
        let t = tile(tx, ty + 1)?;
        if t.nactive() && f.get(t.ty(), U22_F_TABLE)? {
            can = true;
        }
    } else if ct == 275 || ct == 276 || ct == 277 {
        can = true;
    } else if matches!(ct, 51 | 697 | 330 | 331 | 332 | 333 | 336 | 340 | 342 | 341 | 343 | 344 | 379 | 351) {
        let any = |x: i32, y: i32| -> Result<bool, i32> {
            let t = tile(x, y)?;
            Ok(t.active() || t.wall > 0)
        };
        if any(tx + 1, ty)? || any(tx - 1, ty)? || any(tx, ty + 1)? || any(tx, ty - 1)? {
            can = true;
        }
    } else if ct == 314 {
        for i in tx - 1..=tx + 1 {
            for j in ty - 1..=ty + 1 {
                let t = tile(i, j)?;
                if t.active() || t.wall > 0 {
                    can = true;
                    break;
                }
            }
        }
    } else {
        let tile3 = tile(tx - 1, ty)?;
        let tile4 = tile(tx + 1, ty)?;
        let tile5 = tile(tx, ty - 1)?;
        let tile6 = tile(tx, ty + 1)?;
        if holds_attachment(f, &tile4)? || tile4.wall > 0 || holds_attachment(f, &tile3)? || tile3.wall > 0 || holds_attachment(f, &tile6)? || tile6.wall > 0 || holds_attachment(f, &tile5)? || tile5.wall > 0 {
            can = true;
        } else if tile(tx, ty)?.wall > 0 {
            can = true;
        }
    }
    head.can_place = can;
    Ok(head)
}

/// `WorldGen.IsTreeType(t)`: `t >= 0 && TileID.Sets.IsATreeTrunk[t]`.
fn is_tree(f: &mut Facts, t: i32) -> Result<bool, i32> {
    if t >= 0 { f.get(t, U22_F_TREE) } else { Ok(false) }
}

/// Holds a rope or a torch from the side: `active && (tileSolid || IsBeam || tileRope || type == 314)`.
fn holds_attachment(f: &mut Facts, t: &Tl) -> Result<bool, i32> {
    Ok(t.active() && (solid(t.ty())? || f.get(t.ty(), U22_F_BEAM)? || f.get(t.ty(), U22_F_ROPE)? || t.ty() == 314))
}

/// The torch branch after the slope fix: whether a neighbour holds the torch.
fn torch_attach(s: &PlayerState, f: &mut Facts, can: bool) -> Result<bool, i32> {
    let (tx, ty) = target(s);
    let mut can = can;
    let mut num3 = tile(tx, ty + 1)?.ty();
    if tile(tx, ty)?.half_brick() {
        num3 = -1;
    }
    let mut num4 = tile(tx - 1, ty)?.ty();
    let mut num5 = tile(tx + 1, ty)?.ty();
    let mut tree = tile(tx - 1, ty - 1)?.ty();
    let mut tree2 = tile(tx + 1, ty - 1)?.ty();
    let mut tree3 = tile(tx - 1, ty - 1)?.ty();
    let mut tree4 = tile(tx + 1, ty + 1)?.ty();
    if !tile(tx, ty + 1)?.nactive() {
        num3 = -1;
    }
    if !tile(tx - 1, ty)?.nactive() {
        num4 = -1;
    }
    if !tile(tx + 1, ty)?.nactive() {
        num5 = -1;
    }
    if !tile(tx - 1, ty - 1)?.nactive() {
        tree = -1;
    }
    if !tile(tx + 1, ty - 1)?.nactive() {
        tree2 = -1;
    }
    if !tile(tx - 1, ty + 1)?.nactive() {
        tree3 = -1;
    }
    if !tile(tx + 1, ty + 1)?.nactive() {
        tree4 = -1;
    }
    if num3 >= 0 && solid(num3)? && (!rule(Rule::NoAttach, num3)? || (num3 >= 0 && platforms(num3)?)) {
        can = true;
    } else if (num4 >= 0 && solid(num4)? && !rule(Rule::NoAttach, num4)?) || (is_tree(f, num4)? && is_tree(f, tree)? && is_tree(f, tree3)?) || (num4 >= 0 && f.get(num4, U22_F_BEAM)?) {
        can = true;
    } else if (num5 >= 0 && solid(num5)? && !rule(Rule::NoAttach, num5)?) || (is_tree(f, num5)? && is_tree(f, tree2)? && is_tree(f, tree4)?) || (num5 >= 0 && f.get(num5, U22_F_BEAM)?) {
        can = true;
    }
    Ok(can)
}

/// After the herb harvest: whether a cut/breakable/drip tile in the way is killed (`Some(flag7 needed)` ..).
enum InTheWay {
    /// No breakable tile in the way (or it is the same type): canPlace as given.
    Pass(bool),
    /// `flag7` needs `WorldGen.IsHarvestableHerbWithSeed(type, style, y)`.
    AskHerb(i32, i32),
    /// `flag7` is false.
    Decide,
}

fn block_placement(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut host = host;
    // scratch: 0 canPlace, 1 flag (staff bonus), 2 killed herb type, 3 herb style, 4 flag7, 5/6 slope tile.
    for _ in 0..STEP_GUARD {
        let h = host.take();
        let (tx, ty) = target(state);
        let net = state.input.net_mode;
        match state.phase {
            0 => {
                let head = stage!(state, 0, |s: &PlayerState, f: &mut Facts| block_head(s, ctx, f));
                if head.staff_set {
                    state.record.staff_of_regrowth_bonus = 1;
                }
                state.scratch[0] = head.can_place as i32;
                state.scratch[1] = (state.record.staff_of_regrowth_bonus != 0) as i32;
                if let Some((sx, sy)) = head.slope {
                    state.scratch[5] = sx;
                    state.scratch[6] = sy;
                    return yield_at(state, 1, svc(U22_SLOPE_TILE, &[sx, sy]));
                }
                state.phase = if head.torch { 2 } else { 3 };
            }
            1 => {
                if net == 1 {
                    return yield_at(state, 2, net_send(17, 14, state.scratch[5] as f32, state.scratch[6] as f32, 0.0));
                }
                state.phase = 2;
            }
            2 => {
                let can = state.scratch[0] != 0;
                let can = stage!(state, 2, |s: &PlayerState, f: &mut Facts| torch_attach(s, f, can));
                state.scratch[0] = can as i32;
                state.phase = 3;
            }
            3 => {
                if state.scratch[1] != 0 && tile(tx, ty)?.active() {
                    let t = tile(tx, ty)?;
                    if t.ty() == 3 || t.ty() == 73 || t.ty() == 84 {
                        state.scratch[2] = t.ty();
                        state.scratch[3] = t.frame_x as i32 / 18;
                        return yield_at(state, 4, kill_tile(tx, ty));
                    } else if t.ty() == 83 {
                        let num8 = t.frame_x as i32 / 18;
                        state.scratch[3] = num8;
                        return yield_at(state, 6, svc(U22_ALCH_HARVESTABLE, &[num8, ty]));
                    }
                }
                state.phase = 10;
            }
            4 => {
                if !tile(tx, ty)?.active() {
                    if net == 1 {
                        return yield_at(state, 5, net_send(17, 0, tx as f32, ty as f32, 0.0));
                    }
                    state.phase = 5;
                    continue;
                }
                state.phase = 10;
            }
            5 => {
                if state.scratch[2] == 84 {
                    return yield_at(state, 10, OutWriter::call_entry(PLAYER_ENTRY_TRY_REPLANTING_HERBS).int(state.scratch[3]).build()?);
                }
                state.phase = 10;
            }
            6 => {
                if answer(h)?.bool_value != 0 {
                    return yield_at(state, 7, kill_tile(tx, ty));
                }
                state.phase = 10;
            }
            7 => return yield_at(state, 8, net_send(17, 0, tx as f32, ty as f32, 0.0)),
            8 => return yield_at(state, 10, OutWriter::call_entry(PLAYER_ENTRY_TRY_REPLANTING_HERBS).int(state.scratch[3]).build()?),
            10 => {
                let (flag, can) = (state.scratch[1] != 0, state.scratch[0] != 0);
                let way = stage!(state, 10, |s: &PlayerState, f: &mut Facts| -> Result<(bool, InTheWay), i32> {
                    let ct = held(s, ctx)?.record.create_tile;
                    let mut can = can;
                    if f.get(ct, U22_F_ALCH)? {
                        can = true;
                    }
                    let flag2 = !(flag && !can);
                    if flag2 && {
                        let t = tile(tx, ty)?;
                        t.active() && (f.get(t.ty(), U22_F_CUT)? || f.get(t.ty(), U22_F_BREAKABLE)? || f.get(t.ty(), U22_F_DRIP)?)
                    } {
                        let t = tile(tx, ty)?;
                        if t.ty() != ct {
                            if f.get(t.ty(), U22_F_ALCH)? {
                                return Ok((can, InTheWay::AskHerb(t.ty(), t.frame_x as i32 / 18)));
                            }
                            return Ok((can, InTheWay::Decide));
                        }
                        return Ok((can, InTheWay::Pass(false)));
                    }
                    Ok((can, InTheWay::Pass(can)))
                });
                let (can, way) = way;
                state.scratch[0] = can as i32;
                match way {
                    InTheWay::Pass(c) => {
                        state.scratch[0] = c as i32;
                        state.phase = 14;
                    }
                    InTheWay::AskHerb(t, style) => return yield_at(state, 11, svc(U22_HERB_WITH_SEED, &[t, style, ty])),
                    InTheWay::Decide => {
                        state.scratch[4] = 0;
                        state.phase = 12;
                    }
                }
            }
            11 => {
                state.scratch[4] = (answer(h)?.bool_value != 0) as i32;
                state.phase = 12;
            }
            12 => {
                let flag7 = state.scratch[4] != 0;
                let kill = stage!(state, 12, |s: &PlayerState, f: &mut Facts| -> Result<bool, i32> {
                    let ct = held(s, ctx)?.record.create_tile;
                    let t = tile(tx, ty)?;
                    let below = tile(tx, ty + 1)?.ty();
                    let num9 = below != 78 && below != 380 && below != 579;
                    let flag3 = t.ty() == 3 || t.ty() == 73;
                    let flag4 = f.get(t.ty(), U22_F_VINE)?;
                    let flag5 = f.get(t.ty(), U22_F_DRIP)?;
                    let flag6 = t.ty() == 165;
                    let flag8 = f.get(ct, U22_F_ALCH)?;
                    Ok(num9 || ((flag3 | flag4 | flag5 | flag6 | flag7) & flag8))
                });
                if kill {
                    return yield_at(state, 13, kill_tile(tx, ty));
                }
                state.scratch[0] = 0;
                state.phase = 14;
            }
            13 => {
                if !tile(tx, ty)?.active() && net == 1 {
                    return yield_at(state, 14, net_send(17, 0, tx as f32, ty as f32, 0.0));
                }
                state.phase = 14;
            }
            14 => {
                let ct = held(state, ctx)?.record.create_tile;
                let mut can = state.scratch[0] != 0;
                if !can && ct >= 0 && platforms(ct)? {
                    for k in tx - 1..=tx + 1 {
                        for l in ty - 1..=ty + 1 {
                            if tile(k, l)?.active() {
                                can = true;
                                break;
                            }
                        }
                    }
                }
                state.scratch[0] = can as i32;
                if ct == 3 {
                    let fit = is_fit_to_place_flower_in(&state.input, tx, ty, 3)?;
                    state.scratch[0] = fit as i32;
                    if fit {
                        return yield_at(state, 16, kill_tile(tx, ty));
                    }
                }
                state.phase = 17;
            }
            16 => {
                if net == 1 && !tile(tx, ty)?.active() {
                    return yield_at(state, 17, net_send(17, 0, tx as f32, ty as f32, 0.0));
                }
                state.phase = 17;
            }
            17 => {
                state.record.staff_of_regrowth_bonus = 0;
                let can = state.scratch[0] != 0;
                return finish(state, OutWriter::done().bool(can).build()?);
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

// ---------------------------------------------------------------------------------------------------------------------
// 361 PlaceThing_Tiles_CheckRopeUsability (41912).

enum RopeOut {
    /// Return `canUse`, moving `tileTargetY` when given.
    Done(bool, Option<i32>),
    /// The next cell is not loaded: `SendData(159, ..)` when the use button is held, then return false.
    Unloaded(i32, i32),
}

fn check_rope_usability(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let _ = host;
    match state.phase {
        0 => {
            let can = ArgReader::args(state).bool()?;
            let out = stage!(state, 0, |s: &PlayerState, f: &mut Facts| -> Result<RopeOut, i32> {
                let num = 5;
                let ct = held(s, ctx)?.record.create_tile;
                let (tx, ty) = target(s);
                if f.get(ct, U22_F_ROPE)? && can && {
                    let t = tile(tx, ty)?;
                    t.active() && f.get(t.ty(), U22_F_ROPE)?
                } {
                    let mut num2 = 0;
                    let mut num3 = ty;
                    let num4 = tx;
                    let flag = ct == 214;
                    loop {
                        let c = tile(num4, num3)?;
                        let holds = c.active()
                            && (f.get(c.ty(), U22_F_ROPE)? || c.ty() == 314 || platforms(c.ty())? || c.ty() == 380)
                            && num3 < s.input.max_tiles_y - 5
                            && (flag || !tile(num4, num3 + 1)?.lava());
                        if !holds {
                            break;
                        }
                        if c.ty() == 314 || platforms(c.ty())? || c.ty() == 380 {
                            num2 += 1;
                            if num2 > num {
                                break;
                            }
                        } else {
                            num2 = 0;
                        }
                        num3 += 1;
                        if !is_tile_loaded(&s.input, num4, num3 + 1)? {
                            if s.record.control_use_item != 0 {
                                return Ok(RopeOut::Unloaded(num4 / 200, (num3 + 1) / 150));
                            }
                            return Ok(RopeOut::Done(false, None));
                        }
                    }
                    let t = tile(num4, num3)?;
                    if !t.active() || (f.valid(t.ty()) && (f.get(t.ty(), U22_F_CUT)? || f.get(t.ty(), U22_F_BREAKABLE)?)) {
                        return Ok(RopeOut::Done(can, Some(num3)));
                    }
                }
                Ok(RopeOut::Done(can, None))
            });
            match out {
                RopeOut::Done(value, new_y) => {
                    if let Some(y) = new_y {
                        state.statics.tile_target_y = y;
                    }
                    finish(state, OutWriter::done().bool(value).build()?)
                }
                RopeOut::Unloaded(a, b) => yield_at(state, 1, net_send(159, a, b as f32, 0.0, 0.0)),
            }
        }
        1 => finish(state, OutWriter::done().bool(false).build()?),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 362 PlaceThing_Tiles_CheckWandUsability (41981), 363 _CheckFlexibleWand (41954), 364 _CheckGamepadTorchUsability
// (41999).

fn check_wand_usability(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut can = ArgReader::args(state).bool()?;
    let item = held(state, ctx)?.record;
    if item.tile_wand > 0 {
        let tile_wand = item.tile_wand;
        can = false;
        for i in 0..58 {
            let it = ctx.item_record(i).ok_or(PLAYER_ERR_TABLE)?;
            if tile_wand == it.type_ && it.stack > 0 {
                can = true;
                break;
            }
        }
    }
    finish(state, OutWriter::done().bool(can).build()?)
}

fn check_flexible_wand(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let can = ArgReader::args(state).bool()?;
            if !held(state, ctx)?.set(PLAYER_ITEM_SET_FLEXIBLE_WAND) {
                return finish(state, OutWriter::done().bool(can).build()?);
            }
            yield_at(state, 1, svc(U22_FLEXIBLE_WAND, &[]))
        }
        1 => {
            let a = answer(host)?;
            let value = if a.int_value < 0 { ArgReader::args(state).bool()? } else { a.int_value != 0 };
            finish(state, OutWriter::done().bool(value).build()?)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn check_gamepad_torch(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut host = host;
    for _ in 0..STEP_GUARD {
        let h = host.take();
        match state.phase {
            0 => return yield_at(state, 1, svc(U22_INPUT_FACTS, &[])),
            1 => {
                state.scratch[0] = answer(h)?.int_value;
                state.phase = 2;
            }
            2 => {
                let bits = state.scratch[0];
                let can = stage!(state, 2, |s: &PlayerState, f: &mut Facts| -> Result<bool, i32> {
                    let mut can = ArgReader::args(s).bool()?;
                    let ct = held(s, ctx)?.record.create_tile;
                    if bits & 1 != 0 && ct >= 0 && f.get(ct, U22_F_TORCH)? && bits & 2 != 0 && bits & 4 == 0 {
                        can = false;
                    }
                    Ok(can)
                });
                return finish(state, OutWriter::done().bool(can).build()?);
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
    Err(PLAYER_ERR_BAD_STATE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, tables_empty};
    use crate::tile_grid::TileRecord;

    /// Start an item entry with statics (the tile target) of our own.
    fn start(entry: i32, args: PlayerCommand, record: PlayerRecord, statics: PlayerStatics, input: PlayerWorldInput, items: &mut [PlayerItemRow]) -> (i32, Box<PlayerState>, PlayerCommand) {
        let (ps, ns, js) = tables_empty();
        let rng = PlayerRng::from_rng(&UnifiedRandom::new(5));
        let mut state = Box::new(PlayerState::default());
        let mut command = PlayerCommand::default();
        let args = PlayerCommand { kind: entry as u16, ..args };
        let facts = PlayerFacts::default();
        let status = trs_player_update_start(&args, &record, &facts, &statics, &input, &rng, ps.as_ptr(), 255, ns.as_ptr(), 200, js.as_ptr(), 1000, items.as_mut_ptr(), PLAYER_ITEM_ROWS as i32, &mut *state, &mut command);
        (status, state, command)
    }

    fn host_bool(b: bool) -> PlayerHostResult {
        PlayerHostResult { bool_value: b as u8, ..PlayerHostResult::default() }
    }

    fn statics_at(x: i32, y: i32) -> PlayerStatics {
        PlayerStatics { tile_target_x: x, tile_target_y: y, tile_range_x: 5, tile_range_y: 4, ..PlayerStatics::default() }
    }

    /// A player standing on tile (10, 10), using an item.
    fn user() -> PlayerRecord {
        PlayerRecord { position_x: 160.0, position_y: 160.0, width: 20, height: 42, item_animation: 5, control_use_item: 1, wall_speed: 1.0, tile_speed: 1.0, ..PlayerRecord::default() }
    }

    fn input() -> PlayerWorldInput {
        PlayerWorldInput { max_tiles_x: 32, max_tiles_y: 32, ..PlayerWorldInput::default() }
    }

    #[test]
    fn wand_and_flexible_wand_checks() {
        let mut items = item_table();
        items[0].record.tile_wand = 9;
        let (_, _, c) = start(PLAYER_ENTRY_CHECK_WAND_USABILITY, OutWriter::done().bool(true).build().unwrap(), user(), statics_at(0, 0), input(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 0), "no wood for the wand");
        items[40].record.type_ = 9;
        items[40].record.stack = 2;
        let (_, _, c) = start(PLAYER_ENTRY_CHECK_WAND_USABILITY, OutWriter::done().bool(false).build().unwrap(), user(), statics_at(0, 0), input(), &mut items);
        assert_eq!({ c.ints }[0], 1);
        // Not a flexible wand: canUse comes back unchanged with no host call.
        let (_, _, c) = start(PLAYER_ENTRY_CHECK_FLEXIBLE_WAND, OutWriter::done().bool(true).build().unwrap(), user(), statics_at(0, 0), input(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 1));
        items[0].sets |= PLAYER_ITEM_SET_FLEXIBLE_WAND;
        let (_, state, c) = start(PLAYER_ENTRY_CHECK_FLEXIBLE_WAND, OutWriter::done().bool(true).build().unwrap(), user(), statics_at(0, 0), input(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_SERVICE, U22_FLEXIBLE_WAND));
        let (_, _, c) = resume_items(&state, PlayerHostResult { int_value: 0, ..PlayerHostResult::default() }, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 0));
    }

    #[test]
    fn gamepad_torch_asks_input_then_facts() {
        let mut items = item_table();
        items[0].record.create_tile = 4; // torch
        let (_, state, c) = start(PLAYER_ENTRY_CHECK_GAMEPAD_TORCH_USABILITY, OutWriter::done().bool(true).build().unwrap(), user(), statics_at(0, 0), input(), &mut items);
        assert_eq!({ c.ints }[0], U22_INPUT_FACTS);
        let (_, state, c) = resume_items(&state, PlayerHostResult { int_value: 1 | 2, ..PlayerHostResult::default() }, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (PLAYER_CMD_SERVICE, U22_TILE_FACTS, 4, -1));
        let mut answer = PlayerHostResult::default();
        answer.ints[0] = U22_F_VALID | U22_F_TORCH;
        let (status, _, c) = resume_items(&state, answer, &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_DONE, 0), "smart cursor on a gamepad blocks torches");
    }

    #[test]
    fn walls_place_fill_and_lock_chest_with_a_grid() {
        // A 32x32 grid of empty cells with a dirt wall ring around (12, 10); the target (11, 10) has a wall neighbour.
        let _g = crate::player::tests_grid::grid_tiles(32, 32, |x, y| {
            let mut t = TileRecord { present: 1, ..TileRecord::default() };
            if (x == 13 && y == 10) || (x == 11 && y == 11) {
                t.wall = 2;
            }
            t
        });
        let mut items = item_table();
        items[0].record.create_wall = 2;
        items[0].record.stack = 5;
        items[0].record.use_time = 7;
        let (status, state, c) = start(PLAYER_ENTRY_PLACE_WALLS, PlayerCommand::default(), PlayerRecord { builder_acc_status: [1; 12], ..user() }, statics_at(11, 10), input(), &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3]), (0, PLAYER_CMD_SERVICE, U22_PLACE_WALL, 11, 10, 2));
        assert_eq!({ state.record.cursor_item_icon_enabled }, 1);
        // The host placed the wall; no gap next to it is enclosed by walls, so the fill places nothing.
        set_wall(11, 10, 2);
        let (status, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!(({ state.record.item_time }, { state.record.item_time_max }), (7, 7));
        // Fill: (12, 10) is surrounded by walls once (12, 9) and (12, 11) have them.
        set_wall(12, 9, 2);
        set_wall(12, 11, 2);
        set_wall(11, 10, 0);
        let (_, state, c) = start(PLAYER_ENTRY_PLACE_WALLS, PlayerCommand::default(), PlayerRecord { builder_acc_status: [1; 12], ..user() }, statics_at(11, 10), input(), &mut items);
        assert_eq!({ c.ints }[0], U22_PLACE_WALL);
        set_wall(11, 10, 2);
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (PLAYER_CMD_SERVICE, U22_PLACE_WALL, 12, 10), "the fill finds the enclosed gap");
        set_wall(12, 10, 2);
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        assert_eq!({ items[0].record.stack }, 4, "the fill used one wall");

        // Lock a gold chest (type 21, style 1) at (11, 10): facts, then Chest.Lock, then the stack drops to air.
        set_tile(11, 10, 21, 36 + 18, 18);
        let mut items = item_table();
        items[0].record.type_ = 5328;
        items[0].record.stack = 1;
        let (_, state, c) = start(PLAYER_ENTRY_PLACE_LOCK_CHEST, PlayerCommand::default(), user(), statics_at(11, 10), input(), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1]), (U22_TILE_FACTS, 21));
        let mut facts = PlayerHostResult::default();
        facts.ints[0] = U22_F_VALID | U22_F_CONTAINER;
        let (_, state, c) = resume_items(&state, facts, &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2]), (U22_CHEST_LOCK, 10, 9));
        let (_, state, c) = resume_items(&state, host_bool(true), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_INVENTORY_NEW_ITEM, 0));
        assert_eq!({ items[0].record.stack }, 0);
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    fn set_wall(x: usize, y: usize, wall: u16) {
        let mut lock = crate::tile_grid::grid().lock().unwrap();
        let g = lock.as_mut().unwrap();
        let h = g.height;
        g.records[x * h + y].wall = wall;
    }

    fn set_tile(x: usize, y: usize, t: u16, fx: i16, fy: i16) {
        let mut lock = crate::tile_grid::grid().lock().unwrap();
        let g = lock.as_mut().unwrap();
        let h = g.height;
        let r = &mut g.records[x * h + y];
        r.tile_type = t;
        r.s_header = 0x20;
        r.frame_x = fx;
        r.frame_y = fy;
    }

    #[test]
    fn try_painting_coats_then_paints() {
        let _g = crate::player::tests_grid::grid_tiles(32, 32, |_, _| TileRecord { present: 1, s_header: 0x20, ..TileRecord::default() });
        let mut items = item_table();
        items[0].record.use_time = 10;
        items[55].record.stack = 1;
        items[55].record.paint = 3;
        items[55].record.paint_coating = 1;
        let args = OutWriter::done().int(5).int(6).bool(false).bool(true).build().unwrap();
        let (_, state, c) = start(PLAYER_ENTRY_TRY_PAINTING, args, user(), statics_at(0, 0), input(), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3]), (U22_PAINT_COAT_TILE, 5, 6, 1));
        let (_, state, c) = resume_items(&state, host_bool(true), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (PLAYER_CMD_CALL, PLAYER_CALL_ITEM_SET_DEFAULTS, 55, 0), "the last coating is used up");
        assert_eq!({ state.record.item_time }, 0, "item time comes after SetDefaults");
        // The host's SetDefaults(0) clears the row: no paint left, so the entry ends after the item time.
        items[55].record = ItemRecord::new_item();
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        assert_eq!({ state.record.item_time }, 10);
    }

    #[test]
    fn rope_usability_walks_down_the_rope() {
        // A rope (type 213) column at x = 5 from y = 3 to 7; air below.
        let _g = crate::player::tests_grid::grid_tiles(32, 32, |x, y| {
            let mut t = TileRecord { present: 1, ..TileRecord::default() };
            if x == 5 && (3..=7).contains(&y) {
                t.tile_type = 213;
                t.s_header = 0x20;
            }
            t
        });
        let mut items = item_table();
        items[0].record.create_tile = 213;
        let (_, state, c) = start(PLAYER_ENTRY_CHECK_ROPE_USABILITY, OutWriter::done().bool(true).build().unwrap(), user(), statics_at(5, 3), input(), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2]), (U22_TILE_FACTS, 213, -1));
        let mut facts = PlayerHostResult::default();
        facts.ints[0] = U22_F_VALID | U22_F_ROPE;
        let (_, state, c) = resume_items(&state, facts, &mut items);
        // The walk ends on the air cell under the rope, which becomes the target.
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 1));
        assert_eq!({ state.statics.tile_target_y }, 8);
    }

    #[test]
    fn block_placement_default_branch_and_cannon() {
        // Target (10, 10) next to a solid block at (11, 10).
        let _g = crate::player::tests_grid::grid_tiles(32, 32, |x, y| {
            let mut t = TileRecord { present: 1, ..TileRecord::default() };
            if x == 11 && y == 10 {
                t.tile_type = 1;
                t.s_header = 0x20;
            }
            if x == 20 && y == 20 {
                t.tile_type = 209;
                t.s_header = 0x20;
                t.frame_x = 72 + 18;
                t.frame_y = 18 * 4;
            }
            t
        });
        let mut solid = [0u8; 1024];
        solid[1] = 1;
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), zero.as_ptr(), 1024), 0);
        let mut items = item_table();
        items[0].record.create_tile = 30; // wood
        let (_, mut state, mut c) = start(PLAYER_ENTRY_BLOCK_PLACEMENT_FOR_ASSORTED_THINGS, OutWriter::done().bool(false).build().unwrap(), user(), statics_at(10, 10), input(), &mut items);
        let mut guard = 0;
        while { c.kind } == PLAYER_CMD_SERVICE && { c.ints }[0] == U22_TILE_FACTS {
            let mut facts = PlayerHostResult::default();
            for k in 0..7 {
                if { c.ints }[1 + k] >= 0 {
                    facts.ints[k] = U22_F_VALID;
                }
            }
            let (_, s, next) = resume_items(&state, facts, &mut items);
            state = s;
            c = next;
            guard += 1;
            assert!(guard < 10);
        }
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 1), "the block next to the target holds it");

        // ShootFromCannon at (20, 20): bunny cannon (frameX / 72 = 1), so BunnyCannonCanFire is asked first.
        let (_, state, c) = start(PLAYER_ENTRY_SHOOT_FROM_CANNON, OutWriter::done().int(20).int(20).build().unwrap(), user(), statics_at(0, 0), input(), &mut items);
        assert_eq!({ c.ints }[0], U22_BUNNY_CANNON_CAN_FIRE);
        let (_, state, c) = resume_items(&state, host_bool(true), &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3], { c.ints }[4], { c.ints }[5]), (U22_SHOOT_FROM_CANNON, 19, 19, 1, 2, 350));
        assert_eq!({ state.record.cannon_cooldown }, 20);
    }
}
