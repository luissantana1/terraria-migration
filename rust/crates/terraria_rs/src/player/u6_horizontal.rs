//! ABI 32 unit 6 `horizontal`. **Ported and admitted** (all five entries).
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_HORIZONTAL_MOVEMENT (96): `HorizontalMovement()`
//! * entry PLAYER_ENTRY_CAN_BE_PUSHED_BY_WIND (97): `CanBePushedByWind() -> bool`
//! * entry PLAYER_ENTRY_TRY_USING_DIGGER_CART (98): `TryUsingDiggerCart()`
//! * entry PLAYER_ENTRY_MOW_THE_LAWN (99): `MowTheLawn()`
//! * entry PLAYER_ENTRY_MOW_GRASS_TILE (100): `MowGrassTile(Vector2 thePos)`
//!
//! Source: pristine Player.cs HorizontalMovement 19897-20324, CanBePushedByWind 19876-19895, TryUsingDiggerCart 20326-20347, MowTheLawn 20445-20499, MowGrassTile 20501-20532 (SpawnFastRunParticles 20349-20443 is presentation: CALL 144).
//!
//! Phases.
//! * HorizontalMovement: 0 start; 10 after the mount-43 hop sound (DONE); 1 after `HeldItem.useTurn`; 2 after
//!   `ChangeDir`; 3 after the track sparks / `SpawnFastRunParticles`; 4 after the ram `CollideWithNPCs`; 5 after the
//!   `TryUsingDiggerCart` CALL; 6 after the `MowTheLawn` CALL (DONE). A host command is only yielded when pristine would
//!   do something the host owns: `useTurn` is asked only while `itemAnimation != 0` (the `||` short-circuits),
//!   `ChangeDir` only when the direction changes (it returns at once otherwise), and the digger cart / lawn mower are
//!   CALLed (through their wrappers, so they run native) only when their own entry gates hold.
//!   `CanBePushedByWind` is evaluated inline (it has no host calls).
//! * CanBePushedByWind: one phase.
//! * TryUsingDiggerCart: 0 start; 1 after the first `RotatedRelativePoint`; 2 after the second; 3 after `TryDigging`.
//! * MowTheLawn: 0 start; 1 after the dust; 2 after `CollideWithNPCs`; 3 after the tile cut; 4 after the first
//!   `MowGrassTile` CALL; 5 after the second.
//! * MowGrassTile: 0 start; 1 after the tile query; 2 after the tile dust; 3 after the type write; 4 after the
//!   `SendTileSquare` (client only).
//!
//! Ids: presentation and service `player_unit_id(6, 0..=999)` = 206000..=206999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit6Horizontal.cs` (`PresentationUnit6` / `ServiceUnit6`).
//!
//! `MountID.Sets.IsRollerSkates` (57..=60) and `MountID.Sets.DontHoldItems` (55, 56, 61) are constant sets
//! (`Factory.CreateBoolSet` in pristine MountID.cs), written out here.

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED
        && matches!(
            entry,
            PLAYER_ENTRY_HORIZONTAL_MOVEMENT | PLAYER_ENTRY_CAN_BE_PUSHED_BY_WIND | PLAYER_ENTRY_TRY_USING_DIGGER_CART | PLAYER_ENTRY_MOW_THE_LAWN | PLAYER_ENTRY_MOW_GRASS_TILE
        )
}

// Presentation ids.
/// `SoundEngine.PlaySound(SoundID.Item168, Center)` (the mount-43 hop).
pub const P6_SOUND_MOUNT_HOP: i32 = player_unit_id(6, 0);
/// The track-rider block of HorizontalMovement (pristine 19986-20023 / 20043-20080): `PlaySound(Item55, ..)`,
/// `DelegateMethods.Minecart.rotation*` and the `Minecart.WheelSparks` branches with their `Main.rand` draws, all managed.
pub const P6_TRACK_SPARKS: i32 = player_unit_id(6, 1);
/// MowTheLawn's dust: `Dust.NewDustDirect(f0, f1 ..)` and its adjustments.
pub const P6_MOW_DUST: i32 = player_unit_id(6, 2);
/// MowGrassTile's tile dust: `KillTile_GetTileDustAmount(true, tile)` x `KillTile_MakeTileDust(i1, i2, tile)`.
pub const P6_MOW_GRASS_TILE_DUST: i32 = player_unit_id(6, 3);

