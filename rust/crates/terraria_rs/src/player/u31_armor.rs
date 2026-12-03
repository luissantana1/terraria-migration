//! ABI 34 unit 31 `armor`. **Ported** (plan 58 / plans/player-abi34-brief.md "Unit 31").
//!
//! Entry 496 `GrantArmorBenefits(Item armorPiece)` (pristine Player.cs 13201-14050), native for every item type. The method
//! branches only on `armorPiece.type` (besides the unconditional defense, lifeRegen and shield lines), so a type with no
//! group of its own runs the prologue and matches nothing, as in pristine.
//!
//! Phases: the prologue (13203-13205 helper CALLs 580 and 581), the 3017/3993 flower boots (13206-13213, CALL 590 when
//! local), 13214-13224 (5001, `statDefense`/`lifeRegen`, shield), the 25-case switch (13225-13342), the `if` groups
//! (13343-14050) and 5100's `SpawnHallucination` (CALL 595). A null `armorPiece` throws NullReferenceException at
//! `armorPiece.type` in pristine, and through CALL 630 here.

use super::*;

/// Admitted: the whole method is native or a CALL (integration gate, plan 58).
pub const ADMITTED: bool = true;

pub fn admits(entry: i32) -> bool {
    ADMITTED || entry == PLAYER_ENTRY_GRANT_ARMOR_BENEFITS
}

/// 1 for an item type with a group of its own in `GrantArmorBenefits` (counted per type by the census), else 0. Counting
/// only: every type runs native.
pub fn armor_family(item_type: i32) -> i32 {
    if SWITCH_TYPES.contains(&item_type) || item_type == 5001 || PHASE2_TYPES.contains(&item_type) || EXTRA_TYPES.contains(&item_type) { 1 } else { 0 }
}

/// Family-1 types in order: the 25 switch cases, then 5001 (index 25), then the phase 2 groups, then the extra types
/// (5100 spawn, 3017 and 3993 flower boots). Index = position here.
pub const SPAWN_HALLUCINATION_TYPE: i32 = 5100;
pub const FLOWER_TYPES: [i32; 2] = [3017, 3993];
pub const EXTRA_TYPES: [i32; 3] = [5100, 3017, 3993];
pub const FAMILY1_TYPES: usize = 26 + PHASE2_TYPES.len() + EXTRA_TYPES.len();

fn family1_index(item_type: i32) -> Option<usize> {
    if item_type == 5001 { return Some(25); }
    if let Some(i) = SWITCH_TYPES.iter().position(|&c| c == item_type) { return Some(i); }
    if let Some(i) = PHASE2_TYPES.iter().position(|&c| c == item_type) { return Some(26 + i); }
    EXTRA_TYPES.iter().position(|&c| c == item_type).map(|i| 26 + PHASE2_TYPES.len() + i)
}

/// Native completions per family-1 type (ABI 34 apparatus, counting only: read by the census, nothing else reads it).
static NATIVE_BY_TYPE: [std::sync::atomic::AtomicU64; FAMILY1_TYPES] = [const { std::sync::atomic::AtomicU64::new(0) }; FAMILY1_TYPES];

/// Family-1 type at `index` (0..26), or 0 out of range. Lets the census list the families without a C# copy of the list.
pub fn family1_type(index: i32) -> i32 {
    let Ok(i) = usize::try_from(index) else { return 0 };
    if i < 25 { return SWITCH_TYPES[i]; }
    if i == 25 { return 5001; }
    let p2 = i - 26;
    if p2 < PHASE2_TYPES.len() { return PHASE2_TYPES[p2]; }
    EXTRA_TYPES.get(p2 - PHASE2_TYPES.len()).copied().unwrap_or(0)
}

/// Native completions of family-1 type `item_type` (0 for any other type).
pub fn native_completions(item_type: i32) -> u64 {
    family1_index(item_type).map_or(0, |i| NATIVE_BY_TYPE[i].load(std::sync::atomic::Ordering::Relaxed))
}

