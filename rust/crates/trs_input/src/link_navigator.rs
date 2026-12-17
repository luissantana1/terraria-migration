//! `UILinkPointNavigator` (pristine/Terraria/UI/Gamepad/UILinkPointNavigator.cs 1-596): the gamepad cursor that moves
//! between the link points of the registered pages (plan 71, step 9, sub-step 9c1b). Pages and points come from
//! `ui_link` (9c1a); the page fillers (9c4 to 9c8) register theirs with `register_page`.
//!
//! **No globals.** Vanilla's statics (`Pages`, `Points`, `CurrentPage`, `OldPage`, the cooldowns, `LastInput`, the page
//! cooldowns, `InUse`, `OverridePoint`, the suggestion, `_visited`, `_queue`) are the fields of `UiLinkNavigator`.
//! `Shortcuts` is a typed struct with C#'s field names in snake case and C#'s defaults.
//!
//! **Caller values.** What vanilla reads from `Main`, `PlayerInput` and the local player comes in as a `NavigatorEnv`
//! snapshot taken before each call (each field names its C# read). The `TriggersSet` is the caller's and is passed as
//! `&mut`, because `ConsumeSuggestion` sets `UsedMovementKey` and the later reads of that tick must see it.
//!
//! **Out values.** Writes to the outside world are collected in a `NavigatorOut` the caller passes in and reads after
//! the call, and are not performed here: the mouse override (`PlayerInput.MouseX/Y` and `Main.mouseX/Y`), the
//! `Main.menuFocus` reset, `SetPosition` records (`LinkPointOut`), the sounds (`SoundEngine.PlaySound`), the player
//! flags (`releaseInventory`, `releaseUseTile`, `LockGamepadTileUseButton`), the position caching of `PlayerInput`, and
//! the `DebugVisualizer` lines of `DrawLinks` (`LinkLine`). `GetInstructions` returns its string.
//! `SetPosition` never writes the point: `apply_positions` does, when the caller decides (the producers of 9c4c).
//!
//! **Running pages.** A page's handlers get `&mut UILinkPage`, so a page that runs is taken out of the registry. The
//! handlers reach the navigator through `LinkEnv`: `change_point` and `change_page` queue a request, and the page calls
//! `settle` right after (see `ui_link`), which applies the request with the running page at hand. So a `ChangePoint`
//! from a travel handler is applied before the travel event runs, as in vanilla. Gap: a change requested in the middle
//! of a handler is applied when the page's `settle` runs after that handler (the handler itself sees the old state
//! until then). A nested request for a page that is running further up the stack panics (vanilla would not).
//!
//! Panics: `KeyNotFoundException` and `NullReferenceException` cases of vanilla panic here, with the vanilla name.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use crate::enums::InputMode;
use crate::gamepad_ids_gen::page;
use crate::triggers::{NavigatorContext, TriggersSet};
use crate::ui_link::{LinkEnv, UILinkPage, UILinkPoint};

/// `SoundEngine.PlaySound(12)`, played by `ChangePage` when the page changes.
pub const SOUND_PAGE_CHANGE: i32 = 12;

/// What `NavigatorOut.lines` uses for the colour of a line: `[r, g, b, a]` (the XNA `Color` of `new Color(r, g, b)`
/// has alpha 255).
pub const fn rgb(r: u8, g: u8, b: u8) -> [u8; 4] {
    [r, g, b, 255]
}

/// `GameTime`-free result of `TileEntity` checks in `GoToDefaultPage` (`tileEntity is TEDisplayDoll` and `TEHatRack`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileEntityKind {
    #[default]
    None,
    DisplayDoll,
    HatRack,
    Other,
}

/// The caller's snapshot of the game values the navigator reads (one per call). Each field names the C# read.
#[derive(Clone, Debug, PartialEq)]
pub struct NavigatorEnv {
    /// `Main.gameMenu`.
    pub game_menu: bool,
    /// `Main.playerInventory`.
    pub player_inventory: bool,
    /// `Main.ingameOptionsWindow`.
    pub ingame_options_window: bool,
    /// `Main.inFancyUI`.
    pub in_fancy_ui: bool,
    /// `Main.clothesWindow`.
    pub clothes_window: bool,
    /// `Main.hairWindow`.
    pub hair_window: bool,
    /// `Main.mapFullscreen`.
    pub map_fullscreen: bool,
    /// `Main.CreativeMenu.Enabled`.
    pub creative_menu_enabled: bool,
    /// `NewCraftingUI.Visible`.
    pub new_crafting_ui_visible: bool,
    /// `Main.npcShop != 0`.
    pub npc_shop_open: bool,
    /// `Main.InGuideCraftMenu`.
    pub in_guide_craft_menu: bool,
    /// `Main.InReforgeMenu`.
    pub in_reforge_menu: bool,
    /// `Main.player[myPlayer].chest != -1`.
    pub chest_open: bool,
    /// `Main.LocalPlayer.talkNPC != -1`.
    pub talking_to_npc: bool,
    /// `Main.player[myPlayer].sign != -1`.
    pub sign_open: bool,
    /// `Main.editChest` (`TriggersSet.GetNavigatorDirections`).
    pub edit_chest: bool,
    /// `Main.editSign` (`TriggersSet.GetNavigatorDirections`).
    pub edit_sign: bool,
    /// `Main.LocalPlayer.tileEntityAnchor.GetTileEntity()`, by type.
    pub tile_entity: TileEntityKind,
    /// `Main.InGameUI.IsVisible`.
    pub in_game_ui_visible: bool,
    /// `Main.MenuUI.IsVisible`.
    pub menu_ui_visible: bool,
    /// `Main.MenuUI.CurrentState != null`.
    pub menu_ui_has_state: bool,
    /// `Main.MenuUI.CurrentState.NoGamepadSupport`.
    pub menu_ui_no_gamepad_support: bool,
    /// `Main.menuMode`.
    pub menu_mode: i32,
    /// `Main.UIScale`.
    pub ui_scale: f32,
    /// `Main.screenWidth`.
    pub screen_width: i32,
    /// `Main.screenHeight`.
    pub screen_height: i32,
    /// `Main.GlobalTimeWrappedHourly`.
    pub global_time_wrapped_hourly: f32,
    /// `Main.InvisibleCursorForGamepad`.
    pub invisible_cursor_for_gamepad: bool,
    /// `PlayerInput.UsingGamepad`.
    pub using_gamepad: bool,
    /// `PlayerInput.CurrentInputMode` (`UsingGamepadUI` is `== XBoxGamepadUI`; the `<= 2` test is `(uint)mode <= 2u`).
    pub current_input_mode: InputMode,
    /// `PlayerInput.NavigatorRebindingLock`.
    pub navigator_rebinding_lock: i32,
    /// `PlayerInput.InBuildingMode`.
    pub in_building_mode: bool,
    /// `PlayerInput.SettingsForUI.CurrentCursorMode == CursorMode.Gamepad`.
    pub cursor_mode_gamepad: bool,
    /// `PlayerInput.InvisibleGamepadInMenus`.
    pub invisible_gamepad_in_menus: bool,
    /// `PlayerInput.MouseX` and `MouseY` (the values before the call).
    pub mouse_x: i32,
    pub mouse_y: i32,
    /// `PlayerInput.CurrentProfile.InventoryMoveCD`.
    pub inventory_move_cd: i32,
    /// `PlayerInput.CurrentProfile.UsingDpadMovekeys()`.
    pub using_dpad_movekeys: bool,
    /// `DebugOptions.DrawLinkPoints`.
    pub draw_link_points: bool,
}

