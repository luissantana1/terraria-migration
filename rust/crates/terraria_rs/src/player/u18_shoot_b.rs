//! ABI 33 unit 18 `shoot_b`. **Ported** (every entry and segment B of `ItemCheck_Shoot`).
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_DESTROY_OLDEST_PROXIMITY_MINES` (288): `DestroyOldestProximityMinesOverMinesCap(int minesCap)`
//! * `PLAYER_ENTRY_FIND_SHARP_TEARS_SPOT` (289): `FindSharpTearsSpot(Vector2 targetSpot) -> Point`
//! * `PLAYER_ENTRY_MINION_ALT_FEATURE_USE` (290): `ItemCheck_MinionAltFeatureUse(Item sItem, bool cShoot)`
//! * `PLAYER_ENTRY_TURRET_ALT_FEATURE_USE` (291): `ItemCheck_TurretAltFeatureUse(Item sItem, bool cShoot)`
//! * segment B of `ItemCheck_Shoot` (entry 272, phases 1000..=1999, `player/shoot.rs`): [`shoot_segment`], pristine 48421-49235 (815 lines)
//!
//! Source (pristine Player.cs, ~992 lines): SpawnDigtoiseOnCursor 50097-50109, TrySpawnDigtoiseAt 50111-50129, FindSharpTearsSpot 50211-50269, FindSharpTearsOpening 50271-50290, DestroyOldestProximityMinesOverMinesCap 47468-47509, ItemCheck_MinionAltFeatureUse 50387-50394, ItemCheck_TurretAltFeatureUse 50396-50411.
//! `PickSentryLandingSpot` 50131 is unit 17's helper ([`super::u17_shoot_a::pick_sentry_landing_spot`]; only segment B
//! calls it). Also ported here: `Collision.AimingLaserScan` / `LaserScan` (Collision.cs 4599-4628, exact `RotatedBy` arithmetic) for FindSharpTearsSpot.
//!
//! Ids: presentation and service `player_unit_id(18, 0..=999)` = 218000..=218999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit18ShootB.cs` (`PresentationUnit18` / `ServiceUnit18`):
//! * 218000 `PROJ_SET`: `Main.projectile[i1].<field i2> = i3 / f0` (0 noDropItem, 1 originalDamage, 2 localAI[i3] = f0,
//!   3 ai[i3] = f0, 4 magic, 5 netUpdate, 6 netUpdate2, 7 velocity.X = f0);
//! * 218001 `PROJ_KILL`: `Main.projectile[i1].Kill()`;
//! * 218002 `PROJ_KEY`: float_value = `(float)Main.projectile[i1].key` (int_value the int conversion);
//! * 218003 `PROJ_PET`: bool = `Main.projPet[i1]`;
//! * 218004 `MINION_TARGETING_FEATURE`: bool = `ProjectileID.Sets.MinionTargetingFeature[i1]`;
//! * 218005 `TURRET_FEATURE`: bool = `ProjectileID.Sets.TurretFeature[i1]`;
//! * 218006 `STARDUST_LINK_NEW`: the field writes after the four new Stardust Dragon segments (pristine 49116-49121):
//!   i1..i4 = the four projectiles, i5 = damage;
//! * 218007 `STARDUST_LINK_EXTEND`: the field writes after a dragon extension (49124-49136): i1 = num152, i2 = num153,
//!   i3 = num146, i4 = damage (reads `num153.key` itself);
//! * 218008 `DIGTOISE_RELEASE`: `netUpdate2 = true; ai[1] = 0f` on projectile i1 (49020-49021);
//! * 218009 `DIGTOISE_STEER`: on projectile i1: when i2, `velocity.X = f0`; then `ai[0] = f1` (49029-49048).
//!
//! The context tables are repacked by the pump after every command that changed other entities (the services below
//! invalidate the context), so the loops that kill or change projectiles read them live, as pristine does.

use super::shoot::{segment_next, SEGMENT_B, SEGMENT_C, SHOOT_DAMAGE, SHOOT_ITEM_DAMAGE, SHOOT_KNOCKBACK, SHOOT_NUM4, SHOOT_NUM5, SHOOT_NUM6, SHOOT_POINT_X, SHOOT_POINT_Y, SHOOT_PROJ_TO_SHOOT, SHOOT_SPEED, SHOOT_USED_AMMO};
use super::*;

/// Every entry of the unit and its `ItemCheck_Shoot` segment are ported (the segment chain is admitted when units
/// 17..=19 all are).
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_DESTROY_OLDEST_PROXIMITY_MINES | PLAYER_ENTRY_FIND_SHARP_TEARS_SPOT | PLAYER_ENTRY_MINION_ALT_FEATURE_USE | PLAYER_ENTRY_TURRET_ALT_FEATURE_USE)
}

pub const SERVICE_PROJ_SET: i32 = player_unit_id(18, 0);
pub const SERVICE_PROJ_KILL: i32 = player_unit_id(18, 1);
pub const SERVICE_PROJ_KEY: i32 = player_unit_id(18, 2);
pub const SERVICE_PROJ_PET: i32 = player_unit_id(18, 3);
pub const SERVICE_MINION_TARGETING_FEATURE: i32 = player_unit_id(18, 4);
pub const SERVICE_TURRET_FEATURE: i32 = player_unit_id(18, 5);
pub const SERVICE_STARDUST_LINK_NEW: i32 = player_unit_id(18, 6);
pub const SERVICE_STARDUST_LINK_EXTEND: i32 = player_unit_id(18, 7);
pub const SERVICE_DIGTOISE_RELEASE: i32 = player_unit_id(18, 8);
pub const SERVICE_DIGTOISE_STEER: i32 = player_unit_id(18, 9);

