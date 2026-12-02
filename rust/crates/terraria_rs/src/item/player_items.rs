//! Player item operations: the quick selections and consumption, `Heal`, and `DropItems` (plans/59 ABI 39, unit 51
//! remainder; pristine `Player.cs` `QuickMana_GetItemToUse` 5621, `QuickGrapple_GetItemToUse` 6479,
//! `QuickMount_GetItemToUse` 6174, `Heal` 35460, `DropItems` 55090, `TryDroppingSingleItem`).
//!
//! The quick bodies (`QuickMana`, `QuickGrapple`, `QuickMount`) mix the use flow (`ItemCheck_TryStartUse`, mounts,
//! projectiles, sound, potion delay) with item selection and consumption. The selection and the consumption are native
//! here; the use flow stays with the Player module, and the caller sequences the two (see each function's doc).

use super::defaults::{apply_defaults, DefaultsEnv, DefaultsError};
use super::prefix::prefix_item;
use super::stacking::ItemLookups;
use crate::item_record::ItemRecord;
use crate::unified_random::UnifiedRandom;

/// Where a quick item lives: an inventory slot (0..58), a void-bag slot, or a misc equip slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemSlot {
    Inventory(usize),
    Void(usize),
    Misc(usize),
}

/// `Player.QuickMana_GetItemToUse()`: the first inventory slot (0..58) with a stack, a type, and a heal for mana, not
/// blocked by the potion delay; then the void bag when it is in use.
pub fn quick_mana_item(inventory: &[ItemRecord], bank: &[ItemRecord], potion_delay: i32, use_void_bag: bool) -> Option<ItemSlot> {
    for i in 0..58 {
        let s = &inventory[i];
        if s.stack > 0 && s.type_ > 0 && s.heal_mana > 0 && (potion_delay == 0 || s.potion == 0) {
            return Some(ItemSlot::Inventory(i));
        }
    }
    if use_void_bag {
        for (j, s) in bank.iter().enumerate() {
            if s.stack > 0 && s.type_ > 0 && s.heal_mana > 0 && (potion_delay == 0 || s.potion == 0) {
                return Some(ItemSlot::Void(j));
            }
        }
    }
    None
}

/// `Player.QuickGrapple_GetItemToUse()`: the accessory-row misc slot 4 when its shoot is a hook, else the first
/// inventory slot (0..58) whose shoot is a hook. `proj_hook(shoot)` is `Main.projHook[shoot]`.
pub fn quick_grapple_item(misc: &[ItemRecord], inventory: &[ItemRecord], proj_hook: impl Fn(i32) -> bool) -> Option<ItemSlot> {
    if proj_hook(misc[4].shoot) {
        return Some(ItemSlot::Misc(4));
    }
    for (i, s) in inventory.iter().take(58).enumerate() {
        if proj_hook(s.shoot) {
            return Some(ItemSlot::Inventory(i));
        }
    }
    None
}

/// `Player.QuickMount_GetItemToUse()`: misc slot 3 when it is a mount that is not a cart, else the first inventory slot
/// (0..58) that is. `is_cart(mount)` is `MountID.Sets.Cart[mount]`.
pub fn quick_mount_item(misc: &[ItemRecord], inventory: &[ItemRecord], is_cart: impl Fn(i32) -> bool) -> Option<ItemSlot> {
    let m3 = misc[3].mount_type;
    if m3 != -1 && !is_cart(m3) {
        return Some(ItemSlot::Misc(3));
    }
    for (i, s) in inventory.iter().take(58).enumerate() {
        if s.mount_type != -1 && !is_cart(s.mount_type) {
            return Some(ItemSlot::Inventory(i));
        }
    }
    None
}

/// The item at a quick slot, for the caller's use flow (`ItemCheck_TryStartUse`, sound, potion delay, the heal).
pub fn item_at(slot: ItemSlot, inventory: &[ItemRecord], bank: &[ItemRecord], misc: &[ItemRecord]) -> ItemRecord {
    match slot {
        ItemSlot::Inventory(i) => inventory[i],
        ItemSlot::Void(j) => bank[j],
        ItemSlot::Misc(k) => misc[k],
    }
}

