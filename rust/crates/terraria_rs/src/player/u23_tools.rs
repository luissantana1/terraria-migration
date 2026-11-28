//! ABI 33 unit 23 `tools`. **Ported** (every entry admitted).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_USE_BUCKETS` (368): `ItemCheck_UseBuckets(Item sItem)`
//! * `PLAYER_ENTRY_USE_WIRING_TOOLS` (369): `ItemCheck_UseWiringTools(Item sItem)`
//! * `PLAYER_ENTRY_CAN_DO_WIRE_STUFF_HERE` (370): `CanDoWireStuffHere(int x, int y) -> bool`
//! * `PLAYER_ENTRY_PULL_FISHING_BOBBERS` (371): `ItemCheck_PullFishingBobbers(Item sItem) -> bool`
//! * `PLAYER_ENTRY_RELEASE_CRITTER` (372): `ItemCheck_ReleaseCritter(Item sItem)`
//! * `PLAYER_ENTRY_FISHING_GET_BAIT` (373): `Fishing_GetBait(out int baitPower, out int baitType)`
//! * `PLAYER_ENTRY_PUT_ITEM_IN_INVENTORY_FROM_ITEM_USAGE` (374): `PutItemInInventoryFromItemUsage(int type)`
//! * `PLAYER_ENTRY_HORSEMANS_BLADE_SPAWN_PUMPKIN` (375): `HorsemansBlade_SpawnPumpkin(int npcIndex, int dmg, float kb)`
//!
//! Source (pristine Player.cs, ~738 lines): ItemCheck_UseBuckets 46794-46980, ItemCheck_UseWiringTools 47242-47411, CanDoWireStuffHere 47413-47436, CanShowWireStuffHere 47438-47457, GetFishingConditions 42586-42616, Fishing_GetPowerMultiplier 42618-42662, Fishing_GetBait 42664-42690, Fishing_GetBestFishingPole 42692-42708, ItemCheck_PullFishingBobbers 53094-53125, ItemCheck_CheckFishingBobber_PullBobber 53127-53173, ItemCheck_CheckFishingBobber_ConsumeBait 53175-53252, ItemCheck_ReleaseCritter 44485-44504, PutItemInInventoryFromItemUsage 42551-42570, HorsemansBlade_SpawnPumpkin 42530-42549.
//!
//! Not ported here: `CanShowWireStuffHere`, `GetFishingConditions`, `Fishing_GetPowerMultiplier` and
//! `Fishing_GetBestFishingPole` are not called by any entry of the family (the bobber projectile and the UI call them);
//! they stay managed until their callers move.
//!
//! Tile grid (decision 1 of plan 58): tiles are read from the native grid (`tile_grid`, a write-through shadow of
//! `Main.tile`); writes go through services of this unit until the tile-grid module has them natively: the liquid writes
//! of the buckets ([`SVC_TILE_SET_LIQUID`]), `NetMessage.sendWater` / `Liquid.AddWater` ([`SVC_WATER_SYNC`]), the
//! `WorldGen` wire and actuator operations and `Wiring.Actuate` ([`SVC_WIRE_OP`]) and the multi-wire tool
//! ([`SVC_MASS_WIRE`]); `WorldGen.SquareTileFrame` is TILE_OP 1.
//!
//! Ids: presentation and service `player_unit_id(23, 0..=999)` = 223000..=223999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit23Tools.cs` (`PresentationUnit23` / `ServiceUnit23`).

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED
        && matches!(
            entry,
            PLAYER_ENTRY_USE_BUCKETS
                | PLAYER_ENTRY_USE_WIRING_TOOLS
                | PLAYER_ENTRY_CAN_DO_WIRE_STUFF_HERE
                | PLAYER_ENTRY_PULL_FISHING_BOBBERS
                | PLAYER_ENTRY_RELEASE_CRITTER
                | PLAYER_ENTRY_FISHING_GET_BAIT
                | PLAYER_ENTRY_PUT_ITEM_IN_INVENTORY_FROM_ITEM_USAGE
                | PLAYER_ENTRY_HORSEMANS_BLADE_SPAWN_PUMPKIN
        )
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_USE_BUCKETS => use_buckets(state, host, ctx),
        PLAYER_ENTRY_USE_WIRING_TOOLS => use_wiring_tools(state, host, ctx),
        PLAYER_ENTRY_CAN_DO_WIRE_STUFF_HERE => can_do_wire_stuff_here_entry(state, host),
        PLAYER_ENTRY_PULL_FISHING_BOBBERS => pull_fishing_bobbers(state, host, ctx, rng),
        PLAYER_ENTRY_RELEASE_CRITTER => release_critter(state, host, ctx),
        PLAYER_ENTRY_FISHING_GET_BAIT => fishing_get_bait(state, ctx),
        PLAYER_ENTRY_PUT_ITEM_IN_INVENTORY_FROM_ITEM_USAGE => put_item_in_inventory(state, host, ctx),
        PLAYER_ENTRY_HORSEMANS_BLADE_SPAWN_PUMPKIN => horsemans_blade_spawn_pumpkin(state, host, ctx, rng),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Ids (services; the unit has no presentation ids: its sounds are SOUND commands).

/// `if (!Main.GamepadDisableCursorItemIcon) { cursorItemIconEnabled = true; Main.ItemIconCacheUpdate(i1); }`.
pub const SVC_CURSOR_ICON: i32 = player_unit_id(23, 0);
/// `CanDoWireStuffHere` facts: ints[0] = `NPC.downedGolemBoss`, ints[1] = `Main.dualDungeonsSeed`, ints[2] =
/// `DungeonGenerationStyles.Temple.WallIsInStyle(i1 wall, includeWindows: true)`.
pub const SVC_WIRE_FACTS: i32 = player_unit_id(23, 1);
/// `Item item = new Item(); item.SetDefaults(i1); GetOrDropItem(item, GetItemSettings.ItemCreatedFromItemUsage)`.
pub const SVC_GET_OR_DROP_ITEM: i32 = player_unit_id(23, 2);
/// `NPC.ReleaseNPC(i1 x, i2 y, i3 type, i4 style, i5 who)`.
pub const SVC_RELEASE_NPC: i32 = player_unit_id(23, 3);
/// `Main.tile[i1, i2].liquid = (byte)i3; .liquidType(i4)` (the final state of pristine's liquid / lava / honey writes).
pub const SVC_TILE_SET_LIQUID: i32 = player_unit_id(23, 10);
/// i3 = 0: `NetMessage.sendWater(i1, i2)`; 1: `Liquid.AddWater(i1, i2)`.
pub const SVC_WATER_SYNC: i32 = player_unit_id(23, 11);
/// A wire operation at (i2, i3), bool_value = its result: i1 = [`WIRE_PLACE`] + 0..=3 (`WorldGen.PlaceWire`,
/// `PlaceWire2..4`), [`WIRE_KILL_ACTUATOR`], [`WIRE_KILL_WIRE4`] .. [`WIRE_KILL_WIRE`], [`WIRE_PLACE_ACTUATOR`],
/// [`WIRE_ACTUATE`] (`Wiring.Actuate`; ints[0] = `Main.tile[x, y].inActive()` after it).
pub const SVC_WIRE_OP: i32 = player_unit_id(23, 20);
/// The multi-wire tool (pristine 47396-47410 after `ApplyItemTime`): clear `WiresUI.Settings.ToolMode`'s actuator bit,
/// `NetMessage.SendData(109, ..)` on a client or `Wiring.MassWireOperation((i1, i2), (i1, i2), this)`, restore the mode.
pub const SVC_MASS_WIRE: i32 = player_unit_id(23, 21);
/// `Main.projectile[i1]`: bool_value = `bobber`, ints[0] = `wet`, floats = ai[0], ai[1], localAI[1], localAI[2],
/// velocity.Y, position.X, position.Y.
pub const SVC_BOBBER_READ: i32 = player_unit_id(23, 30);
/// `Main.projectile[i1]` writes by mask i2: 1 ai[0] = f0, 2 ai[1] = f1, 4 velocity.Y = f2, 8 netUpdate2 = true, 16
/// netUpdate = true.
pub const SVC_BOBBER_WRITE: i32 = player_unit_id(23, 31);
/// `Item item = new Item(); item.SetDefaults(i1)`: int_value = `item.rare`.
pub const SVC_ITEM_RARE: i32 = player_unit_id(23, 32);
/// `NPC.LadyBugKilled(new Vector2(f0, f1), i1 != 0)`.
pub const SVC_LADYBUG_KILLED: i32 = player_unit_id(23, 33);
/// `NPC.SpawnOnPlayer(i1, i2)`.
pub const SVC_SPAWN_ON_PLAYER: i32 = player_unit_id(23, 34);
/// Fished-out NPC (pristine 53153-53160, server side): `if (i3 == 682) NPC.unlockedSlimeRedSpawn = true;
/// NPC.NewNPC(new EntitySource_FishedOut(this), i1, i2, i3); WorldGen.CheckAchievement_RealEstateAndTownSlimes()`.
pub const SVC_FISHED_OUT_NPC: i32 = player_unit_id(23, 35);

