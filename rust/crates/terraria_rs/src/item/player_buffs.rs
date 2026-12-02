//! `Player.QuickBuff()` and its item helpers (plans/59 ABI 39, unit 51 remainder; pristine `Player.cs` 5760-6038 and
//! `QuickBuff_PickBestFoodItem`, `QuickBuff_FindFoodPriority`, `QuickBuff_UseItemForBuff`, `QuickBuff_ShouldUseItem`).
//!
//! Native: the food choice (the buff priorities and the scan order of the inventory and the void bag), the per-item use
//! check (the stack, the type, the buff type, the summon flag, the mana cost, the light and vanity pets, the collector's
//! edition item, the random pick among the three food-less buff types 27, 101, 102), the buff duration and the stack
//! consumption. Hooks (`QuickBuffEnv`): the buff list and its count, the use flow (`ItemCheck_TryStartUse`), the early
//! dismount, `AddBuff`, the mana regeneration delay, the bother check (`QuickBuff_ShouldBotherUsingThisBuff`, a Player
//! method reading the buff sets), the player's mana, and the use sound.

use super::defaults::{DefaultsEnv, DefaultsError};
use super::player_items::{consume_quick_item, ItemSlot};
use super::stacking::{is_air, ItemLookups};
use crate::item_record::ItemRecord;
use crate::unified_random::UnifiedRandom;

/// `QuickBuff_FindFoodPriority(buffType)`.
pub fn food_priority(buff_type: i32) -> i32 {
    match buff_type {
        26 => 1,
        206 => 2,
        207 => 3,
        _ => 0,
    }
}

/// `QuickBuff`'s buff duration: `buffTime`, or 3600 when it is 0.
pub fn buff_duration(item: &ItemRecord) -> i32 {
    if item.buff_time == 0 {
        3600
    } else {
        item.buff_time
    }
}

/// The inputs `QuickBuff` reads from the player and the world, and the calls it makes.
pub trait QuickBuffEnv: DefaultsEnv + ItemLookups {
    /// `LocalPlayerHasPendingInventoryActions() || cursed || CCed || dead || spectating >= 0`.
    fn blocked(&self) -> bool;
    /// `maxBuffs`.
    fn max_buffs(&self) -> i32;
    /// The buffs (`buffType`, `buffTime`) of the player, in slot order, as they are now.
    fn buffs(&self) -> Vec<(i32, i32)>;
    /// `CountBuffs()`: the non-empty buff slots.
    fn count_buffs(&self) -> i32;
    /// `ItemCheck_TryStartUse(item)` (the use flow, a Player call).
    fn try_start_use(&mut self, item: &ItemRecord) -> bool;
    /// `if (mount.Active && Mount.DismountsOnItemUse(mount.Type)) mount.TryEarlyDismount(this)`.
    fn early_dismount_if_needed(&mut self);
    /// `AddBuff(type, time)`.
    fn add_buff(&mut self, buff_type: i32, time: i32);
    /// `QuickBuff_ShouldBotherUsingThisBuff(attemptedType)`.
    fn bother_using_buff(&self, attempted_type: i32) -> bool;
    /// `statMana`, `manaCost`, and `ApplyManaRegenerationDelay()`.
    fn stat_mana(&self) -> i32;
    fn set_stat_mana(&mut self, value: i32);
    fn mana_cost(&self) -> f32;
    fn apply_mana_regeneration_delay(&mut self);
    /// `whoAmI == Main.myPlayer`, and `Main.runningCollectorsEdition`.
    fn is_local(&self) -> bool;
    fn collectors_edition(&self) -> bool;
    /// `useVoidBag()`.
    fn use_void_bag(&self) -> bool;
    /// `SoundEngine.PlaySound(item.UseSound, position)` for the last item used (by its type).
    fn play_use_sound(&mut self, item_type: i32);
}

/// A failure of the quick buff (a defaults statement the table does not express).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum QuickBuffError {
    Defaults(DefaultsError),
    /// A random draw the generator refused.
    Rng,
}

impl From<DefaultsError> for QuickBuffError {
    fn from(e: DefaultsError) -> Self {
        QuickBuffError::Defaults(e)
    }
}

/// `QuickBuff_PickBestFoodItem()`: the best food by priority (1, 2, 3 over the current buffs), the longer-lasting one
/// among equal priorities, scanning the inventory (0..58) and then the void bag when it is in use.
pub fn pick_best_food(
    buffs: &[(i32, i32)],
    inventory: &[ItemRecord],
    bank: &[ItemRecord],
    use_void_bag: bool,
) -> Option<ItemSlot> {
    let mut num = 0;
    for &(buff_type, buff_time) in buffs {
        if buff_time >= 1 {
            let num2 = food_priority(buff_type);
            if num <= num2 {
                num = num2 + 1;
            }
        }
    }
    let mut item: Option<(ItemSlot, i32)> = None;
    for (j, s) in inventory.iter().take(58).enumerate() {
        if !is_air(s.type_, s.stack) {
            let num3 = food_priority(s.buff_type);
            if num3 > 0 && num3 >= num && (item.map_or(true, |(_, t)| t < s.buff_time) || num3 > num) {
                item = Some((ItemSlot::Inventory(j), s.buff_time));
                num = num3;
            }
        }
    }
    if use_void_bag {
        for (k, s) in bank.iter().enumerate() {
            if !is_air(s.type_, s.stack) {
                let num4 = food_priority(s.buff_type);
                if num4 > 0 && num4 >= num && (item.map_or(true, |(_, t)| t < s.buff_time) || num4 > num) {
                    item = Some((ItemSlot::Void(k), s.buff_time));
                    num = num4;
                }
            }
        }
    }
    item.map(|(slot, _)| slot)
}

