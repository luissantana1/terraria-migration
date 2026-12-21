//! Plan 72 10b-8 part 4 (unit 61, entries 976..978): `QuickGrapple()` (pristine Player.cs 6291, with `QuickGrapple_GetItemToUse`
//! 6479), `WOFTongue()` (22447) and `PurgeDD2EnergyCrystals()` (31751). The torch helpers are in `torch.rs` (the tile scans of
//! CALLs 695-697 and the test of 699 now read the native tile grid; the CALLs stay the fallback when the grid is off).
//!
//! * **QuickGrapple** native: the early-outs, the shared-input tile test (`TileID.Sets.NoQuickGrapple` on the grid), the hook item
//!   choice (`Main.projHook`, `miscEquips[4]` row 95 then the inventory), the mount and `noItems` tests, `ItemCheck_TryStartUse`
//!   (entry CALL), the scan of the player's hook projectiles (the projectile rows), the hook count table by `shoot`, the oldest-hook
//!   kill (CALL 626), the 73 -> 74 and 3572 hook-type picks, and the aim and the spawn (`PLAYER_CMD_SPAWN_PROJECTILE`, item
//!   source). Services (other systems): [`QG_SVC_INPUT`] `PlayerInput.GrappleAndInteractAreShared` with the pan-mode, hover, smart
//!   interact, quick-grapple cooldown and wire-tool tests; [`QG_SVC_MOUNT`] `mount.DismountOnItemUse && mount.CanDismount(this)`;
//!   [`QG_SVC_BLACKLIST`] `UpdateBlacklistedTilesForGrappling` (it fills `_blackListedTileCoordsForGrappling`, a managed list the
//!   hook projectile's AI reads: managed state, not in the record). Presentation: the hook item's use sound (unit 60's
//!   `QB_PRESENT_SOUND`, at the position).
//! * **WOFTongue** native: the offset and range tests, the buff adds (`AddBuff` 37 and 38, native), the tongued block (the
//!   projectile kills as CALL 626, the distance and the border tests). Services: [`WOF_SVC_INFO`] `Main.wofNPCIndex`,
//!   `Main.UnderworldLayer`, `Main.MaxWorldViewSize.X`; [`WOF_SVC_DAMAGE`] `GetAttackDamage_ScaledByDifficulty(50)`;
//!   [`WOF_SVC_HURT`] `Hurt(LegacyDefault, damage, dir)` and [`WOF_SVC_KILL`] `KillMe(ByOther(n), 1000, 0)` (the hooked native entries,
//!   with their reason objects); presentation [`WOF_PRESENT_SOUND`] (`PlaySound(4, npc x, npc y, 10)`).
//! * **PurgeDD2EnergyCrystals** native: the inventory rows 0..=58, the bank stores (piggy -2, safe -3, forge -4, void -5), the open
//!   world chest and its net send (message 32 on a client). The trash item and `Main.mouseItem` have no item rows in this entry:
//!   service [`PURGE_SVC_LOOSE`] does those two statements.
//!
//! Locals: QuickGrapple `extra[0]` hook row, `[1]` `shoot`, `[2]` oldest projectile, `[3]` hooks out, `[4]` second-type hooks, `[5]`
//! `num6`, `[6]` `num7`, `[7]` the loop index of Purge / the picked spawn type.

use super::buffs;
use super::u14_gate::{item_rec, mount_dismounts_on_item_use};
use super::*;
use crate::chest_store::{bank_key, container_len, container_row, container_set};

pub const QG_SVC_INPUT: i32 = player_unit_id(PLAYER_UNIT_MISC, 100);
pub const QG_SVC_MOUNT: i32 = player_unit_id(PLAYER_UNIT_MISC, 101);
pub const QG_SVC_BLACKLIST: i32 = player_unit_id(PLAYER_UNIT_MISC, 102);
pub const WOF_SVC_INFO: i32 = player_unit_id(PLAYER_UNIT_MISC, 110);
pub const WOF_SVC_DAMAGE: i32 = player_unit_id(PLAYER_UNIT_MISC, 111);
pub const WOF_SVC_HURT: i32 = player_unit_id(PLAYER_UNIT_MISC, 112);
pub const WOF_SVC_KILL: i32 = player_unit_id(PLAYER_UNIT_MISC, 113);
pub const WOF_PRESENT_SOUND: i32 = player_unit_id(PLAYER_UNIT_MISC, 20);
/// `GrabItems(i)`: i1 = the player index. The host runs the world-item pump's native `GrabItems` (entry 801, `item/world_grab.rs`)
/// at this point of `Player.Update` (the player's update calls the hooked method where pristine does, so the order is unchanged)
/// and falls back to the managed body when the pump declines.
pub const GRAB_SVC_RUN: i32 = player_unit_id(PLAYER_UNIT_MISC, 130);
pub const PURGE_SVC_LOOSE: i32 = player_unit_id(PLAYER_UNIT_MISC, 120);

const ITEM_DD2_CRYSTAL: i32 = 3822;

pub fn admits(entry: i32) -> bool {
    matches!(
        entry,
        PLAYER_ENTRY_QUICK_GRAPPLE | PLAYER_ENTRY_WOF_TONGUE | PLAYER_ENTRY_PURGE_DD2_CRYSTALS | PLAYER_ENTRY_GRAB_ITEMS | PLAYER_ENTRY_UPDATE_MISC_COUNTER | PLAYER_ENTRY_CAN_CONSUME_CONSUMABLE_ITEM | PLAYER_ENTRY_UPDATE_BOOT_VISUAL_EFFECTS
    )
}

