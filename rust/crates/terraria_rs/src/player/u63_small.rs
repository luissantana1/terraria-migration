//! Plan 72 10b-8 part 5 (a), last stop: the small `Player` methods that were CALLs, as inline Rust functions the callers run in their own
//! phase (no entry of their own: the managed method stays for the managed callers). Each is statement for statement from pristine
//! Player.cs; where a method has a rare branch that is presentation (sound, dust, particle requests) the function is a **fast path**: it
//! returns `true` *without having changed anything* when the managed method must run, and the caller yields the old CALL then (the
//! same state in, the same managed body, so the result is exactly pristine's).
//!
//! Update_SnakeBand (28638), Update_AmmoCycler (28646), Update_SentryBackpack (28654), Update_HarpyCharm (28662; the spent tick, `HarpyCharmEffect`, is
//! the managed one), Update_SnappingStone (28611; the recharge tick is the managed one), Update_TimerCrit (28535; the tick that reaches full
//! charge with the accessory on is the managed one), UpdateReleaseUseTile (29478), UpdateFishingBobber (37023),
//! Update_AdjustTileTargetForDisplayJars (28728) and the plain case of RotatedRelativePoint (4209: not sitting, not sleeping).

use super::*;

/// `Player.HealEffect(amount, broadcast: true)` as a presentation (host: `CombatText.NewText` over the player's rectangle, then the
/// `NetMessage.SendData(35, ..)` when `netMode == 1 && whoAmI == myPlayer`): ints[1] = amount. Every caller passes broadcast = true.
pub const PRES_HEAL_EFFECT: i32 = player_unit_id(63, 500);

pub fn heal_effect(amount: i32) -> PlayerCommand {
    let mut c = presentation(PRES_HEAL_EFFECT);
    c.ints[1] = amount;
    c
}

/// Services of unit 63 (host: `PlayerUnit63Small.cs`).
pub const S63_ZONE_SHIMMER: i32 = player_unit_id(63, 0);
pub const S63_SPAWN_FAELINGS: i32 = player_unit_id(63, 1);
pub const S63_BIG_MIMIC: i32 = player_unit_id(63, 2);
pub const S63_GAS_TRAP: i32 = player_unit_id(63, 3);
/// DoUnbreakableWallScan: ints[1], ints[2] = the player's center tile; `int_value` 0 when `Main.dualDungeonsSeed` is off, else 1 and
/// `bool_value` = `UnbreakableWallScan.InsideUnbreakableWalls(tile)`.
pub const S63_WALL_SCAN: i32 = player_unit_id(63, 4);
/// UpdatePet's filter: ints[1] = `miscEquips[0].buffType`, ints[2] = its item type; `int_value` bits 1 neither `Main.vanityPet` nor
/// `Main.lightPet`, 2 type 603 outside the collector's edition, 4 `hideMisc[0]`.
pub const S63_PET_FILTER: i32 = player_unit_id(63, 6);
/// `ClearGrapplingBlacklist()`.
pub const S63_CLEAR_BLACKLIST: i32 = player_unit_id(63, 7);
/// `UnbreakableWallScan.NetModule.BroadcastChange(this)`.
pub const S63_WALL_BROADCAST: i32 = player_unit_id(63, 5);

/// `Update_SnakeBand()`.
pub fn snake_band(r: &mut PlayerRecord) {
    if r.repeat_whips_reset_cooldown > 0 {
        r.repeat_whips_reset_cooldown -= 1;
        if r.repeat_whips_reset_cooldown == 0 {
            r.repeat_whip_swings = -1;
        }
    }
}

/// `Update_AmmoCycler()`.
pub fn ammo_cycler(r: &mut PlayerRecord) {
    if r.ammo_cycling_cooldown > 0 {
        r.ammo_cycling_cooldown -= 1;
        if r.ammo_cycling_cooldown == 0 {
            r.ammo_cycling_offset = 0;
        }
    }
}

