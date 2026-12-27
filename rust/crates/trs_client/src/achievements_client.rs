//! Plan 72, 10a.9d: the achievements page on the native client (`GameContent/UI/States/UIAchievementsMenu.cs`, `UI/IngameFancyUI.cs`
//! 35-50 and 162-185, `Main.cs` 50044 for the title menu, `IngameOptions.cs` 294 for the in-game settings button).
//!
//! What this module does: the page is built on each open (vanilla's `OnActivate` rebuilds it: [`AchievementsMenu::open`]). The title
//! menu opens it on its `MenuUI` (`MenuUI.SetState`, the page's top at 220); in game it opens as the fancy UI state (`OpenUIState`,
//! the top at 120). The page's own state (scroll, the four category toggles, the hover colours) lives in the trs_ui tree. Its outs:
//! `Back` closes the page (sound 11, `IngameFancyUI.Close()`), `Sound(12)` is the toggle and hover click.
//!
//! What it does NOT do (named; see plan 72 "10a.9d status"): the list is empty, because the achievement list and the per-player
//! completion states are not in the snapshot or any typed frame (decision 130 keeps the data local; nothing feeds it yet). So the
//! page shows the four category buttons, the title and the back button, and no cards. The in-game entry (the settings button,
//! 10a.9f, and the popup and advisor clicks, `OpenAchievementsAndGoto`) has no live caller yet: [`AchievementsClient::open_in_game`]
//! is tested but not called. The item text is not wrapped (the caller's `ChatManager.WrapString` is the identity here; no item
//! exists to show it). The gamepad link points are not set (step 9).
//!
//! The page's clock: the trs_ui click guard (200 ms after a state change) counts down with `elapsed_ms`, so this module advances
//! a clock by one game tick (1000 / 60 ms) per update. Passing zero would keep the clicks off for good.

use trs_render::ui::{UiBatch, UiError};
use trs_ui::achievement_data::{AchievementIn, AchievementTexts, Category};
use trs_ui::achievements_menu::{AchievementsMenu, AchievementsOut, MenuInput};
use trs_ui::draw::{Assets, DrawInput};
use trs_ui::ingame::{IngameFancyUI, IngameHost};
use trs_ui::textdraw::{self, FontId, TextFonts, TextInput};
use trs_ui::user_interface::FrameInput;

use crate::audio_adapt::ui_sound;
use crate::progress_feed::{AchievementRec, HostProgressFeed};
use trs_ui::achievement_data::Tracker;
use crate::bestiary_client::IngameState;
use crate::sound_effects::FxSound;

/// `Main.OurFavoriteColor` (`Main.cs` 886, 255, 231, 69): the back button's hover border.
pub const FAVORITE: [u8; 4] = [255, 231, 69, 255];
/// `SoundEngine.PlaySound(11)`: `IngameFancyUI.Close()` (not quiet), the back button's close.
pub const SOUND_CLOSE: i32 = 11;
/// One game tick in milliseconds (the game runs at 60 ticks a second).
const TICK_MS: f64 = 1000.0 / 60.0;

/// The texts of the page, from the caller's lookup (`UI.Achievements`, `UI.Back`, the four categories and `NoCategory`).
/// `Achievements.*Category` are in the English table (`Terraria.Localization.Content.en-US.json`, the `Achievements` section).
pub fn texts(lookup: &dyn Fn(&str) -> String) -> AchievementTexts {
    AchievementTexts {
        title: lookup("UI.Achievements"),
        back: lookup("UI.Back"),
        categories: [
            lookup("Achievements.SlayerCategory"),
            lookup("Achievements.CollectorCategory"),
            lookup("Achievements.ExplorerCategory"),
            lookup("Achievements.ChallengerCategory"),
        ],
        no_category: lookup("Achievements.NoCategory"),
    }
}

/// The client's achievements page: the page (while open), the fancy state it shares with the other in-game screens, the clock
/// and the queued sounds.
#[derive(Default)]
pub struct AchievementsClient {
    menu: Option<AchievementsMenu>,
    /// True while the page is the title menu's screen (no fancy state, no `playerInventory`).
    game_menu: bool,
    fancy: IngameFancyUI,
    host: IngameState,
    /// The page's clock (`GameTime.TotalGameTime`), advanced one tick per update.
    clock_ms: f64,
    fx: Vec<FxSound>,
}

fn frame(mouse: [f32; 2], left: bool, total_ms: f64, elapsed_ms: f64, game_menu: bool) -> FrameInput {
    FrameInput { mouse, left, right: false, scroll: crate::wheel::delta(), total_ms, elapsed_ms, game_menu, ignore_mouse_interface: false }
}

