//! ABI 32 unit 11 `liquid`. Every entry is **ported and admitted** (179 in N32-003, the rest in N32-011).
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_WET_COLLISION (176): `WetCollision(bool fallThrough, bool ignorePlats, float movementSpeed)`
//! * entry PLAYER_ENTRY_DRY_COLLISION (177): `DryCollision(bool fallThrough, bool ignorePlats)`
//! * entry PLAYER_ENTRY_SLOPING_COLLISION (178): `SlopingCollision(bool fallThrough, bool ignorePlats)`
//! * entry PLAYER_ENTRY_SLOPE_DOWN_MOVEMENT (179): `SlopeDownMovement()`
//! * entry PLAYER_ENTRY_TRY_FLOATING_IN_FLUID (180): `TryFloatingInFluid()`
//! * entry PLAYER_ENTRY_CHECK_DROWNING (181): `CheckDrowning()`
//! * entry PLAYER_ENTRY_TRY_TO_SHIMMER_UNSTUCK (182): `TryToShimmerUnstuck()`
//! * entry PLAYER_ENTRY_SHIMMER_UNSTUCK (183): `ShimmerUnstuck()`
//!
//! Source: pristine Player.cs WetCollision 23620-23635, TryFloatingInFluid 23637-23682, DryCollision 23684-23779
//! (TileCollision 23781-23790 is `player::player_tile_collision`; here [`tile_collision_up`] also returns
//! `Collision.up`), SlopingCollision 23866-23895, SlopeDownMovement 23602-23618, CheckDrowning 23375-23501,
//! TryToShimmerUnstuck 29096-29108, ShimmerUnstuck 29110-29139, TryFindingShimmerFreeSpot 29141-29187 (not hooked: a
//! service here), ShouldFloatInWater 3856-3870, breathCDMax 3839-3854 and hasBreathingReed 4120-4134 (properties).
//!
//! Own entries call each other natively (WetCollision runs TryFloatingInFluid, DryCollision runs SlopeDownMovement and
//! SlopingCollision, TryToShimmerUnstuck runs ShimmerUnstuck). Tile reads (`Collision.TileCollision`, `WalkDownSlope`,
//! `StepUp` / `StepDown`, `WaterCollision`, `SlopeCollision`, `StepConveyorBelt`, `GetWaterLine`, `DrownCollision`,
//! `WetCollision`, the breathing reed's `Main.tile` read) run on the native grid; no grid = `PLAYER_ERR_GRID`.
//!
//! Phases (by entry; the shared sub-machines keep the same numbers whichever entry runs them):
//! * 0: the start of every entry.
//! * 100: TryFloatingInFluid after `sitting.SitUp` (service 211002); WetCollision ends there too.
//! * 200..=202: DryCollision's long-velocity loop after CALL 30 `UpdateTouchingTiles`, CALL 31 `TryBouncingBlocks`,
//!   CALL 36 `TryLandingOnDetonator`. Locals: scratch_f[0] = val, [1] = num (length left), [2..=3] = the direction,
//!   [4..=5] = the summed velocity (`zero`); scratch[0] = the mount flag, scratch[1] = `falling`.
//! * 300..=303: CheckDrowning after the breath sound, `SetOrRequestSpectating(-1)` (service 211003), the `KillMe`
//!   CALL 146 and the bubble dust (211000). scratch[2] = the drowning flag.
//! * 400: TryToShimmerUnstuck after `LocalInputCache.PressingAnyInput` (service 211004).
//! * 500..=504: ShimmerUnstuck after `TryFindingShimmerFreeSpot` (211005), `Teleport` (211006), `StartUnstuck` (211007),
//!   CALL 95 `ClearBuff(353)` and the particles (211001).
//!
//! Draws: CheckDrowning's `Main.rand.Next(20)` (native, only while drowning, as pristine's `||` order has it); the dust
//! draws happen in C# inside presentation 211000.
//!
//! Ids (`player_unit_id(11, n)`; C# side `csharp/common/PortDiag/PlayerUnit11Liquid.cs`):
//! * 211000 presentation: CheckDrowning's bubble dust (`Dust.NewDust(.., 34, ..)` at the mouth, MouthPosition for
//!   mounts 52/54); i1 = hasBreathingReed.
//! * 211001 presentation: `ParticleOrchestrator.BroadcastOrRequestParticleSpawn(ShimmerTownNPC, Bottom)`.
//! * 211002 service: `sitting.SitUp(this)`.
//! * 211003 service: `SetOrRequestSpectating(-1)`.
//! * 211004 service: `LocalInputCache.PressingAnyInput` -> bool_value.
//! * 211005 service: `TryFindingShimmerFreeSpot()` (managed: ShimmerHelper, FindSpawn, CheckSpawn) -> bool_value = has
//!   value, floats[0..=1] = the spot.
//! * 211006 service: `Teleport(new Vector2(f0, f1), i1)`.
//! * 211007 service: `shimmerUnstuckHelper.StartUnstuck()`.

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission.
pub fn admits(entry: i32) -> bool {
    ADMITTED || entry == PLAYER_ENTRY_SLOPE_DOWN_MOVEMENT
}

pub const PRES_DROWN_BUBBLE_DUST: i32 = player_unit_id(11, 0);
pub const PRES_SHIMMER_UNSTUCK_PARTICLES: i32 = player_unit_id(11, 1);
pub const SERVICE_SIT_UP: i32 = player_unit_id(11, 2);
pub const SERVICE_SET_OR_REQUEST_SPECTATING: i32 = player_unit_id(11, 3);
pub const SERVICE_PRESSING_ANY_INPUT: i32 = player_unit_id(11, 4);
pub const SERVICE_FIND_SHIMMER_FREE_SPOT: i32 = player_unit_id(11, 5);
pub const SERVICE_TELEPORT: i32 = player_unit_id(11, 6);
pub const SERVICE_START_UNSTUCK: i32 = player_unit_id(11, 7);

const PHASE_FLOAT_AFTER_SIT_UP: u16 = 100;
const PHASE_DRY_AFTER_TOUCHING: u16 = 200;
const PHASE_DRY_AFTER_BOUNCING: u16 = 201;
const PHASE_DRY_AFTER_DETONATOR: u16 = 202;
const PHASE_DROWN_AFTER_SOUND: u16 = 300;
const PHASE_DROWN_AFTER_SPECTATE: u16 = 301;
const PHASE_DROWN_AFTER_KILL: u16 = 302;
const PHASE_DROWN_AFTER_DUST: u16 = 303;
const PHASE_TRY_UNSTUCK_AFTER_INPUT: u16 = 400;
const PHASE_UNSTUCK_AFTER_FIND: u16 = 500;
const PHASE_UNSTUCK_AFTER_TELEPORT: u16 = 501;
const PHASE_UNSTUCK_AFTER_START: u16 = 502;
const PHASE_UNSTUCK_AFTER_CLEAR_BUFF: u16 = 503;
const PHASE_UNSTUCK_AFTER_PARTICLES: u16 = 504;

