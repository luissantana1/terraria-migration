//! Plan 72, 10a.6 item 5: the client's adapter for the item-slot host traits (`trs_input::item_slot_gamepad::SlotHost` and
//! `trs_input::item_slot_instructions::ItemInstructionHost`, the latter with `alternate_click_action`, `GetAlternateClickAction`
//! ItemSlot.cs 601-661, the table in [`crate::alt_click`]).
//!
//! The adapter holds the recorder of `trs_input` (`SlotView`, the reads of the item table and the client's flags, and the list of the
//! actions the caller applies later) and computes `alternate_click_action` per call from the slot's record and the client's facts
//! (the table's facts: `AltFacts`). Every other method delegates to the recorder, so the mutations (`swap_equip_mouse_item`,
//! `toggle_favorited`, `try_item_swap`, ...) are recorded and NOT applied: the caller drains [`ClientSlotHost::actions`] when the
//! inventory's clicks are live (10a.11).
//!
//! Facts still owed (each is a caller value here, so the adapter is partial): `ItemSpace(...).CanTakeItemToPersonalInventory` (the
//! `can_take_to_personal` fact, from the caller), `CanStack` (the recorder compares the types only, the item port's gap 9c4a2),
//! `SlotItem::can_be_quick_used`, `SlotItem::openable_bag` and `has_item_swap` are taken from the route's sets, the guide and reforge
//! slots (`SlotView::guide`, `reforge`) take the v60 rows through `ClientFacts` (plan 72, 10a.6 items 1 and 4), and the recorder's `nav_page`,
//! `banners` and the radial binding are the caller's.

use std::collections::HashMap;

use terraria_rs::item_record::ItemRecord;
use terraria_rs::sim::snapshot::ItemRow;
use trs_input::item_slot_gamepad::{SlotHost, SlotItem};
use trs_input::item_slot_instructions::ItemInstructionHost;
use trs_input::links_initializer::SlotArray;
use trs_input::pages_inventory_text::{ItemAction, SlotView};

use crate::alt_click::{alternate_click_action, hint_text, AltFacts};
use crate::container_frame::can_place_in_chest;
use crate::item_inputs::ItemTableInputs;
use crate::route_live::can_be_equipped;
use terraria_rs::item::id_sets::{HAS_ITEM_SWAP, OPENABLE_BAG};

/// The `SlotItem` of a record (the fields the item-slot instructions read).
pub fn slot_item_of(r: &ItemRecord) -> SlotItem {
    SlotItem {
        item_type: r.type_,
        stack: r.stack,
        damage: r.damage,
        ammo: r.ammo,
        use_style: r.use_style,
        use_time: r.use_time,
        create_tile: r.create_tile,
        create_wall: r.create_wall,
        max_stack: r.max_stack,
        can_be_equipped: can_be_equipped(r),
        can_have_prefixes: terraria_rs::item::prefix::can_have_prefixes(r.type_, r.accessory != 0, r.vanity != 0),
        dye: i32::from(r.dye),
        material: r.material != 0,
        openable_bag: OPENABLE_BAG.get(r.type_) == 1,
        has_item_swap: HAS_ITEM_SWAP.get(r.type_) == 1,
        ..SlotItem::default()
    }
}

/// The client's values for the host (the caller's facts, see the module doc).
#[derive(Clone, Debug, PartialEq)]
pub struct ClientFacts {
    /// `Main.player[myPlayer].chest` (-1 closed) and the open container's rows (the chest context's placement check).
    pub chest: i32,
    /// `Options.DisableLeftShiftTrashCan`, `DisableQuickTrash`, the held keys, `PlayerInput.UsingGamepad`, `Main.npcShop`, the menus.
    pub base: AltFacts,
    /// `localPlayer.ItemSpace(mouseItem)` and the rest of `AltFacts` that are the caller's: the base carries them.
    pub super_cart: bool,
    pub hide_visible: [bool; 10],
    pub hide_misc: [bool; 5],
    pub nav_page: i32,
    pub banners: bool,
    /// `Main.reforgeItem` and `Main.guideItem` (the v60 rows: `reforge_frame::reforge_item`, `guide_item`).
    pub reforge: ItemRecord,
    pub guide: ItemRecord,
    /// `Main.netMode == 1`.
    pub client: bool,
    /// `Lang.misc` (the hint texts, `Lang.misc[74]`, `[76]`, `[68]`, `[75]`).
    pub misc: Vec<String>,
}

