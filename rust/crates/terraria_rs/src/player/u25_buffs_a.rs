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
                return Err(PLAYER_ERR_NOT_ADMITTED); // STOP pristine 10055: path DebugOptions.ManaV2
                p = 31; continue;
                }
                30 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 8)) { p = 32; continue; }
                r.slow_fall = 1;
                return next_buff(state);
                p = 33; continue;
                }
                32 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 9)) { p = 34; continue; }
                r.find_treasure = 1;
                return next_buff(state);
                p = 35; continue;
                }
                34 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 343)) { p = 36; continue; }
                r.biome_sight = 1;
                return next_buff(state);
                p = 37; continue;
                }
                36 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 10)) { p = 38; continue; }
                r.invis = 1;
                return next_buff(state);
                p = 39; continue;
                }
                38 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 11)) { p = 40; continue; }
                let t3: i32 = ((((r.position_x + (((r.width / 2)) as f32))) as i32) / 16);
                let t4: i32 = ((((r.position_y + (((r.height / 2)) as f32))) as i32) / 16);
                let t5: f32 = 0.8f32;
                let t6: f32 = 0.95f32;
                let t7: f32 = 1f32;
                let t8 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t3).int(t4).float(t5).float(t6).float(t7).build()?;
                return yield_at(state, 42, t8);
                }
                42 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 41; continue;
                }
                40 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 12)) { p = 43; continue; }
                r.night_vision = 1;
                return next_buff(state);
                p = 44; continue;
                }
                43 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 13)) { p = 45; continue; }
                r.enemy_spawns = 1;
                return next_buff(state);
                p = 46; continue;
                }
                45 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 14)) { p = 47; continue; }
                if (r.thorns < 1f32) {
                    r.thorns = 1f32;
                }
                return next_buff(state);
                p = 48; continue;
                }
                47 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 15)) { p = 49; continue; }
                r.water_walk = 1;
                return next_buff(state);
                p = 50; continue;
                }
                49 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 16)) { p = 51; continue; }
                r.archery = 1;
                r.arrow_damage *= 1.1f32;
                return next_buff(state);
                p = 52; continue;
                }
                51 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 17)) { p = 53; continue; }
                r.detect_creature = 1;
                return next_buff(state);
                p = 54; continue;
                }
                53 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 18)) { p = 55; continue; }
                r.grav_control = 1;
                return next_buff(state);
                p = 56; continue;
                }
                55 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 30)) { p = 57; continue; }
                r.bleed = 1;
                return next_buff(state);
                p = 58; continue;
                }
                57 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 31)) { p = 59; continue; }
                r.confused = 1;
                return next_buff(state);
                p = 60; continue;
                }
                59 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 32)) { p = 61; continue; }
                r.slow = 1;
                return next_buff(state);
                p = 62; continue;
                }
                61 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 35)) { p = 63; continue; }
                r.silence = 1;
                return next_buff(state);
                p = 64; continue;
                }
                63 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 160)) { p = 65; continue; }
                r.dazed = 1;
                return next_buff(state);
                p = 66; continue;
                }
                65 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 46)) { p = 67; continue; }
                r.chilled = 1;
                return next_buff(state);
                p = 68; continue;
                }
                67 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 47)) { p = 69; continue; }
                r.frozen = 1;
                return next_buff(state);
                p = 70; continue;
                }
                69 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 156)) { p = 71; continue; }
                r.stoned = 1;
                return next_buff(state);
                p = 72; continue;
                }
                71 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 69)) { p = 73; continue; }
                r.ichor = 1;
                r.stat_defense -= 15;
                return next_buff(state);
                p = 74; continue;
                }
                73 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 36)) { p = 75; continue; }
                r.broken_armor = 1;
                return next_buff(state);
                p = 76; continue;
                }
                75 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 48)) { p = 77; continue; }
                r.honey = 1;
                return next_buff(state);
                p = 78; continue;
                }
                77 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 59)) { p = 79; continue; }
                r.shadow_dodge = 1;
                return next_buff(state);
                p = 80; continue;
                }
                79 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 93)) { p = 81; continue; }
                r.ammo_box = 1;
                return next_buff(state);
                p = 82; continue;
                }
                81 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 58)) { p = 83; continue; }
                r.palladium_regen = 1;
                return next_buff(state);
                p = 84; continue;
                }
                83 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 306)) { p = 85; continue; }
                r.has_titanium_storm_buff = 1;
                return next_buff(state);
                p = 86; continue;
                }
                85 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 88)) { p = 87; continue; }
                r.chaos_state = 1;
                return next_buff(state);
                p = 88; continue;
                }
                87 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 398)) { p = 89; continue; }
                r.accelerate_poisons = 1;
                return next_buff(state);
                p = 90; continue;
                }
                89 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 399)) { p = 91; continue; }
                r.blue_lightning = 1;
                return next_buff(state);
                p = 92; continue;
                }
                91 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 400)) { p = 93; continue; }
                r.red_lightning = 1;
                return next_buff(state);
                p = 94; continue;
                }
                93 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 215)) { p = 95; continue; }
                r.stat_defense += 5;
                return next_buff(state);
                p = 96; continue;
                }
                95 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 311)) { p = 97; continue; }
                r.summoner_weapon_speed_bonus += 0.35f32;
                return next_buff(state);
                p = 98; continue;
                }
                97 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 308)) { p = 99; continue; }
                r.summoner_weapon_speed_bonus += 0.25f32;
                return next_buff(state);
                p = 100; continue;
                }
                99 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 314)) { p = 101; continue; }
                r.summoner_weapon_speed_bonus += 0.12f32;
                return next_buff(state);
                p = 102; continue;
                }
                101 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 312)) { p = 103; continue; }
                r.cool_whip_buff = 1;
                return next_buff(state);
                p = 104; continue;
                }
                103 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 365)) { p = 105; continue; }
                r.cob_whip_buff = 1;
                return next_buff(state);
                p = 106; continue;
                }
                105 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 63)) { p = 107; continue; }
                r.move_speed += 1.0f32;
                return next_buff(state);
                p = 108; continue;
                }
                107 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 104)) { p = 109; continue; }
                r.pick_speed -= 0.25f32;
                return next_buff(state);
                p = 110; continue;
                }
                109 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 105)) { p = 111; continue; }
                r.life_magnet = 1;
                return next_buff(state);
                p = 112; continue;
                }
                111 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 106)) { p = 113; continue; }
                r.calmed = 1;
                return next_buff(state);
                p = 114; continue;
                }
                113 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 121)) { p = 115; continue; }
                r.fishing_skill += 15;
                return next_buff(state);
                p = 116; continue;
                }
                115 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 122)) { p = 117; continue; }
                r.sonar_potion = 1;
                return next_buff(state);
                p = 118; continue;
                }
                117 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 123)) { p = 119; continue; }
                r.crate_potion = 1;
                return next_buff(state);
                p = 120; continue;
                }
                119 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 107)) { p = 121; continue; }
                r.tile_speed += 0.25f32;
                r.wall_speed += 0.25f32;
                r.block_range += 1;
                return next_buff(state);
                p = 122; continue;
                }
                121 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 108)) { p = 123; continue; }
                r.kb_buff = 1;
                return next_buff(state);
                p = 124; continue;
                }
                123 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 109)) { p = 125; continue; }
                r.ignore_water = 1;
                r.acc_flipper = 1;
                return next_buff(state);
                p = 126; continue;
                }
                125 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 110)) { p = 127; continue; }
                r.max_minions += 1;
                return next_buff(state);
                p = 128; continue;
                }
                127 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 150)) { p = 129; continue; }
                r.max_minions += 1;
                return next_buff(state);
                p = 130; continue;
                }
                129 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 348)) { p = 131; continue; }
                r.max_turrets += 1;
                return next_buff(state);
                p = 132; continue;
                }
                131 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 366)) { p = 133; continue; }
                r.dead_cells_potion_station = 1;
                return next_buff(state);
                p = 134; continue;
                }
                133 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 111)) { p = 135; continue; }
                r.danger_sense = 1;
                return next_buff(state);
                p = 136; continue;
                }
                135 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 112)) { p = 137; continue; }
                r.ammo_potion = 1;
                return next_buff(state);
                p = 138; continue;
                }
                137 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 113)) { p = 139; continue; }
                r.life_force = 1;
                r.stat_life_max2 += (((r.stat_life_max / 5) / 20) * 20);
                return next_buff(state);
                p = 140; continue;
                }
                139 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 114)) { p = 141; continue; }
                r.endurance += 0.1f32;
                return next_buff(state);
                p = 142; continue;
                }
                141 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 115)) { p = 143; continue; }
                r.melee_crit += 10;
                r.ranged_crit += 10;
                r.magic_crit += 10;
                return next_buff(state);
                p = 144; continue;
                }
                143 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 116)) { p = 145; continue; }
                return Err(PLAYER_ERR_NOT_ADMITTED); // STOP pristine 10299: parse: statement at line 10313: 'nPC'
                p = 146; continue;
                }
                145 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 117)) { p = 147; continue; }
                r.melee_damage += 0.1f32;
                r.ranged_damage += 0.1f32;
                r.magic_damage += 0.1f32;
                r.minion_damage += 0.1f32;
                return next_buff(state);
                p = 148; continue;
                }
                147 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 119)) { p = 149; continue; }
                r.love_struck = 1;
                return next_buff(state);
                p = 150; continue;
                }
                149 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 120)) { p = 151; continue; }
                return Err(PLAYER_ERR_NOT_ADMITTED); // STOP pristine 10363: assignment target talkNPC
                p = 152; continue;
                }
                151 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 124)) { p = 153; continue; }
                r.resist_cold = 1;
                return next_buff(state);
                p = 154; continue;
                }
                153 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 257)) { p = 155; continue; }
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
                p = 156; continue;
                }
                155 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 165)) { p = 157; continue; }
                r.life_regen += 6;
                r.stat_defense += 8;
                r.dryad_ward = 1;
                if (r.thorns < 1f32) {
                    r.thorns += 0.5f32;
                }
                return next_buff(state);
                p = 158; continue;
                }
                157 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 144)) { p = 159; continue; }
                r.electrified = 1;
                let t9: i32 = (((r.center().0) as i32) / 16);
                let t10: i32 = (((r.center().1) as i32) / 16);
                let t11: f32 = 0.3f32;
                let t12: f32 = 0.8f32;
                let t13: f32 = 1.1f32;
                let t14 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t9).int(t10).float(t11).float(t12).float(t13).build()?;
                return yield_at(state, 161, t14);
                }
                161 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 160; continue;
                }
                159 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 94)) { p = 162; continue; }
                return Err(PLAYER_ERR_NOT_ADMITTED); // STOP pristine 10405: path DebugOptions.ManaPotionDelay
                p = 163; continue;
                }
                162 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 396)) { p = 164; continue; }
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
                p = 165; continue;
                }
                164 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 95) && (buff_type_checked(r, state.locals[0])? <= 97))) { p = 166; continue; }
                set_buff_time(r, state.locals[0], 5)?;
                state.locals[5] = (((((1 + buff_type_checked(r, state.locals[0])?) - 95)) as u8) as i32);
                if !(((r.beetle_orbs > 0) && (r.beetle_orbs != state.locals[5]))) { p = 168; continue; }
                if !((r.beetle_orbs > state.locals[5])) { p = 169; continue; }
                let t15: i32 = state.locals[0];
                let t16 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t15).build()?;
                return yield_at(state, 171, t16);
                }
                171 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 170; continue;
                }
                169 => {
                let r = &mut state.record;
                state.locals[1] = 0;
                p = 172; continue;
                }
                172 => {
                let r = &mut state.record;
                if !((state.locals[1] < PLAYER_BUFF_SLOTS as i32)) { p = 173; continue; }
                if !(((buff_type_checked(r, state.locals[1])? >= 95) && (buff_type_checked(r, state.locals[1])? <= ((95 + state.locals[5]) - 1)))) { p = 175; continue; }
                let t17: i32 = state.locals[1];
                let t18 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t17).build()?;
                return yield_at(state, 176, t18);
                }
                176 => {
                let r = &mut state.record;
                state.locals[1] -= 1;
                p = 175; continue;
                }
                175 => {
                let r = &mut state.record;
                p = 174; continue;
                }
                174 => {
                let r = &mut state.record;
                state.locals[1] += 1;
                p = 172; continue;
                }
                173 => {
                let r = &mut state.record;
                p = 170; continue;
                }
                170 => {
                let r = &mut state.record;
                p = 168; continue;
                }
                168 => {
                let r = &mut state.record;
                r.beetle_orbs = state.locals[5];
                if !(!((r.beetle_defense != 0))) { p = 177; continue; }
                r.beetle_orbs = 0;
                let t19: i32 = state.locals[0];
                let t20 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t19).build()?;
                return yield_at(state, 179, t20);
                }
                179 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 178; continue;
                }
                177 => {
                let r = &mut state.record;
                r.beetle_buff = 1;
                p = 178; continue;
                }
                178 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 167; continue;
                }
                166 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 170) && (buff_type_checked(r, state.locals[0])? <= 172))) { p = 180; continue; }
                set_buff_time(r, state.locals[0], 5)?;
                state.locals[6] = (((((1 + buff_type_checked(r, state.locals[0])?) - 170)) as u8) as i32);
                if !(((r.solar_shields > 0) && (r.solar_shields != state.locals[6]))) { p = 182; continue; }
                if !((r.solar_shields > state.locals[6])) { p = 183; continue; }
                let t21: i32 = state.locals[0];
                let t22 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t21).build()?;
                return yield_at(state, 185, t22);
                }
                185 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 184; continue;
                }
                183 => {
                let r = &mut state.record;
                state.locals[2] = 0;
                p = 186; continue;
                }
                186 => {
                let r = &mut state.record;
                if !((state.locals[2] < PLAYER_BUFF_SLOTS as i32)) { p = 187; continue; }
                if !(((buff_type_checked(r, state.locals[2])? >= 170) && (buff_type_checked(r, state.locals[2])? <= ((170 + state.locals[6]) - 1)))) { p = 189; continue; }
                let t23: i32 = state.locals[2];
                let t24 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t23).build()?;
                return yield_at(state, 190, t24);
                }
                190 => {
                let r = &mut state.record;
                state.locals[2] -= 1;
                p = 189; continue;
                }
                189 => {
                let r = &mut state.record;
                p = 188; continue;
                }
                188 => {
                let r = &mut state.record;
                state.locals[2] += 1;
                p = 186; continue;
                }
                187 => {
                let r = &mut state.record;
                p = 184; continue;
                }
                184 => {
                let r = &mut state.record;
                p = 182; continue;
                }
                182 => {
                let r = &mut state.record;
                r.solar_shields = state.locals[6];
                if !(!((r.set_solar != 0))) { p = 191; continue; }
                r.solar_shields = 0;
                let t25: i32 = state.locals[0];
                let t26 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t25).build()?;
                return yield_at(state, 192, t26);
                }
                192 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 191; continue;
                }
                191 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 181; continue;
                }
                180 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 98) && (buff_type_checked(r, state.locals[0])? <= 100))) { p = 193; continue; }
                state.locals[7] = (((((1 + buff_type_checked(r, state.locals[0])?) - 98)) as u8) as i32);
                if !(((r.beetle_orbs > 0) && (r.beetle_orbs != state.locals[7]))) { p = 195; continue; }
                if !((r.beetle_orbs > state.locals[7])) { p = 196; continue; }
                let t27: i32 = state.locals[0];
                let t28 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t27).build()?;
                return yield_at(state, 198, t28);
                }
                198 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 197; continue;
                }
                196 => {
                let r = &mut state.record;
                state.locals[3] = 0;
                p = 199; continue;
                }
                199 => {
                let r = &mut state.record;
                if !((state.locals[3] < PLAYER_BUFF_SLOTS as i32)) { p = 200; continue; }
                if !(((buff_type_checked(r, state.locals[3])? >= 98) && (buff_type_checked(r, state.locals[3])? <= ((98 + state.locals[7]) - 1)))) { p = 202; continue; }
                let t29: i32 = state.locals[3];
                let t30 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t29).build()?;
                return yield_at(state, 203, t30);
                }
                203 => {
                let r = &mut state.record;
                state.locals[3] -= 1;
                p = 202; continue;
                }
                202 => {
                let r = &mut state.record;
                p = 201; continue;
                }
                201 => {
                let r = &mut state.record;
                state.locals[3] += 1;
                p = 199; continue;
                }
                200 => {
                let r = &mut state.record;
                p = 197; continue;
                }
                197 => {
                let r = &mut state.record;
                p = 195; continue;
                }
                195 => {
                let r = &mut state.record;
                r.beetle_orbs = state.locals[7];
                r.melee_damage += (0.1f32 * ((r.beetle_orbs) as f32));
                r.melee_speed += (0.1f32 * ((r.beetle_orbs) as f32));
                if !(!((r.beetle_offense != 0))) { p = 204; continue; }
                r.beetle_orbs = 0;
                let t31: i32 = state.locals[0];
                let t32 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t31).build()?;
                return yield_at(state, 206, t32);
                }
                206 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 205; continue;
                }
                204 => {
                let r = &mut state.record;
                r.beetle_buff = 1;
                p = 205; continue;
                }
                205 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 194; continue;
                }
                193 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 176) && (buff_type_checked(r, state.locals[0])? <= 178))) { p = 207; continue; }
                let nv = nebula_buffs(r, 176, state.locals[0])?;
                r.nebula_level_mana = nv;
                return next_buff(state);
                p = 208; continue;
                }
                207 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 173) && (buff_type_checked(r, state.locals[0])? <= 175))) { p = 209; continue; }
                let nv = nebula_buffs(r, 173, state.locals[0])?;
                r.nebula_level_life = nv;
                r.life_regen += (6 * r.nebula_level_life);
                return next_buff(state);
                p = 210; continue;
                }
                209 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 179) && (buff_type_checked(r, state.locals[0])? <= 181))) { p = 211; continue; }
                let nv = nebula_buffs(r, 179, state.locals[0])?;
                r.nebula_level_damage = nv;
                let mut l_num12: f32 = (0.15f32 * ((r.nebula_level_damage) as f32));
                r.melee_damage += l_num12;
                r.ranged_damage += l_num12;
                r.magic_damage += l_num12;
                r.minion_damage += l_num12;
                return next_buff(state);
                p = 212; continue;
                }
                211 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 62)) { p = 213; continue; }
                if !((((r.stat_life) as f64) <= (((r.stat_life_max2) as f64) * 0.5))) { p = 215; continue; }
                let t33: i32 = (((r.center().0 / 16f32)) as i32);
                let t34: i32 = (((r.center().1 / 16f32)) as i32);
                let t35: f32 = 0.1f32;
                let t36: f32 = 0.2f32;
                let t37: f32 = 0.45f32;
                let t38 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t33).int(t34).float(t35).float(t36).float(t37).build()?;
                return yield_at(state, 217, t38);
                }
                217 => {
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
                p = 216; continue;
                }
                215 => {
                let r = &mut state.record;
                let t39: i32 = state.locals[0];
                let t40 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t39).build()?;
                return yield_at(state, 218, t40);
                }
                218 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 216; continue;
                }
                216 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 214; continue;
                }
                213 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 49)) { p = 219; continue; }
                state.locals[4] = 191;
                p = 221; continue;
                }
                221 => {
                let r = &mut state.record;
                if !((state.locals[4] <= 194)) { p = 222; continue; }
                if (({ r.owned_projectile_counts })[(state.locals[4]) as usize] > 0) {
                    r.pygmy = 1;
                }
                p = 223; continue;
                }
                223 => {
                let r = &mut state.record;
                state.locals[4] += 1;
                p = 221; continue;
                }
                222 => {
                let r = &mut state.record;
                if !(!((r.pygmy != 0))) { p = 224; continue; }
                let t41: i32 = state.locals[0];
                let t42 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t41).build()?;
                return yield_at(state, 226, t42);
                }
                226 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 225; continue;
                }
                224 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 225; continue;
                }
                225 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 220; continue;
                }
                219 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 83)) { p = 227; continue; }
                if (({ r.owned_projectile_counts })[(317) as usize] > 0) {
                    r.raven = 1;
                }
                if !(!((r.raven != 0))) { p = 229; continue; }
                let t43: i32 = state.locals[0];
                let t44 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t43).build()?;
                return yield_at(state, 231, t44);
                }
                231 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 230; continue;
                }
                229 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 230; continue;
                }
                230 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 228; continue;
                }
                227 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 64)) { p = 232; continue; }
                if (({ r.owned_projectile_counts })[(266) as usize] > 0) {
                    r.slime = 1;
                }
                if !(!((r.slime != 0))) { p = 234; continue; }
                let t45: i32 = state.locals[0];
                let t46 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t45).build()?;
                return yield_at(state, 236, t46);
                }
                236 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 235; continue;
                }
                234 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 235; continue;
                }
                235 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 233; continue;
                }
                232 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 125)) { p = 237; continue; }
                if (({ r.owned_projectile_counts })[(373) as usize] > 0) {
                    r.hornet_minion = 1;
                }
                if !(!((r.hornet_minion != 0))) { p = 239; continue; }
                let t47: i32 = state.locals[0];
                let t48 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t47).build()?;
                return yield_at(state, 241, t48);
                }
                241 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 240; continue;
                }
                239 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 240; continue;
                }
                240 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 238; continue;
                }
                237 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 126)) { p = 242; continue; }
                if (({ r.owned_projectile_counts })[(375) as usize] > 0) {
                    r.imp_minion = 1;
                }
                if !(!((r.imp_minion != 0))) { p = 244; continue; }
                let t49: i32 = state.locals[0];
                let t50 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t49).build()?;
                return yield_at(state, 246, t50);
                }
                246 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 245; continue;
                }
                244 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 245; continue;
                }
                245 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 243; continue;
                }
                242 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 133)) { p = 247; continue; }
                if (((({ r.owned_projectile_counts })[(390) as usize] > 0) || (({ r.owned_projectile_counts })[(391) as usize] > 0)) || (({ r.owned_projectile_counts })[(392) as usize] > 0)) {
                    r.spider_minion = 1;
                }
                if !(!((r.spider_minion != 0))) { p = 249; continue; }
                let t51: i32 = state.locals[0];
                let t52 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t51).build()?;
                return yield_at(state, 251, t52);
                }
                251 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 250; continue;
                }
                249 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 250; continue;
                }
                250 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 248; continue;
                }
                247 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 134)) { p = 252; continue; }
                if ((({ r.owned_projectile_counts })[(387) as usize] > 0) || (({ r.owned_projectile_counts })[(388) as usize] > 0)) {
                    r.twins_minion = 1;
                }
                if !(!((r.twins_minion != 0))) { p = 254; continue; }
                let t53: i32 = state.locals[0];
                let t54 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t53).build()?;
                return yield_at(state, 256, t54);
                }
                256 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 255; continue;
                }
                254 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 255; continue;
                }
                255 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 253; continue;
                }
                252 => {
                let r = &mut state.record;
                return segment_next(state, SEGMENT_B);
                p = 253; continue;
                }
                253 => {
                let r = &mut state.record;
                p = 248; continue;
                }
                248 => {
                let r = &mut state.record;
                p = 243; continue;
                }
                243 => {
                let r = &mut state.record;
                p = 238; continue;
                }
                238 => {
                let r = &mut state.record;
                p = 233; continue;
                }
                233 => {
                let r = &mut state.record;
                p = 228; continue;
                }
                228 => {
                let r = &mut state.record;
                p = 220; continue;
                }
                220 => {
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
                p = 208; continue;
                }
                208 => {
                let r = &mut state.record;
                p = 194; continue;
                }
                194 => {
                let r = &mut state.record;
                p = 181; continue;
                }
                181 => {
                let r = &mut state.record;
                p = 167; continue;
                }
                167 => {
                let r = &mut state.record;
                p = 165; continue;
                }
                165 => {
                let r = &mut state.record;
                p = 163; continue;
                }
                163 => {
                let r = &mut state.record;
                p = 160; continue;
                }
                160 => {
                let r = &mut state.record;
                p = 158; continue;
                }
                158 => {
                let r = &mut state.record;
                p = 156; continue;
                }
                156 => {
                let r = &mut state.record;
                p = 154; continue;
                }
                154 => {
                let r = &mut state.record;
                p = 152; continue;
                }
                152 => {
                let r = &mut state.record;
                p = 150; continue;
                }
                150 => {
                let r = &mut state.record;
                p = 148; continue;
                }
                148 => {
                let r = &mut state.record;
                p = 146; continue;
                }
                146 => {
                let r = &mut state.record;
                p = 144; continue;
                }
                144 => {
                let r = &mut state.record;
                p = 142; continue;
                }
                142 => {
                let r = &mut state.record;
                p = 140; continue;
                }
                140 => {
                let r = &mut state.record;
                p = 138; continue;
                }
                138 => {
                let r = &mut state.record;
                p = 136; continue;
                }
                136 => {
                let r = &mut state.record;
                p = 134; continue;
                }
                134 => {
                let r = &mut state.record;
                p = 132; continue;
                }
                132 => {
                let r = &mut state.record;
                p = 130; continue;
                }
                130 => {
                let r = &mut state.record;
                p = 128; continue;
                }
                128 => {
                let r = &mut state.record;
                p = 126; continue;
                }
                126 => {
                let r = &mut state.record;
                p = 124; continue;
                }
                124 => {
                let r = &mut state.record;
                p = 122; continue;
                }
                122 => {
                let r = &mut state.record;
                p = 120; continue;
                }
                120 => {
                let r = &mut state.record;
                p = 118; continue;
                }
                118 => {
                let r = &mut state.record;
                p = 116; continue;
                }
                116 => {
                let r = &mut state.record;
                p = 114; continue;
                }
                114 => {
                let r = &mut state.record;
                p = 112; continue;
                }
                112 => {
                let r = &mut state.record;
                p = 110; continue;
                }
                110 => {
                let r = &mut state.record;
                p = 108; continue;
                }
                108 => {
                let r = &mut state.record;
                p = 106; continue;
                }
                106 => {
                let r = &mut state.record;
                p = 104; continue;
                }
                104 => {
                let r = &mut state.record;
                p = 102; continue;
                }
                102 => {
                let r = &mut state.record;
                p = 100; continue;
                }
                100 => {
                let r = &mut state.record;
                p = 98; continue;
                }
                98 => {
                let r = &mut state.record;
                p = 96; continue;
                }
                96 => {
                let r = &mut state.record;
                p = 94; continue;
                }
                94 => {
                let r = &mut state.record;
                p = 92; continue;
                }
                92 => {
                let r = &mut state.record;
                p = 90; continue;
                }
                90 => {
                let r = &mut state.record;
                p = 88; continue;
                }
                88 => {
                let r = &mut state.record;
                p = 86; continue;
                }
                86 => {
                let r = &mut state.record;
                p = 84; continue;
                }
                84 => {
                let r = &mut state.record;
                p = 82; continue;
                }
                82 => {
                let r = &mut state.record;
                p = 80; continue;
                }
                80 => {
                let r = &mut state.record;
                p = 78; continue;
                }
                78 => {
                let r = &mut state.record;
                p = 76; continue;
                }
                76 => {
                let r = &mut state.record;
                p = 74; continue;
                }
                74 => {
                let r = &mut state.record;
                p = 72; continue;
                }
                72 => {
                let r = &mut state.record;
                p = 70; continue;
                }
                70 => {
                let r = &mut state.record;
                p = 68; continue;
                }
                68 => {
                let r = &mut state.record;
                p = 66; continue;
                }
                66 => {
                let r = &mut state.record;
                p = 64; continue;
                }
                64 => {
                let r = &mut state.record;
                p = 62; continue;
                }
                62 => {
                let r = &mut state.record;
                p = 60; continue;
                }
                60 => {
                let r = &mut state.record;
                p = 58; continue;
                }
                58 => {
                let r = &mut state.record;
                p = 56; continue;
                }
                56 => {
                let r = &mut state.record;
                p = 54; continue;
                }
                54 => {
                let r = &mut state.record;
                p = 52; continue;
                }
                52 => {
                let r = &mut state.record;
                p = 50; continue;
                }
                50 => {
                let r = &mut state.record;
                p = 48; continue;
                }
                48 => {
                let r = &mut state.record;
                p = 46; continue;
                }
                46 => {
                let r = &mut state.record;
                p = 44; continue;
                }
                44 => {
                let r = &mut state.record;
                p = 41; continue;
                }
                41 => {
                let r = &mut state.record;
                p = 39; continue;
                }
                39 => {
                let r = &mut state.record;
                p = 37; continue;
                }
                37 => {
                let r = &mut state.record;
                p = 35; continue;
                }
                35 => {
                let r = &mut state.record;
                p = 33; continue;
                }
                33 => {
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
}
