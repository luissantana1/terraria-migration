//! Plan 70 8d2e E-c: `ItemSlot.PickItemMovementAction(Item[] inv, int context, int slot, Item checkItem)` (pristine
//! UI/ItemSlot.cs 1459-1612), every context. The result is what the slot would do with the carried item `check_item`: -1 nothing,
//! 0 swap, 1 equip-style swap, 2 vanity/dye swap, 3 and 4 the research and chest-like moves, 5 the trash-like take.
//!
//! The rules read the checked item's record, the slot's record (`inv[slot]`, contexts 15 and 29), and a few facts the item table
//! does not carry. Those are [`PickFacts`]. A fact with no native copy answers `None`, and the whole function answers `None`
//! (the caller declines to managed): the armour and accessory slot rules of contexts 8-11 and the display doll (23-26, 24, 38)
//! need the player's equipment and the tile entity. Contexts 0, 2, 3, 4, 32 and the plain record rules (1, 5, 6, 7, 12, 15-20,
//! 25, 27, 29, 30, 33, 39) are native.
//!
//! Callers: the left click (`u56_slot::start_left`, the mouse item against contexts 0, 2, 3, 4, 32) and `ChestUI.Restock`
//! (contexts 0 and 2, a container row as the carried item).

use crate::item::inventory::fits_ammo_slot;
use crate::item::native_lookups;
use crate::item::prefix::can_have_prefixes;
use crate::item_record::ItemRecord;

/// `MountID.Sets.Cart` (pristine ID/MountID.cs 23).
const MOUNT_CART: [i32; 27] = [6, 13, 11, 15, 16, 18, 19, 20, 21, 22, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 38, 39, 51, 53];

/// The facts a context may need beyond the records. The defaults are the native answers; `None` is "no native copy".
pub trait PickFacts {
    /// `Item.FitsAmmoSlot()` of `item` (the left click passes the host's answer for the carried item).
    fn fits_ammo_slot(&self, item: &ItemRecord) -> bool {
        fits_ammo_slot(item)
    }
    /// `ChestUI.IsBlockedFromTransferIntoChest(item, GetCurrentContainer().item)` (contexts 4 and 32).
    fn blocked_into_container(&self, item: &ItemRecord) -> bool;
    /// `CanEquipInArmorSlot(player, item, slot)` (contexts 8-11): the player's armour rows.
    fn can_equip_in_armor_slot(&self, _item: &ItemRecord, _slot: i32) -> Option<bool> {
        None
    }
    /// `CanEquipAccessoryInSlot(item, vanity: true, tEDisplayDoll.AccSlots, slot)` (context 24): the display doll's rows.
    fn doll_accessory_ok(&self, _item: &ItemRecord, _slot: i32) -> Option<bool> {
        None
    }
}

/// `ChestUI.IsBlockedFromTransferIntoChest` for the open container `chest` (the piggy bank -2, the void vault -5).
pub fn blocked_from_bank(item: &ItemRecord, chest: i32) -> bool {
    (item.type_ == 3213 && item.favorited != 0 && chest == -2) || ((item.type_ == 4131 || item.type_ == 5325) && item.favorited != 0 && chest == -5)
}

/// The owner's facts: the open container decides the bank rule; no equipment rows (declines contexts 8-11 and 24).
pub struct OwnerFacts {
    pub chest: i32,
}

impl PickFacts for OwnerFacts {
    fn blocked_into_container(&self, item: &ItemRecord) -> bool {
        blocked_from_bank(item, self.chest)
    }
}

/// `TEDisplayDoll.AcceptedInWeaponSlot(item)`.
fn accepted_in_weapon_slot(item: &ItemRecord) -> bool {
    if item.use_style == 0 || item.mount_type != -1 {
        return item.hold_style != 0;
    }
    true
}

