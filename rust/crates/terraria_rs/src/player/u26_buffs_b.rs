//! ABI 34 unit 26 `buffs_b`. Ported (generated from the pristine statements, then reviewed; admitted).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * none of its own: this unit is a segment of a chained entry (below).
//!
//! Source (pristine Player.cs, ~706 lines): UpdateBuffs segment B 10688-11393 (the chain branches from `buffType[j] == 135` to `== 27 || 101 || 102`).
//!
//! Segment of the `UpdateBuffs` chain (`player/buffs.rs`, `player::buffs_chain`): [`buffs_segment`] runs the phases of
//! this segment; hand over with `buffs::segment_next` / `buffs::next_buff`. Entry 400 is admitted when units 25..=27
//! all set `ADMITTED`.
//!
//! Ids: presentation and service `player_unit_id(26, 0..=999)` = 226000..=226999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit26BuffsB.cs` (`PresentationUnit26` / `ServiceUnit26`).

use super::*;
use super::equip::{cur_item, draw};
use super::buffs::{add_buff, del_buff};
use super::buffs::{buff_immune_checked, buff_info, buff_time_checked, buff_type_checked, nebula_buffs, next_buff, segment_next, set_buff_time, set_buff_type, spawn_pet_if_needed_and_set_time, AFTER_LOOP, BUFF_TIME_LEFT_DOES_NOT_DECREASE, SEGMENT_B, SEGMENT_C};

/// Admitted: every statement of this segment is native or a CALL (integration gate, plan 58).
pub const ADMITTED: bool = true;

/// Per-entry admission (the unit is one segment of the chained entry 400; see `buffs::buffs_chain`).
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

