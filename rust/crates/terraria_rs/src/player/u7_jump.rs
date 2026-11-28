//! ABI 32 unit 7 `jump`. **Every entry is ported and admitted** (112 JumpMovement; 113-115 since N32-003).
//!
//! Entries (player.rs):
//! * entry PLAYER_ENTRY_JUMP_MOVEMENT (112): `JumpMovement()` -- ported (multi-phase, below)
//! * entry PLAYER_ENTRY_UPDATE_JUMP_HEIGHT (113): `UpdateJumpHeight()` -- ported
//! * entry PLAYER_ENTRY_REFRESH_DOUBLE_JUMPS (114): `RefreshDoubleJumps()` -- ported
//! * entry PLAYER_ENTRY_CANCEL_JUMP_VISUALS (115): `CancelAllJumpVisualEffects(bool includeDownDash)` -- ported
//!
//! Source: pristine Player.cs JumpMovement 20689-21205 (GiveImmuneTimeForCollisionAttack 20652 is a helper here;
//! DoubleJumpVisuals 22070-22199 is presentation: CALL 105, not called from here), UpdateJumpHeight 19712-19767,
//! RefreshDoubleJumps 23051-23090, CancelAllJumpVisualEffects 36999-37014.
//!
//! UpdateJumpHeight writes the statics `jumpHeight` / `jumpSpeed` (`state.statics`, written back by the host) and reads
//! the mount's `JumpHeight(velocity.X)` / `JumpSpeed(velocity.X)` from the facts and `portableStoolInfo.IsInUse` from
//! the helper bits.
//!
//! # JumpMovement phases
//!
//! * 0: start. The three stomp scans (slime mount, Dead Cells down dash, mount 17) run in order; each block's condition
//!   is read when the block starts, as in pristine. An NPC passes the native pre-filter when its peer row is active,
//!   not `dontTakeDamage`, not friendly and its rect intersects the player's foot rect (pure, so it may run before the
//!   remaining checks); the host then answers [`SERVICE_STOMP_CHECK`] (the full pristine filter, `immune[whoAmI]`,
//!   `CanNPCBeHitByPlayerOrPlayerProjectile` and `noTileCollide`), and `Collision.CanHit` runs on the native grid.
//!   `scratch[0]` = block, `scratch[1]` = NPC index, `scratch[2]` = hit direction.
//! * 1: answer of the stomp check: a hit yields CALL 135 (`ApplyDamageToNPC`, only when `whoAmI == Main.myPlayer`) and
//!   then [`SERVICE_SET_NPC_IMMUNE`]; a miss resumes the scan at the next NPC.
//! * 2: after `ApplyDamageToNPC`: yield [`SERVICE_SET_NPC_IMMUNE`].
//! * 3: after the immune write: `velocity.Y = -10` (slime only), `GiveImmuneTimeForCollisionAttack`, next block.
//! * 4: after the mount-43 jump sound ([`PRES_POGO_SOUND`]): the ground jump goes on.
//! * 5: after [`SERVICE_STOOL_JUMP`]: the slide kick and the end.
//! * 6: after a double-jump visual ([`PRES_JUMP_SANDSTORM`]..[`PRES_JUMP_CLOUD`]): the end.
//!
//! No native draws: every `Main.rand` draw of JumpMovement is inside the dust/gore visuals, which run in C# in pristine
//! order (the presentation runs after the native state the visual reads: flags, velocity, `jump`).
//!
//! Ids (`player_unit_id(7, n)`; the C# host side is `csharp/common/PortDiag/PlayerUnit7Jump.cs`):
//! * service 207000 [`SERVICE_STOMP_CHECK`]: i1 = npc -> bool_value = `active && !dontTakeDamage && !friendly &&
//!   immune[whoAmI] == 0 && CanNPCBeHitByPlayerOrPlayerProjectile(npc)`, int_value = `noTileCollide`;
//! * service 207001 [`SERVICE_SET_NPC_IMMUNE`]: `Main.npc[i1].immune[whoAmI] = i2`;
//! * service 207002 [`SERVICE_STOOL_JUMP`]: `portableStoolInfo.IsInUse = false` and, for the local player, the
//!   `StoolJump` camera modifier (the native side already moved `position.Y` up by `HeightBoost`);
//! * presentations 207100..=207108: the double-jump sound plus dust/gore of sandstorm, blizzard, sail, fart, unicorn,
//!   wall-of-flesh goat, basilisk, santank and cloud (pristine verbatim, `Main.rand` draws included);
//! * presentation 207109 [`PRES_POGO_SOUND`]: `SoundEngine.PlaySound(SoundID.Item168, Center)`.
//!
//! CALLs: 135 `ApplyDamageToNPC`.

