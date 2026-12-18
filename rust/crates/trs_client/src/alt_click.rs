//! Plan 72, 10a.6a (owed item 2): vanilla's alternate-click table, `ItemSlot.GetAlternateClickAction` (pristine
//! `UI/ItemSlot.cs` 601-661), its `GetSellOrTrash` (186-195) and the `AlternateClickAction` values (the cursor values and the
//! `Lang.misc` hint indices, 170-180).
//!
//! The table is a pure function of the slot's item, the held modifier keys, the options and the open menus. The client owns
//! those facts; the three that need other state are caller booleans until their owners are ported: the chest's
//! `TryPlacingInChest(justCheck)` (6b), `ItemSpace(item).CanTakeItemToPersonalInventory` (the player's inventory space), and
//! `TileEntity.GetShiftClickAction` (the display doll and hat rack; `tile_entity_shift`). Options are the vanilla defaults
//! (`DisableLeftShiftTrashCan` true, `DisableQuickTrash` false) until the settings read (10a.12).
//!
//! The router's kind D record (`item_inputs::slot_alt_record`) takes the cursor value this table gives (6 = trash). The host
//! adapter for `trs_input`'s `SlotHost::alternate_click_action` (the hint text from `Lang.misc`) is in [`hint_misc_index`].

/// `ItemSlot.AlternateClickAction` values (the cursor override each sets, and the `Lang.misc` index of its hint).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AltAction {
    /// `Trash` (cursor 6, `Lang.misc[74]`).
    Trash,
    /// `TransferToBackpack` (cursor 7, `Lang.misc[76]`).
    TransferToBackpack,
    /// `Unequip` (cursor 7, `Lang.misc[68]`).
    Unequip,
    /// `TransferFromChest` (cursor 8, `Lang.misc[76]`).
    TransferFromChest,
    /// `TransferToChest` (cursor 9, `Lang.misc[76]`).
    TransferToChest,
    /// `Sell` (cursor 10, `Lang.misc[75]`).
    Sell,
}

impl AltAction {
    /// The `cursorOverride` the action sets (`Main.cursorOverride = alternateClickAction.Value.cursorOverride`, ItemSlot.cs 597).
    pub fn cursor_override(self) -> i32 {
        match self {
            AltAction::Trash => 6,
            AltAction::TransferToBackpack | AltAction::Unequip => 7,
            AltAction::TransferFromChest => 8,
            AltAction::TransferToChest => 9,
            AltAction::Sell => 10,
        }
    }

    /// The `Lang.misc` index of the gamepad hint text (`gamepadHintText`).
    pub fn hint_misc_index(self) -> usize {
        match self {
            AltAction::Trash => 74,
            AltAction::Unequip => 68,
            AltAction::Sell => 75,
            AltAction::TransferToBackpack | AltAction::TransferFromChest | AltAction::TransferToChest => 76,
        }
    }
}

/// `AlternateClickAction.GetSellOrTrash(item)` (ItemSlot.cs 186-195): trash outside a shop, nothing for the coin items
/// (types 71-74), sell in a shop.
fn sell_or_trash(f: &AltFacts) -> Option<AltAction> {
    if f.npc_shop <= 0 {
        return Some(AltAction::Trash);
    }
    if (71..=74).contains(&f.item_type) {
        return None;
    }
    Some(AltAction::Sell)
}

/// The gamepad hint text of an action (`gamepadHintText.Value` = `Lang.misc[hint_misc_index]`, the loaded legacy `misc` table). An
/// index past the table gives an empty text (the table is the English legacy set in practice). This is the text half of the
/// `SlotHost::alternate_click_action` adapter (`trs_input`); the rest of that trait is still the caller's (10a.6 part 3).
pub fn hint_text(action: AltAction, misc: &[String]) -> String {
    misc.get(action.hint_misc_index()).cloned().unwrap_or_default()
}