impl AchievementsClient {
    /// Plan 72, 10a.9 part 3 item 4: the tracker values of the tick, set on the open page's items in place (each item's `tracker`, by
    /// its list index `id`), so the bars move while the page is open without a rebuild (the scroll and the selection stay).
    pub fn refresh_trackers(&mut self, trackers: &[(u16, Tracker)]) {
        if let Some(menu) = self.menu.as_mut() {
            for a in menu.achievements.iter_mut() {
                let index = a.id as usize;
                a.tracker = trackers.iter().find(|(i, _)| usize::from(*i) == index).map(|(_, t)| t.clone());
            }
        }
    }

    /// Whether the page is open.
    pub fn is_open(&self) -> bool {
        self.menu.is_some()
    }

    /// The effect sounds queued since the last call, taken (the title menu and the in-game layers queue them on the audio driver).
    pub fn take_fx(&mut self) -> Vec<FxSound> {
        std::mem::take(&mut self.fx)
    }

    /// The title menu's open (`Main.MenuUI.SetState(AchievementsMenu)`, `IngameFancyUI.OpenAchievements` with `gameMenu`): the page
    /// is built and set current. `screen` is the screen size and `list` the achievements (empty until the feed exists).
    pub fn open_title(&mut self, screen: [i32; 2], ui_scale: f32, assets: &Assets, texts: AchievementTexts, list: Vec<AchievementIn>) {
        self.open(true, screen, ui_scale, assets, texts, list);
    }

    /// The in-game open (`IngameFancyUI.OpenAchievements` outside the menu: `OpenUIState(AchievementsMenu)`, which sets the fancy
    /// flag, clears the chat and closes the ingame windows, then the page is built). Not called live yet (10a.9f owns the caller).
    pub fn open_in_game(&mut self, screen: [i32; 2], ui_scale: f32, assets: &Assets, texts: AchievementTexts, list: Vec<AchievementIn>) {
        self.fancy.open_ui_state(&mut self.host, true);
        self.open(false, screen, ui_scale, assets, texts, list);
        self.drain_host_sounds();
    }

    fn open(&mut self, game_menu: bool, screen: [i32; 2], ui_scale: f32, assets: &Assets, texts: AchievementTexts, list: Vec<AchievementIn>) {
        let input = MenuInput { screen, ui_scale, achievements: list, texts, favorite: FAVORITE, assets: assets.clone() };
        let mut menu = AchievementsMenu::new(input);
        let now = self.clock_ms;
        menu.open(game_menu, &frame([0.0, 0.0], false, now, 0.0, game_menu));
        self.menu = Some(menu);
        self.game_menu = game_menu;
    }

    /// Plan 72, 10a.9 decision 4: the Escape press's close (`ToggleInv` on the fancy UI; in game the same close as the back button).
    pub fn escape_close(&mut self) {
        if self.is_open() {
            self.close();
        }
    }

    /// `GoBackClick` and the close: the title menu plays sound 11 and drops the page (the caller sets `Main.menuMode = 0`); in game
    /// `IngameFancyUI.Close()` clears the fancy flag, plays sound 11 and sets `playerInventory` (the host's state).
    fn close(&mut self) {
        self.menu = None;
        if self.game_menu {
            self.fx.push(FxSound::Legacy(ui_sound(SOUND_CLOSE)));
        } else {
            self.host.close_fancy_ui(false);
            self.drain_host_sounds();
        }
    }

    fn drain_host_sounds(&mut self) {
        self.fx.extend(self.host.sounds.drain(..).map(|id| FxSound::Legacy(ui_sound(id))));
    }

    /// The page's update for this frame: the clicks, the hovers, the toggles' filter. Returns the page's outs except sounds (those go
    /// to [`take_fx`](Self::take_fx)); `Back` closes the page before this returns, and the caller applies the menu mode.
    pub fn update(&mut self, mouse: [f32; 2], left: bool) -> Vec<AchievementsOut> {
        self.clock_ms += TICK_MS;
        let Some(m) = self.menu.as_mut() else { return Vec::new() };
        let outs = m.update(&frame(mouse, left, self.clock_ms, TICK_MS, self.game_menu));
        let mut back = false;
        for o in &outs {
            match o {
                AchievementsOut::Sound(id) => self.fx.push(FxSound::Legacy(ui_sound(*id as i32))),
                AchievementsOut::Back => back = true,
            }
        }
        if back {
            self.close();
        }
        outs.into_iter().filter(|o| !matches!(o, AchievementsOut::Sound(_))).collect()
    }

