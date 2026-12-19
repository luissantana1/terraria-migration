//! Plan 72, 10a.9b: the bestiary screen on the native client (`UIBestiaryTest`, `GameContent/UI/States/UIBestiaryTest.cs`).
//!
//! What this module does: the screen is built once (vanilla's `BestiaryUI`, `Main.cs` 6726), opened from the inventory's
//! bestiary button (`Main.cs` 43349-43365: the sound 12, `IngameFancyUI.OpenUIState(BestiaryUI)`, `OnOpenPage`), drawn and
//! updated by the Fancy UI layer (layer 12, `DrawInterface_12_IngameFancyUI`, `Main.cs` 47150), closed by the exit button
//! (`Click_GoBack`, C# 385-391: sound 11, then `IngameFancyUI.Close(quiet: true)`), and its search box takes the OS keyboard
//! (decision 127, the same box as `text_entry`).
//!
//! What it does NOT do (named, owed; see plan 72 "10a.9b status"): the entry list, the filters, the sort steps and the
//! kill, sighting and chat counts are empty (the database and the tracker are not in the client; decision 129 wants them as
//! a host input, and no such feed exists yet); the close's effect on `Main.playerInventory` and the open's `SetTalkNPC(-1)` are
//! recorded on [`IngameState`] only (no command kind for them); the mouse text and the item tooltip are returned as values and
//! not drawn; the rest of `IngameFancyUI.Draw` (the bars, the mouse over, the cursor) is layer 12's own owed part.

use trs_render::ui::{UiBatch, UiError};
use trs_ui::bestiary_screen::{BestiaryInput, BestiaryScreen, BestiaryTexts, Callbacks};
use trs_ui::bestiary_screen_flow::BestiaryOut;
use trs_ui::draw::{Assets, DrawInput};
use trs_ui::ingame::{IngameFancyUI, IngameHost};
use trs_ui::textdraw::TextInput;
use trs_ui::user_interface::FrameInput;

use crate::audio_adapt::ui_sound;
use crate::sound_effects::FxSound;
use crate::text_entry::{feed, EntryKey, EntryTarget, TextEntry, SEED_BOX_NO_LIMIT};

/// `SoundEngine.PlaySound(12)`: the bestiary button's click (`Main.cs` 43357).
pub const SOUND_BUTTON: i32 = 12;
/// `SoundEngine.PlaySound(11)`: the exit button's click (`UIBestiaryTest.Click_GoBack`, C# 387).
pub const SOUND_CANCEL: i32 = 11;

/// The fields of `Main` and the local player that `IngameFancyUI` and `IngameUIWindows` read and write. The client does not
/// own most of them yet (the chat, the chests, the signs, the map and the inventory are the host's or later parts), so each
/// is kept here at vanilla's start value and written by the calls that vanilla makes. `sounds` is the sound ids queued.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IngameState {
    /// `Main.inFancyUI`.
    pub fancy_ui: bool,
    /// `Main.playerInventory` (`Close` sets it when the closed state is not a virtual keyboard or the emote menu).
    pub player_inventory: bool,
    /// `Main.LocalPlayer.talkNPC` (-1 when nobody is talked to).
    pub talk_npc: i32,
    /// `Main.LocalPlayer.chest` (-1 when no chest is open).
    pub chest: i32,
    /// `Main.mapFullscreen`.
    pub map_fullscreen: bool,
    /// The sound ids queued since the last drain (`SoundEngine.PlaySound`).
    pub sounds: Vec<i32>,
}

impl Default for IngameState {
    fn default() -> Self {
        Self { fancy_ui: false, player_inventory: false, talk_npc: -1, chest: -1, map_fullscreen: false, sounds: Vec::new() }
    }
}

