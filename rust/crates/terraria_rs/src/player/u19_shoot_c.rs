//! ABI 33 unit 19 `shoot_c`. **Ported** (all entries and segment C of `ItemCheck_Shoot`).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_TRY_PLACING_GOLF_BALL_NEAR_TEE` (304): `TryPlacingAGolfBallNearANearbyTee(Vector2 placePosition) -> bool`
//! * `PLAYER_ENTRY_GET_PREFERRED_GOLF_BALL_TO_USE` (305): `GetPreferredGolfBallToUse(out int projType)`
//! * `PLAYER_ENTRY_GET_ZENITH_TARGET` (306): `GetZenithTarget(Vector2 searchCenter, float maxDistance, out int npcTargetIndex) -> bool`
//! * segment C of `ItemCheck_Shoot` (entry 272, phases 2000..=2999, `player/shoot.rs`): [`shoot_segment`], pristine 49236-50074 (839 lines)
//!
//! Source (pristine Player.cs, ~975 lines): TryPlacingAGolfBallNearANearbyTee 50292-50352, GetPreferredGolfBallToUse 50354-50385, GetZenithTarget 47135-47159, GetSparkleGuitarTarget 47116-47133.
//!
//! Ids: presentation and service `player_unit_id(19, 0..=999)` = 219000..=219999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit19ShootC.cs` (`PresentationUnit19` / `ServiceUnit19`).
//!
//! | id     | kind         | what |
//! |--------|--------------|------|
//! | 219000 | presentation | `ItemCheck_Shoot` tail achievements: `aiStyle == 99` -> `HandleSpecialEvent(this, 7)`, `aiStyle == 160 && Main.IsItAHappyWindyDay` -> 17 (i1 = projectile index) |
//! | 219100 | service      | `Main.npc[k].CanBeChasedBy(this)` for k < 200 as a bit set in ints[0..7] (`GetZenithTarget`) |
//! | 219101 | service      | kill every projectile with `type == i1 && owner == whoAmI` (5451 / 5738, pristine loop order) |
//! | 219102 | service      | projectile i1 fields: i2 bit 0 `magic = true`, bit 1 `melee = true`, bit 2 `originalDamage = i3`, bit 3 `localAI[0] = f0` |
//! | 219103 | service      | killing card: bool_value = no projectile of type i1 owned by whoAmI has `ai[0] != 2` |
//! | 219104 | service      | killing card fire type 3: every projectile of type i1 owned by whoAmI stops, `ai[0] = 2`, `netUpdate2`, `ResetLocalNPCHitImmunity()`, `Damage()` |
//! | 219105 | service      | kill every golf ball (`ProjectileID.Sets.IsAGolfBall`) owned by whoAmI |
//! | 219106 | service      | `GetEffectiveArmor(i1)`: ints[0] = IsAir, ints[1] = shoot |
//!
//! CALLs used: entries 230 `GetWeaponKnockback`, 232 `GetWeaponDamage`, 235 `PayDD2CrystalsBeforeUse`, 244
//! `GetAdjustedItemScale`, 274 `FindSentryRestingSpot`, 275 `LimitPointToPlayerReachableArea`, 277 `PackGemStaffFeatures`,
//! 288 `DestroyOldestProximityMinesOverMinesCap`; 140 `TryConsumingTimerCrit`, 148 `GetSparkleGuitarTarget`, 81
//! `UpdateMaxTurrets`. `ProjectileID.Sets.IsAGolfBall` is a constant set (721, 739..=752), read natively.

use super::shoot::*;
use super::*;
use crate::npc::rotated_by;

/// Every entry of the unit and its `ItemCheck_Shoot` segment are ported (the segment chain is admitted when units
/// 17..=19 all are).
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_TRY_PLACING_GOLF_BALL_NEAR_TEE | PLAYER_ENTRY_GET_PREFERRED_GOLF_BALL_TO_USE | PLAYER_ENTRY_GET_ZENITH_TARGET)
}

pub const U19_PRESENTATION_SPAWN_ACHIEVEMENTS: i32 = player_unit_id(19, 0);
pub const U19_SERVICE_CHASE_MASK: i32 = player_unit_id(19, 100);
pub const U19_SERVICE_KILL_OWNED_OF_TYPE: i32 = player_unit_id(19, 101);
pub const U19_SERVICE_SET_PROJECTILE_FIELDS: i32 = player_unit_id(19, 102);
pub const U19_SERVICE_KILLING_CARD_ALL_STOPPED: i32 = player_unit_id(19, 103);
pub const U19_SERVICE_KILLING_CARD_DETONATE: i32 = player_unit_id(19, 104);
pub const U19_SERVICE_KILL_OWNED_GOLF_BALLS: i32 = player_unit_id(19, 105);
pub const U19_SERVICE_EFFECTIVE_ARMOR: i32 = player_unit_id(19, 106);

const FIELD_MAGIC: i32 = 1;
const FIELD_MELEE: i32 = 2;
const FIELD_ORIGINAL_DAMAGE: i32 = 4;
const FIELD_LOCAL_AI0: i32 = 8;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = rng;
    match state.args.kind as i32 {
        PLAYER_ENTRY_TRY_PLACING_GOLF_BALL_NEAR_TEE => try_placing_golf_ball(state, host, ctx),
        PLAYER_ENTRY_GET_PREFERRED_GOLF_BALL_TO_USE => get_preferred_golf_ball(state, host, ctx),
        PLAYER_ENTRY_GET_ZENITH_TARGET => get_zenith_target_entry(state, host, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Math and draws (FNA / Terraria.Utils semantics).

const PI: f32 = std::f32::consts::PI; // MathF.PI
const TWO_PI: f32 = PI * 2.0; // MathF.PI * 2f
/// `Utils.MaxFloatInt + 1`.
const MAX_FLOAT_INT_PLUS_1: i32 = 16777217;

fn next_max(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| PLAYER_ERR_RNG)
}
fn next_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| PLAYER_ERR_RNG)
}
/// `Main.rand.NextFloat()`.
fn nf(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}
/// `Main.rand.NextFloatDirection()`.
fn nfd(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32 * 2.0 - 1.0
}
/// `float.ToRotationVector2()`.
fn rotation_vector(f: f32) -> (f32, f32) {
    ((f as f64).cos() as f32, (f as f64).sin() as f32)
}
/// `NextVector2Unit()`.
fn next_unit(rng: &mut UnifiedRandom) -> (f32, f32) {
    rotation_vector(0.0 + TWO_PI * nf(rng))
}
/// `NextVector2Circular(w, h)`.
fn next_circular(rng: &mut UnifiedRandom, w: f32, h: f32) -> (f32, f32) {
    let u = next_unit(rng);
    let f = nf(rng);
    (u.0 * w * f, u.1 * h * f)
}
/// `NextVector2CircularEdge(w, h)`.
fn next_circular_edge(rng: &mut UnifiedRandom, w: f32, h: f32) -> (f32, f32) {
    let u = next_unit(rng);
    (u.0 * w, u.1 * h)
}
/// `NextVector2FromRectangle(rect)`.
fn next_from_rect(rng: &mut UnifiedRandom, r: [i32; 4]) -> (f32, f32) {
    let x = r[0] as f32 + nf(rng) * r[2] as f32;
    let y = r[1] as f32 + nf(rng) * r[3] as f32;
    (x, y)
}
/// `v.RotatedByRandom(maxRadians)`.
fn rotated_by_random(rng: &mut UnifiedRandom, x: f32, y: f32, max: f64) -> (f32, f32) {
    let a = rng.next_double() * max;
    let b = rng.next_double() * max;
    rotated_by(x, y, a - b)
}
/// `Vector2.Length()`.
fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}
/// `Vector2.Distance(a, b)`.
fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    len(a.0 - b.0, a.1 - b.1)
}
/// `Vector2.Normalize`.
fn normalize(x: f32, y: f32) -> (f32, f32) {
    let inverse = 1.0f32 / (((x * x + y * y) as f64).sqrt() as f32);
    (x * inverse, y * inverse)
}
/// `Utils.SafeNormalize(v, default)`.
fn safe_normalize(x: f32, y: f32, d: (f32, f32)) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        d
    } else {
        normalize(x, y)
    }
}
/// `MathHelper.Lerp`.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// `Utils.GetLerpValue(from, to, t, clamped: true)`.
fn get_lerp_value_clamped(from: f32, to: f32, t: f32) -> f32 {
    if from < to {
        if t < from {
            return 0.0;
        }
        if t > to {
            return 1.0;
        }
    } else {
        if t < to {
            return 1.0;
        }
        if t > from {
            return 0.0;
        }
    }
    (t - from) / (to - from)
}
/// `Utils.Remap(fromValue, fromMin, fromMax, toMin, toMax)` (clamped).
fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    lerp(to_min, to_max, get_lerp_value_clamped(from_min, from_max, v))
}
/// `Utils.MoveTowards(current, target, max)`.
fn move_towards(c: (f32, f32), t: (f32, f32), max: f32) -> (f32, f32) {
    let (vx, vy) = (t.0 - c.0, t.1 - c.1);
    if len(vx, vy) < max {
        return t;
    }
    let n = safe_normalize(vx, vy, (0.0, 0.0));
    (c.0 + n.0 * max, c.1 + n.1 * max)
}
/// `Vector2.ToTileCoordinates()`.
fn to_tile(x: f32, y: f32) -> (i32, i32) {
    ((x as i32) >> 4, (y as i32) >> 4)
}
/// `Collision.CanHit(Vector2, w, h, Vector2, w, h)`.
fn can_hit(a: (f32, f32), w1: i32, h1: i32, b: (f32, f32), w2: i32, h2: i32) -> Result<bool, i32> {
    crate::npc::can_hit_points(a.0, a.1, w1, h1, b.0, b.1, w2, h2).map_err(|_| PLAYER_ERR_GRID)
}
/// `Collision.CanHitLine(Vector2, w, h, Vector2, w, h)`.
fn can_hit_line(input: &PlayerWorldInput, a: (f32, f32), w1: i32, h1: i32, b: (f32, f32), w2: i32, h2: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_can_hit_line(a.0, a.1, w1, h1, b.0, b.1, w2, h2, input.max_tiles_x, input.max_tiles_y).map_err(|_| PLAYER_ERR_GRID)
}
/// `WorldGen.SolidTile(x, y)`.
fn solid_tile(p: (i32, i32)) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid_tile(p.0, p.1).map_err(|_| PLAYER_ERR_GRID)
}
/// `WorldGen.SolidTileNoPlatforms(x, y)` (tile_grid predicate 3).
fn solid_tile_no_platforms(p: (i32, i32)) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid(3, p.0, p.1).map_err(|_| PLAYER_ERR_GRID)
}

/// `Player.MountedCenter`.
fn mounted_center(state: &PlayerState) -> (f32, f32) {
    let r = &state.record;
    let base_height = (r.height - state.facts.height_offset_boost()) as f32;
    (r.position_x + (r.width / 2) as f32, r.position_y + base_height / 2.0 + state.facts.height_offset_hitbox_center())
}

