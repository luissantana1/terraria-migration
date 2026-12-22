//! ABI 32 unit 9 `wings`. **Ported and admitted**: all six entries.
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_WING_MOVEMENT (144): `WingMovement()` -- one phase, no host calls, no draws
//! * entry PLAYER_ENTRY_WING_AIR_LOGIC_TWEAKS (145): `WingAirLogicTweaks()` -- phase 0 CALL `GetWingStats(wingsLogic)`
//!   (PLAYER_CALL_GET_WING_STATS), phase 1 applies the stats and finishes
//! * entry PLAYER_ENTRY_CARPET_MOVEMENT (146): `CarpetMovement()` -- one phase, no host calls
//! * entry PLAYER_ENTRY_WALL_CLIMB_MOVEMENT (147): `WallClimbMovement()` -- phase 0 runs the logic and, when pristine
//!   makes the slide dust, yields presentation [`WINGS_PRESENT_WALL_DUST`]; phase 1 finishes
//! * entry PLAYER_ENTRY_WALLSLIDE_MOVEMENT (148): `WallslideMovement()` -- same shape as 147
//! * entry PLAYER_ENTRY_ROLLER_SKATE_MOVEMENT (149): `RollerSkateMovement()` -- phase 0; when the held item has no
//!   `createTile`, it asks `HeldItem.tileWand` ([`WINGS_SERVICE_HELD_TILE_WAND`]) and continues in phase 1
//!
//! Source: pristine Player.cs WingMovement 22201-22421, WingAirLogicTweaks 29558-29582, CarpetMovement 22020-22068,
//! WallClimbMovement 21783-21926, WallslideMovement 21928-22018, RollerSkateMovement 28760-28803.
//!
//! The slide dust is pristine's last action of its branch except for `sliding = true` (a plain field the dust does not
//! read), so the entries set every field first and then yield the dust: the record the host applies before the command
//! is the one pristine has when it spawns the dust, and `Dust.NewDust`'s draws happen in C# in pristine's order.
//!
//! Ids: presentation and service `player_unit_id(9, 0..=999)` = 209000..=209999; the C# host side is
//! `csharp/common/PortDiag/PlayerUnit9Wings.cs` (`PresentationUnit9` / `ServiceUnit9`).

use super::*;

/// Presentation: the wall-slide dust (pristine 21831-21848 and its copies): `Dust.NewDust(new Vector2(f0, f1), 8, 8,
/// 31)`, then `position.X -= 10` when i1 (slideDir < 0), `position.Y -= 12` when i2 (gravDir < 0), velocity *= 0.1,
/// scale *= 1.2, noGravity, the `cShoe` secondary shader, and scale *= 0.5 when i3 (the wall-climb mount).
pub const WINGS_PRESENT_WALL_DUST: i32 = player_unit_id(PLAYER_UNIT_WINGS, 0);
/// Service: int_value = `HeldItem.tileWand`.
pub const WINGS_SERVICE_HELD_TILE_WAND: i32 = player_unit_id(PLAYER_UNIT_WINGS, 1);

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission.
pub fn admits(entry: i32) -> bool {
    ADMITTED
        || matches!(
            entry,
            PLAYER_ENTRY_WING_MOVEMENT | PLAYER_ENTRY_WING_AIR_LOGIC_TWEAKS | PLAYER_ENTRY_CARPET_MOVEMENT | PLAYER_ENTRY_WALL_CLIMB_MOVEMENT | PLAYER_ENTRY_WALLSLIDE_MOVEMENT | PLAYER_ENTRY_ROLLER_SKATE_MOVEMENT
        )
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = rng;
    match state.args.kind as i32 {
        PLAYER_ENTRY_WING_MOVEMENT => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            let jump_speed = state.statics.jump_speed;
            wing_movement(&mut state.record, jump_speed);
            finish(state, done())
        }
        PLAYER_ENTRY_WING_AIR_LOGIC_TWEAKS => wing_air_logic_tweaks(state, host),
        PLAYER_ENTRY_CARPET_MOVEMENT => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            carpet_movement(&mut state.record, &state.facts);
            finish(state, done())
        }
        PLAYER_ENTRY_WALL_CLIMB_MOVEMENT | PLAYER_ENTRY_WALLSLIDE_MOVEMENT => wall_entry(state, host, ctx),
        PLAYER_ENTRY_ROLLER_SKATE_MOVEMENT => roller_skate_entry(state, host),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `TryingToHoverUp` (pristine 3908).
