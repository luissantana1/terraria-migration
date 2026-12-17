//! `UILinksInitializer` helpers (pristine/Terraria/Initializers/UILinksInitializer.cs 1-107 and 2072-2578; plan 71, step 9,
//! sub-step 9c2): the focus properties, the slider helpers (`HandleSliderHorizontalInput` and `Vertical`), the four
//! "move to the highlighted slot" helpers, the quick craft, the creative menu entry rule, the corner-wrap page ids, the
//! fancy UI page moves, `FancyExit`, `FancyUISpecialInstructions` and `HandleOptionsSpecials`.
//!
//! **No globals, no SDL, no I/O.** The C# statics and `Main.*` reads are the caller's facts ([`LinkFacts`], one snapshot
//! per call, each field names its C# read); the `Main.*` values these helpers write are the persistent [`MainState`] of
//! [`LinkHost`] (the caller copies them in before a call and reads them back after); everything else the helpers would
//! do to the outside world is an out value in [`LinkHostOut`]: sounds, `CraftItem` requests as [`LinkCommandOut`] (kind 11,
//! never performed here), UI calls ([`UiCall`]), colour slider setters ([`SliderSet`]), the `PlayerInput` locks and the
//! `TryRevertingToMouseMode` calls.
//!
//! **Points.** The helpers that call `UILinkPointNavigator.ChangePoint` return the point instead (`Option<i32>`, `None`
//! when vanilla does not change the point); the page handler that calls them passes it to `LinkEnv::change_point`.
//!
//! **Host.** [`LinkHost`] is the struct the 9c4+ handlers downcast to (`LinkEnv::host`). It owns the `Shortcuts` cell
//! (`link_navigator::SharedShortcuts`, shared with the navigator, so both read and write the same values).
//!
//! Vanilla differences: none intended. `CraftItem(recipe, 1, quickCraft: true)` is a kind 11 record WITHOUT the quick
//! craft flag, because the kind 11 layout has no bit for it (see the 9c2 status, gap 1).

use std::collections::{HashMap, HashSet};

use crate::instructions::{build_command, InstructionLookup};
use crate::item_slot_gamepad::SlotEffect;
use crate::link_navigator::{SharedShortcuts, TileEntityKind};
use crate::pages_inventory_text::TextEnv;
use crate::triggers::TriggersPack;

/// `Shortcuts.BackButtonCommand` values (`FancyExit`, cs 2297-2328).
pub const BACK_NONE: i32 = 0;

/// `SoundEngine.PlaySound(11)`: the back and exit sound of `FancyExit` (cs 2301, 2307, 2317, 2322).
pub const SOUND_BACK: i32 = 11;
/// `SoundEngine.PlaySound(12)`: the slider change sound of `HandleOptionsSpecials` (cs 2404, 2445, 2490, 2527).
pub const SOUND_SLIDER: i32 = 12;

/// The local command kind 11, `CRAFT` (`terraria_rs` `PLAYER_LOCAL_CMD_CRAFT`, `player/craft_cmd.rs`).
pub const COMMAND_KIND_CRAFT: u16 = 11;
/// `ItemSlot.RefreshStackSplitCooldown` (ItemSlot.cs 1752-1762): the cooldown when `stackSplit` is 0.
pub const STACK_SPLIT_FIRST: i32 = 30;

/// The `Main.menuMode` values of the colour sliders (cs 2400-2412 and the same switch in cases 6 and 7).
const MENU_HAIR: i32 = 17;
const MENU_EYE: i32 = 18;
const MENU_SKIN: i32 = 19;
const MENU_SHIRT: i32 = 21;
const MENU_UNDERSHIRT: i32 = 22;
const MENU_PANTS: i32 = 23;
const MENU_SHOE: i32 = 24;
/// The mouse colour slider page (`Main.mouseColorSlider`).
const MENU_MOUSE_COLOR: i32 = 25;
/// The mouse border colour slider page (`Main.mouseBorderColorSlider`).
const MENU_MOUSE_BORDER_COLOR: i32 = 252;

/// `ItemSlot.GetGamepadPointForSlot`'s first argument: which `Item[]` (`null` for the calls that pass `null`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SlotArray {
    Null,
    Armor,
    Dye,
    MiscEquips,
    MiscDyes,
    /// `Main.LocalPlayer.inventory` (the array overload with `Main.player[Main.myPlayer].inventory`, cs 201, 400, 441).
    /// Added by 9c4a2; no identity test uses it (only `Dye` and `MiscDyes` do).
    Inventory,
    /// The display doll's `_equip` array (`TEDisplayDoll`, cs 542-567 of its file; the points 5100-5117). Added by 9c4b.
    /// It is not the player's array, so the `== localPlayer.dye` style identity tests of ItemSlot (cs 869, 875, 3014,
    /// 3025, 4260, 4264) are false for it, as they are for vanilla's tile entity arrays.
    DisplayDollEquip,
    /// The display doll's `_misc` array (the point 5118 and slot 18 on, context 38). Added by 9c4b.
    DisplayDollMisc,
    /// The display doll's `_dyes` array (contexts 25; points 5109-5117). Added by 9c4b.
    DisplayDollDyes,
    /// The hat rack's `_items` array (`TEHatRack`, `GetItemGamepadInstructions` cs 205-216; points 5000-5001, context
    /// 26). Added by 9c4b.
    HatRackItems,
    /// The hat rack's `_dyes` array (points 5002-5003, context 27). Added by 9c4b.
    HatRackDyes,
    /// `Main.LocalPlayer.chest` as `Main.chest[chest].item` (the chest page, `UILinksInitializer.cs` 660-744, context 3).
    /// Added by 9c5. The caller fills the items of the open chest.
    Chest,
    /// `Main.LocalPlayer.bank.item` (`player.chest == -2`, context 4). Added by 9c5.
    Bank,
    /// `Main.LocalPlayer.bank2.item` (`chest == -3`, context 4). Added by 9c5.
    Bank2,
    /// `Main.LocalPlayer.bank3.item` (`chest == -4`, context 4). Added by 9c5.
    Bank3,
    /// `Main.LocalPlayer.bank4.item` (`chest == -5`, context 32). Added by 9c5.
    Bank4,
    /// `Main.instance.shop[Main.npcShop].item` (the NPC shop page, cs 836-873, context 15). Added by 9c5.
    Shop,
}

/// The per-recipe facts `TryQuickCrafting` reads (cs 2216-2217): `Main.recipe[i].createItem.maxStack` and
/// `player.ItemSpace(createItem).CanTakeItemToPersonalInventory`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecipeFacts {
    pub create_max_stack: i32,
    pub can_take_to_personal_inventory: bool,
}

/// `Main.MenuUI.CurrentState` as the helpers test it (cs 2287, 2321).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuUiState {
    CharacterCreation,
    #[default]
    Other,
}

/// `UserInterface.ActiveInstance.CurrentState` as the helpers test it (cs 2291).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActiveUiState {
    Bestiary,
    #[default]
    Other,
}

/// The facts of the kind 11 facts word that are not `Main` state (`craft_cmd.rs` bits 16, 25, 26 and `Main.superFastStack`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CraftWordFacts {
    /// `Main.superFastStack` (bits 8..16).
    pub super_fast_stack: i32,
    /// `Player.Settings.CraftFromNearbyChests` (bit 16).
    pub craft_from_nearby: bool,
    /// `LocalPlayerHasPendingInventoryActions()` (bit 25).
    pub pending_inventory_actions: bool,
    /// `ItemSlot.ShiftInUse` (bit 26).
    pub shift_held: bool,
}