pub const WIRE_PLACE: i32 = 0; // + 0..=3: PlaceWire, PlaceWire2, PlaceWire3, PlaceWire4
pub const WIRE_KILL_ACTUATOR: i32 = 4;
pub const WIRE_KILL_WIRE4: i32 = 5;
pub const WIRE_KILL_WIRE3: i32 = 6;
pub const WIRE_KILL_WIRE2: i32 = 7;
pub const WIRE_KILL_WIRE: i32 = 8;
pub const WIRE_PLACE_ACTUATOR: i32 = 9;
pub const WIRE_ACTUATE: i32 = 10;

// ---------------------------------------------------------------------------------------------------------------------
// Shared helpers.

fn cmd_service(id: i32, ints: &[i32], floats: &[f32]) -> PlayerCommand {
    let mut c = service(id);
    for (k, v) in ints.iter().take(7).enumerate() {
        c.ints[k + 1] = *v;
    }
    for (k, v) in floats.iter().take(8).enumerate() {
        c.floats[k] = *v;
    }
    c
}

/// `NetMessage.SendData(msg, -1, -1, null, number, number2, number3)`.
fn net_send(msg: i32, number: i32, number2: f32, number3: f32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = msg;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c.floats[0] = number2;
    c.floats[1] = number3;
    c
}

/// `SoundEngine.PlaySound(type, x, y)` (Style 1, volume 1, no pitch offset).
fn sound(kind: i32, x: i32, y: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
    c.ints[0] = kind;
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = 1;
    c.floats[0] = 1.0;
    c.floats[1] = 0.0;
    c
}

/// TILE_OP 1: `WorldGen.SquareTileFrame(x, y, resetFrame)`.
fn square_tile_frame(x: i32, y: i32, reset_frame: bool) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_TILE_OP);
    c.ints[0] = 1;
    c.ints[1] = x;
    c.ints[2] = y;
    c.ints[3] = reset_frame as i32;
    c
}

/// One `Main.tile` cell from the native grid, with `Main.tileSolid` / `tileSolidTop` of its type.
#[derive(Clone, Copy, Debug)]
struct Cell {
    t: crate::tile_grid::TileRecord,
    solid: bool,
    solid_top: bool,
}

impl Cell {
    fn liquid(&self) -> i32 {
        self.t.liquid as i32
    }
    fn liquid_type(&self) -> i32 {
        ((self.t.b_header >> 5) & 3) as i32
    }
    fn lava(&self) -> bool {
        self.liquid_type() == 1
    }
    fn honey(&self) -> bool {
        self.liquid_type() == 2
    }
    fn shimmer(&self) -> bool {
        self.liquid_type() == 3
    }
    fn nactive(&self) -> bool {
        self.t.s_header & 0x60 == 0x20
    }
    fn actuator(&self) -> bool {
        self.t.s_header & 0x800 != 0
    }
    fn in_active(&self) -> bool {
        self.t.s_header & 0x40 != 0
    }
    fn wall(&self) -> i32 {
        self.t.wall as i32
    }
    fn tile_type(&self) -> i32 {
        self.t.tile_type as i32
    }
}

/// `Main.tile[x, y]`: `None` for a null entry; outside the array (pristine throws) or without a native grid an error, so
/// the host runs the managed body.
fn cell_opt(x: i32, y: i32) -> Result<Option<Cell>, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
        return Err(PLAYER_ERR_GRID);
    }
    let t = g.records[x as usize * g.height + y as usize];
    if t.present == 0 {
        return Ok(None);
    }
    let k = t.tile_type as usize;
    Ok(Some(Cell { t, solid: g.solid.get(k).copied().unwrap_or(0) != 0, solid_top: g.solid_top.get(k).copied().unwrap_or(0) != 0 }))
}

/// `Main.tile[x, y]` dereferenced: a null entry would throw (NullReferenceException), so it is an error too.
fn cell(x: i32, y: i32) -> Result<Cell, i32> {
    cell_opt(x, y)?.ok_or(PLAYER_ERR_GRID)
}

fn item(ctx: &PlayerContext, row: i32) -> Result<ItemRecord, i32> {
    ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)
}

/// `IsInTileInteractionRange(targetX, targetY, TileReachCheckSettings.Simple, TB)` (pristine 32331 and
/// TileReachCheckSettings.GetTileRegion).
fn in_tile_interaction_range_simple(state: &PlayerState, target_x: i32, target_y: i32, tb: i32) -> bool {
    let s = &state.statics;
    let mut x = { s.tile_range_x };
    let mut y = { s.tile_range_y };
    if x > 20 {
        x = 20;
    }
    if y > 20 {
        y = 20;
    }
    x += tb;
    y += tb;
    let r = &state.record;
    let (px, py, w, h) = ({ r.position_x }, { r.position_y }, { r.width }, { r.height });
    let lx = (px / 16.0) as i32 - x;
    let hx = ((px + w as f32) / 16.0).ceil() as i32 - 1 + x;
    let ly = (py / 16.0) as i32 - y;
    let hy = ((py + h as f32) / 16.0).ceil() as i32 - 1 + y;
    !(target_x < lx || target_x > hx || target_y < ly || target_y > hy)
}

fn apply_item_time(state: &mut PlayerState, it: &ItemRecord) {
    let mut r = state.record;
    item_use::apply_item_time(&mut r, it);
    state.record = r;
}

/// `WorldGen.InWorld(x, y)`.
fn in_world(input: &PlayerWorldInput, x: i32, y: i32) -> bool {
    !(x < 0 || x >= input.max_tiles_x || y < 0 || y >= input.max_tiles_y)
}

/// `CanDoWireStuffHere(x, y)` up to the managed facts: `Ok(Some(answer))` when decided, `Ok(None)` when the answer needs
/// [`SVC_WIRE_FACTS`] for the cell's wall (returned in the second value).
fn can_do_wire_begin(input: &PlayerWorldInput, x: i32, y: i32) -> Result<(Option<bool>, i32), i32> {
    if !in_world(input, x, y) {
        return Ok((Some(false), 0));
    }
    let wall = cell(x, y)?.wall();
    if wall == 350 {
        return Ok((Some(false), wall));
    }
    Ok((None, wall))
}