/// The facts the table reads (one slot, one tick).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AltFacts {
    /// `item.IsAir`, `item.favorited`, `item.type`.
    pub item_air: bool,
    pub favorited: bool,
    pub item_type: i32,
    /// `item.material` and `item.CanHavePrefixes()` (the guide and reforge menus).
    pub item_material: bool,
    pub item_can_have_prefixes: bool,
    /// `ControlInUse` and `ShiftInUse` (the held keys, as the client reads them).
    pub control_in_use: bool,
    pub shift_in_use: bool,
    /// `Options.DisableLeftShiftTrashCan` (default true) and `Options.DisableQuickTrash` (default false).
    pub disable_left_shift_trash_can: bool,
    pub disable_quick_trash: bool,
    /// `PlayerInput.UsingGamepad`.
    pub using_gamepad: bool,
    /// `Main.npcShop` (above 0 in a shop: sell instead of trash).
    pub npc_shop: i32,
    /// `Main.LocalPlayer.tileEntityAnchor.IsInValidUseTileEntity()`, and the tile entity's `GetShiftClickAction` (caller).
    pub valid_use_tile_entity: bool,
    pub tile_entity_shift: Option<AltAction>,
    /// `Main.CreativeMenu.IsShowingResearchMenu()`, `Main.InReforgeMenu`, `Main.InGuideCraftMenu`, `player.chest != -1`.
    pub research_menu: bool,
    pub reforge_menu: bool,
    pub guide_menu: bool,
    pub chest_open: bool,
    /// `ChestUI.TryPlacingInChest(inv, slot, justCheck: true, context)` (caller; the chest's port is 6b).
    pub chest_can_place: bool,
    /// `Main.LocalPlayer.ItemSpace(item).CanTakeItemToPersonalInventory` (caller).
    pub can_take_to_personal: bool,
}

impl Default for AltFacts {
    /// All flags clear; the two options at vanilla's defaults.
    fn default() -> Self {
        AltFacts {
            item_air: false,
            favorited: false,
            item_type: 0,
            item_material: false,
            item_can_have_prefixes: false,
            control_in_use: false,
            shift_in_use: false,
            disable_left_shift_trash_can: true,
            disable_quick_trash: false,
            using_gamepad: false,
            npc_shop: 0,
            valid_use_tile_entity: false,
            tile_entity_shift: None,
            research_menu: false,
            reforge_menu: false,
            guide_menu: false,
            chest_open: false,
            chest_can_place: false,
            can_take_to_personal: false,
        }
    }
}