impl Default for NavigatorEnv {
    /// A keyboard-mode session with nothing open, the profile's `InventoryMoveCD` of 6 and the mouse at (0, 0).
    fn default() -> Self {
        NavigatorEnv {
            game_menu: false,
            player_inventory: false,
            ingame_options_window: false,
            in_fancy_ui: false,
            clothes_window: false,
            hair_window: false,
            map_fullscreen: false,
            creative_menu_enabled: false,
            new_crafting_ui_visible: false,
            npc_shop_open: false,
            in_guide_craft_menu: false,
            in_reforge_menu: false,
            chest_open: false,
            talking_to_npc: false,
            sign_open: false,
            edit_chest: false,
            edit_sign: false,
            tile_entity: TileEntityKind::None,
            in_game_ui_visible: false,
            menu_ui_visible: false,
            menu_ui_has_state: false,
            menu_ui_no_gamepad_support: false,
            menu_mode: 0,
            ui_scale: 1.0,
            screen_width: 800,
            screen_height: 600,
            global_time_wrapped_hourly: 0.0,
            invisible_cursor_for_gamepad: false,
            using_gamepad: false,
            current_input_mode: InputMode::Keyboard,
            navigator_rebinding_lock: 0,
            in_building_mode: false,
            cursor_mode_gamepad: false,
            invisible_gamepad_in_menus: false,
            mouse_x: 0,
            mouse_y: 0,
            inventory_move_cd: 6,
            using_dpad_movekeys: false,
            draw_link_points: false,
        }
    }
}

impl NavigatorEnv {
    /// `PlayerInput.UsingGamepadUI`: `CurrentInputMode == InputMode.XBoxGamepadUI`.
    pub fn using_gamepad_ui(&self) -> bool {
        self.current_input_mode == InputMode::XBoxGamepadUI
    }

    /// The fields `TriggersSet.GetNavigatorDirections` reads, as the triggers' own context.
    pub fn navigator_context(&self) -> NavigatorContext {
        NavigatorContext {
            game_menu: self.game_menu,
            ingame_options_window: self.ingame_options_window,
            edit_chest: self.edit_chest,
            edit_sign: self.edit_sign,
            player_inventory: self.player_inventory,
            talking_to_npc: self.talking_to_npc,
            using_dpad_movekeys: self.using_dpad_movekeys,
        }
    }
}

/// `UILinkPointNavigator.Shortcuts` (cs 16-81): flags and counters the pages set and the UI reads. Field names are
/// C#'s in snake case; the defaults are C#'s field initialisers (fields without one are 0 or false).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcuts {
    pub npcs_icons_per_column: i32,
    pub npcs_icons_total: i32,
    pub npcs_hovered_banner: i32,
    pub npcs_selected_npc: i32,
    pub npcs_icons_display: bool,
    pub craft_icons_per_row: i32,
    pub craft_icons_per_column: i32,
    pub craft_current_ingredients_count: i32,
    pub craft_current_recipe_big: i32,
    pub craft_current_recipe_small: i32,
    pub new_crafting_ui_material_index: i32,
    pub npcchat_buttons_new: bool,
    pub npcchat_buttons_count: i32,
    pub npcchat_buttons_left: bool,
    pub npcchat_buttons_middle: bool,
    pub npcchat_buttons_right: bool,
    pub npcchat_buttons_right2: bool,
    pub ingameoptions_buttons_left: i32,
    pub ingameoptions_buttons_right: i32,
    pub item_slot_should_highlight_as_selected: bool,
    pub item_slot_should_highlight_as_previously_selected: bool,
    pub options_button_specialfeature: i32,
    pub back_button_command: i32,
    pub back_button_in_use: bool,
    pub back_button_lock: bool,
    pub fancyui_highest_index: i32,
    pub fancyui_special_instructions: i32,
    pub infoacccount: i32,
    pub builderacccount: i32,
    pub buffs_per_column: i32,
    pub buffs_drawn: i32,
    pub inv_move_option_cd: i32,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Shortcuts {
            npcs_icons_per_column: 100,
            npcs_icons_total: 0,
            npcs_hovered_banner: -2,
            npcs_selected_npc: -2,
            npcs_icons_display: false,
            craft_icons_per_row: 100,
            craft_icons_per_column: 100,
            craft_current_ingredients_count: 0,
            craft_current_recipe_big: 0,
            craft_current_recipe_small: 0,
            new_crafting_ui_material_index: 0,
            npcchat_buttons_new: false,
            npcchat_buttons_count: 1,
            npcchat_buttons_left: false,
            npcchat_buttons_middle: false,
            npcchat_buttons_right: false,
            npcchat_buttons_right2: false,
            ingameoptions_buttons_left: 0,
            ingameoptions_buttons_right: 0,
            item_slot_should_highlight_as_selected: false,
            item_slot_should_highlight_as_previously_selected: false,
            options_button_specialfeature: 0,
            back_button_command: 0,
            back_button_in_use: false,
            back_button_lock: false,
            fancyui_highest_index: 1,
            fancyui_special_instructions: 0,
            infoacccount: 0,
            builderacccount: 0,
            buffs_per_column: 0,
            buffs_drawn: 0,
            inv_move_option_cd: 0,
        }
    }
}

