//! `ItemSlot.GetGamepadInstructions(Item[] inv, int context, int slot)` (plan 71, 9c3b; ItemSlot.cs 3983-4505, every
//! context) and the two short overloads that call it (cs 3965-3977).
//!
//! The function builds the gamepad hint text of one slot and, when a grapple, smart cursor or smart select press is
//! seen (`CanExecuteCommand() && PlayerInput.Triggers.JustPressed.X`), performs the action. Here the text is returned
//! and the actions are split in two:
//! - the actions on items and on the player (`TryOpenContainer`, `TryItemSwap`, `SwapEquip`, `ToggleFavorited`,
//! `ToggleLoadoutShare`, the accessory and misc toggles, pets, lights, the super cart, the crafting UI, the page and pip
//!   changes, the simulated left click) go through [`ItemInstructionHost`], which the caller implements with vanilla's
//!   code. The host reads (`inv[slot]`, `Main.mouseItem`, the player flags) are read again at the point of use, so a
//!   swap earlier in the same call is seen, as in vanilla.
//! - the lock of a gamepad button and the revert to mouse mode are [`SlotEffect`] values, in vanilla's order, for the
//!   caller to apply after the call (the same rule as 9c3a).
//!
//! Item predicates (`ItemID.Sets.*`, `Item.CanBeEquipped`, `CanHavePrefixes`, `CanBeQuickUsed`, `IsAir`) are the
//! [`SlotItem`] fields, filled by the caller. Texts come through [`InstructionLookup`]: `Lang.misc[n]` is
//! `"LegacyMisc.n"`, `Lang.inter[n]` is `"LegacyInterface.n"`, `Language.GetTextValue(key)` is the key itself.
//!
//! Static arrays: vanilla's `singleSlotArray` (the short overloads) is [`SlotArray::Null`] here, slot 0. The host keeps
//! that one item in [`ItemInstructionHost::set_single_item`] / [`ItemInstructionHost::single_item`], and
//! `slot_item(SlotArray::Null, 0)` must return it. `SlotArray::Null` is never `player.dye` or `player.miscDyes`, so the
//! dye identity tests (cs 4260, 4264) are false for it, as in vanilla.
//!
//! Vanilla quirks kept (each is a comment at the place): `GetCraftSlotGamepadInstructions` is not here (9c3a); the
//! `Main.mouseLeftRelease = false` is only in the empty-slot branch of contexts 16-20 (cs 4226); the cases of the
//! `switch (context)` that `return s` skip the fast-use and building-mode lines; the crafting, banners and pips cases
//! do not revert to mouse mode (cs 4423-4473); `canQuickDropAt` and `canLoadoutShareAt` are the two tables of cs
//! 367-371 and 409-416.
//!
//! Not ported here (the caller's): the `GetAlternateClickAction` table and its LeftClick (both in ItemSlot.cs outside
//! this range), `TryOpenContainer`, `TryItemSwap`, `SwapEquip(inv, context, slot)`, `ToggleFavorited`,
//! `ToggleLoadoutShare`, `DropSelectedItem`, `GetItem(..., ReturnItemShowAsNew)`, the `NetMessage` sends, the sound.

use crate::input_state::{InputEnv, InputState};
use crate::instructions::{build_command, InstructionLookup};
use crate::item_slot_gamepad::{
    binding, can_do_simulated_click_action, try_entering_building_mode, try_entering_fast_use_mode, SlotEffect, SlotEnv, SlotHost,
    SlotItem,
};
use crate::key_config::KeyConfiguration;
use crate::links_initializer::SlotArray;
use crate::triggers::TriggersPack;

/// The item and player operations that `GetGamepadInstructions` reads or performs (each names its C# expression).
/// Every read is a fresh call: the function reads the state again after an action, as the C# does.
pub trait ItemInstructionHost: SlotHost {
    /// `inv[slot]` of the array (`Null` with slot 0 is the static single-item array, see the module doc).
    fn slot_item(&self, array: SlotArray, slot: i32) -> SlotItem;
    /// The static single-item array's item (`singleSlotArray[0]`), for the short overloads.
    fn single_item(&self) -> SlotItem;
    /// `singleSlotArray[0] = inv` (the copy in of `GetGamepadInstructions(ref Item inv, ...)`).
    fn set_single_item(&mut self, item: SlotItem);
    /// Whether `singleSlotArray[0]` is non-null (the short overloads return "" otherwise). The default is true: the
    /// slot fixtures always have it set.
    fn single_item_set(&self) -> bool {
        true
    }
    /// `player.hideVisibleAccessory[slot]`.
    fn hide_visible_accessory(&self, slot: i32) -> bool;
    /// `player.hideMisc[slot]`.
    fn hide_misc(&self, slot: i32) -> bool;
    /// `player.enabledSuperCart`.
    fn enabled_super_cart(&self) -> bool;
    /// `player.chest` (context 0 shows the radial binding only when it is -1).
    fn chest(&self) -> i32;
    /// `UILinkPointNavigator.CurrentPage`.
    fn current_nav_page(&self) -> i32;
    /// `Main.bannerUI.AnyAvailableBanners`.
    fn any_available_banners(&self) -> bool;
    /// `localPlayer.ItemSpace(Main.mouseItem).CanTakeItemToPersonalInventory` (cs 4401).
    fn mouse_can_take_to_personal(&self) -> bool;
    /// `Main.netMode == 1` (the client sends `NetMessage.SendData(4, ...)` after its player changes).
    fn is_client(&self) -> bool;
    /// `GetAlternateClickAction(inv, context, slot)`: the hint text (`gamepadHintText.Value`) and the `cursorOverride`,
    /// or None. The table is the caller's (outside cs 3983-4505).
    fn alternate_click_action(&self, array: SlotArray, context: i32, slot: i32) -> Option<(String, i32)>;

    /// `player.DpadRadial.ChangeBinding(slot)` (cs 4007).
    fn change_dpad_radial_binding(&mut self, slot: i32);
    /// `TryOpenContainer(inv, context, slot, player)` (cs 4020).
    fn try_open_container(&mut self, array: SlotArray, context: i32, slot: i32);
    /// `TryItemSwap(inv[slot])` (cs 4030).
    fn try_item_swap(&mut self, array: SlotArray, slot: i32);
    /// `SwapEquip(inv, context, slot)` (cs 4040, 4083). Not the `SwapEquip(ref Main.mouseItem)` of `SlotHost`.
    fn swap_equip_slot(&mut self, array: SlotArray, context: i32, slot: i32);
    /// `ToggleFavorited(inv[slot])` (cs 4048, 4093).
    fn toggle_favorited(&mut self, array: SlotArray, slot: i32);
    /// `ToggleLoadoutShare(inv, context, slot)` (cs 4184).
    fn toggle_loadout_share(&mut self, array: SlotArray, context: i32, slot: i32);
    /// `player.hideVisibleAccessory[slot] = !player.hideVisibleAccessory[slot]` (cs 4146, 4202, 4276).
    fn toggle_hide_visible_accessory(&mut self, slot: i32);
    /// `player.hideMisc[slot] = !player.hideMisc[slot]` (cs 4292).
    fn toggle_hide_misc(&mut self, slot: i32);
    /// `player.TogglePet()` (cs 4164, 4220).
    fn toggle_pet(&mut self);
    /// `player.ToggleLight()` (cs 4168, 4224).
    fn toggle_light(&mut self);
    /// `player.enabledSuperCart = !player.enabledSuperCart` (cs 4334).
    fn toggle_super_cart(&mut self);
    /// `Main.mouseLeftRelease = false` (cs 4226; only the empty-slot branch of contexts 16-20).
    fn clear_mouse_left_release(&mut self);
    /// `SoundEngine.PlaySound(12)`.
    fn play_sound_12(&mut self);
    /// `NetMessage.SendData(4, -1, -1, null, Main.myPlayer)` (the caller calls it only when `is_client()`).
    fn send_player_info(&mut self);
    /// `player.DropSelectedItem()` (cs 4396).
    fn drop_selected_item(&mut self);
    /// `Main.mouseItem = player.GetItem(Main.mouseItem, GetItemSettings.ReturnItemShowAsNew)` (cs 4406).
    fn return_mouse_item_to_inventory(&mut self);
    /// `NewCraftingUI.Close(quiet: true, returnToInventory: true)` (cs 4427).
    fn new_crafting_close_to_inventory(&mut self);
    /// `NewCraftingUI.ToggleInInventory()` (cs 4439).
    fn new_crafting_toggle_in_inventory(&mut self);
    /// `UILinkPointNavigator.ChangePage(page)`.
    fn change_nav_page(&mut self, page: i32);
    /// `Main.TryChangePipsPage(Main.PipPage.Banners)` when `banners`, else `Main.PipPage.Recipes` (cs 4447, 4470).
    fn try_change_pips_page(&mut self, banners: bool);
    /// `ItemSlot.ShiftForcedOn = on` (cs 4477, 4495).
    fn set_shift_forced_on(&mut self, on: bool);
    /// The simulated click (cs 4484-4490): `Main.mouseLeft` and `Main.cursorOverride` are set to `true` and
    /// `cursor_override`, `LeftClick(inv, context, slot)` runs, and both are restored. The save and restore are the
    /// host's.
    fn simulated_left_click(&mut self, array: SlotArray, context: i32, slot: i32, cursor_override: i32);
}