    /// The page's draw into the batch (the tree, the category tooltip, the items). `pulse` is the text pulse of the caller.
    pub fn draw(&mut self, batch: &mut UiBatch, fonts: &TextFonts, mouse: [f32; 2], left: bool, pulse: u8) -> Result<(), UiError> {
        let Some(m) = self.menu.as_mut() else { return Ok(()) };
        let size = |f: FontId, t: &str, s: [f32; 2], _w: Option<f32>| {
            let units: Vec<u16> = t.encode_utf16().collect();
            let m = textdraw::measure(fonts, f, &units);
            [m[0] * s[0], m[1] * s[1]]
        };
        // No wrap: the items are empty until the list is fed (named in the module doc).
        let wrap = |s: &str, _w: f32| s.to_string();
        let input = DrawInput {
            mouse,
            left,
            trigger_left: left,
            ignore_mouse_interface: false,
            using_gamepad: false,
            text: TextInput { pulse, mouse, glyph_time: 0.0 },
        };
        m.draw(batch, fonts, input, &size, &wrap)
    }

    /// The back button's centre while the page is open (the click target of the tests; `None` when closed).
    pub fn back_centre(&self) -> Option<[f32; 2]> {
        self.menu.as_ref().map(|m| m.back_centre())
    }

}

/// Plan 72, 10a.9 decision 2 (2026-12-19): the page's list, kept from the progress feed (kind 0x8D). The feed sends the list
/// once (and again when its count changes) and the completion bits every tick, so the last list is kept here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AchievementFeed {
    recs: Vec<AchievementRec>,
    done: Vec<bool>,
    /// The tracker values by list index (plan 72, 10a.9 part 3 item 4: from the creative feed 0x8E, every tick).
    trackers: Vec<(u16, Tracker)>,
}

impl AchievementFeed {
    /// Takes one tick's feed: the list when it came, and the completion bits.
    pub fn update(&mut self, p: &HostProgressFeed) {
        if let Some(list) = &p.achievement_list {
            self.recs = list.clone();
        }
        self.done = p.achievement_done.clone();
    }

    /// Before a world runs: what the save folder has.
    pub fn take_stored(&mut self, all: Vec<trs_game::tell::StoredAchievement>) {
        let bar = |(float, value, max)| match float {
            true => Tracker::Float { value: f32::from_bits(value), max: f32::from_bits(max) },
            false => Tracker::Int { value: value as i32, max: max as i32 },
        };
        self.done = all.iter().map(|a| a.done).collect();
        self.trackers = all.iter().enumerate().filter_map(|(i, a)| Some((i as u16, bar(a.bar?)))).collect();
        self.recs = all.into_iter().map(|a| crate::progress_feed::AchievementRec { name: a.name, category: a.category, icon: a.icon, has_tracker: a.bar.is_some() }).collect();
    }

    /// Takes the tracker values of the tick (the creative feed's trackers, in list order).
    pub fn update_trackers(&mut self, trackers: &[(u16, Tracker)]) {
        self.trackers.clear();
        self.trackers.extend_from_slice(trackers);
    }

    /// The page's list: the names and descriptions are the language keys `Achievements.<name>_Name` and `_Description` (vanilla's
    /// `Achievement` constructor). The tracker of an item is its value and max from the feed (`None` when it has no tracker).
    pub fn list(&self, lookup: &dyn Fn(&str) -> String) -> Vec<AchievementIn> {
        self.recs
            .iter()
            .enumerate()
            .map(|(i, r)| AchievementIn {
                id: i as i32,
                name: r.name.clone(),
                friendly_name: lookup(&format!("Achievements.{}_Name", r.name)),
                description: lookup(&format!("Achievements.{}_Description", r.name)),
                description_key: format!("Achievements.{}_Description", r.name),
                category: category_of(r.category),
                completed: self.done.get(i).copied().unwrap_or(false),
                icon_index: i32::from(r.icon),
                tracker: self.trackers.iter().find(|(index, _)| usize::from(*index) == i).map(|(_, t)| t.clone()),
            })
            .collect()
    }
}