/// The client's slot host: the recorder with the client's items, and the alternate click per call.
pub struct ClientSlotHost {
    pub view: SlotView,
    /// The records behind the slots (for the favourite flag and the placement check, which `SlotItem` does not carry).
    pub records: HashMap<(SlotArray, i32), ItemRecord>,
    /// The open container's rows (for `TryPlacingInChest`'s just-check).
    pub chest_rows: Vec<ItemRow>,
    pub facts: ClientFacts,
}

impl ClientSlotHost {
    /// The host of a frame: the owner's table (inventory, armour, dyes, misc equips and dyes, trash and the carried item) and the facts.
    pub fn from_table(t: &ItemTableInputs, chest_rows: Vec<ItemRow>, facts: ClientFacts) -> Self {
        let mut view = SlotView::new();
        let mut records = HashMap::new();
        let mut put = |array: SlotArray, slot: i32, r: &ItemRecord, view: &mut SlotView| {
            view.items.insert((array, slot), slot_item_of(r));
            records.insert((array, slot), *r);
        };
        for (i, s) in t.inventory.iter().enumerate() {
            put(SlotArray::Inventory, i as i32, &s.item, &mut view);
        }
        for (i, s) in t.armor.iter().enumerate() {
            put(SlotArray::Armor, i as i32, &s.item, &mut view);
        }
        for (i, s) in t.dye.iter().enumerate() {
            put(SlotArray::Dye, i as i32, &s.item, &mut view);
        }
        for (i, s) in t.misc_equips.iter().enumerate() {
            put(SlotArray::MiscEquips, i as i32, &s.item, &mut view);
        }
        for (i, s) in t.misc_dyes.iter().enumerate() {
            put(SlotArray::MiscDyes, i as i32, &s.item, &mut view);
        }
        view.trash = slot_item_of(&t.trash.item);
        view.mouse = slot_item_of(&t.carried.item);
        view.chest = facts.chest;
        view.super_cart = facts.super_cart;
        view.hide_visible = facts.hide_visible.to_vec();
        view.hide_misc = facts.hide_misc.to_vec();
        view.nav_page = facts.nav_page;
        view.banners = facts.banners;
        view.reforge = slot_item_of(&facts.reforge);
        view.guide = slot_item_of(&facts.guide);
        view.mouse_take_personal = facts.base.can_take_to_personal;
        view.client = facts.client;
        ClientSlotHost { view, records, chest_rows, facts }
    }

    /// The actions recorded so far (the caller applies them when the inventory's clicks are live, 10a.11).
    pub fn actions(&self) -> &[ItemAction] {
        &self.view.actions
    }

    /// `GetAlternateClickAction(inv, context, slot)` for the slot: the record's facts, the chest's placement check, the client's flags.
    fn alt_for(&self, array: SlotArray, context: i32, slot: i32) -> Option<(String, i32)> {
        let rec = self.records.get(&(array, slot)).copied().unwrap_or_default();
        let f = AltFacts {
            item_air: rec.type_ <= 0 || rec.stack <= 0,
            favorited: rec.favorited != 0,
            item_type: rec.type_,
            item_material: rec.material != 0,
            item_can_have_prefixes: terraria_rs::item::prefix::can_have_prefixes(rec.type_, rec.accessory != 0, rec.vanity != 0),
            chest_can_place: can_place_in_chest(&rec, &self.chest_rows, self.facts.chest),
            chest_open: self.facts.chest != -1,
            ..self.facts.base
        };
        let action = alternate_click_action(context, &f)?;
        Some((hint_text(action, &self.facts.misc), action.cursor_override()))
    }
}

impl SlotHost for ClientSlotHost {
    fn mouse_item(&self) -> SlotItem {
        self.view.mouse_item()
    }

    fn swap_equip_mouse_item(&mut self) {
        self.view.swap_equip_mouse_item()
    }

