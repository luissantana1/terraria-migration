//! The creative powers menu (plan 70, 8g8a): `GameContent/UI/States/UICreativePowersMenu.cs` (605). Part 1 (8g8a1, lines 1-300 and the
//! click logic of 301-431): the element build (`InitializePage`, the four power strips, the category, sub-category and power buttons),
//! the category tooltips, the strip hover and the category clicks. Part 2 (8g8a2, 301-605): the order of the open elements
//! (`RefreshElementsOrder`), the draw (the teammate notification) and the per-frame update.
//!
//! Pattern A for the layout: the container, the four strips and the sub-category sliders are elements of the port's tree
//! (`tree.rs`), and each strip is a `PowerStripUIElement` (`creative_powers_helper.rs`). The buttons are `GroupOptionButton`s
//! (`group_option.rs`) with their icon child. The infinite items window is an element with its layout here; its content is built by
//! `creative_infinite::build` (8g8b) and its sacrifice page by 8g8c.
//!
//! Caller inputs ([`MenuInput`], none is read from the game): the power buttons, sliders and option buttons that the powers add
//! (`CreativePowers.cs`, not ported here: their icon, kind, unlock and permission state, current value, the value a click sends and the
//! slider value), the `ShouldPowersBeElaborated` setting, and `AnyNewUnlocksFromTeammates`.
//!
//! Client-kept state ([`MenuState`]): the four current options (vanilla's `MenuTree.CurrentOption`, kept across openings) and the
//! strip hover (`_hovered`). The buttons' own current option starts at 0 on every build, as vanilla's `CreateCategoryButton(..., 0)`
//! does, while the tree keeps its value: a vanilla quirk kept on purpose (the buttons show "closed" until they are clicked).
//!
//! Out events ([`CreativeMenuOut`]): `SetPower { power_id, value }` for a power button's click (decision 129: the command kind is a
//! later part), `MouseText` for the category tooltips (keys, joined by the caller), `MouseInterface` while the strips are hovered
//! (`Main.LocalPlayer.mouseInterface`), `DismissTeammateUnlocks`, `InfinitePage` (the window's page), `SacrificeWhatYouCan` and
//! `StopPlayingAnimation` (the two forwards of 301-304, handled in 8g8c).
//!
//! Gaps: the gamepad link points and `GamepadMoveToSearchButtonHack` (decision 127: step 9); the power buttons' own tooltips (their
//! `ProvidePowerButtons` lives in `CreativePowers.cs`); the strip order is the one of vanilla's `Create*PowerStrip` calls, which the
//! caller must list in the same order.

use crate::creative_powers_helper::{
    apply_unlock, button_node, category_button, icon_node, new_power_strip, simple_button, slider_node, strip_colours, toggle_button,
    PowerButtonKind, PowerValue, StripNodes, UnlockState, COMMON_SELECTED,
};
use crate::bestiary_options::Rgba;
use crate::draw::Assets;
use crate::group_option::{GroupOptionButton, GroupOptionDraw};
use crate::style::{Rect, StyleDimension as SD};
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};

/// `SoundEngine.PlaySound(12)`: the group button's hover sound.
pub const SOUND_UI_HOVER: u32 = 12;

/// The category options (`CreativePowersHelper.CreativePowerIconLocations` and the menu's `CreateCategoryButton` values).
pub const OPT_ITEMS: i32 = 1;
pub const OPT_RESEARCH: i32 = 2;
pub const OPT_TIME: i32 = 3;
pub const OPT_WEATHER: i32 = 4;
pub const OPT_DIFFICULTY: i32 = 5;
pub const OPT_PERSONAL: i32 = 6;

/// `INITIAL_LEFT_PIXELS` (the main strip's left) and `LEFT_PIXELS_PER_STRIP_DEPTH` (60).
pub const INITIAL_LEFT: f32 = 20.0;
pub const LEFT_PER_DEPTH: f32 = 60.0;
/// The container's top (`num = 270`) and its bottom inset (`num2 = 20`).
pub const CONTAINER_TOP: f32 = 270.0;
pub const CONTAINER_BOTTOM: f32 = 20.0;
/// The infinite items window's `Left` (80), `Width` (480) and `Height` inset (88).
pub const WINDOW_LEFT: f32 = 80.0;
pub const WINDOW_WIDTH: f32 = 480.0;
pub const WINDOW_BOTTOM: f32 = 88.0;
/// `Images/UI/Creative/Infinite_Powers` icon points (`CreativePowerIconLocations`) of the five categories.
pub const ICON_ITEM_DUPLICATION: [i32; 2] = [0, 0];
pub const ICON_ITEM_RESEARCH: [i32; 2] = [1, 0];
pub const ICON_TIME: [i32; 2] = [2, 0];
pub const ICON_WEATHER: [i32; 2] = [3, 0];
pub const ICON_PERSONAL: [i32; 2] = [20, 0];

/// The category tooltip keys (`CreativePowers.*Category`); the text is the key plus `Opened` or `Closed`.
pub const KEY_ITEMS: &str = "CreativePowers.InfiniteItemsCategory";
pub const KEY_RESEARCH: &str = "CreativePowers.ResearchItemsCategory";
pub const KEY_TIME: &str = "CreativePowers.TimeCategory";
pub const KEY_WEATHER: &str = "CreativePowers.WeatherCategory";
pub const KEY_PERSONAL: &str = "CreativePowers.PersonalCategory";

/// One of the four trees of the menu: the main categories and the time, weather and personal sub-trees (`MenuTree<T>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tree {
    Main,
    Time,
    Weather,
    Personal,
}

/// One power button's input: its kind, icon, value, unlock and permission, and the value its click sends.
#[derive(Clone, Debug, PartialEq)]
pub struct PowerButtonInput {
    pub power_id: u16,
    pub kind: PowerButtonKind,
    /// `CreativePowerIconLocations` cell on the icon sheet; `None` when the button has no icon child.
    pub icon: Option<[i32; 2]>,
    /// The current value of a toggle (`CreateToggleButton`'s current); ignored by a simple button.
    pub selected: bool,
    /// The value a click sends as `SetPower`.
    pub on_click: PowerValue,
    pub unlock: UnlockState,
}

/// A sub-category power's input: its unlock and permission, its icon, and its slider's value (`0..1`).
#[derive(Clone, Debug, PartialEq)]
pub struct SubcategoryInput {
    pub power_id: u16,
    pub icon: Option<[i32; 2]>,
    pub slider_value: f32,
    pub unlock: UnlockState,
}