// Service ids.
/// `HeldItem.useTurn` -> bool_value / int_value.
pub const S6_HELD_USE_TURN: i32 = player_unit_id(6, 500);
/// `ChangeDir(i1)` (composite arm rotations are not in the record).
pub const S6_CHANGE_DIR: i32 = player_unit_id(6, 501);
/// `CollideWithNPCs(new Rectangle(i1, i2, i3, i4), f0 damage, f1 knockback, i5 npcImmune, i6 playerImmune, i7 sourceItemId)`
/// -> int_value.
pub const S6_COLLIDE_WITH_NPCS: i32 = player_unit_id(6, 502);
/// `RotatedRelativePoint(new Vector2(f0, f1))` -> floats[0], floats[1].
pub const S6_ROTATED_RELATIVE_POINT: i32 = player_unit_id(6, 503);
/// `MinecartDiggerHelper.Instance.TryDigging(this, new Vector2(f0, f1), i1, i2)`.
pub const S6_TRY_DIGGING: i32 = player_unit_id(6, 504);
/// `ItemCheck_CutTiles(HeldItem, new Rectangle(i1..i4), ItemCheck_GetTileCutIgnoreList(HeldItem), cutExtraTiles: true)`.
pub const S6_CUT_TILES: i32 = player_unit_id(6, 505);
/// `Main.tile[i1, i2]`: int_value = its type when it is not null and `WorldGen.CanKillTile(i1, i2, MowingTheGrass)`,
/// else -1.
pub const S6_MOW_GRASS_QUERY: i32 = player_unit_id(6, 506);
/// `Main.tile[i1, i2].type = (ushort)i3`.
pub const S6_SET_TILE_TYPE: i32 = player_unit_id(6, 507);

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = rng;
    if let Some(h) = host {
        if h.status != 0 {
            return Err(PLAYER_ERR_BAD_HOST);
        }
    }
    match state.args.kind as i32 {
        PLAYER_ENTRY_HORIZONTAL_MOVEMENT => horizontal_movement(state, host, ctx),
        PLAYER_ENTRY_CAN_BE_PUSHED_BY_WIND => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            let v = can_be_pushed_by_wind(&state.record, &state.facts);
            finish(state, done_with(v as i32, 0.0))
        }
        PLAYER_ENTRY_TRY_USING_DIGGER_CART => try_using_digger_cart(state, host, ctx),
        PLAYER_ENTRY_MOW_THE_LAWN => mow_the_lawn(state, host, ctx),
        PLAYER_ENTRY_MOW_GRASS_TILE => mow_grass_tile(state, host, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `mount.Type` as managed code sees it (`_type` is -1 while the mount is inactive; the facts pack it only when active).
fn mount_type(f: &PlayerFacts) -> i32 {
    if f.mount_active() { f.mount_type } else { -1 }
}

/// C# `Math.Sign(float)` (NaN throws in C#: an error here, so the managed body runs and throws as pristine does).
fn sign_f32(v: f32) -> Result<i32, i32> {
    if v.is_nan() {
        Err(PLAYER_ERR_BAD_STATE)
    } else if v > 0.0 {
        Ok(1)
    } else if v < 0.0 {
        Ok(-1)
    } else {
        Ok(0)
    }
}

/// FNA `MathHelper.Clamp`.
fn clamp_f32(value: f32, min: f32, max: f32) -> f32 {
    let value = if value > max { max } else { value };
    if value < min { min } else { value }
}

/// `WorldGen.InWorld(x, y, 0)`.
fn in_world(input: &PlayerWorldInput, x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x < input.max_tiles_x && y < input.max_tiles_y
}

/// `Vector2.ToTileCoordinates()`.
fn to_tile_coordinates(x: f32, y: f32) -> (i32, i32) {
    ((x as i32) >> 4, (y as i32) >> 4)
}

fn expect_host<'a>(host: Option<&'a PlayerHostResult>) -> Result<&'a PlayerHostResult, i32> {
    host.ok_or(PLAYER_ERR_BAD_STATE)
}