/// Counted only on a successful native completion, after the whole call has run.
fn count_native(item_type: i32) {
    if let Some(i) = family1_index(item_type) {
        NATIVE_BY_TYPE[i].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

pub fn advance(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    let _ = (&host, &rng);
    match state.args.kind as i32 {
        PLAYER_ENTRY_GRANT_ARMOR_BENEFITS => grant_armor_benefits(state, host, ctx, rng),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `GrantArmorBenefits(Item armorPiece)`, phase 1 families only. Phases: 0 start, 1 after CALL 484, 2 after CALL 485.
fn grant_armor_benefits(state: &mut PlayerState, host: Option<&PlayerHostResult>, ctx: &PlayerContext, rng: &mut UnifiedRandom) -> Result<PlayerCommand, i32> {
    use super::hooks;
    loop {
        match state.phase {
            hooks::HOOK_PHASE..=hooks::HOOK_PHASE_END => {
                let hook = hooks::ARMOR_PIECE_HOOKS.get(hooks::key(state)).ok_or(PLAYER_ERR_BAD_STATE)?;
                return match hooks::step(hook, state, host, ctx, rng)? {
                    Some(c) => Ok(c),
                    None => finish(state, done()),
                };
            }
            0 => {
                // `Item armorPiece` arrives as an armor row in ints[0] (player.rs API table, entry 496).
                let row = state.args.ints[0];
                // A null `armorPiece` (row -1): pristine throws at `armorPiece.type`, before any side effect.
                let Some(item) = ctx.item(row) else {
                    return yield_at(state, 9, OutWriter::call(PLAYER_CALL_THROW_PRISTINE).int(PLAYER_THROW_NULL_REFERENCE).build()?);
                };
                let ty = item.record.type_;
                state.scratch[0] = row;
                state.scratch[1] = ty;
                // `int type = armorPiece.type;` then `RefreshInfoAccsFromItemType(type);` (13203-13204).
                // Native (ABI 34 gate I7 audit): unit 30's Refresh helpers, no CALL 580.
                super::u30_equips::refresh_info_accs(&mut state.record, ty);
                state.phase = 1;
                continue;
            }
            1 => {
                // `RefreshMechanicalAccsFromItemType(type);` (13205), native (no CALL 581).
                let ty = state.scratch[1];
                super::u30_equips::refresh_mechanical_accs(&mut state.record, ty);
                state.phase = 2;
                continue;
            }
            2 => {
                let ty = state.scratch[1];
                // A registered hook replaces the type's statements (platform step 0b, `player::hooks`); the
                // unconditional lines (13219-13224) still run first.
                if let Some(hook) = hooks::ARMOR_PIECE_HOOKS.get(ty) {
                    let item = ctx.item(state.scratch[0]).ok_or(PLAYER_ERR_TABLE)?;
                    unconditional(&mut state.record, &item.record);
                    return match hooks::start(ty, hook, state, ctx, rng)? {
                        Some(c) => Ok(c),
                        None => finish(state, done()),
                    };
                }
                // 13206-13213: `if (type == 3017 || type == 3993) { flowerBoots = true; if (whoAmI == Main.myPlayer) DoBootsEffect(flowers); }`
                state.phase = 3;
                if FLOWER_TYPES.contains(&ty) {
                    state.record.flower_boots = 1;
                    if state.record.who_am_i == ctx.input.my_player {
                        return yield_at(state, 3, OutWriter::call(PLAYER_CALL_DO_BOOTS_FLOWERS).build()?);
                    }
                }
            }
            3 => {
                let row = state.scratch[0];
                let ty = state.scratch[1];
                let item = ctx.item(row).ok_or(PLAYER_ERR_TABLE)?;
                let r = &mut state.record;
                // 13214-13218: `if (armorPiece.type == 5001) { moveSpeed += 0.25f; moonLordLegs = true; }`
                if ty == 5001 {
                    r.move_speed += 0.25f32;
                    r.moon_lord_legs = 1;
                }
                unconditional(r, &item.record);
                // 13225-13342: the switch. 5001 is not a switch case, so the switch runs only for the 25 case types.
                if SWITCH_TYPES.contains(&ty) && !apply_switch(r, ty) {
                    return Err(PLAYER_ERR_NOT_ADMITTED);
                }
                // 13343-14050: the phase 2 groups, in source order.
                if PHASE2_TYPES.contains(&ty) {
                    let tenth = ctx.input.has(PLAYER_WORLD_TENTH_ANNIVERSARY);
                    if !apply_phase2(r, ty, tenth) {
                        return Err(PLAYER_ERR_NOT_ADMITTED);
                    }
                }
                // Group 5100 (13343-13346): `SpawnHallucination(armorPiece);`, a managed call that takes the item.
                if ty == SPAWN_HALLUCINATION_TYPE {
                    state.phase = 4;
                    // The entry SpawnHallucination (489, native since I4): a nested native entry call (no CALL 595).
                    return yield_at(state, 4, OutWriter::call_entry(PLAYER_ENTRY_SPAWN_HALLUCINATION).item(row).build()?);
                }
                state.phase = 5;
            }
            4 => {
                // Back from SpawnHallucination; nothing else in its group.
                state.phase = 5;
            }
            5 => {
                count_native(state.scratch[1]);
                return finish(state, done());
            }
            // After CALL 630 the host throws; nothing resumes here.
            9 => return Err(PLAYER_ERR_BAD_STATE),
            _ => return Err(PLAYER_ERR_NOT_ADMITTED),
        }
    }
}

/// 13219-13224, for every armor piece: `statDefense += defense; lifeRegen += lifeRegen;` and
/// `if (armorPiece.shieldSlot > 0) hasRaisableShield = true;`.
fn unconditional(r: &mut PlayerRecord, item: &ItemRecord) {
    r.stat_defense += item.defense;
    r.life_regen += item.life_regen;
    if item.shield_slot > 0 {
        r.has_raisable_shield = 1;
    }
}

// generated from pristine Player.cs 13225-13342 (25 cases)
pub const SWITCH_TYPES: [i32; 25] = [5007, 3797, 3798, 3799, 3800, 3801, 3802, 3806, 3807, 3808, 3803, 3804, 3805, 3871, 3872, 3873, 3874, 3875, 3876, 3877, 3878, 3879, 3880, 3881, 3882];
/// Applies the switch for `item_type`. Returns false if the type is not one of the switch cases.
pub fn apply_switch(r: &mut PlayerRecord, item_type: i32) -> bool {
    match item_type {
        5007 => {
            r.dead_mans_sweater = 1;
        }
        3797 => {
            r.max_turrets += 1;
            r.mana_cost -= 0.1f32;
            r.magic_damage += 0.1f32;
        }
        3798 => {
            r.magic_damage += 0.1f32;
            r.minion_damage += 0.2f32;
        }
        3799 => {
            r.minion_damage += 0.1f32;
            r.magic_crit += 20;
            r.move_speed += 0.2f32;
        }
        3800 => {
            r.max_turrets += 1;
            r.life_regen += 4;
        }
        3801 => {
            r.melee_damage += 0.15f32;
            r.minion_damage += 0.15f32;
        }
        3802 => {
            r.minion_damage += 0.15f32;
            r.melee_crit += 15;
            r.move_speed += 0.15f32;
        }
        3806 => {
            r.max_turrets += 1;
            r.melee_speed += 0.2f32;
        }
        3807 => {
            r.melee_damage += 0.2f32;
            r.minion_damage += 0.2f32;
        }
        3808 => {
            r.minion_damage += 0.1f32;
            r.melee_crit += 15;
            r.move_speed += 0.2f32;
        }
        3803 => {
            r.max_turrets += 1;
            r.ranged_crit += 10;
        }
        3804 => {
            r.ranged_damage += 0.2f32;
            r.minion_damage += 0.2f32;
            r.huntress_ammo_cost90 = 1;
        }
        3805 => {
            r.minion_damage += 0.1f32;
            r.move_speed += 0.2f32;
        }
        3871 => {
            r.max_turrets += 2;
            r.melee_damage += 0.1f32;
            r.minion_damage += 0.1f32;
        }
        3872 => {
            r.minion_damage += 0.3f32;
            r.life_regen += 8;
        }
        3873 => {
            r.minion_damage += 0.2f32;
            r.melee_crit += 20;
            r.move_speed += 0.2f32;
        }
        3874 => {
            r.max_turrets += 2;
            r.magic_damage += 0.15f32;
            r.minion_damage += 0.15f32;
        }
        3875 => {
            r.minion_damage += 0.25f32;
            r.magic_damage += 0.1f32;
            r.mana_cost -= 0.15f32;
        }
        3876 => {
            r.minion_damage += 0.2f32;
            r.magic_crit += 25;
            r.move_speed += 0.2f32;
        }
        3877 => {
            r.max_turrets += 2;
            r.minion_damage += 0.1f32;
            r.ranged_crit += 10;
        }
        3878 => {
            r.minion_damage += 0.25f32;
            r.ranged_damage += 0.25f32;
            r.ammo_cost80 = 1;
        }
        3879 => {
            r.minion_damage += 0.25f32;
            r.ranged_crit += 10;
            r.move_speed += 0.2f32;
        }
        3880 => {
            r.max_turrets += 2;
            r.minion_damage += 0.2f32;
            r.melee_damage += 0.2f32;
        }
        3881 => {
            r.melee_speed += 0.2f32;
            r.melee_crit += 5;
            r.minion_damage += 0.2f32;
        }
        3882 => {
            r.minion_damage += 0.2f32;
            r.melee_crit += 20;
            r.move_speed += 0.3f32;
        }
        _ => return false,
    }
    true
}

pub const PHASE2_TYPES: [i32; 159] = [100, 101, 102, 123, 124, 125, 151, 152, 153, 228, 229, 230, 231, 232, 233, 238, 256, 257, 258, 268, 371, 372, 373, 374, 375, 376, 377, 378, 379, 380, 400, 401, 402, 403, 404, 410, 411, 551, 552, 553, 558, 559, 684, 685, 686, 792, 793, 794, 956, 957, 958, 959, 960, 961, 962, 1001, 1002, 1003, 1004, 1005, 1158, 1159, 1160, 1161, 1205, 1206, 1207, 1208, 1209, 1210, 1211, 1212, 1213, 1214, 1215, 1216, 1217, 1218, 1219, 1282, 1283, 1284, 1285, 1286, 1287, 1316, 1317, 1318, 1504, 1505, 1546, 1547, 1548, 1549, 1550, 1832, 1833, 1834, 2189, 2199, 2200, 2201, 2202, 2275, 2277, 2279, 2361, 2362, 2363, 2367, 2368, 2369, 2370, 2371, 2372, 2757, 2758, 2759, 2760, 2761, 2762, 2763, 2764, 2765, 3109, 3212, 3266, 3267, 3268, 3374, 3375, 3376, 3381, 3382, 3383, 3770, 3776, 3777, 3778, 4008, 4256, 4404, 4873, 4896, 4897, 4898, 4899, 4900, 4901, 4982, 4983, 4984, 5068, 5524, 5589, 5590, 5591, 5592, 5593];
// generated from pristine Player.cs 13343-14050 (phase 2). Groups in source order; a type may match several groups.
pub fn apply_phase2(r: &mut PlayerRecord, ty: i32, tenth: bool) -> bool {
    let mut matched = false;
    if ty == 268 {
        matched = true;
        r.acc_diving_helm = 1;
    }
    if ty == 238 {
        matched = true;
        r.magic_damage += 0.05f32;
        if tenth {
        r.max_minions += 1;
        }
    }
    if ty == 3770 {
        matched = true;
        r.slow_fall = 1;
    }
    if ty == 4404 {
        matched = true;
        r.can_float_in_water = 1;
    }
    if ty == 3776 {
        matched = true;
        r.magic_damage += 0.15f32;
        r.minion_damage += 0.15f32;
    }
    if ty == 3777 {
        matched = true;
        r.stat_mana_max2 += 40;
        r.minion_damage += 0.1f32;
        r.max_minions += 1;
    }
    if ty == 3778 {
        matched = true;
        r.stat_mana_max2 += 40;
        r.magic_damage += 0.1f32;
        r.max_minions += 1;
    }
    if ty == 3212 {
        matched = true;
        let num: i32 = 5;
        r.armor_penetration += num;
    }
    if ty == 2277 {
        matched = true;
        r.magic_damage += 0.05f32;
        r.melee_damage += 0.05f32;
        r.ranged_damage += 0.05f32;
        r.minion_damage += 0.05f32;
        r.magic_crit += 5;
        r.ranged_crit += 5;
        r.melee_crit += 5;
        r.melee_speed += 0.1f32;
        r.move_speed += 0.1f32;
    }
    if ty == 2279 {
        matched = true;
        r.magic_damage += 0.06f32;
        r.magic_crit += 6;
        r.mana_cost -= 0.1f32;
    }
    if ty == 3109 || ty == 4008 {
        matched = true;
        r.night_vision = 1;
    }
    if ty == 256 || ty == 257 || ty == 258 {
        matched = true;
        r.ranged_crit += 3;
        r.melee_crit += 3;
        r.magic_crit += 3;
    }
    if ty == 3374 {
        matched = true;
        r.ranged_crit += 4;
    }
    if ty == 3375 {
        matched = true;
        r.ranged_damage += 0.05f32;
    }
    if ty == 3376 {
        matched = true;
        r.ranged_crit += 4;
    }
    if ty == 151 || ty == 959 || ty == 152 || ty == 153 {
        matched = true;
        r.ranged_damage += 0.05f32;
    }
    if ty == 2275 {
        matched = true;
        r.magic_damage += 0.06f32;
        r.magic_crit += 6;
    }
    if ty == 123 || ty == 124 || ty == 125 {
        matched = true;
        r.magic_damage += 0.09f32;
    }
    if ty == 228 || ty == 960 {
        matched = true;
        r.stat_mana_max2 += 40;
        r.magic_crit += 6;
    }
    if ty == 229 || ty == 961 {
        matched = true;
        r.stat_mana_max2 += 20;
        r.magic_damage += 0.06f32;
    }
    if ty == 230 || ty == 962 {
        matched = true;
        r.stat_mana_max2 += 20;
        r.magic_crit += 6;
    }
    if ty == 100 || ty == 101 || ty == 102 {
        matched = true;
        r.magic_crit += 5;
        r.melee_crit += 5;
        r.ranged_crit += 5;
    }
    if ty == 956 || ty == 957 || ty == 958 {
        matched = true;
        r.magic_crit += 5;
        r.melee_crit += 5;
        r.ranged_crit += 5;
    }
    if ty == 792 || ty == 793 || ty == 794 {
        matched = true;
        r.melee_damage += 0.03f32;
        r.ranged_damage += 0.03f32;
        r.magic_damage += 0.03f32;
        r.minion_damage += 0.03f32;
    }
    if ty == 231 {
        matched = true;
        r.melee_crit += 7;
    }
    if ty == 232 {
        matched = true;
        r.melee_damage += 0.07f32;
    }
    if ty == 233 {
        matched = true;
        r.melee_speed += 0.07f32;
    }
    if ty == 371 {
        matched = true;
        r.magic_crit += 9;
        r.magic_damage += 0.1f32;
        r.stat_mana_max2 += 40;
    }
    if ty == 372 {
        matched = true;
        r.move_speed += 0.1f32;
        r.melee_damage += 0.15f32;
    }
    if ty == 373 {
        matched = true;
        r.ranged_damage += 0.1f32;
        r.ranged_crit += 10;
    }
    if ty == 374 {
        matched = true;
        r.magic_crit += 5;
        r.melee_crit += 5;
        r.ranged_crit += 5;
    }
    if ty == 375 {
        matched = true;
        r.ranged_damage += 0.03f32;
        r.melee_damage += 0.03f32;
        r.magic_damage += 0.03f32;
        r.minion_damage += 0.03f32;
        r.move_speed += 0.1f32;
    }
    if ty == 376 {
        matched = true;
        r.magic_damage += 0.15f32;
        r.stat_mana_max2 += 60;
    }
    if ty == 377 {
        matched = true;
        r.melee_crit += 8;
        r.melee_damage += 0.1f32;
    }
    if ty == 378 {
        matched = true;
        r.ranged_damage += 0.12f32;
        r.ranged_crit += 7;
    }
    if ty == 379 {
        matched = true;
        r.ranged_damage += 0.07f32;
        r.melee_damage += 0.07f32;
        r.magic_damage += 0.07f32;
        r.minion_damage += 0.07f32;
    }
    if ty == 380 {
        matched = true;
        r.magic_crit += 10;
        r.melee_crit += 10;
        r.ranged_crit += 10;
    }
    if ty == 2367 || ty == 2368 || ty == 2369 || ty == 5591 || ty == 5592 || ty == 5593 {
        matched = true;
        r.fishing_skill += 5;
    }
    if ty == 400 {
        matched = true;
        r.magic_damage += 0.12f32;
        r.magic_crit += 12;
        r.stat_mana_max2 += 80;
    }
    if ty == 401 {
        matched = true;
        r.melee_crit += 7;
        r.melee_damage += 0.14f32;
    }
    if ty == 402 {
        matched = true;
        r.ranged_damage += 0.14f32;
        r.ranged_crit += 10;
    }
    if ty == 403 {
        matched = true;
        r.ranged_damage += 0.08f32;
        r.melee_damage += 0.08f32;
        r.magic_damage += 0.08f32;
        r.minion_damage += 0.08f32;
    }
    if ty == 404 {
        matched = true;
        r.magic_crit += 7;
        r.melee_crit += 7;
        r.ranged_crit += 7;
        r.move_speed += 0.05f32;
    }
    if ty == 1205 {
        matched = true;
        r.melee_damage += 0.12f32;
        r.melee_speed += 0.12f32;
    }
    if ty == 1206 {
        matched = true;
        r.ranged_damage += 0.09f32;
        r.ranged_crit += 9;
    }
    if ty == 1207 {
        matched = true;
        r.magic_damage += 0.09f32;
        r.magic_crit += 9;
        r.stat_mana_max2 += 60;
    }
    if ty == 1208 {
        matched = true;
        r.melee_damage += 0.03f32;
        r.ranged_damage += 0.03f32;
        r.magic_damage += 0.03f32;
        r.minion_damage += 0.03f32;
        r.magic_crit += 2;
        r.melee_crit += 2;
        r.ranged_crit += 2;
    }
    if ty == 1209 {
        matched = true;
        r.melee_damage += 0.02f32;
        r.ranged_damage += 0.02f32;
        r.magic_damage += 0.02f32;
        r.minion_damage += 0.02f32;
        r.magic_crit += 1;
        r.melee_crit += 1;
        r.ranged_crit += 1;
    }
    if ty == 1210 {
        matched = true;
        r.melee_damage += 0.11f32;
        r.melee_speed += 0.11f32;
        r.move_speed += 0.07f32;
    }
    if ty == 1211 {
        matched = true;
        r.ranged_crit += 15;
        r.move_speed += 0.08f32;
    }
    if ty == 1212 {
        matched = true;
        r.magic_crit += 18;
        r.stat_mana_max2 += 80;
    }
    if ty == 1213 {
        matched = true;
        r.magic_crit += 6;
        r.melee_crit += 6;
        r.ranged_crit += 6;
    }
    if ty == 1214 {
        matched = true;
        r.move_speed += 0.11f32;
        r.melee_damage += 0.08f32;
        r.ranged_damage += 0.08f32;
        r.magic_damage += 0.08f32;
        r.minion_damage += 0.08f32;
    }
    if ty == 1215 {
        matched = true;
        r.melee_damage += 0.09f32;
        r.melee_crit += 9;
        r.melee_speed += 0.09f32;
    }
    if ty == 1216 {
        matched = true;
        r.ranged_damage += 0.16f32;
        r.ranged_crit += 7;
    }
    if ty == 1217 {
        matched = true;
        r.magic_damage += 0.16f32;
        r.magic_crit += 7;
        r.stat_mana_max2 += 100;
    }
    if ty == 1218 {
        matched = true;
        r.melee_damage += 0.04f32;
        r.ranged_damage += 0.04f32;
        r.magic_damage += 0.04f32;
        r.minion_damage += 0.04f32;
        r.magic_crit += 3;
        r.melee_crit += 3;
        r.ranged_crit += 3;
    }
    if ty == 1219 {
        matched = true;
        r.melee_damage += 0.03f32;
        r.ranged_damage += 0.03f32;
        r.magic_damage += 0.03f32;
        r.minion_damage += 0.03f32;
        r.magic_crit += 3;
        r.melee_crit += 3;
        r.ranged_crit += 3;
        r.move_speed += 0.06f32;
    }
    if ty == 558 || ty == 4898 {
        matched = true;
        r.magic_damage += 0.12f32;
        r.magic_crit += 12;
        r.stat_mana_max2 += 100;
    }
    if ty == 559 || ty == 4896 {
        matched = true;
        r.melee_crit += 10;
        r.melee_damage += 0.1f32;
        r.melee_speed += 0.1f32;
    }
    if ty == 553 || ty == 4897 {
        matched = true;
        r.ranged_damage += 0.15f32;
        r.ranged_crit += 8;
    }
    if ty == 4873 || ty == 4899 {
        matched = true;
        r.minion_damage += 0.1f32;
        r.max_minions += 1;
    }
    if ty == 551 || ty == 4900 {
        matched = true;
        r.magic_crit += 7;
        r.melee_crit += 7;
        r.ranged_crit += 7;
    }
    if ty == 552 || ty == 4901 {
        matched = true;
        r.ranged_damage += 0.07f32;
        r.melee_damage += 0.07f32;
        r.magic_damage += 0.07f32;
        r.minion_damage += 0.07f32;
        r.move_speed += 0.08f32;
    }
    if ty == 4982 {
        matched = true;
        r.ranged_crit += 5;
        r.melee_crit += 5;
        r.magic_crit += 5;
        r.mana_cost -= 0.1f32;
    }
    if ty == 4983 {
        matched = true;
        r.ranged_damage += 0.05f32;
        r.melee_damage += 0.05f32;
        r.magic_damage += 0.05f32;
        r.minion_damage += 0.05f32;
        r.huntress_ammo_cost90 = 1;
    }
    if ty == 4984 {
        matched = true;
        r.melee_speed += 0.1f32;
        r.move_speed += 0.2f32;
    }
    if ty == 1001 {
        matched = true;
        r.melee_damage += 0.16f32;
        r.melee_crit += 6;
    }
    if ty == 1002 {
        matched = true;
        r.ranged_damage += 0.16f32;
        r.chloro_ammo_cost80 = 1;
    }
    if ty == 1003 {
        matched = true;
        r.magic_damage += 0.16f32;
        r.stat_mana_max2 += 80;
        r.mana_cost -= 0.17f32;
    }
    if ty == 5524 {
        matched = true;
        r.minion_damage += 0.16f32;
        r.max_minions += 1;
    }
    if ty == 1004 {
        matched = true;
        r.melee_damage += 0.05f32;
        r.magic_damage += 0.05f32;
        r.ranged_damage += 0.05f32;
        r.minion_damage += 0.05f32;
        r.magic_crit += 7;
        r.melee_crit += 7;
        r.ranged_crit += 7;
    }
    if ty == 1005 {
        matched = true;
        r.magic_crit += 8;
        r.melee_crit += 8;
        r.ranged_crit += 8;
        r.move_speed += 0.05f32;
    }
    if ty == 2189 {
        matched = true;
        r.stat_mana_max2 += 60;
        r.mana_cost -= 0.13f32;
        r.magic_damage += 0.1f32;
        r.magic_crit += 10;
    }
    if ty == 1504 {
        matched = true;
        r.magic_damage += 0.07f32;
        r.magic_crit += 7;
    }
    if ty == 1505 {
        matched = true;
        r.magic_damage += 0.08f32;
        r.move_speed += 0.08f32;
    }
    if ty == 1546 {
        matched = true;
        r.ranged_crit += 5;
        r.arrow_damage *= 1.12f32;
    }
    if ty == 1547 {
        matched = true;
        r.ranged_crit += 5;
        r.bullet_damage *= 1.12f32;
    }
    if ty == 1548 {
        matched = true;
        r.ranged_crit += 5;
        r.rocket_damage *= 1.12f32;
    }
    if ty == 1549 {
        matched = true;
        r.ranged_crit += 13;
        r.ranged_damage += 0.13f32;
        r.ammo_cost80 = 1;
    }
    if ty == 1550 {
        matched = true;
        r.ranged_crit += 7;
        r.move_speed += 0.12f32;
    }
    if ty == 1282 {
        matched = true;
        r.stat_mana_max2 += 20;
        r.mana_cost -= 0.05f32;
    }
    if ty == 1283 {
        matched = true;
        r.stat_mana_max2 += 40;
        r.mana_cost -= 0.07f32;
    }
    if ty == 1284 {
        matched = true;
        r.stat_mana_max2 += 40;
        r.mana_cost -= 0.09f32;
    }
    if ty == 1285 {
        matched = true;
        r.stat_mana_max2 += 60;
        r.mana_cost -= 0.11f32;
    }
    if ty == 1286 || ty == 4256 {
        matched = true;
        r.stat_mana_max2 += 60;
        r.mana_cost -= 0.13f32;
    }
    if ty == 1287 {
        matched = true;
        r.stat_mana_max2 += 80;
        r.mana_cost -= 0.15f32;
    }
    if ty == 1316 || ty == 1317 || ty == 1318 {
        matched = true;
        r.aggro += 250;
    }
    if ty == 1316 {
        matched = true;
        r.melee_damage += 0.06f32;
    }
    if ty == 1317 {
        matched = true;
        r.melee_damage += 0.08f32;
        r.melee_crit += 8;
    }
    if ty == 1318 {
        matched = true;
        r.melee_crit += 4;
    }
    if ty == 2199 || ty == 2202 {
        matched = true;
        r.aggro += 250;
    }
    if ty == 2201 {
        matched = true;
        r.aggro += 400;
    }
    if ty == 2199 {
        matched = true;
        r.melee_damage += 0.06f32;
    }
    if ty == 2200 {
        matched = true;
        r.melee_damage += 0.08f32;
        r.melee_crit += 8;
        r.melee_speed += 0.06f32;
        r.move_speed += 0.06f32;
    }
    if ty == 2201 {
        matched = true;
        r.melee_damage += 0.05f32;
        r.melee_crit += 5;
    }
    if ty == 2202 {
        matched = true;
        r.melee_speed += 0.06f32;
        r.move_speed += 0.06f32;
    }
    if ty == 684 {
        matched = true;
        r.ranged_damage += 0.16f32;
        r.melee_damage += 0.16f32;
    }
    if ty == 685 {
        matched = true;
        r.melee_crit += 11;
        r.ranged_crit += 11;
    }
    if ty == 686 {
        matched = true;
        r.move_speed += 0.08f32;
        r.melee_speed += 0.1f32;
    }
    if ty == 5068 {
        matched = true;
        r.max_minions += 1;
        r.minion_damage += 0.05f32;
    }
    if ty == 2361 {
        matched = true;
        r.max_minions += 1;
        r.minion_damage += 0.04f32;
    }
    if ty == 2362 {
        matched = true;
        r.max_minions += 1;
        r.minion_damage += 0.04f32;
    }
    if ty == 2363 {
        matched = true;
        r.minion_damage += 0.05f32;
    }
    if ty == 3266 {
        matched = true;
        r.minion_damage += 0.08f32;
    }
    if ty == 3267 {
        matched = true;
        r.max_minions += 1;
    }
    if ty == 3268 {
        matched = true;
        r.minion_damage += 0.08f32;
    }
    if ty == 410 || ty == 411 || ty == 5589 || ty == 5590 {
        matched = true;
        r.pick_speed -= 0.1f32;
    }
    if (ty >= 1158 && ty <= 1161) {
        matched = true;
        r.max_minions += 1;
    }
    if ty == 1159 {
        matched = true;
        r.whip_range_multiplier += 0.1f32;
    }
    if (ty >= 1159 && ty <= 1161) {
        matched = true;
        r.minion_damage += 0.1f32;
    }
    if (ty >= 2370 && ty <= 2371) {
        matched = true;
        r.minion_damage += 0.05f32;
        r.max_minions += 1;
    }
    if ty == 2372 {
        matched = true;
        r.minion_damage += 0.06f32;
        r.max_minions += 1;
    }
    if ty == 3381 {
        matched = true;
        r.max_minions += 1;
        r.max_turrets += 1;
        r.minion_damage += 0.22f32;
    }
    if ty == 3382 || ty == 3383 {
        matched = true;
        r.max_minions += 2;
        r.whip_range_multiplier += 0.15f32;
        r.minion_damage += 0.22f32;
    }
    if ty == 2763 {
        matched = true;
        r.aggro += 300;
        r.melee_crit += 26;
        r.life_regen += 2;
    }
    if ty == 2764 {
        matched = true;
        r.aggro += 300;
        r.melee_damage += 0.29f32;
        r.life_regen += 2;
    }
    if ty == 2765 {
        matched = true;
        r.aggro += 300;
        r.melee_speed += 0.15f32;
        r.move_speed += 0.15f32;
        r.life_regen += 2;
    }
    if ty == 2757 {
        matched = true;
        r.ranged_crit += 7;
        r.ranged_damage += 0.16f32;
    }
    if ty == 2758 {
        matched = true;
        r.ammo_cost75 = 1;
        r.ranged_crit += 12;
        r.ranged_damage += 0.12f32;
    }
    if ty == 2759 {
        matched = true;
        r.ranged_crit += 8;
        r.ranged_damage += 0.08f32;
        r.move_speed += 0.1f32;
    }
    if ty == 2760 {
        matched = true;
        r.stat_mana_max2 += 60;
        r.mana_cost -= 0.15f32;
        r.magic_crit += 7;
        r.magic_damage += 0.07f32;
    }
    if ty == 2761 {
        matched = true;
        r.magic_damage += 0.09f32;
        r.magic_crit += 9;
    }
    if ty == 2762 {
        matched = true;
        r.move_speed += 0.1f32;
        r.magic_damage += 0.1f32;
    }
    if ty == 1832 {
        matched = true;
        r.max_minions += 1;
        r.minion_damage += 0.11f32;
    }
    if ty == 1833 {
        matched = true;
        r.max_minions += 2;
        r.minion_damage += 0.11f32;
    }
    if ty == 1834 {
        matched = true;
        r.move_speed += 0.2f32;
        r.max_minions += 1;
        r.minion_damage += 0.11f32;
    }
    matched
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_one_is_exactly_the_switch_and_5001() {
        assert_eq!(SWITCH_TYPES.len(), 25);
        assert_eq!(armor_family(5001), 1);
        assert_eq!(armor_family(5007), 1);
        assert_eq!(armor_family(3882), 1);
        // 3017 and 3993 (flower boots, CALL 590) and 5100 (spawn, CALL 595) are native.
        assert_eq!(armor_family(3017), 1);
        assert_eq!(armor_family(3993), 1);
        assert_eq!(armor_family(5100), 1);
        assert_eq!(armor_family(1), 0);
    }

    #[test]
    fn switch_applies_only_its_own_case() {
        let mut r = PlayerRecord::default();
        assert!(apply_switch(&mut r, 3797));
        assert_eq!(({ r.max_turrets }, { r.mana_cost }, { r.magic_damage }), (1, -0.1f32, 0.1f32));
        let mut none = PlayerRecord::default();
        assert!(!apply_switch(&mut none, 1));
        assert_eq!({ none.max_turrets }, 0);
    }
}