use super::*;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission.
pub fn admits(entry: i32) -> bool {
    ADMITTED || matches!(entry, PLAYER_ENTRY_JUMP_MOVEMENT | PLAYER_ENTRY_UPDATE_JUMP_HEIGHT | PLAYER_ENTRY_REFRESH_DOUBLE_JUMPS | PLAYER_ENTRY_CANCEL_JUMP_VISUALS)
}

pub const SERVICE_STOMP_CHECK: i32 = player_unit_id(7, 0);
pub const SERVICE_SET_NPC_IMMUNE: i32 = player_unit_id(7, 1);
pub const SERVICE_STOOL_JUMP: i32 = player_unit_id(7, 2);
pub const PRES_JUMP_SANDSTORM: i32 = player_unit_id(7, 100);
pub const PRES_JUMP_BLIZZARD: i32 = player_unit_id(7, 101);
pub const PRES_JUMP_SAIL: i32 = player_unit_id(7, 102);
pub const PRES_JUMP_FART: i32 = player_unit_id(7, 103);
pub const PRES_JUMP_UNICORN: i32 = player_unit_id(7, 104);
pub const PRES_JUMP_GOAT: i32 = player_unit_id(7, 105);
pub const PRES_JUMP_BASILISK: i32 = player_unit_id(7, 106);
pub const PRES_JUMP_SANTANK: i32 = player_unit_id(7, 107);
pub const PRES_JUMP_CLOUD: i32 = player_unit_id(7, 108);
pub const PRES_POGO_SOUND: i32 = player_unit_id(7, 109);

const PH_START: u16 = 0;
const PH_STOMP_CHECK: u16 = 1;
const PH_STOMP_DAMAGE: u16 = 2;
const PH_STOMP_IMMUNE: u16 = 3;
const PH_POGO_SOUND: u16 = 4;
const PH_STOOL: u16 = 5;
const PH_VISUAL: u16 = 6;

/// `MountID.Sets.Cart` (pristine ID/MountID.cs 23).
const MOUNT_CART_SET: [i32; 27] = [6, 13, 11, 15, 16, 18, 19, 20, 21, 22, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 38, 39, 51, 53];