/// The caller's snapshot of the values the helpers read (one per call). Each field names its C# read.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkFacts {
    /// `CanExecuteInputCommand()` = `PlayerInput.AllowExecutionOfGamepadInstructions` (cs 100-103).
    pub allow_gamepad_instructions: bool,
    /// `Main.LocalPlayer.chest` (`NothingMoreImportantThanNPCChat` cs 77-84; `CanEnterCreativeMenu` cs 2237).
    pub chest: i32,
    /// `Main.LocalPlayer.talkNPC` (`CanEnterCreativeMenu` cs 2240).
    pub talk_npc: i32,
    /// `Main.hairWindow` (`NothingMoreImportantThanNPCChat` cs 80).
    pub hair_window: bool,
    /// `Main.npcShop` (`NothingMoreImportantThanNPCChat` cs 80).
    pub npc_shop: i32,
    /// `Main.playerInventory` (`CanEnterCreativeMenu` cs 2243).
    pub player_inventory: bool,
    /// `Main.CreativeMenu.Enabled` (`CanEnterCreativeMenu` cs 2244; corner wrap cs 2259).
    pub creative_menu_enabled: bool,
    /// `NewCraftingUI.Visible` (corner wrap cs 2264).
    pub new_crafting_ui_visible: bool,
    /// `Main.InPipBanner` (corner wrap cs 2268).
    pub in_pip_banner: bool,
    /// `Main.LocalPlayer.tileEntityAnchor.GetTileEntity()` as TEDisplayDoll / TEHatRack / other (corner wrap cs 2271-2276).
    pub tile_entity: TileEntityKind,
    /// `Main.MenuUI.CurrentState` (`OnFancyUIPageMoveAttempt` cs 2287; never the other menu state).
    pub menu_ui_state: MenuUiState,
    /// `Main.MenuUI.CurrentState is IHaveBackButtonCommand` (`FancyExit` case 7, cs 2321).
    pub menu_ui_has_back_button: bool,
    /// `UserInterface.ActiveInstance.CurrentState` (`OnFancyUIPageMoveAttempt` cs 2291).
    pub active_ui_state: ActiveUiState,
    /// `Main.menuMultiplayer` (`FancyExit` case 2, cs 2305).
    pub menu_multiplayer: bool,
    /// `PlayerInput.GamepadThumbstickLeft` (`HandleSliderHorizontalInput` cs 88, `Vertical` cs 95): (X, Y).
    pub thumbstick_left: (f32, f32),
    /// `PlayerInput.CurrentProfile.InterfaceDeadzoneX` (`HandleOptionsSpecials`, cs 2378-2574).
    pub interface_deadzone_x: f32,
    /// `UILinkPointNavigator.OverridePoint` (`MoveToDisplayDoll`/`MoveToHatRack`, cs 2155, 2170, 2203).
    pub override_point: i32,
    /// `Main.mouseItem.type` (`TryQuickCrafting` cs 2214).
    pub mouse_item_type: i32,
    /// `ItemSlot.ShouldHighlightSlotForMouseItem(context, slot, Main.mouseItem)` for the (context, slot) pairs the helpers
    /// test (ItemSlot.cs 1274-1398). A pair that is not listed is false. Filled by the caller from the ported `trs_ui`
    /// function (the slot port, 8d1c); an air mouse item gives the empty set.
    pub highlighted: HashSet<(i32, i32)>,
    /// `ItemSlot.GetGamepadPointForSlot(array, context, slot)` for the (array, context, slot) triples the helpers
    /// read (ItemSlot.cs 2989-3119). The function itself is sub-step 9c3a; until then the caller fills this table.
    pub slot_points: HashMap<(SlotArray, i32, i32), i32>,
    /// `Main.recStart` (`TryQuickCrafting` cs 2206).
    pub rec_start: i32,
    /// `Main.availableRecipe` (`TryQuickCrafting` cs 2213): recipe indices in list order.
    pub available_recipes: Vec<i32>,
    /// `Main.recipe[i]` facts for the recipe indices in `available_recipes` (cs 2216-2217), indexed by recipe index.
    pub recipes: Vec<RecipeFacts>,
    /// `player.HasLockedInventory()` (`TryQuickCrafting` cs 2216).
    pub has_locked_inventory: bool,
    /// `PlayerInput.ProfileGamepadUI.KeyStatus[name]` (`FancyUISpecialInstructions` cs 2338-2368), by key name.
    pub key_status: HashMap<String, Vec<String>>,
    /// `UIVirtualKeyboard.CanSubmit` (`FancyUISpecialInstructions` cs 2358).
    pub virtual_keyboard_can_submit: bool,
    // ----- 9c4a: the pages 0-3 (UILinksInitializer.cs 199-659) -----
    /// `Main.InReforgeMenu` (page 0 update, cs 253; the reforge rows and `PageOnLeft` 5).
    pub in_reforge_menu: bool,
    /// `Main.IsJourneyMode` (`GameMode == 3`, Main.cs 2719; page 0 update, the row 40 Down rule).
    pub journey_mode: bool,
    /// `Main.EquipPage` (Main.cs 824; page 3 `IsValidEvent`, cs 586).
    pub equip_page: i32,
    /// `Main.IsSettingsButtonPushedToSide()` (Main.cs 46481; page 3 build cs 536 and update cs 589).
    pub settings_button_pushed_to_side: bool,
    /// `Main.ShouldPVPDraw` (`netMode == 1`, Main.cs 3005; page 3 update, the left of 120-122).
    pub should_pvp_draw: bool,
    /// `Main.ShouldTeamSelectDraw` (Main.cs 3007; page 3 update, the lefts of 121-122).
    pub should_team_select_draw: bool,
    /// `AchievementAdvisor.HasAvailableCardToDisplay()` (AchievementAdvisor.cs 185-196; the key `advisor`). The space rule of
    /// `Main.HasSpaceForControllerAchievementAdvisor` (Main.cs 3019) is `has_space_for_advisor`.
    pub has_space_for_controller_achievement_advisor: bool,
    /// `Main.player[Main.myPlayer].GetAmountOfExtraAccessorySlotsToShow()` (Player.cs 4279, 0-2; page 3 update, cs 591).
    pub extra_accessory_slots: i32,
    /// `Main.LocalPlayer.CanDemonHeartAccessoryBeShown()` (Player.cs; the armour and dye pages' point rules, cs 484, 495).
    pub demon_heart_accessory_shown: bool,
    /// `UILinkPointNavigator.OldPage` (`public static int OldPage = 1000`, UILinkPointNavigator.cs 89), read by the page 8
    /// `EnterEvent` (cs 1133-1146: `OldPage != 3`, `!= 7`). The caller sets it; the C# start value is 1000.
    pub old_page: i32,
    /// `UILinkPointNavigator.CurrentPage` at the call (the caller's copy; the menu pages' `TravelEvent` reads it, cs 1475-1480).
    pub current_page: i32,
    /// `Main.gameMenu` (the main menu pages 1000 and 1003's gates, cs 118, 110; set by the menu state).
    pub game_menu: bool,
    /// `Main.MenuUI.IsVisible` (page 1000 gate, cs 124-125; the fancy UI pages 1004 and 1005, cs 2009-2010 of the menu).
    pub menu_ui_visible: bool,
    /// `Main.InGameUI.IsVisible` (pages 1001 and 1004 gates, cs 1488, 1914).
    pub in_game_ui_visible: bool,
    /// `Main.ingameOptionsWindow` (pages 1001 and 1002 gates, cs 1490, 1563).
    pub ingame_options_window: bool,
    /// `Main.LocalPlayer.sign` (the index of the sign being read, -1 for none; page 1003 gate, cs 191-192).
    pub sign_index: i32,
    /// `SocialAPI.Network != null && SocialAPI.Network.CanInvite()` (page 1001 update, cs 1515-1516). Social is not in 1.0
    /// (plan 70, 15b), so the caller's value is false.
    pub social_can_invite: bool,
    /// The kind 11 facts word inputs that are not `Main` state (see [`CraftWordFacts`]).
    pub craft_word: CraftWordFacts,
    // ----- 9c5: pages 4, 5, 6, 9-15, 22-24 (UILinksInitializer.cs 660-1897, 1954-2066) -----
    /// `Main.ChestOrShopUIVisible` (page 9 update, cs 1219).
    pub chest_or_shop_ui_visible: bool,
    /// `Main.InPipCrafting` (Main.cs 2929; page 9 update cs 1181, 1197, 1200; page 9 and 10 late text cs 1162, 1312).
    pub in_pip_crafting: bool,
    /// `Main.InGuideCraftMenu` (Main.cs 1917; page 9 update and events, cs 1170-1247).
    pub in_guide_craft_menu: bool,
    /// `Player.Settings.CraftingGridControl == CraftingGridMode.Classic` (page 9 update, cs 1174).
    pub craft_grid_classic: bool,
    /// `Main.clothesWindow` (Main.cs 704; pages 14 and 15, cs 1797-1798, 1850).
    pub clothes_window: bool,
    /// `Main.Hairstyles.AvailableHairstyles.Count` (page 11 update, cs 1400).
    pub hair_styles_available: i32,
    /// `Main.reforgeItem.type` (page 5 update, cs 884).
    pub reforge_item_type: i32,
    /// `Main.mouseItem.stack` (page 22 text, cs 2012).
    pub mouse_item_stack: i32,
    /// `Main.mouseItem.maxStack` (page 22 text, cs 2012).
    pub mouse_item_max_stack: i32,
    /// `Main.bannerUI.FocusedItemType` (page 22 text, cs 2012).
    pub banner_focused_item_type: i32,
    /// `Main.bannerUI.AnyAvailableBanners` (BannerClaimingUI.cs 44; pages 9, 22, 23 and the craft pages' rules).
    pub any_available_banners: bool,
    /// `PlayerInput.ControllerHousingCursorActive` (page 6 text, cs 910).
    pub housing_cursor_active: bool,
    /// `PlayerInput.HousingWorldPosition.ToTileCoordinates()` (page 6 grapple, cs 930), as (X, Y).
    pub housing_tile: (i32, i32),
    /// `Main.npc[i].FullName` for the NPC indices the page 6 text reads (`NPCS_HoveredBanner`, `NPCS_SelectedNPC`).
    /// A missing index reads as the empty name: the caller fills the NPCs it has.
    pub npc_full_names: HashMap<i32, String>,
}

impl LinkFacts {
    /// `Player.GetAmountOfExtraAccessorySlotsToShow()` (Player.cs 4281-4293) as vanilla computes it. `extra_accessory_slots`
    /// is the armour-type setting of the probe (0-2: demon heart from 1, master mode from 2). The master mode slot is also
    /// shown while `Main.gameMenu` is on, in classic mode (`IsItemSlotUnlockedAndUsableCSharp`, Player.cs 12930-12939), so
    /// the menu rows count one more (probe run C3: menu rows read 1 in vanilla with the setting at 0).
    pub fn extra_slots_shown(&self) -> i32 {
        let n = self.extra_accessory_slots.clamp(0, 2);
        if self.game_menu && n < 2 {
            n + 1
        } else {
            n
        }
    }

    /// `Main.CreativeMenu.Blocked` (CreativeUI.cs 47-64): the talk NPC blocks; the new crafting UI does not; with no chest
    /// the local player's tile entity does; an open chest blocks.
    pub fn creative_menu_blocked_rule(&self) -> bool {
        if self.talk_npc != -1 {
            return true;
        }
        if self.new_crafting_ui_visible {
            return false;
        }
        if self.chest == -1 {
            return self.tile_entity != TileEntityKind::None;
        }
        true
    }

    /// `Main.HasSpaceForControllerAchievementAdvisor` (Main.cs 3019-3033): a card is available (`advisor`, the card list
    /// of the probe) and not the settings-at-side case with no extra slot and nine or more info accessories.
    pub fn has_space_for_advisor(&self, info_accessories: i32) -> bool {
        if !self.has_space_for_controller_achievement_advisor {
            return false;
        }
        !(self.settings_button_pushed_to_side && self.extra_slots_shown() == 0 && info_accessories >= 9)
    }
}

/// The caller's facts before any read. `talk_npc` starts at -1 (`Player.talkNPC`, cs 2240 reads it as "no NPC"),
/// every other field is its type's default.
impl Default for LinkFacts {
    fn default() -> Self {
        LinkFacts {
            talk_npc: -1,
            allow_gamepad_instructions: Default::default(),
            chest: Default::default(),
            hair_window: Default::default(),
            npc_shop: Default::default(),
            player_inventory: Default::default(),
            creative_menu_enabled: Default::default(),
            new_crafting_ui_visible: Default::default(),
            in_pip_banner: Default::default(),
            tile_entity: Default::default(),
            menu_ui_state: Default::default(),
            menu_ui_has_back_button: Default::default(),
            active_ui_state: Default::default(),
            menu_multiplayer: Default::default(),
            thumbstick_left: Default::default(),
            interface_deadzone_x: Default::default(),
            override_point: Default::default(),
            mouse_item_type: Default::default(),
            highlighted: Default::default(),
            slot_points: Default::default(),
            rec_start: Default::default(),
            available_recipes: Default::default(),
            recipes: Default::default(),
            has_locked_inventory: Default::default(),
            key_status: Default::default(),
            virtual_keyboard_can_submit: Default::default(),
            in_reforge_menu: Default::default(),
            journey_mode: Default::default(),
            equip_page: Default::default(),
            settings_button_pushed_to_side: Default::default(),
            should_pvp_draw: Default::default(),
            should_team_select_draw: Default::default(),
            has_space_for_controller_achievement_advisor: Default::default(),
            extra_accessory_slots: Default::default(),
            demon_heart_accessory_shown: Default::default(),
            old_page: Default::default(),
            current_page: Default::default(),
            game_menu: Default::default(),
            menu_ui_visible: Default::default(),
            in_game_ui_visible: Default::default(),
            ingame_options_window: Default::default(),
            sign_index: Default::default(),
            social_can_invite: Default::default(),
            craft_word: Default::default(),
            chest_or_shop_ui_visible: Default::default(),
            in_pip_crafting: Default::default(),
            in_guide_craft_menu: Default::default(),
            craft_grid_classic: Default::default(),
            clothes_window: Default::default(),
            hair_styles_available: Default::default(),
            reforge_item_type: Default::default(),
            mouse_item_stack: Default::default(),
            mouse_item_max_stack: Default::default(),
            banner_focused_item_type: Default::default(),
            any_available_banners: Default::default(),
            housing_cursor_active: Default::default(),
            housing_tile: Default::default(),
            npc_full_names: Default::default(),
        }
    }
}

