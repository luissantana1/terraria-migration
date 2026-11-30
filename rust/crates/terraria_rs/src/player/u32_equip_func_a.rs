//! ABI 34 unit 32 `equip_func_a`: segment A of `ApplyEquipFunctional` (entry 512), pristine Player.cs 14473-15279.
//!
//! Ported as a phase machine (generated from the pristine statements, then reviewed): record writes are native, every
//! managed statement is a CALL (see `csharp/common/PortDiag/PlayerArmorCalls.cs` for 590-599, and `PlayerItems.cs`), and
//! the statements that cannot be expressed stop the entry with `PLAYER_ERR_NOT_ADMITTED`. The unit is NOT admitted: the
//! unit-level and per-entry admission both stay false, and no census or per-type differential has been run for it.
//! Locals that cross a CALL live in `state.locals[4..]` (see `equip::A_LOCALS`).
//!
//! Brief: plans/player-abi34-brief.md. Shared chain and helpers: `player/equip.rs`.
use super::*;
use super::equip::{cur_item, draw, hide_visible_accessory, SEGMENT_B};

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

/// Segment A (pristine 14473-15279): phase machine, arms in source order.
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
            0 => {
            let r = &mut state.record;
            if (((cur_item(ctx, row)?.expert_only) != 0) && !(ctx.input.has(PLAYER_WORLD_EXPERT))) {
                return finish(state, done());
            }
            if ((((cur_item(ctx, row)?.type_ == 3810) || (cur_item(ctx, row)?.type_ == 3809)) || (cur_item(ctx, row)?.type_ == 3812)) || (cur_item(ctx, row)?.type_ == 3811)) {
                r.dd2_accessory = 1;
            }
            if !(!(hide)) { p = 1; continue; }
            let t1: i32 = row;
            let t2 = OutWriter::call(PLAYER_CALL_UPDATE_BOOT_VISUAL_EFFECTS).item(t1).build()?;
            return yield_at(state, 2, t2);
            }
            2 => {
            let r = &mut state.record;
            let t3: i32 = row;
            let t4 = OutWriter::call(PLAYER_CALL_UPDATE_FISHING_BOBBER).item(t3).build()?;
            return yield_at(state, 3, t4);
            }
            3 => {
            let r = &mut state.record;
            if ((cur_item(ctx, row)?.voice_slot as i32) != 0) {
                r.voice_override = ((cur_item(ctx, row)?.voice_slot as i32)) as i8;
            }
            if !((cur_item(ctx, row)?.type_ == 5077)) { p = 4; continue; }
            let t5 = OutWriter::call(PLAYER_CALL_DO_GLASS_SLIPPER_SPARKLES).build()?;
            return yield_at(state, 5, t5);
            }
            5 => {
            let r = &mut state.record;
            p = 4; continue;
            }
            4 => {
            let r = &mut state.record;
            p = 1; continue;
            }
            1 => {
            let r = &mut state.record;
            state.locals[4] = cur_item(ctx, row)?.type_;
            if (state.locals[4] == 5465) {
                r.has_dead_cells_down_dash = 1;
            }
            if (state.locals[4] == 4056) {
                r.chisel_speed = 1;
            }
            if (state.locals[4] == 3990) {
                r.acc_run_speed = 6f32;
                r.auto_jump = 1;
                r.jump_speed_boost += 1.6f32;
                r.extra_fall += 10;
            }
            if (state.locals[4] == 3991) {
                r.mana_flower = 1;
                r.aggro -= 400;
                r.magic_crit += 5;
                r.magic_damage += 0.05f32;
            }
            if (state.locals[4] == 3992) {
                r.kb_glove = 1;
                r.auto_reuse_glove = 1;
                r.melee_scale_glove = 1;
                r.melee_speed += 0.12f32;
                r.aggro += 400;
            }
            if (state.locals[4] == 3993) {
                r.acc_run_speed = 6f32;
                r.vanity_rocket_boots = 2;
                r.rocket_boots = 2;
            }
            if (state.locals[4] == 4055) {
                r.acc_run_speed = 6f32;
                r.desert_boots = 1;
            }
            if (state.locals[4] == 3994) {
                r.auto_jump = 1;
                r.jump_speed_boost += 1.6f32;
                r.extra_fall += 10;
                r.acc_flipper = 1;
            }
            if (state.locals[4] == 3995) {
                r.auto_jump = 1;
                r.jump_speed_boost += 1.6f32;
                r.extra_fall += 10;
                r.acc_flipper = 1;
                r.spiked_boots += 2;
            }
            if (state.locals[4] == 3996) {
                r.auto_jump = 1;
                r.jump_speed_boost += 1.6f32;
                r.extra_fall += 10;
                r.spiked_boots += 2;
            }
            if (state.locals[4] == 3998) {
                r.aggro += 400;
            }
            if (state.locals[4] == 4038) {
                r.fire_walk = 1;
            }
            if (state.locals[4] == 4003) {
                r.fire_walk = 1;
                r.lava_rose = 1;
            }
            if (state.locals[4] == 4000) {
                r.mana_flower = 1;
                r.mana_magnet = 1;
            }
            if !((state.locals[4] == 4001)) { p = 6; continue; }
            r.mana_flower = 1;
            let t6: i32 = 0;
            let t7: i32 = row;
            let t8 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t6).item(t7).build()?;
            return yield_at(state, 7, t8);
            }
            7 => {
            let r = &mut state.record;
            let t9: i32 = 1;
            let t10: i32 = row;
            let t11 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t9).item(t10).build()?;
            return yield_at(state, 8, t11);
            }
            8 => {
            let r = &mut state.record;
            p = 6; continue;
            }
            6 => {
            let r = &mut state.record;
            if (state.locals[4] == 4002) {
                r.magic_quiver = 1;
                r.arrow_damage_additive_stack += 0.1f32;
                r.has_molten_quiver = 1;
            }
            if (state.locals[4] == 4004) {
                r.fire_walk = 1;
                r.lava_rose = 1;
            }
            if (state.locals[4] == 3999) {
                r.fire_walk = 1;
            }
            if (state.locals[4] == 4005) {
                r.ranged_crit += 10;
                r.ranged_damage += 0.1f32;
                r.aggro -= 400;
            }
            if (state.locals[4] == 4006) {
                r.aggro -= 400;
                r.magic_quiver = 1;
                r.arrow_damage_additive_stack += 0.1f32;
            }
            if !((state.locals[4] == 4007)) { p = 9; continue; }
            let t12: i32 = 5;
            let t13: i32 = row;
            let t14 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t12).item(t13).build()?;
            return yield_at(state, 10, t14);
            }
            10 => {
            let r = &mut state.record;
            r.armor_penetration += 5;
            p = 9; continue;
            }
            9 => {
            let r = &mut state.record;
            if (state.locals[4] == 6166) {
                r.ranged_crit += 5;
                r.acc_harpy_charm = 1;
            }
            if (state.locals[4] == 6167) {
                r.acc_snapping_stone = 1;
            }
            if (state.locals[4] == 6170) {
                r.acc_timer_crit = 1;
            }
            if (state.locals[4] == 6160) {
                r.acc_sharp_barb = 1;
            }
            if (state.locals[4] == 6165) {
                r.acc_poison_barb = 1;
            }
            if (state.locals[4] == 6172) {
                r.acc_sentry_backpack = 1;
            }
            if (state.locals[4] == 6156) {
                r.acc_silver_bracer = 1;
            }
            if (state.locals[4] == 6158) {
                r.acc_mobius_strip = 1;
            }
            if (state.locals[4] == 6159) {
                r.acc_wicked_armlet = 1;
            }
            if (state.locals[4] == 6162) {
                r.acc_mobius_strip = 1;
                r.acc_snake_band = 1;
            }
            if (state.locals[4] == 6163) {
                r.acc_wicked_armlet = 1;
                r.acc_silver_bracer = 1;
            }
            if (state.locals[4] == 6157) {
                r.acc_snake_band = 1;
            }
            if !((state.locals[4] == 6168)) { p = 11; continue; }
            let t15: i32 = 1;
            let t16 = OutWriter::call(PLAYER_CALL_SET_AMMO_CYCLING_MODE).int(t15).build()?;
            return yield_at(state, 12, t16);
            }
            12 => {
            let r = &mut state.record;
            r.acc_ammo_cycler_damage = 1;
            p = 11; continue;
            }
            11 => {
            let r = &mut state.record;
            if !((state.locals[4] == 6169)) { p = 13; continue; }
            let t17: i32 = 2;
            let t18 = OutWriter::call(PLAYER_CALL_SET_AMMO_CYCLING_MODE).int(t17).build()?;
            return yield_at(state, 14, t18);
            }
            14 => {
            let r = &mut state.record;
            r.acc_ammo_cycler_damage = 1;
            p = 13; continue;
            }
            13 => {
            let r = &mut state.record;
            if !((state.locals[4] == 6193)) { p = 15; continue; }
            let t19: i32 = 3;
            let t20 = OutWriter::call(PLAYER_CALL_SET_AMMO_CYCLING_MODE).int(t19).build()?;
            return yield_at(state, 16, t20);
            }
            16 => {
            let r = &mut state.record;
            r.acc_ammo_cycler_damage = 1;
            p = 15; continue;
            }
            15 => {
            let r = &mut state.record;
            if !((state.locals[4] == 6194)) { p = 17; continue; }
            let t21: i32 = 0;
            let t22 = OutWriter::call(PLAYER_CALL_SET_AMMO_CYCLING_MODE).int(t21).build()?;
            return yield_at(state, 18, t22);
            }
            18 => {
            let r = &mut state.record;
            r.acc_ammo_cycler_damage = 1;
            p = 17; continue;
            }
            17 => {
            let r = &mut state.record;
            if !(((state.locals[4] == 4341) || (state.locals[4] == 5126))) { p = 19; continue; }
            let t23 = OutWriter::call(PLAYER_CALL_SET_STOOL_STATS).build()?;
            return yield_at(state, 20, t23);
            }
            20 => {
            let r = &mut state.record;
            p = 19; continue;
            }
            19 => {
            let r = &mut state.record;
            if (state.locals[4] == 4409) {
                r.can_see_invisible_blocks = 1;
            }
            if (state.locals[4] == 5010) {
                r.treasure_magnet = 1;
            }
            if !((state.locals[4] == 3245)) { p = 21; continue; }
            let t24: i32 = 6;
            let t25: i32 = row;
            let t26 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t24).item(t25).build()?;
            return yield_at(state, 22, t26);
            }
            22 => {
            let r = &mut state.record;
            p = 21; continue;
            }
            21 => {
            let r = &mut state.record;
            if !((state.locals[4] == 5107)) { p = 23; continue; }
            r.has_magiluminescence = 1;
            let t27 = OutWriter::call(PLAYER_CALL_LIGHT_ALONG_MOUNT).build()?;
            return yield_at(state, 24, t27);
            }
            24 => {
            let r = &mut state.record;
            p = 23; continue;
            }
            23 => {
            let r = &mut state.record;
            if (state.locals[4] == 6175) {
                r.acc_sentry_backpack = 1;
                r.aggro -= 400;
                r.melee_damage += 0.05f32;
                r.magic_damage += 0.05f32;
                r.ranged_damage += 0.05f32;
                r.minion_damage += 0.05f32;
            }
            if (state.locals[4] == 6176) {
                r.acc_sentry_backpack = 1;
                r.acc_golem_sentry_backpack = 1;
            }
            if (state.locals[4] == 6177) {
                r.acc_sentry_backpack = 1;
                r.no_knockback = 1;
            }
            if (state.locals[4] == 6178) {
                r.magma_stone = 1;
                r.acc_pyroclast = 1;
            }
            if (state.locals[4] == 6179) {
                r.acc_wicked_armlet = 1;
                r.acc_armlet_of_ruin = 1;
            }
            if (state.locals[4] == 6180) {
                r.acc_harpy_charm = 1;
                r.long_invince = 1;
                r.acc_seraph_necklace = 1;
            }
            if (state.locals[4] == 6181) {
                r.acc_harpy_charm = 1;
                r.has_phoenix_quiver = 1;
                r.has_molten_quiver = 1;
                r.magic_quiver = 1;
                r.arrow_damage_additive_stack += 0.1f32;
            }
            if (state.locals[4] == 6182) {
                r.acc_wicked_armlet = 1;
                r.auto_reuse_glove = 1;
                r.melee_speed += 0.12f32;
            }
            if (state.locals[4] == 6183) {
                r.acc_silver_bracer = 1;
                r.no_knockback = 1;
                r.fire_walk = 1;
            }
            if !((state.locals[4] == 6184)) { p = 25; continue; }
            r.acc_poison_barb = 1;
            r.acc_honeyed_barb = 1;
            let t28: i32 = 5;
            let t29: i32 = row;
            let t30 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t28).item(t29).build()?;
            return yield_at(state, 26, t30);
            }
            26 => {
            let r = &mut state.record;
            p = 25; continue;
            }
            25 => {
            let r = &mut state.record;
            if (state.locals[4] == 6185) {
                r.acc_poison_barb = 1;
                r.p_stone = 1;
                r.catalyst_band = 1;
            }
            if !((state.locals[4] == 6186)) { p = 27; continue; }
            r.acc_snake_band = 1;
            let t31: i32 = 0;
            let t32: i32 = row;
            let t33 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t31).item(t32).build()?;
            return yield_at(state, 28, t33);
            }
            28 => {
            let r = &mut state.record;
            let t34: i32 = 4;
            let t35: i32 = row;
            let t36 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t34).item(t35).build()?;
            return yield_at(state, 29, t36);
            }
            29 => {
            let r = &mut state.record;
            p = 27; continue;
            }
            27 => {
            let r = &mut state.record;
            if (state.locals[4] == 6187) {
                r.panic = 1;
                r.long_invince = 1;
            }
            if (state.locals[4] == 6188) {
                r.no_knockback = 1;
            }
            if (state.locals[4] == 6189) {
                r.mystic_sash_dodge = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3015) {
                r.aggro -= 400;
                r.melee_crit += 5;
                r.magic_crit += 5;
                r.ranged_crit += 5;
                r.melee_damage += 0.05f32;
                r.magic_damage += 0.05f32;
                r.ranged_damage += 0.05f32;
                r.minion_damage += 0.05f32;
            }
            if (cur_item(ctx, row)?.type_ == 3016) {
                r.aggro += 400;
            }
            if (cur_item(ctx, row)?.type_ == 2373) {
                r.acc_fishing_line = 1;
            }
            if (cur_item(ctx, row)?.type_ == 2374) {
                r.fishing_skill += 10;
            }
            if ((((((((cur_item(ctx, row)?.type_ == 5139) || (cur_item(ctx, row)?.type_ == 5144)) || (cur_item(ctx, row)?.type_ == 5142)) || (cur_item(ctx, row)?.type_ == 5141)) || (cur_item(ctx, row)?.type_ == 5146)) || (cur_item(ctx, row)?.type_ == 5140)) || (cur_item(ctx, row)?.type_ == 5145)) || (cur_item(ctx, row)?.type_ == 5143)) {
                r.acc_fishing_bobber = 1;
            }
            if (cur_item(ctx, row)?.type_ == 2375) {
                r.acc_tackle_box = 1;
            }
            if (cur_item(ctx, row)?.type_ == 4881) {
                r.acc_lava_fishing = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3721) {
                r.acc_fishing_line = 1;
                r.acc_tackle_box = 1;
                r.fishing_skill += 10;
            }
            if (cur_item(ctx, row)?.type_ == 5064) {
                r.acc_fishing_line = 1;
                r.acc_tackle_box = 1;
                r.fishing_skill += 10;
                r.acc_lava_fishing = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3090) {
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 1, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 16, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 59, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 71, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 81, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 138, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 121, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 122, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 141, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 147, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 183, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 184, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 204, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 225, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 244, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 302, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 333, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 335, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 334, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 336, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 537, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 676, true); r.npc_type_no_aggro = w; }
                { let mut w = r.npc_type_no_aggro; set_bit(&mut w, 667, true); r.npc_type_no_aggro = w; }
            }
            if (cur_item(ctx, row)?.string_color > 0) {
                r.yoyo_string = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3366) {
                if (r.counter_weight == 0) {
                    if (draw(rng, 7)? == 0) {
                        r.counter_weight = 1079;
                    } else {
                        r.counter_weight = (556 + draw(rng, 6)?);
                    }
                }
                r.yoyo_glove = 1;
                r.yoyo_string = 1;
            }
            if !((cur_item(ctx, row)?.type_ == 5543)) { p = 30; continue; }
            let t37 = OutWriter::call_entry(PLAYER_ENTRY_CAN_USE_STRESS_BALL).build()?;
            return yield_at(state, 31, t37);
            }
            31 => {
            let r = &mut state.record;
            let h = host.ok_or(PLAYER_ERR_BAD_STATE)?;
            if h.bool_value != 0 {
                r.stress_ball = 1;
            }
            p = 30; continue;
            }
            30 => {
            let r = &mut state.record;
            if (cur_item(ctx, row)?.type_ == 5540) {
                r.magic_string = 1;
            }
            if (cur_item(ctx, row)?.type_ == 5541) {
                if (r.counter_weight == 0) {
                    if (draw(rng, 7)? == 0) {
                        r.counter_weight = 1079;
                    } else {
                        r.counter_weight = (556 + draw(rng, 6)?);
                    }
                }
                r.yoyo_glove = 1;
                r.yoyo_string = 1;
                r.magic_string = 1;
            }
            if (cur_item(ctx, row)?.type_ == 5547) {
                r.counter_weight = 1079;
            }
            if ((cur_item(ctx, row)?.type_ >= 3309) && (cur_item(ctx, row)?.type_ <= 3314)) {
                r.counter_weight = ((556 + cur_item(ctx, row)?.type_) - 3309);
            }
            if (cur_item(ctx, row)?.type_ == 3334) {
                r.yoyo_glove = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3337) {
                r.shiny_stone = 1;
            }
            if (cur_item(ctx, row)?.type_ == 4989) {
                r.empress_brooch = 1;
                r.move_speed += 0.075f32;
            }
            if !((cur_item(ctx, row)?.type_ == 3336)) { p = 32; continue; }
            let t38: i32 = row;
            let t39 = OutWriter::call(PLAYER_CALL_SPORE_SAC).item(t38).build()?;
            return yield_at(state, 33, t39);
            }
            33 => {
            let r = &mut state.record;
            r.spore_sac = 1;
            p = 32; continue;
            }
            32 => {
            let r = &mut state.record;
            if !((cur_item(ctx, row)?.type_ == 4987)) { p = 34; continue; }
            let t40: i32 = row;
            let t41 = OutWriter::call(PLAYER_CALL_VOLATILE_GELATIN).item(t40).build()?;
            return yield_at(state, 35, t41);
            }
            35 => {
            let r = &mut state.record;
            r.volatile_gelatin = 1;
            p = 34; continue;
            }
            34 => {
            let r = &mut state.record;
            let t42: i32 = cur_item(ctx, row)?.type_;
            let t43 = OutWriter::call(PLAYER_CALL_APPLY_SHADER).int(t42).build()?;
            return yield_at(state, 36, t43);
            }
            36 => {
            let r = &mut state.record;
            if (cur_item(ctx, row)?.type_ == 2423) {
                r.auto_jump = 1;
                r.jump_speed_boost += 1.6f32;
                r.extra_fall += 10;
            }
            if (cur_item(ctx, row)?.type_ == 857) {
                r.has_jump_option_sandstorm = 1;
            }
            if (cur_item(ctx, row)?.type_ == 983) {
                r.has_jump_option_sandstorm = 1;
                r.jump_boost = 1;
            }
            if (cur_item(ctx, row)?.type_ == 987) {
                r.has_jump_option_blizzard = 1;
            }
            if (cur_item(ctx, row)?.type_ == 1163) {
                r.has_jump_option_blizzard = 1;
                r.jump_boost = 1;
            }
            if (cur_item(ctx, row)?.type_ == 1724) {
                r.has_jump_option_fart = 1;
            }
            if (cur_item(ctx, row)?.type_ == 1863) {
                r.has_jump_option_fart = 1;
                r.jump_boost = 1;
            }
            if (cur_item(ctx, row)?.type_ == 1164) {
                r.has_jump_option_cloud = 1;
                r.has_jump_option_sandstorm = 1;
                r.has_jump_option_blizzard = 1;
                r.jump_boost = 1;
            }
            if (cur_item(ctx, row)?.type_ == 5331) {
                r.has_jump_option_cloud = 1;
                r.has_jump_option_sandstorm = 1;
                r.has_jump_option_blizzard = 1;
                r.jump_boost = 1;
                r.no_fall_dmg = 1;
                r.has_luck_lucky_horseshoe = 1;
            }
            if (cur_item(ctx, row)?.type_ == 1250) {
                r.jump_boost = 1;
                r.has_jump_option_cloud = 1;
                r.no_fall_dmg = 1;
                r.has_luck_lucky_horseshoe = 1;
            }
            if (cur_item(ctx, row)?.type_ == 1252) {
                r.has_jump_option_sandstorm = 1;
                r.jump_boost = 1;
                r.no_fall_dmg = 1;
                r.has_luck_lucky_horseshoe = 1;
            }
            if (cur_item(ctx, row)?.type_ == 1251) {
                r.has_jump_option_blizzard = 1;
                r.jump_boost = 1;
                r.no_fall_dmg = 1;
                r.has_luck_lucky_horseshoe = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3250) {
                r.has_jump_option_fart = 1;
                r.jump_boost = 1;
                r.no_fall_dmg = 1;
                r.has_luck_lucky_horseshoe = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3252) {
                r.has_jump_option_sail = 1;
                r.jump_boost = 1;
                r.no_fall_dmg = 1;
                r.has_luck_lucky_horseshoe = 1;
            }
            if !((cur_item(ctx, row)?.type_ == 3251)) { p = 37; continue; }
            r.jump_boost = 1;
            let t44: i32 = 5;
            let t45: i32 = row;
            let t46 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t44).item(t45).build()?;
            return yield_at(state, 38, t46);
            }
            38 => {
            let r = &mut state.record;
            r.no_fall_dmg = 1;
            r.has_luck_lucky_horseshoe = 1;
            p = 37; continue;
            }
            37 => {
            let r = &mut state.record;
            if !((cur_item(ctx, row)?.type_ == 1249)) { p = 39; continue; }
            r.jump_boost = 1;
            let t47: i32 = 5;
            let t48: i32 = row;
            let t49 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t47).item(t48).build()?;
            return yield_at(state, 40, t49);
            }
            40 => {
            let r = &mut state.record;
            p = 39; continue;
            }
            39 => {
            let r = &mut state.record;
            if (cur_item(ctx, row)?.type_ == 3241) {
                r.jump_boost = 1;
                r.has_jump_option_sail = 1;
            }
            if !((((cur_item(ctx, row)?.type_ == 1253) || (cur_item(ctx, row)?.type_ == 3997)) && (((r.stat_life) as f64) <= (((r.stat_life_max2) as f64) * 0.5)))) { p = 41; continue; }
            let t50: i32 = 62;
            let t51: i32 = 5;
            let t52 = OutWriter::call(PLAYER_CALL_ADD_BUFF).int(t50).int(t51).build()?;
            return yield_at(state, 42, t52);
            }
            42 => {
            let r = &mut state.record;
            p = 41; continue;
            }
            41 => {
            let r = &mut state.record;
            if (cur_item(ctx, row)?.type_ == 1290) {
                r.panic = 1;
            }
            if (((cur_item(ctx, row)?.type_ == 1300) || (cur_item(ctx, row)?.type_ == 1858)) || (cur_item(ctx, row)?.type_ == 4005)) {
                if (((((ctx.item_record(sel).ok_or(PLAYER_ERR_TABLE)?.use_ammo == 97) || (ctx.item_record(sel).ok_or(PLAYER_ERR_TABLE)?.use_ammo == 1783)) || (ctx.item_record(sel).ok_or(PLAYER_ERR_TABLE)?.use_ammo == 1836)) || (ctx.item_record(sel).ok_or(PLAYER_ERR_TABLE)?.use_ammo == 23)) || (ctx.item_record(sel).ok_or(PLAYER_ERR_TABLE)?.use_ammo == 780)) {
                    r.scope = 1;
                }
                if (0 == 1) {
                    r.scope = 1;
                }
            }
            if (cur_item(ctx, row)?.type_ == 1858) {
                r.ranged_crit += 10;
                r.ranged_damage += 0.1f32;
            }
            if (cur_item(ctx, row)?.type_ == 1301) {
                r.melee_crit += 8;
                r.ranged_crit += 8;
                r.magic_crit += 8;
                r.melee_damage += 0.1f32;
                r.ranged_damage += 0.1f32;
                r.magic_damage += 0.1f32;
                r.minion_damage += 0.1f32;
            }
            let mut l_sw_15027: i32 = cur_item(ctx, row)?.type_;
            if (((l_sw_15027 == 111) || (l_sw_15027 == 1595)) || (l_sw_15027 == 2221)) {
                let mut l_num3: i32 = 40;
                r.stat_mana_max2 += l_num3;
            }
            if (((l_sw_15027 == 982) || (l_sw_15027 == 6188)) || (l_sw_15027 == 6189)) {
                let mut l_num: i32 = 40;
                r.stat_mana_max2 += l_num;
                let mut l_num2: i32 = 60;
                r.mana_regen_bonus += l_num2;
            }
            if (cur_item(ctx, row)?.type_ == 1595) {
                r.magic_cuffs = 1;
            }
            if (cur_item(ctx, row)?.type_ == 2219) {
                r.mana_magnet = 1;
            }
            if (cur_item(ctx, row)?.type_ == 2220) {
                r.mana_magnet = 1;
                r.magic_damage += 0.15f32;
            }
            if (cur_item(ctx, row)?.type_ == 2221) {
                r.mana_magnet = 1;
                r.magic_cuffs = 1;
            }
            if ((r.who_am_i == ctx.input.my_player) && (cur_item(ctx, row)?.type_ == 1923)) {
                state.statics.tile_range_x += 1;
                state.statics.tile_range_y += 1;
            }
            if !((cur_item(ctx, row)?.type_ == 1247)) { p = 43; continue; }
            let t53: i32 = 0;
            let t54: i32 = row;
            let t55 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t53).item(t54).build()?;
            return yield_at(state, 44, t55);
            }
            44 => {
            let r = &mut state.record;
            let t56: i32 = 5;
            let t57: i32 = row;
            let t58 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t56).item(t57).build()?;
            return yield_at(state, 45, t58);
            }
            45 => {
            let r = &mut state.record;
            let t59: i32 = 3;
            let t60: i32 = row;
            let t61 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t59).item(t60).build()?;
            return yield_at(state, 46, t61);
            }
            46 => {
            let r = &mut state.record;
            p = 43; continue;
            }
            43 => {
            let r = &mut state.record;
            if (cur_item(ctx, row)?.type_ == 1248) {
                r.melee_crit += 10;
                r.ranged_crit += 10;
                r.magic_crit += 10;
            }
            if (cur_item(ctx, row)?.type_ == 854) {
                r.discount_equipped = 1;
            }
            if (cur_item(ctx, row)?.type_ == 855) {
                r.has_lucky_coin = 1;
                r.has_luck_lucky_coin = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3033) {
                r.gold_ring = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3034) {
                r.gold_ring = 1;
                r.has_lucky_coin = 1;
                r.has_luck_lucky_coin = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3035) {
                r.gold_ring = 1;
                r.has_lucky_coin = 1;
                r.has_luck_lucky_coin = 1;
                r.discount_equipped = 1;
            }
            if (cur_item(ctx, row)?.type_ == 53) {
                r.has_jump_option_cloud = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3201) {
                r.has_jump_option_sail = 1;
            }
            if (cur_item(ctx, row)?.type_ == 54) {
                r.acc_run_speed = 6f32;
            }
            if (cur_item(ctx, row)?.type_ == 3068) {
                r.cordage = 1;
            }
            if (cur_item(ctx, row)?.type_ == 1579) {
                r.acc_run_speed = 6f32;
            }
            if (cur_item(ctx, row)?.type_ == 3200) {
                r.acc_run_speed = 6f32;
            }
            if (cur_item(ctx, row)?.type_ == 128) {
                r.vanity_rocket_boots = 1;
                r.rocket_boots = 1;
            }
            if (cur_item(ctx, row)?.type_ == 156) {
                r.no_knockback = 1;
            }
            if (cur_item(ctx, row)?.type_ == 158) {
                r.no_fall_dmg = 1;
                r.has_luck_lucky_horseshoe = 1;
            }
            if (cur_item(ctx, row)?.type_ == 934) {
                r.carpet = 1;
            }
            if (cur_item(ctx, row)?.type_ == 953) {
                r.spiked_boots += 1;
            }
            if (cur_item(ctx, row)?.type_ == 975) {
                r.spiked_boots += 1;
            }
            if (cur_item(ctx, row)?.type_ == 976) {
                r.spiked_boots += 2;
            }
            if (cur_item(ctx, row)?.type_ == 977) {
                r.dash_type = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3097) {
                r.dash_type = 2;
            }
            if (cur_item(ctx, row)?.type_ == 963) {
                r.black_belt = 1;
            }
            if (cur_item(ctx, row)?.type_ == 984) {
                r.black_belt = 1;
                r.dash_type = 1;
                r.spiked_boots = 2;
            }
            if (cur_item(ctx, row)?.type_ == 1131) {
                r.grav_control2 = 1;
            }
            if !((cur_item(ctx, row)?.type_ == 1132)) { p = 47; continue; }
            let t62: i32 = 5;
            let t63: i32 = row;
            let t64 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t62).item(t63).build()?;
            return yield_at(state, 48, t64);
            }
            48 => {
            let r = &mut state.record;
            p = 47; continue;
            }
            47 => {
            let r = &mut state.record;
            if !((cur_item(ctx, row)?.type_ == 1578)) { p = 49; continue; }
            let t65: i32 = 5;
            let t66: i32 = row;
            let t67 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t65).item(t66).build()?;
            return yield_at(state, 50, t67);
            }
            50 => {
            let r = &mut state.record;
            r.panic = 1;
            p = 49; continue;
            }
            49 => {
            let r = &mut state.record;
            if (cur_item(ctx, row)?.type_ == 3224) {
                r.endurance += 0.17f32;
            }
            if !((cur_item(ctx, row)?.type_ == 3223)) { p = 51; continue; }
            let t68: i32 = 7;
            let t69: i32 = row;
            let t70 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t68).item(t69).build()?;
            return yield_at(state, 52, t70);
            }
            52 => {
            let r = &mut state.record;
            p = 51; continue;
            }
            51 => {
            let r = &mut state.record;
            if (cur_item(ctx, row)?.type_ == 950) {
                r.ice_skate = 1;
            }
            if (cur_item(ctx, row)?.type_ == 159) {
                r.jump_boost = 1;
            }
            if (cur_item(ctx, row)?.type_ == 3225) {
                r.jump_boost = 1;
            }
            if (cur_item(ctx, row)?.type_ == 187) {
                r.acc_flipper = 1;
            }
            if (cur_item(ctx, row)?.type_ == 211) {
                r.auto_reuse_glove = 1;
                r.melee_speed += 0.12f32;
            }
            if (cur_item(ctx, row)?.type_ == 223) {
                let mut l_num4: f32 = 0.06f32;
                r.mana_cost -= l_num4;
            }
            if (cur_item(ctx, row)?.type_ == 285) {
                r.move_speed += 0.05f32;
            }
            if (cur_item(ctx, row)?.type_ == 212) {
                r.move_speed += 0.1f32;
            }
            if (cur_item(ctx, row)?.type_ == 267) {
                r.kill_guide = 1;
            }
            if (cur_item(ctx, row)?.type_ == 1307) {
                r.kill_clothier = 1;
            }
            if (cur_item(ctx, row)?.type_ == 193) {
                r.fire_walk = 1;
            }
            if (cur_item(ctx, row)?.type_ == 861) {
                r.acc_merman = 1;
                r.wolf_acc = 1;
                if hide {
                    r.hide_merman = 1;
                    r.hide_wolf = 1;
                }
            }
            if !((cur_item(ctx, row)?.type_ == 862)) { p = 53; continue; }
            let t71: i32 = 0;
            let t72: i32 = row;
            let t73 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t71).item(t72).build()?;
            return yield_at(state, 54, t73);
            }
            54 => {
            let r = &mut state.record;
            r.long_invince = 1;
            let t74: i32 = 2;
            let t75: i32 = row;
            let t76 = OutWriter::call(PLAYER_CALL_SET_ITEM_REFERENCE).int(t74).item(t75).build()?;
            return yield_at(state, 55, t76);
            }
            55 => {
            let r = &mut state.record;
            p = 53; continue;
            }
            53 => {
            let r = &mut state.record;
            if (cur_item(ctx, row)?.type_ == 860) {
                r.p_stone = 1;
            }
            if (cur_item(ctx, row)?.type_ == 863) {
                r.water_walk2 = 1;
            }
            if (cur_item(ctx, row)?.type_ == 907) {
                r.water_walk2 = 1;
                r.fire_walk = 1;
            }
            if (cur_item(ctx, row)?.type_ == 5044) {
                r.has_credits_scene_music_box = 1;
            }
            return equip::segment_next(state, SEGMENT_B);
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

    fn ids(calls: &[(i32, i32)]) -> Vec<i32> {
        calls.iter().map(|x| x.0).collect()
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

    fn run(t: i32, expert_only: u8, state: &mut PlayerState) -> (Result<PlayerCommand, i32>, Vec<(i32, i32)>) {
        let cells = items(t, -1, expert_only);
        let (ps, ns, pr) = tables_empty();
        let input = PlayerWorldInput::default();
        let ctx = PlayerContext { input: &input, players: &ps, npcs: &ns, projectiles: &pr, items: &cells };
        let mut rng = UnifiedRandom::new(1);
        drive(state, &ctx, &mut rng)
    }

    #[test]
    fn expert_only_item_returns_done_without_writes() {
        let mut state = state_for(0);
        let (c, calls) = run(3990, 1, &mut state);
        assert_eq!({ c.unwrap().kind }, { done().kind });
        assert!(calls.is_empty());
        assert_eq!({ state.record.acc_run_speed }, 0.0);
    }

    #[test]
    fn type_3990_writes_its_stats_then_hands_over_to_segment_b() {
        let mut state = state_for(0);
        let (c, calls) = run(3990, 0, &mut state);
        assert_eq!({ c.unwrap().kind }, equip::SEGMENT_NEXT);
        // The visible-accessory prologue (UpdateBootVisualEffects, UpdateFishingBobber) and ApplyShader run for every item.
        assert_eq!(ids(&calls), vec![PLAYER_CALL_UPDATE_BOOT_VISUAL_EFFECTS, PLAYER_CALL_UPDATE_FISHING_BOBBER, PLAYER_CALL_APPLY_SHADER]);
        assert_eq!({ state.record.acc_run_speed }, 6.0);
        assert_eq!({ state.record.auto_jump }, 1);
        assert_eq!({ state.record.extra_fall }, 10);
        assert!(({ state.record.jump_speed_boost } - 1.6f32).abs() < 1e-6);
    }

    #[test]
    fn ammo_cycling_is_a_call_then_the_native_damage_flag() {
        let mut state = state_for(0);
        let (c, calls) = run(6168, 0, &mut state);
        assert_eq!({ c.unwrap().kind }, equip::SEGMENT_NEXT);
        assert_eq!(ids(&calls), vec![PLAYER_CALL_UPDATE_BOOT_VISUAL_EFFECTS, PLAYER_CALL_UPDATE_FISHING_BOBBER, PLAYER_CALL_SET_AMMO_CYCLING_MODE, PLAYER_CALL_APPLY_SHADER]);
        assert_eq!(calls[2].1, 1); // AmmoSlots
        assert_eq!({ state.record.acc_ammo_cycler_damage }, 1);
    }

    #[test]
    fn light_along_mount_is_a_call_after_the_native_flag() {
        let mut state = state_for(0);
        let (c, calls) = run(5107, 0, &mut state);
        assert_eq!({ c.unwrap().kind }, equip::SEGMENT_NEXT);
        assert_eq!(ids(&calls), vec![PLAYER_CALL_UPDATE_BOOT_VISUAL_EFFECTS, PLAYER_CALL_UPDATE_FISHING_BOBBER, PLAYER_CALL_LIGHT_ALONG_MOUNT, PLAYER_CALL_APPLY_SHADER]);
        assert_eq!({ state.record.has_magiluminescence }, 1);
    }

    #[test]
    fn switch_case_4341_calls_the_stool_stats_then_continues() {
        let mut state = state_for(0);
        let (c, calls) = run(4341, 0, &mut state);
        assert_eq!({ c.unwrap().kind }, equip::SEGMENT_NEXT);
        assert_eq!(ids(&calls), vec![PLAYER_CALL_UPDATE_BOOT_VISUAL_EFFECTS, PLAYER_CALL_UPDATE_FISHING_BOBBER, PLAYER_CALL_SET_STOOL_STATS, PLAYER_CALL_APPLY_SHADER]);
    }
}