    fn quick_transfer_mouse_item_if_room(&mut self) {
        self.view.quick_transfer_mouse_item_if_room()
    }

    fn item_can_stack(&self, a: &SlotItem, b: &SlotItem) -> bool {
        self.view.item_can_stack(a, b)
    }
}

impl ItemInstructionHost for ClientSlotHost {
    fn slot_item(&self, array: SlotArray, slot: i32) -> SlotItem {
        self.view.slot_item(array, slot)
    }

    fn single_item(&self) -> SlotItem {
        self.view.single_item()
    }

    fn set_single_item(&mut self, item: SlotItem) {
        self.view.set_single_item(item)
    }

    fn hide_visible_accessory(&self, slot: i32) -> bool {
        self.view.hide_visible_accessory(slot)
    }

    fn hide_misc(&self, slot: i32) -> bool {
        self.view.hide_misc(slot)
    }

    fn enabled_super_cart(&self) -> bool {
        self.view.enabled_super_cart()
    }

    fn chest(&self) -> i32 {
        self.view.chest()
    }

    fn current_nav_page(&self) -> i32 {
        self.view.current_nav_page()
    }

    fn any_available_banners(&self) -> bool {
        self.view.any_available_banners()
    }

    fn mouse_can_take_to_personal(&self) -> bool {
        self.view.mouse_can_take_to_personal()
    }

    fn is_client(&self) -> bool {
        self.view.is_client()
    }

    fn alternate_click_action(&self, array: SlotArray, context: i32, slot: i32) -> Option<(String, i32)> {
        self.alt_for(array, context, slot)
    }

    fn change_dpad_radial_binding(&mut self, slot: i32) {
        self.view.change_dpad_radial_binding(slot)
    }

    fn try_open_container(&mut self, array: SlotArray, context: i32, slot: i32) {
        self.view.try_open_container(array, context, slot)
    }

    fn try_item_swap(&mut self, array: SlotArray, slot: i32) {
        self.view.try_item_swap(array, slot)
    }

    fn swap_equip_slot(&mut self, array: SlotArray, context: i32, slot: i32) {
        self.view.swap_equip_slot(array, context, slot)
    }

    fn toggle_favorited(&mut self, array: SlotArray, slot: i32) {
        self.view.toggle_favorited(array, slot)
    }

    fn toggle_loadout_share(&mut self, array: SlotArray, context: i32, slot: i32) {
        self.view.toggle_loadout_share(array, context, slot)
    }

    fn toggle_hide_visible_accessory(&mut self, slot: i32) {
        self.view.toggle_hide_visible_accessory(slot)
    }

    fn toggle_hide_misc(&mut self, slot: i32) {
        self.view.toggle_hide_misc(slot)
    }

    fn toggle_pet(&mut self) {
        self.view.toggle_pet()
    }

    fn toggle_light(&mut self) {
        self.view.toggle_light()
    }

    fn toggle_super_cart(&mut self) {
        self.view.toggle_super_cart()
    }

    fn clear_mouse_left_release(&mut self) {
        self.view.clear_mouse_left_release()
    }

    fn play_sound_12(&mut self) {
        self.view.play_sound_12()
    }

    fn send_player_info(&mut self) {
        self.view.send_player_info()
    }

    fn drop_selected_item(&mut self) {
        self.view.drop_selected_item()
    }

    fn return_mouse_item_to_inventory(&mut self) {
        self.view.return_mouse_item_to_inventory()
    }

    fn new_crafting_close_to_inventory(&mut self) {
        self.view.new_crafting_close_to_inventory()
    }

    fn new_crafting_toggle_in_inventory(&mut self) {
        self.view.new_crafting_toggle_in_inventory()
    }

    fn change_nav_page(&mut self, page: i32) {
        self.view.change_nav_page(page)
    }

    fn try_change_pips_page(&mut self, banners: bool) {
        self.view.try_change_pips_page(banners)
    }

    fn set_shift_forced_on(&mut self, on: bool) {
        self.view.set_shift_forced_on(on)
    }

