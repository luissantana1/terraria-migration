//! Prefix rolls (plans/59 I36-005, pristine Item.cs 1083-1158, 621-636, 1151-1158, 494-497; GameContent/Prefixes/
//! PrefixLegacy.cs). The group tables are in `prefix_table` (generated); the tests pick ids from it.

use super::id_sets::CAN_GET_PREFIXES;
use super::prefix_table::*;
use crate::item_record::ItemRecord;
use crate::unified_random::UnifiedRandom;

/// `Item.IsAPrefixableAccessory`: an accessory that is not vanity and whose type may take prefixes.
pub fn is_a_prefixable_accessory(item_type: i32, accessory: bool, vanity: bool) -> bool {
    accessory && !vanity && CAN_GET_PREFIXES.get(item_type) != 0
}

/// `Item.GetRollablePrefixes`: the list of prefixes this type can roll, or `None` when it has none. The groups are
/// checked in pristine's order; accessories are the last group.
pub fn rollable_prefixes(item_type: i32, accessory: bool, vanity: bool) -> Option<&'static [i32]> {
    if PREFIX_SET_SWORDS_HAMMERS_AXES_PICKS.get(item_type) != 0 {
        return Some(PREFIXES_FOR_SWORDS);
    }
    if PREFIX_SET_SPEARS_MACES_CHAINSAWS_DRILLS_PUNCH_CANNON.get(item_type) != 0 {
        return Some(PREFIXES_FOR_SPEARS);
    }
    if PREFIX_SET_GUNS_BOWS.get(item_type) != 0 {
        return Some(PREFIXES_FOR_GUNS_BOWS);
    }
    if PREFIX_SET_MAGIC.get(item_type) != 0 {
        return Some(PREFIXES_FOR_MAGIC);
    }
    if PREFIX_SET_SUMMON.get(item_type) != 0 {
        return Some(PREFIXES_FOR_SUMMONS);
    }
    if PREFIX_SET_BOOMERANGS_CHAKRAMS.get(item_type) != 0 {
        return Some(PREFIXES_FOR_BOOMERANS_AND_CHAKRUMS);
    }
    if PREFIX_SET_ITEMS_THAT_CAN_HAVE_LEGENDARY2.get(item_type) != 0 {
        return Some(PREFIXES_FOR_BOOMERANS_AND_CHAKRUMS__TERRARIAN_YOYO);
    }
    if is_a_prefixable_accessory(item_type, accessory, vanity) {
        return Some(PREFIXES_FOR_ACCESSORIES);
    }
    None
}

/// `Item.CanHavePrefixes`.
pub fn can_have_prefixes(item_type: i32, accessory: bool, vanity: bool) -> bool {
    rollable_prefixes(item_type, accessory, vanity).is_some()
}

/// `Item.CanRollPrefix(prefix)`.
pub fn can_roll_prefix(item_type: i32, accessory: bool, vanity: bool, prefix: i32) -> bool {
    match rollable_prefixes(item_type, accessory, vanity) {
        Some(list) => list.contains(&prefix),
        None => false,
    }
}

/// `Item.RollAPrefix(random, ref rolledPrefix)`: one `Next(length)` draw from the type's list. `None` when the type has
/// no list (the C# returns false and leaves the prefix as it was).
pub fn roll_a_prefix(rng: &mut UnifiedRandom, item_type: i32, accessory: bool, vanity: bool) -> Option<i32> {
    let list = rollable_prefixes(item_type, accessory, vanity)?;
    let k = rng.next_max(list.len() as i32).ok()? as usize;
    Some(list[k])
}

/// The multipliers and the value that `TryGetPrefixStatMultipliersForItem` gives for a prefix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrefixStats {
    pub mult: PrefixMult,
    pub value: f32,
}

/// The switch row of a prefix (its defaults when no case names it).
pub fn prefix_mult(prefix: i32) -> PrefixMult {
    match PREFIX_MULT_ROWS.binary_search_by_key(&prefix, |r| r.0) {
        Ok(k) => PREFIX_MULT_ROWS[k].1,
        Err(_) => PrefixMult { dmg: 1.0, kb: 1.0, spd: 1.0, size: 1.0, shtspd: 1.0, mcst: 1.0, crt: 0, tagdmg: 0, arpen: 0 },
    }
}

