//! ABI 34 unit 33 `equip_func_b`: segment B of `ApplyEquipFunctional` (entry 512), pristine Player.cs 15280-16091, and
//! `ApplyWilsonBeard` (16093-16107), which segment B calls and which is inlined at its call site here.
//!
//! Ported as a phase machine (generated from the pristine statements, then reviewed). Stops (see the STOP comments):
//! the `Main.curMusic` branch for item 576 (pristine 15723), and the `MountID.Sets` table predicate on the wings
//! statement (pristine 15710), reached only when the hide flag, a vertical velocity and an active mount hold together.
//! The unit is NOT admitted: unit-level and per-entry admission both stay false, and no census or per-type differential
//! has been run for it. Locals that cross a CALL live in `state.locals[16..]` (see `equip::B_LOCALS`).
//!
//! Brief: plans/player-abi34-brief.md. Shared chain and helpers: `player/equip.rs`.
use super::*;
use super::equip::{cur_item, draw, hide_visible_accessory, player_at, SEGMENT_B};

/// Unit-level admission stays false. Not admitted: the census and the per-type differential for this unit are not
/// approved, so nothing here is claimed to work or to agree with the managed path.
pub const ADMITTED: bool = false;

/// Per-entry admission (the unit is one segment of the chained entry 512; see `equip::equip_chain`).
pub fn admits(entry: i32) -> bool {
    let _ = entry;
    ADMITTED
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &ctx, &rng);
    match state.args.kind as i32 {
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// Segment B (pristine 15280-16091) and ApplyWilsonBeard (16093-16107): phase machine, arms in source order.
#[allow(unused_variables, unused_mut, unused_assignments)]
pub fn equip_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let (slot, row, _) = equip::args(state, ctx)?;
    let hide = hide_visible_accessory(state, slot);
    let mount_active = (state.facts.mount_flags & PLAYER_MOUNT_ACTIVE) != 0;
    let mount_type = state.facts.mount_type;
    let sel = state.facts.selected_item;
    let mut p = state.phase;
    loop {
        match p {
            1000 => {
            let r = &mut state.record;
            if ((cur_item(ctx, row)?.type_ == 908) || (cur_item(ctx, row)?.type_ == 5000)) {
                r.water_walk = 1;
                r.fire_walk = 1;
                r.lava_max += 420;
                r.lava_rose = 1;
            }
            if !((((!(mount_active) || (mount_type != 47)) && !(hide)) && ((cur_item(ctx, row)?.type_ == 4822) || (cur_item(ctx, row)?.type_ == 4874)))) { p = 1001; continue; }
            let t1 = OutWriter::call(PLAYER_CALL_DO_BOOTS_FLAMES).build()?;
            return yield_at(state, 1002, t1);
            }
            1002 => {
            let r = &mut state.record;
            p = 1001; continue;
            }
            1001 => {
            let r = &mut state.record;
            if ((((cur_item(ctx, row)?.type_ == 906) || (cur_item(ctx, row)?.type_ == 4038)) || (cur_item(ctx, row)?.type_ == 3999)) || (cur_item(ctx, row)?.type_ == 4003)) {
                r.lava_max += 420;
            }
            if (cur_item(ctx, row)?.type_ == 485) {
                r.wolf_acc = 1;
                if hide {
                    r.hide_wolf = 1;
                }
            }
            if (cur_item(ctx, row)?.type_ == 486) {
                r.ruler_line = 1;
            }
            if (cur_item(ctx, row)?.type_ == 2799) {
                r.ruler_grid = 1;
            }
            if (cur_item(ctx, row)?.type_ == 394) {
                r.acc_flipper = 1;
                r.acc_diving_helm = 1;
            }
            if (cur_item(ctx, row)?.type_ == 396) {
                r.no_fall_dmg = 1;
                r.fire_walk = 1;
                r.has_luck_lucky_horseshoe = 1;
            }
            if (cur_item(ctx, row)?.type_ == 397) {
                r.no_knockback = 1;
                r.fire_walk = 1;
            }
            if (cur_item(ctx, row)?.type_ == 399) {
                r.jump_boost = 1;
                r.has_jump_option_cloud = 1;
            }
            if (cur_item(ctx, row)?.type_ == 405) {
                r.acc_run_speed = 6f32;
                r.vanity_rocket_boots = 2;
                r.rocket_boots = 2;
            }
            if !((cur_item(ctx, row)?.type_ == 1303)) { p = 1003; continue; }
            if !(!((r.wet != 0))) { p = 1004; continue; }
            let t2: i32 = (((r.center().0) as i32) / 16);
            let t3: i32 = (((r.center().1) as i32) / 16);
            let t4: f32 = 0.225f32;
            let t5: f32 = 0.05f32;
            let t6: f32 = 0.15f32;
            let t7 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t2).int(t3).float(t4).float(t5).float(t6).build()?;
            return yield_at(state, 1005, t7);
            }
            1005 => {
            let r = &mut state.record;
            p = 1004; continue;
            }
            1004 => {
            let r = &mut state.record;
            if !((r.wet != 0)) { p = 1006; continue; }
            let t8: i32 = (((r.center().0) as i32) / 16);
            let t9: i32 = (((r.center().1) as i32) / 16);
            let t10: f32 = 1.8f32;
            let t11: f32 = 0.4f32;
            let t12: f32 = 1.2f32;
            let t13 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t8).int(t9).float(t10).float(t11).float(t12).build()?;
            return yield_at(state, 1007, t13);
            }
            1007 => {
            let r = &mut state.record;
            p = 1006; continue;
            }
            1006 => {
            let r = &mut state.record;
            p = 1003; continue;
            }
            1003 => {
            let r = &mut state.record;
            if !((cur_item(ctx, row)?.type_ == 1860)) { p = 1008; continue; }
            r.acc_flipper = 1;
            r.acc_diving_helm = 1;
            if !(!((r.wet != 0))) { p = 1009; continue; }
            let t14: i32 = (((r.center().0) as i32) / 16);
            let t15: i32 = (((r.center().1) as i32) / 16);
            let t16: f32 = 0.225f32;
            let t17: f32 = 0.05f32;
            let t18: f32 = 0.15f32;
            let t19 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t14).int(t15).float(t16).float(t17).float(t18).build()?;
            return yield_at(state, 1010, t19);
            }
            1010 => {
            let r = &mut state.record;
            p = 1009; continue;
            }
            1009 => {
            let r = &mut state.record;
            if !((r.wet != 0)) { p = 1011; continue; }
            let t20: i32 = (((r.center().0) as i32) / 16);
            let t21: i32 = (((r.center().1) as i32) / 16);
            let t22: f32 = 1.8f32;
            let t23: f32 = 0.4f32;
            let t24: f32 = 1.2f32;
            let t25 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t20).int(t21).float(t22).float(t23).float(t24).build()?;
            return yield_at(state, 1012, t25);
            }
            1012 => {
            let r = &mut state.record;
            p = 1011; continue;
            }
            1011 => {
            let r = &mut state.record;
            p = 1008; continue;
            }
            1008 => {
            let r = &mut state.record;
            if !((cur_item(ctx, row)?.type_ == 1861)) { p = 1013; continue; }
            r.arctic_diving_gear = 1;
            r.acc_flipper = 1;
            r.acc_diving_helm = 1;
            r.ice_skate = 1;
            if !(!((r.wet != 0))) { p = 1014; continue; }
            let t26: i32 = (((r.center().0) as i32) / 16);
            let t27: i32 = (((r.center().1) as i32) / 16);
            let t28: f32 = 0.05f32;
            let t29: f32 = 0.15f32;
            let t30: f32 = 0.225f32;
            let t31 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t26).int(t27).float(t28).float(t29).float(t30).build()?;
            return yield_at(state, 1015, t31);
            }
            1015 => {
            let r = &mut state.record;
            p = 1014; continue;
            }
            1014 => {
            let r = &mut state.record;
            if !((r.wet != 0)) { p = 1016; continue; }
            let t32: i32 = (((r.center().0) as i32) / 16);
            let t33: i32 = (((r.center().1) as i32) / 16);
            let t34: f32 = 0.4f32;
            let t35: f32 = 1.2f32;
            let t36: f32 = 1.8f32;
            let t37 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t32).int(t33).float(t34).float(t35).float(t36).build()?;
            return yield_at(state, 1017, t37);
            }
            1017 => {
            let r = &mut state.record;
            p = 1016; continue;
            }
            1016 => {
            let r = &mut state.record;
            p = 1013; continue;
            }
            1013 => {
            let r = &mut state.record;
            if (cur_item(ctx, row)?.type_ == 2214) {
                r.equipped_any_tile_speed_acc = 1;
            }
            if (cur_item(ctx, row)?.type_ == 2215) {
                r.equipped_any_tile_range_acc = 1;
            }
            if (cur_item(ctx, row)?.type_ == 2216) {
                r.auto_paint = 1;
            }
            if (cur_item(ctx, row)?.type_ == 2217) {
                r.equipped_any_wall_speed_acc = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3061) {
                r.equipped_any_wall_speed_acc = 1;
                r.equipped_any_tile_speed_acc = 1;
                r.auto_paint = 1;
                r.equipped_any_tile_range_acc = 1;
            }
            if (cur_item(ctx, row)?.type_ == 5126) {
                r.equipped_any_wall_speed_acc = 1;
                r.equipped_any_tile_speed_acc = 1;
                r.auto_paint = 1;
                r.equipped_any_tile_range_acc = 1;
                r.treasure_magnet = 1;
                r.chisel_speed = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3624) {
                r.auto_actuator = 1;
            }
            if (cur_item(ctx, row)?.type_ == 897) {
                r.kb_glove = 1;
                r.auto_reuse_glove = 1;
                r.melee_scale_glove = 1;
                r.melee_speed += 0.12f32;
            }
            if (cur_item(ctx, row)?.type_ == 1343) {
                r.kb_glove = 1;
                r.auto_reuse_glove = 1;
                r.melee_scale_glove = 1;
                r.melee_speed += 0.12f32;
                r.melee_damage += 0.12f32;
                r.magma_stone = 1;
            }
            if (cur_item(ctx, row)?.type_ == 1167) {
                r.minion_kb += 2f32;
                r.minion_damage += 0.15f32;
            }
            if (cur_item(ctx, row)?.type_ == 1864) {
                r.minion_kb += 2f32;
                r.minion_damage += 0.15f32;
                r.max_minions += 1;
            }
            if (cur_item(ctx, row)?.type_ == 1845) {
                r.minion_damage += 0.1f32;
                r.max_minions += 1;
            }
            if (cur_item(ctx, row)?.type_ == 1321) {
                r.magic_quiver = 1;
                r.arrow_damage_additive_stack += 0.1f32;
            }
            if (cur_item(ctx, row)?.type_ == 1322) {
                r.magma_stone = 1;
            }
            if (cur_item(ctx, row)?.type_ == 1323) {
                r.lava_rose = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3333) {
                r.strong_bees = 1;
            }
            if !((((cur_item(ctx, row)?.type_ == 938) || (cur_item(ctx, row)?.type_ == 3997)) || (cur_item(ctx, row)?.type_ == 3998))) { p = 1018; continue; }
            r.no_knockback = 1;
            if !((((r.stat_life) as f32) > (((r.stat_life_max2) as f32) * 0.25f32))) { p = 1019; continue; }
            r.has_paladin_shield = 1;
            if !(((r.who_am_i != ctx.input.my_player) && ((r.misc_counter % 10) == 0))) { p = 1020; continue; }
            let mut l_my_player: i32 = ctx.input.my_player;
            if !(((player_at(ctx, l_my_player)?.team == r.team) && (r.team != 0))) { p = 1021; continue; }
            let mut l_num5: f32 = (r.position_x - player_at(ctx, l_my_player)?.position_x);
            let mut l_num6: f32 = (r.position_y - player_at(ctx, l_my_player)?.position_y);
            if !(((((l_num5 * l_num5) + (l_num6 * l_num6))).sqrt() < 800.0f32)) { p = 1022; continue; }
            let t38: i32 = 43;
            let t39: i32 = 20;
            let t40 = OutWriter::call(PLAYER_CALL_ADD_BUFF_LOCAL_PLAYER).int(t38).int(t39).build()?;
            return yield_at(state, 1023, t40);
            }
            1023 => {
            let r = &mut state.record;
            p = 1022; continue;
            }
            1022 => {
            let r = &mut state.record;
            p = 1021; continue;
            }
            1021 => {
            let r = &mut state.record;
            p = 1020; continue;
            }
            1020 => {
            let r = &mut state.record;
            p = 1019; continue;
            }
            1019 => {
            let r = &mut state.record;
            p = 1018; continue;
            }
            1018 => {
            let r = &mut state.record;
            if (cur_item(ctx, row)?.type_ == 936) {
                r.kb_glove = 1;
                r.auto_reuse_glove = 1;
                r.melee_scale_glove = 1;
                r.melee_speed += 0.12f32;
                r.melee_damage += 0.12f32;
            }
            if (cur_item(ctx, row)?.type_ == 898) {
                r.acc_run_speed = 6.75f32;
                r.vanity_rocket_boots = 2;
                r.rocket_boots = 2;
                r.move_speed += 0.08f32;
            }
            if (cur_item(ctx, row)?.type_ == 1862) {
                r.acc_run_speed = 6.75f32;
                r.vanity_rocket_boots = 3;
                r.rocket_boots = 3;
                r.move_speed += 0.08f32;
                r.ice_skate = 1;
            }
            if (cur_item(ctx, row)?.type_ == 5000) {
                r.acc_run_speed = 6.75f32;
                r.vanity_rocket_boots = 4;
                r.rocket_boots = 4;
                r.move_speed += 0.08f32;
                r.ice_skate = 1;
            }
            if (cur_item(ctx, row)?.type_ == 4874) {
                r.acc_run_speed = 6f32;
                r.vanity_rocket_boots = 5;
                r.rocket_boots = 5;
            }
            if (cur_item(ctx, row)?.type_ == 3110) {
                r.acc_merman = 1;
                r.wolf_acc = 1;
                if hide {
                    r.hide_merman = 1;
                    r.hide_wolf = 1;
                }
            }
            if ((cur_item(ctx, row)?.type_ == 1865) || (cur_item(ctx, row)?.type_ == 3110)) {
                r.sky_stone_effects = 1;
            }
            if ((cur_item(ctx, row)?.type_ == 899) && ctx.input.has(PLAYER_WORLD_DAY_TIME)) {
                r.sky_stone_effects = 1;
            }
            if ((cur_item(ctx, row)?.type_ == 900) && (!(ctx.input.has(PLAYER_WORLD_DAY_TIME)) || ctx.input.has(PLAYER_WORLD_ECLIPSE))) {
                r.sky_stone_effects = 1;
            }
            if (cur_item(ctx, row)?.type_ == 407) {
                r.block_range += 1;
            }
            if (cur_item(ctx, row)?.type_ == 489) {
                r.magic_damage += 0.15f32;
            }
            if (cur_item(ctx, row)?.type_ == 490) {
                r.melee_damage += 0.15f32;
            }
            if (cur_item(ctx, row)?.type_ == 491) {
                r.ranged_damage += 0.15f32;
            }
            if (cur_item(ctx, row)?.type_ == 2998) {
                r.minion_damage += 0.15f32;
            }
            if (cur_item(ctx, row)?.type_ == 935) {
                r.magic_damage += 0.12f32;
                r.melee_damage += 0.12f32;
                r.ranged_damage += 0.12f32;
                r.minion_damage += 0.12f32;
            }
            if !(((cur_item(ctx, row)?.wing_slot as i32) != (-1))) { p = 1024; continue; }
            let t41: i32 = (cur_item(ctx, row)?.wing_slot as i32);
            let t42 = OutWriter::call(PLAYER_CALL_GET_WING_STATS).int(t41).build()?;
            return yield_at(state, 1025, t42);
            }
            1025 => {
            let r = &mut state.record;
            let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
            r.wing_time_max = h.ints[0];
            p = 1024; continue;
            }
            1024 => {
            let r = &mut state.record;
            if ((cur_item(ctx, row)?.wing_slot as i32) == 26) {
                r.ignore_water = 1;
            }
            if (cur_item(ctx, row)?.type_ == 5452) {
                r.remote_vision_for_drone = 1;
            }
            if (cur_item(ctx, row)?.type_ == 885) {
                r.set_buff_immune_bit(30, true);
            }
            if (cur_item(ctx, row)?.type_ == 886) {
                r.set_buff_immune_bit(36, true);
            }
            if (cur_item(ctx, row)?.type_ == 887) {
                r.set_buff_immune_bit(20, true);
            }
            if (cur_item(ctx, row)?.type_ == 888) {
                r.set_buff_immune_bit(22, true);
            }
            if (cur_item(ctx, row)?.type_ == 889) {
                r.set_buff_immune_bit(32, true);
            }
            if (cur_item(ctx, row)?.type_ == 890) {
                r.set_buff_immune_bit(35, true);
            }
            if (cur_item(ctx, row)?.type_ == 891) {
                r.set_buff_immune_bit(23, true);
            }
            if (cur_item(ctx, row)?.type_ == 892) {
                r.set_buff_immune_bit(33, true);
            }
            if (cur_item(ctx, row)?.type_ == 893) {
                r.set_buff_immune_bit(31, true);
            }
            if (cur_item(ctx, row)?.type_ == 3781) {
                r.set_buff_immune_bit(156, true);
            }
            if (cur_item(ctx, row)?.type_ == 901) {
                r.set_buff_immune_bit(33, true);
                r.set_buff_immune_bit(36, true);
            }
            if (cur_item(ctx, row)?.type_ == 902) {
                r.set_buff_immune_bit(30, true);
                r.set_buff_immune_bit(20, true);
            }
            if (cur_item(ctx, row)?.type_ == 903) {
                r.set_buff_immune_bit(32, true);
                r.set_buff_immune_bit(31, true);
            }
            if (cur_item(ctx, row)?.type_ == 904) {
                r.set_buff_immune_bit(35, true);
                r.set_buff_immune_bit(23, true);
            }
            if (cur_item(ctx, row)?.type_ == 5354) {
                r.set_buff_immune_bit(22, true);
                r.set_buff_immune_bit(156, true);
            }
            if ((cur_item(ctx, row)?.type_ == 5355) && !((r.control_down_hold != 0))) {
                r.shimmer_immune = 1;
            }
            if (cur_item(ctx, row)?.type_ == 1921) {
                r.set_buff_immune_bit(46, true);
                r.set_buff_immune_bit(47, true);
            }
            if (cur_item(ctx, row)?.type_ == 1612) {
                r.set_buff_immune_bit(33, true);
                r.set_buff_immune_bit(36, true);
                r.set_buff_immune_bit(30, true);
                r.set_buff_immune_bit(20, true);
                r.set_buff_immune_bit(32, true);
                r.set_buff_immune_bit(31, true);
                r.set_buff_immune_bit(35, true);
                r.set_buff_immune_bit(23, true);
                r.set_buff_immune_bit(22, true);
                r.set_buff_immune_bit(156, true);
            }
            if (cur_item(ctx, row)?.type_ == 1613) {
                r.set_buff_immune_bit(46, true);
                r.no_knockback = 1;
                r.fire_walk = 1;
                r.set_buff_immune_bit(33, true);
                r.set_buff_immune_bit(36, true);
                r.set_buff_immune_bit(30, true);
                r.set_buff_immune_bit(20, true);
                r.set_buff_immune_bit(32, true);
                r.set_buff_immune_bit(31, true);
                r.set_buff_immune_bit(35, true);
                r.set_buff_immune_bit(23, true);
                r.set_buff_immune_bit(22, true);
                r.set_buff_immune_bit(156, true);
            }
            if (cur_item(ctx, row)?.type_ == 497) {
                r.acc_merman = 1;
                if hide {
                    r.hide_merman = 1;
                }
            }
            if (cur_item(ctx, row)?.type_ == 535) {
                r.p_stone = 1;
            }
            if (cur_item(ctx, row)?.type_ == 536) {
                r.kb_glove = 1;
                r.melee_scale_glove = 1;
            }
            if !((cur_item(ctx, row)?.type_ == 532)) { p = 1026; continue; }
            let t43: i32 = 0;
            let t44: i32 = row;
            let t45 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t43).item(t44).build()?;
            return yield_at(state, 1027, t45);
            }
            1027 => {
            let r = &mut state.record;
            p = 1026; continue;
            }
            1026 => {
            let r = &mut state.record;
            if (cur_item(ctx, row)?.type_ == 554) {
                r.long_invince = 1;
            }
            if (cur_item(ctx, row)?.type_ == 555) {
                r.mana_flower = 1;
            }
            if ((cur_item(ctx, row)?.wing_slot as i32) > 0) {
                // pristine 15710: `MountID.Sets.DoesNotOverrideWings` = {57, 58, 59, 60} (ID/MountID.cs:19).
                if (!(hide) || ((r.velocity_y != 0f32) && (!(mount_active) || matches!(mount_type, 57..=60)))) {
                    r.wings = (cur_item(ctx, row)?.wing_slot as i32);
                }
                r.wings_logic = (cur_item(ctx, row)?.wing_slot as i32);
                r.has_wings = 1;
            }
            if !((ctx.input.my_player == r.who_am_i)) { p = 1028; continue; }
            if !(((cur_item(ctx, row)?.type_ == 5104) || (cur_item(ctx, row)?.type_ == 5105))) { p = 1029; continue; }
            r.beard_growth_timer += 1;
            if !(((r.beard_growth_timer >= 43200) && (draw(rng, 540)? == 0))) { p = 1031; continue; }
            r.beard_growth_timer = 0;
            state.locals[16] = 5105;
            if (cur_item(ctx, row)?.type_ == 5105) {
                state.locals[16] = 5106;
            }
            let t46: i32 = 60;
            let t47: f32 = r.center().0;
            let t48: f32 = r.center().1;
            let t49 = OutWriter::call(PLAYER_CALL_PLAY_SOUND).int(t46).float(t47).float(t48).build()?;
            return yield_at(state, 1032, t49);
            }
            1032 => {
            let r = &mut state.record;
            let t50: i32 = row;
            let t51: i32 = state.locals[16];
            let t52 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t50).int(t51).build()?;
            return yield_at(state, 1033, t52);
            }
            1033 => {
            let r = &mut state.record;
            p = 1031; continue;
            }
            1031 => {
            let r = &mut state.record;
            p = 1030; continue;
            }
            1029 => {
            let r = &mut state.record;
            if cur_item(ctx, row)?.type_ == 576 {  // pristine Player.cs 15723: Main.curMusic branch
                return Err(PLAYER_ERR_NOT_ADMITTED); // STOP: Main.curMusic is not a player input here
            }
            p = 1030; continue;
            }
            1030 => {
            let r = &mut state.record;
            let t53: i32 = row;
            let t54 = OutWriter::call(PLAYER_CALL_APPLY_MUSIC_BOX).item(t53).build()?;
            return yield_at(state, 1034, t54);
            }
            1034 => {
            let r = &mut state.record;
            p = 1028; continue;
            }
            1028 => {
            let r = &mut state.record;
            if (mount_active && (mount_type == 49)) {
                r.water_walk2 = 0;
                r.water_walk = 0;
            }
            return finish(state, done());
            }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