/// The rest of `CanDoWireStuffHere` from the [`SVC_WIRE_FACTS`] answer.
fn can_do_wire_finish(input: &PlayerWorldInput, y: i32, wall: i32, host: &PlayerHostResult) -> bool {
    let ints = host.ints;
    let downed_golem = ints[0] != 0;
    let dual_dungeons = ints[1] != 0;
    let temple_wall = ints[2] != 0;
    if !downed_golem {
        if dual_dungeons && y as f64 > input.world_surface && temple_wall {
            return false;
        }
        if wall == 87 {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_UseBuckets (pristine 46794).

const B_ICON: u16 = 1;
const B_DRAIN_PUT: u16 = 2;
const B_DRAIN_SOUND: u16 = 3;
const B_DRAIN_CLEARED: u16 = 4;
const B_DRAIN_FRAMED: u16 = 5;
const B_DRAIN_SYNCED: u16 = 6;
const B_NB_SET: u16 = 7;
const B_NB_FRAMED: u16 = 8;
const B_NB_SYNCED: u16 = 9;
const B_FILL_SOUND: u16 = 20;
const B_FILL_SET: u16 = 21;
const B_FILL_FRAMED: u16 = 22;
const B_FILL_PUT: u16 = 23;
const B_FILL_SYNCED: u16 = 24;
// scratch slots
const S_ROW: usize = 0;
const S_NUM: usize = 1; // drain: the target's liquid type (num); fill: 1 when the bucket is consumed
const S_LIQUID_TYPE: usize = 2; // drain: liquidType; fill: the liquid type poured
const S_NUM3: usize = 3;
const S_NB_INDEX: usize = 4;
const S_NB_X: usize = 5;
const S_NB_Y: usize = 6;

fn is_bucket(t: i32) -> bool {
    (205..=207).contains(&t) || matches!(t, 1128 | 3031 | 3032 | 4820 | 4872 | 5302 | 5303 | 5304 | 5364)
}

fn use_buckets(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let row = ArgReader::args(state).item()?;
            let s = item(ctx, row)?;
            state.scratch[S_ROW] = row;
            let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
            if !is_bucket(s.type_) || state.record.no_building != 0 || !in_tile_interaction_range_simple(state, tx, ty, s.tile_boost) {
                return finish(state, done());
            }
            yield_at(state, B_ICON, cmd_service(SVC_CURSOR_ICON, &[s.type_], &[]))
        }
        (B_ICON, Some(_)) => {
            let row = state.scratch[S_ROW];
            let s = item(ctx, row)?;
            let r = &state.record;
            if !item_use::item_time_is_zero(r) || r.item_animation <= 0 || r.control_use_item == 0 {
                return finish(state, done());
            }
            let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
            let t = s.type_;
            let target = cell(tx, ty)?;
            let drain = (t == 205 && !target.shimmer())
                || (t == 3032 && target.liquid_type() == 0)
                || (t == 3032 && target.shimmer())
                || (t == 4872 && target.lava())
                || (t == 5303 && target.honey())
                || t == 5304;
            if drain {
                let num = target.liquid_type();
                let mut num2 = 0;
                for i in tx - 1..=tx + 1 {
                    for j in ty - 1..=ty + 1 {
                        let c = cell(i, j)?;
                        if c.liquid_type() == num {
                            num2 += c.liquid();
                        }
                    }
                }
                let bottomless = matches!(t, 3032 | 4872 | 5303 | 5304);
                if target.liquid() <= 0 || (num2 <= 100 && !bottomless) {
                    return finish(state, done());
                }
                state.scratch[S_NUM] = num;
                state.scratch[S_LIQUID_TYPE] = target.liquid_type();
                if !bottomless {
                    let filled = if target.honey() && t == 205 {
                        1128
                    } else if target.lava() && t == 205 {
                        207
                    } else {
                        if target.shimmer() && t == 205 {
                            return finish(state, done());
                        }
                        206
                    };
                    let mut s2 = s;
                    s2.stack -= 1;
                    set_item(state, ctx, row, s2)?;
                    return yield_at(state, B_DRAIN_PUT, OutWriter::call_entry(PLAYER_ENTRY_PUT_ITEM_IN_INVENTORY_FROM_ITEM_USAGE).int(filled).build()?);
                }
                return drain_sound(state);
            }
            // Pour.
            if target.liquid() >= 200 || (target.nactive() && target.solid && !target.solid_top && target.tile_type() != 546) {
                return finish(state, done());
            }
            let pour = |kind: i32| target.liquid() == 0 || target.liquid_type() == kind;
            let (kind, consumed) = match t {
                207 | 4820 if pour(1) => (1, t != 4820),
                206 | 3031 if pour(0) => (0, t != 3031),
                1128 | 5302 if pour(2) => (2, t != 5302),
                5364 if pour(3) => (3, false),
                _ => return finish(state, done()),
            };
            state.scratch[S_LIQUID_TYPE] = kind;
            state.scratch[S_NUM] = consumed as i32;
            let (px, py) = ({ state.record.position_x }, { state.record.position_y });
            yield_at(state, B_FILL_SOUND, sound(19, px as i32, py as i32))
        }
        (B_DRAIN_PUT, Some(_)) => drain_sound(state),
        (B_DRAIN_SOUND, Some(_)) => {
            let s = item(ctx, state.scratch[S_ROW])?;
            apply_item_time(state, &s);
            let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
            state.scratch[S_NUM3] = cell(tx, ty)?.liquid();
            // liquid = 0; lava(false); honey(false): the liquid-type bits end cleared.
            yield_at(state, B_DRAIN_CLEARED, cmd_service(SVC_TILE_SET_LIQUID, &[tx, ty, 0, 0], &[]))
        }
        (B_DRAIN_CLEARED, Some(_)) => {
            let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
            yield_at(state, B_DRAIN_FRAMED, square_tile_frame(tx, ty, false))
        }
        (B_DRAIN_FRAMED, Some(_)) => {
            let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
            yield_at(state, B_DRAIN_SYNCED, water_sync(state, tx, ty))
        }
        (B_DRAIN_SYNCED, Some(_)) => {
            if state.scratch[S_NUM3] >= 255 {
                return finish(state, done());
            }
            state.scratch[S_NB_INDEX] = 0;
            drain_neighbors(state)
        }
        (B_NB_SET, Some(_)) => yield_at(state, B_NB_FRAMED, square_tile_frame(state.scratch[S_NB_X], state.scratch[S_NB_Y], false)),
        (B_NB_FRAMED, Some(_)) => {
            let c = water_sync(state, state.scratch[S_NB_X], state.scratch[S_NB_Y]);
            yield_at(state, B_NB_SYNCED, c)
        }
        (B_NB_SYNCED, Some(_)) => drain_neighbors(state),
        (B_FILL_SOUND, Some(_)) => {
            let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
            // liquidType(kind); liquid = 255.
            yield_at(state, B_FILL_SET, cmd_service(SVC_TILE_SET_LIQUID, &[tx, ty, 255, state.scratch[S_LIQUID_TYPE]], &[]))
        }
        (B_FILL_SET, Some(_)) => {
            let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
            yield_at(state, B_FILL_FRAMED, square_tile_frame(tx, ty, true))
        }
        (B_FILL_FRAMED, Some(_)) => {
            if state.scratch[S_NUM] != 0 {
                let row = state.scratch[S_ROW];
                let mut s = item(ctx, row)?;
                s.stack -= 1;
                set_item(state, ctx, row, s)?;
                return yield_at(state, B_FILL_PUT, OutWriter::call_entry(PLAYER_ENTRY_PUT_ITEM_IN_INVENTORY_FROM_ITEM_USAGE).int(205).build()?);
            }
            fill_after_put(state, ctx)
        }
        (B_FILL_PUT, Some(_)) => fill_after_put(state, ctx),
        (B_FILL_SYNCED, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `if (Main.netMode == 1) NetMessage.sendWater(x, y); else Liquid.AddWater(x, y);`.
fn water_sync(state: &PlayerState, x: i32, y: i32) -> PlayerCommand {
    cmd_service(SVC_WATER_SYNC, &[x, y, (state.input.net_mode != 1) as i32], &[])
}

fn drain_sound(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let (px, py) = ({ state.record.position_x }, { state.record.position_y });
    yield_at(state, B_DRAIN_SOUND, sound(19, px as i32, py as i32))
}

/// The neighbor loop of the drain (pristine 46856-46886), from neighbor `scratch[S_NB_INDEX]` (k-major 3x3).
fn drain_neighbors(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
    let num = state.scratch[S_NUM];
    let liquid_type = state.scratch[S_LIQUID_TYPE];
    while state.scratch[S_NB_INDEX] < 9 {
        let idx = state.scratch[S_NB_INDEX];
        state.scratch[S_NB_INDEX] = idx + 1;
        let k = tx - 1 + idx / 3;
        let l = ty - 1 + idx % 3;
        if k == tx && l == ty {
            continue;
        }
        let c = cell(k, l)?;
        if c.liquid() > 0 && c.liquid_type() == num {
            let mut num3 = state.scratch[S_NUM3];
            let mut num4 = c.liquid();
            if num4 + num3 > 255 {
                num4 = 255 - num3;
            }
            num3 += num4;
            state.scratch[S_NUM3] = num3;
            let left = (c.liquid() - (num4 as u8) as i32) as u8 as i32;
            // liquidType(liquidType); and when the cell ran dry, lava(false); honey(false).
            let kind = if left == 0 { 0 } else { liquid_type };
            state.scratch[S_NB_X] = k;
            state.scratch[S_NB_Y] = l;
            return yield_at(state, B_NB_SET, cmd_service(SVC_TILE_SET_LIQUID, &[k, l, left, kind], &[]));
        }
    }
    finish(state, done())
}

fn fill_after_put(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let s = item(ctx, state.scratch[S_ROW])?;
    apply_item_time(state, &s);
    if state.input.net_mode == 1 {
        let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
        return yield_at(state, B_FILL_SYNCED, cmd_service(SVC_WATER_SYNC, &[tx, ty, 0], &[]));
    }
    finish(state, done())
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_UseWiringTools (pristine 47242) and CanDoWireStuffHere (47413).

const W_ICON: u16 = 1;
const W_FACTS: u16 = 2;
const W_PLACED: u16 = 3;
const W_SETDEF: u16 = 4;
const W_KILLED: u16 = 5;
const W_ACTUATOR: u16 = 6;
const W_ACTUATED: u16 = 7;
const W_MASS: u16 = 8;
const W_SENT: u16 = 9;
const S_WALL: usize = 1;
const S_WIRE_SLOT: usize = 2;
const S_STEP: usize = 3; // 510: the kill step; 3620: flag (inActive before Actuate)
const S_X: usize = 4;
const S_Y: usize = 5;

/// `WorldGen.PlaceWire*` op and `NetMessage.SendData(17, ..)` number for the wire-placing tools.
fn wire_place(t: i32) -> Option<(i32, i32)> {
    match t {
        509 => Some((WIRE_PLACE, 5)),
        850 => Some((WIRE_PLACE + 1, 10)),
        851 => Some((WIRE_PLACE + 2, 12)),
        3612 => Some((WIRE_PLACE + 3, 16)),
        _ => None,
    }
}

/// The wire cutter's kill order (KillActuator, KillWire4, KillWire3, KillWire2, KillWire) and their net numbers.
const KILL_STEPS: [(i32, i32); 5] = [(WIRE_KILL_ACTUATOR, 9), (WIRE_KILL_WIRE4, 17), (WIRE_KILL_WIRE3, 13), (WIRE_KILL_WIRE2, 11), (WIRE_KILL_WIRE, 6)];

fn wire_op(op: i32, x: i32, y: i32) -> PlayerCommand {
    cmd_service(SVC_WIRE_OP, &[op, x, y], &[])
}

fn use_wiring_tools(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let row = ArgReader::args(state).item()?;
            let s = item(ctx, row)?;
            state.scratch[S_ROW] = row;
            let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
            let t = s.type_;
            if !matches!(t, 509 | 510 | 849 | 850 | 851 | 3612 | 3620 | 3625) || !in_tile_interaction_range_simple(state, tx, ty, s.tile_boost + state.record.block_range) {
                return finish(state, done());
            }
            yield_at(state, W_ICON, cmd_service(SVC_CURSOR_ICON, &[t], &[]))
        }
        (W_ICON, Some(_)) => {
            let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
            match can_do_wire_begin(&state.input, tx, ty)? {
                (Some(_), _) => finish(state, done()), // CanDoWireStuffHere is false
                (None, wall) => {
                    state.scratch[S_WALL] = wall;
                    yield_at(state, W_FACTS, cmd_service(SVC_WIRE_FACTS, &[wall], &[]))
                }
            }
        }
        (W_FACTS, Some(h)) => {
            let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
            let can = can_do_wire_finish(&state.input, ty, state.scratch[S_WALL], h);
            let r = &state.record;
            if !can || r.item_animation <= 0 || !item_use::item_time_is_zero(r) || r.control_use_item == 0 {
                return finish(state, done());
            }
            let (num, num2) = (tx, ty);
            state.scratch[S_X] = num;
            state.scratch[S_Y] = num2;
            let s = item(ctx, state.scratch[S_ROW])?;
            let t = s.type_;
            if let Some((op, _)) = wire_place(t) {
                let mut slot = -1;
                for i in 0..58 {
                    let it = item(ctx, i)?;
                    if it.stack > 0 && it.type_ == 530 {
                        slot = i;
                        break;
                    }
                }
                if slot >= 0 {
                    state.scratch[S_WIRE_SLOT] = slot;
                    return yield_at(state, W_PLACED, wire_op(op, num, num2));
                }
                return finish(state, done());
            }
            match t {
                510 => {
                    state.scratch[S_STEP] = 0;
                    yield_at(state, W_KILLED, wire_op(KILL_STEPS[0].0, num, num2))
                }
                849 if s.stack > 0 => yield_at(state, W_ACTUATOR, wire_op(WIRE_PLACE_ACTUATOR, num, num2)),
                3620 => {
                    let Some(tile) = cell_opt(num, num2)? else { return finish(state, done()) };
                    if !tile.actuator() {
                        return finish(state, done());
                    }
                    let flag = tile.in_active();
                    let r = &state.record;
                    if r.actuation_rod_lock == 0 || (r.actuation_rod_lock_setting != 0) == tile.in_active() {
                        state.scratch[S_STEP] = flag as i32;
                        return yield_at(state, W_ACTUATED, wire_op(WIRE_ACTUATE, num, num2));
                    }
                    finish(state, done())
                }
                3625 => {
                    apply_item_time(state, &s);
                    yield_at(state, W_MASS, cmd_service(SVC_MASS_WIRE, &[tx, ty], &[]))
                }
                _ => finish(state, done()),
            }
        }
        (W_PLACED, Some(h)) => {
            if h.bool_value == 0 {
                return finish(state, done());
            }
            let slot = state.scratch[S_WIRE_SLOT];
            let mut wire = item(ctx, slot)?;
            wire.stack -= 1;
            let empty = wire.stack <= 0;
            set_item(state, ctx, slot, wire)?;
            if empty {
                return yield_at(state, W_SETDEF, OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(slot).int(0).build()?);
            }
            wire_placed_send(state, ctx)
        }
        (W_SETDEF, Some(_)) => wire_placed_send(state, ctx),
        (W_KILLED, Some(h)) => {
            let step = state.scratch[S_STEP];
            let (_, number) = *KILL_STEPS.get(step as usize).ok_or(PLAYER_ERR_BAD_STATE)?;
            if h.bool_value != 0 {
                return wire_applied_send(state, ctx, number);
            }
            let next = step + 1;
            match KILL_STEPS.get(next as usize) {
                Some(&(op, _)) => {
                    state.scratch[S_STEP] = next;
                    let (x, y) = (state.scratch[S_X], state.scratch[S_Y]);
                    yield_at(state, W_KILLED, wire_op(op, x, y))
                }
                None => finish(state, done()),
            }
        }
        (W_ACTUATOR, Some(h)) => {
            if h.bool_value != 0 {
                return wire_applied_send(state, ctx, 8);
            }
            finish(state, done())
        }
        (W_ACTUATED, Some(h)) => {
            let actuated = h.bool_value != 0;
            let in_active_after = { h.ints }[0] != 0;
            let flag = state.scratch[S_STEP] != 0;
            if actuated && flag != in_active_after {
                state.record.actuation_rod_lock = 1;
                state.record.actuation_rod_lock_setting = (!in_active_after) as u8;
                return wire_applied_send(state, ctx, 19);
            }
            finish(state, done())
        }
        (W_MASS, Some(_)) | (W_SENT, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn wire_placed_send(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let t = item(ctx, state.scratch[S_ROW])?.type_;
    let (_, number) = wire_place(t).ok_or(PLAYER_ERR_BAD_STATE)?;
    wire_applied_send(state, ctx, number)
}

/// `ApplyItemTime(sItem); NetMessage.SendData(17, -1, -1, null, number, tileTargetX, tileTargetY)`.
fn wire_applied_send(state: &mut PlayerState, ctx: &PlayerContext, number: i32) -> Result<PlayerCommand, i32> {
    let s = item(ctx, state.scratch[S_ROW])?;
    apply_item_time(state, &s);
    let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
    yield_at(state, W_SENT, net_send(17, number, tx as f32, ty as f32))
}

/// `CanDoWireStuffHere(int x, int y)` as an entry.
fn can_do_wire_stuff_here_entry(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let mut a = ArgReader::args(state);
            let (x, y) = (a.int()?, a.int()?);
            match can_do_wire_begin(&state.input, x, y)? {
                (Some(answer), _) => finish(state, OutWriter::done().bool(answer).build()?),
                (None, wall) => {
                    state.scratch[S_WALL] = wall;
                    yield_at(state, 1, cmd_service(SVC_WIRE_FACTS, &[wall], &[]))
                }
            }
        }
        (1, Some(h)) => {
            let mut a = ArgReader::args(state);
            a.int()?;
            let y = a.int()?;
            let answer = can_do_wire_finish(&state.input, y, state.scratch[S_WALL], h);
            finish(state, OutWriter::done().bool(answer).build()?)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_PullFishingBobbers (pristine 53094), ItemCheck_CheckFishingBobber_ConsumeBait (53175) and
// ItemCheck_CheckFishingBobber_PullBobber (53127).

const F_READ: u16 = 1;
const F_WRITTEN: u16 = 2;
const F_RARE: u16 = 3;
const F_LADYBUG: u16 = 4;
const F_SETDEF: u16 = 5;
const F_PULL_SET_AI0: u16 = 6;
const F_PULL_NET: u16 = 7;
const F_PULL_DONE: u16 = 8;
const S_PROJ: usize = 0;
const S_RESULT: usize = 1;
const S_BAIT_SLOT: usize = 2;
const S_FLAG: usize = 3;
const S_BAIT_TYPE: usize = 4;
const SF_AI1: usize = 0;
const SF_LOCAL_AI1: usize = 1;
const SF_LOCAL_AI2: usize = 2;
const SF_POS_X: usize = 3;
const SF_POS_Y: usize = 4;

fn bobber_write(index: i32, mask: i32, ai0: f32, ai1: f32, velocity_y: f32) -> PlayerCommand {
    cmd_service(SVC_BOBBER_WRITE, &[index, mask], &[ai0, ai1, velocity_y])
}

fn pull_fishing_bobbers(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let row = ArgReader::args(state).item()?;
            if item(ctx, row)?.fishing_pole <= 0 {
                return finish(state, OutWriter::done().bool(true).build()?);
            }
            state.scratch[S_PROJ] = 0;
            state.scratch[S_RESULT] = 1;
            bobber_scan(state, ctx)
        }
        (F_READ, Some(h)) => {
            if h.bool_value == 0 {
                return bobber_next(state, ctx);
            }
            state.scratch[S_RESULT] = 0;
            let f = h.floats;
            if state.record.who_am_i == state.input.my_player && f[0] == 0.0 {
                state.scratch_f[SF_AI1] = f[1];
                state.scratch_f[SF_LOCAL_AI1] = f[2];
                state.scratch_f[SF_LOCAL_AI2] = f[3];
                state.scratch_f[SF_POS_X] = f[5];
                state.scratch_f[SF_POS_Y] = f[6];
                let num = -10.0f32;
                let wet = { h.ints }[0] != 0;
                let mut mask = 1 | 8;
                if wet && f[4] > num {
                    mask |= 4;
                }
                return yield_at(state, F_WRITTEN, bobber_write(state.scratch[S_PROJ], mask, 1.0, 0.0, num));
            }
            bobber_next(state, ctx)
        }
        (F_WRITTEN, Some(_)) => {
            if state.scratch_f[SF_AI1] < 0.0 && state.scratch_f[SF_LOCAL_AI1] != 0.0 {
                return consume_bait(state, ctx, rng);
            }
            bobber_next(state, ctx)
        }
        (F_RARE, Some(h)) => {
            if h.int_value < 0 {
                state.scratch[S_FLAG] = 0;
            }
            consume_bait_after_rare(state, ctx, rng)
        }
        (F_LADYBUG, Some(_)) => consume_bait_take(state, ctx, rng),
        (F_SETDEF, Some(_)) => pull_bobber(state, rng),
        (F_PULL_SET_AI0, Some(_)) => yield_at(state, F_PULL_DONE, bobber_write(state.scratch[S_PROJ], 1 | 16, 2.0, 0.0, 0.0)),
        (F_PULL_NET, Some(_)) => yield_at(state, F_PULL_DONE, bobber_write(state.scratch[S_PROJ], 16, 0.0, 0.0, 0.0)),
        (F_PULL_DONE, Some(_)) => bobber_next(state, ctx),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn bobber_next(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    state.scratch[S_PROJ] += 1;
    bobber_scan(state, ctx)
}

/// The projectile loop from `scratch[S_PROJ]`: active projectiles of this player are read through
/// [`SVC_BOBBER_READ`] (`bobber` and `wet` are not in the projectile row).
fn bobber_scan(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let who = state.record.who_am_i;
    while state.scratch[S_PROJ] < PROJECTILE_SLOTS as i32 {
        let i = state.scratch[S_PROJ];
        let p = ctx.projectile(i).ok_or(PLAYER_ERR_TABLE)?;
        if p.active != 0 && p.owner == who {
            return yield_at(state, F_READ, cmd_service(SVC_BOBBER_READ, &[i], &[]));
        }
        state.scratch[S_PROJ] = i + 1;
    }
    let result = state.scratch[S_RESULT] != 0;
    finish(state, OutWriter::done().bool(result).build()?)
}

/// `ItemCheck_CheckFishingBobber_ConsumeBait` up to the `rare` check; a `false` return goes to the next projectile.
fn consume_bait(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let local_ai2 = state.scratch_f[SF_LOCAL_AI2];
    let mut num = -1;
    for i in (54..58).chain(0..50) {
        let it = item(ctx, i)?;
        if it.stack > 0 && it.type_ as f32 == local_ai2 {
            num = i;
            break;
        }
    }
    if num == -1 {
        return bobber_next(state, ctx);
    }
    state.scratch[S_BAIT_SLOT] = num;
    let it = item(ctx, num)?;
    let mut flag = false;
    let mut num2 = 1.0f32 + it.bait as f32 / 6.0;
    if num2 < 1.0 {
        num2 = 1.0;
    }
    if state.record.acc_tackle_box != 0 {
        num2 += 1.0;
    }
    if (rng.next_double() as f32) * num2 < 1.0 {
        flag = true;
    }
    let local_ai1 = state.scratch_f[SF_LOCAL_AI1];
    if local_ai1 == -1.0 {
        flag = true;
    }
    state.scratch[S_FLAG] = flag as i32;
    if local_ai1 > 0.0 {
        return yield_at(state, F_RARE, cmd_service(SVC_ITEM_RARE, &[local_ai1 as i32], &[]));
    }
    consume_bait_after_rare(state, ctx, rng)
}

fn consume_bait_after_rare(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let it = item(ctx, state.scratch[S_BAIT_SLOT])?;
    let bait_type = it.type_;
    state.scratch[S_BAIT_TYPE] = bait_type;
    let mut flag = state.scratch[S_FLAG] != 0;
    if bait_type == 2895 {
        flag = rng.next_max(20).map_err(|_| PLAYER_ERR_RNG)? == 0;
    }
    if bait_type == 2673 {
        flag = true;
    }
    if !flag {
        return pull_bobber(state, rng);
    }
    if it.type_ == 4361 || it.type_ == 4362 {
        let (cx, cy) = state.record.center();
        return yield_at(state, F_LADYBUG, cmd_service(SVC_LADYBUG_KILLED, &[(it.type_ == 4362) as i32], &[cx, cy]));
    }
    consume_bait_take(state, ctx, rng)
}

/// `item.stack--; if (item.stack <= 0) item.SetDefaults(0);`, then the pull.
fn consume_bait_take(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let slot = state.scratch[S_BAIT_SLOT];
    let mut it = item(ctx, slot)?;
    it.stack -= 1;
    let empty = it.stack <= 0;
    set_item(state, ctx, slot, it)?;
    if empty {
        return yield_at(state, F_SETDEF, OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(slot).int(0).build()?);
    }
    pull_bobber(state, rng)
}

/// `ItemCheck_CheckFishingBobber_PullBobber(bobber, baitTypeUsed)`.
fn pull_bobber(state: &mut PlayerState, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let index = state.scratch[S_PROJ];
    let who = state.record.who_am_i;
    let local_ai1 = state.scratch_f[SF_LOCAL_AI1];
    if state.scratch[S_BAIT_TYPE] == 2673 {
        if state.input.net_mode != 1 {
            return yield_at(state, F_PULL_SET_AI0, cmd_service(SVC_SPAWN_ON_PLAYER, &[who, 370], &[]));
        }
        return yield_at(state, F_PULL_SET_AI0, net_send(61, who, 370.0, 0.0));
    }
    if local_ai1 < 0.0 {
        let px = state.scratch_f[SF_POS_X] as i32;
        let mut py = state.scratch_f[SF_POS_Y] as i32;
        let num = (0.0f32 - local_ai1) as i32;
        if num == 618 {
            py += 64;
        }
        if state.input.net_mode == 1 {
            return yield_at(state, F_PULL_NET, net_send(130, px / 16, (py / 16) as f32, num as f32));
        }
        return yield_at(state, F_PULL_SET_AI0, cmd_service(SVC_FISHED_OUT_NPC, &[px, py, num], &[]));
    }
    if rng.next_max(7).map_err(|_| PLAYER_ERR_RNG)? == 0 && state.record.acc_fishing_line == 0 {
        return yield_at(state, F_PULL_DONE, bobber_write(index, 1 | 16, 2.0, 0.0, 0.0));
    }
    yield_at(state, F_PULL_DONE, bobber_write(index, 2 | 16, 0.0, local_ai1, 0.0))
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_ReleaseCritter (pristine 44485).

fn release_critter(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let row = ArgReader::args(state).item()?;
            let s = item(ctx, row)?;
            let who = state.record.who_am_i;
            if s.make_npc == 614 {
                apply_item_time(state, &s);
                let r = &state.record;
                let (px, py, w, h) = ({ r.position_x }, { r.position_y }, { r.width }, { r.height });
                let center_x = px + w as f32 / 2.0;
                let bottom_y = py + h as f32;
                return yield_at(state, 1, cmd_service(SVC_RELEASE_NPC, &[center_x as i32, bottom_y as i32, s.make_npc as i32, s.place_style, who], &[]));
            }
            let (tx, ty) = ({ state.statics.tile_target_x }, { state.statics.tile_target_y });
            if in_tile_interaction_range_simple(state, tx, ty, s.tile_boost) {
                let (mx, my) = mouse_world(state, ctx);
                let num = mx as i32;
                let num2 = my as i32;
                let i = num / 16;
                let j = num2 / 16;
                if !crate::tile_grid::projectile_worldgen_solid_tile(i, j).map_err(|_| PLAYER_ERR_GRID)? {
                    apply_item_time(state, &s);
                    return yield_at(state, 1, cmd_service(SVC_RELEASE_NPC, &[num, num2, s.make_npc as i32, s.place_style, who], &[]));
                }
            }
            finish(state, done())
        }
        (1, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `Main.MouseWorld`: the mouse plus the screen position, Y mirrored when `Main.player[Main.myPlayer]` is upside down.
fn mouse_world(state: &PlayerState, ctx: &PlayerContext) -> (f32, f32) {
    let input = &state.input;
    let (mouse_x, mouse_y) = (input.mouse_x, input.mouse_y);
    let (sx, sy) = (input.screen_position_x, input.screen_position_y);
    let x = mouse_x as f32 + sx;
    let mut y = mouse_y as f32 + sy;
    let grav = if input.my_player == state.record.who_am_i { state.record.grav_dir } else { ctx.player(input.my_player).map(|p| p.grav_dir).unwrap_or(1.0) };
    if grav == -1.0 {
        y = sy + input.screen_height as f32 - mouse_y as f32;
    }
    (x, y)
}

// ---------------------------------------------------------------------------------------------------------------------
// Fishing_GetBait (pristine 42664).

fn fishing_get_bait(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut bait_power = 0;
    let mut bait_type = 0;
    for i in 54..58 {
        let it = item(ctx, i)?;
        if it.stack > 0 && it.bait > 0 {
            bait_power = it.bait;
            bait_type = it.type_;
            break;
        }
    }
    if bait_power == 0 && bait_type == 0 {
        for j in 0..50 {
            let it = item(ctx, j)?;
            if it.stack > 0 && it.bait > 0 {
                bait_power = it.bait;
                bait_type = it.type_;
                break;
            }
        }
    }
    finish(state, OutWriter::done().int(bait_power).int(bait_type).build()?)
}

// ---------------------------------------------------------------------------------------------------------------------
// PutItemInInventoryFromItemUsage (pristine 42551).

fn put_item_in_inventory(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let t = ArgReader::args(state).int()?;
            for i in 0..58 {
                let mut it = item(ctx, i)?;
                if it.stack > 0 && it.type_ == t && it.stack < it.max_stack {
                    it.stack += 1;
                    set_item(state, ctx, i, it)?;
                    return finish(state, done());
                }
            }
            let sel = held_row(state);
            if sel >= 0 {
                let held = item(ctx, sel)?;
                // Item.IsAir
                if held.type_ <= 0 || held.stack <= 0 {
                    return yield_at(state, 1, OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(sel).int(t).build()?);
                }
            }
            yield_at(state, 1, cmd_service(SVC_GET_OR_DROP_ITEM, &[t], &[]))
        }
        (1, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// HorsemansBlade_SpawnPumpkin (pristine 42530).

/// `Main.MaxWorldViewSize` (a readonly static).
const MAX_WORLD_VIEW_SIZE: (i32, i32) = (1920, 1200);

fn horsemans_blade_spawn_pumpkin(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let mut a = ArgReader::args(state);
            let npc_index = a.int()?;
            let dmg = a.int()?;
            let kb = a.float()?;
            if !(0..NPC_SLOTS as i32).contains(&npc_index) {
                return Err(PLAYER_ERR_BAD_ARGUMENT);
            }
            let n = ctx.npc(npc_index).ok_or(PLAYER_ERR_TABLE)?;
            let center = (n.position_x + n.width as f32 / 2.0, n.position_y + n.height as f32 / 2.0);
            let (x, y) = MAX_WORLD_VIEW_SIZE;
            let e = |_| PLAYER_ERR_RNG;
            let mut num = rng.next_range(100, 300).map_err(e)?;
            let mut num2 = rng.next_range(100, 300).map_err(e)?;
            num = if rng.next_max(2).map_err(e)? != 0 { num + (x / 2 - num) } else { num - (x / 2 + num) };
            num2 = if rng.next_max(2).map_err(e)? != 0 { num2 + (y / 2 - num2) } else { num2 - (y / 2 + num2) };
            num += state.record.position_x as i32;
            num2 += state.record.position_y as i32;
            let vector = (num as f32, num2 as f32);
            let mut num3 = center.0 - vector.0;
            let mut num4 = center.1 - vector.1;
            let mut num5 = ((num3 * num3 + num4 * num4) as f64).sqrt() as f32;
            num5 = 8.0 / num5;
            num3 *= num5;
            num4 *= num5;
            let mut c = PlayerCommand::new(PLAYER_CMD_SPAWN_PROJECTILE);
            c.floats[0] = num as f32;
            c.floats[1] = num2 as f32;
            c.floats[2] = num3;
            c.floats[3] = num4;
            c.floats[4] = kb;
            c.floats[5] = npc_index as f32;
            c.ints[0] = 321;
            c.ints[1] = dmg;
            c.ints[2] = state.record.who_am_i;
            c.ints[3] = PROJ_SOURCE_ITEM;
            c.ints[4] = -1; // HeldItem
            yield_at(state, 1, c)
        }
        (1, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};
    use crate::player::tests_grid::grid_tiles;
    use crate::tile_grid::TileRecord;

    fn input(w: i32, h: i32) -> PlayerWorldInput {
        PlayerWorldInput { max_tiles_x: w, max_tiles_y: h, my_player: 0, net_mode: 2, world_surface: 100.0, ..PlayerWorldInput::default() }
    }

    fn answer(int_value: i32, bool_value: bool, ints: [i32; 8], floats: [f32; 8]) -> PlayerHostResult {
        PlayerHostResult { int_value, bool_value: bool_value as u8, ints, floats, ..PlayerHostResult::default() }
    }

    #[test]
    fn bait_and_put_item() {
        let mut items = item_table();
        items[10].record.type_ = 2002;
        items[10].record.stack = 3;
        items[10].record.bait = 15;
        items[55].record.type_ = 2675;
        items[55].record.stack = 1;
        items[55].record.bait = 30;
        let (record, facts, inp) = (PlayerRecord::default(), PlayerFacts { selected_item: 2, ..PlayerFacts::default() }, input(10, 10));
        let (status, _, c) = run_item_entry(PLAYER_ENTRY_FISHING_GET_BAIT, PlayerCommand::default(), record, facts, inp, &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_DONE, 30, 2675), "the ammo slots come first");
        items[55].record.stack = 0;
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_FISHING_GET_BAIT, PlayerCommand::default(), record, facts, inp, &mut items);
        assert_eq!(({ c.ints }[0], { c.ints }[1]), (15, 2002));

        // A stack that has room grows natively.
        items[4].record.type_ = 206;
        items[4].record.stack = 1;
        items[4].record.max_stack = 99;
        let (status, _, c) = run_item_entry(PLAYER_ENTRY_PUT_ITEM_IN_INVENTORY_FROM_ITEM_USAGE, OutWriter::done().int(206).build().unwrap(), record, facts, inp, &mut items);
        assert_eq!((status, { c.kind }, { items[4].record.stack }), (0, PLAYER_CMD_DONE, 2));
        // The held slot is air: SetDefaults on it.
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_PUT_ITEM_IN_INVENTORY_FROM_ITEM_USAGE, OutWriter::done().int(207).build().unwrap(), record, facts, inp, &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (0, PLAYER_CMD_CALL, PLAYER_CALL_ITEM_SET_DEFAULTS, 2, 207));
        let (status, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // Otherwise the item is created and given (or dropped) by the host.
        items[2].record.type_ = 1;
        items[2].record.stack = 1;
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_PUT_ITEM_IN_INVENTORY_FROM_ITEM_USAGE, OutWriter::done().int(207).build().unwrap(), record, facts, inp, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_SERVICE, SVC_GET_OR_DROP_ITEM, 207));
    }

    #[test]
    fn pumpkin_draws_in_order_and_spawns() {
        let mut items = item_table();
        let record = PlayerRecord { who_am_i: 0, position_x: 1600.0, position_y: 800.0, ..PlayerRecord::default() };
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_HORSEMANS_BLADE_SPAWN_PUMPKIN, OutWriter::done().int(5).int(40).float(3.5).build().unwrap(), record, PlayerFacts::default(), input(10, 10), &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[3], { c.floats }[4], { c.floats }[5]), (0, PLAYER_CMD_SPAWN_PROJECTILE, 321, 40, PROJ_SOURCE_ITEM, 3.5, 5.0));
        // Four draws: two offsets, then the two side picks. A side pick of 1 puts the pumpkin half a screen away.
        let mut rng = PlayerRng::default().to_rng().unwrap();
        let (a, b) = (rng.next_range(100, 300).unwrap(), rng.next_range(100, 300).unwrap());
        let x = if rng.next_max(2).unwrap() != 0 { 960 } else { a - (960 + a) };
        let y = if rng.next_max(2).unwrap() != 0 { 600 } else { b - (600 + b) };
        assert_eq!(({ c.floats }[0], { c.floats }[1]), ((x + 1600) as f32, (y + 800) as f32));
        assert_eq!(state.rng, PlayerRng::from_rng(&rng));
        let speed = ({ c.floats }[2].powi(2) + { c.floats }[3].powi(2)).sqrt();
        assert!((speed - 8.0).abs() < 1e-3, "the pumpkin flies at 8 px/tick toward the NPC");
        let (status, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    fn water_cell(liquid: u8, kind: u8) -> TileRecord {
        TileRecord { present: 1, liquid, b_header: kind << 5, ..TileRecord::default() }
    }

    fn bucket_record() -> PlayerRecord {
        PlayerRecord { position_x: 80.0, position_y: 80.0, width: 20, height: 42, item_animation: 10, control_use_item: 1, ..PlayerRecord::default() }
    }

    #[test]
    fn empty_bucket_drains_water_and_pulls_neighbors() {
        // 3x3 water around (6, 6): 100 in the target, 200 in each neighbor.
        let _grid = grid_tiles(12, 12, |x, y| {
            if (5..=7).contains(&x) && (5..=7).contains(&y) {
                water_cell(if x == 6 && y == 6 { 100 } else { 200 }, 0)
            } else {
                TileRecord { present: 1, ..TileRecord::default() }
            }
        });
        let mut items = item_table();
        items[0].record.type_ = 205;
        items[0].record.stack = 2;
        let mut inp = input(12, 12);
        inp.net_mode = 0;
        let facts = PlayerFacts { selected_item: 0, ..PlayerFacts::default() };
        // The pump starts with default statics: tile target (0, 0) and range 0 are out of reach.
        let (status, _, c) = run_item_entry(PLAYER_ENTRY_USE_BUCKETS, OutWriter::done().item(0).build().unwrap(), bucket_record(), facts, inp, &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE), "out of reach");
        let (mut state, c) = restart_at(PLAYER_ENTRY_USE_BUCKETS, OutWriter::done().item(0).build().unwrap(), bucket_record(), inp, 6, 6, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_SERVICE, SVC_CURSOR_ICON));
        let (status, s2, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(status, 0);
        state = s2;
        // Bucket consumed, then the filled bucket is put back by CALLing entry 374.
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_PUT_ITEM_IN_INVENTORY_FROM_ITEM_USAGE, 206));
        assert_eq!({ items[0].record.stack }, 1);
        let (_, s2, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        state = s2;
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (PLAYER_CMD_SOUND, 19, 80, 80));
        let (_, s2, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        state = s2;
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3], { c.ints }[4]), (PLAYER_CMD_SERVICE, SVC_TILE_SET_LIQUID, 6, 6, 0, 0));
        let (_, s2, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        state = s2;
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[3]), (PLAYER_CMD_TILE_OP, 1, 0));
        let (_, s2, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        state = s2;
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[3]), (PLAYER_CMD_SERVICE, SVC_WATER_SYNC, 1), "server: Liquid.AddWater");
        // The first neighbor (5, 5) gives 155 of its 200 (the grid still holds the old values: no service ran).
        let (_, s2, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        state = s2;
        assert_eq!(({ c.kind }, { c.ints }[1], { c.ints }[2], { c.ints }[3], { c.ints }[4]), (PLAYER_CMD_SERVICE, 5, 5, 45, 0));
        // Every later neighbor gives 0 (num3 is 255) but is still written, framed and synced.
        let mut writes = 1;
        loop {
            let (status, s2, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
            assert_eq!(status, 0);
            state = s2;
            if c.kind == PLAYER_CMD_DONE {
                break;
            }
            if c.kind == PLAYER_CMD_SERVICE && c.ints[0] == SVC_TILE_SET_LIQUID {
                writes += 1;
                assert_eq!(({ c.ints }[3], { c.ints }[4]), (200, 0));
            }
        }
        assert_eq!(writes, 8);
        assert_eq!(({ state.record.item_time }), 0, "use time 0 in a new Item");
    }

    /// Restart a state at phase 0 (the tests set statics the start call cannot take).
    fn restart(state: &mut PlayerState, items: &mut [PlayerItemRow]) -> PlayerCommand {
        // Resume semantics need a waiting command; run the dispatch directly instead.
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = items.iter().map(|r| std::cell::Cell::new(*r)).collect();
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let inp = state.input;
        let ctx = PlayerContext { input: &inp, players: &ps, npcs: &ns, projectiles: &js, items: &cells };
        let mut rng = state.rng.to_rng().unwrap();
        state.version = PLAYER_STATE_VERSION;
        let c = advance(state, None, &ctx, &mut rng).unwrap();
        state.rng = PlayerRng::from_rng(&rng);
        for (dst, src) in items.iter_mut().zip(cells.iter()) {
            *dst = src.get();
        }
        c
    }

    fn restart_at(entry: i32, args: PlayerCommand, record: PlayerRecord, inp: PlayerWorldInput, tx: i32, ty: i32, items: &mut [PlayerItemRow]) -> (Box<PlayerState>, PlayerCommand) {
        let mut state = Box::new(PlayerState { record, input: inp, args: PlayerCommand { kind: entry as u16, ..args }, ..PlayerState::default() });
        state.statics.tile_target_x = tx;
        state.statics.tile_target_y = ty;
        state.statics.tile_range_x = 5;
        state.statics.tile_range_y = 4;
        let c = restart(&mut state, items);
        (state, c)
    }

    #[test]
    fn water_bucket_pours_and_wrench_places_wire() {
        let _grid = grid_tiles(12, 12, |_, _| TileRecord { present: 1, ..TileRecord::default() });
        let mut items = item_table();
        items[0].record.type_ = 206;
        items[0].record.stack = 1;
        items[0].record.use_time = 15;
        let inp = input(12, 12);
        let (state, c) = restart_at(PLAYER_ENTRY_USE_BUCKETS, OutWriter::done().item(0).build().unwrap(), bucket_record(), inp, 6, 6, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_SERVICE, SVC_CURSOR_ICON));
        let mut state = state;
        let mut seen = Vec::new();
        loop {
            let (status, s2, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
            assert_eq!(status, 0);
            state = s2;
            seen.push(({ c.kind }, { c.ints }[0], { c.ints }[1]));
            if c.kind == PLAYER_CMD_DONE {
                break;
            }
        }
        assert_eq!(
            seen,
            vec![
                (PLAYER_CMD_SOUND, 19, 80),
                (PLAYER_CMD_SERVICE, SVC_TILE_SET_LIQUID, 6),
                (PLAYER_CMD_TILE_OP, 1, 6),
                (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_PUT_ITEM_IN_INVENTORY_FROM_ITEM_USAGE, 205),
                (PLAYER_CMD_DONE, 0, 0),
            ]
        );
        assert_eq!(({ items[0].record.stack }, { state.record.item_time }), (0, 15));

        // Wrench: wire in slot 7, PlaceWire succeeds, the last wire is used up (SetDefaults(0)), then NetMessage 17/5.
        let mut items = item_table();
        items[0].record.type_ = 509;
        items[0].record.stack = 1;
        items[0].record.use_time = 8;
        items[7].record.type_ = 530;
        items[7].record.stack = 1;
        let (state, c) = restart_at(PLAYER_ENTRY_USE_WIRING_TOOLS, OutWriter::done().item(0).build().unwrap(), bucket_record(), inp, 6, 6, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_SERVICE, SVC_CURSOR_ICON));
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_SERVICE, SVC_WIRE_FACTS, 0));
        let (_, state, c) = resume_items(&state, answer(0, false, [1, 0, 0, 0, 0, 0, 0, 0], [0.0; 8]), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3]), (PLAYER_CMD_SERVICE, SVC_WIRE_OP, WIRE_PLACE, 6, 6));
        let (_, state, c) = resume_items(&state, answer(1, true, [0; 8], [0.0; 8]), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (PLAYER_CMD_CALL, PLAYER_CALL_ITEM_SET_DEFAULTS, 7, 0));
        assert_eq!({ items[7].record.stack }, 0);
        let (_, state, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[3], { c.floats }[0]), (PLAYER_CMD_NET_SEND, 17, 5, 6.0));
        assert_eq!({ state.record.item_time }, 8);
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);

        // Wire cutter: the kill chain stops at the first success (KillWire2: net number 11).
        let mut items = item_table();
        items[0].record.type_ = 510;
        items[0].record.stack = 1;
        let (state, _) = restart_at(PLAYER_ENTRY_USE_WIRING_TOOLS, OutWriter::done().item(0).build().unwrap(), bucket_record(), inp, 6, 6, &mut items);
        let (_, state, _) = resume_items(&state, PlayerHostResult::default(), &mut items);
        let (_, mut state, mut c) = resume_items(&state, answer(0, false, [1, 0, 0, 0, 0, 0, 0, 0], [0.0; 8]), &mut items);
        let mut ops = Vec::new();
        while c.kind == PLAYER_CMD_SERVICE {
            ops.push({ c.ints }[1]);
            let ok = c.ints[1] == WIRE_KILL_WIRE2;
            let (_, s2, c2) = resume_items(&state, answer(ok as i32, ok, [0; 8], [0.0; 8]), &mut items);
            state = s2;
            c = c2;
        }
        assert_eq!(ops, vec![WIRE_KILL_ACTUATOR, WIRE_KILL_WIRE4, WIRE_KILL_WIRE3, WIRE_KILL_WIRE2]);
        assert_eq!(({ c.kind }, { c.ints }[3]), (PLAYER_CMD_NET_SEND, 11));
    }

    #[test]
    fn wire_stuff_checks_walls_and_golem() {
        let _grid = grid_tiles(12, 12, |x, _| TileRecord { present: 1, wall: if x == 3 { 350 } else if x == 4 { 87 } else { 0 }, ..TileRecord::default() });
        let mut items = item_table();
        let inp = input(12, 12);
        let rec = PlayerRecord::default();
        let f = PlayerFacts::default();
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_CAN_DO_WIRE_STUFF_HERE, OutWriter::done().int(3).int(5).build().unwrap(), rec, f, inp, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 0), "wall 350");
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_CAN_DO_WIRE_STUFF_HERE, OutWriter::done().int(40).int(5).build().unwrap(), rec, f, inp, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 0), "outside the world");
        let (_, state, c) = run_item_entry(PLAYER_ENTRY_CAN_DO_WIRE_STUFF_HERE, OutWriter::done().int(4).int(5).build().unwrap(), rec, f, inp, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[1]), (PLAYER_CMD_SERVICE, 87));
        let (_, _, c) = resume_items(&state, answer(0, false, [0; 8], [0.0; 8]), &mut items);
        assert_eq!({ c.ints }[0], 0, "lihzahrd wall before Golem");
        let (_, _, c) = resume_items(&state, answer(0, false, [1, 0, 0, 0, 0, 0, 0, 0], [0.0; 8]), &mut items);
        assert_eq!({ c.ints }[0], 1, "after Golem");
    }

    #[test]
    fn bobber_pull_consumes_bait_and_sets_ai() {
        let mut items = item_table();
        items[0].record.fishing_pole = 10;
        items[20].record.type_ = 2002;
        items[20].record.stack = 1;
        items[20].record.bait = 15;
        let record = PlayerRecord { who_am_i: 0, ..PlayerRecord::default() };
        let inp = input(10, 10);
        // A pole that is not a pole: true at once.
        let mut plain = item_table();
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_PULL_FISHING_BOBBERS, OutWriter::done().item(0).build().unwrap(), record, PlayerFacts::default(), inp, &mut plain);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 1));
        // No projectiles: true.
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_PULL_FISHING_BOBBERS, OutWriter::done().item(0).build().unwrap(), record, PlayerFacts::default(), inp, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 1));

        // One bobber (projectile 3) with a catch (ai[1] < 0, localAI[1] = item 2290) and bait 2002 in localAI[2].
        let (ps, ns, mut js) = crate::player::tests::tables_empty();
        js[3] = PlayerProjectilePeer { active: 1, owner: 0, index: 3, ..PlayerProjectilePeer::default() };
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = items.iter().map(|r| std::cell::Cell::new(*r)).collect();
        let mut state = Box::new(PlayerState { record, input: inp, version: PLAYER_STATE_VERSION, args: PlayerCommand { kind: PLAYER_ENTRY_PULL_FISHING_BOBBERS as u16, ..OutWriter::done().item(0).build().unwrap() }, ..PlayerState::default() });
        let ctx = PlayerContext { input: &inp, players: &ps, npcs: &ns, projectiles: &js, items: &cells };
        let mut rng = UnifiedRandom::new(3);
        let c = advance(&mut state, None, &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_SERVICE, SVC_BOBBER_READ, 3));
        let floats = [0.0, -1.0, 2290.0, 2002.0, 2.0, 160.0, 320.0, 0.0];
        let c = advance(&mut state, Some(&answer(1, true, [1, 0, 0, 0, 0, 0, 0, 0], floats)), &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { c.floats }[0], { c.floats }[2]), (PLAYER_CMD_SERVICE, SVC_BOBBER_WRITE, 3, 1 | 4 | 8, 1.0, -10.0));
        let mut expected = UnifiedRandom::new(3);
        let take = (expected.next_double() as f32) * (1.0 + 15.0 / 6.0) < 1.0;
        let c = advance(&mut state, Some(&PlayerHostResult::default()), &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_SERVICE, SVC_ITEM_RARE, 2290));
        let c = advance(&mut state, Some(&answer(1, false, [0; 8], [0.0; 8])), &ctx, &mut rng).unwrap();
        if take {
            assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (PLAYER_CMD_CALL, PLAYER_CALL_ITEM_SET_DEFAULTS, 20, 0));
            assert_eq!({ cells[20].get().record.stack }, 0);
        }
        let c = if take { advance(&mut state, Some(&PlayerHostResult::default()), &ctx, &mut rng).unwrap() } else { c };
        // The pull: a 1-in-7 escape (no fishing line), else ai[1] = localAI[1].
        let escape = expected.next_max(7).unwrap() == 0;
        let (mask, ai0, ai1) = if escape { (1 | 16, 2.0, 0.0) } else { (2 | 16, 0.0, 2290.0) };
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[2], { c.floats }[0], { c.floats }[1]), (PLAYER_CMD_SERVICE, SVC_BOBBER_WRITE, mask, ai0, ai1));
        let c = advance(&mut state, Some(&PlayerHostResult::default()), &ctx, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 0), "a bobber was out");
    }

    #[test]
    fn release_critter_in_reach_on_open_ground() {
        let _grid = grid_tiles(12, 12, |x, y| crate::player::tests_grid::solid_below(y, if x == 9 { 0 } else { 99 }));
        let mut items = item_table();
        items[0].record.make_npc = 46; // bunny
        items[0].record.place_style = 0;
        items[0].record.use_time = 12;
        let mut inp = input(12, 12);
        inp.mouse_x = 100;
        inp.mouse_y = 100;
        let (state, c) = restart_at(PLAYER_ENTRY_RELEASE_CRITTER, OutWriter::done().item(0).build().unwrap(), bucket_record(), inp, 6, 6, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3]), (PLAYER_CMD_SERVICE, SVC_RELEASE_NPC, 100, 100, 46));
        assert_eq!({ state.record.item_time }, 12);
        // The Lavafly (614) is released at the player's feet regardless of the cursor.
        items[0].record.make_npc = 614;
        let (_, c) = restart_at(PLAYER_ENTRY_RELEASE_CRITTER, OutWriter::done().item(0).build().unwrap(), bucket_record(), inp, 6, 6, &mut items);
        assert_eq!(({ c.ints }[1], { c.ints }[2], { c.ints }[3]), (90, 122, 614));
    }
}
