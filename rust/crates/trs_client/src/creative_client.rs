//! Plan 72, 10a.9e: the creative powers page on the native client (`GameContent/Creative/CreativeUI.cs` 45-60, 95-110, 183-200 for
//! `Enabled`, `CloseMenu` and `ToggleMenu`; `UICreativePowersMenu.cs` for the page; `Player.cs` 5083-5095 for `ToggleCreativeMenu`;
//! `CreativePowerManager.cs` 90-104 for the power registration order).
//!
//! What this module does: the page's open state (`Main.CreativeMenu.Enabled`, client-kept here: the host does not send it), the
//! toggle (`ToggleMenu`: the flip, sound 12, and the close of the page), the gate that clears `Enabled` for a non-creative player
//! (`CreativeUI.Update`), the page itself (`trs_ui::creative_powers_menu`, owned by a `UserInterface` so the mouse goes through the
//! same dispatch as the other pages), the clicks of the power and category buttons, and the page's draw of its strips, buttons and
//! icons. A power click becomes the kind 21 `SET_POWER` record through `senders::set_power_from_out` (the host runs the power's
//! own checks, `CALL 630`-style, and declines in multiplayer until step 13).
//!
//! The grid of the infinite items: its entries come from the research rows ([`entries`]); a click on a cell is the caller's
//! (`slot_clicks`, context 29). Not built: the gamepad's link points.
//!
//! The page's clock: the `UserInterface` click guard (200 ms after a state change) counts down with `elapsed_ms`, so this module
//! advances one game tick (1000 / 60 ms) per update, as `achievements_client` does.

use std::collections::HashMap;

use terraria_rs::player::power_cmd::PowerWord;
use trs_render::ui::{UiBatch, UiError};
use trs_ui::creative_powers_helper::{PowerButtonKind, PowerValue, UnlockState, ICON_SHEET};
use trs_ui::creative_powers_menu::{
    self as cpm, Click, CreativeMenuNodes, CreativeMenuOut, MenuInput, MenuState, PowerButtonInput, PowersInput, SubcategoryInput, Tree,
};
use trs_ui::draw::{draw_tree, Assets, DrawInput};
use trs_ui::input::MouseKind;
use trs_ui::sliders::OUR_FAVORITE_COLOR;
use trs_ui::textdraw::TextFonts;
use trs_ui::widgets::Widget;
use trs_ui::tree::{ElementTree, NodeId};
use trs_ui::user_interface::{FrameInput, UserInterface};

use crate::audio_adapt::ui_sound;
use crate::creative_sliders::{self, SliderPanel};
use crate::ui_panels::{group_button, panel};
use crate::creative_feed::{HostCreativeFeed, HostPower, HostResearch, POWER_COUNT};
use crate::senders::{sacrifice_from_out, set_power_from_out};
use terraria_rs::player::sacrifice_cmd::SacrificeWord;
use trs_ui::creative_infinite::{self, InfiniteNodes, InfiniteOut, InfiniteState, InfiniteTexts, InfiniteInput};
use trs_ui::creative_sacrifice::{SacrificeOut, SacrificeRequest, SacrificeResult, SacrificeView};
use crate::sound_effects::FxSound;
use crate::text_entry::{EntryKey, EntryTarget, TextEntry, SEED_BOX_NO_LIMIT};
use trs_ui::creative_item_filters::ItemEntry;
use trs_ui::creative_item_grid::GridOut;
use terraria_rs::player::PlayerLocalCommand;

/// `SoundEngine.PlaySound(12)`: `ToggleMenu`'s sound (Player and CreativeUI).
pub const SOUND_TOGGLE: i32 = 12;
/// The toggle powers (`ASharedTogglePower` and `APerPlayerTogglePower`): 0, 5, 9, 10, 11, 13 (plan 70 8g table).
const TOGGLE_IDS: [u16; 6] = [POWER_FREEZE_TIME, POWER_GODMODE, POWER_FREEZE_RAIN, POWER_FREEZE_WIND, POWER_FAR_PLACEMENT, POWER_STOP_BIOME_SPREAD];
/// One game tick in milliseconds.
const TICK_MS: f64 = 1000.0 / 60.0;

/// The power ids (the registration order of `CreativePowerManager.Initialize`, `CreativePowerManager.cs` 90-104; plan 70 8g table).
pub const POWER_FREEZE_TIME: u16 = 0;
pub const POWER_START_DAY: u16 = 1;
pub const POWER_START_NOON: u16 = 2;
pub const POWER_START_NIGHT: u16 = 3;
pub const POWER_START_MIDNIGHT: u16 = 4;
pub const POWER_GODMODE: u16 = 5;
pub const POWER_WIND_STRENGTH: u16 = 6;
pub const POWER_RAIN_STRENGTH: u16 = 7;
pub const POWER_TIME_RATE: u16 = 8;
pub const POWER_FREEZE_RAIN: u16 = 9;
pub const POWER_FREEZE_WIND: u16 = 10;
pub const POWER_FAR_PLACEMENT: u16 = 11;
pub const POWER_DIFFICULTY: u16 = 12;
pub const POWER_STOP_BIOME_SPREAD: u16 = 13;
pub const POWER_SPAWN_RATE: u16 = 14;

/// The icon cells of `CreativePowersHelper.CreativePowerIconLocations` (`CreativePowersHelper.cs` 16-60, by name).
const ICON_DIFFICULTY: [i32; 2] = [4, 0];
const ICON_GODMODE: [i32; 2] = [6, 0];
const ICON_BLOCK_RANGE: [i32; 2] = [7, 0];
const ICON_STOP_BIOME: [i32; 2] = [8, 0];
const ICON_SPAWN_RATE: [i32; 2] = [9, 0];
const ICON_FREEZE_TIME: [i32; 2] = [10, 0];
const ICON_DAWN: [i32; 2] = [11, 0];
const ICON_NOON: [i32; 2] = [12, 0];
const ICON_DUSK: [i32; 2] = [13, 0];
const ICON_MIDNIGHT: [i32; 2] = [14, 0];
const ICON_WIND: [i32; 2] = [15, 0];
const ICON_WIND_FREEZE: [i32; 2] = [16, 0];
const ICON_RAIN: [i32; 2] = [17, 0];
const ICON_RAIN_FREEZE: [i32; 2] = [18, 0];
const ICON_TIME_RATE: [i32; 2] = [19, 0];

/// The start values of a new world's powers, as the page is built without host state (see the module doc). The toggles are off,
/// the shared sliders start at 0 (`ASharedSliderPower` has no default of its own here), and the per-player spawn-rate slider starts
/// at `_sliderDefaultValue` 0.5 (`CreativePowers.cs` 1603). Every power is unlocked and permitted: in single player the host alone
/// decides (`CreativePowersHelper.IsAvailableForPlayer`, netMode 0), and `GetIsUnlocked()` is true for all of them.
pub fn unfed_powers() -> PowersInput {
    let unlock = UnlockState { unlocked: true, permission_ok: true };
    let toggle = |id: u16, icon: [i32; 2]| PowerButtonInput {
        power_id: id,
        kind: PowerButtonKind::Toggle,
        icon: Some(icon),
        selected: false,
        on_click: PowerValue::Flag(true),
        unlock,
    };
    let simple = |id: u16, icon: [i32; 2]| PowerButtonInput {
        power_id: id,
        kind: PowerButtonKind::Simple,
        icon: Some(icon),
        selected: false,
        on_click: PowerValue::Flag(true),
        unlock,
    };
    let slider = |id: u16, icon: [i32; 2], value: f32| SubcategoryInput { power_id: id, icon: Some(icon), slider_value: value, unlock };
    PowersInput {
        stop_biome_spread: vec![toggle(POWER_STOP_BIOME_SPREAD, ICON_STOP_BIOME)],
        difficulty: slider(POWER_DIFFICULTY, ICON_DIFFICULTY, 0.0),
        freeze_time: vec![toggle(POWER_FREEZE_TIME, ICON_FREEZE_TIME)],
        start_day: vec![simple(POWER_START_DAY, ICON_DAWN)],
        start_noon: vec![simple(POWER_START_NOON, ICON_NOON)],
        start_night: vec![simple(POWER_START_NIGHT, ICON_DUSK)],
        start_midnight: vec![simple(POWER_START_MIDNIGHT, ICON_MIDNIGHT)],
        modify_time_rate: slider(POWER_TIME_RATE, ICON_TIME_RATE, 0.0),
        modify_wind: slider(POWER_WIND_STRENGTH, ICON_WIND, 0.0),
        freeze_wind: vec![toggle(POWER_FREEZE_WIND, ICON_WIND_FREEZE)],
        modify_rain: slider(POWER_RAIN_STRENGTH, ICON_RAIN, 0.0),
        freeze_rain: vec![toggle(POWER_FREEZE_RAIN, ICON_RAIN_FREEZE)],
        godmode: vec![toggle(POWER_GODMODE, ICON_GODMODE)],
        far_placement: vec![toggle(POWER_FAR_PLACEMENT, ICON_BLOCK_RANGE)],
        spawn_rate_per_player: slider(POWER_SPAWN_RATE, ICON_SPAWN_RATE, 0.5),
    }
}

/// The page's input: [`unfed_powers`], the tooltips elaborated (`ShouldPowersBeElaborated` is a client setting, false by default in
/// vanilla's `CreativePowerSettings`), and no teammate unlocks (the items feed is owed).
pub fn menu_input() -> MenuInput {
    MenuInput { powers: unfed_powers(), elaborated: false, teammate_unlocks: false, summon: [false; 2] }
}