// `SERVICE_PROJ_SET` fields.
const FIELD_NO_DROP_ITEM: i32 = 0;
const FIELD_ORIGINAL_DAMAGE: i32 = 1;
const FIELD_LOCAL_AI: i32 = 2;
const FIELD_AI: i32 = 3;
const FIELD_MAGIC: i32 = 4;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_DESTROY_OLDEST_PROXIMITY_MINES => destroy_oldest_mines(state, host, ctx),
        PLAYER_ENTRY_FIND_SHARP_TEARS_SPOT => {
            if host.is_some() || state.phase != 0 {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            let target = ArgReader::args(state).vec2()?;
            let (x, y) = find_sharp_tears_spot(state, ctx, rng, target)?;
            finish(state, OutWriter::done().point((x, y)).build()?)
        }
        PLAYER_ENTRY_MINION_ALT_FEATURE_USE => minion_alt_feature_use(state, host, ctx),
        PLAYER_ENTRY_TURRET_ALT_FEATURE_USE => turret_alt_feature_use(state, host, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Math helpers (FNA / Terraria.Utils arithmetic).

fn len(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

/// `Vector2.Normalize` (NaN for zero, as in FNA).
fn normalize(x: f32, y: f32) -> (f32, f32) {
    let inv = 1.0f32 / len(x, y);
    (x * inv, y * inv)
}

/// `Utils.SafeNormalize(v, default)`.
fn safe_normalize(x: f32, y: f32, dx: f32, dy: f32) -> (f32, f32) {
    if (x == 0.0 && y == 0.0) || x.is_nan() || y.is_nan() {
        (dx, dy)
    } else {
        normalize(x, y)
    }
}

/// `Utils.RotatedBy(v, radians)` around the origin.
fn rotated_by(x: f32, y: f32, radians: f64) -> (f32, f32) {
    let c = radians.cos() as f32;
    let s = radians.sin() as f32;
    (0.0f32 + (x * c - y * s), 0.0f32 + (x * s + y * c))
}

/// `Utils.GetLerpValue`.
fn get_lerp_value(from: f32, to: f32, t: f32, clamped: bool) -> f32 {
    if clamped {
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
    }
    (t - from) / (to - from)
}

fn next_float(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}

fn next_float_direction(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32 * 2.0 - 1.0
}

fn next_range(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| PLAYER_ERR_RNG)
}

fn next_max(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| PLAYER_ERR_RNG)
}

/// `NextVector2Unit()`: `(0f + 2π * NextFloat()).ToRotationVector2()`.
fn next_unit(rng: &mut UnifiedRandom) -> (f32, f32) {
    let a = 0.0f32 + std::f32::consts::PI * 2.0 * next_float(rng);
    ((a as f64).cos() as f32, (a as f64).sin() as f32)
}

/// `NextVector2Circular(w, h)`.
fn next_circular(rng: &mut UnifiedRandom, w: f32, h: f32) -> (f32, f32) {
    let (ux, uy) = next_unit(rng);
    let f = next_float(rng);
    (ux * w * f, uy * h * f)
}

/// `NextVector2CircularEdge(w, h)`.
fn next_circular_edge(rng: &mut UnifiedRandom, w: f32, h: f32) -> (f32, f32) {
    let (ux, uy) = next_unit(rng);
    (ux * w, uy * h)
}

/// `(float)Main.rand.Next(min, max) * scale`.
fn jitter(rng: &mut UnifiedRandom, min: i32, max: i32, scale: f32) -> Result<f32, i32> {
    Ok(next_range(rng, min, max)? as f32 * scale)
}

// ---------------------------------------------------------------------------------------------------------------------
// World and player helpers.

fn grid<T>(r: Result<T, i32>) -> Result<T, i32> {
    r.map_err(|_| PLAYER_ERR_GRID)
}

/// `WorldGen.SolidTile(x, y)`.
fn solid_tile(x: i32, y: i32) -> Result<bool, i32> {
    grid(crate::tile_grid::projectile_worldgen_solid(0, x, y))
}

/// `WorldGen.SolidTile2(x, y)`.
fn solid_tile2(x: i32, y: i32) -> Result<bool, i32> {
    grid(crate::tile_grid::projectile_worldgen_solid(1, x, y))
}

/// `Main.tile[x, y].type` and `TileID.Sets.Platforms[type]` (outside the world: pristine throws).
fn tile_type_platform(x: i32, y: i32) -> Result<(u16, bool), i32> {
    let bits = grid(crate::tile_grid::projectile_tile_bits(x, y))?;
    let (_, t) = grid(crate::tile_grid::projectile_tile_active_type(x, y))?;
    Ok((t, bits.5))
}

/// `Main.player[Main.myPlayer].gravDir` (this player when it is the local one).
fn my_grav_dir(state: &PlayerState, ctx: &PlayerContext) -> f32 {
    if state.input.my_player == state.record.who_am_i {
        state.record.grav_dir
    } else {
        ctx.player(state.input.my_player).map(|p| p.grav_dir).unwrap_or(1.0)
    }
}

/// `Main.MouseWorld`.
fn mouse_world(state: &PlayerState, ctx: &PlayerContext) -> (f32, f32) {
    let i = &state.input;
    let mut r = (i.mouse_x as f32 + i.screen_position_x, i.mouse_y as f32 + i.screen_position_y);
    if my_grav_dir(state, ctx) == -1.0 {
        r.1 = i.screen_position_y + i.screen_height as f32 - i.mouse_y as f32;
    }
    r
}

/// `Main.ReverseGravitySupport(Main.MouseScreen)`.
fn mouse_screen_reversed(state: &PlayerState, ctx: &PlayerContext) -> (f32, f32) {
    let i = &state.input;
    let mut r = (i.mouse_x as f32, i.mouse_y as f32);
    if my_grav_dir(state, ctx) == -1.0 {
        r.1 = i.screen_height as f32 - r.1 - 0.0;
    }
    r
}

/// `MountedCenter`.
fn mounted_center(state: &PlayerState) -> (f32, f32) {
    let r = &state.record;
    let base_height = (r.height - state.facts.height_offset_boost()) as f32;
    (r.position_x + (r.width / 2) as f32, r.position_y + base_height / 2.0 + state.facts.height_offset_hitbox_center())
}

fn misc_counter_normalized(r: &PlayerRecord) -> f32 {
    r.misc_counter as f32 / 300.0
}

fn svc(id: i32, ints: &[i32], floats: &[f32]) -> PlayerCommand {
    let mut c = service(id);
    for (k, v) in ints.iter().take(7).enumerate() {
        c.ints[k + 1] = *v;
    }
    for (k, v) in floats.iter().take(8).enumerate() {
        c.floats[k] = *v;
    }
    c
}

fn kill(index: i32) -> PlayerCommand {
    svc(SERVICE_PROJ_KILL, &[index], &[])
}

// ---------------------------------------------------------------------------------------------------------------------
// Segment B of `ItemCheck_Shoot`.

const P_PET_QUERY: u16 = 1001;
const P_4952: u16 = 1010;
const P_4953: u16 = 1020;
const P_SPREAD_SPAWNED: u16 = 1101;
const P_SPREAD_POST: u16 = 1102;
const P_BEE_TYPE: u16 = 1201;
const P_BEE_DAMAGE: u16 = 1202;
const P_BEE_KB: u16 = 1203;
const P_BEE_SPAWNED: u16 = 1204;
const P_BEE_MAGIC: u16 = 1205;
const P_4270: u16 = 1300;
const P_GUITAR_LIST: u16 = 1310;
const P_GUITAR_TARGET: u16 = 1311;
const P_MINION: u16 = 1400;
const P_SENTRY_SPAWNED: u16 = 1500;
const P_SENTRY_DAMAGE: u16 = 1501;
const P_DIG_NEXT: u16 = 1600;
const P_DIG_RELEASED: u16 = 1601;
const P_DIG_PETTING: u16 = 1602;
const P_1244_SPAWNED: u16 = 1700;
const P_1244_AI0: u16 = 1701;
const P_SD_SPAWNED: u16 = 1800;
const P_SD_KEYED: u16 = 1801;
const P_SDX_SPAWNED: u16 = 1810;
const P_SDX_KEYED: u16 = 1811;
const P_SDX_SPAWNED2: u16 = 1812;
const P_PET_KILLED: u16 = 1900;
const P_3006: u16 = 1910;
const P_3014: u16 = 1920;
const P_FINISH: u16 = 1999;

// Spread variants (scratch[7]): the loops that spawn `count` projectiles around (num4, num5).
const V_534: i32 = 1;
const V_964: i32 = 2;
const V_1155: i32 = 3;
const V_1801: i32 = 4;
const V_679: i32 = 5;
const V_4682: i32 = 6;
const V_2623: i32 = 7;
const V_1156: i32 = 8;
const V_NORMALIZED: i32 = 9; // 2188, 1308, 1569
const V_1229: i32 = 10;
const V_4703: i32 = 11;

// Minion-on-cursor follow-ups (scratch[0]).
const M_NONE: i32 = 0;
const M_LOCAL_AI_30: i32 = 1;
const M_SPIDER: i32 = 2;
const M_2535_SECOND: i32 = 3;

/// The arguments and the projectile source every spawn of the segment shares.
#[derive(Clone, Copy)]
struct Shot {
    /// `i` (the owner).
    i: i32,
    /// `sItem`'s item-table row.
    row: i32,
    /// `usedAmmoItemId`.
    ammo: i32,
    proj: i32,
    item_damage: i32,
    damage: i32,
    kb: f32,
    speed: f32,
    px: f32,
    py: f32,
    num4: f32,
    num5: f32,
}

fn shot(state: &PlayerState) -> Result<Shot, i32> {
    let mut a = ArgReader::args(state);
    let i = a.int()?;
    let row = a.item()?;
    let (l, f) = (state.locals, state.locals_f);
    Ok(Shot {
        i,
        row,
        ammo: l[SHOOT_USED_AMMO],
        proj: l[SHOOT_PROJ_TO_SHOOT],
        item_damage: l[SHOOT_ITEM_DAMAGE],
        damage: l[SHOOT_DAMAGE],
        kb: f[SHOOT_KNOCKBACK],
        speed: f[SHOOT_SPEED],
        px: f[SHOOT_POINT_X],
        py: f[SHOOT_POINT_Y],
        num4: f[SHOOT_NUM4],
        num5: f[SHOOT_NUM5],
    })
}

/// `Projectile.NewProjectile(projectileSource_Item_WithPotentialAmmo, x, y, vx, vy, type, damage, kb, i, ai0, ai1)`.
#[allow(clippy::too_many_arguments)]
fn spawn(sh: &Shot, x: f32, y: f32, vx: f32, vy: f32, t: i32, damage: i32, kb: f32, ai0: f32, ai1: f32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SPAWN_PROJECTILE);
    c.floats = [x, y, vx, vy, kb, ai0, ai1, 0.0];
    c.ints[0] = t;
    c.ints[1] = damage;
    c.ints[2] = sh.i;
    c.ints[3] = PROJ_SOURCE_ITEM_WITH_AMMO;
    c.ints[4] = sh.row;
    c.ints[5] = sh.ammo;
    c
}

/// `SpawnMinionOnCursor(projectileSource_Item_WithPotentialAmmo, i, minion, damage, KnockBack, offset, velocity)`: CALL 149.
fn minion_call(sh: &Shot, minion: i32, offset: (f32, f32), velocity: (f32, f32)) -> Result<PlayerCommand, i32> {
    OutWriter::call(PLAYER_CALL_SPAWN_MINION_ON_CURSOR).item(sh.row).int(sh.ammo).int(sh.i).int(minion).int(sh.item_damage).float(sh.kb).vec2(offset).vec2(velocity).build()
}

fn set_point(state: &mut PlayerState, x: f32, y: f32) {
    state.locals_f[SHOOT_POINT_X] = x;
    state.locals_f[SHOOT_POINT_Y] = y;
}

