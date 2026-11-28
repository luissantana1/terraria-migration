//! ABI 34 unit 31 `armor`. **Partly ported** (per-family routing, plan 58 / plans/player-abi34-brief.md "Unit 31").
//!
//! Entry 496 `GrantArmorBenefits(Item armorPiece)` (pristine Player.cs 13201-14050). Routing is per call: the bridge asks
//! [`armor_family`] for the item type and runs the native path only for family 1. Every other type keeps the managed body.
//!
//! Phase 1 (this family): the prologue's unconditional work (13203-13205 helper CALLs 484 and 485; 13219-13220
//! `statDefense`/`lifeRegen`; 13221 shield test), the 5001 test (13214-13218), and the 25-case switch (13225-13342).
//! NOT yet ported, and so NOT native: the 3017/3993 branch (13206-13213), which calls `DoBootsEffect` under a local-player
//! test. Items 3017 and 3993 therefore stay in family 0 until that CALL exists.
//!
//! Source (pristine Player.cs 13201-14050): the remaining `if` groups 13343-14050 are not ported.

use super::*;

/// Unit-level admission stays false: the unit is partly ported.
pub const ADMITTED: bool = false;

/// Entry 496 is admitted at entry level, so the bridge routes its calls here. Per-type routing is inside [`armor_family`].
pub fn admits(entry: i32) -> bool {
    ADMITTED || entry == PLAYER_ENTRY_GRANT_ARMOR_BENEFITS
}

/// Routing family of an armor item type: 1 = native (phase 1), 0 = managed. Rust answers; C# asks and counts only.
pub fn armor_family(item_type: i32) -> i32 {
    if SWITCH_TYPES.contains(&item_type) || item_type == 5001 { 1 } else { 0 }
}

/// Family-1 types in order: the 25 switch cases, then 5001. Index = position here.
pub const FAMILY1_TYPES: usize = 26;

fn family1_index(item_type: i32) -> Option<usize> {
    if item_type == 5001 { return Some(25); }
    SWITCH_TYPES.iter().position(|&c| c == item_type)
}

/// Native completions per family-1 type (ABI 34 apparatus, counting only: read by the census, nothing else reads it).
static NATIVE_BY_TYPE: [std::sync::atomic::AtomicU64; FAMILY1_TYPES] = [const { std::sync::atomic::AtomicU64::new(0) }; FAMILY1_TYPES];

/// Family-1 type at `index` (0..26), or 0 out of range. Lets the census list the families without a C# copy of the list.
pub fn family1_type(index: i32) -> i32 {
    if index == 25 { return 5001; }
    usize::try_from(index).ok().and_then(|i| SWITCH_TYPES.get(i).copied()).unwrap_or(0)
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
        PLAYER_ENTRY_GRANT_ARMOR_BENEFITS => grant_armor_benefits(state, ctx),
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
    }
}

/// `GrantArmorBenefits(Item armorPiece)`, phase 1 families only. Phases: 0 start, 1 after CALL 484, 2 after CALL 485.
fn grant_armor_benefits(state: &mut PlayerState, ctx: &PlayerContext) -> Result<PlayerCommand, i32> {
    match state.phase {
        0 => {
            // `Item armorPiece` arrives as an armor row in ints[0] (player.rs API table, entry 496).
            let row = state.args.ints[0];
            // A row with no item is not native's to decide: decline, and let the managed body run it.
            let Some(item) = ctx.item(row) else { return Err(PLAYER_ERR_DECLINED) };
            let ty = item.record.type_;
            if armor_family(ty) != 1 {
                return Err(PLAYER_ERR_DECLINED);
            }
            state.scratch[0] = row;
            state.scratch[1] = ty;
            // `int type = armorPiece.type;` then `RefreshInfoAccsFromItemType(type);` (13203-13204).
            yield_at(state, 1, OutWriter::call(PLAYER_CALL_REFRESH_INFO_ACCS_FROM_ITEM_TYPE).int(ty).build()?)
        }
        1 => {
            // `RefreshMechanicalAccsFromItemType(type);` (13205).
            let ty = state.scratch[1];
            yield_at(state, 2, OutWriter::call(PLAYER_CALL_REFRESH_MECHANICAL_ACCS_FROM_ITEM_TYPE).int(ty).build()?)
        }
        2 => {
            let row = state.scratch[0];
            let ty = state.scratch[1];
            let item = ctx.item(row).ok_or(PLAYER_ERR_TABLE)?;
            let r = &mut state.record;
            // 13214-13218: `if (armorPiece.type == 5001) { moveSpeed += 0.25f; moonLordLegs = true; }`
            if ty == 5001 {
                r.move_speed += 0.25f32;
                r.moon_lord_legs = 1;
            }
            // 13219-13220: unconditional.
            r.stat_defense += item.record.defense;
            r.life_regen += item.record.life_regen;
            // 13221-13224: `if (armorPiece.shieldSlot > 0) hasRaisableShield = true;`
            if item.record.shield_slot > 0 {
                r.has_raisable_shield = 1;
            }
            // 13225-13342: the switch, applied to the same record in source order. 5001 is not a switch case (its branch is
            // the 13214 test above), so the switch runs only for the 25 case types.
            if ty != 5001 && !apply_switch(r, ty) {
                return Err(PLAYER_ERR_NOT_ADMITTED);
            }
            count_native(ty);
            finish(state, done())
        }
        _ => Err(PLAYER_ERR_NOT_ADMITTED),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_one_is_exactly_the_switch_and_5001() {
        assert_eq!(SWITCH_TYPES.len(), 25);
        assert_eq!(armor_family(5001), 1);
        assert_eq!(armor_family(5007), 1);
        assert_eq!(armor_family(3882), 1);
        // 3017 and 3993 are the DoBootsEffect branch: not native yet.
        assert_eq!(armor_family(3017), 0);
        assert_eq!(armor_family(3993), 0);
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
