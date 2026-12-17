//! `ItemSlot`'s gamepad helpers (plan 71, 9c3a; ItemSlot.cs as listed here):
//! - `GetGamepadPointForSlot` (cs 2989-3119): the gamepad link point of an inventory slot, every context, as the pure
//!   function [`gamepad_point_for_slot`] over the caller's [`SlotPointFacts`].
//! - `CanExecuteCommand` (cs 3980-3982) as [`SlotEnv::can_execute_command`]. The array overload and the two short
//!   `GetGamepadInstructions` overloads (cs 3965-3977) are 9c3b, in `item_slot_instructions.rs`.
//! - `CanDoSimulatedClickAction` (cs 4507-4514), `TryEnteringFastUseMode` (cs 4516-4545), `TryEnteringBuildingMode`
//!   (cs 4547-4596), `GetQuickCraftGamepadInstructions` (cs 4598-4621) and `GetCraftSlotGamepadInstructions`
//!   (cs 4623-4646), with `IsABuildingItem` (cs 4648-4655) and `RefreshStackSplitCooldown` (cs 1752-1762).
//!
//! Each C# read of game state is a caller value: [`SlotItem`] for an `Item` (each field names its C# read), [`SlotEnv`]
//! for the scalars, and [`SlotHost`] for the three item operations that change the mouse item (`SwapEquip`,
//! `ItemSpace` plus `GetItem`) and `Item.CanStack`, so that a read after a swap sees the swapped item, as vanilla does.
//! Texts come through [`InstructionLookup`] (`Language.GetTextValue`, `Lang.misc[n]`), the bindings through the gamepad
//! UI's `KeyConfiguration` (`PlayerInput.ProfileGamepadUI.KeyStatus`). Side effects that the C# performs on other
//! subsystems are returned as [`SlotEffect`] values in the order vanilla performs them, for the caller to apply.
//!
//! Vanilla quirks kept: the context 22 and 35 values are written twice and the second write wins (cs 3050-3065 and
//! 3066-3074); `GetQuickCraftGamepadInstructions` compares with the focus recipe, not with its parameter (cs 4609); the
//! grapple lines of the craft slot are checked on the mouse item before the swap and again after it (cs 4631-4644).

use crate::gamepad_ids_gen::point;
use crate::input_state::{InputEnv, InputState};
use crate::instructions::{build_command, InstructionLookup};
use crate::key_config::KeyConfiguration;
use crate::link_navigator::Shortcuts;
use crate::links_initializer::{SlotArray, STACK_SPLIT_FIRST};
use crate::triggers::TriggersPack;
use std::collections::HashMap;

/// The fields of one `Item` the slot helpers read. The default is vanilla's air item (`Item()`: `createTile` and
/// `createWall` are -1). Booleans that vanilla reads through a property or method are the caller's evaluation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotItem {
    /// `type`.
    pub item_type: i32,
    /// `stack`.
    pub stack: i32,
    /// `damage`.
    pub damage: i32,
    /// `ammo`.
    pub ammo: i32,
    /// `useStyle`.
    pub use_style: i32,
    /// `useTime`.
    pub use_time: i32,
    /// `createTile`.
    pub create_tile: i32,
    /// `createWall`.
    pub create_wall: i32,
    /// `maxStack`.
    pub max_stack: i32,
    /// `Item.CanBeQuickUsed` (Item.cs 410).
    pub can_be_quick_used: bool,
    /// `Item.CanBeEquipped()` (Item.cs 1160).
    pub can_be_equipped: bool,
    /// `Item.CanHavePrefixes()` (Item.cs 494).
    pub can_have_prefixes: bool,
    /// `dye` (the dye id; > 0 for a dye item).
    pub dye: i32,
    /// `material` (a material item, Item.cs field read by context 7).
    pub material: bool,
    /// `ItemID.Sets.OpenableBag[type]`.
    pub openable_bag: bool,
    /// `ItemID.Sets.HasItemSwap[type]`.
    pub has_item_swap: bool,
}

impl Default for SlotItem {
    fn default() -> Self {
        SlotItem {
            item_type: 0,
            stack: 0,
            damage: 0,
            ammo: 0,
            use_style: 0,
            use_time: 0,
            create_tile: -1,
            create_wall: -1,
            max_stack: 0,
            can_be_quick_used: false,
            can_be_equipped: false,
            can_have_prefixes: false,
            dye: 0,
            material: false,
            openable_bag: false,
            has_item_swap: false,
        }
    }
}

impl SlotItem {
    /// `Item.IsAir` (Item.cs 386): `if (type > 0) return stack <= 0; return true;`.
    pub fn is_air(&self) -> bool {
        if self.item_type > 0 {
            self.stack <= 0
        } else {
            true
        }
    }
}

/// `ItemSlot.IsABuildingItem(Item)` (cs 4648-4655).
pub fn is_a_building_item(item: &SlotItem) -> bool {
    if item.item_type > 0 && item.stack > 0 && item.use_style != 0 {
        return item.use_time > 0;
    }
    false
}

/// The caller's facts for `GetGamepadPointForSlot` (cs 2989-3119). `shortcuts` is `UILinkPointNavigator.Shortcuts`;
/// the highlight of the fancy UI slots (case 29, 34, 41) is `shortcuts.item_slot_should_highlight_as_selected`.
#[derive(Clone, Copy)]
pub struct SlotPointFacts<'a> {
    /// `localPlayer.CanDemonHeartAccessoryBeShown()` (cs 3000, 3018 and 3116's neighbours: the `% 10 == 9` rule).
    pub demon_heart_shown: bool,
    /// `ChestUI.StartingRowForDrawing` (cs 3088 for contexts 3, 4, 32).
    pub starting_row_for_drawing: i32,
    /// `NewCraftingUI.Visible` (cs 3092, case 7).
    pub new_crafting_ui_visible: bool,
    /// `UILinkPointNavigator.CurrentPoint` (cs 3104, the highlighted fancy UI slot).
    pub current_point: i32,
    /// `UILinkPointNavigator.Shortcuts` (craft recipe ids, the highlight flag, the material index).
    pub shortcuts: &'a Shortcuts,
}