/// Segment B of `ItemCheck_Shoot` (phases 1000..=1999). Ends with `shoot::segment_next(state, shoot::SEGMENT_C)`.
pub fn shoot_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let sh = shot(state)?;
    let Some(h) = host else {
        if state.phase != SEGMENT_B {
            return Err(PLAYER_ERR_BAD_STATE);
        }
        return dispatch(state, ctx, rng, &sh);
    };
    match state.phase {
        P_PET_QUERY => dispatch_after_pet(state, ctx, rng, &sh, h.bool_value != 0),
        P_FINISH => finish(state, done()),
        P_4952 => {
            let (px, py) = ArgReader::outputs(h).vec2()?;
            seg_4952_spawn(state, &sh, px, py)
        }
        P_4953 => {
            if state.scratch[0] != 0 {
                return yield_at(state, P_FINISH, svc(SERVICE_PROJ_SET, &[h.int_value, FIELD_NO_DROP_ITEM, 1], &[]));
            }
            finish(state, done())
        }
        P_SPREAD_SPAWNED => {
            if state.scratch[7] == V_1229 {
                return yield_at(state, P_SPREAD_POST, svc(SERVICE_PROJ_SET, &[h.int_value, FIELD_NO_DROP_ITEM, 1], &[]));
            }
            state.scratch[0] += 1;
            spread_next(state, ctx, rng, &sh)
        }
        P_SPREAD_POST => {
            state.scratch[0] += 1;
            spread_next(state, ctx, rng, &sh)
        }
        P_BEE_TYPE => {
            state.scratch[2] = h.int_value;
            yield_at(state, P_BEE_DAMAGE, OutWriter::call(PLAYER_CALL_BEE_DAMAGE).int(sh.damage).build()?)
        }
        P_BEE_DAMAGE => {
            state.scratch[3] = h.int_value;
            yield_at(state, P_BEE_KB, OutWriter::call(PLAYER_CALL_BEE_KB).float(sh.kb).build()?)
        }
        P_BEE_KB => {
            let c = spawn(&sh, sh.px, sh.py, state.scratch_f[0], state.scratch_f[1], state.scratch[2], state.scratch[3], h.float_value, 0.0, 0.0);
            yield_at(state, P_BEE_SPAWNED, c)
        }
        P_BEE_SPAWNED => yield_at(state, P_BEE_MAGIC, svc(SERVICE_PROJ_SET, &[h.int_value, FIELD_MAGIC, 1], &[])),
        P_BEE_MAGIC => {
            state.scratch[0] += 1;
            bee_next(state, rng)
        }
        P_4270 => {
            let p2 = ArgReader::outputs(h).vec2()?;
            seg_4270_spawn(state, ctx, rng, &sh, p2)
        }
        P_GUITAR_LIST => {
            let found = h.bool_value != 0;
            state.scratch[1] = found as i32;
            if found {
                let k = next_max(rng, h.int_value)?;
                return yield_at(state, P_GUITAR_TARGET, OutWriter::call(PLAYER_CALL_SPARKLE_GUITAR_TARGET).int(k).build()?);
            }
            let target = (state.scratch_f[0], state.scratch_f[1]);
            seg_guitar_spawn(state, rng, &sh, target)
        }
        P_GUITAR_TARGET => {
            let npc = ctx.npc({ h.ints }[0]).ok_or(PLAYER_ERR_TABLE)?;
            let (cx, cy) = (npc.position_x + npc.width as f32 / 2.0, npc.position_y + npc.height as f32 / 2.0);
            let target = (cx + npc.velocity_x * 20.0, cy + npc.velocity_y * 20.0);
            seg_guitar_spawn(state, rng, &sh, target)
        }
        P_MINION => match state.scratch[0] {
            M_LOCAL_AI_30 => yield_at(state, P_FINISH, svc(SERVICE_PROJ_SET, &[h.int_value, FIELD_LOCAL_AI, 0], &[30.0])),
            M_SPIDER => {
                let r = &mut state.record;
                r.next_cycled_spider_minion_type += 1;
                r.next_cycled_spider_minion_type %= 3;
                finish(state, done())
            }
            M_2535_SECOND => {
                state.scratch[0] = M_NONE;
                let v = rotated_by(state.scratch_f[0], state.scratch_f[1], -3.1415927410125732);
                yield_at(state, P_MINION, minion_call(&sh, sh.proj + 1, v, v)?)
            }
            _ => finish(state, done()),
        },
        P_SENTRY_SPAWNED => yield_at(state, P_SENTRY_DAMAGE, svc(SERVICE_PROJ_SET, &[h.int_value, FIELD_ORIGINAL_DAMAGE, sh.item_damage], &[])),
        P_SENTRY_DAMAGE => yield_at(state, P_FINISH, call(PLAYER_CALL_UPDATE_MAX_TURRETS)),
        P_DIG_NEXT => {
            state.scratch[0] += 1;
            dig_next(state, ctx, &sh)
        }
        P_DIG_RELEASED => yield_at(state, P_DIG_PETTING, OutWriter::call(PLAYER_CALL_STOP_PETTING_ANIMAL).build()?),
        P_DIG_PETTING => dig_steer(state, ctx),
        P_1244_SPAWNED => {
            state.scratch[0] = h.int_value;
            let x = state.input.mouse_x as f32 + state.input.screen_position_x;
            yield_at(state, P_1244_AI0, svc(SERVICE_PROJ_SET, &[h.int_value, FIELD_AI, 0], &[x]))
        }
        P_1244_AI0 => {
            let y = state.input.mouse_y as f32 + state.input.screen_position_y;
            yield_at(state, P_FINISH, svc(SERVICE_PROJ_SET, &[state.scratch[0], FIELD_AI, 1], &[y]))
        }
        P_SD_SPAWNED => {
            let k = state.scratch[4];
            if !(0..=3).contains(&k) {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            state.scratch[k as usize] = h.int_value;
            if k == 3 {
                let s = state.scratch;
                return yield_at(state, P_FINISH, svc(SERVICE_STARDUST_LINK_NEW, &[s[0], s[1], s[2], s[3], sh.item_damage], &[]));
            }
            yield_at(state, P_SD_KEYED, svc(SERVICE_PROJ_KEY, &[h.int_value], &[]))
        }
        P_SD_KEYED => {
            state.scratch[4] += 1;
            let c = spawn(&sh, sh.px, sh.py, sh.num4, sh.num5, sh.proj + state.scratch[4], sh.damage, sh.kb, h.float_value, 0.0);
            yield_at(state, P_SD_SPAWNED, c)
        }
        P_SDX_SPAWNED => {
            state.scratch[0] = h.int_value;
            yield_at(state, P_SDX_KEYED, svc(SERVICE_PROJ_KEY, &[h.int_value], &[]))
        }
        P_SDX_KEYED => {
            let c = spawn(&sh, sh.px, sh.py, sh.num4, sh.num5, sh.proj + 2, sh.damage, sh.kb, h.float_value, 0.0);
            yield_at(state, P_SDX_SPAWNED2, c)
        }
        P_SDX_SPAWNED2 => {
            let (s0, num146) = (state.scratch[0], state.scratch[1]);
            yield_at(state, P_FINISH, svc(SERVICE_STARDUST_LINK_EXTEND, &[s0, h.int_value, num146, sh.item_damage], &[]))
        }
        P_PET_KILLED => {
            state.scratch[0] += 1;
            pet_next(state, ctx, &sh)
        }
        P_3006 => {
            let (px, py) = ArgReader::outputs(h).vec2()?;
            set_point(state, px, py);
            finish_spawn(state, spawn(&sh, px, py, 0.0, 0.0, sh.proj, sh.damage, sh.kb, 0.0, 0.0))
        }
        P_3014 => {
            let p3 = ArgReader::outputs(h).vec2()?;
            seg_3014(state, &sh, p3)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Yield a last command; its answer finishes the entry.
fn finish_spawn(state: &mut PlayerState, c: PlayerCommand) -> Result<PlayerCommand, i32> {
    yield_at(state, P_FINISH, c)
}

/// The type tests of 48421..49235 up to the pet test (49161), in pristine order (they are disjoint).
fn dispatch(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, sh: &Shot) -> Result<PlayerCommand, i32> {
    let s = ctx.item_record(sh.row).ok_or(PLAYER_ERR_TABLE)?;
    let t = s.type_;
    match t {
        4952 => {
            // 48421
            let (ax, ay) = next_circular(rng, 1.0, 1.0);
            let (bx, by) = next_circular_edge(rng, 3.0, 3.0);
            let mut v = (ax + bx, ay + by);
            if v.1 > 0.0 {
                v.1 *= -1.0;
            }
            let r = &state.record;
            let num60 = r.item_animation as f32 / r.item_animation_max as f32 * 0.66 + misc_counter_normalized(r);
            let mc = mounted_center(state);
            let p = (mc.0 + (r.direction * 15) as f32, mc.1 + r.grav_dir * 3.0);
            set_point(state, p.0, p.1);
            state.scratch_f[0] = v.0;
            state.scratch_f[1] = v.1;
            state.scratch_f[2] = num60;
            yield_at(state, P_4952, OutWriter::call_entry(PLAYER_ENTRY_APPLY_ITEM_POSITION_OFFSET_FROM_MOUNT).vec2(p).build()?)
        }
        4953 => seg_4953(state, ctx, sh),
        534 => {
            let count = next_range(rng, 4, 6)?;
            spread_start(state, ctx, rng, sh, V_534, count)
        }
        4703 => spread_start(state, ctx, rng, sh, V_4703, 8),
        4270 => {
            let p2 = mouse_world(state, ctx);
            yield_at(state, P_4270, OutWriter::call_entry(PLAYER_ENTRY_LIMIT_POINT_TO_REACHABLE_AREA).vec2(p2).build()?)
        }
        4715 | 4722 => {
            let m = mouse_world(state, ctx);
            state.scratch[6] = t;
            state.scratch_f[0] = m.0;
            state.scratch_f[1] = m.1;
            yield_at(state, P_GUITAR_LIST, OutWriter::call(PLAYER_CALL_SPARKLE_GUITAR_TARGET).int(-1).build()?)
        }
        4607 | 5069 | 5114 | 5456 | 5663 | 6148 | 6164 | 1802 | 2364 | 2365 | 2621 | 2749 | 3249 | 3474 | 4273 | 4281 | 1309 | 4758 | 4269 | 5005 => {
            state.scratch[0] = M_NONE;
            yield_at(state, P_MINION, minion_call(sh, sh.proj, (0.0, 0.0), (0.0, 0.0))?)
        }
        5664 | 6149 => {
            state.scratch[0] = M_LOCAL_AI_30;
            yield_at(state, P_MINION, minion_call(sh, sh.proj, (0.0, 0.0), (0.0, 0.0))?)
        }
        1157 => {
            let proj = next_range(rng, 191, 195)?;
            state.locals[SHOOT_PROJ_TO_SHOOT] = proj;
            state.scratch[0] = M_LOCAL_AI_30;
            yield_at(state, P_MINION, minion_call(sh, proj, (0.0, 0.0), (0.0, 0.0))?)
        }
        2535 => {
            state.locals_f[SHOOT_NUM4] = 0.0;
            state.locals_f[SHOOT_NUM5] = 0.0;
            let v = rotated_by(0.0, 0.0, 1.5707963705062866);
            state.scratch[0] = M_2535_SECOND;
            state.scratch_f[0] = v.0;
            state.scratch_f[1] = v.1;
            yield_at(state, P_MINION, minion_call(sh, sh.proj, v, v)?)
        }
        2551 => {
            state.scratch[0] = M_SPIDER;
            let minion = sh.proj + state.record.next_cycled_spider_minion_type;
            yield_at(state, P_MINION, minion_call(sh, minion, (0.0, 0.0), (0.0, 0.0))?)
        }
        2584 => {
            state.scratch[0] = M_NONE;
            let minion = sh.proj + next_max(rng, 3)?;
            yield_at(state, P_MINION, minion_call(sh, minion, (0.0, 0.0), (0.0, 0.0))?)
        }
        2188 => {
            let mut count = 4;
            if next_max(rng, 3)? == 0 {
                count += 1;
            }
            if next_max(rng, 4)? == 0 {
                count += 1;
            }
            if next_max(rng, 5)? == 0 {
                count += 1;
            }
            spread_start(state, ctx, rng, sh, V_NORMALIZED, count)
        }
        1308 => {
            let mut count = 3;
            if next_max(rng, 3)? == 0 {
                count += 1;
            }
            spread_start(state, ctx, rng, sh, V_NORMALIZED, count)
        }
        1569 => {
            let mut count = 4;
            for m in [2, 4, 8, 16] {
                if next_max(rng, m)? == 0 {
                    count += 1;
                }
            }
            spread_start(state, ctx, rng, sh, V_NORMALIZED, count)
        }
        1258 => {
            // 48638
            let vx = sh.num4 + jitter(rng, -40, 41, 0.01)?;
            let vy = sh.num5 + jitter(rng, -40, 41, 0.01)?;
            let px = sh.px + jitter(rng, -40, 41, 0.05)?;
            let py = sh.py + jitter(rng, -45, 36, 0.05)?;
            set_point(state, px, py);
            finish_spawn(state, spawn(sh, px, py, vx, vy, sh.proj, sh.damage, sh.kb, 0.0, 0.0))
        }
        964 => {
            let count = next_range(rng, 3, 5)?;
            spread_start(state, ctx, rng, sh, V_964, count)
        }
        1572 | 2366 | 3571 | 3569 | 5119 | 5463 => seg_sentry(state, sh, t),
        5667 | 6174 => {
            // 48717
            let flag6 = state.record.alt_function_use == 2;
            state.scratch[0] = 0;
            state.scratch[1] = (!flag6) as i32;
            state.scratch[2] = flag6 as i32;
            if state.record.owned_projectile_count(1098) > 0 || state.record.owned_projectile_count(1123) > 0 {
                return dig_next(state, ctx, sh);
            }
            dig_finish(state, sh)
        }
        1244 | 1256 => yield_at(state, P_1244_SPAWNED, spawn(sh, sh.px, sh.py, sh.num4, sh.num5, sh.proj, sh.damage, sh.kb, 0.0, 0.0)),
        1229 => {
            let mut count = 2;
            if next_max(rng, 3)? == 0 {
                count += 1;
            }
            spread_start(state, ctx, rng, sh, V_1229, count)
        }
        1121 => {
            // 48806
            let mut count = next_range(rng, 1, 4)?;
            if next_max(rng, 6)? == 0 {
                count += 1;
            }
            if next_max(rng, 6)? == 0 {
                count += 1;
            }
            if state.record.strong_bees != 0 && next_max(rng, 3)? == 0 {
                count += 1;
            }
            state.scratch[0] = 0;
            state.scratch[1] = count;
            bee_next(state, rng)
        }
        1155 => {
            let count = next_range(rng, 2, 5)?;
            spread_start(state, ctx, rng, sh, V_1155, count)
        }
        1801 => {
            let count = next_range(rng, 2, 4)?;
            spread_start(state, ctx, rng, sh, V_1801, count)
        }
        679 => spread_start(state, ctx, rng, sh, V_679, 6),
        1156 => spread_start(state, ctx, rng, sh, V_1156, 0),
        4682 => spread_start(state, ctx, rng, sh, V_4682, 3),
        2623 => spread_start(state, ctx, rng, sh, V_2623, 3),
        3210 => {
            // 48931
            let (mut x, mut y) = (sh.num4, sh.num5);
            x += jitter(rng, -30, 31, 0.04)?;
            y += jitter(rng, -30, 31, 0.03)?;
            (x, y) = normalize(x, y);
            let m = jitter(rng, 70, 91, 0.1)?;
            x *= m;
            y *= m;
            x += jitter(rng, -30, 31, 0.04)?;
            y += jitter(rng, -30, 31, 0.03)?;
            let ai0 = next_max(rng, 20)? as f32;
            finish_spawn(state, spawn(sh, sh.px, sh.py, x, y, sh.proj, sh.damage, sh.kb, ai0, 0.0))
        }
        434 => {
            // 48943
            let (mut x, mut y) = (sh.num4, sh.num5);
            let anim = state.record.item_animation;
            if anim < 5 {
                x += jitter(rng, -40, 41, 0.01)?;
                y += jitter(rng, -40, 41, 0.01)?;
                x *= 1.1;
                y *= 1.1;
            } else if anim < 10 {
                x += jitter(rng, -20, 21, 0.01)?;
                y += jitter(rng, -20, 21, 0.01)?;
                x *= 1.05;
                y *= 1.05;
            }
            finish_spawn(state, spawn(sh, sh.px, sh.py, x, y, sh.proj, sh.damage, sh.kb, 0.0, 0.0))
        }
        3531 => seg_3531(state, ctx, sh),
        _ => {
            // 49161: the pet test (`Main.projPet` is a host table).
            if s.shoot > 0 && s.summon == 0 {
                if matches!(s.shoot, 72 | 18 | 500 | 650) {
                    return pet_start(state, ctx, sh);
                }
                return yield_at(state, P_PET_QUERY, svc(SERVICE_PROJ_PET, &[s.shoot], &[]));
            }
            dispatch_after_pet(state, ctx, rng, sh, false)
        }
    }
}

/// The pet test's answer, then the tests after it (49161..49235); none matching hands over to segment C.
fn dispatch_after_pet(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, sh: &Shot, pet: bool) -> Result<PlayerCommand, i32> {
    if pet {
        return pet_start(state, ctx, sh);
    }
    let t = ctx.item_record(sh.row).ok_or(PLAYER_ERR_TABLE)?.type_;
    match t {
        3006 => yield_at(state, P_3006, OutWriter::call_entry(PLAYER_ENTRY_GET_FARTHEST_SPAWN_POSITION_ON_LINE).vec2((sh.px, sh.py)).float(sh.num4).float(sh.num5).build()?),
        3014 => {
            let p3 = mouse_world(state, ctx);
            yield_at(state, P_3014, OutWriter::call_entry(PLAYER_ENTRY_LIMIT_POINT_TO_REACHABLE_AREA).vec2(p3).build()?)
        }
        3384 => {
            let ai1 = if state.record.alt_function_use == 2 { 1.0 } else { 0.0 };
            finish_spawn(state, spawn(sh, sh.px, sh.py, sh.num4, sh.num5, sh.proj, sh.damage, sh.kb, 0.0, ai1))
        }
        3473 => {
            let ai5 = (next_float(rng) - 0.5) * (std::f32::consts::PI / 4.0);
            finish_spawn(state, spawn(sh, sh.px, sh.py, sh.num4, sh.num5, sh.proj, sh.damage, sh.kb, 0.0, ai5))
        }
        _ => segment_next(state, SEGMENT_C),
    }
}

/// 4952 after `ApplyItemPositionOffsetFromMount(ref pointPosition)` (48430..48437).
fn seg_4952_spawn(state: &mut PlayerState, sh: &Shot, px: f32, py: f32) -> Result<PlayerCommand, i32> {
    let (mut px, mut py) = (px, py);
    let (x, y) = ((px as i32) >> 4, (py as i32) >> 4);
    if x < 0 || y < 0 || x >= state.input.max_tiles_x || y >= state.input.max_tiles_y {
        return Err(PLAYER_ERR_BAD_STATE); // Main.tile[x, y] throws
    }
    if let Some(cell) = grid(crate::tile_grid::projectile_golf_cell(x, y))? {
        if cell.nactive && cell.solid && !cell.solid_top && !tile_type_platform(x, y)?.1 {
            (px, py) = mounted_center(state);
        }
    }
    set_point(state, px, py);
    let (vx, vy, num60) = (state.scratch_f[0], state.scratch_f[1], state.scratch_f[2]);
    finish_spawn(state, spawn(sh, px, py, vx, vy, sh.proj, sh.damage, sh.kb, -1.0, num60 % 1.0))
}

/// 4953 (48440..48492): no draws, one spawn.
fn seg_4953(state: &mut PlayerState, ctx: &PlayerContext, sh: &Shot) -> Result<PlayerCommand, i32> {
    let num61 = std::f32::consts::PI / 10.0;
    let num62 = 5;
    let (num4, num5) = (sh.num4, sh.num5);
    let (px, py) = (sh.px, sh.py);
    let mut v25 = normalize(num4, num5);
    v25 = (v25.0 * 40.0, v25.1 * 40.0);
    let flag5 = grid(crate::tile_grid::projectile_can_hit(px as i32, py as i32, 0, 0, (px + v25.0) as i32, (py + v25.1) as i32, 0, 0))?;
    let r = state.record;
    let num63 = (r.item_animation_max - r.item_animation) / 2;
    let num64 = if r.direction == 1 { 4 - num63 } else { num63 };
    let num65 = num64 as f32 - (num62 as f32 - 1.0) / 2.0;
    let mut v26 = rotated_by(v25.0, v25.1, (num61 * num65) as f64);
    if !flag5 {
        v26 = (v26.0 - v25.0, v26.1 - v25.1);
    }
    let mouse = mouse_world(state, ctx);
    let mut v27 = (px + v26.0, py + v26.1);
    let center = r.center();
    let v28 = safe_normalize(v27.0 - center.0, v27.1 - center.1, 0.0, 0.0);
    let mc = mounted_center(state);
    if !grid(crate::tile_grid::projectile_can_hit_line(mc.0, mc.1, 4, 4, v27.0 - num4, v27.1 - num5, 0, 0, state.input.max_tiles_x, state.input.max_tiles_y))? {
        v27 = (v27.0 - v28.0 * 15.0, v27.1 - v28.1 * 15.0);
    }
    let d = normalize(mouse.0 - v27.0, mouse.1 - v27.1);
    let mut v29 = safe_normalize(d.0, d.1, -0.0, -1.0);
    let target = (center.0 + num4, center.1 + num5);
    let d2 = normalize(target.0 - center.0, target.1 - center.1);
    let value2 = safe_normalize(d2.0, d2.1, -0.0, -1.0);
    let lerp = get_lerp_value(100.0, 40.0, len(mouse.0 - center.0, mouse.1 - center.1), true);
    if lerp > 0.0 {
        let l = (v29.0 + (value2.0 - v29.0) * lerp, v29.1 + (value2.1 - v29.1) * lerp);
        let def = safe_normalize(num4, num5, -0.0, -1.0);
        v29 = safe_normalize(l.0, l.1, def.0, def.1);
    }
    let mut v3 = (v29.0 * sh.speed, v29.1 * sh.speed);
    let mut proj = sh.proj;
    let mut damage = sh.damage;
    if num63 == 2 {
        proj = 932;
        damage *= 2;
        state.locals[SHOOT_PROJ_TO_SHOOT] = proj;
        state.locals[SHOOT_DAMAGE] = damage;
    }
    if proj == 932 {
        let ai3 = misc_counter_normalized(&r) * 12.0 % 1.0;
        let n = safe_normalize(v3.0, v3.1, 0.0, 0.0);
        v3 = (n.0 * (sh.speed * 2.0), n.1 * (sh.speed * 2.0));
        state.scratch[0] = 0;
        return yield_at(state, P_4953, spawn(sh, v27.0, v27.1, v3.0, v3.1, proj, damage, sh.kb, 0.0, ai3));
    }
    state.scratch[0] = 1;
    yield_at(state, P_4953, spawn(sh, v27.0, v27.1, v3.0, v3.1, proj, damage, sh.kb, 0.0, 0.0))
}

/// Start a spread loop: scratch[0] = n, scratch[1] = count, scratch[7] = the variant.
fn spread_start(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, sh: &Shot, variant: i32, count: i32) -> Result<PlayerCommand, i32> {
    let mut count = count;
    if variant == V_1156 {
        // 48892: the held item's shots already out.
        let held_shoot = state.facts.held_shoot;
        let who = state.record.who_am_i;
        let mut num130 = 0;
        for k in 0..PROJECTILE_SLOTS as i32 {
            let p = ctx.projectile(k).ok_or(PLAYER_ERR_TABLE)?;
            if p.active != 0 && p.owner == who && p.projectile_type == held_shoot {
                num130 += 1;
            }
        }
        count = 3 - num130;
    }
    state.scratch[0] = 0;
    state.scratch[1] = count;
    state.scratch[7] = variant;
    spread_next(state, ctx, rng, sh)
}

/// One iteration of a spread loop: the draws, then the spawn; DONE after the last.
fn spread_next(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, sh: &Shot) -> Result<PlayerCommand, i32> {
    let _ = ctx;
    let (n, count, variant) = (state.scratch[0], state.scratch[1], state.scratch[7]);
    if n >= count {
        return finish(state, done());
    }
    let (num4, num5) = (sh.num4, sh.num5);
    let (vx, vy) = match variant {
        V_534 | V_679 | V_1156 => (num4 + jitter(rng, -40, 41, 0.05)?, num5 + jitter(rng, -40, 41, 0.05)?),
        V_964 => (num4 + jitter(rng, -35, 36, 0.04)?, num5 + jitter(rng, -35, 36, 0.04)?),
        V_1155 => (num4 + jitter(rng, -35, 36, 0.02)?, num5 + jitter(rng, -35, 36, 0.02)?),
        V_1801 => (num4 + jitter(rng, -35, 36, 0.05)?, num5 + jitter(rng, -35, 36, 0.05)?),
        V_4682 => (num4 + jitter(rng, -20, 21, 0.1)?, num5 + jitter(rng, -20, 21, 0.1)?),
        V_2623 => (num4 + jitter(rng, -40, 41, 0.1)?, num5 + jitter(rng, -40, 41, 0.1)?),
        V_NORMALIZED => {
            // 2188 / 1308 / 1569
            let num87 = 0.05 * n as f32;
            let mut x = num4 + next_range(rng, -35, 36)? as f32 * num87;
            let mut y = num5 + next_range(rng, -35, 36)? as f32 * num87;
            let mut num6 = len(x, y);
            num6 = sh.speed / num6;
            state.locals_f[SHOOT_NUM6] = num6;
            x *= num6;
            y *= num6;
            (x, y)
        }
        V_1229 => {
            let (mut x, mut y) = (num4, num5);
            for k in 0..3 {
                if n > k {
                    x += jitter(rng, -35, 36, 0.04)?;
                    y += jitter(rng, -35, 36, 0.04)?;
                }
            }
            (x, y)
        }
        V_4703 => {
            if n == 0 {
                (num4, num5)
            } else {
                let num71 = std::f32::consts::PI / 2.0;
                let mut v4 = (num4, num5);
                let num73 = len(v4.0, v4.1);
                let sn = safe_normalize(v4.0, v4.1, 0.0, 0.0);
                let rot = rotated_by(sn.0, sn.1, (num71 * next_float(rng)) as f64);
                let dir = next_float_direction(rng);
                v4 = (v4.0 + rot.0 * dir * 5.0, v4.1 + rot.1 * dir * 5.0);
                let sn = safe_normalize(v4.0, v4.1, 0.0, 0.0);
                v4 = (sn.0 * num73, sn.1 * num73);
                (v4.0 + jitter(rng, -40, 41, 0.05)?, v4.1 + jitter(rng, -40, 41, 0.05)?)
            }
        }
        _ => return Err(PLAYER_ERR_BAD_STATE),
    };
    yield_at(state, P_SPREAD_SPAWNED, spawn(sh, sh.px, sh.py, vx, vy, sh.proj, sh.damage, sh.kb, 0.0, 0.0))
}

/// One bee of 1121 (48822..48831): draws, then `beeType()`, `beeDamage(Damage)`, `beeKB(KnockBack)` (reflected CALLs in
/// argument order), the spawn and `magic = true`.
fn bee_next(state: &mut PlayerState, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    if state.scratch[0] >= state.scratch[1] {
        return finish(state, done());
    }
    let (num4, num5) = (state.locals_f[SHOOT_NUM4], state.locals_f[SHOOT_NUM5]);
    state.scratch_f[0] = num4 + jitter(rng, -35, 36, 0.02)?;
    state.scratch_f[1] = num5 + jitter(rng, -35, 36, 0.02)?;
    yield_at(state, P_BEE_TYPE, OutWriter::call(PLAYER_CALL_BEE_TYPE).build()?)
}

/// 4270 after `LimitPointToPlayerReachableArea(ref pointPosition2)` (48514..48519).
fn seg_4270_spawn(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, sh: &Shot, p2: (f32, f32)) -> Result<PlayerCommand, i32> {
    let c = next_circular(rng, 8.0, 8.0);
    let v30 = (p2.0 + c.0, p2.1 + c.1);
    let spot = find_sharp_tears_spot(state, ctx, rng, v30)?;
    let ax = next_max(rng, 17)? as f32;
    let ay = next_max(rng, 17)? as f32;
    let v31 = (spot.0 as f32 * 16.0 + ax, spot.1 as f32 * 16.0 + ay);
    let d = safe_normalize(v30.0 - v31.0, v30.1 - v31.1, -0.0, -1.0);
    let v32 = (d.0 * 16.0, d.1 * 16.0);
    let ai1 = next_float(rng) * 0.5 + 0.8;
    finish_spawn(state, spawn(sh, v31.0, v31.1, v32.0, v32.1, sh.proj, sh.damage, sh.kb, 0.0, ai1))
}

/// 4715 (48521..48552) and 4722 (48553..48596) once the target is known: scratch[6] = the type, scratch[1] = found.
fn seg_guitar_spawn(state: &mut PlayerState, rng: &mut UnifiedRandom, sh: &Shot, target: (f32, f32)) -> Result<PlayerCommand, i32> {
    let found = state.scratch[1] != 0;
    let center = state.record.center();
    let mut v33 = target;
    let mut v34 = (v33.0 - center.0, v33.1 - center.1);
    if state.scratch[6] == 4715 {
        if !found {
            let c = next_circular(rng, 24.0, 24.0);
            v33 = (v33.0 + c.0, v33.1 + c.1);
            if len(v34.0, v34.1) > 700.0 {
                let m = 700.0 / len(v34.0, v34.1);
                v34 = (v34.0 * m, v34.1 * m);
                v33 = (center.0 + v34.0, center.1 + v34.1);
            }
        }
        let mut v35 = next_circular_edge(rng, 1.0, 1.0);
        if v35.1 > 0.0 {
            v35 = (v35.0 * -1.0, v35.1 * -1.0);
        }
        if v35.1.abs() < 0.5 {
            v35.1 = (0.0 - next_float(rng)) * 0.5 - 0.5;
        }
        let m = len(v34.0, v34.1) * 2.0;
        v35 = (v35.0 * m, v35.1 * m);
        return finish_spawn(state, spawn(sh, sh.px, sh.py, v35.0, v35.1, sh.proj, sh.damage, sh.kb, v33.0, v33.1));
    }
    // 4722
    let mut v36 = v33;
    let mut v37 = v34;
    let mut v38 = next_circular_edge(rng, 1.0, 1.0);
    let num74 = 1.0f32;
    if !found {
        let c = next_circular(rng, 24.0, 24.0);
        v36 = (v36.0 + c.0, v36.1 + c.1);
        if len(v37.0, v37.1) > 700.0 {
            let m = 700.0 / len(v37.0, v37.1);
            v37 = (v37.0 * m, v37.1 * m);
            v36 = (center.0 + v37.0, center.1 + v37.1);
        }
        let r = &state.record;
        let num77 = get_lerp_value(0.0, 6.0, len(r.velocity_x, r.velocity_y), true) * 0.8;
        v38 = (v38.0 * (1.0 - num77), v38.1 * (1.0 - num77));
        v38 = (v38.0 + r.velocity_x * num77, v38.1 + r.velocity_y * num77);
        v38 = safe_normalize(v38.0, v38.1, 1.0, 0.0);
    }
    let num78 = 60.0f32;
    let num79 = next_float_direction(rng) * std::f32::consts::PI * (1.0 / num78) * 0.5 * num74;
    let num80 = num78 / 2.0;
    let num81 = 12.0 + next_float(rng) * 2.0;
    let v39 = (v38.0 * num81, v38.1 * num81);
    let mut v40 = (0.0f32, 0.0f32);
    let mut v41 = v39;
    let mut k = 0;
    while (k as f32) < num80 {
        v40 = (v40.0 + v41.0, v40.1 + v41.1);
        v41 = rotated_by(v41.0, v41.1, num79 as f64);
        k += 1;
    }
    let v43 = (v36.0 + -v40.0, v36.1 + -v40.1);
    let r = &state.record;
    let lerp2 = get_lerp_value(r.item_animation_max as f32, 0.0, r.item_animation as f32, true);
    finish_spawn(state, spawn(sh, v43.0, v43.1, v39.0, v39.1, sh.proj, sh.damage, sh.kb, num79, lerp2))
}

/// The sentry staves (48690..48715) with `PickSentryLandingSpot` (50131).
fn seg_sentry(state: &mut PlayerState, sh: &Shot, t: i32) -> Result<PlayerCommand, i32> {
    let input = state.input;
    let (spawn_x, mut spawn_y) = super::u17_shoot_a::pick_sentry_landing_spot(&state.record, &input, t)?;
    let mut speed_y = 15.0f32;
    let mut num104 = 0;
    match t {
        1572 => num104 = 60,
        5119 => num104 = 90,
        5463 => {
            spawn_y = input.mouse_y as f32 + input.screen_position_y;
            speed_y = 0.0;
        }
        _ => {}
    }
    yield_at(state, P_SENTRY_SPAWNED, spawn(sh, spawn_x, spawn_y, 0.0, speed_y, sh.proj, sh.damage, sh.kb, num104 as f32, 0.0))
}

/// The digtoise loop of 5667 / 6174 (48722..49051): scratch[0] = the next projectile, scratch[1] = flag7,
/// scratch[2] = flag6.
fn dig_next(state: &mut PlayerState, ctx: &PlayerContext, sh: &Shot) -> Result<PlayerCommand, i32> {
    let who = state.record.who_am_i;
    let mut j = state.scratch[0];
    while j < PROJECTILE_SLOTS as i32 {
        let p = ctx.projectile(j).ok_or(PLAYER_ERR_TABLE)?;
        if p.active != 0 && p.owner == who && (p.projectile_type == 1098 || p.projectile_type == 1123) {
            state.scratch[0] = j;
            if state.scratch[2] != 0 {
                return yield_at(state, P_DIG_NEXT, kill(j));
            }
            state.scratch[1] = 0;
            return yield_at(state, P_DIG_RELEASED, svc(SERVICE_DIGTOISE_RELEASE, &[j], &[]));
        }
        j += 1;
    }
    state.scratch[0] = j;
    dig_finish(state, sh)
}

/// After `StopPettingAnimal()`: the distance and steering of projectile scratch[0] (49023..49048).
fn dig_steer(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let j = state.scratch[0];
    let p = *ctx.projectile(j).ok_or(PLAYER_ERR_TABLE)?;
    let pc = p.center();
    let c = state.record.center();
    if len(pc.0 - c.0, pc.1 - c.1) >= 1200.0 {
        return yield_at(state, P_DIG_NEXT, kill(j));
    }
    let ai0 = { p.ai }[0];
    if ai0 == 0.0 || ai0 == 4.0 || ai0 == 5.0 {
        let m = mouse_screen_reversed(state, ctx);
        let v = (m.0 + state.input.screen_position_x - pc.0, m.1 + state.input.screen_position_y - pc.1);
        let new_ai0 = if v.1.abs() >= v.0.abs() {
            1.0
        } else if v.0 >= 0.0 {
            2.0
        } else {
            3.0
        };
        return yield_at(state, P_DIG_NEXT, svc(SERVICE_DIGTOISE_STEER, &[j, 0], &[0.0, new_ai0]));
    }
    let num107 = 6;
    let (set_vx, vx) = if ai0 == 2.0 {
        (1, -num107 as f32)
    } else if ai0 == 3.0 {
        (1, num107 as f32)
    } else {
        (0, 0.0)
    };
    yield_at(state, P_DIG_NEXT, svc(SERVICE_DIGTOISE_STEER, &[j, set_vx], &[vx, 4.0]))
}

/// `if (flag7) SpawnDigtoiseOnCursor(i, projToShoot, source)` (49049, 50097) with `TrySpawnDigtoiseAt` (50111).
fn dig_finish(state: &mut PlayerState, sh: &Shot) -> Result<PlayerCommand, i32> {
    if state.scratch[1] == 0 {
        return finish(state, done());
    }
    let input = state.input;
    let num = (input.mouse_x as f32 + input.screen_position_x) as i32 / 16;
    let mut y = (input.mouse_y as f32 + input.screen_position_y) as i32 / 16;
    if state.record.grav_dir == -1.0 {
        y = (input.screen_position_y + input.screen_height as f32 - input.mouse_y as f32) as i32 / 16;
    }
    for x in [num, num + 1, num - 1] {
        if let Some(ty) = try_digtoise_at(x, y, input.max_tiles_y)? {
            return finish_spawn(state, spawn(sh, (x * 16 + 8) as f32, (ty * 16 - 32) as f32, 0.0, 15.0, sh.proj, 0, 0.0, 0.0, 0.0));
        }
    }
    finish(state, done())
}

/// `TrySpawnDigtoiseAt`'s tile scan: the landing row, or `None` when the spot is blocked.
fn try_digtoise_at(x: i32, y: i32, max_tiles_y: i32) -> Result<Option<i32>, i32> {
    let mut y = y;
    while y < max_tiles_y - 10 && !solid_tile(x, y)? && !solid_tile(x - 1, y)? && !solid_tile(x + 1, y)? {
        y += 1;
    }
    for i in -1..=1 {
        for j in -2..=-1 {
            if solid_tile(x + i, y + j)? {
                return Ok(None);
            }
        }
    }
    Ok(Some(y))
}

/// The Stardust Dragon staff (49066..49140).
fn seg_3531(state: &mut PlayerState, ctx: &PlayerContext, sh: &Shot) -> Result<PlayerCommand, i32> {
    let my = state.input.my_player;
    let (mut num145, mut num146) = (-1, -1);
    for k in 0..PROJECTILE_SLOTS as i32 {
        let p = ctx.projectile(k).ok_or(PLAYER_ERR_TABLE)?;
        if p.active != 0 && p.owner == my {
            if num145 == -1 && p.projectile_type == 625 {
                num145 = k;
            }
            if num146 == -1 && p.projectile_type == 628 {
                num146 = k;
            }
            if num145 != -1 && num146 != -1 {
                break;
            }
        }
    }
    if num145 == -1 && num146 == -1 {
        state.locals_f[SHOOT_NUM4] = 0.0;
        state.locals_f[SHOOT_NUM5] = 0.0;
        let px = state.input.mouse_x as f32 + state.input.screen_position_x;
        let py = state.input.mouse_y as f32 + state.input.screen_position_y;
        set_point(state, px, py);
        let sh = shot(state)?;
        state.scratch[4] = 0;
        return yield_at(state, P_SD_SPAWNED, spawn(&sh, px, py, 0.0, 0.0, sh.proj, sh.damage, sh.kb, 0.0, 0.0));
    }
    if num145 != -1 && num146 != -1 {
        let ai4 = { ctx.projectile(num146).ok_or(PLAYER_ERR_TABLE)?.ai }[0];
        state.scratch[1] = num146;
        return yield_at(state, P_SDX_SPAWNED, spawn(sh, sh.px, sh.py, sh.num4, sh.num5, sh.proj + 1, sh.damage, sh.kb, ai4, 0.0));
    }
    finish(state, done())
}

/// The pet test passed (49161): kill this player's pets of the kind, then spawn the new one.
fn pet_start(state: &mut PlayerState, ctx: &PlayerContext, sh: &Shot) -> Result<PlayerCommand, i32> {
    state.scratch[0] = 0;
    pet_next(state, ctx, sh)
}

fn pet_next(state: &mut PlayerState, ctx: &PlayerContext, sh: &Shot) -> Result<PlayerCommand, i32> {
    let s = ctx.item_record(sh.row).ok_or(PLAYER_ERR_TABLE)?;
    let who = state.record.who_am_i;
    let mut j = state.scratch[0];
    while j < PROJECTILE_SLOTS as i32 {
        let p = ctx.projectile(j).ok_or(PLAYER_ERR_TABLE)?;
        if p.active != 0 && p.owner == who {
            let pt = p.projectile_type;
            let hit = if s.shoot == 72 && (pt == 72 || pt == 86 || pt == 87) {
                true
            } else if s.type_ == 5131 && (pt == 881 || pt == 934) {
                true
            } else {
                s.shoot == pt
            };
            if hit {
                state.scratch[0] = j;
                return yield_at(state, P_PET_KILLED, kill(j));
            }
        }
        j += 1;
    }
    finish_spawn(state, spawn(sh, sh.px, sh.py, sh.num4, sh.num5, sh.proj, 0, 0.0, 0.0, 0.0))
}

/// 3014 after `LimitPointToPlayerReachableArea(ref pointPosition3)` (49184..49223).
fn seg_3014(state: &mut PlayerState, sh: &Shot, p3: (f32, f32)) -> Result<PlayerCommand, i32> {
    let r = state.record;
    let (num4, num5) = (sh.num4, sh.num5);
    let (mut px, mut py) = (sh.px, sh.py);
    let (mx, my) = (state.input.max_tiles_x, state.input.max_tiles_y);
    let mut guard = 0;
    while grid(crate::tile_grid::projectile_can_hit_line(r.position_x, r.position_y, r.width, r.height, px, py, 1, 1, mx, my))? {
        guard += 1;
        if guard > 1_000_000 {
            return Err(PLAYER_ERR_BAD_STATE);
        }
        px += num4;
        py += num5;
        if len(px - p3.0, py - p3.1) < 20.0 + num4.abs() + num5.abs() {
            (px, py) = p3;
            break;
        }
    }
    let mut flag8 = false;
    let mut num155 = py as i32 / 16;
    let num156 = px as i32 / 16;
    let num157 = num155;
    while num155 < my - 10 && num155 - num157 < 30 && !solid_tile(num156, num155)? {
        let (type2, platform) = tile_type_platform(num156, num155)?;
        if platform || type2 == 380 {
            break;
        }
        num155 += 1;
    }
    let (type2, platform) = tile_type_platform(num156, num155)?;
    if !solid_tile(num156, num155)? && !platform && type2 != 380 {
        flag8 = true;
    }
    let num158 = (num155 * 16) as f32;
    num155 = num157;
    while num155 > 10 && num157 - num155 < 30 && !solid_tile(num156, num155)? {
        num155 -= 1;
    }
    let mut num159 = (num155 * 16 + 16) as f32;
    let mut num160 = num158 - num159;
    let num161 = 15;
    if num160 > (16 * num161) as f32 {
        num160 = (16 * num161) as f32;
    }
    num159 = num158 - num160;
    px = ((px / 16.0) as i32 * 16) as f32;
    set_point(state, px, py);
    if !flag8 {
        return finish_spawn(state, spawn(sh, px, py, 0.0, 0.0, sh.proj, sh.damage, sh.kb, num159, num160));
    }
    finish(state, done())
}

// ---------------------------------------------------------------------------------------------------------------------
// The other entries.

/// `FindSharpTearsSpot(Vector2 targetSpot)` (50211) with `FindSharpTearsOpening` (50271).
fn find_sharp_tears_spot(state: &PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, target: (f32, f32)) -> Result<(i32, i32), i32> {
    let _ = ctx;
    let center = state.record.center();
    let (mx, my) = (state.input.max_tiles_x, state.input.max_tiles_y);
    // Collision.AimingLaserScan(center, targetSpot, 4f, 3, out vectorTowardsTarget, out samples)
    let toward = (target.0 - center.0, target.1 - center.1);
    let unit = safe_normalize(toward.0, toward.1, 0.0, 0.0);
    let samples = laser_scan(center, unit, 4.0, len(toward.0, toward.1), 3, mx, my)?;
    let mut num = f32::INFINITY;
    for s in samples {
        if s < num {
            num = s;
        }
    }
    let spot = (center.0 + unit.0 * num, center.1 + unit.1 * num);
    let point = ((spot.0 as i32) >> 4, (spot.1 as i32) >> 4);
    // Rectangle(point, 1, 1).Inflate(6, 16) intersected with the world inflated by -40.
    let value = [point.0 - 6, point.1 - 16, 13, 33];
    let value2 = [40, 40, mx - 80, my - 80];
    let value = rect_intersect(value, value2);
    let mut list: Vec<(i32, i32)> = Vec::new();
    let mut list2: Vec<(i32, i32)> = Vec::new();
    for j in value[0]..=value[0] + value[2] {
        for k in value[1]..=value[1] + value[3] {
            if !solid_tile2(j, k)? {
                continue;
            }
            let v3 = ((j * 16 + 8) as f32, (k * 16 + 8) as f32);
            if !(len(spot.0 - v3.0, spot.1 - v3.1) > 200.0) {
                if sharp_tears_opening(j, k, j > point.0, j < point.0, k > point.1, k < point.1)? {
                    list.push((j, k));
                } else {
                    list2.push((j, k));
                }
            }
        }
    }
    if list.is_empty() && list2.is_empty() {
        let c = ((center.0 as i32) >> 4, (center.1 as i32) >> 4);
        let sx = 4.0f32 * rng.next_double() as f32 + -2.0;
        let sy = 4.0f32 * rng.next_double() as f32 + -2.0;
        list.push(((c.0 as f32 + sx) as i32, (c.1 as f32 + sy) as i32));
    }
    let list3 = if list.is_empty() { list2 } else { list };
    let index = next_max(rng, list3.len() as i32)?;
    list3.get(index as usize).copied().ok_or(PLAYER_ERR_BAD_STATE)
}

/// FNA `Rectangle.Intersect` (X, Y, Width, Height).
fn rect_intersect(a: [i32; 4], b: [i32; 4]) -> [i32; 4] {
    let intersects = b[0] < a[0] + a[2] && a[0] < b[0] + b[2] && b[1] < a[1] + a[3] && a[1] < b[1] + b[3];
    if !intersects {
        return [0, 0, 0, 0];
    }
    let right = (a[0] + a[2]).min(b[0] + b[2]);
    let left = a[0].max(b[0]);
    let top = a[1].max(b[1]);
    let bottom = (a[1] + a[3]).min(b[1] + b[3]);
    [left, top, right - left, bottom - top]
}

/// `FindSharpTearsOpening` (50271).
fn sharp_tears_opening(x: i32, y: i32, left: bool, right: bool, up: bool, down: bool) -> Result<bool, i32> {
    if left && !solid_tile(x - 1, y)? {
        return Ok(true);
    }
    if right && !solid_tile(x + 1, y)? {
        return Ok(true);
    }
    if up && !solid_tile(x, y - 1)? {
        return Ok(true);
    }
    if down && !solid_tile(x, y + 1)? {
        return Ok(true);
    }
    Ok(false)
}

/// `Collision.LaserScan(samplingPoint, directionUnit, samplingWidth, maxDistance, samples)` (Collision.cs 4599).
fn laser_scan(start: (f32, f32), unit: (f32, f32), width: f32, max_distance: f32, n: usize, max_x: i32, max_y: i32) -> Result<Vec<f32>, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let g = lock.as_ref().ok_or(PLAYER_ERR_GRID)?;
    let side = rotated_by(unit.0, unit.1, 1.5707963705062866);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let num = i as f32 / (n as f32 - 1.0);
        let v = (start.0 + side.0 * (num - 0.5) * width, start.1 + side.1 * (num - 0.5) * width);
        let (num2, num3) = (v.0 as i32 / 16, v.1 as i32 / 16);
        let v2 = (v.0 + unit.0 * max_distance, v.1 + unit.1 * max_distance);
        let (num4, num5) = (v2.0 as i32 / 16, v2.1 as i32 / 16);
        let (hit, col) = crate::tile_grid::hit_line(g, num2, num3, num4, num5, 0, 0, &[], max_x, max_y).map_err(|_| PLAYER_ERR_GRID)?;
        let dist = || len((num2 - col.x).abs() as f32, (num3 - col.y).abs() as f32) * 16.0;
        out.push(if hit { if col.x != num4 || col.y != num5 { dist() } else { max_distance } } else { dist() });
    }
    Ok(out)
}

/// `DestroyOldestProximityMinesOverMinesCap(int minesCap)` (47468). The list is rebuilt from the projectile table after
/// every kill: the pump repacks the table after a command that changed projectiles, so the killed mine is inactive there
/// (pristine removes it from its list) and the survivors' `timeLeft` is live. No list crosses a yield.
fn destroy_oldest_mines(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) | (1, Some(_)) => {}
        _ => return Err(PLAYER_ERR_BAD_STATE),
    }
    let cap = ArgReader::args(state).int()?;
    let who = state.record.who_am_i;
    let mut list: Vec<(i32, i32)> = Vec::new();
    for k in 0..PROJECTILE_SLOTS as i32 {
        let p = ctx.projectile(k).ok_or(PLAYER_ERR_TABLE)?;
        if p.active != 0 && p.owner == who && matches!(p.projectile_type, 135 | 138 | 141 | 144 | 778 | 782 | 786 | 789 | 792 | 795 | 798 | 801) {
            list.push((k, p.time_left));
        }
    }
    if (list.len() as i64) > cap as i64 {
        let mut best = 0;
        for j in 1..list.len() {
            if list[j].1 < list[best].1 {
                best = j;
            }
        }
        return yield_at(state, 1, kill(list[best].0));
    }
    finish(state, done())
}