/// C# `Math.Round(double)` (ties to even) of a float product, compared with an int as the C# does (`== (double)n`).
fn rounds_to(product: f32, n: i32) -> bool {
    (product as f64).round_ties_even() == n as f64
}

/// `Item.TryGetPrefixStatMultipliersForItem(rolledPrefix, ...)` (Item.cs 710-1081). Returns `None` where pristine returns
/// false: a multiplier that does not change the item's damage, use time, mana or knockback (the item fields are inputs).
/// The value is the product in pristine's order, then the tier factors of the prefix.
pub fn try_get_prefix_stat_multipliers(
    prefix: i32,
    damage: i32,
    use_animation: i32,
    mana: i32,
    knock_back: f32,
) -> Option<PrefixStats> {
    let m = prefix_mult(prefix);
    let mut value = 1f32 * m.dmg * (2f32 - m.spd) * (2f32 - m.mcst) * m.size * m.kb * m.shtspd
        * (1f32 + m.crt as f32 * 0.02f32)
        * (1f32 + m.arpen as f32 * 0.015f32)
        * (1f32 + m.tagdmg as f32 * 0.03f32);
    if [62, 69, 73, 77].contains(&prefix) {
        value *= 1.05f32;
    }
    if [63, 70, 74, 78, 67].contains(&prefix) {
        value *= 1.1f32;
    }
    if [64, 71, 75, 79, 66].contains(&prefix) {
        value *= 1.15f32;
    }
    if [65, 72, 76, 80, 68].contains(&prefix) {
        value *= 1.2f32;
    }
    if m.dmg != 1f32 && rounds_to(damage as f32 * m.dmg, damage) {
        return None;
    }
    if m.spd != 1f32 && rounds_to(use_animation as f32 * m.spd, use_animation) {
        return None;
    }
    if m.mcst != 1f32 && rounds_to(mana as f32 * m.mcst, mana) {
        return None;
    }
    if m.kb != 1f32 && knock_back == 0f32 {
        return None;
    }
    Some(PrefixStats { mult: m, value })
}

/// C# `(int)Math.Round((float)x * f)`: the float product, rounded to even as a double, then truncated to int.
fn round_mul_i32(x: i32, f: f32) -> i32 {
    (x as f32 * f).round_ties_even_f64() as i32
}

trait RoundTiesEven {
    fn round_ties_even_f64(self) -> f64;
}

impl RoundTiesEven for f32 {
    fn round_ties_even_f64(self) -> f64 {
        (self as f64).round_ties_even()
    }
}

/// `Item.BestPrefixValue()`: the largest value among the type's rollable prefixes that do not refuse the item.
pub fn best_prefix_value(rec: &ItemRecord, accessory: bool, vanity: bool) -> f32 {
    let Some(list) = rollable_prefixes(rec.type_, accessory, vanity) else {
        return 0.0;
    };
    let mut num = 0.0f32;
    for &p in list {
        if let Some(st) = try_get_prefix_stat_multipliers(p, rec.damage, rec.use_animation, rec.mana, rec.knock_back) {
            num = num.max(st.value);
        }
    }
    num
}