/// `canLoadoutShareAt[context]` (ItemSlot.cs 367-371): contexts 8-12.
pub fn can_loadout_share_at(context: i32) -> bool {
    matches!(context, 8..=12)
}

/// `canQuickDropAt[context]` (ItemSlot.cs 409-416): contexts 0, 1, 2, 3, 4, 6, 15, 32.
pub fn can_quick_drop_at(context: i32) -> bool {
    matches!(context, 0 | 1 | 2 | 3 | 4 | 6 | 15 | 32)
}

/// `PlayerInput.BuildCommand(Lang.x[n].Value or GetTextValue(key), KeyStatus[names...])` with the text key resolved
/// through the lookup. Each name is one `ProfileGamepadUI.KeyStatus` entry.
fn cmd(lookup: &dyn InstructionLookup, kc: &KeyConfiguration, key: &str, names: &[&str]) -> String {
    cmd_text(lookup, kc, &lookup.text(key), names)
}

/// `BuildCommand` with a text that is already resolved (the cases that compute the key first).
fn cmd_text(lookup: &dyn InstructionLookup, kc: &KeyConfiguration, text: &str, names: &[&str]) -> String {
    let lists: Vec<&[String]> = names.iter().map(|n| binding(kc, n)).collect();
    build_command(text, &lists, lookup)
}

/// The lock and revert of the presses that end with `LockGamepadButtons` and `TryRevertingToMouseMode`.
fn lock_and_revert(out: &mut Vec<SlotEffect>, button: &'static str) {
    out.push(SlotEffect::LockGamepadButtons(button));
    out.push(SlotEffect::TryRevertingToMouseMode);
}

/// The common tail of the toggles of cs 4276-4283, 4292-4299, 4334-4341 and 4146-4153: sound, the client's player
/// sync, the lock and the revert.
fn press_tail(host: &mut dyn ItemInstructionHost, out: &mut Vec<SlotEffect>) {
    host.play_sound_12();
    if host.is_client() {
        host.send_player_info();
    }
    lock_and_revert(out, "Grapple");
}

/// The visible accessory line (cs 4142-4155, 4198-4210, 4272-4284): "LegacyMisc.77" when the accessory is hidden,
/// else "LegacyMisc.78", with the Grapple binding; a press toggles it.
fn visible_accessory_line(
    host: &mut dyn ItemInstructionHost,
    env: &SlotEnv,
    triggers: &TriggersPack,
    kc: &KeyConfiguration,
    lookup: &dyn InstructionLookup,
    out: &mut Vec<SlotEffect>,
    slot: i32,
) -> String {
    let flag = host.hide_visible_accessory(slot);
    let text = cmd(lookup, kc, if flag { "LegacyMisc.77" } else { "LegacyMisc.78" }, &["Grapple"]);
    if env.can_execute_command() && triggers.just_pressed.grapple() {
        host.toggle_hide_visible_accessory(slot);
        press_tail(host, out);
    }
    text
}

/// The misc slot line of contexts 16-20 for slots 0 and 1 (cs 4156-4178, 4212-4234): the text by `hideMisc[slot]`;
/// a press toggles the pet (slot 0) or the light (slot 1). `clear_release` is true in the empty-slot branch (cs 4226).
fn misc_line(
    host: &mut dyn ItemInstructionHost,
    env: &SlotEnv,
    triggers: &TriggersPack,
    kc: &KeyConfiguration,
    lookup: &dyn InstructionLookup,
    out: &mut Vec<SlotEffect>,
    slot: i32,
    clear_release: bool,
) -> String {
    let flag = host.hide_misc(slot);
    let text = cmd(lookup, kc, if flag { "LegacyMisc.77" } else { "LegacyMisc.78" }, &["Grapple"]);
    if env.can_execute_command() && triggers.just_pressed.grapple() {
        if slot == 0 {
            host.toggle_pet();
        }
        if slot == 1 {
            host.toggle_light();
        }
        if clear_release {
            host.clear_mouse_left_release();
        }
        press_tail(host, out);
    }
    text
}

/// The empty-state Equip-style swap line (cs 4037-4043, 4078-4086, 4080): `LegacyMisc.67` with Grapple, a press swaps.
fn equip_line(
    host: &mut dyn ItemInstructionHost,
    env: &SlotEnv,
    triggers: &TriggersPack,
    kc: &KeyConfiguration,
    lookup: &dyn InstructionLookup,
    out: &mut Vec<SlotEffect>,
    array: SlotArray,
    context: i32,
    slot: i32,
) -> String {
    let text = cmd(lookup, kc, "LegacyMisc.67", &["Grapple"]);
    if env.can_execute_command() && triggers.just_pressed.grapple() {
        host.swap_equip_slot(array, context, slot);
        lock_and_revert(out, "Grapple");
    }
    text
}