/// Every power the menu shows, in the order of vanilla's `Create*PowerStrip` calls.
#[derive(Clone, Debug, PartialEq)]
pub struct PowersInput {
    /// `StopBiomeSpreadPower.ProvidePowerButtons` (main strip, after the categories).
    pub stop_biome_spread: Vec<PowerButtonInput>,
    /// `DifficultySliderPower` (main strip, sub-category depth 1, option 5).
    pub difficulty: SubcategoryInput,
    pub freeze_time: Vec<PowerButtonInput>,
    pub start_day: Vec<PowerButtonInput>,
    pub start_noon: Vec<PowerButtonInput>,
    pub start_night: Vec<PowerButtonInput>,
    pub start_midnight: Vec<PowerButtonInput>,
    /// `ModifyTimeRate` (time strip, depth 2, option 1).
    pub modify_time_rate: SubcategoryInput,
    /// `ModifyWindDirectionAndStrength` (weather, depth 2, option 1), then `FreezeWindDirectionAndStrength`.
    pub modify_wind: SubcategoryInput,
    pub freeze_wind: Vec<PowerButtonInput>,
    /// `ModifyRainPower` (weather, depth 2, option 2), then `FreezeRainPower`.
    pub modify_rain: SubcategoryInput,
    pub freeze_rain: Vec<PowerButtonInput>,
    /// `GodmodePower`, `FarPlacementRangePower` (personal strip), then `SpawnRateSliderPerPlayerPower` (depth 2, option 1).
    pub godmode: Vec<PowerButtonInput>,
    pub far_placement: Vec<PowerButtonInput>,
    pub spawn_rate_per_player: SubcategoryInput,
}

/// The menu's caller inputs.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuInput {
    pub powers: PowersInput,
    /// `CreativePowerSettings.ShouldPowersBeElaborated`: the category tooltips add their description.
    pub elaborated: bool,
    /// `ItemSacrifices.AnyNewUnlocksFromTeammates`: the notification icon on the infinite items button.
    pub teammate_unlocks: bool,
    /// Ours (Quality of Life): the buttons that summon, for people and for enemies, at the end of the main strip.
    pub summon: [bool; 2],
}

/// The client-kept state of the menu: the four current options and the strip hover.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuState {
    pub main: i32,
    pub time: i32,
    pub weather: i32,
    pub personal: i32,
    /// `_hovered`: the mouse is over one of the strips.
    pub hovered: bool,
}

impl MenuState {
    pub fn current(&self, tree: Tree) -> i32 {
        match tree {
            Tree::Main => self.main,
            Tree::Time => self.time,
            Tree::Weather => self.weather,
            Tree::Personal => self.personal,
        }
    }
    fn set_current(&mut self, tree: Tree, value: i32) {
        match tree {
            Tree::Main => self.main = value,
            Tree::Time => self.time = value,
            Tree::Weather => self.weather = value,
            Tree::Personal => self.personal = value,
        }
    }
}

/// What a button does when clicked: a tree's option (category or sub-category), or a power's `SetPower`.
#[derive(Clone, Debug, PartialEq)]
pub enum Click {
    Option(Tree),
    Power { power_id: u16, value: PowerValue },
    /// Ours: the page to summon from; true: enemies. The caller's.
    Summon(bool),
}

/// One button of the menu: its element, its option, the group button's state, and what it does.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuButton {
    pub node: NodeId,
    pub owner: Tree,
    pub option: i32,
    /// True for the `MenuTree.Buttons` dictionary (the categories and sub-category options); false for a power's own button.
    pub in_dict: bool,
    pub button: GroupOptionButton<i32>,
    pub click: Click,
    /// The option click is gated by the power's unlock (the time, weather and personal sub-categories).
    pub gated: bool,
    /// The unlock state of a sub-category or power button (`UpdateUnlockStateByPower`); `None` for the categories.
    pub unlock: Option<UnlockState>,
    /// The category tooltip key (`CategoryButton_OnUpdate_DisplayTooltips`), `None` when the button has no tooltip.
    pub tooltip: Option<&'static str>,
    /// The icon child, if any, and its cell of the sheet.
    pub icon: Option<(NodeId, [i32; 2])>,
}

/// A sub-category slider of a tree, keyed by its option (`MenuTree.Sliders`).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuSlider {
    pub owner: Tree,
    pub option: i32,
    pub node: NodeId,
    pub power_id: u16,
    pub value: f32,
}

/// The element ids of the menu.
#[derive(Clone, Debug, PartialEq)]
pub struct CreativeMenuNodes {
    pub container: NodeId,
    pub main_strip: StripNodes,
    pub time_strip: StripNodes,
    pub weather_strip: StripNodes,
    pub personal_strip: StripNodes,
    /// The infinite items window's element, empty until `creative_infinite::build` fills it (8g8b; the host calls it after `open`).
    pub window: NodeId,
    /// The infinite items button (category 1), whose notification icon is drawn over it.
    pub infinite_button: NodeId,
    pub buttons: Vec<MenuButton>,
    pub sliders: Vec<MenuSlider>,
}

/// The out events of the menu.
#[derive(Clone, Debug, PartialEq)]
pub enum CreativeMenuOut {
    /// A power button's click: the `SetPower` command input (decision 129; not performed here).
    SetPower { power_id: u16, value: PowerValue },
    /// `Main.LocalPlayer.mouseInterface = true` while the strips are hovered.
    MouseInterface,
    /// `ItemSacrifices.DismissNewlyUnlockedFromTeamMatesIcon()` when the items category opens.
    DismissTeammateUnlocks,
    /// `_infiniteItemsWindow.SetPageTypeToShow(page)`.
    InfinitePage(InfinitePage),
    /// `_infiniteItemsWindow.SacrificeWhatYouCan()` (`SacrificeWhatsInResearchMenu`), handled in 8g8c.
    SacrificeWhatYouCan,
    /// `_infiniteItemsWindow.StopPlayingAnimation()` (`StopPlayingResearchAnimations`), handled in 8g8c.
    StopPlayingAnimation,
    /// `Main.instance.MouseTextNoOverride(text)`: the localized texts' keys, joined by a newline by the caller.
    MouseText { keys: Vec<String> },
    /// `SoundEngine.PlaySound(id)`: a group button's hover sound.
    Sound(u32),
}

/// The page of the infinite items window (`InfiniteItemsDisplayPage`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfinitePage {
    Pickup,
    Research,
}

/// The result of a button click: its out events, and whether the open elements must be re-ordered (`RefreshElementsOrder`).
#[derive(Clone, Debug, PartialEq)]
pub struct ClickResult {
    pub outs: Vec<CreativeMenuOut>,
    pub refresh: bool,
}

