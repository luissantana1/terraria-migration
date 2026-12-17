//! The instruction texts of the link pages 0 inventory, 1 coins, 2 ammo and 3 armor (pristine/Terraria/Initializers/
//! UILinksInitializer.cs 199-659: the page-level `OnSpecialInteracts` at cs 200, 399, 440 and 480, and the point texts;
//! plan 71, step 9, sub-step 9c4a2).
//!
//! **The pattern (for every later page builder, 9c4b-9c8b).** A page builder attaches its texts before it returns, the
//! same way it attaches its update handler:
//! 1. the page-level line: `page.on_special_interacts(|_p, env| <line>(link_host(env)))`;
//! 2. each point that has a C# `OnSpecialInteracts`: `page.link_map[id].on_special_interacts(|p, env| ...)`, where the
//!    handler reads `p.id` (the key and the ID are equal on these pages) and calls a function of this file or a new one;
//! 3. the text bodies are plain functions of `&mut LinkHost`: they read `h.text` (the lookup, the key bindings, the slot
//!    items and the slot and input state of `item_slot_instructions`), and they write only the out values
//!    (`h.out.slot_effects`, and the view's `actions` log, which the caller applies after the navigator call).
//! `LinkEnv::host` gives the handler the `LinkHost`, so no text reads a global.
//!
//! **The text environment ([`TextEnv`]).** `lookup` is the `InstructionLookup` of the caller (`Language.GetTextValue`,
//! the glyph tags); it is owned by the host (a `Box`), because a borrowed `&dyn InstructionLookup` cannot live in a
//! struct that every handler type shares without a lifetime. `kc` is `PlayerInput.ProfileGamepadUI` (`KeyStatus`),
//! `triggers` is `PlayerInput.Triggers`, and `slot_env`, `input_state`, `input_env` are the slot helpers' per-call
//! snapshots (9c3a, 9c3b). `items` is the slot-items view ([`SlotView`]): the `Item` arrays of the player, the mouse item,
//! the trash item, the hide flags and the few `Main` values the instruction rules read.
//!
//! **Actions.** The C# instruction rules also act when a button is pressed (a radial binding, a container open, an
//! equip swap, a favourite toggle, a lock). Here they are recorded in [`SlotView::actions`] in vanilla's order, and the
//! view applies the ones that change a value the same call reads (the swap, the hide flags, the super cart). The caller
//! performs the rest after the call. The view is a snapshot: a read after an action sees the view's value, which is the
//! vanilla value only for the actions the view applies (see the 9c4a2 status, gap 1).
//!
//! Vanilla differences: none intended.

use std::collections::HashMap;

use crate::instructions::{build_command, InstructionLookup};
use crate::input_state::{InputEnv, InputState};
use crate::item_slot_gamepad::{SlotEffect, SlotEnv, SlotHost, SlotItem};
use crate::item_slot_instructions::{gamepad_instructions_ref, get_gamepad_instructions, ItemInstructionHost};
use crate::key_config::KeyConfiguration;
use crate::links_initializer::{LinkHost, SlotArray};
use crate::pages_inventory::link_host;
use crate::triggers::TriggersPack;
use crate::ui_link::{LinkEnv, UILinkPage, UILinkPoint};

/// The message of a text handler that runs without a lookup (a caller that forgot to set `LinkHost::text.lookup`).
const NO_LOOKUP: &str = "pages_inventory_text: LinkHost::text.lookup is not set (the caller sets it once)";

/// One recorded action of the instruction rules, in vanilla's order (the caller performs it after the call).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemAction {
    /// `player.DpadRadial.ChangeBinding(slot)` (cs 4007).
    ChangeDpadRadialBinding(i32),
    /// `TryOpenContainer(inv, context, slot, player)` (cs 4020).
    TryOpenContainer { array: SlotArray, context: i32, slot: i32 },
    /// `TryItemSwap(inv[slot])` (cs 4030).
    TryItemSwap { array: SlotArray, slot: i32 },
    /// `SwapEquip(inv, context, slot)` (cs 4040, 4083). The view applies the exchange of the slot and the mouse item.
    SwapEquipSlot { array: SlotArray, context: i32, slot: i32 },
    /// `ToggleFavorited(inv[slot])` (cs 4048, 4093).
    ToggleFavorited { array: SlotArray, slot: i32 },
    /// `ToggleLoadoutShare(inv, context, slot)` (cs 4184).
    ToggleLoadoutShare { array: SlotArray, context: i32, slot: i32 },
    /// `hideVisibleAccessory[slot]` is flipped (cs 4146, 4202, 4276). The view applies the flip.
    ToggleHideVisibleAccessory(i32),
    /// `hideMisc[slot]` is flipped (cs 4292). The view applies the flip.
    ToggleHideMisc(i32),
    /// `player.TogglePet()` (cs 4164, 4220).
    TogglePet,
    /// `player.ToggleLight()` (cs 4168, 4224).
    ToggleLight,
    /// `enabledSuperCart` is flipped (cs 4334). The view applies the flip.
    ToggleSuperCart,
    /// `Main.mouseLeftRelease = false` (cs 4226).
    ClearMouseLeftRelease,
    /// `SoundEngine.PlaySound(12)`.
    PlaySound12,
    /// `NetMessage.SendData(4, ...)` (cs 4200-4204 and the others, when `Main.netMode == 1`).
    SendPlayerInfo,
    /// `player.DropSelectedItem()` (cs 4396).
    DropSelectedItem,
    /// `Main.mouseItem = player.GetItem(...)` (cs 4406).
    ReturnMouseItemToInventory,
    /// `NewCraftingUI.Close(quiet: true, returnToInventory: true)` (cs 4427).
    NewCraftingCloseToInventory,
    /// `NewCraftingUI.ToggleInInventory()` (cs 4439).
    NewCraftingToggleInInventory,
    /// `UILinkPointNavigator.ChangePage(page)`.
    ChangeNavPage(i32),
    /// `Main.TryChangePipsPage(...)` (cs 4447, 4470).
    TryChangePipsPage { banners: bool },
    /// `ItemSlot.ShiftForcedOn = on` (cs 4477, 4495).
    SetShiftForcedOn(bool),
    /// The simulated click (cs 4484-4490).
    SimulatedLeftClick { array: SlotArray, context: i32, slot: i32, cursor_override: i32 },
    /// `ItemSlot.SwapEquip(ref Main.mouseItem)` (`SlotHost`). Not modelled by the view: the mouse item is unchanged.
    SwapEquipMouse,
    /// `GetItem(Main.mouseItem, QuickTransferFromSlot)` (`SlotHost`, cs 4636-4638). Not modelled by the view.
    QuickTransferMouse,
}