/// The consumption step of `QuickMana` (and of the other quick uses that consume a stack):
/// `if (CanConsumeConsumableItem(item)) { item.stack--; if (item.stack <= 0) item.TurnToAir(); }`. The caller passes
/// `can_consume` (the result of `CanConsumeConsumableItem`, a Player method not ported yet).
pub fn consume_quick_item<E: DefaultsEnv>(
    env: &E,
    inventory: &mut [ItemRecord],
    bank: &mut [ItemRecord],
    misc: &mut [ItemRecord],
    slot: ItemSlot,
    can_consume: bool,
) -> Result<(), DefaultsError> {
    if !can_consume {
        return Ok(());
    }
    let item: &mut ItemRecord = match slot {
        ItemSlot::Inventory(i) => &mut inventory[i],
        ItemSlot::Void(j) => &mut bank[j],
        ItemSlot::Misc(k) => &mut misc[k],
    };
    item.stack -= 1;
    if item.stack <= 0 {
        turn_to_air(env, item)?;
    }
    Ok(())
}

fn turn_to_air<E: DefaultsEnv>(env: &E, rec: &mut ItemRecord) -> Result<(), DefaultsError> {
    if rec.type_ != 0 || rec.stack != 0 {
        apply_defaults(rec, 0, env)?;
    }
    Ok(())
}

/// `Player.Heal(amount)` without the effect: `statLife += amount`, capped at `statLifeMax2`. Returns the new life and
/// whether `HealEffect(amount)` runs (the local player only: `Main.myPlayer == whoAmI`, a presentation CALL).
pub fn heal(stat_life: i32, stat_life_max2: i32, amount: i32, is_local: bool) -> (i32, bool) {
    let mut life = stat_life.wrapping_add(amount);
    if life > stat_life_max2 {
        life = stat_life_max2;
    }
    (life, is_local)
}

/// `Item.Prefix(-1)` for a freshly defaulted item is rolled by the callers that need it (`QuickSpawnItem`, `DropItems`).
pub(crate) fn prefix_random(rec: &mut ItemRecord, rng: &mut UnifiedRandom) -> Result<(), ()> {
    let accessory = rec.accessory != 0;
    let vanity = rec.vanity != 0;
    prefix_item(rec, -1, rng, accessory, vanity).map(|_| ())
}

/// A world item `Item.NewItem` spawns for a dropped stack (position, size and velocity are the arguments pristine
/// computes). The world item service stays managed; the spawn is handed over in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DroppedItem {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub item_type: i32,
    pub stack: i32,
    pub prefix: u8,
}

/// The inputs and hooks `DropItems` reads and writes.
pub trait DropEnv: DefaultsEnv + ItemLookups {
    /// `Main.netMode`.
    fn net_mode(&self) -> i32;
    /// `Item.NewItem(...)` for a dropped stack (the managed world item service).
    fn spawn_world_item(&mut self, item: &DroppedItem);
    /// `loadouts[i].TryDroppingItems(this, source)` for every loadout (EquipmentLoadout, managed until it is ported).
    fn drop_loadouts(&mut self);
    /// The player's `position` (float) and `width`, `height`.
    fn position(&self) -> (f32, f32);
    fn size(&self) -> (i32, i32);
}

/// `Player.TryDroppingSingleItem(source, theItem, stack)`.
fn try_dropping_single_item<E: DropEnv>(
    env: &mut E,
    rng: &mut UnifiedRandom,
    item: &mut ItemRecord,
    stack: i32,
) -> Result<(), DropItemsError> {
    if stack > 0 && env.net_mode() != 1 {
        // `new Vector2((float)Main.rand.Next(-20, 21) * 0.2f, (float)Main.rand.Next(-20, 1) * 0.2f)`: x, then y.
        let vx = rng.next_range(-20, 21).map_err(|_| DropItemsError::Rng)? as f32 * 0.2f32;
        let vy = rng.next_range(-20, 1).map_err(|_| DropItemsError::Rng)? as f32 * 0.2f32;
        let (px, py) = env.position();
        let (w, h) = env.size();
        env.spawn_world_item(&DroppedItem {
            x: px as i32,
            y: py as i32,
            width: w,
            height: h,
            velocity_x: vx,
            velocity_y: vy,
            item_type: item.type_,
            stack,
            prefix: item.prefix,
        });
    }
    item.stack -= stack;
    if item.stack <= 0 {
        turn_to_air(env, item)?;
    }
    Ok(())
}