/// `ItemSlot.GetGamepadPointForSlot(Item[] inv, int context, int slot)` (cs 2989-3119). `array` says which
/// `Player` array `inv` is: contexts 12 and 33 test `inv == localPlayer.dye` and `inv == localPlayer.miscDyes`
/// (cs 3005, 3064), so the caller gives the identity as a [`SlotArray`]. Returns -1 for a context with no point.
pub fn gamepad_point_for_slot(f: &SlotPointFacts, array: SlotArray, context: i32, slot: i32) -> i32 {
    let s = f.shortcuts;
    let mut result = -1;
    match context {
        // cs 2997-2999: the slot number is the point.
        0 | 1 | 2 => result = slot,
        // cs 3000-3009: armor and accessories; the demon heart slot (9) moves to 8 when it is not shown.
        8 | 9 | 10 | 11 => {
            let mut n = slot;
            if n % 10 == 9 && !f.demon_heart_shown {
                n -= 1;
            }
            result = point::ARMOR0 + n;
        }
        // cs 3010-3020: dyes, only for the `dye` array.
        12 => {
            if array == SlotArray::Dye {
                let mut n = slot;
                if n % 10 == 9 && !f.demon_heart_shown {
                    n -= 1;
                }
                result = point::DYE_ARMOR0 + n;
            }
        }
        // cs 3064-3067: misc dyes, only for the `miscDyes` array.
        33 => {
            if array == SlotArray::MiscDyes {
                result = point::DYE_EQUIPS0 + slot;
            }
        }
        // cs 3022-3045: the social and misc equip rows (contexts 16-20 are fixed points).
        19 => result = point::EQUIPS0,
        20 => result = point::EQUIPS1,
        18 => result = point::EQUIPS2,
        17 => result = point::EQUIPS3,
        16 => result = point::EQUIPS4,
        // cs 3069-3072: chest, and the chest rows of the drawing window.
        3 | 4 | 32 => result = point::CHEST0 + slot - f.starting_row_for_drawing * 10,
        // cs 3073-3074: NPC shop.
        15 => result = point::NPC_SHOP0 + slot,
        // cs 3075-3076: trash.
        6 => result = point::TRASH_ITEM,
        // cs 3046-3065 (case 22): the big craft list first, then the small list overrides it (cs 3055-3065).
        22 => {
            if s.craft_current_recipe_big != -1 {
                result = point::CRAFTS_BIG + s.craft_current_recipe_big;
            }
            if s.craft_current_recipe_small != -1 {
                result = point::CRAFTS_SMALL + s.craft_current_recipe_small + 1;
            }
        }
        // cs 3066-3074 (case 35): the small banner claim overrides the big one (cs 3070-3074).
        35 => {
            if s.craft_current_recipe_small != -1 {
                result = point::BANNER_CLAIMING_SMALL;
            }
            if s.craft_current_recipe_big != -1 {
                result = point::BANNER_CLAIMING_BIG;
            }
        }
        // cs 3075-3081 (case 7): the guide slot of the new crafting UI when it is visible.
        7 => result = if f.new_crafting_ui_visible { point::NEW_CRAFTING_UI_GUIDE_SLOT } else { point::CRAFTS_SMALL },
        // cs 3082-3083: the reforge slot.
        5 => result = point::REFORGE_SLOT,
        // cs 3084-3087 (contexts 23, 24, 39): the display doll grid.
        23 | 24 | 39 => result = point::DISPLAY_DOLL0 + slot,
        // cs 3090-3091: the second display doll row (5100 + 9 + slot).
        25 => result = point::DISPLAY_DOLL0 + 9 + slot,
        // cs 3092-3093: the display doll vanity slot (5118 = 5100 + 18).
        38 => result = point::DISPLAY_DOLL0 + 18,
        // cs 3094-3096: hat rack.
        26 => result = point::HAT_RACK0 + slot,
        // cs 3097-3099: hat rack, second slot (5002 + slot).
        27 => result = point::HAT_RACK0 + 2 + slot,
        // cs 3100-3106 (contexts 29, 34, 41): the fancy UI slots; the highlighted one reports the current point.
        29 | 34 | 41 => {
            result = point::FANCY_UI0 + slot;
            if s.item_slot_should_highlight_as_selected {
                result = f.current_point;
            }
        }
        // cs 3107-3108: creative research.
        30 => result = point::CREATIVE_RESEARCH_ITEM0 + slot,
        // cs 3109-3110: the new crafting UI craft slot.
        42 => result = point::NEW_CRAFTING_UI_CRAFT_SLOT,
        // cs 3111-3112: the new crafting UI material slots.
        43 => result = point::NEW_CRAFTING_UI_MATERIAL0 + s.new_crafting_ui_material_index,
        _ => {}
    }
    result
}

/// The gamepad points of the (array, context, slot) triples a caller needs, as the table `LinkFacts.slot_points` of
/// `links_initializer` expects (9c2 gap 3). The 9c2 helpers can read this table as before; wiring it is the caller's.
pub fn slot_points_for(f: &SlotPointFacts, triples: &[(SlotArray, i32, i32)]) -> HashMap<(SlotArray, i32, i32), i32> {
    triples.iter().map(|&(array, context, slot)| ((array, context, slot), gamepad_point_for_slot(f, array, context, slot))).collect()
}

/// The caller's scalar facts for the slot helpers (one snapshot per call). Each field names its C# read.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotEnv {
    /// `PlayerInput.AllowExecutionOfGamepadInstructions` (PlayerInput.cs 339, default true; `CanExecuteCommand`, cs 3980).
    pub allow_execution: bool,
    /// `PlayerInput.SteamDeckIsUsed` (absent in 1.0, decision D3: false).
    pub steam_deck_is_used: bool,
    /// `UILinkPointNavigator.InUse` (`CanDoSimulatedClickAction`, cs 4511).
    pub navigator_in_use: bool,
    /// `Main.InGuideCraftMenu` (`GetCraftSlotGamepadInstructions`, cs 4625).
    pub in_guide_craft_menu: bool,
    /// `Main.recipe[Main.availableRecipe[Main.focusRecipe]]` as a recipe index (cs 4627, 4609, 4635).
    pub focus_recipe: i32,
    /// `recipe.createItem` of the recipe the call is about (cs 4635, 4637, 4641).
    pub recipe_create_item: SlotItem,
    /// `localPlayer.ItemSpace(recipe.createItem).CanTakeItemToPersonalInventory` (cs 4601).
    pub recipe_can_take_to_personal: bool,
    /// `localPlayer.HasLockedInventory()` (cs 4601).
    pub has_locked_inventory: bool,
    /// `Main.stackSplit` (in and out: `RefreshStackSplitCooldown` writes it, cs 1752-1762).
    pub stack_split: i32,
    /// `Main.stackDelay`.
    pub stack_delay: i32,
    /// `Main.quickCraftStackSplit` (out: set to true, cs 4614).
    pub quick_craft_stack_split: bool,
    /// `UILinksInitializer.SomeVarsForUILinkers.SequencedCraftingCurrent` (in and out, cs 4612).
    pub sequenced_craft_current: Option<i32>,
    /// `Player.Settings.CraftingGridControl == Player.Settings.CraftingGridMode.Classic` (cs 4421 and
    /// `CraftingUI.CraftingWindowTextKey`, CraftingUI.cs 88-97).
    pub crafting_grid_classic: bool,
}

impl Default for SlotEnv {
    fn default() -> Self {
        SlotEnv {
            allow_execution: true,
            steam_deck_is_used: false,
            navigator_in_use: false,
            in_guide_craft_menu: false,
            focus_recipe: 0,
            recipe_create_item: SlotItem::default(),
            recipe_can_take_to_personal: false,
            has_locked_inventory: false,
            stack_split: 0,
            stack_delay: 0,
            quick_craft_stack_split: false,
            sequenced_craft_current: None,
            crafting_grid_classic: false,
        }
    }
}