/// `Update_SentryBackpack()`.
pub fn sentry_backpack(r: &mut PlayerRecord) {
    if r.acc_sentry_backpack_grab_cooldown > 0 {
        r.acc_sentry_backpack_grab_cooldown -= 1;
    }
}

/// `Update_HarpyCharm()`: true (nothing changed) when the cooldown is spent: `HarpyCharmEffect()` is the managed method.
pub fn harpy_charm(r: &mut PlayerRecord) -> bool {
    if r.acc_harpy_charm_cooldown > 0 {
        r.acc_harpy_charm_cooldown -= 1;
        false
    } else {
        true
    }
}

/// `Update_SnappingStone()`: true (nothing changed) when this tick is the recharge (cooldown 1 -> 0 plays sound and particles).
pub fn snapping_stone(r: &mut PlayerRecord) -> bool {
    if r.acc_snapping_stone_cooldown <= 0 {
        return false;
    }
    if r.acc_snapping_stone_cooldown == 1 {
        return true;
    }
    r.acc_snapping_stone_cooldown -= 1;
    false
}

/// `Update_TimerCrit()`: true (nothing changed) when this tick reaches full charge with `accTimerCrit` (sound and dust).
pub fn timer_crit(r: &mut PlayerRecord) -> bool {
    let num = 1000.0f32;
    if !(r.acc_timer_crit_charge < num) {
        return false;
    }
    if r.acc_timer_crit_charge < 0.0 {
        r.acc_timer_crit_charge += 1.0;
        return false;
    }
    // UsingOrReusingItem: itemAnimation > 0 || reuseDelay > 0 || channel || pendingItemReuse.
    let using = r.item_animation > 0 || r.reuse_delay > 0 || r.channel != 0 || r.pending_item_reuse != 0;
    let speed = (r.velocity_x * r.velocity_x + r.velocity_y * r.velocity_y).sqrt();
    let num5 = 3.0f32 + (if using { 0.0f32 } else { 3.0f32 }) + (if speed < 0.1 { 3.0f32 } else { 0.0f32 });
    let next = r.acc_timer_crit_charge + num5;
    if next >= num {
        if r.acc_timer_crit != 0 {
            return true;
        }
        r.acc_timer_crit_charge = num;
        return false;
    }
    r.acc_timer_crit_charge = next;
    false
}

/// `ArmorIDs.Wing.Sets.Stats[id]` (`WingStatsInitializer.Load`): (flyTime, accRunSpeedOverride, accRunAccelerationMult, hasDownHoverStats,
/// downHoverSpeedOverride, downHoverAccelerationMult). An unset entry is `default(WingStats)` (all zero).
pub type WingStatsRow = (i32, f32, f32, bool, f32, f32);

/// `Player.GetWingStats(int wingID)` (14438).
pub fn get_wing_stats(wing_id: i32) -> WingStatsRow {
    if wing_id <= 0 || wing_id >= 52 {
        return (0, 0.0, 0.0, false, 0.0, 0.0);
    }
    let (s4, s5, s6, s7, s8, s9) = (6.25f32, 6.5f32, 6.75f32, 7.0f32, 7.5f32, 8.0f32);
    let w = |t: i32, sp: f32| (t, sp, 1.0f32, false, -1.0f32, 1.0f32);
    let (t1, t2, t3, t4, t5, t6, t7) = (25, 100, 130, 150, 160, 170, 180);
    match wing_id {
        46 => w(t1, 3.0),
        1 | 2 => w(t2, s4),
        25 | 7 | 6 | 10 => w(t3, s6),
        4 => w(t4, s5),
        15 | 5 | 14 | 9 | 13 => w(t5, s8),
        11 | 8 | 27 | 24 => w(t6, s8),
        22 => (t6, s5, 1.0, true, 10.0, 10.0),
        21 | 20 | 12 | 23 => w(t7, s8),
        26 => (t7, s9, 2.0, false, -1.0, 1.0),
        45 => (t7, s9, 4.5, true, 16.0, 16.0),
        37 => (t4, s7, 2.5, true, 12.0, 12.0),
        44 => (t4, s9, 2.0, false, -1.0, 1.0),
        29 | 32 => (t7, 9.0, 2.5, false, -1.0, 1.0),
        30 | 31 => (t7, s5, 1.5, true, 12.0, 12.0),
        48 | 49 => w(t4, s7),
        3 | 16..=19 | 28 | 33..=36 | 38..=43 | 47 | 50 | 51 => w(t4, s7),
        _ => (0, 0.0, 0.0, false, 0.0, 0.0),
    }
}

