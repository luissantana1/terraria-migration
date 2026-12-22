//! ABI 33 unit 17 `shoot_a`. **Ported**: every entry and segment A of `ItemCheck_Shoot`.
//!
//! Brief: plans/player-itemcheck-brief.md. Entries (player.rs, arguments and outputs in its "ABI 33" table):
//! * `PLAYER_ENTRY_SHOOT` (272): `ItemCheck_Shoot(int i, Item sItem, int weaponDamage, bool withAudioVisualFeedback = true)`
//! * `PLAYER_ENTRY_SILENTLY_SHOOT_ITEM` (273): `SilentlyShootItem(Item sItem)`
//! * `PLAYER_ENTRY_FIND_SENTRY_RESTING_SPOT` (274): `FindSentryRestingSpot(int checkProj, out int worldX, out int worldY, out int pushYUp)`
//! * `PLAYER_ENTRY_LIMIT_POINT_TO_REACHABLE_AREA` (275): `LimitPointToPlayerReachableArea(ref Vector2 pointPosition)`
//! * `PLAYER_ENTRY_GET_FARTHEST_SPAWN_POSITION_ON_LINE` (276): `GetFarthestSpawnPositionOnLine(Vector2 startPos, float speedX, float speedY) -> Vector2`
//! * `PLAYER_ENTRY_PACK_GEM_STAFF_FEATURES` (277): `PackGemStaffFeatures(int shoot) -> float`
//! * segment A of `ItemCheck_Shoot` (entry 272, phases 0..=999, `player/shoot.rs`): [`shoot_segment`], pristine 47549-48420 (872 lines)
//!
//! Source (pristine Player.cs, ~1048 lines): PackGemStaffFeatures 50076-50095, SilentlyShootItem 47544-47547, FindSentryRestingSpot 53744-53788, PickSentryLandingSpot 50131-50149, GetFarthestSpawnPositionOnLine 50151-50177, SpawnMinionOnCursor 50179-50209, LimitPointToPlayerReachableArea 45918-45947.
//!
//! `PickSentryLandingSpot` (48751) and `SpawnMinionOnCursor` are only called from segments B and C: the first is ported
//! here as [`pick_sentry_landing_spot`] (`pub(crate)`, for unit 18), the second is the host special
//! `PLAYER_CALL_SPAWN_MINION_ON_CURSOR` (149). [`limit_point_to_reachable_area`] and
//! [`farthest_spawn_position_on_line`] are `pub(crate)` too, so B and C may call them directly instead of the entry CALLs.
//!
//! Ids: presentation and service `player_unit_id(17, 0..=999)` = 217000..=217999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit17ShootA.cs` (`PresentationUnit17` / `ServiceUnit17`).
//!
//! Segment A calls (in pristine order): SERVICE [`SVC_PROJ_SETS`] (`ProjectileID.Sets` of `sItem.shoot`), CALL entry 234
//! `PickAmmo` (when `useAmmo > 0`), CALL entry 230 `GetWeaponKnockback`, `ApplyItemTime` (native), reflected CALL 519
//! `RotatedRelativePoint(MountedCenter)`, CALL entry 219 `ChangeDir`, then per item: SERVICE [`SVC_KILL_OWNED`],
//! NET_SEND 13 / 41 / 27, SERVICE [`SVC_SMALLER_SCALED_AXIS`], SPAWN_PROJECTILE (`PROJ_SOURCE_ITEM_WITH_AMMO`, i4 = the
//! `sItem` row, i5 = `usedAmmoItemId`), SERVICE [`SVC_PROJ_WRITE`] (`noDropItem`, `ai[0]`, `localAI`), CALL entry 304
//! `TryPlacingAGolfBallNearANearbyTee`, CALL entry 242 `ApplyItemPositionOffsetFromMount`, SERVICE
//! [`SVC_MYSTIC_SNAKE_SPOT`]. `Collision.CanHit` / `CanHitLine` and the 6154 tile test read the native grid.

use super::*;

/// Every entry of the unit and its `ItemCheck_Shoot` segment are ported (the segment chain is admitted when units
/// 17..=19 all are).
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    let _ = entry;
    ADMITTED
}

// ---------------------------------------------------------------------------------------------------------------------
// Service ids (217000..). C#: PlayerUnit17ShootA.cs.

/// SERVICE: the `ProjectileID.Sets` facts of projectile type i1: int_value = ints[0] = [`PROJ_SET_*`](PROJ_SET_PHASEBLADE)
/// bits, ints[1] = `Main.projFrames[i1]`. Unhandled (a native failure) when i1 is out of range, where pristine throws.
pub const SVC_PROJ_SETS: i32 = player_unit_id(17, 0);
/// SERVICE: the owned-projectile loops (pristine 47805 and 48394): for j in 0..1000, `Main.projectile[j]` active, owned
/// by `whoAmI`: i3 = 0: type i1 or i2 → `Kill()`; i3 = 1: type i1 → `ai[1] == 2f ? timeLeft = 4 : Kill()`.
pub const SVC_KILL_OWNED: i32 = player_unit_id(17, 1);
/// SERVICE: a field write on `Main.projectile[i1]` after its spawn: i2 = 0 `noDropItem = true`, 1 `ai[0] = f0`,
/// 2 `localAI[0] = f0; localAI[1] = f1`.
pub const SVC_PROJ_WRITE: i32 = player_unit_id(17, 2);
/// SERVICE: float_value = `Main.Camera.SmallerScaledAxis` (item 76's harp notes).
pub const SVC_SMALLER_SCALED_AXIS: i32 = player_unit_id(17, 3);
/// SERVICE: item 4262's spot search at tile (i1, i2): `WorldUtils.Find(.., Searches.Chain(new Searches.Down(31), new
/// Conditions.MysticSnake()), out result)` and the climb over active tiles above it (48381-48391): ints[0] = found,
/// ints[1] = result.X, ints[2] = num58 (-1 when the climb failed). `Main.tileCut` is not in the native grid.
pub const SVC_MYSTIC_SNAKE_SPOT: i32 = player_unit_id(17, 4);

pub const PROJ_SET_NO_MELEE_SPEED_SCALING: i32 = 1 << 0; // ProjectileID.Sets.NoMeleeSpeedVelocityScaling
pub const PROJ_SET_PHASEBLADE: i32 = 1 << 1; // ProjectileID.Sets.IsAPhaseblade
pub const PROJ_SET_GOLF_BALL: i32 = 1 << 2; // ProjectileID.Sets.IsAGolfBall

const KILL_TYPES: i32 = 0;
const KILL_OR_EXPIRE: i32 = 1;
const WRITE_NO_DROP_ITEM: i32 = 0;
const WRITE_AI0: i32 = 1;
const WRITE_LOCAL_AI01: i32 = 2;

// ---------------------------------------------------------------------------------------------------------------------
// Phases of segment A (0..=999).

const P_START: u16 = 0;
const P_SETS: u16 = 1;
const P_PICK_AMMO: u16 = 2;
const P_KNOCKBACK: u16 = 3;
const P_ROTATED: u16 = 4;
const P_CHANGE_DIR: u16 = 5;
const P_KILL_250: u16 = 6;
const P_STYLE5_SEND13: u16 = 7;
const P_STYLE5_SEND41: u16 = 8;
const P_STYLE13_SEND13: u16 = 9;
const P_STYLE13_SEND41: u16 = 10;
const P_76_AXIS: u16 = 20;
const P_76_SPAWN: u16 = 21;
const P_76_AI0: u16 = 22;
const P_76_SEND27: u16 = 23;
const P_SKY_SPAWN: u16 = 30; // 3029 / 4381
const P_SKY_NO_DROP: u16 = 31;
const P_SPAWN_DONE: u16 = 50; // a final spawn: DONE
const P_GOLF_SETS: u16 = 60;
const P_GOLF_TEE: u16 = 61;
const P_6154_OFFSET: u16 = 70;
const P_6154_SPAWN: u16 = 71;
const P_2797_SPAWN: u16 = 80;
const P_2797_LOCAL_AI: u16 = 81;
const P_1930_SPAWN: u16 = 90;
const P_1931_SPAWN: u16 = 100;
const P_2750_SPAWN: u16 = 110;
const P_3570_SPAWN: u16 = 120;
const P_3065_SPAWN: u16 = 130;
const P_2624_SPAWN: u16 = 140;
const P_2624_NO_DROP: u16 = 141;
const P_4262_SEARCH: u16 = 150;
const P_4262_KILL: u16 = 151;

// Phases of the other entries.
const E_START: u16 = 0;
const E_AFTER_CALL: u16 = 1;

// A's own `locals` / `locals_f` (8..=15 / 8..=10, shoot.rs).
const LA_CAN_SHOOT: usize = 8;
const LA_SETS: usize = 9;
const LA_FRAMES: usize = 10;
const LA_K: usize = 11;
const LA_COUNT: usize = 12;
const LA_MISC: usize = 13;
const LFA_NUM7: usize = 8;
const LFA_VECTOR_X: usize = 9;
const LFA_VECTOR_Y: usize = 10;

/// `ItemCheck_Shoot`'s locals as segment A keeps them across yields: the cross-segment slots of shoot.rs, A's own
/// block, and the segment-local scratch (`a` = `scratch_f`, `b` = `scratch`).
#[derive(Clone, Copy, Debug, Default)]
struct L {
    proj: i32,
    item_damage: i32,
    damage: i32,
    ammo: i32,
    ty: i32,
    speed: f32,
    kb: f32,
    px: f32,
    py: f32,
    n4: f32,
    n5: f32,
    n6: f32,
    can_shoot: bool,
    /// `PROJ_SET_*` bits of `sItem.shoot`.
    sets: i32,
    /// `Main.projFrames[sItem.shoot]`.
    frames: i32,
    k: i32,
    count: i32,
    misc: i32,
    n7: f32,
    /// `vector` (47697: the normalized aim toward the mouse).
    vx: f32,
    vy: f32,
    a: [f32; 8],
    b: [i32; 8],
}

impl L {
    fn load(s: &PlayerState) -> Self {
        let lo = s.locals;
        let lf = s.locals_f;
        Self {
            proj: lo[shoot::SHOOT_PROJ_TO_SHOOT],
            item_damage: lo[shoot::SHOOT_ITEM_DAMAGE],
            damage: lo[shoot::SHOOT_DAMAGE],
            ammo: lo[shoot::SHOOT_USED_AMMO],
            ty: lo[shoot::SHOOT_TYPE],
            speed: lf[shoot::SHOOT_SPEED],
            kb: lf[shoot::SHOOT_KNOCKBACK],
            px: lf[shoot::SHOOT_POINT_X],
            py: lf[shoot::SHOOT_POINT_Y],
            n4: lf[shoot::SHOOT_NUM4],
            n5: lf[shoot::SHOOT_NUM5],
            n6: lf[shoot::SHOOT_NUM6],
            can_shoot: lo[LA_CAN_SHOOT] != 0,
            sets: lo[LA_SETS],
            frames: lo[LA_FRAMES],
            k: lo[LA_K],
            count: lo[LA_COUNT],
            misc: lo[LA_MISC],
            n7: lf[LFA_NUM7],
            vx: lf[LFA_VECTOR_X],
            vy: lf[LFA_VECTOR_Y],
            a: s.scratch_f,
            b: s.scratch,
        }
    }