impl IngameHost for IngameState {
    fn map_fullscreen(&self) -> bool {
        self.map_fullscreen
    }
    fn set_map_fullscreen(&mut self, value: bool) {
        self.map_fullscreen = value;
    }
    fn building_mode(&self) -> bool {
        false
    }
    fn exit_building_mode(&mut self, _quiet: bool) {}
    fn ingame_options_open(&self) -> bool {
        false
    }
    fn close_ingame_options(&mut self, _quiet: bool) {}
    fn fancy_ui_open(&self) -> bool {
        self.fancy_ui
    }
    /// `IngameFancyUI.Close(quiet)`: `inFancyUI` false, the close sound unless quiet, `playerInventory` true (the closed state
    /// is the bestiary, not a virtual keyboard or the emote menu), and the state cleared (the caller drops the screen).
    fn close_fancy_ui(&mut self, quiet: bool) {
        self.fancy_ui = false;
        if !quiet {
            self.sounds.push(SOUND_CANCEL);
        }
        self.player_inventory = true;
    }
    fn set_fancy_ui(&mut self, value: bool) {
        self.fancy_ui = value;
    }
    fn set_capture_inactive(&mut self) {}
    fn talk_npc(&self) -> i32 {
        self.talk_npc
    }
    /// `SetTalkNPC(-1)`, `npcChatCornerItem = 0`, `npcChatText = ""`: the open's first step (`Main.cs` 43354).
    fn end_npc_talk(&mut self) {
        self.talk_npc = -1;
    }
    fn close_sign(&mut self, _quiet: bool) {}
    fn cancel_hair_window(&mut self, _quiet: bool) {}
    fn cancel_clothes_window(&mut self, _quiet: bool) {}
    fn tile_entity_anchor_in_use(&self) -> bool {
        false
    }
    fn clear_tile_entity_anchor(&mut self) {}
    fn chest(&self) -> i32 {
        self.chest
    }
    fn set_chest(&mut self, value: i32) {
        self.chest = value;
    }
    fn player_inventory(&self) -> bool {
        self.player_inventory
    }
    fn set_player_inventory(&mut self, value: bool) {
        self.player_inventory = value;
    }
    fn set_npc_shop_index_zero(&mut self) {}
    fn close_creative_menu(&mut self) {}
    fn close_new_crafting(&mut self) {}
    fn clear_crafting_hacks(&mut self) {}
    fn play_close_sound(&mut self) {
        self.sounds.push(SOUND_CANCEL);
    }
    fn clear_chat(&mut self) {}
}

/// The bestiary's texts from the localization (`Language.GetTextValue`): `lookup` returns the text of a key, empty when missing.
/// The placeholders are kept in the text (`{Count}`, `{Percent}`), as the screen expects them.
pub fn texts(lookup: &dyn Fn(&str) -> String) -> BestiaryTexts {
    BestiaryTexts {
        back: lookup("UI.Back"),
        filters_format: lookup("BestiaryInfo.Filters"),
        percent_collected_format: lookup("BestiaryInfo.PercentCollected"),
        // The placeholder range text of `UIBestiaryTest` before the first fill (C# 348-352 uses this sample text).
        range_placeholder: "9000-9999 (9001)".to_string(),
        search_placeholder: lookup("UI.PlayerNameSlot"),
    }
}

/// The client's bestiary: the screen (once built), the Fancy UI state, the search box and the values of this frame.
pub struct BestiaryClient {
    /// Plan 72, 10a.9 decision 2: the tracker rows of the progress feed (kills, nearby and chat flags per NPC type), kept for the
    /// entries when the bestiary's database is ported (owed: no entry is drawn from them yet). Empty until the first block.
    pub tracker: Vec<crate::progress_feed::BestiaryRow>,
    screen: Option<BestiaryScreen>,
    fancy: IngameFancyUI,
    host: IngameState,
    /// The OS keyboard's box while the search takes text (`EntryTarget::BestiarySearch`).
    entry: Option<TextEntry>,
    /// The search text before the box opened (Escape returns to it).
    search_before: String,
    /// The sounds queued for the audio driver (taken once per frame).
    fx: Vec<FxSound>,
    /// The completion text while the progress bar is hovered (`MouseText`), this frame.
    pub mouse_text: Option<String>,
    /// The item of the hovered info line and its notes (`HoverItem`), this frame.
    pub hover_item: Option<(i32, String)>,
    /// The time base of the UI's double click (`GameTime`), in milliseconds since this client started.
    clock: std::time::Instant,
    last_ms: f64,
}

impl Default for BestiaryClient {
    fn default() -> Self {
        Self {
            tracker: Vec::new(),
            screen: None,
            fancy: IngameFancyUI::default(),
            host: IngameState::default(),
            entry: None,
            search_before: String::new(),
            fx: Vec::new(),
            mouse_text: None,
            hover_item: None,
            clock: std::time::Instant::now(),
            last_ms: 0.0,
        }
    }
}