/// The `Main.*` values the helpers read and write, plus the player colours of `Main.player[Main.myPlayer]`. The caller
/// copies these in before a call and reads them back after; the helpers update them in place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MainState {
    /// `Main.menuMode` (cs 2301-2308, 2400-2508 switch).
    pub menu_mode: i32,
    /// `Main.focusRecipe` (cs 29-52: `MainfocusRecipe` and `MainFocusBanner` both use it).
    pub focus_recipe: i32,
    /// `Main.numAvailableRecipes` (cs 53-76: `MainnumAvailableRecipes` and `...2`).
    pub num_available_recipes: i32,
    /// `Main.stackSplit` (`TryQuickCrafting` cs 2226 and `RefreshStackSplitCooldown`).
    pub stack_split: i32,
    /// `Main.stackDelay` (`RefreshStackSplitCooldown`).
    pub stack_delay: i32,
    /// `Main.bgScroll` (cs 2378-2380; an int).
    pub bg_scroll: i32,
    /// `Main.caveParallax` (cs 2380).
    pub cave_parallax: f32,
    /// `Main.musicVolume`, `soundVolume`, `ambientVolume` (cs 2382-2390).
    pub music_volume: f32,
    pub sound_volume: f32,
    pub ambient_volume: f32,
    /// `Main.PipsUseGrid` (1794; pages 9, 10, 22, 23 write it, cs 1302, 1328, 1351, 1359, 1379, 2004-2011).
    pub pips_use_grid: bool,
    /// `Main.recStart` (CraftingUI.cs 74; the craft pages scroll it, cs 1331-1338). The caller also sets
    /// `LinkFacts::rec_start` to the same value, because `TryQuickCrafting` reads that copy.
    pub rec_start: i32,
    /// `Main.hairStart` (Main.cs 2455; page 11 ReachEnd, cs 1412-1419).
    pub hair_start: i32,
    /// `Main.selClothes` (Main.cs 2461; page 15 update, cs 1855-1866; the caller sets it from the clothes window).
    pub sel_clothes: i32,
    /// `Main.WasDraggingPlayerAudio` (Main.cs 2477; page 15 update cs 1876-1880, enter cs 1889).
    pub was_dragging_player_audio: bool,
    /// `Player.voicePitchOffset` of the local player (page 15 update, cs 1868).
    pub voice_pitch_offset: f32,
    /// `Main.inputTextEscape` (page 1000 update, cs 116-120: read and cleared by the handler).
    pub input_text_escape: bool,
    /// `Main.npcChatRelease` (page 1003 leave, cs 190).
    pub npc_chat_release: bool,
    /// `Main.mouseLeftRelease` (page 1002 enter, cs 1569-1570).
    pub mouse_left_release: bool,
    /// `IngameOptions.category` (pages 1001 and 1002; set by the travel and the update, read by the enter, cs 1475-1477, 1526).
    pub ingame_options_category: i32,
    /// `Main.hBar`, `sBar`, `lBar`, `aBar` (cs 2393-2519).
    pub h_bar: f32,
    pub s_bar: f32,
    pub l_bar: f32,
    pub a_bar: f32,
    /// `Main.selColor` (set with each colour write, cs 2400-2412).
    pub sel_color: [u8; 4],
    /// `Main.GameZoomTarget` (cs 2567), `Main.UIScale` (2570), `Main.UIScaleWanted` (2570), `Main.temporaryGUIScaleSlider`
    /// (2571), `Main.MapScale` (2574).
    pub game_zoom_target: f32,
    pub ui_scale: f32,
    pub ui_scale_wanted: f32,
    pub temporary_gui_scale_slider: f32,
    pub map_scale: f32,
    /// `Main.PendingPlayer.hair` (cs 2535-2546).
    pub pending_hair: i32,
    /// `Main.player[Main.myPlayer]`'s colours (cs 2400-2475): hair, eye, skin, shirt, undershirt, pants, shoe.
    pub player_colors: PlayerColors,
}

/// The seven colours of the local player that the colour sliders set.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerColors {
    pub hair: [u8; 4],
    pub eye: [u8; 4],
    pub skin: [u8; 4],
    pub shirt: [u8; 4],
    pub under_shirt: [u8; 4],
    pub pants: [u8; 4],
    pub shoe: [u8; 4],
}

/// A UI call the helpers make that belongs to another stop (the bodies are not built here): applied by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiCall {
    /// `UIVirtualKeyboard.CycleSymbols()` (the on-screen keyboard is out of 1.0, so the caller decides).
    VirtualKeyboardCycleSymbols,
    /// `UIVirtualKeyboard.BackSpace()`.
    VirtualKeyboardBackSpace,
    /// `UIVirtualKeyboard.Write(text)`.
    VirtualKeyboardWrite(&'static str),
    /// `UIVirtualKeyboard.Submit()`.
    VirtualKeyboardSubmit,
    /// `UIVirtualKeyboard.Cancel()`.
    VirtualKeyboardCancel,
    /// `BannerClaimingUI.NavigatePipsList(yOffset)` (page 22 ReachEnd, BannerClaimingUI.cs 447).
    BannerNavigatePipsList(i32),
    /// `BannerClaimingUI.NavigatePipsGrid(xOffset, yOffset)` (page 23 ReachEnd, cs 457).
    BannerNavigatePipsGrid(i32, i32),
    /// `BannerClaimingUI.ResetGridSelection()` (page 23 EnterEvent, cs 506).
    BannerResetGridSelection,
    /// `WorldGen.kickOut(npc)` (page 6 grapple, WorldGen.cs 4789).
    WorldKickOut(i32),
    /// `Main.instance.PerformHousingCheck(x, y)` (page 6 grapple, Main.cs 46096).
    PerformHousingCheck(i32, i32),
    /// `Main.instance.TryMovingNPC(x, y, npc)` (page 6 grapple, Main.cs 46106).
    TryMovingNpc(i32, i32, i32),
    /// `UICharacterCreation.TryMovingCategory(direction)` (9c7a).
    CharacterCreationTryMovingCategory(i32),
    /// `UIBestiaryTest.TryMovingPages(direction)` (9c8a).
    BestiaryTryMovingPages(i32),
    /// `IngameFancyUI.Close()` (`FancyExit` case 3).
    IngameFancyUiClose,
    /// `IHaveBackButtonCommand.HandleBackButtonUsage()` (`FancyExit` case 7).
    MenuBackButtonHandle,
}

/// Which colour slider of `Main` a setter writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSlider {
    /// `Main.mouseColorSlider`.
    Mouse,
    /// `Main.mouseBorderColorSlider`.
    MouseBorder,
}

/// Which property of a colour slider is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderField {
    Hue,
    Saturation,
    Luminance,
    Alpha,
}

/// A colour slider property setter (`Main.mouseColorSlider.Hue = ...` and the rest): applied by the caller, because the
/// slider's own setter is not ported here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderSet {
    pub slider: ColorSlider,
    pub field: SliderField,
    pub value: f32,
}

/// A `CraftingRequests.CraftItem` request as the local command kind 11 record (`ints[0]` the recipe index, `ints[1]` the
/// button, `ints[2]` the facts word). Never performed by these helpers: the caller sends it when a sender exists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkCommandOut {
    pub kind: u16,
    pub ints: [i32; 3],
    /// `CraftItem`'s `quickCraft` argument. NOT part of the kind 11 record (no bit for it): kept so the sender can decide.
    pub quick_craft: bool,
}

/// The writes the helpers ask the caller to make, in call order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinkHostOut {
    /// `SoundEngine.PlaySound` ids.
    pub sounds: Vec<i32>,
    /// `CraftingRequests.CraftItem` requests (kind 11).
    pub commands: Vec<LinkCommandOut>,
    /// UI calls, in order.
    pub ui_calls: Vec<UiCall>,
    /// The slot instruction effects (`SlotEffect`: the grapple and SmartCursor locks, the reverts, the quick craft), in
    /// vanilla's order (added by 9c4a2; the instruction texts of pages 0-3 push them).
    pub slot_effects: Vec<SlotEffect>,
    /// Colour slider setters, in order.
    pub slider_sets: Vec<SliderSet>,
    /// `Main.LocalPlayer.releaseInventory = false` (`FancyExit` case 6).
    pub release_inventory_cleared: bool,
    /// `PlayerInput.LockGamepadButtons(name)`, in order.
    pub lock_gamepad_buttons: Vec<&'static str>,
    /// `PlayerInput.SettingsForUI.TryRevertingToMouseMode()` calls.
    pub revert_to_mouse_mode: u32,
    /// `UILinkPointNavigator.ChangePoint(id)` calls made by the page handlers, in order (added by 9c4b). The caller's
    /// navigator applies them after the handler; a test environment applies the ones on the same page (see `PageEnv`).
    pub point_requests: Vec<i32>,
    /// `Player.LockGamepadTileInteractions()` calls (Player.cs 32219; pages 14 and 15 leave, cs 1812-1814, 1892-1894).
    pub lock_tile_interactions: u32,
    /// `Player.PlayHurtSound()` calls (Player.cs 38955; page 15 cs 1878). The sound itself is the caller's.
    pub hurt_sounds: u32,
    /// `PlayerInput.GamepadAllowScrolling = true` (the menu and fancy UI pages' first update, cs 111-113, 1906-1908).
    pub gamepad_allow_scrolling: bool,
    /// `UILinkPointNavigator.ChangePage(id)` calls made by the page handlers, in order (added by 9c6; the menu pages 1001,
    /// 1002, 1004 and 1005). The caller's navigator applies them after the handler, as `ChangePage` does.
    pub page_requests: Vec<i32>,
}

/// The host the 9c4+ page handlers downcast to (`LinkEnv::host`). The caller builds it once, sets `facts` before each
/// call, copies `main` in and reads `main` and `out` back after the call.
pub struct LinkHost {
    /// `UILinkPointNavigator.Shortcuts`, shared with the navigator.
    pub shortcuts: SharedShortcuts,
    pub facts: LinkFacts,
    pub main: MainState,
    pub out: LinkHostOut,
    /// `SomeVarsForUILinkers.SequencedCraftingCurrent` (cs 22), by recipe index.
    pub sequenced_craft_current: Option<i32>,
    /// `SomeVarsForUILinkers.HairMoveCD` (cs 24).
    pub hair_move_cd: i32,
    /// The instruction texts of the pages (`OnSpecialInteracts`, 9c4a2): the lookup, the key bindings, the slot items.
    pub text: TextEnv,
}

