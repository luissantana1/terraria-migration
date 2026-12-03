//! ABI 32 unit 12 `tiles`. **Every entry is ported and admitted** (200, 201, 203 in N32-003; the rest in this pass).
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_UPDATE_TOUCHING_TILES (192): `UpdateTouchingTiles()`
//! * entry PLAYER_ENTRY_TRY_BOUNCING_BLOCKS (193): `TryBouncingBlocks(bool Falling)`
//! * entry PLAYER_ENTRY_CHECK_CRACKED_BRICK_BREAK (194): `CheckCrackedBrickBreak()`
//! * entry PLAYER_ENTRY_CHECK_ICE_BREAK (195): `CheckIceBreak()`
//! * entry PLAYER_ENTRY_APPLY_TOUCH_DAMAGE (196): `ApplyTouchDamage(int tileId, int x, int y)`
//! * entry PLAYER_ENTRY_BORDERS_MOVEMENT (197): `BordersMovement()`
//! * entry PLAYER_ENTRY_TRY_LANDING_ON_DETONATOR (198): `TryLandingOnDetonator()`
//! * entry PLAYER_ENTRY_UPDATE_NET_OFFSET (199): `UpdateNetOffset(bool fallThrough, bool ignorePlats)`
//! * entry PLAYER_ENTRY_RESIZE_HITBOX (200): `ResizeHitbox()`
//! * entry PLAYER_ENTRY_UPDATE_CONTROL_HOLDS (201): `UpdateControlHolds()`
//! * entry PLAYER_ENTRY_FLOOR_VISUALS (202): `FloorVisuals(bool Falling)` (+ `GetFloorTile`)
//! * entry PLAYER_ENTRY_RESET_FLOOR_FLAGS (203): `ResetFloorFlags()`
//!
//! Source: pristine Player.cs UpdateTouchingTiles 57879-57910, TryBouncingBlocks 35169-35232, CheckCrackedBrickBreak
//! 23503-23574, CheckIceBreak 23576-23600, ApplyTouchDamage 29227-29273, BordersMovement 24234-24316,
//! TryLandingOnDetonator 35155-35167, UpdateNetOffset 28964-28995, ResizeHitbox 29461-29476, UpdateControlHolds
//! 29334-29355, FloorVisuals 23897-23933 + GetFloorTile 23944-23972 (MakeFloorDust 23979-24232 is presentation),
//! ResetFloorFlags 23935-23942. `GetHurtTile` (29204) stays managed: the body reaches it through CALL 132 (it walks the
//! managed `TouchedTiles` list).
//!
//! Ids (`player_unit_id(12, n)`; the C# side is `csharp/common/PortDiag/PlayerUnit12Tiles.cs`):
//!
//! | id     | kind         | what |
//! |--------|--------------|------|
//! | 212000 | presentation | `MakeFloorDust(i1 Falling, i2 type, i3 frameX, i4 frameY, i5 paintColor)` (private, reflection) |
//! | 212001 | presentation | BordersMovement effects, in this order: i1 bit 0 `Main.cameraX = 0`, bit 1 `Main.cameraY = 0`; i2 >= 0 `AchievementsHelper.NotifyProgressionEvent(i2)`; i3 / i4 >= 0 `AchievementsHelper.HandleSpecialEvent(this, i3 / i4)` |
//! | 212100 | service      | read `TouchedTiles`: int_value = Count, ints[0..8] = up to 4 points (x, y) from index i1 |
//! | 212101 | service      | write `TouchedTiles`: i1 = 0 a new list / 1 append, i2 = points in this chunk (0..=4) in floats[0..8] (x, y); i3 = 1 last chunk: then apply the Collision statics i4 = mask, i5 = values (bits [`CS_UP`]..) |
//! | 212102 | service      | set the Collision statics: i1 = mask, i2 = values (bits [`CS_UP`]..) |
//! | 212103 | service      | bool_value = `Main.skyblockWorld` |
//! | 212104 | service      | `Wiring.HitSwitch(i1, i2)` (wiring is tile-grid code: managed until it is ported) |
//!
//! Phases:
//! * UpdateTouchingTiles: 0 computes both `IsClearSpotTest` / `FindCollisionTile` pairs natively and yields the first
//!   212101 chunk; 1 resumes after a chunk (scratch[0] = next chunk; the list is recomputed, it is pure). The native
//!   collision calls also set `Collision.up/down/stair/stairFall/sloping` in pristine (Player.Update reads `up` /
//!   `down` afterwards), so the last chunk carries the statics they wrote; the mask comes from running the chain from
//!   all-false and all-true initial states (a field equal in both was written).
//! * TryBouncingBlocks: 0 (no draw) yields 212100; 1 scans the answered points (scratch[0] = start index); 2 after
//!   CALL 40 FloorVisuals.
//! * CheckCrackedBrickBreak: 0 draws `Main.rand.Next(2, 12)` twice natively, then the first scan (scratch: 0 num,
//!   1 num2, 2 num3, 3 i, 4 j, 5 flag; extra[0..4] the inflated rect; scratch_f[0] = (position + velocity).X); 1 after a
//!   NET_SEND 13 of the first scan; 2 after a KillTile of the second scan, 3 after its NET_SEND 17 (clients only).
//! * CheckIceBreak: 0 start and scan (scratch: 1 num2, 2 num3, 3 i, 4 j); 1 after a KillTile; 2 after its NET_SEND.
//! * ApplyTouchDamage: 0 (`Main.DamageVar` draws natively) CALL 96 Hurt; 1 after Hurt (scratch[0] = flag); 2 after
//!   AddBuff 67; 3 after AddBuff 30 (its `Main.rand.Next(600, 1200)` drawn natively); 4 after AddBuff 68; 5 after the
//!   KillTile; 6 after its NET_SEND 17.
//! * BordersMovement: 0 start; 1 after a flush of the pending 212001 before KillMe(19); 2 after KillMe(19); 3 after
//!   212103; 4 after a flush before KillMe(21); 5 after KillMe(21); 6 after the final 212001. Pending effects: scratch[4]
//!   camera mask, scratch[5] progression id, scratch[6..8] special ids (-1 none); scratch[0] = skyblockWorld.
//! * TryLandingOnDetonator: 0; 1 after 212104; 2 after NET_SEND 59.
//! * UpdateNetOffset: 0; 1 after 212102 (sent when `TileCollision` ran: it writes `Collision.up/down`).
//! * FloorVisuals: 0; 1 after CALL 93 AddBuff(120, 180); 2 after 212000.
//!
//! Approximations: `DebugOptions.noLimits`, `DebugOptions.FakeNetOffset` and `DebugOptions.NoDamageVar` (debug chat
//! commands) are taken as their defaults. `Main.tileBouncy`, `TileID.Sets.CrackedBricks`, `IceSkateSlippery`,
//! `Conversion.Sand/Sandstone/HardenedSand` and `TouchDamageDestroyTile` are pristine's constant sets, written out here.
//! A null `Main.tile` entry that pristine would create (`GetFloorTile`) or dereference is an error (the entry runs
//! managed); `Framing.GetTileSafely` reads a null entry as an empty tile without storing it.

use super::*;
use crate::tile_grid::{TrsCollisionState, TrsPoint};

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

pub const P_MAKE_FLOOR_DUST: i32 = player_unit_id(PLAYER_UNIT_TILES, 0);
pub const P_BORDERS_EFFECTS: i32 = player_unit_id(PLAYER_UNIT_TILES, 1);
pub const S_TOUCHED_TILES_READ: i32 = player_unit_id(PLAYER_UNIT_TILES, 100);
pub const S_TOUCHED_TILES_WRITE: i32 = player_unit_id(PLAYER_UNIT_TILES, 101);
pub const S_COLLISION_STATICS: i32 = player_unit_id(PLAYER_UNIT_TILES, 102);
pub const S_SKYBLOCK_WORLD: i32 = player_unit_id(PLAYER_UNIT_TILES, 103);
pub const S_HIT_SWITCH: i32 = player_unit_id(PLAYER_UNIT_TILES, 104);

/// Collision statics bits (212101 / 212102 masks and values).
pub const CS_UP: i32 = 1 << 0;
pub const CS_DOWN: i32 = 1 << 1;
pub const CS_STAIR: i32 = 1 << 2;
pub const CS_STAIR_FALL: i32 = 1 << 3;
pub const CS_SLOPING: i32 = 1 << 4;

/// Points per 212100 / 212101 chunk.
const CHUNK: usize = 4;