/// `CancelAllBootRunVisualEffects()` (pristine 37014).
fn cancel_all_boot_run_visual_effects(r: &mut PlayerRecord) {
    r.sail_dash = 0;
    r.cold_dash = 0;
    r.desert_dash = 0;
    r.fairy_boots = 0;
    r.hellfire_treads = 0;
}

/// `UpdateBootVisualEffects(Item item)` (pristine 37054), statement for statement: the switch on `item.type`.
pub fn update_boot_visual_effects(r: &mut PlayerRecord, item_type: i32) {
    match item_type {
        128 => r.vanity_rocket_boots = 1,
        54 => cancel_all_boot_run_visual_effects(r),
        405 | 898 => {
            cancel_all_boot_run_visual_effects(r);
            r.vanity_rocket_boots = 2;
        }
        4874 => {
            cancel_all_boot_run_visual_effects(r);
            r.vanity_rocket_boots = 5;
            r.hellfire_treads = 1;
        }
        1862 => {
            cancel_all_boot_run_visual_effects(r);
            r.vanity_rocket_boots = 3;
        }
        5000 => {
            cancel_all_boot_run_visual_effects(r);
            r.vanity_rocket_boots = 4;
        }
        3200 | 3990 => {
            cancel_all_boot_run_visual_effects(r);
            r.sail_dash = 1;
        }
        1579 => {
            cancel_all_boot_run_visual_effects(r);
            r.cold_dash = 1;
        }
        4055 => {
            cancel_all_boot_run_visual_effects(r);
            r.desert_dash = 1;
        }
        3993 => {
            cancel_all_boot_run_visual_effects(r);
            r.fairy_boots = 1;
            r.vanity_rocket_boots = 2;
        }
        _ => {}
    }
}

/// `UpdateMiscCounter()` (pristine 29549): the counter runs 0..300.
pub fn update_misc_counter(r: &mut PlayerRecord) {
    r.misc_counter += 1;
    if r.misc_counter >= 300 {
        r.misc_counter = 0;
    }
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, _rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_GRAB_ITEMS => grab_items(state, host),
        PLAYER_ENTRY_UPDATE_MISC_COUNTER => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            update_misc_counter(&mut state.record);
            finish(state, done())
        }
        // `return true;` (pristine 5488): the item argument is not read, as in vanilla.
        PLAYER_ENTRY_CAN_CONSUME_CONSUMABLE_ITEM => finish(state, OutWriter::done().bool(true).build()?),
        PLAYER_ENTRY_UPDATE_BOOT_VISUAL_EFFECTS => {
            if host.is_some() {
                return Err(PLAYER_ERR_BAD_STATE);
            }
            let row = ArgReader::args(state).item()?;
            let item_type = item_rec(ctx, row)?.type_;
            update_boot_visual_effects(&mut state.record, item_type);
            finish(state, done())
        }
        PLAYER_ENTRY_QUICK_GRAPPLE => quick_grapple(state, host, ctx),
        PLAYER_ENTRY_WOF_TONGUE => wof_tongue(state, host, ctx),
        _ => purge(state, host, ctx),
    }
}

/// Entry 979: one service. Args: ints[0] = i.
fn grab_items(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let mut c = service(GRAB_SVC_RUN);
            c.ints[1] = state.args.ints[0];
            yield_at(state, 1, c)
        }
        (1, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn h_of<'a>(h: Option<&'a PlayerHostResult>) -> Result<&'a PlayerHostResult, i32> {
    h.ok_or(PLAYER_ERR_BAD_STATE)
}

fn svc_bool(h: &PlayerHostResult) -> bool {
    h.bool_value != 0 || h.int_value != 0
}

// ---- QuickGrapple ---------------------------------------------------------------------------------------------------------------

const G_INPUT: u16 = 1;
const G_MOUNT: u16 = 2;
const G_DISMOUNT: u16 = 3;
const G_TRY: u16 = 4;
const G_EARLY: u16 = 5;
const G_BLACKLIST: u16 = 6;
const G_KILL: u16 = 7;
const G_SPAWN: u16 = 8;
const G_SOUND: u16 = 9;
const G_NET: u16 = 10;

/// The hook count and cap table of pristine 6349-6375: `(num6, num7)` from `shoot`.
pub fn hook_limits(shoot: i32) -> (i32, i32) {
    let (mut n6, mut n7) = (3, 999);
    if shoot == 73 {
        n6 = 2;
    } else if shoot == 372 {
        n6 = 3;
    } else if shoot == 165 {
        n6 = 8;
    } else if shoot == 652 {
        n6 = 2;
    } else if shoot == 646 {
        n6 = 4;
    } else if shoot == 13 || shoot == 315 || (230..=235).contains(&shoot) || shoot == 331 || shoot == 753 || shoot == 865 || shoot == 935 {
        n6 = 1;
        n7 = 1;
    } else if shoot == 256 {
        n6 = 2;
        n7 = 2;
    }
    (n6, n7)
}