/// The screen's input with no entries: vanilla's database is not in the client (see the module doc).
fn empty_input(screen: [f32; 2], ui_scale: f32, assets: &Assets, texts: &BestiaryTexts) -> BestiaryInput {
    BestiaryInput {
        screen,
        ui_scale,
        entries: Vec::new(),
        filters: Vec::new(),
        fits: Vec::new(),
        sort_steps: Vec::new(),
        texts: texts.clone(),
        callbacks: Callbacks {
            compare: Box::new(|_, _, _| 0),
            before_sort: Box::new(|_| {}),
            search_mask: Box::new(|_| Vec::new()),
        },
        assets: assets.clone(),
    }
}

impl BestiaryClient {
    /// Whether the bestiary is the open fancy UI state (`Main.InGameUI.CurrentState is UIBestiaryTest`).
    pub fn is_open(&self) -> bool {
        self.screen.is_some()
    }

    /// Whether the search box takes this frame's typed text (the window starts or stops the OS text input).
    pub fn text_input_wanted(&self) -> bool {
        self.entry.is_some()
    }

    /// The effect sounds queued since the last call, taken (the window queues them on the audio driver).
    pub fn take_fx(&mut self) -> Vec<FxSound> {
        self.drain_sounds();
        std::mem::take(&mut self.fx)
    }

    /// The frame's time in milliseconds (vanilla's `GameTime.TotalGameTime`), and the step since the last frame.
    fn frame_times(&mut self) -> (f64, f64) {
        let now = self.clock.elapsed().as_secs_f64() * 1000.0;
        let elapsed = (now - self.last_ms).max(0.0);
        self.last_ms = now;
        (now, elapsed)
    }

    fn frame_input(&mut self, mouse: [f32; 2], left: bool, right: bool) -> FrameInput {
        let (total_ms, elapsed_ms) = self.frame_times();
        FrameInput { mouse, left, right, scroll: 0, total_ms, elapsed_ms, game_menu: false, ignore_mouse_interface: false }
    }

    /// The bestiary button's click (`DrawBestiaryIcon`, `Main.cs` 43349-43365): the sound 12, `SetTalkNPC(-1)`, then the open
    /// (`OpenUIState` covers the frame, clears the chat and closes the ingame windows when the fancy UI was closed) and
    /// `OnOpenPage`. The screen is built on the first open and kept (vanilla's `BestiaryUI` is one object).
    pub fn open_from_button(&mut self, mouse: [f32; 2], screen: [f32; 2], ui_scale: f32, assets: &Assets, texts: &BestiaryTexts) {
        self.host.end_npc_talk();
        self.host.sounds.push(SOUND_BUTTON);
        self.drain_sounds();
        let frame = self.frame_input(mouse, false, false);
        if self.screen.is_none() {
            self.screen = Some(BestiaryScreen::new(empty_input(screen, ui_scale, assets, texts)));
        }
        self.fancy.open_ui_state(&mut self.host, true);
        if let Some(s) = self.screen.as_mut() {
            s.open(&frame);
        }
        self.drain_sounds();
    }

    /// The exit button (`Click_GoBack`): the sound 11, then `IngameFancyUI.Close(quiet: true)`; the screen is dropped.
    pub fn close(&mut self) {
        self.host.sounds.push(SOUND_CANCEL);
        self.drain_sounds();
        self.host.close_fancy_ui(true);
        self.screen = None;
        self.entry = None;
        self.mouse_text = None;
        self.hover_item = None;
    }

    /// Moves the queued sounds into the effect queue (`SoundEngine.PlaySound` by id, the defaults of `ui_sound`).
    fn drain_sounds(&mut self) {
        if let Some(s) = self.screen.as_mut() {
            self.host.sounds.extend(s.take_sounds());
        }
        self.fx.extend(self.host.sounds.drain(..).map(|id| FxSound::Legacy(ui_sound(id))));
    }