/// `Player.DropItems(gemsOnly)`: the trash slot is cleared; the gems (1522..1527, 3643) drop from the inventory and
/// stop there when `gems_only`. Otherwise the inventory (the three reward items 3506, 3507, 3509 vanish), the armor,
/// the dyes, the misc equips and dyes, the loadouts (a hook), and finally the three reward items are set again
/// (`SetDefaults` and `Prefix(-1)`, a roll each).
pub fn drop_items<E: DropEnv>(
    env: &mut E,
    rng: &mut UnifiedRandom,
    gems_only: bool,
    trash: &mut ItemRecord,
    inventory: &mut [ItemRecord],
    armor: &mut [ItemRecord],
    dye: &mut [ItemRecord],
    misc_equips: &mut [ItemRecord],
    misc_dyes: &mut [ItemRecord],
) -> Result<(), DropItemsError> {
    turn_to_air(env, trash)?;
    if gems_only {
        for i in 0..inventory.len() {
            let t = inventory[i].type_;
            if (1522..=1527).contains(&t) || t == 3643 {
                let stack = inventory[i].stack;
                try_dropping_single_item(env, rng, &mut inventory[i], stack)?;
            }
        }
        return Ok(());
    }
    for i in 0..inventory.len() {
        let t = inventory[i].type_;
        if t == 3507 || t == 3506 || t == 3509 {
            turn_to_air(env, &mut inventory[i])?;
        } else {
            let stack = inventory[i].stack;
            try_dropping_single_item(env, rng, &mut inventory[i], stack)?;
        }
    }
    for list in [armor, dye, misc_equips, misc_dyes] {
        for i in 0..list.len() {
            let stack = list[i].stack;
            try_dropping_single_item(env, rng, &mut list[i], stack)?;
        }
    }
    env.drop_loadouts();
    // `inventory[0].SetDefaults(3507); Prefix(-1)`, then 3509 in slot 1 and 3506 in slot 2.
    for (slot, t) in [(0usize, 3507), (1, 3509), (2, 3506)] {
        apply_defaults(&mut inventory[slot], t, &*env)?;
        prefix_random(&mut inventory[slot], rng).map_err(|_| DropItemsError::Prefix)?;
    }
    Ok(())
}

/// A failure of `DropItems`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DropItemsError {
    Defaults(DefaultsError),
    /// A random draw the generator refused (a range error in `Main.rand`).
    Rng,
    Prefix,
}