/// Per-entry admission: every entry is done.
pub fn admits(entry: i32) -> bool {
    ADMITTED
        || matches!(
            entry,
            PLAYER_ENTRY_UPDATE_TOUCHING_TILES
                | PLAYER_ENTRY_TRY_BOUNCING_BLOCKS
                | PLAYER_ENTRY_CHECK_CRACKED_BRICK_BREAK
                | PLAYER_ENTRY_CHECK_ICE_BREAK
                | PLAYER_ENTRY_APPLY_TOUCH_DAMAGE
                | PLAYER_ENTRY_BORDERS_MOVEMENT
                | PLAYER_ENTRY_TRY_LANDING_ON_DETONATOR
                | PLAYER_ENTRY_UPDATE_NET_OFFSET
                | PLAYER_ENTRY_RESIZE_HITBOX
                | PLAYER_ENTRY_UPDATE_CONTROL_HOLDS
                | PLAYER_ENTRY_FLOOR_VISUALS
                | PLAYER_ENTRY_RESET_FLOOR_FLAGS
        )
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    // Phase 0 is entered without a host answer; every later phase needs one.
    match (state.phase, host) {
        (0, Some(_)) => return Err(PLAYER_ERR_BAD_STATE),
        (p, None) if p != 0 => return Err(PLAYER_ERR_BAD_STATE),
        (_, Some(h)) if h.status != 0 => return Err(PLAYER_ERR_BAD_HOST),
        _ => {}
    }
    match state.args.kind as i32 {
        PLAYER_ENTRY_RESIZE_HITBOX => {
            resize_hitbox(&mut state.record, &state.facts);
            finish(state, done())
        }
        PLAYER_ENTRY_RESET_FLOOR_FLAGS => {
            reset_floor_flags(&mut state.record);
            finish(state, done())
        }
        PLAYER_ENTRY_UPDATE_CONTROL_HOLDS => update_control_holds(state, ctx),
        PLAYER_ENTRY_UPDATE_TOUCHING_TILES => update_touching_tiles(state, ctx),
        PLAYER_ENTRY_TRY_BOUNCING_BLOCKS => try_bouncing_blocks(state, host),
        PLAYER_ENTRY_CHECK_CRACKED_BRICK_BREAK => check_cracked_brick_break(state, ctx, rng),
        PLAYER_ENTRY_CHECK_ICE_BREAK => check_ice_break(state, ctx),
        PLAYER_ENTRY_APPLY_TOUCH_DAMAGE => apply_touch_damage(state, host, ctx, rng),
        PLAYER_ENTRY_BORDERS_MOVEMENT => borders_movement(state, host, ctx),
        PLAYER_ENTRY_TRY_LANDING_ON_DETONATOR => try_landing_on_detonator(state, ctx),
        PLAYER_ENTRY_UPDATE_NET_OFFSET => update_net_offset(state, ctx),
        PLAYER_ENTRY_FLOOR_VISUALS => floor_visuals(state, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Tile reads.

/// One `Main.tile` cell as this unit reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cell {
    active: bool,
    nactive: bool,
    tile_type: u16,
    slope: u8,
    frame_x: i16,
    frame_y: i16,
    /// `color()` (paint).
    color: u8,
    /// `Main.tileSolid[type]`.
    solid: bool,
}

/// `Main.tile[x, y]`: `None` for a null entry; an index outside the grid (C# throws) or no native grid is an error.
fn tile_at(x: i32, y: i32) -> Result<Option<Cell>, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
        return Err(PLAYER_ERR_GRID);
    }
    let t = g.records[x as usize * g.height + y as usize];
    if t.present == 0 {
        return Ok(None);
    }
    let s = t.s_header;
    let tile_type = t.tile_type;
    Ok(Some(Cell {
        active: s & 0x20 != 0,
        nactive: s & 0x60 == 0x20,
        tile_type,
        slope: ((s & 0x7000) >> 12) as u8,
        frame_x: t.frame_x,
        frame_y: t.frame_y,
        color: (s & 0x1F) as u8,
        solid: g.solid.get(tile_type as usize).copied().unwrap_or(0) != 0,
    }))
}

/// `WorldGen.SolidTile(x, y)`.
fn solid_tile(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid(0, x, y).map_err(|_| PLAYER_ERR_GRID)
}

/// `WorldGen.SolidTileAllowBottomSlope(x, y)`.
fn solid_tile_allow_bottom_slope(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid(crate::tile_grid::WG_SOLID_TILE_ALLOW_BOTTOM_SLOPE, x, y).map_err(|_| PLAYER_ERR_GRID)
}

/// `WorldGen.InWorld(x, y, fluff)`.
pub(super) fn in_world(input: &PlayerWorldInput, x: i32, y: i32, fluff: i32) -> bool {
    !(x < fluff || x >= input.max_tiles_x - fluff || y < fluff || y >= input.max_tiles_y - fluff)
}

/// `TileID.Sets.TouchDamageImmediate / TouchDamageHot / TouchDamageBleeding / Suffocate [type]` (an index outside the
/// sets is an error, as in C#).
fn touch_rules(tile_type: i32) -> Result<(i32, bool, bool, bool), i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    let t = usize::try_from(tile_type).map_err(|_| PLAYER_ERR_BAD_ARGUMENT)?;
    let immediate = *g.touch_damage_immediate.get(t).ok_or(PLAYER_ERR_GRID)?;
    let hot = *g.touch_damage_hot.get(t).ok_or(PLAYER_ERR_GRID)? != 0;
    let bleeding = *g.touch_damage_bleeding.get(t).ok_or(PLAYER_ERR_GRID)? != 0;
    let suffocate = *g.suffocate.get(t).ok_or(PLAYER_ERR_GRID)? != 0;
    Ok((immediate, hot, bleeding, suffocate))
}

/// `Main.tileBouncy` (content_sets).
fn tile_bouncy(t: u16) -> bool {
    crate::content_sets::main::TILE_BOUNCY.get(t as i32) != 0
}

/// `TileID.Sets.CrackedBricks`.
fn cracked_brick(t: u16) -> bool {
    crate::content_sets::tile::CRACKED_BRICKS.get(t as i32) != 0
}

/// `TileID.Sets.IceSkateSlippery`.
fn ice_skate_slippery(t: i32) -> bool {
    crate::content_sets::tile::ICE_SKATE_SLIPPERY.get(t) != 0
}

/// `TileID.Sets.Conversion.Sand || Sandstone || HardenedSand`.
fn sandy(t: i32) -> bool {
    let t = t as i32;
    use crate::content_sets::tile::{CONVERSION_HARDENED_SAND, CONVERSION_SAND, CONVERSION_SANDSTONE};
    CONVERSION_SAND.get(t) != 0 || CONVERSION_SANDSTONE.get(t) != 0 || CONVERSION_HARDENED_SAND.get(t) != 0
}

/// `TileID.Sets.TouchDamageDestroyTile`.
fn touch_damage_destroy_tile(t: i32) -> bool {
    crate::content_sets::tile::TOUCH_DAMAGE_DESTROY_TILE.get(t) != 0
}

// ---------------------------------------------------------------------------------------------------------------------
// Small math and commands.

/// FNA `Vector2.Length()` (Math.Sqrt in double).
fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `Vector2.SafeNormalize(Vector2.Zero)` with FNA's `Normalize` (a reciprocal multiply).
fn safe_normalize(x: f32, y: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        return (0.0, 0.0);
    }
    let inverse = 1.0f32 / (((x * x + y * y) as f64).sqrt() as f32);
    (x * inverse, y * inverse)
}

/// `MathHelper.Clamp(value, min, max)`.
fn clamp(value: f32, min: f32, max: f32) -> f32 {
    let value = if value > max { max } else { value };
    if value < min { min } else { value }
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

/// `WorldGen.KillTile(x, y)` (fail, effectOnly, noItem false).
pub(super) fn kill_tile(x: i32, y: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_TILE_OP);
    c.ints[0] = 0;
    c.ints[1] = x;
    c.ints[2] = y;
    c
}

/// CALL 93 `AddBuff(type, time)` (fromNetPvP false).
fn add_buff(buff: i32, time: i32) -> PlayerCommand {
    let mut c = call(PLAYER_CALL_ADD_BUFF);
    c.ints[1] = buff;
    c.ints[2] = time;
    c.ints[3] = 0;
    c
}

