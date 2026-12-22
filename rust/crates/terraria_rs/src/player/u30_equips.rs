//! ABI 34 unit 30 `equips`. **Ported** (integration gate I4): every entry of the unit.
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_UPDATE_EQUIPS` (480): `UpdateEquips(int i)` (**ported**, phases 0..=26)
//! * `PLAYER_ENTRY_GRANT_PREFIX_BENEFITS` (481): `GrantPrefixBenefits(Item item)` (**ported**)
//! * `PLAYER_ENTRY_APPLY_EQUIP_VANITY` (482): `ApplyEquipVanity(int itemSlot, Item currentItem)` (**ported**, phases 0..=6)
//! * `PLAYER_ENTRY_IS_ITEM_SLOT_UNLOCKED` (483): `IsItemSlotUnlockedAndUsable(int slot) -> bool` (**ported**)
//! * `PLAYER_ENTRY_REFRESH_INFO_ACCS_FROM_ITEM_TYPE` (484): `RefreshInfoAccsFromItemType(int accType)` (**ported**)
//! * `PLAYER_ENTRY_REFRESH_MECHANICAL_ACCS` (485): `RefreshMechanicalAccsFromItemType(int accType)` (**ported**)
//! * `PLAYER_ENTRY_REFRESH_AUTO_KITING` (486): `RefreshAutoKitingFromItemTypeAndSlot(int accType, int slot)` (**ported**)
//! * `PLAYER_ENTRY_REFRESH_INFO_ACCS_FROM_TEAM` (487): `RefreshInfoAccsFromTeamPlayers()` (**ported**; the team loop is CALL 640)
//! * `PLAYER_ENTRY_CAN_USE_STRESS_BALL` (488): `CanUseStressBall() -> bool` (**ported**)
//! * `PLAYER_ENTRY_SPAWN_HALLUCINATION` (489): `SpawnHallucination(Item item)` (**ported**; the cooldown draw is native,
//!   the candidate search and the projectile are CALL 646)
//!
//! Source (pristine Player.cs): UpdateEquips 12987-13199, UpdateEquips_CanItemGrantBenefits 12964-12985, IsItemSlotUnlockedAndUsable 12668-12693,
//! RefreshInfoAccsFromTeamPlayers 12741-12814, RefreshInfoAccsFromItemType 12816-12892, RefreshMechanicalAccsFromItemType 12894-12936,
//! RefreshAutoKitingFromItemTypeAndSlot 12938-12944, GrantPrefixBenefits 14052-14146, SpawnHallucination 14148-14176,
//! DoBootsEffect 14178-14186, ApplyEquipVanity 14298-14345, CanUseStressBall 14447-14471.
//!
//! Managed statements (CALLs, plan 58 I4): the team loop (640), the bank4 loop (641), `mount.UpdateAfterEquips` (642),
//! `dpsEnd = DateTime.Now` (643), `TileID.Sets.Torches` (644), `SceneMetrics.HasClock` (645), the post-cooldown part of
//! SpawnHallucination (646), `ItemID.Sets.IsAKite[type]` for an int type (647). The vanity and armor CALLs are the existing
//! ones (561, 562, 571-573, 576, 591) and the armor entries 496 / 512 (nested native entries).
//!
//! Ids: presentation and service `player_unit_id(30, 0..=999)` = 230000..=230999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit30Equips.cs` (`PresentationUnit30` / `ServiceUnit30`).
//!
//! Item rows: the inventory rows 0..=58 (strict: a missing row is `PLAYER_ERR_TABLE`); the effective armor rows
//! `PLAYER_ITEM_ROW_ARMOR + k` (lenient: a row that maps no item reads as air, like `GetEffectiveArmor(k)` on an empty slot).

use super::*;
use super::u11_liquid::should_float_in_water;
use crate::chest_store::{bank_len, bank_row, BANK_VOID};
use crate::item::id_sets::WORKS_IN_VOID_BAG;

/// `ItemID.Count` (vanilla, 6196; the same constant as smart_cursor.rs).
const VANILLA_ITEM_COUNT: i32 = 6196;

/// Every entry of the unit is ported.
pub const ADMITTED: bool = true;