#[cfg(test)]
mod tests {
    const CALL_KIND: u16 = 20;
    use super::*;
    use crate::player::tests::tables_empty;
    use std::cell::Cell;

    /// A CALL command carries its id in `ints[0]` (kind CALL); its arguments follow from `ints[1]`.
    fn drive(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> (Result<PlayerCommand, i32>, Vec<(i32, i32)>) {
        let mut calls = Vec::new();
        for _ in 0..64 {
            let host = PlayerHostResult::default();
            match equip_segment(state, Some(&host), ctx, rng) {
                Ok(c) if { c.kind } == CALL_KIND => {
                    calls.push(({ c.ints }[0], { c.ints }[1]));
                }
                other => return (other, calls),
            }
        }
        panic!("segment did not finish within 64 steps");
    }

    fn items(t: i32, wing: i8, expert_only: u8) -> Vec<Cell<PlayerItemRow>> {
        let mut row = PlayerItemRow::default();
        row.present = 1;
        row.record = ItemRecord::new_item();
        row.record.type_ = t;
        row.record.wing_slot = wing;
        row.record.expert_only = expert_only;
        vec![Cell::new(row)]
    }

    fn state_for(phase: u16) -> PlayerState {
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, phase, ..PlayerState::default() };
        state.args = OutWriter::done().int(0).item(0).build().unwrap();
        state.args.kind = PLAYER_ENTRY_APPLY_EQUIP_FUNCTIONAL as u16;
        state
    }