    fn save(&self, s: &mut PlayerState) {
        let mut lo = s.locals;
        let mut lf = s.locals_f;
        lo[shoot::SHOOT_PROJ_TO_SHOOT] = self.proj;
        lo[shoot::SHOOT_ITEM_DAMAGE] = self.item_damage;
        lo[shoot::SHOOT_DAMAGE] = self.damage;
        lo[shoot::SHOOT_USED_AMMO] = self.ammo;
        lo[shoot::SHOOT_TYPE] = self.ty;
        lf[shoot::SHOOT_SPEED] = self.speed;
        lf[shoot::SHOOT_KNOCKBACK] = self.kb;
        lf[shoot::SHOOT_POINT_X] = self.px;
        lf[shoot::SHOOT_POINT_Y] = self.py;
        lf[shoot::SHOOT_NUM4] = self.n4;
        lf[shoot::SHOOT_NUM5] = self.n5;
        lf[shoot::SHOOT_NUM6] = self.n6;
        lo[LA_CAN_SHOOT] = self.can_shoot as i32;
        lo[LA_SETS] = self.sets;
        lo[LA_FRAMES] = self.frames;
        lo[LA_K] = self.k;
        lo[LA_COUNT] = self.count;
        lo[LA_MISC] = self.misc;
        lf[LFA_NUM7] = self.n7;
        lf[LFA_VECTOR_X] = self.vx;
        lf[LFA_VECTOR_Y] = self.vy;
        s.locals = lo;
        s.locals_f = lf;
        s.scratch_f = self.a;
        s.scratch = self.b;
    }
}

/// `ItemCheck_Shoot`'s arguments (never change).
#[derive(Clone, Copy, Debug)]
struct A {
    i: i32,
    row: i32,
    weapon_damage: i32,
    av: bool,
}

fn shoot_args(state: &PlayerState) -> Result<A, i32> {
    let mut r = ArgReader::args(state);
    Ok(A { i: r.int()?, row: r.item()?, weapon_damage: r.int()?, av: r.bool()? })
}

fn item_row(ctx: &PlayerContext, row: i32) -> Result<PlayerItemRow, i32> {
    ctx.item(row).ok_or(PLAYER_ERR_TABLE)
}

// ---------------------------------------------------------------------------------------------------------------------
// Math (FNA / Terraria.Utils semantics) and RNG helpers.

type V2 = (f32, f32);

fn rmax(rng: &mut UnifiedRandom, max: i32) -> Result<i32, i32> {
    rng.next_max(max).map_err(|_| PLAYER_ERR_RNG)
}

fn rnd(rng: &mut UnifiedRandom, min: i32, max: i32) -> Result<i32, i32> {
    rng.next_range(min, max).map_err(|_| PLAYER_ERR_RNG)
}

/// `UnifiedRandom.NextFloat()`.
fn nf(rng: &mut UnifiedRandom) -> f32 {
    rng.next_double() as f32
}

/// `(float)Math.Sqrt(x)` of a float expression.
fn sqrt32(x: f32) -> f32 {
    (x as f64).sqrt() as f32
}

/// `Vector2.Length()`.
fn length(v: V2) -> f32 {
    sqrt32(v.0 * v.0 + v.1 * v.1)
}

/// `Vector2.Normalize` (FNA: multiply by `1f / (float)Math.Sqrt(..)`).
fn normalize(v: V2) -> V2 {
    let f = 1.0 / sqrt32(v.0 * v.0 + v.1 * v.1);
    (v.0 * f, v.1 * f)
}

fn nonzero(v: V2) -> bool {
    v.0 != 0.0 || v.1 != 0.0
}

/// `Utils.SafeNormalize(v, Vector2.Zero)`.
fn safe_normalize(v: V2) -> V2 {
    if !nonzero(v) || v.0.is_nan() || v.1.is_nan() {
        return (0.0, 0.0);
    }
    normalize(v)
}

/// `Utils.RotatedBy(v, radians)` (center zero).
fn rotated_by(v: V2, radians: f64) -> V2 {
    let c = radians.cos() as f32;
    let s = radians.sin() as f32;
    (0.0 + (v.0 * c - v.1 * s), 0.0 + (v.0 * s + v.1 * c))
}

/// `Utils.RotatedByRandom(v, maxRadians)`: two `NextDouble` draws.
fn rotated_by_random(rng: &mut UnifiedRandom, v: V2, max: f64) -> V2 {
    let a = rng.next_double() * max;
    let b = rng.next_double() * max;
    rotated_by(v, a - b)
}

/// `Vector2.ToRotation()`.
fn to_rotation(v: V2) -> f32 {
    (v.1 as f64).atan2(v.0 as f64) as f32
}

/// `float.ToRotationVector2()`.
fn to_rotation_vector2(f: f32) -> V2 {
    ((f as f64).cos() as f32, (f as f64).sin() as f32)
}

/// `UnifiedRandom.NextVector2Unit()`.
fn next_vector2_unit(rng: &mut UnifiedRandom) -> V2 {
    to_rotation_vector2(0.0 + std::f32::consts::TAU * nf(rng))
}

/// `UnifiedRandom.NextVector2Circular(w, h)`.
fn next_vector2_circular(rng: &mut UnifiedRandom, w: f32, h: f32) -> V2 {
    let u = next_vector2_unit(rng);
    let f = nf(rng);
    (u.0 * w * f, u.1 * h * f)
}

/// `UnifiedRandom.NextVector2CircularEdge(w, h)`.
fn next_vector2_circular_edge(rng: &mut UnifiedRandom, w: f32, h: f32) -> V2 {
    let u = next_vector2_unit(rng);
    (u.0 * w, u.1 * h)
}

/// `Utils.Remap(v, fromMin, fromMax, toMin, toMax)` (clamped).
fn remap(v: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = if from_min < from_max {
        if v < from_min {
            0.0
        } else if v > from_max {
            1.0
        } else {
            (v - from_min) / (from_max - from_min)
        }
    } else if v < from_max {
        1.0
    } else if v > from_min {
        0.0
    } else {
        (v - from_min) / (from_max - from_min)
    };
    to_min + (to_max - to_min) * t
}

/// `Main.player[Main.myPlayer].gravDir` (the record when this player is the local one).
fn my_grav_dir(r: &PlayerRecord, ctx: &PlayerContext) -> f32 {
    if ctx.input.my_player == r.who_am_i {
        r.grav_dir
    } else {
        ctx.player(ctx.input.my_player).map(|p| p.grav_dir).unwrap_or(1.0)
    }
}

/// `Main.MouseWorld`.
fn mouse_world(r: &PlayerRecord, ctx: &PlayerContext) -> V2 {
    let i = ctx.input;
    let x = i.mouse_x as f32 + i.screen_position_x;
    let mut y = i.mouse_y as f32 + i.screen_position_y;
    if my_grav_dir(r, ctx) == -1.0 {
        y = i.screen_position_y + i.screen_height as f32 - i.mouse_y as f32;
    }
    (x, y)
}

/// `Player.MountedCenter`.
fn mounted_center(r: &PlayerRecord, facts: &PlayerFacts) -> V2 {
    let base_height = (r.height - facts.height_offset_boost()) as f32;
    (r.position_x + (r.width / 2) as f32, r.position_y + base_height / 2.0 + facts.height_offset_hitbox_center())
}

/// `Collision.CanHitLine(Vector2, w, h, Vector2, w, h)` on the native grid.
fn can_hit_line(input: &PlayerWorldInput, a: V2, w1: i32, h1: i32, b: V2, w2: i32, h2: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_can_hit_line(a.0, a.1, w1, h1, b.0, b.1, w2, h2, input.max_tiles_x, input.max_tiles_y).map_err(|_| PLAYER_ERR_GRID)
}

/// `Collision.CanHit(Vector2, w, h, Vector2, w, h)` (`ToPoint()` truncation) on the native grid.
fn can_hit(a: V2, w1: i32, h1: i32, b: V2, w2: i32, h2: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_can_hit(a.0 as i32, a.1 as i32, w1, h1, b.0 as i32, b.1 as i32, w2, h2).map_err(|_| PLAYER_ERR_GRID)
}

/// `Main.tile[x, y] != null` (out of the grid is an error: pristine throws).
fn tile_present(x: i32, y: i32) -> Result<bool, i32> {
    Ok(crate::tile_grid::projectile_tile_bits(x, y).map_err(|_| PLAYER_ERR_GRID)?.0)
}

/// `WorldGen.SolidTile2(x, y)`.
fn solid_tile2(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::projectile_worldgen_solid(1, x, y).map_err(|_| PLAYER_ERR_GRID)
}

// ---------------------------------------------------------------------------------------------------------------------
// The unit's helpers (pure, `pub(crate)` for segments B and C).

/// `LimitPointToPlayerReachableArea(ref pointPosition)` (pristine 45918), `DebugOptions.noLimits` = false.
pub(crate) fn limit_point_to_reachable_area(r: &PlayerRecord, input: &PlayerWorldInput, p: V2) -> V2 {
    let c = r.center();
    // Utils.CenteredRectangle(Center, Main.MaxWorldViewSize.ToVector2())
    let (sw, sh) = (1920.0f32, 1200.0f32);
    let (rw, rh) = (sw as i32, sh as i32);
    let mut rx = (c.0 - sw / 2.0) as i32;
    let mut ry = (c.1 - sh / 2.0) as i32;
    // WorldUtils.ClampToWorldBorders: Utils.Clamp(worldRect, GetWorldPlayArea())
    let bx = (input.left_world as i32).wrapping_add(640);
    let by = (input.top_world as i32).wrapping_add(640);
    let bw = (input.right_world as i32).wrapping_sub(640).wrapping_sub(bx);
    let bh = (input.bottom_world as i32).wrapping_sub(640).wrapping_sub(by);
    let clamp = |v: i32, min: i32, max: i32| if v > max { max } else if v < min { min } else { v };
    rx = clamp(rx, bx, bx.wrapping_add(bw).wrapping_sub(rw));
    ry = clamp(ry, by, by.wrapping_add(bh).wrapping_sub(rh));
    let v = (rx.wrapping_add(rw / 2) as f32, ry.wrapping_add(rh / 2) as f32);
    let d = (p.0 - v.0, p.1 - v.1);
    let num = d.0.abs();
    let num2 = d.1.abs();
    let mut num3 = 1.0f32;
    let num4 = rw as f32 / 2.0;
    if num > num4 {
        let num5 = num4 / num;
        if num3 > num5 {
            num3 = num5;
        }
    }
    let num6 = rh as f32 / 2.0;
    if num2 > num6 {
        let num7 = num6 / num2;
        if num3 > num7 {
            num3 = num7;
        }
    }
    (v.0 + d.0 * num3, v.1 + d.1 * num3)
}

