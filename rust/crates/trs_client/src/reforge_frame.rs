//! Plan 72, 10a.6 items 1 and 4: the reforge and guide slots' items and the reforge window's input.
//!
//! The two slots are the v60 snapshot rows (`UiSection::reforge`, list 14, and `UiSection::guide`, list 15, slot 0):
//! `Main.reforgeItem` and `Main.guideItem`. The reforge window's gate `InReforgeMenu` and the guide craft gate
//! `InGuideCraftMenu` are client states the snapshot does not hold, so the caller passes them (both false until the input
//! layer opens the menus, 10a.11). `buy_affordable` (`LocalPlayer.BuyItem`, the purse) and `discount_available` /
//! `price_adjustment` (the shopping settings) are caller facts too. They are listed as owed in plan 72.

use terraria_rs::item_record::ItemRecord;
use terraria_rs::sim::snapshot::UiSection;
use trs_ui::reforge_panel::ReforgeInput;

/// `Main.reforgeItem`: the reforge slot's item record (an empty record at rest).
pub fn reforge_item(ui: &UiSection) -> ItemRecord {
    ui.reforge.rec
}

/// `Main.guideItem`: the guide slot's item record (an empty record at rest).
pub fn guide_item(ui: &UiSection) -> ItemRecord {
    ui.guide.rec
}

/// The caller's facts of the reforge window for one frame (see the module doc).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReforgeFacts {
    /// `InReforgeMenu`: the window is open (caller; false until the menu can be opened, 10a.11).
    pub in_menu: bool,
    /// The bank coin totals of the side block (the savings line's; zeros with no block).
    pub savings_bank: [i64; 4],
    /// `InGuideCraftMenu`: the guide's craft window is open (caller).
    pub in_guide_craft_menu: bool,
    /// `npcShop` (the open container section's `npc_shop`).
    pub npc_shop: i32,
    /// `LocalPlayer.discountAvailable`, `currentShoppingSettings.PriceAdjustment` (caller; vanilla's neutral 1.0).
    pub discount_available: bool,
    pub price_adjustment: f32,
    /// `LocalPlayer.BuyItem(price)` would succeed (caller).
    pub buy_affordable: bool,
    /// `mouseX`, `mouseY`, `PlayerInput.IgnoreMouseInterface`, `mouseLeft`, `mouseLeftRelease`.
    pub mouse: [i32; 2],
    pub ignore_mouse_interface: bool,
    pub mouse_left: bool,
    pub mouse_left_release: bool,
}

impl Default for ReforgeFacts {
    fn default() -> Self {
        ReforgeFacts {
            in_menu: false,
            savings_bank: [0; 4],
            in_guide_craft_menu: false,
            npc_shop: 0,
            discount_available: false,
            price_adjustment: 1.0,
            buy_affordable: false,
            mouse: [0, 0],
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
        }
    }
}

/// The reforge window's `ReforgeInput` for one frame. `menu_must_close` is vanilla's test (Main.cs 42447-42448):
/// `player.chest != -1 || npcShop != 0 || talkNPC == -1 || InGuideCraftMenu`. The item is the reforge row (type, value, stack).
pub fn reforge_input(ui: &UiSection, f: &ReforgeFacts) -> ReforgeInput {
    let item = reforge_item(ui);
    ReforgeInput {
        in_menu: f.in_menu,
        savings_bank: f.savings_bank,
        menu_must_close: ui.chest != -1 || f.npc_shop != 0 || ui.talk_npc == -1 || f.in_guide_craft_menu,
        mouse: f.mouse,
        ignore_mouse_interface: f.ignore_mouse_interface,
        mouse_left: f.mouse_left,
        mouse_left_release: f.mouse_left_release,
        item_type: item.type_,
        item_value: item.value,
        item_stack: item.stack,
        discount_available: f.discount_available,
        price_adjustment: f.price_adjustment,
        buy_affordable: f.buy_affordable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use terraria_rs::sim::snapshot::ItemRow;

    fn ui_with(chest: i32, talk_npc: i32, type_: i32, value: i32, stack: i32) -> UiSection {
        let mut ui = UiSection::default();
        ui.chest = chest;
        ui.talk_npc = talk_npc;
        ui.reforge = ItemRow { list: 14, slot: 0, rec: ItemRecord { type_, value, stack, ..ItemRecord::default() }, color: [0; 4] };
        ui
    }

    #[test]
    fn the_savings_line_reads_the_side_block_totals_with_no_bank_open() {
        // Item 3 (plan 72, 10a.6 follow-up): the four bank totals come from the side block every tick, so the savings line has
        // them with no chest and no shop open (the facts carry them; the default is zeros).
        let ui = ui_with(-1, 3, 5, 100, 2);
        let f = ReforgeFacts { in_menu: true, savings_bank: [1_000_005, 20_000, 0, 300], ..ReforgeFacts::default() };
        assert_eq!(reforge_input(&ui, &f).savings_bank, [1_000_005, 20_000, 0, 300]);
        assert_eq!(reforge_input(&ui, &ReforgeFacts::default()).savings_bank, [0; 4]);
    }

    #[test]
    fn reforge_input_reads_the_row_as_vanilla_does() {
        // reforgeItem = type 5, value 100, stack 2 (Main.cs 42449-42455 read type, value and stack).
        let ui = ui_with(-1, 3, 5, 100, 2);
        let f = ReforgeFacts { in_menu: true, ..ReforgeFacts::default() };
        let r = reforge_input(&ui, &f);
        assert_eq!((r.item_type, r.item_value, r.item_stack), (5, 100, 2));
        assert!(!r.menu_must_close, "chest -1, npcShop 0, talkNPC 3, no guide menu: the window stays open");
        assert!(r.in_menu);
        assert_eq!(r.price_adjustment, 1.0);
    }

    #[test]
    fn the_menu_closes_on_a_chest_a_shop_a_lost_talk_or_the_guide_menu() {
        let open = ReforgeFacts { in_menu: true, ..ReforgeFacts::default() };
        assert!(reforge_input(&ui_with(3, 3, 0, 0, 0), &open).menu_must_close, "a chest is open (chest != -1)");
        assert!(reforge_input(&ui_with(-1, 3, 0, 0, 0), &ReforgeFacts { npc_shop: 2, ..open }).menu_must_close, "npcShop != 0");
        assert!(reforge_input(&ui_with(-1, -1, 0, 0, 0), &open).menu_must_close, "talkNPC == -1");
        assert!(reforge_input(&ui_with(-1, 3, 0, 0, 0), &ReforgeFacts { in_guide_craft_menu: true, ..open }).menu_must_close, "InGuideCraftMenu");
        assert!(reforge_input(&ui_with(-2, 3, 0, 0, 0), &open).menu_must_close, "a bank (chest -2) is != -1: the window closes too");
    }

    #[test]
    fn guide_item_is_the_guide_row() {
        let mut ui = UiSection::default();
        ui.guide = ItemRow { list: 15, slot: 0, rec: ItemRecord { type_: 99, stack: 1, ..ItemRecord::default() }, color: [0; 4] };
        assert_eq!({ guide_item(&ui).type_ }, 99);
        assert_eq!({ reforge_item(&ui).type_ }, 0, "the reforge row is separate and empty here");
    }
}