/// The slot items the instruction rules read, and the actions they request. Built by the caller once per tick (or per
/// call); the fields name their C# reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlotView {
    /// `inv[slot]` for the arrays of `SlotArray` (`Inventory`, `Armor`, `Dye`, `MiscEquips`, `MiscDyes`). A missing key is
    /// an air item (`Item()`).
    pub items: HashMap<(SlotArray, i32), SlotItem>,
    /// The static single-item array (`singleSlotArray[0]`, `SlotArray::Null`).
    pub single: SlotItem,
    /// Whether `singleSlotArray[0]` has been assigned (vanilla starts it null: `ItemSlot.Initialize`, `new Item[1]`). The short
    /// overload returns "" while it is null (`inv[slot] == null`, ItemSlot.cs 3983-3990); the probe's first single-item call
    /// sets it (probe pass E1b: the base row's page 9 late text is empty in vanilla for this reason).
    pub single_set: bool,
    /// `Main.LocalPlayer.trashItem` (the `ref` overload of context 6, cs 302-303 of the page 0 `value3`).
    pub trash: SlotItem,
    /// `Main.reforgeItem` (the `ref` overload of context 5, page 5 cs 879). Added by 9c5.
    pub reforge: SlotItem,
    /// `Main.guideItem` (the `ref` overload of context 7, page 9 point 1500 cs 1169). Added by 9c5.
    pub guide: SlotItem,
    /// `Main.mouseItem`.
    pub mouse: SlotItem,
    /// `player.hideVisibleAccessory[slot]` (missing index: false).
    pub hide_visible: Vec<bool>,
    /// `player.hideMisc[slot]` (missing index: false).
    pub hide_misc: Vec<bool>,
    /// `player.enabledSuperCart`.
    pub super_cart: bool,
    /// `player.chest` (`-1` in [`SlotView::new`], vanilla's start value).
    pub chest: i32,
    /// `UILinkPointNavigator.CurrentPage`.
    pub nav_page: i32,
    /// `Main.bannerUI.AnyAvailableBanners`.
    pub banners: bool,
    /// `localPlayer.ItemSpace(Main.mouseItem).CanTakeItemToPersonalInventory` (cs 4401).
    pub mouse_take_personal: bool,
    /// `Main.netMode == 1`.
    pub client: bool,
    /// `GetAlternateClickAction(inv, context, slot)`'s hint text and cursor override, for the call. The table is the
    /// caller's (outside cs 3983-4505); the view holds the caller's value.
    pub alternate: Option<(String, i32)>,
    /// The recorded actions, in order. The caller drains it after the navigator call.
    pub actions: Vec<ItemAction>,
}

impl SlotView {
    /// The view with vanilla's start values: `chest` -1, no items, no hidden flags, no banners.
    pub fn new() -> Self {
        SlotView { chest: -1, ..SlotView::default() }
    }

    /// The item at `(array, slot)` (air when missing).
    pub fn item(&self, array: SlotArray, slot: i32) -> SlotItem {
        self.items.get(&(array, slot)).cloned().unwrap_or_default()
    }

    /// `hideVisibleAccessory[slot]`.
    pub fn hidden_visible(&self, slot: i32) -> bool {
        self.hide_visible.get(slot as usize).copied().unwrap_or(false)
    }

    /// `hideMisc[slot]`.
    pub fn hidden_misc(&self, slot: i32) -> bool {
        self.hide_misc.get(slot as usize).copied().unwrap_or(false)
    }
}

impl SlotHost for SlotView {
    fn mouse_item(&self) -> SlotItem {
        self.mouse.clone()
    }

    fn swap_equip_mouse_item(&mut self) {
        self.actions.push(ItemAction::SwapEquipMouse);
    }

    fn quick_transfer_mouse_item_if_room(&mut self) {
        self.actions.push(ItemAction::QuickTransferMouse);
    }