/// `Main.MouseWorld` (the screen flip follows `Main.player[Main.myPlayer].gravDir`).
fn mouse_world(state: &PlayerState, ctx: &PlayerContext) -> (f32, f32) {
    let i = &state.input;
    let x = i.mouse_x as f32 + i.screen_position_x;
    let mut y = i.mouse_y as f32 + i.screen_position_y;
    let grav = if i.my_player == state.record.who_am_i { state.record.grav_dir } else { ctx.player(i.my_player).map(|p| p.grav_dir).unwrap_or(1.0) };
    if grav == -1.0 {
        y = i.screen_position_y + i.screen_height as f32 - i.mouse_y as f32;
    }
    (x, y)
}

/// `ProjectileID.Sets.IsAGolfBall` (a constant set).
fn is_golf_ball(t: i32) -> bool {
    t == 721 || (739..=752).contains(&t)
}

/// `FinalFractalHelper._fractalProfiles.Keys`, in insertion order.
const FRACTAL_PROFILE_KEYS: [i32; 21] = [65, 1123, 46, 121, 190, 368, 674, 273, 675, 2880, 989, 1826, 3063, 3065, 757, 155, 795, 3018, 4144, 3507, 4956];

/// `FinalFractalHelper.GetRandomProfileIndex()`.
fn random_profile_index(rng: &mut UnifiedRandom) -> Result<i32, i32> {
    let mut list = FRACTAL_PROFILE_KEYS.to_vec();
    let mut index = next_max(rng, list.len() as i32)? as usize;
    if list[index] == 4956 {
        list.remove(index);
        index = next_max(rng, list.len() as i32)? as usize;
    }
    list.get(index).copied().ok_or(PLAYER_ERR_RNG)
}

/// The NPC with the shortest distance to `center` below `max` among the chaseable ones (`mask`, service 219100):
/// `GetZenithTarget`.
fn zenith_target(ctx: &PlayerContext, mask: &[i32; 8], center: (f32, f32), max: f32) -> Result<Option<i32>, i32> {
    let mut found = None;
    let mut best = max;
    for k in 0..NPC_SLOTS as i32 {
        if !bit(&mask.map(|w| w as u32), k) {
            continue;
        }
        let n = ctx.npc(k).ok_or(PLAYER_ERR_TABLE)?;
        let d = dist(center, n.center());
        if !(best <= d) {
            found = Some(k);
            best = d;
        }
    }
    Ok(found)
}

fn need(host: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    host.ok_or(PLAYER_ERR_BAD_STATE)
}

fn host_ints(h: &PlayerHostResult) -> [i32; 8] {
    h.ints
}

fn ff(v: i32) -> f32 {
    f32::from_bits(v as u32)
}
fn fi(v: f32) -> i32 {
    v.to_bits() as i32
}

// ---------------------------------------------------------------------------------------------------------------------
// GetZenithTarget (306).

fn get_zenith_target_entry(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => yield_at(state, 1, service(U19_SERVICE_CHASE_MASK)),
        (1, Some(h)) => {
            let mut a = ArgReader::args(state);
            let center = a.vec2()?;
            let max = a.float()?;
            let target = zenith_target(ctx, &host_ints(h), center, max)?;
            let c = OutWriter::done().bool(target.is_some()).int(target.unwrap_or(0)).build()?;
            finish(state, c)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// GetPreferredGolfBallToUse (305) and TryPlacingAGolfBallNearANearbyTee (304).

const PH_GOLF_ARMOR: u16 = 10;
const PH_GOLF_SPAWNED: u16 = 20;
const PH_GOLF_KILLED: u16 = 1;
const GOLF_SLOT: usize = 7;

enum GolfStep {
    Yield(PlayerCommand),
    Done(i32),
}

/// `IsItemSlotUnlockedAndUsable(slot)`.
fn item_slot_unlocked(state: &PlayerState, slot: i32) -> bool {
    let i = &state.input;
    match slot {
        8 | 18 => {
            if state.record.extra_accessory != 0 {
                if !i.has(PLAYER_WORLD_EXPERT) {
                    return i.has(PLAYER_WORLD_GAME_MENU);
                }
                return true;
            }
            false
        }
        9 | 19 => {
            if !i.has(PLAYER_WORLD_MASTER) {
                return i.has(PLAYER_WORLD_GAME_MENU);
            }
            true
        }
        _ => true,
    }
}

fn golf_shooter(row: &PlayerItemRow) -> bool {
    !row.set(PLAYER_ITEM_SET_IS_AIR) && row.record.shoot > 0 && is_golf_ball(row.record.shoot)
}

/// The start of `GetPreferredGolfBallToUse`: the held item, then the armor slots from 19 down.
fn golf_begin(state: &mut PlayerState, ctx: &PlayerContext) -> Result<GolfStep, i32> {
    let held = ctx.item(held_row(state)).ok_or(PLAYER_ERR_TABLE)?;
    if golf_shooter(&held) {
        return Ok(GolfStep::Done(held.record.shoot));
    }
    golf_armor_from(state, ctx, 19)
}

fn golf_armor_from(state: &mut PlayerState, ctx: &PlayerContext, from: i32) -> Result<GolfStep, i32> {
    let mut num = from;
    while num >= 0 {
        if item_slot_unlocked(state, num) {
            let mut s = state.scratch;
            s[GOLF_SLOT] = num;
            state.scratch = s;
            let mut c = service(U19_SERVICE_EFFECTIVE_ARMOR);
            c.ints[1] = num;
            return Ok(GolfStep::Yield(c));
        }
        num -= 1;
    }
    for i in 0..50 {
        let row = ctx.item(i).ok_or(PLAYER_ERR_TABLE)?;
        if golf_shooter(&row) {
            return Ok(GolfStep::Done(row.record.shoot));
        }
    }
    Ok(GolfStep::Done(721))
}

/// The answer of service 219106 for the armor slot in scratch.
fn golf_resume(state: &mut PlayerState, ctx: &PlayerContext, h: &PlayerHostResult) -> Result<GolfStep, i32> {
    let ints = host_ints(h);
    let (air, shoot) = (ints[0] != 0, ints[1]);
    if !air && shoot > 0 && is_golf_ball(shoot) {
        return Ok(GolfStep::Done(shoot));
    }
    let num = { state.scratch }[GOLF_SLOT];
    golf_armor_from(state, ctx, num - 1)
}

fn get_preferred_golf_ball(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let step = match (state.phase, host) {
        (0, None) => golf_begin(state, ctx)?,
        (PH_GOLF_ARMOR, Some(h)) => golf_resume(state, ctx, h)?,
        _ => return Err(PLAYER_ERR_BAD_STATE),
    };
    match step {
        GolfStep::Yield(c) => yield_at(state, PH_GOLF_ARMOR, c),
        GolfStep::Done(t) => finish(state, OutWriter::done().int(t).build()?),
    }
}

fn try_placing_golf_ball(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let step = match (state.phase, host) {
        (0, None) => return try_placing_golf_ball_start(state),
        (PH_GOLF_KILLED, Some(_)) => golf_begin(state, ctx)?,
        (PH_GOLF_ARMOR, Some(h)) => golf_resume(state, ctx, h)?,
        (PH_GOLF_SPAWNED, Some(_)) => return finish(state, OutWriter::done().bool(true).build()?),
        _ => return Err(PLAYER_ERR_BAD_STATE),
    };
    match step {
        GolfStep::Yield(c) => yield_at(state, PH_GOLF_ARMOR, c),
        GolfStep::Done(proj_type) => {
            let s = state.scratch;
            let (tx, ty) = (s[5], s[6]);
            let mut c = PlayerCommand::new(PLAYER_CMD_SPAWN_PROJECTILE);
            c.floats = [(tx * 16) as f32 + 8.5, (ty * 16 + 6) as f32, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0];
            c.ints[0] = proj_type;
            c.ints[1] = 0;
            c.ints[2] = state.record.who_am_i;
            c.ints[3] = PROJ_SOURCE_TILE_INTERACTION;
            c.ints[4] = tx;
            c.ints[5] = ty;
            yield_at(state, PH_GOLF_SPAWNED, c)
        }
    }
}

fn try_placing_golf_ball_start(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let place = ArgReader::args(state).vec2()?;
    let r = state.record;
    let input = state.input;
    // TileReachCheckSettings.Simple.GetTileRegion (TileRangeMultiplier 1, TileReachLimit 20).
    let mut rx = state.statics.tile_range_x;
    let mut ry = state.statics.tile_range_y;
    if rx > 20 {
        rx = 20;
    }
    if ry > 20 {
        ry = 20;
    }
    let clamp = |v: i32, min: i32, max: i32| if v > max { max } else if v < min { min } else { v };
    let lx = clamp((r.position_x / 16.0) as i32 - rx, 10, input.max_tiles_x - 10);
    let hx = clamp((((r.position_x + r.width as f32) / 16.0) as f64).ceil() as i32 - 1 + rx, 10, input.max_tiles_x - 10);
    let ly = clamp((r.position_y / 16.0) as i32 - ry, 10, input.max_tiles_y - 10);
    let hy = clamp((((r.position_y + r.height as f32) / 16.0) as f64).ceil() as i32 - 1 + ry, 10, input.max_tiles_y - 10);
    let mut value = (input.screen_position_x + input.mouse_x as f32, input.screen_position_y + input.mouse_y as f32);
    if r.grav_dir == -1.0 {
        value.1 = input.screen_position_y + input.screen_height as f32 - input.mouse_y as f32;
    }
    let point = to_tile(place.0, place.1);
    let mut list: Vec<(i32, i32)> = Vec::new();
    for i in -2..=2 {
        for j in -2..=2 {
            let x = point.0 + i;
            let y = point.1 + j;
            // WorldGen.InWorld(x, y, 1)
            if x < 1 || x >= input.max_tiles_x - 1 || y < 1 || y >= input.max_tiles_y - 1 {
                continue;
            }
            let (active, t) = crate::tile_grid::projectile_tile_active_type(x, y).map_err(|_| PLAYER_ERR_GRID)?;
            if active && t == 494 {
                list.push((x, y));
                break;
            }
        }
    }
    if list.is_empty() {
        return finish(state, OutWriter::done().bool(false).build()?);
    }
    let mut best = -1.0f32;
    let mut tuple = list[0];
    for &(x, y) in &list {
        let d = dist((x as f32 * 16.0 + 8.0, y as f32 * 16.0 + 8.0), value);
        if best == -1.0 || d < best {
            best = d;
            tuple = (x, y);
        }
    }
    if !(tuple.0 >= lx && tuple.0 <= hx && tuple.1 >= ly && tuple.1 <= hy) {
        return finish(state, OutWriter::done().bool(false).build()?);
    }
    let mut s = state.scratch;
    s[5] = tuple.0;
    s[6] = tuple.1;
    state.scratch = s;
    yield_at(state, PH_GOLF_KILLED, service(U19_SERVICE_KILL_OWNED_GOLF_BALLS))
}

// ---------------------------------------------------------------------------------------------------------------------
// ItemCheck_Shoot segment C (pristine 49236-50074).

// Resume phases (2000 is the segment's start, entered from segment B with no host answer).
const PH_WHIP: u16 = 2010;
const PH_ZEN_LIMIT: u16 = 2020;
const PH_ZEN_MASK: u16 = 2021;
const PH_3859: u16 = 2030;
const PH_3870: u16 = 2031;
const PH_3788: u16 = 2032;
const PH_3546: u16 = 2033;
const PH_46_MASK: u16 = 2040;
const PH_46_CRIT: u16 = 2041;
const PH_SWING_SCALE: u16 = 2050;
const PH_SWING_2: u16 = 2051;
const PH_5462: u16 = 2060;
const PH_190_MASK: u16 = 2070;
const PH_5451: u16 = 2080;
const PH_SENTRY_PAY: u16 = 2090;
const PH_SENTRY_SPOT: u16 = 2091;
const PH_SENTRY_SPAWNED: u16 = 2092;
const PH_SENTRY_FIELDS: u16 = 2093;
const PH_4923: u16 = 2100;
const PH_6155: u16 = 2110;
const PH_6173_LIMIT: u16 = 2120;
const PH_6173_SPAWNED: u16 = 2121;
const PH_6173_LIST: u16 = 2122;
const PH_6173_TARGET: u16 = 2123;
const PH_6173_SHOT: u16 = 2124;
const PH_KC_CHECK: u16 = 2130;
const PH_KC_1: u16 = 2131;
const PH_KC_2: u16 = 2132;
const PH_KC_POST: u16 = 2133;
const PH_GEM_PACK: u16 = 2140;
const PH_GEM_LOOP: u16 = 2141;
const PH_TAIL_DMG: u16 = 2150;
const PH_TAIL_KB: u16 = 2151;
const PH_TAIL_ALT: u16 = 2152;
const PH_TAIL_MAIN: u16 = 2153;
const PH_TAIL_FIELDS: u16 = 2154;
const PH_TAIL_MINES: u16 = 2155;
const PH_TAIL_ACH: u16 = 2156;
/// Resume, then `NetMessage.SendData(13, -1, -1, null, whoAmI)`, then DONE.
const PH_NET13: u16 = 2998;
/// Resume, then DONE.
const PH_DONE: u16 = 2999;

/// The entry's arguments (`ItemCheck_Shoot(int i, Item sItem, int weaponDamage, bool withAudioVisualFeedback)`).
#[derive(Clone, Copy)]
struct Args {
    i: i32,
    row: i32,
    av: bool,
}

impl Args {
    fn read(state: &PlayerState) -> Result<Self, i32> {
        let mut a = ArgReader::args(state);
        let i = a.int()?;
        let row = a.item()?;
        let _weapon_damage = a.int()?;
        let av = a.bool()?;
        Ok(Self { i, row, av })
    }
}

/// The locals shared across the segments (`player/shoot.rs`).
#[derive(Clone, Copy, Debug, Default)]
struct Sh {
    proj: i32,
    item_damage: i32,
    damage: i32,
    ammo: i32,
    speed: f32,
    kb: f32,
    px: f32,
    py: f32,
    n4: f32,
    n5: f32,
}

impl Sh {
    fn load(state: &PlayerState) -> Self {
        let l = state.locals;
        let f = state.locals_f;
        Self {
            proj: l[SHOOT_PROJ_TO_SHOOT],
            item_damage: l[SHOOT_ITEM_DAMAGE],
            damage: l[SHOOT_DAMAGE],
            ammo: l[SHOOT_USED_AMMO],
            speed: f[SHOOT_SPEED],
            kb: f[SHOOT_KNOCKBACK],
            px: f[SHOOT_POINT_X],
            py: f[SHOOT_POINT_Y],
            n4: f[SHOOT_NUM4],
            n5: f[SHOOT_NUM5],
        }
    }
    fn store(&self, state: &mut PlayerState) {
        let mut l = state.locals;
        let mut f = state.locals_f;
        l[SHOOT_PROJ_TO_SHOOT] = self.proj;
        l[SHOOT_DAMAGE] = self.damage;
        f[SHOOT_KNOCKBACK] = self.kb;
        f[SHOOT_POINT_X] = self.px;
        f[SHOOT_POINT_Y] = self.py;
        f[SHOOT_NUM4] = self.n4;
        f[SHOOT_NUM5] = self.n5;
        state.locals = l;
        state.locals_f = f;
    }
    fn pp(&self) -> (f32, f32) {
        (self.px, self.py)
    }
}

/// `Projectile.NewProjectile(projectileSource_Item_WithPotentialAmmo, x, y, vx, vy, type, damage, knockBack, i, ai0, ai1,
/// ai2)`.
#[allow(clippy::too_many_arguments)]
fn spawn(a: &Args, sh: &Sh, pos: (f32, f32), vel: (f32, f32), ty: i32, damage: i32, kb: f32, ai: [f32; 3]) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SPAWN_PROJECTILE);
    c.floats = [pos.0, pos.1, vel.0, vel.1, kb, ai[0], ai[1], ai[2]];
    c.ints[0] = ty;
    c.ints[1] = damage;
    c.ints[2] = a.i;
    c.ints[3] = PROJ_SOURCE_ITEM_WITH_AMMO;
    c.ints[4] = a.row;
    c.ints[5] = sh.ammo;
    c
}