/// `Achievement.Category` (`AchievementCategory`: -1 None, 0 Slayer, 1 Collector, 2 Explorer, 3 Challenger).
pub fn category_of(v: i8) -> Category {
    match v {
        0 => Category::Slayer,
        1 => Category::Collector,
        2 => Category::Explorer,
        3 => Category::Challenger,
        _ => Category::None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use trs_ui::achievement_data::Category;

    /// The client's asset set: missing names are soft (zero-size), and the text widgets get an empty font set (a glyph texture
    /// and no glyphs), as the trs_ui page tests do.
    pub(crate) fn assets() -> Assets {
        use std::collections::HashMap;
        use trs_ui::textdraw::{FontEntry, TextFonts};
        let mut a = Assets::production();
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                FontEntry { font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' }, pages: Vec::new() }
            })
            .collect();
        a.set_fonts(TextFonts::new(entries, glyph, false));
        a
    }

    fn texts() -> AchievementTexts {
        texts_from(&|k: &str| k.to_string())
    }

    fn texts_from(lookup: &dyn Fn(&str) -> String) -> AchievementTexts {
        super::texts(lookup)
    }

    fn one(id: i32, cat: Category) -> AchievementIn {
        AchievementIn {
            id,
            name: format!("A{id}"),
            friendly_name: String::new(),
            description: String::new(),
            description_key: String::new(),
            category: cat,
            completed: false,
            icon_index: 0,
            tracker: None,
        }
    }

    /// Thirteen idle ticks (13 x 16.7 ms passes the 200 ms click guard), then a press and a release on the back button.
    fn wait_guard(c: &mut AchievementsClient) {
        for _ in 0..13 {
            c.update([0.0, 0.0], false);
        }
    }

    fn click_back(c: &mut AchievementsClient) -> Vec<AchievementsOut> {
        let p = c.back_centre().expect("the page is open");
        wait_guard(c);
        c.update(p, false);
        let mut out = c.update(p, true);
        out.extend(c.update(p, false));
        out
    }

    #[test]
    fn the_texts_are_the_vanilla_keys_in_button_order() {
        let t = texts_from(&|k: &str| format!("<{k}>"));
        assert_eq!(t.title, "<UI.Achievements>");
        assert_eq!(t.back, "<UI.Back>");
        assert_eq!(t.categories, ["<Achievements.SlayerCategory>", "<Achievements.CollectorCategory>", "<Achievements.ExplorerCategory>", "<Achievements.ChallengerCategory>"]);
        assert_eq!(t.no_category, "<Achievements.NoCategory>");
    }

    #[test]
    fn the_title_open_shows_the_page_with_no_fancy_state_and_the_back_click_closes_it_with_sound_11() {
        let mut c = AchievementsClient::default();
        assert!(!c.is_open());
        c.open_title([1280, 720], 1.0, &assets(), texts(), vec![one(1, Category::Slayer)]);
        assert!(c.is_open());
        assert!(!c.host.fancy_ui, "the title page is not the fancy UI (IngameFancyUI.OpenAchievements, gameMenu)");
        let outs = click_back(&mut c);
        assert!(outs.contains(&AchievementsOut::Back));
        assert!(!c.is_open());
        let fx = c.take_fx();
        assert_eq!(fx.iter().filter(|f| **f == FxSound::Legacy(ui_sound(SOUND_CLOSE))).count(), 1, "Close() plays 11 once");
        assert_eq!(fx.last(), Some(&FxSound::Legacy(ui_sound(SOUND_CLOSE))), "the hover's 12 comes first");
        assert!(!c.host.player_inventory, "the title close does not touch playerInventory");
    }

    #[test]
    fn the_in_game_open_sets_the_fancy_state_and_the_close_sets_player_inventory() {
        let mut c = AchievementsClient::default();
        c.open_in_game([1280, 720], 1.0, &assets(), texts(), Vec::new());
        assert!(c.is_open());
        assert!(c.host.fancy_ui, "OpenUIState marks the fancy UI open");
        let outs = click_back(&mut c);
        assert!(outs.contains(&AchievementsOut::Back));
        assert!(!c.host.fancy_ui);
        assert!(c.host.player_inventory, "Close() returns to the inventory (vanilla IngameFancyUI.cs 169-181)");
        assert!(c.take_fx().contains(&FxSound::Legacy(ui_sound(SOUND_CLOSE))));
    }

    #[test]
    fn a_closed_page_takes_no_input_and_no_back_centre() {
        let mut c = AchievementsClient::default();
        assert!(c.update([10.0, 10.0], true).is_empty());
        assert_eq!(c.back_centre(), None);
    }

    #[test]
    fn the_clock_moves_one_tick_per_update_so_the_click_guard_clears() {
        let mut c = AchievementsClient::default();
        c.open_title([1280, 720], 1.0, &assets(), texts(), Vec::new());
        // Without ticks the guard (200 ms) holds, so a click at once does nothing.
        let p = c.back_centre().unwrap();
        assert!(c.update(p, true).is_empty());
        assert!(c.is_open());
        // After 13 ticks (216.7 ms) the click reaches the back button.
        wait_guard(&mut c);
        c.update(p, false);
        let outs = c.update(p, true);
        let out2 = c.update(p, false);
        assert!(outs.iter().chain(out2.iter()).any(|o| *o == AchievementsOut::Back));
        assert!(!c.is_open());
    }

    #[test]
    fn the_hover_on_back_plays_sound_12_once_and_the_toggle_click_is_the_filter_sound() {
        let mut c = AchievementsClient::default();
        c.open_title([1280, 720], 1.0, &assets(), texts(), Vec::new());
        let p = c.back_centre().unwrap();
        wait_guard(&mut c);
        c.update(p, false);
        c.update(p, false);
        let fx = c.take_fx();
        assert_eq!(fx.iter().filter(|f| **f == FxSound::Legacy(ui_sound(12))).count(), 1, "the back hover plays 12 once");
        assert!(c.is_open(), "a hover does not close the page");
    }

    #[test]
    fn the_feed_list_maps_names_categories_and_completion() {
        let mut f = AchievementFeed::default();
        let p = HostProgressFeed {
            bubbles: Vec::new(),
            bubbles_cut: false,
            achievement_done: vec![false, true],
            achievement_list: Some(vec![
                AchievementRec { name: "TIMBER".into(), category: 0, icon: 3, has_tracker: true },
                AchievementRec { name: "BUGS".into(), category: -1, icon: 0, has_tracker: false },
            ]),
            bestiary: None,
        };
        f.update(&p);
        let l = f.list(&|k| format!("<{k}>"));
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].friendly_name, "<Achievements.TIMBER_Name>");
        assert_eq!(l[0].category, Category::Slayer);
        assert!(!l[0].completed && l[1].completed, "the bits follow the list order");
        assert_eq!(l[0].icon_index, 3);
        assert_eq!(l[1].category, Category::None);
        // A later tick without the list keeps the list and takes the new bits.
        f.update(&HostProgressFeed { achievement_list: None, achievement_done: vec![true, true], ..p });
        let l = f.list(&|k| k.to_string());
        assert!(l[0].completed && l[1].completed);
        assert_eq!(l[0].name, "TIMBER");
    }
}