impl LinkHost {
    pub fn new(shortcuts: SharedShortcuts) -> Self {
        LinkHost {
            shortcuts,
            facts: LinkFacts::default(),
            main: MainState::default(),
            out: LinkHostOut::default(),
            sequenced_craft_current: None,
            hair_move_cd: 0,
            text: TextEnv::new(),
        }
    }

    /// `MainfocusRecipe` (cs 29-39): reads and writes `Main.focusRecipe`.
    pub fn main_focus_recipe(&self) -> i32 {
        self.main.focus_recipe
    }

    pub fn set_main_focus_recipe(&mut self, value: i32) {
        self.main.focus_recipe = value;
    }

    /// `MainFocusBanner` (cs 41-51). Vanilla's getter reads `Main.focusRecipe`, not a banner field: kept.
    pub fn main_focus_banner(&self) -> i32 {
        self.main.focus_recipe
    }

    pub fn set_main_focus_banner(&mut self, value: i32) {
        self.main.focus_recipe = value;
    }

    /// `MainnumAvailableRecipes` (cs 53-63) and `MainnumAvailableRecipes2` (cs 65-75): both use `Main.numAvailableRecipes`.
    pub fn main_num_available_recipes(&self) -> i32 {
        self.main.num_available_recipes
    }

    pub fn set_main_num_available_recipes(&mut self, value: i32) {
        self.main.num_available_recipes = value;
    }

    pub fn main_num_available_recipes2(&self) -> i32 {
        self.main.num_available_recipes
    }

    pub fn set_main_num_available_recipes2(&mut self, value: i32) {
        self.main.num_available_recipes = value;
    }

    /// `ItemSlot.ShouldHighlightSlotForMouseItem(context, slot, Main.mouseItem)` as the caller's fact.
    fn highlight(&self, context: i32, slot: i32) -> bool {
        self.facts.highlighted.contains(&(context, slot))
    }

    /// `ItemSlot.GetGamepadPointForSlot(array, context, slot)` as the caller's fact. A missing fact is a caller bug.
    fn slot_point(&self, array: SlotArray, context: i32, slot: i32) -> i32 {
        *self
            .facts
            .slot_points
            .get(&(array, context, slot))
            .unwrap_or_else(|| panic!("no GetGamepadPointForSlot fact for {array:?} context {context} slot {slot}"))
    }

    fn sound(&mut self, id: i32) {
        self.out.sounds.push(id);
    }

    fn slider_set(&mut self, slider: ColorSlider, field: SliderField, value: f32) {
        self.out.slider_sets.push(SliderSet { slider, field, value });
    }

    /// `Main.hslToRgb(Main.hBar, Main.sBar, Main.lBar)` (alpha 255).
    fn hsl_color(&self) -> [u8; 4] {
        hsl_to_rgb(self.main.h_bar, self.main.s_bar, self.main.l_bar, 255)
    }

    /// The colour switch shared by the hue, saturation and luminance cases (cs 2400-2412, 2448-2459, 2494-2506): for the
    /// seven player pages it sets that colour and `Main.selColor`. Returns false when the page is not one of them.
    fn set_player_color_for_page(&mut self, menu_mode: i32) -> bool {
        let c = self.hsl_color();
        let colors = &mut self.main.player_colors;
        match menu_mode {
            MENU_HAIR => colors.hair = c,
            MENU_EYE => colors.eye = c,
            MENU_SKIN => colors.skin = c,
            MENU_SHIRT => colors.shirt = c,
            MENU_UNDERSHIRT => colors.under_shirt = c,
            MENU_PANTS => colors.pants = c,
            MENU_SHOE => colors.shoe = c,
            _ => return false,
        }
        self.main.sel_color = c;
        true
    }

    /// `ItemSlot.RefreshStackSplitCooldown()` (ItemSlot.cs 1752-1762).
    pub fn refresh_stack_split_cooldown(&mut self) {
        if self.main.stack_split == 0 {
            self.main.stack_split = STACK_SPLIT_FIRST;
        } else {
            self.main.stack_split = self.main.stack_delay;
        }
    }

    // ----- MoveTo*IfHighlighted (cs 2072-2203): the point to change to, or None -----

    /// `MoveToArmorIfHighlighted` (cs 2072-2100): the armor and accessory slots (contexts 8-11), then the dyes (12).
    pub fn move_to_armor_if_highlighted(&self) -> Option<i32> {
        for i in 0..20 {
            let context = if i >= 10 {
                if i - 10 > 2 {
                    11
                } else {
                    9
                }
            } else if i > 2 {
                10
            } else {
                8
            };
            if self.highlight(context, i) {
                return Some(self.slot_point(SlotArray::Armor, context, i));
            }
        }
        for j in 0..10 {
            if self.highlight(12, j) {
                return Some(self.slot_point(SlotArray::Dye, 12, j));
            }
        }
        None
    }

    /// `MoveToEquipIfHighlighted` (cs 2102-2142): the misc equips (contexts 16-20 by slot) then the misc dyes (33).
    pub fn move_to_equip_if_highlighted(&self) -> Option<i32> {
        for i in 0..2 {
            let array = if i == 0 { SlotArray::MiscEquips } else { SlotArray::MiscDyes };
            for j in 0..5 {
                let context = if i == 0 {
                    match j {
                        0 => 19,
                        1 => 20,
                        2 => 18,
                        3 => 17,
                        _ => 16,
                    }
                } else {
                    33
                };
                if self.highlight(context, j) {
                    return Some(self.slot_point(array, context, j));
                }
            }
        }
        None
    }

    /// `MoveToDisplayDollIfHighlighted` (cs 2144-2183): the doll's vanity slot (38), then the grid (23, 24, 25, 39). The
    /// point is changed to only when it is not `UILinkPointNavigator.OverridePoint`; either way the search ends.
    pub fn move_to_display_doll_if_highlighted(&self) -> Option<i32> {
        if self.highlight(38, 0) {
            return self.point_unless_override(self.slot_point(SlotArray::Null, 38, 0));
        }
        for i in 0..2 {
            for j in 0..9 {
                let num = if i == 1 {
                    25
                } else if j < 3 {
                    23
                } else if j - 3 >= 5 {
                    39
                } else {
                    24
                };
                if self.highlight(num, j) {
                    return self.point_unless_override(self.slot_point(SlotArray::Null, num, j));
                }
            }
        }
        None
    }

    /// `MoveToHatRackIfHighlighted` (cs 2185-2203): the two hat rack slots (26 and 27).
    pub fn move_to_hat_rack_if_highlighted(&self) -> Option<i32> {
        for i in 0..2 {
            for j in 0..2 {
                let context = if i == 1 { 27 } else { 26 };
                if self.highlight(context, j) {
                    return self.point_unless_override(self.slot_point(SlotArray::Null, context, j));
                }
            }
        }
        None
    }

    fn point_unless_override(&self, point: i32) -> Option<i32> {
        if point != self.facts.override_point {
            Some(point)
        } else {
            None
        }
    }

    // ----- TryQuickCrafting (cs 2205-2233) -----

    /// `TryQuickCrafting(startPoint, pointOffset)`: returns the C# result. The grapple (the quick craft key) selects the
    /// recipe on its press and, while held with `stackSplit <= 1`, refreshes the stack split cooldown and requests one
    /// craft (`CraftingRequests.CraftItem(recipe, 1, quickCraft: true)`, as an out value, kind 11).
    pub fn try_quick_crafting(&mut self, triggers: &TriggersPack, start_point: i32, point_offset: i32) -> bool {
        let num = self.facts.rec_start + point_offset;
        if num >= self.main.num_available_recipes {
            return false;
        }
        let mut result = false;
        let num2 = num - start_point;
        let recipe = self.facts.available_recipes[num2 as usize];
        let recipe_facts = self.facts.recipes[recipe as usize];
        if self.facts.mouse_item_type == 0 && recipe_facts.create_max_stack > 1 && recipe_facts.can_take_to_personal_inventory && !self.facts.has_locked_inventory {
            result = true;
            let allow = self.facts.allow_gamepad_instructions;
            if allow && triggers.just_pressed.grapple() {
                self.sequenced_craft_current = Some(recipe);
            }
            if allow && triggers.current.grapple() && self.main.stack_split <= 1 {
                self.refresh_stack_split_cooldown();
                if self.sequenced_craft_current == Some(recipe) {
                    let word = craft_word(
                        self.main.stack_split,
                        self.facts.craft_word.super_fast_stack,
                        self.facts.craft_word.craft_from_nearby,
                        self.main.stack_delay,
                        self.facts.craft_word.pending_inventory_actions,
                        self.facts.craft_word.shift_held,
                    );
                    self.out.commands.push(LinkCommandOut { kind: COMMAND_KIND_CRAFT, ints: [recipe, 0, word], quick_craft: true });
                }
            }
        }
        result
    }

    // ----- CanEnterCreativeMenu, NothingMoreImportantThanNPCChat -----

    /// `CanEnterCreativeMenu` (cs 2235-2250).
    pub fn can_enter_creative_menu(&self) -> bool {
        if self.facts.chest != -1 {
            return false;
        }
        if self.facts.talk_npc != -1 {
            return false;
        }
        if self.facts.player_inventory {
            return self.facts.creative_menu_enabled;
        }
        false
    }

    // ----- OnFancyUIPageMoveAttempt (cs 2283-2293) -----

    /// `OnFancyUIPageMoveAttempt(direction)`: both tests run (they are not an `else`), as in C#.
    pub fn on_fancy_ui_page_move_attempt(&mut self, direction: i32) {
        if self.facts.menu_ui_state == MenuUiState::CharacterCreation {
            self.out.ui_calls.push(UiCall::CharacterCreationTryMovingCategory(direction));
        }
        if self.facts.active_ui_state == ActiveUiState::Bestiary {
            self.out.ui_calls.push(UiCall::BestiaryTryMovingPages(direction));
        }
    }

    // ----- FancyExit (cs 2295-2330) -----

    /// `FancyExit()`: the back button command of `Shortcuts` decides the page (menu mode), the sound and the UI call.
    pub fn fancy_exit(&mut self) {
        let command = self.shortcuts.borrow().back_button_command;
        match command {
            1 => {
                self.sound(SOUND_BACK);
                self.main.menu_mode = 0;
            }
            2 => {
                self.sound(SOUND_BACK);
                self.main.menu_mode = if !self.facts.menu_multiplayer { 1 } else { 12 };
            }
            3 => {
                self.main.menu_mode = 0;
                self.out.ui_calls.push(UiCall::IngameFancyUiClose);
            }
            4 | 5 => {
                self.sound(SOUND_BACK);
                self.main.menu_mode = 11;
            }
            6 => {
                self.out.release_inventory_cleared = true;
                self.out.ui_calls.push(UiCall::VirtualKeyboardCancel);
            }
            7 => {
                if self.facts.menu_ui_has_back_button {
                    self.out.ui_calls.push(UiCall::MenuBackButtonHandle);
                }
            }
            _ => {}
        }
    }