/// The category icon of an option (`GetIconImage` of the category's location).
fn category_icon(option: i32) -> [i32; 2] {
    match option {
        OPT_ITEMS => ICON_ITEM_DUPLICATION,
        OPT_RESEARCH => ICON_ITEM_RESEARCH,
        OPT_TIME => ICON_TIME,
        OPT_WEATHER => ICON_WEATHER,
        _ => ICON_PERSONAL,
    }
}

/// The category tooltip key of an option (`null` for the difficulty option, which has no tooltip).
fn category_key(option: i32) -> Option<&'static str> {
    match option {
        OPT_ITEMS => Some(KEY_ITEMS),
        OPT_RESEARCH => Some(KEY_RESEARCH),
        OPT_TIME => Some(KEY_TIME),
        OPT_WEATHER => Some(KEY_WEATHER),
        OPT_PERSONAL => Some(KEY_PERSONAL),
        _ => None,
    }
}

/// Builds the element of one button: its size, its icon child, and its unlock colours (applied now, then per frame).
fn new_button(tree: &mut ElementTree, assets: &Assets, name: &str, b: GroupOptionButton<i32>, icon: Option<[i32; 2]>, unlock: Option<UnlockState>) -> (NodeId, Option<(NodeId, [i32; 2])>, GroupOptionButton<i32>) {
    let node = button_node(tree, name);
    let icon_node_id = icon.map(|p| {
        let (id, _frame) = icon_node(tree, assets, p);
        tree.append(node, id);
        (id, p)
    });
    let mut b = b;
    if let Some(u) = unlock {
        apply_unlock(&mut b, u, COMMON_SELECTED);
    }
    (node, icon_node_id, b)
}

/// `CreateSubcategoryButton<T>`: the slider (left `20 + depth * 60`) and the option button (`GetOptionButton(info, index, 0)`), unlock
/// colours applied. Returns the button and the slider, both as menu entries.
fn subcategory(
    tree: &mut ElementTree,
    assets: &Assets,
    owner: Tree,
    depth: i32,
    index: i32,
    gated: bool,
    sub: &SubcategoryInput,
) -> (MenuButton, MenuSlider) {
    let slider = slider_node(tree, depth);
    let (node, icon, b) = new_button(tree, assets, "GroupOptionButton", category_button(index, 0), sub.icon, Some(sub.unlock));
    let button = MenuButton {
        node,
        owner,
        option: index,
        in_dict: true,
        button: b,
        click: Click::Option(owner),
        gated,
        unlock: Some(sub.unlock),
        tooltip: None,
        icon,
    };
    let slider = MenuSlider { owner, option: index, node: slider, power_id: sub.power_id, value: sub.slider_value };
    (button, slider)
}

/// One power's own button (`ProvidePowerButtons`): a toggle or a simple button, its icon, unlock colours, and the `SetPower` click.
fn power_button(tree: &mut ElementTree, assets: &Assets, owner: Tree, input: &PowerButtonInput) -> MenuButton {
    let b = match input.kind {
        PowerButtonKind::Toggle => toggle_button(input.selected),
        PowerButtonKind::Simple => simple_button(),
    };
    let (node, icon, b) = new_button(tree, assets, "GroupOptionButton", b, input.icon, Some(input.unlock));
    MenuButton {
        node,
        owner,
        option: 1,
        in_dict: false,
        button: b,
        click: Click::Power { power_id: input.power_id, value: input.on_click },
        gated: false,
        unlock: Some(input.unlock),
        tooltip: None,
        icon,
    }
}

/// `InitializePage` (part 1): the container, the four strips with their buttons, the infinite items window placeholder. The order
/// of the open elements is set by `refresh_order` (part 2) once the build is done. The strips are not yet attached to the container.
pub fn build(tree: &mut ElementTree, assets: &Assets, parent: NodeId, input: &MenuInput) -> CreativeMenuNodes {
    let container = tree.new_element("UICreativePowersMenuContainer", KIND_ELEMENT);
    {
        let e = tree.get_mut(container);
        e.h_align = 0.0;
        e.v_align = 0.0;
        e.width = SD::new(0.0, 1.0);
        e.height = SD::new(-CONTAINER_TOP - CONTAINER_BOTTOM, 1.0);
        e.top = SD::from_pixels(CONTAINER_TOP);
    }
    tree.append(parent, container);

    let p = &input.powers;
    let mut buttons: Vec<MenuButton> = Vec::new();
    let mut sliders: Vec<MenuSlider> = Vec::new();

    // Main strip: the five categories, the biome-spread powers, the difficulty sub-category (depth 1, option 5).
    let mut main_nodes = Vec::new();
    let categories = [OPT_ITEMS, OPT_RESEARCH, OPT_TIME, OPT_WEATHER, OPT_PERSONAL];
    let mut infinite_button = None;
    for option in categories {
        let (node, icon, b) = new_button(tree, assets, "UICreativePowersCategory", category_button(option, 0), Some(category_icon(option)), None);
        if option == OPT_ITEMS {
            infinite_button = Some(node);
        }
        main_nodes.push(node);
        buttons.push(MenuButton {
            node,
            owner: Tree::Main,
            option,
            in_dict: true,
            button: b,
            click: Click::Option(Tree::Main),
            gated: false,
            unlock: None,
            tooltip: category_key(option),
            icon,
        });
    }
    for pb in &p.stop_biome_spread {
        let m = power_button(tree, assets, Tree::Main, pb);
        main_nodes.push(m.node);
        buttons.push(m);
    }
    let (diff_button, diff_slider) = subcategory(tree, assets, Tree::Main, 1, OPT_DIFFICULTY, false, &p.difficulty);
    main_nodes.push(diff_button.node);
    buttons.push(diff_button);
    sliders.push(diff_slider);
    for (enemies, _) in [false, true].into_iter().zip(input.summon).filter(|s| s.1) {
        let (node, icon, b) = new_button(tree, assets, "GroupOptionButton", simple_button(), None, None);
        main_nodes.push(node);
        buttons.push(MenuButton { node, owner: Tree::Main, option: 1, in_dict: false, button: b, click: Click::Summon(enemies), gated: false, unlock: None, tooltip: None, icon });
    }
    let main_strip = new_power_strip(tree, &main_nodes);

    // Time strip: freeze time, the four immediate starts, the time-rate sub-category (depth 2, option 1, gated).
    let mut time_nodes = Vec::new();
    for group in [&p.freeze_time, &p.start_day, &p.start_noon, &p.start_night, &p.start_midnight] {
        for pb in group {
            let m = power_button(tree, assets, Tree::Time, pb);
            time_nodes.push(m.node);
            buttons.push(m);
        }
    }
    let (time_button, time_slider) = subcategory(tree, assets, Tree::Time, 2, 1, true, &p.modify_time_rate);
    time_nodes.push(time_button.node);
    buttons.push(time_button);
    sliders.push(time_slider);
    let time_strip = new_power_strip(tree, &time_nodes);

    // Weather strip: wind sub-category (option 1), freeze wind, rain sub-category (option 2), freeze rain.
    let mut weather_nodes = Vec::new();
    let (wind_button, wind_slider) = subcategory(tree, assets, Tree::Weather, 2, 1, true, &p.modify_wind);
    weather_nodes.push(wind_button.node);
    buttons.push(wind_button);
    sliders.push(wind_slider);
    for pb in &p.freeze_wind {
        let m = power_button(tree, assets, Tree::Weather, pb);
        weather_nodes.push(m.node);
        buttons.push(m);
    }
    let (rain_button, rain_slider) = subcategory(tree, assets, Tree::Weather, 2, 2, true, &p.modify_rain);
    weather_nodes.push(rain_button.node);
    buttons.push(rain_button);
    sliders.push(rain_slider);
    for pb in &p.freeze_rain {
        let m = power_button(tree, assets, Tree::Weather, pb);
        weather_nodes.push(m.node);
        buttons.push(m);
    }
    let weather_strip = new_power_strip(tree, &weather_nodes);

    // Personal strip: godmode, far placement range, the spawn-rate sub-category (depth 2, option 1, gated).
    let mut personal_nodes = Vec::new();
    for group in [&p.godmode, &p.far_placement] {
        for pb in group {
            let m = power_button(tree, assets, Tree::Personal, pb);
            personal_nodes.push(m.node);
            buttons.push(m);
        }
    }
    let (spawn_button, spawn_slider) = subcategory(tree, assets, Tree::Personal, 2, 1, true, &p.spawn_rate_per_player);
    personal_nodes.push(spawn_button.node);
    buttons.push(spawn_button);
    sliders.push(spawn_slider);
    let personal_strip = new_power_strip(tree, &personal_nodes);

    // The strips' placement: the main strip at 20, the sub-strips at 80; all vertically centred.
    for (strip, left) in [(main_strip, INITIAL_LEFT), (time_strip, WINDOW_LEFT), (weather_strip, WINDOW_LEFT), (personal_strip, WINDOW_LEFT)] {
        let e = tree.get_mut(strip.strip);
        e.h_align = 0.0;
        e.v_align = 0.5;
        e.left = SD::from_pixels(left);
    }

    // The infinite items window: 480 wide, 88 less than the container's height, at 80.
    let window = tree.new_element("UICreativeInfiniteItemsDisplay", KIND_ELEMENT);
    {
        let e = tree.get_mut(window);
        e.h_align = 0.0;
        e.v_align = 0.5;
        e.left = SD::from_pixels(WINDOW_LEFT);
        e.width = SD::from_pixels(WINDOW_WIDTH);
        e.height = SD::new(-WINDOW_BOTTOM, 1.0);
    }

    CreativeMenuNodes {
        container,
        main_strip,
        time_strip,
        weather_strip,
        personal_strip,
        window,
        infinite_button: infinite_button.expect("the items category is built above"),
        buttons,
        sliders,
    }
}

