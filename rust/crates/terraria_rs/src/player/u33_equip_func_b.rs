//! ABI 34 unit 33 `equip_func_b`: segment B of `ApplyEquipFunctional` (entry 512), pristine Player.cs 15280-16091, and
//! `ApplyWilsonBeard` (16093-16107), which segment B calls and which is inlined at its call site here.
//!
//! Ported as a phase machine (generated from the pristine statements, then reviewed). The `MountID.Sets` predicate is
//! ported inline (05e4505). The `Main.curMusic` branch for item 576 (pristine 15723-16083) is ported at arms 1500-1730,
//! with its curMusic and maxMusic read through CALLs 600 and 601. CanBeRecorded index 105 (pristine throws, since
//! `curMusic <= maxMusic` admits 105 over a 105-entry buffer) throws the same exception through CALL 630.
//! Admitted (entry 512 runs native when units 32 and 33 both are). Locals that cross a CALL live in `state.locals[16..]`
//! (see `equip::B_LOCALS`).
//!
//! Brief: plans/player-abi34-brief.md. Shared chain and helpers: `player/equip.rs`.
use super::*;
use super::equip::{cur_item, draw, hide_visible_accessory, player_at, SEGMENT_B};

/// `MusicID.Sets.CanBeRecorded[music]` (pristine ID/MusicID.cs 9): `Factory.CreateBoolSet(true, 0, 28, 45, 102)`, the
/// factory's default `true` with the four listed ids set to `false` (ID/SetFactory.cs 97-109), over a buffer of 105 entries
/// (ID/MusicID.cs 7). `None` for an index outside the buffer, where the pristine array access throws.
pub fn can_be_recorded(music: i32) -> Option<bool> {
    if !(0..105).contains(&music) {
        return None;
    }
    Some(!matches!(music, 0 | 28 | 45 | 102))
}

