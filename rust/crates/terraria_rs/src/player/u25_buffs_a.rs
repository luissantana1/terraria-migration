//! ABI 34 unit 25 `buffs_a`. Ported (generated from the pristine statements, then reviewed; not admitted).
//!
//! Brief: plans/player-abi34-brief.md. Entries (player.rs, arguments and outputs in its "ABI 34" table):
//! * `PLAYER_ENTRY_UPDATE_BUFFS` (400): `UpdateBuffs(int i)` (segment A: the chain, see below)
//!
//! Source (pristine Player.cs, ~746 lines): UpdateBuffs segment A 9942-10687 (the prologue, the loop head, the chain branches from `buffType[j] == 1` to `== 134`).
//!
//! Segment of the `UpdateBuffs` chain (`player/buffs.rs`, `player::buffs_chain`): [`buffs_segment`] runs the phases of
//! this segment; hand over with `buffs::segment_next` / `buffs::next_buff`. Entry 400 is admitted when units 25..=27
//! all set `ADMITTED`.
//!
//! Ids: presentation and service `player_unit_id(25, 0..=999)` = 225000..=225999; the C# host
//! side is `csharp/common/PortDiag/PlayerUnit25BuffsA.cs` (`PresentationUnit25` / `ServiceUnit25`).

use super::*;
use super::equip::{draw};
use super::buffs::{buff_immune_checked, buff_info, buff_time_checked, buff_type_checked, nebula_buffs, next_buff, segment_next, set_buff_time, set_buff_type, spawn_pet_if_needed_and_set_time, AFTER_LOOP, BUFF_TIME_LEFT_DOES_NOT_DECREASE, SEGMENT_B, SEGMENT_C};

/// Unit-level admission stays false. Not admitted: no census or per-type differential has been run for this unit.
pub const ADMITTED: bool = false;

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