    /// `Item.CanStack` is the item port's (9e/9f). Until then the view compares the types only (9c4a2 gap 2).
    fn item_can_stack(&self, a: &SlotItem, b: &SlotItem) -> bool {
        a.item_type == b.item_type
    }
}

impl ItemInstructionHost for SlotView {
    fn slot_item(&self, array: SlotArray, slot: i32) -> SlotItem {
        if array == SlotArray::Null {
            return self.single.clone();
        }
        self.item(array, slot)
    }

    fn single_item(&self) -> SlotItem {
        self.single.clone()
    }

    fn set_single_item(&mut self, item: SlotItem) {
        self.single = item;
        self.single_set = true;
    }

    fn single_item_set(&self) -> bool {
        self.single_set
    }

    fn hide_visible_accessory(&self, slot: i32) -> bool {
        self.hidden_visible(slot)
    }

    fn hide_misc(&self, slot: i32) -> bool {
        self.hidden_misc(slot)
    }

    fn enabled_super_cart(&self) -> bool {
        self.super_cart
    }

    fn chest(&self) -> i32 {
        self.chest
    }

    fn current_nav_page(&self) -> i32 {
        self.nav_page
    }

    fn any_available_banners(&self) -> bool {
        self.banners
    }

    fn mouse_can_take_to_personal(&self) -> bool {
        self.mouse_take_personal
    }

    fn is_client(&self) -> bool {
        self.client
    }

    fn alternate_click_action(&self, _array: SlotArray, _context: i32, _slot: i32) -> Option<(String, i32)> {
        self.alternate.clone()
    }

    fn change_dpad_radial_binding(&mut self, slot: i32) {
        self.actions.push(ItemAction::ChangeDpadRadialBinding(slot));
    }

    fn try_open_container(&mut self, array: SlotArray, context: i32, slot: i32) {
        self.actions.push(ItemAction::TryOpenContainer { array, context, slot });
    }

    fn try_item_swap(&mut self, array: SlotArray, slot: i32) {
        self.actions.push(ItemAction::TryItemSwap { array, slot });
    }

    fn swap_equip_slot(&mut self, array: SlotArray, context: i32, slot: i32) {
        self.actions.push(ItemAction::SwapEquipSlot { array, context, slot });
        // Vanilla `SwapEquip(inv, context, slot)` (ItemSlot.cs 3295-3420) moves the item into the player's equipment
        // (ArmorSwap, EquipSwap, DyeSwap); the view models no equipment, so the slot takes air and the mouse is untouched
        // (probe pass E1b: the earlier exchange with the mouse did not match vanilla's fixture 03).
        if array == SlotArray::Null {
            self.single = SlotItem::default();
            self.single_set = true;
        } else {
            self.items.insert((array, slot), SlotItem::default());
        }
    }

    fn toggle_favorited(&mut self, array: SlotArray, slot: i32) {
        self.actions.push(ItemAction::ToggleFavorited { array, slot });
    }

    fn toggle_loadout_share(&mut self, array: SlotArray, context: i32, slot: i32) {
        self.actions.push(ItemAction::ToggleLoadoutShare { array, context, slot });
    }

    fn toggle_hide_visible_accessory(&mut self, slot: i32) {
        self.actions.push(ItemAction::ToggleHideVisibleAccessory(slot));
        let i = slot as usize;
        if self.hide_visible.len() <= i {
            self.hide_visible.resize(i + 1, false);
        }
        self.hide_visible[i] = !self.hide_visible[i];
    }

    fn toggle_hide_misc(&mut self, slot: i32) {
        self.actions.push(ItemAction::ToggleHideMisc(slot));
        let i = slot as usize;
        if self.hide_misc.len() <= i {
            self.hide_misc.resize(i + 1, false);
        }
        self.hide_misc[i] = !self.hide_misc[i];
    }

    fn toggle_pet(&mut self) {
        self.actions.push(ItemAction::TogglePet);
    }

    fn toggle_light(&mut self) {
        self.actions.push(ItemAction::ToggleLight);
    }

    fn toggle_super_cart(&mut self) {
        self.actions.push(ItemAction::ToggleSuperCart);
        self.super_cart = !self.super_cart;
    }

    fn clear_mouse_left_release(&mut self) {
        self.actions.push(ItemAction::ClearMouseLeftRelease);
    }

    fn play_sound_12(&mut self) {
        self.actions.push(ItemAction::PlaySound12);
    }

    fn send_player_info(&mut self) {
        self.actions.push(ItemAction::SendPlayerInfo);
    }

    fn drop_selected_item(&mut self) {
        self.actions.push(ItemAction::DropSelectedItem);
    }

    fn return_mouse_item_to_inventory(&mut self) {
        self.actions.push(ItemAction::ReturnMouseItemToInventory);
    }

    fn new_crafting_close_to_inventory(&mut self) {
        self.actions.push(ItemAction::NewCraftingCloseToInventory);
    }

    fn new_crafting_toggle_in_inventory(&mut self) {
        self.actions.push(ItemAction::NewCraftingToggleInInventory);
    }

    fn change_nav_page(&mut self, page: i32) {
        self.actions.push(ItemAction::ChangeNavPage(page));
    }

    fn try_change_pips_page(&mut self, banners: bool) {
        self.actions.push(ItemAction::TryChangePipsPage { banners });
    }

    fn set_shift_forced_on(&mut self, on: bool) {
        self.actions.push(ItemAction::SetShiftForcedOn(on));
    }