fn trying_to_hover_up(r: &PlayerRecord) -> bool {
    r.control_up != 0 || r.try_keeping_hovering_up != 0
}

/// `TryingToHoverDown` (pristine 3920).
fn trying_to_hover_down(r: &PlayerRecord) -> bool {
    r.control_down != 0 || r.try_keeping_hovering_down != 0
}

/// The strong hover-up block shared by wings 4 (step 0.2) and 44 / 45 (step 0.4), pristine 22205-22234.
fn hover_up(r: &mut PlayerRecord, step: f32, jump_speed: f32) {
    r.velocity_y -= step * r.grav_dir;
    if r.grav_dir == 1.0 {
        if r.velocity_y > 0.0 {
            r.velocity_y -= 1.0;
        } else if r.velocity_y > 0.0 - jump_speed {
            r.velocity_y -= 0.2;
        }
        if r.velocity_y < (0.0 - jump_speed) * 3.0 {
            r.velocity_y = (0.0 - jump_speed) * 3.0;
        }
    } else {
        if r.velocity_y < 0.0 {
            r.velocity_y += 1.0;
        } else if r.velocity_y < jump_speed {
            r.velocity_y += 0.2;
        }
        if r.velocity_y > jump_speed * 3.0 {
            r.velocity_y = jump_speed * 3.0;
        }
    }
}

/// `WingMovement()` (pristine 22201). `jumpSpeed` is the static `Player.jumpSpeed`.
pub fn wing_movement(r: &mut PlayerRecord, jump_speed: f32) {
    let wl = r.wings_logic;
    if wl == 4 && trying_to_hover_up(r) {
        hover_up(r, 0.2, jump_speed);
        r.wing_time -= 2.0;
    } else {
        let mut num: f32 = 0.1;
        let mut num2: f32 = 0.5;
        let mut num3: f32 = 1.5;
        let mut num4: f32 = 0.5;
        let mut num5: f32 = 0.1;
        if wl == 26 {
            num2 = 0.75;
            num5 = 0.15;
            num4 = 1.0;
            num3 = 2.5;
            num = 0.125;
        }
        if wl == 8 || wl == 11 || wl == 24 || wl == 27 || wl == 22 {
            num3 = 1.66;
        }
        if wl == 21 || wl == 12 || wl == 20 || wl == 23 {
            num3 = 1.805;
        }
        if wl == 37 {
            num2 = 0.75;
            num5 = 0.15;
            num4 = 1.0;
            num3 = 2.5;
            num = 0.125;
        }
        if wl == 44 {
            num2 = 0.85;
            num5 = 0.15;
            num4 = 1.0;
            num3 = 2.75;
            num = 0.125;
            if trying_to_hover_up(r) {
                hover_up(r, 0.4, jump_speed);
            }
            if trying_to_hover_down(r) && r.control_jump == 0 && r.velocity_y != 0.0 {
                r.velocity_y += 0.4;
            }
        }
        if wl == 45 {
            num2 = 0.95;
            num5 = 0.15;
            num4 = 1.0;
            num3 = 4.5;
            if trying_to_hover_up(r) {
                hover_up(r, 0.4, jump_speed);
            }
            if trying_to_hover_down(r) && r.control_jump == 0 && r.velocity_y != 0.0 {
                r.velocity_y += 0.4;
            }
        }
        if wl == 29 || wl == 32 {
            num2 = 0.85;
            num5 = 0.15;
            num4 = 1.0;
            num3 = 3.0;
            num = 0.135;
        }
        if wl == 30 || wl == 31 {
            num4 = 1.0;
            num3 = 2.45;
            if !trying_to_hover_down(r) {
                num = 0.15;
            }
        }
        r.velocity_y -= num * r.grav_dir;
        if r.grav_dir == 1.0 {
            if r.velocity_y > 0.0 {
                r.velocity_y -= num2;
            } else if r.velocity_y > (0.0 - jump_speed) * num4 {
                r.velocity_y -= num5;
            }
            if r.velocity_y < (0.0 - jump_speed) * num3 {
                r.velocity_y = (0.0 - jump_speed) * num3;
            }
        } else {
            if r.velocity_y < 0.0 {
                r.velocity_y += num2;
            } else if r.velocity_y < jump_speed * num4 {
                r.velocity_y += num5;
            }
            if r.velocity_y > jump_speed * num3 {
                r.velocity_y = jump_speed * num3;
            }
        }
        if (wl == 22 || wl == 28 || wl == 30 || wl == 31 || wl == 37 || wl == 45) && trying_to_hover_down(r) && r.control_left == 0 && r.control_right == 0 {
            r.wing_time -= 0.5;
        } else {
            r.wing_time -= 1.0;
        }
    }
    if r.empress_brooch != 0 && r.wing_time != 0.0 {
        r.wing_time = r.wing_time_max as f32;
    }
}