    /// The Fancy UI's update for this frame: the screen's mouse and clicks, and its out events. `Back` closes the screen;
    /// `SearchToggled` opens or closes the search box; the mouse text and the item hover are kept for the frame.
    pub fn update(&mut self, mouse: [f32; 2], left: bool, right: bool) {
        self.mouse_text = None;
        self.hover_item = None;
        let frame = self.frame_input(mouse, left, right);
        let outs = match self.screen.as_mut() {
            Some(s) => s.update(&frame),
            None => return,
        };
        self.drain_sounds();
        for out in outs {
            match out {
                BestiaryOut::Back => {
                    self.close();
                    return;
                }
                BestiaryOut::SearchToggled => self.search_toggled(),
                BestiaryOut::MouseText(text) => self.mouse_text = Some(text),
                BestiaryOut::HoverItem { item_id, notes } => self.hover_item = Some((item_id, notes)),
                // The screen has already applied these (the grid, the filters, the sort, the entry selection, the paging and
                // the search text): nothing for the client to do.
                BestiaryOut::OpenEntry { .. }
                | BestiaryOut::GridToggled { .. }
                | BestiaryOut::FilterToggled { .. }
                | BestiaryOut::SortClicked { .. }
                | BestiaryOut::Page { .. }
                | BestiaryOut::SearchChanged { .. } => {}
            }
        }
    }

    /// `UISearchBar` click: the box opens with the screen's text (taking the OS keyboard) or closes.
    fn search_toggled(&mut self) {
        let Some(s) = self.screen.as_ref() else { return };
        if s.is_writing() {
            self.search_before = s.state.search.clone();
            self.entry = Some(TextEntry { target: EntryTarget::BestiarySearch, title: String::new(), text: self.search_before.clone(), max_units: SEED_BOX_NO_LIMIT });
        } else {
            self.entry = None;
        }
    }

    /// Feeds one frame's committed text and key presses (decision 127) to the open search box. Each change is set on the
    /// screen's search (the contents refresh there). Enter keeps the text, Escape returns to the text the box opened with.
    pub fn feed_text(&mut self, typed: &str, keys: &[u32]) {
        let Some(mut e) = self.entry.take() else { return };
        let key = feed(&mut e, typed, keys);
        let Some(s) = self.screen.as_mut() else { return };
        match key {
            None => {
                let _ = s.set_search_text(&e.text);
                self.entry = Some(e);
            }
            Some(EntryKey::Submit) => {
                let _ = s.set_search_text(&e.text);
                s.end_writing();
            }
            Some(EntryKey::Cancel) => {
                let before = self.search_before.clone();
                let _ = s.set_search_text(&before);
                s.end_writing();
            }
        }
    }