// DryCollision locals.
const DRY_VAL: usize = 0;
const DRY_NUM: usize = 1;
const DRY_DIR_X: usize = 2;
const DRY_DIR_Y: usize = 3;
const DRY_SUM_X: usize = 4;
const DRY_SUM_Y: usize = 5;
const DRY_FLAG: usize = 0;
const DRY_FALLING: usize = 1;
const DROWN_FLAG: usize = 2;

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let input = ctx.input;
    // A host answer is only expected when resuming; its status must be clean.
    if let Some(h) = host {
        if h.status != 0 {
            return Err(PLAYER_ERR_BAD_HOST);
        }
    }
    let resumed = host.is_some();
    let phase = state.phase;
    if (phase == 0) == resumed {
        return Err(PLAYER_ERR_BAD_STATE);
    }
    match state.args.kind as i32 {
        PLAYER_ENTRY_SLOPE_DOWN_MOVEMENT => {
            slope_down_movement(&mut state.record, &state.facts, input)?;
            finish(state, done())
        }
        PLAYER_ENTRY_WET_COLLISION => match phase {
            0 => {
                let (fall_through, ignore_plats, speed) = ({ state.args.ints }[0] != 0, { state.args.ints }[1] != 0, { state.args.floats }[0]);
                wet_collision_move(&mut state.record, &mut state.statics, input, fall_through, ignore_plats, speed)?;
                floating_start(state, input)
            }
            PHASE_FLOAT_AFTER_SIT_UP => floating_after_sit_up(state, input),
            _ => Err(PLAYER_ERR_BAD_STATE),
        },
        PLAYER_ENTRY_TRY_FLOATING_IN_FLUID => match phase {
            0 => floating_start(state, input),
            PHASE_FLOAT_AFTER_SIT_UP => floating_after_sit_up(state, input),
            _ => Err(PLAYER_ERR_BAD_STATE),
        },
        PLAYER_ENTRY_DRY_COLLISION => dry_collision(state, input),
        PLAYER_ENTRY_SLOPING_COLLISION => {
            let (fall_through, ignore_plats) = ({ state.args.ints }[0] != 0, { state.args.ints }[1] != 0);
            sloping_collision(&mut state.record, &mut state.statics, input, fall_through, ignore_plats)?;
            finish(state, done())
        }
        PLAYER_ENTRY_CHECK_DROWNING => check_drowning(state, input, rng),
        PLAYER_ENTRY_TRY_TO_SHIMMER_UNSTUCK => match phase {
            0 => {
                let r = &mut state.record;
                r.time_shimmering = (r.time_shimmering + if r.shimmering != 0 { 1 } else { -10 }).clamp(0, 7200);
                if r.time_shimmering >= 3600 {
                    return shimmer_unstuck_start(state);
                }
                if r.time_shimmering >= 1200 {
                    // `LocalInputCache.PressingAnyInput && timeShimmering >= 1200`: the read has no side effects, so it is
                    // only asked for when it can matter.
                    return yield_at(state, PHASE_TRY_UNSTUCK_AFTER_INPUT, service(SERVICE_PRESSING_ANY_INPUT));
                }
                finish(state, done())
            }
            PHASE_TRY_UNSTUCK_AFTER_INPUT => {
                let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                if h.bool_value != 0 && state.record.time_shimmering >= 1200 {
                    return shimmer_unstuck_start(state);
                }
                finish(state, done())
            }
            _ => shimmer_unstuck_resume(state, host, input),
        },
        PLAYER_ENTRY_SHIMMER_UNSTUCK => match phase {
            0 => shimmer_unstuck_start(state),
            _ => shimmer_unstuck_resume(state, host, input),
        },
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Collision wrappers this unit needs beyond player.rs (all on the native grid; no grid = PLAYER_ERR_GRID).

/// `Player.TileCollision(position, velocity, fallThrough, ignorePlats)` plus the static `Collision.up` it sets (also
/// recorded in `statics` with `down`).
pub fn tile_collision_up(r: &PlayerRecord, statics: &mut PlayerStatics, input: &PlayerWorldInput, px: f32, py: f32, vx: f32, vy: f32, fall_through: bool, ignore_plats: bool) -> Result<(f32, f32, bool), i32> {
    let (x, y) = player_tile_collision(r, statics, input, px, py, vx, vy, fall_through, ignore_plats)?;
    Ok((x, y, statics.collision_flag(COLLISION_UP)))
}

/// `Collision.WaterCollision(position, velocity, width, height, fallThrough, fall2: false, lavaWalk)`.
fn water_collision(r: &PlayerRecord, input: &PlayerWorldInput, vx: f32, vy: f32, fall_through: bool, lava_walk: bool) -> Result<(f32, f32), i32> {
    let (mut x, mut y) = (0f32, 0f32);
    let status = crate::tile_grid::trs_water_collision(r.position_x, r.position_y, vx, vy, r.width, r.height, fall_through as i32, 0, lava_walk as i32, input.max_tiles_x, input.max_tiles_y, &mut x, &mut y);
    if status != 0 {
        return Err(PLAYER_ERR_GRID);
    }
    Ok((x, y))
}

/// `Collision.GetWaterLine(Point, out height)` (not the iterating overload).
fn get_water_line(input: &PlayerWorldInput, x: i32, y: i32) -> Result<(bool, f32), i32> {
    let (mut result, mut height) = (0i32, 0f32);
    let status = crate::tile_grid::trs_get_water_line(x, y, input.max_tiles_x, input.max_tiles_y, 0, &mut result, &mut height);
    if status != 0 {
        return Err(PLAYER_ERR_GRID);
    }
    Ok((result != 0, height))
}

/// `Collision.DrownCollision(position, width, height, gravDir)` (includeSlopes = false).
fn drown_collision(r: &PlayerRecord, input: &PlayerWorldInput) -> Result<bool, i32> {
    let mut result = 0i32;
    let status = crate::tile_grid::trs_drown_collision(r.position_x, r.position_y, r.width, r.height, r.grav_dir, 0, input.max_tiles_x, input.max_tiles_y, &mut result);
    if status != 0 {
        return Err(PLAYER_ERR_GRID);
    }
    Ok(result != 0)
}

fn entity_with_velocity(r: &PlayerRecord, vx: f32, vy: f32) -> crate::collision_remaining::TrsEntityState {
    crate::collision_remaining::TrsEntityState { x: r.position_x, y: r.position_y, velocity_x: vx, velocity_y: vy, width: r.width, height: r.height, step_speed: r.step_speed, gfx_off_y: r.gfx_off_y }
}

fn take_entity(r: &mut PlayerRecord, e: crate::collision_remaining::TrsEntityState) -> (f32, f32) {
    r.position_x = e.x;
    r.position_y = e.y;
    r.step_speed = e.step_speed;
    r.gfx_off_y = e.gfx_off_y;
    (e.velocity_x, e.velocity_y)
}

/// `Collision.StepDown(ref position, ref v, width, height, ref stepSpeed, ref gfxOffY, gravDir, waterWalk)` on a local
/// velocity `v` (DryCollision's `vector3`, not `velocity`).
fn step_down_local(r: &mut PlayerRecord, input: &PlayerWorldInput, v: (f32, f32), water_walk: bool) -> Result<(f32, f32), i32> {
    let e = crate::collision_remaining::npc_step_down(entity_with_velocity(r, v.0, v.1), r.grav_dir as i32, water_walk, input.bottom_world, input.max_tiles_x, input.max_tiles_y).map_err(|_| PLAYER_ERR_GRID)?;
    Ok(take_entity(r, e))
}

/// `Collision.StepUp(ref position, ref v, width, height, ref stepSpeed, ref gfxOffY, gravDir, holdsMatching)` on a local
/// velocity `v`.
fn step_up_local(r: &mut PlayerRecord, input: &PlayerWorldInput, v: (f32, f32), holds_matching: bool) -> Result<(f32, f32), i32> {
    let e = crate::collision_remaining::npc_step_up(entity_with_velocity(r, v.0, v.1), r.grav_dir as i32, holds_matching, 0, input.max_tiles_x, input.max_tiles_y).map_err(|_| PLAYER_ERR_GRID)?;
    Ok(take_entity(r, e))
}

/// `Collision.StepConveyorBelt(this, gravDir)` for the player (moves the position only; its `TileCollision` calls, when
/// a belt moves the player, write `Collision.up` / `down` to `statics`).
fn step_conveyor_belt(r: &mut PlayerRecord, statics: &mut PlayerStatics, input: &PlayerWorldInput) -> Result<(), i32> {
    let e = entity_with_velocity(r, r.velocity_x, r.velocity_y);
    let (out, up_down) = crate::collision_remaining::player_step_conveyor(e, r.grav_dir, r.gfx_off_y, r.grap_count, r.pulley, r.on_track != 0, input.max_tiles_x, input.max_tiles_y)
        .map_err(|_| PLAYER_ERR_GRID)?;
    if let Some((up, down)) = up_down {
        statics.set_tile_collision(up, down);
    }
    r.position_x = out.x;
    r.position_y = out.y;
    Ok(())
}

/// CheckDrowning's breathing-reed read of `Main.tile[x, y]`: None when pristine skips the block (out of the array, which
/// throws into the empty catch; a null tile; `liquid >= 128`), else `!active() || !tileSolid[type] || tileSolidTop[type]`.
fn reed_tile_open(x: i32, y: i32) -> Result<Option<bool>, i32> {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(grid) = lock.as_ref() else { return Err(PLAYER_ERR_GRID) };
    if x < 0 || y < 0 || x as usize >= grid.width || y as usize >= grid.height {
        return Ok(None);
    }
    let tile = grid.records[x as usize * grid.height + y as usize];
    if tile.present == 0 || tile.liquid >= 128 {
        return Ok(None);
    }
    let active = tile.s_header & 0x20 != 0;
    let t = tile.tile_type as usize;
    let solid = grid.solid.get(t).copied().unwrap_or(0) != 0;
    let solid_top = grid.solid_top.get(t).copied().unwrap_or(0) != 0;
    Ok(Some(!active || !solid || solid_top))
}

/// FNA `Vector2.Length()`.
fn length(x: f32, y: f32) -> f32 {
    ((x * x + y * y) as f64).sqrt() as f32
}

// ---------------------------------------------------------------------------------------------------------------------
// SlopeDownMovement, SlopingCollision.

/// `SlopeDownMovement()` (pristine 23602): `Collision.WalkDownSlope(position, velocity, width, height, gravity * gravDir)`
/// unless riding mount 48; `sloping` is set when the vertical velocity changed.
pub fn slope_down_movement(r: &mut PlayerRecord, f: &PlayerFacts, input: &PlayerWorldInput) -> Result<(), i32> {
    r.sloping = 0;
    if !f.mount_active() || f.mount_type != 48 {
        let y = r.velocity_y;
        let gravity = r.gravity * r.grav_dir;
        let (px, py, vx, vy) = walk_down_slope(r, input, gravity)?;
        r.position_x = px;
        r.position_y = py;
        r.velocity_x = vx;
        r.velocity_y = vy;
        if r.velocity_y != y {
            r.sloping = 1;
        }
    }
    Ok(())
}

/// `SlopingCollision(bool fallThrough, bool ignorePlats)` (pristine 23866).
pub fn sloping_collision(r: &mut PlayerRecord, statics: &mut PlayerStatics, input: &PlayerWorldInput, fall_through: bool, ignore_plats: bool) -> Result<(), i32> {
    if ignore_plats || r.control_down != 0 || r.grappling_at(0) >= 0 || r.grav_dir == -1.0 {
        r.stair_fall = 1;
    }
    let (v, stair, stair_fall, sloping, up, down) = slope_collision(r, input, r.gravity, r.stair_fall != 0)?;
    statics.set_slope_collision(stair, stair_fall, sloping, up, down);
    if stair_fall {
        r.stair_fall = 1;
    } else if !fall_through {
        r.stair_fall = 0;
    }
    if stair && (v[1] - r.position_y).abs() > 8.0 + r.velocity_x.abs() {
        r.gfx_off_y -= v[1] - r.position_y;
        r.step_speed = 4.0;
    }
    r.position_x = v[0];
    r.position_y = v[1];
    r.velocity_x = v[2];
    r.velocity_y = v[3];
    if r.grav_dir == -1.0 && r.velocity_y == 0.0101f32 {
        r.velocity_y = 0.0;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------
// WetCollision, TryFloatingInFluid.

/// The movement half of `WetCollision` (pristine 23620); the caller then runs TryFloatingInFluid.
pub fn wet_collision_move(r: &mut PlayerRecord, statics: &mut PlayerStatics, input: &PlayerWorldInput, fall_through: bool, ignore_plats: bool, movement_speed: f32) -> Result<(), i32> {
    let (ox, oy) = (r.velocity_x, r.velocity_y);
    let (vx, vy) = player_tile_collision(r, statics, input, r.position_x, r.position_y, r.velocity_x, r.velocity_y, fall_through, ignore_plats)?;
    r.velocity_x = vx;
    r.velocity_y = vy;
    let (mut mx, mut my) = (vx * movement_speed, vy * movement_speed);
    if r.velocity_x != ox {
        mx = r.velocity_x;
    }
    if r.velocity_y != oy {
        my = r.velocity_y;
    }
    r.position_x += mx;
    r.position_y += my;
    Ok(())
}

/// `ShouldFloatInWater` (pristine 3856).
pub(super) fn should_float_in_water(r: &PlayerRecord, f: &PlayerFacts) -> bool {
    if r.can_float_in_water != 0 && r.control_down == 0 {
        if f.mount_active() {
            return f.mount_type == 37;
        }
        return true;
    }
    false
}

/// `TryFloatingInFluid()` (pristine 23637) up to the local player's `sitting.SitUp`.
fn floating_start(state: &mut PlayerState, input: &PlayerWorldInput) -> Result<PlayerCommand, i32> {
    let r = &state.record;
    if !should_float_in_water(r, &state.facts) || (r.shimmer_wet != 0 && r.shimmer_immune == 0) {
        return finish(state, done());
    }
    if r.who_am_i == input.my_player && state.facts.helper(PLAYER_HELPER_SITTING) {
        return yield_at(state, PHASE_FLOAT_AFTER_SIT_UP, service(SERVICE_SIT_UP));
    }
    floating_after_sit_up(state, input)
}

/// The rest of `TryFloatingInFluid()`: float up to the water line.
fn floating_after_sit_up(state: &mut PlayerState, input: &PlayerWorldInput) -> Result<PlayerCommand, i32> {
    let f = state.facts;
    let r = &mut state.record;
    let (cx, cy) = r.center();
    let (found, water_line) = get_water_line(input, (cx as i32) >> 4, (cy as i32) >> 4)?;
    if found {
        let mut num = cy;
        if f.mount_active() && f.mount_type == 37 {
            num -= 6.0;
        }
        let num2 = num + 8.0;
        if num2 + r.velocity_y < water_line {
            return finish(state, done());
        }
        if num > water_line {
            r.velocity_y -= 0.4;
            if r.velocity_y < -6.0 {
                r.velocity_y = -6.0;
            }
            return finish(state, done());
        }
        r.velocity_y = water_line - num2;
        if r.velocity_y < -3.0 {
            r.velocity_y = -3.0;
        }
        if r.velocity_y == 0.0 {
            r.velocity_y = f32::from_bits(1); // float.Epsilon
        }
    } else {
        r.velocity_y -= 0.4;
    }
    finish(state, done())
}

// ---------------------------------------------------------------------------------------------------------------------
// DryCollision.

fn dry_collision(state: &mut PlayerState, input: &PlayerWorldInput) -> Result<PlayerCommand, i32> {
    let (fall_through, ignore_plats) = ({ state.args.ints }[0] != 0, { state.args.ints }[1] != 0);
    match state.phase {
        0 => {
            let f = state.facts;
            let r = &mut state.record;
            let mut val = 16f32;
            val = cs_min_f32(val, r.width as f32 - 0.5);
            val = cs_min_f32(val, r.height as f32 - 0.5);
            if length(r.velocity_x, r.velocity_y) > val {
                let (_, vector_y) = player_tile_collision(r, &mut state.statics, input, r.position_x, r.position_y, r.velocity_x, r.velocity_y, fall_through, ignore_plats)?;
                let num = length(r.velocity_x, r.velocity_y);
                let (dx, mut dy) = crate::npc::xna_normalize(r.velocity_x, r.velocity_y);
                if vector_y == 0.0 {
                    dy = 0.0;
                }
                let t = f.mount_type;
                let flag = t == 7 || t == 8 || t == 12 || t == 44 || t == 49;
                state.scratch_f[DRY_VAL] = val;
                state.scratch_f[DRY_NUM] = num;
                state.scratch_f[DRY_DIR_X] = dx;
                state.scratch_f[DRY_DIR_Y] = dy;
                state.scratch_f[DRY_SUM_X] = 0.0;
                state.scratch_f[DRY_SUM_Y] = 0.0;
                state.scratch[DRY_FLAG] = flag as i32;
                return dry_loop(state, input, fall_through, ignore_plats);
            }
            let (vx, vy, up) = tile_collision_up(r, &mut state.statics, input, r.position_x, r.position_y, r.velocity_x, r.velocity_y, fall_through, ignore_plats)?;
            r.velocity_x = vx;
            r.velocity_y = vy;
            if up && r.grav_dir == 1.0 {
                r.jump = 0;
            }
            if r.water_walk != 0 || r.water_walk2 != 0 {
                let (ox, oy) = (r.velocity_x, r.velocity_y);
                let (wx, wy) = water_collision(r, input, r.velocity_x, r.velocity_y, fall_through, r.water_walk != 0)?;
                r.velocity_x = wx;
                r.velocity_y = wy;
                if ox != r.velocity_x || oy != r.velocity_y {
                    r.fall_start = (r.position_y / 16.0) as i32;
                }
            }
            r.position_x += r.velocity_x;
            r.position_y += r.velocity_y;
            finish(state, done())
        }
        PHASE_DRY_AFTER_TOUCHING => {
            let mut c = call(PLAYER_CALL_TRY_BOUNCING_BLOCKS);
            c.ints[1] = state.scratch[DRY_FALLING];
            yield_at(state, PHASE_DRY_AFTER_BOUNCING, c)
        }
        PHASE_DRY_AFTER_BOUNCING => yield_at(state, PHASE_DRY_AFTER_DETONATOR, call(PLAYER_CALL_TRY_LANDING_ON_DETONATOR)),
        PHASE_DRY_AFTER_DETONATOR => {
            sloping_collision(&mut state.record, &mut state.statics, input, fall_through, ignore_plats)?;
            step_conveyor_belt(&mut state.record, &mut state.statics, input)?;
            state.scratch_f[DRY_SUM_X] += state.record.velocity_x;
            state.scratch_f[DRY_SUM_Y] += state.record.velocity_y;
            dry_loop(state, input, fall_through, ignore_plats)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// One turn of DryCollision's `while (num > 0f)` loop up to `UpdateTouchingTiles()`, or the end of the entry.
fn dry_loop(state: &mut PlayerState, input: &PlayerWorldInput, fall_through: bool, ignore_plats: bool) -> Result<PlayerCommand, i32> {
    let mut num = state.scratch_f[DRY_NUM];
    if !(num > 0.0) {
        state.record.velocity_x = state.scratch_f[DRY_SUM_X];
        state.record.velocity_y = state.scratch_f[DRY_SUM_Y];
        return finish(state, done());
    }
    let val = state.scratch_f[DRY_VAL];
    let flag = state.scratch[DRY_FLAG] != 0;
    let f = state.facts;
    let mut num2 = num;
    if num2 > val {
        num2 = val;
    }
    num -= num2;
    state.scratch_f[DRY_NUM] = num;
    let r = &mut state.record;
    let mut v3 = (state.scratch_f[DRY_DIR_X] * num2, state.scratch_f[DRY_DIR_Y] * num2);
    r.velocity_x = v3.0;
    r.velocity_y = v3.1;
    slope_down_movement(r, &f, input)?;
    v3 = (r.velocity_x, r.velocity_y);
    let cart = f.mount(PLAYER_MOUNT_CART);
    if r.velocity_y == r.gravity && (!f.mount_active() || (!cart && f.mount_type != 48 && !flag)) {
        v3 = step_down_local(r, input, v3, r.water_walk != 0 || r.water_walk2 != 0)?;
    }
    if r.grav_dir == -1.0 {
        if (r.carpet_frame != -1 || r.velocity_y <= r.gravity) && r.control_up == 0 {
            v3 = step_up_local(r, input, v3, r.control_up != 0)?;
        }
    } else if flag || ((r.carpet_frame != -1 || r.velocity_y >= r.gravity) && r.control_down == 0 && !cart) {
        v3 = step_up_local(r, input, v3, r.control_up != 0)?;
    }
    let (mut v4x, mut v4y, up) = tile_collision_up(r, &mut state.statics, input, r.position_x, r.position_y, v3.0, v3.1, fall_through, ignore_plats)?;
    if up && r.grav_dir == 1.0 {
        r.jump = 0;
    }
    if r.water_walk != 0 || r.water_walk2 != 0 {
        let (ox, oy) = (r.velocity_x, r.velocity_y);
        (v4x, v4y) = water_collision(r, input, v4x, v4y, fall_through, r.water_walk != 0)?;
        // Pristine compares `velocity` with itself here (WaterCollision only changed vector4): never true.
        if ox != r.velocity_x || oy != r.velocity_y {
            r.fall_start = (r.position_y / 16.0) as i32;
        }
    }
    r.position_x += v4x;
    r.position_y += v4y;
    let mut falling = false;
    if v4y > r.gravity {
        falling = true;
    }
    if v4y < 0.0 - r.gravity {
        falling = true;
    }
    r.velocity_x = v4x;
    r.velocity_y = v4y;
    state.scratch[DRY_FALLING] = falling as i32;
    yield_at(state, PHASE_DRY_AFTER_TOUCHING, call(PLAYER_CALL_UPDATE_TOUCHING_TILES))
}

// ---------------------------------------------------------------------------------------------------------------------
// CheckDrowning.

/// `hasBreathingReed` (pristine 4120): holding item 186, unless the mount hides held items (MountID.Sets.DontHoldItems).
fn has_breathing_reed(f: &PlayerFacts) -> bool {
    if f.held_type == 186 {
        if f.mount_active() {
            return !matches!(f.mount_type, 55 | 56 | 61);
        }
        return true;
    }
    false
}

/// `breathCDMax` (pristine 3839).
fn breath_cd_max(r: &PlayerRecord, f: &PlayerFacts) -> i32 {
    let mut num = 7;
    if has_breathing_reed(f) && r.item_animation == 0 {
        num *= 2;
    }
    if r.acc_diving_helm != 0 {
        num *= 6;
    }
    num
}

fn check_drowning(state: &mut PlayerState, input: &PlayerWorldInput, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let f = state.facts;
            let r = &mut state.record;
            let mut flag = drown_collision(r, input)?;
            let head = f.armor_type[0];
            if head == 250 || head == 4275 {
                flag = true;
            }
            if has_breathing_reed(&f) && r.item_animation == 0 {
                let num = ((r.position_x + (r.width / 2) as f32 + (6 * r.direction) as f32) / 16.0) as i32;
                let mut num2 = 0;
                if r.grav_dir == -1.0 {
                    num2 = r.height;
                }
                let num3 = ((r.position_y + num2 as f32 - 44.0 * r.grav_dir) / 16.0) as i32;
                if reed_tile_open(num, num3)? == Some(true) {
                    flag = false;
                }
            }
            if r.gills != 0 {
                flag = input.has(PLAYER_WORLD_GET_GOOD) && !flag;
            }
            if r.shimmering != 0 {
                flag = false;
            }
            if f.mount_active() && f.mount_type == 4 {
                flag = false;
            }
            state.scratch[DROWN_FLAG] = flag as i32;
            if input.my_player == r.who_am_i {
                if r.acc_merman != 0 {
                    if flag {
                        r.merman = 1;
                    }
                    flag = false;
                    state.scratch[DROWN_FLAG] = 0;
                }
                if flag {
                    r.breath_cd += 1;
                    if r.breath_cd >= breath_cd_max(r, &f) {
                        r.breath_cd = 0;
                        r.breath -= 1;
                        if r.breath == 0 {
                            let mut c = PlayerCommand::new(PLAYER_CMD_SOUND);
                            c.ints[0] = 23;
                            c.ints[1] = -1;
                            c.ints[2] = -1;
                            c.ints[3] = 1;
                            c.floats[0] = 1.0;
                            c.floats[1] = 0.0;
                            return yield_at(state, PHASE_DROWN_AFTER_SOUND, c);
                        }
                        return drown_out_of_breath(state, rng);
                    }
                } else {
                    r.breath += 3;
                    if r.breath > r.breath_max {
                        r.breath = r.breath_max;
                    }
                    r.breath_cd = 0;
                }
            }
            drown_bubbles(state, rng)
        }
        PHASE_DROWN_AFTER_SOUND => drown_out_of_breath(state, rng),
        PHASE_DROWN_AFTER_SPECTATE => {
            let r = &mut state.record;
            if r.stat_life <= 0 {
                r.stat_life = 0;
                let mut c = call(PLAYER_CALL_KILL_ME_BY_OTHER);
                c.ints[1] = 1; // PlayerDeathReason.ByOther(1)
                c.ints[2] = 0; // hitDirection
                c.ints[3] = 0; // pvp
                let (lo, hi) = f64_to_ints(10.0);
                c.ints[4] = lo;
                c.ints[5] = hi;
                c.floats[0] = 10.0;
                return yield_at(state, PHASE_DROWN_AFTER_KILL, c);
            }
            drown_bubbles(state, rng)
        }
        PHASE_DROWN_AFTER_KILL => drown_bubbles(state, rng),
        PHASE_DROWN_AFTER_DUST => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `if (breath <= 0) { ... SetOrRequestSpectating(-1); ... }` of CheckDrowning.
fn drown_out_of_breath(state: &mut PlayerState, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    if r.breath <= 0 {
        r.life_regen_time = 0.0;
        r.breath = 0;
        r.stat_life -= 2;
        let mut c = service(SERVICE_SET_OR_REQUEST_SPECTATING);
        c.ints[1] = -1;
        return yield_at(state, PHASE_DROWN_AFTER_SPECTATE, c);
    }
    drown_bubbles(state, rng)
}

/// The bubble tail of CheckDrowning: `if (!flag || Main.rand.Next(20) != 0 || lavaWet || honeyWet) return;` then dust.
fn drown_bubbles(state: &mut PlayerState, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    if state.scratch[DROWN_FLAG] == 0 {
        return finish(state, done());
    }
    if rng.next_max(20).map_err(|_| PLAYER_ERR_RNG)? != 0 || state.record.lava_wet != 0 || state.record.honey_wet != 0 {
        return finish(state, done());
    }
    let mut c = presentation(PRES_DROWN_BUBBLE_DUST);
    c.ints[1] = has_breathing_reed(&state.facts) as i32;
    yield_at(state, PHASE_DROWN_AFTER_DUST, c)
}

// ---------------------------------------------------------------------------------------------------------------------
// TryToShimmerUnstuck, ShimmerUnstuck.

fn shimmer_unstuck_start(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    state.record.time_shimmering = 0;
    yield_at(state, PHASE_UNSTUCK_AFTER_FIND, service(SERVICE_FIND_SHIMMER_FREE_SPOT))
}

fn shimmer_unstuck_resume(state: &mut PlayerState, host: Option<&PlayerHostResult>, input: &PlayerWorldInput) -> Result<PlayerCommand, i32> {
    let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
    match state.phase {
        PHASE_UNSTUCK_AFTER_FIND => {
            if h.bool_value != 0 {
                let (sx, sy) = ({ h.floats }[0], { h.floats }[1]);
                state.record.velocity_x = 0.0;
                state.record.velocity_y = 0.0001;
                let mut c = service(SERVICE_TELEPORT);
                c.floats[0] = sx + 0.0;
                c.floats[1] = sy + -2.0;
                c.ints[1] = 12;
                return yield_at(state, PHASE_UNSTUCK_AFTER_TELEPORT, c);
            }
            let r = &state.record;
            let (wet, _, shimmer) = wet_collision(r.position_x, r.position_y, r.width, r.height, input)?;
            if wet && shimmer {
                return yield_at(state, PHASE_UNSTUCK_AFTER_START, service(SERVICE_START_UNSTUCK));
            }
            shimmer_unstuck_clear_buff(state)
        }
        PHASE_UNSTUCK_AFTER_TELEPORT => {
            state.record.shimmering = 0;
            state.record.shimmer_wet = 0;
            state.record.wet = 0;
            shimmer_unstuck_clear_buff(state)
        }
        PHASE_UNSTUCK_AFTER_START => shimmer_unstuck_clear_buff(state),
        PHASE_UNSTUCK_AFTER_CLEAR_BUFF => yield_at(state, PHASE_UNSTUCK_AFTER_PARTICLES, presentation(PRES_SHIMMER_UNSTUCK_PARTICLES)),
        PHASE_UNSTUCK_AFTER_PARTICLES => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn shimmer_unstuck_clear_buff(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let mut c = call(PLAYER_CALL_CLEAR_BUFF);
    c.ints[1] = 353;
    yield_at(state, PHASE_UNSTUCK_AFTER_CLEAR_BUFF, c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{resume, run_entry};

    fn input() -> PlayerWorldInput {
        PlayerWorldInput { max_tiles_x: 64, max_tiles_y: 128, bottom_world: 128.0 * 16.0, my_player: 255, ..PlayerWorldInput::default() }
    }

    /// A 64 x 128 grid with solid dirt (type 0) from row 40 down and every rule table the movement helpers check.
    fn floor_grid() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::player::tests_grid::grid_tiles(64, 128, |_, y| crate::player::tests_grid::solid_below(y, 40));
        let mut solid = [0u8; 1024];
        solid[0] = 1;
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), zero.as_ptr(), 1024), 0);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_closed_door_rules(zero.as_ptr(), 1024), 0);
        let (conveyor, ints) = ([0i8; 1024], [0i32; 1024]);
        assert_eq!(crate::tile_grid::trs_tile_grid_set_collision_completion_rules(conveyor.as_ptr(), zero.as_ptr(), zero.as_ptr(), zero.as_ptr(), ints.as_ptr(), zero.as_ptr(), 1024), 0);
        guard
    }

    fn standing() -> PlayerRecord {
        // Standing on the floor at tile row 40 (feet at y = 640).
        PlayerRecord { position_x: 400.0, position_y: 640.0 - 42.0, width: 20, height: 42, gravity: 0.4, grav_dir: 1.0, carpet_frame: -1, grappling: [-1; 20], ..PlayerRecord::default() }
    }

    fn args(i0: i32, i1: i32, f0: f32) -> PlayerCommand {
        let mut c = PlayerCommand::default();
        c.ints[0] = i0;
        c.ints[1] = i1;
        c.floats[0] = f0;
        c
    }

    #[test]
    fn every_entry_is_admitted() {
        for entry in PLAYER_ENTRY_WET_COLLISION..=PLAYER_ENTRY_SHIMMER_UNSTUCK {
            assert!(player_admitted(entry), "entry {entry}");
        }
    }

    #[test]
    fn mount_48_skips_the_slope_walk_and_clears_sloping() {
        // Mount 48 never touches the grid, so this runs without one.
        let r = PlayerRecord { sloping: 1, velocity_y: 3.0, ..PlayerRecord::default() };
        let f = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, mount_type: 48, ..PlayerFacts::default() };
        let (status, state, command) = run_entry(PLAYER_ENTRY_SLOPE_DOWN_MOVEMENT, PlayerCommand::default(), r, f, PlayerWorldInput::default());
        assert_eq!((status, { command.kind }, { state.record.sloping }, { state.record.velocity_y }), (0, PLAYER_CMD_DONE, 0, 3.0));
    }

    #[test]
    fn flat_ground_leaves_the_player_alone() {
        let _grid = floor_grid();
        let r = PlayerRecord { velocity_x: 1.0, ..standing() };
        let (status, state, _) = run_entry(PLAYER_ENTRY_SLOPE_DOWN_MOVEMENT, PlayerCommand::default(), r, PlayerFacts::default(), input());
        assert_eq!(status, 0);
        assert_eq!(({ state.record.position_x }, { state.record.position_y }, { state.record.sloping }), (400.0, 598.0, 0));
    }

    #[test]
    fn wet_collision_moves_at_the_given_speed_and_sinks_without_floating() {
        let _grid = floor_grid();
        let r = PlayerRecord { position_y: 500.0, velocity_x: 2.0, velocity_y: 1.0, ..standing() };
        let (status, state, command) = run_entry(PLAYER_ENTRY_WET_COLLISION, args(0, 0, 0.5), r, PlayerFacts::default(), input());
        assert_eq!((status, { command.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!(({ state.record.position_x }, { state.record.position_y }), (401.0, 500.5));
    }

    #[test]
    fn floating_out_of_water_rises_and_the_local_sitter_stands_up_first() {
        let _grid = floor_grid();
        let r = PlayerRecord { position_y: 400.0, velocity_y: 1.0, can_float_in_water: 1, who_am_i: 0, ..standing() };
        let (status, state, command) = run_entry(PLAYER_ENTRY_TRY_FLOATING_IN_FLUID, PlayerCommand::default(), r, PlayerFacts::default(), input());
        assert_eq!((status, { command.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!({ state.record.velocity_y }, 1.0f32 - 0.4);
        let f = PlayerFacts { helper_flags: PLAYER_HELPER_SITTING, ..PlayerFacts::default() };
        let local = PlayerWorldInput { my_player: 0, ..input() };
        let (status, state, command) = run_entry(PLAYER_ENTRY_TRY_FLOATING_IN_FLUID, PlayerCommand::default(), r, f, local);
        assert_eq!((status, { command.kind }, { command.ints }[0]), (0, PLAYER_CMD_SERVICE, SERVICE_SIT_UP));
        let (status, state, command) = resume(&state, PlayerHostResult { record: state.record, record_changed: 1, ..PlayerHostResult::default() });
        assert_eq!((status, { command.kind }, { state.record.velocity_y }), (0, PLAYER_CMD_DONE, 1.0f32 - 0.4));
    }

    #[test]
    fn dry_collision_short_and_long_paths() {
        let _grid = floor_grid();
        // Short: a plain tile-collided step.
        let r = PlayerRecord { position_y: 500.0, velocity_x: 3.0, velocity_y: 2.0, ..standing() };
        let (status, state, command) = run_entry(PLAYER_ENTRY_DRY_COLLISION, args(0, 0, 0.0), r, PlayerFacts::default(), input());
        assert_eq!((status, { command.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!(({ state.record.position_x }, { state.record.position_y }), (403.0, 502.0));
        // Long: 20 px/tick falls in two steps (16 + 4), each followed by the unit 12 CALLs.
        let r = PlayerRecord { position_y: 400.0, velocity_y: 20.0, ..standing() };
        let (status, mut state, mut command) = run_entry(PLAYER_ENTRY_DRY_COLLISION, args(0, 0, 0.0), r, PlayerFacts::default(), input());
        assert_eq!(status, 0);
        let mut calls = vec![];
        while command.kind == PLAYER_CMD_CALL {
            calls.push({ command.ints }[0]);
            let (s, next, c) = resume(&state, PlayerHostResult { record: state.record, record_changed: 1, ..PlayerHostResult::default() });
            assert_eq!(s, 0);
            state = next;
            command = c;
        }
        assert_eq!({ command.kind }, PLAYER_CMD_DONE);
        let round = [PLAYER_CALL_UPDATE_TOUCHING_TILES, PLAYER_CALL_TRY_BOUNCING_BLOCKS, PLAYER_CALL_TRY_LANDING_ON_DETONATOR];
        assert_eq!(calls, [round, round].concat());
        assert_eq!(({ state.record.position_y }, { state.record.velocity_y }), (420.0, 20.0));
    }

    #[test]
    fn check_drowning_remote_player_in_a_diving_helmet_only_draws() {
        let _grid = floor_grid();
        // Dry and remote: nothing happens and nothing is drawn.
        let (status, state, command) = run_entry(PLAYER_ENTRY_CHECK_DROWNING, PlayerCommand::default(), standing(), PlayerFacts::default(), input());
        assert_eq!((status, { command.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!(state.rng, PlayerRng::default());
        // Armor 250 drowns anywhere: one Next(20) draw, then dust or nothing.
        let mut f = PlayerFacts::default();
        f.armor_type[0] = 250;
        let (status, state, command) = run_entry(PLAYER_ENTRY_CHECK_DROWNING, PlayerCommand::default(), standing(), f, input());
        assert_eq!(status, 0);
        let mut managed = PlayerRng::default().to_rng().unwrap();
        let draw = managed.next_max(20).unwrap();
        assert_eq!(state.rng, PlayerRng::from_rng(&managed));
        if draw == 0 {
            assert_eq!(({ command.kind }, { command.ints }[0]), (PLAYER_CMD_PRESENTATION, PRES_DROWN_BUBBLE_DUST));
        } else {
            assert_eq!({ command.kind }, PLAYER_CMD_DONE);
        }
        assert_eq!({ state.record.breath_cd }, 0, "remote players keep their breath");
    }

    #[test]
    fn check_drowning_local_player_loses_breath_and_dies() {
        let _grid = floor_grid();
        let mut f = PlayerFacts::default();
        f.armor_type[0] = 250;
        let r = PlayerRecord { who_am_i: 0, breath: 1, breath_cd: 6, stat_life: 2, breath_max: 200, lava_wet: 1, ..standing() };
        let local = PlayerWorldInput { my_player: 0, ..input() };
        let (status, state, command) = run_entry(PLAYER_ENTRY_CHECK_DROWNING, PlayerCommand::default(), r, f, local);
        assert_eq!((status, { command.kind }, { command.ints }[0]), (0, PLAYER_CMD_SOUND, 23));
        let (status, state, command) = resume(&state, PlayerHostResult { record: state.record, record_changed: 1, ..PlayerHostResult::default() });
        assert_eq!((status, { command.kind }, { command.ints }[0]), (0, PLAYER_CMD_SERVICE, SERVICE_SET_OR_REQUEST_SPECTATING));
        assert_eq!(({ state.record.breath }, { state.record.stat_life }), (0, 0));
        let (status, state, command) = resume(&state, PlayerHostResult { record: state.record, record_changed: 1, ..PlayerHostResult::default() });
        assert_eq!((status, { command.kind }, { command.ints }[0]), (0, PLAYER_CMD_CALL, PLAYER_CALL_KILL_ME_BY_OTHER));
        assert_eq!(ints_to_f64({ command.ints }[4], { command.ints }[5]), 10.0);
        // In lava: the draw happens, the dust does not.
        let (status, _, command) = resume(&state, PlayerHostResult { record: state.record, record_changed: 1, ..PlayerHostResult::default() });
        assert_eq!((status, { command.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn shimmer_unstuck_without_a_spot_clears_the_buff_and_shows_particles() {
        let _grid = floor_grid();
        let r = PlayerRecord { time_shimmering: 3599, shimmering: 1, ..standing() };
        let (status, state, command) = run_entry(PLAYER_ENTRY_TRY_TO_SHIMMER_UNSTUCK, PlayerCommand::default(), r, PlayerFacts::default(), input());
        assert_eq!((status, { command.kind }, { command.ints }[0], { state.record.time_shimmering }), (0, PLAYER_CMD_SERVICE, SERVICE_FIND_SHIMMER_FREE_SPOT, 0));
        let host = |s: &PlayerState| PlayerHostResult { record: s.record, record_changed: 1, ..PlayerHostResult::default() };
        let (status, state, command) = resume(&state, host(&state));
        assert_eq!((status, { command.kind }, { command.ints }[0], { command.ints }[1]), (0, PLAYER_CMD_CALL, PLAYER_CALL_CLEAR_BUFF, 353));
        let (status, state, command) = resume(&state, host(&state));
        assert_eq!((status, { command.kind }, { command.ints }[0]), (0, PLAYER_CMD_PRESENTATION, PRES_SHIMMER_UNSTUCK_PARTICLES));
        let (status, _, command) = resume(&state, host(&state));
        assert_eq!((status, { command.kind }), (0, PLAYER_CMD_DONE));
        // A found spot teleports there (2 px up) and clears the shimmer state.
        let r = PlayerRecord { shimmering: 1, shimmer_wet: 1, wet: 1, ..standing() };
        let (_, state, _) = run_entry(PLAYER_ENTRY_SHIMMER_UNSTUCK, PlayerCommand::default(), r, PlayerFacts::default(), input());
        let mut h = host(&state);
        h.bool_value = 1;
        h.floats[0] = 100.0;
        h.floats[1] = 200.0;
        let (status, state, command) = resume(&state, h);
        assert_eq!((status, { command.ints }[0], { command.floats }[0], { command.floats }[1], { command.ints }[1]), (0, SERVICE_TELEPORT, 100.0, 198.0, 12));
        assert_eq!(({ state.record.velocity_x }, { state.record.velocity_y }), (0.0, 0.0001));
        let (_, state, command) = resume(&state, host(&state));
        assert_eq!(({ command.ints }[0], { state.record.shimmering }, { state.record.shimmer_wet }, { state.record.wet }), (PLAYER_CALL_CLEAR_BUFF, 0, 0, 0));
    }

    #[test]
    fn try_to_shimmer_unstuck_counts_down_out_of_shimmer() {
        let r = PlayerRecord { time_shimmering: 5, ..PlayerRecord::default() };
        let (status, state, command) = run_entry(PLAYER_ENTRY_TRY_TO_SHIMMER_UNSTUCK, PlayerCommand::default(), r, PlayerFacts::default(), input());
        assert_eq!((status, { command.kind }, { state.record.time_shimmering }), (0, PLAYER_CMD_DONE, 0));
        let r = PlayerRecord { time_shimmering: 1500, shimmering: 1, ..PlayerRecord::default() };
        let (status, state, command) = run_entry(PLAYER_ENTRY_TRY_TO_SHIMMER_UNSTUCK, PlayerCommand::default(), r, PlayerFacts::default(), input());
        assert_eq!((status, { command.ints }[0]), (0, SERVICE_PRESSING_ANY_INPUT));
        let (status, _, command) = resume(&state, PlayerHostResult { record: state.record, record_changed: 1, ..PlayerHostResult::default() });
        assert_eq!((status, { command.kind }), (0, PLAYER_CMD_DONE));
    }

    #[test]
    fn native_collision_records_the_collision_statics() {
        let _grid = floor_grid();
        // Landing: TileCollision stops the fall and writes Collision.down (and up = false) for the host to write back.
        let r = PlayerRecord { velocity_y: 2.0, ..standing() };
        let (status, state, command) = run_entry(PLAYER_ENTRY_DRY_COLLISION, args(0, 0, 0.0), r, PlayerFacts::default(), input());
        assert_eq!((status, { command.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!({ state.statics.collision } & (COLLISION_UP | COLLISION_DOWN), COLLISION_DOWN);
        // SlopeCollision writes all five: standing still on flat ground leaves them false.
        let mut s = PlayerStatics { collision: 0x1f, ..PlayerStatics::default() };
        let mut r = standing();
        sloping_collision(&mut r, &mut s, &input(), false, false).unwrap();
        assert_eq!({ s.collision } & 0x1f, 0);
    }

    #[test]
    fn sloping_collision_on_flat_ground_settles_stair_fall() {
        let _grid = floor_grid();
        let r = PlayerRecord { stair_fall: 1, ..standing() };
        let (status, state, _) = run_entry(PLAYER_ENTRY_SLOPING_COLLISION, args(0, 0, 0.0), r, PlayerFacts::default(), input());
        assert_eq!((status, { state.record.stair_fall }, { state.record.position_y }), (0, 0, 598.0));
    }
}