/// The plain shot: `NewProjectile(src, pointPosition, (num4, num5), type, Damage, KnockBack, i, ai..)`.
fn shot(a: &Args, sh: &Sh, ty: i32, ai: [f32; 3]) -> PlayerCommand {
    spawn(a, sh, sh.pp(), (sh.n4, sh.n5), ty, sh.damage, sh.kb, ai)
}

/// `NetMessage.SendData(13, -1, -1, null, whoAmI)`.
fn net13(who: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = 13;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = who;
    c
}

fn set_scratch(state: &mut PlayerState, k: usize, v: i32) {
    let mut s = state.scratch;
    s[k] = v;
    state.scratch = s;
}
fn scratch(state: &PlayerState, k: usize) -> i32 {
    let s = state.scratch;
    s[k]
}
fn set_scratch_f(state: &mut PlayerState, k: usize, v: f32) {
    let mut s = state.scratch_f;
    s[k] = v;
    state.scratch_f = s;
}
fn scratch_f(state: &PlayerState, k: usize) -> f32 {
    let s = state.scratch_f;
    s[k]
}

/// Segment C of `ItemCheck_Shoot` (phases 2000..=2999). Ends with `finish(state, done())`.
pub fn shoot_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    if state.phase == SEGMENT_C {
        if host.is_some() {
            return Err(PLAYER_ERR_BAD_STATE);
        }
        return start(state, ctx, rng);
    }
    let h = need(host)?;
    let a = Args::read(state)?;
    match state.phase {
        PH_DONE => finish(state, done()),
        PH_NET13 => {
            let who = state.record.who_am_i;
            yield_at(state, PH_DONE, net13(who))
        }
        PH_WHIP => {
            if a.av {
                state.record.repeat_whip_swings += 1;
                state.record.repeat_whips_reset_cooldown = 120;
            }
            finish(state, done())
        }
        PH_ZEN_LIMIT | PH_ZEN_MASK => zenith_resume(state, h, ctx, rng, &a),
        PH_3859 | PH_3870 | PH_3788 | PH_3546 => loop_resume(state, ctx, rng, &a),
        PH_46_MASK | PH_46_CRIT => item46_resume(state, h, ctx, rng, &a),
        PH_SWING_SCALE | PH_SWING_2 => swing_resume(state, h, ctx, &a),
        PH_5462 => {
            let s = ctx.item_record(a.row).ok_or(PLAYER_ERR_TABLE)?;
            state.record.item_animation = s.use_animation - 10;
            let who = state.record.who_am_i;
            yield_at(state, PH_DONE, net13(who))
        }
        PH_190_MASK => item190_resume(state, h, ctx, rng, &a),
        PH_5451 => {
            let sh = Sh::load(state);
            yield_at(state, PH_DONE, shot(&a, &sh, sh.proj, [0.0; 3]))
        }
        PH_SENTRY_PAY | PH_SENTRY_SPOT | PH_SENTRY_SPAWNED | PH_SENTRY_FIELDS => sentry_resume(state, h, ctx, &a),
        PH_4923 => {
            let sh = Sh::load(state);
            let ai11 = h.float_value * remap(state.record.melee_speed, 1.0, 1.0 / 3.0, 1.0, 2.0);
            yield_at(state, PH_DONE, shot(&a, &sh, sh.proj, [0.0, ai11, 0.0]))
        }
        PH_6155 => item6155_resume(state, h, ctx, rng, &a),
        PH_6173_LIMIT | PH_6173_SPAWNED | PH_6173_LIST | PH_6173_TARGET | PH_6173_SHOT => item6173_resume(state, h, ctx, rng, &a),
        PH_KC_CHECK | PH_KC_1 | PH_KC_2 | PH_KC_POST => killing_card_resume(state, h, rng, &a),
        PH_GEM_PACK | PH_GEM_LOOP => gem_resume(state, h, rng, &a),
        PH_TAIL_DMG..=PH_TAIL_ACH => tail_resume(state, h, ctx, rng, &a),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn start(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let a = Args::read(state)?;
    let s = ctx.item_record(a.row).ok_or(PLAYER_ERR_TABLE)?;
    let mut sh = Sh::load(state);
    let dir = state.record.direction;
    match s.type_ {
        5688 | 4672 | 5473..=5480 | 5074 | 4911..=4914 | 4678 | 4679 | 4680 => {
            let num163 = 0.4f32;
            let mut num164 = 0.6 + num163 * nf(rng);
            if s.type_ != 4680 && next_max(rng, 3)? == 0 {
                num164 *= -2.5;
            }
            let num165 = 1.0f32;
            if state.record.acc_wicked_armlet != 0 {
                sh.kb += 1.0;
            }
            let mut ai6 = 0.0f32;
            if !a.av {
                let v = rotated_by_random(rng, sh.n4, sh.n5, 0.3141592741012573);
                sh.n4 = v.0;
                sh.n5 = v.1;
                ai6 = 1000.0 + state.record.item_animation_max as f32 * 2.0;
                sh.damage = (sh.damage as f32 * 0.3) as i32;
                if sh.damage < 3 {
                    sh.damage = 3;
                }
                sh.kb *= 0.25;
            }
            sh.store(state);
            yield_at(state, PH_WHIP, shot(&a, &sh, sh.proj, [0.0, num164 * num165, ai6]))
        }
        4956 | 5669 => {
            let r = state.record;
            // `itemTime` 0 throws DivideByZeroException in pristine: the managed body throws the same way.
            let num171 = (r.item_animation_max - r.item_animation).checked_div(r.item_time).ok_or(PLAYER_ERR_BAD_STATE)?;
            let mut num172 = 4956;
            if s.type_ == 4956 {
                num172 = random_profile_index(rng)?;
                if num171 == 0 {
                    num172 = 4956;
                }
            }
            if s.type_ == 5669 {
                num172 = 3507;
            }
            set_scratch(state, 0, num171);
            set_scratch(state, 1, num172);
            let m = mouse_world(state, ctx);
            yield_at(state, PH_ZEN_LIMIT, OutWriter::call_entry(PLAYER_ENTRY_LIMIT_POINT_TO_REACHABLE_AREA).vec2(m).build()?)
        }
        3836 => {
            let ai8 = nf(rng) * sh.speed * 0.75 * dir as f32;
            yield_at(state, PH_DONE, shot(&a, &sh, sh.proj, [ai8, 0.0, 0.0]))
        }
        3858 => {
            let mut v = (sh.n4, sh.n5);
            if state.record.alt_function_use == 2 {
                v = (v.0 * 1.5, v.1 * 1.5);
                let ai9 = (0.3 + 0.7 * nf(rng)) * sh.speed * 1.75 * dir as f32;
                yield_at(state, PH_DONE, spawn(&a, &sh, sh.pp(), v, 708, (sh.damage as f32 * 0.5) as i32, sh.kb + 4.0, [ai9, 0.0, 0.0]))
            } else {
                yield_at(state, PH_DONE, spawn(&a, &sh, sh.pp(), v, sh.proj, sh.damage, sh.kb, [0.0; 3]))
            }
        }
        3859 => {
            sh.proj = 710;
            sh.store(state);
            set_scratch(state, 0, 0);
            yield_at(state, PH_3859, spawn_3859(state, &a, &sh, 0))
        }
        3870 => {
            let n = normalize(sh.n4, sh.n5);
            let v53 = (n.0 * 40.0 * s.scale, n.1 * 40.0 * s.scale);
            let target = (sh.px + v53.0, sh.py + v53.1);
            if can_hit(sh.pp(), 0, 0, target, 0, 0)? {
                sh.px += v53.0;
                sh.py += v53.1;
            }
            sh.store(state);
            set_scratch(state, 0, 0);
            yield_at(state, PH_3870, spawn_3870(state, &a, &sh, 0))
        }
        3542 => {
            let mut num177 = (nf(rng) - 0.5) * (PI / 4.0) * 0.7;
            for _ in 0..10 {
                let rv = rotated_by(sh.n4, sh.n5, num177 as f64);
                if can_hit(sh.pp(), 0, 0, (sh.px + rv.0 * 100.0, sh.py + rv.1 * 100.0), 0, 0)? {
                    break;
                }
                num177 = (nf(rng) - 0.5) * (PI / 4.0) * 0.7;
            }
            let rv = rotated_by(sh.n4, sh.n5, num177 as f64);
            let m = 0.95 + nf(rng) * 0.3;
            yield_at(state, PH_DONE, spawn(&a, &sh, sh.pp(), (rv.0 * m, rv.1 * m), sh.proj, sh.damage, sh.kb, [0.0; 3]))
        }
        3779 => {
            let mut num179 = nf(rng) * TWO_PI;
            for _ in 0..10 {
                let rv = rotated_by(sh.n4, sh.n5, num179 as f64);
                if can_hit(sh.pp(), 0, 0, (sh.px + rv.0 * 100.0, sh.py + rv.1 * 100.0), 0, 0)? {
                    break;
                }
                num179 = nf(rng) * TWO_PI;
            }
            let rv = rotated_by(sh.n4, sh.n5, num179 as f64);
            let m = 0.95 + nf(rng) * 0.3;
            let v57 = (rv.0 * m, rv.1 * m);
            yield_at(state, PH_DONE, spawn(&a, &sh, (sh.px + v57.0 * 30.0, sh.py + v57.1 * 30.0), (0.0, 0.0), sh.proj, sh.damage, sh.kb, [-2.0, 0.0, 0.0]))
        }
        3787 => {
            let mut f = nf(rng) * TWO_PI;
            let (value3, value4) = (20.0f32, 60.0f32);
            let point = |f: f32, rng: &mut UnifiedRandom| {
                let rv = rotation_vector(f);
                let l = lerp(value3, value4, nf(rng));
                (sh.px + rv.0 * l, sh.py + rv.1 * l)
            };
            let mut v58 = point(f, rng);
            for _ in 0..50 {
                v58 = point(f, rng);
                let n = safe_normalize(v58.0 - sh.px, v58.1 - sh.py, (1.0, 0.0));
                if can_hit(sh.pp(), 0, 0, (v58.0 + n.0 * 8.0, v58.1 + n.1 * 8.0), 0, 0)? {
                    break;
                }
                f = nf(rng) * TWO_PI;
            }
            let m = mouse_world(state, ctx);
            let v5 = (m.0 - v58.0, m.1 - v58.1);
            let n59 = safe_normalize(sh.n4, sh.n5, (0.0, 1.0));
            let v59 = (n59.0 * sh.speed, n59.1 * sh.speed);
            let n5 = safe_normalize(v5.0, v5.1, v59);
            let v5 = (n5.0 * sh.speed, n5.1 * sh.speed);
            let v5 = (lerp(v5.0, v59.0, 0.25), lerp(v5.1, v59.1, 0.25));
            yield_at(state, PH_DONE, spawn(&a, &sh, v58, v5, sh.proj, sh.damage, sh.kb, [0.0; 3]))
        }
        3788 => {
            set_scratch(state, 0, 0);
            let c = spawn_3788(state, &a, &sh, 0, rng);
            yield_at(state, PH_3788, c)
        }
        4463 | 486 | 1227 => yield_at(state, PH_DONE, shot(&a, &sh, sh.proj, [0.0, s.shoot_speed / sh.speed, 0.0])),
        46 => {
            let r = state.record;
            let (d, g) = (r.direction as f32, r.grav_dir);
            let sn = safe_normalize(d, g * 4.0, (0.0, 1.0));
            let v61 = rotated_by(sn.0, sn.1, (TWO_PI * nfd(rng) * 0.05) as f64);
            let mc = mounted_center(state);
            let v62 = (mc.0 + 70.0 * d + v61.0 * -10.0, mc.1 + -40.0 * g + v61.1 * -10.0);
            set_scratch_f(state, 0, v61.0);
            set_scratch_f(state, 1, v61.1);
            set_scratch_f(state, 2, v62.0);
            set_scratch_f(state, 3, v62.1);
            yield_at(state, PH_46_MASK, service(U19_SERVICE_CHASE_MASK))
        }
        273 | 368 | 1826 | 1226 | 675 | 674 | 757 => {
            yield_at(state, PH_SWING_SCALE, OutWriter::call_entry(PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE).item(a.row).build()?)
        }
        5462 => yield_at(state, PH_5462, shot(&a, &sh, sh.proj, [0.0; 3])),
        190 => {
            let r = state.record;
            let mc = mounted_center(state);
            let v63 = (mc.0 + 70.0 * r.direction as f32, mc.1 + -40.0 * r.grav_dir);
            set_scratch_f(state, 0, v63.0);
            set_scratch_f(state, 1, v63.1);
            yield_at(state, PH_190_MASK, service(U19_SERVICE_CHASE_MASK))
        }
        3475 => {
            let ai0 = (5 * next_range(rng, 0, 20)?) as f32;
            yield_at(state, PH_DONE, shot(&a, &sh, 615, [ai0, 0.0, 0.0]))
        }
        3930 => {
            let ai0 = (5 * next_range(rng, 0, 20)?) as f32;
            yield_at(state, PH_DONE, shot(&a, &sh, 714, [ai0, 0.0, 0.0]))
        }
        3540 => yield_at(state, PH_DONE, shot(&a, &sh, 630, [0.0; 3])),
        5451 | 5738 => {
            let mut c = service(U19_SERVICE_KILL_OWNED_OF_TYPE);
            c.ints[1] = sh.proj;
            yield_at(state, PH_5451, c)
        }
        3854 => yield_at(state, PH_DONE, shot(&a, &sh, 705, [0.0; 3])),
        3546 => {
            set_scratch(state, 0, 0);
            let c = spawn_3546(state, &a, &sh, rng)?;
            yield_at(state, PH_3546, c)
        }
        3350 => {
            let num195 = sh.n4 + next_range(rng, -1, 2)? as f32 * 0.5;
            let num196 = sh.n5 + next_range(rng, -1, 2)? as f32 * 0.5;
            let center = state.record.center();
            if can_hit_line(&state.input, center, 0, 0, (sh.px + num195 * 2.0, sh.py + num196 * 2.0), 0, 0)? {
                sh.px += num195;
                sh.py += num196;
            }
            sh.store(state);
            let ai1 = next_max(rng, 12)? as f32 / 6.0;
            let pos = (sh.px, sh.py - state.record.grav_dir * 4.0);
            yield_at(state, PH_DONE, spawn(&a, &sh, pos, (num195, num196), sh.proj, sh.damage, sh.kb, [0.0, ai1, 0.0]))
        }
        3852 => {
            if state.record.alt_function_use == 2 {
                let r = state.record;
                let bottom_y = r.position_y + r.height as f32;
                let c = spawn(&a, &sh, (sh.px, bottom_y - 100.0), (r.direction as f32 * sh.speed, 0.0), 704, (sh.damage as f32 * 1.75) as i32, sh.kb, [0.0; 3]);
                yield_at(state, PH_DONE, c)
            } else {
                yield_at(state, PH_DONE, shot(&a, &sh, sh.proj, [0.0; 3]))
            }
        }
        3818 | 3819 | 3820 | 3824 | 3825 | 3826 | 3829 | 3830 | 3831 | 3832 | 3833 | 3834 => {
            yield_at(state, PH_SENTRY_PAY, OutWriter::call_entry(PLAYER_ENTRY_PAY_DD2_CRYSTALS_BEFORE_USE).item(a.row).build()?)
        }
        65 => {
            let m = mouse_world(state, ctx);
            let mut vec = m;
            let v68 = safe_normalize(sh.px - m.0, sh.py - m.1, (0.0, -1.0));
            let mut guard = 0;
            while vec.1 > sh.py && solid_tile(to_tile(vec.0, vec.1))? {
                vec = (vec.0 + v68.0 * 16.0, vec.1 + v68.1 * 16.0);
                guard += 1;
                if guard > 100_000 {
                    return Err(PLAYER_ERR_BAD_STATE);
                }
            }
            yield_at(state, PH_DONE, shot(&a, &sh, sh.proj, [0.0, vec.1, 0.0]))
        }
        4923 => yield_at(state, PH_4923, OutWriter::call_entry(PLAYER_ENTRY_GET_ADJUSTED_ITEM_SCALE).item(a.row).build()?),
        1910 => yield_at(state, PH_DONE, shot(&a, &sh, sh.proj, [1.0, 0.0, 0.0])),
        5134 | 5495 => yield_at(state, PH_DONE, shot(&a, &sh, sh.proj, [0.0, 1.0, 0.0])),
        6155 => {
            let m = mouse_world(state, ctx);
            yield_at(state, PH_6155, OutWriter::call_entry(PLAYER_ENTRY_LIMIT_POINT_TO_REACHABLE_AREA).vec2(m).build()?)
        }
        6173 => {
            let m = mouse_world(state, ctx);
            yield_at(state, PH_6173_LIMIT, OutWriter::call_entry(PLAYER_ENTRY_LIMIT_POINT_TO_REACHABLE_AREA).vec2(m).build()?)
        }
        5461 => {
            if state.record.killing_card_fire_type == 3 {
                let mut c = service(U19_SERVICE_KILLING_CARD_ALL_STOPPED);
                c.ints[1] = sh.proj;
                return yield_at(state, PH_KC_CHECK, c);
            }
            killing_card_switch(state, rng, &a)
        }
        _ if matches!(sh.proj, 121 | 122 | 123 | 124 | 597 | 125 | 126) => {
            yield_at(state, PH_GEM_PACK, OutWriter::call_entry(PLAYER_ENTRY_PACK_GEM_STAFF_FEATURES).int(sh.proj).build()?)
        }
        _ => tail_start(state, ctx, rng, &a, &s),
    }
}

// ---- 4956 / 5669 (Zenith, Starfury-likes) ----

fn zenith_resume(state: &mut PlayerState, h: &PlayerHostResult, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &Args) -> Result<PlayerCommand, i32> {
    let num171 = scratch(state, 0);
    let mc = mounted_center(state);
    let mut v49;
    if state.phase == PH_ZEN_LIMIT {
        let p4 = ArgReader::outputs(h).vec2()?;
        set_scratch_f(state, 0, p4.0);
        set_scratch_f(state, 1, p4.1);
        v49 = (p4.0 - mc.0, p4.1 - mc.1);
        if num171 == 1 || num171 == 2 {
            set_scratch_f(state, 2, v49.0);
            set_scratch_f(state, 3, v49.1);
            return yield_at(state, PH_ZEN_MASK, service(U19_SERVICE_CHASE_MASK));
        }
    } else {
        let p4 = (scratch_f(state, 0), scratch_f(state, 1));
        v49 = (scratch_f(state, 2), scratch_f(state, 3));
        let target = zenith_target(ctx, &host_ints(h), p4, 400.0)?;
        if let Some(k) = target {
            let c = ctx.npc(k).ok_or(PLAYER_ERR_TABLE)?.center();
            v49 = (c.0 - mc.0, c.1 - mc.1);
        }
        let mut flag9 = num171 == 2;
        if num171 == 1 && target.is_none() {
            flag9 = true;
        }
        if flag9 {
            let r = next_circular(rng, 150.0, 150.0);
            v49 = (v49.0 + r.0, v49.1 + r.1);
        }
    }
    let v48 = (vector_div(v49.0, 2.0), vector_div(v49.1, 2.0));
    let ai7 = next_range(rng, -100, 101)? as f32;
    let sh = Sh::load(state);
    let num172 = scratch(state, 1);
    yield_at(state, PH_DONE, spawn(a, &sh, sh.pp(), v48, sh.proj, sh.damage, sh.kb, [ai7, num172 as f32, 0.0]))
}

// ---- multi-shot loops (3859, 3870, 3788, 3546) ----

fn spawn_3859(state: &PlayerState, a: &Args, sh: &Sh, k: i32) -> PlayerCommand {
    let v51 = (sh.n4 * 0.8, sh.n5 * 0.8);
    let v52 = safe_normalize(v51.0, v51.1, (0.0, -1.0));
    let num173 = PI / 180.0 * (-state.record.direction) as f32;
    let num174 = -2.5f32 + k as f32;
    let v = (v51.0 + v52.0 * num174 * 0.5, v51.1 + v52.1 * num174 * 0.5);
    let v = rotated_by(v.0, v.1, (num174 * num173) as f64);
    spawn(a, sh, sh.pp(), v, sh.proj, sh.damage, sh.kb, [0.0; 3])
}

fn spawn_3870(state: &PlayerState, a: &Args, sh: &Sh, k: i32) -> PlayerCommand {
    let v54 = (sh.n4 * 0.8, sh.n5 * 0.8);
    let v55 = safe_normalize(v54.0, v54.1, (0.0, -1.0));
    let num175 = PI / 180.0 * (-state.record.direction) as f32;
    let kf = k as f32;
    let v = (v54.0 + v55.0 * kf * 1.0, v54.1 + v55.1 * kf * 1.0);
    let v = rotated_by(v.0, v.1, (kf * num175) as f64);
    spawn(a, sh, sh.pp(), v, sh.proj, sh.damage, sh.kb, [0.0; 3])
}

fn spawn_3788(state: &PlayerState, a: &Args, sh: &Sh, k: i32, rng: &mut UnifiedRandom) -> PlayerCommand {
    let v60 = (sh.n4, sh.n5);
    let num182 = PI / 4.0;
    if k < 4 {
        let angle = if k % 2 == 0 { num182 * (nf(rng) * 0.5 + 0.5) } else { (0.0 - num182) * (nf(rng) * 0.5 + 0.5) };
        let n = safe_normalize(v60.0, v60.1, (0.0, 0.0));
        let rv = rotated_by(n.0, n.1, angle as f64);
        let d = nfd(rng);
        let v = (v60.0 + rv.0 * d * 2.0, v60.1 + rv.1 * d * 2.0);
        spawn(a, sh, sh.pp(), v, sh.proj, sh.damage, sh.kb, [0.0; 3])
    } else {
        let dir = state.record.direction as f32;
        let n = safe_normalize(v60.0, v60.1, (1.0 * dir, 0.0 * dir));
        let m = sh.speed * 1.3;
        spawn(a, sh, sh.pp(), (n.0 * m, n.1 * m), 661, sh.damage * 2, sh.kb, [0.0; 3])
    }
}

fn spawn_3546(state: &PlayerState, a: &Args, sh: &Sh, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let num193 = sh.n4 + next_range(rng, -40, 41)? as f32 * 0.05;
    let num194 = sh.n5 + next_range(rng, -40, 41)? as f32 * 0.05;
    let rv = rotated_by(num193, num194, (-PI / 2.0 * state.record.direction as f32) as f64);
    let n = normalize(rv.0, rv.1);
    let v66 = (sh.px + n.0 * 6.0, sh.py + n.1 * 6.0);
    let ty = 167 + next_max(rng, 4)?;
    Ok(spawn(a, sh, v66, (num193, num194), ty, sh.damage, sh.kb, [0.0, 1.0, 0.0]))
}

fn loop_resume(state: &mut PlayerState, _ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &Args) -> Result<PlayerCommand, i32> {
    let k = scratch(state, 0) + 1;
    set_scratch(state, 0, k);
    let sh = Sh::load(state);
    let phase = state.phase;
    let c = match phase {
        PH_3859 if k < 6 => spawn_3859(state, a, &sh, k),
        PH_3870 if k <= 2 => spawn_3870(state, a, &sh, k),
        PH_3788 if k <= 4 => spawn_3788(state, a, &sh, k, rng),
        PH_3546 if k < 2 => spawn_3546(state, a, &sh, rng)?,
        _ => return finish(state, done()),
    };
    yield_at(state, phase, c)
}

// ---- 46 (Light's Bane) ----

fn item46_resume(state: &mut PlayerState, h: &PlayerHostResult, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &Args) -> Result<PlayerCommand, i32> {
    let mut sh = Sh::load(state);
    let v61 = (scratch_f(state, 0), scratch_f(state, 1));
    let mut v62 = (scratch_f(state, 2), scratch_f(state, 3));
    if state.phase == PH_46_MASK {
        if let Some(k) = zenith_target(ctx, &host_ints(h), v62, 50.0)? {
            let n = ctx.npc(k).ok_or(PLAYER_ERR_TABLE)?;
            let c = n.center();
            let r = next_circular(rng, (n.width / 2) as f32, (n.height / 2) as f32);
            v62 = (c.0 + r.0, c.1 + r.1);
        } else {
            let r = next_circular(rng, 20.0, 20.0);
            v62 = (v62.0 + r.0, v62.1 + r.1);
        }
        set_scratch_f(state, 2, v62.0);
        set_scratch_f(state, 3, v62.1);
        let crit = next_max(rng, 100)? < state.record.melee_crit;
        let mut c = call(PLAYER_CALL_TRY_CONSUMING_TIMER_CRIT);
        c.ints[1] = (v62.0 - 16.0 / 2.0) as i32;
        c.ints[2] = (v62.1 - 16.0 / 2.0) as i32;
        c.ints[3] = 16;
        c.ints[4] = 16;
        c.ints[5] = crit as i32;
        return yield_at(state, PH_46_CRIT, c);
    }
    let crit = h.bool_value != 0;
    let mut ai10 = 1.0f32;
    if crit {
        ai10 = 2.0;
        sh.damage *= 2;
    }
    sh.store(state);
    let c = spawn(a, &sh, v62, (v61.0 * 0.001, v61.1 * 0.001), sh.proj, (sh.damage as f64 * 0.5) as i32, sh.kb, [ai10, 0.0, 0.0]);
    yield_at(state, PH_NET13, c)
}

// ---- 273, 368, 1826, 1226, 675, 674, 757 (swung sword projectiles) ----

fn swing_resume(state: &mut PlayerState, h: &PlayerHostResult, ctx: &PlayerContext, a: &Args) -> Result<PlayerCommand, i32> {
    let s = ctx.item_record(a.row).ok_or(PLAYER_ERR_TABLE)?;
    let mut sh = Sh::load(state);
    let r = state.record;
    let mc = mounted_center(state);
    let dir = r.direction as f32;
    let ai0 = dir * r.grav_dir;
    let iam = r.item_animation_max as f32;
    if state.phase == PH_SWING_SCALE {
        let scale = h.float_value;
        set_scratch_f(state, 0, scale);
        let c = match s.type_ {
            675 => spawn(a, &sh, mc, (dir, 0.0), 972, sh.damage, sh.kb, [ai0, iam, scale]),
            757 => spawn(a, &sh, mc, (dir, 0.0), 984, sh.damage, sh.kb, [ai0, iam, scale]),
            1226 => {
                let flag11 = r.chlorophyte_blade_counter <= 0;
                if flag11 {
                    sh.damage = (sh.damage as f32 * 1.5) as i32;
                    sh.kb *= 1.25;
                }
                sh.store(state);
                set_scratch(state, 0, flag11 as i32);
                spawn(a, &sh, mc, (dir, if !flag11 { 1.0 } else { 0.0 }), sh.proj, sh.damage, sh.kb, [ai0, iam, scale])
            }
            _ => spawn(a, &sh, mc, (dir, 0.0), sh.proj, sh.damage, sh.kb, [ai0, iam, scale]),
        };
        return yield_at(state, PH_SWING_2, c);
    }
    let scale = scratch_f(state, 0);
    let second = match s.type_ {
        273 => Some(spawn(a, &sh, mc, (sh.n4, sh.n5), sh.proj, sh.damage, sh.kb, [dir * r.grav_dir * 0.1, 30.0, scale])),
        675 => Some(spawn(a, &sh, mc, (sh.n4, sh.n5), sh.proj, sh.damage / 2, sh.kb, [ai0, 32.0, scale])),
        674 => Some(spawn(a, &sh, mc, (dir, 0.0), 982, 0, sh.kb, [ai0, iam, scale])),
        757 => Some(spawn(a, &sh, mc, (sh.n4 * 5.0, sh.n5 * 5.0), sh.proj, sh.damage, sh.kb, [ai0, 18.0, scale])),
        _ => None,
    };
    if let Some(c) = second {
        return yield_at(state, PH_NET13, c);
    }
    if s.type_ == 1226 && scratch(state, 0) != 0 {
        state.record.chlorophyte_blade_counter += state.record.item_animation * 3;
    }
    let who = state.record.who_am_i;
    yield_at(state, PH_DONE, net13(who))
}

// ---- 190 (Blade of Grass) ----

fn item190_resume(state: &mut PlayerState, h: &PlayerHostResult, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &Args) -> Result<PlayerCommand, i32> {
    let sh = Sh::load(state);
    let r = state.record;
    let (dir, grav) = (r.direction as f32, r.grav_dir);
    let mut v63 = (scratch_f(state, 0), scratch_f(state, 1));
    let target = zenith_target(ctx, &host_ints(h), v63, 150.0)?;
    if let Some(k) = target {
        let n = ctx.npc(k).ok_or(PLAYER_ERR_TABLE)?;
        v63 = next_from_rect(rng, [n.position_x as i32, n.position_y as i32, n.width, n.height]);
    } else {
        let c = next_circular(rng, 20.0, 20.0);
        v63 = (v63.0 + c.0, v63.1 + c.1);
    }
    let center = r.center();
    let ox = nfd(rng) * r.width as f32 / 2.0;
    let oy = (r.height / 2) as f32;
    let mut v64 = (center.0 + ox * dir, center.1 + oy * grav);
    let v6 = (v63.0 - v64.0, v63.1 - v64.1);
    let num184 = (PI + TWO_PI * nf(rng) * 1.5) * ((-r.direction) as f32 * grav);
    let num185 = 60;
    let mut num186 = num184 / num185 as f32;
    let num187 = 16.0f32;
    let num188 = len(v6.0, v6.1);
    if num186.abs() >= 0.17 {
        num186 *= 0.7;
    }
    let mut v65 = (num187, 0.0f32);
    let mut v7 = v65;
    let mut num189 = 0;
    while len(v7.0, v7.1) < num188 && num189 < num185 {
        num189 += 1;
        v7 = (v7.0 + v65.0, v7.1 + v65.1);
        v65 = rotated_by(v65.0, v65.1, num186 as f64);
    }
    let num190 = crate::npc::to_rotation(v7.0, v7.1);
    let n6 = safe_normalize(v6.0, v6.1, (0.0, 1.0));
    let rv = rotated_by(n6.0, n6.1, (0.0 - num190 - num186) as f64);
    let mut sp2 = (rv.0 * num187, rv.1 * num187);
    if num189 == num185 {
        sp2 = (dir * num187, 0.0 * num187);
    }
    if target.is_none() {
        v64.1 -= grav * 24.0;
        sp2 = rotated_by(sp2.0, sp2.1, (dir * grav * TWO_PI * 0.14) as f64);
    }
    let c = spawn(a, &sh, v64, sp2, sh.proj, (sh.damage as f64 * 0.25) as i32, sh.kb, [num186, num189 as f32, 0.0]);
    yield_at(state, PH_NET13, c)
}

// ---- sentries (3818..3834) ----

fn sentry_resume(state: &mut PlayerState, h: &PlayerHostResult, ctx: &PlayerContext, a: &Args) -> Result<PlayerCommand, i32> {
    match state.phase {
        PH_SENTRY_PAY => {
            let s = ctx.item_record(a.row).ok_or(PLAYER_ERR_TABLE)?;
            yield_at(state, PH_SENTRY_SPOT, OutWriter::call_entry(PLAYER_ENTRY_FIND_SENTRY_RESTING_SPOT).int(s.shoot).build()?)
        }
        PH_SENTRY_SPOT => {
            let mut out = ArgReader::outputs(h);
            let (world_x, world_y, push) = (out.int()?, out.int()?, out.int()?);
            let s = ctx.item_record(a.row).ok_or(PLAYER_ERR_TABLE)?;
            let r = state.record;
            let (mut num197, mut num198, mut num199) = (0, 0, 0);
            match s.type_ {
                3824..=3826 => {
                    // Projectile.GetBallistraShotDelay(this)
                    num198 = 160;
                    if r.set_squire_t3 != 0 {
                        num198 = 100;
                    }
                    if r.ballista_panic != 0 {
                        num198 = 60;
                    }
                    if r.ballista_panic != 0 && r.set_squire_t3 != 0 {
                        num198 = 30;
                    }
                }
                3832..=3834 => {
                    // Projectile.GetExplosiveTrapCooldown(this)
                    num199 = 90;
                    if r.set_huntress_t2 != 0 {
                        num199 = 60;
                    }
                    if r.set_huntress_t3 != 0 {
                        num199 = 30;
                    }
                }
                3818 => {
                    num197 = 1;
                    num198 = 80;
                }
                3819 => {
                    num197 = 1;
                    num198 = 70;
                }
                3820 => {
                    num197 = 1;
                    num198 = 60;
                }
                _ => {}
            }
            set_scratch(state, 0, num199);
            let sh = Sh::load(state);
            let c = spawn(a, &sh, (world_x as f32, (world_y - push) as f32), (0.0, 0.0), sh.proj, sh.damage, sh.kb, [num197 as f32, num198 as f32, 0.0]);
            yield_at(state, PH_SENTRY_SPAWNED, c)
        }
        PH_SENTRY_SPAWNED => {
            let sh = Sh::load(state);
            let mut c = service(U19_SERVICE_SET_PROJECTILE_FIELDS);
            c.ints[1] = h.int_value;
            c.ints[2] = FIELD_ORIGINAL_DAMAGE | FIELD_LOCAL_AI0;
            c.ints[3] = sh.item_damage;
            c.floats[0] = scratch(state, 0) as f32;
            yield_at(state, PH_SENTRY_FIELDS, c)
        }
        _ => yield_at(state, PH_DONE, call(PLAYER_CALL_UPDATE_MAX_TURRETS)),
    }
}

// ---- 6155 ----

fn item6155_resume(state: &mut PlayerState, h: &PlayerHostResult, _ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &Args) -> Result<PlayerCommand, i32> {
    let p5 = ArgReader::outputs(h).vec2()?;
    let mut sh = Sh::load(state);
    let r = state.record;
    let input = state.input;
    let mut guard = 0;
    while can_hit_line(&input, (r.position_x, r.position_y), r.width, r.height, sh.pp(), 1, 1)? {
        sh.px += sh.n4;
        sh.py += sh.n5;
        if len(sh.px - p5.0, sh.py - p5.1) < 20.0 + sh.n4.abs() + sh.n5.abs() {
            sh.px = p5.0;
            sh.py = p5.1;
            break;
        }
        guard += 1;
        if guard > 100_000 {
            return Err(PLAYER_ERR_BAD_STATE);
        }
    }
    let v69 = safe_normalize(sh.n4, sh.n5, (1.0, 1.0));
    let mut num201 = 16;
    while num201 > 0 && solid_tile_no_platforms(to_tile(sh.px, sh.py))? {
        num201 -= 1;
        sh.px -= v69.0;
        sh.py -= v69.1;
    }
    sh.store(state);
    let num202 = next_max(rng, MAX_FLOAT_INT_PLUS_1)?;
    yield_at(state, PH_DONE, spawn(a, &sh, sh.pp(), (0.0, 0.0), sh.proj, sh.damage, sh.kb, [-1.0, 0.0, num202 as f32]))
}

// ---- 6173 ----

fn item6173_loop(state: &mut PlayerState, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let (num206, num207, count) = (scratch(state, 0), scratch(state, 1), scratch(state, 2));
    if num207 < 2 && num206 < count {
        let k = next_max(rng, count)?;
        return yield_at(state, PH_6173_TARGET, OutWriter::call(PLAYER_CALL_SPARKLE_GUITAR_TARGET).int(k).build()?);
    }
    finish(state, done())
}

fn item6173_resume(state: &mut PlayerState, h: &PlayerHostResult, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &Args) -> Result<PlayerCommand, i32> {
    let sh = Sh::load(state);
    match state.phase {
        PH_6173_LIMIT => {
            let mut p6 = ArgReader::outputs(h).vec2()?;
            let num203 = len(sh.n4 * 20.0, sh.n5 * 20.0);
            let num204 = len(p6.0 - sh.px, p6.1 - sh.py);
            if num204 < num203 {
                let n = safe_normalize(sh.n4, sh.n5, (1.0, 0.0));
                p6 = (p6.0 + n.0 * (num203 - num204), p6.1 + n.1 * (num203 - num204));
            }
            let c = next_circular(rng, 20.0, 20.0);
            p6 = (p6.0 + c.0, p6.1 + c.1);
            let num205 = next_max(rng, MAX_FLOAT_INT_PLUS_1)?;
            yield_at(state, PH_6173_SPAWNED, spawn(a, &sh, p6, (0.0, 0.0), sh.proj, sh.damage, sh.kb, [-1.0, 0.0, num205 as f32]))
        }
        PH_6173_SPAWNED => yield_at(state, PH_6173_LIST, OutWriter::call(PLAYER_CALL_SPARKLE_GUITAR_TARGET).int(-1).build()?),
        PH_6173_LIST => {
            set_scratch(state, 0, 0);
            set_scratch(state, 1, 0);
            set_scratch(state, 2, h.int_value);
            item6173_loop(state, rng)
        }
        PH_6173_TARGET => {
            let who = host_ints(h)[0];
            let p6 = ctx.npc(who).ok_or(PLAYER_ERR_TABLE)?.center();
            let d1 = safe_normalize(p6.0 - sh.px, p6.1 - sh.py, (1.0, 0.0));
            let d2 = safe_normalize(sh.n4, sh.n5, (1.0, 0.0));
            if !(d1.0 * d2.0 + d1.1 * d2.1 < 0.5) {
                let mut v70 = sh.pp();
                let v71 = move_towards((0.0, 0.0), (p6.0 - v70.0, p6.1 - v70.1), 8.0);
                let mut guard = 0;
                while can_hit_line(&state.input, v70, 0, 0, (v70.0 + v71.0, v70.1 + v71.1), 0, 0)? && dist(v70, p6) > 8.0 {
                    v70 = (v70.0 + v71.0, v70.1 + v71.1);
                    guard += 1;
                    if guard > 100_000 {
                        return Err(PLAYER_ERR_BAD_STATE);
                    }
                }
                if !(dist(v70, p6) > 16.0) {
                    set_scratch(state, 1, scratch(state, 1) + 1);
                    let num205 = next_max(rng, MAX_FLOAT_INT_PLUS_1)?;
                    return yield_at(state, PH_6173_SHOT, spawn(a, &sh, v70, (0.0, 0.0), sh.proj, sh.damage, sh.kb, [-1.0, 0.0, num205 as f32]));
                }
            }
            set_scratch(state, 0, scratch(state, 0) + 1);
            item6173_loop(state, rng)
        }
        _ => {
            set_scratch(state, 0, scratch(state, 0) + 1);
            item6173_loop(state, rng)
        }
    }
}

// ---- 5461 (killing card) ----

fn killing_card_shot(a: &Args, sh: &Sh, rng: &mut UnifiedRandom, sign: f32) -> Result<PlayerCommand, i32> {
    let num209 = 1.0f32;
    let ai2 = (next_max(rng, 2)? * 2 - 1) as f32 * 0.4;
    Ok(spawn(a, sh, sh.pp(), (sh.n4 * sign, sh.n5 * sign), sh.proj, (sh.damage as f32 * num209) as i32, sh.kb, [0.0, 0.0, ai2]))
}

fn killing_card_spread(a: &Args, sh: &Sh, k: i32, num214: i32) -> PlayerCommand {
    let num209 = 1.0f32;
    let num211 = 6.0f32;
    let num212 = num211 - 1.0;
    let num213 = PI / 4.0 / num212;
    let v = rotated_by(sh.n4, sh.n5, (num213 * ((0.0 - num212) * 0.5 + k as f32)) as f64);
    spawn(a, sh, sh.pp(), v, sh.proj, (sh.damage as f32 * num209) as i32, sh.kb, [0.0, 0.0, num214 as f32 * 0.4])
}

fn killing_card_switch(state: &mut PlayerState, rng: &mut UnifiedRandom, a: &Args) -> Result<PlayerCommand, i32> {
    let sh = Sh::load(state);
    match state.record.killing_card_fire_type {
        1 => {
            let c = killing_card_shot(a, &sh, rng, 1.0)?;
            yield_at(state, PH_KC_1, c)
        }
        2 => {
            set_scratch(state, 0, 0);
            set_scratch(state, 1, -1);
            yield_at(state, PH_KC_2, killing_card_spread(a, &sh, 0, -1))
        }
        3 => {
            let mut c = service(U19_SERVICE_KILLING_CARD_DETONATE);
            c.ints[1] = sh.proj;
            yield_at(state, PH_KC_POST, c)
        }
        _ => {
            let c = killing_card_shot(a, &sh, rng, 1.0)?;
            yield_at(state, PH_KC_POST, c)
        }
    }
}

fn killing_card_resume(state: &mut PlayerState, h: &PlayerHostResult, rng: &mut UnifiedRandom, a: &Args) -> Result<PlayerCommand, i32> {
    let sh = Sh::load(state);
    match state.phase {
        PH_KC_CHECK => {
            if h.bool_value != 0 {
                state.record.killing_card_fire_type = 0;
            }
            killing_card_switch(state, rng, a)
        }
        PH_KC_1 => {
            let c = killing_card_shot(a, &sh, rng, -1.0)?;
            yield_at(state, PH_KC_POST, c)
        }
        PH_KC_2 => {
            let mut num214 = scratch(state, 1);
            if next_max(rng, 2)? == 0 {
                num214 *= -1;
            }
            let k = scratch(state, 0) + 1;
            set_scratch(state, 0, k);
            set_scratch(state, 1, num214);
            if (k as f32) < 6.0 {
                return yield_at(state, PH_KC_2, killing_card_spread(a, &sh, k, num214));
            }
            killing_card_post(state)
        }
        _ => killing_card_post(state),
    }
}

fn killing_card_post(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    r.killing_card_fire_type += 1;
    if r.killing_card_fire_type < 0 || r.killing_card_fire_type > 3 {
        r.killing_card_fire_type = 0;
    }
    finish(state, done())
}

// ---- gem staffs (projToShoot 121..126, 597) ----

const GEM_HOMING: i32 = 1 << 0;
const GEM_FAST_THEN_SLOW: i32 = 1 << 1;
const GEM_CAN_BOUNCE: i32 = 1 << 2;
const GEM_AOE_EXPLOSION: i32 = 1 << 3;
const GEM_SWIRL_TWINS: i32 = 1 << 4;
const GEM_AR_PEN_SPREAD: i32 = 1 << 5;
const GEM_ALL_GEMS: i32 = 1 << 7;
const GEM_REPEATS_GEM: i32 = 1 << 8;
const GEM_ALL_GEMS_2: i32 = 1 << 9;
const GEM_LIST: [i32; 7] = [121, 122, 123, 124, 597, 125, 126];

/// `Projectile.GemStaffFeatures.GetDamageMultiplier()`.
fn gem_damage_multiplier(bits: i32) -> f32 {
    if bits & (GEM_ALL_GEMS | GEM_ALL_GEMS_2) != 0 {
        return 1.0;
    }
    let mut num = 1.0f32;
    if bits & GEM_SWIRL_TWINS != 0 {
        num = cs_min_f32(num, 0.6);
    }
    if bits & GEM_CAN_BOUNCE != 0 {
        num = cs_min_f32(num, 0.8);
    }
    if bits & GEM_AR_PEN_SPREAD != 0 {
        num = cs_min_f32(num, 0.5);
    }
    num
}

/// The gem shot `k` of mode `mode` (2 AllGems2: k 1..=7; 1 AllGems: k 1..=3; 0 single: k 0, and 1 for the twin).
fn gem_spawn(state: &mut PlayerState, a: &Args, k: i32) -> PlayerCommand {
    let mut sh = Sh::load(state);
    let (mode, bits) = (scratch(state, 3), scratch(state, 1));
    let num216 = ff(bits);
    let v = (sh.n4, sh.n5);
    match mode {
        2 => {
            let num222 = 7;
            let num223 = 4;
            let num225 = if state.record.direction == -1 { num222 + 1 - k } else { k };
            sh.proj = match num225 {
                1 => 121,
                2 => 122,
                3 => 123,
                4 => 126,
                5 => 124,
                6 => 597,
                7 => 125,
                _ => sh.proj,
            };
            sh.store(state);
            let num226 = k - num223;
            let rv = rotated_by(v.0, v.1, (num226 as f32 * (PI / 4.0) / 10.0) as f64);
            let m = remap(num226.abs() as f32, 0.0, (num223 - 1) as f32, 1.3, 1.0);
            spawn(a, &sh, sh.pp(), (rv.0 * m, rv.1 * m), sh.proj, sh.damage, sh.kb, [num216, k as f32, 0.0])
        }
        1 => {
            let num228 = 2;
            let num230 = k - num228;
            let rv = rotated_by(v.0, v.1, (num230 as f32 * (PI / 4.0) / 10.0) as f64);
            let m = remap(num230.abs() as f32, 0.0, (num228 - 1) as f32, 1.1, 1.0);
            spawn(a, &sh, sh.pp(), (rv.0 * m, rv.1 * m), sh.proj, sh.damage, sh.kb, [num216, k as f32, 0.0])
        }
        _ => {
            let ai1 = if k == 0 { 0.0 } else { 1.0 };
            shot(a, &sh, sh.proj, [num216, ai1, 0.0])
        }
    }
}

fn gem_resume(state: &mut PlayerState, h: &PlayerHostResult, rng: &mut UnifiedRandom, a: &Args) -> Result<PlayerCommand, i32> {
    if state.phase == PH_GEM_PACK {
        let mut sh = Sh::load(state);
        let mut bits = fi(h.float_value);
        if bits & GEM_ALL_GEMS != 0 {
            bits |= GEM_HOMING | GEM_CAN_BOUNCE | GEM_AOE_EXPLOSION | GEM_FAST_THEN_SLOW;
        }
        let flag13 = bits & GEM_SWIRL_TWINS != 0;
        if bits & GEM_FAST_THEN_SLOW != 0 {
            sh.n4 *= 5.0;
            sh.n5 *= 5.0;
        }
        if bits & GEM_CAN_BOUNCE != 0 {
            sh.n4 *= 1.25;
            sh.n5 *= 1.25;
        }
        if bits & GEM_AR_PEN_SPREAD != 0 {
            let e = next_circular_edge(rng, 12.0, 12.0);
            sh.px += e.0;
            sh.py += e.1;
        }
        let mult = gem_damage_multiplier(bits);
        sh.damage = (sh.damage as f32 * mult) as i32;
        if bits & GEM_REPEATS_GEM != 0 {
            sh.damage += 4;
            sh.kb += 1.0;
        }
        let mode = if bits & GEM_ALL_GEMS_2 != 0 {
            2
        } else if bits & GEM_ALL_GEMS != 0 {
            1
        } else {
            0
        };
        if mode != 0 {
            sh.proj = GEM_LIST[next_max(rng, 7)? as usize];
        }
        sh.store(state);
        set_scratch(state, 1, bits);
        set_scratch(state, 2, flag13 as i32);
        set_scratch(state, 3, mode);
        let k = if mode == 0 { 0 } else { 1 };
        set_scratch(state, 0, k);
        let c = gem_spawn(state, a, k);
        return yield_at(state, PH_GEM_LOOP, c);
    }
    let k = scratch(state, 0) + 1;
    set_scratch(state, 0, k);
    let more = match scratch(state, 3) {
        2 => k <= 7,
        1 => k <= 3,
        _ => k == 1 && scratch(state, 2) != 0,
    };
    if more {
        let c = gem_spawn(state, a, k);
        return yield_at(state, PH_GEM_LOOP, c);
    }
    let who = state.record.who_am_i;
    yield_at(state, PH_DONE, net13(who))
}

// ---- the generic shot (49982-50074) ----

fn tail_start(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &Args, s: &ItemRecord) -> Result<PlayerCommand, i32> {
    let sh = Sh::load(state);
    let proj = sh.proj;
    let (mut ai12, mut ai13, mut ai14) = (0.0f32, 0.0f32, 0.0f32);
    if proj == 88 {
        ai12 = next_range(rng, 3, 6)? as f32;
    }
    if proj == 80 || proj == 442 {
        ai12 = state.statics.tile_target_x as f32;
        ai13 = state.statics.tile_target_y as f32;
    }
    if proj == 826 {
        ai13 = next_max(rng, 3)? as f32;
    }
    if s.type_ == 949 {
        ai13 = 1.0;
    }
    if s.type_ == 3772 || s.type_ == 3352 {
        ai12 = next_range(rng, -5, 1)? as f32;
    }
    if s.type_ == 2880 {
        ai12 = -1.0;
    }
    if proj == 22 {
        ai14 = next_range(rng, 0, 20000)? as f32;
    }
    set_scratch_f(state, 0, ai12);
    set_scratch_f(state, 1, ai13);
    set_scratch_f(state, 2, ai14);
    if proj == 26 || proj == 35 {
        for k in 0..50 {
            let it = ctx.item(k).ok_or(PLAYER_ERR_TABLE)?;
            let shoot = it.record.shoot;
            if !it.set(PLAYER_ITEM_SET_IS_AIR) && shoot != proj && (shoot == 26 || shoot == 35) {
                set_scratch(state, 0, k);
                return yield_at(state, PH_TAIL_DMG, OutWriter::call_entry(PLAYER_ENTRY_GET_WEAPON_DAMAGE).item(k).build()?);
            }
        }
    }
    tail_main(state, rng, a)
}

fn tail_main(state: &mut PlayerState, rng: &mut UnifiedRandom, a: &Args) -> Result<PlayerCommand, i32> {
    let mut sh = Sh::load(state);
    if sh.proj == 206 {
        let c = next_circular(rng, 12.0, 12.0);
        sh.px += c.0 - sh.n4 * 1.0;
        sh.py += c.1 - sh.n5 * 1.0;
    }
    if sh.proj == 1114 {
        let c = next_circular(rng, 4.0, 4.0);
        sh.px += c.0;
        sh.py += c.1;
        let v = rotated_by_random(rng, sh.n4, sh.n5, 0.15707963705062866);
        sh.n4 = v.0;
        sh.n5 = v.1;
    }
    sh.store(state);
    let ai = [scratch_f(state, 0), scratch_f(state, 1), scratch_f(state, 2)];
    yield_at(state, PH_TAIL_MAIN, shot(a, &sh, sh.proj, ai))
}

/// After the generic shot (`num232` in scratch 3): projectile flags, proximity mines, achievements, shoot-on-release,
/// the sync. `from` is the first step still to run.
fn tail_after(state: &mut PlayerState, ctx: &PlayerContext, a: &Args, from: i32) -> Result<PlayerCommand, i32> {
    let row = ctx.item(a.row).ok_or(PLAYER_ERR_TABLE)?;
    let t = row.record.type_;
    let num232 = scratch(state, 3);
    if from <= 0 {
        let mut mask = 0;
        if t == 726 {
            mask |= FIELD_MAGIC;
        }
        if t == 6161 {
            mask |= FIELD_ORIGINAL_DAMAGE;
        }
        if t == 724 || t == 676 {
            mask |= FIELD_MELEE;
        }
        if mask != 0 {
            let mut c = service(U19_SERVICE_SET_PROJECTILE_FIELDS);
            c.ints[1] = num232;
            c.ints[2] = mask;
            c.ints[3] = Sh::load(state).item_damage;
            return yield_at(state, PH_TAIL_FIELDS, c);
        }
    }
    if from <= 1 && t == 760 {
        return yield_at(state, PH_TAIL_MINES, OutWriter::call_entry(PLAYER_ENTRY_DESTROY_OLDEST_PROXIMITY_MINES).int(20).build()?);
    }
    if from <= 2 {
        let mut c = presentation(U19_PRESENTATION_SPAWN_ACHIEVEMENTS);
        c.ints[1] = num232;
        return yield_at(state, PH_TAIL_ACH, c);
    }
    if row.set(PLAYER_ITEM_SET_SHOOTS_ON_USE_RELEASE) {
        let anim = state.record.item_animation;
        item_use::set_item_time(&mut state.record, anim);
        state.record.item_animation = 0;
    }
    let who = state.record.who_am_i;
    yield_at(state, PH_DONE, net13(who))
}

fn tail_resume(state: &mut PlayerState, h: &PlayerHostResult, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &Args) -> Result<PlayerCommand, i32> {
    match state.phase {
        PH_TAIL_DMG => {
            set_scratch(state, 1, h.int_value);
            let k = scratch(state, 0);
            let it = ctx.item_record(k).ok_or(PLAYER_ERR_TABLE)?;
            yield_at(state, PH_TAIL_KB, OutWriter::call_entry(PLAYER_ENTRY_GET_WEAPON_KNOCKBACK).item(k).float(it.knock_back).build()?)
        }
        PH_TAIL_KB => {
            let kb = h.float_value;
            let k = scratch(state, 0);
            let it = ctx.item_record(k).ok_or(PLAYER_ERR_TABLE)?;
            set_scratch_f(state, 2, 1.0);
            let sh = Sh::load(state);
            let ai = [scratch_f(state, 0), scratch_f(state, 1), 1.0];
            let c = spawn(a, &sh, sh.pp(), (0.0 - sh.n4, 0.0 - sh.n5), it.shoot, scratch(state, 1), kb, ai);
            yield_at(state, PH_TAIL_ALT, c)
        }
        PH_TAIL_ALT => tail_main(state, rng, a),
        PH_TAIL_MAIN => {
            set_scratch(state, 3, h.int_value);
            tail_after(state, ctx, a, 0)
        }
        PH_TAIL_FIELDS => tail_after(state, ctx, a, 1),
        PH_TAIL_MINES => tail_after(state, ctx, a, 2),
        _ => tail_after(state, ctx, a, 3),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry, tables_empty};

    /// Run segment C directly (the chain is admitted only with units 17 and 18).
    fn seg(state: &mut PlayerState, items: &mut [PlayerItemRow], host: Option<PlayerHostResult>, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
        let (ps, ns, js) = tables_empty();
        let input = state.input;
        let cells: &[std::cell::Cell<PlayerItemRow>] = std::cell::Cell::from_mut(items).as_slice_of_cells();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: cells };
        shoot_segment(state, host.as_ref(), &ctx, rng)
    }

    fn seg_state(item_type: i32, proj: i32) -> (PlayerState, Vec<PlayerItemRow>) {
        let mut items = item_table();
        items[0].record.type_ = item_type;
        items[0].record.shoot = proj;
        items[0].sets = 0;
        let mut state = PlayerState { phase: SEGMENT_C, ..PlayerState::default() };
        state.args = OutWriter::done().int(0).item(0).int(20).bool(true).build().unwrap();
        state.record.who_am_i = 0;
        state.record.direction = 1;
        state.record.grav_dir = 1.0;
        let mut l = state.locals;
        let mut f = state.locals_f;
        l[SHOOT_PROJ_TO_SHOOT] = proj;
        l[SHOOT_DAMAGE] = 20;
        l[SHOOT_ITEM_DAMAGE] = 18;
        l[SHOOT_USED_AMMO] = 0;
        f[SHOOT_SPEED] = 10.0;
        f[SHOOT_KNOCKBACK] = 2.0;
        f[SHOOT_POINT_X] = 100.0;
        f[SHOOT_POINT_Y] = 200.0;
        f[SHOOT_NUM4] = 6.0;
        f[SHOOT_NUM5] = -8.0;
        state.locals = l;
        state.locals_f = f;
        (state, items)
    }

    fn answer(i: i32) -> PlayerHostResult {
        PlayerHostResult { int_value: i, ..PlayerHostResult::default() }
    }

    #[test]
    fn generic_shot_spawns_then_achievements_sync_and_done() {
        let (mut state, mut items) = seg_state(39, 1); // Wooden Bow, Wooden Arrow
        let mut rng = UnifiedRandom::new(5);
        let c = seg(&mut state, &mut items, None, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[3], { c.floats }[0], { c.floats }[2]), (PLAYER_CMD_SPAWN_PROJECTILE, 1, 20, PROJ_SOURCE_ITEM_WITH_AMMO, 100.0, 6.0));
        let c = seg(&mut state, &mut items, Some(answer(7)), &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_PRESENTATION, U19_PRESENTATION_SPAWN_ACHIEVEMENTS, 7));
        let c = seg(&mut state, &mut items, Some(answer(0)), &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[3]), (PLAYER_CMD_NET_SEND, 13, 0));
        let c = seg(&mut state, &mut items, Some(answer(0)), &mut rng).unwrap();
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn fixed_type_and_whip_branches() {
        let (mut state, mut items) = seg_state(3540, 1);
        let mut rng = UnifiedRandom::new(5);
        let c = seg(&mut state, &mut items, None, &mut rng).unwrap();
        assert_eq!({ c.ints }[0], 630);
        let c = seg(&mut state, &mut items, Some(answer(3)), &mut rng).unwrap();
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        // A whip: one shot, then the whip-swing counters.
        let (mut state, mut items) = seg_state(4672, 841);
        let c = seg(&mut state, &mut items, None, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_SPAWN_PROJECTILE, 841));
        let c = seg(&mut state, &mut items, Some(answer(3)), &mut rng).unwrap();
        assert_eq!(({ c.kind }, { state.record.repeat_whip_swings }, { state.record.repeat_whips_reset_cooldown }), (PLAYER_CMD_DONE, 1, 120));
        // 3859: six shots of 710.
        let (mut state, mut items) = seg_state(3859, 1);
        let mut kinds = vec![];
        let mut c = seg(&mut state, &mut items, None, &mut rng).unwrap();
        while c.kind == PLAYER_CMD_SPAWN_PROJECTILE {
            kinds.push({ c.ints }[0]);
            c = seg(&mut state, &mut items, Some(answer(0)), &mut rng).unwrap();
        }
        assert_eq!((kinds, { c.kind }), (vec![710; 6], PLAYER_CMD_DONE));
    }

    #[test]
    fn gem_staff_all_gems_shoots_three() {
        let (mut state, mut items) = seg_state(4952 + 1000, 121);
        let mut rng = UnifiedRandom::new(5);
        let c = seg(&mut state, &mut items, None, &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_PACK_GEM_STAFF_FEATURES, 121));
        let packed = PlayerHostResult { float_value: ff(GEM_ALL_GEMS), ..PlayerHostResult::default() };
        let mut c = seg(&mut state, &mut items, Some(packed), &mut rng).unwrap();
        let mut shots = 0;
        while c.kind == PLAYER_CMD_SPAWN_PROJECTILE {
            shots += 1;
            let bits = fi({ c.floats }[5]);
            assert_eq!(bits, GEM_ALL_GEMS | GEM_HOMING | GEM_CAN_BOUNCE | GEM_AOE_EXPLOSION | GEM_FAST_THEN_SLOW);
            assert_eq!({ c.floats }[6], shots as f32);
            c = seg(&mut state, &mut items, Some(answer(0)), &mut rng).unwrap();
        }
        assert_eq!((shots, { c.kind }), (3, PLAYER_CMD_NET_SEND));
    }

    #[test]
    fn sentry_pays_finds_spot_spawns_and_sets_fields() {
        let (mut state, mut items) = seg_state(3832, 663);
        state.record.set_huntress_t2 = 1;
        let mut rng = UnifiedRandom::new(5);
        let c = seg(&mut state, &mut items, None, &mut rng).unwrap();
        assert_eq!({ c.ints }[0], PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_PAY_DD2_CRYSTALS_BEFORE_USE);
        let c = seg(&mut state, &mut items, Some(answer(0)), &mut rng).unwrap();
        assert_eq!(({ c.ints }[0], { c.ints }[1]), (PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_FIND_SENTRY_RESTING_SPOT, 663));
        let spot = PlayerHostResult { ints: [320, 480, 12, 0, 0, 0, 0, 0], ..PlayerHostResult::default() };
        let c = seg(&mut state, &mut items, Some(spot), &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.floats }[0], { c.floats }[1]), (PLAYER_CMD_SPAWN_PROJECTILE, 320.0, 468.0));
        let c = seg(&mut state, &mut items, Some(answer(9)), &mut rng).unwrap();
        assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[3], { c.floats }[0]), (U19_SERVICE_SET_PROJECTILE_FIELDS, 9, 18, 60.0));
        let c = seg(&mut state, &mut items, Some(answer(0)), &mut rng).unwrap();
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_CALL, PLAYER_CALL_UPDATE_MAX_TURRETS));
        let c = seg(&mut state, &mut items, Some(answer(0)), &mut rng).unwrap();
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn zenith_target_and_preferred_golf_ball_entries() {
        let mut items = item_table();
        let (record, facts, input) = (PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default());
        let args = OutWriter::done().vec2((10.0, 0.0)).float(50.0).build().unwrap();
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_GET_ZENITH_TARGET, args, record, facts, input, &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_SERVICE, U19_SERVICE_CHASE_MASK));
        // NPC 0 of the empty table sits at the origin: chaseable, 10 away.
        let mask = PlayerHostResult { ints: [1, 0, 0, 0, 0, 0, 0, 0], ..PlayerHostResult::default() };
        let (_, _, c) = resume_items(&state, mask, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_DONE, 1, 0));
        let (_, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!({ c.ints }[0], 0, "nothing chaseable");

        // The held item shoots a golf ball.
        items[0].record.shoot = 739;
        items[0].sets = 0;
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_GET_PREFERRED_GOLF_BALL_TO_USE, OutWriter::done().build().unwrap(), record, facts, input, &mut items);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 739));
        // Otherwise the armor slots from 19 down (19, 18 are locked here), then the inventory.
        items[0].record.shoot = 0;
        items[30].record.shoot = 745;
        items[30].sets = 0;
        let (_, mut state, mut c) = run_item_entry(PLAYER_ENTRY_GET_PREFERRED_GOLF_BALL_TO_USE, OutWriter::done().build().unwrap(), record, facts, input, &mut items);
        let mut slots = vec![];
        while c.kind == PLAYER_CMD_SERVICE {
            slots.push({ c.ints }[1]);
            let air = PlayerHostResult { ints: [1, 0, 0, 0, 0, 0, 0, 0], ..PlayerHostResult::default() };
            let (_, s, n) = resume_items(&state, air, &mut items);
            state = s;
            c = n;
        }
        assert_eq!(slots, (0..=17).rev().filter(|&k| k != 8 && k != 9).collect::<Vec<_>>());
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_DONE, 745));
    }
}