impl SlotEnv {
    /// `CanExecuteCommand()` (cs 3980-3982).
    pub fn can_execute_command(&self) -> bool {
        self.allow_execution
    }
}

/// The item operations of the craft slot helper that change the mouse item or read it through the caller's item code.
/// The caller implements them with the real items; `mouse_item` is read again after each call, so a swap is seen.
pub trait SlotHost {
    /// `Main.mouseItem` (current value).
    fn mouse_item(&self) -> SlotItem;
    /// `ItemSlot.SwapEquip(ref Main.mouseItem)`.
    fn swap_equip_mouse_item(&mut self);
    /// `if (Main.player[Main.myPlayer].ItemSpace(Main.mouseItem).CanTakeItemToPersonalInventory) Main.mouseItem =
    /// localPlayer.GetItem(Main.mouseItem, GetItemSettings.QuickTransferFromSlot)` (cs 4636-4638).
    fn quick_transfer_mouse_item_if_room(&mut self);
    /// `Item.CanStack(a, b)` (static).
    fn item_can_stack(&self, a: &SlotItem, b: &SlotItem) -> bool;
}

/// A side effect of a slot helper, in the order vanilla performs it. The caller applies it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlotEffect {
    /// `CraftingRequests.CraftItem(recipe, 1, quickCraft: true)` (cs 4622-4623 and the kind 11 record of 9c2).
    CraftQuick { recipe: i32 },
    /// `PlayerInput.LockGamepadButtons(name)` (cs 4641).
    LockGamepadButtons(&'static str),
    /// `PlayerInput.SettingsForUI.TryRevertingToMouseMode()` (cs 4642).
    TryRevertingToMouseMode,
}

/// The bindings of the gamepad UI (`PlayerInput.ProfileGamepadUI.KeyStatus`) as one list of key names.
pub(crate) fn binding<'a>(kc: &'a KeyConfiguration, name: &str) -> &'a [String] {
    &kc.key_status[name]
}

/// `RefreshStackSplitCooldown()` (cs 1752-1762): 30 when `stackSplit` is 0, else `stackDelay`.
fn refresh_stack_split_cooldown(env: &mut SlotEnv) {
    if env.stack_split == 0 {
        env.stack_split = STACK_SPLIT_FIRST;
    } else {
        env.stack_split = env.stack_delay;
    }
}

/// `ItemSlot.CanDoSimulatedClickAction()` (cs 4507-4514): with the Steam Deck in use, only while the navigator is in use.
pub fn can_do_simulated_click_action(env: &SlotEnv) -> bool {
    if env.steam_deck_is_used {
        return env.navigator_in_use;
    }
    true
}

/// `ItemSlot.TryEnteringFastUseMode(inv, context, slot, player, ref s)` (cs 4516-4545). `slot_item` is `inv[slot]`
/// (read by vanilla only when the mouse item gives no reason first); `mouse` is `Main.mouseItem`. The two fast use
/// entries are `PlayerInput.TryEnteringFastUseModeForMouseItem` and `...ForInventorySlot(slot)` (PlayerInput.cs 638-646),
/// which call the memory of `state`. `env.mouse_item` and `env.local_player.inventory` must hold the same items as
/// `mouse` and `slot_item` (the caller keeps them in step). Returns whether the instruction was added.
#[allow(clippy::too_many_arguments)]
pub fn try_entering_fast_use_mode(
    slot_item: &SlotItem,
    context: i32,
    slot: i32,
    mouse: &SlotItem,
    senv: &SlotEnv,
    state: &mut InputState,
    input_env: &mut InputEnv,
    triggers: &TriggersPack,
    kc: &KeyConfiguration,
    lookup: &dyn InstructionLookup,
    s: &mut String,
) -> bool {
    let mut num = 0;
    if mouse.can_be_quick_used {
        num = 1;
    }
    if num == 0 && mouse.stack <= 0 && context == 0 && slot_item.can_be_quick_used {
        num = 2;
    }
    if num > 0 {
        // cs 4524: "UI.QuickUseItem" with the gamepad UI's `QuickMount` binding.
        *s += &build_command(&lookup.text("UI.QuickUseItem"), &[binding(kc, "QuickMount")], lookup);
        if senv.can_execute_command() && triggers.just_pressed.quick_mount() {
            match num {
                1 => {
                    state.fast_use_memory.try_start_for_mouse(input_env);
                }
                2 => {
                    state.fast_use_memory.try_start_for_item_slot(slot, input_env);
                }
                _ => {}
            }
        }
        return true;
    }
    false
}

/// `ItemSlot.TryEnteringBuildingMode(inv, context, slot, player, ref s)` (cs 4547-4596). The text is "LegacyMisc.60"
/// for a weapon (damage > 0, ammo 0), "LegacyMisc.61" for a tile or wall item, else "LegacyMisc.63" (cs 4568-4576).
/// A press calls `PlayerInput.EnterBuildingMode()` (PlayerInput.cs 653-668), that is `InputState::enter_building_mode`.
#[allow(clippy::too_many_arguments)]
pub fn try_entering_building_mode(
    slot_item: &SlotItem,
    context: i32,
    slot: i32,
    mouse: &SlotItem,
    senv: &SlotEnv,
    state: &mut InputState,
    input_env: &mut InputEnv,
    triggers: &TriggersPack,
    kc: &KeyConfiguration,
    lookup: &dyn InstructionLookup,
    s: &mut String,
) -> bool {
    let _ = slot; // `inv[slot]` is passed as `slot_item`; the slot number is kept for the C# signature.
    let mut num = 0;
    if is_a_building_item(mouse) {
        num = 1;
    }
    if num == 0 && mouse.stack <= 0 && context == 0 && is_a_building_item(slot_item) {
        num = 2;
    }
    if num > 0 {
        let item = if num == 1 { mouse } else { slot_item };
        let key = if item.damage > 0 && item.ammo == 0 {
            "LegacyMisc.60"
        } else if item.create_tile >= 0 || item.create_wall > 0 {
            "LegacyMisc.61"
        } else {
            "LegacyMisc.63"
        };
        *s += &build_command(&lookup.text(key), &[binding(kc, "QuickMount")], lookup);
        if senv.can_execute_command() && triggers.just_pressed.quick_mount() {
            state.enter_building_mode(input_env);
        }
        return true;
    }
    false
}