/// The `GetGamepadInstructions(Item[] inv, int context, int slot)` overload (cs 3983-4505). `env.allow_execution` is
/// `CanExecuteCommand()`. `state` and `input_env` are the input layer's memory and the caller's facts for the fast
/// use and building-mode entries (cs 4500-4502), whose item values must match `slot_item` and `Main.mouseItem` (the
/// caller keeps them in step, as 9c3a notes). Returns the text; the locks and reverts are appended to `out`.
#[allow(clippy::too_many_arguments)]
pub fn get_gamepad_instructions(
    host: &mut dyn ItemInstructionHost,
    env: &mut SlotEnv,
    state: &mut InputState,
    input_env: &mut InputEnv,
    array: SlotArray,
    context: i32,
    slot: i32,
    triggers: &TriggersPack,
    kc: &KeyConfiguration,
    lookup: &dyn InstructionLookup,
    out: &mut Vec<SlotEffect>,
) -> String {
    let mut s = String::new();

    // cs 3991-4057: contexts 0, 1, 2 (the inventory).
    if matches!(context, 0 | 1 | 2) {
        let item = host.slot_item(array, slot);
        if item.item_type > 0 && item.stack > 0 {
            let mouse = host.mouse_item();
            if mouse.item_type > 0 {
                s += &cmd(lookup, kc, "LegacyMisc.65", &["MouseLeft"]);
                if item.item_type == mouse.item_type && mouse.stack < item.max_stack && item.max_stack > 1 {
                    s += &cmd(lookup, kc, "LegacyMisc.55", &["MouseRight"]);
                }
            } else {
                if context == 0 && host.chest() == -1 && env.can_execute_command() {
                    host.change_dpad_radial_binding(slot);
                }
                s += &cmd(lookup, kc, "LegacyMisc.54", &["MouseLeft"]);
                if item.max_stack > 1 {
                    s += &cmd(lookup, kc, "LegacyMisc.55", &["MouseRight"]);
                }
            }
            if item.openable_bag {
                s += &cmd(lookup, kc, "UI.ActionOpen", &["Grapple"]);
                if env.can_execute_command() && triggers.just_pressed.grapple() {
                    host.try_open_container(array, context, slot);
                    lock_and_revert(out, "Grapple");
                }
            } else if item.has_item_swap {
                s += &cmd(lookup, kc, "UI.ActionChangeType", &["Grapple"]);
                if env.can_execute_command() && triggers.just_pressed.grapple() {
                    host.try_item_swap(array, slot);
                    lock_and_revert(out, "Grapple");
                }
            } else if item.stack == 1 && item.can_be_equipped {
                s += &equip_line(host, env, triggers, kc, lookup, out, array, context, slot);
            }
            s += &cmd(lookup, kc, "LegacyMisc.83", &["SmartCursor"]);
            if env.can_execute_command() && triggers.just_pressed.smart_cursor() {
                host.toggle_favorited(array, slot);
                lock_and_revert(out, "SmartCursor");
            }
        } else if host.mouse_item().item_type > 0 {
            s += &cmd(lookup, kc, "LegacyMisc.65", &["MouseLeft"]);
        }
    }

    // cs 4058-4103: contexts 3, 4, 32 (the chests and the armour or equip slots with a favourite toggle in 32).
    if matches!(context, 3 | 4 | 32) {
        let item = host.slot_item(array, slot);
        if item.item_type > 0 && item.stack > 0 {
            let mouse = host.mouse_item();
            if mouse.item_type > 0 {
                s += &cmd(lookup, kc, "LegacyMisc.65", &["MouseLeft"]);
                if item.item_type == mouse.item_type && mouse.stack < item.max_stack && item.max_stack > 1 {
                    s += &cmd(lookup, kc, "LegacyMisc.55", &["MouseRight"]);
                }
            } else {
                s += &cmd(lookup, kc, "LegacyMisc.54", &["MouseLeft"]);
                if item.max_stack > 1 {
                    s += &cmd(lookup, kc, "LegacyMisc.55", &["MouseRight"]);
                }
            }
            if item.stack == 1 && item.can_be_equipped {
                s += &equip_line(host, env, triggers, kc, lookup, out, array, context, slot);
            }
            if context == 32 {
                s += &cmd(lookup, kc, "LegacyMisc.83", &["SmartCursor"]);
                if env.can_execute_command() && triggers.just_pressed.smart_cursor() {
                    host.toggle_favorited(array, slot);
                    lock_and_revert(out, "SmartCursor");
                }
            }
        } else if host.mouse_item().item_type > 0 {
            s += &cmd(lookup, kc, "LegacyMisc.65", &["MouseLeft"]);
        }
    }

    // cs 4104-4124: context 15 (the shop: buy, buy more, sell).
    if context == 15 {
        let item = host.slot_item(array, slot);
        if item.item_type > 0 && item.stack > 0 {
            let mouse = host.mouse_item();
            if mouse.item_type > 0 {
                if item.item_type == mouse.item_type && mouse.stack < item.max_stack && item.max_stack > 1 {
                    s += &cmd(lookup, kc, "LegacyMisc.91", &["MouseRight"]);
                }
            } else {
                s += &cmd(lookup, kc, "LegacyMisc.90", &["MouseLeft", "MouseRight"]);
            }
        } else if host.mouse_item().item_type > 0 {
            s += &cmd(lookup, kc, "LegacyMisc.92", &["MouseLeft"]);
        }
    }

    // cs 4125-4237: contexts 8, 9, 10, 11, 16, 17, 19, 20 (the equip and accessory slots, the misc equips, the pet and
    // light toggles in 16-20, the loadout share in 8-12).
    if matches!(context, 8 | 9 | 10 | 11 | 16 | 17 | 19 | 20) {
        let item = host.slot_item(array, slot);
        let misc_slot = matches!(context, 16..=20) && slot < 2;
        if item.item_type > 0 && item.stack > 0 {
            let mouse = host.mouse_item();
            if mouse.item_type > 0 {
                if mouse.stack == 1 && mouse.can_be_equipped {
                    s += &cmd(lookup, kc, "LegacyMisc.65", &["MouseLeft"]);
                }
            } else {
                s += &cmd(lookup, kc, "LegacyMisc.54", &["MouseLeft"]);
            }
            if context == 10 {
                s += &visible_accessory_line(host, env, triggers, kc, lookup, out, slot);
            }
            if misc_slot {
                s += &misc_line(host, env, triggers, kc, lookup, out, slot, false);
            }
            if can_loadout_share_at(context) {
                s += &cmd(lookup, kc, "UI.LoadoutShare", &["SmartCursor"]);
                if env.can_execute_command() && triggers.just_pressed.smart_cursor() {
                    host.toggle_loadout_share(array, context, slot);
                    lock_and_revert(out, "SmartCursor");
                }
            }
        } else {
            if host.mouse_item().item_type > 0 && host.mouse_item().can_be_equipped {
                s += &cmd(lookup, kc, "LegacyMisc.65", &["MouseLeft"]);
            }
            if context == 10 {
                s += &visible_accessory_line(host, env, triggers, kc, lookup, out, slot);
            }
            if misc_slot {
                s += &misc_line(host, env, triggers, kc, lookup, out, slot, true);
            }
        }
    }

    // cs 4238-4309: contexts 12, 25, 27, 33 (the dye slots). Each path returns (cs 4309).
    if matches!(context, 12 | 25 | 27 | 33) {
        let item = host.slot_item(array, slot);
        if item.item_type > 0 && item.stack > 0 {
            let mouse = host.mouse_item();
            if mouse.item_type > 0 {
                if mouse.dye > 0 {
                    s += &cmd(lookup, kc, "LegacyMisc.65", &["MouseLeft"]);
                }
            } else {
                s += &cmd(lookup, kc, "LegacyMisc.54", &["MouseLeft"]);
            }
            // The dye identity tests (cs 4260, 4264): only the player's own dye arrays.
            let num = match array {
                SlotArray::Dye => slot,
                SlotArray::MiscDyes => 10 + slot,
                _ => -1,
            };
            if num != -1 {
                if num < 10 {
                    let flag6 = host.hide_visible_accessory(slot);
                    s += &cmd(lookup, kc, if flag6 { "LegacyMisc.77" } else { "LegacyMisc.78" }, &["Grapple"]);
                    if env.can_execute_command() && triggers.just_pressed.grapple() {
                        host.toggle_hide_visible_accessory(slot);
                        press_tail(host, out);
                    }
                } else {
                    let flag7 = host.hide_misc(slot);
                    s += &cmd(lookup, kc, if flag7 { "LegacyMisc.77" } else { "LegacyMisc.78" }, &["Grapple"]);
                    if env.can_execute_command() && triggers.just_pressed.grapple() {
                        host.toggle_hide_misc(slot);
                        press_tail(host, out);
                    }
                }
            }
        } else {
            let mouse = host.mouse_item();
            if mouse.item_type > 0 && mouse.dye > 0 {
                s += &cmd(lookup, kc, "LegacyMisc.65", &["MouseLeft"]);
            }
        }
        return s;
    }

    // cs 4310-4344: context 18 (the super cart). Returns (cs 4343).
    if context == 18 {
        let item = host.slot_item(array, slot);
        if item.item_type > 0 && item.stack > 0 {
            let mouse = host.mouse_item();
            if mouse.item_type > 0 {
                if mouse.dye > 0 {
                    s += &cmd(lookup, kc, "LegacyMisc.65", &["MouseLeft"]);
                }
            } else {
                s += &cmd(lookup, kc, "LegacyMisc.54", &["MouseLeft"]);
            }
        } else {
            let mouse = host.mouse_item();
            if mouse.item_type > 0 && mouse.dye > 0 {
                s += &cmd(lookup, kc, "LegacyMisc.65", &["MouseLeft"]);
            }
        }
        let enabled = host.enabled_super_cart();
        s += &cmd(lookup, kc, if enabled { "UI.DisableSuperCart" } else { "UI.EnableSuperCart" }, &["Grapple"]);
        if env.can_execute_command() && triggers.just_pressed.grapple() {
            host.toggle_super_cart();
            press_tail(host, out);
        }
        return s;
    }

    // cs 4345-4354: context 6 (the trash). Returns (cs 4354).
    if context == 6 {
        let item = host.slot_item(array, slot);
        if item.item_type > 0 && item.stack > 0 {
            if host.mouse_item().item_type <= 0 {
                s += &cmd(lookup, kc, "LegacyMisc.54", &["MouseLeft"]);
            } else {
                s += &cmd(lookup, kc, "LegacyMisc.74", &["MouseLeft"]);
            }
        } else if host.mouse_item().item_type > 0 {
            s += &cmd(lookup, kc, "LegacyMisc.74", &["MouseLeft"]);
        }
        return s;
    }

    // cs 4355-4386: contexts 5 and 7 (the prefix and material flags). Breaks: the bottom part still runs.
    if matches!(context, 5 | 7) {
        let mouse = host.mouse_item();
        let flag5 = match context {
            5 => mouse.can_have_prefixes || mouse.item_type == 0,
            _ => mouse.material,
        };
        let item = host.slot_item(array, slot);
        if item.item_type > 0 && item.stack > 0 {
            if host.mouse_item().item_type > 0 {
                if flag5 {
                    s += &cmd(lookup, kc, "LegacyMisc.65", &["MouseLeft"]);
                }
            } else {
                s += &cmd(lookup, kc, "LegacyMisc.54", &["MouseLeft"]);
            }
        } else if host.mouse_item().item_type > 0 && flag5 {
            s += &cmd(lookup, kc, "LegacyMisc.65", &["MouseLeft"]);
        }
    }

    // cs 4388-4411: the mouse item is not air (quick drop or the transfer to the personal inventory).
    if !host.mouse_item().is_air() {
        if can_quick_drop_at(context) {
            s += &cmd(lookup, kc, "LegacyInterface.121", &["SmartSelect"]);
            if env.can_execute_command() && triggers.just_pressed.smart_select() {
                host.drop_selected_item();
                lock_and_revert(out, "SmartSelect");
            }
        } else if host.mouse_can_take_to_personal() {
            s += &cmd(lookup, kc, "LegacyMisc.76", &["SmartSelect"]);
            if env.can_execute_command() && triggers.just_pressed.smart_select() {
                host.return_mouse_item_to_inventory();
                lock_and_revert(out, "SmartSelect");
            }
        }
    } else {
        match context {
            // cs 4416-4453: the crafting windows. The text key follows the grid mode (CraftingUI.cs 88-97).
            22 | 41 | 42 | 43 => {
                let classic = env.crafting_grid_classic;
                let key = if classic { "GameUI.CraftingWindowClassic" } else { "GameUI.CraftingWindow" };
                s += &cmd(lookup, kc, key, &["SmartCursor"]);
                if env.can_execute_command() && triggers.just_pressed.smart_cursor() {
                    if classic {
                        host.new_crafting_close_to_inventory();
                        if host.current_nav_page() == 10 {
                            host.change_nav_page(9);
                        } else {
                            host.change_nav_page(10);
                        }
                    } else {
                        host.new_crafting_toggle_in_inventory();
                    }
                }
                if !env.in_guide_craft_menu && host.any_available_banners() && context == 22 {
                    s += &cmd(lookup, kc, "UI.CyclePipsToBanners", &["SmartSelect"]);
                    if env.can_execute_command() && triggers.just_pressed.smart_select() {
                        host.try_change_pips_page(true);
                        host.change_nav_page(22);
                        out.push(SlotEffect::LockGamepadButtons("SmartSelect"));
                    }
                }
            }
            // cs 4454-4474: the banners window and the crafting pips.
            35 => {
                s += &cmd(lookup, kc, "GameUI.BannersWindow", &["SmartCursor"]);
                if env.can_execute_command() && triggers.just_pressed.smart_cursor() {
                    if host.current_nav_page() == 23 {
                        host.change_nav_page(22);
                    } else {
                        host.change_nav_page(23);
                    }
                }
                s += &cmd(lookup, kc, "UI.CyclePipsToCrafting", &["SmartSelect"]);
                if env.can_execute_command() && triggers.just_pressed.smart_select() {
                    host.try_change_pips_page(false);
                    host.change_nav_page(9);
                    out.push(SlotEffect::LockGamepadButtons("SmartSelect"));
                }
            }
            // cs 4475-4497: the simulated click through the alternate action.
            _ => {
                host.set_shift_forced_on(true);
                if let Some((text, cursor_override)) = host.alternate_click_action(array, context, slot) {
                    s += &cmd_text(lookup, kc, &text, &["SmartSelect"]);
                    if can_do_simulated_click_action(env) && env.can_execute_command() && triggers.just_pressed.smart_select() {
                        host.simulated_left_click(array, context, slot, cursor_override);
                        lock_and_revert(out, "SmartSelect");
                    }
                }
                host.set_shift_forced_on(false);
            }
        }
    }

    // cs 4500-4503: the fast use entry, then the building-mode entry if the fast use did not apply.
    let slot_item = host.slot_item(array, slot);
    let mouse = host.mouse_item();
    if !try_entering_fast_use_mode(&slot_item, context, slot, &mouse, env, state, input_env, triggers, kc, lookup, &mut s) {
        try_entering_building_mode(&slot_item, context, slot, &mouse, env, state, input_env, triggers, kc, lookup, &mut s);
    }
    s
}