    fn simulated_left_click(&mut self, array: SlotArray, context: i32, slot: i32, cursor_override: i32) {
        self.actions.push(ItemAction::SimulatedLeftClick { array, context, slot, cursor_override });
    }
}

/// `PlayerInput`'s text environment of the pages (the `LinkHost` field `text`). See the module doc.
pub struct TextEnv {
    /// The caller's `InstructionLookup` (`Language.GetTextValue`, the glyph tags). Must be set before a text is read.
    pub lookup: Option<Box<dyn InstructionLookup>>,
    /// `PlayerInput.ProfileGamepadUI` (its `KeyStatus` is `kc.key_status`).
    pub kc: KeyConfiguration,
    /// `PlayerInput.Triggers` (the current tick's `Current`, `JustPressed`, ...).
    pub triggers: TriggersPack,
    /// The per-call snapshot of `ItemSlot`'s `SlotEnv` (9c3a): `PlayerInput.AllowExecutionOfGamepadInstructions`, the
    /// stack split, the focus recipe, and the rest that the slot helpers read.
    pub slot_env: SlotEnv,
    /// `PlayerInput`'s state (`InputState`), read by the fast-use and building-mode entries (cs 4500-4503).
    pub input_state: InputState,
    /// `PlayerInput`'s per-call environment (`InputEnv`, 9a4/9a6), read by the same entries.
    pub input_env: InputEnv,
    /// The slot items, the mouse and trash items and the flags (see [`SlotView`]).
    pub items: SlotView,
}

impl TextEnv {
    /// Vanilla's start values, with no lookup (the caller sets it).
    pub fn new() -> Self {
        TextEnv {
            lookup: None,
            kc: KeyConfiguration::new(),
            triggers: TriggersPack::new(),
            slot_env: SlotEnv::default(),
            input_state: InputState::default(),
            input_env: InputEnv::default(),
            items: SlotView::new(),
        }
    }
}

impl Default for TextEnv {
    fn default() -> Self {
        TextEnv::new()
    }
}

fn lookup_of(t: &TextEnv) -> &dyn InstructionLookup {
    t.lookup.as_deref().expect(NO_LOOKUP)
}

/// `PlayerInput.BuildCommand(Lang.misc[n].Value, KeyStatus[name] ...)` with the text key given (`LegacyMisc.n`). Each
/// name is one binding list, so the second and later names follow the first with "/" (PlayerInput.cs 1888-1905).
pub fn command(h: &LinkHost, text_key: &str, names: &[&str]) -> String {
    let t = &h.text;
    let lookup = lookup_of(t);
    let text = lookup.text(text_key);
    let lists: Vec<&[String]> = names.iter().map(|n| t.kc.key_status[*n].as_slice()).collect();
    build_command(&text, &lists, lookup)
}

/// The `Inventory` and `HotbarMinus/Plus` line of every page (cs 200, 399, 440, 480): `BuildCommand(misc 56, Inventory)`
/// followed by `BuildCommand(misc 64, HotbarMinus, HotbarPlus)`.
pub fn inventory_line(h: &LinkHost) -> String {
    command(h, "LegacyMisc.56", &["Inventory"]) + &command(h, "LegacyMisc.64", &["HotbarMinus", "HotbarPlus"])
}

/// The `MouseLeft` text of the points 301, 302, 309, 310 (cs 107 `value`, page 0 at cs 2xx) and 312-314 (page 3):
/// `BuildCommand(Lang.misc[53].Value, KeyStatus["MouseLeft"])` (misc 53 is "Select").
pub fn mouse_left_text(h: &LinkHost) -> String {
    command(h, "LegacyMisc.53", &["MouseLeft"])
}

/// `ItemSlot.GetGamepadInstructions(inv, context, slot)` on the host's view, with the locks and reverts appended to
/// `h.out.slot_effects` (vanilla's order).
pub fn slot_text(h: &mut LinkHost, array: SlotArray, context: i32, slot: i32) -> String {
    let t = &mut h.text;
    let lookup = t.lookup.as_deref().expect(NO_LOOKUP);
    let mut out: Vec<SlotEffect> = Vec::new();
    let text = get_gamepad_instructions(
        &mut t.items,
        &mut t.slot_env,
        &mut t.input_state,
        &mut t.input_env,
        array,
        context,
        slot,
        &t.triggers,
        &t.kc,
        lookup,
        &mut out,
    );
    h.out.slot_effects.extend(out);
    text
}

/// `ItemSlot.GetGamepadInstructions(ref Main.LocalPlayer.trashItem, 6)` (the short `ref` overload, cs 3970-3977): the
/// trash item is copied into the static array, the array overload runs, and the item is copied back.
pub fn trash_text(h: &mut LinkHost) -> String {
    let t = &mut h.text;
    let lookup = t.lookup.as_deref().expect(NO_LOOKUP);
    let mut trash = std::mem::take(&mut t.items.trash);
    let mut out: Vec<SlotEffect> = Vec::new();
    let text = gamepad_instructions_ref(
        &mut trash,
        &mut t.items,
        &mut t.slot_env,
        &mut t.input_state,
        &mut t.input_env,
        6,
        &t.triggers,
        &t.kc,
        lookup,
        &mut out,
    );
    t.items.trash = trash;
    h.out.slot_effects.extend(out);
    text
}