/// `GetFarthestSpawnPositionOnLine(startPos, speedX, speedY)` (pristine 50151).
pub(crate) fn farthest_spawn_position_on_line(r: &PlayerRecord, ctx: &PlayerContext, start: V2, sx: f32, sy: f32) -> Result<V2, i32> {
    let input = ctx.input;
    // Main.ReverseGravitySupport(Main.MouseScreen) + Main.screenPosition
    let mut ms = (input.mouse_x as f32, input.mouse_y as f32);
    if my_grav_dir(r, ctx) == -1.0 {
        ms.1 = input.screen_height as f32 - ms.1 - 0.0;
    }
    let pp = limit_point_to_reachable_area(r, input, (ms.0 + input.screen_position_x, ms.1 + input.screen_position_y));
    let mut num = 0i32;
    let num2 = length((sx, sy));
    let num3 = length((pp.0 - start.0, pp.1 - start.1));
    let mut center = r.center();
    center.0 += (r.direction.wrapping_mul(16)) as f32;
    let mut start = start;
    let mut guard = 0u32;
    while can_hit_line(input, center, 0, 0, start, 0, 0)? {
        num += 1;
        start.0 += sx;
        start.1 += sy;
        if length((start.0 - pp.0, start.1 - pp.1)) < 20.0 + sx.abs() + sy.abs() {
            start = pp;
            break;
        }
        if num2 * num as f32 >= num3 {
            start = pp;
            break;
        }
        // Pristine loops forever on a zero speed along an open line; give the managed body the call instead.
        guard += 1;
        if guard > 4_000_000 {
            return Err(PLAYER_ERR_BAD_STATE);
        }
    }
    Ok(start)
}

/// `FindSentryRestingSpot(checkProj, out worldX, out worldY, out pushYUp)` (pristine 53744): (worldX, worldY, pushYUp).
pub(crate) fn find_sentry_resting_spot(r: &PlayerRecord, ctx: &PlayerContext, check_proj: i32) -> Result<(i32, i32, i32), i32> {
    let pp = limit_point_to_reachable_area(r, ctx.input, mouse_world(r, ctx));
    let num = pp.0 as i32 / 16;
    let mut i = pp.1 as i32 / 16;
    let mut world_x = num.wrapping_mul(16).wrapping_add(8);
    let mut push_y_up = 41;
    match check_proj {
        663 | 677 | 678 => world_x += r.direction,
        665 => push_y_up += 2,
        667 => push_y_up += 3,
        691..=693 => {
            push_y_up = 20;
            world_x += r.direction;
            push_y_up += 2;
        }
        _ => {}
    }
    while i < ctx.input.max_tiles_y - 10
        && tile_present(num, i)?
        && !solid_tile2(num, i)?
        && tile_present(num - 1, i)?
        && !solid_tile2(num - 1, i)?
        && tile_present(num + 1, i)?
        && !solid_tile2(num + 1, i)?
    {
        i += 1;
    }
    i += 1;
    i -= 1;
    push_y_up -= 14;
    Ok((world_x, i.wrapping_mul(16), push_y_up))
}

/// `PickSentryLandingSpot(sItem, out spawnX, out spawnY)` (pristine 50131; segment B's 48751).
pub(crate) fn pick_sentry_landing_spot(r: &PlayerRecord, input: &PlayerWorldInput, item_type: i32) -> Result<V2, i32> {
    let num = item_type == 3571 || item_type == 3569 || item_type == 5463;
    let num2 = (input.mouse_x as f32 + input.screen_position_x) as i32 / 16;
    let mut i = (input.mouse_y as f32 + input.screen_position_y) as i32 / 16;
    if r.grav_dir == -1.0 {
        i = (input.screen_position_y + input.screen_height as f32 - input.mouse_y as f32) as i32 / 16;
    }
    if !num {
        while i < input.max_tiles_y - 10
            && tile_present(num2, i)?
            && !solid_tile2(num2, i)?
            && tile_present(num2 - 1, i)?
            && !solid_tile2(num2 - 1, i)?
            && tile_present(num2 + 1, i)?
            && !solid_tile2(num2 + 1, i)?
        {
            i += 1;
        }
        i -= 1;
    }
    Ok((input.mouse_x as f32 + input.screen_position_x, i as f32 * 16.0 - 24.0))
}

/// `PackGemStaffFeatures(shoot)` (pristine 50076): `Projectile.GemStaffFeatures.Bits` as a float (`FloatIntUnion`).
pub(crate) fn pack_gem_staff_features(shoot: i32, body_type: i32, held_type: i32) -> f32 {
    let t = body_type;
    let mut bits = 0i32;
    let mut set = |k: i32, v: bool| {
        if v {
            bits |= 1 << k;
        }
    };
    set(0, shoot == 121 || t == 1282); // Homing
    set(1, shoot == 124 || t == 1285); // FastThenSlow
    set(2, shoot == 597 || t == 4256); // CanBounce
    set(4, shoot == 123 || t == 1284); // SwirlTwins
    set(3, shoot == 122 || t == 1283); // AoeExplosion
    set(5, shoot == 125 || t == 1286); // ArPenSpread
    set(6, shoot == 126 || t == 1287); // BiggerHitbox
    let all_gems = held_type == 6171;
    set(7, all_gems);
    if !all_gems {
        let repeats = (shoot == 121 && t == 1282)
            || (shoot == 124 && t == 1285)
            || (shoot == 597 && t == 4256)
            || (shoot == 123 && t == 1284)
            || (shoot == 122 && t == 1283)
            || (shoot == 125 && t == 1286)
            || (shoot == 126 && t == 1287);
        set(8, repeats);
    }
    f32::from_bits(bits as u32)
}

// ---------------------------------------------------------------------------------------------------------------------
// Commands.

fn y(state: &mut PlayerState, l: &L, phase: u16, c: PlayerCommand) -> Result<PlayerCommand, i32> {
    l.save(state);
    yield_at(state, phase, c)
}

/// A `return` of `ItemCheck_Shoot`: DONE (void, no ref/out).
fn ret(state: &mut PlayerState, l: &L) -> Result<PlayerCommand, i32> {
    l.save(state);
    finish(state, done())
}

/// End of segment A: hand over to B.
fn hand_over(state: &mut PlayerState, l: &L) -> Result<PlayerCommand, i32> {
    l.save(state);
    shoot::segment_next(state, shoot::SEGMENT_B)
}

fn svc(id: i32, ints: &[i32], floats: &[f32]) -> PlayerCommand {
    let mut c = service(id);
    for (k, v) in ints.iter().enumerate().take(7) {
        c.ints[k + 1] = *v;
    }
    for (k, v) in floats.iter().enumerate().take(8) {
        c.floats[k] = *v;
    }
    c
}

fn net_send(msg: i32, number: i32) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
    c.ints[0] = msg;
    c.ints[1] = -1;
    c.ints[2] = -1;
    c.ints[3] = number;
    c
}

/// `Projectile.NewProjectile(projectileSource_Item_WithPotentialAmmo, x, y, vx, vy, type, damage, kb, i, ai0, ai1, ai2)`.
#[allow(clippy::too_many_arguments)]
fn spawn(a: &A, l: &L, pos: V2, vel: V2, ty: i32, damage: i32, kb: f32, ai: [f32; 3]) -> PlayerCommand {
    let mut c = PlayerCommand::new(PLAYER_CMD_SPAWN_PROJECTILE);
    c.floats = [pos.0, pos.1, vel.0, vel.1, kb, ai[0], ai[1], ai[2]];
    c.ints[0] = ty;
    c.ints[1] = damage;
    c.ints[2] = a.i;
    c.ints[3] = PROJ_SOURCE_ITEM_WITH_AMMO;
    c.ints[4] = a.row;
    c.ints[5] = l.ammo;
    c
}

/// The common spawn: at `pointPosition` with the shot's type, damage and knockback.
fn spawn_shot(a: &A, l: &L, vel: V2, ai: [f32; 3]) -> PlayerCommand {
    spawn(a, l, (l.px, l.py), vel, l.proj, l.damage, l.kb, ai)
}

/// A spawn that ends the method (`...; return;`).
fn spawn_and_return(state: &mut PlayerState, a: &A, l: &L, vel: V2) -> Result<PlayerCommand, i32> {
    let c = spawn_shot(a, l, vel, [0.0; 3]);
    y(state, l, P_SPAWN_DONE, c)
}

fn spawned(host: &PlayerHostResult) -> i32 {
    host.int_value
}