/// This unit's segment of `UpdateBuffs` (phases 0..=999). Segment A (pristine 9942-10687): the prologue (phase 0), the loop head (phase 1), and the chain's branches for buffType 1..134. A matched branch ends the iteration (next_buff); no match hands over to SEGMENT_B.
#[allow(unused_variables, unused_mut, unused_assignments, unused_labels)]
pub fn buffs_segment(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let mut p = state.phase;
    loop {
        match p {
                0 => {
                let r = &mut state.record;
                if !(((r.soul_drain > 0) && (r.who_am_i == ctx.input.my_player))) { p = 600; continue; }
                let t1: i32 = 151;
                let t2: i32 = 2;
                let t3: i32 = 0;
                let t4 = OutWriter::call(PLAYER_CALL_ADD_BUFF).int(t1).int(t2).int(t3).build()?;
                return yield_at(state, 601, t4);
                }
                601 => {
                let r = &mut state.record;
                p = 600; continue;
                }
                600 => {
                let r = &mut state.record;
                if !(ctx.input.has(PLAYER_WORLD_DONT_STARVE)) { p = 602; continue; }
                let t5: i32 = 1;
                let t6 = OutWriter::call(PLAYER_CALL_UPDATE_STARVING_STATE).int(t5).build()?;
                return yield_at(state, 603, t6);
                }
                603 => {
                let r = &mut state.record;
                p = 602; continue;
                }
                602 => {
                let r = &mut state.record;
                state.locals[0] = 0; // for (int j = 0 (pristine 9952)
        p = 1; continue;
                }
                1 => {
                if state.locals[0] >= PLAYER_BUFF_SLOTS as i32 { return segment_next(state, AFTER_LOOP); }
                p = 2; continue;
                }
                2 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? <= 0) || (buff_time_checked(r, state.locals[0])? <= 0))) { p = 3; continue; }
                return next_buff(state);
                }
                4 => {
                let r = &mut state.record;
                p = 3; continue;
                }
                3 => {
                let r = &mut state.record;
                if ((r.who_am_i == ctx.input.my_player) && !(buff_info(buff_type_checked(r, state.locals[0])?)?.has(BUFF_TIME_LEFT_DOES_NOT_DECREASE))) {
                    { let t = buff_time_checked(r, state.locals[0])?; set_buff_time(r, state.locals[0], t - 1)?; }
                }
                if !((buff_type_checked(r, state.locals[0])? == 1)) { p = 5; continue; }
                r.lava_immune = 1;
                r.fire_walk = 1;
                r.set_buff_immune_bit(24, true);
                return next_buff(state);
                p = 6; continue;
                }
                5 => {
                let r = &mut state.record;
                if !((buff_info(buff_type_checked(r, state.locals[0])?)?.mount_type != (-1))) { p = 7; continue; }
                let t1: i32 = buff_info(buff_type_checked(r, state.locals[0])?)?.mount_type;
                let t2 = OutWriter::call(PLAYER_CALL_MOUNT_SET_MOUNT).int(t1).build()?;
                return yield_at(state, 9, t2);
                }
                9 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 10)?;
                if (buff_type_checked(r, state.locals[0])? == 131) {
                    r.ignore_water = 1;
                    r.acc_flipper = 1;
                } else {
                    if (buff_type_checked(r, state.locals[0])? == 168) {
                        r.ignore_water = 1;
                        r.acc_flipper = 1;
                    } else {
                        if (buff_type_checked(r, state.locals[0])? == 265) {
                            r.can_float_in_water = 1;
                            r.acc_flipper = 1;
                        } else {
                            if (buff_type_checked(r, state.locals[0])? == 279) {
                                r.ignore_water = 1;
                                r.acc_flipper = 1;
                            } else {
                                if (buff_type_checked(r, state.locals[0])? == 305) {
                                    r.ignore_water = 1;
                                    r.acc_flipper = 1;
                                    r.lava_immune = 1;
                                    r.lava_vision = 1;
                                    r.fire_walk = 1;
                                }
                            }
                        }
                    }
                }
                return next_buff(state);
                p = 8; continue;
                }
                7 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 383)) { p = 10; continue; }
                r.move_speed += 0.15f32;
                r.pick_speed -= 0.1f32;
                r.tile_speed += 0.15f32;
                r.wall_speed += 0.15f32;
                let mut l_b: i32 = (((((buff_time_checked(r, state.locals[0])? / 10800)).clamp(0, 3)) as u8) as i32);
                if (l_b != (r.kite_luck_level as i32)) {
                    r.kite_luck_level = ((l_b) as u8);
                    r.luck_needs_sync = 1;
                }
                return next_buff(state);
                p = 11; continue;
                }
                10 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 159)) { p = 12; continue; }
                r.melee_armor_penetration += 12;
                return next_buff(state);
                p = 13; continue;
                }
                12 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 158)) { p = 14; continue; }
                r.mana_regen_bonus += 10;
                return next_buff(state);
                p = 15; continue;
                }
                14 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 192)) { p = 16; continue; }
                r.pick_speed -= 0.2f32;
                r.move_speed += 0.2f32;
                return next_buff(state);
                p = 17; continue;
                }
                16 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 321)) { p = 18; continue; }
                let mut l_num: i32 = 10;
                r.melee_crit += l_num;
                r.ranged_crit += l_num;
                r.magic_crit += l_num;
                r.minion_damage += (((l_num) as f32) / 100f32);
                return next_buff(state);
                p = 19; continue;
                }
                18 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 2)) { p = 20; continue; }
                r.life_regen += 4;
                return next_buff(state);
                p = 21; continue;
                }
                20 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 3)) { p = 22; continue; }
                r.move_speed += 0.25f32;
                return next_buff(state);
                p = 23; continue;
                }
                22 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 4)) { p = 24; continue; }
                r.gills = 1;
                return next_buff(state);
                p = 25; continue;
                }
                24 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 5)) { p = 26; continue; }
                r.stat_defense += 8;
                return next_buff(state);
                p = 27; continue;
                }
                26 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 6)) { p = 28; continue; }
                r.mana_regen_buff = 1;
                return next_buff(state);
                p = 29; continue;
                }
                28 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 7)) { p = 30; continue; }
                state.locals_f[0] = 0.2f32;
                let t3 = OutWriter::call(PLAYER_CALL_GET_DEBUG_MANA_V2).build()?;
                return yield_at(state, 32, t3);
                }
                32 => {
                let r = &mut state.record;
                let gh = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                let mut l___getter_debug_options_mana_v2: bool = gh.ints[0] != 0;
                if l___getter_debug_options_mana_v2 {
                    state.locals_f[0] = 0.2f32;
                }
                r.magic_damage += state.locals_f[0];
                return next_buff(state);
                p = 31; continue;
                }
                30 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 8)) { p = 33; continue; }
                r.slow_fall = 1;
                return next_buff(state);
                p = 34; continue;
                }
                33 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 9)) { p = 35; continue; }
                r.find_treasure = 1;
                return next_buff(state);
                p = 36; continue;
                }
                35 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 343)) { p = 37; continue; }
                r.biome_sight = 1;
                return next_buff(state);
                p = 38; continue;
                }
                37 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 10)) { p = 39; continue; }
                r.invis = 1;
                return next_buff(state);
                p = 40; continue;
                }
                39 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 11)) { p = 41; continue; }
                let t4: i32 = ((((r.position_x + (((r.width / 2)) as f32))) as i32) / 16);
                let t5: i32 = ((((r.position_y + (((r.height / 2)) as f32))) as i32) / 16);
                let t6: f32 = 0.8f32;
                let t7: f32 = 0.95f32;
                let t8: f32 = 1f32;
                let t9 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t4).int(t5).float(t6).float(t7).float(t8).build()?;
                return yield_at(state, 43, t9);
                }
                43 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 42; continue;
                }
                41 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 12)) { p = 44; continue; }
                r.night_vision = 1;
                return next_buff(state);
                p = 45; continue;
                }
                44 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 13)) { p = 46; continue; }
                r.enemy_spawns = 1;
                return next_buff(state);
                p = 47; continue;
                }
                46 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 14)) { p = 48; continue; }
                if (r.thorns < 1f32) {
                    r.thorns = 1f32;
                }
                return next_buff(state);
                p = 49; continue;
                }
                48 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 15)) { p = 50; continue; }
                r.water_walk = 1;
                return next_buff(state);
                p = 51; continue;
                }
                50 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 16)) { p = 52; continue; }
                r.archery = 1;
                r.arrow_damage *= 1.1f32;
                return next_buff(state);
                p = 53; continue;
                }
                52 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 17)) { p = 54; continue; }
                r.detect_creature = 1;
                return next_buff(state);
                p = 55; continue;
                }
                54 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 18)) { p = 56; continue; }
                r.grav_control = 1;
                return next_buff(state);
                p = 57; continue;
                }
                56 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 30)) { p = 58; continue; }
                r.bleed = 1;
                return next_buff(state);
                p = 59; continue;
                }
                58 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 31)) { p = 60; continue; }
                r.confused = 1;
                return next_buff(state);
                p = 61; continue;
                }
                60 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 32)) { p = 62; continue; }
                r.slow = 1;
                return next_buff(state);
                p = 63; continue;
                }
                62 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 35)) { p = 64; continue; }
                r.silence = 1;
                return next_buff(state);
                p = 65; continue;
                }
                64 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 160)) { p = 66; continue; }
                r.dazed = 1;
                return next_buff(state);
                p = 67; continue;
                }
                66 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 46)) { p = 68; continue; }
                r.chilled = 1;
                return next_buff(state);
                p = 69; continue;
                }
                68 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 47)) { p = 70; continue; }
                r.frozen = 1;
                return next_buff(state);
                p = 71; continue;
                }
                70 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 156)) { p = 72; continue; }
                r.stoned = 1;
                return next_buff(state);
                p = 73; continue;
                }
                72 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 69)) { p = 74; continue; }
                r.ichor = 1;
                r.stat_defense -= 15;
                return next_buff(state);
                p = 75; continue;
                }
                74 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 36)) { p = 76; continue; }
                r.broken_armor = 1;
                return next_buff(state);
                p = 77; continue;
                }
                76 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 48)) { p = 78; continue; }
                r.honey = 1;
                return next_buff(state);
                p = 79; continue;
                }
                78 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 59)) { p = 80; continue; }
                r.shadow_dodge = 1;
                return next_buff(state);
                p = 81; continue;
                }
                80 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 93)) { p = 82; continue; }
                r.ammo_box = 1;
                return next_buff(state);
                p = 83; continue;
                }
                82 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 58)) { p = 84; continue; }
                r.palladium_regen = 1;
                return next_buff(state);
                p = 85; continue;
                }
                84 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 306)) { p = 86; continue; }
                r.has_titanium_storm_buff = 1;
                return next_buff(state);
                p = 87; continue;
                }
                86 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 88)) { p = 88; continue; }
                r.chaos_state = 1;
                return next_buff(state);
                p = 89; continue;
                }
                88 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 398)) { p = 90; continue; }
                r.accelerate_poisons = 1;
                return next_buff(state);
                p = 91; continue;
                }
                90 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 399)) { p = 92; continue; }
                r.blue_lightning = 1;
                return next_buff(state);
                p = 93; continue;
                }
                92 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 400)) { p = 94; continue; }
                r.red_lightning = 1;
                return next_buff(state);
                p = 95; continue;
                }
                94 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 215)) { p = 96; continue; }
                r.stat_defense += 5;
                return next_buff(state);
                p = 97; continue;
                }
                96 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 311)) { p = 98; continue; }
                r.summoner_weapon_speed_bonus += 0.35f32;
                return next_buff(state);
                p = 99; continue;
                }
                98 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 308)) { p = 100; continue; }
                r.summoner_weapon_speed_bonus += 0.25f32;
                return next_buff(state);
                p = 101; continue;
                }
                100 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 314)) { p = 102; continue; }
                r.summoner_weapon_speed_bonus += 0.12f32;
                return next_buff(state);
                p = 103; continue;
                }
                102 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 312)) { p = 104; continue; }
                r.cool_whip_buff = 1;
                return next_buff(state);
                p = 105; continue;
                }
                104 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 365)) { p = 106; continue; }
                r.cob_whip_buff = 1;
                return next_buff(state);
                p = 107; continue;
                }
                106 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 63)) { p = 108; continue; }
                r.move_speed += 1.0f32;
                return next_buff(state);
                p = 109; continue;
                }
                108 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 104)) { p = 110; continue; }
                r.pick_speed -= 0.25f32;
                return next_buff(state);
                p = 111; continue;
                }
                110 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 105)) { p = 112; continue; }
                r.life_magnet = 1;
                return next_buff(state);
                p = 113; continue;
                }
                112 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 106)) { p = 114; continue; }
                r.calmed = 1;
                return next_buff(state);
                p = 115; continue;
                }
                114 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 121)) { p = 116; continue; }
                r.fishing_skill += 15;
                return next_buff(state);
                p = 117; continue;
                }
                116 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 122)) { p = 118; continue; }
                r.sonar_potion = 1;
                return next_buff(state);
                p = 119; continue;
                }
                118 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 123)) { p = 120; continue; }
                r.crate_potion = 1;
                return next_buff(state);
                p = 121; continue;
                }
                120 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 107)) { p = 122; continue; }
                r.tile_speed += 0.25f32;
                r.wall_speed += 0.25f32;
                r.block_range += 1;
                return next_buff(state);
                p = 123; continue;
                }
                122 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 108)) { p = 124; continue; }
                r.kb_buff = 1;
                return next_buff(state);
                p = 125; continue;
                }
                124 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 109)) { p = 126; continue; }
                r.ignore_water = 1;
                r.acc_flipper = 1;
                return next_buff(state);
                p = 127; continue;
                }
                126 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 110)) { p = 128; continue; }
                r.max_minions += 1;
                return next_buff(state);
                p = 129; continue;
                }
                128 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 150)) { p = 130; continue; }
                r.max_minions += 1;
                return next_buff(state);
                p = 131; continue;
                }
                130 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 348)) { p = 132; continue; }
                r.max_turrets += 1;
                return next_buff(state);
                p = 133; continue;
                }
                132 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 366)) { p = 134; continue; }
                r.dead_cells_potion_station = 1;
                return next_buff(state);
                p = 135; continue;
                }
                134 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 111)) { p = 136; continue; }
                r.danger_sense = 1;
                return next_buff(state);
                p = 137; continue;
                }
                136 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 112)) { p = 138; continue; }
                r.ammo_potion = 1;
                return next_buff(state);
                p = 139; continue;
                }
                138 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 113)) { p = 140; continue; }
                r.life_force = 1;
                r.stat_life_max2 += (((r.stat_life_max / 5) / 20) * 20);
                return next_buff(state);
                p = 141; continue;
                }
                140 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 114)) { p = 142; continue; }
                r.endurance += 0.1f32;
                return next_buff(state);
                p = 143; continue;
                }
                142 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 115)) { p = 144; continue; }
                r.melee_crit += 10;
                r.ranged_crit += 10;
                r.magic_crit += 10;
                return next_buff(state);
                p = 145; continue;
                }
                144 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 116)) { p = 146; continue; }
                return Err(PLAYER_ERR_NOT_ADMITTED); // STOP pristine 10299: parse: statement at line 10313: 'nPC'
                p = 147; continue;
                }
                146 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 117)) { p = 148; continue; }
                r.melee_damage += 0.1f32;
                r.ranged_damage += 0.1f32;
                r.magic_damage += 0.1f32;
                r.minion_damage += 0.1f32;
                return next_buff(state);
                p = 149; continue;
                }
                148 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 119)) { p = 150; continue; }
                r.love_struck = 1;
                return next_buff(state);
                p = 151; continue;
                }
                150 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 120)) { p = 152; continue; }
                return Err(PLAYER_ERR_NOT_ADMITTED); // STOP pristine 10363: assignment target talkNPC
                p = 153; continue;
                }
                152 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 124)) { p = 154; continue; }
                r.resist_cold = 1;
                return next_buff(state);
                p = 155; continue;
                }
                154 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 257)) { p = 156; continue; }
                if (ctx.input.my_player == r.who_am_i) {
                    if (buff_time_checked(r, state.locals[0])? > 36000) {
                        r.luck_potion = ((3) as u8);
                    } else {
                        if (buff_time_checked(r, state.locals[0])? > 18000) {
                            r.luck_potion = ((2) as u8);
                        } else {
                            r.luck_potion = ((1) as u8);
                        }
                    }
                }
                return next_buff(state);
                p = 157; continue;
                }
                156 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 165)) { p = 158; continue; }
                r.life_regen += 6;
                r.stat_defense += 8;
                r.dryad_ward = 1;
                if (r.thorns < 1f32) {
                    r.thorns += 0.5f32;
                }
                return next_buff(state);
                p = 159; continue;
                }
                158 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 144)) { p = 160; continue; }
                r.electrified = 1;
                let t10: i32 = (((r.center().0) as i32) / 16);
                let t11: i32 = (((r.center().1) as i32) / 16);
                let t12: f32 = 0.3f32;
                let t13: f32 = 0.8f32;
                let t14: f32 = 1.1f32;
                let t15 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t10).int(t11).float(t12).float(t13).float(t14).build()?;
                return yield_at(state, 162, t15);
                }
                162 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 161; continue;
                }
                160 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 94)) { p = 163; continue; }
                let t16 = OutWriter::call(PLAYER_CALL_GET_DEBUG_MANA_POTION_DELAY).build()?;
                return yield_at(state, 165, t16);
                }
                165 => {
                let r = &mut state.record;
                let gh = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                let mut l___getter_debug_options_mana_potion_delay: bool = gh.ints[0] != 0;
                if l___getter_debug_options_mana_potion_delay {
                    r.mana_potion_delay = buff_time_checked(r, state.locals[0])?;
                }
                let mut l_num5: f32 = 0.25f32;
                r.mana_sick = 1;
                r.mana_sick_reduction = (l_num5 * (((buff_time_checked(r, state.locals[0])?) as f32) / ((state.statics.mana_sick_time) as f32)));
                return next_buff(state);
                p = 164; continue;
                }
                163 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 396)) { p = 166; continue; }
                let mut l_num6: f32 = r.latest_mana_potion_damage_bonus;
                if (r.latest_mana_potion_duration == 0f32) {
                    r.latest_mana_potion_duration = 1f32;
                }
                let mut l_num7: f32 = (((buff_time_checked(r, state.locals[0])?) as f32) / r.latest_mana_potion_duration);
                if (0f32 == 0f32) {
                    l_num6 *= l_num7;
                }
                r.mana_heat += l_num6;
                return next_buff(state);
                p = 167; continue;
                }
                166 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 95) && (buff_type_checked(r, state.locals[0])? <= 97))) { p = 168; continue; }
                set_buff_time(r, state.locals[0], 5)?;
                state.locals[5] = (((((1 + buff_type_checked(r, state.locals[0])?) - 95)) as u8) as i32);
                if !(((r.beetle_orbs > 0) && (r.beetle_orbs != state.locals[5]))) { p = 170; continue; }
                if !((r.beetle_orbs > state.locals[5])) { p = 171; continue; }
                let t17: i32 = state.locals[0];
                let t18 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t17).build()?;
                return yield_at(state, 173, t18);
                }
                173 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 172; continue;
                }
                171 => {
                let r = &mut state.record;
                state.locals[1] = 0;
                p = 174; continue;
                }
                174 => {
                let r = &mut state.record;
                if !((state.locals[1] < PLAYER_BUFF_SLOTS as i32)) { p = 175; continue; }
                if !(((buff_type_checked(r, state.locals[1])? >= 95) && (buff_type_checked(r, state.locals[1])? <= ((95 + state.locals[5]) - 1)))) { p = 177; continue; }
                let t19: i32 = state.locals[1];
                let t20 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t19).build()?;
                return yield_at(state, 178, t20);
                }
                178 => {
                let r = &mut state.record;
                state.locals[1] -= 1;
                p = 177; continue;
                }
                177 => {
                let r = &mut state.record;
                p = 176; continue;
                }
                176 => {
                let r = &mut state.record;
                state.locals[1] += 1;
                p = 174; continue;
                }
                175 => {
                let r = &mut state.record;
                p = 172; continue;
                }
                172 => {
                let r = &mut state.record;
                p = 170; continue;
                }
                170 => {
                let r = &mut state.record;
                r.beetle_orbs = state.locals[5];
                if !(!((r.beetle_defense != 0))) { p = 179; continue; }
                r.beetle_orbs = 0;
                let t21: i32 = state.locals[0];
                let t22 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t21).build()?;
                return yield_at(state, 181, t22);
                }
                181 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 180; continue;
                }
                179 => {
                let r = &mut state.record;
                r.beetle_buff = 1;
                p = 180; continue;
                }
                180 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 169; continue;
                }
                168 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 170) && (buff_type_checked(r, state.locals[0])? <= 172))) { p = 182; continue; }
                set_buff_time(r, state.locals[0], 5)?;
                state.locals[6] = (((((1 + buff_type_checked(r, state.locals[0])?) - 170)) as u8) as i32);
                if !(((r.solar_shields > 0) && (r.solar_shields != state.locals[6]))) { p = 184; continue; }
                if !((r.solar_shields > state.locals[6])) { p = 185; continue; }
                let t23: i32 = state.locals[0];
                let t24 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t23).build()?;
                return yield_at(state, 187, t24);
                }
                187 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 186; continue;
                }
                185 => {
                let r = &mut state.record;
                state.locals[2] = 0;
                p = 188; continue;
                }
                188 => {
                let r = &mut state.record;
                if !((state.locals[2] < PLAYER_BUFF_SLOTS as i32)) { p = 189; continue; }
                if !(((buff_type_checked(r, state.locals[2])? >= 170) && (buff_type_checked(r, state.locals[2])? <= ((170 + state.locals[6]) - 1)))) { p = 191; continue; }
                let t25: i32 = state.locals[2];
                let t26 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t25).build()?;
                return yield_at(state, 192, t26);
                }
                192 => {
                let r = &mut state.record;
                state.locals[2] -= 1;
                p = 191; continue;
                }
                191 => {
                let r = &mut state.record;
                p = 190; continue;
                }
                190 => {
                let r = &mut state.record;
                state.locals[2] += 1;
                p = 188; continue;
                }
                189 => {
                let r = &mut state.record;
                p = 186; continue;
                }
                186 => {
                let r = &mut state.record;
                p = 184; continue;
                }
                184 => {
                let r = &mut state.record;
                r.solar_shields = state.locals[6];
                if !(!((r.set_solar != 0))) { p = 193; continue; }
                r.solar_shields = 0;
                let t27: i32 = state.locals[0];
                let t28 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t27).build()?;
                return yield_at(state, 194, t28);
                }
                194 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 193; continue;
                }
                193 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 183; continue;
                }
                182 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 98) && (buff_type_checked(r, state.locals[0])? <= 100))) { p = 195; continue; }
                state.locals[7] = (((((1 + buff_type_checked(r, state.locals[0])?) - 98)) as u8) as i32);
                if !(((r.beetle_orbs > 0) && (r.beetle_orbs != state.locals[7]))) { p = 197; continue; }
                if !((r.beetle_orbs > state.locals[7])) { p = 198; continue; }
                let t29: i32 = state.locals[0];
                let t30 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t29).build()?;
                return yield_at(state, 200, t30);
                }
                200 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 199; continue;
                }
                198 => {
                let r = &mut state.record;
                state.locals[3] = 0;
                p = 201; continue;
                }
                201 => {
                let r = &mut state.record;
                if !((state.locals[3] < PLAYER_BUFF_SLOTS as i32)) { p = 202; continue; }
                if !(((buff_type_checked(r, state.locals[3])? >= 98) && (buff_type_checked(r, state.locals[3])? <= ((98 + state.locals[7]) - 1)))) { p = 204; continue; }
                let t31: i32 = state.locals[3];
                let t32 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t31).build()?;
                return yield_at(state, 205, t32);
                }
                205 => {
                let r = &mut state.record;
                state.locals[3] -= 1;
                p = 204; continue;
                }
                204 => {
                let r = &mut state.record;
                p = 203; continue;
                }
                203 => {
                let r = &mut state.record;
                state.locals[3] += 1;
                p = 201; continue;
                }
                202 => {
                let r = &mut state.record;
                p = 199; continue;
                }
                199 => {
                let r = &mut state.record;
                p = 197; continue;
                }
                197 => {
                let r = &mut state.record;
                r.beetle_orbs = state.locals[7];
                r.melee_damage += (0.1f32 * ((r.beetle_orbs) as f32));
                r.melee_speed += (0.1f32 * ((r.beetle_orbs) as f32));
                if !(!((r.beetle_offense != 0))) { p = 206; continue; }
                r.beetle_orbs = 0;
                let t33: i32 = state.locals[0];
                let t34 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t33).build()?;
                return yield_at(state, 208, t34);
                }
                208 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 207; continue;
                }
                206 => {
                let r = &mut state.record;
                r.beetle_buff = 1;
                p = 207; continue;
                }
                207 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 196; continue;
                }
                195 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 176) && (buff_type_checked(r, state.locals[0])? <= 178))) { p = 209; continue; }
                let nv = nebula_buffs(r, 176, state.locals[0])?;
                r.nebula_level_mana = nv;
                return next_buff(state);
                p = 210; continue;
                }
                209 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 173) && (buff_type_checked(r, state.locals[0])? <= 175))) { p = 211; continue; }
                let nv = nebula_buffs(r, 173, state.locals[0])?;
                r.nebula_level_life = nv;
                r.life_regen += (6 * r.nebula_level_life);
                return next_buff(state);
                p = 212; continue;
                }
                211 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 179) && (buff_type_checked(r, state.locals[0])? <= 181))) { p = 213; continue; }
                let nv = nebula_buffs(r, 179, state.locals[0])?;
                r.nebula_level_damage = nv;
                let mut l_num12: f32 = (0.15f32 * ((r.nebula_level_damage) as f32));
                r.melee_damage += l_num12;
                r.ranged_damage += l_num12;
                r.magic_damage += l_num12;
                r.minion_damage += l_num12;
                return next_buff(state);
                p = 214; continue;
                }
                213 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 62)) { p = 215; continue; }
                if !((((r.stat_life) as f64) <= (((r.stat_life_max2) as f64) * 0.5))) { p = 217; continue; }
                let t35: i32 = (((r.center().0 / 16f32)) as i32);
                let t36: i32 = (((r.center().1 / 16f32)) as i32);
                let t37: f32 = 0.1f32;
                let t38: f32 = 0.2f32;
                let t39: f32 = 0.45f32;
                let t40 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t35).int(t36).float(t37).float(t38).float(t39).build()?;
                return yield_at(state, 219, t40);
                }
                219 => {
                let r = &mut state.record;
                r.ice_barrier = 1;
                r.endurance += 0.25f32;
                r.ice_barrier_frame_counter = ((r.ice_barrier_frame_counter as i32 + 1) as u8);
                if ((r.ice_barrier_frame_counter as i32) > 2) {
                    r.ice_barrier_frame_counter = ((0) as u8);
                    r.ice_barrier_frame = ((r.ice_barrier_frame as i32 + 1) as u8);
                    if ((r.ice_barrier_frame as i32) >= 12) {
                        r.ice_barrier_frame = ((0) as u8);
                    }
                }
                p = 218; continue;
                }
                217 => {
                let r = &mut state.record;
                let t41: i32 = state.locals[0];
                let t42 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t41).build()?;
                return yield_at(state, 220, t42);
                }
                220 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 218; continue;
                }
                218 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 216; continue;
                }
                215 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 49)) { p = 221; continue; }
                state.locals[4] = 191;
                p = 223; continue;
                }
                223 => {
                let r = &mut state.record;
                if !((state.locals[4] <= 194)) { p = 224; continue; }
                if (({ r.owned_projectile_counts })[(state.locals[4]) as usize] > 0) {
                    r.pygmy = 1;
                }
                p = 225; continue;
                }
                225 => {
                let r = &mut state.record;
                state.locals[4] += 1;
                p = 223; continue;
                }
                224 => {
                let r = &mut state.record;
                if !(!((r.pygmy != 0))) { p = 226; continue; }
                let t43: i32 = state.locals[0];
                let t44 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t43).build()?;
                return yield_at(state, 228, t44);
                }
                228 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 227; continue;
                }
                226 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 227; continue;
                }
                227 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 222; continue;
                }
                221 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 83)) { p = 229; continue; }
                if (({ r.owned_projectile_counts })[(317) as usize] > 0) {
                    r.raven = 1;
                }
                if !(!((r.raven != 0))) { p = 231; continue; }
                let t45: i32 = state.locals[0];
                let t46 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t45).build()?;
                return yield_at(state, 233, t46);
                }
                233 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 232; continue;
                }
                231 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 232; continue;
                }
                232 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 230; continue;
                }
                229 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 64)) { p = 234; continue; }
                if (({ r.owned_projectile_counts })[(266) as usize] > 0) {
                    r.slime = 1;
                }
                if !(!((r.slime != 0))) { p = 236; continue; }
                let t47: i32 = state.locals[0];
                let t48 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t47).build()?;
                return yield_at(state, 238, t48);
                }
                238 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 237; continue;
                }
                236 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 237; continue;
                }
                237 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 235; continue;
                }
                234 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 125)) { p = 239; continue; }
                if (({ r.owned_projectile_counts })[(373) as usize] > 0) {
                    r.hornet_minion = 1;
                }
                if !(!((r.hornet_minion != 0))) { p = 241; continue; }
                let t49: i32 = state.locals[0];
                let t50 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t49).build()?;
                return yield_at(state, 243, t50);
                }
                243 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 242; continue;
                }
                241 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 242; continue;
                }
                242 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 240; continue;
                }
                239 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 126)) { p = 244; continue; }
                if (({ r.owned_projectile_counts })[(375) as usize] > 0) {
                    r.imp_minion = 1;
                }
                if !(!((r.imp_minion != 0))) { p = 246; continue; }
                let t51: i32 = state.locals[0];
                let t52 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t51).build()?;
                return yield_at(state, 248, t52);
                }
                248 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 247; continue;
                }
                246 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 247; continue;
                }
                247 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 245; continue;
                }
                244 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 133)) { p = 249; continue; }
                if (((({ r.owned_projectile_counts })[(390) as usize] > 0) || (({ r.owned_projectile_counts })[(391) as usize] > 0)) || (({ r.owned_projectile_counts })[(392) as usize] > 0)) {
                    r.spider_minion = 1;
                }
                if !(!((r.spider_minion != 0))) { p = 251; continue; }
                let t53: i32 = state.locals[0];
                let t54 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t53).build()?;
                return yield_at(state, 253, t54);
                }
                253 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 252; continue;
                }
                251 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 252; continue;
                }
                252 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 250; continue;
                }
                249 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 134)) { p = 254; continue; }
                if ((({ r.owned_projectile_counts })[(387) as usize] > 0) || (({ r.owned_projectile_counts })[(388) as usize] > 0)) {
                    r.twins_minion = 1;
                }
                if !(!((r.twins_minion != 0))) { p = 256; continue; }
                let t55: i32 = state.locals[0];
                let t56 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t55).build()?;
                return yield_at(state, 258, t56);
                }
                258 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 257; continue;
                }
                256 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 257; continue;
                }
                257 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 255; continue;
                }
                254 => {
                let r = &mut state.record;
                return segment_next(state, SEGMENT_B);
                p = 255; continue;
                }
                255 => {
                let r = &mut state.record;
                p = 250; continue;
                }
                250 => {
                let r = &mut state.record;
                p = 245; continue;
                }
                245 => {
                let r = &mut state.record;
                p = 240; continue;
                }
                240 => {
                let r = &mut state.record;
                p = 235; continue;
                }
                235 => {
                let r = &mut state.record;
                p = 230; continue;
                }
                230 => {
                let r = &mut state.record;
                p = 222; continue;
                }
                222 => {
                let r = &mut state.record;
                p = 216; continue;
                }
                216 => {
                let r = &mut state.record;
                p = 214; continue;
                }
                214 => {
                let r = &mut state.record;
                p = 212; continue;
                }
                212 => {
                let r = &mut state.record;
                p = 210; continue;
                }
                210 => {
                let r = &mut state.record;
                p = 196; continue;
                }
                196 => {
                let r = &mut state.record;
                p = 183; continue;
                }
                183 => {
                let r = &mut state.record;
                p = 169; continue;
                }
                169 => {
                let r = &mut state.record;
                p = 167; continue;
                }
                167 => {
                let r = &mut state.record;
                p = 164; continue;
                }
                164 => {
                let r = &mut state.record;
                p = 161; continue;
                }
                161 => {
                let r = &mut state.record;
                p = 159; continue;
                }
                159 => {
                let r = &mut state.record;
                p = 157; continue;
                }
                157 => {
                let r = &mut state.record;
                p = 155; continue;
                }
                155 => {
                let r = &mut state.record;
                p = 153; continue;
                }
                153 => {
                let r = &mut state.record;
                p = 151; continue;
                }
                151 => {
                let r = &mut state.record;
                p = 149; continue;
                }
                149 => {
                let r = &mut state.record;
                p = 147; continue;
                }
                147 => {
                let r = &mut state.record;
                p = 145; continue;
                }
                145 => {
                let r = &mut state.record;
                p = 143; continue;
                }
                143 => {
                let r = &mut state.record;
                p = 141; continue;
                }
                141 => {
                let r = &mut state.record;
                p = 139; continue;
                }
                139 => {
                let r = &mut state.record;
                p = 137; continue;
                }
                137 => {
                let r = &mut state.record;
                p = 135; continue;
                }
                135 => {
                let r = &mut state.record;
                p = 133; continue;
                }
                133 => {
                let r = &mut state.record;
                p = 131; continue;
                }
                131 => {
                let r = &mut state.record;
                p = 129; continue;
                }
                129 => {
                let r = &mut state.record;
                p = 127; continue;
                }
                127 => {
                let r = &mut state.record;
                p = 125; continue;
                }
                125 => {
                let r = &mut state.record;
                p = 123; continue;
                }
                123 => {
                let r = &mut state.record;
                p = 121; continue;
                }
                121 => {
                let r = &mut state.record;
                p = 119; continue;
                }
                119 => {
                let r = &mut state.record;
                p = 117; continue;
                }
                117 => {
                let r = &mut state.record;
                p = 115; continue;
                }
                115 => {
                let r = &mut state.record;
                p = 113; continue;
                }
                113 => {
                let r = &mut state.record;
                p = 111; continue;
                }
                111 => {
                let r = &mut state.record;
                p = 109; continue;
                }
                109 => {
                let r = &mut state.record;
                p = 107; continue;
                }
                107 => {
                let r = &mut state.record;
                p = 105; continue;
                }
                105 => {
                let r = &mut state.record;
                p = 103; continue;
                }
                103 => {
                let r = &mut state.record;
                p = 101; continue;
                }
                101 => {
                let r = &mut state.record;
                p = 99; continue;
                }
                99 => {
                let r = &mut state.record;
                p = 97; continue;
                }
                97 => {
                let r = &mut state.record;
                p = 95; continue;
                }
                95 => {
                let r = &mut state.record;
                p = 93; continue;
                }
                93 => {
                let r = &mut state.record;
                p = 91; continue;
                }
                91 => {
                let r = &mut state.record;
                p = 89; continue;
                }
                89 => {
                let r = &mut state.record;
                p = 87; continue;
                }
                87 => {
                let r = &mut state.record;
                p = 85; continue;
                }
                85 => {
                let r = &mut state.record;
                p = 83; continue;
                }
                83 => {
                let r = &mut state.record;
                p = 81; continue;
                }
                81 => {
                let r = &mut state.record;
                p = 79; continue;
                }
                79 => {
                let r = &mut state.record;
                p = 77; continue;
                }
                77 => {
                let r = &mut state.record;
                p = 75; continue;
                }
                75 => {
                let r = &mut state.record;
                p = 73; continue;
                }
                73 => {
                let r = &mut state.record;
                p = 71; continue;
                }
                71 => {
                let r = &mut state.record;
                p = 69; continue;
                }
                69 => {
                let r = &mut state.record;
                p = 67; continue;
                }
                67 => {
                let r = &mut state.record;
                p = 65; continue;
                }
                65 => {
                let r = &mut state.record;
                p = 63; continue;
                }
                63 => {
                let r = &mut state.record;
                p = 61; continue;
                }
                61 => {
                let r = &mut state.record;
                p = 59; continue;
                }
                59 => {
                let r = &mut state.record;
                p = 57; continue;
                }
                57 => {
                let r = &mut state.record;
                p = 55; continue;
                }
                55 => {
                let r = &mut state.record;
                p = 53; continue;
                }
                53 => {
                let r = &mut state.record;
                p = 51; continue;
                }
                51 => {
                let r = &mut state.record;
                p = 49; continue;
                }
                49 => {
                let r = &mut state.record;
                p = 47; continue;
                }
                47 => {
                let r = &mut state.record;
                p = 45; continue;
                }
                45 => {
                let r = &mut state.record;
                p = 42; continue;
                }
                42 => {
                let r = &mut state.record;
                p = 40; continue;
                }
                40 => {
                let r = &mut state.record;
                p = 38; continue;
                }
                38 => {
                let r = &mut state.record;
                p = 36; continue;
                }
                36 => {
                let r = &mut state.record;
                p = 34; continue;
                }
                34 => {
                let r = &mut state.record;
                p = 31; continue;
                }
                31 => {
                let r = &mut state.record;
                p = 29; continue;
                }
                29 => {
                let r = &mut state.record;
                p = 27; continue;
                }
                27 => {
                let r = &mut state.record;
                p = 25; continue;
                }
                25 => {
                let r = &mut state.record;
                p = 23; continue;
                }
                23 => {
                let r = &mut state.record;
                p = 21; continue;
                }
                21 => {
                let r = &mut state.record;
                p = 19; continue;
                }
                19 => {
                let r = &mut state.record;
                p = 17; continue;
                }
                17 => {
                let r = &mut state.record;
                p = 15; continue;
                }
                15 => {
                let r = &mut state.record;
                p = 13; continue;
                }
                13 => {
                let r = &mut state.record;
                p = 11; continue;
                }
                11 => {
                let r = &mut state.record;
                p = 8; continue;
                }
                8 => {
                let r = &mut state.record;
                p = 6; continue;
                }
                6 => {
                let r = &mut state.record;
                return segment_next(state, SEGMENT_B);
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

    /// Runs this unit from `state` (phase 0) while it hands over inside segment A; returns the outcome and every CALL as
    /// (id, ints[1], ints[2]). The outcome is the command that leaves segment A (a phase outside 0..=999) or an error.
    fn drive(state: &mut PlayerState, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> (Result<PlayerCommand, i32>, Vec<(i32, i32, i32)>) {
        let mut calls = Vec::new();
        for _ in 0..512 {
            let host = PlayerHostResult::default();
            match buffs_segment(state, Some(&host), ctx, rng) {
                Ok(c) if { c.kind } == CALL_KIND => {
                    calls.push(({ c.ints }[0], { c.ints }[1], { c.ints }[2]));
                }
                Ok(c) if { c.kind } == buffs::SEGMENT_NEXT && state.phase <= 999 => {}
                other => return (other, calls),
            }
        }
        panic!("segment A did not leave within 512 steps");
    }

    fn fresh() -> PlayerState {
        install_test_table();
        let mut state = PlayerState { version: PLAYER_STATE_VERSION, phase: 0, ..PlayerState::default() };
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
    fn no_buffs_leaves_the_loop_for_segment_b_after_the_j_loop_head() {
        // With j = 0 and no buff in slot 0, the continue test skips to the next buff; the loop ends at maxBuffs.
        let mut state = fresh();
        let (c, calls) = run(&mut state);
        assert!(calls.is_empty());
        // Every empty slot is skipped, so the loop ends in the epilogue (AFTER_LOOP), not in segment B.
        assert_eq!({ c.unwrap().kind }, buffs::SEGMENT_NEXT);
        assert_eq!({ state.phase }, buffs::AFTER_LOOP);
    }

    #[test]
    fn soul_drain_calls_add_buff_first_then_the_loop_starts() {
        let mut state = fresh();
        state.record.soul_drain = 1;
        state.record.who_am_i = 0;
        let (_, calls) = run(&mut state);
        assert_eq!(calls.first().copied(), Some((PLAYER_CALL_ADD_BUFF, 151, 2)));
    }

    #[test]
    fn matched_lava_branch_writes_its_fields_and_hands_over_to_the_tail() {
        let mut state = fresh();
        buffs::set_buff_type(&mut state.record, 0, 1).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (c, calls) = run(&mut state);
        assert!(calls.is_empty());
        assert_eq!({ c.unwrap().kind }, buffs::SEGMENT_NEXT);
        // A matched branch ends the iteration (j++); the rest of the buffs are empty, so the loop ends at AFTER_LOOP.
        assert_eq!({ state.phase }, buffs::AFTER_LOOP);
        assert_eq!({ state.locals }[0], 44);
        assert_eq!({ state.record.lava_immune }, 1);
        assert_eq!({ state.record.fire_walk }, 1);
        assert!(state.record.buff_immune_bit(24));
        // The time decrements (TimeLeftDoesNotDecrease is not set for buff 1 in the test table).
        assert_eq!(buffs::buff_time_checked(&state.record, 0).unwrap(), 4);
    }

    #[test]
    fn unmatched_buff_hands_over_to_segment_b() {
        let mut state = fresh();
        buffs::set_buff_type(&mut state.record, 0, 350).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (c, _) = run(&mut state);
        assert_eq!({ c.unwrap().kind }, buffs::SEGMENT_NEXT);
        assert_eq!({ state.phase }, SEGMENT_B);
    }

    #[test]
    fn inferno_branch_declines_at_its_entry_before_any_call() {
        // Buff 116 (pristine 10299) needs NPC and player objects the port does not read: a stop at the branch entry.
        let mut state = fresh();
        buffs::set_buff_type(&mut state.record, 0, 116).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (c, calls) = run(&mut state);
        assert_eq!(c.unwrap_err(), PLAYER_ERR_NOT_ADMITTED);
        assert!(calls.is_empty());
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
    fn buff7_reads_debug_mana_v2_as_a_getter_and_adds_its_magic_damage() {
        // Pristine 10055-10062: `if (DebugOptions.ManaV2) num2 = 0.2f;` then magicDamage += num2. CALL 616 is the getter.
        let mut state = fresh();
        buffs::set_buff_type(&mut state.record, 0, 7).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (c, calls) = run_with(&mut state, &|id| answer_int(if id == 0 { 1 } else { 1 }));
        assert_eq!(calls.iter().map(|x| x.0).collect::<Vec<_>>(), vec![PLAYER_CALL_GET_DEBUG_MANA_V2]);
        assert!(c.is_ok());
        assert!(({ state.record.magic_damage } - 0.2f32).abs() < 1e-6);
        // The matched branch ends the iteration: back at the loop head with j = 1.
        assert_eq!({ state.phase }, buffs::LOOP_HEAD);
        assert_eq!({ state.locals }[0], 1);
    }

    #[test]
    fn buff94_reads_debug_mana_potion_delay_as_a_getter() {
        // Pristine 10405-10413: `if (DebugOptions.ManaPotionDelay) manaPotionDelay = buffTime[j];` (CALL 617 is the getter).
        let mut state = fresh();
        state.statics.mana_sick_time = 100;
        buffs::set_buff_type(&mut state.record, 0, 94).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 7).unwrap();
        let (_, calls) = run_with(&mut state, &|_| answer_int(1));
        assert_eq!(calls.first().map(|x| x.0), Some(PLAYER_CALL_GET_DEBUG_MANA_POTION_DELAY));
        // buffTime[j] is 7 and the continue test's buffTime-- runs first (pristine 10366-10368 order): 6.
        assert_eq!({ state.record.mana_potion_delay }, 6);
    }

    #[test]
    fn buff94_keeps_mana_potion_delay_when_the_getter_is_false() {
        let mut state = fresh();
        state.statics.mana_sick_time = 100;
        buffs::set_buff_type(&mut state.record, 0, 94).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 7).unwrap();
        let (_, calls) = run_with(&mut state, &|_| answer_int(0));
        assert_eq!(calls.first().map(|x| x.0), Some(PLAYER_CALL_GET_DEBUG_MANA_POTION_DELAY));
        assert_eq!({ state.record.mana_potion_delay }, 0);
    }
}
