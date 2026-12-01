//! Stacking, merging and the item predicates they read (plans/59 I36-005; pristine Item.cs 49554-49605, 49877-49884,
//! 47852-47935, 1177-1193, 1160-1175, 386-400, 353-361; Utils.Clamp). Pure functions: the caller supplies the record
//! fields and the lookups (`ItemID.Sets` overrides, `Main.vanityPet`, `Main.projHook`, `SetDefaults`'s max stack for an
//! air slot) that are not in the table yet, as explicit inputs.

/// `Item.IsAir`: a type above 0 is air when its stack is 0 or less; type 0 (and below) is always air.
pub fn is_air(item_type: i32, stack: i32) -> bool {
    if item_type > 0 {
        stack <= 0
    } else {
        true
    }
}

/// `Item.PaintOrCoating`.
pub fn paint_or_coating(paint: u8, paint_coating: u8) -> bool {
    if paint <= 0 {
        paint_coating > 0
    } else {
        true
    }
}

/// `Item.IsConsideredSameItemAsType`: the groups of types that count as one for a compare.
pub fn is_considered_same_item_as_type(item_type: i32, compare_type: i32) -> bool {
    // Each group: the head type matches when compare is the head; the listed alternates match as a set; the tail
    // type matches only the tail type (or the head family, as in pristine).
    match item_type {
        5324 | 5329 | 5330 => {
            if compare_type != 5324 && compare_type != 5329 {
                return compare_type == 5330;
            }
            true
        }
        4346 | 5391 => {
            if compare_type != 4346 {
                return compare_type == 5391;
            }
            true
        }
        4131 | 5325 => {
            if compare_type != 4131 {
                return compare_type == 5325;
            }
            true
        }
        6190 | 6195 => {
            if compare_type != 6190 {
                return compare_type == 6195;
            }
            true
        }
        5323 | 5455 => {
            if compare_type != 5323 {
                return compare_type == 5455;
            }
            true
        }
        4767 | 5453 => {
            if compare_type != 4767 {
                return compare_type == 5453;
            }
            true
        }
        5309 | 5454 => {
            if compare_type != 5309 {
                return compare_type == 5454;
            }
            true
        }
        5358 | 5359 | 5360 | 5361 | 5437 => {
            if compare_type != 5358 && compare_type != 5360 && compare_type != 5359 && compare_type != 5361 {
                return compare_type == 5437;
            }
            true
        }
        6168 | 6169 | 6193 | 6194 => {
            if compare_type != 6168 && compare_type != 6169 && compare_type != 6193 {
                return compare_type == 6194;
            }
            true
        }
        2611 | 5526 => {
            if compare_type != 2611 {
                return compare_type == 5526;
            }
            true
        }
        _ => item_type == compare_type,
    }
}

/// `Item.CanStack(item1, item2)`: the same type and the same prefix.
pub fn can_stack(type1: i32, prefix1: u8, type2: i32, prefix2: u8) -> bool {
    if type1 == type2 {
        prefix1 == prefix2
    } else {
        false
    }
}

/// `Utils.Clamp<int>`.
pub fn clamp_i32(value: i32, min: i32, max: i32) -> i32 {
    if value > max {
        max
    } else if value < min {
        min
    } else {
        value
    }
}

/// The part of an `Item` that `TryAddStack` reads and writes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StackSlot {
    pub item_type: i32,
    pub stack: i32,
    pub max_stack: i32,
}

/// `Item.TryAddStack(itemType, ref amountLeftToAdd)`. Returns the new slot, the amount left and whether anything was
/// added (the C# return value). An air slot takes `itemType` through `SetDefaults`; `air_max_stack` is the `maxStack`
/// that `SetDefaults(itemType)` gives it (the caller computes it from the defaults table).
pub fn try_add_stack(slot: StackSlot, item_type: i32, amount_left: i32, air_max_stack: i32) -> (StackSlot, i32, bool) {
    let mut left = amount_left;
    if left < 0 {
        left = 0;
    }
    if is_air(slot.item_type, slot.stack) {
        let new_stack = left.min(air_max_stack);
        let slot = StackSlot { item_type, stack: new_stack, max_stack: air_max_stack };
        left -= new_stack;
        return (slot, left, true);
    }
    if slot.item_type != item_type {
        return (slot, left, false);
    }
    if slot.stack >= slot.max_stack {
        return (slot, left, false);
    }
    let max = slot.max_stack - slot.stack;
    let num = clamp_i32(left, 0, max);
    if num <= 0 {
        return (slot, left, false);
    }
    let slot = StackSlot { stack: slot.stack + num, ..slot };
    (slot, left - num, true)
}

/// `Item.OnlyNeedOneInInventory`, with `ItemID.Sets.OnlyNeedOneInInventoryOverride[type]` as `over`.
pub fn only_need_one_in_inventory(over: Option<bool>, consumable: bool, use_style: i32, can_be_equipped: bool) -> bool {
    if let Some(v) = over {
        return v;
    }
    if !consumable {
        if use_style == 0 {
            return can_be_equipped;
        }
        return true;
    }
    false
}