/// `GetGamepadInstructions(int context = 0)` (cs 3965-3968): the array overload on the static single-item array, with
/// no copy in or out.
#[allow(clippy::too_many_arguments)]
pub fn gamepad_instructions_context(
    host: &mut dyn ItemInstructionHost,
    env: &mut SlotEnv,
    state: &mut InputState,
    input_env: &mut InputEnv,
    context: i32,
    triggers: &TriggersPack,
    kc: &KeyConfiguration,
    lookup: &dyn InstructionLookup,
    out: &mut Vec<SlotEffect>,
) -> String {
    // `GetGamepadInstructions(int context)` reads `singleSlotArray[0]`; a null element gives "" (cs 3983-3990).
    if !host.single_item_set() {
        return String::new();
    }
    get_gamepad_instructions(host, env, state, input_env, SlotArray::Null, context, 0, triggers, kc, lookup, out)
}

/// `GetGamepadInstructions(ref Item inv, int context = 0)` (cs 3970-3977): copies `item` into the static array, runs
/// the array overload, and copies the item back (vanilla writes it back even when nothing changed).
#[allow(clippy::too_many_arguments)]
pub fn gamepad_instructions_ref(
    item: &mut SlotItem,
    host: &mut dyn ItemInstructionHost,
    env: &mut SlotEnv,
    state: &mut InputState,
    input_env: &mut InputEnv,
    context: i32,
    triggers: &TriggersPack,
    kc: &KeyConfiguration,
    lookup: &dyn InstructionLookup,
    out: &mut Vec<SlotEffect>,
) -> String {
    host.set_single_item(item.clone());
    let text = get_gamepad_instructions(host, env, state, input_env, SlotArray::Null, context, 0, triggers, kc, lookup, out);
    *item = host.single_item();
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_slot_gamepad::SlotHost;
    use crate::enums::InputMode;
    use crate::triggers::TriggersPack;
    use std::collections::HashMap;

    /// A host that records each action as one log line, and keeps the item and player state the actions change.
    #[derive(Default)]
    struct Fake {
        inv: HashMap<(SlotArray, i32), SlotItem>,
        single: SlotItem,
        mouse: SlotItem,
        hide_visible: Vec<bool>,
        hide_misc: Vec<bool>,
        super_cart: bool,
        chest: i32,
        page: i32,
        banners: bool,
        take_personal: bool,
        client: bool,
        alt: Option<(String, i32)>,
        log: Vec<String>,
    }

    impl SlotHost for Fake {
        fn mouse_item(&self) -> SlotItem {
            self.mouse.clone()
        }
        fn swap_equip_mouse_item(&mut self) {
            self.log.push("swap_equip_mouse".to_string());
        }
        fn quick_transfer_mouse_item_if_room(&mut self) {
            self.log.push("quick_transfer".to_string());
        }
        fn item_can_stack(&self, a: &SlotItem, b: &SlotItem) -> bool {
            a.item_type == b.item_type
        }
    }

    impl ItemInstructionHost for Fake {
        fn slot_item(&self, array: SlotArray, slot: i32) -> SlotItem {
            if array == SlotArray::Null {
                return self.single.clone();
            }
            self.inv.get(&(array, slot)).cloned().unwrap_or_default()
        }
        fn single_item(&self) -> SlotItem {
            self.single.clone()
        }
        fn set_single_item(&mut self, item: SlotItem) {
            self.single = item;
        }
        fn hide_visible_accessory(&self, slot: i32) -> bool {
            self.hide_visible[slot as usize]
        }
        fn hide_misc(&self, slot: i32) -> bool {
            self.hide_misc[slot as usize]
        }
        fn enabled_super_cart(&self) -> bool {
            self.super_cart
        }
        fn chest(&self) -> i32 {
            self.chest
        }
        fn current_nav_page(&self) -> i32 {
            self.page
        }
        fn any_available_banners(&self) -> bool {
            self.banners
        }
        fn mouse_can_take_to_personal(&self) -> bool {
            self.take_personal
        }
        fn is_client(&self) -> bool {
            self.client
        }
        fn alternate_click_action(&self, _array: SlotArray, _context: i32, _slot: i32) -> Option<(String, i32)> {
            self.alt.clone()
        }
        fn change_dpad_radial_binding(&mut self, slot: i32) {
            self.log.push(format!("dpad:{slot}"));
        }
        fn try_open_container(&mut self, _array: SlotArray, context: i32, slot: i32) {
            self.log.push(format!("open:{slot}:{context}"));
        }
        fn try_item_swap(&mut self, _array: SlotArray, slot: i32) {
            self.log.push(format!("item_swap:{slot}"));
        }
        /// `SwapEquip(inv, context, slot)` (ItemSlot.cs 3295-3420): the item goes to the player's equipment (ArmorSwap,
        /// EquipSwap, DyeSwap), the slot takes the equipment's old item (air in every fixture: the view models no
        /// equipment), and the mouse is not touched. The earlier stub moved the item into the mouse, which vanilla does not.
        fn swap_equip_slot(&mut self, array: SlotArray, context: i32, slot: i32) {
            self.log.push(format!("swap_equip:{slot}:{context}"));
            if array == SlotArray::Null {
                self.single = SlotItem::default();
            } else {
                self.inv.insert((array, slot), SlotItem::default());
            }
        }
        fn toggle_favorited(&mut self, _array: SlotArray, slot: i32) {
            self.log.push(format!("favorite:{slot}"));
        }
        fn toggle_loadout_share(&mut self, _array: SlotArray, context: i32, slot: i32) {
            self.log.push(format!("loadout:{context}:{slot}"));
        }
        fn toggle_hide_visible_accessory(&mut self, slot: i32) {
            self.log.push(format!("toggle_visible:{slot}"));
            self.hide_visible[slot as usize] = !self.hide_visible[slot as usize];
        }
        fn toggle_hide_misc(&mut self, slot: i32) {
            self.log.push(format!("toggle_misc:{slot}"));
            self.hide_misc[slot as usize] = !self.hide_misc[slot as usize];
        }
        fn toggle_pet(&mut self) {
            self.log.push("pet".to_string());
        }
        fn toggle_light(&mut self) {
            self.log.push("light".to_string());
        }
        fn toggle_super_cart(&mut self) {
            self.log.push("super_cart".to_string());
            self.super_cart = !self.super_cart;
        }
        fn clear_mouse_left_release(&mut self) {
            self.log.push("release_clear".to_string());
        }
        fn play_sound_12(&mut self) {
            self.log.push("sound12".to_string());
        }
        fn send_player_info(&mut self) {
            self.log.push("sync".to_string());
        }
        /// `Player.DropSelectedItem()` (Player.cs 5150-5160): with a non-air mouse the mouse item leaves the player (the
        /// probe's fixture 08 shows the mouse air after the drop); otherwise the selected inventory slot is dropped (not
        /// reached by a fixture: logged only).
        fn drop_selected_item(&mut self) {
            self.log.push("drop".to_string());
            if !self.mouse.is_air() {
                self.mouse = SlotItem::default();
            }
        }
        fn return_mouse_item_to_inventory(&mut self) {
            self.log.push("return_mouse".to_string());
        }
        fn new_crafting_close_to_inventory(&mut self) {
            self.log.push("craft_close".to_string());
        }
        fn new_crafting_toggle_in_inventory(&mut self) {
            self.log.push("craft_toggle".to_string());
        }
        fn change_nav_page(&mut self, page: i32) {
            self.log.push(format!("page:{page}"));
        }
        fn try_change_pips_page(&mut self, banners: bool) {
            self.log.push(format!("pips:{banners}"));
        }
        fn set_shift_forced_on(&mut self, on: bool) {
            self.log.push(format!("shift:{on}"));
        }
        fn simulated_left_click(&mut self, _array: SlotArray, _context: i32, slot: i32, cursor_override: i32) {
            self.log.push(format!("click:{slot}:{cursor_override}"));
        }
    }

    /// The English texts the lines use (LegacyMisc, LegacyInterface and the `Language.GetTextValue` keys), read from
    /// `terraria-reference/decompiled/Terraria.Localization.Content.en-US.Legacy.json` (LegacyMisc and LegacyInterface)
    /// and `Terraria.Localization.Content.en-US.json` (UI and GameUI). Any other key panics, so a wrong key fails.
    /// The glyph of a binding is `[name]`, the binding names are the key names (`kc()`).
    struct En;
    impl InstructionLookup for En {
        fn text(&self, key: &str) -> String {
            match key {
                "LegacyMisc.54" => "Take",
                "LegacyMisc.55" => "Take One",
                "LegacyMisc.60" => "Attack",
                "LegacyMisc.65" => "Place",
                "LegacyMisc.67" => "Equip",
                "LegacyMisc.74" => "Trash",
                "LegacyMisc.76" => "Transfer",
                "LegacyMisc.77" => "Show visuals",
                "LegacyMisc.78" => "Hide visuals",
                "LegacyMisc.83" => "Favorite",
                "LegacyMisc.90" => "Buy",
                "LegacyMisc.91" => "Buy More",
                "LegacyMisc.92" => "Sell",
                "LegacyInterface.121" => "Drop Item",
                "UI.ActionOpen" => "Open",
                "UI.ActionChangeType" => "Change Type",
                "UI.LoadoutShare" => "Loadout Share",
                "UI.EnableSuperCart" => "Enable Minecart Boost",
                "UI.DisableSuperCart" => "Disable Minecart Boost",
                "UI.CyclePipsToBanners" => "Claim Banners",
                "UI.CyclePipsToCrafting" => "Item Crafting",
                "GameUI.BannersWindow" => "Banners Window",
                "GameUI.CraftingWindow" => "Crafting Window",
                "GameUI.CraftingWindowClassic" => "Classic Crafting Window",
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

    const NAMES: [&str; 6] = ["MouseLeft", "MouseRight", "Grapple", "SmartCursor", "SmartSelect", "QuickMount"];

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

    fn fake() -> Fake {
        Fake { hide_visible: vec![false; 60], hide_misc: vec![false; 60], chest: -1, ..Default::default() }
    }

    /// An item with a type, a stack and a max stack; everything else is vanilla's air default.
    fn it(item_type: i32, stack: i32, max_stack: i32) -> SlotItem {
        SlotItem { item_type, stack, max_stack, ..Default::default() }
    }

    /// A single equippable item (Equip is offered for stack 1 with `CanBeEquipped`).
    fn equip(item_type: i32) -> SlotItem {
        SlotItem { can_be_equipped: true, ..it(item_type, 1, 1) }
    }

    /// The item facts of the vanilla items the probe pass E1c fixtures use (TextProbe `[fact]` lines, Item.SetDefaults).
    /// The Copper Shortsword (damage 5, useStyle 13, useTime 13, no ammo): a building item with an attack (LegacyMisc 60).
    fn shortsword(item: SlotItem) -> SlotItem {
        SlotItem { damage: 5, use_style: 13, use_time: 13, ..item }
    }
    /// The Copper Broadsword (damage 9, useStyle 1, useTime 20): the same attack rule.
    fn broadsword(item: SlotItem) -> SlotItem {
        SlotItem { damage: 9, use_style: 1, use_time: 20, ..item }
    }
    /// The Torch (damage -1, useStyle 1, useTime 10, createTile 4): a building item that places a tile (LegacyMisc 61).
    fn torch(item: SlotItem) -> SlotItem {
        SlotItem { damage: -1, use_style: 1, use_time: 10, create_tile: 4, ..item }
    }

    struct Run {
        text: String,
        effects: Vec<SlotEffect>,
        log: Vec<String>,
    }

    fn run(f: &mut Fake, array: SlotArray, context: i32, slot: i32, pressed: &[&str]) -> Run {
        let t = triggers(pressed);
        let k = kc();
        let mut env = SlotEnv::default();
        let mut state = InputState::default();
        let mut input_env = InputEnv::default();
        let mut out = Vec::new();
        let text = get_gamepad_instructions(f, &mut env, &mut state, &mut input_env, array, context, slot, &t, &k, &En, &mut out);
        Run { text, effects: out, log: std::mem::take(&mut f.log) }
    }

    fn lock_revert(button: &'static str) -> Vec<SlotEffect> {
        vec![SlotEffect::LockGamepadButtons(button), SlotEffect::TryRevertingToMouseMode]
    }

    fn s(parts: &[&str]) -> String {
        parts.concat()
    }

    // Each fixture below: the C# lines are cited in the comment; the text is the concatenation of the BuildCommand
    // strings (glyph, ": ", text, "   "), and the log lists the host calls in the C# order.

    /// F01, context 0, empty slot and empty mouse (cs 3991-4003 do not run; cs 4389 is air, cs 4414-4497 default:
    /// ShiftForcedOn on and off around the alternate action, which is absent).
    #[test]
    fn fixture_01_ctx0_empty_slot_empty_mouse() {
        let mut f = fake();
        let r = run(&mut f, SlotArray::Null, 0, 0, &[]);
        assert_eq!(r.text, "");
        assert!(r.effects.is_empty());
        assert_eq!(r.log, vec!["shift:true", "shift:false"]);
    }

    /// F02, context 0, a weapon (stack 1, equippable, no use style) and an empty mouse (cs 3995-4044): Take with the
    /// radial binding change, then Equip (cs 4035-4043), then Favorite (cs 4045). Mouse air, so the default arm.
    #[test]
    fn fixture_02_ctx0_weapon_empty_mouse() {
        let mut f = fake();
        f.single = equip(2);
        let r = run(&mut f, SlotArray::Null, 0, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[Grapple]: Equip   ", "[SmartCursor]: Favorite   "]));
        assert!(r.effects.is_empty());
        assert_eq!(r.log, vec!["dpad:0", "shift:true", "shift:false"]);
    }

    /// F03, as F02 with Grapple pressed (cs 4038-4043): SwapEquip puts the item into the equipment (ArmorSwap), the slot
    /// is air after it and the mouse is untouched (vanilla state: slot air, mouse air), so the bottom part gives no Drop
    /// Item (cs 4389: the mouse is air). Probe pass E1b: the earlier view moved the item into the mouse.
    #[test]
    fn fixture_03_ctx0_weapon_grapple_pressed_swaps() {
        let mut f = fake();
        f.single = equip(2);
        let r = run(&mut f, SlotArray::Null, 0, 0, &["Grapple"]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[Grapple]: Equip   ", "[SmartCursor]: Favorite   "]));
        assert_eq!(r.effects, lock_revert("Grapple"));
        assert_eq!(r.log, vec!["dpad:0", "swap_equip:0:0", "shift:true", "shift:false"]);
        assert_eq!(f.single, SlotItem::default(), "the slot is air after the equip swap");
        assert_eq!(f.mouse, SlotItem::default(), "the mouse is untouched by the equip swap");
    }

    /// F04, context 0, a consumable (stack 5, max 999) and an empty mouse (cs 4009-4013, 4045): Take, Take One,
    /// Favorite; no Equip (stack is not 1).
    #[test]
    fn fixture_04_ctx0_consumable_empty_mouse() {
        let mut f = fake();
        f.single = it(6, 5, 999);
        let r = run(&mut f, SlotArray::Null, 0, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[MouseRight]: Take One   ", "[SmartCursor]: Favorite   "]));
        assert_eq!(r.log, vec!["dpad:0", "shift:true", "shift:false"]);
    }

    /// F05, context 0, the same consumable with a mouse stack of the same type (cs 3998-4001: Place, then Take One
    /// since 3 < 999), then Favorite, then Drop Item because the mouse is not air (cs 4389-4393).
    #[test]
    fn fixture_05_ctx0_consumable_same_type_in_mouse() {
        let mut f = fake();
        f.single = it(6, 5, 999);
        f.mouse = it(6, 3, 999);
        let r = run(&mut f, SlotArray::Null, 0, 0, &[]);
        assert_eq!(
            r.text,
            s(&["[MouseLeft]: Place   ", "[MouseRight]: Take One   ", "[SmartCursor]: Favorite   ", "[SmartSelect]: Drop Item   "])
        );
        assert!(r.log.is_empty());
    }

    /// F06, context 0, an openable bag (`ItemID.Sets.OpenableBag`, cs 4015-4023), Grapple pressed: Open, then the try
    /// open, the lock and the revert. Bags are not equipped (the else-if chain stops at Open).
    #[test]
    fn fixture_06_ctx0_openable_bag_pressed_opens() {
        let mut f = fake();
        f.single = SlotItem { openable_bag: true, ..it(4, 1, 1) };
        let r = run(&mut f, SlotArray::Null, 0, 0, &["Grapple"]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[Grapple]: Open   ", "[SmartCursor]: Favorite   "]));
        assert_eq!(r.effects, lock_revert("Grapple"));
        assert_eq!(r.log, vec!["dpad:0", "open:0:0", "shift:true", "shift:false"]);
    }

    /// F07, context 0, an item-swap item (`ItemID.Sets.HasItemSwap`, cs 4025-4034): Change Type, no Equip.
    #[test]
    fn fixture_07_ctx0_item_swap_item() {
        let mut f = fake();
        f.single = SlotItem { has_item_swap: true, ..it(5, 1, 1) };
        let r = run(&mut f, SlotArray::Null, 0, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[Grapple]: Change Type   ", "[SmartCursor]: Favorite   "]));
        assert_eq!(r.log, vec!["dpad:0", "shift:true", "shift:false"]);
    }

    /// F08, context 0, empty slot and a mouse item, SmartSelect pressed (cs 4053-4055, then Drop Item at cs 4389-4399):
    /// the drop, the lock on SmartSelect and the revert.
    #[test]
    fn fixture_08_ctx0_empty_slot_mouse_item_drop_pressed() {
        let mut f = fake();
        f.mouse = it(9, 1, 1);
        let r = run(&mut f, SlotArray::Null, 0, 0, &["SmartSelect"]);
        assert_eq!(r.text, s(&["[MouseLeft]: Place   ", "[SmartSelect]: Drop Item   "]));
        assert_eq!(r.effects, lock_revert("SmartSelect"));
        assert_eq!(r.log, vec!["drop"]);
        assert_eq!(f.mouse, SlotItem::default(), "DropSelectedItem removes the mouse item (fixture 08: mouse air)");
    }

    /// F09, context 0, an equippable weapon in the slot and another in the mouse (cs 3995-4003 Place, 4035 Equip,
    /// 4045 Favorite), then Drop Item for the non-air mouse.
    #[test]
    fn fixture_09_ctx0_weapon_slot_weapon_mouse() {
        let mut f = fake();
        f.single = equip(2);
        f.mouse = equip(3);
        let r = run(&mut f, SlotArray::Null, 0, 0, &[]);
        assert_eq!(
            r.text,
            s(&["[MouseLeft]: Place   ", "[Grapple]: Equip   ", "[SmartCursor]: Favorite   ", "[SmartSelect]: Drop Item   "])
        );
        assert!(r.log.is_empty());
    }

    /// F10, context 1 (cs 3991, no radial binding: the binding is for context 0 only, cs 4005), the same weapon as F02.
    #[test]
    fn fixture_10_ctx1_weapon_empty_mouse_no_radial_binding() {
        let mut f = fake();
        f.single = equip(2);
        let r = run(&mut f, SlotArray::Null, 1, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[Grapple]: Equip   ", "[SmartCursor]: Favorite   "]));
        assert_eq!(r.log, vec!["shift:true", "shift:false"]);
    }

    /// F11, context 2, empty slot and a weapon in the mouse (cs 4053-4055): Place, then Drop Item (2 is a quick-drop
    /// context, cs 409-416).
    #[test]
    fn fixture_11_ctx2_empty_slot_weapon_in_mouse() {
        let mut f = fake();
        f.mouse = equip(3);
        let r = run(&mut f, SlotArray::Null, 2, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Place   ", "[SmartSelect]: Drop Item   "]));
        assert!(r.log.is_empty());
    }

    /// F12, context 4, an equippable armour piece and an empty mouse (cs 4062-4078: Take, then Equip; no Favorite
    /// outside context 32, cs 4088).
    #[test]
    fn fixture_12_ctx4_armour_empty_mouse() {
        let mut f = fake();
        f.single = equip(7);
        let r = run(&mut f, SlotArray::Null, 4, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[Grapple]: Equip   "]));
        assert_eq!(r.log, vec!["shift:true", "shift:false"]);
    }

    /// F13, context 3, a stack of 5 and a same-type stack of 3 in the mouse (cs 4064-4067), then Drop Item (3 is a
    /// quick-drop context). No Favorite outside 32.
    #[test]
    fn fixture_13_ctx3_consumable_same_type_in_mouse() {
        let mut f = fake();
        f.single = it(6, 5, 999);
        f.mouse = it(6, 3, 999);
        let r = run(&mut f, SlotArray::Null, 3, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Place   ", "[MouseRight]: Take One   ", "[SmartSelect]: Drop Item   "]));
        assert!(r.log.is_empty());
    }

    /// F14, context 32 (the favourite toggle is in the context: cs 4088-4096), a consumable and an empty mouse.
    #[test]
    fn fixture_14_ctx32_consumable_empty_mouse_favorite() {
        let mut f = fake();
        f.single = it(6, 5, 999);
        let r = run(&mut f, SlotArray::Null, 32, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[MouseRight]: Take One   ", "[SmartCursor]: Favorite   "]));
        assert_eq!(r.log, vec!["shift:true", "shift:false"]);
    }

    /// F15, context 15 (the shop, cs 4116-4118): Buy with both mouse buttons, in the default arm.
    #[test]
    fn fixture_15_ctx15_buy_with_two_buttons() {
        let mut f = fake();
        f.single = it(8, 1, 1);
        let r = run(&mut f, SlotArray::Null, 15, 0, &[]);
        assert_eq!(r.text, "[MouseLeft]/[MouseRight]: Buy   ");
        assert_eq!(r.log, vec!["shift:true", "shift:false"]);
    }

    /// F16, context 15, empty slot and a mouse item (cs 4120-4122: Sell), then Drop Item.
    #[test]
    fn fixture_16_ctx15_sell_then_drop() {
        let mut f = fake();
        f.mouse = it(9, 1, 1);
        let r = run(&mut f, SlotArray::Null, 15, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Sell   ", "[SmartSelect]: Drop Item   "]));
        assert!(r.log.is_empty());
    }

    /// F17, context 15, a stack of 3 (max 9) and a mouse of the same type with stack 2 (cs 4110-4112: Buy More with
    /// MouseRight), then Drop Item.
    #[test]
    fn fixture_17_ctx15_buy_more_same_type() {
        let mut f = fake();
        f.single = it(7, 3, 9);
        f.mouse = it(7, 2, 9);
        let r = run(&mut f, SlotArray::Null, 15, 0, &[]);
        assert_eq!(r.text, s(&["[MouseRight]: Buy More   ", "[SmartSelect]: Drop Item   "]));
        assert!(r.log.is_empty());
    }

    /// F18, context 8 (cs 4125-4138 non-empty, 4179-4187 loadout share with `canLoadoutShareAt[8]`): Take, then Loadout
    /// Share with SmartCursor, in the default arm.
    #[test]
    fn fixture_18_ctx8_armour_empty_mouse_loadout_share() {
        let mut f = fake();
        f.single = equip(7);
        let r = run(&mut f, SlotArray::Null, 8, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[SmartCursor]: Loadout Share   "]));
        assert_eq!(r.log, vec!["shift:true", "shift:false"]);
    }

    /// F19, context 8, empty slot and an equippable broadsword in the mouse (cs 4192-4194: Place), then Transfer since the
    /// context is not a quick-drop one and the mouse fits (cs 4401-4404), then QuickMount Attack for the building item
    /// (cs 4547-4590, the mouse is a weapon with use style and use time: 9 damage, no ammo). Vanilla's probe (E1c) gives
    /// the same three segments in this order.
    #[test]
    fn fixture_19_ctx8_empty_slot_equippable_mouse_transfer() {
        let mut f = fake();
        f.mouse = SlotItem { use_style: 1, use_time: 20, damage: 9, ..equip(7) };
        f.take_personal = true;
        let r = run(&mut f, SlotArray::Null, 8, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Place   ", "[SmartSelect]: Transfer   ", "[QuickMount]: Attack   "]));
        assert!(r.log.is_empty());
    }

    /// F20, context 10 (the vanity accessory, cs 4142-4146): the visible text, hidden flag false gives Hide visuals,
    /// then Loadout Share (context 10 is in `canLoadoutShareAt`).
    #[test]
    fn fixture_20_ctx10_accessory_shown() {
        let mut f = fake();
        f.single = equip(11);
        let r = run(&mut f, SlotArray::Null, 10, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[Grapple]: Hide visuals   ", "[SmartCursor]: Loadout Share   "]));
        assert_eq!(r.log, vec!["shift:true", "shift:false"]);
    }

    /// F21, context 10, the accessory hidden and Grapple pressed (cs 4146-4153): the text reads the flag before the
    /// press (Show visuals), the toggle, the sound and the lock.
    #[test]
    fn fixture_21_ctx10_accessory_hidden_pressed_toggles() {
        let mut f = fake();
        f.single = equip(11);
        f.hide_visible[0] = true;
        let r = run(&mut f, SlotArray::Null, 10, 0, &["Grapple"]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[Grapple]: Show visuals   ", "[SmartCursor]: Loadout Share   "]));
        assert_eq!(r.effects, lock_revert("Grapple"));
        assert_eq!(r.log, vec!["toggle_visible:0", "sound12", "shift:true", "shift:false"]);
    }

    /// F22, context 17, the pet slot (slot 0) empty with Grapple pressed (cs 4212-4234): Hide visuals, then the pet
    /// toggle, the mouse-release clear (only in this empty branch, cs 4226), the sound and the lock.
    #[test]
    fn fixture_22_ctx17_pet_slot_empty_pressed() {
        let mut f = fake();
        let r = run(&mut f, SlotArray::Null, 17, 0, &["Grapple"]);
        assert_eq!(r.text, "[Grapple]: Hide visuals   ");
        assert_eq!(r.effects, lock_revert("Grapple"));
        assert_eq!(r.log, vec!["pet", "release_clear", "sound12", "shift:true", "shift:false"]);
    }

    /// F23, context 19, the light slot (slot 1) with a hidden flag: Take, then Show visuals with Grapple (cs 4156-4160).
    /// Context 19 has no loadout share (`canLoadoutShareAt`, cs 367-371).
    #[test]
    fn fixture_23_ctx19_light_slot_hidden() {
        let mut f = fake();
        f.single = it(12, 1, 1);
        f.hide_misc[0] = false;
        f.hide_misc[1] = true;
        let r = run(&mut f, SlotArray::Null, 19, 1, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[Grapple]: Show visuals   "]));
        assert_eq!(r.log, vec!["shift:true", "shift:false"]);
    }

    /// F24, context 12, the Dye array at slot 2 with a dye in it (cs 4260-4263: num = slot; cs 4272-4273 with the
    /// `hideVisibleAccessory` flag): Take, then Hide visuals. Returns before the fast use (cs 4309).
    #[test]
    fn fixture_24_ctx12_dye_slot_visible_accessory_flag() {
        let mut f = fake();
        f.inv.insert((SlotArray::Dye, 2), SlotItem { dye: 4, ..it(13, 1, 1) });
        let r = run(&mut f, SlotArray::Dye, 12, 2, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Take   ", "[Grapple]: Hide visuals   "]));
        assert!(r.log.is_empty());
    }

    /// F25, context 12, the MiscDyes array at slot 1 (num = 10 + slot = 11, cs 4266, then cs 4288-4289 with `hideMisc`),
    /// a dye in the mouse (Place, cs 4248-4250) and a dye in the slot with the flag set (Show visuals).
    #[test]
    fn fixture_25_ctx12_misc_dye_slot_with_dye_in_mouse() {
        let mut f = fake();
        f.inv.insert((SlotArray::MiscDyes, 1), SlotItem { dye: 4, ..it(13, 1, 1) });
        f.mouse = SlotItem { dye: 5, ..it(13, 1, 1) };
        f.hide_misc[1] = true;
        let r = run(&mut f, SlotArray::MiscDyes, 12, 1, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Place   ", "[Grapple]: Show visuals   "]));
        assert!(r.log.is_empty());
    }

    /// F26, context 33 with the static single-item array (`Null`, slot 0): the dye check is false, so only Take shows
    /// (cs 4253-4256). The item is read from the static array (`singleSlotArray`).
    #[test]
    fn fixture_26_ctx33_single_array_no_dye_identity() {
        let mut f = fake();
        f.single = SlotItem { dye: 4, ..it(13, 1, 1) };
        let r = run(&mut f, SlotArray::Null, 33, 0, &[]);
        assert_eq!(r.text, "[MouseLeft]: Take   ");
        assert!(r.log.is_empty());
    }

    /// F27, context 18 (the super cart, cs 4330-4332): the text by `enabledSuperCart` (false gives Enable), with an
    /// empty slot and mouse.
    #[test]
    fn fixture_27_ctx18_super_cart_off() {
        let mut f = fake();
        let r = run(&mut f, SlotArray::Null, 18, 0, &[]);
        assert_eq!(r.text, "[Grapple]: Enable Minecart Boost   ");
        assert!(r.log.is_empty());
    }

    /// F28, context 6 (the trash, cs 4348): a mouse item over a slot item gives Trash.
    #[test]
    fn fixture_28_ctx6_trash_with_mouse_item() {
        let mut f = fake();
        f.single = it(4, 1, 1);
        f.mouse = it(9, 1, 1);
        let r = run(&mut f, SlotArray::Null, 6, 0, &[]);
        assert_eq!(r.text, "[MouseLeft]: Trash   ");
        assert!(r.log.is_empty());
    }

    /// F29, context 5 (the prefix flag, cs 4361): the mouse item can have prefixes, so Place shows; the bottom part
    /// then gives Transfer.
    #[test]
    fn fixture_29_ctx5_prefix_item_in_mouse_transfer() {
        let mut f = fake();
        f.single = it(4, 1, 1);
        f.mouse = SlotItem { can_have_prefixes: true, use_style: 1, use_time: 20, damage: 9, ..it(9, 1, 1) };
        f.take_personal = true;
        let r = run(&mut f, SlotArray::Null, 5, 0, &[]);
        assert_eq!(r.text, s(&["[MouseLeft]: Place   ", "[SmartSelect]: Transfer   ", "[QuickMount]: Attack   "]));
        assert!(r.log.is_empty());
    }

    /// F30, context 22 (the crafting window, cs 4421-4422 and 4442-4444): the window text (not classic), then the
    /// banners line since a banner is available and the player is not in the guide menu.
    #[test]
    fn fixture_30_ctx22_crafting_window_and_banners() {
        let mut f = fake();
        f.banners = true;
        let r = run(&mut f, SlotArray::Null, 22, 0, &[]);
        assert_eq!(r.text, s(&["[SmartCursor]: Crafting Window   ", "[SmartSelect]: Claim Banners   "]));
        assert!(r.effects.is_empty());
        assert!(r.log.is_empty());
    }

    /// Extra: context 41 with the classic grid (cs 4421-4436): the classic text, and a press closes the crafting UI
    /// to the inventory and moves to page 9 from page 10 (cs 4427-4431).
    #[test]
    fn extra_ctx41_classic_grid_pressed_closes_and_changes_page() {
        let mut f = fake();
        f.page = 10;
        let mut env = SlotEnv { crafting_grid_classic: true, ..SlotEnv::default() };
        let t = triggers(&["SmartCursor"]);
        let k = kc();
        let mut state = InputState::default();
        let mut input_env = InputEnv::default();
        let mut out = Vec::new();
        let text = get_gamepad_instructions(&mut f, &mut env, &mut state, &mut input_env, SlotArray::Null, 41, 0, &t, &k, &En, &mut out);
        assert_eq!(text, "[SmartCursor]: Classic Crafting Window   ");
        assert!(out.is_empty(), "the crafting branch does not revert to mouse mode (cs 4423-4441)");
        assert_eq!(f.log, vec!["craft_close", "page:9"]);
    }

    /// Extra: the short overload copies the item in and back (cs 3970-3977): the item the function sees is the copy,
    /// and the swap made by the array overload is written back to the caller's item.
    #[test]
    fn extra_ref_overload_copies_in_and_back() {
        let mut f = fake();
        let mut item = equip(2);
        let t = triggers(&["Grapple"]);
        let k = kc();
        let mut env = SlotEnv::default();
        let mut state = InputState::default();
        let mut input_env = InputEnv::default();
        let mut out = Vec::new();
        let text = gamepad_instructions_ref(&mut item, &mut f, &mut env, &mut state, &mut input_env, 1, &t, &k, &En, &mut out);
        assert_eq!(
            text,
            s(&["[MouseLeft]: Take   ", "[Grapple]: Equip   ", "[SmartCursor]: Favorite   "]),
            "Grapple equips the item (the mouse stays air, as fixture 03)"
        );
        assert_eq!(item, SlotItem::default(), "the equip swap leaves the slot air, so the copied-back item is air");
        assert_eq!(f.mouse, SlotItem::default());
    }

    /// Probe pass E1: the setup of fixture `n` (the same as fixture_01..fixture_30 above), for the dump: the fake host, the
    /// array, the context, the slot and the presses.
    fn dump_fixture(n: i32) -> (Fake, SlotArray, i32, i32, Vec<&'static str>) {
        let mut f = fake();
        let mut pressed: Vec<&'static str> = Vec::new();
        let mut array = SlotArray::Null;
        let (mut ctx, mut slot) = (0, 0);
        match n {
            1 => {}
            2 => f.single = shortsword(equip(2)),
            3 => {
                f.single = equip(2);
                pressed.push("Grapple");
            }
            4 => f.single = torch(it(6, 5, 999)),
            5 => {
                f.single = torch(it(6, 5, 999));
                f.mouse = torch(it(6, 3, 999));
            }
            6 => {
                f.single = SlotItem { openable_bag: true, ..shortsword(it(4, 1, 1)) };
                pressed.push("Grapple");
            }
            7 => f.single = SlotItem { has_item_swap: true, ..shortsword(it(5, 1, 1)) },
            8 => {
                f.mouse = it(9, 1, 1);
                pressed.push("SmartSelect");
            }
            9 => {
                f.single = equip(2);
                f.mouse = broadsword(equip(3));
            }
            10 => {
                f.single = equip(2);
                ctx = 1;
            }
            11 => {
                f.mouse = broadsword(equip(3));
                ctx = 2;
            }
            12 => {
                f.single = equip(7);
                ctx = 4;
            }
            13 => {
                f.single = torch(it(6, 5, 999));
                f.mouse = torch(it(6, 3, 999));
                ctx = 3;
            }
            14 => {
                f.single = it(6, 5, 999);
                ctx = 32;
            }
            15 => {
                f.single = it(8, 1, 1);
                ctx = 15;
            }
            16 => {
                f.mouse = it(9, 1, 1);
                ctx = 15;
            }
            17 => {
                f.single = torch(it(7, 3, 9));
                f.mouse = torch(it(7, 2, 9));
                ctx = 15;
            }
            18 => {
                f.single = equip(7);
                ctx = 8;
            }
            19 => {
                f.mouse = broadsword(equip(7));
                f.take_personal = true;
                ctx = 8;
            }
            20 => {
                f.single = equip(11);
                ctx = 10;
            }
            21 => {
                f.single = equip(11);
                f.hide_visible[0] = true;
                ctx = 10;
                pressed.push("Grapple");
            }
            22 => {
                ctx = 17;
                pressed.push("Grapple");
            }
            23 => {
                f.single = it(12, 1, 1);
                f.hide_misc[1] = true;
                ctx = 19;
                slot = 1;
            }
            24 => {
                f.inv.insert((SlotArray::Dye, 2), SlotItem { dye: 4, ..it(13, 1, 1) });
                array = SlotArray::Dye;
                ctx = 12;
                slot = 2;
            }
            25 => {
                f.inv.insert((SlotArray::MiscDyes, 1), SlotItem { dye: 4, ..it(13, 1, 1) });
                f.mouse = SlotItem { dye: 5, ..it(13, 1, 1) };
                f.hide_misc[1] = true;
                array = SlotArray::MiscDyes;
                ctx = 12;
                slot = 1;
            }
            26 => {
                f.single = SlotItem { dye: 4, ..it(13, 1, 1) };
                ctx = 33;
            }
            // The probe's player has the super cart enabled (vanilla reads "Disable Minecart Boost", TextProbe fixture 27).
            27 => {
                f.super_cart = true;
                ctx = 18;
            }
            28 => {
                f.single = it(4, 1, 1);
                f.mouse = it(9, 1, 1);
                ctx = 6;
            }
            29 => {
                f.single = it(4, 1, 1);
                f.mouse = SlotItem { can_have_prefixes: true, ..broadsword(it(9, 1, 1)) };
                f.take_personal = true;
                ctx = 5;
            }
            30 => {
                f.banners = true;
                ctx = 22;
            }
            _ => panic!("no fixture {n}"),
        }
        (f, array, ctx, slot, pressed)
    }

    /// Probe pass E1: the slot dump of the thirty fixtures in vanilla's format (`[ins-slot]`, `[ins-slot-locks]`,
    /// `[ins-slot-state]`), written to `slots.rust.dump` in `TRS_TEXT_DUMP_DIR`. The English and the glyphs are the real ones
    /// (text_dump.rs). The locks are the gamepad bindings of the Redigit XBoxGamepad mode (what vanilla's LockGamepadButtons
    /// adds), joined with commas in lock order. The cursor mode is "Mouse" in both dumps (the probe starts in mouse mode).
    #[test]
    #[ignore]
    fn write_slot_text_dump() {
        let dir = std::env::var("TRS_TEXT_DUMP_DIR").expect("TRS_TEXT_DUMP_DIR");
        let lookup = crate::text_dump::TsvEnglish::load(&[]);
        let mut profile = crate::profile::PlayerInputProfile::new("test");
        profile.initialize(crate::enums::PresetProfiles::Redigit, &mut |kc, s, m| crate::presets_gen::reset(kc, s, m));
        let gamepad = profile.mode(InputMode::XBoxGamepad).key_status.clone();
        let mut out = String::new();
        for n in 1..=30 {
            let (mut f, array, context, slot, pressed) = dump_fixture(n);
            let t = triggers(&pressed);
            let k = kc();
            let mut env = SlotEnv::default();
            let mut state = InputState::default();
            let mut input_env = InputEnv::default();
            let mut effects = Vec::new();
            let text = get_gamepad_instructions(&mut f, &mut env, &mut state, &mut input_env, array, context, slot, &t, &k, &lookup, &mut effects);
            let mut locks: Vec<String> = Vec::new();
            for e in &effects {
                if let SlotEffect::LockGamepadButtons(name) = e {
                    locks.extend(gamepad[*name].iter().cloned());
                }
            }
            let slot_item = if array == SlotArray::Null { f.single.clone() } else { f.inv.get(&(array, slot)).cloned().unwrap_or_default() };
            let shown = |i: &SlotItem| format!("{}:{}", if i.item_type == 0 { "air" } else { "item" }, i.stack);
            out.push_str(&format!("[ins-slot] fixture_{n:02} {text}\n"));
            out.push_str(&format!("[ins-slot-locks] fixture_{n:02} {}\n", locks.join(",")));
            out.push_str(&format!("[ins-slot-state] fixture_{n:02} slot={} mouse={} mode=Mouse\n", shown(&slot_item), shown(&f.mouse)));
        }
        std::fs::write(format!("{dir}/slots.rust.dump"), out).expect("write slots.rust.dump");
    }
}