/// The result of `PickItemMovementAction`, or `None` when a fact has no native copy (the caller declines).
pub fn pick_item_movement_action(inv: &[ItemRecord], context: i32, slot: i32, check: &ItemRecord, facts: &dyn PickFacts) -> Option<i32> {
    let mut result = -1;
    let t = check.type_;
    let is_air = t == 0;
    let slot_item = || usize::try_from(slot).ok().and_then(|s| inv.get(s));
    match context {
        0 => result = 0,
        1 => {
            if t == 0 || t == 71 || t == 72 || t == 73 || t == 74 {
                result = 0;
            }
        }
        2 => {
            if facts.fits_ammo_slot(check) {
                result = 0;
            }
        }
        3 => result = 0,
        4 | 32 => {
            if !facts.blocked_into_container(check) {
                result = 0;
            }
        }
        5 => {
            if can_have_prefixes(t, check.accessory != 0, check.vanity != 0) || is_air {
                result = 1;
            }
        }
        6 => result = 0,
        7 => {
            if check.material != 0 || is_air {
                result = 0;
            }
        }
        8 | 9 | 10 | 11 => {
            if is_air || facts.can_equip_in_armor_slot(check, slot)? {
                result = 1;
            }
        }
        23 => {
            if is_air || (check.head_slot > 0 && slot == 0) || (check.body_slot > 0 && slot == 1) || (check.leg_slot > 0 && slot == 2) {
                result = 1;
            }
        }
        26 => {
            if is_air || check.head_slot > 0 {
                result = 1;
            }
        }
        24 => {
            if is_air || (check.accessory != 0 && facts.doll_accessory_ok(check, slot)?) {
                result = 1;
            }
        }
        12 | 25 | 27 | 33 => result = 2,
        15 => {
            let s = slot_item()?;
            if t == 0 && s.type_ > 0 {
                result = 3;
            } else if t == s.type_ && t > 0 && check.stack < check.max_stack && s.stack > 0 {
                result = 3;
            } else if s.type_ == 0 && t > 0 && (t < 71 || t > 74) {
                result = 4;
            }
        }
        16 => {
            if is_air || native_lookups::proj_hook(check.shoot) {
                result = 1;
            }
        }
        17 => {
            if is_air || (check.mount_type != -1 && !mount_is_cart(check.mount_type)?) {
                result = 1;
            }
        }
        39 => {
            if is_air || check.mount_type != -1 {
                result = 1;
            }
        }
        38 => {
            if is_air || accepted_in_weapon_slot(check) {
                result = 1;
            }
        }
        19 => {
            if is_air || (check.buff_type > 0 && native_lookups::vanity_pet(check.buff_type) && !native_lookups::light_pet(check.buff_type)) {
                result = 1;
            }
        }
        18 => {
            if is_air || (check.mount_type != -1 && mount_is_cart(check.mount_type)?) {
                result = 1;
            }
        }
        20 => {
            if is_air || (check.buff_type > 0 && native_lookups::light_pet(check.buff_type)) {
                result = 1;
            }
        }
        29 => {
            if t == 0 && slot_item()?.type_ > 0 {
                result = 5;
            }
        }
        _ => {}
    }
    if context == 30 {
        result = 0;
    }
    Some(result)
}