/// The `Shortcuts` cell shared by the navigator and the caller's host (plan 71, 9c2): the navigator and the handlers of
/// `links_initializer` read and write the same values, one owner each tick (single-threaded, so `Rc<RefCell<_>>`).
pub type SharedShortcuts = Rc<RefCell<Shortcuts>>;

/// A fresh `SharedShortcuts` with C#'s defaults.
pub fn new_shared_shortcuts() -> SharedShortcuts {
    Rc::new(RefCell::new(Shortcuts::default()))
}

/// A `SetPosition` record: `Points[id].Position = position * UIScale`, not performed here (see `apply_positions`).
#[derive(Clone, Debug, PartialEq)]
pub struct LinkPointOut {
    pub id: i32,
    pub position: (f32, f32),
}

/// One `DebugVisualizer.UI.AddLine` call of `DrawLinks`. A line drawn with one colour has `color_to` equal to it.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkLine {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub color_from: [u8; 4],
    pub color_to: [u8; 4],
}

/// The writes the navigator asks the caller to make, in the order of the calls. See the module comment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NavigatorOut {
    /// `PlayerInput.MouseX/Y` (Update's movement lerp).
    pub mouse: Option<(i32, i32)>,
    /// `Main.mouseX/Y` and `PlayerInput.MouseX/Y` (the main menu's first item) and `Main.menuFocus = -1`.
    pub menu_focus: Option<i32>,
    /// `SetPosition` records, in call order.
    pub positions: Vec<LinkPointOut>,
    /// `SoundEngine.PlaySound` ids, in call order.
    pub sounds: Vec<i32>,
    /// `Main.LocalPlayer.releaseInventory = false` (vanilla's Steam Deck condition is always true here: no Steam).
    pub clear_release_inventory: bool,
    /// `Main.LocalPlayer.releaseUseTile = false`.
    pub clear_release_use_tile: bool,
    /// `PlayerInput.LockGamepadTileUseButton = true`.
    pub lock_gamepad_tile_use: bool,
    /// `Some(true)` for `NavigatorCachePosition()`, `Some(false)` for `NavigatorUnCachePosition()`.
    pub cache_position: Option<bool>,
    /// The `DrawLinks` lines (only with `DebugOptions.DrawLinkPoints`).
    pub lines: Vec<LinkLine>,
}

/// A request a page made through `LinkEnv`, applied by `settle`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pending {
    Point(i32),
    Page(i32),
}

/// The per-call context the navigator functions share: the snapshot, the host and the out values.
pub struct NavCx<'a> {
    pub env: &'a NavigatorEnv,
    pub host: &'a mut dyn Any,
    pub out: &'a mut NavigatorOut,
}

impl<'a> NavCx<'a> {
    pub fn new(env: &'a NavigatorEnv, host: &'a mut dyn Any, out: &'a mut NavigatorOut) -> Self {
        NavCx { env, host, out }
    }
}

/// The `LinkEnv` a page's handlers get while a navigator call runs: requests are queued, the host is the caller's.
struct NavView<'n, 'c, 'a> {
    nav: &'n mut UiLinkNavigator,
    cx: &'c mut NavCx<'a>,
}

impl LinkEnv for NavView<'_, '_, '_> {
    fn change_point(&mut self, point_id: i32) {
        self.nav.pending.push_back(Pending::Point(point_id));
    }

    fn change_page(&mut self, page_id: i32) {
        self.nav.pending.push_back(Pending::Page(page_id));
    }

    fn host(&mut self) -> &mut dyn Any {
        &mut *self.cx.host
    }

    fn settle(&mut self, page: &mut UILinkPage) {
        self.nav.drain_pending(&mut *self.cx, Some(page));
    }
}

/// `UILinkPointNavigator` (cs 1-596) as an explicit struct.
pub struct UiLinkNavigator {
    /// `Pages`: the registered pages by ID (a running page is not here; see the module comment).
    pages: HashMap<i32, UILinkPage>,
    /// `Points`: point key to the ID of its page. The point itself lives in its page's `LinkMap`.
    points: HashMap<i32, i32>,
    pub shortcuts: SharedShortcuts,
    /// `CurrentPage` (1000 at start) and `OldPage` (1000 at start).
    pub current_page: i32,
    pub old_page: i32,
    /// `OverridePoint` (-1 at start).
    pub override_point: i32,
    /// `InUse`.
    pub in_use: bool,
    x_cooldown: i32,
    y_cooldown: i32,
    last_input: (f32, f32),
    page_left_cd: i32,
    page_right_cd: i32,
    suggested_point: Option<i32>,
    pre_suggestion_point: Option<i32>,
    pending: VecDeque<Pending>,
}

impl Default for UiLinkNavigator {
    fn default() -> Self {
        Self::new()
    }
}

impl UiLinkNavigator {
    /// The static initial values of vanilla: pages 1000, nothing override, no cooldowns, no input.
    pub fn new() -> Self {
        UiLinkNavigator {
            pages: HashMap::new(),
            points: HashMap::new(),
            shortcuts: new_shared_shortcuts(),
            current_page: page::MAIN_MENU,
            old_page: page::MAIN_MENU,
            override_point: -1,
            in_use: false,
            x_cooldown: 0,
            y_cooldown: 0,
            last_input: (0.0, 0.0),
            page_left_cd: 0,
            page_right_cd: 0,
            suggested_point: None,
            pre_suggestion_point: None,
            pending: VecDeque::new(),
        }
    }