#[cfg(test)]
mod tracker_tests {
    use super::*;
    use crate::progress_feed::HostProgressFeed;

    fn feed_with_two() -> AchievementFeed {
        let mut f = AchievementFeed::default();
        let p = HostProgressFeed {
            bubbles: Vec::new(),
            bubbles_cut: false,
            achievement_done: vec![false, true],
            achievement_list: Some(vec![
                AchievementRec { name: "TRACKED".into(), category: 0, icon: 1, has_tracker: true },
                AchievementRec { name: "PLAIN".into(), category: 1, icon: 2, has_tracker: false },
            ]),
            bestiary: None,
        };
        f.update(&p);
        f
    }

    #[test]
    fn the_tracker_values_reach_the_list_by_index_and_only_the_tracked_item_has_one() {
        let mut f = feed_with_two();
        f.update_trackers(&[(0, Tracker::Int { value: 3, max: 10 })]);
        let list = f.list(&|_| String::new());
        assert_eq!(list[0].tracker, Some(Tracker::Int { value: 3, max: 10 }));
        assert_eq!(list[1].tracker, None, "no tracker in the feed for the plain one");
        assert!(list[1].completed && !list[0].completed);
    }

    #[test]
    fn an_open_page_takes_the_new_values_in_place_and_keeps_its_items() {
        let assets = crate::achievements_client::tests::assets();
        let f = feed_with_two();
        let list = f.list(&|_| String::new());
        let mut c = AchievementsClient::default();
        let texts = texts(&|_| String::new());
        c.open_title([1280, 720], 1.0, &assets, texts, list);
        c.refresh_trackers(&[(0, Tracker::Float { value: 0.25, max: 1.0 })]);
        let menu = c.menu.as_ref().expect("the page is open");
        assert_eq!(menu.achievements.len(), 2, "the items are the same");
        assert_eq!(menu.achievements[0].tracker, Some(Tracker::Float { value: 0.25, max: 1.0 }));
        c.refresh_trackers(&[]);
        assert_eq!(c.menu.as_ref().unwrap().achievements[0].tracker, None, "a tick without the tracker clears it");
    }
}
