//! ABI 34 gate I5b (plans/58): the plain set-bonus effects of `ArmorSetBonuses.Benefits` (pristine
//! DataStructures/ArmorSetBonuses.cs), generated from the pristine text by a script (not committed). Each
//! `Benefits` method whose statements are field writes only. The effects with managed statements are in
//! `u34_sets.rs`. Field names are the record fields (camelCase -> snake_case).

use super::PlayerRecord;
use super::set_bit;

/// Runs the plain effect of benefit `b` (an index into `ARMOR_SET_BENEFITS`). Returns false when `b` is a managed effect.
pub fn plain_effect(r: &mut PlayerRecord, b: usize) -> bool {
    match b {
        0 => { // Tiki
            r.max_minions += 1;
            r.whip_range_multiplier += 0.2f32;
        }
        1 => { // Spooky
            r.minion_damage += 0.25f32;
        }
        3 => { // Spider
            r.minion_damage += 0.12f32;
        }
        9 => { // SquireTier2
            r.set_squire_t2 = 1;
            r.max_turrets += 1;
        }
        10 => { // ApprenticeTier2
            r.set_apprentice_t2 = 1;
            r.max_turrets += 1;
        }
        11 => { // HuntressTier2
            r.set_huntress_t2 = 1;
            r.max_turrets += 1;
        }
        12 => { // MonkTier2
            r.set_monk_t2 = 1;
            r.max_turrets += 1;
        }
        13 => { // SquireTier3
            r.set_squire_t3 = 1;
            r.set_squire_t2 = 1;
            r.max_turrets += 1;
        }
        14 => { // ApprenticeTier3
            r.set_apprentice_t3 = 1;
            r.set_apprentice_t2 = 1;
            r.max_turrets += 1;
        }
        15 => { // HuntressTier3
            r.set_huntress_t3 = 1;
            r.set_huntress_t2 = 1;
            r.max_turrets += 1;
        }
        16 => { // MonkTier3
            r.set_monk_t3 = 1;
            r.set_monk_t2 = 1;
            r.max_turrets += 1;
        }
        21 => { // Angler
            r.angler_set_spawn_reduction = 1;
        }
        22 => { // Cactus
            r.cactus_thorns = 1;
        }
        23 => { // Turtle
            r.endurance += 0.15f32;
            r.thorns = 1.0f32;
            r.turtle_thorns = 1;
        }
        24 => { // CobaltCaster
            r.mana_cost -= 0.14f32;
        }
        25 => { // CobaltMelee
            r.melee_speed += 0.15f32;
        }
        26 => { // CobaltRanged
            r.ammo_cost80 = 1;
        }
        27 => { // MythrilCaster
            r.mana_cost -= 0.17f32;
        }
        28 => { // MythrilMelee
            r.melee_crit += 10;
        }
        29 => { // MythrilRanged
            r.ammo_cost80 = 1;
        }
        30 => { // AdamantiteCaster
            r.mana_cost -= 0.19f32;
        }
        31 => { // AdamantiteMelee
            r.melee_speed += 0.2f32;
            r.move_speed += 0.2f32;
        }
        32 => { // AdamantiteRanged
            r.ammo_cost75 = 1;
        }
        33 => { // Palladium
            r.on_hit_regen = 1;
        }
        34 => { // Orichalcum
            r.on_hit_petal = 1;
        }
        35 => { // Titanium
            r.on_hit_titanium_storm = 1;
        }
        36 => { // HallowedSummoner
            r.max_minions += 2;
            r.on_hit_dodge = 1;
        }
        37 => { // Hallowed
            r.on_hit_dodge = 1;
        }
        38 => { // CrystalAssassin
            r.ranged_damage += 0.1f32;
            r.melee_damage += 0.1f32;
            r.magic_damage += 0.1f32;
            r.minion_damage += 0.1f32;
            r.ranged_crit += 10;
            r.melee_crit += 10;
            r.magic_crit += 10;
            r.dash_type = 5;
        }
        39 => { // Crimson
            r.crimson_regen = 1;
        }
        40 => { // SpectreHealing
            r.ghost_heal = 1;
            r.magic_damage -= 0.4f32;
        }
        41 => { // SpectreDamage
            r.ghost_hurt = 1;
        }
        42 => { // Meteor
            r.space_gun = 1;
        }
        43 => { // Frost
            r.frost_burn = 1;
            r.melee_damage += 0.1f32;
            r.ranged_damage += 0.1f32;
        }
        44 => { // Jungle
            r.mana_cost -= 0.16f32;
        }
        46 => { // Snow
            { let mut w = r.buff_immune; set_bit(&mut w, 46, true); r.buff_immune = w; }
            { let mut w = r.buff_immune; set_bit(&mut w, 47, true); r.buff_immune = w; }
        }
        47 => { // Mining
            r.pick_speed -= 0.1f32;
        }
        48 => { // Wizard
            r.magic_crit += 10;
        }
        49 => { // MagicHat
            r.stat_mana_max2 += 60;
        }
        50 => { // ShadowScale
            r.shadow_armor = 1;
        }
        53 => { // Gladiator
            r.no_knockback = 1;
        }
        54 => { // Ninja
            r.move_speed += 0.2f32;
        }
        55 => { // Fossil
            r.ammo_cost80 = 1;
        }
        56 => { // Necro
            r.ranged_crit += 10;
        }
        57 => { // Pumpkin
            r.melee_damage += 0.1f32;
            r.magic_damage += 0.1f32;
            r.ranged_damage += 0.1f32;
            r.minion_damage += 0.1f32;
        }
        58 => { // Platinum
            r.stat_defense += 4;
        }
        59 => { // MetalTier2
            r.stat_defense += 3;
        }
        60 => { // MetalTier1
            r.stat_defense += 2;
        }
        61 => { // Shroomite
            r.shroomite_stealth = 1;
        }
        62 => { // Wood
            r.stat_defense += 1;
        }
        63 => { // AshWood
            r.ash_wood_bonus = 1;
        }
        _ => return false,
    }
    true
}