/// This unit's segment of `UpdateBuffs` (phases 1000..=1999). Segment B (pristine 10688-11393): the chain's branches for buffType 135..27/101/102. A matched branch ends the iteration (next_buff); no match hands over to SEGMENT_C.
#[allow(unused_variables, unused_mut, unused_assignments, unused_labels)]
pub fn buffs_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let mut p = state.phase;
    loop {
        match p {
                1000 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 135)) { p = 1001; continue; }
                if (((({ r.owned_projectile_counts })[(393) as usize] > 0) || (({ r.owned_projectile_counts })[(394) as usize] > 0)) || (({ r.owned_projectile_counts })[(395) as usize] > 0)) {
                    r.pirate_minion = 1;
                }
                if !(!((r.pirate_minion != 0))) { p = 1003; continue; }
                let t1: i32 = state.locals[0];
                del_buff(&mut state.record, t1)?;
                p = 1005; continue;
                }
                1005 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1004; continue;
                }
                1003 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1004; continue;
                }
                1004 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1002; continue;
                }
                1001 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 214)) { p = 1006; continue; }
                if (({ r.owned_projectile_counts })[(758) as usize] > 0) {
                    r.vampire_frog = 1;
                }
                if !(!((r.vampire_frog != 0))) { p = 1008; continue; }
                let t3: i32 = state.locals[0];
                del_buff(&mut state.record, t3)?;
                p = 1010; continue;
                }
                1010 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1009; continue;
                }
                1008 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1009; continue;
                }
                1009 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1007; continue;
                }
                1006 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 139)) { p = 1011; continue; }
                if (({ r.owned_projectile_counts })[(407) as usize] > 0) {
                    r.sharknado_minion = 1;
                }
                if !(!((r.sharknado_minion != 0))) { p = 1013; continue; }
                let t5: i32 = state.locals[0];
                del_buff(&mut state.record, t5)?;
                p = 1015; continue;
                }
                1015 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1014; continue;
                }
                1013 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1014; continue;
                }
                1014 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1012; continue;
                }
                1011 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 140)) { p = 1016; continue; }
                if (({ r.owned_projectile_counts })[(423) as usize] > 0) {
                    r.ufo_minion = 1;
                }
                if !(!((r.ufo_minion != 0))) { p = 1018; continue; }
                let t7: i32 = state.locals[0];
                del_buff(&mut state.record, t7)?;
                p = 1020; continue;
                }
                1020 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1019; continue;
                }
                1018 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1019; continue;
                }
                1019 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1017; continue;
                }
                1016 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 182)) { p = 1021; continue; }
                if (({ r.owned_projectile_counts })[(613) as usize] > 0) {
                    r.stardust_minion = 1;
                }
                if !(!((r.stardust_minion != 0))) { p = 1023; continue; }
                let t9: i32 = state.locals[0];
                del_buff(&mut state.record, t9)?;
                p = 1025; continue;
                }
                1025 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1024; continue;
                }
                1023 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1024; continue;
                }
                1024 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1022; continue;
                }
                1021 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 213)) { p = 1026; continue; }
                if (({ r.owned_projectile_counts })[(755) as usize] > 0) {
                    r.bats_of_light = 1;
                }
                if !(!((r.bats_of_light != 0))) { p = 1028; continue; }
                let t11: i32 = state.locals[0];
                del_buff(&mut state.record, t11)?;
                p = 1030; continue;
                }
                1030 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1029; continue;
                }
                1028 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1029; continue;
                }
                1029 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1027; continue;
                }
                1026 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 216)) { p = 1031; continue; }
                state.locals[7] = (true) as i32;
                if !((({ r.owned_projectile_counts })[(759) as usize] > 0)) { p = 1033; continue; }
                r.baby_bird = 1;
                p = 1034; continue;
                }
                1033 => {
                let r = &mut state.record;
                if !((r.who_am_i == ctx.input.my_player)) { p = 1035; continue; }
                if !((r.num_minions < r.max_minions)) { p = 1036; continue; }
                let t13: i32 = 4281;
                // FindItem(4281) (pristine 56763), native over the inventory rows (ABI 34 gate I9 decision 4).
                state.locals[8] = find_item(ctx, t13)?;
                p = 1037; continue;
                }
                1037 => {
                let r = &mut state.record;
                if !((state.locals[8] != (-1))) { p = 1038; continue; }
                let t15: i32 = 1;
                let t16: i32 = state.locals[8];
                let t17: i32 = 0;
                let t18: i32 = 0;
                let t19: i32 = r.who_am_i;
                let t20: f32 = r.position_x + (((r.width as f32)) / 2.0f32);
                let t21: f32 = r.position_y;
                let t22: f32 = 0.0f32;
                let t23: f32 = 0.0f32;
                let t24 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t15).int(t16).int(t17).int(t18).int(t19).float(t20).float(t21).float(t22).float(t23).build()?;
                return yield_at(state, 1039, t24);
                }
                1039 => {
                let r = &mut state.record;
                let ih = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                let mut l_num15: i32 = ih.ints[0];
                let t25: i32 = l_num15;
                let t26: i32 = cur_item(ctx, state.locals[8])?.damage;
                let t27 = OutWriter::call(PLAYER_CALL_SET_PROJECTILE_ORIGINAL_DAMAGE).int(t25).int(t26).build()?;
                return yield_at(state, 1040, t27);
                }
                1040 => {
                let r = &mut state.record;
                r.baby_bird = 1;
                p = 1038; continue;
                }
                1038 => {
                let r = &mut state.record;
                p = 1036; continue;
                }
                1036 => {
                let r = &mut state.record;
                if !(!((r.baby_bird != 0))) { p = 1041; continue; }
                let t28: i32 = state.locals[0];
                del_buff(&mut state.record, t28)?;
                p = 1042; continue;
                }
                1042 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                state.locals[7] = (false) as i32;
                p = 1041; continue;
                }
                1041 => {
                let r = &mut state.record;
                p = 1035; continue;
                }
                1035 => {
                let r = &mut state.record;
                p = 1034; continue;
                }
                1034 => {
                let r = &mut state.record;
                if (state.locals[7] != 0) {
                    set_buff_time(r, state.locals[0], 18000)?;
                }
                return next_buff(state);
                p = 1032; continue;
                }
                1031 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 355)) { p = 1043; continue; }
                if (({ r.owned_projectile_counts })[(1022) as usize] > 0) {
                    r.dead_cells_mushroom_boi_minion = 1;
                }
                if !(!((r.dead_cells_mushroom_boi_minion != 0))) { p = 1045; continue; }
                let t30: i32 = state.locals[0];
                del_buff(&mut state.record, t30)?;
                p = 1047; continue;
                }
                1047 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1046; continue;
                }
                1045 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1046; continue;
                }
                1046 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1044; continue;
                }
                1043 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 385)) { p = 1048; continue; }
                if (({ r.owned_projectile_counts })[(1093) as usize] > 0) {
                    r.palworld_cattiva_minion = 1;
                }
                if !(!((r.palworld_cattiva_minion != 0))) { p = 1050; continue; }
                let t32: i32 = state.locals[0];
                del_buff(&mut state.record, t32)?;
                p = 1052; continue;
                }
                1052 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1051; continue;
                }
                1050 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1051; continue;
                }
                1051 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1049; continue;
                }
                1048 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 393)) { p = 1053; continue; }
                if (({ r.owned_projectile_counts })[(1118) as usize] > 0) {
                    r.clay_pot_minion = 1;
                }
                if !(!((r.clay_pot_minion != 0))) { p = 1055; continue; }
                let t34: i32 = state.locals[0];
                del_buff(&mut state.record, t34)?;
                p = 1057; continue;
                }
                1057 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1056; continue;
                }
                1055 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1056; continue;
                }
                1056 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1054; continue;
                }
                1053 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 394)) { p = 1058; continue; }
                if (({ r.owned_projectile_counts })[(1119) as usize] > 0) {
                    r.forbidden_minion = 1;
                }
                if !(!((r.forbidden_minion != 0))) { p = 1060; continue; }
                let t36: i32 = state.locals[0];
                del_buff(&mut state.record, t36)?;
                p = 1062; continue;
                }
                1062 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1061; continue;
                }
                1060 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1061; continue;
                }
                1061 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1059; continue;
                }
                1058 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 386)) { p = 1063; continue; }
                if (({ r.owned_projectile_counts })[(1094) as usize] > 0) {
                    r.palworld_foxsparks_minion = 1;
                }
                if !(!((r.palworld_foxsparks_minion != 0))) { p = 1065; continue; }
                let t38: i32 = state.locals[0];
                del_buff(&mut state.record, t38)?;
                p = 1067; continue;
                }
                1067 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1066; continue;
                }
                1065 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1066; continue;
                }
                1066 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1064; continue;
                }
                1063 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 389)) { p = 1068; continue; }
                if (({ r.owned_projectile_counts })[(1112) as usize] > 0) {
                    r.palworld_trusty_cattiva_minion = 1;
                }
                if !(!((r.palworld_trusty_cattiva_minion != 0))) { p = 1070; continue; }
                let t40: i32 = state.locals[0];
                del_buff(&mut state.record, t40)?;
                p = 1072; continue;
                }
                1072 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1071; continue;
                }
                1070 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1071; continue;
                }
                1071 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1069; continue;
                }
                1068 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 390)) { p = 1073; continue; }
                if (({ r.owned_projectile_counts })[(1113) as usize] > 0) {
                    r.palworld_trusty_foxsparks_minion = 1;
                }
                if !(!((r.palworld_trusty_foxsparks_minion != 0))) { p = 1075; continue; }
                let t42: i32 = state.locals[0];
                del_buff(&mut state.record, t42)?;
                p = 1077; continue;
                }
                1077 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1076; continue;
                }
                1075 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1076; continue;
                }
                1076 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1074; continue;
                }
                1073 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 325)) { p = 1078; continue; }
                if (({ r.owned_projectile_counts })[(951) as usize] > 0) {
                    r.flinx_minion = 1;
                }
                if !(!((r.flinx_minion != 0))) { p = 1080; continue; }
                let t44: i32 = state.locals[0];
                del_buff(&mut state.record, t44)?;
                p = 1082; continue;
                }
                1082 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1081; continue;
                }
                1080 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1081; continue;
                }
                1081 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1079; continue;
                }
                1078 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 335)) { p = 1083; continue; }
                if (({ r.owned_projectile_counts })[(970) as usize] > 0) {
                    r.abigail_minion = 1;
                }
                if !(!((r.abigail_minion != 0))) { p = 1085; continue; }
                let t46: i32 = state.locals[0];
                del_buff(&mut state.record, t46)?;
                p = 1087; continue;
                }
                1087 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1086; continue;
                }
                1085 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1086; continue;
                }
                1086 => {
                let r = &mut state.record;
                if !((r.who_am_i == ctx.input.my_player)) { p = 1088; continue; }
                let t48 = OutWriter::call_entry(PLAYER_ENTRY_UPDATE_ABIGAIL_STATUS).build()?;
                return yield_at(state, 1089, t48);
                }
                1089 => {
                let r = &mut state.record;
                p = 1088; continue;
                }
                1088 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1084; continue;
                }
                1083 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 263)) { p = 1090; continue; }
                if (({ r.owned_projectile_counts })[(831) as usize] > 0) {
                    r.storm_tiger = 1;
                }
                if !(!((r.storm_tiger != 0))) { p = 1092; continue; }
                let t49: i32 = state.locals[0];
                del_buff(&mut state.record, t49)?;
                p = 1094; continue;
                }
                1094 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1093; continue;
                }
                1092 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1093; continue;
                }
                1093 => {
                let r = &mut state.record;
                if !((r.who_am_i == ctx.input.my_player)) { p = 1095; continue; }
                let t51 = OutWriter::call_entry(PLAYER_ENTRY_UPDATE_STORM_TIGER_STATUS).build()?;
                return yield_at(state, 1096, t51);
                }
                1096 => {
                let r = &mut state.record;
                p = 1095; continue;
                }
                1095 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1091; continue;
                }
                1090 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 271)) { p = 1097; continue; }
                if (({ r.owned_projectile_counts })[(864) as usize] > 0) {
                    r.smolstar = 1;
                }
                if !(!((r.smolstar != 0))) { p = 1099; continue; }
                let t52: i32 = state.locals[0];
                del_buff(&mut state.record, t52)?;
                p = 1101; continue;
                }
                1101 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1100; continue;
                }
                1099 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1100; continue;
                }
                1100 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1098; continue;
                }
                1097 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 322)) { p = 1102; continue; }
                if (({ r.owned_projectile_counts })[(946) as usize] > 0) {
                    r.empress_blade = 1;
                }
                if !(!((r.empress_blade != 0))) { p = 1104; continue; }
                let t54: i32 = state.locals[0];
                del_buff(&mut state.record, t54)?;
                p = 1106; continue;
                }
                1106 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1105; continue;
                }
                1104 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1105; continue;
                }
                1105 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1103; continue;
                }
                1102 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 187)) { p = 1107; continue; }
                if (({ r.owned_projectile_counts })[(623) as usize] > 0) {
                    r.stardust_guardian = 1;
                }
                if !(!((r.stardust_guardian != 0))) { p = 1109; continue; }
                let t56: i32 = state.locals[0];
                del_buff(&mut state.record, t56)?;
                p = 1111; continue;
                }
                1111 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1110; continue;
                }
                1109 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1110; continue;
                }
                1110 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1108; continue;
                }
                1107 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 188)) { p = 1112; continue; }
                if (({ r.owned_projectile_counts })[(625) as usize] > 0) {
                    r.stardust_dragon = 1;
                }
                if !(!((r.stardust_dragon != 0))) { p = 1114; continue; }
                let t58: i32 = state.locals[0];
                del_buff(&mut state.record, t58)?;
                p = 1116; continue;
                }
                1116 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1115; continue;
                }
                1114 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1115; continue;
                }
                1115 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1113; continue;
                }
                1112 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 161)) { p = 1117; continue; }
                if (({ r.owned_projectile_counts })[(533) as usize] > 0) {
                    r.deadly_sphere_minion = 1;
                }
                if !(!((r.deadly_sphere_minion != 0))) { p = 1119; continue; }
                let t60: i32 = state.locals[0];
                del_buff(&mut state.record, t60)?;
                p = 1121; continue;
                }
                1121 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1120; continue;
                }
                1119 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 1120; continue;
                }
                1120 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1118; continue;
                }
                1117 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 37)) { p = 1122; continue; }
                let t62 = OutWriter::call(PLAYER_CALL_GET_WOF_NPC_INDEX).build()?;
                return yield_at(state, 1124, t62);
                }
                1124 => {
                let r = &mut state.record;
                let gh3ad12516 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[1] = gh3ad12516.ints[0];
                let t63: i32 = state.locals[1];
                let t64 = OutWriter::call(PLAYER_CALL_NPC_STATE).int(t63).build()?;
                return yield_at(state, 1125, t64);
                }
                1125 => {
                let r = &mut state.record;
                let ghba3f9156 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[2] = (ghba3f9156.ints[0] != 0) as i32;
                state.locals[3] = (ghba3f9156.ints[1] != 0) as i32;
                state.locals[4] = (ghba3f9156.ints[2] != 0) as i32;
                state.locals[5] = ghba3f9156.ints[3];
                state.locals[6] = ghba3f9156.ints[4];
                if !((((state.locals[1] >= 0) && (state.locals[2] != 0)) && (state.locals[6] == 113))) { p = 1126; continue; }
                r.gross = 1;
                set_buff_time(r, state.locals[0], 10)?;
                p = 1127; continue;
                }
                1126 => {
                let r = &mut state.record;
                let t65: i32 = state.locals[0];
                del_buff(&mut state.record, t65)?;
                p = 1128; continue;
                }
                1128 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 1127; continue;
                }
                1127 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1123; continue;
                }
                1122 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 38)) { p = 1129; continue; }
                set_buff_time(r, state.locals[0], 10)?;
                r.tongued = 1;
                return next_buff(state);
                p = 1130; continue;
                }
                1129 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? == 376) && (r.who_am_i == ctx.input.my_player))) { p = 1131; continue; }
                // TorchGodsFlavor (native sub-machine, ABI 34 gate I9 decision 2); it returns to the phase 1133.
                state.extra[9] = 1133;
                state.phase = super::torch::P_FLAVOR;
                p = super::torch::P_FLAVOR;
                continue;
                }
                2000..=2006 => {
                match super::torch::flavor_step(state, host, ctx, rng)? {
                    Some(c) => return Ok(c),
                    None => { p = state.extra[9] as u16; continue; }
                }
                }
                1133 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1132; continue;
                }
                1131 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 146)) { p = 1134; continue; }
                r.move_speed += 0.1f32;
                r.move_speed *= 1.1f32;
                r.sunflower = 1;
                return next_buff(state);
                p = 1135; continue;
                }
                1134 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 19)) { p = 1136; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.light_orb = 1;
                let mut l_flag3: bool = true;
                if (({ r.owned_projectile_counts })[(18) as usize] > 0) {
                    l_flag3 = false;
                }
                if !((l_flag3 && (r.who_am_i == ctx.input.my_player))) { p = 1138; continue; }
                let t68: i32 = 0;
                let t69: i32 = state.locals[0];
                let t70: i32 = 18;
                let t71: i32 = 0;
                let t72: i32 = r.who_am_i;
                let t73: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t74: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t75: f32 = 0f32;
                let t76: f32 = 0f32;
                let t77: f32 = 0f32;
                let t78 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t68).int(t69).int(t70).int(t71).int(t72).float(t73).float(t74).float(t75).float(t76).float(t77).build()?;
                return yield_at(state, 1139, t78);
                }
                1139 => {
                let r = &mut state.record;
                p = 1138; continue;
                }
                1138 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1137; continue;
                }
                1136 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 155)) { p = 1140; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.crimson_heart = 1;
                let mut l_flag4: bool = true;
                if (({ r.owned_projectile_counts })[(500) as usize] > 0) {
                    l_flag4 = false;
                }
                if !((l_flag4 && (r.who_am_i == ctx.input.my_player))) { p = 1142; continue; }
                let t79: i32 = 0;
                let t80: i32 = state.locals[0];
                let t81: i32 = 500;
                let t82: i32 = 0;
                let t83: i32 = r.who_am_i;
                let t84: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t85: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t86: f32 = 0f32;
                let t87: f32 = 0f32;
                let t88: f32 = 0f32;
                let t89 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t79).int(t80).int(t81).int(t82).int(t83).float(t84).float(t85).float(t86).float(t87).float(t88).build()?;
                return yield_at(state, 1143, t89);
                }
                1143 => {
                let r = &mut state.record;
                p = 1142; continue;
                }
                1142 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1141; continue;
                }
                1140 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 191)) { p = 1144; continue; }
                r.companion_cube = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 653, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1146, cmd); }
                p = 1146; continue;
                }
                1146 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1145; continue;
                }
                1144 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 202)) { p = 1147; continue; }
                r.pet_flag_dd2_dragon = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 701, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1149, cmd); }
                p = 1149; continue;
                }
                1149 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1148; continue;
                }
                1147 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 217)) { p = 1150; continue; }
                r.pet_flag_upbeat_star = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 764, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1152, cmd); }
                p = 1152; continue;
                }
                1152 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1151; continue;
                }
                1150 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 219)) { p = 1153; continue; }
                r.pet_flag_baby_shark = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 774, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1155, cmd); }
                p = 1155; continue;
                }
                1155 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1154; continue;
                }
                1153 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 258)) { p = 1156; continue; }
                r.pet_flag_lil_harpy = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 815, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1158, cmd); }
                p = 1158; continue;
                }
                1158 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1157; continue;
                }
                1156 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 259)) { p = 1159; continue; }
                r.pet_flag_fennec_fox = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 816, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1161, cmd); }
                p = 1161; continue;
                }
                1161 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1160; continue;
                }
                1159 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 260)) { p = 1162; continue; }
                r.pet_flag_glittery_butterfly = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 817, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1164, cmd); }
                p = 1164; continue;
                }
                1164 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1163; continue;
                }
                1162 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 261)) { p = 1165; continue; }
                r.pet_flag_baby_imp = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 821, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1167, cmd); }
                p = 1167; continue;
                }
                1167 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1166; continue;
                }
                1165 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 262)) { p = 1168; continue; }
                r.pet_flag_baby_red_panda = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 825, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1170, cmd); }
                p = 1170; continue;
                }
                1170 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1169; continue;
                }
                1168 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 264)) { p = 1171; continue; }
                r.pet_flag_plantero = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 854, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1173, cmd); }
                p = 1173; continue;
                }
                1173 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1172; continue;
                }
                1171 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 266)) { p = 1174; continue; }
                r.pet_flag_dynamite_kitten = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 858, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1176, cmd); }
                p = 1176; continue;
                }
                1176 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1175; continue;
                }
                1174 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 267)) { p = 1177; continue; }
                r.pet_flag_baby_werewolf = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 859, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1179, cmd); }
                p = 1179; continue;
                }
                1179 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1178; continue;
                }
                1177 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 268)) { p = 1180; continue; }
                r.pet_flag_shadow_mimic = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 860, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1182, cmd); }
                p = 1182; continue;
                }
                1182 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1181; continue;
                }
                1180 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 274)) { p = 1183; continue; }
                r.pet_flag_volt_bunny = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 875, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1185, cmd); }
                p = 1185; continue;
                }
                1185 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1184; continue;
                }
                1183 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 284)) { p = 1186; continue; }
                r.pet_flag_king_slime_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 881, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1188, cmd); }
                p = 1188; continue;
                }
                1188 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1187; continue;
                }
                1186 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 285)) { p = 1189; continue; }
                r.pet_flag_eye_of_cthulhu_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 882, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1191, cmd); }
                p = 1191; continue;
                }
                1191 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1190; continue;
                }
                1189 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 286)) { p = 1192; continue; }
                r.pet_flag_eater_of_worlds_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 883, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1194, cmd); }
                p = 1194; continue;
                }
                1194 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1193; continue;
                }
                1192 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 287)) { p = 1195; continue; }
                r.pet_flag_brain_of_cthulhu_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 884, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1197, cmd); }
                p = 1197; continue;
                }
                1197 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1196; continue;
                }
                1195 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 288)) { p = 1198; continue; }
                r.pet_flag_skeletron_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 885, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1200, cmd); }
                p = 1200; continue;
                }
                1200 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1199; continue;
                }
                1198 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 289)) { p = 1201; continue; }
                r.pet_flag_queen_bee_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 886, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1203, cmd); }
                p = 1203; continue;
                }
                1203 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1202; continue;
                }
                1201 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 290)) { p = 1204; continue; }
                r.pet_flag_destroyer_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 887, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1206, cmd); }
                p = 1206; continue;
                }
                1206 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1205; continue;
                }
                1204 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 291)) { p = 1207; continue; }
                r.pet_flag_twins_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 888, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1209, cmd); }
                p = 1209; continue;
                }
                1209 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1208; continue;
                }
                1207 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 292)) { p = 1210; continue; }
                r.pet_flag_skeletron_prime_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 889, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1212, cmd); }
                p = 1212; continue;
                }
                1212 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1211; continue;
                }
                1210 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 293)) { p = 1213; continue; }
                r.pet_flag_plantera_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 890, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1215, cmd); }
                p = 1215; continue;
                }
                1215 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1214; continue;
                }
                1213 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 294)) { p = 1216; continue; }
                r.pet_flag_golem_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 891, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1218, cmd); }
                p = 1218; continue;
                }
                1218 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1217; continue;
                }
                1216 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 295)) { p = 1219; continue; }
                r.pet_flag_duke_fishron_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 892, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1221, cmd); }
                p = 1221; continue;
                }
                1221 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1220; continue;
                }
                1219 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 296)) { p = 1222; continue; }
                r.pet_flag_lunatic_cultist_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 893, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1224, cmd); }
                p = 1224; continue;
                }
                1224 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1223; continue;
                }
                1222 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 297)) { p = 1225; continue; }
                r.pet_flag_moon_lord_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 894, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1227, cmd); }
                p = 1227; continue;
                }
                1227 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1226; continue;
                }
                1225 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 298)) { p = 1228; continue; }
                r.pet_flag_fairy_queen_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 895, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1230, cmd); }
                p = 1230; continue;
                }
                1230 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1229; continue;
                }
                1228 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 299)) { p = 1231; continue; }
                r.pet_flag_pumpking_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 896, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1233, cmd); }
                p = 1233; continue;
                }
                1233 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1232; continue;
                }
                1231 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 300)) { p = 1234; continue; }
                r.pet_flag_everscream_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 897, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1236, cmd); }
                p = 1236; continue;
                }
                1236 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1235; continue;
                }
                1234 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 301)) { p = 1237; continue; }
                r.pet_flag_ice_queen_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 898, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1239, cmd); }
                p = 1239; continue;
                }
                1239 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1238; continue;
                }
                1237 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 302)) { p = 1240; continue; }
                r.pet_flag_martian_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 899, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1242, cmd); }
                p = 1242; continue;
                }
                1242 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1241; continue;
                }
                1240 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 303)) { p = 1243; continue; }
                r.pet_flag_dd2_ogre_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 900, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1245, cmd); }
                p = 1245; continue;
                }
                1245 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1244; continue;
                }
                1243 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 304)) { p = 1246; continue; }
                r.pet_flag_dd2_betsy_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 901, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1248, cmd); }
                p = 1248; continue;
                }
                1248 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1247; continue;
                }
                1246 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 317)) { p = 1249; continue; }
                r.pet_flag_queen_slime_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 934, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1251, cmd); }
                p = 1251; continue;
                }
                1251 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1250; continue;
                }
                1249 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 327)) { p = 1252; continue; }
                r.pet_flag_bernie_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 956, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1254, cmd); }
                p = 1254; continue;
                }
                1254 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1253; continue;
                }
                1252 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 328)) { p = 1255; continue; }
                r.pet_flag_glommer_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 957, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1257, cmd); }
                p = 1257; continue;
                }
                1257 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1256; continue;
                }
                1255 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 329)) { p = 1258; continue; }
                r.pet_flag_deerclops_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 958, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1260, cmd); }
                p = 1260; continue;
                }
                1260 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1259; continue;
                }
                1258 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 330)) { p = 1261; continue; }
                r.pet_flag_pig_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 959, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1263, cmd); }
                p = 1263; continue;
                }
                1263 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1262; continue;
                }
                1261 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 331)) { p = 1264; continue; }
                r.pet_flag_chester_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 960, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1266, cmd); }
                p = 1266; continue;
                }
                1266 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1265; continue;
                }
                1264 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 341)) { p = 1267; continue; }
                r.pet_flag_king_slime_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 881, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1269, cmd); }
                p = 1269; continue;
                }
                1269 => {
                let r = &mut state.record;
                r.pet_flag_queen_slime_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 934, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1270, cmd); }
                p = 1270; continue;
                }
                1270 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1268; continue;
                }
                1267 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 345)) { p = 1271; continue; }
                r.pet_flag_junimo_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 994, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1273, cmd); }
                p = 1273; continue;
                }
                1273 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1272; continue;
                }
                1271 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 349)) { p = 1274; continue; }
                r.pet_flag_blue_chicken_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 998, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1276, cmd); }
                p = 1276; continue;
                }
                1276 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1275; continue;
                }
                1274 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 351)) { p = 1277; continue; }
                r.pet_flag_spiffo = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 1003, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1279, cmd); }
                p = 1279; continue;
                }
                1279 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1278; continue;
                }
                1277 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 352)) { p = 1280; continue; }
                r.pet_flag_caveling = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 1004, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1282, cmd); }
                p = 1282; continue;
                }
                1282 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1281; continue;
                }
                1280 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 354)) { p = 1283; continue; }
                r.pet_flag_dirtiest_block = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 1018, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1285, cmd); }
                p = 1285; continue;
                }
                1285 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1284; continue;
                }
                1283 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 373)) { p = 1286; continue; }
                r.pet_flag_boulder_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 1056, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1288, cmd); }
                p = 1288; continue;
                }
                1288 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1287; continue;
                }
                1286 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 382)) { p = 1289; continue; }
                r.pet_flag_rainbow_boulder_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 1090, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1291, cmd); }
                p = 1291; continue;
                }
                1291 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1290; continue;
                }
                1289 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 356)) { p = 1292; continue; }
                r.pet_flag_dead_cells_swarm_biter = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 1027, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1294, cmd); }
                p = 1294; continue;
                }
                1294 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1293; continue;
                }
                1292 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 371)) { p = 1295; continue; }
                r.pet_flag_pufferfish = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 1046, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1297, cmd); }
                p = 1297; continue;
                }
                1297 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1296; continue;
                }
                1295 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 372)) { p = 1298; continue; }
                r.pet_flag_axe_fairy_pet = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 1050, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1300, cmd); }
                p = 1300; continue;
                }
                1300 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1299; continue;
                }
                1298 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 200)) { p = 1301; continue; }
                r.pet_flag_dd2_gato = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 703, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1303, cmd); }
                p = 1303; continue;
                }
                1303 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1302; continue;
                }
                1301 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 201)) { p = 1304; continue; }
                r.pet_flag_dd2_ghost = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 702, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1306, cmd); }
                p = 1306; continue;
                }
                1306 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1305; continue;
                }
                1304 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 218)) { p = 1307; continue; }
                r.pet_flag_sugar_glider = 1;
                let sp = spawn_pet_if_needed_and_set_time(r, ctx.input, state.locals[0], 765, 18000)?;
                if let Some(cmd) = sp { return yield_at(state, 1309, cmd); }
                p = 1309; continue;
                }
                1309 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1308; continue;
                }
                1307 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 190)) { p = 1310; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.suspiciouslooking_tentacle = 1;
                let mut l_flag5: bool = true;
                if (({ r.owned_projectile_counts })[(650) as usize] > 0) {
                    l_flag5 = false;
                }
                if !((l_flag5 && (r.who_am_i == ctx.input.my_player))) { p = 1312; continue; }
                let t90: i32 = 0;
                let t91: i32 = state.locals[0];
                let t92: i32 = 650;
                let t93: i32 = 0;
                let t94: i32 = r.who_am_i;
                let t95: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t96: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t97: f32 = 0f32;
                let t98: f32 = 0f32;
                let t99: f32 = 0f32;
                let t100 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t90).int(t91).int(t92).int(t93).int(t94).float(t95).float(t96).float(t97).float(t98).float(t99).build()?;
                return yield_at(state, 1313, t100);
                }
                1313 => {
                let r = &mut state.record;
                p = 1312; continue;
                }
                1312 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1311; continue;
                }
                1310 => {
                let r = &mut state.record;
                if !((((buff_type_checked(r, state.locals[0])? == 27) || (buff_type_checked(r, state.locals[0])? == 101)) || (buff_type_checked(r, state.locals[0])? == 102))) { p = 1314; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                let mut l_flag6: bool = true;
                let mut l_num16: i32 = 72;
                let mut l___sw11360: i32 = buff_type_checked(r, state.locals[0])?;
                if (l___sw11360 == 101) {
                    l_num16 = 86;
                }
                if (l___sw11360 == 102) {
                    l_num16 = 87;
                }
                if (((r.head == 45) && (r.body == 26)) && (r.legs == 25)) {
                    l_num16 = 72;
                }
                let mut l___sw11373: i32 = l_num16;
                if (l___sw11373 == 72) {
                    r.blue_fairy = 1;
                }
                if (l___sw11373 == 86) {
                    r.red_fairy = 1;
                }
                if (l___sw11373 == 87) {
                    r.green_fairy = 1;
                }
                if (({ r.owned_projectile_counts })[(l_num16) as usize] > 0) {
                    l_flag6 = false;
                }
                if !((l_flag6 && (r.who_am_i == ctx.input.my_player))) { p = 1316; continue; }
                let t101: i32 = 0;
                let t102: i32 = state.locals[0];
                let t103: i32 = l_num16;
                let t104: i32 = 0;
                let t105: i32 = r.who_am_i;
                let t106: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t107: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t108: f32 = 0f32;
                let t109: f32 = 0f32;
                let t110: f32 = 0f32;
                let t111 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t101).int(t102).int(t103).int(t104).int(t105).float(t106).float(t107).float(t108).float(t109).float(t110).build()?;
                return yield_at(state, 1317, t111);
                }
                1317 => {
                let r = &mut state.record;
                p = 1316; continue;
                }
                1316 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 1315; continue;
                }
                1314 => {
                let r = &mut state.record;
                return segment_next(state, SEGMENT_C);
                p = 1315; continue;
                }
                1315 => {
                let r = &mut state.record;
                p = 1311; continue;
                }
                1311 => {
                let r = &mut state.record;
                p = 1308; continue;
                }
                1308 => {
                let r = &mut state.record;
                p = 1305; continue;
                }
                1305 => {
                let r = &mut state.record;
                p = 1302; continue;
                }
                1302 => {
                let r = &mut state.record;
                p = 1299; continue;
                }
                1299 => {
                let r = &mut state.record;
                p = 1296; continue;
                }
                1296 => {
                let r = &mut state.record;
                p = 1293; continue;
                }
                1293 => {
                let r = &mut state.record;
                p = 1290; continue;
                }
                1290 => {
                let r = &mut state.record;
                p = 1287; continue;
                }
                1287 => {
                let r = &mut state.record;
                p = 1284; continue;
                }
                1284 => {
                let r = &mut state.record;
                p = 1281; continue;
                }
                1281 => {
                let r = &mut state.record;
                p = 1278; continue;
                }
                1278 => {
                let r = &mut state.record;
                p = 1275; continue;
                }
                1275 => {
                let r = &mut state.record;
                p = 1272; continue;
                }
                1272 => {
                let r = &mut state.record;
                p = 1268; continue;
                }
                1268 => {
                let r = &mut state.record;
                p = 1265; continue;
                }
                1265 => {
                let r = &mut state.record;
                p = 1262; continue;
                }
                1262 => {
                let r = &mut state.record;
                p = 1259; continue;
                }
                1259 => {
                let r = &mut state.record;
                p = 1256; continue;
                }
                1256 => {
                let r = &mut state.record;
                p = 1253; continue;
                }
                1253 => {
                let r = &mut state.record;
                p = 1250; continue;
                }
                1250 => {
                let r = &mut state.record;
                p = 1247; continue;
                }
                1247 => {
                let r = &mut state.record;
                p = 1244; continue;
                }
                1244 => {
                let r = &mut state.record;
                p = 1241; continue;
                }
                1241 => {
                let r = &mut state.record;
                p = 1238; continue;
                }
                1238 => {
                let r = &mut state.record;
                p = 1235; continue;
                }
                1235 => {
                let r = &mut state.record;
                p = 1232; continue;
                }
                1232 => {
                let r = &mut state.record;
                p = 1229; continue;
                }
                1229 => {
                let r = &mut state.record;
                p = 1226; continue;
                }
                1226 => {
                let r = &mut state.record;
                p = 1223; continue;
                }
                1223 => {
                let r = &mut state.record;
                p = 1220; continue;
                }
                1220 => {
                let r = &mut state.record;
                p = 1217; continue;
                }
                1217 => {
                let r = &mut state.record;
                p = 1214; continue;
                }
                1214 => {
                let r = &mut state.record;
                p = 1211; continue;
                }
                1211 => {
                let r = &mut state.record;
                p = 1208; continue;
                }
                1208 => {
                let r = &mut state.record;
                p = 1205; continue;
                }
                1205 => {
                let r = &mut state.record;
                p = 1202; continue;
                }
                1202 => {
                let r = &mut state.record;
                p = 1199; continue;
                }
                1199 => {
                let r = &mut state.record;
                p = 1196; continue;
                }
                1196 => {
                let r = &mut state.record;
                p = 1193; continue;
                }
                1193 => {
                let r = &mut state.record;
                p = 1190; continue;
                }
                1190 => {
                let r = &mut state.record;
                p = 1187; continue;
                }
                1187 => {
                let r = &mut state.record;
                p = 1184; continue;
                }
                1184 => {
                let r = &mut state.record;
                p = 1181; continue;
                }
                1181 => {
                let r = &mut state.record;
                p = 1178; continue;
                }
                1178 => {
                let r = &mut state.record;
                p = 1175; continue;
                }
                1175 => {
                let r = &mut state.record;
                p = 1172; continue;
                }
                1172 => {
                let r = &mut state.record;
                p = 1169; continue;
                }
                1169 => {
                let r = &mut state.record;
                p = 1166; continue;
                }
                1166 => {
                let r = &mut state.record;
                p = 1163; continue;
                }
                1163 => {
                let r = &mut state.record;
                p = 1160; continue;
                }
                1160 => {
                let r = &mut state.record;
                p = 1157; continue;
                }
                1157 => {
                let r = &mut state.record;
                p = 1154; continue;
                }
                1154 => {
                let r = &mut state.record;
                p = 1151; continue;
                }
                1151 => {
                let r = &mut state.record;
                p = 1148; continue;
                }
                1148 => {
                let r = &mut state.record;
                p = 1145; continue;
                }
                1145 => {
                let r = &mut state.record;
                p = 1141; continue;
                }
                1141 => {
                let r = &mut state.record;
                p = 1137; continue;
                }
                1137 => {
                let r = &mut state.record;
                p = 1135; continue;
                }
                1135 => {
                let r = &mut state.record;
                p = 1132; continue;
                }
                1132 => {
                let r = &mut state.record;
                p = 1130; continue;
                }
                1130 => {
                let r = &mut state.record;
                p = 1123; continue;
                }
                1123 => {
                let r = &mut state.record;
                p = 1118; continue;
                }
                1118 => {
                let r = &mut state.record;
                p = 1113; continue;
                }
                1113 => {
                let r = &mut state.record;
                p = 1108; continue;
                }
                1108 => {
                let r = &mut state.record;
                p = 1103; continue;
                }
                1103 => {
                let r = &mut state.record;
                p = 1098; continue;
                }
                1098 => {
                let r = &mut state.record;
                p = 1091; continue;
                }
                1091 => {
                let r = &mut state.record;
                p = 1084; continue;
                }
                1084 => {
                let r = &mut state.record;
                p = 1079; continue;
                }
                1079 => {
                let r = &mut state.record;
                p = 1074; continue;
                }
                1074 => {
                let r = &mut state.record;
                p = 1069; continue;
                }
                1069 => {
                let r = &mut state.record;
                p = 1064; continue;
                }
                1064 => {
                let r = &mut state.record;
                p = 1059; continue;
                }
                1059 => {
                let r = &mut state.record;
                p = 1054; continue;
                }
                1054 => {
                let r = &mut state.record;
                p = 1049; continue;
                }
                1049 => {
                let r = &mut state.record;
                p = 1044; continue;
                }
                1044 => {
                let r = &mut state.record;
                p = 1032; continue;
                }
                1032 => {
                let r = &mut state.record;
                p = 1027; continue;
                }
                1027 => {
                let r = &mut state.record;
                p = 1022; continue;
                }
                1022 => {
                let r = &mut state.record;
                p = 1017; continue;
                }
                1017 => {
                let r = &mut state.record;
                p = 1012; continue;
                }
                1012 => {
                let r = &mut state.record;
                p = 1007; continue;
                }
                1007 => {
                let r = &mut state.record;
                p = 1002; continue;
                }
                1002 => {
                let r = &mut state.record;
                return segment_next(state, SEGMENT_C);
                }
            _ => return Err(PLAYER_ERR_BAD_STATE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::tests::tables_empty;
    use crate::player::buffs::tests::install_test_table;

    const CALL_KIND: u16 = 20;

    /// Runs this unit from `state` while it hands over inside segment B; returns the outcome and every CALL as
    /// (id, ints[1], ints[2]). The outcome is the first command that leaves segment B (or an error).
    fn drive(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> (Result<PlayerCommand, i32>, Vec<(i32, i32, i32)>) {
        let mut calls = Vec::new();
        for _ in 0..512 {
            let host = PlayerHostResult::default();
            match buffs_segment(state, Some(&host), ctx, rng) {
                Ok(c) if { c.kind } == CALL_KIND => {
                    calls.push(({ c.ints }[0], { c.ints }[1], { c.ints }[2]));
                }
                Ok(c) if { c.kind } == buffs::SEGMENT_NEXT && (1000..=1999).contains(&{ state.phase }) => {}
                other => return (other, calls),
            }
        }
        panic!("segment B did not leave within 512 steps");
    }

    fn fresh() -> PlayerState {
        install_test_table();
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, phase: SEGMENT_B, ..PlayerState::default() };
        state.args = OutWriter::done().build().unwrap();
        state.locals[0] = 0; // j
        state
    }

    fn run(state: &mut PlayerState, input: &PlayerWorldInput) -> (Result<PlayerCommand, i32>, Vec<(i32, i32, i32)>) {
        let (ps, ns, pr) = tables_empty();
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = Vec::new();
        let ctx = PlayerContext { input, players: &ps, npcs: &ns, projectiles: &pr, items: &cells };
        let mut rng = UnifiedRandom::new(1);
        drive(state, &ctx, &mut rng)
    }

    #[test]
    fn unmatched_buff_hands_over_to_segment_c() {
        let mut state = fresh();
        buffs::set_buff_type(&mut state.record, 0, 350).unwrap();
        let (c, calls) = run(&mut state, &PlayerWorldInput::default());
        assert!(calls.is_empty());
        assert_eq!({ c.unwrap().kind }, buffs::SEGMENT_NEXT);
        assert_eq!({ state.phase }, SEGMENT_C);
    }

    #[test]
    fn buff_135_without_pirates_deletes_the_buff_and_steps_j_back() {
        // Pristine 10688-10700: no pirate minion owned, so DelBuff(j) then j-- (the loop index itself).
        let mut state = fresh();
        buffs::set_buff_type(&mut state.record, 0, 135).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (c, calls) = run(&mut state, &PlayerWorldInput::default());
        assert_eq!({ c.unwrap().kind }, buffs::SEGMENT_NEXT);
        // ABI 34 gate I9 audit: DelBuff is native (no CALL 94); the buff at slot 0 is gone.
        assert!(calls.iter().all(|c| c.0 != PLAYER_CALL_DEL_BUFF));
        assert_ne!(crate::player::buffs::buff_type_checked(&state.record, 0).unwrap(), 135);
        // j-- then the iteration ends (j++): back at the loop head with j = 0.
        assert_eq!({ state.locals }[0], 0);
        assert_eq!({ state.phase }, buffs::LOOP_HEAD);
    }

    #[test]
    fn light_orb_buff_spawns_its_projectile_through_call_602_when_not_owned() {
        // Buff 19 (pristine 11092): `Projectile.NewProjectile(GetProjectileSource_Buff(j), ...)` is CALL 602 with the buff
        // source kind (0) and the buff index (0).
        let mut state = fresh();
        buffs::set_buff_type(&mut state.record, 0, 19).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        state.record.who_am_i = 0;
        let input = PlayerWorldInput { my_player: 0, ..PlayerWorldInput::default() };
        let (c, calls) = run(&mut state, &input);
        assert_eq!({ c.unwrap().kind }, buffs::SEGMENT_NEXT);
        assert_eq!(calls.iter().map(|x| x.0).collect::<Vec<_>>(), vec![PLAYER_CALL_NEW_PROJECTILE]);
        assert_eq!((calls[0].1, calls[0].2), (0, 0));
        assert_eq!(buffs::buff_time_checked(&state.record, 0).unwrap(), 18000);
    }

    fn host(v: &[i32]) -> PlayerHostResult {
        let mut h = PlayerHostResult::default();
        for (i, x) in v.iter().enumerate() {
            h.ints[i] = *x;
        }
        h
    }

    /// Runs this unit's segment, answering each CALL by (its id, its first argument); returns the outcome and every CALL.
    fn run_ans(state: &mut PlayerState, cells: &[std::cell::Cell<PlayerItemRow>], answer: &dyn Fn(i32, i32) -> PlayerHostResult) -> (Result<PlayerCommand, i32>, Vec<(i32, i32, i32)>) {
        let (ps, ns, pr) = tables_empty();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &pr, items: cells };
        let mut rng = UnifiedRandom::new(1);
        let mut calls = Vec::new();
        let (mut last, mut last1) = (0, 0);
        for _ in 0..8192 {
            let h = answer(last, last1);
            match buffs_segment(state, Some(&h), &ctx, &mut rng) {
                Ok(c) if { c.kind } == CALL_KIND => {
                    last = { c.ints }[0];
                    last1 = { c.ints }[1];
                    calls.push(({ c.ints }[0], { c.ints }[1], { c.ints }[2]));
                }
                other => return (other, calls),
            }
        }
        panic!("segment did not leave within 8192 steps");
    }

    #[test]
    fn buff37_reads_the_wof_npc_through_its_getters() {
        // Pristine 11064-11069: Main.wofNPCIndex (613), then the NPC state (619) of that index; a Wall of Flesh with type
        // 113 sets gross and buffTime = 10.
        let mut state = fresh();
        buffs::set_buff_type(&mut state.record, 0, 37).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (_, calls) = run_ans(&mut state, &[], &|id, _| match id {
            PLAYER_CALL_GET_WOF_NPC_INDEX => host(&[3]),
            PLAYER_CALL_NPC_STATE => host(&[1, 0, 0, 0, 113]),
            _ => PlayerHostResult::default(),
        });
        assert_eq!(calls, vec![(PLAYER_CALL_GET_WOF_NPC_INDEX, 0, 0), (PLAYER_CALL_NPC_STATE, 3, 0)]);
        assert_eq!({ state.record.gross }, 1);
        assert_eq!(buffs::buff_time_checked(&state.record, 0).unwrap(), 10);
    }

    #[test]
    fn buff37_without_a_wof_deletes_the_buff() {
        // Main.wofNPCIndex = -1: the `>= 0` test fails and the state read is total (zeros); DelBuff(j) (CALL 94) runs.
        let mut state = fresh();
        buffs::set_buff_type(&mut state.record, 0, 37).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (_, calls) = run_ans(&mut state, &[], &|id, _| match id {
            PLAYER_CALL_GET_WOF_NPC_INDEX => host(&[-1]),
            _ => PlayerHostResult::default(),
        });
        assert!(calls.iter().all(|c| c.0 != PLAYER_CALL_DEL_BUFF));
        assert_ne!(crate::player::buffs::buff_type_checked(&state.record, 0).unwrap(), 37);
    }

    #[test]
    fn buff216_spawns_through_the_item_shape_of_call_602_and_sets_the_damage() {
        // Pristine 10784-10813: FindItem(4281) (565) gives row 0; NewProjectile(GetProjectileSource_Item(item), ...)
        // (CALL 602, item shape) returns index 7; originalDamage = item.damage (CALL 629); babyBird; buffTime = 18000.
        let mut state = fresh();
        state.record.max_minions = 2;
        state.record.num_minions = 0;
        buffs::set_buff_type(&mut state.record, 0, 216).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        // The inventory rows 0..=58 (FindItem reads 0..58): row 0 holds the item type 4281 with a stack, the rest are air.
        let mut cells = Vec::new();
        for k in 0..101 {
            let mut row = PlayerItemRow::default();
            row.present = 1;
            row.record = ItemRecord::new_item();
            if k == 0 {
                row.record.type_ = 4281;
                row.record.stack = 1;
                row.record.damage = 17;
            }
            cells.push(std::cell::Cell::new(row));
        }
        let (_, calls) = run_ans(&mut state, &cells, &|id, _| match id {
            PLAYER_CALL_NEW_PROJECTILE => host(&[7]),
            _ => PlayerHostResult::default(),
        });
        assert_eq!(
            calls,
            vec![
                (PLAYER_CALL_NEW_PROJECTILE, 1, 0),
                (PLAYER_CALL_SET_PROJECTILE_ORIGINAL_DAMAGE, 7, 17),
            ]
        );
        assert_eq!(buffs::buff_time_checked(&state.record, 0).unwrap(), 18000);
        assert_eq!({ state.record.baby_bird }, 1);
    }
}

/// `FindItem(int type)` (pristine 56763): the first of the 58 inventory rows whose type is `type` and whose stack is positive,
/// else -1. Native over the item table of the entry (entry 400 has the 101 rows).
pub fn find_item(ctx: &PlayerContext, t: i32) -> Result<i32, i32> {
    for i in 0..58 {
        let (rec, _) = (ctx.item(i).ok_or(PLAYER_ERR_TABLE)?.record, 0u64);
        if t == rec.type_ && rec.stack > 0 {
            return Ok(i);
        }
    }
    Ok(-1)
}