/// Admitted: every statement of segment B is native or a CALL (integration gate, plan 58).
pub const ADMITTED: bool = true;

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
                // pristine 15710: `MountID.Sets.DoesNotOverrideWings` (content_sets).
                if (!(hide) || ((r.velocity_y != 0f32) && (!(mount_active) || crate::content_sets::mount::DOES_NOT_OVERRIDE_WINGS.get(mount_type) != 0))) {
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
            if cur_item(ctx, row)?.type_ == 576 {  // pristine Player.cs 15723-16083: the Main.curMusic branch (item 576)
                p = 1500; continue;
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
            1500 => {
            // 15723: `type == 576 && Main.rand.Next(540) == 0 && ...`: the draw is first; a miss skips the branch.
            if draw(rng, 540)? != 0 { p = 1030; continue; }
            let t60 = OutWriter::call(PLAYER_CALL_GET_CUR_MUSIC).build()?;
            return yield_at(state, 1501, t60);
            }
            1501 => {
            let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
            state.locals[17] = h.ints[0]; // Main.curMusic (persisted: read once, not changed by the branch's CALLs)
            if !(state.locals[17] > 0) { p = 1030; continue; }
            let t61 = OutWriter::call(PLAYER_CALL_GET_MAX_MUSIC).build()?;
            return yield_at(state, 1502, t61);
            }
            1502 => {
            let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
            state.locals[18] = h.ints[0]; // Main.maxMusic
            if !(state.locals[17] <= state.locals[18]) { p = 1030; continue; }
            // MusicID.Sets.CanBeRecorded[curMusic]. Index 105 is outside the 105-entry buffer: the pristine array access throws
            // IndexOutOfRangeException there, and so does CALL 630 (see can_be_recorded).
            match can_be_recorded(state.locals[17]) {
                Some(true) => {}
                Some(false) => { p = 1030; continue; }
                None => {
                    let t = OutWriter::call(PLAYER_CALL_THROW_PRISTINE).int(PLAYER_THROW_INDEX_OUT_OF_RANGE).build()?;
                    return yield_at(state, 1990, t);
                }
            }
            p = 1503; continue;
            }
            // After CALL 630 the host throws; nothing resumes here.
            1990 => return Err(PLAYER_ERR_BAD_STATE),
            1503 => {
            let r = &mut state.record;
            let t1: i32 = 166;
            let t2: f32 = r.center().0;
            let t3: f32 = r.center().1;
            let t4 = OutWriter::call(PLAYER_CALL_PLAY_SOUND).int(t1).float(t2).float(t3).build()?;
            return yield_at(state, 1504, t4);
            }
            1504 => {
            let r = &mut state.record;
            let mut l_num7: i32 = (-1);
            if (state.locals[17] == 1) {
                l_num7 = 0;
            }
            if (state.locals[17] == 2) {
                l_num7 = 1;
            }
            if (state.locals[17] == 3) {
                l_num7 = 2;
            }
            if (state.locals[17] == 4) {
                l_num7 = 4;
            }
            if (state.locals[17] == 5) {
                l_num7 = 5;
            }
            if (state.locals[17] == 6) {
                l_num7 = 3;
            }
            if (state.locals[17] == 7) {
                l_num7 = 6;
            }
            if (state.locals[17] == 8) {
                l_num7 = 7;
            }
            if (state.locals[17] == 9) {
                l_num7 = 9;
            }
            if (state.locals[17] == 10) {
                l_num7 = 8;
            }
            if (state.locals[17] == 11) {
                l_num7 = 11;
            }
            if (state.locals[17] == 12) {
                l_num7 = 10;
            }
            if (state.locals[17] == 13) {
                l_num7 = 12;
            }
            if !((l_num7 > (-1))) { p = 1505; continue; }
            let t5: i32 = row;
            let t6: i32 = (l_num7 + 562);
            let t7 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t5).int(t6).build()?;
            return yield_at(state, 1507, t7);
            }
            1507 => {
            let r = &mut state.record;
            p = 1506; continue;
            }
            1505 => {
            let r = &mut state.record;
            if !(((state.locals[17] > 13) && (state.locals[17] <= 27))) { p = 1508; continue; }
            let t8: i32 = row;
            let t9: i32 = ((1596 + state.locals[17]) - 14);
            let t10 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t8).int(t9).build()?;
            return yield_at(state, 1509, t10);
            }
            1509 => {
            let r = &mut state.record;
            p = 1508; continue;
            }
            1508 => {
            let r = &mut state.record;
            p = 1506; continue;
            }
            1506 => {
            let r = &mut state.record;
            if !((state.locals[17] == 28)) { p = 1510; continue; }
            let t11: i32 = row;
            let t12: i32 = 1963;
            let t13 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t11).int(t12).build()?;
            return yield_at(state, 1512, t13);
            }
            1512 => {
            let r = &mut state.record;
            p = 1511; continue;
            }
            1510 => {
            let r = &mut state.record;
            if !((state.locals[17] == 29)) { p = 1513; continue; }
            let t14: i32 = row;
            let t15: i32 = 1610;
            let t16 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t14).int(t15).build()?;
            return yield_at(state, 1515, t16);
            }
            1515 => {
            let r = &mut state.record;
            p = 1514; continue;
            }
            1513 => {
            let r = &mut state.record;
            if !((state.locals[17] == 30)) { p = 1516; continue; }
            let t17: i32 = row;
            let t18: i32 = 1963;
            let t19 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t17).int(t18).build()?;
            return yield_at(state, 1518, t19);
            }
            1518 => {
            let r = &mut state.record;
            p = 1517; continue;
            }
            1516 => {
            let r = &mut state.record;
            if !((state.locals[17] == 31)) { p = 1519; continue; }
            let t20: i32 = row;
            let t21: i32 = 1964;
            let t22 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t20).int(t21).build()?;
            return yield_at(state, 1521, t22);
            }
            1521 => {
            let r = &mut state.record;
            p = 1520; continue;
            }
            1519 => {
            let r = &mut state.record;
            if !((state.locals[17] == 32)) { p = 1522; continue; }
            let t23: i32 = row;
            let t24: i32 = 1965;
            let t25 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t23).int(t24).build()?;
            return yield_at(state, 1524, t25);
            }
            1524 => {
            let r = &mut state.record;
            p = 1523; continue;
            }
            1522 => {
            let r = &mut state.record;
            if !((state.locals[17] == 33)) { p = 1525; continue; }
            let t26: i32 = row;
            let t27: i32 = 2742;
            let t28 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t26).int(t27).build()?;
            return yield_at(state, 1527, t28);
            }
            1527 => {
            let r = &mut state.record;
            p = 1526; continue;
            }
            1525 => {
            let r = &mut state.record;
            if !((state.locals[17] == 34)) { p = 1528; continue; }
            let t29: i32 = row;
            let t30: i32 = 3370;
            let t31 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t29).int(t30).build()?;
            return yield_at(state, 1530, t31);
            }
            1530 => {
            let r = &mut state.record;
            p = 1529; continue;
            }
            1528 => {
            let r = &mut state.record;
            if !((state.locals[17] == 35)) { p = 1531; continue; }
            let t32: i32 = row;
            let t33: i32 = 3236;
            let t34 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t32).int(t33).build()?;
            return yield_at(state, 1533, t34);
            }
            1533 => {
            let r = &mut state.record;
            p = 1532; continue;
            }
            1531 => {
            let r = &mut state.record;
            if !((state.locals[17] == 36)) { p = 1534; continue; }
            let t35: i32 = row;
            let t36: i32 = 3237;
            let t37 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t35).int(t36).build()?;
            return yield_at(state, 1536, t37);
            }
            1536 => {
            let r = &mut state.record;
            p = 1535; continue;
            }
            1534 => {
            let r = &mut state.record;
            if !((state.locals[17] == 37)) { p = 1537; continue; }
            let t38: i32 = row;
            let t39: i32 = 3235;
            let t40 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t38).int(t39).build()?;
            return yield_at(state, 1539, t40);
            }
            1539 => {
            let r = &mut state.record;
            p = 1538; continue;
            }
            1537 => {
            let r = &mut state.record;
            if !((state.locals[17] == 38)) { p = 1540; continue; }
            let t41: i32 = row;
            let t42: i32 = 3044;
            let t43 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t41).int(t42).build()?;
            return yield_at(state, 1542, t43);
            }
            1542 => {
            let r = &mut state.record;
            p = 1541; continue;
            }
            1540 => {
            let r = &mut state.record;
            if !((state.locals[17] == 39)) { p = 1543; continue; }
            let t44: i32 = row;
            let t45: i32 = 3371;
            let t46 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t44).int(t45).build()?;
            return yield_at(state, 1545, t46);
            }
            1545 => {
            let r = &mut state.record;
            p = 1544; continue;
            }
            1543 => {
            let r = &mut state.record;
            if !((state.locals[17] == 40)) { p = 1546; continue; }
            let t47: i32 = row;
            let t48: i32 = 3796;
            let t49 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t47).int(t48).build()?;
            return yield_at(state, 1548, t49);
            }
            1548 => {
            let r = &mut state.record;
            p = 1547; continue;
            }
            1546 => {
            let r = &mut state.record;
            if !((state.locals[17] == 41)) { p = 1549; continue; }
            let t50: i32 = row;
            let t51: i32 = 3869;
            let t52 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t50).int(t51).build()?;
            return yield_at(state, 1551, t52);
            }
            1551 => {
            let r = &mut state.record;
            p = 1550; continue;
            }
            1549 => {
            let r = &mut state.record;
            if !((state.locals[17] == 42)) { p = 1552; continue; }
            let t53: i32 = row;
            let t54: i32 = 4079;
            let t55 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t53).int(t54).build()?;
            return yield_at(state, 1554, t55);
            }
            1554 => {
            let r = &mut state.record;
            p = 1553; continue;
            }
            1552 => {
            let r = &mut state.record;
            if !((state.locals[17] == 43)) { p = 1555; continue; }
            let t56: i32 = row;
            let t57: i32 = 4077;
            let t58 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t56).int(t57).build()?;
            return yield_at(state, 1557, t58);
            }
            1557 => {
            let r = &mut state.record;
            p = 1556; continue;
            }
            1555 => {
            let r = &mut state.record;
            if !((state.locals[17] == 44)) { p = 1558; continue; }
            let t59: i32 = row;
            let t60: i32 = 4082;
            let t61 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t59).int(t60).build()?;
            return yield_at(state, 1560, t61);
            }
            1560 => {
            let r = &mut state.record;
            p = 1559; continue;
            }
            1558 => {
            let r = &mut state.record;
            if !((state.locals[17] == 46)) { p = 1561; continue; }
            let t62: i32 = row;
            let t63: i32 = 4080;
            let t64 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t62).int(t63).build()?;
            return yield_at(state, 1563, t64);
            }
            1563 => {
            let r = &mut state.record;
            p = 1562; continue;
            }
            1561 => {
            let r = &mut state.record;
            if !((state.locals[17] == 47)) { p = 1564; continue; }
            let t65: i32 = row;
            let t66: i32 = 4081;
            let t67 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t65).int(t66).build()?;
            return yield_at(state, 1566, t67);
            }
            1566 => {
            let r = &mut state.record;
            p = 1565; continue;
            }
            1564 => {
            let r = &mut state.record;
            if !((state.locals[17] == 48)) { p = 1567; continue; }
            let t68: i32 = row;
            let t69: i32 = 4078;
            let t70 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t68).int(t69).build()?;
            return yield_at(state, 1569, t70);
            }
            1569 => {
            let r = &mut state.record;
            p = 1568; continue;
            }
            1567 => {
            let r = &mut state.record;
            if !((state.locals[17] == 49)) { p = 1570; continue; }
            let t71: i32 = row;
            let t72: i32 = 4237;
            let t73 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t71).int(t72).build()?;
            return yield_at(state, 1572, t73);
            }
            1572 => {
            let r = &mut state.record;
            p = 1571; continue;
            }
            1570 => {
            let r = &mut state.record;
            if !((state.locals[17] == 51)) { p = 1573; continue; }
            let t74: i32 = row;
            let t75: i32 = 4356;
            let t76 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t74).int(t75).build()?;
            return yield_at(state, 1575, t76);
            }
            1575 => {
            let r = &mut state.record;
            p = 1574; continue;
            }
            1573 => {
            let r = &mut state.record;
            if !((state.locals[17] == 52)) { p = 1576; continue; }
            let t77: i32 = row;
            let t78: i32 = 4357;
            let t79 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t77).int(t78).build()?;
            return yield_at(state, 1578, t79);
            }
            1578 => {
            let r = &mut state.record;
            p = 1577; continue;
            }
            1576 => {
            let r = &mut state.record;
            if !((state.locals[17] == 53)) { p = 1579; continue; }
            let t80: i32 = row;
            let t81: i32 = 4358;
            let t82 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t80).int(t81).build()?;
            return yield_at(state, 1581, t82);
            }
            1581 => {
            let r = &mut state.record;
            p = 1580; continue;
            }
            1579 => {
            let r = &mut state.record;
            if !((state.locals[17] == 54)) { p = 1582; continue; }
            let t83: i32 = row;
            let t84: i32 = 4421;
            let t85 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t83).int(t84).build()?;
            return yield_at(state, 1584, t85);
            }
            1584 => {
            let r = &mut state.record;
            p = 1583; continue;
            }
            1582 => {
            let r = &mut state.record;
            if !((state.locals[17] == 55)) { p = 1585; continue; }
            let t86: i32 = row;
            let t87: i32 = 4606;
            let t88 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t86).int(t87).build()?;
            return yield_at(state, 1587, t88);
            }
            1587 => {
            let r = &mut state.record;
            p = 1586; continue;
            }
            1585 => {
            let r = &mut state.record;
            if !((state.locals[17] == 56)) { p = 1588; continue; }
            let t89: i32 = row;
            let t90: i32 = 4979;
            let t91 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t89).int(t90).build()?;
            return yield_at(state, 1590, t91);
            }
            1590 => {
            let r = &mut state.record;
            p = 1589; continue;
            }
            1588 => {
            let r = &mut state.record;
            if !((state.locals[17] == 57)) { p = 1591; continue; }
            let t92: i32 = row;
            let t93: i32 = 4985;
            let t94 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t92).int(t93).build()?;
            return yield_at(state, 1593, t94);
            }
            1593 => {
            let r = &mut state.record;
            p = 1592; continue;
            }
            1591 => {
            let r = &mut state.record;
            if !((state.locals[17] == 58)) { p = 1594; continue; }
            let t95: i32 = row;
            let t96: i32 = 4990;
            let t97 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t95).int(t96).build()?;
            return yield_at(state, 1596, t97);
            }
            1596 => {
            let r = &mut state.record;
            p = 1595; continue;
            }
            1594 => {
            let r = &mut state.record;
            if !((state.locals[17] == 59)) { p = 1597; continue; }
            let t98: i32 = row;
            let t99: i32 = 4991;
            let t100 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t98).int(t99).build()?;
            return yield_at(state, 1599, t100);
            }
            1599 => {
            let r = &mut state.record;
            p = 1598; continue;
            }
            1597 => {
            let r = &mut state.record;
            if !((state.locals[17] == 60)) { p = 1600; continue; }
            let t101: i32 = row;
            let t102: i32 = 4992;
            let t103 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t101).int(t102).build()?;
            return yield_at(state, 1602, t103);
            }
            1602 => {
            let r = &mut state.record;
            p = 1601; continue;
            }
            1600 => {
            let r = &mut state.record;
            if !((state.locals[17] == 61)) { p = 1603; continue; }
            let t104: i32 = row;
            let t105: i32 = 5006;
            let t106 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t104).int(t105).build()?;
            return yield_at(state, 1605, t106);
            }
            1605 => {
            let r = &mut state.record;
            p = 1604; continue;
            }
            1603 => {
            let r = &mut state.record;
            if !((state.locals[17] == 62)) { p = 1606; continue; }
            let t107: i32 = row;
            let t108: i32 = 5014;
            let t109 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t107).int(t108).build()?;
            return yield_at(state, 1608, t109);
            }
            1608 => {
            let r = &mut state.record;
            p = 1607; continue;
            }
            1606 => {
            let r = &mut state.record;
            if !((state.locals[17] == 63)) { p = 1609; continue; }
            let t110: i32 = row;
            let t111: i32 = 5015;
            let t112 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t110).int(t111).build()?;
            return yield_at(state, 1611, t112);
            }
            1611 => {
            let r = &mut state.record;
            p = 1610; continue;
            }
            1609 => {
            let r = &mut state.record;
            if !((state.locals[17] == 64)) { p = 1612; continue; }
            let t113: i32 = row;
            let t114: i32 = 5016;
            let t115 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t113).int(t114).build()?;
            return yield_at(state, 1614, t115);
            }
            1614 => {
            let r = &mut state.record;
            p = 1613; continue;
            }
            1612 => {
            let r = &mut state.record;
            if !((state.locals[17] == 65)) { p = 1615; continue; }
            let t116: i32 = row;
            let t117: i32 = 5017;
            let t118 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t116).int(t117).build()?;
            return yield_at(state, 1617, t118);
            }
            1617 => {
            let r = &mut state.record;
            p = 1616; continue;
            }
            1615 => {
            let r = &mut state.record;
            if !((state.locals[17] == 66)) { p = 1618; continue; }
            let t119: i32 = row;
            let t120: i32 = 5018;
            let t121 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t119).int(t120).build()?;
            return yield_at(state, 1620, t121);
            }
            1620 => {
            let r = &mut state.record;
            p = 1619; continue;
            }
            1618 => {
            let r = &mut state.record;
            if !((state.locals[17] == 67)) { p = 1621; continue; }
            let t122: i32 = row;
            let t123: i32 = 5019;
            let t124 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t122).int(t123).build()?;
            return yield_at(state, 1623, t124);
            }
            1623 => {
            let r = &mut state.record;
            p = 1622; continue;
            }
            1621 => {
            let r = &mut state.record;
            if !((state.locals[17] == 68)) { p = 1624; continue; }
            let t125: i32 = row;
            let t126: i32 = 5020;
            let t127 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t125).int(t126).build()?;
            return yield_at(state, 1626, t127);
            }
            1626 => {
            let r = &mut state.record;
            p = 1625; continue;
            }
            1624 => {
            let r = &mut state.record;
            if !((state.locals[17] == 69)) { p = 1627; continue; }
            let t128: i32 = row;
            let t129: i32 = 5021;
            let t130 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t128).int(t129).build()?;
            return yield_at(state, 1629, t130);
            }
            1629 => {
            let r = &mut state.record;
            p = 1628; continue;
            }
            1627 => {
            let r = &mut state.record;
            if !((state.locals[17] == 70)) { p = 1630; continue; }
            let t131: i32 = row;
            let t132: i32 = 5022;
            let t133 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t131).int(t132).build()?;
            return yield_at(state, 1632, t133);
            }
            1632 => {
            let r = &mut state.record;
            p = 1631; continue;
            }
            1630 => {
            let r = &mut state.record;
            if !((state.locals[17] == 71)) { p = 1633; continue; }
            let t134: i32 = row;
            let t135: i32 = 5023;
            let t136 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t134).int(t135).build()?;
            return yield_at(state, 1635, t136);
            }
            1635 => {
            let r = &mut state.record;
            p = 1634; continue;
            }
            1633 => {
            let r = &mut state.record;
            if !((state.locals[17] == 72)) { p = 1636; continue; }
            let t137: i32 = row;
            let t138: i32 = 5024;
            let t139 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t137).int(t138).build()?;
            return yield_at(state, 1638, t139);
            }
            1638 => {
            let r = &mut state.record;
            p = 1637; continue;
            }
            1636 => {
            let r = &mut state.record;
            if !((state.locals[17] == 73)) { p = 1639; continue; }
            let t140: i32 = row;
            let t141: i32 = 5025;
            let t142 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t140).int(t141).build()?;
            return yield_at(state, 1641, t142);
            }
            1641 => {
            let r = &mut state.record;
            p = 1640; continue;
            }
            1639 => {
            let r = &mut state.record;
            if !((state.locals[17] == 74)) { p = 1642; continue; }
            let t143: i32 = row;
            let t144: i32 = 5026;
            let t145 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t143).int(t144).build()?;
            return yield_at(state, 1644, t145);
            }
            1644 => {
            let r = &mut state.record;
            p = 1643; continue;
            }
            1642 => {
            let r = &mut state.record;
            if !((state.locals[17] == 75)) { p = 1645; continue; }
            let t146: i32 = row;
            let t147: i32 = 5027;
            let t148 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t146).int(t147).build()?;
            return yield_at(state, 1647, t148);
            }
            1647 => {
            let r = &mut state.record;
            p = 1646; continue;
            }
            1645 => {
            let r = &mut state.record;
            if !((state.locals[17] == 76)) { p = 1648; continue; }
            let t149: i32 = row;
            let t150: i32 = 5028;
            let t151 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t149).int(t150).build()?;
            return yield_at(state, 1650, t151);
            }
            1650 => {
            let r = &mut state.record;
            p = 1649; continue;
            }
            1648 => {
            let r = &mut state.record;
            if !((state.locals[17] == 77)) { p = 1651; continue; }
            let t152: i32 = row;
            let t153: i32 = 5029;
            let t154 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t152).int(t153).build()?;
            return yield_at(state, 1653, t154);
            }
            1653 => {
            let r = &mut state.record;
            p = 1652; continue;
            }
            1651 => {
            let r = &mut state.record;
            if !((state.locals[17] == 78)) { p = 1654; continue; }
            let t155: i32 = row;
            let t156: i32 = 5030;
            let t157 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t155).int(t156).build()?;
            return yield_at(state, 1656, t157);
            }
            1656 => {
            let r = &mut state.record;
            p = 1655; continue;
            }
            1654 => {
            let r = &mut state.record;
            if !((state.locals[17] == 79)) { p = 1657; continue; }
            let t158: i32 = row;
            let t159: i32 = 5031;
            let t160 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t158).int(t159).build()?;
            return yield_at(state, 1659, t160);
            }
            1659 => {
            let r = &mut state.record;
            p = 1658; continue;
            }
            1657 => {
            let r = &mut state.record;
            if !((state.locals[17] == 80)) { p = 1660; continue; }
            let t161: i32 = row;
            let t162: i32 = 5032;
            let t163 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t161).int(t162).build()?;
            return yield_at(state, 1662, t163);
            }
            1662 => {
            let r = &mut state.record;
            p = 1661; continue;
            }
            1660 => {
            let r = &mut state.record;
            if !((state.locals[17] == 81)) { p = 1663; continue; }
            let t164: i32 = row;
            let t165: i32 = 5033;
            let t166 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t164).int(t165).build()?;
            return yield_at(state, 1665, t166);
            }
            1665 => {
            let r = &mut state.record;
            p = 1664; continue;
            }
            1663 => {
            let r = &mut state.record;
            if !((state.locals[17] == 82)) { p = 1666; continue; }
            let t167: i32 = row;
            let t168: i32 = 5034;
            let t169 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t167).int(t168).build()?;
            return yield_at(state, 1668, t169);
            }
            1668 => {
            let r = &mut state.record;
            p = 1667; continue;
            }
            1666 => {
            let r = &mut state.record;
            if !((state.locals[17] == 83)) { p = 1669; continue; }
            let t170: i32 = row;
            let t171: i32 = 5035;
            let t172 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t170).int(t171).build()?;
            return yield_at(state, 1671, t172);
            }
            1671 => {
            let r = &mut state.record;
            p = 1670; continue;
            }
            1669 => {
            let r = &mut state.record;
            if !((state.locals[17] == 84)) { p = 1672; continue; }
            let t173: i32 = row;
            let t174: i32 = 5036;
            let t175 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t173).int(t174).build()?;
            return yield_at(state, 1674, t175);
            }
            1674 => {
            let r = &mut state.record;
            p = 1673; continue;
            }
            1672 => {
            let r = &mut state.record;
            if !((state.locals[17] == 85)) { p = 1675; continue; }
            let t176: i32 = row;
            let t177: i32 = 5037;
            let t178 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t176).int(t177).build()?;
            return yield_at(state, 1677, t178);
            }
            1677 => {
            let r = &mut state.record;
            p = 1676; continue;
            }
            1675 => {
            let r = &mut state.record;
            if !((state.locals[17] == 86)) { p = 1678; continue; }
            let t179: i32 = row;
            let t180: i32 = 5038;
            let t181 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t179).int(t180).build()?;
            return yield_at(state, 1680, t181);
            }
            1680 => {
            let r = &mut state.record;
            p = 1679; continue;
            }
            1678 => {
            let r = &mut state.record;
            if !((state.locals[17] == 87)) { p = 1681; continue; }
            let t182: i32 = row;
            let t183: i32 = 5039;
            let t184 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t182).int(t183).build()?;
            return yield_at(state, 1683, t184);
            }
            1683 => {
            let r = &mut state.record;
            p = 1682; continue;
            }
            1681 => {
            let r = &mut state.record;
            if !((state.locals[17] == 88)) { p = 1684; continue; }
            let t185: i32 = row;
            let t186: i32 = 5040;
            let t187 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t185).int(t186).build()?;
            return yield_at(state, 1686, t187);
            }
            1686 => {
            let r = &mut state.record;
            p = 1685; continue;
            }
            1684 => {
            let r = &mut state.record;
            if !((state.locals[17] == 89)) { p = 1687; continue; }
            let t188: i32 = row;
            let t189: i32 = 5044;
            let t190 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t188).int(t189).build()?;
            return yield_at(state, 1689, t190);
            }
            1689 => {
            let r = &mut state.record;
            p = 1688; continue;
            }
            1687 => {
            let r = &mut state.record;
            if !((state.locals[17] == 90)) { p = 1690; continue; }
            let t191: i32 = row;
            let t192: i32 = 5112;
            let t193 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t191).int(t192).build()?;
            return yield_at(state, 1692, t193);
            }
            1692 => {
            let r = &mut state.record;
            p = 1691; continue;
            }
            1690 => {
            let r = &mut state.record;
            if !((state.locals[17] == 91)) { p = 1693; continue; }
            let t194: i32 = row;
            let t195: i32 = 5362;
            let t196 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t194).int(t195).build()?;
            return yield_at(state, 1695, t196);
            }
            1695 => {
            let r = &mut state.record;
            p = 1694; continue;
            }
            1693 => {
            let r = &mut state.record;
            if !((state.locals[17] == 92)) { p = 1696; continue; }
            let t197: i32 = row;
            let t198: i32 = 5582;
            let t199 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t197).int(t198).build()?;
            return yield_at(state, 1698, t199);
            }
            1698 => {
            let r = &mut state.record;
            p = 1697; continue;
            }
            1696 => {
            let r = &mut state.record;
            if !((state.locals[17] == 93)) { p = 1699; continue; }
            let t200: i32 = row;
            let t201: i32 = 5578;
            let t202 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t200).int(t201).build()?;
            return yield_at(state, 1701, t202);
            }
            1701 => {
            let r = &mut state.record;
            p = 1700; continue;
            }
            1699 => {
            let r = &mut state.record;
            if !((state.locals[17] == 94)) { p = 1702; continue; }
            let t203: i32 = row;
            let t204: i32 = 5580;
            let t205 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t203).int(t204).build()?;
            return yield_at(state, 1704, t205);
            }
            1704 => {
            let r = &mut state.record;
            p = 1703; continue;
            }
            1702 => {
            let r = &mut state.record;
            if !((state.locals[17] == 95)) { p = 1705; continue; }
            let t206: i32 = row;
            let t207: i32 = 5579;
            let t208 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t206).int(t207).build()?;
            return yield_at(state, 1707, t208);
            }
            1707 => {
            let r = &mut state.record;
            p = 1706; continue;
            }
            1705 => {
            let r = &mut state.record;
            if !((state.locals[17] == 96)) { p = 1708; continue; }
            let t209: i32 = row;
            let t210: i32 = 5538;
            let t211 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t209).int(t210).build()?;
            return yield_at(state, 1710, t211);
            }
            1710 => {
            let r = &mut state.record;
            p = 1709; continue;
            }
            1708 => {
            let r = &mut state.record;
            if !((state.locals[17] == 97)) { p = 1711; continue; }
            let t212: i32 = row;
            let t213: i32 = 5539;
            let t214 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t212).int(t213).build()?;
            return yield_at(state, 1713, t214);
            }
            1713 => {
            let r = &mut state.record;
            p = 1712; continue;
            }
            1711 => {
            let r = &mut state.record;
            if !((state.locals[17] == 98)) { p = 1714; continue; }
            let t215: i32 = row;
            let t216: i32 = 5581;
            let t217 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t215).int(t216).build()?;
            return yield_at(state, 1716, t217);
            }
            1716 => {
            let r = &mut state.record;
            p = 1715; continue;
            }
            1714 => {
            let r = &mut state.record;
            if !((state.locals[17] == 99)) { p = 1717; continue; }
            let t218: i32 = row;
            let t219: i32 = 5637;
            let t220 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t218).int(t219).build()?;
            return yield_at(state, 1719, t220);
            }
            1719 => {
            let r = &mut state.record;
            p = 1718; continue;
            }
            1717 => {
            let r = &mut state.record;
            if !((state.locals[17] == 100)) { p = 1720; continue; }
            let t221: i32 = row;
            let t222: i32 = 5639;
            let t223 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t221).int(t222).build()?;
            return yield_at(state, 1722, t223);
            }
            1722 => {
            let r = &mut state.record;
            p = 1721; continue;
            }
            1720 => {
            let r = &mut state.record;
            if !((state.locals[17] == 101)) { p = 1723; continue; }
            let t224: i32 = row;
            let t225: i32 = 5638;
            let t226 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t224).int(t225).build()?;
            return yield_at(state, 1725, t226);
            }
            1725 => {
            let r = &mut state.record;
            p = 1724; continue;
            }
            1723 => {
            let r = &mut state.record;
            if !((state.locals[17] == 104)) { p = 1726; continue; }
            let t227: i32 = row;
            let t228: i32 = 6144;
            let t229 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t227).int(t228).build()?;
            return yield_at(state, 1728, t229);
            }
            1728 => {
            let r = &mut state.record;
            p = 1727; continue;
            }
            1726 => {
            let r = &mut state.record;
            if !(((state.locals[17] == 102) || (state.locals[17] == 103))) { p = 1729; continue; }
            let t230: i32 = row;
            let t231: i32 = 6145;
            let t232 = OutWriter::call(PLAYER_CALL_ITEM_SET_DEFAULTS).item(t230).int(t231).build()?;
            return yield_at(state, 1730, t232);
            }
            1730 => {
            let r = &mut state.record;
            p = 1729; continue;
            }
            1729 => {
            let r = &mut state.record;
            p = 1727; continue;
            }
            1727 => {
            let r = &mut state.record;
            p = 1724; continue;
            }
            1724 => {
            let r = &mut state.record;
            p = 1721; continue;
            }
            1721 => {
            let r = &mut state.record;
            p = 1718; continue;
            }
            1718 => {
            let r = &mut state.record;
            p = 1715; continue;
            }
            1715 => {
            let r = &mut state.record;
            p = 1712; continue;
            }
            1712 => {
            let r = &mut state.record;
            p = 1709; continue;
            }
            1709 => {
            let r = &mut state.record;
            p = 1706; continue;
            }
            1706 => {
            let r = &mut state.record;
            p = 1703; continue;
            }
            1703 => {
            let r = &mut state.record;
            p = 1700; continue;
            }
            1700 => {
            let r = &mut state.record;
            p = 1697; continue;
            }
            1697 => {
            let r = &mut state.record;
            p = 1694; continue;
            }
            1694 => {
            let r = &mut state.record;
            p = 1691; continue;
            }
            1691 => {
            let r = &mut state.record;
            p = 1688; continue;
            }
            1688 => {
            let r = &mut state.record;
            p = 1685; continue;
            }
            1685 => {
            let r = &mut state.record;
            p = 1682; continue;
            }
            1682 => {
            let r = &mut state.record;
            p = 1679; continue;
            }
            1679 => {
            let r = &mut state.record;
            p = 1676; continue;
            }
            1676 => {
            let r = &mut state.record;
            p = 1673; continue;
            }
            1673 => {
            let r = &mut state.record;
            p = 1670; continue;
            }
            1670 => {
            let r = &mut state.record;
            p = 1667; continue;
            }
            1667 => {
            let r = &mut state.record;
            p = 1664; continue;
            }
            1664 => {
            let r = &mut state.record;
            p = 1661; continue;
            }
            1661 => {
            let r = &mut state.record;
            p = 1658; continue;
            }
            1658 => {
            let r = &mut state.record;
            p = 1655; continue;
            }
            1655 => {
            let r = &mut state.record;
            p = 1652; continue;
            }
            1652 => {
            let r = &mut state.record;
            p = 1649; continue;
            }
            1649 => {
            let r = &mut state.record;
            p = 1646; continue;
            }
            1646 => {
            let r = &mut state.record;
            p = 1643; continue;
            }
            1643 => {
            let r = &mut state.record;
            p = 1640; continue;
            }
            1640 => {
            let r = &mut state.record;
            p = 1637; continue;
            }
            1637 => {
            let r = &mut state.record;
            p = 1634; continue;
            }
            1634 => {
            let r = &mut state.record;
            p = 1631; continue;
            }
            1631 => {
            let r = &mut state.record;
            p = 1628; continue;
            }
            1628 => {
            let r = &mut state.record;
            p = 1625; continue;
            }
            1625 => {
            let r = &mut state.record;
            p = 1622; continue;
            }
            1622 => {
            let r = &mut state.record;
            p = 1619; continue;
            }
            1619 => {
            let r = &mut state.record;
            p = 1616; continue;
            }
            1616 => {
            let r = &mut state.record;
            p = 1613; continue;
            }
            1613 => {
            let r = &mut state.record;
            p = 1610; continue;
            }
            1610 => {
            let r = &mut state.record;
            p = 1607; continue;
            }
            1607 => {
            let r = &mut state.record;
            p = 1604; continue;
            }
            1604 => {
            let r = &mut state.record;
            p = 1601; continue;
            }
            1601 => {
            let r = &mut state.record;
            p = 1598; continue;
            }
            1598 => {
            let r = &mut state.record;
            p = 1595; continue;
            }
            1595 => {
            let r = &mut state.record;
            p = 1592; continue;
            }
            1592 => {
            let r = &mut state.record;
            p = 1589; continue;
            }
            1589 => {
            let r = &mut state.record;
            p = 1586; continue;
            }
            1586 => {
            let r = &mut state.record;
            p = 1583; continue;
            }
            1583 => {
            let r = &mut state.record;
            p = 1580; continue;
            }
            1580 => {
            let r = &mut state.record;
            p = 1577; continue;
            }
            1577 => {
            let r = &mut state.record;
            p = 1574; continue;
            }
            1574 => {
            let r = &mut state.record;
            p = 1571; continue;
            }
            1571 => {
            let r = &mut state.record;
            p = 1568; continue;
            }
            1568 => {
            let r = &mut state.record;
            p = 1565; continue;
            }
            1565 => {
            let r = &mut state.record;
            p = 1562; continue;
            }
            1562 => {
            let r = &mut state.record;
            p = 1559; continue;
            }
            1559 => {
            let r = &mut state.record;
            p = 1556; continue;
            }
            1556 => {
            let r = &mut state.record;
            p = 1553; continue;
            }
            1553 => {
            let r = &mut state.record;
            p = 1550; continue;
            }
            1550 => {
            let r = &mut state.record;
            p = 1547; continue;
            }
            1547 => {
            let r = &mut state.record;
            p = 1544; continue;
            }
            1544 => {
            let r = &mut state.record;
            p = 1541; continue;
            }
            1541 => {
            let r = &mut state.record;
            p = 1538; continue;
            }
            1538 => {
            let r = &mut state.record;
            p = 1535; continue;
            }
            1535 => {
            let r = &mut state.record;
            p = 1532; continue;
            }
            1532 => {
            let r = &mut state.record;
            p = 1529; continue;
            }
            1529 => {
            let r = &mut state.record;
            p = 1526; continue;
            }
            1526 => {
            let r = &mut state.record;
            p = 1523; continue;
            }
            1523 => {
            let r = &mut state.record;
            p = 1520; continue;
            }
            1520 => {
            let r = &mut state.record;
            p = 1517; continue;
            }
            1517 => {
            let r = &mut state.record;
            p = 1514; continue;
            }
            1514 => {
            let r = &mut state.record;
            p = 1511; continue;
            }
            1511 => {
            let r = &mut state.record;
            p = 1030; continue;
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

    /// Runs the segment for item 576, answering the getter CALLs 600 (curMusic) and 601 (maxMusic) with the given values.
    /// Returns the outcome and every CALL as (id, ints[1], ints[2]).
    fn drive_music(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, cur: i32, max: i32) -> (Result<PlayerCommand, i32>, Vec<(i32, i32, i32)>) {
        let mut calls = Vec::new();
        let mut last = 0;
        for _ in 0..512 {
            let mut host = PlayerHostResult::default();
            host.ints[0] = match last {
                PLAYER_CALL_GET_CUR_MUSIC => cur,
                PLAYER_CALL_GET_MAX_MUSIC => max,
                _ => 0,
            };
            match equip_segment(state, Some(&host), ctx, rng) {
                Ok(c) if { c.kind } == CALL_KIND => {
                    last = { c.ints }[0];
                    calls.push(({ c.ints }[0], { c.ints }[1], { c.ints }[2]));
                }
                other => return (other, calls),
            }
        }
        panic!("segment did not finish within 512 steps");
    }

    /// A seed whose first `Main.rand.Next(540)` is `want_zero` (true: a hit, false: a miss).
    fn seed_for_draw(want_zero: bool) -> i32 {
        (1..100_000)
            .find(|&s| (UnifiedRandom::new(s).next_max(540) == Ok(0)) == want_zero)
            .expect("a seed with that first draw")
    }

    #[test]
    fn item_576_draw_miss_skips_the_music_branch() {
        let cells = items(576, -1, 0);
        let (ps, ns, pr) = tables_empty();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &pr, items: &cells };
        let mut state = state_for(SEGMENT_B);
        let mut rng = UnifiedRandom::new(seed_for_draw(false));
        let (c, calls) = drive_music(&mut state, &ctx, &mut rng, 1, 105);
        assert_eq!({ c.unwrap().kind }, { done().kind });
        // No getter is read after a miss; only the ApplyMusicBox call follows.
        assert_eq!(calls.iter().map(|x| x.0).collect::<Vec<_>>(), vec![PLAYER_CALL_APPLY_MUSIC_BOX]);
    }

    #[test]
    fn item_576_curmusic_out_of_range_skips_the_music_branch() {
        let cells = items(576, -1, 0);
        let (ps, ns, pr) = tables_empty();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &pr, items: &cells };
        // curMusic = 0 fails `> 0`: no maxMusic read, no sound, no SetDefaults.
        let mut state = state_for(SEGMENT_B);
        let mut rng = UnifiedRandom::new(seed_for_draw(true));
        let (c, calls) = drive_music(&mut state, &ctx, &mut rng, 0, 105);
        assert_eq!({ c.unwrap().kind }, { done().kind });
        assert_eq!(calls.iter().map(|x| x.0).collect::<Vec<_>>(), vec![PLAYER_CALL_GET_CUR_MUSIC, PLAYER_CALL_APPLY_MUSIC_BOX]);
        // curMusic above maxMusic fails `<= maxMusic`: both getters are read, then the branch is skipped.
        let mut state = state_for(SEGMENT_B);
        let mut rng = UnifiedRandom::new(seed_for_draw(true));
        let (c, calls) = drive_music(&mut state, &ctx, &mut rng, 50, 49);
        assert_eq!({ c.unwrap().kind }, { done().kind });
        assert_eq!(
            calls.iter().map(|x| x.0).collect::<Vec<_>>(),
            vec![PLAYER_CALL_GET_CUR_MUSIC, PLAYER_CALL_GET_MAX_MUSIC, PLAYER_CALL_APPLY_MUSIC_BOX]
        );
    }

    #[test]
    fn item_576_mapped_music_id_sets_the_item_through_setdefaults() {
        let cells = items(576, -1, 0);
        let (ps, ns, pr) = tables_empty();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &pr, items: &cells };
        let mut state = state_for(SEGMENT_B);
        let mut rng = UnifiedRandom::new(seed_for_draw(true));
        // curMusic 1: `num7 = 0` (pristine 15746), so SetDefaults(0 + 562) on the item row 0.
        let (c, calls) = drive_music(&mut state, &ctx, &mut rng, 1, 105);
        assert_eq!({ c.unwrap().kind }, { done().kind });
        assert_eq!(
            calls,
            vec![
                (PLAYER_CALL_GET_CUR_MUSIC, 0, 0),
                (PLAYER_CALL_GET_MAX_MUSIC, 0, 0),
                (PLAYER_CALL_PLAY_SOUND, 166, 0),
                (PLAYER_CALL_ITEM_SET_DEFAULTS, 0, 562),
                (PLAYER_CALL_APPLY_MUSIC_BOX, 0, 0),
            ]
        );
    }

    #[test]
    fn item_576_index_105_throws_like_pristine() {
        let cells = items(576, -1, 0);
        let (ps, ns, pr) = tables_empty();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &pr, items: &cells };
        let mut state = state_for(SEGMENT_B);
        let mut rng = UnifiedRandom::new(seed_for_draw(true));
        let (c, calls) = drive_music(&mut state, &ctx, &mut rng, 105, 105);
        // The last CALL is the throw; the driver resumes once more, and that resume is an error (the host never does).
        assert_eq!(calls.last(), Some(&(PLAYER_CALL_THROW_PRISTINE, PLAYER_THROW_INDEX_OUT_OF_RANGE, 0)));
        assert_eq!(c.unwrap_err(), PLAYER_ERR_BAD_STATE);
    }

    #[test]
    fn can_be_recorded_is_true_except_the_four_listed_ids() {
        assert_eq!(can_be_recorded(0), Some(false));
        assert_eq!(can_be_recorded(1), Some(true));
        assert_eq!(can_be_recorded(28), Some(false));
        assert_eq!(can_be_recorded(45), Some(false));
        assert_eq!(can_be_recorded(102), Some(false));
        assert_eq!(can_be_recorded(104), Some(true));
        assert_eq!(can_be_recorded(105), None);
        assert_eq!(can_be_recorded(-1), None);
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