    fn simulated_left_click(&mut self, array: SlotArray, context: i32, slot: i32, cursor_override: i32) {
        self.view.simulated_left_click(array, context, slot, cursor_override)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> ClientFacts {
        ClientFacts {
            chest: -1,
            base: AltFacts::default(),
            super_cart: false,
            hide_visible: [false; 10],
            hide_misc: [false; 5],
            nav_page: 0,
            banners: false,
            reforge: ItemRecord::default(),
            guide: ItemRecord::default(),
            client: false,
            misc: (0..100).map(|i| format!("misc{i}")).collect(),
        }
    }

    fn table_with(slot0: ItemRecord) -> ItemTableInputs {
        use crate::item_inputs::SlotInput;
        let mut inv: Vec<SlotInput> = (0..59).map(|k| SlotInput { list: 0, slot: k as u8, item: ItemRecord::default(), color: [0; 4] }).collect();
        inv[0].item = slot0;
        ItemTableInputs {
            owner: Some(0),
            inventory: inv,
            armor: Vec::new(),
            dye: Vec::new(),
            misc_equips: Vec::new(),
            misc_dyes: Vec::new(),
            trash: SlotInput { list: 5, slot: 0, item: ItemRecord::default(), color: [0; 4] },
            carried: SlotInput { list: 12, slot: 0, item: ItemRecord::default(), color: [0; 4] },
            loadouts: std::array::from_fn(|_| crate::item_inputs::LoadoutInputs { armor: Vec::new(), dye: Vec::new() }),
        }
    }

    #[test]
    fn reforge_and_guide_slots_take_the_v60_rows() {
        let mut f = facts();
        f.reforge = ItemRecord { type_: 5, stack: 1, ..ItemRecord::default() };
        f.guide = ItemRecord { type_: 99, stack: 2, ..ItemRecord::default() };
        let host = ClientSlotHost::from_table(&table_with(ItemRecord::default()), Vec::new(), f);
        assert_eq!(host.view.reforge.item_type, 5, "the reforge row (list 14) fills the reforge slot");
        assert_eq!(host.view.guide.item_type, 99, "the guide row (list 15) fills the guide slot");
        let empty = ClientSlotHost::from_table(&table_with(ItemRecord::default()), Vec::new(), facts());
        assert_eq!(empty.view.reforge.item_type, 0, "empty at rest");
    }

    #[test]
    fn alternate_click_answers_for_a_filled_slot_in_each_context() {
        let rec = ItemRecord { type_: 5, stack: 3, max_stack: 99, ..ItemRecord::default() };
        let host = ClientSlotHost::from_table(&table_with(rec), Vec::new(), facts());
        for context in [0, 2, 3, 4, 32] {
            let expect = {
                let f = AltFacts { item_air: false, item_type: 5, ..AltFacts::default() };
                alternate_click_action(context, &f).map(|a| (hint_text(a, &host.facts.misc), a.cursor_override()))
            };
            let got = host.alternate_click_action(SlotArray::Inventory, context, 0);
            // The facts the table reads from the record (favourite, prefixes, the chest) match the record's own.
            assert_eq!(got.is_some(), expect.is_some(), "context {context}");
        }
    }

    #[test]
    fn an_air_slot_has_no_alternate_action() {
        let host = ClientSlotHost::from_table(&table_with(ItemRecord::default()), Vec::new(), facts());
        assert_eq!(host.alternate_click_action(SlotArray::Inventory, 0, 0), None);
    }

    #[test]
    fn mutations_are_recorded_not_applied() {
        let rec = ItemRecord { type_: 5, stack: 3, max_stack: 99, ..ItemRecord::default() };
        let mut host = ClientSlotHost::from_table(&table_with(rec), Vec::new(), facts());
        host.toggle_favorited(SlotArray::Inventory, 0);
        host.toggle_pet();
        assert_eq!(host.actions().len(), 2);
    }

    #[test]
    fn slot_items_carry_the_record_fields() {
        let rec = ItemRecord { type_: 5, stack: 3, max_stack: 99, dye: 2, ..ItemRecord::default() };
        let s = slot_item_of(&rec);
        assert_eq!((s.item_type, s.stack, s.max_stack, s.dye), (5, 3, 99, 2));
    }
}