/// `QuickBuff_ShouldUseItem(item, out btype)`: `Some(btype)` when the item should be used for a buff now. The use flow
/// (`ItemCheck_TryStartUse`) is asked only after the cheap checks, as pristine does.
fn should_use_item<E: QuickBuffEnv>(env: &mut E, rng: &mut UnifiedRandom, item: &ItemRecord) -> Result<Option<i32>, QuickBuffError> {
    if item.stack <= 0 || item.type_ <= 0 || item.buff_type <= 0 || item.summon != 0 {
        return Ok(None);
    }
    if !env.try_start_use(item) {
        return Ok(None);
    }
    let buff = item.buff_type;
    let mut flag = env.bother_using_buff(buff);
    if item.mana > 0 && flag {
        let cost = (item.mana as f32 * env.mana_cost()) as i32;
        if env.stat_mana() >= cost {
            env.apply_mana_regeneration_delay();
            let v = env.stat_mana() - (item.mana as f32 * env.mana_cost()) as i32;
            env.set_stat_mana(v);
        } else {
            flag = false;
        }
    }
    if env.light_pet(buff) || env.vanity_pet(buff) {
        flag = false;
    }
    if env.is_local() && item.type_ == 603 && !env.collectors_edition() {
        flag = false;
    }
    let mut btype = buff;
    if buff == 27 {
        // `btype = Main.rand.Next(3)`, then the three sequential checks (0 -> 27, 1 -> 101, 2 -> 102).
        btype = rng.next_max(3).map_err(|_| QuickBuffError::Rng)?;
        if btype == 0 {
            btype = 27;
        }
        if btype == 1 {
            btype = 101;
        }
        if btype == 2 {
            btype = 102;
        }
    }
    Ok(if flag { Some(btype) } else { None })
}