// ---------------------------------------------------------------------------------------------------------------------
// Entries.

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = rng;
    match state.args.kind as i32 {
        PLAYER_ENTRY_SILENTLY_SHOOT_ITEM => silently_shoot_item(state, host),
        PLAYER_ENTRY_FIND_SENTRY_RESTING_SPOT => {
            let check_proj = ArgReader::args(state).int()?;
            let (x, yv, push) = find_sentry_resting_spot(&state.record, ctx, check_proj)?;
            let c = OutWriter::done().int(x).int(yv).int(push).build()?;
            finish(state, c)
        }
        PLAYER_ENTRY_LIMIT_POINT_TO_REACHABLE_AREA => {
            let p = ArgReader::args(state).vec2()?;
            let p = limit_point_to_reachable_area(&state.record, ctx.input, p);
            let c = OutWriter::done().vec2(p).build()?;
            finish(state, c)
        }
        PLAYER_ENTRY_GET_FARTHEST_SPAWN_POSITION_ON_LINE => {
            let mut r = ArgReader::args(state);
            let (start, sx, sy) = (r.vec2()?, r.float()?, r.float()?);
            let p = farthest_spawn_position_on_line(&state.record, ctx, start, sx, sy)?;
            let c = OutWriter::done().vec2(p).build()?;
            finish(state, c)
        }
        PLAYER_ENTRY_PACK_GEM_STAFF_FEATURES => {
            let shoot = ArgReader::args(state).int()?;
            let f = state.facts;
            let v = pack_gem_staff_features(shoot, { f.armor_type }[1], f.held_type);
            let c = OutWriter::done().float(v).build()?;
            finish(state, c)
        }
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `SilentlyShootItem(Item sItem)` (pristine 47544): `ItemCheck_Shoot(whoAmI, sItem, 0, withAudioVisualFeedback: false)`,
/// a CALL of the hooked entry 272.
fn silently_shoot_item(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (E_START, None) => {
            let row = ArgReader::args(state).item()?;
            let c = OutWriter::call_entry(PLAYER_ENTRY_SHOOT).int(state.record.who_am_i).item(row).int(0).bool(false).build()?;
            yield_at(state, E_AFTER_CALL, c)
        }
        (E_AFTER_CALL, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// Segment A of `ItemCheck_Shoot` (phases 0..=999). Ends with `shoot::segment_next(state, shoot::SEGMENT_B)`.
pub fn shoot_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let a = shoot_args(state)?;
    let mut l = L::load(state);
    let l = &mut l;
    match (state.phase, host) {
        (P_START, None) => start(state, ctx, &a, l),
        (P_SETS, Some(h)) => {
            l.sets = h.ints[0];
            l.frames = h.ints[1];
            after_sets(state, ctx, rng, &a, l)
        }
        (P_PICK_AMMO, Some(h)) => {
            let mut o = ArgReader::outputs(h);
            l.proj = o.int()?;
            l.speed = o.float()?;
            l.can_shoot = o.bool()?;
            l.damage = o.int()?;
            l.kb = o.float()?;
            l.ammo = o.int()?;
            after_ammo(state, ctx, rng, &a, l)
        }
        (P_KNOCKBACK, Some(h)) => {
            l.kb = ArgReader::outputs(h).float()?;
            after_knockback(state, ctx, rng, &a, l)
        }
        (P_ROTATED, Some(h)) => {
            let p = ArgReader::outputs(h).vec2()?;
            l.px = p.0;
            l.py = p.1;
            after_rotated(state, ctx, rng, &a, l)
        }
        (P_CHANGE_DIR, Some(_)) => after_change_dir(state, ctx, rng, &a, l),
        (P_KILL_250, Some(_)) => after_kill_250(state, ctx, rng, &a, l),
        (P_STYLE5_SEND13, Some(_)) => {
            let who = state.record.who_am_i;
            y(state, l, P_STYLE5_SEND41, net_send(41, who))
        }
        (P_STYLE5_SEND41, Some(_)) => style13(state, ctx, rng, &a, l),
        (P_STYLE13_SEND13, Some(_)) => {
            let who = state.record.who_am_i;
            y(state, l, P_STYLE13_SEND41, net_send(41, who))
        }
        (P_STYLE13_SEND41, Some(_)) => dispatch(state, ctx, rng, &a, l),
        (P_76_AXIS, Some(h)) => harp_notes(state, ctx, rng, &a, l, h.float_value),
        (P_76_SPAWN, Some(h)) => {
            l.b[0] = spawned(h);
            l.n7 = l.n7 * 2.0 - 1.0;
            if l.n7 < -1.0 {
                l.n7 = -1.0;
            }
            if l.n7 > 1.0 {
                l.n7 = 1.0;
            }
            let c = svc(SVC_PROJ_WRITE, &[l.b[0], WRITE_AI0], &[l.n7]);
            y(state, l, P_76_AI0, c)
        }
        (P_76_AI0, Some(_)) => {
            let c = net_send(27, l.b[0]);
            y(state, l, P_76_SEND27, c)
        }
        (P_76_SEND27, Some(_)) => ret(state, l),
        (P_SKY_SPAWN, Some(h)) => {
            let c = svc(SVC_PROJ_WRITE, &[spawned(h), WRITE_NO_DROP_ITEM], &[]);
            y(state, l, P_SKY_NO_DROP, c)
        }
        (P_SKY_NO_DROP, Some(_)) => {
            l.k += 1;
            sky_iter(state, ctx, rng, &a, l)
        }
        (P_SPAWN_DONE, Some(_)) => ret(state, l),
        (P_GOLF_SETS, Some(h)) => golf(state, ctx, rng, &a, l, h.ints[0]),
        (P_GOLF_TEE, Some(h)) => {
            let flag2 = ArgReader::outputs(h).bool()?;
            golf_spawn(state, ctx, &a, l, flag2)
        }
        (P_6154_OFFSET, Some(h)) => {
            let p = ArgReader::outputs(h).vec2()?;
            iter_6154_spawn(state, &a, l, p)
        }
        (P_6154_SPAWN, Some(_)) => {
            l.k += 1;
            iter_6154(state, rng, &a, l)
        }
        (P_2797_SPAWN, Some(h)) => {
            let c = svc(SVC_PROJ_WRITE, &[spawned(h), WRITE_LOCAL_AI01], &[l.proj as f32, l.speed]);
            y(state, l, P_2797_LOCAL_AI, c)
        }
        (P_2797_LOCAL_AI, Some(_)) => {
            l.k += 1;
            iter_2797(state, rng, &a, l)
        }
        (P_1930_SPAWN, Some(_)) => {
            l.k += 1;
            iter_1930(state, rng, &a, l)
        }
        (P_1931_SPAWN, Some(_)) => {
            l.k += 1;
            iter_1931(state, ctx, rng, &a, l)
        }
        (P_2750_SPAWN, Some(_)) => {
            l.k += 1;
            iter_2750(state, ctx, rng, &a, l)
        }
        (P_3570_SPAWN, Some(_)) => {
            l.k += 1;
            iter_3570(state, ctx, rng, &a, l)
        }
        (P_3065_SPAWN, Some(_)) => {
            l.k += 1;
            iter_3065(state, rng, &a, l)
        }
        (P_2624_SPAWN, Some(h)) => {
            let c = svc(SVC_PROJ_WRITE, &[spawned(h), WRITE_NO_DROP_ITEM], &[]);
            y(state, l, P_2624_NO_DROP, c)
        }
        (P_2624_NO_DROP, Some(_)) => {
            l.k += 1;
            iter_2624(state, ctx, &a, l)
        }
        (P_4262_SEARCH, Some(h)) => {
            if h.ints[0] != 0 && h.ints[2] >= 10 {
                l.b[2] = h.ints[1];
                l.b[3] = h.ints[2];
                let c = svc(SVC_KILL_OWNED, &[l.proj, l.proj, KILL_OR_EXPIRE], &[]);
                return y(state, l, P_4262_KILL, c);
            }
            l.k -= 1;
            iter_4262(state, ctx, l)
        }
        (P_4262_KILL, Some(_)) => {
            let (rx, ry) = (l.b[2], l.b[3]);
            let wy = ry.wrapping_mul(16).wrapping_add(8).wrapping_sub(16) as f32;
            let c = spawn(&a, l, (rx.wrapping_mul(16).wrapping_add(8) as f32, wy), (0.0, 0.0 - 2.6666667), l.proj, l.damage, l.kb, [wy, 0.0, 0.0]);
            y(state, l, P_SPAWN_DONE, c)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// 47551-47553: the shot's projectile, speed and damage; then the `ProjectileID.Sets` facts of `sItem.shoot`.
fn start(state: &mut PlayerState, ctx: &PlayerContext, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    let s = item_row(ctx, a.row)?.record;
    *l = L::default();
    l.proj = s.shoot;
    l.speed = s.shoot_speed;
    l.item_damage = s.damage;
    l.ty = s.type_; // `int type = sItem.type` (47693); sItem never changes in between
    let c = svc(SVC_PROJ_SETS, &[s.shoot], &[]);
    y(state, l, P_SETS, c)
}

/// 47554-47570: melee speed scaling, `PickAmmo`.
fn after_sets(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    let row = item_row(ctx, a.row)?;
    let s = row.record;
    if s.melee != 0 && l.sets & PROJ_SET_NO_MELEE_SPEED_SCALING == 0 {
        l.speed /= state.record.melee_speed;
    }
    l.can_shoot = false;
    l.damage = a.weapon_damage;
    l.kb = s.knock_back;
    l.ammo = 0;
    if s.use_ammo > 0 {
        let c = OutWriter::call_entry(PLAYER_ENTRY_PICK_AMMO)
            .item(a.row)
            .int(l.proj)
            .float(l.speed)
            .bool(l.can_shoot)
            .int(l.damage)
            .float(l.kb)
            .bool(row.set(PLAYER_ITEM_SET_GUN_PROJ))
            .build()?;
        return y(state, l, P_PICK_AMMO, c);
    }
    l.can_shoot = true;
    after_ammo(state, ctx, rng, a, l)
}

/// 47571-47630: gun projectiles, phaseblades, coins, per-item damage; `return` when the shot cannot be fired; then
/// `GetWeaponKnockback`.
fn after_ammo(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    let row = item_row(ctx, a.row)?;
    let s = row.record;
    if row.set(PLAYER_ITEM_SET_GUN_PROJ) {
        l.kb = s.knock_back;
        l.damage = a.weapon_damage;
        l.speed = s.shoot_speed;
    }
    if l.sets & PROJ_SET_PHASEBLADE != 0 && s.type_ != 671 {
        l.kb *= 1.25;
        l.damage = match s.shoot {
            1065..=1070 | 1072 | 1076 => (l.damage as f64 * 1.5) as i32,
            _ => (l.damage as f64 * 1.25) as i32,
        };
    }
    if row.set(PLAYER_ITEM_SET_IS_A_COIN) {
        l.can_shoot = false;
    }
    if s.type_ == 1254 && l.proj == 14 {
        l.proj = 242;
    }
    if s.type_ == 1255 && l.proj == 14 {
        l.proj = 242;
    }
    if s.type_ == 1265 && l.proj == 14 {
        l.proj = 242;
    }
    if s.type_ == 3542 {
        if rmax(rng, 100)? < 20 {
            l.proj = l.proj.wrapping_add(1);
            l.damage = l.damage.wrapping_mul(3);
        } else {
            l.speed -= 1.0;
        }
    }
    if s.type_ == 1928 {
        l.damage = (l.damage as f32 * 1.0) as i32;
    }
    if s.type_ == 3063 {
        l.damage = (l.damage as f32 * 1.25) as i32;
    }
    if s.type_ == 1306 {
        l.damage = (l.damage as f64 * 0.67) as i32;
    }
    if s.type_ == 1227 {
        l.damage = (l.damage as f64 * 0.7) as i32;
    }
    if !l.can_shoot {
        return ret(state, l);
    }
    let c = OutWriter::call_entry(PLAYER_ENTRY_GET_WEAPON_KNOCKBACK).item(a.row).float(l.kb).build()?;
    y(state, l, P_KNOCKBACK, c)
}

/// 47632-47690: projectile overrides, the item time, then `RotatedRelativePoint(MountedCenter)`.
fn after_knockback(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    let s = item_row(ctx, a.row)?.record;
    if l.proj == 228 {
        l.kb = 0.0;
    }
    if l.proj == 1 && s.type_ == 120 {
        l.proj = 2;
    }
    match s.type_ {
        682 => l.proj = 117,
        725 => l.proj = 120,
        2796 => l.proj = 442,
        2223 => l.proj = 357,
        5117 => l.proj = 968,
        _ => {}
    }
    let bobber = state.record.override_fishing_bobber;
    if s.fishing_pole > 0 && bobber > -1 {
        l.proj = bobber;
    }
    if a.av {
        if item_use::DEBUG_MANA_V2 && s.mana > 0 && state.record.slow_magic_use != 0 {
            item_use::apply_item_time_mult(&mut state.record, &s, item_use::slow_magic_multiplier());
        } else {
            item_use::apply_item_time(&mut state.record, &s);
        }
    }
    let mc = mounted_center(&state.record, &state.facts);
    // Plan 72 10b-8 last stop: RotatedRelativePoint native unless sitting or sleeping (was always the CALL 519).
    if let Some(p) = super::u63_small::rotated_relative_point(&state.record, &state.facts, mc, false, true, 0) {
        l.px = p.0;
        l.py = p.1;
        return after_rotated(state, ctx, rng, a, l);
    }
    let c = OutWriter::call(PLAYER_CALL_ROTATED_RELATIVE_POINT).vec2(mc).bool(false).bool(true).int(0).build()?;
    y(state, l, P_ROTATED, c)
}

/// 47692-47716: the aim vector and `ChangeDir`.
fn after_rotated(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    let r = state.record;
    let flag = l.ty != 3611;
    let value = rotated_by((1.0, 0.0), r.full_rotation as f64);
    let mw = mouse_world(&r, ctx);
    let mut vector = (mw.0 - l.px, mw.1 - l.py);
    let rv = to_rotation_vector2(r.item_rotation);
    let v = (rv.0 * r.direction as f32, rv.1 * r.direction as f32);
    if l.ty == 3852 && !item_use::item_animation_just_started(&r) {
        vector = to_rotation_vector2(to_rotation(v) + r.full_rotation);
    }
    if nonzero(vector) {
        vector = normalize(vector);
    }
    let num = value.0 * vector.0 + value.1 * vector.1;
    l.vx = vector.0;
    l.vy = vector.1;
    if flag {
        let c = OutWriter::call_entry(PLAYER_ENTRY_CHANGE_DIR).int(if num > 0.0 { 1 } else { -1 }).build()?;
        return y(state, l, P_CHANGE_DIR, c);
    }
    // No ChangeDir (item 3611): continue at once.
    after_change_dir(state, ctx, rng, a, l)
}

/// 47717-47804: the point position per item, the aim (`num4`, `num5`, `num6`), the 250/251 kill loop.
fn after_change_dir(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    let r = state.record;
    let input = ctx.input;
    let ty = l.ty;
    let dir = r.direction;
    let (mx, my) = (input.mouse_x as f32, input.mouse_y as f32);
    let (sx, sy) = (input.screen_position_x, input.screen_position_y);
    if ty == 3094 || ty == 3378 || ty == 3543 {
        l.py = r.position_y + (r.height / 3) as f32;
    }
    if ty == 5117 {
        l.py = r.position_y + (r.height / 3) as f32;
    }
    if ty == 517 {
        l.px += rnd(rng, -3, 4)? as f32 * 3.5;
        l.py += rnd(rng, -3, 4)? as f32 * 3.5;
    }
    if ty == 2611 || ty == 5526 {
        let mut v2 = (l.vx, l.vy);
        if nonzero(v2) {
            v2 = normalize(v2);
        }
        l.px += v2.0;
        l.py += v2.1;
    }
    if ty == 3827 {
        let rot = rotated_by(safe_normalize((l.vx, l.vy)), (dir as f32 * (-std::f32::consts::PI / 2.0)) as f64);
        l.px += rot.0 * 24.0;
        l.py += rot.1 * 24.0;
    }
    if l.proj == 9 {
        let num2 = mx + sx;
        let mut num3 = -1;
        if num2 < r.position_x {
            num3 = 1;
        } else if num2 <= r.position_x + r.width as f32 && rmax(rng, 2)? == 0 {
            num3 = 1;
        }
        let rr = rmax(rng, 201)?;
        let mc = mounted_center(&r, &state.facts);
        l.px = r.position_x + r.width as f32 * 0.5 + rr.wrapping_mul(num3) as f32 + (mx + sx - r.position_x);
        l.py = mc.1 - 600.0;
        l.kb = 0.0;
        l.damage = (l.damage as f32 * 1.5) as i32;
    }
    if ty == 986 || ty == 281 {
        l.px += dir.wrapping_mul(6) as f32;
        l.py -= 6.0 * r.grav_dir;
    }
    if ty == 3007 {
        l.px -= dir.wrapping_mul(4) as f32;
        l.py -= 2.0 * r.grav_dir;
    }
    l.n4 = mx + sx - l.px;
    l.n5 = my + sy - l.py;
    if ty == 3852 && !item_use::item_animation_just_started(&r) {
        l.n4 = l.vx;
        l.n5 = l.vy;
    }
    if r.grav_dir == -1.0 {
        l.n5 = sy + input.screen_height as f32 - my - l.py;
    }
    l.n6 = sqrt32(l.n4 * l.n4 + l.n5 * l.n5);
    l.n7 = l.n6;
    if (l.n4.is_nan() && l.n5.is_nan()) || (l.n4 == 0.0 && l.n5 == 0.0) {
        l.n4 = dir as f32;
        l.n5 = 0.0;
        l.n6 = l.speed;
    } else {
        l.n6 = l.speed / l.n6;
    }
    if ty == 1929 || ty == 2270 {
        l.n4 += rnd(rng, -50, 51)? as f32 * 0.03 / l.n6;
        l.n5 += rnd(rng, -50, 51)? as f32 * 0.03 / l.n6;
    }
    l.n4 *= l.n6;
    l.n5 *= l.n6;
    if l.proj == 250 {
        let c = svc(SVC_KILL_OWNED, &[250, 251, KILL_TYPES], &[]);
        return y(state, l, P_KILL_250, c);
    }
    after_kill_250(state, ctx, rng, a, l)
}

/// 47815-47872: point position tweaks (12, 728, 85), the 802/842/1127 spread, `useStyle == 5` (item rotation, sync).
fn after_kill_250(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    let r = state.record;
    let input = ctx.input;
    let c = r.center();
    if l.proj == 12 && can_hit_line(input, c, 0, 0, (l.px + l.n4 * 4.0, l.py + l.n5 * 4.0), 0, 0)? {
        l.px += l.n4 * 3.0;
        l.py += l.n5 * 3.0;
    }
    if l.proj == 728 && !can_hit_line(input, c, 0, 0, (l.px + l.n4 * 2.0, l.py + l.n5 * 2.0), 0, 0)? {
        let v4 = (l.n4 * 0.25, l.n5 * 0.25);
        l.px = c.0 - v4.0;
        l.py = c.1 - v4.1;
    }
    if l.proj == 85 {
        let rot = rotated_by((0.0, -6.0 * r.direction as f32 * r.grav_dir), to_rotation((l.vx, l.vy)) as f64);
        l.px += rot.0;
        l.py += rot.1;
        if can_hit_line(input, (l.px, l.py), 0, 0, (l.px + l.n4 * 5.0, l.py + l.n5 * 5.0), 0, 0)? {
            l.px += l.n4 * 4.0;
            l.py += l.n5 * 4.0;
        }
    }
    if l.proj == 802 || l.proj == 842 || l.proj == 1127 {
        let v2 = (l.n4, l.n5);
        let mut num8 = std::f32::consts::PI / 4.0;
        let mut num9 = 0.7f32;
        if l.proj == 1127 {
            num9 = 0.5;
            num8 = 0.65 * remap(r.melee_speed, 1.0, 1.0 / 3.0, 1.0, 0.25);
        }
        let sn = safe_normalize(v2);
        let angle = num8 * (nf(rng) - 0.5);
        let rot = rotated_by(sn, angle as f64);
        let mult = length(v2) - (nf(rng) * 2.0 - 1.0) * num9;
        l.n4 = rot.0 * mult;
        l.n5 = rot.1 * mult;
    }
    let s = item_row(ctx, a.row)?.record;
    if s.use_style == 5 {
        let dir = r.direction as f32;
        let rotation = if s.type_ == 3029 || s.type_ == 4381 {
            let v6x = input.mouse_x as f32 + input.screen_position_x - l.px;
            let v6y = input.mouse_y as f32 + input.screen_position_y - l.py - 1000.0;
            ((v6y * dir) as f64).atan2((v6x * dir) as f64) as f32
        } else if s.type_ == 3779 {
            0.0
        } else {
            ((l.n5 * dir) as f64).atan2((l.n4 * dir) as f64) as f32 - r.full_rotation
        };
        state.record.item_rotation = rotation;
        let who = r.who_am_i;
        return y(state, l, P_STYLE5_SEND13, net_send(13, who));
    }
    style13(state, ctx, rng, a, l)
}

/// 47873-47878: `useStyle == 13`.
fn style13(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    let s = item_row(ctx, a.row)?.record;
    if s.use_style == 13 {
        let r = state.record;
        let dir = r.direction as f32;
        state.record.item_rotation = ((l.n5 * dir) as f64).atan2((l.n4 * dir) as f64) as f32 - r.full_rotation;
        return y(state, l, P_STYLE13_SEND13, net_send(13, r.who_am_i));
    }
    dispatch(state, ctx, rng, a, l)
}

/// 47879-48004: projectile 17's point, then the per-item cases up to the golf ball test.
fn dispatch(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    let r = state.record;
    let input = ctx.input;
    if l.proj == 17 {
        l.px = input.mouse_x as f32 + input.screen_position_x;
        l.py = input.mouse_y as f32 + input.screen_position_y;
        if r.grav_dir == -1.0 {
            l.py = input.screen_position_y + input.screen_height as f32 - input.mouse_y as f32;
        }
        let p = limit_point_to_reachable_area(&r, input, (l.px, l.py));
        l.px = p.0;
        l.py = p.1;
    }
    if l.proj == 76 {
        l.proj = l.proj.wrapping_add(rmax(rng, 3)?);
        return y(state, l, P_76_AXIS, svc(SVC_SMALLER_SCALED_AXIS, &[], &[]));
    }
    match l.ty {
        3029 => {
            let mut num14 = 3;
            if matches!(l.proj, 91 | 4 | 5 | 41) {
                if rmax(rng, 3)? == 0 {
                    num14 -= 1;
                }
            } else if rmax(rng, 3)? == 0 {
                num14 += 1;
            }
            l.misc = 0;
            l.count = num14;
            l.k = 0;
            return sky_iter(state, ctx, rng, a, l);
        }
        4381 => {
            let mut num17 = rnd(rng, 1, 3)?;
            if rmax(rng, 3)? == 0 {
                num17 += 1;
            }
            l.misc = 1;
            l.count = num17;
            l.k = 0;
            return sky_iter(state, ctx, rng, a, l);
        }
        98 | 533 => return spread_and_return(state, rng, a, l, -40, 41, 0.01),
        1319 | 3107 => return spread_and_return(state, rng, a, l, -40, 41, 0.02),
        _ => {}
    }
    let c = svc(SVC_PROJ_SETS, &[l.proj], &[]);
    y(state, l, P_GOLF_SETS, c)
}

/// `speedX = num4 + Main.rand.Next(lo, hi) * f; speedY = num5 + ..; NewProjectile(..); return;`.
fn spread_and_return(state: &mut PlayerState, rng: &mut UnifiedRandom, a: &A, l: &mut L, lo: i32, hi: i32, f: f32) -> Result<PlayerCommand, i32> {
    let vx = l.n4 + rnd(rng, lo, hi)? as f32 * f;
    let vy = l.n5 + rnd(rng, lo, hi)? as f32 * f;
    spawn_and_return(state, a, l, (vx, vy))
}

/// 47889-47920: item 76's harp notes (after `Main.Camera.SmallerScaledAxis`).
fn harp_notes(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L, axis: f32) -> Result<PlayerCommand, i32> {
    let r = state.record;
    l.n7 /= axis / 2.0;
    if l.n7 > 1.0 {
        l.n7 = 1.0;
    }
    // num10 / num11 (47893-47898) are overwritten by vector9 below: only their two draws matter.
    let _num10 = l.n4 + rnd(rng, -40, 41)? as f32 * 0.01;
    let _num11 = l.n5 + rnd(rng, -40, 41)? as f32 * 0.01;
    l.n7 *= 1.75;
    let mw = mouse_world(&r, ctx);
    let c = r.center();
    let mut v8 = (mw.0 - c.0, mw.1 - c.1);
    let circ = next_vector2_circular(rng, 40.0, 40.0);
    v8 = (v8.0 + circ.0, v8.1 + circ.1);
    let num12 = remap(length(v8), 540.0, 960.0, 20.0, 60.0);
    let mut v9 = (vector_div(v8.0, num12), vector_div(v8.1, num12));
    v9 = (v9.0 * 2.0, v9.1 * 2.0);
    let (num10, num11) = v9;
    let ai2 = length(v9) / num12;
    let cmd = spawn_shot(a, l, (num10, num11), [0.0, 1.0, ai2]);
    y(state, l, P_76_SPAWN, cmd)
}

/// 47921-48001: items 3029 (l.misc = 0) and 4381 (1), arrows from the sky; each with `noDropItem`.
fn sky_iter(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    if l.k >= l.count {
        return ret(state, l);
    }
    let r = state.record;
    let input = ctx.input;
    let (mx, my) = (input.mouse_x as f32, input.mouse_y as f32);
    let (sx, sy) = (input.screen_position_x, input.screen_position_y);
    let mc = mounted_center(&r, &state.facts);
    let c = r.center();
    let is_4381 = l.misc == 1;
    let rr = rmax(rng, if is_4381 { 61 } else { 201 })?;
    l.px = r.position_x + r.width as f32 * 0.5 + rr.wrapping_mul(-r.direction) as f32 + (mx + sx - r.position_x);
    l.py = mc.1 - 600.0;
    if is_4381 {
        l.px = (l.px * 10.0 + c.0) / 11.0 + rnd(rng, -30, 31)? as f32;
        l.py -= 150.0 * nf(rng);
    } else {
        l.px = (l.px * 10.0 + c.0) / 11.0 + rnd(rng, -100, 101)? as f32;
        l.py -= l.k.wrapping_mul(150) as f32;
    }
    l.n4 = mx + sx - l.px;
    l.n5 = my + sy - l.py;
    if l.n5 < 0.0 {
        l.n5 *= -1.0;
    }
    if l.n5 < 20.0 {
        l.n5 = 20.0;
    }
    l.n6 = sqrt32(l.n4 * l.n4 + l.n5 * l.n5);
    l.n6 = l.speed / l.n6;
    l.n4 *= l.n6;
    l.n5 *= l.n6;
    let (mut vx, vy);
    if is_4381 {
        vx = l.n4 + rnd(rng, -20, 21)? as f32 * 0.03;
        vy = l.n5 + rnd(rng, -40, 41)? as f32 * 0.03;
        vx *= rnd(rng, 55, 80)? as f32 * 0.01;
    } else {
        vx = l.n4 + rnd(rng, -40, 41)? as f32 * 0.03;
        vy = l.n5 + rnd(rng, -40, 41)? as f32 * 0.03;
        vx *= rnd(rng, 75, 150)? as f32 * 0.01;
    }
    l.px += rnd(rng, -50, 51)? as f32;
    let cmd = spawn_shot(a, l, (vx, vy), [0.0; 3]);
    y(state, l, P_SKY_SPAWN, cmd)
}

/// 48005-48022: golf balls (`ProjectileID.Sets.IsAGolfBall[projToShoot]`), then the rest of the per-item cases.
fn golf(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L, sets: i32) -> Result<PlayerCommand, i32> {
    if sets & PROJ_SET_GOLF_BALL != 0 {
        let input = ctx.input;
        let v10 = (input.mouse_x as f32 + input.screen_position_x, input.mouse_y as f32 + input.screen_position_y);
        let c = state.record.center();
        let v11 = (v10.0 - c.0, v10.1 - c.1);
        l.a[0] = v10.0;
        l.a[1] = v10.1;
        l.a[2] = v11.0;
        l.a[3] = v11.1;
        if length(v11) < 100.0 {
            let cmd = OutWriter::call_entry(PLAYER_ENTRY_TRY_PLACING_GOLF_BALL_NEAR_TEE).vec2(v10).build()?;
            return y(state, l, P_GOLF_TEE, cmd);
        }
        return golf_spawn(state, ctx, a, l, false);
    }
    per_item(state, ctx, rng, a, l)
}

fn golf_spawn(state: &mut PlayerState, ctx: &PlayerContext, a: &A, l: &mut L, flag2: bool) -> Result<PlayerCommand, i32> {
    let _ = ctx;
    if flag2 {
        return ret(state, l);
    }
    let v10 = (l.a[0], l.a[1]);
    let v11 = (l.a[2], l.a[3]);
    if length(v11) > 100.0 || !can_hit(state.record.center(), 1, 1, v10, 1, 1)? {
        return spawn_and_return(state, a, l, (l.n4, l.n5));
    }
    let cmd = spawn(a, l, v10, (0.0, 0.0), l.proj, l.damage, l.kb, [0.0; 3]);
    y(state, l, P_SPAWN_DONE, cmd)
}

/// 48023-48420: the per-item cases after the golf test; anything else hands over to segment B.
fn per_item(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    let r = state.record;
    let input = ctx.input;
    match l.ty {
        3053 => {
            let s = item_row(ctx, a.row)?.record;
            let flag3 = r.item_animation <= s.use_time.wrapping_add(1);
            let mut v12 = normalize((l.n4, l.n5));
            v12 = (v12.0 * 4.0, v12.1 * 4.0);
            if !flag3 {
                let x = rnd(rng, -100, 101)?;
                let yv = rnd(rng, -100, 101)?;
                let v13 = normalize((x as f32, yv as f32));
                v12 = (v12.0 + v13.0, v12.1 + v13.1);
            }
            v12 = normalize(v12);
            v12 = (v12.0 * s.shoot_speed, v12.1 * s.shoot_speed);
            let mut num20 = rnd(rng, 10, 80)? as f32 * 0.001;
            if rmax(rng, 2)? == 0 {
                num20 *= -1.0;
            }
            let mut num21 = rnd(rng, 10, 80)? as f32 * 0.001;
            if rmax(rng, 2)? == 0 {
                num21 *= -1.0;
            }
            if flag3 {
                num20 = 0.0;
                num21 = 0.0;
            }
            let cmd = spawn_shot(a, l, v12, [num21, num20, 0.0]);
            y(state, l, P_SPAWN_DONE, cmd)
        }
        3019 => {
            let sp = rotated_by_random(rng, (l.n4, l.n5), 0.39269909262657166);
            let sp2 = rotated_by_random(rng, (l.n4, l.n5), 0.19634954631328583);
            let cmd = spawn_shot(a, l, sp2, [sp.0, sp.1, 0.0]);
            y(state, l, P_SPAWN_DONE, cmd)
        }
        6154 => {
            l.k = 0;
            iter_6154(state, rng, a, l)
        }
        2797 => {
            let s = item_row(ctx, a.row)?.record;
            let nv = normalize((l.n4, l.n5));
            let v15 = (nv.0 * 40.0 * s.scale, nv.1 * 40.0 * s.scale);
            if can_hit((l.px, l.py), 0, 0, (l.px + v15.0, l.py + v15.1), 0, 0)? {
                l.px += v15.0;
                l.py += v15.1;
            }
            l.a[0] = to_rotation((l.n4, l.n5));
            let mut num24 = rnd(rng, 4, 5)?;
            if rmax(rng, 4)? == 0 {
                num24 += 1;
            }
            l.count = num24;
            l.k = 0;
            iter_2797(state, rng, a, l)
        }
        2270 => {
            let mut v27 = l.n4 + rnd(rng, -40, 41)? as f32 * 0.05;
            let mut v28 = l.n5 + rnd(rng, -40, 41)? as f32 * 0.05;
            if rmax(rng, 3)? == 0 {
                v27 *= 1.0 + rnd(rng, -30, 31)? as f32 * 0.02;
                v28 *= 1.0 + rnd(rng, -30, 31)? as f32 * 0.02;
            }
            spawn_and_return(state, a, l, (v27, v28))
        }
        5117 => {
            let vx = l.n4 + rnd(rng, -15, 16)? as f32 * 0.075;
            let vy = l.n5 + rnd(rng, -15, 16)? as f32 * 0.075;
            let num29 = rmax(rng, l.frames)?;
            let cmd = spawn_shot(a, l, (vx, vy), [0.0, num29 as f32, 0.0]);
            y(state, l, P_SPAWN_DONE, cmd)
        }
        1930 => {
            l.count = 2 + rmax(rng, 3)?;
            l.k = 0;
            iter_1930(state, rng, a, l)
        }
        1931 => {
            l.k = 0;
            iter_1931(state, ctx, rng, a, l)
        }
        2750 => {
            l.k = 0;
            iter_2750(state, ctx, rng, a, l)
        }
        3570 => {
            l.k = 0;
            iter_3570(state, ctx, rng, a, l)
        }
        5065 => {
            let f = farthest_spawn_position_on_line(&r, ctx, (l.px, l.py), l.n4, l.n5)?;
            let cmd = spawn(a, l, f, (0.0, 0.0), l.proj, l.damage, l.kb, [0.0; 3]);
            y(state, l, P_SPAWN_DONE, cmd)
        }
        3065 => {
            let v18 = (input.screen_position_x + input.mouse_x as f32, input.screen_position_y + input.mouse_y as f32);
            let c = r.center();
            let mut num43 = v18.1;
            if num43 > c.1 - 200.0 {
                num43 = c.1 - 200.0;
            }
            l.a[0] = v18.0;
            l.a[1] = v18.1;
            l.a[2] = num43;
            l.k = 0;
            iter_3065(state, rng, a, l)
        }
        2624 => {
            let mut v20 = normalize((l.n4, l.n5));
            v20 = (v20.0 * 40.0, v20.1 * 40.0);
            let flag4 = can_hit((l.px, l.py), 0, 0, (l.px + v20.0, l.py + v20.1), 0, 0)?;
            l.a[0] = v20.0;
            l.a[1] = v20.1;
            l.misc = flag4 as i32;
            l.k = 0;
            iter_2624(state, ctx, a, l)
        }
        1929 => spread_and_return(state, rng, a, l, -40, 41, 0.03),
        1553 => spread_and_return(state, rng, a, l, -40, 41, 0.005),
        518 => spread_and_return(state, rng, a, l, -40, 41, 0.04),
        1265 => spread_and_return(state, rng, a, l, -30, 31, 0.03),
        4262 => {
            let mut num56 = (input.mouse_x as f32 + input.screen_position_x - r.position_x).abs() / 16.0;
            if r.direction < 0 {
                num56 += 1.0;
            }
            let mut num55 = num56 as i32;
            if num55 > 15 {
                num55 = 15;
            }
            let c = r.center();
            l.b[0] = (c.0 as i32) >> 4;
            l.b[1] = (c.1 as i32) >> 4;
            l.k = num55;
            iter_4262(state, ctx, l)
        }
        _ => hand_over(state, l),
    }
}

/// 48077-48100: item 6154, three shots from the hand (`ApplyItemPositionOffsetFromMount` is a CALL of entry 242).
fn iter_6154(state: &mut PlayerState, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    let _ = a;
    if l.k >= 3 {
        return ret(state, l);
    }
    let r = state.record;
    let c1 = next_vector2_circular(rng, 1.0, 1.0);
    let c2 = next_vector2_circular_edge(rng, 3.0, 2.0);
    let mut v14 = (c1.0 + c2.0, c1.1 + c2.1);
    if v14.1 > 0.0 {
        v14.1 *= -1.0;
    }
    let num22 = r.item_animation as f32 / r.item_animation_max as f32 * 0.66 + r.misc_counter as f32 / 300.0;
    let mc = mounted_center(&r, &state.facts);
    let pp = (mc.0 + r.direction.wrapping_mul(15) as f32, mc.1 + r.grav_dir * 3.0);
    l.a[0] = v14.0;
    l.a[1] = v14.1;
    l.a[2] = num22;
    let cmd = OutWriter::call_entry(PLAYER_ENTRY_APPLY_ITEM_POSITION_OFFSET_FROM_MOUNT).vec2(pp).build()?;
    y(state, l, P_6154_OFFSET, cmd)
}

fn iter_6154_spawn(state: &mut PlayerState, a: &A, l: &mut L, p: V2) -> Result<PlayerCommand, i32> {
    l.px = p.0;
    l.py = p.1;
    let (tx, ty) = ((l.px as i32) >> 4, (l.py as i32) >> 4);
    // tile != null && tile.nactive() && Main.tileSolid[type] && !Main.tileSolidTop[type] && !TileID.Sets.Platforms[type]
    let bits = crate::tile_grid::projectile_tile_bits(tx, ty).map_err(|_| PLAYER_ERR_GRID)?;
    let solid = crate::tile_grid::projectile_tile_solid_not_top(tx, ty).map_err(|_| PLAYER_ERR_GRID)?.unwrap_or(false);
    if bits.0 && solid && !bits.5 {
        let mc = mounted_center(&state.record, &state.facts);
        l.px = mc.0;
        l.py = mc.1;
    }
    let v14 = (l.a[0] * 2.0 + l.n4 * 2.0, l.a[1] * 2.0 + l.n5 * 2.0);
    let cmd = spawn_shot(a, l, v14, [-1.0, l.a[2] % 1.0, 0.0]);
    y(state, l, P_6154_SPAWN, cmd)
}

/// 48101-48133: item 2797, type 444 shards with `localAI[0] = projToShoot`, `localAI[1] = speed`.
fn iter_2797(state: &mut PlayerState, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    if l.k >= l.count {
        return ret(state, l);
    }
    let num23 = std::f32::consts::PI * 2.0 / 3.0;
    let num25 = rng.next_double() as f32 * 0.2 + 0.05;
    let angle = num23 * rng.next_double() as f32 - num23 / 2.0;
    let v = rotated_by((l.n4, l.n5), angle as f64);
    let v16 = (v.0 * num25, v.1 * num25);
    let cmd = spawn(a, l, (l.px, l.py), v16, 444, l.damage, l.kb, [l.a[0], 0.0, 0.0]);
    y(state, l, P_2797_SPAWN, cmd)
}

/// 48154-48173: item 1930.
fn iter_1930(state: &mut PlayerState, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    if l.k >= l.count {
        return ret(state, l);
    }
    let mut v32 = l.n4;
    let mut v33 = l.n5;
    let num34 = 0.025 * l.k as f32;
    v32 += rnd(rng, -35, 36)? as f32 * num34;
    v33 += rnd(rng, -35, 36)? as f32 * num34;
    l.n6 = sqrt32(v32 * v32 + v33 * v33);
    l.n6 = l.speed / l.n6;
    v32 *= l.n6;
    v33 *= l.n6;
    let m = (l.count - l.k) as f32;
    let x = l.px + l.n4 * m * 1.75;
    let yv = l.py + l.n5 * m * 1.75;
    let ai0 = rnd(rng, 0, 10i32.wrapping_mul(l.k + 1))? as f32;
    let cmd = spawn(a, l, (x, yv), (v32, v33), l.proj, l.damage, l.kb, [ai0, 0.0, 0.0]);
    y(state, l, P_1930_SPAWN, cmd)
}

/// `pointPosition` of the 1931 / 2750 / 3570 skyfalls: above the player, toward the mouse.
fn sky_point(state: &PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, k: i32) -> Result<V2, i32> {
    let r = state.record;
    let input = ctx.input;
    let mc = mounted_center(&r, &state.facts);
    let c = r.center();
    let rr = rmax(rng, 201)?;
    let mut px = r.position_x + r.width as f32 * 0.5 + rr.wrapping_mul(-r.direction) as f32 + (input.mouse_x as f32 + input.screen_position_x - r.position_x);
    let mut py = mc.1 - 600.0;
    px = (px + c.0) / 2.0 + rnd(rng, -200, 201)? as f32;
    py -= k.wrapping_mul(100) as f32;
    Ok((px, py))
}

/// `if (num5 < 0f) num5 *= -1f; if (num5 < 20f) num5 = 20f;` and the speed scaling.
fn sky_aim(l: &mut L) {
    if l.n5 < 0.0 {
        l.n5 *= -1.0;
    }
    if l.n5 < 20.0 {
        l.n5 = 20.0;
    }
    l.n6 = sqrt32(l.n4 * l.n4 + l.n5 * l.n5);
    l.n6 = l.speed / l.n6;
    l.n4 *= l.n6;
    l.n5 *= l.n6;
}

/// 48174-48207: item 1931, two shots.
fn iter_1931(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    if l.k >= 2 {
        return ret(state, l);
    }
    let input = ctx.input;
    let p = sky_point(state, ctx, rng, l.k)?;
    l.px = p.0;
    l.py = p.1;
    l.n4 = input.mouse_x as f32 + input.screen_position_x - l.px;
    l.n5 = input.mouse_y as f32 + input.screen_position_y - l.py;
    if state.record.grav_dir == -1.0 {
        l.n5 = input.screen_position_y + input.screen_height as f32 - input.mouse_y as f32 - l.py;
    }
    sky_aim(l);
    let vx = l.n4 + rnd(rng, -40, 41)? as f32 * 0.02;
    let vy = l.n5 + rnd(rng, -40, 41)? as f32 * 0.02;
    let ai1 = rmax(rng, 5)? as f32;
    let cmd = spawn_shot(a, l, (vx, vy), [0.0, ai1, 0.0]);
    y(state, l, P_1931_SPAWN, cmd)
}

/// 48208-48240: item 2750, one shot.
fn iter_2750(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    if l.k >= 1 {
        return ret(state, l);
    }
    let input = ctx.input;
    let p = sky_point(state, ctx, rng, l.k)?;
    l.px = p.0;
    l.py = p.1;
    l.n4 = input.mouse_x as f32 + input.screen_position_x - l.px + rnd(rng, -40, 41)? as f32 * 0.03;
    l.n5 = input.mouse_y as f32 + input.screen_position_y - l.py;
    if state.record.grav_dir == -1.0 {
        l.n5 = input.screen_position_y + input.screen_height as f32 - input.mouse_y as f32 - l.py;
    }
    sky_aim(l);
    let num39 = l.n4;
    let num40 = l.n5 + rnd(rng, -40, 41)? as f32 * 0.02;
    let ty = l.proj.wrapping_add(rmax(rng, 3)?);
    let ai1 = 0.5 + rng.next_double() as f32 * 0.3;
    let cmd = spawn(a, l, (l.px, l.py), (num39 * 0.75, num40 * 0.75), ty, l.damage, l.kb, [0.0, ai1, 0.0]);
    y(state, l, P_2750_SPAWN, cmd)
}

/// 48241-48267: item 3570, three shots.
fn iter_3570(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    if l.k >= 3 {
        return ret(state, l);
    }
    let input = ctx.input;
    let p = sky_point(state, ctx, rng, l.k)?;
    l.px = p.0;
    l.py = p.1;
    l.n4 = input.mouse_x as f32 + input.screen_position_x - l.px;
    l.n5 = input.mouse_y as f32 + input.screen_position_y - l.py;
    let ai2 = l.n5 + l.py;
    sky_aim(l);
    let v17 = (vector_div(l.n4, 2.0), vector_div(l.n5, 2.0));
    let cmd = spawn_shot(a, l, v17, [0.0, ai2, 0.0]);
    y(state, l, P_3570_SPAWN, cmd)
}

/// 48275-48306: item 3065, three shots toward the cursor (`a[0..2]` = the cursor, `a[2]` = num43).
fn iter_3065(state: &mut PlayerState, rng: &mut UnifiedRandom, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    if l.k >= 3 {
        return ret(state, l);
    }
    let r = state.record;
    let c = r.center();
    let rr = rnd(rng, 0, 401)?;
    l.px = c.0 + rr.wrapping_neg().wrapping_mul(r.direction) as f32;
    l.py = c.1 + -600.0;
    l.py -= l.k.wrapping_mul(100) as f32;
    let mut v19 = (l.a[0] - l.px, l.a[1] - l.py);
    if v19.1 < 0.0 {
        v19.1 *= -1.0;
    }
    if v19.1 < 20.0 {
        v19.1 = 20.0;
    }
    v19 = normalize(v19);
    v19 = (v19.0 * l.speed, v19.1 * l.speed);
    l.n4 = v19.0;
    l.n5 = v19.1;
    let vx = l.n4;
    let vy = l.n5 + rnd(rng, -40, 41)? as f32 * 0.02;
    let cmd = spawn_shot(a, l, (vx, vy), [0.0, l.a[2], 0.0]);
    y(state, l, P_3065_SPAWN, cmd)
}

/// 48307-48333: item 2624, a fan of five (`a[0..2]` = vector20, `misc` = flag4); each with `noDropItem`.
fn iter_2624(state: &mut PlayerState, ctx: &PlayerContext, a: &A, l: &mut L) -> Result<PlayerCommand, i32> {
    if l.k >= 5 {
        return ret(state, l);
    }
    let r = state.record;
    let num45 = std::f32::consts::PI / 10.0;
    let num48 = l.k as f32 - (5.0 - 1.0) / 2.0;
    let v20 = (l.a[0], l.a[1]);
    let mut v21 = rotated_by(v20, (num45 * num48) as f64);
    if l.misc == 0 {
        v21 = (v21.0 - v20.0, v21.1 - v20.1);
    }
    let mut v22 = (l.px + v21.0, l.py + v21.1);
    let c = r.center();
    let v23 = safe_normalize((v22.0 - c.0, v22.1 - c.1));
    let mc = mounted_center(&r, &state.facts);
    if !can_hit_line(ctx.input, mc, 4, 4, (v22.0 - l.n4, v22.1 - l.n5), 0, 0)? {
        v22 = (v22.0 - v23.0 * 15.0, v22.1 - v23.1 * 15.0);
    }
    let cmd = spawn(a, l, v22, (l.n4, l.n5), l.proj, l.damage, l.kb, [0.0; 3]);
    y(state, l, P_2624_SPAWN, cmd)
}

/// 48362-48420: item 4262 (`b[0..2]` = the player's tile): from `num55` down to 0, the first reachable spot the mystic
/// snake search finds (SERVICE [`SVC_MYSTIC_SNAKE_SPOT`]).
fn iter_4262(state: &mut PlayerState, ctx: &PlayerContext, l: &mut L) -> Result<PlayerCommand, i32> {
    loop {
        if l.k < 0 {
            return ret(state, l);
        }
        let r = state.record;
        let c = r.center();
        let dir = r.direction;
        let target = (c.0 + 16i32.wrapping_mul(l.k).wrapping_mul(dir) as f32, c.1 + 0.0);
        if can_hit_line(ctx.input, c, 1, 1, target, 1, 1)? {
            let cmd = svc(SVC_MYSTIC_SNAKE_SPOT, &[l.b[0].wrapping_add(dir.wrapping_mul(l.k)), l.b[1]], &[]);
            return y(state, l, P_4262_SEARCH, cmd);
        }
        l.k -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{item_table, resume_items, run_item_entry, tables_empty};
    use std::cell::Cell;

    fn input() -> PlayerWorldInput {
        PlayerWorldInput {
            max_tiles_x: 60,
            max_tiles_y: 60,
            mouse_x: 200,
            mouse_y: 100,
            screen_width: 800,
            screen_height: 600,
            right_world: 100000.0,
            bottom_world: 100000.0,
            ..PlayerWorldInput::default()
        }
    }

    fn record() -> PlayerRecord {
        PlayerRecord { position_x: 100.0, position_y: 100.0, width: 20, height: 42, direction: 1, grav_dir: 1.0, melee_speed: 1.0, override_fishing_bobber: -1, item_animation: 10, item_animation_max: 20, ..PlayerRecord::default() }
    }

    /// Run segment A on its own until it ends (DONE or the hand-over), answering every command with `answer`.
    fn drive(rows: Vec<PlayerItemRow>, item: i32, rec: PlayerRecord, answer: impl Fn(&PlayerCommand) -> PlayerHostResult) -> (Vec<PlayerCommand>, PlayerState) {
        let (ps, ns, js) = tables_empty();
        let cells: Vec<Cell<PlayerItemRow>> = rows.into_iter().map(Cell::new).collect();
        let inp = input();
        let ctx = PlayerContext { input: &inp, players: &ps, npcs: &ns, projectiles: &js, items: &cells };
        let mut state = PlayerState { record: rec, input: inp, ..PlayerState::default() };
        state.args = OutWriter::done().int(0).item(item).int(9).bool(true).build().unwrap();
        state.args.kind = PLAYER_ENTRY_SHOOT as u16;
        let mut rng = UnifiedRandom::new(1234);
        let mut out = Vec::new();
        let mut host: Option<PlayerHostResult> = None;
        for _ in 0..200 {
            let c = shoot_segment(&mut state, host.as_ref(), &ctx, &mut rng).expect("segment A step");
            out.push(c);
            if c.kind == PLAYER_CMD_DONE || c.kind == shoot::SEGMENT_NEXT {
                return (out, state);
            }
            host = Some(answer(&c));
        }
        panic!("segment A did not end");
    }

    fn plain_answer(c: &PlayerCommand) -> PlayerHostResult {
        let mut h = PlayerHostResult::default();
        match (c.kind, c.ints[0]) {
            (PLAYER_CMD_CALL, id) if id == PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_GET_WEAPON_KNOCKBACK => h.floats[0] = { c.floats }[0] + 1.0,
            (PLAYER_CMD_CALL, PLAYER_CALL_ROTATED_RELATIVE_POINT) => h.floats = c.floats,
            (PLAYER_CMD_SERVICE, SVC_PROJ_SETS) => h.ints[1] = 1,
            (PLAYER_CMD_SPAWN_PROJECTILE, _) => h.int_value = 7,
            _ => {}
        }
        h
    }

    #[test]
    fn plain_shot_aims_and_hands_over_to_b() {
        let mut items = item_table();
        let it = &mut items[0].record;
        it.type_ = 4000;
        it.shoot = 14;
        it.shoot_speed = 10.0;
        it.use_style = 5;
        it.use_time = 20;
        it.damage = 7;
        it.knock_back = 2.0;
        let (cs, state) = drive(items, 0, record(), plain_answer);
        let kinds: Vec<(u16, i32)> = cs.iter().map(|c| (c.kind, { c.ints }[0])).collect();
        assert_eq!(
            kinds,
            vec![
                (PLAYER_CMD_SERVICE, SVC_PROJ_SETS),
                (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_GET_WEAPON_KNOCKBACK),
                (PLAYER_CMD_CALL, PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_CHANGE_DIR),
                (PLAYER_CMD_NET_SEND, 13),
                (PLAYER_CMD_NET_SEND, 41),
                (PLAYER_CMD_SERVICE, SVC_PROJ_SETS),
                (shoot::SEGMENT_NEXT, 0),
            ]
        );
        assert_eq!({ cs[2].ints }[1], 1, "the mouse is to the right (RotatedRelativePoint(MountedCenter) is native: the point is the plain one)");
        let lo = { state.locals };
        let lf = { state.locals_f };
        assert_eq!((lo[shoot::SHOOT_PROJ_TO_SHOOT], lo[shoot::SHOOT_ITEM_DAMAGE], lo[shoot::SHOOT_DAMAGE], lo[shoot::SHOOT_TYPE]), (14, 7, 9, 4000));
        assert_eq!((lf[shoot::SHOOT_KNOCKBACK], lf[shoot::SHOOT_SPEED]), (3.0, 10.0));
        let (n4, n5) = (lf[shoot::SHOOT_NUM4], lf[shoot::SHOOT_NUM5]);
        assert!(((n4 * n4 + n5 * n5).sqrt() - 10.0).abs() < 1e-4 && n4 > 0.0 && n5 < 0.0);
        assert_eq!(({ state.record }.item_time, { state.phase }), (20, shoot::SEGMENT_B));
        assert!(({ state.record }.item_rotation - (n5 as f64).atan2(n4 as f64) as f32).abs() < 1e-6);
    }

    #[test]
    fn coins_return_and_the_stormbow_rains() {
        let mut items = item_table();
        items[0].record.type_ = 71;
        items[0].record.shoot = 158;
        items[0].sets = PLAYER_ITEM_SET_IS_A_COIN;
        let (cs, _) = drive(items, 0, record(), plain_answer);
        assert_eq!(cs.iter().map(|c| c.kind).collect::<Vec<_>>(), vec![PLAYER_CMD_SERVICE, PLAYER_CMD_DONE], "a coin cannot be shot");

        let mut items = item_table();
        let it = &mut items[0].record;
        it.type_ = 3029;
        it.shoot = 1;
        it.shoot_speed = 9.0;
        it.use_style = 5;
        let (cs, _) = drive(items, 0, record(), plain_answer);
        let spawns: Vec<&PlayerCommand> = cs.iter().filter(|c| c.kind == PLAYER_CMD_SPAWN_PROJECTILE).collect();
        let no_drops = cs.iter().filter(|c| c.kind == PLAYER_CMD_SERVICE && { c.ints }[0] == SVC_PROJ_WRITE).count();
        assert!((2..=4).contains(&spawns.len()) && no_drops == spawns.len());
        for s in spawns {
            assert_eq!(({ s.ints }[0], { s.ints }[1], { s.ints }[3], { s.ints }[4]), (1, 9, PROJ_SOURCE_ITEM_WITH_AMMO, 0));
            assert!({ s.floats }[1] < 100.0 - 400.0, "from the sky");
        }
        assert_eq!(cs.last().map(|c| c.kind), Some(PLAYER_CMD_DONE));
    }

    #[test]
    fn helper_entries() {
        let mut items = item_table();
        let facts = PlayerFacts { armor_type: [0, 1282, 0, 0, 0, 0], held_type: 0, ..PlayerFacts::default() };
        let rec = PlayerRecord { position_x: 4990.0, position_y: 4979.0, width: 20, height: 42, direction: 1, grav_dir: 1.0, ..PlayerRecord::default() };
        let (status, _, c) = run_item_entry(PLAYER_ENTRY_PACK_GEM_STAFF_FEATURES, OutWriter::done().int(121).build().unwrap(), rec, facts, input(), &mut items);
        assert_eq!((status, { c.floats }[0].to_bits()), (0, 1 | (1 << 8)), "Homing and RepeatsGem");
        let (_, _, c) = run_item_entry(PLAYER_ENTRY_LIMIT_POINT_TO_REACHABLE_AREA, OutWriter::done().vec2((7000.0, 5000.0)).build().unwrap(), rec, facts, input(), &mut items);
        assert_eq!(({ c.floats }[0], { c.floats }[1]), (5960.0, 5000.0));
        let (status, state, c) = run_item_entry(PLAYER_ENTRY_SILENTLY_SHOOT_ITEM, OutWriter::done().item(3).build().unwrap(), rec, facts, input(), &mut items);
        assert_eq!((status, { c.kind }, { c.ints }[..5].to_vec()), (0, PLAYER_CMD_CALL, vec![PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_SHOOT, 0, 3, 0, 0]));
        let (status, _, c) = resume_items(&state, PlayerHostResult::default(), &mut items);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn sentry_spot_and_farthest_spawn_on_the_grid() {
        let _grid = crate::player::tests_grid::grid_tiles(60, 60, |_, y| crate::player::tests_grid::solid_below(y, 40));
        let mut solid = [0u8; 1024];
        solid[0] = 1;
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), zero.as_ptr(), 1024), 0);
        let mut items = item_table();
        let rec = PlayerRecord { position_x: 470.0, position_y: 140.0, width: 20, height: 42, direction: 1, grav_dir: 1.0, ..PlayerRecord::default() };
        // A world far larger than the grid, so the reachable-area clamp keeps the cursor.
        let inp = PlayerWorldInput { mouse_x: 485, mouse_y: 165, left_world: -100000.0, top_world: -100000.0, ..input() };
        let (status, _, c) = run_item_entry(PLAYER_ENTRY_FIND_SENTRY_RESTING_SPOT, OutWriter::done().int(665).build().unwrap(), rec, PlayerFacts::default(), inp, &mut items);
        assert_eq!((status, { c.ints }[..3].to_vec()), (0, vec![30 * 16 + 8, 40 * 16, 29]), "rests on the floor at row 40");
        let (status, _, c) = run_item_entry(PLAYER_ENTRY_GET_FARTHEST_SPAWN_POSITION_ON_LINE, OutWriter::done().vec2((480.0, 165.0)).float(1.0).float(0.0).build().unwrap(), rec, PlayerFacts::default(), inp, &mut items);
        assert_eq!((status, { c.floats }[0], { c.floats }[1]), (0, 485.0, 165.0), "close to the cursor: the cursor");
    }
}