/// `ToggleCategory`: an option that is already current closes (to 0); the tree's current option is set, and each dictionary button of
/// the tree takes it.
pub fn toggle_category(nodes: &mut CreativeMenuNodes, state: &mut MenuState, tree: Tree, option: i32) {
    let next = if state.current(tree) == option { 0 } else { option };
    state.set_current(tree, next);
    for b in nodes.buttons.iter_mut().filter(|b| b.owner == tree && b.in_dict) {
        b.button.set_current(next);
    }
}

/// The click of a button (`OnLeftClick`). A power's click is `SetPower`; an option's click toggles its tree (`MainCategoryButtonClick`,
/// `WeatherCategoryButtonClick`, `TimeCategoryButtonClick`, `PersonalCategoryButtonClick`), unless its power is locked (the gated
/// sub-categories). A locked option does nothing (vanilla's early return).
pub fn click_button(nodes: &mut CreativeMenuNodes, state: &mut MenuState, index: usize) -> ClickResult {
    let (click, option, gated_ok) = {
        let b = &nodes.buttons[index];
        let gated_ok = !b.gated || b.unlock.map(|u| u.unlocked).unwrap_or(false);
        (b.click.clone(), b.option, gated_ok)
    };
    match click {
        Click::Power { power_id, value } => ClickResult { outs: vec![CreativeMenuOut::SetPower { power_id, value }], refresh: false },
        Click::Summon(_) => ClickResult { outs: Vec::new(), refresh: false },
        Click::Option(tree) => {
            if !gated_ok {
                return ClickResult { outs: Vec::new(), refresh: false };
            }
            toggle_category(nodes, state, tree, option);
            ClickResult { outs: Vec::new(), refresh: true }
        }
    }
}

/// The strips' `MouseOver` and `MouseOut` (`_hovered`).
pub fn strip_mouse_over(state: &mut MenuState) {
    state.hovered = true;
}

pub fn strip_mouse_out(state: &mut MenuState) {
    state.hovered = false;
}

/// `CategoryButton_OnUpdate_DisplayTooltips` for a category button while it is hovered: the key with `Opened` or `Closed`, then the
/// category's description when the powers are elaborated.
pub fn category_tooltip(button: &MenuButton, elaborated: bool) -> Option<CreativeMenuOut> {
    let key = button.tooltip?;
    let state = if button.button.is_selected() { "Opened" } else { "Closed" };
    let mut keys = vec![format!("{key}{state}")];
    if elaborated {
        keys.push(key.to_string());
    }
    Some(CreativeMenuOut::MouseText { keys })
}

/// `IsShowingResearchMenu` (`_mainCategory.CurrentOption == 2`).
pub fn is_showing_research(state: &MenuState) -> bool {
    state.main == OPT_RESEARCH
}

/// Whether `node` is under the container now (vanilla's `IsMouseHovering` and `Update` only run for attached elements).
pub fn is_attached(tree: &ElementTree, node: NodeId, container: NodeId) -> bool {
    let mut cur = Some(node);
    while let Some(c) = cur {
        if c == container {
            return true;
        }
        cur = tree.get(c).parent;
    }
    false
}

/// The slider of a tree at its current option (`Sliders.TryGetValue(CurrentOption)`).
fn current_slider(nodes: &CreativeMenuNodes, state: &MenuState, tree: Tree) -> Option<NodeId> {
    let option = state.current(tree);
    nodes.sliders.iter().find(|s| s.owner == tree && s.option == option).map(|s| s.node)
}