/// `QuickBuff()`. `inventory` is 59 slots (the search is 0..58), `bank` the void bag.
pub fn quick_buff<E: QuickBuffEnv>(
    env: &mut E,
    rng: &mut UnifiedRandom,
    inventory: &mut [ItemRecord],
    bank: &mut [ItemRecord],
) -> Result<(), QuickBuffError> {
    if env.blocked() {
        return Ok(());
    }
    if env.count_buffs() == env.max_buffs() {
        return Ok(());
    }
    // `legacySoundStyle`: the type of the last item used (its UseSound is played at the end).
    let mut legacy: Option<i32> = None;
    let food = pick_best_food(&env.buffs(), inventory, bank, env.use_void_bag());
    if let Some(slot) = food {
        let item = match slot {
            ItemSlot::Inventory(i) => inventory[i],
            ItemSlot::Void(j) => bank[j],
            ItemSlot::Misc(_) => return Ok(()),
        };
        if env.try_start_use(&item) {
            env.early_dismount_if_needed();
            legacy = Some(item.type_);
            env.add_buff(item.buff_type, buff_duration(&item));
            consume_quick_item(&*env, inventory, bank, &mut [], slot, item.consumable != 0)?;
        }
    }
    if env.count_buffs() != env.max_buffs() {
        for i in 0..58 {
            let item = inventory[i];
            if let Some(btype) = should_use_item(env, rng, &item)? {
                env.early_dismount_if_needed();
                legacy = Some(item.type_);
                env.add_buff(btype, buff_duration(&item));
                consume_quick_item(&*env, inventory, bank, &mut [], ItemSlot::Inventory(i), item.consumable != 0)?;
                if env.count_buffs() == env.max_buffs() {
                    break;
                }
            }
        }
    }
    if env.count_buffs() != env.max_buffs() && env.use_void_bag() {
        for j in 0..bank.len() {
            let item = bank[j];
            if let Some(btype) = should_use_item(env, rng, &item)? {
                env.early_dismount_if_needed();
                legacy = Some(item.type_);
                env.add_buff(btype, buff_duration(&item));
                consume_quick_item(&*env, inventory, bank, &mut [], ItemSlot::Void(j), item.consumable != 0)?;
                if env.count_buffs() == env.max_buffs() {
                    break;
                }
            }
        }
    }
    if let Some(t) = legacy {
        env.play_use_sound(t);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::defaults::DefaultsEnv;
    use crate::item::stacking::ItemLookups;

    #[derive(Default)]
    struct Fake {
        buffs: Vec<(i32, i32)>,
        blocked: bool,
        started: u32,
        added: Vec<(i32, i32)>,
        sounds: Vec<i32>,
        mana: i32,
        dismounts: u32,
    }

    impl DefaultsEnv for Fake {
        fn item_count(&self) -> i32 {
            6196
        }
        fn variant_condition(&self, _condition: u8) -> bool {
            false
        }
        fn infected_seed(&self) -> bool {
            false
        }
        fn is_a_material(&self, _id: i32) -> bool {
            false
        }
        fn proj_hook(&self, _id: i32) -> bool {
            false
        }
        fn dye_armor(&self, _id: i32) -> i32 {
            0
        }
        fn dye_hair(&self, _id: i32) -> i32 {
            0
        }
    }

    impl ItemLookups for Fake {
        fn proj_hook(&self, _id: i32) -> bool {
            false
        }
        fn vanity_pet(&self, _buff: i32) -> bool {
            false
        }
        fn light_pet(&self, _buff: i32) -> bool {
            false
        }
    }

    impl QuickBuffEnv for Fake {
        fn blocked(&self) -> bool {
            self.blocked
        }
        fn max_buffs(&self) -> i32 {
            22
        }
        fn buffs(&self) -> Vec<(i32, i32)> {
            self.buffs.clone()
        }
        fn count_buffs(&self) -> i32 {
            self.buffs.iter().filter(|b| b.0 > 0).count() as i32
        }
        fn try_start_use(&mut self, _item: &ItemRecord) -> bool {
            self.started += 1;
            true
        }
        fn early_dismount_if_needed(&mut self) {
            self.dismounts += 1;
        }
        fn add_buff(&mut self, buff_type: i32, time: i32) {
            self.added.push((buff_type, time));
            self.buffs.push((buff_type, time));
        }
        fn bother_using_buff(&self, _attempted_type: i32) -> bool {
            true
        }
        fn stat_mana(&self) -> i32 {
            self.mana
        }
        fn set_stat_mana(&mut self, value: i32) {
            self.mana = value;
        }
        fn mana_cost(&self) -> f32 {
            1.0
        }
        fn apply_mana_regeneration_delay(&mut self) {}
        fn is_local(&self) -> bool {
            true
        }
        fn collectors_edition(&self) -> bool {
            false
        }
        fn use_void_bag(&self) -> bool {
            false
        }
        fn play_use_sound(&mut self, item_type: i32) {
            self.sounds.push(item_type);
        }
    }

    fn potion(stack: i32, buff_type: i32, buff_time: i32, consumable: u8) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = 1;
        r.stack = stack;
        r.buff_type = buff_type;
        r.buff_time = buff_time;
        r.consumable = consumable;
        r
    }

    #[test]
    fn food_priority_and_the_longer_buff_win() {
        let mut inv = vec![ItemRecord::new_item(); 59];
        inv[3] = potion(1, 207, 60, 1);
        inv[5] = potion(1, 26, 30, 1);
        let bank: Vec<ItemRecord> = Vec::new();
        assert_eq!(pick_best_food(&[], &inv, &bank, false), Some(ItemSlot::Inventory(3)));
        // A current buff of priority 3 makes the food of priority 3 unnecessary (the next priority must beat it).
        assert_eq!(pick_best_food(&[(207, 100)], &inv, &bank, false), None);
    }

    #[test]
    fn a_consumable_buff_item_is_used_and_consumed() {
        let mut env = Fake::default();
        let mut rng = UnifiedRandom::new(4);
        let mut inv = vec![ItemRecord::new_item(); 59];
        inv[2] = potion(2, 5, 0, 1);
        let mut bank: Vec<ItemRecord> = Vec::new();
        quick_buff(&mut env, &mut rng, &mut inv, &mut bank).unwrap();
        assert_eq!(env.added, vec![(5, 3600)]);
        let left = inv[2].stack;
        assert_eq!(left, 1);
        assert_eq!(env.sounds, vec![1]);
        assert!(env.started >= 1);
    }

    #[test]
    fn buff_27_picks_one_of_the_three_types() {
        let mut env = Fake::default();
        let mut rng = UnifiedRandom::new(11);
        let mut inv = vec![ItemRecord::new_item(); 59];
        inv[0] = potion(1, 27, 0, 0);
        let mut bank: Vec<ItemRecord> = Vec::new();
        quick_buff(&mut env, &mut rng, &mut inv, &mut bank).unwrap();
        assert_eq!(env.added.len(), 1);
        assert!([27, 101, 102].contains(&env.added[0].0));
    }

    #[test]
    fn a_blocked_player_uses_nothing() {
        let mut env = Fake { blocked: true, ..Fake::default() };
        let mut rng = UnifiedRandom::new(4);
        let mut inv = vec![ItemRecord::new_item(); 59];
        inv[2] = potion(2, 5, 0, 1);
        let mut bank: Vec<ItemRecord> = Vec::new();
        quick_buff(&mut env, &mut rng, &mut inv, &mut bank).unwrap();
        assert!(env.added.is_empty());
        assert_eq!(env.started, 0);
    }
}