    /// The screen's draw (`UIBestiaryTest.Draw`), with the text draw's values of the frame. Nothing is drawn while closed.
    pub fn draw(&mut self, mouse: [f32; 2], left: bool, pulse: u8, batch: &mut UiBatch) -> Result<(), UiError> {
        let Some(s) = self.screen.as_mut() else { return Ok(()) };
        let input = DrawInput {
            mouse,
            left,
            trigger_left: left,
            ignore_mouse_interface: false,
            using_gamepad: false,
            text: TextInput { pulse, mouse, glyph_time: 0.0 },
        };
        s.draw(input, batch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_adapt::ui_sound;
    use trs_ui::draw::Assets;

    /// The client's table with empty fonts (the text widgets need them; the glyphs are the ones the screen's tests use).
    fn fixture_assets() -> Assets {
        use trs_ui::textdraw::{FontEntry, TextFonts};
        let mut a = Assets::production();
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = std::collections::HashMap::new();
                glyphs.insert(' ', trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0; 3] });
                FontEntry { font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' }, pages: Vec::new() }
            })
            .collect();
        a.set_fonts(TextFonts::new(entries, glyph, false));
        a
    }

    fn texts_fixture() -> BestiaryTexts {
        texts(&|k: &str| k.to_string())
    }

    fn fx_ids(fx: &[FxSound]) -> Vec<i32> {
        fx.iter()
            .filter_map(|f| match f {
                FxSound::Legacy(r) if *r == ui_sound(SOUND_BUTTON) => Some(SOUND_BUTTON),
                FxSound::Legacy(r) if *r == ui_sound(SOUND_CANCEL) => Some(SOUND_CANCEL),
                _ => None,
            })
            .collect()
    }

    /// The button's open: sound 12, the fancy UI on, the cover set, the screen built and open (C# 43357-43361).
    #[test]
    fn the_button_plays_12_and_opens_the_fancy_ui() {
        let mut b = BestiaryClient::default();
        let assets = fixture_assets();
        b.open_from_button([0.0, 0.0], [1280.0, 720.0], 1.0, &assets, &texts_fixture());
        assert!(b.is_open());
        assert!(b.host.fancy_ui);
        assert_eq!(fx_ids(&b.take_fx()), vec![SOUND_BUTTON]);
        assert_eq!(b.host.talk_npc, -1);
    }

    /// The exit (`Click_GoBack`, C# 385-391): sound 11, then `Close(quiet: true)`: no second sound, the fancy flag clear, the
    /// inventory flag set (`Close` sets `playerInventory` for this state), the screen dropped.
    #[test]
    fn the_exit_plays_11_closes_quietly_and_sets_the_inventory_flag() {
        let mut b = BestiaryClient::default();
        let assets = fixture_assets();
        b.open_from_button([0.0, 0.0], [1280.0, 720.0], 1.0, &assets, &texts_fixture());
        b.take_fx();
        b.close();
        assert!(!b.is_open());
        assert!(!b.host.fancy_ui);
        assert!(b.host.player_inventory);
        assert_eq!(fx_ids(&b.take_fx()), vec![SOUND_CANCEL]);
    }

    /// A quiet close through `IngameFancyUI.Close(quiet: true)` plays nothing (the `CloseAll` path, C# 'Close' quiet flag).
    #[test]
    fn a_quiet_fancy_close_plays_no_sound() {
        let mut host = IngameState { fancy_ui: true, ..IngameState::default() };
        host.close_fancy_ui(true);
        assert!(host.sounds.is_empty());
        assert!(!host.fancy_ui);
    }

    /// The search box: the screen's toggle opens the box with the screen's text; typed text reaches the screen's search;
    /// Escape returns to the text the box opened with and lets go of the box (decision 127).
    #[test]
    fn the_search_box_types_into_the_screen_and_escape_returns_to_the_start_text() {
        let mut b = BestiaryClient::default();
        let assets = fixture_assets();
        b.open_from_button([0.0, 0.0], [1280.0, 720.0], 1.0, &assets, &texts_fixture());
        b.take_fx();
        // The screen's click sets `writing` (its toggle), then the box opens with the screen's text.
        b.screen.as_mut().unwrap().state.search = "wo".to_string();
        b.screen.as_mut().unwrap().state.writing = true;
        b.search_toggled();
        assert!(b.text_input_wanted());
        b.feed_text("rm", &[]);
        assert_eq!(b.screen.as_ref().unwrap().state.search, "worm");
        b.feed_text("", &[crate::text_entry::KEY_ESCAPE]);
        assert!(!b.text_input_wanted());
        assert_eq!(b.screen.as_ref().unwrap().state.search, "wo");
        assert!(!b.screen.as_ref().unwrap().is_writing());
    }

    /// Enter keeps the typed text and lets go of the box.
    #[test]
    fn enter_keeps_the_search_text() {
        let mut b = BestiaryClient::default();
        let assets = fixture_assets();
        b.open_from_button([0.0, 0.0], [1280.0, 720.0], 1.0, &assets, &texts_fixture());
        b.screen.as_mut().unwrap().state.writing = true;
        b.search_toggled();
        b.feed_text("slime", &[]);
        b.feed_text("", &[crate::text_entry::KEY_RETURN]);
        assert_eq!(b.screen.as_ref().unwrap().state.search, "slime");
        assert!(!b.text_input_wanted());
    }

    /// Nothing is drawn or fed while the screen is closed (the layer draws nothing until the fancy UI is open).
    #[test]
    fn a_closed_screen_takes_no_input_and_draws_nothing() {
        let mut b = BestiaryClient::default();
        b.update([0.0, 0.0], true, false);
        assert!(b.fx.is_empty());
        b.feed_text("x", &[]);
        assert!(!b.text_input_wanted());
        let mut batch = UiBatch::default();
        assert!(b.draw([0.0, 0.0], false, 0, &mut batch).is_ok());
    }

    /// The texts are the vanilla keys (`UI.Back`, `BestiaryInfo.Filters`, `BestiaryInfo.PercentCollected`, `UI.PlayerNameSlot`).
    #[test]
    fn the_texts_are_the_vanilla_keys() {
        let t = texts_fixture();
        assert_eq!(t.back, "UI.Back");
        assert_eq!(t.filters_format, "BestiaryInfo.Filters");
        assert_eq!(t.percent_collected_format, "BestiaryInfo.PercentCollected");
        assert_eq!(t.search_placeholder, "UI.PlayerNameSlot");
    }
}