/// `ItemCheck_MinionAltFeatureUse(Item sItem, bool cShoot)` (50387).
fn minion_alt_feature_use(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let row = a.item()?;
    let c_shoot = a.bool()?;
    match (state.phase, host) {
        (0, None) => {
            let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
            // `ProjectileID.Sets.MinionTargetingFeature` is a pure lookup: asked only when the other tests pass.
            if s.shoot > 0 && state.record.alt_function_use == 2 && c_shoot && item_use::item_time_is_zero(&state.record) {
                return yield_at(state, 1, svc(SERVICE_MINION_TARGETING_FEATURE, &[s.shoot], &[]));
            }
            finish(state, done())
        }
        (1, Some(h)) => {
            if h.bool_value == 0 {
                return finish(state, done());
            }
            let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
            item_use::apply_item_time(&mut state.record, &s);
            yield_at(state, 2, OutWriter::call(PLAYER_CALL_MINION_NPC_TARGET_AIM).bool(false).build()?)
        }
        (2, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `ItemCheck_TurretAltFeatureUse(Item sItem, bool cShoot)` (50396): scratch[0] = the projectile being looked at.
fn turret_alt_feature_use(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let mut a = ArgReader::args(state);
    let row = a.item()?;
    let c_shoot = a.bool()?;
    match (state.phase, host) {
        (0, None) => {
            let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
            if s.shoot <= 0 || state.record.alt_function_use != 2 || !c_shoot || !item_use::item_time_is_zero(&state.record) {
                return finish(state, done());
            }
            yield_at(state, 1, svc(SERVICE_TURRET_FEATURE, &[s.shoot], &[]))
        }
        (1, Some(h)) => {
            if h.bool_value == 0 {
                return finish(state, done());
            }
            let s = ctx.item_record(row).ok_or(PLAYER_ERR_TABLE)?;
            item_use::apply_item_time(&mut state.record, &s);
            state.scratch[0] = 0;
            turret_next(state, ctx)
        }
        (2, Some(h)) => {
            if h.bool_value != 0 {
                return yield_at(state, 3, kill(state.scratch[0]));
            }
            state.scratch[0] += 1;
            turret_next(state, ctx)
        }
        (3, Some(_)) => {
            state.scratch[0] += 1;
            turret_next(state, ctx)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn turret_next(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let my = state.input.my_player;
    let mut j = state.scratch[0];
    while j < PROJECTILE_SLOTS as i32 {
        let p = ctx.projectile(j).ok_or(PLAYER_ERR_TABLE)?;
        if p.active != 0 && p.owner == my {
            state.scratch[0] = j;
            return yield_at(state, 2, svc(SERVICE_TURRET_FEATURE, &[p.projectile_type], &[]));
        }
        j += 1;
    }
    finish(state, done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry};
    use crate::player::tests_grid::grid_tiles;

    fn host_int(v: i32) -> PlayerHostResult {
        PlayerHostResult { int_value: v, ..PlayerHostResult::default() }
    }

    fn host_bool(v: bool) -> PlayerHostResult {
        PlayerHostResult { int_value: v as i32, bool_value: v as u8, ..PlayerHostResult::default() }
    }

    /// Run segment B directly on a state at phase 1000 (entry 272 itself waits for units 17 and 19).
    fn segment_state(item_row: i32) -> PlayerState {
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, phase: SEGMENT_B, ..PlayerState::default() };
        state.args = OutWriter::done().int(0).item(item_row).int(20).bool(true).build().unwrap();
        state.args.kind = PLAYER_ENTRY_SHOOT as u16;
        state.locals[SHOOT_PROJ_TO_SHOOT] = 14;
        state.locals[SHOOT_DAMAGE] = 20;
        state.locals[SHOOT_ITEM_DAMAGE] = 18;
        state.locals[SHOOT_USED_AMMO] = 97;
        state.locals_f[SHOOT_SPEED] = 10.0;
        state.locals_f[SHOOT_KNOCKBACK] = 1.5;
        state.locals_f[SHOOT_POINT_X] = 100.0;
        state.locals_f[SHOOT_POINT_Y] = 200.0;
        state.locals_f[SHOOT_NUM4] = 6.0;
        state.locals_f[SHOOT_NUM5] = -8.0;
        state.input.my_player = 0;
        state.record.grav_dir = 1.0;
        state
    }

    fn with_ctx<R>(items: &mut [PlayerItemRow], projectiles: &[PlayerProjectilePeer], input: &PlayerWorldInput, f: impl FnOnce(&PlayerContext) -> R) -> R {
        let (ps, ns, _) = crate::player::tests::tables_empty();
        let cells: &[std::cell::Cell<PlayerItemRow>] = std::cell::Cell::from_mut(items).as_slice_of_cells();
        let ctx = PlayerContext { input, players: &ps, npcs: &ns, projectiles, items: cells };
        f(&ctx)
    }

    #[test]
    fn spread_loop_draws_then_spawns_in_order() {
        let mut items = item_table();
        items[3].record.type_ = 534; // Shotgun
        let mut state = segment_state(3);
        let mut rng = UnifiedRandom::new(5);
        let mut reference = UnifiedRandom::new(5);
        let projectiles = vec![PlayerProjectilePeer::default(); PROJECTILE_SLOTS];
        let input = state.input;
        with_ctx(&mut items, &projectiles, &input, |ctx| {
            let count = reference.next_range(4, 6).unwrap();
            let mut c = shoot_segment(&mut state, None, ctx, &mut rng).unwrap();
            for n in 0..count {
                let vx = 6.0 + reference.next_range(-40, 41).unwrap() as f32 * 0.05;
                let vy = -8.0 + reference.next_range(-40, 41).unwrap() as f32 * 0.05;
                assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[3], { c.ints }[4], { c.ints }[5]), (PLAYER_CMD_SPAWN_PROJECTILE, 14, 20, PROJ_SOURCE_ITEM_WITH_AMMO, 3, 97), "spawn {n}");
                assert_eq!(({ c.floats }[0], { c.floats }[2], { c.floats }[3], { c.floats }[4]), (100.0, vx, vy, 1.5));
                c = shoot_segment(&mut state, Some(&host_int(n)), ctx, &mut rng).unwrap();
            }
            assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        });
    }

    #[test]
    fn unmatched_items_hand_over_to_segment_c_and_pets_query_the_host() {
        let mut items = item_table();
        items[3].record.type_ = 4; // no segment B case
        let projectiles = vec![PlayerProjectilePeer::default(); PROJECTILE_SLOTS];
        let mut state = segment_state(3);
        let input = state.input;
        let mut rng = UnifiedRandom::new(1);
        with_ctx(&mut items.clone(), &projectiles, &input, |ctx| {
            let c = shoot_segment(&mut state, None, ctx, &mut rng).unwrap();
            assert_eq!(({ c.kind }, { state.phase }), (super::super::shoot::SEGMENT_NEXT, SEGMENT_C));
        });
        // A shooting non-summon item asks Main.projPet; a pet kills the old one, then spawns.
        items[3].record.shoot = 111;
        let mut projectiles = projectiles;
        projectiles[7] = PlayerProjectilePeer { active: 1, owner: 0, projectile_type: 111, ..PlayerProjectilePeer::default() };
        let mut state = segment_state(3);
        with_ctx(&mut items, &projectiles, &input, |ctx| {
            let c = shoot_segment(&mut state, None, ctx, &mut rng).unwrap();
            assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_SERVICE, SERVICE_PROJ_PET, 111));
            let c = shoot_segment(&mut state, Some(&host_bool(true)), ctx, &mut rng).unwrap();
            assert_eq!(({ c.ints }[0], { c.ints }[1]), (SERVICE_PROJ_KILL, 7));
            let c = shoot_segment(&mut state, Some(&host_int(0)), ctx, &mut rng).unwrap();
            assert_eq!(({ c.kind }, { c.ints }[1], { c.floats }[4]), (PLAYER_CMD_SPAWN_PROJECTILE, 0, 0.0));
            let c = shoot_segment(&mut state, Some(&host_int(8)), ctx, &mut rng).unwrap();
            assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        });
    }

    #[test]
    fn minions_bees_and_spider_cycle() {
        let mut items = item_table();
        let projectiles = vec![PlayerProjectilePeer::default(); PROJECTILE_SLOTS];
        let mut rng = UnifiedRandom::new(2);
        // Spider staff: CALL 149 with projToShoot + nextCycledSpiderMinionType, then the cycle advances.
        items[3].record.type_ = 2551;
        let mut state = segment_state(3);
        state.record.next_cycled_spider_minion_type = 2;
        let input = state.input;
        with_ctx(&mut items.clone(), &projectiles, &input, |ctx| {
            let c = shoot_segment(&mut state, None, ctx, &mut rng).unwrap();
            assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[4], { c.ints }[5]), (PLAYER_CALL_SPAWN_MINION_ON_CURSOR, 3, 97, 16, 18));
            let c = shoot_segment(&mut state, Some(&host_int(5)), ctx, &mut rng).unwrap();
            assert_eq!(({ c.kind }, { state.record.next_cycled_spider_minion_type }), (PLAYER_CMD_DONE, 0));
        });
        // Bee gun: beeType, beeDamage(Damage), beeKB(KnockBack), spawn, magic.
        items[3].record.type_ = 1121;
        let mut state = segment_state(3);
        with_ctx(&mut items, &projectiles, &input, |ctx| {
            let c = shoot_segment(&mut state, None, ctx, &mut rng).unwrap();
            assert_eq!({ c.ints }[0], PLAYER_CALL_BEE_TYPE);
            let c = shoot_segment(&mut state, Some(&host_int(181)), ctx, &mut rng).unwrap();
            assert_eq!(({ c.ints }[0], { c.ints }[1]), (PLAYER_CALL_BEE_DAMAGE, 20));
            let c = shoot_segment(&mut state, Some(&host_int(9)), ctx, &mut rng).unwrap();
            assert_eq!(({ c.ints }[0], { c.floats }[0]), (PLAYER_CALL_BEE_KB, 1.5));
            let c = shoot_segment(&mut state, Some(&PlayerHostResult { float_value: 0.5, ..PlayerHostResult::default() }), ctx, &mut rng).unwrap();
            assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.floats }[4]), (PLAYER_CMD_SPAWN_PROJECTILE, 181, 9, 0.5));
            let c = shoot_segment(&mut state, Some(&host_int(40)), ctx, &mut rng).unwrap();
            assert_eq!(({ c.ints }[0], { c.ints }[1], { c.ints }[2]), (SERVICE_PROJ_SET, 40, FIELD_MAGIC));
        });
    }

    #[test]
    fn oldest_mines_are_killed_down_to_the_cap() {
        let mut items = item_table();
        let input = PlayerWorldInput::default();
        let record = PlayerRecord { who_am_i: 0, ..PlayerRecord::default() };
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_DESTROY_OLDEST_PROXIMITY_MINES, OutWriter::done().int(5).build().unwrap(), record, PlayerFacts::default(), input, &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE), "no mines");
        let _ = state;
        // The pruning order with a snapshot: built and replayed natively.
        let mut projectiles = vec![PlayerProjectilePeer::default(); PROJECTILE_SLOTS];
        for (k, t) in [(3, 50), (9, 20), (12, 40)] {
            projectiles[k] = PlayerProjectilePeer { active: 1, owner: 0, projectile_type: 135, time_left: t, ..PlayerProjectilePeer::default() };
        }
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, ..PlayerState::default() };
        state.args = OutWriter::done().int(1).build().unwrap();
        state.args.kind = PLAYER_ENTRY_DESTROY_OLDEST_PROXIMITY_MINES as u16;
        let mut rng = UnifiedRandom::new(0);
        // The host repacks the table after each kill: the killed mine reads inactive on the next step.
        with_ctx(&mut items, &projectiles, &input, |ctx| {
            let c = advance(&mut state, None, ctx, &mut rng).unwrap();
            assert_eq!(({ c.ints }[0], { c.ints }[1]), (SERVICE_PROJ_KILL, 9));
        });
        projectiles[9].active = 0;
        with_ctx(&mut items, &projectiles, &input, |ctx| {
            let c = advance(&mut state, Some(&PlayerHostResult::default()), ctx, &mut rng).unwrap();
            assert_eq!(({ c.ints }[0], { c.ints }[1]), (SERVICE_PROJ_KILL, 12));
        });
        projectiles[12].active = 0;
        with_ctx(&mut items, &projectiles, &input, |ctx| {
            let c = advance(&mut state, Some(&PlayerHostResult::default()), ctx, &mut rng).unwrap();
            assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        });
    }

    #[test]
    fn alt_features_apply_item_time() {
        let mut items = item_table();
        items[2].record.shoot = 373;
        items[2].record.use_time = 30;
        let record = PlayerRecord { alt_function_use: 2, ..PlayerRecord::default() };
        let input = PlayerWorldInput::default();
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_MINION_ALT_FEATURE_USE, OutWriter::done().item(2).bool(true).build().unwrap(), record, PlayerFacts::default(), input, &mut items);
        assert_eq!((status, { c.ints }[0], { c.ints }[1]), (0, SERVICE_MINION_TARGETING_FEATURE, 373));
        let (status, state, c) = resume_items(&state, host_bool(true), &mut items);
        assert_eq!((status, { c.ints }[0], { c.ints }[1], { state.record.item_time }), (0, PLAYER_CALL_MINION_NPC_TARGET_AIM, 0, 30));
        let (status, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // Turrets: not alt use -> nothing.
        let (status, _, c) = run_item_entry(PLAYER_ENTRY_TURRET_ALT_FEATURE_USE, OutWriter::done().item(2).bool(true).build().unwrap(), PlayerRecord::default(), PlayerFacts::default(), input, &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_TURRET_ALT_FEATURE_USE, OutWriter::done().item(2).bool(true).build().unwrap(), record, PlayerFacts::default(), input, &mut items);
        assert_eq!((status, { c.ints }[0]), (0, SERVICE_TURRET_FEATURE));
        let (status, state, c) = resume_items(&state, host_bool(true), &mut items);
        assert_eq!((status, { c.kind }, { state.record.item_time }), (0, PLAYER_CMD_DONE, 30), "no projectiles to kill (empty table)");
    }

    #[test]
    fn sharp_tears_spot_falls_back_near_the_player_in_open_air() {
        let _g = grid_tiles(200, 200, |_, _| crate::tile_grid::TileRecord { present: 1, ..Default::default() });
        let mut items = item_table();
        let record = PlayerRecord { position_x: 1600.0, position_y: 1600.0, width: 20, height: 42, ..PlayerRecord::default() };
        let input = PlayerWorldInput { max_tiles_x: 200, max_tiles_y: 200, ..PlayerWorldInput::default() };
        let (status, _, c) = run_item_entry(PLAYER_ENTRY_FIND_SHARP_TEARS_SPOT, OutWriter::done().vec2((1700.0, 1650.0)).build().unwrap(), record, PlayerFacts::default(), input, &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        let (x, y) = ({ c.ints }[0], { c.ints }[1]);
        assert!((98..=103).contains(&x) && (99..=104).contains(&y), "({x}, {y})");
    }
}