/// `ItemSlot.GetAlternateClickAction(inv, context, slot)` (ItemSlot.cs 601-661) for the slot's `context`.
pub fn alternate_click_action(context: i32, f: &AltFacts) -> Option<AltAction> {
    if f.item_air || f.favorited {
        return None;
    }
    // `flag` (ItemSlot.cs 607): the left-shift trash option applies off gamepad.
    let flag = f.disable_left_shift_trash_can && !f.using_gamepad;
    if f.control_in_use && !f.disable_quick_trash && flag {
        // The control branch: sell or trash for the inventory, coin and ammo contexts, the chest and bank, the guide and 32.
        if (0..=4).contains(&context) || context == 7 || context == 32 {
            return sell_or_trash(f);
        }
        return None;
    }
    if !f.shift_in_use {
        return None;
    }
    if f.valid_use_tile_entity {
        if let Some(a) = f.tile_entity_shift {
            return Some(a);
        }
    }
    match context {
        0..=2 => {
            if f.research_menu {
                (context == 0).then_some(AltAction::TransferToChest)
            } else if f.reforge_menu {
                (context == 0 && f.item_can_have_prefixes).then_some(AltAction::TransferToChest)
            } else if f.guide_menu {
                (context == 0 && f.item_material).then_some(AltAction::TransferToChest)
            } else if f.chest_open {
                f.chest_can_place.then_some(AltAction::TransferToChest)
            } else if !f.disable_quick_trash && !flag {
                sell_or_trash(f)
            } else {
                None
            }
        }
        3 | 4 | 32 => f.can_take_to_personal.then_some(AltAction::TransferFromChest),
        8..=12 | 16..=20 | 33 => f.can_take_to_personal.then_some(AltAction::Unequip),
        5 | 6 | 7 | 29 => f.can_take_to_personal.then_some(AltAction::TransferToBackpack),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(shift: bool, control: bool) -> AltFacts {
        AltFacts { shift_in_use: shift, control_in_use: control, item_type: 5, ..AltFacts::default() }
    }

    #[test]
    fn air_and_favourite_have_no_action() {
        let mut f = held(true, false);
        f.item_air = true;
        assert_eq!(alternate_click_action(0, &f), None);
        let mut g = held(false, true);
        g.favorited = true;
        assert_eq!(alternate_click_action(0, &g), None);
    }

    #[test]
    fn no_modifier_no_action() {
        assert_eq!(alternate_click_action(0, &held(false, false)), None);
    }

    #[test]
    fn control_click_trashes_or_sells_in_the_inventory_contexts() {
        // Control with the default options (left-shift trash option on): trash outside a shop.
        assert_eq!(alternate_click_action(0, &held(false, true)), Some(AltAction::Trash));
        assert_eq!(alternate_click_action(2, &held(false, true)), Some(AltAction::Trash));
        // In a shop it sells; the coin items (71-74) have no action.
        let shop = AltFacts { npc_shop: 1, ..held(false, true) };
        assert_eq!(alternate_click_action(0, &shop), Some(AltAction::Sell));
        let coin = AltFacts { item_type: 72, ..shop };
        assert_eq!(alternate_click_action(0, &coin), None);
        // Other contexts (the equipment, 8) take no action on the control branch.
        assert_eq!(alternate_click_action(8, &held(false, true)), None);
    }

    #[test]
    fn control_click_is_off_with_the_option_or_on_gamepad() {
        // DisableLeftShiftTrashCan false: the control branch is skipped and the shift branch decides (no shift: nothing).
        let off = AltFacts { disable_left_shift_trash_can: false, ..held(false, true) };
        assert_eq!(alternate_click_action(0, &off), None);
        // On gamepad the flag is false, so the control branch is skipped too.
        let pad = AltFacts { using_gamepad: true, ..held(false, true) };
        assert_eq!(alternate_click_action(0, &pad), None);
    }

    #[test]
    fn shift_click_in_the_inventory_follows_the_open_menu() {
        // No menu: shift with the quick-trash option on sends a sell or trash only when the flag is false.
        let plain = held(true, false);
        assert_eq!(alternate_click_action(0, &plain), None);
        let quick = AltFacts { disable_left_shift_trash_can: false, ..held(true, false) };
        assert_eq!(alternate_click_action(0, &quick), Some(AltAction::Trash));
        let quick_off = AltFacts { disable_quick_trash: true, ..quick };
        assert_eq!(alternate_click_action(0, &quick_off), None);
        // A chest open: transfer when the chest can take it; the research menu: transfer from slot 0 only.
        let chest = AltFacts { chest_open: true, chest_can_place: true, ..held(true, false) };
        assert_eq!(alternate_click_action(0, &chest), Some(AltAction::TransferToChest));
        let research = AltFacts { research_menu: true, ..held(true, false) };
        assert_eq!(alternate_click_action(0, &research), Some(AltAction::TransferToChest));
        assert_eq!(alternate_click_action(1, &research), None);
        // Reforge needs prefixes; the guide needs a material.
        let reforge = AltFacts { reforge_menu: true, item_can_have_prefixes: true, ..held(true, false) };
        assert_eq!(alternate_click_action(0, &reforge), Some(AltAction::TransferToChest));
        let guide = AltFacts { guide_menu: true, item_material: false, ..held(true, false) };
        assert_eq!(alternate_click_action(0, &guide), None);
    }

    #[test]
    fn shift_click_from_a_container_and_the_equipment() {
        let space = AltFacts { can_take_to_personal: true, ..held(true, false) };
        assert_eq!(alternate_click_action(3, &space), Some(AltAction::TransferFromChest));
        assert_eq!(alternate_click_action(32, &space), Some(AltAction::TransferFromChest));
        assert_eq!(alternate_click_action(10, &space), Some(AltAction::Unequip));
        assert_eq!(alternate_click_action(6, &space), Some(AltAction::TransferToBackpack));
        assert_eq!(alternate_click_action(29, &space), Some(AltAction::TransferToBackpack));
        let full = AltFacts { can_take_to_personal: false, ..space };
        assert_eq!(alternate_click_action(3, &full), None);
        assert_eq!(alternate_click_action(99, &space), None);
    }

    #[test]
    fn tile_entity_shift_action_wins_first() {
        let f = AltFacts { valid_use_tile_entity: true, tile_entity_shift: Some(AltAction::Unequip), chest_open: true, chest_can_place: true, ..held(true, false) };
        assert_eq!(alternate_click_action(0, &f), Some(AltAction::Unequip));
    }

    #[test]
    fn hint_text_reads_the_misc_index() {
        let misc: Vec<String> = (0..80).map(|i| format!("m{i}")).collect();
        assert_eq!(hint_text(AltAction::Trash, &misc), "m74");
        assert_eq!(hint_text(AltAction::Sell, &misc), "m75");
        assert_eq!(hint_text(AltAction::Trash, &[]), "");
    }

    #[test]
    fn cursor_values_and_hints_match_the_table() {
        assert_eq!(AltAction::Trash.cursor_override(), 6);
        assert_eq!(AltAction::TransferToBackpack.cursor_override(), 7);
        assert_eq!(AltAction::Unequip.cursor_override(), 7);
        assert_eq!(AltAction::TransferFromChest.cursor_override(), 8);
        assert_eq!(AltAction::TransferToChest.cursor_override(), 9);
        assert_eq!(AltAction::Sell.cursor_override(), 10);
        assert_eq!(AltAction::Trash.hint_misc_index(), 74);
        assert_eq!(AltAction::Unequip.hint_misc_index(), 68);
        assert_eq!(AltAction::Sell.hint_misc_index(), 75);
        assert_eq!(AltAction::TransferToChest.hint_misc_index(), 76);
    }
}