/// The page 0, 1, 2 point text of the grid rows: `GetGamepadInstructions(inventory, context, CurrentPoint)` (cs 201-203
/// with context 0; cs 400-403 with context 1; cs 441-444 with context 2). The point's id is the slot.
pub fn inventory_point_text(h: &mut LinkHost, context: i32, id: i32) -> String {
    slot_text(h, SlotArray::Inventory, context, id)
}

/// `value6` of page 3 (cs 481-490): the armour and accessory points 100-119. The demon heart column moves one slot
/// when the accessory cannot be shown (cs 483-485), and the context is by the column and the row.
pub fn armor_point_text(h: &mut LinkHost, id: i32) -> String {
    let mut num = id - 100;
    if num % 10 == 8 && !h.facts.demon_heart_accessory_shown {
        num += 1;
    }
    let flag2 = num >= 10;
    let context = if num % 10 >= 3 {
        if flag2 {
            11
        } else {
            10
        }
    } else if flag2 {
        9
    } else {
        8
    };
    slot_text(h, SlotArray::Armor, context, num)
}

/// `value7` of page 3 (cs 492-500): the dye and vanity points 120-129, context 12 on the `Dye` array (cs 492-498).
pub fn dye_point_text(h: &mut LinkHost, id: i32) -> String {
    let mut num = id - 120;
    if num % 10 == 8 && !h.facts.demon_heart_accessory_shown {
        num += 1;
    }
    slot_text(h, SlotArray::Dye, 12, num)
}

fn point_handler(
    f: fn(&mut LinkHost, i32) -> String,
) -> impl FnMut(&mut UILinkPoint, &mut dyn LinkEnv) -> String + 'static {
    move |p: &mut UILinkPoint, env: &mut dyn LinkEnv| f(link_host(env), p.id)
}

/// Attaches the texts of page 0 inventory (cs 200-206, 300-302, 309-310 and the page line).
pub fn attach_inventory_texts(page: &mut UILinkPage) {
    page.on_special_interacts(|_p: &mut UILinkPage, env: &mut dyn LinkEnv| inventory_line(link_host(env)));
    for id in 0..=49 {
        page.link_map[id].on_special_interacts(point_handler(|h, id| inventory_point_text(h, 0, id)));
    }
    page.link_map[300].on_special_interacts(|_p: &mut UILinkPoint, env: &mut dyn LinkEnv| trash_text(link_host(env)));
    for id in [301, 302, 309, 310] {
        page.link_map[id].on_special_interacts(|_p: &mut UILinkPoint, env: &mut dyn LinkEnv| mouse_left_text(link_host(env)));
    }
}

/// Attaches the texts of page 1 coins (cs 399-404 and the page line; points 50-53 with context 1).
pub fn attach_coins_texts(page: &mut UILinkPage) {
    page.on_special_interacts(|_p: &mut UILinkPage, env: &mut dyn LinkEnv| inventory_line(link_host(env)));
    for id in 50..=53 {
        page.link_map[id].on_special_interacts(point_handler(|h, id| inventory_point_text(h, 1, id)));
    }
}

/// Attaches the texts of page 2 ammo (cs 440-445 and the page line; points 54-57 with context 2).
pub fn attach_ammo_texts(page: &mut UILinkPage) {
    page.on_special_interacts(|_p: &mut UILinkPage, env: &mut dyn LinkEnv| inventory_line(link_host(env)));
    for id in 54..=57 {
        page.link_map[id].on_special_interacts(point_handler(|h, id| inventory_point_text(h, 2, id)));
    }
}