/// `Item.Prefix(prefixWeWant, out rolledPrefixIsTopTier)` (Item.cs 505-619) over an `ItemRecord`. `rng` is the stream the
/// caller picked (`WorldGen.genRand` while generating a world, `Main.rand` otherwise). Returns `None` where pristine
/// returns false, else `Some(top_tier)`. Draw order and rounding follow pristine.
pub fn prefix_item(
    rec: &mut ItemRecord,
    want: i32,
    rng: &mut UnifiedRandom,
    accessory: bool,
    vanity: bool,
) -> Result<Option<bool>, ()> {
    if want == 0 {
        return Ok(None);
    }
    if !can_have_prefixes(rec.type_, accessory, vanity) {
        return Ok(None);
    }
    if want == -3 {
        return Ok(Some(false));
    }
    let num = if want == -2 || want == -1 { best_prefix_value(rec, accessory, vanity) } else { 0.0 };
    let mut rolled = want;
    let (mut dmg, mut kb, mut spd, mut size, mut shtspd, mut mcst) = (1f32, 1f32, 1f32, 1f32, 1f32, 1f32);
    let (mut crt, mut tagdmg, mut arpen) = (0i32, 0i32, 0i32);
    let mut num2 = 0f32;
    let mut flag = true;
    while flag {
        flag = false;
        if rolled == -1 && rng.next_max(4)? == 0 {
            rolled = 0;
        }
        if want < -1 {
            rolled = -1;
        }
        if rolled == -1 || rolled == -2 || rolled == -3 {
            match roll_a_prefix(rng, rec.type_, accessory, vanity) {
                Some(p) => rolled = p,
                None => return Ok(None),
            }
        }
        if want == -1 && PREFIX_ID_SET_REDUCED_NATURAL_CHANCE.get(rolled) != 0 && rng.next_max(3)? != 0 {
            rolled = 0;
        }
        if want == -4 {
            rolled = 0;
        }
        match try_get_prefix_stat_multipliers(rolled, rec.damage, rec.use_animation, rec.mana, rec.knock_back) {
            Some(st) => {
                dmg = st.mult.dmg;
                kb = st.mult.kb;
                spd = st.mult.spd;
                size = st.mult.size;
                shtspd = st.mult.shtspd;
                mcst = st.mult.mcst;
                crt = st.mult.crt;
                tagdmg = st.mult.tagdmg;
                arpen = st.mult.arpen;
                num2 = st.value;
            }
            None => {
                flag = true;
                rolled = -1;
            }
        }
        if want == -2 && rolled == 0 {
            rolled = -1;
            flag = true;
        }
    }
    let top = num2 == num;
    rec.damage = round_mul_i32(rec.damage, dmg);
    rec.use_animation = round_mul_i32(rec.use_animation, spd);
    rec.use_time = round_mul_i32(rec.use_time, spd);
    rec.reuse_delay = round_mul_i32(rec.reuse_delay, spd);
    rec.mana = round_mul_i32(rec.mana, mcst);
    rec.knock_back *= kb;
    rec.scale *= size;
    rec.shoot_speed *= shtspd;
    rec.crit += crt;
    rec.bonus_tag_damage += tagdmg;
    rec.armor_penetration += arpen;
    let n2 = num2 as f64;
    if n2 >= 1.2 {
        rec.rare += 2;
    } else if n2 >= 1.05 {
        rec.rare += 1;
    } else if n2 <= 0.8 {
        rec.rare -= 2;
    } else if n2 <= 0.95 {
        rec.rare -= 1;
    }
    if rec.rare > -11 {
        if rec.rare < -1 {
            rec.rare = -1;
        }
        if rec.rare > 11 {
            rec.rare = 11;
        }
    }
    num2 *= num2;
    rec.value = (rec.value as f32 * num2) as i32;
    rec.prefix = rolled as u8;
    Ok(Some(top))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_follow_pristine_order() {
        // 1 is in SwordsHammersAxesPicks (Item.cs 1083-1158 checks that group first).
        assert_eq!(rollable_prefixes(1, false, false), Some(PREFIXES_FOR_SWORDS));
        assert_eq!(rollable_prefixes(64, false, false), Some(PREFIXES_FOR_MAGIC));
        // 2 is a prefixable accessory type (CanGetPrefixes) and in no weapon group.
        assert_eq!(rollable_prefixes(2, false, false), None);
        assert_eq!(rollable_prefixes(2, true, false), Some(PREFIXES_FOR_ACCESSORIES));
        // A vanity accessory never takes the accessory list.
        assert_eq!(rollable_prefixes(2, true, true), None);
        assert!(!can_have_prefixes(0, false, false));
    }

    #[test]
    fn prefix_lists_match_pristine_literals() {
        // PrefixLegacy.Prefixes.PrefixesForSwords: 1..=15, 36, 37, 38, 53, 54, 55, 39, 40, 56, 41, 57, 42..=51, 59, 60, 61, 81.
        assert_eq!(PREFIXES_FOR_SWORDS.len(), 40);
        assert_eq!(&PREFIXES_FOR_SWORDS[..3], &[1, 2, 3]);
        assert_eq!(PREFIXES_FOR_SWORDS[39], 81);
        assert_eq!(PREFIXES_FOR_SPEARS.len(), 14);
        assert_eq!(PREFIXES_FOR_ACCESSORIES.len(), 19);
    }

    #[test]
    fn can_roll_prefix_checks_membership() {
        assert!(can_roll_prefix(1, false, false, 81));
        assert!(!can_roll_prefix(1, false, false, 82));
        assert!(!can_roll_prefix(0, false, false, 1));
    }

    #[test]
    fn multiplier_rows_and_the_checks() {
        // Prefix 1: size 1.12f only; no damage, speed, mana or knockback change, so the value is the size.
        let s = try_get_prefix_stat_multipliers(1, 10, 20, 0, 2.0).unwrap();
        assert_eq!(s.mult.size, 1.12f32);
        assert!((s.value - 1.12f32).abs() < 1e-6);
        // Prefix 3: dmg 1.05 and crt 2. For damage 10, 10 * 1.05 = 10.5 rounds (to even) to 10: the item is refused.
        assert!(try_get_prefix_stat_multipliers(3, 10, 20, 0, 2.0).is_none());
        assert!(try_get_prefix_stat_multipliers(3, 20, 20, 0, 2.0).is_some());
        // A prefix with no case takes the defaults.
        let d = try_get_prefix_stat_multipliers(0, 10, 20, 0, 2.0).unwrap();
        assert_eq!((d.mult.dmg, d.mult.size, d.value), (1.0, 1.0, 1.0));
    }

    #[test]
    fn prefix_applies_the_row_and_the_rounding() {
        // Item 1 (damage 10, useAnimation 20, useTime 20, knockBack 2, value 2000); prefix 5 is dmg 1.15.
        // 10 * 1.15 = 11.5 rounds to even: 12. rare goes up (num2 >= 1.05).
        let mut r: ItemRecord = unsafe { std::mem::zeroed() };
        r.type_ = 1;
        r.damage = 10;
        r.use_animation = 20;
        r.use_time = 20;
        r.knock_back = 2.0;
        r.scale = 1.0;
        r.shoot_speed = 1.0;
        r.value = 2000;
        let mut rng = UnifiedRandom::new(1);
        assert_eq!(prefix_item(&mut r, 5, &mut rng, false, false), Ok(Some(false)));
        assert_eq!({ r.damage }, 12);
        assert_eq!({ r.prefix }, 5);
        assert_eq!({ r.rare }, 1);
        // num2 = 1.15 (the row's value), squared once: 2000 * 1.15 * 1.15 = 2645.
        assert_eq!({ r.value }, (2000f32 * (1.15f32 * 1.15f32)) as i32);
        // want 0 never rolls; -3 is the "true" no-op.
        let mut r2 = r;
        assert_eq!(prefix_item(&mut r2, 0, &mut rng, false, false), Ok(None));
        assert_eq!(prefix_item(&mut r2, -3, &mut rng, false, false), Ok(Some(false)));
        assert_eq!({ r2.damage }, { r.damage });
    }

    #[test]
    fn roll_draws_one_index_from_the_list() {
        let mut rng = UnifiedRandom::new(12345);
        let mut expected_rng = UnifiedRandom::new(12345);
        let k = expected_rng.next_max(PREFIXES_FOR_SWORDS.len() as i32).unwrap() as usize;
        assert_eq!(roll_a_prefix(&mut rng, 1, false, false), Some(PREFIXES_FOR_SWORDS[k]));
        assert_eq!(roll_a_prefix(&mut rng, 0, false, false), None);
    }
}