const SUMMON_HEADS: [&str; 2] = ["Images/NPC_Head_1", "Images/NPC_Head_Boss_7"];

/// `ItemSlot.Context.CreativeSacrifice`.
pub const RESEARCH_SLOT: i32 = 30;

/// The sacrifice page's view of the slot (`GetSacrificeNumbers`, `Main.mouseItem.IsAir`): the slot's item and stack from the feed, and
/// the research row of that item (have and the catalog's total). An item without a row has no catalog cap (`numbers_ok` false).
/// The host's mouse item is not on the client: `mouse_item_air` is true (named in the module doc).
pub fn sacrifice_view(research: &[HostResearch], slot_item: i32, slot_stack: i32) -> SacrificeView {
    if slot_item == 0 {
        return SacrificeView { item_id_checked: 0, amount_have: 0, amount_needed: 0, slot_stack: 0, numbers_ok: false, mouse_item_air: true };
    }
    let row = research.iter().find(|r| r.item as i32 == slot_item);
    SacrificeView {
        item_id_checked: slot_item,
        amount_have: row.map_or(0, |r| r.have),
        amount_needed: row.map_or(0, |r| r.needed),
        slot_stack,
        numbers_ok: row.is_some(),
        mouse_item_air: true,
    }
}

/// The five powers with a bar.
fn slider_inputs(p: &mut PowersInput) -> [&mut SubcategoryInput; 5] {
    [&mut p.difficulty, &mut p.modify_time_rate, &mut p.modify_wind, &mut p.modify_rain, &mut p.spawn_rate_per_player]
}

/// The name key of a power (`_powerNameKey`, `GetButtonTextKey`) and what its button adds to it: a switch, a bar or nothing.
const POWER_KEYS: [(&str, [&str; 2]); 15] = {
    const SWITCH: [&str; 2] = ["_Disabled", "_Enabled"];
    const BAR: [&str; 2] = ["_Closed", "_Opened"];
    const PLAIN: [&str; 2] = ["", ""];
    [
        ("FreezeTime", SWITCH),
        ("StartDayImmediately", PLAIN),
        ("StartNoonImmediately", PLAIN),
        ("StartNightImmediately", PLAIN),
        ("StartMidnightImmediately", PLAIN),
        ("Godmode", SWITCH),
        ("ModifyWindDirectionAndStrength", BAR),
        ("ModifyRainPower", BAR),
        ("ModifyTimeRate", BAR),
        ("FreezeRainPower", SWITCH),
        ("FreezeWindDirectionAndStrength", SWITCH),
        ("InfinitePlacementRange", SWITCH),
        ("DifficultySlider", BAR),
        ("StopBiomeSpread", SWITCH),
        ("NPCSpawnRateSlider", BAR),
    ]
};