fn mount_sets_cart(t: i32) -> bool {
    MOUNT_CART_SET.contains(&t)
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = rng;
    if state.args.kind as i32 == PLAYER_ENTRY_JUMP_MOVEMENT {
        return jump_movement(state, host, ctx);
    }
    if host.is_some() {
        return Err(PLAYER_ERR_BAD_STATE); // the small entries never yield
    }
    match state.args.kind as i32 {
        PLAYER_ENTRY_UPDATE_JUMP_HEIGHT => {
            update_jump_height(&mut state.record, &mut state.statics, &state.facts);
            finish(state, done())
        }
        PLAYER_ENTRY_REFRESH_DOUBLE_JUMPS => {
            refresh_double_jumps(&mut state.record);
            finish(state, done())
        }
        PLAYER_ENTRY_CANCEL_JUMP_VISUALS => {
            let include_down_dash = { state.args.ints }[0] != 0;
            cancel_all_jump_visual_effects(&mut state.record, include_down_dash);
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// JumpMovement (pristine 20689-21205).

/// Stomp blocks: 0 slime mount, 1 Dead Cells down dash, 2 mount 17.
const STOMP_BLOCKS: i32 = 3;

fn host_ok(host: Option<&PlayerHostResult>) -> Result<&PlayerHostResult, i32> {
    match host {
        Some(h) if h.status == 0 => Ok(h),
        _ => Err(PLAYER_ERR_BAD_HOST),
    }
}

pub fn jump_movement(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.phase {
        PH_START => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            stomp_scan(state, ctx, 0, 0, true)
        }
        PH_STOMP_CHECK => {
            let h = host_ok(host)?;
            let (block, npc) = (state.scratch[0], state.scratch[1]);
            let n = *ctx.npc(npc).ok_or(PLAYER_ERR_TABLE)?;
            let r = &state.record;
            let hit = h.bool_value != 0 && (h.int_value != 0 || crate::npc::can_hit_points(r.position_x, r.position_y, r.width, r.height, n.position_x, n.position_y, n.width, n.height).map_err(|_| PLAYER_ERR_GRID)?);
            if !hit {
                return stomp_scan(state, ctx, block, npc + 1, false);
            }
            // The hit: damage (block 2 does not scale with minionDamage), direction from the velocity.
            let damage = if block == 2 { 40f32 } else { 40f32 * r.minion_damage };
            let mut dir = r.direction;
            if r.velocity_x < 0.0 {
                dir = -1;
            }
            if r.velocity_x > 0.0 {
                dir = 1;
            }
            state.scratch[2] = dir;
            if r.who_am_i == ctx.input.my_player {
                let mut c = call(PLAYER_CALL_APPLY_DAMAGE_TO_NPC);
                c.ints[1] = npc;
                c.ints[2] = damage as i32;
                c.ints[3] = dir;
                c.ints[4] = 0;
                c.ints[5] = [2430, 5465, 4264][block.clamp(0, 2) as usize];
                c.floats[0] = 5.0;
                return yield_at(state, PH_STOMP_DAMAGE, c);
            }
            set_npc_immune(state, block, npc)
        }
        PH_STOMP_DAMAGE => {
            host_ok(host)?;
            let (block, npc) = (state.scratch[0], state.scratch[1]);
            set_npc_immune(state, block, npc)
        }
        PH_STOMP_IMMUNE => {
            host_ok(host)?;
            let block = state.scratch[0];
            if block == 0 {
                state.record.velocity_y = -10.0;
            }
            give_immune_time_for_collision_attack(&mut state.record, if block == 2 { 12 } else { 6 });
            stomp_scan(state, ctx, block + 1, 0, true)
        }
        PH_POGO_SOUND => {
            host_ok(host)?;
            ground_jump_after_sound(state)
        }
        PH_STOOL => {
            host_ok(host)?;
            ground_jump_after_stool(state)
        }
        PH_VISUAL => {
            host_ok(host)?;
            state.record.release_jump = 0;
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn set_npc_immune(state: &mut PlayerState, block: i32, npc: i32) -> Result<PlayerCommand, i32> {
    let mut c = service(SERVICE_SET_NPC_IMMUNE);
    c.ints[1] = npc;
    c.ints[2] = if block == 2 { 12 } else { 10 };
    yield_at(state, PH_STOMP_IMMUNE, c)
}

fn stomp_block_applies(r: &PlayerRecord, f: &PlayerFacts, block: i32) -> bool {
    match block {
        0 => f.mount_active() && f.mount(PLAYER_MOUNT_SLIME) && r.wet_slime == 0 && r.velocity_y > 0.0,
        1 => r.is_performing_jump_down_dash != 0 && r.velocity_y > 0.0,
        2 => f.mount_active() && f.mount_type == 17 && r.velocity_y > 0.0,
        _ => false,
    }
}

/// XNA `Rectangle.Intersects` on (x, y, w, h).
fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0 + a.2 && a.0 < b.0 + b.2 && b.1 < a.1 + a.3 && a.1 < b.1 + b.3
}

/// `getRect()` offset by (0, height - 1), height 2, inflated by (12, 6).
fn foot_rect(r: &PlayerRecord) -> (i32, i32, i32, i32) {
    let (x, y) = (r.position_x as i32, r.position_y as i32);
    (x - 12, y + (r.height - 1) - 6, r.width + 24, 2 + 12)
}

/// Run the stomp blocks from `block`, NPC `from`; `fresh` = the block starts here (its condition is read now).
fn stomp_scan(state: &mut PlayerState, ctx: &PlayerContext, mut block: i32, mut from: i32, mut fresh: bool) -> Result<PlayerCommand, i32> {
    while block < STOMP_BLOCKS {
        if !fresh || stomp_block_applies(&state.record, &state.facts, block) {
            let rect = foot_rect(&state.record);
            for i in from.max(0)..NPC_SLOTS as i32 {
                let Some(n) = ctx.npc(i) else { break };
                if n.active == 0 || n.dont_take_damage != 0 || n.friendly != 0 {
                    continue;
                }
                if !intersects(rect, (n.position_x as i32, n.position_y as i32, n.width, n.height)) {
                    continue;
                }
                state.scratch[0] = block;
                state.scratch[1] = i;
                let mut c = service(SERVICE_STOMP_CHECK);
                c.ints[1] = i;
                return yield_at(state, PH_STOMP_CHECK, c);
            }
        }
        block += 1;
        from = 0;
        fresh = true;
    }
    jump_control(state)
}

/// `GiveImmuneTimeForCollisionAttack(time)` (pristine 20652).
pub fn give_immune_time_for_collision_attack(r: &mut PlayerRecord, time: i32) {
    if r.time_since_last_immune_get <= 20 {
        r.immune_strikes += 1;
    } else {
        r.immune_strikes = 1;
    }
    r.time_since_last_immune_get = 0;
    if r.immune_strikes < 3 && (r.immune == 0 || r.immune_time <= time) {
        r.immune = 1;
        r.immune_no_blink = 1;
        r.immune_time = time;
    }
}

/// The `controlJump` part (pristine 20785-21204), up to the first host command.
fn jump_control(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let f = state.facts;
    let st = state.statics;
    let r = &mut state.record;
    if r.control_jump == 0 {
        r.jump = 0;
        r.release_jump = 1;
        r.rocket_release = 1;
        return finish(state, done());
    }
    if r.sliding != 0 {
        r.auto_jump = 0;
    }
    let mut flag = false;
    let flag2 = r.wet != 0 && r.acc_flipper != 0;
    let flag3 = !f.mount_active() || !f.mount(PLAYER_MOUNT_CART);
    if f.mount_active() && f.mount(PLAYER_MOUNT_SLIME) && r.wet_slime > 0 {
        r.wet_slime = 0;
        flag = true;
    }
    if f.mount_active() && f.mount_type == 43 && r.release_jump != 0 && r.velocity_y != 0.0 {
        r.is_performing_pogostick_tricks = 1;
    }
    let sliding = r.sliding != 0;
    if r.jump > 0 {
        if r.velocity_y == 0.0 {
            r.jump = 0;
        } else {
            r.velocity_y = (0f32 - st.jump_speed) * r.grav_dir;
            if r.merman != 0 && (!f.mount_active() || !f.mount(PLAYER_MOUNT_CART)) {
                if r.swim_time <= 10 {
                    r.swim_time = 30;
                }
            } else {
                r.jump -= 1;
            }
        }
        r.release_jump = 0;
        return finish(state, done());
    }
    let down_dash_ready = r.has_dead_cells_down_dash != 0 && r.control_down != 0 && r.velocity_y != 0.0 && r.is_performing_jump_down_dash == 0 && !f.mount_active();
    let can = (sliding || r.velocity_y == 0.0)
        | flag
        || r.can_jump_again_cloud != 0
        || r.can_jump_again_sandstorm != 0
        || r.can_jump_again_blizzard != 0
        || r.can_jump_again_fart != 0
        || r.can_jump_again_sail != 0
        || r.can_jump_again_unicorn != 0
        || r.can_jump_again_santank != 0
        || r.can_jump_again_wall_of_flesh_goat != 0
        || r.can_jump_again_basilisk != 0
        || (flag2 & flag3)
        || down_dash_ready;
    let trigger = r.release_jump != 0 || (r.auto_jump != 0 && (r.velocity_y == 0.0 || sliding));
    if !(can && trigger) {
        r.release_jump = 0;
        return finish(state, done());
    }
    if f.mount_active() && mount_sets_cart(f.mount_type) {
        r.position_y -= 0.001;
    }
    if sliding || r.velocity_y == 0.0 {
        r.just_jumped = 1;
    }
    let mut flag4 = false;
    if r.wet != 0 && r.acc_flipper != 0 {
        if r.swim_time == 0 {
            r.swim_time = 30;
        }
        flag4 = true;
    }
    // 0 none (cloud), 5 sandstorm, 6 blizzard, 7 fart, 8 sail, 9 unicorn, 10 santank, 11 goat, 12 basilisk, 13 down dash.
    let mut kind = 0;
    if !flag2 && !flag {
        if r.can_jump_again_basilisk != 0 {
            kind = 12;
            r.can_jump_again_basilisk = 0;
        } else if r.can_jump_again_wall_of_flesh_goat != 0 {
            kind = 11;
            r.can_jump_again_wall_of_flesh_goat = 0;
        } else if r.can_jump_again_santank != 0 {
            kind = 10;
            r.can_jump_again_santank = 0;
        } else if r.can_jump_again_unicorn != 0 {
            kind = 9;
            r.can_jump_again_unicorn = 0;
        } else if r.has_dead_cells_down_dash != 0 && r.control_down != 0 && r.is_performing_jump_down_dash == 0 && r.velocity_y != 0.0 && !f.mount_active() {
            kind = 13;
        } else if r.can_jump_again_sandstorm != 0 {
            kind = 5;
            r.can_jump_again_sandstorm = 0;
        } else if r.can_jump_again_blizzard != 0 {
            kind = 6;
            r.can_jump_again_blizzard = 0;
        } else if r.can_jump_again_fart != 0 {
            r.can_jump_again_fart = 0;
            kind = 7;
        } else if r.can_jump_again_sail != 0 {
            r.can_jump_again_sail = 0;
            kind = 8;
        } else {
            r.can_jump_again_cloud = 0;
        }
    }
    r.can_rocket = 0;
    r.rocket_release = 0;
    if r.on_track == 0 {
        r.full_rotation = 0.0;
    }
    if r.velocity_y == 0.0 || r.sliding != 0 || (r.auto_jump != 0 && r.just_jumped != 0) {
        refresh_double_jumps(r);
    }
    r.is_performing_jump_down_dash = (kind == 13) as u8;
    let jump_speed = (0f32 - st.jump_speed) * r.grav_dir;
    let jh = st.jump_height;
    if ((r.velocity_y == 0.0) | flag4 || r.sliding != 0) | flag {
        if f.mount_active() && f.mount_type == 43 {
            return yield_at(state, PH_POGO_SOUND, presentation(PRES_POGO_SOUND));
        }
        return ground_jump_after_sound(state);
    }
    let pres = match kind {
        13 => {
            r.velocity_y = 16.0 * r.grav_dir;
            r.release_jump = 0;
            return finish(state, done());
        }
        5 => {
            r.is_performing_jump_sandstorm = 1;
            r.jump = jh * 3;
            PRES_JUMP_SANDSTORM
        }
        6 => {
            r.is_performing_jump_blizzard = 1;
            r.jump = (jh as f64 * 1.5) as i32;
            PRES_JUMP_BLIZZARD
        }
        8 => {
            r.is_performing_jump_sail = 1;
            r.jump = (jh as f64 * 1.25) as i32;
            PRES_JUMP_SAIL
        }
        7 => {
            r.is_performing_jump_fart = 1;
            r.jump = jh * 2;
            PRES_JUMP_FART
        }
        9 => {
            r.is_performing_jump_unicorn = 1;
            r.jump = jh * 2;
            PRES_JUMP_UNICORN
        }
        11 => {
            r.is_performing_jump_wall_of_flesh_goat = 1;
            r.jump = jh * 2;
            PRES_JUMP_GOAT
        }
        12 => {
            r.is_performing_jump_basilisk = 1;
            r.jump = (jh as f64 * 0.75) as i32;
            PRES_JUMP_BASILISK
        }
        10 => {
            r.is_performing_jump_santank = 1;
            r.jump = jh * 2;
            PRES_JUMP_SANTANK
        }
        _ => {
            r.is_performing_jump_cloud = 1;
            r.jump = (jh as f64 * 0.75) as i32;
            PRES_JUMP_CLOUD
        }
    };
    // Every double jump sets the velocity the same way; the visual (sound first, then dust/gore) reads it.
    r.velocity_y = jump_speed;
    yield_at(state, PH_VISUAL, presentation(pres))
}

/// The ground jump after the optional mount-43 sound: velocity, `jump`, then the portable stool.
fn ground_jump_after_sound(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let (f, st) = (state.facts, state.statics);
    let r = &mut state.record;
    r.velocity_y = (0f32 - st.jump_speed) * r.grav_dir;
    r.jump = st.jump_height;
    if f.helper(PLAYER_HELPER_STOOL_IN_USE) {
        // The host clears IsInUse and adds the local camera modifier (it reads Center after this move).
        r.position_y -= f.stool_height_boost as f32;
        return yield_at(state, PH_STOOL, service(SERVICE_STOOL_JUMP));
    }
    ground_jump_after_stool(state)
}

fn ground_jump_after_stool(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let r = &mut state.record;
    if r.sliding != 0 {
        r.velocity_x = (3 * -r.slide_dir) as f32;
    }
    r.release_jump = 0;
    finish(state, done())
}

/// `UpdateJumpHeight()` (pristine 19712). `jumpHeight` / `jumpSpeed` are statics of `Player` (pristine 2495-2497).
pub fn update_jump_height(r: &mut PlayerRecord, st: &mut PlayerStatics, f: &PlayerFacts) {
    if r.jump_boost != 0 {
        st.jump_height = st.jump_height.max(20);
        st.jump_speed = cs_max_f32(st.jump_speed, 6.51);
    }
    if r.empress_brooch != 0 {
        r.jump_speed_boost += 1.8;
    }
    if r.frog_leg_jump_boost != 0 {
        r.jump_speed_boost += 2.4;
        r.extra_fall += 15;
    }
    if r.moon_lord_legs != 0 {
        r.jump_speed_boost += 1.8;
        r.extra_fall += 10;
        st.jump_height += 1;
    }
    if r.were_wolf != 0 {
        st.jump_height += 2;
        st.jump_speed += 0.2;
    }
    if f.helper(PLAYER_HELPER_STOOL_IN_USE) {
        st.jump_height += 5;
    }
    st.jump_speed += r.jump_speed_boost;
    if f.mount_active() {
        if f.mount(PLAYER_MOUNT_STATS_ADDITIVE) {
            st.jump_height += f.mount_jump_height;
            st.jump_speed += f.mount_jump_speed;
        } else {
            st.jump_height = f.mount_jump_height;
            st.jump_speed = f.mount_jump_speed;
        }
    }
    if r.sticky != 0 {
        st.jump_height /= 10;
        st.jump_speed /= 5.0;
    }
    if r.dazed != 0 {
        st.jump_height /= 5;
        st.jump_speed /= 2.0;
    }
}

/// `RefreshDoubleJumps()` (pristine 23051).
pub fn refresh_double_jumps(r: &mut PlayerRecord) {
    r.is_performing_jump_down_dash = 0;
    if r.has_jump_option_cloud != 0 {
        r.can_jump_again_cloud = 1;
    }
    if r.has_jump_option_sandstorm != 0 {
        r.can_jump_again_sandstorm = 1;
    }
    if r.has_jump_option_blizzard != 0 {
        r.can_jump_again_blizzard = 1;
    }
    if r.has_jump_option_fart != 0 {
        r.can_jump_again_fart = 1;
    }
    if r.has_jump_option_sail != 0 {
        r.can_jump_again_sail = 1;
    }
    if r.has_jump_option_unicorn != 0 {
        r.can_jump_again_unicorn = 1;
    }
    if r.has_jump_option_santank != 0 {
        r.can_jump_again_santank = 1;
    }
    if r.has_jump_option_wall_of_flesh_goat != 0 {
        r.can_jump_again_wall_of_flesh_goat = 1;
    }
    if r.has_jump_option_basilisk != 0 {
        r.can_jump_again_basilisk = 1;
    }
}

/// `CancelAllJumpVisualEffects(includeDownDash)` (pristine 36999). Pristine leaves the goat and basilisk flags alone.
pub fn cancel_all_jump_visual_effects(r: &mut PlayerRecord, include_down_dash: bool) {
    if include_down_dash {
        r.is_performing_jump_down_dash = 0;
    }
    r.is_performing_jump_cloud = 0;
    r.is_performing_jump_sandstorm = 0;
    r.is_performing_jump_blizzard = 0;
    r.is_performing_jump_fart = 0;
    r.is_performing_jump_sail = 0;
    r.is_performing_jump_unicorn = 0;
    r.is_performing_jump_santank = 0;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(entry: i32, args: PlayerCommand, record: PlayerRecord, facts: PlayerFacts) -> PlayerRecord {
        let (status, state, command) = crate::player::tests::run_entry(entry, args, record, facts, PlayerWorldInput::default());
        assert_eq!((status, { command.kind }), (0, PLAYER_CMD_DONE), "entry {entry}");
        state.record
    }

    fn jump(record: PlayerRecord, statics: PlayerStatics, facts: PlayerFacts) -> (PlayerRecord, PlayerStatics) {
        let mut r = record;
        let mut st = statics;
        update_jump_height(&mut r, &mut st, &facts);
        (r, st)
    }

    #[test]
    fn jump_height_stacks_boosts_then_mount_then_debuffs() {
        let st = PlayerStatics { jump_height: 15, jump_speed: 5.01, ..PlayerStatics::default() };
        let base = PlayerRecord { jump_boost: 1, frog_leg_jump_boost: 1, were_wolf: 1, ..PlayerRecord::default() };
        let (r, s) = jump(base, st, PlayerFacts::default());
        // jumpBoost: 20 / 6.51; werewolf +2 / +0.2; frog legs boost 2.4 -> speed 6.51 + 0.2 + 2.4.
        assert_eq!(({ s.jump_height }, { r.extra_fall }), (22, 15));
        assert_eq!({ s.jump_speed }, (6.51f32 + 0.2f32) + 2.4f32);
        let mounted = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE, mount_jump_height: 10, mount_jump_speed: 4.0, ..PlayerFacts::default() };
        let (_, s) = jump(PlayerRecord { sticky: 1, ..base }, st, mounted);
        assert_eq!(({ s.jump_height }, { s.jump_speed }), (1, 4.0 / 5.0));
        let additive = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE | PLAYER_MOUNT_STATS_ADDITIVE, ..mounted };
        let (_, s) = jump(PlayerRecord::default(), st, additive);
        assert_eq!({ s.jump_height }, 25);
        // Through the pump: the entry finishes in one step.
        run(PLAYER_ENTRY_UPDATE_JUMP_HEIGHT, PlayerCommand::default(), base, PlayerFacts::default());
    }

    #[test]
    fn double_jumps_refresh_and_visuals_cancel() {
        let r = PlayerRecord { has_jump_option_cloud: 1, has_jump_option_basilisk: 1, is_performing_jump_down_dash: 1, ..PlayerRecord::default() };
        let r = run(PLAYER_ENTRY_REFRESH_DOUBLE_JUMPS, PlayerCommand::default(), r, PlayerFacts::default());
        assert_eq!(({ r.can_jump_again_cloud }, { r.can_jump_again_basilisk }, { r.can_jump_again_fart }, { r.is_performing_jump_down_dash }), (1, 1, 0, 0));
        let r = PlayerRecord { is_performing_jump_down_dash: 1, is_performing_jump_santank: 1, is_performing_jump_basilisk: 1, ..PlayerRecord::default() };
        let mut keep = PlayerCommand::default();
        keep.ints[0] = 0;
        let kept = run(PLAYER_ENTRY_CANCEL_JUMP_VISUALS, keep, r, PlayerFacts::default());
        assert_eq!(({ kept.is_performing_jump_down_dash }, { kept.is_performing_jump_santank }, { kept.is_performing_jump_basilisk }), (1, 0, 1));
        let mut all = PlayerCommand::default();
        all.ints[0] = 1;
        let cleared = run(PLAYER_ENTRY_CANCEL_JUMP_VISUALS, all, r, PlayerFacts::default());
        assert_eq!({ cleared.is_performing_jump_down_dash }, 0);
    }

    fn jm_state(record: PlayerRecord, facts: PlayerFacts, statics: PlayerStatics) -> PlayerState {
        let args = PlayerCommand { kind: PLAYER_ENTRY_JUMP_MOVEMENT as u16, ..PlayerCommand::default() };
        PlayerState { version: PLAYER_STATE_VERSION, entry: PLAYER_ENTRY_JUMP_MOVEMENT, record, facts, statics, args, ..PlayerState::default() }
    }

    fn step(state: &mut PlayerState, host: Option<&PlayerHostResult>, npcs: &[NpcPeer], my_player: i32) -> PlayerCommand {
        let (ps, _, js) = crate::player::tests::tables_empty();
        let input = PlayerWorldInput { my_player, ..PlayerWorldInput::default() };
        let ctx = PlayerContext { input: &input, players: &ps, npcs, projectiles: &js, items: &[] };
        jump_movement(state, host, &ctx).expect("jump movement step")
    }

    fn statics() -> PlayerStatics {
        PlayerStatics { jump_height: 15, jump_speed: 5.01, ..PlayerStatics::default() }
    }

    #[test]
    fn released_jump_resets_and_ground_jump_launches() {
        let npcs = vec![NpcPeer::default(); NPC_SLOTS];
        let mut s = jm_state(PlayerRecord { jump: 7, grav_dir: 1.0, ..PlayerRecord::default() }, PlayerFacts::default(), statics());
        let c = step(&mut s, None, &npcs, 255);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        assert_eq!(({ s.record.jump }, { s.record.release_jump }, { s.record.rocket_release }), (0, 1, 1));
        // On the ground with the button freshly pressed: a full jump, double jumps refreshed.
        let r = PlayerRecord { control_jump: 1, release_jump: 1, grav_dir: 1.0, has_jump_option_cloud: 1, can_rocket: 1, full_rotation: 0.5, ..PlayerRecord::default() };
        let mut s = jm_state(r, PlayerFacts::default(), statics());
        let c = step(&mut s, None, &npcs, 255);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        let r = s.record;
        assert_eq!(({ r.velocity_y }, { r.jump }, { r.release_jump }, { r.just_jumped }, { r.can_jump_again_cloud }, { r.can_rocket }, { r.full_rotation }), (-5.01, 15, 0, 1, 1, 0, 0.0));
        // Holding the jump: velocity kept up, jump counts down.
        let mut s = jm_state(PlayerRecord { control_jump: 1, jump: 3, velocity_y: -2.0, grav_dir: 1.0, ..PlayerRecord::default() }, PlayerFacts::default(), statics());
        step(&mut s, None, &npcs, 255);
        assert_eq!(({ s.record.velocity_y }, { s.record.jump }), (-5.01, 2));
    }

    #[test]
    fn cloud_double_jump_yields_its_visual() {
        let npcs = vec![NpcPeer::default(); NPC_SLOTS];
        let r = PlayerRecord { control_jump: 1, release_jump: 1, velocity_y: 2.0, grav_dir: 1.0, can_jump_again_cloud: 1, can_jump_again_sail: 1, ..PlayerRecord::default() };
        let mut s = jm_state(r, PlayerFacts::default(), statics());
        let c = step(&mut s, None, &npcs, 255);
        assert_eq!(({ c.kind }, { c.ints }[0]), (PLAYER_CMD_PRESENTATION, PRES_JUMP_SAIL));
        assert_eq!(({ s.record.is_performing_jump_sail }, { s.record.can_jump_again_sail }, { s.record.can_jump_again_cloud }, { s.record.jump }), (1, 0, 1, 18));
        let c = step(&mut s, Some(&PlayerHostResult::default()), &npcs, 255);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        assert_eq!(({ s.record.velocity_y }, { s.record.release_jump }), (-5.01, 0));
        // Next press: the cloud.
        s.record.release_jump = 1;
        s.record.jump = 0;
        s.phase = 0;
        let c = step(&mut s, None, &npcs, 255);
        assert_eq!({ c.ints }[0], PRES_JUMP_CLOUD);
        assert_eq!(({ s.record.jump }, { s.record.can_jump_again_cloud }), (11, 0));
    }

    #[test]
    fn slime_stomp_checks_damages_and_bounces() {
        let mut npcs = vec![NpcPeer::default(); NPC_SLOTS];
        npcs[4] = NpcPeer { active: 1, position_x: 100.0, position_y: 140.0, width: 20, height: 20, ..NpcPeer::default() };
        let facts = PlayerFacts { mount_flags: PLAYER_MOUNT_ACTIVE | PLAYER_MOUNT_SLIME, ..PlayerFacts::default() };
        let r = PlayerRecord { position_x: 100.0, position_y: 100.0, width: 20, height: 42, velocity_y: 3.0, grav_dir: 1.0, minion_damage: 1.5, time_since_last_immune_get: 99, ..PlayerRecord::default() };
        let mut s = jm_state(r, facts, statics());
        let c = step(&mut s, None, &npcs, 0);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1]), (PLAYER_CMD_SERVICE, SERVICE_STOMP_CHECK, 4));
        // A refused check scans on and finds nothing else.
        let mut t = s;
        let c = step(&mut t, Some(&PlayerHostResult::default()), &npcs, 0);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        // noTileCollide: no grid needed. The local player damages the NPC (60 = 40 * 1.5), then the immune write.
        let c = step(&mut s, Some(&PlayerHostResult { bool_value: 1, int_value: 1, ..PlayerHostResult::default() }), &npcs, 0);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[1], { c.ints }[2], { c.ints }[5]), (PLAYER_CMD_CALL, PLAYER_CALL_APPLY_DAMAGE_TO_NPC, 4, 60, 2430));
        let c = step(&mut s, Some(&PlayerHostResult::default()), &npcs, 0);
        assert_eq!(({ c.kind }, { c.ints }[0], { c.ints }[2]), (PLAYER_CMD_SERVICE, SERVICE_SET_NPC_IMMUNE, 10));
        let c = step(&mut s, Some(&PlayerHostResult::default()), &npcs, 0);
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
        let r = s.record;
        assert_eq!(({ r.velocity_y }, { r.immune }, { r.immune_time }, { r.immune_strikes }, { r.release_jump }), (-10.0, 1, 6, 1, 1));
    }
}