    // ----- FancyUISpecialInstructions (cs 2332-2371) -----

    /// `FancyUISpecialInstructions()`: the on-screen keyboard keys (special 1) and their instruction text. The keys are
    /// read as `JustPressed` and locked (`LockGamepadButtons`) when used; the text is built from the lock-free key status.
    pub fn fancy_ui_special_instructions(&mut self, triggers: &TriggersPack, lookup: &dyn InstructionLookup) -> String {
        let mut text = String::new();
        let special = self.shortcuts.borrow().fancyui_special_instructions;
        if special == 1 {
            let allow = self.facts.allow_gamepad_instructions;
            if allow && triggers.just_pressed.hotbar_minus() {
                self.out.ui_calls.push(UiCall::VirtualKeyboardCycleSymbols);
                self.lock("HotbarMinus");
            }
            text += &self.command_text("LegacyMenu.235", "HotbarMinus", lookup);
            if allow && triggers.just_pressed.mouse_right() {
                self.out.ui_calls.push(UiCall::VirtualKeyboardBackSpace);
                self.lock("MouseRight");
            }
            text += &self.command_text("LegacyMenu.236", "MouseRight", lookup);
            if allow && triggers.just_pressed.smart_cursor() {
                self.out.ui_calls.push(UiCall::VirtualKeyboardWrite(" "));
                self.lock("SmartCursor");
            }
            text += &self.command_text("LegacyMenu.238", "SmartCursor", lookup);
            if self.facts.virtual_keyboard_can_submit {
                if allow && triggers.just_pressed.hotbar_plus() {
                    self.out.ui_calls.push(UiCall::VirtualKeyboardSubmit);
                    self.lock("HotbarPlus");
                }
                text += &self.command_text("LegacyMenu.237", "HotbarPlus", lookup);
            }
        }
        text
    }

    /// `PlayerInput.LockGamepadButtons(name)` followed by `SettingsForUI.TryRevertingToMouseMode()`, as the keyboard keys do.
    fn lock(&mut self, name: &'static str) {
        self.out.lock_gamepad_buttons.push(name);
        self.out.revert_to_mouse_mode += 1;
    }

    /// `PlayerInput.BuildCommand(Lang.menu[n].Value, PlayerInput.ProfileGamepadUI.KeyStatus[key])`.
    fn command_text(&self, text_key: &str, status_key: &str, lookup: &dyn InstructionLookup) -> String {
        let status = self
            .facts
            .key_status
            .get(status_key)
            .unwrap_or_else(|| panic!("no KeyStatus fact for {status_key}"));
        build_command(&lookup.text(text_key), &[status.as_slice()], lookup)
    }

    // ----- HandleOptionsSpecials (cs 2373-2578) -----

    /// `HandleOptionsSpecials()`: the slider of the current options feature (`Shortcuts.OPTIONS_BUTTON_SPECIALFEATURE`,
    /// cases 1-12). Each change of a colour slider sets the page's colour (or its slider) and plays sound 12.
    pub fn handle_options_specials(&mut self, triggers: &TriggersPack) {
        let feature = self.shortcuts.borrow().options_button_specialfeature;
        let stick_x = self.facts.thumbstick_left.0;
        let dz = self.facts.interface_deadzone_x;
        match feature {
            1 => {
                let v = slider_horizontal(self.main.bg_scroll as f32, 0.0, 100.0, stick_x, dz, 1.0);
                self.main.bg_scroll = v as i32;
                self.main.cave_parallax = 1.0 - (self.main.bg_scroll as f32) / 500.0;
            }
            2 => self.main.music_volume = slider_horizontal(self.main.music_volume, 0.0, 1.0, stick_x, dz, 0.35),
            3 => self.main.sound_volume = slider_horizontal(self.main.sound_volume, 0.0, 1.0, stick_x, dz, 0.35),
            4 => self.main.ambient_volume = slider_horizontal(self.main.ambient_volume, 0.0, 1.0, stick_x, dz, 0.35),
            5 => {
                // Hue: the default dead zone and sensitivity (cs 2393), not InterfaceDeadzoneX.
                let h_bar = self.main.h_bar;
                let num3 = slider_horizontal(h_bar, 0.0, 1.0, stick_x, 0.2, 0.5);
                self.main.h_bar = num3;
                if h_bar != num3 {
                    if !self.set_player_color_for_page(self.main.menu_mode) {
                        match self.main.menu_mode {
                            MENU_MOUSE_COLOR => self.slider_set(ColorSlider::Mouse, SliderField::Hue, num3),
                            MENU_MOUSE_BORDER_COLOR => self.slider_set(ColorSlider::MouseBorder, SliderField::Hue, num3),
                            _ => {}
                        }
                    }
                    self.sound(SOUND_SLIDER);
                }
            }
            6 => {
                let s_bar = self.main.s_bar;
                let num2 = slider_horizontal(s_bar, 0.0, 1.0, stick_x, dz, 0.5);
                self.main.s_bar = num2;
                if s_bar != num2 {
                    if !self.set_player_color_for_page(self.main.menu_mode) {
                        match self.main.menu_mode {
                            MENU_MOUSE_COLOR => self.slider_set(ColorSlider::Mouse, SliderField::Saturation, num2),
                            MENU_MOUSE_BORDER_COLOR => self.slider_set(ColorSlider::MouseBorder, SliderField::Saturation, num2),
                            _ => {}
                        }
                    }
                    self.sound(SOUND_SLIDER);
                }
            }
            7 => {
                let l_bar = self.main.l_bar;
                let min = if self.main.menu_mode == MENU_MOUSE_BORDER_COLOR { 0.0 } else { 0.15 };
                self.main.l_bar = slider_horizontal(l_bar, min, 1.0, stick_x, dz, 0.5);
                let l_bar2 = self.main.l_bar;
                if l_bar != l_bar2 {
                    if !self.set_player_color_for_page(self.main.menu_mode) {
                        match self.main.menu_mode {
                            MENU_MOUSE_COLOR => self.slider_set(ColorSlider::Mouse, SliderField::Luminance, l_bar2),
                            MENU_MOUSE_BORDER_COLOR => self.slider_set(ColorSlider::MouseBorder, SliderField::Luminance, l_bar2),
                            _ => {}
                        }
                    }
                    self.sound(SOUND_SLIDER);
                }
            }
            8 => {
                let a_bar = self.main.a_bar;
                let num4 = slider_horizontal(a_bar, 0.0, 1.0, stick_x, dz, 0.5);
                self.main.a_bar = num4;
                if a_bar != num4 {
                    if self.main.menu_mode == MENU_MOUSE_BORDER_COLOR {
                        self.slider_set(ColorSlider::MouseBorder, SliderField::Alpha, num4);
                    }
                    self.sound(SOUND_SLIDER);
                }
            }
            9 => self.hair_slider(triggers),
            10 => self.main.game_zoom_target = slider_horizontal(self.main.game_zoom_target, 1.0, 2.0, stick_x, dz, 0.35),
            11 => {
                self.main.ui_scale = slider_horizontal(self.main.ui_scale_wanted, 0.5, 2.0, stick_x, dz, 0.35);
                self.main.temporary_gui_scale_slider = self.main.ui_scale_wanted;
            }
            12 => self.main.map_scale = slider_horizontal(self.main.map_scale, 0.5, 1.0, stick_x, dz, 0.7),
            _ => {}
        }
    }

    /// Case 9 (cs 2534-2556): the hair style with the left and right keys, a 12 tick repeat, and the wrap at 51.
    fn hair_slider(&mut self, triggers: &TriggersPack) {
        let left = triggers.current.left();
        let right = triggers.current.right();
        if triggers.just_pressed.left() || triggers.just_pressed.right() {
            self.hair_move_cd = 0;
        } else if self.hair_move_cd > 0 {
            self.hair_move_cd -= 1;
        }
        if self.hair_move_cd == 0 && (left | right) {
            if left {
                self.main.pending_hair -= 1;
            }
            if right {
                self.main.pending_hair += 1;
            }
            self.hair_move_cd = 12;
        }
        let num = 51;
        if self.main.pending_hair >= num {
            self.main.pending_hair = 0;
        }
        if self.main.pending_hair < 0 {
            self.main.pending_hair = num - 1;
        }
    }
}

// ----- Free helpers -----

/// `NothingMoreImportantThanNPCChat()` (cs 77-84).
pub fn nothing_more_important_than_npc_chat(facts: &LinkFacts) -> bool {
    if !facts.hair_window && facts.npc_shop == 0 {
        return facts.chest == -1;
    }
    false
}

/// `CanExecuteInputCommand()` (cs 100-103).
pub fn can_execute_input_command(facts: &LinkFacts) -> bool {
    facts.allow_gamepad_instructions
}

/// The slider core of `HandleSliderHorizontalInput` (cs 86-91) with the stick value `x` (the thumbstick X, or the
/// negated Y for the vertical helper): the stick input inside the dead zone is 0; outside it is a lerp from 0 to
/// `sensitivity / 60` over the rest of the range, with the sign of `x`. The value moves by that, is clamped to 0..1 in
/// the slider's range, and is mapped back.
pub fn slider_value(current: f32, min: f32, max: f32, x: f32, dead_zone: f32, sensitivity: f32) -> f32 {
    let x = if !(x < 0.0 - dead_zone) && !(x > dead_zone) {
        0.0
    } else {
        lerp(0.0, sensitivity / 60.0, (x.abs() - dead_zone) / (1.0 - dead_zone)) * x.signum()
    };
    clamp(((current - min) / (max - min)) + x, 0.0, 1.0) * (max - min) + min
}

/// `HandleSliderHorizontalInput(currentValue, min, max, deadZone, sensitivity)` (cs 86-91).
pub fn slider_horizontal(current: f32, min: f32, max: f32, stick_x: f32, dead_zone: f32, sensitivity: f32) -> f32 {
    slider_value(current, min, max, stick_x, dead_zone, sensitivity)
}

/// `HandleSliderVerticalInput` (cs 93-98): the stick's vertical input is negated (`num = 0 - Y`), then the same rule.
pub fn slider_vertical(current: f32, min: f32, max: f32, stick_y: f32, dead_zone: f32, sensitivity: f32) -> f32 {
    slider_value(current, min, max, 0.0 - stick_y, dead_zone, sensitivity)
}

/// `MathHelper.Lerp(value1, value2, amount)` = `value1 + (value2 - value1) * amount` (XNA).
fn lerp(value1: f32, value2: f32, amount: f32) -> f32 {
    value1 + (value2 - value1) * amount
}

/// `MathHelper.Clamp(value, min, max)` (XNA).
fn clamp(value: f32, min: f32, max: f32) -> f32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

/// `UILinksInitializer.CanEnterCreativeMenu` is a method; `GetCornerWrapPageIdFromLeftToRight` (cs 2252-2255): always 8.
pub fn corner_wrap_from_left_to_right() -> i32 {
    8
}