    /// `XCooldown`, `YCooldown`, `PageLeftCD`, `PageRightCD` and `LastInput` (read for tests and the probe).
    pub fn x_cooldown(&self) -> i32 {
        self.x_cooldown
    }
    pub fn y_cooldown(&self) -> i32 {
        self.y_cooldown
    }
    pub fn page_left_cooldown(&self) -> i32 {
        self.page_left_cd
    }
    pub fn page_right_cooldown(&self) -> i32 {
        self.page_right_cd
    }
    pub fn last_input(&self) -> (f32, f32) {
        self.last_input
    }

    /// `Pages[id]` (None while the page runs or when it is not registered).
    pub fn page(&self, id: i32) -> Option<&UILinkPage> {
        self.pages.get(&id)
    }

    /// `Pages[id]`, mutable (for the setup of a page between calls).
    pub fn page_mut(&mut self, id: i32) -> Option<&mut UILinkPage> {
        self.pages.get_mut(&id)
    }

    /// `Points[key]` (None while its page runs or when it is not registered).
    pub fn point(&self, key: i32) -> Option<&UILinkPoint> {
        self.points.get(&key).and_then(|pid| self.pages.get(pid)).and_then(|p| p.link_map.get(key))
    }

    /// `Points[key].Page`.
    pub fn point_page(&self, key: i32) -> Option<i32> {
        self.points.get(&key).copied()
    }

    /// `CurrentPoint` (`Pages[CurrentPage].CurrentPoint`). Panics like `Pages[CurrentPage]` when that page is missing.
    pub fn current_point(&self) -> i32 {
        self.pages
            .get(&self.current_page)
            .unwrap_or_else(|| panic!("KeyNotFoundException: Pages[{}]", self.current_page))
            .current_point
    }

    /// `RegisterPage(page, ID, automatedDefault)`: the default point is the first key when `automated_default`; every
    /// point gets the page ID and is added to `Points` (a duplicate key panics, as `Dictionary.Add` does).
    pub fn register_page(&mut self, mut page: UILinkPage, id: i32, automated_default: bool) {
        if automated_default {
            page.default_point = page
                .link_map
                .iter()
                .next()
                .expect("InvalidOperationException: Sequence contains no elements")
                .0;
        }
        page.current_point = page.default_point;
        page.id = id;
        assert!(!self.pages.contains_key(&id), "ArgumentException: Pages.Add duplicate key {id}");
        for (key, _) in page.link_map.iter() {
            assert!(!self.points.contains_key(&key), "ArgumentException: Points.Add duplicate key {key}");
        }
        for (key, point) in page.link_map.iter_mut() {
            point.set_page(id);
            self.points.insert(key, id);
        }
        self.pages.insert(id, page);
    }

    /// `Available` (cs 115-125): false while an inventory, an options window, a talk, a sign, the map, the clothes window
    /// or the menu UI is open, then `Main.InGameUI.IsVisible`.
    pub fn available(&self, env: &NavigatorEnv) -> bool {
        if !env.player_inventory
            && !env.ingame_options_window
            && !env.talking_to_npc
            && !env.sign_open
            && !env.map_fullscreen
            && !env.clothes_window
            && !env.menu_ui_visible
        {
            return env.in_game_ui_visible;
        }
        true
    }

    /// `SuggestUsage(PointID)` (cs 127-133): remembered for the next `Update` when the point exists.
    pub fn suggest_usage(&mut self, point_id: i32) {
        if self.points.contains_key(&point_id) {
            self.suggested_point = Some(point_id);
        }
    }

    /// `ClearSuggestion()`.
    pub fn clear_suggestion(&mut self) {
        self.suggested_point = None;
    }

    /// `GoToDefaultPage(specialFlag)` (cs 153-220): the page for what is open. Sets `CurrentPage` only.
    pub fn go_to_default_page(&mut self, env: &NavigatorEnv, special_flag: i32) {
        self.current_page = if env.menu_ui_visible {
            page::FANCY_UI
        } else if env.in_game_ui_visible || special_flag == 1 {
            page::FANCY_UI
        } else if env.game_menu {
            page::MAIN_MENU
        } else if env.ingame_options_window {
            page::INGAME_OPTIONS_LEFT
        } else if env.creative_menu_enabled {
            page::CREATIVE_MENU
        } else if env.new_crafting_ui_visible {
            page::NEW_CRAFTING
        } else if env.hair_window {
            page::HAIR_CUSTOMIZATION_COLOR
        } else if env.clothes_window {
            page::CLOTH_CUSTOMIZATION_COLOR
        } else if env.npc_shop_open {
            page::NPC_SHOP
        } else if env.in_guide_craft_menu {
            page::INVENTORY
        } else if env.in_reforge_menu {
            page::INVENTORY
        } else if env.chest_open {
            page::CHEST
        } else if env.tile_entity == TileEntityKind::DisplayDoll {
            page::DISPLAY_DOLL
        } else if env.tile_entity == TileEntityKind::HatRack {
            page::HAT_RACK
        } else if env.talking_to_npc || env.sign_open {
            page::NPC_CHAT
        } else {
            page::INVENTORY
        };
    }

    /// `ConsumeSuggestion()` (cs 135-146).
    fn consume_suggestion(&mut self, cx: &mut NavCx, triggers: &mut TriggersSet) {
        if let Some(value) = self.suggested_point.take() {
            self.current_page = self.points[&value];
            self.override_point = value;
            self.process_changes_on(cx, None);
            triggers.used_movement_key = true;
        }
    }