impl From<DefaultsError> for DropItemsError {
    fn from(e: DefaultsError) -> Self {
        DropItemsError::Defaults(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::defaults::apply_defaults;
    use crate::item::stacking::ItemLookups;

    #[derive(Default)]
    struct Fake {
        net: i32,
        spawns: Vec<DroppedItem>,
        loadout_calls: u32,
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

    impl DropEnv for Fake {
        fn net_mode(&self) -> i32 {
            self.net
        }
        fn spawn_world_item(&mut self, item: &DroppedItem) {
            self.spawns.push(*item);
        }
        fn drop_loadouts(&mut self) {
            self.loadout_calls += 1;
        }
        fn position(&self) -> (f32, f32) {
            (100.0, 200.0)
        }
        fn size(&self) -> (i32, i32) {
            (20, 42)
        }
    }

    fn rec(env: &Fake, t: i32, stack: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        apply_defaults(&mut r, t, env).unwrap();
        r.stack = stack;
        r
    }

    fn air_slots(n: usize) -> Vec<ItemRecord> {
        vec![ItemRecord::new_item(); n]
    }

    #[test]
    fn quick_mana_takes_the_first_healing_item_and_respects_the_potion_delay() {
        let env = Fake::default();
        let mut inv = air_slots(59);
        // Mana potion (110, `healMana = 50`, pristine Item.cs line 2683): a potion with a mana heal.
        let mana = 110;
        let check = rec(&env, mana, 1);
        assert!(check.heal_mana > 0, "type 110 heals mana");
        inv[5] = rec(&env, mana, 2);
        let bank = air_slots(4);
        assert_eq!(quick_mana_item(&inv, &bank, 0, false), Some(ItemSlot::Inventory(5)));
        // Not a potion: the potion delay does not hide it.
        assert_eq!(quick_mana_item(&inv, &bank, 60, false), Some(ItemSlot::Inventory(5)));
        // A potion is hidden while the delay runs.
        inv[5].potion = 1;
        assert_eq!(quick_mana_item(&inv, &bank, 60, false), None);
        assert_eq!(quick_mana_item(&inv, &bank, 0, false), Some(ItemSlot::Inventory(5)));
    }

    #[test]
    fn quick_grapple_prefers_the_accessory_slot_then_the_inventory() {
        let env = Fake::default();
        let mut misc = air_slots(5);
        let mut inv = air_slots(59);
        inv[7] = rec(&env, 8, 1);
        inv[7].shoot = 42;
        let hook = |s: i32| s == 42 || s == 99;
        assert_eq!(quick_grapple_item(&misc, &inv, hook), Some(ItemSlot::Inventory(7)));
        misc[4].shoot = 99;
        assert_eq!(quick_grapple_item(&misc, &inv, hook), Some(ItemSlot::Misc(4)));
    }

    #[test]
    fn quick_mount_skips_carts() {
        let env = Fake::default();
        let mut misc = air_slots(5);
        let mut inv = air_slots(59);
        misc[3].mount_type = 7; // a cart
        inv[2] = rec(&env, 8, 1);
        inv[2].mount_type = 3;
        let is_cart = |m: i32| m == 7;
        assert_eq!(quick_mount_item(&misc, &inv, is_cart), Some(ItemSlot::Inventory(2)));
        misc[3].mount_type = 4;
        assert_eq!(quick_mount_item(&misc, &inv, is_cart), Some(ItemSlot::Misc(3)));
    }

    #[test]
    fn heal_caps_at_the_max_and_marks_only_the_local_player() {
        assert_eq!(heal(100, 400, 50, true), (150, true));
        assert_eq!(heal(380, 400, 50, false), (400, false));
    }

    #[test]
    fn consume_takes_one_and_turns_the_last_one_to_air() {
        let env = Fake::default();
        let mut inv = air_slots(59);
        inv[3] = rec(&env, 8, 1);
        let mut bank = air_slots(4);
        let mut misc = air_slots(5);
        consume_quick_item(&env, &mut inv, &mut bank, &mut misc, ItemSlot::Inventory(3), true).unwrap();
        assert!(record_is_air_for_test(&inv[3]));
        // Nothing happens when the consumption does not apply.
        inv[4] = rec(&env, 8, 2);
        consume_quick_item(&env, &mut inv, &mut bank, &mut misc, ItemSlot::Inventory(4), false).unwrap();
        let stack = inv[4].stack;
        assert_eq!(stack, 2);
    }

    fn record_is_air_for_test(r: &ItemRecord) -> bool {
        crate::item::stacking::is_air(r.type_, r.stack)
    }

    #[test]
    fn gems_only_drops_gems_and_nothing_else() {
        let mut env = Fake::default();
        let mut rng = UnifiedRandom::new(9);
        let mut trash = ItemRecord::new_item();
        let mut inv = air_slots(59);
        inv[0] = rec(&env, 8, 4); // not a gem: stays
        inv[1] = rec(&env, 1522, 2); // a gem (1522..1527): drops
        let mut armor = air_slots(20);
        let mut dye = air_slots(10);
        let mut misc = air_slots(5);
        let mut misc_dyes = air_slots(5);
        drop_items(&mut env, &mut rng, true, &mut trash, &mut inv, &mut armor, &mut dye, &mut misc, &mut misc_dyes).unwrap();
        assert_eq!(env.spawns.len(), 1);
        assert_eq!(env.spawns[0].item_type, 1522);
        assert_eq!(env.spawns[0].stack, 2);
        assert_eq!(env.loadout_calls, 0);
        assert!(record_is_air_for_test(&inv[1]));
        let s0 = inv[0].stack;
        assert_eq!(s0, 4);
    }

    #[test]
    fn full_drop_spawns_each_stack_and_resets_the_reward_items() {
        let mut env = Fake::default();
        let mut rng = UnifiedRandom::new(5);
        let mut trash = ItemRecord::new_item();
        let mut inv = air_slots(59);
        inv[2] = rec(&env, 8, 3);
        inv[4] = rec(&env, 3507, 1); // a reward item: it vanishes (no drop)
        let mut armor = air_slots(20);
        armor[0] = rec(&env, 8, 1);
        let mut dye = air_slots(10);
        let mut misc = air_slots(5);
        let mut misc_dyes = air_slots(5);
        drop_items(&mut env, &mut rng, false, &mut trash, &mut inv, &mut armor, &mut dye, &mut misc, &mut misc_dyes).unwrap();
        // The feather stack and the armor piece drop; the reward item does not.
        assert_eq!(env.spawns.len(), 2);
        assert_eq!(env.loadout_calls, 1);
        // Slots 0, 1, 2 are reset to the three reward items.
        let t0 = inv[0].type_;
        let t1 = inv[1].type_;
        let t2 = inv[2].type_;
        assert_eq!((t0, t1, t2), (3507, 3509, 3506));
        assert!(record_is_air_for_test(&armor[0]));
    }
}
