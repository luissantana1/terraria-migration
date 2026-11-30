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
use super::equip::{cur_item, draw};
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
                state.locals_f[4] = 0.2f32;
                let t3 = OutWriter::call(PLAYER_CALL_GET_DEBUG_MANA_V2).build()?;
                return yield_at(state, 32, t3);
                }
                32 => {
                let r = &mut state.record;
                let gheb0e444b = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[1] = (gheb0e444b.ints[0] != 0) as i32;
                if (state.locals[1] != 0) {
                    state.locals_f[4] = 0.2f32;
                }
                r.magic_damage += state.locals_f[4];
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
                r.inferno = 1;
                let t10: i32 = (((r.center().0 / 16f32)) as i32);
                let t11: i32 = (((r.center().1 / 16f32)) as i32);
                let t12: f32 = 0.65f32;
                let t13: f32 = 0.4f32;
                let t14: f32 = 0.1f32;
                let t15 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t10).int(t11).float(t12).float(t13).float(t14).build()?;
                return yield_at(state, 148, t15);
                }
                148 => {
                let r = &mut state.record;
                state.locals[22] = 323;
                state.locals_f[5] = 200f32;
                state.locals[23] = (((r.inferno_counter % 60) == 0)) as i32;
                state.locals[24] = 20;
                if !((r.who_am_i != ctx.input.my_player)) { p = 149; continue; }
                return next_buff(state);
                }
                150 => {
                let r = &mut state.record;
                p = 149; continue;
                }
                149 => {
                let r = &mut state.record;
                state.locals[2] = 0;
                p = 151; continue;
                }
                151 => {
                let r = &mut state.record;
                if !((state.locals[2] < crate::npc::NPC_SLOTS as i32)) { p = 152; continue; }
                let t16: i32 = state.locals[2];
                let t17 = OutWriter::call(PLAYER_CALL_NPC_STATE).int(t16).build()?;
                return yield_at(state, 155, t17);
                }
                155 => {
                let r = &mut state.record;
                let gh6deabff8 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[3] = (gh6deabff8.ints[0] != 0) as i32;
                state.locals[4] = (gh6deabff8.ints[1] != 0) as i32;
                state.locals[5] = (gh6deabff8.ints[2] != 0) as i32;
                state.locals[6] = gh6deabff8.ints[3];
                state.locals[7] = gh6deabff8.ints[4];
                if !((state.locals[3] != 0)) { p = 154; continue; }
                let t18: i32 = state.locals[2];
                let t19 = OutWriter::call(PLAYER_CALL_NPC_STATE).int(t18).build()?;
                return yield_at(state, 156, t19);
                }
                156 => {
                let r = &mut state.record;
                let gh6deabff8 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[3] = (gh6deabff8.ints[0] != 0) as i32;
                state.locals[4] = (gh6deabff8.ints[1] != 0) as i32;
                state.locals[5] = (gh6deabff8.ints[2] != 0) as i32;
                state.locals[6] = gh6deabff8.ints[3];
                state.locals[7] = gh6deabff8.ints[4];
                if !(!((state.locals[4] != 0))) { p = 154; continue; }
                let t20: i32 = state.locals[2];
                let t21 = OutWriter::call(PLAYER_CALL_NPC_STATE).int(t20).build()?;
                return yield_at(state, 157, t21);
                }
                157 => {
                let r = &mut state.record;
                let gh6deabff8 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[3] = (gh6deabff8.ints[0] != 0) as i32;
                state.locals[4] = (gh6deabff8.ints[1] != 0) as i32;
                state.locals[5] = (gh6deabff8.ints[2] != 0) as i32;
                state.locals[6] = gh6deabff8.ints[3];
                state.locals[7] = gh6deabff8.ints[4];
                if !((state.locals[6] > 0)) { p = 154; continue; }
                let t22: i32 = state.locals[2];
                let t23 = OutWriter::call(PLAYER_CALL_NPC_STATE).int(t22).build()?;
                return yield_at(state, 158, t23);
                }
                158 => {
                let r = &mut state.record;
                let gh6deabff8 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[3] = (gh6deabff8.ints[0] != 0) as i32;
                state.locals[4] = (gh6deabff8.ints[1] != 0) as i32;
                state.locals[5] = (gh6deabff8.ints[2] != 0) as i32;
                state.locals[6] = gh6deabff8.ints[3];
                state.locals[7] = gh6deabff8.ints[4];
                if !(!((state.locals[5] != 0))) { p = 154; continue; }
                let t24: i32 = state.locals[2];
                let t25: i32 = state.locals[22];
                let t26 = OutWriter::call(PLAYER_CALL_NPC_BUFF_IMMUNE).int(t24).int(t25).build()?;
                return yield_at(state, 159, t26);
                }
                159 => {
                let r = &mut state.record;
                let gh3e49c678 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[8] = (gh3e49c678.ints[0] != 0) as i32;
                if !(!((state.locals[8] != 0))) { p = 154; continue; }
                let t27: i32 = state.locals[2];
                let t28 = OutWriter::call(PLAYER_CALL_CAN_NPC_BE_HIT).int(t27).build()?;
                return yield_at(state, 160, t28);
                }
                160 => {
                let r = &mut state.record;
                let cb = host.ok_or(PLAYER_ERR_BAD_STATE)?.bool_value != 0;
                if !(cb) { p = 154; continue; }
                let t29: i32 = state.locals[2];
                let t30 = OutWriter::call(PLAYER_CALL_NPC_CENTER).int(t29).build()?;
                return yield_at(state, 161, t30);
                }
                161 => {
                let r = &mut state.record;
                let gh311ac569 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals_f[0] = gh311ac569.floats[0];
                state.locals_f[1] = gh311ac569.floats[1];
                if !((((((r.center().0) - (state.locals_f[0])) * ((r.center().0) - (state.locals_f[0])) + ((r.center().1) - (state.locals_f[1])) * ((r.center().1) - (state.locals_f[1]))) as f32).sqrt() <= state.locals_f[5])) { p = 154; continue; }
                let t31: i32 = state.locals[2];
                let t32: i32 = state.locals[22];
                let t33 = OutWriter::call(PLAYER_CALL_NPC_FIND_BUFF_INDEX).int(t31).int(t32).build()?;
                return yield_at(state, 162, t33);
                }
                162 => {
                let r = &mut state.record;
                let gh8e1ef184 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[9] = gh8e1ef184.int_value;
                if !((state.locals[9] == (-1))) { p = 163; continue; }
                let t34: i32 = state.locals[2];
                let t35: i32 = state.locals[22];
                let t36: i32 = 120;
                let t37 = OutWriter::call(PLAYER_CALL_NPC_ADD_BUFF).int(t34).int(t35).int(t36).build()?;
                return yield_at(state, 164, t37);
                }
                164 => {
                let r = &mut state.record;
                p = 163; continue;
                }
                163 => {
                let r = &mut state.record;
                if !((state.locals[23] != 0)) { p = 165; continue; }
                let t38: i32 = state.locals[2];
                let t39: i32 = state.locals[24];
                let t40: f32 = 0.0f32;
                let t41: i32 = 0;
                let t42: i32 = 0;
                let t43: i32 = 2348;
                let t44 = OutWriter::call(PLAYER_CALL_APPLY_DAMAGE_TO_NPC).int(t38).int(t39).float(t40).int(t41).int(t42).int(t43).build()?;
                return yield_at(state, 166, t44);
                }
                166 => {
                let r = &mut state.record;
                p = 165; continue;
                }
                165 => {
                let r = &mut state.record;
                p = 154; continue;
                }
                154 => {
                let r = &mut state.record;
                p = 153; continue;
                }
                153 => {
                let r = &mut state.record;
                state.locals[2] += 1;
                p = 151; continue;
                }
                152 => {
                let r = &mut state.record;
                if !(!((r.hostile != 0))) { p = 167; continue; }
                return next_buff(state);
                }
                168 => {
                let r = &mut state.record;
                p = 167; continue;
                }
                167 => {
                let r = &mut state.record;
                state.locals[10] = 0;
                p = 169; continue;
                }
                169 => {
                let r = &mut state.record;
                if !((state.locals[10] < 255)) { p = 170; continue; }
                let t45: i32 = state.locals[10];
                let t46 = OutWriter::call(PLAYER_CALL_PLAYER_STATE).int(t45).build()?;
                return yield_at(state, 172, t46);
                }
                172 => {
                let r = &mut state.record;
                let gh7c9561a3 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[11] = (gh7c9561a3.ints[0] != 0) as i32;
                state.locals[12] = (gh7c9561a3.ints[1] != 0) as i32;
                state.locals[13] = (gh7c9561a3.ints[2] != 0) as i32;
                state.locals[14] = gh7c9561a3.ints[3];
                let t47: i32 = state.locals[10];
                let t48: i32 = state.locals[22];
                let t49 = OutWriter::call(PLAYER_CALL_PLAYER_BUFF_IMMUNE).int(t47).int(t48).build()?;
                return yield_at(state, 173, t49);
                }
                173 => {
                let r = &mut state.record;
                let gh18047094 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[15] = (gh18047094.ints[0] != 0) as i32;
                let t50: i32 = state.locals[10];
                let t51 = OutWriter::call(PLAYER_CALL_PLAYER_CENTER).int(t50).build()?;
                return yield_at(state, 174, t51);
                }
                174 => {
                let r = &mut state.record;
                let gh5d67dedb = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals_f[2] = gh5d67dedb.floats[0];
                state.locals_f[3] = gh5d67dedb.floats[1];
                if !(((((((((state.locals[10]) == r.who_am_i) || !((state.locals[11] != 0))) || (state.locals[12] != 0)) || !((state.locals[13] != 0))) || (state.locals[15] != 0)) || ((state.locals[14] == r.team) && (state.locals[14] != 0))) || !((((((r.center().0) - (state.locals_f[2])) * ((r.center().0) - (state.locals_f[2])) + ((r.center().1) - (state.locals_f[3])) * ((r.center().1) - (state.locals_f[3]))) as f32).sqrt() <= state.locals_f[5])))) { p = 175; continue; }
                p = 171; continue;
                }
                176 => {
                let r = &mut state.record;
                p = 175; continue;
                }
                175 => {
                let r = &mut state.record;
                let t52: i32 = state.locals[10];
                let t53: i32 = state.locals[22];
                let t54 = OutWriter::call(PLAYER_CALL_PLAYER_FIND_BUFF_INDEX).int(t52).int(t53).build()?;
                return yield_at(state, 177, t54);
                }
                177 => {
                let r = &mut state.record;
                let gh376d1d24 = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[16] = gh376d1d24.ints[0];
                if !((state.locals[16] == (-1))) { p = 178; continue; }
                let t55: i32 = state.locals[10];
                let t56: i32 = state.locals[22];
                let t57: i32 = 120;
                let t58 = OutWriter::call(PLAYER_CALL_OTHER_PLAYER_ADD_BUFF).int(t55).int(t56).int(t57).build()?;
                return yield_at(state, 179, t58);
                }
                179 => {
                let r = &mut state.record;
                p = 178; continue;
                }
                178 => {
                let r = &mut state.record;
                if !((state.locals[23] != 0)) { p = 180; continue; }
                let t59: i32 = state.locals[10];
                let t60: i32 = state.locals[24];
                let t61 = OutWriter::call(PLAYER_CALL_PLAYER_HURT).int(t59).int(t60).build()?;
                return yield_at(state, 181, t61);
                }
                181 => {
                let r = &mut state.record;
                if !((ctx.input.net_mode != 0)) { p = 182; continue; }
                let t62: i32 = state.locals[10];
                let t63: i32 = state.locals[24];
                let t64 = OutWriter::call(PLAYER_CALL_SEND_PLAYER_HURT).int(t62).int(t63).build()?;
                return yield_at(state, 183, t64);
                }
                183 => {
                let r = &mut state.record;
                p = 182; continue;
                }
                182 => {
                let r = &mut state.record;
                p = 180; continue;
                }
                180 => {
                let r = &mut state.record;
                p = 171; continue;
                }
                171 => {
                let r = &mut state.record;
                state.locals[10] += 1;
                p = 169; continue;
                }
                170 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 147; continue;
                }
                146 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 117)) { p = 184; continue; }
                r.melee_damage += 0.1f32;
                r.ranged_damage += 0.1f32;
                r.magic_damage += 0.1f32;
                r.minion_damage += 0.1f32;
                return next_buff(state);
                p = 185; continue;
                }
                184 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 119)) { p = 186; continue; }
                r.love_struck = 1;
                return next_buff(state);
                p = 187; continue;
                }
                186 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 120)) { p = 188; continue; }
                let t65: i32 = (-1);
                let t66 = OutWriter::call(PLAYER_CALL_SET_TALK_NPC).int(t65).build()?;
                return yield_at(state, 190, t66);
                }
                190 => {
                let r = &mut state.record;
                r.stinky = 1;
                return next_buff(state);
                p = 189; continue;
                }
                188 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 124)) { p = 191; continue; }
                r.resist_cold = 1;
                return next_buff(state);
                p = 192; continue;
                }
                191 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 257)) { p = 193; continue; }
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
                p = 194; continue;
                }
                193 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 165)) { p = 195; continue; }
                r.life_regen += 6;
                r.stat_defense += 8;
                r.dryad_ward = 1;
                if (r.thorns < 1f32) {
                    r.thorns += 0.5f32;
                }
                return next_buff(state);
                p = 196; continue;
                }
                195 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 144)) { p = 197; continue; }
                r.electrified = 1;
                let t67: i32 = (((r.center().0) as i32) / 16);
                let t68: i32 = (((r.center().1) as i32) / 16);
                let t69: f32 = 0.3f32;
                let t70: f32 = 0.8f32;
                let t71: f32 = 1.1f32;
                let t72 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t67).int(t68).float(t69).float(t70).float(t71).build()?;
                return yield_at(state, 199, t72);
                }
                199 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 198; continue;
                }
                197 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 94)) { p = 200; continue; }
                let t73 = OutWriter::call(PLAYER_CALL_GET_DEBUG_MANA_POTION_DELAY).build()?;
                return yield_at(state, 202, t73);
                }
                202 => {
                let r = &mut state.record;
                let gh74c1856d = host.ok_or(PLAYER_ERR_BAD_STATE)?;
                state.locals[17] = (gh74c1856d.ints[0] != 0) as i32;
                if (state.locals[17] != 0) {
                    r.mana_potion_delay = buff_time_checked(r, state.locals[0])?;
                }
                let mut l_num5: f32 = 0.25f32;
                r.mana_sick = 1;
                r.mana_sick_reduction = (l_num5 * (((buff_time_checked(r, state.locals[0])?) as f32) / ((state.statics.mana_sick_time) as f32)));
                return next_buff(state);
                p = 201; continue;
                }
                200 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 396)) { p = 203; continue; }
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
                p = 204; continue;
                }
                203 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 95) && (buff_type_checked(r, state.locals[0])? <= 97))) { p = 205; continue; }
                set_buff_time(r, state.locals[0], 5)?;
                state.locals[25] = (((((1 + buff_type_checked(r, state.locals[0])?) - 95)) as u8) as i32);
                if !(((r.beetle_orbs > 0) && (r.beetle_orbs != state.locals[25]))) { p = 207; continue; }
                if !((r.beetle_orbs > state.locals[25])) { p = 208; continue; }
                let t74: i32 = state.locals[0];
                let t75 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t74).build()?;
                return yield_at(state, 210, t75);
                }
                210 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 209; continue;
                }
                208 => {
                let r = &mut state.record;
                state.locals[18] = 0;
                p = 211; continue;
                }
                211 => {
                let r = &mut state.record;
                if !((state.locals[18] < PLAYER_BUFF_SLOTS as i32)) { p = 212; continue; }
                if !(((buff_type_checked(r, state.locals[18])? >= 95) && (buff_type_checked(r, state.locals[18])? <= ((95 + state.locals[25]) - 1)))) { p = 214; continue; }
                let t76: i32 = state.locals[18];
                let t77 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t76).build()?;
                return yield_at(state, 215, t77);
                }
                215 => {
                let r = &mut state.record;
                state.locals[18] -= 1;
                p = 214; continue;
                }
                214 => {
                let r = &mut state.record;
                p = 213; continue;
                }
                213 => {
                let r = &mut state.record;
                state.locals[18] += 1;
                p = 211; continue;
                }
                212 => {
                let r = &mut state.record;
                p = 209; continue;
                }
                209 => {
                let r = &mut state.record;
                p = 207; continue;
                }
                207 => {
                let r = &mut state.record;
                r.beetle_orbs = state.locals[25];
                if !(!((r.beetle_defense != 0))) { p = 216; continue; }
                r.beetle_orbs = 0;
                let t78: i32 = state.locals[0];
                let t79 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t78).build()?;
                return yield_at(state, 218, t79);
                }
                218 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 217; continue;
                }
                216 => {
                let r = &mut state.record;
                r.beetle_buff = 1;
                p = 217; continue;
                }
                217 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 206; continue;
                }
                205 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 170) && (buff_type_checked(r, state.locals[0])? <= 172))) { p = 219; continue; }
                set_buff_time(r, state.locals[0], 5)?;
                state.locals[26] = (((((1 + buff_type_checked(r, state.locals[0])?) - 170)) as u8) as i32);
                if !(((r.solar_shields > 0) && (r.solar_shields != state.locals[26]))) { p = 221; continue; }
                if !((r.solar_shields > state.locals[26])) { p = 222; continue; }
                let t80: i32 = state.locals[0];
                let t81 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t80).build()?;
                return yield_at(state, 224, t81);
                }
                224 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 223; continue;
                }
                222 => {
                let r = &mut state.record;
                state.locals[19] = 0;
                p = 225; continue;
                }
                225 => {
                let r = &mut state.record;
                if !((state.locals[19] < PLAYER_BUFF_SLOTS as i32)) { p = 226; continue; }
                if !(((buff_type_checked(r, state.locals[19])? >= 170) && (buff_type_checked(r, state.locals[19])? <= ((170 + state.locals[26]) - 1)))) { p = 228; continue; }
                let t82: i32 = state.locals[19];
                let t83 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t82).build()?;
                return yield_at(state, 229, t83);
                }
                229 => {
                let r = &mut state.record;
                state.locals[19] -= 1;
                p = 228; continue;
                }
                228 => {
                let r = &mut state.record;
                p = 227; continue;
                }
                227 => {
                let r = &mut state.record;
                state.locals[19] += 1;
                p = 225; continue;
                }
                226 => {
                let r = &mut state.record;
                p = 223; continue;
                }
                223 => {
                let r = &mut state.record;
                p = 221; continue;
                }
                221 => {
                let r = &mut state.record;
                r.solar_shields = state.locals[26];
                if !(!((r.set_solar != 0))) { p = 230; continue; }
                r.solar_shields = 0;
                let t84: i32 = state.locals[0];
                let t85 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t84).build()?;
                return yield_at(state, 231, t85);
                }
                231 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 230; continue;
                }
                230 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 220; continue;
                }
                219 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 98) && (buff_type_checked(r, state.locals[0])? <= 100))) { p = 232; continue; }
                state.locals[27] = (((((1 + buff_type_checked(r, state.locals[0])?) - 98)) as u8) as i32);
                if !(((r.beetle_orbs > 0) && (r.beetle_orbs != state.locals[27]))) { p = 234; continue; }
                if !((r.beetle_orbs > state.locals[27])) { p = 235; continue; }
                let t86: i32 = state.locals[0];
                let t87 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t86).build()?;
                return yield_at(state, 237, t87);
                }
                237 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 236; continue;
                }
                235 => {
                let r = &mut state.record;
                state.locals[20] = 0;
                p = 238; continue;
                }
                238 => {
                let r = &mut state.record;
                if !((state.locals[20] < PLAYER_BUFF_SLOTS as i32)) { p = 239; continue; }
                if !(((buff_type_checked(r, state.locals[20])? >= 98) && (buff_type_checked(r, state.locals[20])? <= ((98 + state.locals[27]) - 1)))) { p = 241; continue; }
                let t88: i32 = state.locals[20];
                let t89 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t88).build()?;
                return yield_at(state, 242, t89);
                }
                242 => {
                let r = &mut state.record;
                state.locals[20] -= 1;
                p = 241; continue;
                }
                241 => {
                let r = &mut state.record;
                p = 240; continue;
                }
                240 => {
                let r = &mut state.record;
                state.locals[20] += 1;
                p = 238; continue;
                }
                239 => {
                let r = &mut state.record;
                p = 236; continue;
                }
                236 => {
                let r = &mut state.record;
                p = 234; continue;
                }
                234 => {
                let r = &mut state.record;
                r.beetle_orbs = state.locals[27];
                r.melee_damage += (0.1f32 * ((r.beetle_orbs) as f32));
                r.melee_speed += (0.1f32 * ((r.beetle_orbs) as f32));
                if !(!((r.beetle_offense != 0))) { p = 243; continue; }
                r.beetle_orbs = 0;
                let t90: i32 = state.locals[0];
                let t91 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t90).build()?;
                return yield_at(state, 245, t91);
                }
                245 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 244; continue;
                }
                243 => {
                let r = &mut state.record;
                r.beetle_buff = 1;
                p = 244; continue;
                }
                244 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 233; continue;
                }
                232 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 176) && (buff_type_checked(r, state.locals[0])? <= 178))) { p = 246; continue; }
                let nv = nebula_buffs(r, 176, state.locals[0])?;
                r.nebula_level_mana = nv;
                return next_buff(state);
                p = 247; continue;
                }
                246 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 173) && (buff_type_checked(r, state.locals[0])? <= 175))) { p = 248; continue; }
                let nv = nebula_buffs(r, 173, state.locals[0])?;
                r.nebula_level_life = nv;
                r.life_regen += (6 * r.nebula_level_life);
                return next_buff(state);
                p = 249; continue;
                }
                248 => {
                let r = &mut state.record;
                if !(((buff_type_checked(r, state.locals[0])? >= 179) && (buff_type_checked(r, state.locals[0])? <= 181))) { p = 250; continue; }
                let nv = nebula_buffs(r, 179, state.locals[0])?;
                r.nebula_level_damage = nv;
                let mut l_num12: f32 = (0.15f32 * ((r.nebula_level_damage) as f32));
                r.melee_damage += l_num12;
                r.ranged_damage += l_num12;
                r.magic_damage += l_num12;
                r.minion_damage += l_num12;
                return next_buff(state);
                p = 251; continue;
                }
                250 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 62)) { p = 252; continue; }
                if !((((r.stat_life) as f64) <= (((r.stat_life_max2) as f64) * 0.5))) { p = 254; continue; }
                let t92: i32 = (((r.center().0 / 16f32)) as i32);
                let t93: i32 = (((r.center().1 / 16f32)) as i32);
                let t94: f32 = 0.1f32;
                let t95: f32 = 0.2f32;
                let t96: f32 = 0.45f32;
                let t97 = OutWriter::call(PLAYER_CALL_ADD_LIGHT).int(t92).int(t93).float(t94).float(t95).float(t96).build()?;
                return yield_at(state, 256, t97);
                }
                256 => {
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
                p = 255; continue;
                }
                254 => {
                let r = &mut state.record;
                let t98: i32 = state.locals[0];
                let t99 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t98).build()?;
                return yield_at(state, 257, t99);
                }
                257 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 255; continue;
                }
                255 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 253; continue;
                }
                252 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 49)) { p = 258; continue; }
                state.locals[21] = 191;
                p = 260; continue;
                }
                260 => {
                let r = &mut state.record;
                if !((state.locals[21] <= 194)) { p = 261; continue; }
                if (({ r.owned_projectile_counts })[(state.locals[21]) as usize] > 0) {
                    r.pygmy = 1;
                }
                p = 262; continue;
                }
                262 => {
                let r = &mut state.record;
                state.locals[21] += 1;
                p = 260; continue;
                }
                261 => {
                let r = &mut state.record;
                if !(!((r.pygmy != 0))) { p = 263; continue; }
                let t100: i32 = state.locals[0];
                let t101 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t100).build()?;
                return yield_at(state, 265, t101);
                }
                265 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 264; continue;
                }
                263 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 264; continue;
                }
                264 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 259; continue;
                }
                258 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 83)) { p = 266; continue; }
                if (({ r.owned_projectile_counts })[(317) as usize] > 0) {
                    r.raven = 1;
                }
                if !(!((r.raven != 0))) { p = 268; continue; }
                let t102: i32 = state.locals[0];
                let t103 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t102).build()?;
                return yield_at(state, 270, t103);
                }
                270 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 269; continue;
                }
                268 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 269; continue;
                }
                269 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 267; continue;
                }
                266 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 64)) { p = 271; continue; }
                if (({ r.owned_projectile_counts })[(266) as usize] > 0) {
                    r.slime = 1;
                }
                if !(!((r.slime != 0))) { p = 273; continue; }
                let t104: i32 = state.locals[0];
                let t105 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t104).build()?;
                return yield_at(state, 275, t105);
                }
                275 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 274; continue;
                }
                273 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 274; continue;
                }
                274 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 272; continue;
                }
                271 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 125)) { p = 276; continue; }
                if (({ r.owned_projectile_counts })[(373) as usize] > 0) {
                    r.hornet_minion = 1;
                }
                if !(!((r.hornet_minion != 0))) { p = 278; continue; }
                let t106: i32 = state.locals[0];
                let t107 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t106).build()?;
                return yield_at(state, 280, t107);
                }
                280 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 279; continue;
                }
                278 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 279; continue;
                }
                279 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 277; continue;
                }
                276 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 126)) { p = 281; continue; }
                if (({ r.owned_projectile_counts })[(375) as usize] > 0) {
                    r.imp_minion = 1;
                }
                if !(!((r.imp_minion != 0))) { p = 283; continue; }
                let t108: i32 = state.locals[0];
                let t109 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t108).build()?;
                return yield_at(state, 285, t109);
                }
                285 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 284; continue;
                }
                283 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 284; continue;
                }
                284 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 282; continue;
                }
                281 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 133)) { p = 286; continue; }
                if (((({ r.owned_projectile_counts })[(390) as usize] > 0) || (({ r.owned_projectile_counts })[(391) as usize] > 0)) || (({ r.owned_projectile_counts })[(392) as usize] > 0)) {
                    r.spider_minion = 1;
                }
                if !(!((r.spider_minion != 0))) { p = 288; continue; }
                let t110: i32 = state.locals[0];
                let t111 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t110).build()?;
                return yield_at(state, 290, t111);
                }
                290 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 289; continue;
                }
                288 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 289; continue;
                }
                289 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 287; continue;
                }
                286 => {
                let r = &mut state.record;
                if !((buff_type_checked(r, state.locals[0])? == 134)) { p = 291; continue; }
                if ((({ r.owned_projectile_counts })[(387) as usize] > 0) || (({ r.owned_projectile_counts })[(388) as usize] > 0)) {
                    r.twins_minion = 1;
                }
                if !(!((r.twins_minion != 0))) { p = 293; continue; }
                let t112: i32 = state.locals[0];
                let t113 = OutWriter::call(PLAYER_CALL_DEL_BUFF).int(t112).build()?;
                return yield_at(state, 295, t113);
                }
                295 => {
                let r = &mut state.record;
                state.locals[0] -= 1;
                p = 294; continue;
                }
                293 => {
                let r = &mut state.record;
                set_buff_time(r, state.locals[0], 18000)?;
                p = 294; continue;
                }
                294 => {
                let r = &mut state.record;
                return next_buff(state);
                p = 292; continue;
                }
                291 => {
                let r = &mut state.record;
                return segment_next(state, SEGMENT_B);
                p = 292; continue;
                }
                292 => {
                let r = &mut state.record;
                p = 287; continue;
                }
                287 => {
                let r = &mut state.record;
                p = 282; continue;
                }
                282 => {
                let r = &mut state.record;
                p = 277; continue;
                }
                277 => {
                let r = &mut state.record;
                p = 272; continue;
                }
                272 => {
                let r = &mut state.record;
                p = 267; continue;
                }
                267 => {
                let r = &mut state.record;
                p = 259; continue;
                }
                259 => {
                let r = &mut state.record;
                p = 253; continue;
                }
                253 => {
                let r = &mut state.record;
                p = 251; continue;
                }
                251 => {
                let r = &mut state.record;
                p = 249; continue;
                }
                249 => {
                let r = &mut state.record;
                p = 247; continue;
                }
                247 => {
                let r = &mut state.record;
                p = 233; continue;
                }
                233 => {
                let r = &mut state.record;
                p = 220; continue;
                }
                220 => {
                let r = &mut state.record;
                p = 206; continue;
                }
                206 => {
                let r = &mut state.record;
                p = 204; continue;
                }
                204 => {
                let r = &mut state.record;
                p = 201; continue;
                }
                201 => {
                let r = &mut state.record;
                p = 198; continue;
                }
                198 => {
                let r = &mut state.record;
                p = 196; continue;
                }
                196 => {
                let r = &mut state.record;
                p = 194; continue;
                }
                194 => {
                let r = &mut state.record;
                p = 192; continue;
                }
                192 => {
                let r = &mut state.record;
                p = 189; continue;
                }
                189 => {
                let r = &mut state.record;
                p = 187; continue;
                }
                187 => {
                let r = &mut state.record;
                p = 185; continue;
                }
                185 => {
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
    fn buff120_writes_talk_npc_through_the_setter_call() {
        // Pristine 10363-10366: talkNPC = -1 (a private setter, so CALL 618 sets it), then stinky = true.
        let mut state = fresh();
        buffs::set_buff_type(&mut state.record, 0, 120).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (_, calls) = run_ans(&mut state, &[], &|_, _| PlayerHostResult::default());
        assert_eq!(calls.first().copied(), Some((PLAYER_CALL_SET_TALK_NPC, -1, 0)));
        assert_eq!({ state.record.stinky }, 1);
    }

    #[test]
    fn buff116_inferno_reads_npc_fields_and_calls_the_npc_members() {
        // Pristine 10299-10325 (k = 0 is the only active NPC): AddLight, the NPC reads and CanNPCBeHit in the && chain,
        // FindBuffIndex, AddBuff and ApplyDamageToNPC. Every other NPC is inactive, so the loop reads 200 NPC states.
        let mut state = fresh();
        state.record.hostile = 0;
        buffs::set_buff_type(&mut state.record, 0, 116).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (_, calls) = run_ans(&mut state, &[], &|id, a| match id {
            PLAYER_CALL_NPC_STATE if a == 0 => host(&[1, 0, 0, 5, 0]),
            PLAYER_CALL_NPC_BUFF_IMMUNE => host(&[0]),
            PLAYER_CALL_CAN_NPC_BE_HIT => PlayerHostResult { int_value: 1, bool_value: 1, ..PlayerHostResult::default() },
            PLAYER_CALL_NPC_CENTER => PlayerHostResult { floats: [0.0; 8], ..PlayerHostResult::default() },
            PLAYER_CALL_NPC_FIND_BUFF_INDEX => PlayerHostResult { int_value: -1, ..PlayerHostResult::default() },
            _ => PlayerHostResult::default(),
        });
        assert_eq!(
            calls[..11].to_vec(),
            vec![
                (PLAYER_CALL_ADD_LIGHT, 0, 0),
                // each && conjunct reads the NPC state again (pure reads): active, !friendly, damage > 0, !dontTakeDamage
                (PLAYER_CALL_NPC_STATE, 0, 0),
                (PLAYER_CALL_NPC_STATE, 0, 0),
                (PLAYER_CALL_NPC_STATE, 0, 0),
                (PLAYER_CALL_NPC_STATE, 0, 0),
                (PLAYER_CALL_NPC_BUFF_IMMUNE, 0, 323),
                (PLAYER_CALL_CAN_NPC_BE_HIT, 0, 0),
                (PLAYER_CALL_NPC_CENTER, 0, 0),
                (PLAYER_CALL_NPC_FIND_BUFF_INDEX, 0, 323),
                (PLAYER_CALL_NPC_ADD_BUFF, 0, 323),
                (PLAYER_CALL_APPLY_DAMAGE_TO_NPC, 0, 20),
            ]
        );
        // NPC 0 reads four state fields, NPCs 1..199 read one each: 203 NPC state reads in all.
        assert_eq!(calls.iter().filter(|c| c.0 == PLAYER_CALL_NPC_STATE).count(), 203);
    }

    #[test]
    fn buff116_inferno_hits_the_local_player_on_the_other_side_when_hostile() {
        // Pristine 10330-10348: with no active NPC and a hostile local player, each other player is read (CALL 622 per
        // index, 255 in all); none is active, so none is hurt.
        let mut state = fresh();
        state.record.hostile = 1;
        buffs::set_buff_type(&mut state.record, 0, 116).unwrap();
        buffs::set_buff_time(&mut state.record, 0, 5).unwrap();
        let (_, calls) = run_ans(&mut state, &[], &|_, _| PlayerHostResult::default());
        let reads: Vec<i32> = calls.iter().filter(|c| c.0 == PLAYER_CALL_PLAYER_STATE).map(|c| c.1).collect();
        assert_eq!(reads.len(), 255);
        assert_eq!((reads[0], reads[254]), (0, 254));
        assert!(calls.iter().all(|c| c.0 != PLAYER_CALL_PLAYER_HURT));
    }
}