/// `CanBePushedByWind()` (pristine 19876).
pub fn can_be_pushed_by_wind(r: &PlayerRecord, f: &PlayerFacts) -> bool {
    let flag = r.control_left != 0 || r.control_right != 0;
    // isLockedToATile: sitting.isSitting || sleeping.isSleeping
    if f.helper(PLAYER_HELPER_SITTING) || f.helper(PLAYER_HELPER_SLEEPING) {
        return false;
    }
    if f.mount_active() {
        let t = mount_type(f);
        if t >= 0 && (57..=60).contains(&t) {
            return false;
        }
        if (r.velocity_y == 0.0) & flag {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// HorizontalMovement (pristine 19897). Locals across yields: scratch_f[0] = num, scratch_f[1] = num2, scratch[0] = flag,
// scratch[1] = flag2, scratch[2] = num5, scratch[3] = fast run (CALL 144 was yielded: the dust CALL 864 follows).

const HM_NUM: usize = 0;
const HM_NUM2: usize = 1;
const HM_FLAG: usize = 0;
const HM_FLAG2: usize = 1;
const HM_NUM5: usize = 2;
const HM_FAST_RUN: usize = 3;

fn horizontal_movement(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => hm_start(state, ctx),
        (10, Some(_)) => finish(state, done()),
        (1, Some(h)) => {
            let use_turn = h.bool_value != 0;
            hm_dir(state, ctx, use_turn)
        }
        (2, Some(_)) => hm_move(state, ctx),
        (3, Some(_)) => {
            // Step 1d part 8: CALL 144 (the step sound and runSoundDelay) answered; its dust is the deferred CALL 864.
            if state.scratch[HM_FAST_RUN] != 0 {
                state.scratch[HM_FAST_RUN] = 0;
                yield_at(state, 7, call(PLAYER_CALL_FAST_RUN_DUST))
            } else {
                hm_post(state, ctx)
            }
        }
        (7, Some(_)) => hm_post(state, ctx),
        (4, Some(_)) => hm_digger(state, ctx),
        (5, Some(_)) => hm_mow(state, ctx),
        (6, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn hm_start(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let f = state.facts;
    let st = state.statics;
    let r = &mut state.record;
    if r.chilled != 0 && r.old_style_parkour != 0 {
        r.acc_run_speed = r.max_run_speed;
    }
    let flag = r.control_left != 0 || r.control_right != 0;
    let mut num = (r.acc_run_speed + r.max_run_speed) / 2.0;
    let mut num2 = 0.0f32;
    let mut flag2 = false;
    if flag && f.mount_active() && mount_type(&f) == 43 && r.velocity_y == 0.0 && r.control_jump == 0 {
        // The sound reads Center only; the record is written back before the command runs.
        let mut num3 = st.jump_speed * r.grav_dir * 0.5;
        if num3 < 2.0 {
            num3 = 2.0;
        }
        num3 += 0.01;
        r.velocity_y = 0.0 - num3;
        r.jump = st.jump_height;
        r.full_rotation = 0.0;
        return yield_at(state, 10, presentation(P6_SOUND_MOUNT_HOP));
    }
    if r.wind_pushed != 0 && can_be_pushed_by_wind(r, &f) {
        let wind = ctx.input.wind_speed_current;
        num2 = sign_f32(wind)? as f32 * 0.06;
        if wind.abs() > 0.5 {
            num2 *= 1.37;
        }
        if r.velocity_y != 0.0 {
            num2 *= 1.5;
        }
        if flag {
            num2 *= 0.8;
            let num4 = 0.072f32;
            num2 = clamp_f32(num2, 0.0 - num4, num4);
        }
        flag2 = true;
        if r.direction.signum() != sign_f32(num2)? {
            num -= num2.abs() * 40.0;
        }
    }
    if r.track_boost != 0.0 {
        r.velocity_x += r.track_boost;
        r.track_boost = 0.0;
        if r.velocity_x < 0.0 {
            if r.velocity_x < 0.0 - r.max_run_speed {
                r.velocity_x = 0.0 - r.max_run_speed;
            }
        } else if r.velocity_x > r.max_run_speed {
            r.velocity_x = r.max_run_speed;
        }
    }
    let num5 = r.control_right as i32 - r.control_left as i32;
    let item_animation = r.item_animation;
    state.scratch_f[HM_NUM] = num;
    state.scratch_f[HM_NUM2] = num2;
    state.scratch[HM_FLAG] = flag as i32;
    state.scratch[HM_FLAG2] = flag2 as i32;
    state.scratch[HM_NUM5] = num5;
    if num5 != 0 {
        if item_animation != 0 {
            // (itemAnimation == 0 || inventory[selectedItem].useTurn): the item is asked only when the first operand fails.
            return yield_at(state, 1, service(S6_HELD_USE_TURN));
        }
        return hm_dir(state, ctx, false);
    }
    hm_move(state, ctx)
}

fn hm_dir(state: &mut PlayerState, ctx: &PlayerContext, use_turn: bool) -> Result<PlayerCommand, i32> {
    let f = state.facts;
    let r = &state.record;
    let num5 = state.scratch[HM_NUM5];
    let allow_direction_change = !f.mount_active() || f.mount(PLAYER_MOUNT_ALLOW_DIRECTION_CHANGE);
    let mut flag3 = (r.item_animation == 0 || use_turn) && allow_direction_change && r.sand_storm == 0;
    if f.mount_active() && f.mount(PLAYER_MOUNT_CART) {
        flag3 &= sign_f32(r.velocity_x)? == num5;
    }
    if flag3 && num5 != r.direction {
        let mut c = service(S6_CHANGE_DIR);
        c.ints[1] = num5;
        return yield_at(state, 2, c);
    }
    hm_move(state, ctx)
}

fn hm_move(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let f = state.facts;
    let num = state.scratch_f[HM_NUM];
    let r = &mut state.record;
    let mount_active = f.mount_active();
    let cart = mount_active && f.mount(PLAYER_MOUNT_CART);
    let can_fly = f.mount(PLAYER_MOUNT_CAN_FLY);
    let track_rider = mount_active && f.mount(PLAYER_MOUNT_ANY_TRACK_RIDER);
    let left = r.control_left != 0;
    let right = r.control_right != 0;
    let on_wrong_ground = r.on_wrong_ground != 0;
    let mut pending: Option<PlayerCommand> = None;
    let mut fast_run = false;
    if left && r.velocity_x > 0.0 - r.max_run_speed {
        if !mount_active || !cart || r.velocity_y == 0.0 {
            if r.velocity_x > r.run_slowdown {
                r.velocity_x -= r.run_slowdown;
            }
            r.velocity_x -= r.run_acceleration;
        }
        if on_wrong_ground {
            if r.velocity_x < 0.0 - r.run_slowdown {
                r.velocity_x += r.run_slowdown;
            } else {
                r.velocity_x = 0.0;
            }
        }
        if track_rider && !on_wrong_ground && r.on_track != 0 && r.item_animation == 0 && r.velocity_y == 0.0 && r.velocity_x >= 0.0 {
            pending = Some(presentation(P6_TRACK_SPARKS));
        }
    } else if right && r.velocity_x < r.max_run_speed {
        if !mount_active || !cart || r.velocity_y == 0.0 {
            if r.velocity_x < 0.0 - r.run_slowdown {
                r.velocity_x += r.run_slowdown;
            }
            r.velocity_x += r.run_acceleration;
        }
        if on_wrong_ground {
            if r.velocity_x > r.run_slowdown {
                r.velocity_x -= r.run_slowdown;
            } else {
                r.velocity_x = 0.0;
            }
        }
        if track_rider && !on_wrong_ground && r.on_track != 0 && r.item_animation == 0 && r.velocity_y == 0.0 && r.velocity_x <= 0.0 {
            pending = Some(presentation(P6_TRACK_SPARKS));
        }
    } else if left && r.velocity_x > 0.0 - r.acc_run_speed && r.dash_delay >= 0 {
        if r.velocity_y == 0.0 || r.wings_logic > 0 || can_fly {
            if r.velocity_x > r.run_slowdown {
                r.velocity_x -= r.run_slowdown;
            }
            r.velocity_x -= r.run_acceleration * 0.2;
            if r.wings_logic > 0 {
                r.velocity_x -= r.run_acceleration * 0.2;
            }
        }
        if on_wrong_ground {
            // Pristine compares with +runSlowdown here (not -runSlowdown).
            if r.velocity_x < r.run_slowdown {
                r.velocity_x += r.run_slowdown;
            } else {
                r.velocity_x = 0.0;
            }
        }
        if r.velocity_x < 0.0 - num && r.velocity_y == 0.0 && !mount_active {
            pending = Some(call(PLAYER_CALL_SPAWN_FAST_RUN_PARTICLES));
            fast_run = true;
        }
    } else if right && r.velocity_x < r.acc_run_speed && r.dash_delay >= 0 {
        if r.velocity_y == 0.0 || r.wings_logic > 0 || can_fly {
            if r.velocity_x < 0.0 - r.run_slowdown {
                r.velocity_x += r.run_slowdown;
            }
            r.velocity_x += r.run_acceleration * 0.2;
            if r.wings_logic > 0 {
                r.velocity_x += r.run_acceleration * 0.2;
            }
        }
        if on_wrong_ground {
            if r.velocity_x > r.run_slowdown {
                r.velocity_x -= r.run_slowdown;
            } else {
                r.velocity_x = 0.0;
            }
        }
        if r.velocity_x > num && r.velocity_y == 0.0 && !mount_active {
            pending = Some(call(PLAYER_CALL_SPAWN_FAST_RUN_PARTICLES));
            fast_run = true;
        }
    } else if mount_active && cart && r.velocity_x.abs() >= 1.0 {
        if on_wrong_ground {
            if r.velocity_x > 0.0 {
                if r.velocity_x > r.run_slowdown {
                    r.velocity_x -= r.run_slowdown;
                } else {
                    r.velocity_x = 0.0;
                }
            } else if r.velocity_x < 0.0 {
                if r.velocity_x < 0.0 - r.run_slowdown {
                    r.velocity_x += r.run_slowdown;
                } else {
                    r.velocity_x = 0.0;
                }
            }
        }
        if r.velocity_x > r.max_run_speed {
            r.velocity_x = r.max_run_speed;
        }
        if r.velocity_x < 0.0 - r.max_run_speed {
            r.velocity_x = 0.0 - r.max_run_speed;
        }
    } else if r.velocity_y == 0.0 {
        if r.velocity_x > r.run_slowdown {
            r.velocity_x -= r.run_slowdown;
        } else if r.velocity_x < 0.0 - r.run_slowdown {
            r.velocity_x += r.run_slowdown;
        } else {
            r.velocity_x = 0.0;
        }
    } else if !(r.portal_physics_time > 0 && !mount_active) {
        // !PortalPhysicsEnabled
        if (r.velocity_x as f64) > (r.run_slowdown as f64) * 0.5 {
            r.velocity_x -= r.run_slowdown * 0.5;
        } else if (r.velocity_x as f64) < ((0.0 - r.run_slowdown) as f64) * 0.5 {
            r.velocity_x += r.run_slowdown * 0.5;
        } else {
            r.velocity_x = 0.0;
        }
    }
    state.scratch[HM_FAST_RUN] = fast_run as i32;
    match pending {
        Some(c) => yield_at(state, 3, c),
        None => hm_post(state, ctx),
    }
}

/// `getRect()` offset to the leading edge, 2 wide, inflated by (6, 12): the ram box of the dashing mounts.
fn ram_rect(r: &PlayerRecord) -> (i32, i32, i32, i32) {
    let (mut x, y, h) = (r.position_x as i32, r.position_y as i32, r.height);
    if r.direction == 1 {
        x += r.width - 1; // rect.Offset(width - 1, 0)
    }
    let w = 2; // rect.Width = 2
    // rect.Inflate(6, 12)
    (x - 6, y - 12, w + 12, h + 24)
}

fn collide_command(rect: (i32, i32, i32, i32), damage: f32, knockback: f32, npc_immune: i32, player_immune: i32, source_item: i32) -> PlayerCommand {
    let mut c = service(S6_COLLIDE_WITH_NPCS);
    c.ints[1] = rect.0;
    c.ints[2] = rect.1;
    c.ints[3] = rect.2;
    c.ints[4] = rect.3;
    c.ints[5] = npc_immune;
    c.ints[6] = player_immune;
    c.ints[7] = source_item;
    c.floats[0] = damage;
    c.floats[1] = knockback;
    c
}

fn hm_post(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let f = state.facts;
    let num2 = state.scratch_f[HM_NUM2];
    let flag2 = state.scratch[HM_FLAG2] != 0;
    let r = &mut state.record;
    if flag2 {
        if num2 < 0.0 && r.velocity_x > num2 {
            r.velocity_x += num2;
            if r.velocity_x < num2 {
                r.velocity_x = num2;
            }
        }
        if num2 > 0.0 && r.velocity_x < num2 {
            r.velocity_x += num2;
            if r.velocity_x > num2 {
                r.velocity_x = num2;
            }
        }
    }
    // The ram checks are exclusive by mount type, so at most one CollideWithNPCs runs.
    let t = mount_type(&f);
    let active = f.mount_active();
    let speed = r.velocity_x.abs();
    let flag4 = t == 40 || t == 41 || t == 42;
    let mut pending = None;
    if active && ((t == 10 || t == 47) | flag4) && speed > f.mount_dash_speed - f.mount_run_speed / 2.0 {
        let num6 = if flag4 { 30 } else { 60 };
        let damage = num6 as f32 * r.minion_damage;
        let knockback = if flag4 { 7.0 } else { 10.0 };
        pending = Some(collide_command(ram_rect(r), damage, knockback, 30, 6, 4787));
    }
    if pending.is_none() && active && t == 44 && speed > f.mount_dash_speed - f.mount_run_speed / 4.0 {
        pending = Some(collide_command(ram_rect(r), 100.0 * r.minion_damage, 12.0, 30, 6, 4792));
    }
    if pending.is_none() && active && t == 45 && speed > f.mount_dash_speed * 0.9 {
        pending = Some(collide_command(ram_rect(r), 120.0 * r.minion_damage, 12.0, 30, 6, 4793));
    }
    if pending.is_none() && active && t == 14 && speed > f.mount_run_speed / 2.0 {
        pending = Some(collide_command(ram_rect(r), 90.0 * r.minion_damage, 10.0, 30, 6, 3771));
    }
    if pending.is_none() && active && t == 17 && speed > f.mount_run_speed / 2.0 {
        pending = Some(collide_command(ram_rect(r), 40.0 * r.minion_damage, 10.0, 30, 12, 4264));
    }
    match pending {
        Some(c) => yield_at(state, 4, c),
        None => hm_digger(state, ctx),
    }
}

/// TryUsingDiggerCart's own gate (pristine 20328): the CALL is skipped when the entry would return at once.
fn digger_gate(r: &PlayerRecord, f: &PlayerFacts, input: &PlayerWorldInput) -> bool {
    r.who_am_i == input.my_player && f.mount_active() && mount_type(f) == 39 && r.velocity_y == 0.0
}

fn hm_digger(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    if digger_gate(&state.record, &state.facts, ctx.input) {
        return yield_at(state, 5, call(PLAYER_CALL_TRY_USING_DIGGER_CART));
    }
    hm_mow(state, ctx)
}

fn hm_mow(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    if state.facts.held_type == 4049 && state.record.who_am_i == ctx.input.my_player {
        return yield_at(state, 6, call(PLAYER_CALL_MOW_THE_LAWN));
    }
    finish(state, done())
}

// ---------------------------------------------------------------------------------------------------------------------
// TryUsingDiggerCart (pristine 20326). scratch_f[0..2] = trackWorldPosition.

fn try_using_digger_cart(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let num = 12i32;
    let num2 = 20i32;
    match state.phase {
        0 => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            if !digger_gate(&state.record, &state.facts, ctx.input) {
                return finish(state, done());
            }
            let r = &state.record;
            let (cx, cy) = r.center();
            let mut c = service(S6_ROTATED_RELATIVE_POINT);
            c.floats[0] = cx + (num * r.direction) as f32;
            c.floats[1] = cy + r.grav_dir * num2 as f32;
            yield_at(state, 1, c)
        }
        1 => {
            let h = expect_host(host)?;
            let gd = state.record.grav_dir;
            let floats = { h.floats };
            // + vector (0, gravDir * 10f)
            let (tx, ty) = (floats[0] + 0.0, floats[1] + gd * 10.0);
            state.scratch_f[0] = tx;
            state.scratch_f[1] = ty;
            // Framing.GetTileSafely(trackWorldPosition): position /= 16f (FNA: a reciprocal multiply), truncated.
            let (i, j) = (vector_div(tx, 16.0) as i32, vector_div(ty, 16.0) as i32);
            let (active, ty_tile) = if in_world(ctx.input, i, j) {
                crate::tile_grid::projectile_tile_active_type(i, j).map_err(|_| PLAYER_ERR_GRID)?
            } else {
                (false, 0)
            };
            if !active || ty_tile != 314 {
                let r = &state.record;
                let (cx, cy) = r.center();
                let mut c = service(S6_ROTATED_RELATIVE_POINT);
                c.floats[0] = cx + (num * r.direction) as f32 * 0.5;
                c.floats[1] = cy + r.grav_dir * num2 as f32;
                return yield_at(state, 2, c);
            }
            digger_dig(state)
        }
        2 => {
            let h = expect_host(host)?;
            let gd = state.record.grav_dir;
            let floats = { h.floats };
            state.scratch_f[0] = floats[0] + 0.0;
            state.scratch_f[1] = floats[1] + gd * 10.0;
            digger_dig(state)
        }
        3 => {
            expect_host(host)?;
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn digger_dig(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let r = &state.record;
    let dig_direction_y = r.control_down as i32 - r.control_up as i32;
    if r.control_up as i32 + r.control_down as i32 + r.control_left as i32 + r.control_right as i32 > 0 {
        let mut c = service(S6_TRY_DIGGING);
        c.floats[0] = state.scratch_f[0];
        c.floats[1] = state.scratch_f[1];
        c.ints[1] = r.direction;
        c.ints[2] = dig_direction_y;
        return yield_at(state, 3, c);
    }
    finish(state, done())
}

// ---------------------------------------------------------------------------------------------------------------------
// MowTheLawn (pristine 20445). scratch_f[0..2] = vector; scratch[0..4] = rectangle.

fn mow_the_lawn(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            let f = state.facts;
            let r = &state.record;
            if r.misc_counter % 2 != 0 || r.velocity_y != 0.0 || r.grappling_at(0) != -1 || r.item_animation < 1 {
                return finish(state, done());
            }
            let gd = r.grav_dir;
            let dir = r.direction;
            // MountedCenter + new Vector2(direction * 38, (BaseHeight / 2f + 4f) * gravDir)
            let base_height = (r.height - f.height_offset_boost()) as f32;
            let mcx = r.position_x + (r.width / 2) as f32;
            let mcy = r.position_y + base_height / 2.0 + f.height_offset_hitbox_center();
            let mut vx = mcx + (dir * 38) as f32;
            let mut vy = mcy + (base_height / 2.0 + 4.0) * gd;
            if f.mount_active() {
                let t = mount_type(&f);
                if t >= 0 && matches!(t, 55 | 56 | 61) {
                    return finish(state, done());
                }
                if t == 54 {
                    // new Vector2(4f, 0f) * Directions
                    vx += 4.0 * dir as f32;
                    vy += 0.0 * gd;
                }
            }
            let mut num = 1.0 - r.item_animation as f32 / r.item_animation_max as f32;
            num *= 2.0;
            num = if !(num < 1.0) { num - 1.0 } else { 1.0 - num };
            let (ax, ay) = (vx + (dir * -16) as f32, vy + gd * -4.0);
            let (bx, by) = (vx + (dir * -6) as f32, vy + gd * -4.0);
            state.scratch_f[0] = vx;
            state.scratch_f[1] = vy;
            let mut c = presentation(P6_MOW_DUST);
            c.floats[0] = ax + (bx - ax) * num;
            c.floats[1] = ay + (by - ay) * num;
            yield_at(state, 1, c)
        }
        1 => {
            expect_host(host)?;
            let (vx, vy) = (state.scratch_f[0], state.scratch_f[1]);
            // Utils.CenteredRectangle(vector, new Vector2(8f, 20f))
            let rect = ((vx - 8.0 / 2.0) as i32, (vy - 20.0 / 2.0) as i32, 8, 20);
            state.scratch[0] = rect.0;
            state.scratch[1] = rect.1;
            state.scratch[2] = rect.2;
            state.scratch[3] = rect.3;
            let r = &state.record;
            if r.velocity_x * r.direction as f32 > 0.0 || r.velocity_y * r.grav_dir > 0.0 {
                let my_rect = (rect.0, rect.1 + 2, rect.2, rect.3 - 4);
                return yield_at(state, 2, collide_command(my_rect, 8.0, 2.0, 12, 6, 4049));
            }
            mow_cut(state, ctx)
        }
        2 => {
            expect_host(host)?;
            mow_cut(state, ctx)
        }
        3 => {
            expect_host(host)?;
            let mut c = call(PLAYER_CALL_MOW_GRASS_TILE);
            c.floats[0] = state.scratch_f[0];
            c.floats[1] = state.scratch_f[1];
            yield_at(state, 4, c)
        }
        4 => {
            expect_host(host)?;
            let (vx, vy) = (state.scratch_f[0], state.scratch_f[1]);
            let (x, y) = to_tile_coordinates(vx, vy);
            // WorldGen.SolidTile(Framing.GetTileSafely(point)): out of the world or null is a fresh (non-solid) tile.
            let solid = if in_world(ctx.input, x, y) {
                let (present, _) = crate::tile_grid::projectile_tile_presence_wall(x, y).map_err(|_| PLAYER_ERR_GRID)?;
                present != 0 && crate::tile_grid::projectile_worldgen_solid_tile(x, y).map_err(|_| PLAYER_ERR_GRID)?
            } else {
                false
            };
            if !solid {
                let mut c = call(PLAYER_CALL_MOW_GRASS_TILE);
                c.floats[0] = vx + 0.0;
                c.floats[1] = vy + 16.0 * state.record.grav_dir;
                return yield_at(state, 5, c);
            }
            finish(state, done())
        }
        5 => {
            expect_host(host)?;
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn mow_cut(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    state.scratch[0] -= state.record.direction * 10;
    if state.record.who_am_i == ctx.input.my_player {
        let mut c = service(S6_CUT_TILES);
        c.ints[1] = state.scratch[0];
        c.ints[2] = state.scratch[1];
        c.ints[3] = state.scratch[2];
        c.ints[4] = state.scratch[3];
        return yield_at(state, 3, c);
    }
    finish(state, done())
}

// ---------------------------------------------------------------------------------------------------------------------
// MowGrassTile (pristine 20501). scratch[0..2] = point, scratch[2] = the new type.

fn mow_grass_tile(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            let floats = { state.args.floats };
            let (x, y) = to_tile_coordinates(floats[0], floats[1]);
            state.scratch[0] = x;
            state.scratch[1] = y;
            let mut c = service(S6_MOW_GRASS_QUERY);
            c.ints[1] = x;
            c.ints[2] = y;
            yield_at(state, 1, c)
        }
        1 => {
            let h = expect_host(host)?;
            let num = match h.int_value {
                2 => 477,
                109 => 492,
                _ => 0, // -1 (null tile or CanKillTile false) returns too
            };
            if num == 0 {
                return finish(state, done());
            }
            state.scratch[2] = num;
            let mut c = presentation(P6_MOW_GRASS_TILE_DUST);
            c.ints[1] = state.scratch[0];
            c.ints[2] = state.scratch[1];
            yield_at(state, 2, c)
        }
        2 => {
            expect_host(host)?;
            let mut c = service(S6_SET_TILE_TYPE);
            c.ints[1] = state.scratch[0];
            c.ints[2] = state.scratch[1];
            c.ints[3] = state.scratch[2];
            yield_at(state, 3, c)
        }
        3 => {
            expect_host(host)?;
            if ctx.input.net_mode == 1 {
                // NetMessage.SendTileSquare(-1, x, y): a 1x1 square.
                let mut c = PlayerCommand::new(PLAYER_CMD_TILE_OP);
                c.ints[0] = 2;
                c.ints[1] = state.scratch[0];
                c.ints[2] = state.scratch[1];
                c.ints[3] = 1;
                return yield_at(state, 4, c);
            }
            finish(state, done())
        }
        4 => {
            expect_host(host)?;
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::{resume, run_entry};

    fn hm(record: PlayerRecord, facts: PlayerFacts, input: PlayerWorldInput) -> (i32, Box<PlayerState>, PlayerCommand) {
        run_entry(PLAYER_ENTRY_HORIZONTAL_MOVEMENT, PlayerCommand::default(), record, facts, input)
    }

    fn base() -> PlayerRecord {
        PlayerRecord { direction: 1, grav_dir: 1.0, max_run_speed: 3.0, acc_run_speed: 6.0, run_acceleration: 0.08, run_slowdown: 0.2, who_am_i: 0, ..PlayerRecord::default() }
    }

    fn remote() -> PlayerWorldInput {
        PlayerWorldInput { my_player: 255, max_tiles_x: 100, max_tiles_y: 100, ..PlayerWorldInput::default() }
    }

    #[test]
    fn idle_on_ground_slows_down_and_finishes() {
        let r = PlayerRecord { velocity_x: 1.0, ..base() };
        let (status, s, c) = hm(r, PlayerFacts::default(), remote());
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!({ s.record.velocity_x }, 1.0f32 - 0.2f32);
        let r = PlayerRecord { velocity_x: 0.1, ..base() };
        let (_, s, _) = hm(r, PlayerFacts::default(), remote());
        assert_eq!({ s.record.velocity_x }, 0.0);
        // In the air: half the slowdown, compared in double.
        let r = PlayerRecord { velocity_x: 1.0, velocity_y: 1.0, ..base() };
        let (_, s, _) = hm(r, PlayerFacts::default(), remote());
        assert_eq!({ s.record.velocity_x }, 1.0f32 - 0.2f32 * 0.5f32);
    }

    #[test]
    fn running_accelerates_and_turning_asks_change_dir() {
        let r = PlayerRecord { control_right: 1, ..base() };
        let (status, s, c) = hm(r, PlayerFacts::default(), remote());
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!({ s.record.velocity_x }, 0.08);
        let r = PlayerRecord { control_left: 1, velocity_x: 1.0, ..base() };
        let (status, s, c) = hm(r, PlayerFacts::default(), remote());
        assert_eq!((status, { c.kind }, { c.ints }[0], { c.ints }[1]), (0, PLAYER_CMD_SERVICE, S6_CHANGE_DIR, -1));
        let mut changed = s.record;
        changed.direction = -1;
        let (status, s, c) = resume(&s, PlayerHostResult { record: changed, record_changed: 1, ..PlayerHostResult::default() });
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        assert_eq!({ s.record.velocity_x }, (1.0f32 - 0.2f32) - 0.08f32);
        // Mid-swing: the held item's useTurn is asked first.
        let r = PlayerRecord { control_left: 1, item_animation: 5, ..base() };
        let (_, s, c) = hm(r, PlayerFacts::default(), remote());
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_SERVICE, S6_HELD_USE_TURN));
        let (_, _, c) = resume(&s, PlayerHostResult { bool_value: 0, ..PlayerHostResult::default() });
        assert_eq!({ c.kind }, PLAYER_CMD_DONE, "no useTurn: no ChangeDir");
    }

    #[test]
    fn fast_run_calls_particles_and_wind_pushes() {
        let r = PlayerRecord { control_right: 1, velocity_x: 5.0, ..base() };
        let (_, s, c) = hm(r, PlayerFacts::default(), remote());
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_CALL, PLAYER_CALL_SPAWN_FAST_RUN_PARTICLES));
        assert_eq!({ s.record.velocity_x }, 5.0 + 0.08 * 0.2);
        let (_, s, c) = resume(&s, PlayerHostResult::default());
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_CALL, PLAYER_CALL_FAST_RUN_DUST), "the dust follows the step sound (1d part 8)");
        let (_, _, c) = resume(&s, PlayerHostResult::default());
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        let input = PlayerWorldInput { wind_speed_current: 0.8, ..remote() };
        let r = PlayerRecord { wind_pushed: 1, ..base() };
        let (_, s, _) = hm(r, PlayerFacts::default(), input);
        assert_eq!({ s.record.velocity_x }, 0.06f32 * 1.37f32);
        // Sitting: no push.
        let sitting = PlayerFacts { helper_flags: PLAYER_HELPER_SITTING, ..PlayerFacts::default() };
        let (_, s, _) = hm(r, sitting, input);
        assert_eq!({ s.record.velocity_x }, 0.0);
    }

    #[test]
    fn mount_hop_and_ram() {
        let facts = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, mount_type: 43, ..PlayerFacts::default() };
        let r = PlayerRecord { control_right: 1, ..base() };
        let (_, s, c) = hm(r, facts, remote());
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_PRESENTATION, P6_SOUND_MOUNT_HOP));
        assert_eq!({ s.record.velocity_y }, -(2.0f32 + 0.01f32));
        let ram = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, mount_type: 14, mount_run_speed: 4.0, ..PlayerFacts::default() };
        let r = PlayerRecord { velocity_x: 3.5, velocity_y: 1.0, minion_damage: 1.0, position_x: 100.0, position_y: 50.0, width: 20, height: 42, ..base() };
        let (_, _, c) = hm(r, ram, remote());
        let ints = { c.ints };
        assert_eq!((ints[0], ints[1], ints[2], ints[3], ints[4], ints[7]), (S6_COLLIDE_WITH_NPCS, 100 + 19 - 6, 50 - 12, 14, 66, 3771));
    }

    #[test]
    fn can_be_pushed_by_wind_entry() {
        let (status, _, c) = run_entry(PLAYER_ENTRY_CAN_BE_PUSHED_BY_WIND, PlayerCommand::default(), base(), PlayerFacts::default(), remote());
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_DONE, 1));
        let skates = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, mount_type: 58, ..PlayerFacts::default() };
        let (_, _, c) = run_entry(PLAYER_ENTRY_CAN_BE_PUSHED_BY_WIND, PlayerCommand::default(), base(), skates, remote());
        assert_eq!({ c.ints }[0], 0);
    }

    #[test]
    fn remote_player_skips_digger_and_mower() {
        let facts = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, mount_type: 39, ..PlayerFacts::default() };
        let (status, _, c) = run_entry(PLAYER_ENTRY_TRY_USING_DIGGER_CART, PlayerCommand::default(), base(), facts, remote());
        assert_eq!((status, { c.kind }), (0, PLAYER_CMD_DONE));
        let local = PlayerWorldInput { my_player: 0, ..remote() };
        let (_, _, c) = run_entry(PLAYER_ENTRY_TRY_USING_DIGGER_CART, PlayerCommand::default(), base(), facts, local);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_SERVICE, S6_ROTATED_RELATIVE_POINT));
        // The mower is CALLed only by its holder on the local client.
        let held = PlayerFacts { held_type: 4049, ..PlayerFacts::default() };
        let (_, _, c) = hm(base(), held, remote());
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        let (_, _, c) = hm(base(), held, local);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_CALL, PLAYER_CALL_MOW_THE_LAWN));
    }

    #[test]
    fn mow_the_lawn_flow() {
        let r = PlayerRecord { item_animation: 10, item_animation_max: 20, grappling: [-1; 20], position_x: 160.0, position_y: 160.0, width: 20, height: 42, ..base() };
        let (status, s, c) = run_entry(PLAYER_ENTRY_MOW_THE_LAWN, PlayerCommand::default(), r, PlayerFacts::default(), remote());
        assert_eq!((status, { c.kind }, { c.ints }[0]), (0, PLAYER_CMD_PRESENTATION, P6_MOW_DUST));
        assert_eq!(({ s.scratch_f }[0], { s.scratch_f }[1]), (160.0 + 10.0 + 38.0, 160.0 + 21.0 + 25.0));
        // Not moving: no collision; a remote player cuts nothing.
        let (_, _, c) = resume(&s, PlayerHostResult::default());
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        let busy = PlayerRecord { misc_counter: 1, ..r };
        let (_, _, c) = run_entry(PLAYER_ENTRY_MOW_THE_LAWN, PlayerCommand::default(), busy, PlayerFacts::default(), remote());
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }

    #[test]
    fn mow_grass_tile_flow() {
        let mut args = PlayerCommand::default();
        args.floats[0] = 33.0;
        args.floats[1] = 70.0;
        let client = PlayerWorldInput { net_mode: 1, ..remote() };
        let (_, s, c) = run_entry(PLAYER_ENTRY_MOW_GRASS_TILE, args, base(), PlayerFacts::default(), client);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2]), (PLAYER_CMD_SERVICE, S6_MOW_GRASS_QUERY, 2, 4));
        let (_, s2, c) = resume(&s, PlayerHostResult { int_value: 2, ..PlayerHostResult::default() });
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_PRESENTATION, P6_MOW_GRASS_TILE_DUST));
        let (_, s3, c) = resume(&s2, PlayerHostResult::default());
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[3]), (PLAYER_CMD_SERVICE, S6_SET_TILE_TYPE, 477));
        let (_, s4, c) = resume(&s3, PlayerHostResult::default());
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[3]), (PLAYER_CMD_TILE_OP, 2, 1));
        let (_, _, c) = resume(&s4, PlayerHostResult::default());
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        let (_, _, c) = resume(&s, PlayerHostResult { int_value: 1, ..PlayerHostResult::default() });
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }
}