/// `ItemSlot.GetQuickCraftGamepadInstructions(Recipe recipe)` (cs 4598-4621). Returns None (vanilla null) when the mouse
/// item is not air, the recipe's item does not fit in the personal inventory, or the inventory is locked. Otherwise
/// the grapple (hold to quick craft) is handled and the text "LegacyMisc.71" with the `Grapple` binding is returned.
pub fn get_quick_craft_gamepad_instructions(
    recipe: i32,
    env: &mut SlotEnv,
    host: &dyn SlotHost,
    triggers: &TriggersPack,
    kc: &KeyConfiguration,
    lookup: &dyn InstructionLookup,
    out: &mut Vec<SlotEffect>,
) -> Option<String> {
    if !host.mouse_item().is_air() || !env.recipe_can_take_to_personal || env.has_locked_inventory {
        return None;
    }
    if env.can_execute_command() && triggers.current.grapple() && (env.stack_split <= 1 || triggers.just_pressed.grapple()) {
        if env.can_execute_command() && triggers.just_pressed.grapple() {
            env.sequenced_craft_current = Some(env.focus_recipe);
        }
        refresh_stack_split_cooldown(env);
        env.quick_craft_stack_split = true;
        if env.sequenced_craft_current == Some(env.focus_recipe) {
            out.push(SlotEffect::CraftQuick { recipe });
        }
    }
    Some(build_command(&lookup.text("LegacyMisc.71"), &[binding(kc, "Grapple")], lookup))
}