/// `GetCornerWrapPageIdFromRightToLeft` (cs 2257-2281): the first matching page of the list, else 9.
pub fn corner_wrap_from_right_to_left(facts: &LinkFacts) -> i32 {
    if facts.creative_menu_enabled {
        return 1005;
    }
    if facts.new_crafting_ui_visible {
        return 24;
    }
    if facts.in_pip_banner {
        return 23;
    }
    match facts.tile_entity {
        TileEntityKind::DisplayDoll => 20,
        TileEntityKind::HatRack => 21,
        _ => 9,
    }
}

/// The kind 11 facts word (`player/craft_cmd.rs` `CraftWord::encode`, the same bits): bits 0..8 `Main.stackSplit`,
/// 8..16 `Main.superFastStack`, 16 `CraftFromNearbyChests`, 17..25 `Main.stackDelay`, 25 pending inventory actions,
/// 26 `ItemSlot.ShiftInUse`.
pub fn craft_word(stack_split: i32, super_fast_stack: i32, craft_from_nearby: bool, stack_delay: i32, pending: bool, shift_held: bool) -> i32 {
    (stack_split & 0xFF)
        | ((super_fast_stack & 0xFF) << 8)
        | ((craft_from_nearby as i32) << 16)
        | ((stack_delay & 0xFF) << 17)
        | ((pending as i32) << 25)
        | ((shift_held as i32) << 26)
}

/// `Main.hslToRgb(Hue, Saturation, Luminosity, a)` (Main.cs 48995-49022) with `Main.hue2rgb` (49024-49046). The values
/// round with `Math.Round` (ties to even), as the C# does.
pub fn hsl_to_rgb(hue: f32, saturation: f32, luminosity: f32, a: u8) -> [u8; 4] {
    if saturation == 0.0 {
        let v = to_byte(luminosity as f64 * 255.0);
        return [v, v, v, a];
    }
    let num = hue as f64;
    let num2 = if !((luminosity as f64) < 0.5) {
        (luminosity + saturation - luminosity * saturation) as f64
    } else {
        luminosity as f64 * (1.0 + saturation as f64)
    };
    let t = 2.0 * luminosity as f64 - num2;
    let c = hue2rgb(num + 1.0 / 3.0, t, num2);
    let c2 = hue2rgb(num, t, num2);
    let c3 = hue2rgb(num - 1.0 / 3.0, t, num2);
    [to_byte(c * 255.0), to_byte(c2 * 255.0), to_byte(c3 * 255.0), a]
}

/// `(byte)Math.Round(v)`: ties to even (the C# default).
fn to_byte(v: f64) -> u8 {
    v.round_ties_even() as u8
}