/// The host-answer shape of the old CALL 134 (`ints[0]` FlyTime, floats 0..=4).
pub fn wing_stats_answer(h: &mut PlayerHostResult, id: i32) {
    let s = get_wing_stats(id);
    h.ints[0] = s.0;
    h.floats[0] = s.1;
    h.floats[1] = s.2;
    h.floats[2] = s.3 as i32 as f32;
    h.floats[3] = s.4;
    h.floats[4] = s.5;
}

/// `UpdateReleaseUseTile()`.
pub fn release_use_tile(r: &mut PlayerRecord) {
    let mut flag = r.tile_interact_attempted == 0;
    if r.lock_tile_interactions_timer > 0 && r.release_use_tile == 0 {
        flag = false;
    }
    if r.mouse_interface != 0 {
        flag = false;
    }
    r.release_use_tile = flag as u8;
    if r.lock_tile_interactions_timer > 0 {
        r.lock_tile_interactions_timer -= 1;
    }
}

/// `UpdateFishingBobber(Item item)` for `item.type`.
pub fn fishing_bobber(r: &mut PlayerRecord, item_type: i32) {
    if (5139..=5146).contains(&item_type) {
        r.override_fishing_bobber = 986 + (item_type - 5139);
    }
}

/// `RotatedRelativePoint(pos, reverseRotation, addGfxOffY, pushFromOriginHack)` when the player is neither sleeping nor sitting (those add
/// the helper classes' offset tables: the caller yields the CALL then). `None` for those; the point otherwise.
pub fn rotated_relative_point(r: &PlayerRecord, f: &PlayerFacts, pos: (f32, f32), reverse: bool, add_gfx_off_y: bool, push_hack: i32) -> Option<(f32, f32)> {
    if f.helper(PLAYER_HELPER_SLEEPING) || f.helper(PLAYER_HELPER_SITTING) {
        return None;
    }
    let num = if reverse { 0.0f32 - r.full_rotation } else { r.full_rotation };
    // Bottom = position + (width / 2, height).
    let bottom = (r.position_x + r.width as f32 / 2.0, r.position_y + r.height as f32);
    let vector = (bottom.0 + 0.0, bottom.1 + r.gfx_off_y);
    let offset = if f.mount_active() { f.mount_player_offset } else { 0 };
    let num2 = (offset / 2 + 4 + push_hack) as f32;
    let (rx, ry) = crate::npc::rotated_by(0.0, num2, num as f64);
    let vector2 = (0.0 + rx, -num2 + ry);
    let mut p = pos;
    if add_gfx_off_y {
        p.1 += r.gfx_off_y;
    }
    let (qx, qy) = crate::npc::rotated_by(p.0 - vector.0, p.1 - vector.1, num as f64);
    Some((vector.0 + qx + vector2.0, vector.1 + qy + vector2.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_cooldowns_tick_like_pristine() {
        let mut r = PlayerRecord { repeat_whips_reset_cooldown: 1, repeat_whip_swings: 4, ammo_cycling_cooldown: 2, ammo_cycling_offset: 3, acc_sentry_backpack_grab_cooldown: 1, ..PlayerRecord::default() };
        snake_band(&mut r);
        ammo_cycler(&mut r);
        sentry_backpack(&mut r);
        assert_eq!(({ r.repeat_whips_reset_cooldown }, { r.repeat_whip_swings }, { r.ammo_cycling_cooldown }, { r.ammo_cycling_offset }, { r.acc_sentry_backpack_grab_cooldown }), (0, -1, 1, 3, 0));
        ammo_cycler(&mut r);
        assert_eq!(({ r.ammo_cycling_cooldown }, { r.ammo_cycling_offset }), (0, 0));
        let mut h = PlayerRecord { acc_harpy_charm_cooldown: 2, ..PlayerRecord::default() };
        assert!(!harpy_charm(&mut h) && { h.acc_harpy_charm_cooldown } == 1);
        harpy_charm(&mut h);
        assert!(harpy_charm(&mut h), "spent: HarpyCharmEffect is next");
    }

    #[test]
    fn the_rare_ticks_leave_the_state_to_the_managed_method() {
        let mut r = PlayerRecord { acc_snapping_stone_cooldown: 2, ..PlayerRecord::default() };
        assert!(!snapping_stone(&mut r) && { r.acc_snapping_stone_cooldown } == 1);
        assert!(snapping_stone(&mut r) && { r.acc_snapping_stone_cooldown } == 1, "the recharge tick is untouched");
        let mut t = PlayerRecord { acc_timer_crit_charge: 995.0, acc_timer_crit: 1, ..PlayerRecord::default() };
        assert!(timer_crit(&mut t) && { t.acc_timer_crit_charge } == 995.0, "reaching full charge with the accessory: managed");
        t.acc_timer_crit = 0;
        assert!(!timer_crit(&mut t) && { t.acc_timer_crit_charge } == 1000.0);
        let mut u = PlayerRecord { acc_timer_crit_charge: 10.0, item_animation: 5, ..PlayerRecord::default() };
        timer_crit(&mut u);
        assert_eq!({ u.acc_timer_crit_charge }, 10.0 + 3.0 + 0.0 + 3.0, "using the item adds nothing, standing still adds 3");
        let mut n = PlayerRecord { acc_timer_crit_charge: -3.0, ..PlayerRecord::default() };
        timer_crit(&mut n);
        assert_eq!({ n.acc_timer_crit_charge }, -2.0);
    }

    #[test]
    fn release_use_tile_and_the_fishing_bobber_follow_pristine() {
        let mut r = PlayerRecord { tile_interact_attempted: 0, lock_tile_interactions_timer: 2, release_use_tile: 0, ..PlayerRecord::default() };
        release_use_tile(&mut r);
        assert_eq!(({ r.release_use_tile }, { r.lock_tile_interactions_timer }), (0, 1), "locked and not released: stays 0");
        let mut r = PlayerRecord { tile_interact_attempted: 0, mouse_interface: 1, ..PlayerRecord::default() };
        release_use_tile(&mut r);
        assert_eq!({ r.release_use_tile }, 0);
        let mut r = PlayerRecord::default();
        release_use_tile(&mut r);
        assert_eq!({ r.release_use_tile }, 1);
        let mut b = PlayerRecord::default();
        fishing_bobber(&mut b, 5143);
        assert_eq!({ b.override_fishing_bobber }, 990);
        fishing_bobber(&mut b, 5147);
        assert_eq!({ b.override_fishing_bobber }, 990, "other items leave it");
    }

    #[test]
    fn the_rotated_point_is_the_plain_offset_without_rotation_and_defers_for_sitting() {
        let r = PlayerRecord { position_x: 100.0, position_y: 200.0, width: 20, height: 42, gfx_off_y: 2.0, ..PlayerRecord::default() };
        let f = PlayerFacts::default();
        // fullRotation 0: pos + (0, gfxOffY) + (0, -num2 + num2 rotated by 0).
        let p = rotated_relative_point(&r, &f, (110.0, 220.0), false, true, 0).unwrap();
        assert_eq!(p, (110.0, 222.0));
        let p = rotated_relative_point(&r, &f, (110.0, 220.0), false, false, 0).unwrap();
        assert_eq!(p, (110.0, 220.0));
        let mut sit = f;
        sit.helper_flags |= PLAYER_HELPER_SITTING;
        assert!(rotated_relative_point(&r, &sit, (0.0, 0.0), false, true, 0).is_none());
    }
}