    /// `Update()` (cs 222-423): one tick of the navigator. Reads the triggers' directions
    /// and hotbar keys, moves the cursor, swaps pages and writes the out values.
    pub fn update(&mut self, cx: &mut NavCx, triggers: &mut TriggersSet) {
        let env = cx.env;
        let in_use = self.in_use;
        self.in_use = false;
        let mut flag = true;
        if flag && (env.current_input_mode as i32) <= 2 && !env.game_menu {
            flag = false;
        }
        if flag && env.navigator_rebinding_lock > 0 {
            flag = false;
        }
        if flag && !env.game_menu && !env.using_gamepad_ui() {
            flag = false;
        }
        if flag && !env.game_menu && env.in_building_mode {
            flag = false;
        }
        if flag && !env.game_menu && !self.available(env) {
            flag = false;
        }
        if flag && env.game_menu && env.menu_ui_visible && env.menu_ui_has_state && env.menu_ui_no_gamepad_support {
            flag = false;
        }

        // `value` of the C# (the page fetched before anything changes; null when missing).
        let value_id: Option<i32> = if self.pages.contains_key(&self.current_page) { Some(self.current_page) } else { None };
        let mut flag2 = false;
        match value_id {
            None => flag2 = true,
            Some(id) => {
                if !self.call_page(id, cx, None, |p, e| p.is_valid(e)) {
                    flag2 = true;
                }
            }
        }
        if flag2 {
            self.go_to_default_page(env, 0);
            self.process_changes_on(cx, None);
            flag = false;
        }
        if in_use != flag {
            if !flag {
                let id = value_id.expect("NullReferenceException: Pages[CurrentPage] is missing (Update, Leave)");
                self.call_page(id, cx, None, |p, e| p.leave(e));
                self.go_to_default_page(env, 0);
                self.process_changes_on(cx, None);
            } else {
                self.go_to_default_page(env, 0);
                self.process_changes_on(cx, None);
                self.consume_suggestion(cx, triggers);
                let id = value_id.expect("NullReferenceException: Pages[CurrentPage] is missing (Update, Enter)");
                self.call_page(id, cx, None, |p, e| p.enter(e));
            }
            if flag {
                // `!SteamDeckIsUsed || PreventCursorModeSwappingToGamepad`: no Steam, so SteamDeckIsUsed is false.
                cx.out.clear_release_inventory = true;
                cx.out.clear_release_use_tile = true;
                cx.out.lock_gamepad_tile_use = true;
            }
            if !env.game_menu {
                cx.out.cache_position = Some(flag);
            }
        }
        self.clear_suggestion();
        if !flag {
            return;
        }
        self.in_use = true;
        self.override_point = -1;
        if self.page_left_cd > 0 {
            self.page_left_cd -= 1;
        }
        if self.page_right_cd > 0 {
            self.page_right_cd -= 1;
        }
        let dirs = triggers.navigator_directions(&env.navigator_context());
        let num = triggers.hotbar_minus() && !triggers.hotbar_plus();
        let mut flag3 = triggers.hotbar_plus() && !triggers.hotbar_minus();
        if !num {
            self.page_left_cd = 0;
        }
        if !flag3 {
            self.page_right_cd = 0;
        }
        let num2 = num && self.page_left_cd == 0;
        flag3 = flag3 && self.page_right_cd == 0;
        if self.last_input.0 != dirs.0 {
            self.x_cooldown = 0;
        }
        if self.last_input.1 != dirs.1 {
            self.y_cooldown = 0;
        }
        if self.x_cooldown > 0 {
            self.x_cooldown -= 1;
        }
        if self.y_cooldown > 0 {
            self.y_cooldown -= 1;
        }
        self.last_input = dirs;
        if num2 {
            self.page_left_cd = 16;
        }
        if flag3 {
            self.page_right_cd = 16;
        }
        self.on_current(cx, |p, e| p.update(e));
        let mut num3 = 10;
        if !env.game_menu
            && env.player_inventory
            && !env.ingame_options_window
            && !env.in_fancy_ui
            && matches!(self.current_page, page::INVENTORY | page::COINS | page::AMMO | page::CHEST | page::DISPLAY_DOLL | page::HAT_RACK)
        {
            num3 = env.inventory_move_cd;
        }
        if dirs.0 == -1.0 && self.x_cooldown == 0 {
            self.x_cooldown = num3;
            self.on_current(cx, |p, e| p.travel_left(e));
        }
        if dirs.0 == 1.0 && self.x_cooldown == 0 {
            self.x_cooldown = num3;
            self.on_current(cx, |p, e| p.travel_right(e));
        }
        if dirs.1 == -1.0 && self.y_cooldown == 0 {
            self.y_cooldown = num3;
            self.on_current(cx, |p, e| p.travel_up(e));
        }
        if dirs.1 == 1.0 && self.y_cooldown == 0 {
            self.y_cooldown = num3;
            self.on_current(cx, |p, e| p.travel_down(e));
        }
        let max = self.x_cooldown.max(self.y_cooldown);
        self.x_cooldown = max;
        self.y_cooldown = max;
        if num2 {
            self.on_current(cx, |p, e| p.swap_page_left(e));
        }
        if flag3 {
            self.on_current(cx, |p, e| p.swap_page_right(e));
        }
        if triggers.used_movement_key {
            let position = self
                .point(self.current_point())
                .unwrap_or_else(|| panic!("KeyNotFoundException: Points[CurrentPoint]"))
                .position;
            let mouse = (env.mouse_x as f32, env.mouse_y as f32);
            let amount = if env.invisible_gamepad_in_menus { 1.0f32 } else { 0.3f32 };
            let mut v = lerp(mouse, position, amount);
            if env.game_menu {
                if (v.0 - position.0).abs() <= 5.0 {
                    v.0 = position.0;
                }
                if (v.1 - position.1).abs() <= 5.0 {
                    v.1 = position.1;
                }
            }
            cx.out.mouse = Some((v.0 as i32, v.1 as i32));
        }
        self.reset_flags_end();
        if env.draw_link_points {
            let lines = self.draw_links(env.ui_scale);
            cx.out.lines.extend(lines);
        }
    }

    /// `ResetFlagsEnd()`.
    pub fn reset_flags_end(&mut self) {
        let mut sc = self.shortcuts.borrow_mut();
        sc.options_button_specialfeature = 0;
        sc.back_button_lock = false;
        sc.back_button_command = 0;
    }