/// Attaches the texts of page 3 armor (cs 480-500 and the page line; points 100-119 armour, 120-129 dye, 312-314 `MouseLeft`).
pub fn attach_armor_texts(page: &mut UILinkPage) {
    page.on_special_interacts(|_p: &mut UILinkPage, env: &mut dyn LinkEnv| inventory_line(link_host(env)));
    for id in 100..=119 {
        page.link_map[id].on_special_interacts(point_handler(armor_point_text));
    }
    for id in 120..=129 {
        page.link_map[id].on_special_interacts(point_handler(dye_point_text));
    }
    for id in 312..=314 {
        page.link_map[id].on_special_interacts(|_p: &mut UILinkPoint, env: &mut dyn LinkEnv| mouse_left_text(link_host(env)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_slot_gamepad::{SlotEffect, SlotItem};
    use crate::pages_inventory::{armor_page, coins_page, inventory_page, new_page_host, PageEnv};

    /// The English texts the lines use: `LegacyMisc` 53, 54, 55, 56, 64, 65, 67, 74, 77, 78, 83, `LegacyInterface.121`
    /// and `UI.LoadoutShare`, read from `terraria-reference/decompiled/Terraria.Localization.Content.en-US.Legacy.json`
    /// (lines 841-948 for `LegacyMisc`: 53 "Select", 54 "Take", 55 "Take One", 56 "Close", 64 "Switch menu", 65 "Place",
    /// 67 "Equip", 74 "Trash", 83 "Favorite"; `LegacyMisc` 77 "Show visuals", 78 "Hide visuals"; the 949+ block gives
    /// `LegacyInterface.121` "Drop Item") and `Terraria.Localization.Content.en-US.json` (`UI.LoadoutShare`).
    /// Any other key panics, so a wrong key fails. The glyph of a binding is `[name]`.
    struct En;
    impl InstructionLookup for En {
        fn text(&self, key: &str) -> String {
            match key {
                "LegacyMisc.53" => "Select",
                "LegacyMisc.54" => "Take",
                "LegacyMisc.55" => "Take One",
                "LegacyMisc.56" => "Close",
                "LegacyMisc.64" => "Switch menu",
                "LegacyMisc.65" => "Place",
                "LegacyMisc.67" => "Equip",
                "LegacyMisc.74" => "Trash",
                "LegacyMisc.77" => "Show visuals",
                "LegacyMisc.78" => "Hide visuals",
                "LegacyMisc.83" => "Favorite",
                "LegacyInterface.121" => "Drop Item",
                "UI.LoadoutShare" => "Loadout Share",
                other => panic!("unexpected text key {other}"),
            }
            .to_string()
        }
        fn glyph_tag(&self, key: &str) -> String {
            format!("[{key}]")
        }
        fn link_instructions(&self) -> String {
            String::new()
        }
    }

    const NAMES: [&str; 11] = [
        "Inventory",
        "HotbarMinus",
        "HotbarPlus",
        "MouseLeft",
        "MouseRight",
        "Grapple",
        "SmartCursor",
        "SmartSelect",
        "QuickMount",
        "Dummy",
        "Unused",
    ];

    /// The gamepad UI bindings: each name is bound to itself, so its glyph is `[name]`.
    fn kc() -> KeyConfiguration {
        let mut k = KeyConfiguration::new();
        for name in NAMES {
            k.key_status.set(name, vec![name.to_string()]);
        }
        k
    }

    /// The trigger pack with the named presses set (`JustPressed` and `Current`).
    fn triggers(pressed: &[&str]) -> TriggersPack {
        let mut p = TriggersPack::new();
        for set in [&mut p.current, &mut p.old, &mut p.just_pressed, &mut p.just_released] {
            for name in NAMES {
                set.set_key_bool(name, false);
            }
        }
        for name in pressed {
            p.just_pressed.set_key_bool(name, true);
            p.current.set_key_bool(name, true);
        }
        p
    }

    /// A host for one state: the lookup, the bindings, the view and the presses.
    fn env(view: SlotView, pressed: &[&str]) -> PageEnv {
        let mut host = new_page_host();
        host.text.lookup = Some(Box::new(En));
        host.text.kc = kc();
        host.text.triggers = triggers(pressed);
        host.text.items = view;
        PageEnv { host }
    }

    /// A view with the hide flags of 60 slots and vanilla's chest value.
    fn view() -> SlotView {
        SlotView { hide_visible: vec![false; 60], hide_misc: vec![false; 60], ..SlotView::new() }
    }

    /// An item with a type, a stack and a max stack; everything else is vanilla's air default.
    fn it(item_type: i32, stack: i32, max_stack: i32) -> SlotItem {
        SlotItem { item_type, stack, max_stack, ..Default::default() }
    }

    /// A single equippable item (Equip is offered for stack 1 with `CanBeEquipped`).
    fn equip(item_type: i32) -> SlotItem {
        SlotItem { can_be_equipped: true, ..it(item_type, 1, 1) }
    }

    fn lock_revert(button: &'static str) -> Vec<SlotEffect> {
        vec![SlotEffect::LockGamepadButtons(button), SlotEffect::TryRevertingToMouseMode]
    }

    /// The point's text (its own `OnSpecialInteracts`), as the navigator reads it for the current point.
    fn point(page: &mut UILinkPage, env: &mut PageEnv, id: i32) -> String {
        page.link_map[id].special_interactions(env)
    }

    fn shift_pair() -> Vec<ItemAction> {
        vec![ItemAction::SetShiftForcedOn(true), ItemAction::SetShiftForcedOn(false)]
    }

    /// State 1: the page line of pages 0, 1, 2 and 3 is the Close and Switch menu line (cs 200, 399, 440, 480).
    #[test]
    fn page_lines_of_pages_0_to_3_are_the_close_and_switch_menu_line() {
        let want = "[Inventory]: Close   [HotbarMinus]/[HotbarPlus]: Switch menu   ";
        for mut page in [inventory_page(&new_page_host()), coins_page(&new_page_host()), armor_page(&new_page_host())] {
            let mut e = env(view(), &[]);
            assert_eq!(page.special_interactions(&mut e), want);
        }
        let mut page = crate::pages_inventory::ammo_page(&new_page_host());
        let mut e = env(view(), &[]);
        assert_eq!(page.special_interactions(&mut e), want);
    }

    /// State 2: page 0, point 0, an empty slot and an empty mouse: no text (cs 4389 is air, cs 4414-4497 default arm).
    #[test]
    fn point_0_empty_slot_and_empty_mouse_has_no_text() {
        let mut page = inventory_page(&new_page_host());
        let mut e = env(view(), &[]);
        assert_eq!(point(&mut page, &mut e, 0), "");
        assert_eq!(e.host.text.items.actions, shift_pair());
        assert!(e.host.out.slot_effects.is_empty());
    }

    /// State 3: page 0, point 0, a weapon in the slot and an empty mouse: Take, Equip, Favorite, and the radial binding of
    /// context 0 (cs 3995-4003, 4035-4045).
    #[test]
    fn point_0_weapon_and_empty_mouse_shows_take_equip_favorite() {
        let mut page = inventory_page(&new_page_host());
        let mut v = view();
        v.items.insert((SlotArray::Inventory, 0), equip(2));
        let mut e = env(v, &[]);
        assert_eq!(point(&mut page, &mut e, 0), "[MouseLeft]: Take   [Grapple]: Equip   [SmartCursor]: Favorite   ");
        let mut want = vec![ItemAction::ChangeDpadRadialBinding(0)];
        want.extend(shift_pair());
        assert_eq!(e.host.text.items.actions, want);
        assert!(e.host.out.slot_effects.is_empty());
    }

    /// State 4: as state 3 with Grapple pressed: SwapEquip moves the weapon into the equipment (the slot is air, the mouse
    /// stays air), the lock and the revert, and no Drop Item since the mouse is air (cs 4038-4043, 4389-4393; probe pass E1b).
    #[test]
    fn point_0_weapon_with_grapple_pressed_swaps_and_locks() {
        let mut page = inventory_page(&new_page_host());
        let mut v = view();
        v.items.insert((SlotArray::Inventory, 0), equip(2));
        let mut e = env(v, &["Grapple"]);
        assert_eq!(point(&mut page, &mut e, 0), "[MouseLeft]: Take   [Grapple]: Equip   [SmartCursor]: Favorite   ");
        assert_eq!(e.host.out.slot_effects, lock_revert("Grapple"));
        assert_eq!(e.host.text.items.mouse, SlotItem::default());
        assert_eq!(e.host.text.items.item(SlotArray::Inventory, 0), SlotItem::default());
        assert!(e.host.text.items.actions.contains(&ItemAction::SwapEquipSlot { array: SlotArray::Inventory, context: 0, slot: 0 }));
    }

    /// State 5: page 0, point 5, a consumable (stack 5, max 999) and an empty mouse: Take, Take One, Favorite (cs 4009-4013).
    #[test]
    fn point_5_consumable_and_empty_mouse_shows_take_and_take_one() {
        let mut page = inventory_page(&new_page_host());
        let mut v = view();
        v.items.insert((SlotArray::Inventory, 5), it(6, 5, 999));
        let mut e = env(v, &[]);
        assert_eq!(point(&mut page, &mut e, 5), "[MouseLeft]: Take   [MouseRight]: Take One   [SmartCursor]: Favorite   ");
        assert_eq!(e.host.text.items.actions[0], ItemAction::ChangeDpadRadialBinding(5));
    }

    /// State 6: page 0, point 10, a full slot with a stack of the same type in the mouse: Place, Take One (3 < 999),
    /// Favorite, and Drop Item for the non-air mouse (cs 3998-4001, 4045, 4389-4393). No radial binding (mouse not air).
    #[test]
    fn point_10_full_slot_with_the_same_type_in_the_mouse() {
        let mut page = inventory_page(&new_page_host());
        let mut v = view();
        v.items.insert((SlotArray::Inventory, 10), it(6, 5, 999));
        v.mouse = it(6, 3, 999);
        let mut e = env(v, &[]);
        assert_eq!(
            point(&mut page, &mut e, 10),
            "[MouseLeft]: Place   [MouseRight]: Take One   [SmartCursor]: Favorite   [SmartSelect]: Drop Item   "
        );
        assert!(e.host.text.items.actions.is_empty());
    }

    /// State 7: page 0, point 0, an empty slot and a weapon in the mouse with SmartSelect pressed: Place, Drop Item, the
    /// drop, and the lock and revert of SmartSelect (cs 3995-4003, 4389-4399).
    #[test]
    fn point_0_empty_slot_with_an_item_in_the_mouse_drops_when_pressed() {
        let mut page = inventory_page(&new_page_host());
        let mut v = view();
        v.mouse = it(9, 1, 1);
        let mut e = env(v, &["SmartSelect"]);
        assert_eq!(point(&mut page, &mut e, 0), "[MouseLeft]: Place   [SmartSelect]: Drop Item   ");
        assert_eq!(e.host.out.slot_effects, lock_revert("SmartSelect"));
        assert_eq!(e.host.text.items.actions, vec![ItemAction::DropSelectedItem]);
    }

    /// State 8: page 1 coins, point 50 (context 1: no radial binding), a copper coin stack (20 of 100) and an empty mouse:
    /// Take, Take One (max 100 > 1), Favorite (cs 4009-4013, 4045). The shift flags are the default arm's.
    #[test]
    fn point_50_coin_slot_shows_take_and_take_one_without_a_radial_binding() {
        let mut page = coins_page(&new_page_host());
        let mut v = view();
        v.items.insert((SlotArray::Inventory, 50), it(71, 20, 100));
        let mut e = env(v, &[]);
        assert_eq!(point(&mut page, &mut e, 50), "[MouseLeft]: Take   [MouseRight]: Take One   [SmartCursor]: Favorite   ");
        assert_eq!(e.host.text.items.actions, shift_pair());
    }

    /// State 9: page 2 ammo, point 54 (context 2): an empty slot with a weapon in the mouse (cs 3995-4003 with context 2:
    /// Place, then Drop Item for the non-air mouse). No actions.
    #[test]
    fn point_54_ammo_slot_empty_with_a_weapon_in_the_mouse() {
        let mut page = crate::pages_inventory::ammo_page(&new_page_host());
        let mut v = view();
        v.mouse = equip(3);
        let mut e = env(v, &[]);
        assert_eq!(point(&mut page, &mut e, 54), "[MouseLeft]: Place   [SmartSelect]: Drop Item   ");
        assert!(e.host.text.items.actions.is_empty());
    }

    /// State 10: page 0, point 300 (the trash, context 6 by the `ref` overload): a slot item with a mouse item gives Trash
    /// (cs 4348). The trash item is copied back unchanged.
    #[test]
    fn point_300_trash_with_a_mouse_item_shows_trash() {
        let mut page = inventory_page(&new_page_host());
        let mut v = view();
        v.trash = it(4, 1, 1);
        v.mouse = it(9, 1, 1);
        let mut e = env(v, &[]);
        assert_eq!(point(&mut page, &mut e, 300), "[MouseLeft]: Trash   ");
        assert_eq!(e.host.text.items.trash, it(4, 1, 1));
        assert!(e.host.text.items.actions.is_empty());
    }

    /// State 11: the MouseLeft Select text of points 301, 302, 309, 310 (page 0) and 312, 313, 314 (page 3).
    #[test]
    fn the_mouse_left_points_show_select() {
        let want = "[MouseLeft]: Select   ";
        let mut page0 = inventory_page(&new_page_host());
        let mut e = env(view(), &[]);
        for id in [301, 302, 309, 310] {
            assert_eq!(point(&mut page0, &mut e, id), want, "point {id}");
        }
        let mut page3 = armor_page(&new_page_host());
        for id in [312, 313, 314] {
            assert_eq!(point(&mut page3, &mut e, id), want, "point {id}");
        }
    }

    /// State 12: point 311 (the journey exit) has no `OnSpecialInteracts` (cs 245), so its text is empty.
    #[test]
    fn point_311_has_no_text() {
        let mut page = inventory_page(&new_page_host());
        let mut e = env(view(), &[]);
        assert_eq!(point(&mut page, &mut e, 311), "");
        assert!(e.host.text.items.actions.is_empty());
    }

    /// State 13: page 3, point 100 (armour slot 0, context 8, demon heart rule not reached): an equippable armour piece
    /// and an empty mouse: Take and Loadout Share (no Equip for context 8, cs 4062-4078 and 4142-4146).
    #[test]
    fn point_100_armour_shows_take_and_loadout_share() {
        let mut page = armor_page(&new_page_host());
        let mut v = view();
        v.items.insert((SlotArray::Armor, 0), equip(7));
        let mut e = env(v, &[]);
        assert_eq!(point(&mut page, &mut e, 100), "[MouseLeft]: Take   [SmartCursor]: Loadout Share   ");
        assert_eq!(e.host.text.items.actions, shift_pair());
    }

    /// State 14: page 3, point 103 (the accessory column 3, context 10): the visible accessory gives Hide visuals, then
    /// Loadout Share (cs 4142-4146, the `hideVisibleAccessory` flag of slot 3 is false).
    #[test]
    fn point_103_accessory_shows_hide_visuals_and_loadout_share() {
        let mut page = armor_page(&new_page_host());
        let mut v = view();
        v.items.insert((SlotArray::Armor, 3), equip(11));
        let mut e = env(v, &[]);
        assert_eq!(point(&mut page, &mut e, 103), "[MouseLeft]: Take   [Grapple]: Hide visuals   [SmartCursor]: Loadout Share   ");
    }

    /// State 15: page 3, point 120 (the dye column, context 12 on the Dye array, slot 0): a dye in the slot with the
    /// visible flag false gives Take and Hide visuals, and no fast use (cs 4260-4273).
    #[test]
    fn point_120_dye_slot_shows_hide_visuals() {
        let mut page = armor_page(&new_page_host());
        let mut v = view();
        v.items.insert((SlotArray::Dye, 0), SlotItem { dye: 4, ..it(13, 1, 1) });
        let mut e = env(v, &[]);
        assert_eq!(point(&mut page, &mut e, 120), "[MouseLeft]: Take   [Grapple]: Hide visuals   ");
        assert!(e.host.text.items.actions.is_empty());
    }

    /// State 16: the demon heart rule of the armour column (cs 483-485): point 108 with the accessory not shown moves to
    /// slot 9; 9 % 10 >= 3 and flag2 is false, so context 10 (the accessory context).
    #[test]
    fn point_108_demon_heart_column_moves_to_slot_nine_when_not_shown() {
        let mut page = armor_page(&new_page_host());
        let mut v = view();
        v.items.insert((SlotArray::Armor, 9), equip(11));
        let mut e = env(v, &[]);
        e.host.facts.demon_heart_accessory_shown = false;
        assert_eq!(point(&mut page, &mut e, 108), "[MouseLeft]: Take   [Grapple]: Hide visuals   [SmartCursor]: Loadout Share   ");
    }

    /// The texts need the lookup: a host without one panics with the message (a caller that did not set it).
    #[test]
    #[should_panic(expected = "LinkHost::text.lookup is not set")]
    fn a_host_without_a_lookup_panics() {
        let mut page = inventory_page(&new_page_host());
        let mut host = new_page_host();
        host.text.items = view();
        let mut e = PageEnv { host };
        page.link_map[0].special_interactions(&mut e);
    }
}