/// `RefreshElementsOrder`: the container's children are set to the strip of the open category, then its slider, then (for the items
/// and research categories) the infinite items window. The items category also dismisses the teammates' unlock icon and sets the
/// window's page.
pub fn refresh_order(tree: &mut ElementTree, nodes: &CreativeMenuNodes, state: &MenuState) -> Vec<CreativeMenuOut> {
    let mut outs = Vec::new();
    tree.remove_all_children(nodes.container);
    tree.append(nodes.container, nodes.main_strip.strip);
    if let Some(slider) = current_slider(nodes, state, Tree::Main) {
        tree.append(nodes.container, slider);
    }
    if state.main == OPT_ITEMS {
        outs.push(CreativeMenuOut::DismissTeammateUnlocks);
        outs.push(CreativeMenuOut::InfinitePage(InfinitePage::Pickup));
        tree.append(nodes.container, nodes.window);
    }
    if state.main == OPT_RESEARCH {
        outs.push(CreativeMenuOut::InfinitePage(InfinitePage::Research));
        tree.append(nodes.container, nodes.window);
    }
    if state.main == OPT_TIME {
        tree.append(nodes.container, nodes.time_strip.strip);
        if let Some(slider) = current_slider(nodes, state, Tree::Time) {
            tree.append(nodes.container, slider);
        }
    }
    if state.main == OPT_WEATHER {
        tree.append(nodes.container, nodes.weather_strip.strip);
        if let Some(slider) = current_slider(nodes, state, Tree::Weather) {
            tree.append(nodes.container, slider);
        }
    }
    if state.main == OPT_PERSONAL {
        tree.append(nodes.container, nodes.personal_strip.strip);
        if let Some(slider) = current_slider(nodes, state, Tree::Personal) {
            tree.append(nodes.container, slider);
        }
    }
    outs
}

/// `InitializePage` with its `RefreshElementsOrder` (the menu's activation): the build and the first order. The state keeps the
/// current options from the last opening (vanilla's trees are kept).
pub fn open(tree: &mut ElementTree, assets: &Assets, parent: NodeId, input: &MenuInput, state: &MenuState) -> (CreativeMenuNodes, Vec<CreativeMenuOut>) {
    let nodes = build(tree, assets, parent, input);
    let outs = refresh_order(tree, &nodes, state);
    (nodes, outs)
}

/// `SacrificeWhatsInResearchMenu`: forwarded to the window (8g8c).
pub fn sacrifice_what_you_can() -> Vec<CreativeMenuOut> {
    vec![CreativeMenuOut::SacrificeWhatYouCan]
}

/// `StopPlayingResearchAnimations`: forwarded to the window (8g8c).
pub fn stop_playing_research_animations() -> Vec<CreativeMenuOut> {
    vec![CreativeMenuOut::StopPlayingAnimation]
}

/// The per-frame update (`OnUpdate` of the buttons and the menu). For each attached button with a power: the unlock colours
/// (`UpdateUnlockStateByPower`). For each attached category: its tooltip while hovered. The menu: `mouseInterface` while the strips are
/// hovered.
pub fn update(tree: &ElementTree, nodes: &mut CreativeMenuNodes, state: &MenuState, elaborated: bool) -> Vec<CreativeMenuOut> {
    let mut outs = Vec::new();
    let container = nodes.container;
    for b in nodes.buttons.iter_mut() {
        if !is_attached(tree, b.node, container) {
            continue;
        }
        if let Some(u) = b.unlock {
            apply_unlock(&mut b.button, u, COMMON_SELECTED);
        }
        if tree.get(b.node).is_mouse_hovering {
            if let Some(out) = category_tooltip(b, elaborated) {
                outs.push(out);
            }
        }
    }
    if state.hovered {
        outs.push(CreativeMenuOut::MouseInterface);
    }
    outs
}

/// The record of one attached group button: the group button's draw (`GroupOptionButton.DrawSelf`) and its node.
#[derive(Clone, Debug, PartialEq)]
pub struct ButtonDraw {
    pub node: NodeId,
    pub draw: GroupOptionDraw,
}

/// The record of one attached strip: its panel rectangle and the two panel colours.
#[derive(Clone, Debug, PartialEq)]
pub struct StripDraw {
    pub rect: Rect,
    pub border: Rgba,
    pub background: Rgba,
}

/// The record of one attached slider: its rectangle and its value (the slider's own draw is the slider port's).
#[derive(Clone, Debug, PartialEq)]
pub struct SliderDraw {
    pub rect: Rect,
    pub value: f32,
}

/// The draw record of the menu: the attached strips, buttons, icons, sliders and window, and the notification icon.
#[derive(Clone, Debug, PartialEq)]
pub struct CreativeMenuDraw {
    pub strips: Vec<StripDraw>,
    pub buttons: Vec<ButtonDraw>,
    /// Where each icon goes, and its cell of the sheet.
    pub icons: Vec<(Rect, [i32; 2])>,
    pub sliders: Vec<SliderDraw>,
    pub window: Option<Rect>,
    /// `Utils.DrawNotificationIcon` over the infinite items button, while a teammate's unlock is new.
    pub notification: Option<Rect>,
}