    /// `GetInstructions()` (cs 432-452): the text of the current page, of the point (when the cursor moves, or a
    /// suggestion is pending) and the late text. A pending suggestion is shown on its own page, then restored.
    pub fn get_instructions(&mut self, cx: &mut NavCx, triggers: &TriggersSet) -> String {
        let env = cx.env;
        let cur_point_key = self.current_point();
        if !self.points.contains_key(&cur_point_key) {
            panic!("KeyNotFoundException: Points[{cur_point_key}]");
        }
        let mut target_page = self.current_page;
        let mut point_key = cur_point_key;
        let suggested = self.suggested_point;
        if let Some(s) = suggested {
            self.swap_to_suggestion();
            point_key = s;
            target_page = self.points[&s];
            self.current_page = target_page;
            self.page_mut(target_page).expect("KeyNotFoundException: Pages[point page]").current_point = s;
        }
        let include_point = (env.cursor_mode_gamepad && triggers.used_movement_key && self.in_use) || suggested.is_some();
        let text = self.call_page(target_page, cx, None, |p, e| {
            let mut text = p.special_interactions(e);
            if include_point {
                let pt = p
                    .link_map
                    .get_mut(point_key)
                    .unwrap_or_else(|| panic!("KeyNotFoundException: LinkMap[{point_key}]"));
                text.push_str(&pt.special_interactions(e));
            }
            text.push_str(&p.special_interactions_late(e));
            text
        });
        self.consume_suggestion_swap();
        text
    }

    /// `SwapToSuggestion()`: remembers the current point.
    pub fn swap_to_suggestion(&mut self) {
        self.pre_suggestion_point = Some(self.current_point());
    }

    /// `ConsumeSuggestionSwap()`: restores the remembered point and its page.
    pub fn consume_suggestion_swap(&mut self) {
        if let Some(value) = self.pre_suggestion_point.take() {
            self.current_page = self.points[&value];
            self.page_mut(self.current_page).expect("KeyNotFoundException: Pages[point page]").current_point = value;
        }
    }

    /// `ForceMovementCooldown(time)`: the last input becomes the current directions; both cooldowns are `time`.
    pub fn force_movement_cooldown(&mut self, triggers: &TriggersSet, env: &NavigatorEnv, time: i32) {
        self.last_input = triggers.navigator_directions(&env.navigator_context());
        self.x_cooldown = time;
        self.y_cooldown = time;
    }

    /// `SetPosition(ID, Position)` (cs 477-480): records `Position * UIScale` in `out`. The point is not written.
    pub fn set_position(&self, out: &mut NavigatorOut, id: i32, position: (f32, f32), ui_scale: f32) {
        assert!(self.points.contains_key(&id), "KeyNotFoundException: Points[{id}]");
        out.positions.push(LinkPointOut { id, position: (position.0 * ui_scale, position.1 * ui_scale) });
    }

    /// Writes recorded positions to their points (the caller's decision, after `set_position`).
    pub fn apply_positions(&mut self, positions: &[LinkPointOut]) {
        for rec in positions {
            if let Some(&pid) = self.points.get(&rec.id) {
                if let Some(p) = self.pages.get_mut(&pid) {
                    if let Some(point) = p.link_map.get_mut(rec.id) {
                        point.position = rec.position;
                    }
                }
            }
        }
    }

    /// `GetPosition(ID)` (cs 482-497): the point's position divided by UIScale. IDs 180-184 and 185-189 fall back to
    /// the points 100-104 and 110-114 when the point's position is zero, and divide by UIScale a second time (the
    /// recursion returns a value that is divided again), as vanilla does.
    pub fn get_position(&self, id: i32, ui_scale: f32) -> (f32, f32) {
        let mut v = self.point(id).map(|p| p.position).unwrap_or((0.0, 0.0));
        if v == (0.0, 0.0) {
            if (180..=184).contains(&id) {
                v = self.get_position(id - 180 + 100, ui_scale);
            } else if (185..=189).contains(&id) {
                v = self.get_position(id - 185 + 110, ui_scale);
            }
        }
        (v.0 / ui_scale, v.1 / ui_scale)
    }

    /// `ChangePage(PageID)` (cs 515-523), called by the caller (not by a page handler).
    pub fn change_page(&mut self, cx: &mut NavCx, page_id: i32) {
        self.change_page_on(page_id, cx, None);
    }

    /// `ChangePoint(PointID)` (cs 525-533), called by the caller (not by a page handler).
    pub fn change_point(&mut self, cx: &mut NavCx, point_id: i32) {
        self.change_point_on(point_id, cx, None);
    }

    /// One page of a probe run's loop (probe run C4, `UiLinkProbe.cs` RunPages): `if (Pages[id].IsValid()) Pages[id].Update()`.
    /// The probe calls the page directly, as vanilla does, so a `ChangePoint` from a handler runs `ProcessChanges` on the
    /// navigator (the page switch, Leave, Enter, the override). The call goes through the navigator's view for that reason.
    pub fn probe_valid_and_update(&mut self, cx: &mut NavCx, id: i32) {
        if self.call_page(id, cx, None, |p, e| p.is_valid(e)) {
            self.call_page(id, cx, None, |p, e| p.update(e));
        }
    }

    /// `ProcessChanges()` (cs 535-556), called by the caller.
    pub fn process_changes(&mut self, cx: &mut NavCx) {
        self.process_changes_on(cx, None);
    }

    fn change_point_on(&mut self, point_id: i32, cx: &mut NavCx, running: Option<&mut UILinkPage>) {
        if let Some(&pid) = self.points.get(&point_id) {
            self.current_page = pid;
            self.override_point = point_id;
            self.process_changes_on(cx, running);
        }
    }

    fn change_page_on(&mut self, page_id: i32, cx: &mut NavCx, mut running: Option<&mut UILinkPage>) {
        if self.has_page(page_id, running.as_deref()) && self.call_page(page_id, cx, running.as_deref_mut(), |p, e| p.can_enter(e)) {
            cx.out.sounds.push(SOUND_PAGE_CHANGE);
            self.current_page = page_id;
            self.process_changes_on(cx, running);
        }
    }