/// `QuickGrapple_GetItemToUse()` (pristine 6479): the row of the hook item, or -1.
pub fn grapple_item_row(ctx: &PlayerContext) -> Result<i32, i32> {
    let misc = item_rec(ctx, PLAYER_ITEM_ROW_MISC_EQUIP + 4)?;
    if crate::item::native_lookups::proj_hook(misc.shoot) {
        return Ok(PLAYER_ITEM_ROW_MISC_EQUIP + 4);
    }
    for i in 0..58 {
        if crate::item::native_lookups::proj_hook(item_rec(ctx, i)?.shoot) {
            return Ok(i);
        }
    }
    Ok(-1)
}

fn quick_grapple(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => {
            let r = &state.record;
            if r.frozen != 0 || r.webbed != 0 || r.stoned != 0 || r.tongued != 0 || r.dead != 0 {
                return finish(state, done());
            }
            state.extra = [0; 16];
            yield_at(state, G_INPUT, service(QG_SVC_INPUT))
        }
        (G_INPUT, Some(h)) => {
            // Bits: 1 shared, 2 blocked by the shared-input tests, 4 `PlayerInput.UsingGamepad`.
            let bits = h.int_value;
            if bits & 1 != 0 {
                if bits & 2 != 0 {
                    return finish(state, done());
                }
                let r = &state.record;
                if r.control_use_tile == 0 && r.release_use_tile == 0 {
                    return finish(state, done());
                }
                let (tx, ty) = (state.statics.tile_target_x, state.statics.tile_target_y);
                if grid_no_quick_grapple(tx, ty) || (item_rec(ctx, state.facts.selected_item)?.type_ == 3384 && bits & 4 != 0) {
                    return finish(state, done());
                }
            }
            let row = grapple_item_row(ctx)?;
            if row < 0 {
                return finish(state, done());
            }
            state.extra[0] = row;
            if state.facts.mount_active() && state.record.no_items != 0 {
                return yield_at(state, G_MOUNT, service(QG_SVC_MOUNT));
            }
            after_mount_test(state, false)
        }
        (G_MOUNT, Some(h)) => after_mount_test(state, svc_bool(h)),
        (G_DISMOUNT, Some(_)) => try_use(state),
        (G_TRY, Some(h)) => {
            if !ArgReader::outputs(h).bool()? {
                return finish(state, done());
            }
            scan_and_limit(state, ctx)
        }
        (G_EARLY, Some(_)) => after_early(state),
        (G_BLACKLIST, Some(_)) => {
            let row = state.extra[0];
            let mut c = presentation(super::u60_quick::QB_PRESENT_SOUND);
            c.ints[1] = item_rec(ctx, row)?.type_;
            yield_at(state, G_SOUND, c)
        }
        (G_SOUND, Some(_)) => after_sound(state, ctx),
        (G_NET, Some(_)) => after_net(state, ctx),
        (G_KILL, Some(_)) => spawn_part(state, ctx),
        (G_SPAWN, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `flag3`, the `noItems` return and the hook-mount dismount (pristine 6320-6334).
fn after_mount_test(state: &mut PlayerState, flag3: bool) -> Result<PlayerCommand, i32> {
    if state.record.no_items != 0 && !flag3 {
        return finish(state, done());
    }
    let f = state.facts;
    if f.mount_active() && crate::content_sets::mount::CAN_USE_HOOKS.get(f.mount_type) == 0 {
        return yield_at(state, G_DISMOUNT, call(PLAYER_CALL_MOUNT_TRY_DISMOUNT));
    }
    try_use(state)
}

fn try_use(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let row = state.extra[0];
    yield_at(state, G_TRY, OutWriter::call_entry(PLAYER_ENTRY_TRY_START_USE).item(row).bool(false).build()?)
}

/// The scan of the player's hook projectiles and the count test (pristine 6336-6383), then the early dismount.
fn scan_and_limit(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let item = item_rec(ctx, state.extra[0])?;
    let shoot = item.shoot;
    let my = ctx.input.my_player;
    let (mut oldest, mut oldest_time, mut num4, mut num5) = (-1, 100000, 0, 0);
    for i in 0..1000 {
        let p = ctx.projectile(i).ok_or(PLAYER_ERR_BAD_STATE)?;
        if p.active != 0 && p.owner == my && p.ai_style == 7 {
            if p.ai[0] == 2.0 {
                num5 += 1;
            } else {
                num4 += 1;
            }
            if p.time_left < oldest_time {
                oldest = i;
                oldest_time = p.time_left;
            }
        }
    }
    let (n6, n7) = hook_limits(shoot);
    let n6 = 1.max(n6 - num5);
    if num4 >= n6 {
        return finish(state, done());
    }
    state.extra[1] = shoot;
    state.extra[2] = oldest;
    state.extra[3] = num4;
    state.extra[4] = num5;
    state.extra[6] = n7;
    if state.facts.mount_active() && mount_dismounts_on_item_use(state.facts.mount_type) {
        return yield_at(state, G_EARLY, call(PLAYER_CALL_MOUNT_TRY_EARLY_DISMOUNT));
    }
    after_early(state)
}

fn after_early(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    yield_at(state, G_BLACKLIST, service(QG_SVC_BLACKLIST))
}

fn after_sound(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    if ctx.input.net_mode == 1 && state.record.who_am_i == ctx.input.my_player {
        let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
        c.ints[0] = 51;
        c.ints[1] = -1;
        c.ints[2] = -1;
        c.ints[3] = state.record.who_am_i;
        c.floats[0] = 2.0;
        return yield_at(state, G_NET, c);
    }
    after_net(state, ctx)
}

fn after_net(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let (oldest, num4, num5, n7) = (state.extra[2], state.extra[3], state.extra[4], state.extra[6]);
    if oldest >= 0 && num5 + num4 >= n7 {
        let mut c = call(PLAYER_CALL_PROJECTILE_KILL);
        c.ints[1] = oldest;
        return yield_at(state, G_KILL, c);
    }
    spawn_part(state, ctx)
}

/// The hook type picks, the aim and the spawn (pristine 6403-6475 from `item.shoot`).
fn spawn_part(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let row = state.extra[0];
    let item = item_rec(ctx, row)?;
    let who = state.record.who_am_i;
    let mut num = state.extra[1];
    if num == 73 {
        for j in 0..1000 {
            let p = ctx.projectile(j).ok_or(PLAYER_ERR_BAD_STATE)?;
            if p.active != 0 && p.owner == who && p.projectile_type == 73 {
                num = 74;
            }
        }
    }
    if item.type_ == 3572 {
        let (mut num8, mut num9) = (-1, -1);
        for k in 0..1000 {
            let p = ctx.projectile(k).ok_or(PLAYER_ERR_BAD_STATE)?;
            if p.active != 0 && p.owner == who && { let t = p.projectile_type; (646..=649).contains(&t) } && (num9 == -1 || num9 < p.time_left) {
                num8 = p.projectile_type;
                num9 = p.time_left;
            }
        }
        match num8 {
            646 => num = 647,
            647 => num = 648,
            648 => num = 649,
            -1 | 649 => num = 646,
            _ => {}
        }
    }
    let r = &state.record;
    let (vx, vy) = (r.position_x + r.width as f32 * 0.5, r.position_y + r.height as f32 * 0.5);
    let inp = ctx.input;
    let mut num10 = inp.mouse_x as f32 + inp.screen_position_x - vx;
    let mut num11 = inp.mouse_y as f32 + inp.screen_position_y - vy;
    if r.grav_dir == -1.0 {
        num11 = inp.screen_position_y + inp.screen_height as f32 - inp.mouse_y as f32 - vy;
    }
    let mut num12 = ((num10 * num10 + num11 * num11) as f64).sqrt() as f32;
    if (num10.is_nan() && num11.is_nan()) || (num10 == 0.0 && num11 == 0.0) {
        num10 = r.direction as f32;
        num11 = 0.0;
        num12 = item.shoot_speed;
    } else {
        num12 = item.shoot_speed / num12;
    }
    num10 *= num12;
    num11 *= num12;
    let mut c = PlayerCommand::new(PLAYER_CMD_SPAWN_PROJECTILE);
    c.floats = [vx, vy, num10, num11, item.knock_back, 0.0, 0.0, 0.0];
    c.ints[0] = num;
    c.ints[1] = item.damage;
    c.ints[2] = who;
    c.ints[3] = PROJ_SOURCE_ITEM;
    c.ints[4] = row;
    yield_at(state, G_SPAWN, c)
}

/// `TileID.Sets.NoQuickGrapple[Framing.GetTileSafely(x, y).type]` for an active tile on the grid; false off the grid or outside.
fn grid_no_quick_grapple(x: i32, y: i32) -> bool {
    let lock = crate::tile_grid::grid().lock().unwrap_or_else(|e| e.into_inner());
    let Some(g) = lock.as_ref() else { return false };
    if x < 0 || y < 0 || x as usize >= g.width || y as usize >= g.height {
        return false;
    }
    let t = g.records[x as usize * g.height + y as usize];
    t.s_header & 0x60 == 0x20 && crate::content_sets::tile::NO_QUICK_GRAPPLE.get(t.tile_type as i32) != 0
}

// ---- WOFTongue ------------------------------------------------------------------------------------------------------------------

const W_INFO: u16 = 20;
const W_DAMAGE: u16 = 21;
const W_HURT: u16 = 22;
const W_BUFF37: u16 = 23;
const W_SOUND: u16 = 24;
const W_BUFF38A: u16 = 25;
const W_BUFF38B: u16 = 26;
const W_BUFF38C: u16 = 27;
const W_KILLS: u16 = 28;
const W_KILL: u16 = 29;
/// `extra[0]` wof index, `[1]` `Main.UnderworldLayer`, `[2]` `MaxWorldViewSize.X`, `[3]` the projectile loop index; `scratch_f[0]`: `num`.
fn wof_tongue(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => yield_at(state, W_INFO, service(WOF_SVC_INFO)),
        (W_INFO, Some(h)) => {
            let idx = h.int_value;
            state.extra[0] = idx;
            state.extra[1] = h.ints[0];
            state.extra[2] = h.ints[1];
            let npc = match ctx.npc(idx) {
                Some(n) if idx >= 0 && n.active != 0 && n.npc_type == 113 => n,
                _ => return finish(state, done()),
            };
            let mut num = npc.position_x + 40.0;
            if npc.direction > 0 {
                num -= 96.0;
            }
            state.scratch_f[0] = num;
            let r = &state.record;
            if r.position_x + r.width as f32 > num && r.position_x < num + 140.0 && r.gross != 0 {
                state.record.no_knockback = 0;
                let mut c = service(WOF_SVC_DAMAGE);
                c.ints[1] = idx;
                return yield_at(state, W_DAMAGE, c);
            }
            part_two(state, ctx)
        }
        (W_DAMAGE, Some(h)) => {
            let idx = state.extra[0];
            let mut c = service(WOF_SVC_HURT);
            c.ints[1] = h.int_value;
            c.ints[2] = ctx.npc(idx).ok_or(PLAYER_ERR_BAD_STATE)?.direction;
            yield_at(state, W_HURT, c)
        }
        (W_HURT, Some(_)) => part_two(state, ctx),
        (W_BUFF37, Some(_)) => {
            let npc = ctx.npc(state.extra[0]).ok_or(PLAYER_ERR_BAD_STATE)?;
            let mut c = presentation(WOF_PRESENT_SOUND);
            c.ints[1] = npc.position_x as i32;
            c.ints[2] = npc.position_y as i32;
            yield_at(state, W_SOUND, c)
        }
        (W_SOUND, Some(_)) => part_three(state, ctx),
        (W_BUFF38A, Some(_)) | (W_BUFF38B, Some(_)) | (W_BUFF38C, Some(_)) => {
            let next = state.phase;
            gross_checks(state, ctx, next)
        }
        (W_KILLS, Some(_)) => {
            state.extra[3] += 1;
            projectile_kills(state, ctx)
        }
        (W_KILL, Some(_)) => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn add_buff_step(state: &mut PlayerState, ctx: &PlayerContext, t: i32, time: i32, next: u16) -> Result<Option<PlayerCommand>, i32> {
    match buffs::add_buff(&mut state.record, ctx.input, t, time, false)? {
        Some(c) => {
            state.phase = next;
            state.waiting = c.kind;
            Ok(Some(c))
        }
        None => Ok(None),
    }
}

/// Pristine 22464-22478: the hell-side buff 37 and its sound.
fn part_two(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let num = state.scratch_f[0];
    let r = &state.record;
    let view_x = state.extra[2] as f32;
    if r.gross == 0 && r.position_y > ((ctx.input.max_tiles_y - 250) * 16) as f32 && r.position_x > num - view_x && r.position_x < num + view_x {
        if let Some(c) = add_buff_step(state, ctx, 37, 10, W_BUFF37)? {
            return Ok(c);
        }
        let npc = ctx.npc(state.extra[0]).ok_or(PLAYER_ERR_BAD_STATE)?;
        let mut c = presentation(WOF_PRESENT_SOUND);
        c.ints[1] = npc.position_x as i32;
        c.ints[2] = npc.position_y as i32;
        return yield_at(state, W_SOUND, c);
    }
    part_three(state, ctx)
}

/// Pristine 22479-22500: the buff 38 tests while `gross`.
fn part_three(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    if state.record.gross != 0 {
        return gross_checks(state, ctx, 0);
    }
    tongued(state, ctx)
}

/// `resume`: 0 start, else the buff-38 phase just added (W_BUFF38A after the layer test, B after the side test).
fn gross_checks(state: &mut PlayerState, ctx: &PlayerContext, resume: u16) -> Result<PlayerCommand, i32> {
    let npc = *ctx.npc(state.extra[0]).ok_or(PLAYER_ERR_BAD_STATE)?;
    let r = state.record;
    if resume == 0 {
        if r.position_y < (state.extra[1] * 16) as f32 {
            if let Some(c) = add_buff_step(state, ctx, 38, 10, W_BUFF38A)? {
                return Ok(c);
            }
        }
    }
    if resume == 0 || resume == W_BUFF38A {
        let cond = if npc.direction < 0 {
            r.position_x + (r.width / 2) as f32 > npc.position_x + (npc.width / 2) as f32 + 40.0
        } else {
            (r.position_x + (r.width / 2) as f32) < npc.position_x + (npc.width / 2) as f32 - 40.0
        };
        if cond {
            if let Some(c) = add_buff_step(state, ctx, 38, 10, W_BUFF38B)? {
                return Ok(c);
            }
        }
    }
    tongued(state, ctx)
}

/// Pristine 22501-22534: the tongue pull.
fn tongued(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    if state.record.tongued == 0 {
        return finish(state, done());
    }
    state.record.control_hook = 0;
    state.record.control_use_item = 0;
    state.extra[3] = 0;
    projectile_kills(state, ctx)
}

fn projectile_kills(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let my = ctx.input.my_player;
    while state.extra[3] < 1000 {
        let i = state.extra[3];
        let p = ctx.projectile(i).ok_or(PLAYER_ERR_BAD_STATE)?;
        if p.active != 0 && p.owner == my && p.ai_style == 7 {
            let mut c = call(PLAYER_CALL_PROJECTILE_KILL);
            c.ints[1] = i;
            return yield_at(state, W_KILLS, c);
        }
        state.extra[3] += 1;
    }
    let npc = *ctx.npc(state.extra[0]).ok_or(PLAYER_ERR_BAD_STATE)?;
    let r = &state.record;
    let cx = r.position_x + r.width as f32 / 2.0;
    let cy = r.position_y + r.height as f32 / 2.0;
    let num2 = npc.position_x + (npc.width / 2) as f32 - cx;
    let num3 = npc.position_y + (npc.height / 2) as f32 - cy;
    let dist = ((num2 * num2 + num3 * num3) as f64).sqrt() as f32;
    let reason = if dist > 3000.0 {
        11
    } else if npc.position_x < 608.0 || npc.position_x > ((ctx.input.max_tiles_x - 38) * 16) as f32 {
        12
    } else {
        return finish(state, done());
    };
    let mut c = service(WOF_SVC_KILL);
    c.ints[1] = reason;
    yield_at(state, W_KILL, c)
}

// ---- PurgeDD2EnergyCrystals -----------------------------------------------------------------------------------------------------

const P_LOOSE: u16 = 40;
const P_INV_AIR: u16 = 41;
const P_NET: u16 = 42;

fn purge(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match (state.phase, host) {
        (0, None) => yield_at(state, P_LOOSE, service(PURGE_SVC_LOOSE)),
        (P_LOOSE, Some(_)) => {
            state.extra[7] = 0;
            purge_inventory(state, ctx)
        }
        (P_INV_AIR, Some(_)) => {
            state.extra[7] += 1;
            purge_inventory(state, ctx)
        }
        (P_NET, Some(_)) => {
            state.extra[1] += 1;
            purge_chest(state, ctx)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

fn purge_inventory(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    while state.extra[7] < 59 {
        let i = state.extra[7];
        let s = item_rec(ctx, i)?;
        if s.stack > 0 && s.type_ == ITEM_DD2_CRYSTAL {
            return yield_at(state, P_INV_AIR, OutWriter::call(PLAYER_CALL_ITEM_TURN_TO_AIR).item(i).build()?);
        }
        state.extra[7] += 1;
    }
    purge_banks(state, ctx)
}

fn clear_container(key: i32) -> Result<(), i32> {
    for j in 0..container_len(key) as i32 {
        if let Some((s, _)) = container_row(key, j) {
            if s.stack > 0 && s.type_ == ITEM_DD2_CRYSTAL {
                container_set(key, j, crate::item_record::ItemRecord::new_item(), 1).map_err(|_| PLAYER_ERR_TABLE)?;
            }
        }
    }
    Ok(())
}

/// The open bank (`chest` -2 piggy, -3 safe, -4 forge, -5 void; pristine's order -2, -4, -5, -3), then the world chest.
fn purge_banks(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let (who, chest) = (state.record.who_am_i, state.record.chest);
    for (c, bank) in [(-2, 0), (-4, 2), (-5, 3), (-3, 1)] {
        if chest == c {
            clear_container(bank_key(who, bank).map_err(|_| PLAYER_ERR_TABLE)?)?;
        }
    }
    if chest <= -1 {
        return finish(state, done());
    }
    state.extra[1] = 0;
    purge_chest(state, ctx)
}

fn purge_chest(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let chest = state.record.chest;
    while (state.extra[1] as usize) < container_len(chest) {
        let n = state.extra[1];
        if let Some((s, _)) = container_row(chest, n) {
            if s.stack > 0 && s.type_ == ITEM_DD2_CRYSTAL {
                container_set(chest, n, crate::item_record::ItemRecord::new_item(), 1).map_err(|_| PLAYER_ERR_TABLE)?;
                if ctx.input.net_mode == 1 {
                    let mut c = PlayerCommand::new(PLAYER_CMD_NET_SEND);
                    c.ints[0] = 32;
                    c.ints[1] = -1;
                    c.ints[2] = -1;
                    c.ints[3] = chest;
                    c.ints[4] = n;
                    return yield_at(state, P_NET, c);
                }
            }
        }
        state.extra[1] += 1;
    }
    finish(state, done())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_record::ItemRecord;

    fn item(t: i32, stack: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = stack;
        r
    }

    fn table(items: &[(usize, ItemRecord)]) -> Vec<PlayerItemRow> {
        let mut rows = crate::player::tests::item_table();
        for k in 59..PLAYER_ITEM_ROWS {
            rows[k].record = ItemRecord::new_item();
            rows[k].present = 1;
        }
        for (i, r) in items {
            rows[*i].record = *r;
        }
        rows
    }

    /// Drives an entry, answering each yielded command with `answer(kind, id)`; returns `(kind, id)` of every command.
    fn run(entry: i32, rec: PlayerRecord, npcs: Vec<NpcPeer>, rows: &[PlayerItemRow], mut answer: impl FnMut(u16, i32) -> PlayerHostResult) -> (Vec<(u16, i32)>, PlayerState) {
        let (ps, _, js) = crate::player::tests::tables_empty();
        let input = PlayerWorldInput { my_player: 0, max_tiles_x: 8400, max_tiles_y: 2400, ..Default::default() };
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = rows.iter().map(|r| std::cell::Cell::new(*r)).collect();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &npcs, projectiles: &js, items: &cells };
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, entry, record: rec, ..PlayerState::default() };
        state.args = PlayerCommand { kind: entry as u16, ..PlayerCommand::default() };
        let mut rng = UnifiedRandom::new(1);
        let mut out = Vec::new();
        let mut host: Option<PlayerHostResult> = None;
        for _ in 0..80 {
            let c = match advance(&mut state, host.as_ref(), &ctx, &mut rng) {
                Ok(c) => c,
                // The buff table is pushed by the host: a run that reaches `AddBuff` ends there in a unit test.
                Err(PLAYER_ERR_TABLE) if out.len() >= 3 => return (out, state),
                Err(e) => panic!("step {e} after {out:?}"),
            };
            if c.kind == PLAYER_CMD_DONE {
                return (out, state);
            }
            out.push((c.kind, c.ints[0]));
            host = Some(answer(c.kind, c.ints[0]));
        }
        panic!("no DONE {out:?}");
    }

    #[test]
    fn the_hook_count_table() {
        assert_eq!(hook_limits(13), (1, 1));
        assert_eq!(hook_limits(256), (2, 2));
        assert_eq!(hook_limits(165), (8, 999));
        assert_eq!(hook_limits(232), (1, 1));
        assert_eq!(hook_limits(1), (3, 999));
    }

    #[test]
    fn quick_grapple_throws_the_first_hook_item_at_the_cursor() {
        let mut hook = item(84, 1);
        hook.shoot = 13;
        hook.shoot_speed = 11.0;
        hook.damage = 0;
        let rows = table(&[(3, hook)]);
        let rec = PlayerRecord { grav_dir: 1.0, position_x: 100.0, position_y: 200.0, width: 20, height: 42, direction: 1, ..PlayerRecord::default() };
        let (cmds, _) = run(PLAYER_ENTRY_QUICK_GRAPPLE, rec, vec![NpcPeer::default(); NPC_SLOTS], &rows, |k, _| {
            let mut h = PlayerHostResult::default();
            if k == PLAYER_CMD_CALL {
                h.bool_value = 1;
                h.ints[0] = 1;
            }
            h
        });
        assert_eq!(cmds[0], (PLAYER_CMD_SERVICE, QG_SVC_INPUT));
        assert!(cmds.contains(&(PLAYER_CMD_SERVICE, QG_SVC_BLACKLIST)));
        assert_eq!(cmds.last().copied(), Some((PLAYER_CMD_SPAWN_PROJECTILE, 13)));
    }

    #[test]
    fn quick_grapple_needs_a_hook_item_and_is_blocked_when_frozen() {
        let rows = table(&[]);
        let rec = PlayerRecord { grav_dir: 1.0, ..PlayerRecord::default() };
        let (cmds, _) = run(PLAYER_ENTRY_QUICK_GRAPPLE, rec, vec![NpcPeer::default(); NPC_SLOTS], &rows, |_, _| PlayerHostResult::default());
        assert_eq!(cmds, vec![(PLAYER_CMD_SERVICE, QG_SVC_INPUT)]);
        let (cmds, _) = run(PLAYER_ENTRY_QUICK_GRAPPLE, PlayerRecord { frozen: 1, ..rec }, vec![NpcPeer::default(); NPC_SLOTS], &rows, |_, _| PlayerHostResult::default());
        assert!(cmds.is_empty());
    }

    #[test]
    fn wof_tongue_hurts_a_gross_player_in_range_and_kills_a_far_one() {
        let mut npcs = vec![NpcPeer::default(); NPC_SLOTS];
        npcs[3] = NpcPeer { active: 1, npc_type: 113, direction: -1, position_x: 1000.0, position_y: 500.0, width: 100, height: 100, ..NpcPeer::default() };
        let rows = table(&[]);
        let answer = |k: u16, id: i32| {
            let mut h = PlayerHostResult::default();
            if k == PLAYER_CMD_SERVICE && id == WOF_SVC_INFO {
                h.int_value = 3;
                h.ints[0] = 2200;
                h.ints[1] = 1920;
            }
            if k == PLAYER_CMD_SERVICE && id == WOF_SVC_DAMAGE {
                h.int_value = 77;
            }
            h
        };
        // num = 1000 + 40 = 1040 (direction < 0); the player overlaps 1040..1180: hurt with the NPC's damage and direction.
        let rec = PlayerRecord { position_x: 1100.0, position_y: 400.0, width: 20, height: 42, gross: 1, ..PlayerRecord::default() };
        let (cmds, state) = run(PLAYER_ENTRY_WOF_TONGUE, rec, npcs.clone(), &rows, answer);
        assert_eq!(cmds[..3], [(PLAYER_CMD_SERVICE, WOF_SVC_INFO), (PLAYER_CMD_SERVICE, WOF_SVC_DAMAGE), (PLAYER_CMD_SERVICE, WOF_SVC_HURT)]);
        assert_eq!({ state.record.no_knockback }, 0);
        // No WoF: nothing but the info query.
        let (cmds, _) = run(PLAYER_ENTRY_WOF_TONGUE, rec, vec![NpcPeer::default(); NPC_SLOTS], &rows, |_, _| {
            let mut h = PlayerHostResult::default();
            h.int_value = -1;
            h
        });
        assert_eq!(cmds, vec![(PLAYER_CMD_SERVICE, WOF_SVC_INFO)]);
    }

    #[test]
    fn purge_turns_crystals_to_air_in_the_inventory_and_the_open_bank() {
        let rows = table(&[(5, item(ITEM_DD2_CRYSTAL, 1)), (7, item(1, 1)), (58, item(ITEM_DD2_CRYSTAL, 2))]);
        crate::chest_store::test_set_bank(250, 0, &[item(ITEM_DD2_CRYSTAL, 3), item(2, 1)]);
        let rec = PlayerRecord { who_am_i: 250, chest: -2, ..PlayerRecord::default() };
        let (cmds, _) = run(PLAYER_ENTRY_PURGE_DD2_CRYSTALS, rec, vec![NpcPeer::default(); NPC_SLOTS], &rows, |_, _| PlayerHostResult::default());
        assert_eq!(cmds, vec![(PLAYER_CMD_SERVICE, PURGE_SVC_LOOSE), (PLAYER_CMD_CALL, PLAYER_CALL_ITEM_TURN_TO_AIR), (PLAYER_CMD_CALL, PLAYER_CALL_ITEM_TURN_TO_AIR)]);
        let key = bank_key(250, 0).unwrap();
        assert_eq!(container_row(key, 0).map(|(r, _)| r.type_), Some(0));
        assert_eq!(container_row(key, 1).map(|(r, _)| r.type_), Some(2));
        crate::chest_store::test_clear_bank(250, 0);
    }
}

#[cfg(test)]
mod grab_tests {
    use super::*;

    #[test]
    fn grab_items_is_one_service_into_the_world_item_pump() {
        let rows = vec![PlayerItemRow::default(); 0];
        let _ = rows;
        let args = PlayerCommand { kind: PLAYER_ENTRY_GRAB_ITEMS as u16, ints: [3, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let (st, mut state, c) = crate::player::tests::run_entry(PLAYER_ENTRY_GRAB_ITEMS, args, PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!((st, c.kind, c.ints[0], c.ints[1]), (0, PLAYER_CMD_SERVICE, GRAB_SVC_RUN, 3));
        assert_eq!(player_item_rows(PLAYER_ENTRY_GRAB_ITEMS), 0);
        let (ps, ns, js) = crate::player::tests::tables_empty();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &js, items: &[] };
        let mut rng = UnifiedRandom::new(1);
        let c = advance(&mut state, Some(&PlayerHostResult::default()), &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, PLAYER_CMD_DONE);
    }
}

#[cfg(test)]
mod misc_tests {
    use super::*;

    /// Plan 72 10b-8 part 5 (a): `UpdateMiscCounter` counts 0..300 (the entry and the inline body step are one function), and
    /// `CanConsumeConsumableItem` answers true whatever the item row (pristine 5488).
    #[test]
    fn misc_counter_wraps_at_300_and_consume_answers_true() {
        for (before, after) in [(0, 1), (298, 299), (299, 0)] {
            let r = PlayerRecord { misc_counter: before, ..PlayerRecord::default() };
            let (st, state, c) = crate::player::tests::run_entry(PLAYER_ENTRY_UPDATE_MISC_COUNTER, PlayerCommand::default(), r, PlayerFacts::default(), PlayerWorldInput::default());
            assert_eq!((st, c.kind, { state.record.misc_counter }), (0, PLAYER_CMD_DONE, after));
        }
        for row in [-1, 0, 57] {
            let args = PlayerCommand { kind: PLAYER_ENTRY_CAN_CONSUME_CONSUMABLE_ITEM as u16, ints: [row, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
            let (st, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_CAN_CONSUME_CONSUMABLE_ITEM, args, PlayerRecord::default(), PlayerFacts::default(), PlayerWorldInput::default());
            assert_eq!((st, c.kind, c.ints[0]), (0, PLAYER_CMD_DONE, 1));
        }
        assert!(admits(PLAYER_ENTRY_UPDATE_MISC_COUNTER) && admits(PLAYER_ENTRY_CAN_CONSUME_CONSUMABLE_ITEM));
    }

    /// Plan 72 10b-8 part 5 (a) stop 1: `UpdateBootVisualEffects` (pristine 37054), one case per item type of the switch.
    #[test]
    fn boot_visual_effects_follow_the_switch_and_cancel_the_dashes() {
        let mut r = PlayerRecord { sail_dash: 1, cold_dash: 1, desert_dash: 1, fairy_boots: 1, hellfire_treads: 1, ..PlayerRecord::default() };
        update_boot_visual_effects(&mut r, 54);
        assert_eq!(({ r.sail_dash }, { r.cold_dash }, { r.desert_dash }, { r.fairy_boots }, { r.hellfire_treads }, { r.vanity_rocket_boots }), (0, 0, 0, 0, 0, 0));
        update_boot_visual_effects(&mut r, 128);
        assert_eq!({ r.vanity_rocket_boots }, 1);
        update_boot_visual_effects(&mut r, 405);
        assert_eq!({ r.vanity_rocket_boots }, 2);
        update_boot_visual_effects(&mut r, 4874);
        assert_eq!(({ r.vanity_rocket_boots }, { r.hellfire_treads }), (5, 1));
        update_boot_visual_effects(&mut r, 1862);
        assert_eq!(({ r.vanity_rocket_boots }, { r.hellfire_treads }), (3, 0), "the cancel clears hellfire treads");
        update_boot_visual_effects(&mut r, 5000);
        assert_eq!({ r.vanity_rocket_boots }, 4);
        update_boot_visual_effects(&mut r, 3200);
        assert_eq!(({ r.sail_dash }, { r.vanity_rocket_boots }), (1, 4), "sail dash leaves the rocket value alone");
        update_boot_visual_effects(&mut r, 1579);
        assert_eq!(({ r.sail_dash }, { r.cold_dash }), (0, 1));
        update_boot_visual_effects(&mut r, 4055);
        assert_eq!(({ r.cold_dash }, { r.desert_dash }), (0, 1));
        update_boot_visual_effects(&mut r, 3993);
        assert_eq!(({ r.desert_dash }, { r.fairy_boots }, { r.vanity_rocket_boots }), (0, 1, 2));
        // An item outside the switch changes nothing.
        let before = r;
        update_boot_visual_effects(&mut r, 1);
        assert_eq!(({ r.fairy_boots }, { r.vanity_rocket_boots }), (before.fairy_boots, before.vanity_rocket_boots));
        assert!(admits(PLAYER_ENTRY_UPDATE_BOOT_VISUAL_EFFECTS));
        assert_eq!(player_item_rows(PLAYER_ENTRY_UPDATE_BOOT_VISUAL_EFFECTS), PLAYER_ITEM_ROWS);
    }
}