/// The sparks' offsets: two uniform values in -1 to 1 from a small generator (vanilla's `NextVector2Circular(4, 3)` is not reproduced;
/// the burst is cosmetic and the sparks differ from vanilla's random draw).
fn spark_offset(seed: &mut u64) -> [f32; 2] {
    let mut next = || {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((*seed >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    };
    [next(), next()]
}

/// Plan 72, 10a.9 part 3 item 1: the host's power state over the page's inputs (the creative feed, 0x8E). Each power's unlock is
/// `GetIsUnlocked()` and its permission (`IsAvailableForPlayer` for the host, the local player, is permission 1 or 2); a toggle's
/// selection is the host's `Enabled` (or the local player's per-player value); a slider's value is the host's cache. The power id
/// is the index of `host` (the registration order of `CreativePowerManager`).
pub fn apply_host(input: &mut PowersInput, host: &[HostPower]) {
    let unlock = |h: HostPower| UnlockState { unlocked: h.unlocked, permission_ok: h.permission >= 1 };
    for list in [
        &mut input.stop_biome_spread,
        &mut input.freeze_time,
        &mut input.start_day,
        &mut input.start_noon,
        &mut input.start_night,
        &mut input.start_midnight,
        &mut input.freeze_wind,
        &mut input.freeze_rain,
        &mut input.godmode,
        &mut input.far_placement,
    ] {
        for p in list.iter_mut() {
            let h = host[p.power_id as usize];
            p.unlock = unlock(h);
            if p.kind == PowerButtonKind::Toggle {
                p.selected = h.on;
            }
        }
    }
    for s in [&mut input.difficulty, &mut input.modify_time_rate, &mut input.modify_wind, &mut input.modify_rain, &mut input.spawn_rate_per_player] {
        let h = host[s.power_id as usize];
        s.unlock = unlock(h);
        s.slider_value = h.value;
    }
}

/// The page while it is open: the element tree with its `UserInterface`, the element ids, the menu's client-kept state.
struct Page {
    ui: UserInterface,
    root: NodeId,
    nodes: CreativeMenuNodes,
    state: MenuState,
    input: MenuInput,
    /// The infinite items window (plan 72, 10a.9 part 3 item 2): its state and nodes, built on the window element at open. Only the
    /// research page (the sacrifice panel) is fed and drawn; the items grid is not (named in the module doc).
    infinite: Option<(InfiniteState, InfiniteNodes)>,
    sliders: Vec<SliderPanel>,
    left_was: bool,
}

/// A sacrifice request sent (kind 22) and not yet seen in the feed: the slot's stack before it, and the ticks waited.
#[derive(Clone, Copy, Debug)]
struct PendingSacrifice {
    req: SacrificeRequest,
    slot_before: i32,
    ticks: u32,
}

/// What one update produced for the caller: the kind 21 records to queue, the mouse-interface flag of the hovered strips, and
/// the category tooltip keys (not drawn here).
#[derive(Default)]
pub struct CreativeOuts {
    pub records: Vec<PlayerLocalCommand>,
    pub mouse_interface: bool,
    pub mouse_text: Vec<String>,
    /// A summon button was clicked; true: that for enemies.
    pub summon: Option<bool>,
}

/// The client's creative powers page and its open state.
#[derive(Default)]
pub struct CreativeClient {
    /// The pointer was on the menu's button (`Main.CreativeMenuMouseOver`).
    button_over: bool,
    /// `Main.CreativeMenu.Enabled`, kept by the client (the host does not send it; see the module doc).
    enabled: bool,
    page: Option<Page>,
    /// The client-kept selection of the toggle buttons, by power id (the value a click sends is its negation). Plan 72, 10a.9 part
    /// 3: the host's state (the creative feed, `feed`) overwrites it every tick.
    toggles: HashMap<u16, bool>,
    /// The tree's current options survive a close, as vanilla's `MenuTree.CurrentOption` does.
    menu_state: MenuState,
    fx: Vec<FxSound>,
    clock_ms: f64,
    /// The host's power state (`CreativePowerManager`, the 15 powers in id order) from the creative feed (0x8E); empty until the
    /// first feed (the page then shows the unfed start values).
    powers: Vec<HostPower>,
    /// The world is a Journey world (`Main.IsJourneyMode`), from the feed: the facts of a kind 21 record.
    journey: bool,
    /// The sacrifice research rows of the host (the feed sends them when they change; kept between sends), for the sacrifice page.
    research: Vec<HostResearch>,
    /// The screen and UI scale of the last open (the page is rebuilt on the same screen when the host state changes).
    screen: [f32; 2],
    ui_scale: f32,
    /// The sacrifice slot's item type and stack, from the feed (every tick; 0 for air).
    slot_item: i32,
    slot_stack: i32,
    /// Counts the research sends: the infinite window's `LastEditId` (a change refreshes its contents).
    research_edit: i32,
    /// The sacrifice request sent and not yet answered by the feed.
    pending: Option<PendingSacrifice>,
    /// The texts of the page by language key, taken when it opens.
    texts: HashMap<String, String>,
    /// Slider values sent and not yet seen in the feed, with the frames waited.
    sent: HashMap<u16, (f32, u32)>,
    /// The world's wind and strongest rain, for the texts over their bars.
    pub weather: [f32; 2],
    /// Which of the summon buttons are there (Quality of Life); set before the page opens.
    pub summon: [bool; 2],
    /// The grid's items (`ForEachItemWithResearchProgress`), those researched since the last look at them, and the recipes' materials.
    entries: Vec<ItemEntry>,
    newly: std::collections::BTreeSet<i32>,
    pub materials: std::collections::BTreeSet<i32>,
    /// The names and lines of an item, in the language of the moment.
    names: HashMap<i32, (String, Vec<String>)>,
    /// What stays of the grid when the page is built anew: the filters, the search, where it is scrolled to.
    kept: Option<(trs_ui::creative_filters::FilterSet, String, f32)>,
    /// The search box while it takes the typed text, and what it held before.
    entry: Option<(TextEntry, String)>,
    /// The name of the filter under the pointer.
    pub tab_text: Option<String>,
    /// The cell under the pointer: its context and item.
    cell: Option<(i32, i32)>,
    /// The sparks' random state (the burst's offsets, `Main.rand.NextVector2Circular`, as a small generator).
    rng: u64,
}

fn frame(mouse: [f32; 2], left: bool, total_ms: f64, elapsed_ms: f64) -> FrameInput {
    FrameInput { mouse, left, right: false, scroll: crate::wheel::delta(), total_ms, elapsed_ms, game_menu: false, ignore_mouse_interface: false }
}

impl CreativeClient {
    /// Whether the page is open (`Enabled`).
    pub fn is_open(&self) -> bool {
        self.enabled
    }

    /// Takes the page's texts in the language of the moment (before `toggle`).
    pub fn learn(&mut self, lookup: &dyn Fn(&str) -> String) {
        let mut keys: Vec<String> = creative_sliders::KEYS.iter().map(|k| k.to_string()).collect();
        keys.extend(["CreativePowers.ConfirmInfiniteItemSacrifice", "CreativePowers.ResearchButtonTooltip", "UI.PlayerNameSlot"].map(String::from));
        keys.extend(trs_ui::creative_item_filters::window_filter_set([1, 1]).available.into_iter().map(|f| f.display_key));
        for c in ["InfiniteItemsCategory", "ResearchItemsCategory", "TimeCategory", "WeatherCategory", "PersonalCategory"] {
            keys.extend(["Opened", "Closed"].map(|s| format!("CreativePowers.{c}{s}")));
        }
        for (name, ends) in POWER_KEYS {
            keys.extend(ends.map(|e| format!("CreativePowers.{name}{e}")));
            keys.push(format!("CreativePowers.{name}_Unlock"));
        }
        self.texts = keys.into_iter().map(|k| (lookup(&k), k)).map(|(v, k)| (k, v)).collect();
    }

    fn text(&self, key: &str) -> String {
        self.texts.get(key).cloned().unwrap_or_default()
    }

    /// The infinite window's texts.
    fn infinite_texts(&self) -> InfiniteTexts {
        InfiniteTexts { search_placeholder: self.text("UI.PlayerNameSlot"), confirm_label: self.text("CreativePowers.ConfirmInfiniteItemSacrifice") }
    }

    /// The effect sounds queued since the last call, taken.
    pub fn take_fx(&mut self) -> Vec<FxSound> {
        std::mem::take(&mut self.fx)
    }

    /// `ToggleCreativeMenu` (`Player.cs` 5083-5095) for the local player, when the player is creative and alive and the menu is
    /// not blocked (`CreativeUI.Blocked`: the caller's). The inventory branch of vanilla (open the inventory first when it is shut)
    /// is the caller's: `Main.playerInventory` is not in the client's state yet (plan 72 10a.9b blocker 1). Returns false when the
    /// toggle does nothing.
    pub fn toggle(&mut self, screen: [f32; 2], ui_scale: f32, assets: &Assets, creative_player: bool, dead: bool, blocked: bool) -> bool {
        if dead || !creative_player || blocked {
            return false;
        }
        self.enabled = !self.enabled;
        self.fx.push(FxSound::Legacy(ui_sound(SOUND_TOGGLE)));
        self.screen = screen;
        self.ui_scale = ui_scale;
        if self.enabled {
            self.open_page(screen, ui_scale, assets);
        } else {
            self.drop_page();
        }
        true
    }

    /// The page goes; what the grid showed is kept for the next one.
    fn drop_page(&mut self) {
        self.keep_grid();
        (self.page, self.entry, self.cell) = (None, None, None);
    }

    fn keep_grid(&mut self) {
        if let Some((st, nd, tree)) = self.page.as_ref().and_then(|p| p.infinite.as_ref().map(|(st, nd)| (st, nd, &p.ui.tree))) {
            let at = if let Widget::Scrollbar(s) = &tree.get(nd.scrollbar).widget { s.view_position } else { 0.0 };
            self.kept = Some((st.filters.clone(), st.search.clone(), at));
        }
    }

    /// The names of the researched items not named yet (`Item.Name` and its tooltip's lines), then the grid's entries.
    pub fn learn_items(&mut self, named: &dyn Fn(i32) -> (String, Vec<String>)) {
        let missing: Vec<i32> = self.research.iter().map(|r| r.item as i32).filter(|t| !self.names.contains_key(t)).collect();
        if missing.is_empty() && !self.entries.is_empty() {
            return;
        }
        for t in missing {
            self.names.insert(t, named(t));
        }
        self.make_entries();
        self.research_edit = self.research_edit.wrapping_add(1);
    }

    fn make_entries(&mut self) {
        self.entries = self.research.iter().filter(|r| r.have > 0).filter_map(|r| {
            let t = r.item as i32;
            let (name, lines) = self.names.get(&t)?;
            let e = entry(r, name, lines, self.materials.contains(&t))?;
            Some(ItemEntry { newly_researched: self.newly.contains(&t), ..e })
        }).collect();
    }

    /// The search box takes the keys.
    pub fn text_input_wanted(&self) -> bool {
        self.entry.is_some()
    }

    /// The typed text of the frame for the search box: Enter keeps it, Escape brings back what was there.
    pub fn feed_text(&mut self, typed: &str, keys: &[u32]) {
        let Some((mut e, before)) = self.entry.take() else { return };
        let text = match crate::text_entry::feed(&mut e, typed, keys) {
            Some(EntryKey::Cancel) => before,
            Some(EntryKey::Submit) => e.text,
            None => {
                let text = e.text.clone();
                self.entry = Some((e, before));
                text
            }
        };
        self.set_search(&text);
    }

    fn set_search(&mut self, text: &str) {
        let (placeholder, writing) = (self.text("UI.PlayerNameSlot"), self.entry.is_some());
        let Some(p) = self.page.as_mut() else { return };
        let Some((st, nd)) = p.infinite.as_mut() else { return };
        if st.search != text {
            creative_infinite::set_search(&mut p.ui.tree, nd, st, &self.entries, text);
        }
        trs_ui::bestiary_screen::show_search_in(&mut p.ui.tree, nd.search, nd.search_text, text, &placeholder);
        if let Widget::TextBox(b) = &mut p.ui.tree.get_mut(nd.search_text).widget {
            b.show_input_ticker = writing;
        }
    }

    /// What the research slot holds.
    pub fn slot_stack(&self) -> i32 {
        self.slot_stack
    }

    /// The cell under the pointer: context 29 (its item can be taken) or 34, or the research slot (30), and the item.
    pub fn cell(&self) -> Option<(i32, i32)> {
        self.cell.filter(|_| self.enabled)
    }

    /// The research page is shown (`IsShowingResearchMenu`).
    pub fn research_page(&self) -> bool {
        self.page.as_ref().and_then(|p| Some((p, p.infinite.as_ref()?))).is_some_and(|(p, (st, nd))| st.show_sacrifices && cpm::is_attached(&p.ui.tree, nd.window, p.nodes.container))
    }

    /// `CreativeUI.DrawToggleButton`: the button below the inventory. True while the pointer is on it; the click is the caller's.
    pub fn button(&mut self, batch: &mut UiBatch, assets: &Assets, mouse: [f32; 2], screen_height: i32) -> Result<bool, UiError> {
        let sheet = assets.get("Images/UI/Creative/Journey_Toggle");
        // `inventoryScale` is 0.85 here.
        let at = [if screen_height < 650 && self.enabled { 28.0 + 52.0 * 0.85 } else { 28.0 }, 267.0];
        let over = (0..2).all(|i| mouse[i] >= at[i] && mouse[i] < at[i] + sheet.size[i] as f32);
        for name in std::iter::once("Images/UI/Creative/Journey_Toggle").chain(over.then_some("Images/UI/Creative/Journey_Toggle_MouseOver")) {
            let t = assets.get(name);
            if t.size != [0, 0] {
                batch.draw_at(t.id, t.size, None, at, [255; 4], 0.0, [0.0; 2], [1.0, 1.0], 0, 0.0)?;
            }
        }
        if over != std::mem::replace(&mut self.button_over, over) && over {
            self.fx.push(FxSound::Legacy(ui_sound(12)));
        }
        Ok(over)
    }

    /// `CreativeUI.Update`: `Enabled` is cleared for a player who is not creative (the page closes; no sound, as vanilla).
    pub fn gate(&mut self, creative_player: bool) {
        if !creative_player && self.enabled {
            self.enabled = false;
            self.drop_page();
        }
    }

    /// `CloseMenu` (the caller's: a dialog, a death, a chat): the page closes with no sound.
    pub fn close(&mut self) {
        if self.enabled {
            self.enabled = false;
            self.drop_page();
        }
    }

    /// Plan 72, 10a.9 part 3 item 1: the host's creative feed of the tick (0x8E). The power state (on, unlock, permission and slider
    /// value of each power), the Journey flag and the research rows (kept when the tick sent none) are stored; the toggles follow the
    /// host; an open page is rebuilt when the state it shows differs. `None` (no feed this tick) changes nothing.
    pub fn feed(&mut self, f: Option<&HostCreativeFeed>, assets: &Assets) {
        if let Some(f) = f {
            if f.powers.len() == POWER_COUNT {
                self.powers = f.powers.clone();
            }
            self.journey = f.journey;
            if let Some(r) = &f.research {
                // `_newlyUnlocked`: what was finished while this game is on.
                let full: std::collections::BTreeSet<u16> = self.research.iter().filter(|r| r.have >= r.needed).map(|r| r.item).collect();
                // With the option for all items thousands come at a time: those are no news.
                let more = r.iter().filter(|r| r.have >= r.needed).count().saturating_sub(full.len());
                if !self.research.is_empty() && more < 1000 {
                    self.newly.extend(r.iter().filter(|r| r.have >= r.needed && !full.contains(&r.item)).map(|r| r.item as i32));
                }
                self.research = r.clone();
                self.make_entries();
                self.research_edit = self.research_edit.wrapping_add(1);
            }
            self.slot_item = f.slot_item;
            self.slot_stack = f.slot_stack;
            for id in TOGGLE_IDS {
                if let Some(h) = self.powers.get(id as usize) {
                    self.toggles.insert(id, h.on);
                }
            }
            self.resolve_pending();
        }
        let powers = &self.powers;
        self.sent.retain(|id, (v, n)| {
            *n += 1;
            *n < 30 && powers.get(*id as usize).is_some_and(|h| h.value != *v)
        });
        let mut want = self.current_input();
        if let Some(p) = self.page.as_mut() {
            // A bar's own movement does not build the page anew.
            for (old, new) in slider_inputs(&mut p.input.powers).into_iter().zip(slider_inputs(&mut want.powers)) {
                old.slider_value = new.slider_value;
            }
            for s in &p.sliders {
                if let (Widget::VerticalSlider(bar), Some(h)) = (&mut p.ui.tree.get_mut(s.bar).widget, self.powers.get(s.power_id as usize)) {
                    bar.value = self.sent.get(&s.power_id).map_or(h.value, |v| v.0);
                }
            }
        }
        let differs = self.page.as_ref().map_or(false, |p| p.input.powers != want.powers);
        if differs {
            let (screen, scale) = (self.screen, self.ui_scale);
            self.open_page(screen, scale, assets);
        }
    }

    /// The sacrifice answer: the host consumed the slot's stack (the feed's slot falls by the amount taken), so the reply is read from
    /// the stack change of the feed after the request. Waits up to 3 ticks for the change (the host may run the command a tick later);
    /// no change in that time is `CannotSacrifice`. The research total is the request's have plus the amount taken.
    fn resolve_pending(&mut self) {
        let Some(mut pen) = self.pending else { return };
        pen.ticks += 1;
        let taken = (pen.slot_before - self.slot_stack).max(0);
        if taken == 0 && pen.ticks < 3 {
            self.pending = Some(pen);
            return;
        }
        self.pending = None;
        let have = pen.req.amount_have + taken;
        let result = if taken == 0 {
            SacrificeResult::CannotSacrifice
        } else if have >= pen.req.amount_needed {
            SacrificeResult::SacrificedAndDone
        } else {
            SacrificeResult::SacrificedButNotDone
        };
        if let Some((st, _)) = self.page.as_mut().and_then(|p| p.infinite.as_mut()) {
            creative_infinite::apply_sacrifice_result(st, pen.req, result, taken);
        }
    }

    /// Routes one out of the infinite window: the sacrifice request becomes the kind 22 record (and the pending answer), its sounds and
    /// tooltips go to the page's outs, and the mouse interface flag is kept. The grid and search outs are not built (named).
    fn route_infinite(&mut self, o: InfiniteOut, out: &mut CreativeOuts) {
        match o {
            InfiniteOut::MouseInterface => out.mouse_interface = true,
            InfiniteOut::Sacrifice(SacrificeOut::Request(req)) => {
                let w = SacrificeWord { window_open: self.enabled, click: true, journey: self.journey, research_page: true, numbers_ok: true, count_fits: true };
                if let Some(rec) = sacrifice_from_out(&SacrificeOut::Request(req), w) {
                    out.records.push(rec);
                    self.pending = Some(PendingSacrifice { req, slot_before: self.slot_stack, ticks: 0 });
                }
            }
            InfiniteOut::Sacrifice(SacrificeOut::Sound(id)) => self.fx.push(FxSound::Legacy(ui_sound(id as i32))),
            InfiniteOut::Sacrifice(SacrificeOut::MouseText { key }) => out.mouse_text = vec![self.text(&key)],
            InfiniteOut::SearchOpen if self.entry.is_none() => {
                let before = self.page.as_ref().and_then(|p| p.infinite.as_ref()).map(|(st, _)| st.search.clone()).unwrap_or_default();
                self.entry = Some((TextEntry { target: EntryTarget::BestiarySearch, title: String::new(), text: before.clone(), max_units: SEED_BOX_NO_LIMIT }, before.clone()));
                self.set_search(&before);
            }
            InfiniteOut::SearchCleared => {
                if let Some((e, _)) = &mut self.entry {
                    e.text.clear();
                }
                self.set_search("");
            }
            _ => {}
        }
    }

    /// The journey flag of the last feed (`Main.IsJourneyMode`): the page's kind 21 facts.
    pub fn journey(&self) -> bool {
        self.journey
    }

    /// The sacrifice research rows of the host (the last feed that sent them).
    pub fn research(&self) -> &[HostResearch] {
        &self.research
    }

    /// The page's input: the unfed start values, the host's state over them once a feed came, and the toggles' selection (the
    /// client-kept value, which the feed overwrites with the host's on each tick that sends one).
    fn current_input(&self) -> MenuInput {
        let mut input = MenuInput { summon: self.summon, ..menu_input() };
        if self.powers.len() == POWER_COUNT {
            apply_host(&mut input.powers, &self.powers);
        }
        for list in [&mut input.powers.freeze_time, &mut input.powers.stop_biome_spread, &mut input.powers.freeze_wind, &mut input.powers.freeze_rain, &mut input.powers.godmode, &mut input.powers.far_placement] {
            for p in list.iter_mut() {
                p.selected = self.toggles.get(&p.power_id).copied().unwrap_or(false);
            }
        }
        input
    }

    fn open_page(&mut self, screen: [f32; 2], ui_scale: f32, assets: &Assets) {
        self.keep_grid();
        let input = self.current_input();
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("CreativePowersState");
        {
            let e = tree.get_mut(root);
            e.width = trs_ui::style::StyleDimension::from_pixels(screen[0]);
            e.height = trs_ui::style::StyleDimension::from_pixels(screen[1]);
        }
        let (nodes, outs) = cpm::open(&mut tree, assets, root, &input, &self.menu_state);
        let sliders = nodes.sliders.iter().map(|s| creative_sliders::dress(&mut tree, assets, s.node, s.power_id, s.value, &self.texts)).collect();
        // The infinite window's content (the sacrifice panel is its research page; the items grid waits for the item records).
        let view = sacrifice_view(&self.research, self.slot_item, self.slot_stack);
        let window_input = InfiniteInput { tracker_id: 1, last_edit_id: self.research_edit, progress: &self.entries, sacrifice: view };
        let mut infinite = creative_infinite::build(&mut tree, assets, nodes.window, &window_input, &self.infinite_texts());
        // The confirm button takes the click (the window's own listens are not set by the build).
        tree.get_mut(infinite.1.sacrifice_nodes.confirm).listens |= MouseKind::LeftClick.bit();
        let (st, nd) = &mut infinite;
        for o in &outs {
            if let CreativeMenuOut::InfinitePage(pg) = o {
                creative_infinite::set_page(st, *pg);
            }
        }
        let mut scrolled = 0.0;
        if let Some((filters, search, at)) = self.kept.clone() {
            (st.filters, st.search, scrolled) = (filters, search, at);
            creative_infinite::update_contents(&mut tree, nd, st, &self.entries);
        }
        for t in &nd.filters.tabs {
            tree.get_mut(*t).listens |= MouseKind::LeftClick.bit() | MouseKind::MouseOver.bit();
        }
        for n in [nd.panel, nd.list, nd.grid] {
            tree.get_mut(n).listens |= MouseKind::ScrollWheel.bit();
        }
        tree.recalculate(root);
        if let Widget::Scrollbar(s) = &mut tree.get_mut(nd.scrollbar).widget {
            s.set_view_position(scrolled);
        }
        // The elements that take the mouse: the buttons (click and hover) and the strips (hover, `_hovered`). Vanilla's `event != null`
        // checks are these listens bits.
        let hover = MouseKind::MouseOver.bit() | MouseKind::MouseOut.bit();
        for b in &nodes.buttons {
            tree.get_mut(b.node).listens |= MouseKind::LeftClick.bit() | hover;
        }
        for s in [nodes.main_strip, nodes.time_strip, nodes.weather_strip, nodes.personal_strip] {
            tree.get_mut(s.strip).listens |= hover;
        }
        let mut ui = UserInterface::new(tree);
        ui.set_state(Some(root), &frame([0.0, 0.0], false, self.clock_ms, 0.0));
        self.page = Some(Page { ui, root, nodes, state: self.menu_state, input, infinite: Some(infinite), sliders, left_was: true });
        let search = self.kept.as_ref().map(|k| k.1.clone()).unwrap_or_default();
        self.set_search(&search);
    }

    /// The page's update for this frame: the clock, the hovers and clicks of the tree, and the out events. Each power click becomes
    /// a kind 21 record (`set_power_from_out`); the option clicks re-order the strips (`refresh_order`). `word` gives the facts of
    /// the record (the window is open, the permission, the journey mode).
    pub fn update(&mut self, mouse: [f32; 2], left: bool, journey: bool) -> CreativeOuts {
        self.clock_ms += TICK_MS;
        let mut out = CreativeOuts::default();
        let Some(p) = self.page.as_mut() else { return out };
        let word = PowerWord { window_open: self.enabled, click: false, permitted: true, journey };
        p.ui.events.clear();
        p.ui.update(&frame(mouse, left, self.clock_ms, TICK_MS));
        let events = std::mem::take(&mut p.ui.events);
        let mut reorder = false;
        // The infinite window's outs (routed after the page's borrow ends) and the pages the strips chose (`InfinitePage`).
        let mut infinite_outs: Vec<InfiniteOut> = Vec::new();
        let mut pages: Vec<cpm::InfinitePage> = Vec::new();
        let mut sets: Vec<(u16, f32)> = p.ui.tree.sliders.sets.drain(..).filter_map(|(id, v)| p.sliders.iter().find(|s| s.bar == id).map(|s| (s.power_id, v))).collect();
        self.fx.extend(p.ui.tree.sounds.drain(..).map(|n| FxSound::Legacy(ui_sound(n))));
        for ev in &events {
            // The marks beside the bars: a click sets their value; the pointer lights the texts (sound 12 each time).
            if let Some((id, m)) = p.sliders.iter().find_map(|s| s.marks.iter().find(|m| m.node == ev.listening).map(|m| (s.power_id, *m))) {
                if ev.kind == MouseKind::LeftClick {
                    sets.push((id, m.value));
                } else if let Widget::Text(t) = &mut p.ui.tree.get_mut(m.node).widget {
                    t.shadow_color = if ev.kind == MouseKind::MouseOver { OUR_FAVORITE_COLOR } else { [0, 0, 0, 255] };
                }
                self.fx.push(FxSound::Legacy(ui_sound(12)));
                continue;
            }
            // The mouse lands on the deepest element (a button's icon child is the hit), so the events are mapped to the
            // button or strip above it.
            let node = ev.listening;
            let strips = [p.nodes.main_strip.strip, p.nodes.time_strip.strip, p.nodes.weather_strip.strip, p.nodes.personal_strip.strip];
            let over_strip = strips.iter().any(|s| within(&p.ui.tree, node, *s));
            match ev.kind {
                MouseKind::MouseOver if p.infinite.as_ref().is_some_and(|(_, nd)| nd.filters.tabs.contains(&node)) => self.fx.push(FxSound::Legacy(ui_sound(12))),
                MouseKind::LeftClick => {
                    // The infinite window (the sacrifice panel's confirm and the window's own elements) takes the click first.
                    if let Some((st, nd)) = p.infinite.as_mut() {
                        if within(&p.ui.tree, node, nd.window) {
                            let view = sacrifice_view(&self.research, self.slot_item, self.slot_stack);
                            let input = InfiniteInput { tracker_id: 1, last_edit_id: self.research_edit, progress: &self.entries, sacrifice: view };
                            // The hit may be the button's child (its label or icon): the button above it is the target.
                            let target = if within(&p.ui.tree, node, nd.sacrifice_nodes.confirm) { nd.sacrifice_nodes.confirm } else { node };
                            let cancel = p.ui.tree.get(nd.search_box).children().last().copied().unwrap_or(nd.search_box);
                            let target = if st.show_sacrifices {
                                target
                            } else if within(&p.ui.tree, node, cancel) {
                                self.fx.push(FxSound::Legacy(ui_sound(if st.search.is_empty() { 12 } else { 11 })));
                                cancel
                            } else if within(&p.ui.tree, node, nd.search) {
                                nd.search
                            } else if let Some(t) = nd.filters.tabs.iter().find(|t| within(&p.ui.tree, node, **t)) {
                                self.fx.push(FxSound::Legacy(ui_sound(12)));
                                *t
                            } else {
                                target
                            };
                            infinite_outs.extend(creative_infinite::click(&mut p.ui.tree, nd, st, &input, target));
                            continue;
                        }
                    }
                    let Some(index) = p.nodes.buttons.iter().position(|b| within(&p.ui.tree, node, b.node)) else { continue };
                    if let Click::Summon(enemies) = p.nodes.buttons[index].click {
                        self.fx.push(FxSound::Legacy(ui_sound(10)));
                        out.summon = Some(enemies);
                        continue;
                    }
                    if let Click::Power { power_id, .. } = p.nodes.buttons[index].click.clone() {
                        // A toggle sends the negation of its selection; a simple button always sends 1 (`UsePower()`).
                        let value = if TOGGLE_IDS.contains(&power_id) {
                            let on = !self.toggles.get(&power_id).copied().unwrap_or(false);
                            self.toggles.insert(power_id, on);
                            p.nodes.buttons[index].button.set_current(on as i32);
                            PowerValue::Flag(on)
                        } else {
                            PowerValue::Flag(true)
                        };
                        let out_ev = CreativeMenuOut::SetPower { power_id, value };
                        if let Some(rec) = set_power_from_out(&out_ev, word) {
                            out.records.push(rec);
                        }
                    } else {
                        let r = cpm::click_button(&mut p.nodes, &mut p.state, index);
                        reorder |= r.refresh;
                        pages.extend(r.outs.iter().filter_map(|o| match o {
                            CreativeMenuOut::InfinitePage(pg) => Some(*pg),
                            _ => None,
                        }));
                    }
                }
                MouseKind::MouseOver if over_strip => cpm::strip_mouse_over(&mut p.state),
                MouseKind::MouseOut if over_strip => cpm::strip_mouse_out(&mut p.state),
                _ => {}
            }
        }
        if reorder {
            for o in cpm::refresh_order(&mut p.ui.tree, &p.nodes, &p.state) {
                if let CreativeMenuOut::InfinitePage(pg) = o {
                    pages.push(pg);
                }
            }
        }
        // The chosen infinite page: the research page shows the sacrifice panel (`SetPageTypeToShow`).
        for pg in pages {
            if let Some((st, _)) = p.infinite.as_mut() {
                creative_infinite::set_page(st, pg);
            }
        }
        // The window's own update (the sacrifice animation, the hovers), once per frame.
        if let Some((st, nd)) = p.infinite.as_mut() {
            let view = sacrifice_view(&self.research, self.slot_item, self.slot_stack);
            let input = InfiniteInput { tracker_id: 1, last_edit_id: self.research_edit, progress: &self.entries, sacrifice: view };
            let mut seed = self.rng;
            let mut rng = || spark_offset(&mut seed);
            infinite_outs.extend(creative_infinite::update(&mut p.ui.tree, nd, st, &input, &mut rng));
            self.rng = seed;
        }
        let lookup = |k: &str| self.texts.get(k).cloned().unwrap_or_default();
        let permitted = |id: u16| self.powers.get(id as usize).map_or(true, |h| h.permission >= 1);
        for (id, v) in sets {
            let known = self.sent.get(&id).map(|s| s.0).or(self.powers.get(id as usize).map(|h| h.value));
            if known == Some(v) || !permitted(id) {
                continue;
            }
            self.sent.insert(id, (v, 0));
            out.records.extend(set_power_from_out(&CreativeMenuOut::SetPower { power_id: id, value: PowerValue::Float(v) }, word));
        }
        // The texts under the pointer: a power's button, a bar, a difficulty picture.
        let over = |n: NodeId| cpm::is_attached(&p.ui.tree, n, p.nodes.container) && p.ui.tree.get(n).is_mouse_hovering;
        let mut say = |id: Option<u16>, text: String| {
            let denied = id.is_some_and(|id| !permitted(id));
            out.mouse_text = vec![if denied { format!("{text}\n{}", lookup("CreativePowers.CantUsePowerBecauseOfNoPermissionFromServer")) } else { text }];
        };
        for b in p.nodes.buttons.iter().filter(|b| over(b.node)) {
            let id = match b.click {
                Click::Power { power_id, .. } => power_id,
                Click::Summon(enemies) => {
                    say(None, if enemies { "Summon enemies" } else { "Summon NPCs" }.into());
                    continue;
                }
                _ => match p.nodes.sliders.iter().find(|s| s.owner == b.owner && s.option == b.option) {
                    Some(s) => s.power_id,
                    None => continue,
                },
            };
            let Some((name, ends)) = POWER_KEYS.get(id as usize) else { continue };
            let mut text = lookup(&format!("CreativePowers.{name}{}", ends[b.button.is_selected() as usize]));
            if b.unlock.is_some_and(|u| !u.unlocked) {
                text = format!("{text}\n{}", lookup(&format!("CreativePowers.{name}_Unlock")));
            }
            say(Some(id), text);
        }
        for s in p.sliders.iter().filter(|s| cpm::is_attached(&p.ui.tree, s.panel, p.nodes.container)) {
            out.mouse_interface |= p.ui.tree.get(s.panel).is_mouse_hovering;
            let value = self.sent.get(&s.power_id).map(|v| v.0).or(self.powers.get(s.power_id as usize).map(|h| h.value)).unwrap_or(0.0);
            if over(s.bar) {
                say(Some(s.power_id), creative_sliders::bar_text(s.power_id, value, self.weather[0], self.weather[1], &self.texts));
            }
            for m in &s.marks {
                if let (true, Some(k)) = (over(m.node), m.hover) {
                    say(None, lookup(k));
                }
            }
        }
        // A press beside the search box ends the typing.
        let leaves = left && !p.left_was && p.infinite.as_ref().is_some_and(|(_, nd)| !over(nd.search));
        p.left_was = left;
        // The per-frame update: unlock colours, the tooltips of the hovered categories, the strips' mouse interface.
        for o in cpm::update(&p.ui.tree, &mut p.nodes, &p.state, p.input.elaborated) {
            match o {
                CreativeMenuOut::MouseInterface => out.mouse_interface = true,
                CreativeMenuOut::MouseText { keys } => out.mouse_text = keys.iter().map(|k| self.texts.get(k).cloned().unwrap_or_default()).collect(),
                CreativeMenuOut::Sound(id) => self.fx.push(FxSound::Legacy(ui_sound(id as i32))),
                // The items and research windows are not built (named in the module doc): the outs are dropped here.
                _ => {}
            }
        }
        self.menu_state = p.state;
        for o in infinite_outs {
            self.route_infinite(o, &mut out);
        }
        if leaves && self.entry.take().is_some() {
            let text = self.page.as_ref().and_then(|p| p.infinite.as_ref()).map(|(st, _)| st.search.clone()).unwrap_or_default();
            self.set_search(&text);
        }
        out
    }

    /// The page's draw: the strips, the buttons and their icons, the open bar's panel, and the research window.
    pub fn draw(&mut self, batch: &mut UiBatch, assets: &Assets, fonts: &TextFonts, slots: &trs_ui::slot::SlotFrame, input: DrawInput, item_ticks: u32) -> Result<(), UiError> {
        let Some(p) = self.page.as_mut() else { return Ok(()) };
        let (d, _outs) = cpm::draw(&p.ui.tree, &mut p.nodes, &p.input);
        for s in &d.strips {
            panel(batch, assets, s.rect, s.background, s.border)?;
        }
        let sheet = assets.get(ICON_SHEET);
        for b in &d.buttons {
            group_button(batch, assets, &b.draw)?;
        }
        // The Guide's head, and the King Slime's.
        for (b, m) in d.buttons.iter().filter_map(|b| Some((b, p.nodes.buttons.iter().find(|m| m.node == b.node)?))) {
            let Click::Summon(enemies) = m.click else { continue };
            let head = assets.get(SUMMON_HEADS[enemies as usize]);
            let r = p.ui.tree.dimensions(b.node);
            let [w, h] = head.size.map(|v| v as f32);
            if w > 0.0 {
                batch.draw_at(head.id, head.size, None, [(r.x + r.width / 2.0).round(), (r.y + r.height / 2.0).round()], [255; 4], 0.0, [(w / 2.0).floor(), (h / 2.0).floor()], [1.0, 1.0], 0, 0.0)?;
            }
        }
        for (r, cell) in d.icons.iter().filter(|_| sheet.size != [0, 0]) {
            let f = trs_ui::creative_powers_helper::icon_frame(sheet.size, *cell);
            batch.draw_at(sheet.id, sheet.size, Some([f.x, f.y, f.width, f.height]), [r.x as f32, r.y as f32], [255; 4], 0.0, [0.0; 2], [1.0, 1.0], 0, 0.0)?;
        }
        for s in &p.sliders {
            if cpm::is_attached(&p.ui.tree, s.panel, p.nodes.container) {
                if s.power_id == POWER_DIFFICULTY {
                    // `UpdateSliderColorAndShowMultiplierMouseOver`: the bar shows the difficulty's own colour.
                    if let Widget::VerticalSlider(bar) = &mut p.ui.tree.get_mut(s.bar).widget {
                        let level = creative_sliders::difficulty(bar.value);
                        bar.empty_color = [0, 0, 0, 255];
                        bar.filled_color = match level {
                            l if l >= 3.0 => [255, 38, 25, 255],
                            l if l >= 2.0 => [255, 153, 0, 255],
                            l if l < 1.0 => [255, 120, 187, 255],
                            _ => [255; 4],
                        };
                    }
                }
                draw_tree(&mut p.ui.tree, s.panel, input, batch)?;
            }
        }
        let texts = InfiniteTexts { search_placeholder: String::new(), confirm_label: String::new() };
        self.cell = None;
        // The research slot (`UIItemSlot`, context 30). The pistons lie over it and let the mouse through.
        if let Some((_, nd)) = p.infinite.as_ref().filter(|(st, nd)| st.show_sacrifices && cpm::is_attached(&p.ui.tree, nd.sacrifice_nodes.slot, p.nodes.container)) {
            let r = p.ui.tree.dimensions(nd.sacrifice_nodes.slot).to_rectangle();
            if r.contains(input.mouse[0] as i32, input.mouse[1] as i32) {
                self.cell = Some((RESEARCH_SLOT, self.slot_item));
            }
        }
        if let Some((st, nd)) = p.infinite.as_ref().filter(|(st, nd)| !st.show_sacrifices && cpm::is_attached(&p.ui.tree, nd.window, p.nodes.container)) {
            draw_tree(&mut p.ui.tree, nd.infinites, input, batch)?;
            let (d, outs) = creative_infinite::draw(&p.ui.tree, assets, nd, st, &self.entries, &texts, input.mouse.map(|v| v as i32), false);
            // The tabs over the window, then the cells inside the list.
            let (tab, icons) = (assets.get(trs_ui::creative_filters::TABS_BLUE), assets.get(trs_ui::creative_item_filters::ICONS));
            for t in d.tabs.iter().filter(|_| tab.size != [0, 0] && icons.size != [0, 0]) {
                let at = p.ui.tree.dimensions(nd.filters.tabs[t.index]);
                batch.draw_at(tab.id, tab.size, Some([t.frame.x, t.frame.y, t.frame.width, t.frame.height]), [at.x, at.y], [255; 4], 0.0, [0.0; 2], [1.0; 2], 0, 0.0)?;
                batch.draw_at(icons.id, icons.size, Some(t.icon_source), [t.icon_rect.x as f32, t.icon_rect.y as f32], t.icon_colour, 0.0, [0.0; 2], [1.0; 2], 0, 0.0)?;
            }
            for o in outs {
                match o {
                    InfiniteOut::Filter(trs_ui::creative_filters::FilterOut::MouseText { key }) => self.tab_text = self.texts.get(&key).cloned(),
                    InfiniteOut::Grid(GridOut::ItemSlotHandle { context, item_type }) => self.cell = Some((context, item_type)),
                    _ => {}
                }
            }
            if let Some((_, t)) = self.cell {
                if self.newly.remove(&t) {
                    self.entries.iter_mut().filter(|e| e.item_type == t).for_each(|e| e.newly_researched = false);
                }
            }
            let r = p.ui.tree.dimensions(nd.list);
            let device = [r.x, r.y, r.width, r.height].map(|v| (v * self.ui_scale) as i32);
            batch.push_clip(device[0], device[1], device[2], device[3])?;
            for c in d.grid.iter().flat_map(|g| &g.cells) {
                let Some(mut item) = crate::item_defaults::defaults_for(c.item_type) else { continue };
                item.new_and_shiny = c.new_and_shiny as u8;
                let d = trs_ui::slot::SlotDraw {
                    item,
                    color: crate::item_defaults::color_for(c.item_type),
                    context: c.context,
                    slot: c.index as i32,
                    position: c.pos,
                    light: [0; 4],
                    scale: c.scale,
                    count: -1,
                    animated: crate::hud_inputs::item_animated(c.item_type),
                    pulse: 0,
                    glow: Default::default(),
                    link_point_id: -1,
                };
                if let Err(e) = trs_ui::slot::draw_inventory_slot(batch, assets, fonts, slots, &d, &Default::default(), &input.text) {
                    crate::debug_eprintln!("[client] journey grid: {e:?}");
                }
            }
            batch.pop_clip()?;
        }
        let Some((st, nd)) = p.infinite.as_ref().filter(|(st, nd)| st.show_sacrifices && cpm::is_attached(&p.ui.tree, nd.window, p.nodes.container)) else { return Ok(()) };
        let (idraw, _) = creative_infinite::draw(&p.ui.tree, assets, nd, st, &[], &texts, [0, 0], false);
        let Some(s) = idraw.sacrifice else { return Ok(()) };
        // The window's elements are the game's own; the moving parts take this frame's values.
        for (node, cog) in nd.sacrifice_nodes.cogs.iter().zip(&s.cogs) {
            if let Widget::Image(i) = &mut p.ui.tree.get_mut(*node).widget {
                i.rotation = cog.rotation;
                i.normalized_origin = [0.5; 2];
            }
        }
        if let Widget::ImageFramed(i) = &mut p.ui.tree.get_mut(nd.sacrifice_nodes.pistons).widget {
            i.frame = s.piston_source;
        }
        trs_ui::text::ui_text_set_text(&mut p.ui.tree, nd.sacrifice_nodes.count, &s.count);
        trs_ui::bestiary_screen::set_panel_colors(&mut p.ui.tree, nd.sacrifice_nodes.confirm, s.confirm_background, s.confirm_border);
        p.ui.tree.recalculate(nd.sacrifice_nodes.panel);
        draw_tree(&mut p.ui.tree, nd.sacrifice_nodes.panel, input, batch)?;
        let spark = assets.get("Images/UI/Creative/Research_Spark");
        for sp in &s.sparks {
            let origin = [spark.size[0] as f32 / 2.0, spark.size[1] as f32 / 2.0];
            batch.draw_at(spark.id, spark.size, None, sp.centre, sp.colour, 0.0, origin, [sp.scale; 2], 0, 0.0)?;
        }
        if self.slot_item > 0 {
            let t = assets.get(&format!("Images/Item_{}", self.slot_item));
            let size = t.size.map(|v| v as i32);
            let f = if crate::hud_inputs::item_animated(self.slot_item) { trs_ui::slot::animation_frame(self.slot_item, item_ticks, size) } else { [0, 0, size[0], size[1]] };
            let scale = (32.0 / f[2].max(f[3]).max(1) as f32).min(1.0);
            let c = [s.slot.x as f32 + s.slot.width as f32 / 2.0, s.slot.y as f32 + s.slot.height as f32 / 2.0];
            batch.draw_at(t.id, t.size, Some(f), c, [255; 4], 0.0, [f[2] as f32 / 2.0, f[3] as f32 / 2.0], [scale; 2], 0, 0.0)?;
            if self.slot_stack > 1 {
                let at = [s.slot.x as f32 + 10.0, s.slot.y as f32 + 26.0];
                let _ = trs_ui::textdraw::draw_border_string(batch, fonts, &self.slot_stack.to_string(), at, [255; 4], 0.8, 0.0, 0.0, -1, &input.text)?;
            }
        }
        Ok(())
    }

    /// The strips' rectangles and the button count of the open page (tests and the draw's counts).
    pub fn button_count(&self) -> usize {
        self.page.as_ref().map_or(0, |p| p.nodes.buttons.len())
    }

    /// The click target of a power's button (its centre), `None` when the page is closed or the power has no button.
    pub fn power_centre(&self, power_id: u16) -> Option<[f32; 2]> {
        let p = self.page.as_ref()?;
        let b = p.nodes.buttons.iter().find(|b| matches!(b.click, Click::Power { power_id: id, .. } if id == power_id))?;
        let r = p.ui.tree.dimensions(b.node).to_rectangle();
        Some([(r.x + r.width / 2) as f32, (r.y + r.height / 2) as f32])
    }

    /// The client-kept selection of a toggle (`false` when unset).
    pub fn toggle_selected(&self, power_id: u16) -> bool {
        self.toggles.get(&power_id).copied().unwrap_or(false)
    }

    /// The strips' current tree (`Tree::Main` etc.), for the tests of the option clicks.
    pub fn current_option(&self, tree: Tree) -> i32 {
        self.menu_state.current(tree)
    }

    /// The page's root element (tests).
    pub fn root(&self) -> Option<NodeId> {
        self.page.as_ref().map(|p| p.root)
    }
}

/// `ItemID.Sets.SortingPriorityMiscImportants`: the items of the gameplay filter.
const MISC_IMPORTANT: &[i32] = &[
    43, 560, 70, 1331, 361, 5120, 1133, 4988, 5334, 544, 556, 557, 1315, 2673, 602, 1844, 1958, 1293, 2767, 4271, 3601, 1291, 109, 29, 50, 3199, 3124, 5437, 5358, 5359, 5360, 5361, 4263, 4819, 5342, 5341,
    5340, 5339, 5338, 5337, 4910, 4830, 4829, 5343, 5336, 4382, 5326, 5043, 5289, 3335,
];

/// An item of the grid (`ContentSamples.ItemsByType` with the research beside it).
fn entry(r: &HostResearch, name: &str, lines: &[String], material: bool) -> Option<ItemEntry> {
    let e = item_entry(r.item as i32, name, lines, material)?;
    Some(ItemEntry { creative_order: r.order as i32, fully_researched: r.have >= r.needed, ..e })
}

/// An item as the filters read it, with its name and the lines of its tooltip.
pub fn item_entry(t: i32, name: &str, lines: &[String], material: bool) -> Option<ItemEntry> {
    use terraria_rs::item::native_lookups::{light_pet, proj_hook, vanity_pet};
    let i = crate::item_defaults::defaults_for(t)?;
    Some(ItemEntry {
        tooltip_lines: std::iter::once(name.to_string()).chain(lines.iter().cloned()).collect(),
        damage: i.damage,
        body_slot: i.body_slot as i32,
        head_slot: i.head_slot as i32,
        leg_slot: i.leg_slot as i32,
        vanity: i.vanity != 0,
        create_tile: i.create_tile,
        create_wall: i.create_wall,
        tile_wand: i.tile_wand,
        tile_frame_important: i.create_tile >= 0 && trs_world::tables::main::TILE_FRAME_IMPORTANT.has(i.create_tile as u32),
        pick: i.pick,
        axe: i.axe,
        hammer: i.hammer,
        fishing_pole: i.fishing_pole,
        consumable: i.consumable != 0,
        accessory: i.accessory != 0,
        material,
        mount_type: i.mount_type,
        buff_type: i.buff_type,
        shoot: i.shoot,
        light_pet: i.buff_type > 0 && light_pet(i.buff_type),
        vanity_pet: i.buff_type > 0 && vanity_pet(i.buff_type),
        proj_hook: proj_hook(i.shoot),
        misc_important: MISC_IMPORTANT.contains(&t),
        ..ItemEntry::new(t, name)
    })
}

/// Whether `node` is `target` or one of its descendants (the hit of a click is the deepest element under the mouse).
pub(crate) fn within(tree: &ElementTree, node: NodeId, target: NodeId) -> bool {
    let mut cur = Some(node);
    while let Some(c) = cur {
        if c == target {
            return true;
        }
        cur = tree.get(c).parent;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unfed_powers_have_the_fourteen_ids_in_vanilla_order() {
        let p = unfed_powers();
        let mut ids: Vec<u16> = Vec::new();
        ids.extend(p.stop_biome_spread.iter().map(|b| b.power_id));
        ids.push(p.difficulty.power_id);
        ids.extend(p.freeze_time.iter().map(|b| b.power_id));
        ids.extend(p.start_day.iter().chain(&p.start_noon).chain(&p.start_night).chain(&p.start_midnight).map(|b| b.power_id));
        ids.push(p.modify_time_rate.power_id);
        ids.push(p.modify_wind.power_id);
        ids.extend(p.freeze_wind.iter().map(|b| b.power_id));
        ids.push(p.modify_rain.power_id);
        ids.extend(p.freeze_rain.iter().map(|b| b.power_id));
        ids.extend(p.godmode.iter().map(|b| b.power_id));
        ids.extend(p.far_placement.iter().map(|b| b.power_id));
        ids.push(p.spawn_rate_per_player.power_id);
        ids.sort();
        assert_eq!(ids, (0..15).collect::<Vec<u16>>(), "every power 0..14 is on the page once");
    }

    #[test]
    fn the_spawn_rate_starts_at_one_half_and_the_others_at_zero() {
        let p = unfed_powers();
        assert_eq!(p.spawn_rate_per_player.slider_value, 0.5, "CreativePowers.cs 1603");
        assert_eq!(p.modify_wind.slider_value, 0.0);
    }

    #[test]
    fn the_toggle_opens_and_closes_with_sound_12_for_a_creative_living_player() {
        let assets = crate::achievements_client::tests::assets();
        let mut c = CreativeClient::default();
        assert!(!c.toggle([1280.0, 720.0], 1.0, &assets, false, false, false), "a non-creative player does nothing");
        assert!(!c.is_open());
        assert!(!c.toggle([1280.0, 720.0], 1.0, &assets, true, true, false), "a dead player does nothing");
        assert!(c.toggle([1280.0, 720.0], 1.0, &assets, true, false, false));
        assert!(c.is_open());
        assert!(c.button_count() > 0, "the page has its buttons");
        assert!(c.power_centre(POWER_FREEZE_TIME).is_some());
        assert!(c.toggle([1280.0, 720.0], 1.0, &assets, true, false, false));
        assert!(!c.is_open());
        assert_eq!(c.button_count(), 0, "the page is gone");
        assert_eq!(c.take_fx().len(), 2, "sound 12 on each toggle");
    }

    #[test]
    fn a_blocked_menu_does_not_toggle_and_a_non_creative_player_closes_it_quietly() {
        let assets = crate::achievements_client::tests::assets();
        let mut c = CreativeClient::default();
        assert!(!c.toggle([1280.0, 720.0], 1.0, &assets, true, false, true), "CreativeUI.Blocked");
        c.toggle([1280.0, 720.0], 1.0, &assets, true, false, false);
        let _ = c.take_fx();
        c.gate(false);
        assert!(!c.is_open(), "CreativeUI.Update clears Enabled for a non-creative player");
        assert!(c.take_fx().is_empty(), "no sound from the gate");
    }

    #[test]
    fn a_power_click_sends_kind_21_with_the_negated_toggle_and_the_facts() {
        use terraria_rs::player::PLAYER_LOCAL_CMD_SET_POWER;
        let assets = crate::achievements_client::tests::assets();
        let mut c = CreativeClient::default();
        c.toggle([1280.0, 720.0], 1.0, &assets, true, false, false);
        // The stop-biome-spread toggle sits on the main strip, which is attached while the main category is shut.
        let at = c.power_centre(POWER_STOP_BIOME_SPREAD).unwrap();
        // The page's click guard is 200 ms after the open (`UserInterface::set_state`): twelve ticks of 16.7 ms pass first.
        for _ in 0..13 {
            c.update([0.0, 0.0], false, true);
        }
        // A press and a release on the button: the tree's click, then the page's update.
        let outs = c.update(at, true, true);
        let outs2 = c.update(at, false, true);
        let recs: Vec<_> = outs.records.into_iter().chain(outs2.records).collect();
        assert_eq!(recs.len(), 1, "one click, one record");
        let (kind, ints) = (recs[0].kind, recs[0].ints);
        assert_eq!(kind, PLAYER_LOCAL_CMD_SET_POWER, "kind 21");
        assert_eq!(ints[0], POWER_STOP_BIOME_SPREAD as i32);
        assert_eq!(ints[1], 1, "the toggle was off, so the click sends 1");
        assert!(c.toggle_selected(POWER_STOP_BIOME_SPREAD));
        let w = PowerWord::decode(ints[2]).unwrap();
        assert!(w.window_open && w.click && w.permitted && w.journey, "the facts of an open page in a journey");
    }
}

#[cfg(test)]
mod host_feed_tests {
    use super::*;
    use crate::creative_feed::{HostCreativeFeed, HostPower, HostResearch};

    fn power(on: bool, unlocked: bool, permission: u8, value: f32) -> HostPower {
        HostPower { on, unlocked, permission, value }
    }

    /// The host's state of the 15 powers: freeze time on, godmode locked for everyone, the wind and time-rate sliders, the spawn rate.
    fn host_feed(research: Option<Vec<HostResearch>>) -> HostCreativeFeed {
        let mut powers = vec![power(false, true, 2, 0.0); POWER_COUNT];
        powers[POWER_FREEZE_TIME as usize] = power(true, true, 2, 0.0);
        powers[POWER_GODMODE as usize] = power(false, true, 0, 0.0);
        powers[POWER_WIND_STRENGTH as usize] = power(false, true, 2, 0.7);
        powers[POWER_TIME_RATE as usize] = power(false, true, 2, 0.4);
        powers[POWER_SPAWN_RATE as usize] = power(false, true, 2, 0.25);
        HostCreativeFeed { journey: true, local_player: 0, powers, slot_item: 0, slot_stack: 0, research, trackers: Vec::new() }
    }

    #[test]
    fn the_host_state_sets_the_selections_sliders_and_permissions_of_the_page() {
        let assets = crate::achievements_client::tests::assets();
        let mut c = CreativeClient::default();
        assert!(c.current_input().powers.spawn_rate_per_player.slider_value == 0.5, "unfed: the vanilla start value");
        c.feed(Some(&host_feed(None)), &assets);
        let input = c.current_input();
        assert!(input.powers.freeze_time[0].selected, "the host's freeze time is on");
        assert!(!input.powers.godmode[0].unlock.permission_ok, "a permission of 0 is not available");
        assert!(input.powers.godmode[0].unlock.unlocked);
        assert_eq!(input.powers.modify_wind.slider_value, 0.7);
        assert_eq!(input.powers.modify_time_rate.slider_value, 0.4);
        assert_eq!(input.powers.spawn_rate_per_player.slider_value, 0.25);
        assert!(c.journey(), "the journey flag comes with the feed");
    }

    #[test]
    fn no_feed_keeps_the_last_state_and_the_research_rows_are_kept_between_sends() {
        let assets = crate::achievements_client::tests::assets();
        let mut c = CreativeClient::default();
        let rows = vec![HostResearch { item: 5, have: 3, needed: 50, order: 0 }];
        c.feed(Some(&host_feed(Some(rows.clone()))), &assets);
        assert_eq!(c.research(), rows.as_slice());
        c.feed(Some(&host_feed(None)), &assets);
        assert_eq!(c.research(), rows.as_slice(), "a tick without rows keeps the copy");
        c.feed(None, &assets);
        assert!(c.current_input().powers.freeze_time[0].selected, "no feed keeps the state");
        assert!(c.journey());
    }

    #[test]
    fn an_open_page_is_rebuilt_when_the_host_state_changes() {
        let assets = crate::achievements_client::tests::assets();
        let mut c = CreativeClient::default();
        c.toggle([1280.0, 720.0], 1.0, &assets, true, false, false);
        assert!(!c.page.as_ref().unwrap().input.powers.freeze_time[0].selected, "the page opens with the unfed value");
        c.feed(Some(&host_feed(None)), &assets);
        assert!(c.page.as_ref().unwrap().input.powers.freeze_time[0].selected, "the page shows the host's freeze time");
        assert_eq!(c.page.as_ref().unwrap().input.powers.spawn_rate_per_player.slider_value, 0.25);
        // The same state again: the page is not rebuilt (its input stays equal).
        let before = c.page.as_ref().unwrap().input.clone();
        c.feed(Some(&host_feed(None)), &assets);
        assert_eq!(c.page.as_ref().unwrap().input, before);
    }
}

#[cfg(test)]
mod sacrifice_page_tests {
    use super::*;
    use crate::creative_feed::{HostCreativeFeed, HostPower, HostResearch};
    use terraria_rs::player::PLAYER_LOCAL_CMD_SACRIFICE;
    use trs_ui::creative_powers_menu::InfinitePage;
    use trs_ui::creative_sacrifice::SACRIFICE_TIME;

    fn feed(slot_item: i32, slot_stack: i32, research: Option<Vec<HostResearch>>) -> HostCreativeFeed {
        let powers = vec![HostPower { on: false, unlocked: true, permission: 2, value: 0.0 }; POWER_COUNT];
        HostCreativeFeed { journey: false, local_player: 0, powers, slot_item, slot_stack, research, trackers: Vec::new() }
    }

    fn centre(r: trs_ui::style::Rect) -> [f32; 2] {
        [r.x as f32 + r.width as f32 / 2.0, r.y as f32 + r.height as f32 / 2.0]
    }

    /// The research category chosen (as a click on the category would): the strips are re-ordered, the window is attached and laid out,
    /// and the page the order names (`InfinitePage::Research`) is shown.
    fn open_research(c: &mut CreativeClient) {
        let p = c.page.as_mut().expect("the page is open");
        p.state.main = cpm::OPT_RESEARCH;
        let outs = cpm::refresh_order(&mut p.ui.tree, &p.nodes, &p.state);
        p.ui.tree.recalculate(p.root);
        let pages: Vec<InfinitePage> = outs
            .iter()
            .filter_map(|o| match o {
                CreativeMenuOut::InfinitePage(pg) => Some(*pg),
                _ => None,
            })
            .collect();
        let (st, _) = p.infinite.as_mut().expect("the window is built at open");
        for pg in pages {
            creative_infinite::set_page(st, pg);
        }
    }

    fn confirm_at(c: &CreativeClient) -> [f32; 2] {
        let p = c.page.as_ref().unwrap();
        let confirm = p.infinite.as_ref().unwrap().1.sacrifice_nodes.confirm;
        centre(p.ui.tree.dimensions(confirm).to_rectangle())
    }

    #[test]
    fn the_view_reads_the_slot_and_its_research_row() {
        let rows = [HostResearch { item: 1001, have: 2, needed: 7, order: 0 }];
        let v = sacrifice_view(&rows, 1001, 4);
        assert_eq!((v.item_id_checked, v.amount_have, v.amount_needed, v.slot_stack), (1001, 2, 7, 4));
        assert!(v.numbers_ok && v.mouse_item_air);
        assert!(!sacrifice_view(&rows, 9, 3).numbers_ok, "an item with no catalog cap");
        let air = sacrifice_view(&rows, 0, 0);
        assert!(!air.numbers_ok && air.slot_stack == 0 && air.item_id_checked == 0);
    }

    #[test]
    fn the_confirm_click_sends_kind_22_and_the_next_stack_change_answers_it() {
        let assets = crate::achievements_client::tests::assets();
        let mut c = CreativeClient::default();
        c.toggle([1280.0, 720.0], 1.0, &assets, true, false, false);
        c.feed(Some(&feed(1001, 4, Some(vec![HostResearch { item: 1001, have: 2, needed: 7, order: 0 }]))), &assets);
        open_research(&mut c);
        for _ in 0..13 {
            c.update([0.0, 0.0], false, true);
        }
        let at = confirm_at(&c);
        let outs = c.update(at, true, true);
        let outs2 = c.update(at, false, true);
        let recs: Vec<_> = outs.records.into_iter().chain(outs2.records).collect();
        assert_eq!(recs.len(), 1, "one confirm, one kind 22 record");
        let (kind, ints) = (recs[0].kind, recs[0].ints);
        assert_eq!(kind, PLAYER_LOCAL_CMD_SACRIFICE);
        assert_eq!(ints[0], 1001, "the slot item");
        assert_eq!(ints[1], 4, "min(the stack 4, the 5 still needed)");
        assert!(c.pending.is_some(), "the request waits for the feed");
        // The host took the 4 items: the slot's stack falls and the research total rises by 4 (2 to 6 of 7).
        c.feed(Some(&feed(1001, 0, Some(vec![HostResearch { item: 1001, have: 6, needed: 7, order: 0 }]))), &assets);
        assert!(c.pending.is_none());
        let p = c.page.as_ref().unwrap();
        let st = &p.infinite.as_ref().unwrap().0;
        assert_eq!(st.sacrifice.last_have, 6, "the total after the sacrifice");
        assert_eq!(st.sacrifice.time_left, SACRIFICE_TIME, "the burst starts");
        assert!(!st.sacrifice.research_complete, "6 of 7 is not done");
    }

    #[test]
    fn no_stack_change_in_three_ticks_is_a_cannot_sacrifice_and_sends_nothing_more() {
        let assets = crate::achievements_client::tests::assets();
        let mut c = CreativeClient::default();
        c.toggle([1280.0, 720.0], 1.0, &assets, true, false, false);
        c.feed(Some(&feed(1001, 4, Some(vec![HostResearch { item: 1001, have: 2, needed: 7, order: 0 }]))), &assets);
        open_research(&mut c);
        for _ in 0..13 {
            c.update([0.0, 0.0], false, true);
        }
        let at = confirm_at(&c);
        c.update(at, true, true);
        c.update(at, false, true);
        for _ in 0..3 {
            c.feed(Some(&feed(1001, 4, None)), &assets);
        }
        assert!(c.pending.is_none(), "the request is answered as CannotSacrifice");
        let p = c.page.as_ref().unwrap();
        assert_eq!(p.infinite.as_ref().unwrap().0.sacrifice.time_left, 0, "no burst for a refused sacrifice");
    }
}