    fn run(t: i32, wing: i8, state: &mut PlayerState) -> (Result<PlayerCommand, i32>, Vec<(i32, i32)>) {
        let cells = items(t, wing, 0);
        let (ps, ns, pr) = tables_empty();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &pr, items: &cells };
        let mut rng = UnifiedRandom::new(1);
        drive(state, &ctx, &mut rng)
    }

    #[test]
    fn music_branch_declines_for_576_on_the_local_player() {
        let mut state = state_for(SEGMENT_B);
        let (c, _) = run(576, -1, &mut state);
        assert_eq!(c.unwrap_err(), PLAYER_ERR_NOT_ADMITTED);
    }

    #[test]
    fn wilson_beard_counts_its_timer_then_asks_for_the_music_box() {
        let mut state = state_for(SEGMENT_B);
        let (c, calls) = run(5104, -1, &mut state);
        assert_eq!({ c.unwrap().kind }, { done().kind });
        assert_eq!(calls.first().map(|x| x.0), Some(PLAYER_CALL_APPLY_MUSIC_BOX));
        assert_eq!({ state.record.beard_growth_timer }, 1);
    }

    #[test]
    fn mount_predicate_keeps_wings_for_a_mount_that_does_not_override_them() {
        // Hidden, falling, on mount 57 (DoesNotOverrideWings): the wings statement runs.
        let mut state = state_for(SEGMENT_B);
        state.facts.hide_visible_accessory = 1;
        state.facts.mount_flags = PLAYER_MOUNT_ACTIVE;
        state.facts.mount_type = 57;
        state.record.velocity_y = 1.0;
        let (c, _) = run(1, 1, &mut state);
        assert_eq!({ c.unwrap().kind }, { done().kind });
        assert_ne!({ state.record.wings }, 0);
    }

    #[test]
    fn mount_predicate_drops_wings_for_a_mount_that_overrides_them() {
        // Hidden, falling, on mount 0 (not in the table): the wings statement is skipped.
        let mut state = state_for(SEGMENT_B);
        state.facts.hide_visible_accessory = 1;
        state.facts.mount_flags = PLAYER_MOUNT_ACTIVE;
        state.facts.mount_type = 0;
        state.record.velocity_y = 1.0;
        let (c, _) = run(1, 1, &mut state);
        assert_eq!({ c.unwrap().kind }, { done().kind });
        assert_eq!({ state.record.wings }, 0);
    }

    #[test]
    fn mount_predicate_passes_when_the_accessory_is_not_hidden() {
        let mut state = state_for(SEGMENT_B);
        state.facts.mount_flags = PLAYER_MOUNT_ACTIVE;
        state.record.velocity_y = 1.0;
        let (c, calls) = run(1, 1, &mut state);
        assert_eq!({ c.unwrap().kind }, { done().kind });
        assert_eq!(calls.first().map(|x| x.0), Some(PLAYER_CALL_GET_WING_STATS));
        assert_eq!({ state.record.wings }, 1);
        assert_eq!({ state.record.has_wings }, 1);
    }

    #[test]
    fn lighting_call_takes_tile_coordinates_from_the_centre() {
        let mut state = state_for(SEGMENT_B);
        state.record.position_x = 160.0;
        state.record.position_y = 320.0;
        let cells = items(1303, -1, 0);
        let (ps, ns, pr) = tables_empty();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &pr, items: &cells };
        let mut rng = UnifiedRandom::new(1);
        let host = PlayerHostResult::default();
        let c = equip_segment(&mut state, Some(&host), &ctx, &mut rng).unwrap();
        assert_eq!({ c.kind }, CALL_KIND);
        assert_eq!({ c.ints }[0], PLAYER_CALL_ADD_LIGHT);
        assert_eq!(({ c.ints }[1], { c.ints }[2]), (10, 20));
        assert!(({ c.floats }[0] - 0.225f32).abs() < 1e-6);
    }
}