    /// `ProcessChanges()`. `running` is the page whose handler called in (out of the registry), if any.
    fn process_changes_on(&mut self, cx: &mut NavCx, mut running: Option<&mut UILinkPage>) {
        let mut value_id = self.old_page;
        if self.old_page != self.current_page {
            let old = self.old_page;
            self.call_page(old, cx, running.as_deref_mut(), |p, e| p.leave(e));
            let target = self.current_page;
            if !self.has_page(target, running.as_deref()) {
                self.go_to_default_page(cx.env, 0);
                self.process_changes_on(cx, running.as_deref_mut());
                self.override_point = -1;
                panic!("NullReferenceException: Pages[CurrentPage] is missing (ProcessChanges reads CurrentPoint)");
            }
            self.call_page(target, cx, running.as_deref_mut(), |p, e| {
                p.current_point = p.default_point;
                p.enter(e);
                p.update(e);
            });
            self.old_page = self.current_page;
            value_id = target;
        }
        if self.override_point != -1 {
            let ov = self.override_point;
            self.call_page(value_id, cx, running.as_deref_mut(), |p, _| {
                if p.link_map.contains_key(ov) {
                    p.current_point = ov;
                }
            });
        }
    }

    /// `DrawLinks()` (cs 558-575) and `DrawLink` (cs 577-595), returned as records. Visits each point once, breadth
    /// first from `CurrentPoint`.
    pub fn draw_links(&self, ui_scale: f32) -> Vec<LinkLine> {
        let mut lines = Vec::new();
        let cur = self.current_point();
        if self.point(cur).is_none() {
            return lines;
        }
        let mut visited: HashSet<i32> = HashSet::new();
        visited.insert(cur);
        let mut queue: VecDeque<i32> = VecDeque::new();
        queue.push_back(cur);
        let colour_up = (rgb(120, 0, 20), rgb(255, 0, 255));
        let colour_down = (rgb(0, 0, 255), rgb(0, 255, 255));
        let colour_left = (rgb(0, 100, 0), rgb(50, 205, 50));
        let colour_right = (rgb(100, 100, 0), rgb(255, 215, 0));
        while let Some(key) = queue.pop_front() {
            let (src_pos, up, down, left, right) = {
                let p = self.point(key).expect("KeyNotFoundException: Points[key]");
                (p.position, p.up, p.down, p.left, p.right)
            };
            self.draw_link(src_pos, up, (0.0, -1.0), colour_up, ui_scale, &mut visited, &mut queue, &mut lines);
            self.draw_link(src_pos, down, (0.0, 1.0), colour_down, ui_scale, &mut visited, &mut queue, &mut lines);
            self.draw_link(src_pos, left, (-1.0, 0.0), colour_left, ui_scale, &mut visited, &mut queue, &mut lines);
            self.draw_link(src_pos, right, (1.0, 0.0), colour_right, ui_scale, &mut visited, &mut queue, &mut lines);
        }
        lines
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_link(
        &self,
        src_pos: (f32, f32),
        target: i32,
        dir: (f32, f32),
        colours: ([u8; 4], [u8; 4]),
        ui_scale: f32,
        visited: &mut HashSet<i32>,
        queue: &mut VecDeque<i32>,
        lines: &mut Vec<LinkLine>,
    ) {
        let (colour_start, colour_end) = colours;
        let tgt_pos = match self.point(target) {
            Some(p) if p.position != (0.0, 0.0) => p.position,
            _ => return,
        };
        if visited.insert(target) {
            queue.push_back(target);
        }
        let v = rotated_by(dir, std::f64::consts::FRAC_PI_2);
        let mut v2 = (src_pos.0 / ui_scale + v.0 * 2.0, src_pos.1 / ui_scale + v.1 * 2.0);
        let mut v3 = (tgt_pos.0 / ui_scale + v.0 * 2.0, tgt_pos.1 / ui_scale + v.1 * 2.0);
        if (v3.0 - v2.0) * dir.0 + (v3.1 - v2.1) * dir.1 < 0.0 {
            let a = v2;
            v2 = (v2.0 + (v.0 + dir.0 * 2.0) * 2.0 * 2.0, v2.1 + (v.1 + dir.1 * 2.0) * 2.0 * 2.0);
            lines.push(LinkLine { from: a, to: v2, color_from: colour_start, color_to: colour_start });
            let b = v3;
            v3 = (v3.0 + (v.0 - dir.0 * 2.0) * 2.0 * 2.0, v3.1 + (v.1 - dir.1 * 2.0) * 2.0 * 2.0);
            lines.push(LinkLine { from: b, to: v3, color_from: colour_end, color_to: colour_end });
        }
        lines.push(LinkLine { from: v2, to: v3, color_from: colour_start, color_to: colour_end });
    }

    fn has_page(&self, id: i32, running: Option<&UILinkPage>) -> bool {
        self.pages.contains_key(&id) || running.is_some_and(|p| p.id == id)
    }

    /// Runs `f` on page `id` with the navigator's view as its `LinkEnv`. The page is taken out of the registry for the
    /// call when it is not the running page, and put back after.
    fn call_page<R>(
        &mut self,
        id: i32,
        cx: &mut NavCx,
        running: Option<&mut UILinkPage>,
        f: impl FnOnce(&mut UILinkPage, &mut dyn LinkEnv) -> R,
    ) -> R {
        if matches!(running.as_deref(), Some(p) if p.id == id) {
            let p = running.expect("checked above");
            return self.run_on(p, cx, f);
        }
        let mut page = self
            .pages
            .remove(&id)
            .unwrap_or_else(|| panic!("KeyNotFoundException: Pages[{id}]"));
        let r = self.run_on(&mut page, cx, f);
        self.pages.insert(id, page);
        r
    }

    fn run_on<R>(&mut self, page: &mut UILinkPage, cx: &mut NavCx, f: impl FnOnce(&mut UILinkPage, &mut dyn LinkEnv) -> R) -> R {
        let mut view = NavView { nav: self, cx };
        let r = f(page, &mut view);
        view.nav.drain_pending(&mut *view.cx, Some(page));
        r
    }

    /// `Update`'s page call on `CurrentPage`, read when the call is made.
    fn on_current<R>(&mut self, cx: &mut NavCx, f: impl FnOnce(&mut UILinkPage, &mut dyn LinkEnv) -> R) -> R {
        let id = self.current_page;
        self.call_page(id, cx, None, f)
    }

    fn drain_pending(&mut self, cx: &mut NavCx, mut running: Option<&mut UILinkPage>) {
        while let Some(req) = self.pending.pop_front() {
            match req {
                Pending::Point(id) => self.change_point_on(id, cx, running.as_deref_mut()),
                Pending::Page(id) => self.change_page_on(id, cx, running.as_deref_mut()),
            }
        }
    }
}

/// MonoGame's `Vector2.Lerp`: `a + (b - a) * amount`, per component in single precision.
fn lerp(a: (f32, f32), b: (f32, f32), amount: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * amount, a.1 + (b.1 - a.1) * amount)
}

