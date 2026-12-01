//! ABI 34 unit 27 `buffs_c`. Ported (generated from the pristine statements, then reviewed; admitted).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * none of its own: this unit is a segment of a chained entry (below).
//!
//! Source (pristine Player.cs, ~762 lines): UpdateBuffs segment C 11394-12155 (the chain branches from `buffType[j] == 40` to the end of the chain, then the epilogue 12080-12155).
//!
//! Segment of the `UpdateBuffs` chain (`player/buffs.rs`, `player::buffs_chain`): [`buffs_segment`] runs the phases of
//! this segment; hand over with `buffs::segment_next` / `buffs::next_buff`. Entry 400 is admitted when units 25..=27
//! all set `ADMITTED`.
//!
//! Ids: presentation and service `player_unit_id(27, 0..=999)` = 227000..=227999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit27BuffsC.cs` (`PresentationUnit27` / `ServiceUnit27`).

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

/// This unit's segment of `UpdateBuffs` (phases 2000..=2999). Segment C (pristine 11394-12131): the chain's branches for buffType 40..79 and the rest; the post-loop epilogue (pristine 12133-12154) at AFTER_LOOP (2900).
#[allow(unused_variables, unused_mut, unused_assignments, unused_labels)]
pub fn buffs_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let mut p = state.phase;
    loop {
        match p {
                2000 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 40)) { p = 2001; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.bunny = 1;
                let mut l_flag7: bool = true;
                if (({ r.owned_projectile_counts })[(111) as usize] > 0) {
                    l_flag7 = false;
                }
                if !((l_flag7 && (r.who_am_i == ctx.input.my_player))) { p = 2003; continue; }
                let t1: i32 = 0;
                let t2: i32 = state.locals[0];
                let t3: i32 = 111;
                let t4: i32 = 0;
                let t5: i32 = r.who_am_i;
                let t6: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t7: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t8: f32 = 0f32;
                let t9: f32 = 0f32;
                let t10: f32 = 0f32;
                let t11 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t1).int(t2).int(t3).int(t4).int(t5).float(t6).float(t7).float(t8).float(t9).float(t10).build()?;
                return yield_at(state, 2004, t11);
                }
                2004 => {
                let r = &mut state.record;
                p = 2003; continue;
                }
                2003 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2002; continue;
                }
                2001 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 148)) { p = 2005; continue; }
                r.rabid = 1;
                if !((draw(rng, 1200)? == 0)) { p = 2007; continue; }
                let mut l_num17: i32 = draw(rng, 6)?;
                state.locals_f[0] = (((rng.next_range(60, 100).map_err(|_| PLAYER_ERR_BAD_STATE)?) as f32) * 0.01f32);
                state.locals[8] = l_num17;
                if !((state.locals[8] == 0)) { p = 2008; continue; }
                let t12: i32 = 22;
                let t13: i32 = ((((60f32 * state.locals_f[0]) * 3f32)) as i32);
                let t14: i32 = 0;
                if let Some(c) = { let inp = state.input; add_buff(&mut state.record, &inp, t12, t13, t14 != 0)? } { return yield_at(state, 2009, c); }
                p = 2009; continue;
                }
                2009 => {
                let r = &mut state.record;
                p = 2008; continue;
                }
                2008 => {
                let r = &mut state.record;
                if !((state.locals[8] == 1)) { p = 2010; continue; }
                let t16: i32 = 23;
                let t17: i32 = ((((60f32 * state.locals_f[0]) * 0.75f32)) as i32);
                let t18: i32 = 0;
                if let Some(c) = { let inp = state.input; add_buff(&mut state.record, &inp, t16, t17, t18 != 0)? } { return yield_at(state, 2011, c); }
                p = 2011; continue;
                }
                2011 => {
                let r = &mut state.record;
                p = 2010; continue;
                }
                2010 => {
                let r = &mut state.record;
                if !((state.locals[8] == 2)) { p = 2012; continue; }
                let t20: i32 = 31;
                let t21: i32 = ((((60f32 * state.locals_f[0]) * 1.5f32)) as i32);
                let t22: i32 = 0;
                if let Some(c) = { let inp = state.input; add_buff(&mut state.record, &inp, t20, t21, t22 != 0)? } { return yield_at(state, 2013, c); }
                p = 2013; continue;
                }
                2013 => {
                let r = &mut state.record;
                p = 2012; continue;
                }
                2012 => {
                let r = &mut state.record;
                if !((state.locals[8] == 3)) { p = 2014; continue; }
                let t24: i32 = 32;
                let t25: i32 = ((((60f32 * state.locals_f[0]) * 3.5f32)) as i32);
                let t26: i32 = 0;
                if let Some(c) = { let inp = state.input; add_buff(&mut state.record, &inp, t24, t25, t26 != 0)? } { return yield_at(state, 2015, c); }
                p = 2015; continue;
                }
                2015 => {
                let r = &mut state.record;
                p = 2014; continue;
                }
                2014 => {
                let r = &mut state.record;
                if !((state.locals[8] == 4)) { p = 2016; continue; }
                let t28: i32 = 33;
                let t29: i32 = ((((60f32 * state.locals_f[0]) * 5f32)) as i32);
                let t30: i32 = 0;
                if let Some(c) = { let inp = state.input; add_buff(&mut state.record, &inp, t28, t29, t30 != 0)? } { return yield_at(state, 2017, c); }
                p = 2017; continue;
                }
                2017 => {
                let r = &mut state.record;
                p = 2016; continue;
                }
                2016 => {
                let r = &mut state.record;
                if !((state.locals[8] == 5)) { p = 2018; continue; }
                let t32: i32 = 35;
                let t33: i32 = ((((60f32 * state.locals_f[0]) * 1f32)) as i32);
                let t34: i32 = 0;
                if let Some(c) = { let inp = state.input; add_buff(&mut state.record, &inp, t32, t33, t34 != 0)? } { return yield_at(state, 2019, c); }
                p = 2019; continue;
                }
                2019 => {
                let r = &mut state.record;
                p = 2018; continue;
                }
                2018 => {
                let r = &mut state.record;
                p = 2007; continue;
                }
                2007 => {
                let r = &mut state.record;
                r.melee_damage += 0.2f32;
                r.magic_damage += 0.2f32;
                r.ranged_damage += 0.2f32;
                r.minion_damage += 0.2f32;
                return next_buff(state);
                p = 2006; continue;
                }
                2005 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 41)) { p = 2020; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.penguin = 1;
                let mut l_flag8: bool = true;
                if (({ r.owned_projectile_counts })[(112) as usize] > 0) {
                    l_flag8 = false;
                }
                if !((l_flag8 && (r.who_am_i == ctx.input.my_player))) { p = 2022; continue; }
                let t36: i32 = 0;
                let t37: i32 = state.locals[0];
                let t38: i32 = 112;
                let t39: i32 = 0;
                let t40: i32 = r.who_am_i;
                let t41: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t42: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t43: f32 = 0f32;
                let t44: f32 = 0f32;
                let t45: f32 = 0f32;
                let t46 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t36).int(t37).int(t38).int(t39).int(t40).float(t41).float(t42).float(t43).float(t44).float(t45).build()?;
                return yield_at(state, 2023, t46);
                }
                2023 => {
                let r = &mut state.record;
                p = 2022; continue;
                }
                2022 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2021; continue;
                }
                2020 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 152)) { p = 2024; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.magic_lantern = 1;
                if !(((({ r.owned_projectile_counts })[(492) as usize] == 0) && (r.who_am_i == ctx.input.my_player))) { p = 2026; continue; }
                let t47: i32 = 0;
                let t48: i32 = state.locals[0];
                let t49: i32 = 492;
                let t50: i32 = 0;
                let t51: i32 = r.who_am_i;
                let t52: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t53: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t54: f32 = 0f32;
                let t55: f32 = 0f32;
                let t56: f32 = 0f32;
                let t57 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t47).int(t48).int(t49).int(t50).int(t51).float(t52).float(t53).float(t54).float(t55).float(t56).build()?;
                return yield_at(state, 2027, t57);
                }
                2027 => {
                let r = &mut state.record;
                p = 2026; continue;
                }
                2026 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2025; continue;
                }
                2024 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 91)) { p = 2028; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.puppy = 1;
                let mut l_flag9: bool = true;
                if (({ r.owned_projectile_counts })[(334) as usize] > 0) {
                    l_flag9 = false;
                }
                if !((l_flag9 && (r.who_am_i == ctx.input.my_player))) { p = 2030; continue; }
                let t58: i32 = 0;
                let t59: i32 = state.locals[0];
                let t60: i32 = 334;
                let t61: i32 = 0;
                let t62: i32 = r.who_am_i;
                let t63: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t64: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t65: f32 = 0f32;
                let t66: f32 = 0f32;
                let t67: f32 = 0f32;
                let t68 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t58).int(t59).int(t60).int(t61).int(t62).float(t63).float(t64).float(t65).float(t66).float(t67).build()?;
                return yield_at(state, 2031, t68);
                }
                2031 => {
                let r = &mut state.record;
                p = 2030; continue;
                }
                2030 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2029; continue;
                }
                2028 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 92)) { p = 2032; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.grinch = 1;
                let mut l_flag10: bool = true;
                if (({ r.owned_projectile_counts })[(353) as usize] > 0) {
                    l_flag10 = false;
                }
                if !((l_flag10 && (r.who_am_i == ctx.input.my_player))) { p = 2034; continue; }
                let t69: i32 = 0;
                let t70: i32 = state.locals[0];
                let t71: i32 = 353;
                let t72: i32 = 0;
                let t73: i32 = r.who_am_i;
                let t74: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t75: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t76: f32 = 0f32;
                let t77: f32 = 0f32;
                let t78: f32 = 0f32;
                let t79 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t69).int(t70).int(t71).int(t72).int(t73).float(t74).float(t75).float(t76).float(t77).float(t78).build()?;
                return yield_at(state, 2035, t79);
                }
                2035 => {
                let r = &mut state.record;
                p = 2034; continue;
                }
                2034 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2033; continue;
                }
                2032 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 84)) { p = 2036; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.black_cat = 1;
                let mut l_flag11: bool = true;
                if (({ r.owned_projectile_counts })[(319) as usize] > 0) {
                    l_flag11 = false;
                }
                if !((l_flag11 && (r.who_am_i == ctx.input.my_player))) { p = 2038; continue; }
                let t80: i32 = 0;
                let t81: i32 = state.locals[0];
                let t82: i32 = 319;
                let t83: i32 = 0;
                let t84: i32 = r.who_am_i;
                let t85: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t86: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t87: f32 = 0f32;
                let t88: f32 = 0f32;
                let t89: f32 = 0f32;
                let t90 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t80).int(t81).int(t82).int(t83).int(t84).float(t85).float(t86).float(t87).float(t88).float(t89).build()?;
                return yield_at(state, 2039, t90);
                }
                2039 => {
                let r = &mut state.record;
                p = 2038; continue;
                }
                2038 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2037; continue;
                }
                2036 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 61)) { p = 2040; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.dino = 1;
                let mut l_flag12: bool = true;
                if (({ r.owned_projectile_counts })[(236) as usize] > 0) {
                    l_flag12 = false;
                }
                if !((l_flag12 && (r.who_am_i == ctx.input.my_player))) { p = 2042; continue; }
                let t91: i32 = 0;
                let t92: i32 = state.locals[0];
                let t93: i32 = 236;
                let t94: i32 = 0;
                let t95: i32 = r.who_am_i;
                let t96: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t97: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t98: f32 = 0f32;
                let t99: f32 = 0f32;
                let t100: f32 = 0f32;
                let t101 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t91).int(t92).int(t93).int(t94).int(t95).float(t96).float(t97).float(t98).float(t99).float(t100).build()?;
                return yield_at(state, 2043, t101);
                }
                2043 => {
                let r = &mut state.record;
                p = 2042; continue;
                }
                2042 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2041; continue;
                }
                2040 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 154)) { p = 2044; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.baby_face_monster = 1;
                let mut l_flag13: bool = true;
                if (({ r.owned_projectile_counts })[(499) as usize] > 0) {
                    l_flag13 = false;
                }
                if !((l_flag13 && (r.who_am_i == ctx.input.my_player))) { p = 2046; continue; }
                let t102: i32 = 0;
                let t103: i32 = state.locals[0];
                let t104: i32 = 499;
                let t105: i32 = 0;
                let t106: i32 = r.who_am_i;
                let t107: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t108: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t109: f32 = 0f32;
                let t110: f32 = 0f32;
                let t111: f32 = 0f32;
                let t112 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t102).int(t103).int(t104).int(t105).int(t106).float(t107).float(t108).float(t109).float(t110).float(t111).build()?;
                return yield_at(state, 2047, t112);
                }
                2047 => {
                let r = &mut state.record;
                p = 2046; continue;
                }
                2046 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2045; continue;
                }
                2044 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 65)) { p = 2048; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.eye_spring = 1;
                let mut l_flag14: bool = true;
                if (({ r.owned_projectile_counts })[(268) as usize] > 0) {
                    l_flag14 = false;
                }
                if !((l_flag14 && (r.who_am_i == ctx.input.my_player))) { p = 2050; continue; }
                let t113: i32 = 0;
                let t114: i32 = state.locals[0];
                let t115: i32 = 268;
                let t116: i32 = 0;
                let t117: i32 = r.who_am_i;
                let t118: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t119: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t120: f32 = 0f32;
                let t121: f32 = 0f32;
                let t122: f32 = 0f32;
                let t123 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t113).int(t114).int(t115).int(t116).int(t117).float(t118).float(t119).float(t120).float(t121).float(t122).build()?;
                return yield_at(state, 2051, t123);
                }
                2051 => {
                let r = &mut state.record;
                p = 2050; continue;
                }
                2050 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2049; continue;
                }
                2048 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 66)) { p = 2052; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.snowman = 1;
                let mut l_flag15: bool = true;
                if (({ r.owned_projectile_counts })[(269) as usize] > 0) {
                    l_flag15 = false;
                }
                if !((l_flag15 && (r.who_am_i == ctx.input.my_player))) { p = 2054; continue; }
                let t124: i32 = 0;
                let t125: i32 = state.locals[0];
                let t126: i32 = 269;
                let t127: i32 = 0;
                let t128: i32 = r.who_am_i;
                let t129: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t130: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t131: f32 = 0f32;
                let t132: f32 = 0f32;
                let t133: f32 = 0f32;
                let t134 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t124).int(t125).int(t126).int(t127).int(t128).float(t129).float(t130).float(t131).float(t132).float(t133).build()?;
                return yield_at(state, 2055, t134);
                }
                2055 => {
                let r = &mut state.record;
                p = 2054; continue;
                }
                2054 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2053; continue;
                }
                2052 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 42)) { p = 2056; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.turtle = 1;
                let mut l_flag16: bool = true;
                if (({ r.owned_projectile_counts })[(127) as usize] > 0) {
                    l_flag16 = false;
                }
                if !((l_flag16 && (r.who_am_i == ctx.input.my_player))) { p = 2058; continue; }
                let t135: i32 = 0;
                let t136: i32 = state.locals[0];
                let t137: i32 = 127;
                let t138: i32 = 0;
                let t139: i32 = r.who_am_i;
                let t140: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t141: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t142: f32 = 0f32;
                let t143: f32 = 0f32;
                let t144: f32 = 0f32;
                let t145 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t135).int(t136).int(t137).int(t138).int(t139).float(t140).float(t141).float(t142).float(t143).float(t144).build()?;
                return yield_at(state, 2059, t145);
                }
                2059 => {
                let r = &mut state.record;
                p = 2058; continue;
                }
                2058 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2057; continue;
                }
                2056 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 45)) { p = 2060; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.eater = 1;
                let mut l_flag17: bool = true;
                if (({ r.owned_projectile_counts })[(175) as usize] > 0) {
                    l_flag17 = false;
                }
                if !((l_flag17 && (r.who_am_i == ctx.input.my_player))) { p = 2062; continue; }
                let t146: i32 = 0;
                let t147: i32 = state.locals[0];
                let t148: i32 = 175;
                let t149: i32 = 0;
                let t150: i32 = r.who_am_i;
                let t151: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t152: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t153: f32 = 0f32;
                let t154: f32 = 0f32;
                let t155: f32 = 0f32;
                let t156 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t146).int(t147).int(t148).int(t149).int(t150).float(t151).float(t152).float(t153).float(t154).float(t155).build()?;
                return yield_at(state, 2063, t156);
                }
                2063 => {
                let r = &mut state.record;
                p = 2062; continue;
                }
                2062 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2061; continue;
                }
                2060 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 50)) { p = 2064; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.skeletron = 1;
                let mut l_flag18: bool = true;
                if (({ r.owned_projectile_counts })[(197) as usize] > 0) {
                    l_flag18 = false;
                }
                if !((l_flag18 && (r.who_am_i == ctx.input.my_player))) { p = 2066; continue; }
                let t157: i32 = 0;
                let t158: i32 = state.locals[0];
                let t159: i32 = 197;
                let t160: i32 = 0;
                let t161: i32 = r.who_am_i;
                let t162: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t163: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t164: f32 = 0f32;
                let t165: f32 = 0f32;
                let t166: f32 = 0f32;
                let t167 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t157).int(t158).int(t159).int(t160).int(t161).float(t162).float(t163).float(t164).float(t165).float(t166).build()?;
                return yield_at(state, 2067, t167);
                }
                2067 => {
                let r = &mut state.record;
                p = 2066; continue;
                }
                2066 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2065; continue;
                }
                2064 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 51)) { p = 2068; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.hornet = 1;
                let mut l_flag19: bool = true;
                if (({ r.owned_projectile_counts })[(198) as usize] > 0) {
                    l_flag19 = false;
                }
                if !((l_flag19 && (r.who_am_i == ctx.input.my_player))) { p = 2070; continue; }
                let t168: i32 = 0;
                let t169: i32 = state.locals[0];
                let t170: i32 = 198;
                let t171: i32 = 0;
                let t172: i32 = r.who_am_i;
                let t173: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t174: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t175: f32 = 0f32;
                let t176: f32 = 0f32;
                let t177: f32 = 0f32;
                let t178 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t168).int(t169).int(t170).int(t171).int(t172).float(t173).float(t174).float(t175).float(t176).float(t177).build()?;
                return yield_at(state, 2071, t178);
                }
                2071 => {
                let r = &mut state.record;
                p = 2070; continue;
                }
                2070 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2069; continue;
                }
                2068 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 52)) { p = 2072; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.tiki = 1;
                let mut l_flag20: bool = true;
                if (({ r.owned_projectile_counts })[(199) as usize] > 0) {
                    l_flag20 = false;
                }
                if !((l_flag20 && (r.who_am_i == ctx.input.my_player))) { p = 2074; continue; }
                let t179: i32 = 0;
                let t180: i32 = state.locals[0];
                let t181: i32 = 199;
                let t182: i32 = 0;
                let t183: i32 = r.who_am_i;
                let t184: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t185: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t186: f32 = 0f32;
                let t187: f32 = 0f32;
                let t188: f32 = 0f32;
                let t189 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t179).int(t180).int(t181).int(t182).int(t183).float(t184).float(t185).float(t186).float(t187).float(t188).build()?;
                return yield_at(state, 2075, t189);
                }
                2075 => {
                let r = &mut state.record;
                p = 2074; continue;
                }
                2074 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2073; continue;
                }
                2072 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 53)) { p = 2076; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.lizard = 1;
                let mut l_flag21: bool = true;
                if (({ r.owned_projectile_counts })[(200) as usize] > 0) {
                    l_flag21 = false;
                }
                if !((l_flag21 && (r.who_am_i == ctx.input.my_player))) { p = 2078; continue; }
                let t190: i32 = 0;
                let t191: i32 = state.locals[0];
                let t192: i32 = 200;
                let t193: i32 = 0;
                let t194: i32 = r.who_am_i;
                let t195: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t196: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t197: f32 = 0f32;
                let t198: f32 = 0f32;
                let t199: f32 = 0f32;
                let t200 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t190).int(t191).int(t192).int(t193).int(t194).float(t195).float(t196).float(t197).float(t198).float(t199).build()?;
                return yield_at(state, 2079, t200);
                }
                2079 => {
                let r = &mut state.record;
                p = 2078; continue;
                }
                2078 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2077; continue;
                }
                2076 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 54)) { p = 2080; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.parrot = 1;
                let mut l_flag22: bool = true;
                if (({ r.owned_projectile_counts })[(208) as usize] > 0) {
                    l_flag22 = false;
                }
                if !((l_flag22 && (r.who_am_i == ctx.input.my_player))) { p = 2082; continue; }
                let t201: i32 = 0;
                let t202: i32 = state.locals[0];
                let t203: i32 = 208;
                let t204: i32 = 0;
                let t205: i32 = r.who_am_i;
                let t206: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t207: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t208: f32 = 0f32;
                let t209: f32 = 0f32;
                let t210: f32 = 0f32;
                let t211 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t201).int(t202).int(t203).int(t204).int(t205).float(t206).float(t207).float(t208).float(t209).float(t210).build()?;
                return yield_at(state, 2083, t211);
                }
                2083 => {
                let r = &mut state.record;
                p = 2082; continue;
                }
                2082 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2081; continue;
                }
                2080 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 55)) { p = 2084; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.truffle = 1;
                let mut l_flag23: bool = true;
                if (({ r.owned_projectile_counts })[(209) as usize] > 0) {
                    l_flag23 = false;
                }
                if !((l_flag23 && (r.who_am_i == ctx.input.my_player))) { p = 2086; continue; }
                let t212: i32 = 0;
                let t213: i32 = state.locals[0];
                let t214: i32 = 209;
                let t215: i32 = 0;
                let t216: i32 = r.who_am_i;
                let t217: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t218: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t219: f32 = 0f32;
                let t220: f32 = 0f32;
                let t221: f32 = 0f32;
                let t222 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t212).int(t213).int(t214).int(t215).int(t216).float(t217).float(t218).float(t219).float(t220).float(t221).build()?;
                return yield_at(state, 2087, t222);
                }
                2087 => {
                let r = &mut state.record;
                p = 2086; continue;
                }
                2086 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2085; continue;
                }
                2084 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 56)) { p = 2088; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.sapling = 1;
                let mut l_flag24: bool = true;
                if (({ r.owned_projectile_counts })[(210) as usize] > 0) {
                    l_flag24 = false;
                }
                if !((l_flag24 && (r.who_am_i == ctx.input.my_player))) { p = 2090; continue; }
                let t223: i32 = 0;
                let t224: i32 = state.locals[0];
                let t225: i32 = 210;
                let t226: i32 = 0;
                let t227: i32 = r.who_am_i;
                let t228: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t229: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t230: f32 = 0f32;
                let t231: f32 = 0f32;
                let t232: f32 = 0f32;
                let t233 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t223).int(t224).int(t225).int(t226).int(t227).float(t228).float(t229).float(t230).float(t231).float(t232).build()?;
                return yield_at(state, 2091, t233);
                }
                2091 => {
                let r = &mut state.record;
                p = 2090; continue;
                }
                2090 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2089; continue;
                }
                2088 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 85)) { p = 2092; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.c_sapling = 1;
                let mut l_flag25: bool = true;
                if (({ r.owned_projectile_counts })[(324) as usize] > 0) {
                    l_flag25 = false;
                }
                if !((l_flag25 && (r.who_am_i == ctx.input.my_player))) { p = 2094; continue; }
                let t234: i32 = 0;
                let t235: i32 = state.locals[0];
                let t236: i32 = 324;
                let t237: i32 = 0;
                let t238: i32 = r.who_am_i;
                let t239: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t240: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t241: f32 = 0f32;
                let t242: f32 = 0f32;
                let t243: f32 = 0f32;
                let t244 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t234).int(t235).int(t236).int(t237).int(t238).float(t239).float(t240).float(t241).float(t242).float(t243).build()?;
                return yield_at(state, 2095, t244);
                }
                2095 => {
                let r = &mut state.record;
                p = 2094; continue;
                }
                2094 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2093; continue;
                }
                2092 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 81)) { p = 2096; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.spider = 1;
                let mut l_flag26: bool = true;
                if (({ r.owned_projectile_counts })[(313) as usize] > 0) {
                    l_flag26 = false;
                }
                if !((l_flag26 && (r.who_am_i == ctx.input.my_player))) { p = 2098; continue; }
                let t245: i32 = 0;
                let t246: i32 = state.locals[0];
                let t247: i32 = 313;
                let t248: i32 = 0;
                let t249: i32 = r.who_am_i;
                let t250: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t251: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t252: f32 = 0f32;
                let t253: f32 = 0f32;
                let t254: f32 = 0f32;
                let t255 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t245).int(t246).int(t247).int(t248).int(t249).float(t250).float(t251).float(t252).float(t253).float(t254).build()?;
                return yield_at(state, 2099, t255);
                }
                2099 => {
                let r = &mut state.record;
                p = 2098; continue;
                }
                2098 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2097; continue;
                }
                2096 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 82)) { p = 2100; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.squashling = 1;
                let mut l_flag27: bool = true;
                if (({ r.owned_projectile_counts })[(314) as usize] > 0) {
                    l_flag27 = false;
                }
                if !((l_flag27 && (r.who_am_i == ctx.input.my_player))) { p = 2102; continue; }
                let t256: i32 = 0;
                let t257: i32 = state.locals[0];
                let t258: i32 = 314;
                let t259: i32 = 0;
                let t260: i32 = r.who_am_i;
                let t261: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t262: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t263: f32 = 0f32;
                let t264: f32 = 0f32;
                let t265: f32 = 0f32;
                let t266 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t256).int(t257).int(t258).int(t259).int(t260).float(t261).float(t262).float(t263).float(t264).float(t265).build()?;
                return yield_at(state, 2103, t266);
                }
                2103 => {
                let r = &mut state.record;
                p = 2102; continue;
                }
                2102 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2101; continue;
                }
                2100 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 57)) { p = 2104; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.wisp = 1;
                let mut l_flag28: bool = true;
                if (({ r.owned_projectile_counts })[(211) as usize] > 0) {
                    l_flag28 = false;
                }
                if !((l_flag28 && (r.who_am_i == ctx.input.my_player))) { p = 2106; continue; }
                let t267: i32 = 0;
                let t268: i32 = state.locals[0];
                let t269: i32 = 211;
                let t270: i32 = 0;
                let t271: i32 = r.who_am_i;
                let t272: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t273: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t274: f32 = 0f32;
                let t275: f32 = 0f32;
                let t276: f32 = 0f32;
                let t277 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t267).int(t268).int(t269).int(t270).int(t271).float(t272).float(t273).float(t274).float(t275).float(t276).build()?;
                return yield_at(state, 2107, t277);
                }
                2107 => {
                let r = &mut state.record;
                p = 2106; continue;
                }
                2106 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2105; continue;
                }
                2104 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 60)) { p = 2108; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.crystal_leaf = 1;
                state.locals[9] = (true) as i32;
                state.locals[1] = 0;
                p = 2110; continue;
                }
                2110 => {
                let r = &mut state.record;
                if !((state.locals[1] < 1000)) { p = 2111; continue; }
                let t278: i32 = state.locals[1];
                let t279 = OutWriter::call(PLAYER_CALL_PROJECTILE_STATE).int(t278).build()?;
                return yield_at(state, 2113, t279);
                }
                2113 => {
                let r = &mut state.record;
                let gh0387831f = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[2] = (gh0387831f.ints[0] != 0) as i32;
                state.locals[3] = gh0387831f.ints[1];
                state.locals[4] = gh0387831f.ints[2];
                if !((((state.locals[2] != 0) && (state.locals[3] == r.who_am_i)) && (state.locals[4] == 226))) { p = 2114; continue; }
                if !(!((state.locals[9] != 0))) { p = 2115; continue; }
                let t280: i32 = state.locals[1];
                let t281 = OutWriter::call(PLAYER_CALL_PROJECTILE_KILL).int(t280).build()?;
                return yield_at(state, 2116, t281);
                }
                2116 => {
                let r = &mut state.record;
                p = 2115; continue;
                }
                2115 => {
                let r = &mut state.record;
                state.locals[9] = (false) as i32;
                p = 2114; continue;
                }
                2114 => {
                let r = &mut state.record;
                p = 2112; continue;
                }
                2112 => {
                let r = &mut state.record;
                state.locals[1] += 1;
                p = 2110; continue;
                }
                2111 => {
                let r = &mut state.record;
                if !(((state.locals[9] != 0) && (r.who_am_i == ctx.input.my_player))) { p = 2117; continue; }
                let t282: i32 = 0;
                let t283: i32 = state.locals[0];
                let t284: i32 = 226;
                let t285: i32 = 0;
                let t286: i32 = r.who_am_i;
                let t287: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t288: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t289: f32 = 0f32;
                let t290: f32 = 0f32;
                let t291: f32 = 0f32;
                let t292 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t282).int(t283).int(t284).int(t285).int(t286).float(t287).float(t288).float(t289).float(t290).float(t291).build()?;
                return yield_at(state, 2118, t292);
                }
                2118 => {
                let r = &mut state.record;
                p = 2117; continue;
                }
                2117 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2109; continue;
                }
                2108 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 127)) { p = 2119; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.zephyrfish = 1;
                let mut l_flag30: bool = true;
                if (({ r.owned_projectile_counts })[(380) as usize] > 0) {
                    l_flag30 = false;
                }
                if !((l_flag30 && (r.who_am_i == ctx.input.my_player))) { p = 2121; continue; }
                let t293: i32 = 0;
                let t294: i32 = state.locals[0];
                let t295: i32 = 380;
                let t296: i32 = 0;
                let t297: i32 = r.who_am_i;
                let t298: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t299: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t300: f32 = 0f32;
                let t301: f32 = 0f32;
                let t302: f32 = 0f32;
                let t303 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t293).int(t294).int(t295).int(t296).int(t297).float(t298).float(t299).float(t300).float(t301).float(t302).build()?;
                return yield_at(state, 2122, t303);
                }
                2122 => {
                let r = &mut state.record;
                p = 2121; continue;
                }
                2121 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2120; continue;
                }
                2119 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 136)) { p = 2123; continue; }
                set_buff_time(r, state.locals[0], 18000)?;
                r.mini_minotaur = 1;
                let mut l_flag31: bool = true;
                if (({ r.owned_projectile_counts })[(398) as usize] > 0) {
                    l_flag31 = false;
                }
                if !((l_flag31 && (r.who_am_i == ctx.input.my_player))) { p = 2125; continue; }
                let t304: i32 = 0;
                let t305: i32 = state.locals[0];
                let t306: i32 = 398;
                let t307: i32 = 0;
                let t308: i32 = r.who_am_i;
                let t309: f32 = (r.position_x + (((r.width / 2)) as f32));
                let t310: f32 = (r.position_y + (((r.height / 2)) as f32));
                let t311: f32 = 0f32;
                let t312: f32 = 0f32;
                let t313: f32 = 0f32;
                let t314 = OutWriter::call(PLAYER_CALL_NEW_PROJECTILE).int(t304).int(t305).int(t306).int(t307).int(t308).float(t309).float(t310).float(t311).float(t312).float(t313).build()?;
                return yield_at(state, 2126, t314);
                }
                2126 => {
                let r = &mut state.record;
                p = 2125; continue;
                }
                2125 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2124; continue;
                }
                2123 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 70)) { p = 2127; continue; }
                r.venom = 1;
                return next_buff(state);
                p = 2128; continue;
                }
                2127 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 397)) { p = 2129; continue; }
                r.chlorophyte_spore = 1;
                return next_buff(state);
                p = 2130; continue;
                }
                2129 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 20)) { p = 2131; continue; }
                r.poisoned = 1;
                return next_buff(state);
                p = 2132; continue;
                }
                2131 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 21)) { p = 2133; continue; }
                r.potion_delay = buff_time_checked(r, state.locals[0])?;
                return next_buff(state);
                p = 2134; continue;
                }
                2133 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 22)) { p = 2135; continue; }
                r.blind = 1;
                return next_buff(state);
                p = 2136; continue;
                }
                2135 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 80)) { p = 2137; continue; }
                r.blackout = 1;
                return next_buff(state);
                p = 2138; continue;
                }
                2137 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 23)) { p = 2139; continue; }
                r.no_items = 1;
                r.cursed = 1;
                return next_buff(state);
                p = 2140; continue;
                }
                2139 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 24)) { p = 2141; continue; }
                r.on_fire = 1;
                return next_buff(state);
                p = 2142; continue;
                }
                2141 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 103)) { p = 2143; continue; }
                if !((r.lava_wet != 0)) { p = 2145; continue; }
                let t315: i32 = state.locals[0];
                del_buff(&mut state.record, t315)?;
                p = 2146; continue;
                }
                2146 => {
                let r = &mut state.record;
                return next_buff(state);
                }
                2147 => {
                let r = &mut state.record;
                p = 2145; continue;
                }
                2145 => {
                let r = &mut state.record;
                r.dripping = 1;
                r.set_buff_immune_bit(24, true);
                r.set_buff_immune_bit(323, true);
                r.set_buff_immune_bit(67, true);
                return next_buff(state);
                p = 2144; continue;
                }
                2143 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 137)) { p = 2148; continue; }
                r.dripping_slime = 1;
                return next_buff(state);
                p = 2149; continue;
                }
                2148 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 320)) { p = 2150; continue; }
                r.dripping_sparkle_slime = 1;
                return next_buff(state);
                p = 2151; continue;
                }
                2150 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 67)) { p = 2152; continue; }
                r.burned = 1;
                return next_buff(state);
                p = 2153; continue;
                }
                2152 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 68)) { p = 2154; continue; }
                r.suffocating = 1;
                return next_buff(state);
                p = 2155; continue;
                }
                2154 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 39)) { p = 2156; continue; }
                r.on_fire2 = 1;
                return next_buff(state);
                p = 2157; continue;
                }
                2156 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 323)) { p = 2158; continue; }
                r.on_fire3 = 1;
                return next_buff(state);
                p = 2159; continue;
                }
                2158 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 44)) { p = 2160; continue; }
                r.on_frost_burn = 1;
                return next_buff(state);
                p = 2161; continue;
                }
                2160 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 324)) { p = 2162; continue; }
                r.on_frost_burn2 = 1;
                return next_buff(state);
                p = 2163; continue;
                }
                2162 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 353)) { p = 2164; continue; }
                r.shimmering = 1;
                r.frozen = 1;
                r.fall_start = (((r.position_y / 16f32)) as i32);
                if !((ctx.input.my_player != r.who_am_i)) { p = 2166; continue; }
                return next_buff(state);
                }
                2167 => {
                let r = &mut state.record;
                p = 2166; continue;
                }
                2166 => {
                let r = &mut state.record;
                let t317 = OutWriter::call(PLAYER_CALL_GET_UNDERWORLD_LAYER).build()?;
                return yield_at(state, 2168, t317);
                }
                2168 => {
                let r = &mut state.record;
                let gh151ca137 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[5] = gh151ca137.ints[0];
                if !(((r.position_y / 16f32) > ((state.locals[5]) as f32))) { p = 2169; continue; }
                if !((ctx.input.my_player == r.who_am_i)) { p = 2170; continue; }
                let t318: i32 = state.locals[0];
                del_buff(&mut state.record, t318)?;
                p = 2171; continue;
                }
                2171 => {
                let r = &mut state.record;
                p = 2170; continue;
                }
                2170 => {
                let r = &mut state.record;
                return next_buff(state);
                }
                2172 => {
                let r = &mut state.record;
                p = 2169; continue;
                }
                2169 => {
                let r = &mut state.record;
                if !((r.shimmer_wet != 0)) { p = 2173; continue; }
                set_buff_time(r, state.locals[0], 60)?;
                return next_buff(state);
                }
                2174 => {
                let r = &mut state.record;
                p = 2173; continue;
                }
                2173 => {
                let r = &mut state.record;
                state.locals[10] = (false) as i32;
                state.locals[6] = (((r.position_x / 16f32)) as i32);
                p = 2175; continue;
                }
                2175 => {
                let r = &mut state.record;
                if !((((state.locals[6]) as f32) <= ((r.position_x + ((r.width) as f32)) / 16f32))) { p = 2176; continue; }
                state.locals[7] = (((r.position_y / 16f32)) as i32);
                p = 2178; continue;
                }
                2178 => {
                let r = &mut state.record;
                if !((((state.locals[7]) as f32) <= ((r.position_y + ((r.height) as f32)) / 16f32))) { p = 2179; continue; }
                let t320: i32 = state.locals[6];
                let t321: i32 = state.locals[7];
                let t322 = OutWriter::call(PLAYER_CALL_SOLID_TILE3).int(t320).int(t321).build()?;
                return yield_at(state, 2182, t322);
                }
                2182 => {
                let r = &mut state.record;
                let sh = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                if !(sh.bool_value != 0) { p = 2181; continue; }
                state.locals[10] = (true) as i32;
                p = 2181; continue;
                }
                2181 => {
                let r = &mut state.record;
                p = 2180; continue;
                }
                2180 => {
                let r = &mut state.record;
                state.locals[7] += 1;
                p = 2178; continue;
                }
                2179 => {
                let r = &mut state.record;
                p = 2177; continue;
                }
                2177 => {
                let r = &mut state.record;
                state.locals[6] += 1;
                p = 2175; continue;
                }
                2176 => {
                let r = &mut state.record;
                if !((state.locals[10] != 0)) { p = 2183; continue; }
                set_buff_time(r, state.locals[0], 6)?;
                p = 2184; continue;
                }
                2183 => {
                let r = &mut state.record;
                let t323: i32 = state.locals[0];
                del_buff(&mut state.record, t323)?;
                p = 2185; continue;
                }
                2185 => {
                let r = &mut state.record;
                p = 2184; continue;
                }
                2184 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2165; continue;
                }
                2164 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 163)) { p = 2186; continue; }
                r.headcovered = 1;
                r.bleed = 1;
                return next_buff(state);
                p = 2187; continue;
                }
                2186 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 164)) { p = 2188; continue; }
                r.vortex_debuff = 1;
                return next_buff(state);
                p = 2189; continue;
                }
                2188 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 194)) { p = 2190; continue; }
                r.wind_pushed = 1;
                return next_buff(state);
                p = 2191; continue;
                }
                2190 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 195)) { p = 2192; continue; }
                r.withered_armor = 1;
                return next_buff(state);
                p = 2193; continue;
                }
                2192 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 205)) { p = 2194; continue; }
                r.ballista_panic = 1;
                return next_buff(state);
                p = 2195; continue;
                }
                2194 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 196)) { p = 2196; continue; }
                r.withered_weapon = 1;
                return next_buff(state);
                p = 2197; continue;
                }
                2196 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 197)) { p = 2198; continue; }
                r.slow_ogre_spit = 1;
                return next_buff(state);
                p = 2199; continue;
                }
                2198 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 198)) { p = 2200; continue; }
                r.parry_damage_buff = 1;
                return next_buff(state);
                p = 2201; continue;
                }
                2200 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 145)) { p = 2202; continue; }
                r.moon_leech = 1;
                return next_buff(state);
                p = 2203; continue;
                }
                2202 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 149)) { p = 2204; continue; }
                r.webbed = 1;
                if (r.velocity_y != 0f32) {
                    r.velocity_x = 0f32;
                    r.velocity_y = 1E-06f32;
                } else {
                    r.velocity_x = 0.0f32;
                    r.velocity_y = 0.0f32;
                }
                state.statics.jump_height = 0;
                r.gravity = 0f32;
                r.move_speed = 0f32;
                r.dash = 0;
                r.dash_type = 0;
                r.no_knockback = 1;
                let t325 = OutWriter::call(PLAYER_CALL_REMOVE_ALL_GRAPPLING_HOOKS).build()?;
                return yield_at(state, 2206, t325);
                }
                2206 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2205; continue;
                }
                2204 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 43)) { p = 2207; continue; }
                r.defended_by_paladin = 1;
                return next_buff(state);
                p = 2208; continue;
                }
                2207 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 29)) { p = 2209; continue; }
                r.magic_crit += 2;
                r.magic_damage += 0.05f32;
                r.stat_mana_max2 += 20;
                r.mana_cost -= 0.02f32;
                return next_buff(state);
                p = 2210; continue;
                }
                2209 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 28)) { p = 2211; continue; }
                if !(((!(ctx.input.has(PLAYER_WORLD_DAY_TIME)) && (r.wolf_acc != 0)) && !((r.merman != 0)))) { p = 2213; continue; }
                r.life_regen += 1;
                r.were_wolf = 1;
                r.melee_crit += 2;
                r.melee_damage += 0.051f32;
                r.melee_speed += 0.051f32;
                r.stat_defense += 3;
                r.move_speed += 0.05f32;
                p = 2214; continue;
                }
                2213 => {
                let r = &mut state.record;
                let t326: i32 = state.locals[0];
                del_buff(&mut state.record, t326)?;
                p = 2215; continue;
                }
                2215 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 2214; continue;
                }
                2214 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 2212; continue;
                }
                2211 => {
                let r = &mut state.record;
                if (buff_type_checked(r, state.locals[0])? == 33) {
                    r.melee_damage -= 0.051f32;
                    r.melee_speed -= 0.051f32;
                    r.stat_defense -= 4;
                    r.move_speed -= 0.1f32;
                    return next_buff(state);
                } else {
                    if (buff_type_checked(r, state.locals[0])? == 25) {
                        r.tipsy = 1;
                        r.stat_defense -= 4;
                        r.melee_crit += 2;
                        r.melee_damage += 0.1f32;
                        r.melee_speed += 0.1f32;
                        if (state.facts.held_type == 3821) {
                            r.ranged_damage += 0.1f32;
                            r.ranged_crit += 5;
                        }
                        return next_buff(state);
                    } else {
                        if (buff_type_checked(r, state.locals[0])? == 26) {
                            r.well_fed = 1;
                            r.stat_defense += 2;
                            r.melee_crit += 2;
                            r.melee_damage += 0.05f32;
                            r.melee_speed += 0.05f32;
                            r.magic_crit += 2;
                            r.magic_damage += 0.05f32;
                            r.ranged_crit += 2;
                            r.ranged_damage += 0.05f32;
                            r.minion_damage += 0.05f32;
                            r.minion_kb += 0.5f32;
                            r.move_speed += 0.2f32;
                            r.pick_speed -= 0.05f32;
                            return next_buff(state);
                        } else {
                            if (buff_type_checked(r, state.locals[0])? == 206) {
                                r.well_fed = 1;
                                r.stat_defense += 3;
                                r.melee_crit += 3;
                                r.melee_damage += 0.075f32;
                                r.melee_speed += 0.075f32;
                                r.magic_crit += 3;
                                r.magic_damage += 0.075f32;
                                r.ranged_crit += 3;
                                r.ranged_damage += 0.075f32;
                                r.minion_damage += 0.075f32;
                                r.minion_kb += 0.75f32;
                                r.move_speed += 0.3f32;
                                r.pick_speed -= 0.1f32;
                                return next_buff(state);
                            } else {
                                if (buff_type_checked(r, state.locals[0])? == 207) {
                                    r.well_fed = 1;
                                    r.stat_defense += 4;
                                    r.melee_crit += 4;
                                    r.melee_damage += 0.1f32;
                                    r.melee_speed += 0.1f32;
                                    r.magic_crit += 4;
                                    r.magic_damage += 0.1f32;
                                    r.ranged_crit += 4;
                                    r.ranged_damage += 0.1f32;
                                    r.minion_damage += 0.1f32;
                                    r.minion_kb += 1.0f32;
                                    r.move_speed += 0.4f32;
                                    r.pick_speed -= 0.15f32;
                                    return next_buff(state);
                                } else {
                                    if (buff_type_checked(r, state.locals[0])? == 333) {
                                        r.hungry = 1;
                                        r.stat_defense -= 2;
                                        r.melee_crit -= 2;
                                        r.melee_damage -= 0.05f32;
                                        r.melee_speed -= 0.05f32;
                                        r.magic_crit -= 2;
                                        r.magic_damage -= 0.05f32;
                                        r.ranged_crit -= 2;
                                        r.ranged_damage -= 0.05f32;
                                        r.minion_damage -= 0.05f32;
                                        r.minion_kb -= 0.5f32;
                                        r.pick_speed += 0.05f32;
                                        return next_buff(state);
                                    } else {
                                        if (buff_type_checked(r, state.locals[0])? == 334) {
                                            r.starving = 1;
                                            r.stat_defense -= 4;
                                            r.melee_crit -= 4;
                                            r.melee_damage -= 0.1f32;
                                            r.melee_speed -= 0.1f32;
                                            r.magic_crit -= 4;
                                            r.magic_damage -= 0.1f32;
                                            r.ranged_crit -= 4;
                                            r.ranged_damage -= 0.1f32;
                                            r.minion_damage -= 0.1f32;
                                            r.minion_kb -= 1.0f32;
                                            r.pick_speed += 0.15f32;
                                            return next_buff(state);
                                        } else {
                                            if (buff_type_checked(r, state.locals[0])? == 336) {
                                                r.hearty_meal = 1;
                                                return next_buff(state);
                                            } else {
                                                if (buff_type_checked(r, state.locals[0])? == 71) {
                                                    r.melee_enchant = ((1) as u8);
                                                    return next_buff(state);
                                                } else {
                                                    if (buff_type_checked(r, state.locals[0])? == 73) {
                                                        r.melee_enchant = ((2) as u8);
                                                        return next_buff(state);
                                                    } else {
                                                        if (buff_type_checked(r, state.locals[0])? == 74) {
                                                            r.melee_enchant = ((3) as u8);
                                                            return next_buff(state);
                                                        } else {
                                                            if (buff_type_checked(r, state.locals[0])? == 75) {
                                                                r.melee_enchant = ((4) as u8);
                                                                return next_buff(state);
                                                            } else {
                                                                if (buff_type_checked(r, state.locals[0])? == 76) {
                                                                    r.melee_enchant = ((5) as u8);
                                                                    return next_buff(state);
                                                                } else {
                                                                    if (buff_type_checked(r, state.locals[0])? == 77) {
                                                                        r.melee_enchant = ((6) as u8);
                                                                        return next_buff(state);
                                                                    } else {
                                                                        if (buff_type_checked(r, state.locals[0])? == 78) {
                                                                            r.melee_enchant = ((7) as u8);
                                                                            return next_buff(state);
                                                                        } else {
                                                                            if (buff_type_checked(r, state.locals[0])? == 79) {
                                                                                r.melee_enchant = ((8) as u8);
                                                                                return next_buff(state);
                                                                            } else {
                                                                                return next_buff(state);
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                p = 2212; continue;
                }
                2212 => {
                let r = &mut state.record;
                p = 2210; continue;
                }
                2210 => {
                let r = &mut state.record;
                p = 2208; continue;
                }
                2208 => {
                let r = &mut state.record;
                p = 2205; continue;
                }
                2205 => {
                let r = &mut state.record;
                p = 2203; continue;
                }
                2203 => {
                let r = &mut state.record;
                p = 2201; continue;
                }
                2201 => {
                let r = &mut state.record;
                p = 2199; continue;
                }
                2199 => {
                let r = &mut state.record;
                p = 2197; continue;
                }
                2197 => {
                let r = &mut state.record;
                p = 2195; continue;
                }
                2195 => {
                let r = &mut state.record;
                p = 2193; continue;
                }
                2193 => {
                let r = &mut state.record;
                p = 2191; continue;
                }
                2191 => {
                let r = &mut state.record;
                p = 2189; continue;
                }
                2189 => {
                let r = &mut state.record;
                p = 2187; continue;
                }
                2187 => {
                let r = &mut state.record;
                p = 2165; continue;
                }
                2165 => {
                let r = &mut state.record;
                p = 2163; continue;
                }
                2163 => {
                let r = &mut state.record;
                p = 2161; continue;
                }
                2161 => {
                let r = &mut state.record;
                p = 2159; continue;
                }
                2159 => {
                let r = &mut state.record;
                p = 2157; continue;
                }
                2157 => {
                let r = &mut state.record;
                p = 2155; continue;
                }
                2155 => {
                let r = &mut state.record;
                p = 2153; continue;
                }
                2153 => {
                let r = &mut state.record;
                p = 2151; continue;
                }
                2151 => {
                let r = &mut state.record;
                p = 2149; continue;
                }
                2149 => {
                let r = &mut state.record;
                p = 2144; continue;
                }
                2144 => {
                let r = &mut state.record;
                p = 2142; continue;
                }
                2142 => {
                let r = &mut state.record;
                p = 2140; continue;
                }
                2140 => {
                let r = &mut state.record;
                p = 2138; continue;
                }
                2138 => {
                let r = &mut state.record;
                p = 2136; continue;
                }
                2136 => {
                let r = &mut state.record;
                p = 2134; continue;
                }
                2134 => {
                let r = &mut state.record;
                p = 2132; continue;
                }
                2132 => {
                let r = &mut state.record;
                p = 2130; continue;
                }
                2130 => {
                let r = &mut state.record;
                p = 2128; continue;
                }
                2128 => {
                let r = &mut state.record;
                p = 2124; continue;
                }
                2124 => {
                let r = &mut state.record;
                p = 2120; continue;
                }
                2120 => {
                let r = &mut state.record;
                p = 2109; continue;
                }
                2109 => {
                let r = &mut state.record;
                p = 2105; continue;
                }
                2105 => {
                let r = &mut state.record;
                p = 2101; continue;
                }
                2101 => {
                let r = &mut state.record;
                p = 2097; continue;
                }
                2097 => {
                let r = &mut state.record;
                p = 2093; continue;
                }
                2093 => {
                let r = &mut state.record;
                p = 2089; continue;
                }
                2089 => {
                let r = &mut state.record;
                p = 2085; continue;
                }
                2085 => {
                let r = &mut state.record;
                p = 2081; continue;
                }
                2081 => {
                let r = &mut state.record;
                p = 2077; continue;
                }
                2077 => {
                let r = &mut state.record;
                p = 2073; continue;
                }
                2073 => {
                let r = &mut state.record;
                p = 2069; continue;
                }
                2069 => {
                let r = &mut state.record;
                p = 2065; continue;
                }
                2065 => {
                let r = &mut state.record;
                p = 2061; continue;
                }
                2061 => {
                let r = &mut state.record;
                p = 2057; continue;
                }
                2057 => {
                let r = &mut state.record;
                p = 2053; continue;
                }
                2053 => {
                let r = &mut state.record;
                p = 2049; continue;
                }
                2049 => {
                let r = &mut state.record;
                p = 2045; continue;
                }
                2045 => {
                let r = &mut state.record;
                p = 2041; continue;
                }
                2041 => {
                let r = &mut state.record;
                p = 2037; continue;
                }
                2037 => {
                let r = &mut state.record;
                p = 2033; continue;
                }
                2033 => {
                let r = &mut state.record;
                p = 2029; continue;
                }
                2029 => {
                let r = &mut state.record;
                p = 2025; continue;
                }
                2025 => {
                let r = &mut state.record;
                p = 2021; continue;
                }
                2021 => {
                let r = &mut state.record;
                p = 2006; continue;
                }
                2006 => {
                let r = &mut state.record;
                p = 2002; continue;
                }
                2002 => {
                let r = &mut state.record;
                return next_buff(state);
                }
                2900 => {
                let r = &mut state.record;
                let t1 = OutWriter::call_entry(PLAYER_ENTRY_UPDATE_HUNGER_BUFFS).build()?;
                return yield_at(state, 2951, t1);
                }
                2951 => {
                let r = &mut state.record;
                if ((r.who_am_i == ctx.input.my_player) && ((r.luck_potion != 0) != (r.old_luck_potion != 0))) {
                    r.luck_needs_sync = 1;
                    r.old_luck_potion = (((r.luck_potion as i32)) as u8);
                }
                if (((r.lava_vision != 0) && (r.lava_wet != 0)) && (r.lava_opacity > 0.4f32)) {
                    r.lava_opacity -= 0.04f32;
                    if (r.lava_opacity < 0.4f32) {
                        r.lava_opacity = 0.4f32;
                    }
                } else {
                    if (r.lava_opacity < 1f32) {
                        r.lava_opacity += 0.04f32;
                        if (r.lava_opacity > 1f32) {
                            r.lava_opacity = 1f32;
                        }
                    }
                }
                return finish(state, done());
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

    /// Runs this unit from `state` while the phase stays in segment C (2000..=2999); returns the outcome and every CALL
    /// as (id, ints[1], ints[2]). An in-table host result of zero answers every CALL.
    fn drive(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> (Result<PlayerCommand, i32>, Vec<(i32, i32, i32)>) {
        let mut calls = Vec::new();
        for _ in 0..512 {
            let host = PlayerHostResult::default();
            match buffs_segment(state, Some(&host), ctx, rng) {
                Ok(c) if { c.kind } == CALL_KIND => {
                    calls.push(({ c.ints }[0], { c.ints }[1], { c.ints }[2]));
                }
                Ok(c) if { c.kind } == buffs::SEGMENT_NEXT && (2000..=2999).contains(&{ state.phase }) => {}
                other => return (other, calls),
            }
        }
        panic!("segment C did not leave within 512 steps");
    }

    fn fresh(phase: u16) -> PlayerState {
        install_test_table();
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, phase, ..PlayerState::default() };
        state.args = OutWriter::done().build().unwrap();
        state
    }

    fn run(state: &mut PlayerState) -> (Result<PlayerCommand, i32>, Vec<(i32, i32, i32)>) {
        let (ps, ns, pr) = tables_empty();
        let input = PlayerWorldInput::default();
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = Vec::new();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &pr, items: &cells };
        let mut rng = UnifiedRandom::new(1);
        drive(state, &ctx, &mut rng)
    }

    #[test]
    fn epilogue_after_the_loop_updates_hunger_then_finishes() {
        // Pristine 12133: UpdateHungerBuffs() runs once after the loop (AFTER_LOOP), then the entry is done.
        let mut state = fresh(buffs::AFTER_LOOP);
        let (c, calls) = run(&mut state);
        // The hunger update is the native entry 453 (a nested call, CALL 1453).
        assert_eq!(calls.iter().map(|x| x.0).collect::<Vec<_>>(), vec![PLAYER_CALL_ENTRY_BASE + PLAYER_ENTRY_UPDATE_HUNGER_BUFFS]);
        assert_eq!({ c.unwrap().kind }, { done().kind });
    }

    #[test]
    fn epilogue_fades_lava_opacity_when_lava_vision_is_on() {
        // Pristine 12139-12146: lavaVision && lavaWet && lavaOpacity > 0.4f: lavaOpacity -= 0.04f.
        let mut state = fresh(buffs::AFTER_LOOP);
        state.record.lava_vision = 1;
        state.record.lava_wet = 1;
        state.record.lava_opacity = 0.5;
        let (c, _) = run(&mut state);
        assert_eq!({ c.unwrap().kind }, { done().kind });
        assert!(({ state.record.lava_opacity } - 0.46f32).abs() < 1e-5);
    }

    #[test]
    fn matched_branch_79_writes_its_field_and_ends_the_iteration() {
        // Pristine 12128: buffType 79 sets meleeEnchant = 8; the iteration then ends with j++ (back to the loop head).
        let mut state = fresh(SEGMENT_C);
        buffs::set_buff_type(&mut state.record, 0, 79).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (c, calls) = run(&mut state);
        assert!(calls.is_empty());
        assert_eq!({ c.unwrap().kind }, buffs::SEGMENT_NEXT);
        assert_eq!({ state.record.melee_enchant }, 8);
        assert_eq!({ state.phase }, buffs::LOOP_HEAD);
        assert_eq!({ state.locals }[0], 1);
    }

    #[test]
    fn unmatched_buff_in_c_ends_the_iteration() {
        let mut state = fresh(SEGMENT_C);
        buffs::set_buff_type(&mut state.record, 0, 350).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (c, calls) = run(&mut state);
        assert!(calls.is_empty());
        assert_eq!({ c.unwrap().kind }, buffs::SEGMENT_NEXT);
        assert_eq!({ state.phase }, buffs::LOOP_HEAD);
        assert_eq!({ state.locals }[0], 1);
    }


    fn answer_int(v: i32) -> PlayerHostResult {
        let mut h = PlayerHostResult::default();
        h.ints[0] = v;
        h
    }

    fn answer_bool(v: bool) -> PlayerHostResult {
        PlayerHostResult { int_value: v as i32, bool_value: v as u8, ..PlayerHostResult::default() }
    }

    /// Like `drive`, but the host answers each CALL with `answer(id)` (the id of the CALL it resumes).
    fn drive_with(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom, answer: &dyn Fn(i32) -> PlayerHostResult) -> (Result<PlayerCommand, i32>, Vec<(i32, i32, i32)>) {
        let mut calls = Vec::new();
        let mut last = 0;
        for _ in 0..512 {
            let host = answer(last);
            match buffs_segment(state, Some(&host), ctx, rng) {
                Ok(c) if { c.kind } == CALL_KIND => {
                    last = { c.ints }[0];
                    calls.push(({ c.ints }[0], { c.ints }[1], { c.ints }[2]));
                }
                other => return (other, calls),
            }
        }
        panic!("segment did not leave within 512 steps");
    }

    fn run_with(state: &mut PlayerState, answer: &dyn Fn(i32) -> PlayerHostResult) -> (Result<PlayerCommand, i32>, Vec<(i32, i32, i32)>) {
        let (ps, ns, pr) = tables_empty();
        let input = PlayerWorldInput::default();
        let cells: Vec<std::cell::Cell<PlayerItemRow>> = Vec::new();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &pr, items: &cells };
        let mut rng = UnifiedRandom::new(1);
        drive_with(state, &ctx, &mut rng, answer)
    }

    #[test]
    fn buff353_reads_underworld_layer_then_deletes_the_buff_below_it() {
        // Pristine 11880-11886: position.Y / 16 > Main.UnderworldLayer: DelBuff(j), then continue.
        let mut state = fresh(SEGMENT_C);
        buffs::set_buff_type(&mut state.record, 0, 353).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        state.record.position_y = 3200.0; // 200 tiles down
        let (_, calls) = run_with(&mut state, &|id| if id == PLAYER_CALL_GET_UNDERWORLD_LAYER { answer_int(100) } else { PlayerHostResult::default() });
        assert_eq!(calls.iter().map(|x| x.0).collect::<Vec<_>>(), vec![PLAYER_CALL_GET_UNDERWORLD_LAYER]);
        assert_ne!(crate::player::buffs::buff_type_checked(&state.record, 0).unwrap(), 353);
    }

    #[test]
    fn buff353_keeps_the_buff_when_the_tile_below_is_solid() {
        // Above the underworld line: the tile loop asks WorldGen.SolidTile3(0, 50) (CALL 611); true keeps the buff (6).
        let mut state = fresh(SEGMENT_C);
        buffs::set_buff_type(&mut state.record, 0, 353).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        state.record.position_y = 800.0; // 50 tiles down
        let (_, calls) = run_with(&mut state, &|id| match id {
            PLAYER_CALL_GET_UNDERWORLD_LAYER => answer_int(100),
            PLAYER_CALL_SOLID_TILE3 => answer_bool(true),
            _ => PlayerHostResult::default(),
        });
        assert_eq!(calls.iter().map(|x| x.0).collect::<Vec<_>>(), vec![PLAYER_CALL_GET_UNDERWORLD_LAYER, PLAYER_CALL_SOLID_TILE3]);
        assert_eq!((calls[1].1, calls[1].2), (0, 50));
        assert_eq!(buffs::buff_time_checked(&state.record, 0).unwrap(), 6);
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
    fn buff60_kills_the_first_crystal_leaf_projectile_after_the_first_one() {
        // Pristine 11750-11765: the first owned projectile of type 226 is kept (flag29); each later one is killed.
        let mut state = fresh(SEGMENT_C);
        buffs::set_buff_type(&mut state.record, 0, 60).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (_, calls) = run_ans(&mut state, &[], &|id, a| match id {
            PLAYER_CALL_PROJECTILE_STATE if a <= 1 => host(&[1, 0, 226]),
            _ => PlayerHostResult::default(),
        });
        let kills: Vec<(i32, i32, i32)> = calls.iter().copied().filter(|c| c.0 == PLAYER_CALL_PROJECTILE_KILL).collect();
        assert_eq!(kills, vec![(PLAYER_CALL_PROJECTILE_KILL, 1, 0)]);
        assert!(calls.iter().all(|c| c.0 != PLAYER_CALL_NEW_PROJECTILE));
    }
}