/// `Draw`: the base draw of the children (the record above) and the notification icon. The hover of each group button is the tree's
/// `IsMouseHovering`; its hover sound is an out event (`Sound(12)`, the first hovered draw). The gamepad block is not run (decision 127).
pub fn draw(tree: &ElementTree, nodes: &mut CreativeMenuNodes, input: &MenuInput) -> (CreativeMenuDraw, Vec<CreativeMenuOut>) {
    let container = nodes.container;
    let mut outs = Vec::new();
    let strip_list = [nodes.main_strip, nodes.time_strip, nodes.weather_strip, nodes.personal_strip];
    let (border, background) = strip_colours();
    let strips = strip_list
        .iter()
        .filter(|s| is_attached(tree, s.strip, container))
        .map(|s| StripDraw { rect: tree.dimensions(s.panel).to_rectangle(), border, background })
        .collect();
    let mut buttons = Vec::new();
    let mut icons = Vec::new();
    for b in nodes.buttons.iter_mut() {
        if !is_attached(tree, b.node, container) {
            continue;
        }
        b.button.hovered = tree.get(b.node).is_mouse_hovering;
        let d = b.button.draw(tree.dimensions(b.node));
        if d.hover_sound {
            outs.push(CreativeMenuOut::Sound(SOUND_UI_HOVER));
        }
        if let Some((icon, cell)) = b.icon {
            icons.push((tree.dimensions(icon).to_rectangle(), cell));
        }
        buttons.push(ButtonDraw { node: b.node, draw: d });
    }
    let sliders = nodes
        .sliders
        .iter()
        .filter(|s| is_attached(tree, s.node, container))
        .map(|s| SliderDraw { rect: tree.dimensions(s.node).to_rectangle(), value: s.value })
        .collect();
    let window = if is_attached(tree, nodes.window, container) { Some(tree.dimensions(nodes.window).to_rectangle()) } else { None };
    let notification = if input.teammate_unlocks { Some(tree.dimensions(nodes.infinite_button).to_rectangle()) } else { None };
    (CreativeMenuDraw { strips, buttons, icons, sliders, window, notification }, outs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creative_powers_helper::ICON_SHEET;

    fn unlock(unlocked: bool) -> UnlockState {
        UnlockState { unlocked, permission_ok: true }
    }

    fn sub(power_id: u16, value: f32, unlocked: bool) -> SubcategoryInput {
        SubcategoryInput { power_id, icon: Some([4, 0]), slider_value: value, unlock: unlock(unlocked) }
    }

    fn pb(power_id: u16, kind: PowerButtonKind) -> PowerButtonInput {
        PowerButtonInput { power_id, kind, icon: Some([6, 0]), selected: false, on_click: PowerValue::Flag(true), unlock: unlock(true) }
    }

    fn input() -> MenuInput {
        MenuInput {
            powers: PowersInput {
                stop_biome_spread: vec![pb(10, PowerButtonKind::Toggle)],
                difficulty: sub(11, 0.5, true),
                freeze_time: vec![pb(20, PowerButtonKind::Toggle)],
                start_day: vec![pb(21, PowerButtonKind::Simple)],
                start_noon: vec![],
                start_night: vec![],
                start_midnight: vec![],
                modify_time_rate: sub(22, 0.25, false),
                modify_wind: sub(30, 0.1, true),
                freeze_wind: vec![pb(31, PowerButtonKind::Toggle)],
                modify_rain: sub(32, 0.2, false),
                freeze_rain: vec![pb(33, PowerButtonKind::Toggle)],
                godmode: vec![pb(40, PowerButtonKind::Toggle)],
                far_placement: vec![pb(41, PowerButtonKind::Toggle)],
                spawn_rate_per_player: sub(42, 0.7, true),
            },
            elaborated: true,
            teammate_unlocks: false, summon: [false; 2],
        }
    }

    fn setup() -> (ElementTree, Assets, CreativeMenuNodes) {
        let mut tree = ElementTree::new([1920.0, 1080.0], 1.0);
        let root = tree.new_element("root", KIND_ELEMENT);
        tree.get_mut(root).width = SD::from_pixels(1920.0);
        tree.get_mut(root).height = SD::from_pixels(1080.0);
        let mut assets = Assets::new();
        assets.add(ICON_SHEET, 210, 30);
        let nodes = build(&mut tree, &assets, root, &input());
        (tree, assets, nodes)
    }

    #[test]
    fn the_main_strip_lists_five_categories_then_the_power_then_the_difficulty() {
        let (_tree, _assets, nodes) = setup();
        let main: Vec<(Tree, i32, bool)> = nodes.buttons.iter().filter(|b| b.owner == Tree::Main).map(|b| (b.owner, b.option, b.in_dict)).collect();
        assert_eq!(
            main,
            vec![
                (Tree::Main, 1, true),
                (Tree::Main, 2, true),
                (Tree::Main, 3, true),
                (Tree::Main, 4, true),
                (Tree::Main, 6, true),
                (Tree::Main, 1, false),
                (Tree::Main, 5, true),
            ]
        );
    }

    #[test]
    fn the_sub_strips_hold_their_sub_categories_at_their_options() {
        let (_tree, _assets, nodes) = setup();
        let weather: Vec<(i32, bool)> = nodes.buttons.iter().filter(|b| b.owner == Tree::Weather).map(|b| (b.option, b.in_dict)).collect();
        assert_eq!(weather, vec![(1, true), (1, false), (2, true), (1, false)]);
        let time_sliders: Vec<i32> = nodes.sliders.iter().filter(|s| s.owner == Tree::Time).map(|s| s.option).collect();
        assert_eq!(time_sliders, vec![1]);
        let main_sliders: Vec<i32> = nodes.sliders.iter().filter(|s| s.owner == Tree::Main).map(|s| s.option).collect();
        assert_eq!(main_sliders, vec![5]);
    }

    #[test]
    fn a_locked_time_option_does_nothing_and_an_unlocked_one_toggles_its_tree() {
        let (_tree, _assets, mut nodes) = setup();
        let mut state = MenuState::default();
        let idx = nodes.buttons.iter().position(|b| b.owner == Tree::Time && b.in_dict).unwrap();
        // The time rate is locked in this input: no toggle, no refresh.
        let r = click_button(&mut nodes, &mut state, idx);
        assert!(!r.refresh && r.outs.is_empty());
        assert_eq!(state.time, 0);
        // Unlock it: the click opens option 1, and the tree's buttons follow.
        nodes.buttons[idx].unlock = Some(unlock(true));
        let r = click_button(&mut nodes, &mut state, idx);
        assert!(r.refresh);
        assert_eq!(state.time, 1);
        assert!(nodes.buttons.iter().filter(|b| b.owner == Tree::Time && b.in_dict).all(|b| b.button.current == 1));
        // A second click closes it.
        click_button(&mut nodes, &mut state, idx);
        assert_eq!(state.time, 0);
    }

    #[test]
    fn a_power_button_click_is_a_set_power_out_event() {
        let (_tree, _assets, mut nodes) = setup();
        let mut state = MenuState::default();
        let idx = nodes.buttons.iter().position(|b| matches!(b.click, Click::Power { power_id: 10, .. })).unwrap();
        let r = click_button(&mut nodes, &mut state, idx);
        assert_eq!(r.outs, vec![CreativeMenuOut::SetPower { power_id: 10, value: PowerValue::Flag(true) }]);
        assert!(!r.refresh);
        assert_eq!(state, MenuState::default());
    }

    #[test]
    fn the_category_tooltip_says_opened_or_closed_and_adds_the_description_when_elaborated() {
        let (_tree, _assets, mut nodes) = setup();
        let items = nodes.buttons.iter().find(|b| b.option == OPT_ITEMS && b.in_dict).unwrap().clone();
        assert_eq!(
            category_tooltip(&items, true),
            Some(CreativeMenuOut::MouseText { keys: vec!["CreativePowers.InfiniteItemsCategoryClosed".into(), KEY_ITEMS.into()] })
        );
        assert_eq!(
            category_tooltip(&items, false),
            Some(CreativeMenuOut::MouseText { keys: vec!["CreativePowers.InfiniteItemsCategoryClosed".into()] })
        );
        let mut state = MenuState::default();
        let idx = nodes.buttons.iter().position(|b| b.option == OPT_ITEMS && b.in_dict).unwrap();
        click_button(&mut nodes, &mut state, idx);
        let items = nodes.buttons[idx].clone();
        assert_eq!(
            category_tooltip(&items, false),
            Some(CreativeMenuOut::MouseText { keys: vec!["CreativePowers.InfiniteItemsCategoryOpened".into()] })
        );
        // The difficulty button has no tooltip.
        let diff = nodes.buttons.iter().find(|b| b.option == OPT_DIFFICULTY).unwrap().clone();
        assert_eq!(category_tooltip(&diff, true), None);
    }

    #[test]
    fn the_strips_and_the_window_are_laid_out_at_vanilla_positions() {
        let (mut tree, _assets, nodes) = setup();
        // Part 2's refresh attaches the open elements; this test attaches them the same way.
        for id in [nodes.main_strip.strip, nodes.time_strip.strip, nodes.weather_strip.strip, nodes.personal_strip.strip, nodes.window] {
            tree.append(nodes.container, id);
        }
        let root = tree.get(nodes.container).parent.unwrap();
        tree.recalculate(root);
        let c = tree.dimensions(nodes.container);
        // The container is 270 down, and 290 less than the screen high.
        assert_eq!(c.y as i32, 270);
        assert_eq!(c.height as i32, 1080 - 290);
        // The main strip is 20 from the left of the container; a sub-strip 80.
        let main_x = tree.dimensions(nodes.main_strip.strip).x - c.x;
        let time_x = tree.dimensions(nodes.time_strip.strip).x - c.x;
        assert_eq!((main_x as i32, time_x as i32), (20, 80));
        // The window is 480 wide and 88 less high than the container.
        assert_eq!(tree.dimensions(nodes.window).width as i32, 480);
        assert_eq!(tree.dimensions(nodes.window).height as i32, c.height as i32 - 88);
    }

    #[test]
    fn the_buttons_are_built_at_zero_and_the_tree_keeps_its_option() {
        // vanilla quirk: the tree keeps its current option across openings; the buttons are built at 0.
        let mut tree = ElementTree::new([1920.0, 1080.0], 1.0);
        let root = tree.new_element("root", KIND_ELEMENT);
        let mut assets = Assets::new();
        assets.add(ICON_SHEET, 210, 30);
        let mut nodes = build(&mut tree, &assets, root, &input());
        let mut state = MenuState { time: 1, ..Default::default() };
        let idx = nodes.buttons.iter().position(|b| b.owner == Tree::Time && b.in_dict).unwrap();
        nodes.buttons[idx].unlock = Some(unlock(true));
        assert_eq!(nodes.buttons[idx].button.current, 0);
        let _ = click_button(&mut nodes, &mut state, idx);
        assert_eq!(state.time, 0, "the remembered option 1 closes on the click");
    }

    #[test]
    fn the_strip_hover_sets_the_flag_and_the_icons_use_the_sheet() {
        let mut state = MenuState::default();
        strip_mouse_over(&mut state);
        assert!(state.hovered);
        strip_mouse_out(&mut state);
        assert!(!state.hovered);
        assert_eq!(category_icon(OPT_RESEARCH), [1, 0]);
        assert_eq!(category_icon(OPT_PERSONAL), [20, 0]);
    }
}

#[cfg(test)]
mod refresh_tests {
    use super::*;
    use crate::creative_powers_helper::{DIM_GRAY, ICON_SHEET};

    fn unlock(unlocked: bool, permission_ok: bool) -> UnlockState {
        UnlockState { unlocked, permission_ok }
    }

    fn input() -> MenuInput {
        let sub = |power_id: u16, value: f32| SubcategoryInput { power_id, icon: Some([4, 0]), slider_value: value, unlock: unlock(true, true) };
        let pb = |power_id: u16| PowerButtonInput {
            power_id,
            kind: PowerButtonKind::Toggle,
            icon: Some([6, 0]),
            selected: true,
            on_click: PowerValue::Flag(false),
            unlock: unlock(true, true),
        };
        MenuInput {
            powers: PowersInput {
                stop_biome_spread: vec![pb(10)],
                difficulty: sub(11, 0.5),
                freeze_time: vec![pb(20)],
                start_day: vec![],
                start_noon: vec![],
                start_night: vec![],
                start_midnight: vec![],
                modify_time_rate: sub(22, 0.25),
                modify_wind: sub(30, 0.1),
                freeze_wind: vec![],
                modify_rain: sub(32, 0.2),
                freeze_rain: vec![],
                godmode: vec![pb(40)],
                far_placement: vec![],
                spawn_rate_per_player: sub(42, 0.7),
            },
            elaborated: false,
            teammate_unlocks: true, summon: [false; 2],
        }
    }

    fn open_menu(state: &MenuState) -> (ElementTree, CreativeMenuNodes, Vec<CreativeMenuOut>) {
        let mut tree = ElementTree::new([1920.0, 1080.0], 1.0);
        let root = tree.new_element("root", KIND_ELEMENT);
        tree.get_mut(root).width = SD::from_pixels(1920.0);
        tree.get_mut(root).height = SD::from_pixels(1080.0);
        let mut assets = Assets::new();
        assets.add(ICON_SHEET, 210, 30);
        let (nodes, outs) = open(&mut tree, &assets, root, &input(), state);
        tree.recalculate(root);
        (tree, nodes, outs)
    }

    fn children(tree: &ElementTree, id: NodeId) -> Vec<NodeId> {
        tree.get(id).children().to_vec()
    }

    #[test]
    fn with_no_category_open_only_the_main_strip_is_shown() {
        let (tree, nodes, outs) = open_menu(&MenuState::default());
        assert_eq!(children(&tree, nodes.container), vec![nodes.main_strip.strip]);
        assert!(outs.is_empty());
    }

    #[test]
    fn the_items_category_shows_its_window_and_dismisses_the_teammates_icon() {
        let state = MenuState { main: OPT_ITEMS, ..Default::default() };
        let (tree, nodes, outs) = open_menu(&state);
        assert_eq!(children(&tree, nodes.container), vec![nodes.main_strip.strip, nodes.window]);
        assert_eq!(outs, vec![CreativeMenuOut::DismissTeammateUnlocks, CreativeMenuOut::InfinitePage(InfinitePage::Pickup)]);
    }

    #[test]
    fn the_research_category_sets_the_research_page_and_no_dismiss() {
        let state = MenuState { main: OPT_RESEARCH, ..Default::default() };
        let (tree, nodes, outs) = open_menu(&state);
        assert_eq!(children(&tree, nodes.container), vec![nodes.main_strip.strip, nodes.window]);
        assert_eq!(outs, vec![CreativeMenuOut::InfinitePage(InfinitePage::Research)]);
        assert!(is_showing_research(&state));
    }

    #[test]
    fn the_time_category_shows_its_strip_and_its_open_slider() {
        let state = MenuState { main: OPT_TIME, time: 1, ..Default::default() };
        let (tree, nodes, outs) = open_menu(&state);
        let slider = nodes.sliders.iter().find(|s| s.owner == Tree::Time).unwrap().node;
        assert_eq!(children(&tree, nodes.container), vec![nodes.main_strip.strip, nodes.time_strip.strip, slider]);
        assert!(outs.is_empty());
        // The time option closed: no slider.
        let closed = MenuState { main: OPT_TIME, ..Default::default() };
        let (tree2, nodes2, _) = open_menu(&closed);
        assert_eq!(children(&tree2, nodes2.container), vec![nodes2.main_strip.strip, nodes2.time_strip.strip]);
    }

    #[test]
    fn the_difficulty_option_shows_its_slider_under_the_main_strip() {
        let state = MenuState { main: OPT_DIFFICULTY, ..Default::default() };
        let (tree, nodes, _) = open_menu(&state);
        let slider = nodes.sliders.iter().find(|s| s.owner == Tree::Main).unwrap().node;
        assert_eq!(children(&tree, nodes.container), vec![nodes.main_strip.strip, slider]);
    }

    #[test]
    fn the_personal_and_weather_strips_show_their_own_strip_only_when_open() {
        let (tree, nodes, _) = open_menu(&MenuState { main: OPT_PERSONAL, ..Default::default() });
        assert_eq!(children(&tree, nodes.container), vec![nodes.main_strip.strip, nodes.personal_strip.strip]);
        let (tree, nodes, _) = open_menu(&MenuState { main: OPT_WEATHER, weather: 2, ..Default::default() });
        let rain = nodes.sliders.iter().find(|s| s.owner == Tree::Weather && s.option == 2).unwrap().node;
        assert_eq!(children(&tree, nodes.container), vec![nodes.main_strip.strip, nodes.weather_strip.strip, rain]);
    }

    #[test]
    fn a_locked_power_draws_dim_grey_and_a_hovered_category_shows_its_tooltip() {
        // The godmode power is on the personal strip, which is attached only when the personal category is open.
        let state = MenuState { main: OPT_PERSONAL, ..Default::default() };
        let (tree, mut nodes, _) = open_menu(&state);
        // Lock the godmode power: permission gone.
        let godmode = nodes.buttons.iter_mut().find(|b| matches!(b.click, Click::Power { power_id: 40, .. })).unwrap();
        godmode.unlock = Some(unlock(true, false));
        let _ = update(&tree, &mut nodes, &state, false);
        let godmode = nodes.buttons.iter().find(|b| matches!(b.click, Click::Power { power_id: 40, .. })).unwrap();
        assert_eq!(godmode.button.border_color, DIM_GRAY);
        // Hover the items category: its tooltip (closed text, no description).
        let items = nodes.buttons.iter().find(|b| b.option == OPT_ITEMS && b.in_dict).unwrap().node;
        let mut tree = tree;
        tree.get_mut(items).is_mouse_hovering = true;
        let outs = update(&tree, &mut nodes, &state, false);
        assert!(outs.contains(&CreativeMenuOut::MouseText { keys: vec!["CreativePowers.InfiniteItemsCategoryClosed".into()] }));
        assert!(!outs.contains(&CreativeMenuOut::MouseInterface));
    }

    #[test]
    fn a_hovered_strip_sends_the_mouse_interface_flag() {
        let mut state = MenuState::default();
        strip_mouse_over(&mut state);
        let (tree, mut nodes, _) = open_menu(&state);
        let outs = update(&tree, &mut nodes, &state, false);
        assert!(outs.contains(&CreativeMenuOut::MouseInterface));
    }

    #[test]
    fn the_draw_records_the_attached_strips_and_buttons_and_the_notification() {
        let state = MenuState { main: OPT_ITEMS, ..Default::default() };
        let (tree, mut nodes, _) = open_menu(&state);
        let (rec, outs) = draw(&tree, &mut nodes, &input());
        // The main strip and the window are attached; the time, weather and personal strips are not.
        assert_eq!(rec.strips.len(), 1);
        assert_eq!(rec.strips[0].border, [80, 104, 191, 229]);
        assert!(rec.window.is_some());
        // The main strip's five categories and the godmode of the personal strip are not attached; the main buttons are.
        let main_buttons = nodes.buttons.iter().filter(|b| b.owner == Tree::Main && is_attached(&tree, b.node, nodes.container)).count();
        assert_eq!(main_buttons, 7);
        assert_eq!(rec.buttons.len(), main_buttons);
        assert!(rec.notification.is_some());
        assert!(outs.is_empty(), "no button is hovered, so no sound");
        assert!(rec.sliders.is_empty());
    }

    #[test]
    fn a_hovered_button_plays_its_hover_sound_once() {
        let state = MenuState::default();
        let (mut tree, mut nodes, _) = open_menu(&state);
        let items = nodes.buttons.iter().find(|b| b.option == OPT_ITEMS && b.in_dict).unwrap().node;
        tree.get_mut(items).is_mouse_hovering = true;
        let (_, first) = draw(&tree, &mut nodes, &input());
        let (_, second) = draw(&tree, &mut nodes, &input());
        assert_eq!(first, vec![CreativeMenuOut::Sound(12)]);
        assert!(second.is_empty());
    }

    #[test]
    fn the_sacrifice_and_stop_are_forwarded_and_the_research_page_is_set_by_refresh() {
        assert_eq!(sacrifice_what_you_can(), vec![CreativeMenuOut::SacrificeWhatYouCan]);
        assert_eq!(stop_playing_research_animations(), vec![CreativeMenuOut::StopPlayingAnimation]);
    }

    #[test]
    fn a_power_click_after_refresh_is_still_a_set_power_out_event() {
        let state = MenuState::default();
        let (_tree, mut nodes, _) = open_menu(&state);
        let mut st = state;
        let idx = nodes.buttons.iter().position(|b| matches!(b.click, Click::Power { power_id: 10, .. })).unwrap();
        let r = click_button(&mut nodes, &mut st, idx);
        assert_eq!(r.outs, vec![CreativeMenuOut::SetPower { power_id: 10, value: PowerValue::Flag(false) }]);
    }
}