/// CALL 146 `KillMe(PlayerDeathReason.ByOther(reason), 10.0, 0)`.
pub(super) fn kill_me(reason: i32) -> PlayerCommand {
    let mut c = call(PLAYER_CALL_KILL_ME_BY_OTHER);
    let (lo, hi) = f64_to_ints(10.0);
    c.ints[1] = reason;
    c.ints[2] = 0;
    c.ints[3] = 0;
    c.ints[4] = lo;
    c.ints[5] = hi;
    c.floats[0] = 10.0;
    c
}

/// The host's answer (phase > 0 always has one; checked in `advance`).
fn answer(host: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    host.ok_or(PLAYER_ERR_BAD_STATE)
}

// ---------------------------------------------------------------------------------------------------------------------
// The small one-phase entries (N32-003).

/// `ResizeHitbox()` (pristine 29461): feet stay put while the box becomes 20 x (42 + HeightOffsetBoost), or the mount's
/// `Delegations.PlayerSize` size when it answers one.
pub fn resize_hitbox(r: &mut PlayerRecord, f: &PlayerFacts) {
    r.position_y += r.height as f32;
    r.width = 20;
    r.height = 42 + f.height_offset_boost();
    if f.mount_active() && f.mount(PLAYER_MOUNT_SIZE_OVERRIDE) {
        r.width = f.mount_size_x;
        r.height = f.mount_size_y;
    }
    r.position_y -= r.height as f32;
}

/// `ResetFloorFlags()` (pristine 23935).
pub fn reset_floor_flags(r: &mut PlayerRecord) {
    r.slippy = 0;
    r.slippy2 = 0;
    r.sticky = 0;
    r.powerrun = 0;
    r.running_on_sand = 0;
}

/// `UpdateControlHolds()` (pristine 29334).
fn update_control_holds(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    if r.who_am_i == ctx.input.my_player && state.facts.held(PLAYER_HELD_FLEXIBLE_WAND) {
        if r.control_up != 0 && r.release_up != 0 {
            state.statics.flexible_wand_cycle_offset -= 1;
        }
        if r.control_down != 0 && r.release_down != 0 {
            state.statics.flexible_wand_cycle_offset += 1;
        }
    }
    r.release_up = (r.control_up == 0) as u8;
    finish(state, done())
}

// ---------------------------------------------------------------------------------------------------------------------
// UpdateTouchingTiles (pristine 57879).

/// The touched tiles and the Collision statics the collision calls wrote (mask, values).
struct Touching {
    points: Vec<(i32, i32)>,
    mask: i32,
    bits: i32,
}

fn cs_bits(s: &TrsCollisionState) -> i32 {
    let mut b = 0;
    if s.up != 0 {
        b |= CS_UP;
    }
    if s.down != 0 {
        b |= CS_DOWN;
    }
    if s.stair != 0 {
        b |= CS_STAIR;
    }
    if s.stair_fall != 0 {
        b |= CS_STAIR_FALL;
    }
    if s.sloping != 0 {
        b |= CS_SLOPING;
    }
    b
}

/// `Collision.IsClearSpotTest(position, magnitude, w, h, false, false, gravDir, true, true)`.
fn is_clear_spot(input: &PlayerWorldInput, x: f32, y: f32, mag: f32, w: i32, h: i32, grav: i32, s: &mut TrsCollisionState) -> Result<bool, i32> {
    let mut result = 0;
    let mut out = TrsCollisionState::default();
    let status = crate::tile_grid::trs_is_clear_spot(x, y, mag, w, h, 0, 0, grav, 1, 1, input.max_tiles_x, input.max_tiles_y, *s, &mut result, &mut out);
    if status != 0 {
        return Err(PLAYER_ERR_GRID);
    }
    *s = out;
    Ok(result != 0)
}

/// `Collision.FindCollisionTile(dir, position, magnitude, w, h, false, false, gravDir, true, slopes)`.
fn find_collision_tile(input: &PlayerWorldInput, dir: i32, x: f32, y: f32, mag: f32, w: i32, h: i32, grav: i32, slopes: bool, s: &mut TrsCollisionState) -> Result<Vec<(i32, i32)>, i32> {
    let mut buf = vec![TrsPoint::default(); 256];
    let mut count = 0;
    let mut out = TrsCollisionState::default();
    let status = crate::tile_grid::trs_find_collision_tiles(dir, x, y, mag, w, h, 0, 0, grav, 1, slopes as i32, input.max_tiles_x, input.max_tiles_y, *s, buf.as_mut_ptr(), buf.len() as i32, &mut count, &mut out);
    if status != 0 || count < 0 || count as usize > buf.len() {
        return Err(PLAYER_ERR_GRID);
    }
    *s = out;
    Ok(buf[..count as usize].iter().map(|p| (p.x, p.y)).collect())
}

/// The pristine body from a given initial Collision state: (TouchedTiles, final state).
fn touching_from(r: &PlayerRecord, input: &PlayerWorldInput, initial: TrsCollisionState) -> Result<(Vec<(i32, i32)>, TrsCollisionState), i32> {
    let mut s = initial;
    let grav = r.grav_dir as i32;
    let (w, h) = (r.width, r.height);
    let (px, py, vx, vy) = (r.position_x, r.position_y, r.velocity_x, r.velocity_y);
    // `Math.Sign(velocity.Y) == 1 ? 2 : 3`; Math.Sign throws on NaN.
    let direction = || if vy.is_nan() { Err(PLAYER_ERR_BAD_STATE) } else { Ok(if vy > 0.0 { 2 } else { 3 }) };
    let (nx, ny) = (px + vx, py + vy);
    let mut list: Option<Vec<(i32, i32)>> = None;
    let mut list2: Option<Vec<(i32, i32)>> = None;
    if !is_clear_spot(input, nx, ny, 16.0, w, h, grav, &mut s)? {
        list = Some(find_collision_tile(input, direction()?, nx, ny, 16.0, w, h, grav, false, &mut s)?);
    }
    let mag = vy.abs();
    if !is_clear_spot(input, px, py, mag, w, h, grav, &mut s)? {
        list2 = Some(find_collision_tile(input, direction()?, px, py, mag, w, h, grav, true, &mut s)?);
    }
    if let (Some(a), Some(b)) = (list.as_mut(), list2.as_ref()) {
        for p in b {
            if !a.contains(p) {
                a.push(*p);
            }
        }
    }
    if list.is_none() && list2.is_some() {
        list = list2;
    }
    Ok((list.unwrap_or_default(), s))
}

fn touching(r: &PlayerRecord, input: &PlayerWorldInput) -> Result<Touching, i32> {
    let zeros = TrsCollisionState::default();
    let ones = TrsCollisionState { up: 1, down: 1, stair: 1, stair_fall: 1, sloping: 1 };
    let (points, a) = touching_from(r, input, zeros)?;
    let (_, b) = touching_from(r, input, ones)?;
    // A static left as it was keeps the initial value: it differs between the two runs.
    let (ba, bb) = (cs_bits(&a), cs_bits(&b));
    let mask = !(ba ^ bb) & (CS_UP | CS_DOWN | CS_STAIR | CS_STAIR_FALL | CS_SLOPING);
    Ok(Touching { points, mask, bits: ba & mask })
}

fn update_touching_tiles(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let chunk = match state.phase {
        0 => 0,
        1 => state.scratch[0],
        _ => return Err(PLAYER_ERR_BAD_STATE),
    };
    let t = touching(&state.record, ctx.input)?;
    let chunks = t.points.len().div_ceil(CHUNK).max(1) as i32;
    if chunk >= chunks {
        return finish(state, done());
    }
    let start = chunk as usize * CHUNK;
    let part = &t.points[start..(start + CHUNK).min(t.points.len())];
    let mut c = service(S_TOUCHED_TILES_WRITE);
    c.ints[1] = (chunk > 0) as i32;
    c.ints[2] = part.len() as i32;
    for (k, (x, y)) in part.iter().enumerate() {
        c.floats[2 * k] = *x as f32;
        c.floats[2 * k + 1] = *y as f32;
    }
    if chunk == chunks - 1 {
        c.ints[3] = 1;
        c.ints[4] = t.mask;
        c.ints[5] = t.bits;
    }
    state.scratch[0] = chunk + 1;
    yield_at(state, 1, c)
}

// ---------------------------------------------------------------------------------------------------------------------
// TryBouncingBlocks (pristine 35169). `flag` and `flag2` are constant false in pristine, so the Keybrand branch is dead.