/// `Item.CanBeEquipped`. `shoot_is_hook` is `shoot > 0 && Main.projHook[shoot]` (false when `shoot <= 0`);
/// `buff_vanity` and `buff_light` are `Main.vanityPet[buffType]` and `Main.lightPet[buffType]` for `buffType > 0`.
#[allow(clippy::too_many_arguments)]
pub fn can_be_equipped(
    head_slot: i32,
    body_slot: i32,
    leg_slot: i32,
    accessory: bool,
    shoot_is_hook: bool,
    mount_type: i32,
    buff_type: i32,
    buff_vanity: bool,
    buff_light: bool,
) -> bool {
    if head_slot < 0 && body_slot < 0 && leg_slot < 0 && !accessory && !shoot_is_hook && mount_type < 0 {
        if buff_type > 0 {
            if !buff_vanity {
                return buff_light;
            }
            return true;
        }
        return false;
    }
    true
}

/// `Item.CanPassivelyStackInWorld`. `over` is `ItemID.Sets.CanPassivelyStackInWorldOverride[type]`;
/// `only_need_one` is `OnlyNeedOneInInventory()`, and `material` is the item's `material` field.
#[allow(clippy::too_many_arguments)]
pub fn can_passively_stack_in_world(
    max_stack: i32,
    over: Option<bool>,
    only_need_one: bool,
    create_tile: i32,
    create_wall: i32,
    ammo: i32,
    not_ammo: bool,
    consumable: bool,
    dye: u8,
    paint_or_coating: bool,
    material: bool,
) -> bool {
    if max_stack == 1 {
        return false;
    }
    if let Some(v) = over {
        return v;
    }
    if only_need_one {
        return false;
    }
    if create_tile < 0 && create_wall <= 0 && (ammo <= 0 || not_ammo) && !consumable && dye <= 0 && !paint_or_coating {
        return material;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_item_groups_follow_pristine_cases() {
        // 5324 group: 5324 / 5329 match each other; 5330 is the tail of the same group.
        assert!(is_considered_same_item_as_type(5324, 5329));
        assert!(is_considered_same_item_as_type(5329, 5324));
        assert!(is_considered_same_item_as_type(5324, 5330));
        assert!(is_considered_same_item_as_type(5330, 5329));
        assert!(is_considered_same_item_as_type(5329, 5330));
        assert!(is_considered_same_item_as_type(5330, 5330));
        // 5358 group: 5358, 5359, 5360, 5361 are mutually the same; 5437 is the tail.
        assert!(is_considered_same_item_as_type(5359, 5361));
        assert!(is_considered_same_item_as_type(5358, 5437));
        // 5437 is in the group's head list: its compare with any listed alternate is true, as in pristine.
        assert!(is_considered_same_item_as_type(5437, 5358));
        assert!(!is_considered_same_item_as_type(5358, 5526));
        // 6168 group: 6168, 6169, 6193 match each other; 6194 is the tail.
        assert!(is_considered_same_item_as_type(6193, 6169));
        assert!(is_considered_same_item_as_type(6169, 6194));
        // Default: equality.
        assert!(is_considered_same_item_as_type(1, 1));
        assert!(!is_considered_same_item_as_type(1, 2));
    }

    #[test]
    fn can_stack_needs_type_and_prefix() {
        assert!(can_stack(5, 0, 5, 0));
        assert!(!can_stack(5, 0, 5, 3));
        assert!(!can_stack(5, 0, 6, 0));
    }

    #[test]
    fn air_and_paint() {
        assert!(is_air(0, 99));
        assert!(is_air(7, 0));
        assert!(!is_air(7, 1));
        assert!(paint_or_coating(0, 2));
        assert!(paint_or_coating(3, 0));
        assert!(!paint_or_coating(0, 0));
    }

    #[test]
    fn try_add_stack_fills_up_to_max() {
        let slot = StackSlot { item_type: 8, stack: 10, max_stack: 30 };
        let (s, left, ok) = try_add_stack(slot, 8, 15, 0);
        assert!(ok);
        assert_eq!((s.stack, left), (25, 0));
        let (s, left, ok) = try_add_stack(slot, 8, 50, 0);
        assert!(ok);
        assert_eq!((s.stack, left), (30, 30));
    }

    #[test]
    fn try_add_stack_refuses_other_type_full_or_zero() {
        let slot = StackSlot { item_type: 8, stack: 10, max_stack: 30 };
        assert_eq!(try_add_stack(slot, 9, 5, 0), (slot, 5, false));
        let full = StackSlot { stack: 30, ..slot };
        assert_eq!(try_add_stack(full, 8, 5, 0), (full, 5, false));
        assert_eq!(try_add_stack(slot, 8, 0, 0), (slot, 0, false));
        // A negative amount is clamped to 0 first (pristine sets amountLeftToAdd = 0).
        assert_eq!(try_add_stack(slot, 8, -4, 0), (slot, 0, false));
    }

    #[test]
    fn try_add_stack_into_air_takes_the_type_and_its_max() {
        let air = StackSlot { item_type: 0, stack: 0, max_stack: 0 };
        let (s, left, ok) = try_add_stack(air, 974, 7, 999);
        assert!(ok);
        assert_eq!(s, StackSlot { item_type: 974, stack: 7, max_stack: 999 });
        assert_eq!(left, 0);
        let (s, left, ok) = try_add_stack(air, 974, 1500, 999);
        assert!(ok);
        assert_eq!((s.stack, left), (999, 501));
    }

    #[test]
    fn passive_stack_rules() {
        // maxStack 1 never stacks in the world.
        assert!(!can_passively_stack_in_world(1, None, false, -1, 0, 0, false, false, 0, false, true));
        // An override wins over the rest.
        assert!(can_passively_stack_in_world(99, Some(true), true, 5, 5, 5, false, true, 1, true, false));
        // A plain material with no tile, wall, ammo, consumable, dye or paint stacks when it is a material.
        assert!(can_passively_stack_in_world(99, None, false, -1, 0, 0, false, false, 0, false, true));
        assert!(!can_passively_stack_in_world(99, None, false, -1, 0, 0, false, false, 0, false, false));
        // A tile item stacks in the world.
        assert!(can_passively_stack_in_world(99, None, false, 10, 0, 0, false, false, 0, false, false));
    }

    #[test]
    fn only_need_one_and_equip() {
        assert!(only_need_one_in_inventory(Some(true), true, 0, false));
        assert!(!only_need_one_in_inventory(None, true, 1, true));
        assert!(only_need_one_in_inventory(None, false, 1, false));
        assert!(only_need_one_in_inventory(None, false, 0, true));
        assert!(!only_need_one_in_inventory(None, false, 0, false));
        assert!(can_be_equipped(0, -1, -1, false, false, -1, -1, false, false));
        assert!(!can_be_equipped(-1, -1, -1, false, false, -1, 0, false, false));
        assert!(can_be_equipped(-1, -1, -1, false, false, -1, 5, true, false));
        assert!(can_be_equipped(-1, -1, -1, false, false, -1, 5, false, true));
    }

    #[test]
    fn clamp_matches_utils() {
        assert_eq!(clamp_i32(5, 0, 3), 3);
        assert_eq!(clamp_i32(-2, 0, 3), 0);
        assert_eq!(clamp_i32(2, 0, 3), 2);
    }
}

/// The `Main.projHook`, `Main.vanityPet` and `Main.lightPet` lookups that `CanBeEquipped` reads (explicit inputs).
pub trait ItemLookups {
    /// `Main.projHook[id]`.
    fn proj_hook(&self, id: i32) -> bool;
    /// `Main.vanityPet[buff]`.
    fn vanity_pet(&self, buff: i32) -> bool;
    /// `Main.lightPet[buff]`.
    fn light_pet(&self, buff: i32) -> bool;
}

/// `Item.OnlyNeedOneInInventory()` for a record.
pub fn only_need_one_in_record<L: ItemLookups + ?Sized>(rec: &crate::item_record::ItemRecord, lookups: &L) -> bool {
    use super::id_sets::ONLY_NEED_ONE_IN_INVENTORY_OVERRIDE;
    let t = rec.type_;
    let over = ONLY_NEED_ONE_IN_INVENTORY_OVERRIDE.get(t);
    let shoot = rec.shoot;
    let buff = rec.buff_type;
    let equippable = can_be_equipped(
        rec.head_slot,
        rec.body_slot,
        rec.leg_slot,
        rec.accessory != 0,
        shoot > 0 && lookups.proj_hook(shoot),
        rec.mount_type,
        buff,
        buff > 0 && lookups.vanity_pet(buff),
        buff > 0 && lookups.light_pet(buff),
    );
    only_need_one_in_inventory(over, rec.consumable != 0, rec.use_style, equippable)
}

/// `Item.CanPassivelyStackInWorld()` for a record.
pub fn can_passively_stack_in_world_record<L: ItemLookups + ?Sized>(rec: &crate::item_record::ItemRecord, lookups: &L) -> bool {
    use super::id_sets::CAN_PASSIVELY_STACK_IN_WORLD_OVERRIDE;
    let over = CAN_PASSIVELY_STACK_IN_WORLD_OVERRIDE.get(rec.type_);
    let only_one = if rec.max_stack == 1 { false } else { only_need_one_in_record(rec, lookups) };
    can_passively_stack_in_world(
        rec.max_stack,
        over,
        only_one,
        rec.create_tile,
        rec.create_wall,
        rec.ammo,
        rec.not_ammo != 0,
        rec.consumable != 0,
        rec.dye,
        paint_or_coating(rec.paint, rec.paint_coating),
        rec.material != 0,
    )
}