/// Per-entry admission (a finished entry may be admitted before the whole unit).
pub fn admits(entry: i32) -> bool {
    ADMITTED
        || matches!(
            entry,
            PLAYER_ENTRY_IS_ITEM_SLOT_UNLOCKED
                | PLAYER_ENTRY_UPDATE_EQUIPS
                | PLAYER_ENTRY_GRANT_PREFIX_BENEFITS
                | PLAYER_ENTRY_APPLY_EQUIP_VANITY
                | PLAYER_ENTRY_REFRESH_INFO_ACCS_FROM_ITEM_TYPE
                | PLAYER_ENTRY_REFRESH_MECHANICAL_ACCS
                | PLAYER_ENTRY_REFRESH_AUTO_KITING
                | PLAYER_ENTRY_REFRESH_INFO_ACCS_FROM_TEAM
                | PLAYER_ENTRY_CAN_USE_STRESS_BALL
                | PLAYER_ENTRY_SPAWN_HALLUCINATION
        )
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.args.kind as i32 {
        PLAYER_ENTRY_UPDATE_EQUIPS => update_equips(state, host, ctx),
        PLAYER_ENTRY_GRANT_PREFIX_BENEFITS => {
            let (item, _) = rec_or_air(ctx, ArgReader::args(state).item()?);
            grant_prefix_benefits(&mut state.record, item.prefix as i32);
            finish(state, done())
        }
        PLAYER_ENTRY_APPLY_EQUIP_VANITY => apply_equip_vanity(state, host, ctx),
        PLAYER_ENTRY_IS_ITEM_SLOT_UNLOCKED => is_item_slot_unlocked(state),
        PLAYER_ENTRY_REFRESH_INFO_ACCS_FROM_ITEM_TYPE => {
            let t = ArgReader::args(state).int()?;
            refresh_info_accs(&mut state.record, t);
            finish(state, done())
        }
        PLAYER_ENTRY_REFRESH_MECHANICAL_ACCS => {
            let t = ArgReader::args(state).int()?;
            refresh_mechanical_accs(&mut state.record, t);
            finish(state, done())
        }
        PLAYER_ENTRY_REFRESH_AUTO_KITING => refresh_auto_kiting_entry(state, host),
        PLAYER_ENTRY_REFRESH_INFO_ACCS_FROM_TEAM => refresh_info_accs_from_team(state, host),
        PLAYER_ENTRY_CAN_USE_STRESS_BALL => can_use_stress_ball(state, ctx),
        PLAYER_ENTRY_SPAWN_HALLUCINATION => spawn_hallucination(state, host, rng),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Shared helpers.

/// The host's boolean answer to the last CALL (`bool_value`).
fn host_bool(host: Option<&PlayerHostResult>) -> bool {
    host.map(|h| h.bool_value != 0).unwrap_or(false)
}

/// Item row `row` (strict: an inventory row must exist).
fn rec_at(ctx: &PlayerContext, row: i32) -> Result<(ItemRecord, u64), i32> {
    let v = ctx.item(row).ok_or(PLAYER_ERR_TABLE)?;
    Ok((v.record, v.sets))
}

/// Item row `row`, or air when the row maps no item (an effective armor slot with no item object).
fn rec_or_air(ctx: &PlayerContext, row: i32) -> (ItemRecord, u64) {
    match ctx.item(row) {
        Some(v) => (v.record, v.sets),
        None => (ItemRecord::default(), 0),
    }
}

/// `IsItemSlotUnlockedAndUsable(int slot)` (pristine 12668).
pub(super) fn slot_unlocked(r: &PlayerRecord, input: &PlayerWorldInput, slot: i32) -> bool {
    match slot {
        8 | 18 => {
            if r.extra_accessory != 0 {
                if !input.has(PLAYER_WORLD_EXPERT) { input.has(PLAYER_WORLD_GAME_MENU) } else { true }
            } else {
                false
            }
        }
        9 | 19 => {
            if !input.has(PLAYER_WORLD_MASTER) { input.has(PLAYER_WORLD_GAME_MENU) } else { true }
        }
        _ => true,
    }
}

/// `UpdateEquips_CanItemGrantBenefits(int itemSlot, Item item)` (pristine 12964).
fn can_grant_benefits(slot: i32, item: &ItemRecord) -> bool {
    match slot {
        0 => item.head_slot > -1,
        1 => item.body_slot > -1,
        2 => item.leg_slot > -1,
        3..=9 => item.accessory != 0,
        _ => true,
    }
}

/// `IsConsideredStandingStill` (pristine 3307): both velocity components below 0.05 in magnitude.
pub(super) fn standing_still(r: &PlayerRecord) -> bool {
    (r.velocity_x.abs() as f64) < 0.05 && (r.velocity_y.abs() as f64) < 0.05
}

/// `RefreshInfoAccsFromItemType(int accType)` (pristine 12816).
pub fn refresh_info_accs(r: &mut PlayerRecord, t: i32) {
    if t == 5574 {
        r.has_luck_lucky_clover = 1;
    }
    if t == 5575 {
        r.has_luck_wilted_clover = 1;
    }
    if t == 5576 {
        r.has_luck_raven_feather = 1;
    }
    if (t == 15 || t == 707) && r.acc_watch < 1 {
        r.acc_watch = 1;
    }
    if (t == 16 || t == 708) && r.acc_watch < 2 {
        r.acc_watch = 2;
    }
    if (t == 17 || t == 709) && r.acc_watch < 3 {
        r.acc_watch = 3;
    }
    if t == 393 {
        r.acc_compass = 1;
    }
    if t == 18 {
        r.acc_depth_meter = 1;
    }
    if matches!(t, 395 | 3123 | 3124 | 5358 | 5359 | 5360 | 5361) {
        r.acc_watch = 3;
        r.acc_depth_meter = 1;
        r.acc_compass = 1;
    }
    if matches!(t, 3120 | 3036 | 3123 | 3124 | 5358 | 5359 | 5360 | 5361) {
        r.acc_fish_finder = 1;
    }
    if matches!(t, 3037 | 3036 | 3123 | 3124 | 5358 | 5359 | 5360 | 5361) {
        r.acc_weather_radio = 1;
    }
    if matches!(t, 3096 | 3036 | 3123 | 3124 | 5358 | 5359 | 5360 | 5361) {
        r.acc_calendar = 1;
    }
    if matches!(t, 3084 | 3122 | 3123 | 3124 | 5358 | 5359 | 5360 | 5361) {
        r.acc_third_eye = 1;
    }
    if matches!(t, 3095 | 3122 | 3123 | 3124 | 5358 | 5359 | 5360 | 5361) {
        r.acc_jar_of_souls = 1;
    }
    if matches!(t, 3118 | 3122 | 3123 | 3124 | 5358 | 5359 | 5360 | 5361) {
        r.acc_critter_guide = 1;
    }
    if matches!(t, 3099 | 3121 | 3123 | 3124 | 5358 | 5359 | 5360 | 5361) {
        r.acc_stopwatch = 1;
    }
    if matches!(t, 3102 | 3121 | 3123 | 3124 | 5358 | 5359 | 5360 | 5361) {
        r.acc_ore_finder = 1;
    }
    if matches!(t, 3119 | 3121 | 3123 | 3124 | 5358 | 5359 | 5360 | 5361) {
        r.acc_dream_catcher = 1;
    }
}

/// `RefreshMechanicalAccsFromItemType(int accType)` (pristine 12894).
pub fn refresh_mechanical_accs(r: &mut PlayerRecord, t: i32) {
    if t == 3619 || t == 3611 {
        r.info_acc_mech_show_wires = 1;
    }
    if t == 486 || t == 3611 {
        r.ruler_line = 1;
    }
    if t == 2799 || t == 3611 {
        r.ruler_grid = 1;
    }
    if matches!(t, 2216 | 3061 | 5126) {
        r.auto_paint = 1;
    }
    if t == 3624 {
        r.auto_actuator = 1;
    }
    if t == 4346 {
        r.prevent_all_item_pickups = 1;
    }
    if matches!(t, 4767 | 5323) {
        r.dont_hurt_critters = 1;
    }
    if matches!(t, 5309 | 5323) {
        r.dont_hurt_nature = 1;
    }
    if t == 5095 {
        r.has_lucy_the_axe = 1;
    }
    if t == 6190 {
        r.old_style_parkour = 1;
    }
}

/// `RefreshAutoKitingFromItemTypeAndSlot(int accType, int slot)` (pristine 12938); `is_kite` = `ItemID.Sets.IsAKite[accType]`.
fn refresh_auto_kiting(r: &mut PlayerRecord, is_kite: bool, slot: i32) {
    if r.selected_kite <= -1 && is_kite {
        r.selected_kite = slot;
    }
}

/// `GrantPrefixBenefits(Item item)` (pristine 14052): the prefix's stat bonuses.
fn grant_prefix_benefits(r: &mut PlayerRecord, prefix: i32) {
    match prefix {
        62 => r.stat_defense += 1,
        63 => r.stat_defense += 2,
        64 => r.stat_defense += 3,
        65 => r.stat_defense += 4,
        66 => r.stat_mana_max2 += 20,
        67 => {
            r.melee_crit += 2;
            r.ranged_crit += 2;
            r.magic_crit += 2;
        }
        68 => {
            r.melee_crit += 4;
            r.ranged_crit += 4;
            r.magic_crit += 4;
        }
        69 | 70 | 71 | 72 => {
            let v = match prefix {
                69 => 0.01f32,
                70 => 0.02f32,
                71 => 0.03f32,
                _ => 0.04f32,
            };
            r.melee_damage += v;
            r.ranged_damage += v;
            r.magic_damage += v;
            r.minion_damage += v;
        }
        73 => r.move_speed += 0.01f32,
        74 => r.move_speed += 0.02f32,
        75 => r.move_speed += 0.03f32,
        76 => r.move_speed += 0.04f32,
        77 => r.melee_speed += 0.01f32,
        78 => r.melee_speed += 0.02f32,
        79 => r.melee_speed += 0.03f32,
        80 => r.melee_speed += 0.04f32,
        _ => {}
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// UpdateEquips(int i) (pristine 12987). Phases (state.phase): 0 head; 1 inventory loop (scratch[0] = j, scratch[1] =
// the Football/Eyebrella-flag `flag`); 2 inventory[58]; 3 armor loop (scratch[2] = k); 4 after GrantArmorBenefits (CALL
// 1496); 5 bank4 (CALL 641 when flag); 6 after it; 7 reset of the equipped flags; 8 the ApplyEquipFunctional loop
// (scratch[2] = m, CALL 1512); 9 after it; 10 the additive accessory block; 11 the ApplyEquipVanity loop (scratch[2] = n,
// CALL 1482); 12 after it; 13 the wet/flipper and the clock check; 14 after the clock CALL 645; 15 the tile speed torch
// check; 16 after the torch CALL 644; 17 chisel, wall speed, tile range, third eye; 18 team loop (CALL 640); 19 luck and
// the DPS timer; 20 after the DPS CALL 643; 21 raisable shield and the eyebrella rain; 22 after the rain CALL 576; 23
// rocket boots; 24 luck sync; 25 mount (CALL 642); 26 DONE.

fn update_equips(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    loop {
        match state.phase {
            0 => {
                let facts = state.facts;
                let (held, _) = rec_at(ctx, facts.selected_item)?;
                if held.type_ == 277 && (!facts.mount_active() || facts.mount_flags & PLAYER_MOUNT_CART == 0) {
                    state.record.trident = 1;
                }
                refresh_auto_kiting(&mut state.record, facts.held_flags & PLAYER_HELD_IS_A_KITE != 0, facts.selected_item);
                state.scratch[0] = 0;
                state.scratch[1] = 0;
                state.phase = 1;
            }
            1 => {
                let j = state.scratch[0];
                if j >= 58 {
                    state.phase = 2;
                    continue;
                }
                let (rec, sets) = rec_at(ctx, j)?;
                let t = rec.type_;
                refresh_info_accs(&mut state.record, t);
                refresh_mechanical_accs(&mut state.record, t);
                refresh_auto_kiting(&mut state.record, sets & PLAYER_ITEM_SET_IS_A_KITE != 0, j);
                if t == 4743 {
                    state.record.has_football = 1;
                }
                if t == 4131 {
                    state.scratch[1] = 1;
                }
                state.scratch[0] = j + 1;
            }
            2 => {
                let (rec, _) = rec_at(ctx, 58)?;
                if rec.type_ == 4743 {
                    state.record.has_football = 1;
                }
                state.scratch[2] = 0;
                state.phase = 3;
            }
            3 => {
                let k = state.scratch[2];
                if k >= 10 {
                    state.phase = 5;
                    continue;
                }
                let row = PLAYER_ITEM_ROW_ARMOR + k;
                let (rec, _) = rec_or_air(ctx, row);
                let input = state.input;
                if rec.type_ != 0 && slot_unlocked(&state.record, &input, k) && (rec.expert_only == 0 || input.has(PLAYER_WORLD_EXPERT)) && can_grant_benefits(k, &rec) {
                    if rec.accessory != 0 {
                        grant_prefix_benefits(&mut state.record, rec.prefix as i32);
                    }
                    return yield_at(state, 4, OutWriter::call_entry(PLAYER_ENTRY_GRANT_ARMOR_BENEFITS).item(row).build()?);
                }
                state.scratch[2] = k + 1;
            }
            4 => {
                state.scratch[2] += 1;
                state.phase = 3;
            }
            5 => {
                // The bank4 loop (pristine 13000-13008) when the flag is set: the count, then each row's type and whether it
                // works in the void bag. Plan 70 8d2e part B: the rows are read from the native store (CALLs 677 and 641 retired;
                // the store is flushed before each native walk segment); the refresh helpers run natively (ABI 34 gate I9 audit).
                if state.scratch[1] != 0 {
                    state.scratch[3] = bank_len(state.record.who_am_i, BANK_VOID) as i32;
                    state.scratch[4] = 0;
                    state.phase = 28;
                    continue;
                }
                state.phase = 7;
            }
            6 => state.phase = 7,
            28 => {
                if state.scratch[4] >= state.scratch[3] {
                    state.phase = 7;
                    continue;
                }
                // pristine: `bank4.item[a1].type`; the loop refreshes when the type is out of range or works in the void bag.
                let ty = bank_row(state.record.who_am_i, BANK_VOID, state.scratch[4]).map(|(r, _)| r.type_).unwrap_or(0);
                if ty < 0 || ty > VANILLA_ITEM_COUNT || WORKS_IN_VOID_BAG.get(ty) != 0 {
                    refresh_info_accs(&mut state.record, ty);
                    refresh_mechanical_accs(&mut state.record, ty);
                }
                state.scratch[4] += 1;
            }
            7 => {
                let r = &mut state.record;
                r.equipped_any_wall_speed_acc = 0;
                r.equipped_any_tile_speed_acc = 0;
                r.equipped_any_tile_range_acc = 0;
                state.scratch[2] = 3;
                state.phase = 8;
            }
            8 => {
                let m = state.scratch[2];
                if m >= 10 {
                    state.phase = 10;
                    continue;
                }
                let input = state.input;
                if slot_unlocked(&state.record, &input, m) {
                    let row = PLAYER_ITEM_ROW_ARMOR + m;
                    return yield_at(state, 9, OutWriter::call_entry(PLAYER_ENTRY_APPLY_EQUIP_FUNCTIONAL).int(m).item(row).build()?);
                }
                state.scratch[2] = m + 1;
            }
            9 => {
                state.scratch[2] += 1;
                state.phase = 8;
            }
            10 => {
                let r = &mut state.record;
                if r.stress_ball != r.stress_ball_previous {
                    r.control_use_item = 0;
                    r.stress_ball_previous = r.stress_ball;
                }
                if r.acc_ammo_cycler_damage != 0 {
                    r.ranged_damage += 0.08f32;
                }
                if r.mana_flower != 0 {
                    let num = 0.08f32;
                    r.mana_cost -= num;
                }
                if r.acc_sharp_barb != 0 {
                    r.ranged_crit += 8;
                }
                if r.acc_silver_bracer != 0 {
                    let num3 = 0f32;
                    r.minion_damage += num3;
                    r.tag_effect_duration += 2f32;
                    r.max_tag_effects += 1;
                }
                if r.acc_mobius_strip != 0 {
                    r.max_tag_effects += 1;
                    r.whip_range_multiplier += 0.1f32;
                }
                if r.acc_wicked_armlet != 0 {
                    r.max_tag_effects += 1;
                }
                if r.acc_fishing_bobber != 0 {
                    r.fishing_skill += 10;
                }
                if r.sky_stone_effects != 0 {
                    r.life_regen += 2;
                    r.stat_defense += 4;
                    r.melee_speed += 0.1f32;
                    r.melee_damage += 0.1f32;
                    r.melee_crit += 2;
                    r.ranged_damage += 0.1f32;
                    r.ranged_crit += 2;
                    r.magic_damage += 0.1f32;
                    r.magic_crit += 2;
                    r.pick_speed -= 0.15f32;
                    r.minion_damage += 0.1f32;
                    r.minion_kb += 0.5f32;
                }
                if r.dd2_accessory != 0 {
                    r.minion_damage += 0.1f32;
                    r.max_turrets += 1;
                }
                state.scratch[2] = 13;
                state.phase = 11;
            }
            11 => {
                let n = state.scratch[2];
                if n >= 20 {
                    state.phase = 13;
                    continue;
                }
                let row = PLAYER_ITEM_ROW_ARMOR + n;
                let input = state.input;
                if slot_unlocked(&state.record, &input, n) {
                    return yield_at(state, 12, OutWriter::call_entry(PLAYER_ENTRY_APPLY_EQUIP_VANITY).int(n).item(row).build()?);
                }
                state.scratch[2] = n + 1;
            }
            12 => {
                state.scratch[2] += 1;
                state.phase = 11;
            }
            13 => {
                let input = state.input;
                let facts = state.facts;
                if state.record.wet != 0 && should_float_in_water(&state.record, &facts) {
                    state.record.acc_flipper = 1;
                }
                if state.record.who_am_i == input.my_player {
                    return yield_at(state, 14, call(PLAYER_CALL_SCENE_HAS_CLOCK));
                }
                state.phase = 15;
            }
            14 => {
                if host_bool(host) && state.record.acc_watch < 3 {
                    state.record.acc_watch += 1;
                }
                state.phase = 15;
            }
            15 => {
                if state.record.equipped_any_tile_speed_acc != 0 {
                    let create_tile = state.facts.held_create_tile;
                    if create_tile >= 0 {
                        return yield_at(state, 16, OutWriter::call(PLAYER_CALL_TILE_IS_TORCH).int(create_tile).build()?);
                    }
                }
                state.phase = 17;
            }
            16 => {
                if !host_bool(host) {
                    state.record.tile_speed += 0.5f32;
                }
                state.phase = 17;
            }
            17 => {
                let input = state.input;
                let r = &mut state.record;
                if r.chisel_speed != 0 {
                    r.pick_speed -= 0.25f32;
                }
                if r.equipped_any_wall_speed_acc != 0 {
                    r.wall_speed += 0.5f32;
                }
                if r.equipped_any_tile_range_acc != 0 && r.who_am_i == input.my_player {
                    state.statics.tile_range_x += 3;
                    state.statics.tile_range_y += 2;
                }
                if r.acc_third_eye == 0 {
                    r.acc_third_eye_counter = 0;
                }
                state.phase = 18;
            }
            18 => {
                // RefreshInfoAccsFromTeamPlayers (pristine 12741), native loop over the team (ABI 34 gate I9 decision 3).
                let input = state.input;
                if input.net_mode == 1 && state.record.who_am_i == input.my_player {
                    state.scratch[5] = 0;
                    state.scratch[6] = 19;
                    state.phase = 30;
                    continue;
                }
                state.phase = 19;
            }
            30 | 31 => {
                if let Some(c) = team_loop(state, host)? {
                    return Ok(c);
                }
            }
            19 => {
                let input = state.input;
                let mut dps_end = false;
                {
                    let r = &mut state.record;
                    if r.who_am_i == input.my_player {
                        if r.has_luck_lucky_clover != 0 {
                            r.equipment_based_luck_bonus += 0.03f32;
                        }
                        if r.has_luck_wilted_clover != 0 {
                            r.equipment_based_luck_bonus -= 0.1f32;
                        }
                        if r.has_luck_raven_feather != 0 {
                            r.equipment_based_luck_bonus -= 0.1f32;
                        }
                        if r.has_luck_lucky_horseshoe != 0 {
                            r.equipment_based_luck_bonus += 0.05f32;
                        }
                        if r.has_luck_lucky_coin != 0 {
                            r.equipment_based_luck_bonus += 0.05f32;
                        }
                    }
                    if r.acc_dream_catcher == 0 && r.dps_started != 0 {
                        r.dps_started = 0;
                        dps_end = true;
                    }
                }
                if dps_end {
                    return yield_at(state, 20, call(PLAYER_CALL_DPS_END_NOW));
                }
                state.phase = 21;
            }
            20 => state.phase = 21,
            21 => {
                let facts = state.facts;
                let (held, _) = rec_at(ctx, facts.selected_item)?;
                if held.type_ == 4760 && state.record.owned_projectile_counts[866] < 1 {
                    state.record.has_raisable_shield = 1;
                }
                let (a, _) = rec_or_air(ctx, PLAYER_ITEM_ROW_ARMOR);
                let (b, _) = rec_or_air(ctx, PLAYER_ITEM_ROW_ARMOR + 10);
                if a.type_ == 5101 || b.type_ == 5101 {
                    return yield_at(state, 22, call(PLAYER_CALL_DO_EYEBRELLA_RAIN_EFFECT));
                }
                state.phase = 23;
            }
            22 => {
                state.record.eyebrella_cloud = 1;
                state.phase = 23;
            }
            23 => {
                let (a, _) = rec_or_air(ctx, PLAYER_ITEM_ROW_ARMOR + 2);
                let (b, _) = rec_or_air(ctx, PLAYER_ITEM_ROW_ARMOR + 12);
                if a.type_ == 668 || b.type_ == 668 {
                    state.record.vanity_rocket_boots = 6;
                }
                state.phase = 24;
            }
            24 => {
                let r = &mut state.record;
                if r.last_equipment_based_luck_bonus != r.equipment_based_luck_bonus {
                    r.last_equipment_based_luck_bonus = r.equipment_based_luck_bonus;
                    r.luck_needs_sync = 1;
                }
                state.phase = 25;
            }
            25 => {
                // ABI 42: `if (mount.Active) mount.UpdateAfterEquips(this);` runs natively on the packed mount (was CALL
                // 642); the method's own `!_active` return covers the condition.
                let mut mount = state.statics.mount;
                mount.update_after_equips(&mut state.record).map_err(|_| PLAYER_ERR_MOUNT)?;
                state.statics.mount = mount;
                state.facts.mount_fly_time = mount.fly_time;
                return finish(state, done());
            }
            26 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// ApplyEquipVanity(int itemSlot, Item currentItem) (pristine 14298). Phases: 0 head (CALL 562 ApplyShader next); 1
// after the shader (boots flames CALL 591 when its condition holds); 2 music box (561); 3 boot visuals (571); 4 fishing
// bobber (572); 5 voice and glass slipper (573); 6 DONE. scratch[0] = the item row, scratch[1] = its type.

fn apply_equip_vanity(state: &mut PlayerState, _host: Option<&PlayerHostResult>, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    loop {
        match state.phase {
            0 => {
                let mut a = ArgReader::args(state);
                let _item_slot = a.int()?;
                let row = a.item()?;
                let (item, _) = rec_or_air(ctx, row);
                let t = item.type_;
                let r = &mut state.record;
                refresh_info_accs(r, t);
                if item.wing_slot > 0 {
                    r.wings = item.wing_slot as i32;
                }
                if matches!(t, 861 | 3110 | 485) {
                    r.hide_wolf = 0;
                    r.force_werewolf = 1;
                }
                match t {
                    5452 => r.remote_vision_for_drone = 1,
                    5345 => r.can_see_invisible_blocks = 1,
                    _ => {}
                }
                state.scratch[0] = row;
                state.scratch[1] = t;
                return yield_at(state, 1, OutWriter::call(PLAYER_CALL_APPLY_SHADER).int(t).build()?);
            }
            1 => {
                let t = state.scratch[1];
                let row = state.scratch[0];
                let (item, _) = rec_or_air(ctx, row);
                let facts = state.facts;
                let r = &mut state.record;
                if t >= 3309 && item.type_ <= 3314 {
                    r.vanity_counter_weight = 556 + item.type_ - 3309;
                }
                let mount_active = facts.mount_active();
                let slime_mount = facts.mount_flags & PLAYER_MOUNT_SLIME != 0;
                if ((r.wet != 0 && r.lava_wet == 0 && (!mount_active || !slime_mount)) || r.force_werewolf == 0) && matches!(t, 861 | 3110 | 497) {
                    r.hide_merman = 0;
                    r.force_merman = 1;
                }
                if (!mount_active || facts.mount_type != 47) && matches!(t, 4822 | 4874) {
                    return yield_at(state, 2, call(PLAYER_CALL_DO_BOOTS_FLAMES));
                }
                state.phase = 2;
            }
            2 => {
                let row = state.scratch[0];
                return yield_at(state, 3, OutWriter::call(PLAYER_CALL_APPLY_MUSIC_BOX).item(row).build()?);
            }
            3 => {
                let row = state.scratch[0];
                return yield_at(state, 4, OutWriter::call(PLAYER_CALL_UPDATE_BOOT_VISUAL_EFFECTS).item(row).build()?);
            }
            4 => {
                // Plan 72 10b-8 last stop: UpdateFishingBobber(item) native (was CALL 572).
                let row = state.scratch[0];
                let t = rec_or_air(ctx, row).0.type_;
                super::u63_small::fishing_bobber(&mut state.record, t);
                state.phase = 5;
            }
            5 => {
                let row = state.scratch[0];
                let (item, _) = rec_or_air(ctx, row);
                if item.voice_slot != 0 {
                    state.record.voice_override = item.voice_slot as i8;
                }
                if item.type_ == 5077 {
                    return yield_at(state, 6, call(PLAYER_CALL_DO_GLASS_SLIPPER_SPARKLES));
                }
                return finish(state, done());
            }
            6 => return finish(state, done()),
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The small entries.

/// `IsItemSlotUnlockedAndUsable(int slot)` (pristine 12668). Ported (N34-001).
fn is_item_slot_unlocked(state: &mut PlayerState) -> Result<PlayerCommand, i32> {
    let slot = ArgReader::args(state).int()?;
    let result = slot_unlocked(&state.record, &state.input, slot);
    finish(state, OutWriter::done().bool(result).build()?)
}

/// `RefreshInfoAccsFromTeamPlayers()` (pristine 12741): the loop over the team is CALL 640 (local client, multiplayer only).
fn refresh_info_accs_from_team(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    loop {
        match state.phase {
            0 => {
                let input = state.input;
                if input.net_mode == 1 && state.record.who_am_i == input.my_player {
                    state.scratch[5] = 0;
                    state.scratch[6] = 1;
                    state.phase = 30;
                    continue;
                }
                return finish(state, done());
            }
            1 => return finish(state, done()),
            30 | 31 => {
                if let Some(c) = team_loop(state, host)? {
                    return Ok(c);
                }
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

/// The team loop of `RefreshInfoAccsFromTeamPlayers` (pristine 12741-12814): for each other player (CALL 704 answers whether it
/// is a teammate, its accessory values and its centre), within 800 units, the maxima and the flags. Phases 30 (ask player
/// scratch[5]) and 31 (apply); at the end the phase is scratch[6]. Returns `Some(cmd)` to yield.
fn team_loop(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<Option<PlayerCommand>, i32> {
    match state.phase {
        30 => {
            let i = state.scratch[5];
            if i >= 255 {
                state.phase = state.scratch[6] as u16;
                return Ok(None);
            }
            state.phase = 31;
            Ok(Some(OutWriter::call(PLAYER_CALL_TEAM_PLAYER_INFO).int(i).build()?))
        }
        31 => {
            let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
            if h.int_value != 0 {
                let (ox, oy) = (h.floats[0], h.floats[1]);
                let (mx, my) = state.record.center();
                let (dx, dy) = (ox - mx, oy - my);
                if (dx * dx + dy * dy).sqrt() < 800f32 {
                    let r = &mut state.record;
                    if h.ints[1] > r.acc_compass {
                        r.acc_compass = h.ints[1];
                    }
                    if h.ints[2] > r.acc_depth_meter {
                        r.acc_depth_meter = h.ints[2];
                    }
                    let f = h.ints[3] as u32;
                    if h.ints[0] > r.acc_watch {
                        r.acc_watch = h.ints[0];
                    }
                    if (f >> 0) & 1 != 0 { r.acc_fish_finder = 1; }
                    if (f >> 1) & 1 != 0 { r.acc_weather_radio = 1; }
                    if (f >> 2) & 1 != 0 { r.acc_third_eye = 1; }
                    if (f >> 3) & 1 != 0 { r.acc_jar_of_souls = 1; }
                    if (f >> 4) & 1 != 0 { r.acc_calendar = 1; }
                    if (f >> 5) & 1 != 0 { r.acc_stopwatch = 1; }
                    if (f >> 6) & 1 != 0 { r.acc_ore_finder = 1; }
                    if (f >> 7) & 1 != 0 { r.acc_critter_guide = 1; }
                    if (f >> 8) & 1 != 0 { r.acc_dream_catcher = 1; }
                    if (f >> 9) & 1 != 0 { r.has_luck_lucky_horseshoe = 1; }
                    if (f >> 10) & 1 != 0 { r.has_luck_lucky_coin = 1; }
                }
            }
            state.scratch[5] += 1;
            state.phase = 30;
            Ok(None)
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `RefreshAutoKitingFromItemTypeAndSlot(int accType, int slot)` (pristine 12938): `IsAKite` of a type (CALL 647).
fn refresh_auto_kiting_entry(state: &mut PlayerState, host: Option<&PlayerHostResult>) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let mut a = ArgReader::args(state);
            let t = a.int()?;
            let slot = a.int()?;
            state.scratch[0] = slot;
            if state.record.selected_kite <= -1 {
                return yield_at(state, 1, OutWriter::call(PLAYER_CALL_IS_A_KITE).int(t).build()?);
            }
            finish(state, done())
        }
        1 => {
            if host_bool(host) {
                state.record.selected_kite = state.scratch[0];
            }
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

/// `CanUseStressBall()` (pristine 14447).
fn can_use_stress_ball(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    let input = state.input;
    let facts = state.facts;
    let r = &state.record;
    let sel = facts.selected_item;
    let result = if sel >= 58 || !standing_still(r) {
        false
    } else if r.who_am_i == input.my_player && r.extractinate_hover != 0 {
        true
    } else {
        let (item, sets) = rec_at(ctx, sel)?;
        if r.well_fed == 0 && r.item_animation == 0 && r.release_use_item != 0 && matches!(item.buff_type, 26 | 206 | 207) {
            true
        } else if sets & PLAYER_ITEM_SET_IS_A_COIN != 0 || item.type_ == 1338 {
            false
        } else {
            item.damage > 0 || item.type_ == 1124
        }
    };
    finish(state, OutWriter::done().bool(result).build()?)
}

/// `SpawnHallucination(Item item)` (pristine 14148). The cooldown and its draw are native; the candidate search, the
/// random pick and the projectile are CALL 646 (the managed rest of the body, C# PlayerEquipCalls.cs).
fn spawn_hallucination(state: &mut PlayerState, _host: Option<&PlayerHostResult>, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            let row = ArgReader::args(state).item()?;
            if state.record.who_am_i != state.input.my_player {
                return finish(state, done());
            }
            let cooldown = (state.record.insanity_shadow_cooldown - 1).clamp(0, 100);
            state.record.insanity_shadow_cooldown = cooldown;
            if cooldown > 0 {
                return finish(state, done());
            }
            state.record.insanity_shadow_cooldown = rng.next_range(20, 101).map_err(|_| PLAYER_ERR_RNG)?;
            yield_at(state, 1, OutWriter::call(PLAYER_CALL_SPAWN_HALLUCINATION_BODY).item(row).build()?)
        }
        1 => finish(state, done()),
        _ => Err(PLAYER_ERR_BAD_STATE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_unlocks() {
        let run = |slot: i32, extra: u8, flags: u64| {
            let r = PlayerRecord { extra_accessory: extra, ..PlayerRecord::default() };
            let args = PlayerCommand { ints: [slot, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
            let (status, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_IS_ITEM_SLOT_UNLOCKED, args, r, PlayerFacts::default(), PlayerWorldInput { world_flags: flags, ..PlayerWorldInput::default() });
            assert_eq!(status, 0);
            let ints = c.ints;
            ints[0]
        };
        assert_eq!((run(3, 0, 0), run(8, 0, PLAYER_WORLD_EXPERT), run(8, 1, PLAYER_WORLD_EXPERT), run(18, 1, 0), run(9, 0, 0), run(19, 0, PLAYER_WORLD_MASTER)), (1, 0, 1, 0, 0, 1));
    }

    #[test]
    fn refresh_helpers_write_the_flags() {
        let mut r = PlayerRecord::default();
        refresh_info_accs(&mut r, 15);
        assert_eq!({ r.acc_watch }, 1);
        refresh_info_accs(&mut r, 395);
        assert_eq!((r.acc_watch, r.acc_depth_meter, r.acc_compass), (3, 1, 1));
        refresh_info_accs(&mut r, 3119);
        assert_eq!(r.acc_dream_catcher, 1);
        refresh_mechanical_accs(&mut r, 5323);
        assert_eq!((r.dont_hurt_critters, r.dont_hurt_nature), (1, 1));
        r.selected_kite = -1;
        refresh_auto_kiting(&mut r, true, 7);
        refresh_auto_kiting(&mut r, true, 9);
        assert_eq!({ r.selected_kite }, 7);
    }

    #[test]
    fn prefix_bonuses() {
        let mut r = PlayerRecord::default();
        grant_prefix_benefits(&mut r, 63);
        grant_prefix_benefits(&mut r, 66);
        grant_prefix_benefits(&mut r, 70);
        grant_prefix_benefits(&mut r, 80);
        assert_eq!((r.stat_defense, r.stat_mana_max2), (2, 20));
        assert!((r.melee_damage - 0.02).abs() < 1e-6 && (r.melee_speed - 0.04).abs() < 1e-6);
    }

    #[test]
    fn stress_ball_needs_a_standing_player() {
        let state_rec = PlayerRecord { velocity_x: 0.01, velocity_y: 0.0, extractinate_hover: 1, ..PlayerRecord::default() };
        let (status, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_CAN_USE_STRESS_BALL, PlayerCommand::default(), state_rec, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!(status, 0);
        assert_eq!({ c.ints }[0], 1);
        let moving = PlayerRecord { velocity_x: 1.0, extractinate_hover: 1, ..PlayerRecord::default() };
        let (_, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_CAN_USE_STRESS_BALL, PlayerCommand::default(), moving, PlayerFacts::default(), PlayerWorldInput::default());
        assert_eq!({ c.ints }[0], 0);
    }

    #[test]
    fn hallucination_cooldown_is_native() {
        // Not the player's: nothing to do.
        let r = PlayerRecord { who_am_i: 1, ..PlayerRecord::default() };
        let args = PlayerCommand { ints: [5, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let (status, _, c) = crate::player::tests::run_entry(PLAYER_ENTRY_SPAWN_HALLUCINATION, args, r, PlayerFacts::default(), PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() });
        assert_eq!((status, { c.kind } as i32), (0, PLAYER_CMD_DONE as i32));
        // The local player with the cooldown at 1: it drops to 0, the body runs (CALL 646).
        let r = PlayerRecord { who_am_i: 0, insanity_shadow_cooldown: 1, ..PlayerRecord::default() };
        let args = PlayerCommand { ints: [5, 0, 0, 0, 0, 0, 0, 0], ..PlayerCommand::default() };
        let (status, state, c) = crate::player::tests::run_entry(PLAYER_ENTRY_SPAWN_HALLUCINATION, args, r, PlayerFacts::default(), PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() });
        assert_eq!(status, 0);
        assert_eq!({ c.ints }[0], PLAYER_CALL_SPAWN_HALLUCINATION_BODY);
        assert!((20..101).contains(&{ state.record.insanity_shadow_cooldown }));
    }
}

#[cfg(test)]
mod team_tests {
    use super::*;

    #[test]
    fn a_teammate_in_range_raises_the_maxima_and_a_far_one_does_not() {
        let mut state = PlayerState::default();
        state.phase = 31;
        state.scratch[5] = 3;
        state.scratch[6] = 19;
        let host = PlayerHostResult { int_value: 1, ints: [2, 1, 4, 0b1, 0, 0, 0, 0], floats: [100.0, 100.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], ..PlayerHostResult::default() };
        assert!(team_loop(&mut state, Some(&host)).unwrap().is_none());
        assert_eq!((state.phase, state.scratch[5]), (30, 4));
        assert_eq!({ state.record.acc_watch }, 2);
        assert_eq!({ state.record.acc_fish_finder }, 1);
        let far = PlayerHostResult { int_value: 1, ints: [9, 9, 9, 0, 0, 0, 0, 0], floats: [5000.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], ..PlayerHostResult::default() };
        state.phase = 31;
        assert!(team_loop(&mut state, Some(&far)).unwrap().is_none());
        assert_eq!({ state.record.acc_watch }, 2);
    }
}