fn read_touched(state: &mut PlayerState, start: i32) -> Result<PlayerCommand, i32> {
    state.scratch[0] = start;
    let mut c = service(S_TOUCHED_TILES_READ);
    c.ints[1] = start;
    yield_at(state, 1, c)
}

fn try_bouncing_blocks(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let r = &state.record;
            let vy = r.velocity_y;
            if !(r.wet == 0 && r.shimmering == 0 && (vy >= 5.0 || vy <= -5.0)) {
                return finish(state, done());
            }
            read_touched(state, 0)
        }
        1 => {
            let h = answer(host)?;
            let count = h.int_value;
            let points = { h.ints };
            let start = state.scratch[0];
            let end = count.min(start + CHUNK as i32);
            let mut found = None;
            for k in start..end {
                let o = ((k - start) * 2) as usize;
                let (x, y) = (points[o], points[o + 1]);
                if let Some(c) = tile_at(x, y)? {
                    if c.active && c.nactive && tile_bouncy(c.tile_type) {
                        found = Some(y);
                        break;
                    }
                }
            }
            let Some(num3) = found else {
                if end < count {
                    return read_touched(state, end);
                }
                return finish(state, done());
            };
            let r = &mut state.record;
            r.velocity_y *= -0.8;
            if r.control_jump != 0 {
                r.velocity_y = clamp(r.velocity_y, -13.0, 13.0);
            }
            r.position_y = (num3 * 16 - if r.velocity_y < 0.0 { r.height } else { -16 }) as f32;
            let mut c = call(PLAYER_CALL_FLOOR_VISUALS);
            c.ints[1] = ({ state.args.ints }[0] != 0) as i32;
            yield_at(state, 2, c)
        }
        2 => {
            let r = &mut state.record;
            r.velocity_y = clamp(r.velocity_y, -20.0, 20.0);
            if r.velocity_y * r.grav_dir < 0.0 {
                r.fall_start = r.position_y as i32 / 16;
            }
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// CheckCrackedBrickBreak (pristine 23503).

/// `new Rectangle(a).Intersects(b)` for (x, y, w, h).
fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0 + a.2 && a.0 < b.0 + b.2 && b.1 < a.1 + a.3 && a.1 < b.1 + b.3
}

/// `SolidTileAllowBottomSlope(p) && !CrackedBricks[Main.tile[p].type]`.
fn solid_uncracked(x: i32, y: i32) -> Result<bool, i32> {
    if !solid_tile_allow_bottom_slope(x, y)? {
        return Ok(false);
    }
    let c = tile_at(x, y)?.ok_or(PLAYER_ERR_GRID)?;
    Ok(!cracked_brick(c.tile_type))
}