/// MonoGame's `Vector2.RotatedBy(radians)` about the origin: the products in double, the result in single.
fn rotated_by(v: (f32, f32), radians: f64) -> (f32, f32) {
    let cos = radians.cos();
    let sin = radians.sin();
    let x = v.0 as f64;
    let y = v.1 as f64;
    ((x * cos - y * sin) as f32, (x * sin + y * cos) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::triggers::TriggersSet;

    fn point_page(id: i32, pos: (f32, f32)) -> UILinkPage {
        let mut page = UILinkPage::with_id(0);
        page.link_map.add(id, UILinkPoint::new(id, true, -3, -4, -1, -2));
        page.link_map.get_mut(id).unwrap().position = pos;
        page
    }

    #[test]
    fn shortcuts_defaults_are_vanillas_initialisers() {
        let s = Shortcuts::default();
        assert_eq!(s.npcs_icons_per_column, 100);
        assert_eq!(s.npcs_hovered_banner, -2);
        assert_eq!(s.npcs_selected_npc, -2);
        assert_eq!(s.craft_icons_per_row, 100);
        assert_eq!(s.npcchat_buttons_count, 1);
        assert_eq!(s.fancyui_highest_index, 1);
        assert_eq!(s.inv_move_option_cd, 0);
        assert!(!s.back_button_lock);
    }

    #[test]
    fn available_follows_the_open_windows() {
        let nav = UiLinkNavigator::new();
        let mut env = NavigatorEnv::default();
        assert!(!nav.available(&env), "nothing open and the in-game UI hidden");
        env.in_game_ui_visible = true;
        assert!(nav.available(&env));
        env.player_inventory = true;
        env.in_game_ui_visible = false;
        assert!(nav.available(&env), "an open inventory counts as available");
    }

    #[test]
    fn go_to_default_page_maps_what_is_open() {
        let mut nav = UiLinkNavigator::new();
        let mut env = NavigatorEnv { game_menu: true, ..Default::default() };
        nav.go_to_default_page(&env, 0);
        assert_eq!(nav.current_page, 1000);
        env.game_menu = false;
        env.chest_open = true;
        nav.go_to_default_page(&env, 0);
        assert_eq!(nav.current_page, 4);
        env.chest_open = false;
        env.tile_entity = TileEntityKind::HatRack;
        nav.go_to_default_page(&env, 0);
        assert_eq!(nav.current_page, 21);
        env.tile_entity = TileEntityKind::None;
        env.sign_open = true;
        nav.go_to_default_page(&env, 0);
        assert_eq!(nav.current_page, 1003);
        env.sign_open = false;
        nav.go_to_default_page(&env, 0);
        assert_eq!(nav.current_page, 0);
        env.in_game_ui_visible = true;
        nav.go_to_default_page(&env, 0);
        assert_eq!(nav.current_page, 1004, "InGameUI.IsVisible wins over everything below it");
    }

    #[test]
    fn set_position_records_and_does_not_write() {
        let mut nav = UiLinkNavigator::new();
        nav.register_page(point_page(100, (50.0, 20.0)), 1000, true);
        let mut out = NavigatorOut::default();
        nav.set_position(&mut out, 100, (10.0, 10.0), 2.0);
        assert_eq!(out.positions, vec![LinkPointOut { id: 100, position: (20.0, 20.0) }]);
        assert_eq!(nav.point(100).unwrap().position, (50.0, 20.0), "the point is written only by apply_positions");
        nav.apply_positions(&out.positions);
        assert_eq!(nav.point(100).unwrap().position, (20.0, 20.0));
    }

    #[test]
    fn get_position_divides_and_falls_back_twice() {
        let mut nav = UiLinkNavigator::new();
        nav.register_page(point_page(100, (50.0, 20.0)), 1000, true);
        assert_eq!(nav.get_position(100, 2.0), (25.0, 10.0));
        // 180 is not a point: zero, so it takes 100's position and divides by the scale a second time.
        assert_eq!(nav.get_position(180, 2.0), (12.5, 5.0));
        // 190 has no fallback.
        assert_eq!(nav.get_position(190, 2.0), (0.0, 0.0));
    }

    #[test]
    #[should_panic(expected = "duplicate key")]
    fn register_page_rejects_a_duplicate_point() {
        let mut nav = UiLinkNavigator::new();
        nav.register_page(point_page(100, (0.0, 0.0)), 1000, true);
        nav.register_page(point_page(100, (0.0, 0.0)), 1001, true);
    }

    #[test]
    fn force_cooldown_sets_both_and_remembers_the_input() {
        let mut nav = UiLinkNavigator::new();
        let mut triggers = TriggersSet::new();
        triggers.setup_keys();
        triggers.set_right(true);
        let env = NavigatorEnv { game_menu: true, ..Default::default() };
        nav.force_movement_cooldown(&triggers, &env, 7);
        assert_eq!((nav.x_cooldown(), nav.y_cooldown()), (7, 7));
        assert_eq!(nav.last_input(), (1.0, 0.0));
    }

    #[test]
    fn shortcut_flags_reset_at_the_end() {
        let mut nav = UiLinkNavigator::new();
        {
            let mut sc = nav.shortcuts.borrow_mut();
            sc.back_button_lock = true;
            sc.back_button_command = 5;
            sc.options_button_specialfeature = 3;
        }
        nav.reset_flags_end();
        let sc = nav.shortcuts.borrow();
        assert!(!sc.back_button_lock);
        assert_eq!(sc.back_button_command, 0);
        assert_eq!(sc.options_button_specialfeature, 0);
    }
}