/// `Main.hue2rgb(c, t1, t2)` (Main.cs 49024-49046).
fn hue2rgb(mut c: f64, t1: f64, t2: f64) -> f64 {
    if c < 0.0 {
        c += 1.0;
    }
    if c > 1.0 {
        c -= 1.0;
    }
    if 6.0 * c < 1.0 {
        return t1 + (t2 - t1) * 6.0 * c;
    }
    if 2.0 * c < 1.0 {
        return t2;
    }
    if 3.0 * c < 2.0 {
        return t1 + (t2 - t1) * (2.0 / 3.0 - c) * 6.0;
    }
    t1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link_navigator::new_shared_shortcuts;

    /// A lookup for the tests: `text` is `<key>`, `glyph_tag` is `[key]`.
    struct TestLookup;

    impl InstructionLookup for TestLookup {
        fn text(&self, key: &str) -> String {
            format!("<{key}>")
        }
        fn glyph_tag(&self, key: &str) -> String {
            format!("[{key}]")
        }
        fn link_instructions(&self) -> String {
            String::new()
        }
    }

    /// The base facts: gamepad allowed, no chest, no NPC, inventory open, creative menu closed, no highlights.
    fn base() -> LinkFacts {
        let mut key_status = HashMap::new();
        for k in ["HotbarMinus", "MouseRight", "SmartCursor", "HotbarPlus"] {
            key_status.insert(k.to_string(), vec![format!("K_{k}")]);
        }
        LinkFacts {
            allow_gamepad_instructions: true,
            chest: -1,
            talk_npc: -1,
            player_inventory: true,
            creative_menu_enabled: false,
            override_point: -1,
            key_status,
            ..LinkFacts::default()
        }
    }

    fn host_with(facts: LinkFacts) -> LinkHost {
        let mut h = LinkHost::new(new_shared_shortcuts());
        h.facts = facts;
        h
    }

    /// Slot points used by the fixtures (fixture values; the real table is 9c3a's output).
    fn armor_point(context: i32, slot: i32) -> i32 {
        2000 + context * 10 + slot
    }

    /// A pack with its keys set up (`TriggersPack::initialize`), as `PlayerInput` has it.
    fn triggers() -> TriggersPack {
        let mut t = TriggersPack::new();
        t.initialize();
        t
    }

    fn pressed(grapple_just: bool, grapple_current: bool) -> TriggersPack {
        let mut t = triggers();
        t.just_pressed.set_grapple(grapple_just);
        t.current.set_grapple(grapple_current);
        t
    }

    // ----- fixtures F1-F8: the mouse item over each slot class (the four moves and the override rule) -----

    #[test]
    fn f1_empty_mouse_highlights_nothing() {
        let h = host_with(base());
        assert_eq!(h.move_to_armor_if_highlighted(), None);
        assert_eq!(h.move_to_equip_if_highlighted(), None);
        assert_eq!(h.move_to_display_doll_if_highlighted(), None);
        assert_eq!(h.move_to_hat_rack_if_highlighted(), None);
    }

    #[test]
    fn f2_helmet_over_armor_slot() {
        let mut f = base();
        f.highlighted.insert((8, 0));
        f.slot_points.insert((SlotArray::Armor, 8, 0), armor_point(8, 0));
        let h = host_with(f);
        assert_eq!(h.move_to_armor_if_highlighted(), Some(2080));
        assert_eq!(h.move_to_equip_if_highlighted(), None);
    }

    #[test]
    fn f3_armor_slot_wins_over_dye_slot_and_dye_is_found_alone() {
        let mut f = base();
        f.highlighted.insert((8, 1));
        f.highlighted.insert((12, 2));
        f.slot_points.insert((SlotArray::Armor, 8, 1), armor_point(8, 1));
        f.slot_points.insert((SlotArray::Dye, 12, 2), 3122);
        let h = host_with(f.clone());
        assert_eq!(h.move_to_armor_if_highlighted(), Some(2081), "the first loop returns before the dye loop");
        f.highlighted.remove(&(8, 1));
        let h = host_with(f);
        assert_eq!(h.move_to_armor_if_highlighted(), Some(3122), "the dye loop runs when no armor slot matches");
    }

    #[test]
    fn f4_accessory_over_misc_equip_slot_in_order() {
        let mut f = base();
        f.highlighted.insert((18, 2));
        f.highlighted.insert((17, 3));
        f.slot_points.insert((SlotArray::MiscEquips, 18, 2), 1802);
        f.slot_points.insert((SlotArray::MiscEquips, 17, 3), 1703);
        let h = host_with(f);
        // j = 2 (context 18) comes before j = 3 (context 17) in the loop.
        assert_eq!(h.move_to_equip_if_highlighted(), Some(1802));
    }

    #[test]
    fn f5_dye_over_misc_dye_slot() {
        let mut f = base();
        f.highlighted.insert((33, 4));
        f.slot_points.insert((SlotArray::MiscDyes, 33, 4), 3344);
        let h = host_with(f);
        assert_eq!(h.move_to_equip_if_highlighted(), Some(3344));
    }

    #[test]
    fn f6_display_doll_vanity_slot_at_and_away_from_override() {
        let mut f = base();
        f.highlighted.insert((38, 0));
        f.slot_points.insert((SlotArray::Null, 38, 0), 3800);
        f.override_point = 3800;
        let h = host_with(f.clone());
        assert_eq!(h.move_to_display_doll_if_highlighted(), None, "the point equals OverridePoint: no change, search ends");
        f.override_point = -1;
        let h = host_with(f);
        assert_eq!(h.move_to_display_doll_if_highlighted(), Some(3800));
    }

    #[test]
    fn f7_display_doll_grid_contexts_by_slot() {
        // j < 3 is context 23; j 3..=7 is 24; j = 8 is 39; the second row (i = 1) is 25.
        for (ctx, slot, point) in [(23, 1, 2301), (24, 4, 2404), (39, 8, 3908), (25, 0, 2500)] {
            let mut f = base();
            f.highlighted.insert((ctx, slot));
            f.slot_points.insert((SlotArray::Null, ctx, slot), point);
            let h = host_with(f);
            assert_eq!(h.move_to_display_doll_if_highlighted(), Some(point), "context {ctx} slot {slot}");
        }
    }

    #[test]
    fn f8_hat_rack_slots_and_the_first_one_wins() {
        let mut f = base();
        f.highlighted.insert((27, 1));
        f.slot_points.insert((SlotArray::Null, 27, 1), 2701);
        let h = host_with(f.clone());
        assert_eq!(h.move_to_hat_rack_if_highlighted(), Some(2701));
        f.highlighted.insert((26, 0));
        f.slot_points.insert((SlotArray::Null, 26, 0), 2600);
        let h = host_with(f.clone());
        assert_eq!(h.move_to_hat_rack_if_highlighted(), Some(2600), "context 26 is searched before 27");
        f.override_point = 2600;
        let h = host_with(f);
        assert_eq!(h.move_to_hat_rack_if_highlighted(), None);
    }

    // ----- fixtures F9-F12: a recipe selected (the quick craft and its kind 11 record) -----

    /// Recipe 7 (maxStack 99, can take), at list position 0, with `rec_start` 0 and one available recipe.
    fn craft_facts() -> LinkFacts {
        let mut f = base();
        f.available_recipes = vec![7];
        f.recipes = (0..8).map(|i| RecipeFacts { create_max_stack: if i == 7 { 99 } else { 1 }, can_take_to_personal_inventory: true }).collect();
        f.mouse_item_type = 0;
        f
    }

    #[test]
    fn f9_quick_craft_selects_on_press_and_requests_on_hold() {
        let mut h = host_with(craft_facts());
        h.main.num_available_recipes = 1;
        h.main.stack_split = 0;
        h.main.stack_delay = 12;
        // Press: the recipe is selected; no request yet.
        assert!(h.try_quick_crafting(&pressed(true, false), 0, 0));
        assert_eq!(h.sequenced_craft_current, Some(7));
        assert!(h.out.commands.is_empty());
        // Hold with stackSplit 0: refresh to 30, then one craft of recipe 7, button 0, word 30.
        assert!(h.try_quick_crafting(&pressed(false, true), 0, 0));
        assert_eq!(h.main.stack_split, 30);
        assert_eq!(
            h.out.commands,
            // The word carries stackDelay 12 in bits 17..25 (the fixture): 30 | 12 << 17.
            vec![LinkCommandOut { kind: 11, ints: [7, 0, 30 | (12 << 17)], quick_craft: true }]
        );
    }

    #[test]
    fn f10_refresh_uses_stack_delay_when_split_is_running_and_the_word_carries_the_flags() {
        let mut f = craft_facts();
        f.craft_word = CraftWordFacts { super_fast_stack: 3, craft_from_nearby: true, pending_inventory_actions: true, shift_held: true };
        let mut h = host_with(f);
        h.main.num_available_recipes = 1;
        h.main.stack_split = 1;
        h.main.stack_delay = 12;
        h.sequenced_craft_current = Some(7);
        assert!(h.try_quick_crafting(&pressed(false, true), 0, 0));
        assert_eq!(h.main.stack_split, 12, "stackSplit 1 is not 0: it becomes stackDelay");
        let word = h.out.commands[0].ints[2];
        assert_eq!(word & 0xFF, 12);
        assert_eq!((word >> 8) & 0xFF, 3);
        assert_eq!((word >> 16) & 1, 1);
        assert_eq!((word >> 17) & 0xFF, 12);
        assert_eq!((word >> 25) & 1, 1);
        assert_eq!((word >> 26) & 1, 1);
        assert_eq!(word & (1 << 27), 0, "no reserved bit");
    }

    #[test]
    fn f11_blocked_quick_craft_requests_nothing() {
        // A carried item blocks the recipe: result false, no selection, no request.
        let mut f = craft_facts();
        f.mouse_item_type = 5;
        let mut h = host_with(f);
        h.main.num_available_recipes = 1;
        assert!(!h.try_quick_crafting(&pressed(true, true), 0, 0));
        assert_eq!(h.sequenced_craft_current, None);
        // A locked inventory blocks it too.
        let mut f = craft_facts();
        f.has_locked_inventory = true;
        let mut h = host_with(f);
        h.main.num_available_recipes = 1;
        assert!(!h.try_quick_crafting(&pressed(true, true), 0, 0));
        // stackSplit above 1: the recipe may be selected and the sequence kept, but no request and no refresh.
        let mut h = host_with(craft_facts());
        h.main.num_available_recipes = 1;
        h.main.stack_split = 4;
        h.sequenced_craft_current = Some(7);
        assert!(h.try_quick_crafting(&pressed(false, true), 0, 0));
        assert!(h.out.commands.is_empty());
        assert_eq!(h.main.stack_split, 4);
    }

    #[test]
    fn f12_offset_past_the_available_list_returns_false_before_indexing() {
        // The list is empty: the `num >= numAvailableRecipes` test returns first, so no index is read.
        let mut h = host_with(base());
        h.main.num_available_recipes = 2;
        h.facts.rec_start = 0;
        assert!(!h.try_quick_crafting(&pressed(true, true), 0, 2));
        assert!(!h.try_quick_crafting(&pressed(true, true), 0, 5));
    }

    // ----- the creative menu entry, the corner wraps, the fancy UI and the options specials -----

    #[test]
    fn creative_menu_blocked_follows_the_anchor_chest_and_talk_rule() {
        // CreativeUI.Blocked (CreativeUI.cs 47-64), probe run C3.
        let mut f = base();
        assert!(!f.creative_menu_blocked_rule());
        f.tile_entity = TileEntityKind::HatRack;
        assert!(f.creative_menu_blocked_rule(), "a used tile entity with no chest blocks");
        f.new_crafting_ui_visible = true;
        assert!(!f.creative_menu_blocked_rule(), "the new crafting UI does not block");
        f.new_crafting_ui_visible = false;
        f.chest = 3;
        assert!(f.creative_menu_blocked_rule(), "an open chest blocks");
        f.chest = -1;
        f.tile_entity = TileEntityKind::None;
        f.talk_npc = 2;
        assert!(f.creative_menu_blocked_rule(), "a talk NPC blocks");
    }

    #[test]
    fn extra_slots_shown_adds_the_master_slot_in_the_menu() {
        // Player.cs 4281-4293 and 12930-12939: the master mode slot shows while Main.gameMenu is on (classic mode).
        let mut f = base();
        assert_eq!(f.extra_slots_shown(), 0);
        f.game_menu = true;
        assert_eq!(f.extra_slots_shown(), 1);
        f.extra_accessory_slots = 1;
        assert_eq!(f.extra_slots_shown(), 2);
        f.extra_accessory_slots = 2;
        assert_eq!(f.extra_slots_shown(), 2);
    }

    #[test]
    fn advisor_space_rule_needs_a_card_and_not_side_with_nine_info() {
        // Main.cs 3019-3031.
        let mut f = base();
        f.has_space_for_controller_achievement_advisor = true;
        assert!(f.has_space_for_advisor(0));
        f.settings_button_pushed_to_side = true;
        assert!(!f.has_space_for_advisor(9), "side, no extra slot, nine info accessories");
        f.extra_accessory_slots = 1;
        assert!(f.has_space_for_advisor(9));
        f.extra_accessory_slots = 0;
        f.game_menu = true;
        assert!(f.has_space_for_advisor(9), "the menu's master slot is an extra slot");
        f.game_menu = false;
        f.has_space_for_controller_achievement_advisor = false;
        assert!(!f.has_space_for_advisor(0));
    }

    #[test]
    fn creative_menu_entry_rules() {
        let mut f = base();
        f.creative_menu_enabled = true;
        assert!(host_with(f.clone()).can_enter_creative_menu());
        f.chest = 4;
        assert!(!host_with(f.clone()).can_enter_creative_menu());
        f.chest = -1;
        f.talk_npc = 2;
        assert!(!host_with(f.clone()).can_enter_creative_menu());
        f.talk_npc = -1;
        f.player_inventory = false;
        assert!(!host_with(f).can_enter_creative_menu());
    }

    #[test]
    fn corner_wrap_page_ids_in_order() {
        assert_eq!(corner_wrap_from_left_to_right(), 8);
        let mut f = base();
        assert_eq!(corner_wrap_from_right_to_left(&f), 9, "nothing open: the inventory page");
        f.tile_entity = TileEntityKind::DisplayDoll;
        assert_eq!(corner_wrap_from_right_to_left(&f), 20);
        f.tile_entity = TileEntityKind::HatRack;
        assert_eq!(corner_wrap_from_right_to_left(&f), 21);
        f.in_pip_banner = true;
        assert_eq!(corner_wrap_from_right_to_left(&f), 23, "pip banner before the tile entity");
        f.new_crafting_ui_visible = true;
        assert_eq!(corner_wrap_from_right_to_left(&f), 24);
        f.creative_menu_enabled = true;
        assert_eq!(corner_wrap_from_right_to_left(&f), 1005, "creative menu first");
    }

    #[test]
    fn fancy_ui_page_moves_route_by_the_open_state() {
        let mut f = base();
        f.menu_ui_state = MenuUiState::CharacterCreation;
        f.active_ui_state = ActiveUiState::Bestiary;
        let mut h = host_with(f);
        h.on_fancy_ui_page_move_attempt(-1);
        assert_eq!(
            h.out.ui_calls,
            vec![UiCall::CharacterCreationTryMovingCategory(-1), UiCall::BestiaryTryMovingPages(-1)]
        );
        let mut h = host_with(base());
        h.on_fancy_ui_page_move_attempt(1);
        assert!(h.out.ui_calls.is_empty());
    }

    #[test]
    fn fancy_exit_cases_set_menu_mode_sound_and_calls() {
        // (back command, menu multiplayer, expected menu mode, sounds, ui calls)
        let cases: [(i32, bool, i32, Vec<i32>, Vec<UiCall>); 6] = [
            (1, false, 0, vec![11], vec![]),
            (2, false, 1, vec![11], vec![]),
            (2, true, 12, vec![11], vec![]),
            (3, false, 0, vec![], vec![UiCall::IngameFancyUiClose]),
            (4, false, 11, vec![11], vec![]),
            (5, false, 11, vec![11], vec![]),
        ];
        for (cmd, mp, mode, sounds, calls) in cases {
            let mut f = base();
            f.menu_multiplayer = mp;
            let mut h = host_with(f);
            h.main.menu_mode = 99;
            h.shortcuts.borrow_mut().back_button_command = cmd;
            h.fancy_exit();
            assert_eq!(h.main.menu_mode, mode, "command {cmd}");
            assert_eq!(h.out.sounds, sounds, "command {cmd}");
            assert_eq!(h.out.ui_calls, calls, "command {cmd}");
        }
        // 6: release inventory cleared and the keyboard cancelled; no menu change.
        let mut h = host_with(base());
        h.main.menu_mode = 99;
        h.shortcuts.borrow_mut().back_button_command = 6;
        h.fancy_exit();
        assert!(h.out.release_inventory_cleared);
        assert_eq!(h.out.ui_calls, vec![UiCall::VirtualKeyboardCancel]);
        assert_eq!(h.main.menu_mode, 99);
        // 7: the handler only when the menu state has one; 0 does nothing.
        let mut f = base();
        f.menu_ui_has_back_button = true;
        let mut h = host_with(f);
        h.shortcuts.borrow_mut().back_button_command = 7;
        h.fancy_exit();
        assert_eq!(h.out.ui_calls, vec![UiCall::MenuBackButtonHandle]);
        let mut h = host_with(base());
        h.fancy_exit();
        assert_eq!(h.out, LinkHostOut::default());
    }

    #[test]
    fn fancy_ui_special_one_locks_keys_and_builds_the_text() {
        let lookup = TestLookup;
        let mut f = base();
        f.virtual_keyboard_can_submit = false;
        let mut h = host_with(f);
        h.shortcuts.borrow_mut().fancyui_special_instructions = 1;
        let mut t = triggers();
        t.just_pressed.set_hotbar_minus(true);
        t.just_pressed.set_smart_cursor(true);
        let text = h.fancy_ui_special_instructions(&t, &lookup);
        assert_eq!(
            h.out.ui_calls,
            vec![UiCall::VirtualKeyboardCycleSymbols, UiCall::VirtualKeyboardWrite(" ")]
        );
        assert_eq!(h.out.lock_gamepad_buttons, vec!["HotbarMinus", "SmartCursor"]);
        assert_eq!(h.out.revert_to_mouse_mode, 2);
        // Three lines (no submit line): each ends with the text, the glyph list first.
        assert!(text.contains(": <LegacyMenu.235>   "));
        assert!(text.contains(": <LegacyMenu.236>   "));
        assert!(text.contains(": <LegacyMenu.238>   "));
        assert!(!text.contains("LegacyMenu.237"));
    }

    #[test]
    fn fancy_ui_special_submit_line_only_when_it_can_submit() {
        let lookup = TestLookup;
        let mut f = base();
        f.virtual_keyboard_can_submit = true;
        let mut h = host_with(f);
        h.shortcuts.borrow_mut().fancyui_special_instructions = 1;
        let mut t = triggers();
        t.just_pressed.set_hotbar_plus(true);
        let text = h.fancy_ui_special_instructions(&t, &lookup);
        assert!(text.contains(": <LegacyMenu.237>   "));
        assert_eq!(h.out.ui_calls, vec![UiCall::VirtualKeyboardSubmit]);
        assert_eq!(h.out.lock_gamepad_buttons, vec!["HotbarPlus"]);
        // Special 0: no text at all.
        let mut h = host_with(base());
        assert_eq!(h.fancy_ui_special_instructions(&triggers(), &lookup), "");
    }

    /// The 20 stick values of the slider table, with the expected values derived by hand from HandleSliderHorizontalInput
    /// (cs 86-91) for current 0.5, range 0..1, dead zone 0.2 and sensitivity 0.5 (the default of cs 2393 and the others):
    /// k = 0.5 / 60 = 0.0083333; inside the dead zone (|x| <= 0.2, cs 88) the value stays 0.5; outside, the move is
    /// sign(x) * k * ((|x| - 0.2) / 0.8) (cs 88-89): -1.0 gives -k, -0.8 gives -0.75k, -0.6 gives -0.5k, -0.5 gives
    /// -0.375k, -0.4 gives -0.25k, -0.3 gives -0.125k, -0.25 gives -0.0625k, 0.25 gives +0.0625k, 0.3 gives +0.125k,
    /// 0.4 gives +0.25k, 0.5 gives +0.375k, 0.6 gives +0.5k, 0.8 gives +0.75k, 0.9 gives +0.875k, 1.0 gives +k.
    #[test]
    fn slider_helper_table_over_20_stick_values() {
        let k = 0.5f32 / 60.0;
        let table: [(f32, f32); 20] = [
            (-1.0, 0.5 - k),
            (-0.8, 0.5 - 0.75 * k),
            (-0.6, 0.5 - 0.5 * k),
            (-0.5, 0.5 - 0.375 * k),
            (-0.4, 0.5 - 0.25 * k),
            (-0.3, 0.5 - 0.125 * k),
            (-0.25, 0.5 - 0.0625 * k),
            (-0.2, 0.5),
            (-0.1, 0.5),
            (0.0, 0.5),
            (0.1, 0.5),
            (0.2, 0.5),
            (0.25, 0.5 + 0.0625 * k),
            (0.3, 0.5 + 0.125 * k),
            (0.4, 0.5 + 0.25 * k),
            (0.5, 0.5 + 0.375 * k),
            (0.6, 0.5 + 0.5 * k),
            (0.8, 0.5 + 0.75 * k),
            (0.9, 0.5 + 0.875 * k),
            (1.0, 0.5 + k),
        ];
        for (x, expected) in table {
            let got = slider_horizontal(0.5, 0.0, 1.0, x, 0.2, 0.5);
            assert!((got - expected).abs() < 1e-6, "stick {x}: got {got}, expected {expected}");
        }
        // A 21st check beyond the table: a stick of -1.0 with a zero dead zone and sensitivity 60 gives a full step of
        // 1.0 (cs 89: lerp(0, 60/60, 1) = 1), so the value clamps at the minimum.
        assert_eq!(slider_horizontal(0.5, 0.0, 1.0, -1.0, 0.0, 60.0), 0.0);
    }

    #[test]
    fn slider_vertical_negates_the_stick() {
        // HandleSliderVerticalInput (cs 93-98): num = 0 - Y, so an up push (Y = 1) lowers the value.
        let k = 0.5f32 / 60.0;
        assert!((slider_vertical(0.5, 0.0, 1.0, 1.0, 0.2, 0.5) - (0.5 - k)).abs() < 1e-6);
        assert!((slider_vertical(0.5, 0.0, 1.0, -1.0, 0.2, 0.5) - (0.5 + k)).abs() < 1e-6);
        assert_eq!(
            slider_vertical(0.5, 0.0, 1.0, 0.6, 0.2, 0.5),
            slider_horizontal(0.5, 0.0, 1.0, -0.6, 0.2, 0.5)
        );
    }

    #[test]
    fn slider_clamps_to_the_range_and_maps_back() {
        // current 1.0 in 0.5..2.0 with a full push: (1 - 0.5)/1.5 = 1/3 plus the step, clamped to 1, mapped back to 2.0.
        assert_eq!(slider_horizontal(1.0, 0.5, 2.0, 1.0, 0.0, 60.0), 2.0);
        // The bottom: a current 0 in 0..1 pushed left is clamped to 0.
        assert_eq!(slider_horizontal(0.0, 0.0, 1.0, -1.0, 0.2, 0.5), 0.0);
    }

    #[test]
    fn focus_banner_reads_focus_recipe_as_vanilla_does() {
        let mut h = host_with(base());
        h.set_main_focus_banner(5);
        assert_eq!(h.main_focus_recipe(), 5, "MainFocusBanner writes Main.focusRecipe");
        assert_eq!(h.main_focus_banner(), 5, "and its getter reads Main.focusRecipe (cs 43-50)");
        h.set_main_num_available_recipes2(9);
        assert_eq!(h.main_num_available_recipes(), 9);
    }

    #[test]
    fn options_hair_slider_wraps_and_repeats_as_cs_2534_2556() {
        let mut h = host_with(base());
        h.shortcuts.borrow_mut().options_button_specialfeature = 9;
        h.main.pending_hair = 0;
        // Left just pressed: decrement, wrap from -1 to 50, repeat delay 12.
        let mut t = triggers();
        t.current.set_left(true);
        t.just_pressed.set_left(true);
        h.handle_options_specials(&t);
        assert_eq!(h.main.pending_hair, 50);
        assert_eq!(h.hair_move_cd, 12);
        // Held with the cooldown running: the counter drops and nothing moves.
        let mut held = triggers();
        held.current.set_left(true);
        h.handle_options_specials(&held);
        assert_eq!(h.main.pending_hair, 50);
        assert_eq!(h.hair_move_cd, 11);
    }

    #[test]
    fn colour_slider_on_the_hair_page_sets_the_colour_and_plays_12() {
        let mut h = host_with(base());
        h.shortcuts.borrow_mut().options_button_specialfeature = 5;
        h.main.menu_mode = MENU_HAIR;
        h.main.h_bar = 0.0;
        h.main.s_bar = 1.0;
        h.main.l_bar = 0.5;
        h.facts.thumbstick_left = (1.0, 0.0);
        h.handle_options_specials(&triggers());
        assert!(h.main.h_bar > 0.0, "the hue moved");
        assert_eq!(h.out.sounds, vec![12]);
        assert_eq!(h.main.sel_color, h.main.player_colors.hair);
        assert!(h.out.slider_sets.is_empty(), "the hair page writes the player, not a slider");
    }

    #[test]
    fn colour_slider_on_the_mouse_border_page_sets_the_slider_not_the_player() {
        let mut h = host_with(base());
        h.shortcuts.borrow_mut().options_button_specialfeature = 8;
        h.main.menu_mode = MENU_MOUSE_BORDER_COLOR;
        h.main.a_bar = 1.0;
        h.facts.thumbstick_left = (-1.0, 0.0);
        h.facts.interface_deadzone_x = 0.2;
        h.handle_options_specials(&triggers());
        assert_eq!(h.out.slider_sets.len(), 1);
        assert_eq!(h.out.slider_sets[0].slider, ColorSlider::MouseBorder);
        assert_eq!(h.out.slider_sets[0].field, SliderField::Alpha);
        assert_eq!(h.out.sounds, vec![12]);
        assert_eq!(h.main.player_colors, PlayerColors::default(), "no player colour is written");
    }

    #[test]
    fn luminance_on_border_page_uses_min_zero() {
        // cs 2476-2478: the luminance minimum is 0 on the border page and 0.15 elsewhere.
        let mut h = host_with(base());
        h.shortcuts.borrow_mut().options_button_specialfeature = 7;
        h.main.menu_mode = MENU_MOUSE_BORDER_COLOR;
        h.main.l_bar = 0.15;
        h.facts.thumbstick_left = (-1.0, 0.0);
        h.handle_options_specials(&triggers());
        assert!(h.main.l_bar < 0.15, "the border page may go below 0.15");
        let mut h = host_with(base());
        h.shortcuts.borrow_mut().options_button_specialfeature = 7;
        h.main.menu_mode = MENU_MOUSE_COLOR;
        h.main.l_bar = 0.15;
        h.facts.thumbstick_left = (-1.0, 0.0);
        h.handle_options_specials(&triggers());
        assert_eq!(h.main.l_bar, 0.15, "other pages stop at 0.15");
    }

    #[test]
    fn options_background_scroll_truncates_and_sets_parallax() {
        let mut h = host_with(base());
        h.shortcuts.borrow_mut().options_button_specialfeature = 1;
        h.main.bg_scroll = 50;
        h.facts.thumbstick_left = (1.0, 0.0);
        h.handle_options_specials(&triggers());
        // dead zone 0 (the fixture), sensitivity 1: the step is 1/60 of the 0..100 range, so 0.5 + 1/60 = 0.51667,
        // mapped back to 51.667 and truncated toward zero (cs 2378) to 51.
        assert_eq!(h.main.bg_scroll, 51);
        assert!((h.main.cave_parallax - (1.0 - 51.0 / 500.0)).abs() < 1e-6);
    }

    #[test]
    fn hsl_to_rgb_grey_and_pure_red() {
        assert_eq!(hsl_to_rgb(0.0, 0.0, 0.0, 255), [0, 0, 0, 255]);
        assert_eq!(hsl_to_rgb(0.0, 0.0, 1.0, 255), [255, 255, 255, 255]);
        assert_eq!(hsl_to_rgb(0.0, 1.0, 0.5, 255), [255, 0, 0, 255]);
        assert_eq!(hsl_to_rgb(0.0, 1.0, 0.5, 127)[3], 127, "the alpha is passed through");
    }

    #[test]
    fn nothing_more_important_follows_the_windows() {
        let mut f = base();
        assert!(nothing_more_important_than_npc_chat(&f));
        f.hair_window = true;
        assert!(!nothing_more_important_than_npc_chat(&f));
        f.hair_window = false;
        f.npc_shop = 2;
        assert!(!nothing_more_important_than_npc_chat(&f));
        f.npc_shop = 0;
        f.chest = 3;
        assert!(!nothing_more_important_than_npc_chat(&f));
    }

    #[test]
    fn craft_word_bits_match_the_command_layout() {
        assert_eq!(craft_word(30, 0, false, 0, false, false), 30);
        assert_eq!(craft_word(0, 0, true, 0, false, false), 1 << 16);
        assert_eq!(craft_word(0, 0, false, 5, false, false), 5 << 17);
        assert_eq!(craft_word(0, 0, false, 0, true, true), (1 << 25) | (1 << 26));
    }
}