fn check_cracked_brick_break(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let r = state.record;
            let (cx, cy) = r.center();
            if r.shimmering != 0 || !in_world(ctx.input, (cx / 16.0) as i32, (cy / 16.0) as i32, 10) {
                return finish(state, done());
            }
            let mut flag = false;
            if (rng.next_range(2, 12).map_err(|_| PLAYER_ERR_RNG)? as f32) < r.velocity_x.abs() {
                flag = true;
            }
            if (rng.next_range(2, 12).map_err(|_| PLAYER_ERR_RNG)? as f32) < r.velocity_y {
                flag = true;
            }
            if flag && r.velocity_y < 1.0 {
                let (w, h) = (r.width as f32, r.height as f32);
                let by = r.position_y + h + 1.0;
                let tile = |x: f32| ((x as i32) >> 4, (by as i32) >> 4);
                let p = tile(r.position_x + w / 2.0);
                let p2 = tile(r.position_x);
                let p3 = tile(r.position_x + w);
                if solid_uncracked(p.0, p.1)? || solid_uncracked(p2.0, p2.1)? || solid_uncracked(p3.0, p3.1)? {
                    flag = false;
                }
            }
            if !flag {
                return finish(state, done());
            }
            let vx = r.position_x + r.velocity_x;
            let num = (vx / 16.0) as i32;
            let num2 = ((vx + r.width as f32) / 16.0) as i32;
            let num3 = ((r.position_y + r.height as f32 + 1.0) / 16.0) as i32;
            state.scratch_f[0] = vx;
            state.scratch = [num, num2, num3, num, num3, 0, 0, 0];
            state.extra[0] = r.position_x as i32 - 1;
            state.extra[1] = r.position_y as i32 - 1;
            state.extra[2] = r.width + 2;
            state.extra[3] = r.height + 2;
            cracked_scan1(state, ctx)
        }
        1 => {
            state.scratch[4] += 1;
            cracked_scan1(state, ctx)
        }
        2 => {
            if ctx.input.net_mode == 1 {
                let (k, l) = (state.scratch[3], state.scratch[4]);
                return yield_at(state, 3, net_send(17, 20, k as f32, l as f32));
            }
            state.scratch[4] += 1;
            cracked_scan2(state)
        }
        3 => {
            state.scratch[4] += 1;
            cracked_scan2(state)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// The first scan, from (scratch[3], scratch[4]): cracked bricks under the feet; NET_SEND 13 for each.
fn cracked_scan1(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let (num2, num3) = (state.scratch[1], state.scratch[2]);
    let rect = (state.extra[0], state.extra[1], state.extra[2], state.extra[3]);
    let (mut i, mut j) = (state.scratch[3], state.scratch[4]);
    while i <= num2 {
        while j <= num3 + 1 && in_world(ctx.input, i, j, 0) {
            let Some(c) = tile_at(i, j)? else { break };
            if c.nactive && !solid_tile(i, j - 1)? && cracked_brick(c.tile_type) && intersects((i * 16, j * 16, 16, 16), rect) {
                state.scratch[5] = 1;
                if state.record.velocity_y > 1.0 {
                    state.record.velocity_y = 1.0;
                }
                state.scratch[3] = i;
                state.scratch[4] = j;
                let who = state.record.who_am_i;
                return yield_at(state, 1, net_send(13, who, 0.0, 0.0));
            }
            j += 1;
        }
        i += 1;
        j = num3;
    }
    if state.scratch[5] == 0 {
        return finish(state, done());
    }
    let vx = state.scratch_f[0];
    let num = ((vx - 16.0 - 8.0) / 16.0) as i32;
    let num2 = ((vx + state.record.width as f32 + 16.0 + 8.0) / 16.0) as i32;
    state.scratch[0] = num;
    state.scratch[1] = num2;
    state.scratch[3] = num;
    state.scratch[4] = num3;
    cracked_scan2(state)
}

/// The second scan, from (scratch[3], scratch[4]): KillTile every cracked brick around.
fn cracked_scan2(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let (num2, num3) = (state.scratch[1], state.scratch[2]);
    let (mut k, mut l) = (state.scratch[3], state.scratch[4]);
    while k <= num2 {
        while l <= num3 + 2 {
            let c = tile_at(k, l)?.ok_or(PLAYER_ERR_GRID)?; // pristine dereferences without a null check
            if c.nactive && !solid_tile(k, l - 1)? && cracked_brick(c.tile_type) {
                state.scratch[3] = k;
                state.scratch[4] = l;
                return yield_at(state, 2, kill_tile(k, l));
            }
            l += 1;
        }
        k += 1;
        l = num3;
    }
    finish(state, done())
}

// ---------------------------------------------------------------------------------------------------------------------
// CheckIceBreak (pristine 23576).

fn check_ice_break(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let r = state.record;
            if !(r.velocity_y > 7.0) {
                return finish(state, done());
            }
            let vx = r.position_x + r.velocity_x;
            let num = (vx / 16.0) as i32;
            let num2 = ((vx + r.width as f32) / 16.0) as i32;
            let num3 = ((r.position_y + r.height as f32 + 1.0) / 16.0) as i32;
            state.scratch = [num, num2, num3, num, num3, 0, 0, 0];
            ice_scan(state)
        }
        1 => {
            if ctx.input.net_mode == 1 {
                let (i, j) = (state.scratch[3], state.scratch[4]);
                return yield_at(state, 2, net_send(17, 0, i as f32, j as f32));
            }
            state.scratch[4] += 1;
            ice_scan(state)
        }
        2 => {
            state.scratch[4] += 1;
            ice_scan(state)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn ice_scan(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let (num2, num3) = (state.scratch[1], state.scratch[2]);
    let (mut i, mut j) = (state.scratch[3], state.scratch[4]);
    while i <= num2 {
        while j <= num3 + 1 {
            let Some(c) = tile_at(i, j)? else { break };
            if c.nactive && c.tile_type == 162 && !solid_tile(i, j - 1)? {
                state.scratch[3] = i;
                state.scratch[4] = j;
                return yield_at(state, 1, kill_tile(i, j));
            }
            j += 1;
        }
        i += 1;
        j = num3;
    }
    finish(state, done())
}

// ---------------------------------------------------------------------------------------------------------------------
// ApplyTouchDamage (pristine 29227).

/// `Main.DamageVar(dmg, luck)` (pristine Main.cs 67610; `DebugOptions.NoDamageVar` is false).
fn damage_var(dmg: f32, luck: f32, rng: &mut UnifiedRandom) -> Result<i32, i32> {
    let roll = |rng: &mut UnifiedRandom| -> Result<f32, i32> { Ok(dmg * (1.0 + rng.next_range(-15, 16).map_err(|_| PLAYER_ERR_RNG)? as f32 * 0.01)) };
    let mut num = roll(rng)?;
    if luck > 0.0 {
        if (rng.next_double() as f32) < luck {
            let num2 = roll(rng)?;
            if num2 > num {
                num = num2;
            }
        }
    } else if luck < 0.0 && (rng.next_double() as f32) < -luck {
        let num3 = roll(rng)?;
        if num3 < num {
            num = num3;
        }
    }
    Ok((num as f64).round_ties_even() as i32)
}

fn apply_touch_damage(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let [tile_id, x, y, ..] = { state.args.ints };
    let (immediate, hot, bleeding, suffocate) = touch_rules(tile_id)?;
    let mut phase = state.phase;
    loop {
        match phase {
            0 => {
                state.scratch[0] = 0;
                if immediate > 0 {
                    let num = damage_var(immediate as f32, -state.record.luck, rng)?;
                    let mut c = call(PLAYER_CALL_HURT_BY_OTHER);
                    c.ints[1] = 3;
                    c.ints[2] = num;
                    c.ints[3] = 0; // hitDirection
                    c.ints[4] = 0; // pvp
                    c.ints[5] = 0; // quiet
                    c.ints[6] = 0; // Crit
                    c.ints[7] = 0; // ImmunityCooldownID.TileContactDamage
                    return yield_at(state, 1, c);
                }
                phase = 10;
            }
            1 => {
                let h = answer(host)?;
                let ints = { h.ints };
                if ints_to_f64(ints[0], ints[1]) == 0.0 {
                    state.scratch[0] = 1;
                }
                phase = 10;
            }
            10 => {
                if state.scratch[0] == 0 && hot {
                    return yield_at(state, 2, add_buff(67, 20));
                }
                phase = 2;
            }
            2 => {
                if state.scratch[0] == 0 && bleeding {
                    let time = rng.next_range(600, 1200).map_err(|_| PLAYER_ERR_RNG)?;
                    return yield_at(state, 3, add_buff(30, time));
                }
                phase = 3;
            }
            3 => {
                if suffocate {
                    if state.record.suffocate_delay < 5 {
                        state.record.suffocate_delay += 1;
                    } else {
                        return yield_at(state, 4, add_buff(68, 1));
                    }
                } else {
                    state.record.suffocate_delay = 0;
                }
                phase = 4;
            }
            4 => {
                if touch_damage_destroy_tile(tile_id) {
                    return yield_at(state, 5, kill_tile(x, y));
                }
                return finish(state, done());
            }
            5 => {
                if ctx.input.net_mode == 1 && !tile_at(x, y)?.ok_or(PLAYER_ERR_GRID)?.active {
                    return yield_at(state, 6, net_send(17, 4, x as f32, y as f32));
                }
                return finish(state, done());
            }
            6 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// BordersMovement (pristine 24234). `DebugOptions.noLimits` is false.

const BORDER: f32 = 640.0;

fn pending_clear(state: &mut PlayerState) {
    state.scratch[4] = 0;
    state.scratch[5] = -1;
    state.scratch[6] = -1;
    state.scratch[7] = -1;
}

fn pending_any(state: &PlayerState) -> bool {
    state.scratch[4] != 0 || state.scratch[5] >= 0 || state.scratch[6] >= 0
}

fn pending_special(state: &mut PlayerState, id: i32) {
    if state.scratch[6] < 0 {
        state.scratch[6] = id;
    } else {
        state.scratch[7] = id;
    }
}

/// The pending 212001 effects as one command (and cleared).
fn flush(state: &mut PlayerState) -> PlayerCommand {
    let mut c = presentation(P_BORDERS_EFFECTS);
    c.ints[1] = state.scratch[4];
    c.ints[2] = state.scratch[5];
    c.ints[3] = state.scratch[6];
    c.ints[4] = state.scratch[7];
    pending_clear(state);
    c
}

fn borders_movement(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let input = ctx.input;
    match state.phase {
        0 => {
            pending_clear(state);
            let r = &mut state.record;
            let num2 = input.left_world + BORDER;
            if r.position_x < num2 {
                state.scratch[4] |= 1;
                r.position_x = num2;
                r.velocity_x = 0.0;
            }
            let num3 = input.right_world - BORDER - r.width as f32;
            if r.position_x > num3 {
                state.scratch[4] |= 1;
                r.position_x = num3;
                r.velocity_x = 0.0;
            }
            if r.position_y < input.top_world + BORDER {
                state.scratch[4] |= 2;
                if input.has(PLAYER_WORLD_REMIX) || r.forced_gravity > 0 {
                    if r.position_y < input.top_world + BORDER - r.height as f32 && r.dead == 0 {
                        if pending_any(state) {
                            let c = flush(state);
                            return yield_at(state, 1, c);
                        }
                        return yield_at(state, 2, kill_me(19));
                    }
                    borders_top_remix(state, input);
                } else {
                    r.position_y = input.top_world + BORDER;
                    if r.velocity_y < 0.11 {
                        r.velocity_y = 0.11;
                    }
                    r.grav_dir = 1.0;
                    pending_special(state, 11);
                }
            }
            borders_bottom(state, input)
        }
        1 => yield_at(state, 2, kill_me(19)),
        2 => {
            if state.record.who_am_i == input.my_player {
                state.scratch[5] = 44;
            }
            borders_top_remix(state, input);
            borders_bottom(state, input)
        }
        3 => {
            let sky = answer(host)?.bool_value != 0;
            borders_bottom_with(state, input, sky)
        }
        4 => yield_at(state, 5, kill_me(21)),
        5 => {
            borders_clamp_bottom(state, input);
            borders_rest(state, input, true)
        }
        6 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// The remix / forced-gravity top clamp after the KillMe check, then `HandleSpecialEvent(this, 11)`.
fn borders_top_remix(state: &mut PlayerState, input: &PlayerWorldInput) {
    let r = &mut state.record;
    let num4 = (640 / 2) as f32;
    if r.position_y < input.top_world + num4 {
        r.position_y = input.top_world + num4;
        if r.velocity_y < 0.0 {
            r.velocity_y = 0.0;
        }
        r.grav_dir = 1.0;
    }
    pending_special(state, 11);
}

/// `Main.skyblockWorld` is read only when a branch below needs it.
fn borders_bottom(state: &mut PlayerState, input: &PlayerWorldInput) -> Result<PlayerCommand, i32> {
    let r = &state.record;
    let b = input.bottom_world - BORDER;
    if r.position_y > b || r.position_y > b - r.height as f32 {
        return yield_at(state, 3, service(S_SKYBLOCK_WORLD));
    }
    borders_bottom_with(state, input, false)
}

fn borders_bottom_with(state: &mut PlayerState, input: &PlayerWorldInput, sky: bool) -> Result<PlayerCommand, i32> {
    state.scratch[0] = sky as i32;
    if state.record.position_y > input.bottom_world - BORDER {
        if sky && state.record.dead == 0 {
            if pending_any(state) {
                let c = flush(state);
                return yield_at(state, 4, c);
            }
            return yield_at(state, 5, kill_me(21));
        }
        borders_clamp_bottom(state, input);
    }
    borders_rest(state, input, sky)
}

fn borders_clamp_bottom(state: &mut PlayerState, input: &PlayerWorldInput) {
    state.scratch[4] |= 2;
    state.record.position_y = input.bottom_world - BORDER;
    state.record.velocity_y = 0.0;
}

fn borders_rest(state: &mut PlayerState, input: &PlayerWorldInput, sky: bool) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    let flag = r.creative_god_mode != 0 || !sky;
    let h = r.height as f32;
    if flag && r.position_y > input.bottom_world - BORDER - h {
        state.scratch[4] |= 2;
        r.position_y = input.bottom_world - BORDER - h;
        r.velocity_y = 0.0;
    }
    if r.position_y > input.bottom_world - BORDER - 118.0 - h {
        pending_special(state, 10);
    }
    if pending_any(state) {
        let c = flush(state);
        return yield_at(state, 6, c);
    }
    finish(state, done())
}

// ---------------------------------------------------------------------------------------------------------------------
// TryLandingOnDetonator (pristine 35155).

fn try_landing_on_detonator(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let r = state.record;
            if !(r.who_am_i == ctx.input.my_player && r.velocity_y >= 3.0) {
                return finish(state, done());
            }
            let bx = r.position_x + r.width as f32 / 2.0;
            let by = r.position_y + r.height as f32 + 0.01;
            let (x, y) = ((bx as i32) >> 4, (by as i32) >> 4);
            // Framing.GetTileSafely: outside the world or a null entry is a fresh (inactive) tile.
            let tile = if in_world(ctx.input, x, y, 0) { tile_at(x, y)? } else { None };
            let Some(c) = tile else { return finish(state, done()) };
            if c.active && c.tile_type == 411 && c.frame_y == 0 && c.frame_x < 36 {
                state.scratch[0] = x;
                state.scratch[1] = y;
                let mut s = service(S_HIT_SWITCH);
                s.ints[1] = x;
                s.ints[2] = y;
                return yield_at(state, 1, s);
            }
            finish(state, done())
        }
        1 => {
            let (x, y) = (state.scratch[0], state.scratch[1]);
            yield_at(state, 2, net_send(59, x, y as f32, 0.0))
        }
        2 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// UpdateNetOffset (pristine 28964). `DebugOptions.FakeNetOffset` is zero.

fn update_net_offset(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {}
        1 => return finish(state, done()),
        _ => return Err(PLAYER_ERR_BAD_STATE),
    }
    let [fall_through, ignore_plats, ..] = { state.args.ints };
    let r = &mut state.record;
    let num = 0.1f32;
    let mut num2 = 2.0f32;
    let (nx, ny) = (r.net_offset_x, r.net_offset_y);
    let num3 = length(nx, ny);
    if num3 < num2 {
        r.net_offset_x = 0.0;
        r.net_offset_y = 0.0;
        return finish(state, done());
    }
    let mut statics = None;
    if r.ghost == 0 {
        // Player.TileCollision, keeping the Collision.up / down it writes.
        let mut h = r.height;
        if r.on_track != 0 {
            h -= 10;
        }
        let small = r.width <= 16 || h <= 16;
        let (vx, vy) = (r.velocity_x, r.velocity_y);
        let (x, y, up, down) = crate::tile_grid::player_tile_collision(
            r.position_x + nx,
            r.position_y + ny,
            vx,
            vy,
            r.width,
            h,
            fall_through != 0,
            ignore_plats != 0,
            r.grav_dir as i32,
            false,
            false,
            !small,
            ctx.input.max_tiles_x,
            ctx.input.max_tiles_y,
        )
        .map_err(|_| PLAYER_ERR_GRID)?;
        statics = Some((up, down));
        if !(x == vx && y == vy) {
            let (ax, ay) = (vx - x, vy - y);
            let num4 = ax * nx + ay * ny;
            if num4 >= 1.0 {
                let num5 = (ax * ax + ay * ay) * num3 / num4;
                num2 = cs_max_f32(num2, num5 * 1.0001);
            }
        }
    }
    let max_amount = cs_max_f32(num2, num3 * num);
    // netOffset.MoveTowards(Vector2.Zero, max_amount)
    let (dx, dy) = (0.0 - nx, 0.0 - ny);
    if length(dx, dy) < max_amount {
        r.net_offset_x = 0.0;
        r.net_offset_y = 0.0;
    } else {
        let (ux, uy) = safe_normalize(dx, dy);
        r.net_offset_x = nx + ux * max_amount;
        r.net_offset_y = ny + uy * max_amount;
    }
    let Some((up, down)) = statics else { return finish(state, done()) };
    let mut c = service(S_COLLISION_STATICS);
    c.ints[1] = CS_UP | CS_DOWN;
    c.ints[2] = if up { CS_UP } else { 0 } | if down { CS_DOWN } else { 0 };
    yield_at(state, 1, c)
}

// ---------------------------------------------------------------------------------------------------------------------
// FloorVisuals (pristine 23897) + GetFloorTile (23944).

/// `Player.GetFloorTile(x, y)`: a null neighbour would be created by pristine (an error here: the entry runs managed).
fn get_floor_tile(x: i32, y: i32) -> Result<Option<Cell>, i32> {
    let left = tile_at(x - 1, y)?.ok_or(PLAYER_ERR_GRID)?;
    let right = tile_at(x + 1, y)?.ok_or(PLAYER_ERR_GRID)?;
    let mid = tile_at(x, y)?.ok_or(PLAYER_ERR_GRID)?;
    Ok([mid, left, right].into_iter().find(|c| c.nactive && c.solid))
}

/// (num, num2): the tile under the feet.
fn floor_point(r: &PlayerRecord) -> (i32, i32) {
    let num = ((r.position_x + (r.width / 2) as f32) / 16.0) as i32;
    let mut num2 = ((r.position_y + r.height as f32) / 16.0) as i32;
    if r.grav_dir == -1.0 {
        num2 = (r.position_y - 0.1) as i32 / 16;
    }
    (num, num2)
}

fn floor_visuals(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let (num, num2) = floor_point(&state.record);
            let Some(floor) = get_floor_tile(num, num2)? else {
                reset_floor_flags(&mut state.record);
                return finish(state, done());
            };
            let num3 = floor.tile_type as i32;
            let r = &mut state.record;
            r.sticky = (num3 == 229) as u8;
            r.slippy = ice_skate_slippery(num3) as u8;
            r.slippy2 = (num3 == 197) as u8;
            r.powerrun = (num3 == 198) as u8;
            r.running_on_sand = sandy(num3) as u8;
            state.scratch[0] = num;
            state.scratch[1] = num2;
            if (num3 == 666 || num3 == 712) && r.who_am_i == ctx.input.my_player {
                return yield_at(state, 1, add_buff(120, 180));
            }
            floor_dust(state)
        }
        1 => floor_dust(state),
        2 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// The slope check and `MakeFloorDust` (the floor tile is read again: AddBuff does not change tiles).
fn floor_dust(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let (num, num2) = (state.scratch[0], state.scratch[1]);
    let floor = get_floor_tile(num, num2)?.ok_or(PLAYER_ERR_BAD_STATE)?;
    let mut num3 = floor.tile_type as i32;
    let slope = |x: i32| -> Result<u8, i32> { Ok(tile_at(x, num2)?.ok_or(PLAYER_ERR_GRID)?.slope) };
    if slope(num - 1)? != 0 || slope(num)? != 0 || slope(num + 1)? != 0 {
        num3 = -1;
    }
    if state.record.wet == 0 && !state.facts.mount(PLAYER_MOUNT_CART) {
        let mut c = presentation(P_MAKE_FLOOR_DUST);
        c.ints[1] = ({ state.args.ints }[0] != 0) as i32;
        c.ints[2] = num3;
        c.ints[3] = floor.frame_x as i32;
        c.ints[4] = floor.frame_y as i32;
        c.ints[5] = floor.color as i32;
        return yield_at(state, 2, c);
    }
    finish(state, done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{resume, run_entry};
    use crate::player::tests_grid::{grid_tiles, solid_below};

    fn args(ints: &[i32]) -> PlayerCommand {
        let mut c = PlayerCommand::default();
        for (k, v) in ints.iter().enumerate() {
            c.ints[k] = *v;
        }
        c
    }

    fn world(w: i32, h: i32) -> PlayerWorldInput {
        PlayerWorldInput { max_tiles_x: w, max_tiles_y: h, my_player: 255, ..PlayerWorldInput::default() }
    }

    /// Solid rules for types 0..1024: type 0 (dirt) and `extra` are solid.
    fn solid_rules(extra: &[usize]) {
        let mut solid = [0u8; 1024];
        solid[0] = 1;
        for t in extra {
            solid[*t] = 1;
        }
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), zero.as_ptr(), 1024), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_closed_door_rules(zero.as_ptr(), 1024), 0);
    }

    fn touch_tables(immediate_type: usize, immediate: i32, hot_type: usize, suffocate_type: usize) {
        let conveyor = [0i8; 1024];
        let zero = [0u8; 1024];
        let mut imm = [0i32; 1024];
        imm[immediate_type] = immediate;
        let mut hot = [0u8; 1024];
        hot[hot_type] = 1;
        let mut suff = [0u8; 1024];
        suff[suffocate_type] = 1;
        assert_eq!(crate::tile_grid::trs_tile_grid_set_collision_completion_rules(conveyor.as_ptr(), zero.as_ptr(), zero.as_ptr(), suff.as_ptr(), imm.as_ptr(), hot.as_ptr(), 1024), 0);
    }

    fn host() -> PlayerHostResult {
        PlayerHostResult::default()
    }

    #[test]
    fn resize_keeps_the_feet_and_honours_the_mount() {
        let r = PlayerRecord { position_y: 100.0, height: 50, width: 30, ..PlayerRecord::default() };
        let (status, s, _) = run_entry(PLAYER_ENTRY_RESIZE_HITBOX, PlayerCommand::default(), r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!((status, { s.record.width }, { s.record.height }, { s.record.position_y }), (0, 20, 42, 108.0));
        let stool = PlayerFacts { helper_flags: PLAYER_HELPER_STOOL_IN_USE, stool_height_boost: 12, ..PlayerFacts::default() };
        let (_, s, _) = run_entry(PLAYER_ENTRY_RESIZE_HITBOX, PlayerCommand::default(), r, stool, PlayerWorldInput::default());
        assert_eq!(({ s.record.height }, { s.record.position_y }), (54, 96.0));
        let mount = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE | PLAYER_MOUNT_SIZE_OVERRIDE, mount_height_boost: 30, mount_size_x: 40, mount_size_y: 20, ..PlayerFacts::default() };
        let (_, s, _) = run_entry(PLAYER_ENTRY_RESIZE_HITBOX, PlayerCommand::default(), r, mount, PlayerWorldInput::default());
        assert_eq!(({ s.record.width }, { s.record.height }, { s.record.position_y }), (40, 20, 130.0));
    }

    #[test]
    fn floor_flags_reset() {
        let r = PlayerRecord { slippy: 1, slippy2: 1, sticky: 1, powerrun: 1, running_on_sand: 1, ice_skate: 1, ..PlayerRecord::default() };
        let (_, s, _) = run_entry(PLAYER_ENTRY_RESET_FLOOR_FLAGS, PlayerCommand::default(), r, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!(({ s.record.slippy }, { s.record.sticky }, { s.record.running_on_sand }, { s.record.ice_skate }), (0, 0, 0, 1));
    }

    #[test]
    fn control_holds_release_up_and_wand_offset() {
        // A remote player (the server's case): the wand offset is untouched, releaseUp follows controlUp.
        let r = PlayerRecord { who_am_i: 0, control_up: 1, release_up: 1, control_down: 1, release_down: 1, ..PlayerRecord::default() };
        let input = PlayerWorldInput { my_player: 255, ..PlayerWorldInput::default() };
        let wand = PlayerFacts { held_flags: PLAYER_HELD_FLEXIBLE_WAND, ..PlayerFacts::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_UPDATE_CONTROL_HOLDS, PlayerCommand::default(), r, wand, input);
        assert_eq!((status, { c.kind }, { s.record.release_up }, { s.statics.flexible_wand_cycle_offset }), (0, PLAYER_CMD_DONE, 0, 0));
        // The local player with a wand, up and down both pressed after release: -1 then +1.
        let local = PlayerWorldInput { my_player: 0, ..input };
        let (_, s, _) = run_entry(PLAYER_ENTRY_UPDATE_CONTROL_HOLDS, PlayerCommand::default(), PlayerRecord { release_down: 0, ..r }, wand, local);
        assert_eq!({ s.statics.flexible_wand_cycle_offset }, -1);
        let (_, s, _) = run_entry(PLAYER_ENTRY_UPDATE_CONTROL_HOLDS, PlayerCommand::default(), PlayerRecord { control_up: 0, ..r }, wand, local);
        assert_eq!(({ s.statics.flexible_wand_cycle_offset }, { s.record.release_up }), (1, 1));
    }

    #[test]
    fn floor_visuals_reads_the_floor_and_yields_the_dust() {
        // Ice (161) floor from row 20 down; the player stands on it.
        let _g = grid_tiles(40, 80, |_, y| {
            let mut t = solid_below(y, 20);
            if y >= 20 {
                t.tile_type = 161;
                t.frame_x = 18;
                t.s_header |= 3; // paint 3
            }
            t
        });
        solid_rules(&[161]);
        let r = PlayerRecord { position_x: 160.0, position_y: 320.0 - 42.0, width: 20, height: 42, grav_dir: 1.0, sticky: 1, ..PlayerRecord::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_FLOOR_VISUALS, args(&[1]), r, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3], { c.ints }[5]), (0, PLAYER_CMD_PRESENTATION, P_MAKE_FLOOR_DUST, 1, 161, 18, 3));
        assert_eq!(({ s.record.slippy }, { s.record.sticky }, { s.record.running_on_sand }), (1, 0, 0));
        let (status, _, c) = resume(&s, host());
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // In the air: the flags reset and nothing is drawn.
        let air = PlayerRecord { position_y: 100.0, slippy: 1, ..r };
        let (status, s, c) = run_entry(PLAYER_ENTRY_FLOOR_VISUALS, args(&[0]), air, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }, { s.record.slippy }), (0, PLAYER_CMD_DONE, 0));
        // Wet: the flags are set but no dust.
        let wet = PlayerRecord { wet: 1, ..r };
        let (status, _, c) = run_entry(PLAYER_ENTRY_FLOOR_VISUALS, args(&[0]), wet, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn touching_tiles_reports_the_floor_and_the_statics() {
        let _g = grid_tiles(40, 80, |_, y| solid_below(y, 20));
        solid_rules(&[]);
        // Falling onto the floor: the box ends 4 pixels above it and moves 8 down.
        let r = PlayerRecord { position_x: 160.0, position_y: 320.0 - 42.0 - 4.0, velocity_y: 8.0, width: 20, height: 42, grav_dir: 1.0, ..PlayerRecord::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_UPDATE_TOUCHING_TILES, PlayerCommand::default(), r, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[3]), (0, PLAYER_CMD_SERVICE, S_TOUCHED_TILES_WRITE, 0, 1));
        let n = { c.ints }[2];
        assert!(n >= 1, "the floor under the feet is touched");
        let f = { c.floats };
        assert_eq!((f[0], f[1]), (10.0, 20.0));
        assert_eq!({ c.ints }[4] & (CS_UP | CS_DOWN), CS_UP | CS_DOWN, "TileCollision always writes up / down");
        let (status, _, c) = resume(&s, host());
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // Standing still in open air: an empty list.
        let air = PlayerRecord { position_y: 100.0, velocity_y: 0.0, ..r };
        let (status, _, c) = run_entry(PLAYER_ENTRY_UPDATE_TOUCHING_TILES, PlayerCommand::default(), air, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.ints }[2], { c.ints }[3]), (0, 0, 1));
    }

    #[test]
    fn bouncing_blocks_bounce_on_a_bouncy_tile() {
        let _g = grid_tiles(40, 80, |_, y| {
            let mut t = solid_below(y, 20);
            if y >= 20 {
                t.tile_type = 371;
            }
            t
        });
        let r = PlayerRecord { position_x: 160.0, position_y: 270.0, velocity_y: 10.0, width: 20, height: 42, grav_dir: 1.0, ..PlayerRecord::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_TRY_BOUNCING_BLOCKS, args(&[1]), r, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_SERVICE, S_TOUCHED_TILES_READ, 0));
        let mut h = host();
        h.int_value = 1;
        h.ints[0] = 10;
        h.ints[1] = 20;
        h.record = s.record;
        h.record_changed = 1;
        let (status, s, c) = resume(&s, h);
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_CALL, PLAYER_CALL_FLOOR_VISUALS, 1));
        assert_eq!(({ s.record.velocity_y }, { s.record.position_y }), (-8.0, (20 * 16 - 42) as f32));
        let (status, s, c) = resume(&s, host());
        assert_eq!((status, { c.kind }, { s.record.fall_start }), (0, PLAYER_CMD_DONE, 278 / 16));
        // Too slow: nothing.
        let (status, _, c) = run_entry(PLAYER_ENTRY_TRY_BOUNCING_BLOCKS, args(&[1]), PlayerRecord { velocity_y: 2.0, ..r }, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn ice_breaks_under_a_hard_landing() {
        let _g = grid_tiles(40, 80, |_, y| {
            let mut t = solid_below(y, 20);
            if y >= 20 {
                t.tile_type = 162;
            }
            t
        });
        solid_rules(&[162]);
        let r = PlayerRecord { position_x: 160.0, position_y: 320.0 - 42.0, velocity_y: 8.0, width: 20, height: 42, grav_dir: 1.0, ..PlayerRecord::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_CHECK_ICE_BREAK, PlayerCommand::default(), r, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (0, PLAYER_CMD_TILE_OP, 0, 10, 20));
        // Row 21 lies under row 20 (still solid in this grid: no kill), then the next column.
        let (status, _, c) = resume(&s, host());
        assert_eq!((status, { c.kind }, { c.ints }[1], { c.ints }[2]), (0, PLAYER_CMD_TILE_OP, 11, 20));
        let (status, _, c) = run_entry(PLAYER_ENTRY_CHECK_ICE_BREAK, PlayerCommand::default(), PlayerRecord { velocity_y: 7.0, ..r }, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn cracked_bricks_draw_twice_and_stop_on_solid_ground() {
        let _g = grid_tiles(40, 80, |_, y| solid_below(y, 20));
        solid_rules(&[]);
        let r = PlayerRecord { position_x: 160.0, position_y: 320.0 - 42.0, velocity_x: 20.0, width: 20, height: 42, grav_dir: 1.0, ..PlayerRecord::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_CHECK_CRACKED_BRICK_BREAK, PlayerCommand::default(), r, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        let mut reference = PlayerRng::default().to_rng().unwrap();
        reference.next_range(2, 12).unwrap();
        reference.next_range(2, 12).unwrap();
        assert_eq!(s.rng, PlayerRng::from_rng(&reference), "two Next(2, 12) draws");
    }

    #[test]
    fn touch_damage_hurts_then_destroys() {
        let _g = grid_tiles(40, 80, |_, y| solid_below(y, 20));
        touch_tables(32, 10, 0, 0);
        let r = PlayerRecord { suffocate_delay: 3, ..PlayerRecord::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_APPLY_TOUCH_DAMAGE, args(&[32, 5, 6]), r, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_CALL, PLAYER_CALL_HURT_BY_OTHER, 3));
        let dmg = { c.ints }[2];
        assert!((8..=12).contains(&dmg), "DamageVar of 10: {dmg}");
        // Hurt answered 0.0: no buffs; not a suffocating tile: the delay resets; 32 is destroyed.
        let (status, s, c) = resume(&s, host());
        assert_eq!((status, { c.kind }, { c.ints }[1], { c.ints }[2], { s.record.suffocate_delay }), (0, PLAYER_CMD_TILE_OP, 5, 6, 0));
        let (status, _, c) = resume(&s, host());
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // A hot suffocating tile (type 0 here) without immediate damage: AddBuff 67, then the suffocate delay counts up.
        touch_tables(1, 0, 0, 0);
        let (status, s, c) = run_entry(PLAYER_ENTRY_APPLY_TOUCH_DAMAGE, args(&[0, 5, 6]), r, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (0, PLAYER_CMD_CALL, PLAYER_CALL_ADD_BUFF, 67, 20));
        let (status, s, c) = resume(&s, host());
        assert_eq!((status, { c.kind }, { s.record.suffocate_delay }), (0, PLAYER_CMD_DONE, 4));
    }

    #[test]
    fn borders_clamp_and_report_the_camera() {
        let input = PlayerWorldInput { left_world: 0.0, right_world: 6400.0, top_world: 0.0, bottom_world: 6400.0, ..world(400, 400) };
        let r = PlayerRecord { position_x: 100.0, position_y: 3000.0, velocity_x: -3.0, width: 20, height: 42, grav_dir: -1.0, ..PlayerRecord::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_BORDERS_MOVEMENT, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[3]), (0, PLAYER_CMD_PRESENTATION, P_BORDERS_EFFECTS, 1, -1, -1));
        assert_eq!(({ s.record.position_x }, { s.record.velocity_x }), (640.0, 0.0));
        let (status, _, c) = resume(&s, host());
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // Above the top: clamped, gravity restored, special event 11.
        let (status, s, c) = run_entry(PLAYER_ENTRY_BORDERS_MOVEMENT, PlayerCommand::default(), PlayerRecord { position_x: 1000.0, position_y: 10.0, velocity_y: -4.0, ..r }, PlayerFacts::default(), input);
        assert_eq!((status, { c.ints }[1], { c.ints }[3]), (0, 2, 11));
        assert_eq!(({ s.record.position_y }, { s.record.velocity_y }, { s.record.grav_dir }), (640.0, 0.11, 1.0));
        // Near the bottom: skyblockWorld is asked; not skyblock: clamped above the bottom border.
        let (status, s, c) = run_entry(PLAYER_ENTRY_BORDERS_MOVEMENT, PlayerCommand::default(), PlayerRecord { position_x: 1000.0, position_y: 5900.0, ..r }, PlayerFacts::default(), input);
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_SERVICE, S_SKYBLOCK_WORLD));
        let (status, s, c) = resume(&s, host());
        assert_eq!((status, { c.kind }, { c.ints }[1], { c.ints }[3]), (0, PLAYER_CMD_PRESENTATION, 2, 10));
        assert_eq!({ s.record.position_y }, 6400.0 - 640.0 - 42.0);
        // In the middle: nothing.
        let (status, _, c) = run_entry(PLAYER_ENTRY_BORDERS_MOVEMENT, PlayerCommand::default(), PlayerRecord { position_x: 1000.0, ..r }, PlayerFacts::default(), input);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn net_offset_snaps_and_moves_towards_zero() {
        let _g = grid_tiles(40, 80, |_, y| solid_below(y, 70));
        solid_rules(&[]);
        let r = PlayerRecord { position_x: 160.0, position_y: 160.0, width: 20, height: 42, grav_dir: 1.0, net_offset_x: 1.0, net_offset_y: 1.0, ..PlayerRecord::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_UPDATE_NET_OFFSET, args(&[1, 1]), r, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }, { s.record.net_offset_x }), (0, PLAYER_CMD_DONE, 0.0));
        // 30 pixels in open air: moves 3 (10%) towards zero, then sets Collision.up / down.
        let far = PlayerRecord { net_offset_x: 30.0, net_offset_y: 0.0, ..r };
        let (status, s, c) = run_entry(PLAYER_ENTRY_UPDATE_NET_OFFSET, args(&[1, 1]), far, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (0, PLAYER_CMD_SERVICE, S_COLLISION_STATICS, CS_UP | CS_DOWN, 0));
        assert_eq!(({ s.record.net_offset_x }, { s.record.net_offset_y }), (27.0, 0.0));
        // A ghost skips the collision.
        let (status, _, c) = run_entry(PLAYER_ENTRY_UPDATE_NET_OFFSET, args(&[1, 1]), PlayerRecord { ghost: 1, ..far }, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn detonator_only_for_the_local_player() {
        let _g = grid_tiles(40, 80, |_, y| {
            let mut t = solid_below(y, 20);
            if y >= 20 {
                t.tile_type = 411;
            }
            t
        });
        let r = PlayerRecord { who_am_i: 0, position_x: 160.0, position_y: 320.0 - 42.0, velocity_y: 4.0, width: 20, height: 42, ..PlayerRecord::default() };
        let (status, _, c) = run_entry(PLAYER_ENTRY_TRY_LANDING_ON_DETONATOR, PlayerCommand::default(), r, PlayerFacts::default(), world(40, 80));
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        let local = PlayerWorldInput { my_player: 0, ..world(40, 80) };
        let (status, s, c) = run_entry(PLAYER_ENTRY_TRY_LANDING_ON_DETONATOR, PlayerCommand::default(), r, PlayerFacts::default(), local);
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (0, PLAYER_CMD_SERVICE, S_HIT_SWITCH, 10, 20));
        let (status, s, c) = resume(&s, host());
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[3], { c.floats }[0]), (0, PLAYER_CMD_NET_SEND, 59, 10, 20.0));
        let (status, _, c) = resume(&s, host());
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn unit_is_admitted() {
        for entry in PLAYER_ENTRY_UPDATE_TOUCHING_TILES..=PLAYER_ENTRY_RESET_FLOOR_FLAGS {
            assert!(player_admitted(entry), "entry {entry}");
        }
    }
}