/// `ItemSlot.GetCraftSlotGamepadInstructions()` (cs 4623-4646) for the focus recipe. Returns "" in the guide craft menu.
/// The equip swap (cs 4631-4644) goes through `host`; its lock and revert are [`SlotEffect`] values.
pub fn get_craft_slot_gamepad_instructions(
    env: &mut SlotEnv,
    host: &mut dyn SlotHost,
    triggers: &TriggersPack,
    kc: &KeyConfiguration,
    lookup: &dyn InstructionLookup,
    out: &mut Vec<SlotEffect>,
) -> String {
    if env.in_guide_craft_menu {
        return String::new();
    }
    let mut text = String::new();
    let recipe = env.focus_recipe;
    let quick = get_quick_craft_gamepad_instructions(recipe, env, host, triggers, kc, lookup, out);
    let mouse = host.mouse_item();
    if quick.is_none() && mouse.stack == 1 && mouse.can_be_equipped {
        // cs 4632: "LegacyMisc.67" with the `Grapple` binding.
        text += &build_command(&lookup.text("LegacyMisc.67"), &[binding(kc, "Grapple")], lookup);
        if env.can_execute_command() && triggers.just_pressed.grapple() {
            host.swap_equip_mouse_item();
            host.quick_transfer_mouse_item_if_room();
            out.push(SlotEffect::LockGamepadButtons("Grapple"));
            out.push(SlotEffect::TryRevertingToMouseMode);
        }
    }
    // cs 4639-4640: read after the swap, so the swapped item is the one tested.
    let mouse = host.mouse_item();
    let create = env.recipe_create_item.clone();
    if mouse.is_air() || (mouse.can_have_prefixes && host.item_can_stack(&mouse, &create) && mouse.stack + create.stack <= mouse.max_stack) {
        // cs 4640: "LegacyMisc.72" with MouseLeft and MouseRight.
        text += &build_command(&lookup.text("LegacyMisc.72"), &[binding(kc, "MouseLeft"), binding(kc, "MouseRight")], lookup);
    }
    if let Some(q) = quick {
        text += &q;
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamepad_ids_gen::point as p;
    use crate::input_state::{InputEffect, ItemFacts};

    /// A lookup that makes every string visible: text is `T(key)`, a glyph is `<key>`.
    struct Lk;
    impl InstructionLookup for Lk {
        fn text(&self, key: &str) -> String {
            format!("T({key})")
        }
        fn glyph_tag(&self, key: &str) -> String {
            format!("<{key}>")
        }
        fn link_instructions(&self) -> String {
            String::new()
        }
    }

    /// A trigger pack with the two keys the helpers read registered (the C# `KeyStatus` is set up by `setup_keys`).
    fn pack() -> TriggersPack {
        let mut p = TriggersPack::new();
        for set in [&mut p.current, &mut p.old, &mut p.just_pressed, &mut p.just_released] {
            set.set_key_bool("Grapple", false);
            set.set_key_bool("QuickMount", false);
        }
        p
    }

    fn kc() -> KeyConfiguration {
        let mut k = KeyConfiguration::new();
        k.key_status.set("QuickMount", vec!["Y".to_string()]);
        k.key_status.set("Grapple", vec!["X".to_string()]);
        k.key_status.set("MouseLeft", vec!["A".to_string()]);
        k.key_status.set("MouseRight", vec!["B".to_string()]);
        k
    }

    fn shortcuts() -> Shortcuts {
        Shortcuts::default()
    }

    fn facts<'a>(sc: &'a Shortcuts, demon: bool, row: i32) -> SlotPointFacts<'a> {
        SlotPointFacts { demon_heart_shown: demon, starting_row_for_drawing: row, new_crafting_ui_visible: false, current_point: 77, shortcuts: sc }
    }

    // ---- GetGamepadPointForSlot -------------------------------------------------------------------------------------

    /// The contexts the C# switch lists (ItemSlot.cs 2989-3119), each with its array and the expected value for a slot,
    /// derived by hand from the cited lines. `None` = the C# leaves `result` at -1 for this array.
    fn expected(ctx: i32, array: SlotArray, slot: i32, demon: bool, row: i32) -> Option<i32> {
        let demon_fix = |n: i32| if n % 10 == 9 && !demon { n - 1 } else { n };
        match ctx {
            0 | 1 | 2 => Some(slot),                        // cs 2997-2999
            8..=11 => Some(100 + demon_fix(slot)),          // cs 3000-3009
            12 => (array == SlotArray::Dye).then(|| 120 + demon_fix(slot)), // cs 3010-3020
            33 => (array == SlotArray::MiscDyes).then(|| 185 + slot),        // cs 3064-3067
            19 => Some(180),
            20 => Some(181),
            18 => Some(182),
            17 => Some(183),
            16 => Some(184),
            3 | 4 | 32 => Some(400 + slot - row * 10),       // cs 3069-3072
            15 => Some(2700 + slot),                        // cs 3073-3074
            6 => Some(300),                                 // cs 3075-3076
            5 => Some(303),                                 // cs 3082-3083
            23 | 24 | 39 => Some(5100 + slot),              // cs 3084-3087
            25 => Some(5109 + slot),                        // cs 3090-3091
            38 => Some(5118),                               // cs 3092-3093
            26 => Some(5000 + slot),                        // cs 3094-3096
            27 => Some(5002 + slot),                        // cs 3097-3099
            29 | 34 | 41 => Some(3000 + slot),              // cs 3100-3106, not highlighted
            30 => Some(15000 + slot),                       // cs 3107-3108
            42 => Some(20000),                              // cs 3109-3110
            43 => Some(20001),                              // cs 3111-3112, material index 0
            _ => None,
        }
    }

    #[test]
    fn point_table_for_every_context_and_60_slots() {
        let sc = shortcuts();
        let contexts = [
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 15, 16, 17, 18, 19, 20, 22, 23, 24, 25, 26, 27, 29, 30, 32, 33, 34,
            35, 38, 39, 41, 42, 43,
        ];
        let arrays = [SlotArray::Null, SlotArray::Armor, SlotArray::Dye, SlotArray::MiscEquips, SlotArray::MiscDyes];
        for demon in [false, true] {
            for row in [0, 2] {
                let f = facts(&sc, demon, row);
                for &ctx in &contexts {
                    for &array in &arrays {
                        for slot in 0..60 {
                            let got = gamepad_point_for_slot(&f, array, ctx, slot);
                            // Contexts 7 and 22/35 have their own tests (the craft recipe and the new crafting UI).
                            if ctx == 7 || ctx == 22 || ctx == 35 {
                                continue;
                            }
                            let want = expected(ctx, array, slot, demon, row).unwrap_or(-1);
                            assert_eq!(got, want, "context {ctx} array {array:?} slot {slot} demon {demon} row {row}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn unknown_contexts_give_minus_one() {
        let sc = shortcuts();
        let f = facts(&sc, true, 0);
        for ctx in [13, 14, 21, 28, 31, 36, 37, 40, 44, -1] {
            assert_eq!(gamepad_point_for_slot(&f, SlotArray::Null, ctx, 3), -1, "context {ctx}");
        }
    }

    #[test]
    fn demon_heart_column_moves_to_eight_only_when_hidden() {
        let sc = shortcuts();
        // (array, context, slot): context 8 is the armor column; the demon heart is slot 9 of each row (cs 3000-3009).
        assert_eq!(gamepad_point_for_slot(&facts(&sc, false, 0), SlotArray::Armor, 8, 9), p::ARMOR0 + 8);
        assert_eq!(gamepad_point_for_slot(&facts(&sc, true, 0), SlotArray::Armor, 8, 9), p::ARMOR0 + 9);
        assert_eq!(gamepad_point_for_slot(&facts(&sc, false, 0), SlotArray::Armor, 8, 19), p::ARMOR0 + 18);
        assert_eq!(gamepad_point_for_slot(&facts(&sc, false, 0), SlotArray::Dye, 12, 29), p::DYE_ARMOR0 + 28);
        assert_eq!(gamepad_point_for_slot(&facts(&sc, false, 0), SlotArray::Armor, 8, 10), p::ARMOR0 + 10, "slot 10 is not a 9");
    }

    #[test]
    fn array_identity_gates_dye_contexts() {
        let sc = shortcuts();
        let f = facts(&sc, true, 0);
        assert_eq!(gamepad_point_for_slot(&f, SlotArray::Armor, 12, 4), -1, "context 12 needs the dye array");
        assert_eq!(gamepad_point_for_slot(&f, SlotArray::Dye, 12, 4), p::DYE_ARMOR0 + 4);
        assert_eq!(gamepad_point_for_slot(&f, SlotArray::Armor, 33, 4), -1, "context 33 needs miscDyes");
        assert_eq!(gamepad_point_for_slot(&f, SlotArray::MiscDyes, 33, 4), p::DYE_EQUIPS0 + 4);
    }

    #[test]
    fn craft_contexts_follow_the_shortcuts_with_their_overrides() {
        let mut sc = shortcuts();
        // Context 22: big only.
        sc.craft_current_recipe_big = 5;
        sc.craft_current_recipe_small = -1;
        assert_eq!(gamepad_point_for_slot(&facts(&sc, true, 0), SlotArray::Null, 22, 0), p::CRAFTS_BIG + 5);
        // Small overrides big: 1500 + small + 1 (cs 3055-3065).
        sc.craft_current_recipe_small = 3;
        assert_eq!(gamepad_point_for_slot(&facts(&sc, true, 0), SlotArray::Null, 22, 0), p::CRAFTS_SMALL + 3 + 1);
        // Context 35: big gives 11100, small gives 12000, and small wins when both are set (cs 3066-3074).
        sc.craft_current_recipe_small = -1;
        assert_eq!(gamepad_point_for_slot(&facts(&sc, true, 0), SlotArray::Null, 35, 0), p::BANNER_CLAIMING_BIG);
        sc.craft_current_recipe_small = 0;
        assert_eq!(gamepad_point_for_slot(&facts(&sc, true, 0), SlotArray::Null, 35, 0), p::BANNER_CLAIMING_BIG, "big is written last");
        sc.craft_current_recipe_big = -1;
        assert_eq!(gamepad_point_for_slot(&facts(&sc, true, 0), SlotArray::Null, 35, 0), p::BANNER_CLAIMING_SMALL);
        // Both -1: context 22 has no point.
        sc.craft_current_recipe_small = -1;
        assert_eq!(gamepad_point_for_slot(&facts(&sc, true, 0), SlotArray::Null, 22, 0), -1);
    }

    #[test]
    fn context_7_and_the_new_crafting_ui_and_the_highlight() {
        let mut sc = shortcuts();
        sc.new_crafting_ui_material_index = 4;
        let mut f = facts(&sc, true, 0);
        assert_eq!(gamepad_point_for_slot(&f, SlotArray::Null, 7, 0), p::CRAFTS_SMALL, "not visible: 1500");
        f.new_crafting_ui_visible = true;
        assert_eq!(gamepad_point_for_slot(&f, SlotArray::Null, 7, 0), p::NEW_CRAFTING_UI_GUIDE_SLOT, "visible: 20020");
        assert_eq!(gamepad_point_for_slot(&f, SlotArray::Null, 43, 0), 20001 + 4);
        // Fancy UI slots: highlighted gives the current point for every slot number (cs 3100-3106).
        let mut sc2 = shortcuts();
        sc2.item_slot_should_highlight_as_selected = true;
        let f2 = SlotPointFacts { shortcuts: &sc2, ..f };
        for ctx in [29, 34, 41] {
            for slot in 0..60 {
                assert_eq!(gamepad_point_for_slot(&f2, SlotArray::Null, ctx, slot), 77, "context {ctx} slot {slot}");
            }
        }
    }

    #[test]
    fn chest_rows_subtract_the_starting_row() {
        let sc = shortcuts();
        assert_eq!(gamepad_point_for_slot(&facts(&sc, true, 0), SlotArray::Null, 3, 0), 400);
        assert_eq!(gamepad_point_for_slot(&facts(&sc, true, 2), SlotArray::Null, 3, 25), 400 + 25 - 20);
        assert_eq!(gamepad_point_for_slot(&facts(&sc, true, 2), SlotArray::Null, 32, 59), 439);
    }

    #[test]
    fn slot_points_table_matches_the_function() {
        let sc = shortcuts();
        let f = facts(&sc, false, 1);
        let t = slot_points_for(&f, &[(SlotArray::Armor, 8, 9), (SlotArray::MiscDyes, 33, 2), (SlotArray::Null, 38, 0)]);
        assert_eq!(t[&(SlotArray::Armor, 8, 9)], p::ARMOR0 + 8);
        assert_eq!(t[&(SlotArray::MiscDyes, 33, 2)], p::DYE_EQUIPS0 + 2);
        assert_eq!(t[&(SlotArray::Null, 38, 0)], p::DISPLAY_DOLL0 + 18);
    }

    #[test]
    fn point_constants_are_the_vanilla_values() {
        // The derived values used above, from the GamepadPointID literals (pristine GamepadPointID.cs).
        assert_eq!((p::ARMOR0, p::DYE_ARMOR0, p::EQUIPS0, p::DYE_EQUIPS0, p::CHEST0), (100, 120, 180, 185, 400));
        assert_eq!((p::NPC_SHOP0, p::TRASH_ITEM, p::REFORGE_SLOT, p::DISPLAY_DOLL0, p::HAT_RACK0), (2700, 300, 303, 5100, 5000));
        assert_eq!((p::CRAFTS_SMALL, p::CRAFTS_BIG, p::BANNER_CLAIMING_BIG, p::BANNER_CLAIMING_SMALL), (1500, 22000, 11100, 12000));
        assert_eq!((p::FANCY_UI0, p::CREATIVE_RESEARCH_ITEM0, p::NEW_CRAFTING_UI_CRAFT_SLOT, p::NEW_CRAFTING_UI_MATERIAL0), (3000, 15000, 20000, 20001));
    }

    // ---- GetGamepadInstructions overloads and CanExecuteCommand ------------------------------------------------------

    #[test]
    fn can_execute_command_is_the_allow_flag() {
        let mut e = SlotEnv::default();
        assert!(e.can_execute_command(), "AllowExecutionOfGamepadInstructions starts true (PlayerInput.cs 339)");
        e.allow_execution = false;
        assert!(!e.can_execute_command());
    }

    #[test]
    fn simulated_click_action_depends_on_the_steam_deck_only() {
        let mut e = SlotEnv::default();
        assert!(can_do_simulated_click_action(&e), "no Steam Deck: true");
        e.navigator_in_use = false;
        e.steam_deck_is_used = true;
        assert!(!can_do_simulated_click_action(&e), "Deck and the navigator not in use: false");
        e.navigator_in_use = true;
        assert!(can_do_simulated_click_action(&e), "Deck and the navigator in use: true");
    }

    // ---- quick craft and craft slot strings ----------------------------------------------------------------------

    /// The item host of the tests: a swap turns the mouse item into a stack of a different type, and a transfer
    /// records that it happened.
    struct Host {
        mouse: SlotItem,
        swapped: bool,
        transferred: bool,
        can_stack: bool,
    }
    impl SlotHost for Host {
        fn mouse_item(&self) -> SlotItem {
            self.mouse.clone()
        }
        fn swap_equip_mouse_item(&mut self) {
            self.swapped = true;
            self.mouse = SlotItem { item_type: 999, stack: 1, max_stack: 1, ..SlotItem::default() };
        }
        fn quick_transfer_mouse_item_if_room(&mut self) {
            self.transferred = true;
            self.mouse = SlotItem::default();
        }
        fn item_can_stack(&self, _a: &SlotItem, _b: &SlotItem) -> bool {
            self.can_stack
        }
    }

    fn host(mouse: SlotItem) -> Host {
        Host { mouse, swapped: false, transferred: false, can_stack: false }
    }

    fn held(stack: i32) -> SlotItem {
        SlotItem { item_type: 50, stack, max_stack: 99, ..SlotItem::default() }
    }

    fn quick_env() -> SlotEnv {
        SlotEnv { recipe_can_take_to_personal: true, focus_recipe: 7, ..SlotEnv::default() }
    }

    #[test]
    fn quick_craft_pressed_with_empty_split_starts_a_craft_and_the_split() {
        let kc = kc();
        let mut triggers = pack();
        triggers.current.set_grapple(true);
        triggers.just_pressed.set_grapple(true);
        let mut env = quick_env();
        let mut out = Vec::new();
        let h = host(SlotItem::default());
        let s = get_quick_craft_gamepad_instructions(7, &mut env, &h, &triggers, &kc, &Lk, &mut out);
        assert_eq!(s.as_deref(), Some("<X>: T(LegacyMisc.71)   "));
        assert_eq!(out, vec![SlotEffect::CraftQuick { recipe: 7 }]);
        assert_eq!(env.stack_split, STACK_SPLIT_FIRST, "stackSplit 0 becomes 30");
        assert!(env.quick_craft_stack_split);
        assert_eq!(env.sequenced_craft_current, Some(7));
    }

    #[test]
    fn quick_craft_held_with_a_split_running_does_nothing_but_the_text() {
        let kc = kc();
        let mut triggers = pack();
        triggers.current.set_grapple(true);
        let mut env = SlotEnv { stack_split: 5, stack_delay: 12, ..quick_env() };
        let mut out = Vec::new();
        let h = host(SlotItem::default());
        let s = get_quick_craft_gamepad_instructions(7, &mut env, &h, &triggers, &kc, &Lk, &mut out);
        assert!(s.is_some());
        assert!(out.is_empty(), "stackSplit 5 and not just pressed: the outer test fails");
        assert_eq!(env.stack_split, 5);
        assert!(!env.quick_craft_stack_split);
    }

    #[test]
    fn quick_craft_held_at_one_refreshes_to_stack_delay_and_needs_the_sequence() {
        let kc = kc();
        let mut triggers = pack();
        triggers.current.set_grapple(true);
        let mut env = SlotEnv { stack_split: 1, stack_delay: 12, ..quick_env() };
        let mut out = Vec::new();
        let h = host(SlotItem::default());
        get_quick_craft_gamepad_instructions(7, &mut env, &h, &triggers, &kc, &Lk, &mut out);
        assert_eq!(env.stack_split, 12, "stackSplit 1 is not 0: it becomes stackDelay");
        assert!(env.quick_craft_stack_split);
        assert!(out.is_empty(), "no press: the sequence is not set, so no craft");
        // With the sequence already at the focus recipe, the held craft goes out (the split is 1 again: the hold test needs it).
        env.sequenced_craft_current = Some(7);
        env.stack_split = 1;
        get_quick_craft_gamepad_instructions(7, &mut env, &h, &triggers, &kc, &Lk, &mut out);
        assert_eq!(out, vec![SlotEffect::CraftQuick { recipe: 7 }]);
    }

    #[test]
    fn quick_craft_compares_with_the_focus_recipe_not_the_parameter() {
        let kc = kc();
        let mut triggers = pack();
        triggers.current.set_grapple(true);
        triggers.just_pressed.set_grapple(true);
        let mut env = SlotEnv { focus_recipe: 7, ..quick_env() };
        let mut out = Vec::new();
        let h = host(SlotItem::default());
        get_quick_craft_gamepad_instructions(3, &mut env, &h, &triggers, &kc, &Lk, &mut out);
        assert_eq!(out, vec![SlotEffect::CraftQuick { recipe: 3 }], "the sequence is the focus (7), so the craft of parameter 3 goes out");
    }

    #[test]
    fn quick_craft_is_none_when_the_mouse_holds_an_item_or_no_room() {
        let kc = kc();
        let triggers = pack();
        let mut out = Vec::new();
        let h = host(held(1));
        assert_eq!(get_quick_craft_gamepad_instructions(7, &mut quick_env(), &h, &triggers, &kc, &Lk, &mut out), None);
        let h = host(SlotItem::default());
        let mut env = SlotEnv { recipe_can_take_to_personal: false, ..quick_env() };
        assert_eq!(get_quick_craft_gamepad_instructions(7, &mut env, &h, &triggers, &kc, &Lk, &mut out), None);
        let mut env = SlotEnv { has_locked_inventory: true, ..quick_env() };
        assert_eq!(get_quick_craft_gamepad_instructions(7, &mut env, &h, &triggers, &kc, &Lk, &mut out), None);
        assert!(out.is_empty());
    }

    #[test]
    fn craft_slot_is_empty_in_the_guide_menu() {
        let kc = kc();
        let triggers = pack();
        let mut env = SlotEnv { in_guide_craft_menu: true, ..quick_env() };
        let mut h = host(SlotItem::default());
        let mut out = Vec::new();
        assert_eq!(get_craft_slot_gamepad_instructions(&mut env, &mut h, &triggers, &kc, &Lk, &mut out), "");
        assert!(out.is_empty());
    }

    #[test]
    fn craft_slot_with_an_empty_mouse_shows_the_two_mouse_buttons() {
        let kc = kc();
        let triggers = pack();
        let mut env = quick_env();
        let mut h = host(SlotItem::default());
        let mut out = Vec::new();
        let s = get_craft_slot_gamepad_instructions(&mut env, &mut h, &triggers, &kc, &Lk, &mut out);
        // The quick craft is None only with a held item; here it is Some, so the grapple text comes after the mouse one.
        assert_eq!(s, "<A>/<B>: T(LegacyMisc.72)   <X>: T(LegacyMisc.71)   ");
        assert!(out.is_empty(), "no press");
    }

    #[test]
    fn craft_slot_equip_swap_on_grapple_press_with_one_item() {
        let kc = kc();
        let mut triggers = pack();
        triggers.just_pressed.set_grapple(true);
        let equip = SlotItem { item_type: 60, stack: 1, max_stack: 1, can_be_equipped: true, ..SlotItem::default() };
        let mut env = quick_env();
        let mut h = host(equip);
        let mut out = Vec::new();
        let s = get_craft_slot_gamepad_instructions(&mut env, &mut h, &triggers, &kc, &Lk, &mut out);
        // Quick is None (the held item is not air), so the equip line "LegacyMisc.67" is written first (cs 4632).
        assert!(h.swapped && h.transferred);
        assert_eq!(out, vec![SlotEffect::LockGamepadButtons("Grapple"), SlotEffect::TryRevertingToMouseMode]);
        // The fake transfers the swapped item into the inventory, so the mouse is air afterwards and the mouse line shows.
        assert_eq!(s, "<X>: T(LegacyMisc.67)   <A>/<B>: T(LegacyMisc.72)   ");
    }

    #[test]
    fn craft_slot_stacking_line_needs_prefixes_stack_and_room() {
        let kc = kc();
        let triggers = pack();
        let mut env = SlotEnv { recipe_create_item: SlotItem { stack: 2, ..SlotItem::default() }, ..quick_env() };
        // A held stack that can take prefixes, can stack and has room: the mouse line shows.
        let mut h = Host { mouse: SlotItem { item_type: 50, stack: 3, max_stack: 10, can_have_prefixes: true, ..SlotItem::default() }, swapped: false, transferred: false, can_stack: true };
        let mut out = Vec::new();
        let s = get_craft_slot_gamepad_instructions(&mut env, &mut h, &triggers, &kc, &Lk, &mut out);
        assert!(s.starts_with("<A>/<B>: T(LegacyMisc.72)   "), "{s}");
        // No room (3 + 2 > 4): no mouse line.
        let mut h = Host { mouse: SlotItem { item_type: 50, stack: 3, max_stack: 4, can_have_prefixes: true, ..SlotItem::default() }, swapped: false, transferred: false, can_stack: true };
        let s = get_craft_slot_gamepad_instructions(&mut env, &mut h, &triggers, &kc, &Lk, &mut out);
        assert_eq!(s, "", "held stack with no room and no quick craft: nothing");
    }

    // ---- fast use and building mode ------------------------------------------------------------------------------

    fn qu(stack: i32) -> SlotItem {
        SlotItem { item_type: 70, stack, max_stack: 99, can_be_quick_used: true, ..SlotItem::default() }
    }

    #[test]
    fn fast_use_from_the_mouse_item_arms_the_memory_on_press() {
        let kc = kc();
        let mut triggers = pack();
        triggers.just_pressed.set_quick_mount(true);
        let mut state = InputState::new();
        let mut env = InputEnv::default();
        env.mouse_item = ItemFacts { item_type: 70, stack: 1, ..ItemFacts::default() };
        let mouse = qu(1);
        let mut s = String::new();
        let shown = try_entering_fast_use_mode(&SlotItem::default(), 5, 0, &mouse, &SlotEnv::default(), &mut state, &mut env, &triggers, &kc, &Lk, &mut s);
        assert!(shown);
        assert_eq!(s, "<Y>: T(UI.QuickUseItem)   ");
        assert!(state.should_fast_use_item(&env), "the mouse item is remembered");
    }

    #[test]
    fn fast_use_from_an_inventory_slot_only_in_context_zero_with_an_empty_mouse() {
        let kc = kc();
        let mut triggers = pack();
        triggers.just_pressed.set_quick_mount(true);
        let mut state = InputState::new();
        let mut env = InputEnv::default();
        env.local_player.inventory[3] = ItemFacts { item_type: 70, stack: 1, ..ItemFacts::default() };
        let slot = qu(1);
        let mut s = String::new();
        // Context 0, empty mouse: the inventory slot path (num 2), which queues the pickup (PlayerInput.cs 643-646).
        assert!(try_entering_fast_use_mode(&slot, 0, 3, &SlotItem::default(), &SlotEnv::default(), &mut state, &mut env, &triggers, &kc, &Lk, &mut s));
        assert_eq!(env.effects, vec![InputEffect::PickupItemIntoMouse { slot: 3 }]);
        assert!(state.should_fast_use_item(&env));
        // Another context: no instruction and no mode.
        let mut state = InputState::new();
        let mut env = InputEnv::default();
        let mut s = String::new();
        assert!(!try_entering_fast_use_mode(&slot, 5, 3, &SlotItem::default(), &SlotEnv::default(), &mut state, &mut env, &triggers, &kc, &Lk, &mut s));
        assert_eq!(s, "");
        assert!(env.effects.is_empty());
    }

    #[test]
    fn fast_use_without_a_press_shows_the_text_only() {
        let kc = kc();
        let triggers = pack();
        let mut state = InputState::new();
        let mut env = InputEnv::default();
        env.mouse_item = ItemFacts { item_type: 70, stack: 1, ..ItemFacts::default() };
        let mut s = String::new();
        assert!(try_entering_fast_use_mode(&SlotItem::default(), 5, 0, &qu(1), &SlotEnv::default(), &mut state, &mut env, &triggers, &kc, &Lk, &mut s));
        assert!(!state.should_fast_use_item(&env), "no press: no mode");
        assert_eq!(s, "<Y>: T(UI.QuickUseItem)   ");
    }

    fn building_item(damage: i32, ammo: i32, create_tile: i32, create_wall: i32) -> SlotItem {
        SlotItem { item_type: 80, stack: 1, use_style: 1, use_time: 20, damage, ammo, create_tile, create_wall, ..SlotItem::default() }
    }

    #[test]
    fn building_item_text_follows_the_three_rules_and_press_enters_the_mode() {
        let kc = kc();
        let mut triggers = pack();
        triggers.just_pressed.set_quick_mount(true);
        let cases = [
            (building_item(10, 0, -1, -1), "LegacyMisc.60"), // a weapon
            (building_item(0, 0, 5, -1), "LegacyMisc.61"),   // a tile
            (building_item(0, 0, -1, 3), "LegacyMisc.61"),   // a wall
            (building_item(0, 0, -1, 0), "LegacyMisc.63"),   // neither
            (building_item(10, 1, 5, -1), "LegacyMisc.61"),  // ammo blocks the weapon rule
        ];
        for (item, key) in cases {
            let mut state = InputState::new();
            let mut env = InputEnv::default();
            env.ui_link_current_point = 7;
            env.mouse_item = ItemFacts { item_type: 80, stack: 1, ..ItemFacts::default() };
            let mut s = String::new();
            let shown = try_entering_building_mode(&SlotItem::default(), 5, 0, &item, &SlotEnv::default(), &mut state, &mut env, &triggers, &kc, &Lk, &mut s);
            assert!(shown, "{key}");
            assert_eq!(s, format!("<Y>: T({key})   "));
            assert!(state.in_building_mode(), "a press enters the mode ({key})");
            assert!(env.effects.contains(&InputEffect::PlaySound(10)));
        }
    }

    #[test]
    fn building_mode_is_not_entered_without_a_press_or_for_a_non_building_item() {
        let kc = kc();
        let triggers = pack();
        let mut state = InputState::new();
        let mut env = InputEnv::default();
        let mut s = String::new();
        assert!(try_entering_building_mode(&SlotItem::default(), 5, 0, &building_item(0, 0, 5, -1), &SlotEnv::default(), &mut state, &mut env, &triggers, &kc, &Lk, &mut s));
        assert!(!state.in_building_mode(), "no press");
        let mut s = String::new();
        assert!(!try_entering_building_mode(&SlotItem::default(), 5, 0, &SlotItem::default(), &SlotEnv::default(), &mut state, &mut env, &triggers, &kc, &Lk, &mut s));
        assert_eq!(s, "");
    }

    #[test]
    fn building_item_predicate_needs_stack_style_and_use_time() {
        let base = building_item(0, 0, 5, -1);
        assert!(is_a_building_item(&base));
        assert!(!is_a_building_item(&SlotItem { stack: 0, ..base.clone() }));
        assert!(!is_a_building_item(&SlotItem { use_style: 0, ..base.clone() }));
        assert!(!is_a_building_item(&SlotItem { use_time: 0, ..base.clone() }));
        assert!(!is_a_building_item(&SlotItem { item_type: 0, ..base }));
    }

    #[test]
    fn mouse_item_wins_over_the_slot_for_the_building_text() {
        let kc = kc();
        let mut triggers = pack();
        triggers.just_pressed.set_quick_mount(true);
        let mut state = InputState::new();
        let mut env = InputEnv::default();
        env.mouse_item = ItemFacts { item_type: 80, stack: 1, ..ItemFacts::default() };
        let mut s = String::new();
        // The mouse holds a weapon building item and the slot a tile: num 1 is the mouse, so the weapon text.
        try_entering_building_mode(&building_item(0, 0, 5, -1), 0, 0, &building_item(10, 0, -1, -1), &SlotEnv::default(), &mut state, &mut env, &triggers, &kc, &Lk, &mut s);
        assert_eq!(s, "<Y>: T(LegacyMisc.60)   ");
    }


    /// Ignored; plan 71 probe pass E3d. The slot point ids of `ItemSlot.GetGamepadPointForSlot` (cs 2989-3119) for the cases of
    /// `csharp/spike/headless/LinkPointScaleProbe4.cs` (`RunSlots`), in the same order and with the same facts (a default
    /// player: no demon heart, no crafting UI, the start shortcuts). Each line is `[lp4] case=slot_<name> slot=<n> id=<id>`
    /// (`id=-1` when the point is -1, which vanilla does not record). Run with `TRS_LINKPOINT_SLOTS=<file> cargo test --release
    /// -p trs_input --lib -- --ignored write_group2_slot_point_ids`. The positions are checked in trs_ui (`slot_link_point`).
    #[test]
    #[ignore]
    fn write_group2_slot_point_ids() {
        let Ok(path) = std::env::var("TRS_LINKPOINT_SLOTS") else { return };
        let sc = Shortcuts::default();
        let f = facts(&sc, false, 0);
        let cases: [(&str, i32, SlotArray, &[i32]); 15] = [
            ("inventory", 0, SlotArray::Inventory, &[0, 9, 10, 49]),
            ("coins", 1, SlotArray::Inventory, &[50, 53]),
            ("ammo", 2, SlotArray::Inventory, &[54, 57]),
            ("armor", 8, SlotArray::Armor, &[0, 9, 10]),
            ("armor_social", 10, SlotArray::Armor, &[10, 19]),
            ("dye", 12, SlotArray::Dye, &[0, 9]),
            ("miscdyes", 33, SlotArray::MiscDyes, &[0, 2]),
            ("chest", 4, SlotArray::Null, &[0, 5]),
            ("bank", 3, SlotArray::Null, &[0, 5]),
            ("bank32", 32, SlotArray::Null, &[0, 5]),
            ("shop", 15, SlotArray::Null, &[0, 5]),
            ("hotbar", 13, SlotArray::Inventory, &[3]),
            ("trash", 6, SlotArray::Null, &[0]),
            ("reforge", 5, SlotArray::Null, &[0]),
            ("guide", 7, SlotArray::Null, &[0]),
        ];
        let mut text = String::new();
        for (name, context, array, slots) in cases {
            for &slot in slots {
                let id = gamepad_point_for_slot(&f, array, context, slot);
                text.push_str(&format!("[lp4] case=slot_{name} slot={slot} id={id}\n"));
            }
        }
        std::fs::write(path, text).unwrap();
    }

}