/// `MountID.Sets.Cart[mountType]`; `None` for a type the set does not cover (vanilla would throw).
fn mount_is_cart(mount_type: i32) -> Option<bool> {
    if !(0..256).contains(&mount_type) {
        return None;
    }
    Some(MOUNT_CART.contains(&mount_type))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct F(i32);
    impl PickFacts for F {
        fn blocked_into_container(&self, item: &ItemRecord) -> bool {
            blocked_from_bank(item, self.0)
        }
    }

    fn item(t: i32) -> ItemRecord {
        let mut r = ItemRecord::new_item();
        r.type_ = t;
        r.stack = 1;
        r.max_stack = 1;
        r
    }

    fn pick(context: i32, check: &ItemRecord) -> Option<i32> {
        pick_item_movement_action(&[ItemRecord::new_item(); 4], context, 0, check, &F(-1))
    }

    #[test]
    fn contexts_zero_three_six_and_thirty_always_swap() {
        for c in [0, 3, 6, 30] {
            assert_eq!(pick(c, &item(9)), Some(0), "context {c}");
            assert_eq!(pick(c, &ItemRecord::new_item()), Some(0), "context {c} air");
        }
    }

    #[test]
    fn context_one_takes_air_and_coins_only() {
        assert_eq!(pick(1, &item(9)), Some(-1));
        assert_eq!(pick(1, &ItemRecord::new_item()), Some(0));
        assert_eq!(pick(1, &item(72)), Some(0));
    }

    #[test]
    fn context_two_is_the_ammo_slot_rule() {
        let mut arrow = item(40);
        arrow.ammo = 40;
        assert_eq!(pick(2, &arrow), Some(0));
        assert_eq!(pick(2, &item(9)), Some(-1));
    }

    #[test]
    fn contexts_four_and_thirty_two_block_the_favourite_bank_items() {
        let mut piggy = item(3213);
        piggy.favorited = 1;
        let inv = [ItemRecord::new_item(); 2];
        assert_eq!(pick_item_movement_action(&inv, 4, 0, &piggy, &F(-2)), Some(-1));
        assert_eq!(pick_item_movement_action(&inv, 32, 0, &piggy, &F(-2)), Some(-1));
        assert_eq!(pick_item_movement_action(&inv, 4, 0, &piggy, &F(-3)), Some(0));
        let mut bag = item(4131);
        bag.favorited = 1;
        assert_eq!(pick_item_movement_action(&inv, 32, 0, &bag, &F(-5)), Some(-1));
        bag.favorited = 0;
        assert_eq!(pick_item_movement_action(&inv, 32, 0, &bag, &F(-5)), Some(0));
    }

    #[test]
    fn vanity_contexts_are_two_and_the_misc_rules_follow_the_record() {
        for c in [12, 25, 27, 33] {
            assert_eq!(pick(c, &item(9)), Some(2), "context {c}");
        }
        assert_eq!(pick(23, &ItemRecord::new_item()), Some(1));
        let mut helm = item(9);
        helm.head_slot = 5;
        assert_eq!(pick(23, &helm), Some(1));
        assert_eq!(pick(26, &helm), Some(1));
        assert_eq!(pick(26, &item(9)), Some(-1));
        let mut mount = item(9);
        mount.mount_type = 3;
        assert_eq!(pick(39, &mount), Some(1));
        assert_eq!(pick(39, &item(9)), Some(-1), "mountType -1");
    }

    #[test]
    fn context_fifteen_and_twenty_nine_read_the_slot() {
        let mut slot = item(9);
        slot.stack = 3;
        let inv = [slot, ItemRecord::new_item()];
        assert_eq!(pick_item_movement_action(&inv, 15, 0, &ItemRecord::new_item(), &F(-1)), Some(3));
        let mut same = item(9);
        same.max_stack = 99;
        assert_eq!(pick_item_movement_action(&inv, 15, 0, &same, &F(-1)), Some(3));
        assert_eq!(pick_item_movement_action(&inv, 15, 1, &item(9), &F(-1)), Some(4));
        assert_eq!(pick_item_movement_action(&inv, 15, 1, &item(71), &F(-1)), Some(-1), "a coin into an empty slot");
        assert_eq!(pick_item_movement_action(&inv, 29, 0, &ItemRecord::new_item(), &F(-1)), Some(5));
        assert_eq!(pick_item_movement_action(&inv, 29, 5, &ItemRecord::new_item(), &F(-1)), None, "a slot past the array");
    }

    #[test]
    fn armour_and_doll_contexts_need_facts_the_owner_does_not_have() {
        assert_eq!(pick(8, &item(9)), None);
        assert_eq!(pick(8, &ItemRecord::new_item()), Some(1), "air needs no fact");
        assert_eq!(pick(24, &item(9)), Some(-1), "not an accessory: no fact needed");
        let mut acc = item(9);
        acc.accessory = 1;
        assert_eq!(pick(24, &acc), None);
    }

    #[test]
    fn unknown_contexts_and_carts() {
        assert_eq!(pick(99, &item(9)), Some(-1));
        let mut cart = item(9);
        cart.mount_type = 6;
        assert_eq!(pick(18, &cart), Some(1));
        assert_eq!(pick(17, &cart), Some(-1));
        cart.mount_type = 3;
        assert_eq!(pick(18, &cart), Some(-1));
        assert_eq!(pick(17, &cart), Some(1));
    }
}