/// `WingAirLogicTweaks()` (pristine 29558): CALL `GetWingStats(wingsLogic)`, then apply.
fn wing_air_logic_tweaks(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            // Plan 72 10b-8 last stop: GetWingStats native (the table is `u63_small::get_wing_stats`; was CALL 134).
            let s = super::u63_small::get_wing_stats(state.record.wings_logic);
            let stats = WingStats { acc_run_speed_override: s.1, acc_run_acceleration_mult: s.2, has_down_hover_stats: s.3, down_hover_speed_override: s.4, down_hover_acceleration_mult: s.5 };
            apply_wing_stats(&mut state.record, &stats);
            state.phase = 2;
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// The `WingStats` fields WingAirLogicTweaks reads (`FlyTime` is not read).
pub struct WingStats {
    pub acc_run_speed_override: f32,
    pub acc_run_acceleration_mult: f32,
    pub has_down_hover_stats: bool,
    pub down_hover_speed_override: f32,
    pub down_hover_acceleration_mult: f32,
}

/// The body of `WingAirLogicTweaks()` after `GetWingStats` (pristine 29561-29581).
pub fn apply_wing_stats(r: &mut PlayerRecord, s: &WingStats) {
    let flag = trying_to_hover_down(r) && r.control_jump != 0 && r.wing_time > 0.0 && r.is_performing_jump_down_dash == 0;
    if s.has_down_hover_stats & flag {
        if s.down_hover_speed_override != -1.0 {
            r.acc_run_speed = s.down_hover_speed_override;
        }
        r.run_acceleration *= s.down_hover_acceleration_mult;
    } else {
        if s.acc_run_speed_override != -1.0 && s.acc_run_speed_override > r.acc_run_speed {
            r.acc_run_speed = s.acc_run_speed_override;
        }
        r.run_acceleration *= s.acc_run_acceleration_mult;
    }
    if r.wings_logic == 45 && r.time_since_last_dash_started as f32 >= 60.0 {
        r.run_slowdown *= 6.0;
    }
}

/// `CarpetMovement()` (pristine 22020).
pub fn carpet_movement(r: &mut PlayerRecord, f: &PlayerFacts) {
    let mut flag = false;
    if r.grappling_at(0) == -1
        && r.carpet != 0
        && r.can_jump_again_cloud == 0
        && r.can_jump_again_sandstorm == 0
        && r.can_jump_again_blizzard == 0
        && r.can_jump_again_fart == 0
        && r.can_jump_again_sail == 0
        && r.can_jump_again_unicorn == 0
        && r.can_jump_again_santank == 0
        && r.can_jump_again_wall_of_flesh_goat == 0
        && r.can_jump_again_basilisk == 0
        && r.jump == 0
        && r.velocity_y != 0.0
        && r.rocket_time == 0
        && r.wing_time == 0.0
        && !f.mount_active()
    {
        if r.control_jump != 0 && r.can_carpet != 0 {
            r.can_carpet = 0;
            r.carpet_time = 300;
        }
        if r.carpet_time > 0 && r.control_jump != 0 {
            r.fall_start = (r.position_y / 16.0) as i32;
            flag = true;
            r.carpet_time -= 1;
            let num = r.gravity;
            if r.grav_dir == 1.0 && r.velocity_y > 0.0 - num {
                r.velocity_y = 0.0 - (num + 1e-6);
            } else if r.grav_dir == -1.0 && r.velocity_y < num {
                r.velocity_y = num + 1e-6;
            }
            r.carpet_frame_counter += 1.0 + (r.velocity_x * 0.5).abs();
            if r.carpet_frame_counter > 8.0 {
                r.carpet_frame_counter = 0.0;
                r.carpet_frame += 1;
            }
            if r.carpet_frame < 0 {
                r.carpet_frame = 0;
            }
            if r.carpet_frame > 5 {
                r.carpet_frame = 0;
            }
        }
    }
    if !flag {
        r.carpet_frame = -1;
    } else {
        r.slow_fall = 0;
    }
}

/// The wall-slide dust a wall entry makes after its logic: (x, y, half scale).
type WallDust = Option<(f32, f32, bool)>;

/// The dust's spawn corner (pristine 21831): `position.X + (float)(width / 2) + (float)((width / 2 - 4) * slideDir)`,
/// `position.Y + (float)(height / 2) + (float)(height / 2 - 4) * gravDir`.
fn wall_dust_at(r: &PlayerRecord, half_scale: bool) -> WallDust {
    let (w, h, dir) = (r.width, r.height, r.slide_dir);
    let x = r.position_x + (w / 2) as f32 + ((w / 2 - 4).wrapping_mul(dir)) as f32;
    let y = r.position_y + (h / 2) as f32 + (h / 2 - 4) as f32 * r.grav_dir;
    Some((x, y, half_scale))
}

/// `WorldGen.SolidTile((Center + new Vector2(0f, velocity.Y).SafeNormalize(Vector2.Zero) * 10f).ToTileCoordinates())`.
fn solid_ahead_of_climb(r: &PlayerRecord) -> Result<bool, i32> {
    let vy = r.velocity_y;
    let (mut nx, mut ny) = (0.0f32, 0.0f32);
    if !(vy == 0.0 || vy.is_nan()) {
        // FNA Vector2.Normalize: 1f / (float)Math.Sqrt(x * x + y * y).
        let len_sq = 0.0f32 * 0.0f32 + vy * vy;
        let inv = 1.0f32 / ((len_sq as f64).sqrt() as f32);
        nx = 0.0 * inv;
        ny = vy * inv;
    }
    let (cx, cy) = r.center();
    let px = cx + nx * 10.0;
    let py = cy + ny * 10.0;
    crate::tile_grid::npc_worldgen_solid_tile((px / 16.0) as i32, (py / 16.0) as i32, false).map_err(|_| PLAYER_ERR_GRID)
}

fn worldgen_solid_tile(x: i32, y: i32) -> Result<bool, i32> {
    crate::tile_grid::npc_worldgen_solid_tile(x, y, false).map_err(|_| PLAYER_ERR_GRID)
}

/// The wall cell next to the player's feet (pristine 21795-21808): (x, y) in tiles, truncated.
fn wall_cell(r: &PlayerRecord) -> (i32, i32) {
    let mut num = r.position_x;
    if r.slide_dir == 1 {
        num += r.width as f32;
    }
    num += r.slide_dir as f32;
    let mut num2 = r.position_y + r.height as f32 + 1.0;
    if r.grav_dir < 0.0 {
        num2 = r.position_y - 1.0;
    }
    num /= 16.0;
    num2 /= 16.0;
    (num as i32, num2 as i32)
}

/// `gravity`, or the slow-fall hover share of it (pristine 21821-21825).
fn slide_hold(r: &PlayerRecord) -> f32 {
    let mut num3 = r.gravity;
    if r.slow_fall != 0 {
        num3 = if !trying_to_hover_up(r) { r.gravity / 3.0 * r.grav_dir } else { r.gravity / 10.0 * r.grav_dir };
    }
    num3
}

/// `WallClimbMovement()` (pristine 21783), without the dust: returns the dust to make.
pub fn wall_climb_movement(r: &mut PlayerRecord, f: &PlayerFacts) -> Result<WallDust, i32> {
    let flag = f.mount_active() && f.mount_type == 55;
    if !flag {
        return Ok(None);
    }
    r.sliding = 0;
    let (cl, cr, cu, cd) = (r.control_left != 0, r.control_right != 0, r.control_up != 0, r.control_down != 0);
    if r.slide_dir == 0 || ((!cl || r.slide_dir != -1) && (!cr || r.slide_dir != 1)) {
        return Ok(None);
    }
    let mut flag2 = false;
    let (x, y) = wall_cell(r);
    if worldgen_solid_tile(x, y)? {
        flag2 = true;
    }
    let g = r.grav_dir;
    let flag3 = (cd && g == -1.0) || (cu && g == 1.0);
    let flag4 = (cd && g == 1.0) || (cu && g == -1.0);
    let mut dust: WallDust = None;
    if r.spiked_boots >= 2 {
        if !flag2 || (!(flag3 | flag4) && (!(r.velocity_y > 0.0) || g != 1.0) && (!(r.velocity_y < r.gravity) || g != -1.0)) {
            return Ok(None);
        }
        let num3 = slide_hold(r);
        r.fall_start = (r.position_y / 16.0) as i32;
        if flag3 {
            r.velocity_y = -3.0 * g;
            if !flag || !solid_ahead_of_climb(r)? {
                dust = wall_dust_at(r, flag);
            }
        } else if flag4 {
            r.velocity_y = 4.0 * g;
            if !flag || !solid_ahead_of_climb(r)? {
                dust = wall_dust_at(r, flag);
            }
        } else if g == -1.0 {
            r.velocity_y = (0.0 - num3 + 1e-5) * g;
        } else {
            r.velocity_y = (0.0 - num3 + 1e-5) * g;
        }
        r.sliding = 1;
    } else {
        if !flag2 || (!(flag3 | flag4) && (!(r.velocity_y > 0.5) || g != 1.0) && (!(r.velocity_y < -0.5) || g != -1.0)) {
            return Ok(None);
        }
        r.fall_start = (r.position_y / 16.0) as i32;
        if cu {
            r.velocity_y = -2.0 * g;
        } else if cd {
            r.velocity_y = 4.0 * g;
        } else {
            r.velocity_y = 0.5 * g;
        }
        r.sliding = 1;
        if !flag || !solid_ahead_of_climb(r)? {
            dust = wall_dust_at(r, flag);
        }
    }
    Ok(dust)
}

/// `WallslideMovement()` (pristine 21928), without the dust: returns the dust to make.
pub fn wallslide_movement(r: &mut PlayerRecord, f: &PlayerFacts) -> Result<WallDust, i32> {
    r.sliding = 0;
    let (cl, cr) = (r.control_left != 0, r.control_right != 0);
    if r.slide_dir == 0 || r.spiked_boots <= 0 || f.mount_active() || ((!cl || r.slide_dir != -1) && (!cr || r.slide_dir != 1)) {
        return Ok(None);
    }
    let mut flag = false;
    let (x, y) = wall_cell(r);
    if worldgen_solid_tile(x, y)? && worldgen_solid_tile(x, y - 1)? {
        flag = true;
    }
    let g = r.grav_dir;
    let mut dust: WallDust = None;
    if r.spiked_boots >= 2 {
        if !flag || ((!(r.velocity_y > 0.0) || g != 1.0) && (!(r.velocity_y < r.gravity) || g != -1.0)) {
            return Ok(None);
        }
        let num3 = slide_hold(r);
        r.fall_start = (r.position_y / 16.0) as i32;
        if (r.control_down != 0 && g == 1.0) || (r.control_up != 0 && g == -1.0) {
            r.velocity_y = 4.0 * g;
            dust = wall_dust_at(r, false);
        } else if g == -1.0 {
            r.velocity_y = (0.0 - num3 + 1e-5) * g;
        } else {
            r.velocity_y = (0.0 - num3 + 1e-5) * g;
        }
        r.sliding = 1;
    } else if (flag && (r.velocity_y as f64) > 0.5 && g == 1.0) || ((r.velocity_y as f64) < -0.5 && g == -1.0) {
        r.fall_start = (r.position_y / 16.0) as i32;
        if r.control_down != 0 {
            r.velocity_y = 4.0 * g;
        } else {
            r.velocity_y = 0.5 * g;
        }
        r.sliding = 1;
        dust = wall_dust_at(r, false);
    }
    Ok(dust)
}

/// Entries 147 / 148: the logic in phase 0, the dust (if any) as one presentation, DONE in phase 1.
fn wall_entry(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let _ = ctx;
    match (state.phase, host) {
        (0, None) => {
            let dust = if state.args.kind as i32 == PLAYER_ENTRY_WALL_CLIMB_MOVEMENT {
                wall_climb_movement(&mut state.record, &state.facts)?
            } else {
                wallslide_movement(&mut state.record, &state.facts)?
            };
            match dust {
                None => {
                    state.phase = 2;
                    finish(state, done())
                }
                Some((x, y, half)) => {
                    let r = &state.record;
                    let mut c = presentation(WINGS_PRESENT_WALL_DUST);
                    c.floats[0] = x;
                    c.floats[1] = y;
                    c.ints[1] = (r.slide_dir < 0) as i32;
                    c.ints[2] = (r.grav_dir < 0.0) as i32;
                    c.ints[3] = half as i32;
                    yield_at(state, 1, c)
                }
            }
        }
        (1, Some(_)) => {
            state.phase = 2;
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `Utils.Clamp<float>` with `float.CompareTo` (NaN sorts below every number).
fn utils_clamp(value: f32, min: f32, max: f32) -> f32 {
    fn compare(a: f32, b: f32) -> i32 {
        if a < b {
            -1
        } else if a > b {
            1
        } else if a == b {
            0
        } else if a.is_nan() {
            if b.is_nan() { 0 } else { -1 }
        } else {
            1
        }
    }
    if compare(value, max) > 0 {
        return max;
    }
    if compare(value, min) < 0 {
        return min;
    }
    value
}

/// `MathHelper.Lerp` (FNA): `value1 + (value2 - value1) * amount`.
fn lerp(value1: f32, value2: f32, amount: f32) -> f32 {
    value1 + (value2 - value1) * amount
}

/// Entry 149: `RollerSkateMovement()` (pristine 28760). `HeldItem.tileWand` is a service, asked only when pristine reads
/// it (`createTile < 0`, the `||` short circuit).
fn roller_skate_entry(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let r = &state.record;
            let flag = r.grappling_at(0) >= 0;
            let idle = (r.control_right as i32) - (r.control_left as i32) == 0 && !flag;
            if idle && state.facts.held_create_tile < 0 {
                return yield_at(state, 1, service(WINGS_SERVICE_HELD_TILE_WAND));
            }
            // createTile >= 0 means the use time counts; when idle is false the value is unused.
            roller_skate_movement(&mut state.record, &state.facts, state.statics.original_run_speed, state.facts.held_create_tile >= 0)?;
            state.phase = 2;
            finish(state, done())
        }
        (1, Some(h)) => {
            let use_held = state.facts.held_create_tile >= 0 || h.int_value > 0;
            roller_skate_movement(&mut state.record, &state.facts, state.statics.original_run_speed, use_held)?;
            state.phase = 2;
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// The body of `RollerSkateMovement()`; `use_held_use_time` is `HeldItem.createTile >= 0 || HeldItem.tileWand > 0`.
/// `originalRunSpeed` is the static `Player.originalRunSpeed`.
pub fn roller_skate_movement(r: &mut PlayerRecord, f: &PlayerFacts, original_run_speed: f32, use_held_use_time: bool) -> Result<(), i32> {
    let flag = r.grappling_at(0) >= 0;
    if (r.control_right as i32) - (r.control_left as i32) == 0 && !flag {
        let amount: f32 = 0.3;
        let num: f32 = 1.5;
        let num2 = r.acc_run_speed - 1.0;
        let mut num3: i32 = 10;
        if use_held_use_time {
            num3 = f.held_use_time;
        }
        let num4 = (num3 as f32 * r.tile_speed) as i32;
        let num5: f32 = 16.0;
        let num6 = cs_max_f32(num, num5 / num4 as f32);
        let flag2 = r.velocity_y == 0.0 || r.velocity_x.abs() <= original_run_speed;
        if r.velocity_x.abs() < num {
            r.velocity_x = lerp(r.velocity_x, 0.0, amount);
            if r.velocity_x.abs() < 0.03 {
                r.velocity_x = 0.0;
            }
        } else if (r.velocity_x.abs() < num2) & flag2 {
            // Math.Sign(float) throws on NaN; NaN cannot reach here (the comparisons above are false for it).
            if r.velocity_x.is_nan() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            let sign = if r.velocity_x > 0.0 { 1.0 } else if r.velocity_x < 0.0 { -1.0 } else { 0.0 };
            let value = sign * num6;
            r.velocity_x = lerp(r.velocity_x, value, amount);
        }
    }
    if r.powerrun != 0 {
        r.max_run_speed *= 2.25;
        r.run_acceleration *= 1.0;
        r.run_slowdown *= 1.6;
    }
    let num7 = cs_max_f32(r.max_run_speed, r.acc_run_speed);
    r.run_slowdown = utils_clamp(r.velocity_x.abs() - num7, 0.0, r.run_slowdown);
    if r.velocity_y == 0.0 && r.on_track == 0 {
        r.full_rotation = 0.0;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{resume, run_entry};
    use crate::player::tests_grid::grid_tiles;

    fn start(entry: i32, r: PlayerRecord, f: PlayerFacts) -> (i32, Box<PlayerState>, PlayerCommand) {
        run_entry(entry, PlayerCommand::default(), r, f, PlayerWorldInput::default())
    }

    #[test]
    fn wings_climb_and_spend_flight_time() {
        // Default wings, falling: -0.1, then -0.5 (velocity > 0), time -1.
        let mut r = PlayerRecord { wings_logic: 1, grav_dir: 1.0, velocity_y: 2.0, wing_time: 50.0, ..PlayerRecord::default() };
        wing_movement(&mut r, 5.01);
        assert_eq!(({ r.velocity_y }, { r.wing_time }), ((2.0f32 - 0.1) - 0.5, 49.0));
        // Wings 4 hovering up: capped at -3 * jumpSpeed, time -2.
        let mut r = PlayerRecord { wings_logic: 4, grav_dir: 1.0, control_up: 1, velocity_y: -20.0, wing_time: 10.0, ..PlayerRecord::default() };
        wing_movement(&mut r, 5.0);
        assert_eq!(({ r.velocity_y }, { r.wing_time }), (-15.0, 8.0));
        // Hover-down wings with no horizontal input spend half; the empress brooch refills a non-zero time.
        let mut r = PlayerRecord { wings_logic: 22, grav_dir: 1.0, control_down: 1, wing_time: 10.0, ..PlayerRecord::default() };
        wing_movement(&mut r, 5.0);
        assert_eq!({ r.wing_time }, 9.5);
        let r = PlayerRecord { wings_logic: 1, grav_dir: -1.0, wing_time: 3.0, wing_time_max: 90, empress_brooch: 1, ..PlayerRecord::default() };
        let (status, s, c) = start(PLAYER_ENTRY_WING_MOVEMENT, r, PlayerFacts::default());
        assert_eq!((status, { c.kind }, { s.record.wing_time }), (0, PLAYER_CMD_DONE, 90.0));
    }

    #[test]
    fn wing_tweaks_call_get_wing_stats_then_apply() {
        let r = PlayerRecord { wings_logic: 45, acc_run_speed: 3.0, run_acceleration: 0.08, run_slowdown: 0.2, time_since_last_dash_started: 60, ..PlayerRecord::default() };
        let (status, s, c) = start(PLAYER_ENTRY_WING_AIR_LOGIC_TWEAKS, r, PlayerFacts::default());
        // GetWingStats(45) is native: (180, 8.0, 4.5, hover 16 / 16); the rest is the unchanged apply.
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        let _ = s;
        let w = super::super::u63_small::get_wing_stats(45);
        assert_eq!(w, (180, 8.0, 4.5, true, 16.0, 16.0));
        let w = super::super::u63_small::get_wing_stats(46);
        assert_eq!(w, (25, 3.0, 1.0, false, -1.0, 1.0));
        assert_eq!(super::super::u63_small::get_wing_stats(0).0, 0);
    }
    #[test]
    fn wing_stats_apply_the_table_values() {
        let r = PlayerRecord { wings_logic: 45, acc_run_speed: 3.0, run_acceleration: 0.08, run_slowdown: 0.2, time_since_last_dash_started: 60, ..PlayerRecord::default() };
        let (status, s, c) = start(PLAYER_ENTRY_WING_AIR_LOGIC_TWEAKS, r, PlayerFacts::default());
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        let _ = s;
        assert_eq!(({ s.record.acc_run_speed }, { s.record.run_acceleration }, { s.record.run_slowdown }), (8.0, 0.08 * 4.5, 0.2f32 * 6.0));
    }

    #[test]
    fn carpet_holds_the_fall_and_animates() {
        let r = PlayerRecord { carpet: 1, can_carpet: 1, control_jump: 1, velocity_y: 2.0, velocity_x: 4.0, gravity: 0.4, grav_dir: 1.0, position_y: 320.0, grappling: [-1; 20], slow_fall: 1, ..PlayerRecord::default() };
        let (status, s, _) = start(PLAYER_ENTRY_CARPET_MOVEMENT, r, PlayerFacts::default());
        let r = s.record;
        assert_eq!(status, 0);
        assert_eq!(({ r.carpet_time }, { r.can_carpet }, { r.velocity_y }, { r.fall_start }, { r.carpet_frame_counter }, { r.slow_fall }), (299, 0, -(0.4f32 + 1e-6), 20, 3.0, 0));
        // Not on a carpet: the frame resets.
        let (_, s, _) = start(PLAYER_ENTRY_CARPET_MOVEMENT, PlayerRecord { carpet: 0, carpet_frame: 3, ..r }, PlayerFacts::default());
        assert_eq!({ s.record.carpet_frame }, -1);
    }

    #[test]
    fn roller_skates_brake_and_ask_for_the_tile_wand_only_when_needed() {
        let r = PlayerRecord { grappling: [-1; 20], velocity_x: 1.0, acc_run_speed: 6.0, max_run_speed: 3.0, run_slowdown: 0.2, tile_speed: 1.0, ..PlayerRecord::default() };
        let f = PlayerFacts { held_create_tile: -1, held_use_time: 20, ..PlayerFacts::default() };
        let (status, s, c) = start(PLAYER_ENTRY_ROLLER_SKATE_MOVEMENT, r, f);
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_SERVICE, WINGS_SERVICE_HELD_TILE_WAND));
        let (status, s, c) = resume(&s, PlayerHostResult { record: s.record, record_changed: 1, int_value: 0, ..PlayerHostResult::default() });
        assert_eq!((status, { c.kind }, { s.record.velocity_x }), (0, PLAYER_CMD_DONE, 1.0 + (0.0 - 1.0) * 0.3));
        assert_eq!({ s.record.run_slowdown }, 0.0);
        // Pressing a direction: no service, straight to DONE.
        let (status, _, c) = start(PLAYER_ENTRY_ROLLER_SKATE_MOVEMENT, PlayerRecord { control_right: 1, ..r }, f);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!(utils_clamp(f32::NAN, 0.0, 1.0), 0.0);
    }

    #[test]
    fn wall_slides_need_the_grid_and_make_one_dust() {
        // A wall column at x = 3 (tiles), floor nowhere; the player hugs it from the left.
        let _g = grid_tiles(16, 16, |x, y| crate::player::tests_grid::solid_below(y, if x == 3 { 0 } else { 99 }));
        let input = PlayerWorldInput { max_tiles_x: 16, max_tiles_y: 16, ..PlayerWorldInput::default() };
        let r = PlayerRecord { position_x: 27.0, position_y: 16.0, width: 20, height: 42, slide_dir: 1, control_right: 1, spiked_boots: 1, grav_dir: 1.0, velocity_y: 2.0, gravity: 0.4, ..PlayerRecord::default() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_WALLSLIDE_MOVEMENT, PlayerCommand::default(), r, PlayerFacts::default(), input);
        // The grid has no solid rules for type 0, so SolidTile is false: no slide, DONE.
        assert_eq!((status, { c.kind }, { s.record.sliding }), (0, PLAYER_CMD_DONE, 0));
        // No mount: WallClimb returns at once.
        let (status, _, c) = run_entry(PLAYER_ENTRY_WALL_CLIMB_MOVEMENT, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // Make type 0 solid: the slide holds at 0.5, then one dust presentation, then DONE.
        let mut solid = [0u8; 1024];
        solid[0] = 1;
        let zero = [0u8; 1024];
        assert_eq!(crate::tile_grid::trs_tile_grid_set_solid_rules(solid.as_ptr(), zero.as_ptr(), 1024), 0);
        let (status, s, c) = run_entry(PLAYER_ENTRY_WALLSLIDE_MOVEMENT, PlayerCommand::default(), r, PlayerFacts::default(), input);
        assert_eq!((status, { c.kind }, { c.ints }[0], { s.record.sliding }, { s.record.velocity_y }, { s.record.fall_start }), (0, PLAYER_CMD_PRESENTATION, WINGS_PRESENT_WALL_DUST, 1, 0.5, 1));
        let (status, _, c) = resume(&s, PlayerHostResult { record: s.record, record_changed: 1, ..PlayerHostResult::default() });
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        // The wall-climb mount (55) without spiked boots: climbing up at -2, dust only when the cell ahead is open.
        let mount = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, mount_type: 55, ..PlayerFacts::default() };
        let climb = PlayerRecord { spiked_boots: 0, control_up: 1, ..r };
        let (status, s, c) = run_entry(PLAYER_ENTRY_WALL_CLIMB_MOVEMENT, PlayerCommand::default(), climb, mount, input);
        assert_eq!((status, { c.kind }, { s.record.velocity_y }, { s.record.sliding }, { c.ints }[3]), (0, PLAYER_CMD_PRESENTATION, -2.0, 1, 1));
    }

    #[test]
    fn wall_dust_corner_and_presentation_args() {
        let r = PlayerRecord { position_x: 100.0, position_y: 50.0, width: 20, height: 42, slide_dir: -1, grav_dir: -1.0, ..PlayerRecord::default() };
        assert_eq!(wall_dust_at(&r, true), Some((100.0 + 10.0 - 6.0, 50.0 + 21.0 + 17.0 * -1.0, true)));
    }
}
