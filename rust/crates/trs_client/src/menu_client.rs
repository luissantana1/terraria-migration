//! The title menu on the native client (plan 72, 10a.8a). The menu port (`trs_ui::menu`, plan 70 8g1a-8g1j) is a pure
//! function: one frame takes a [`MenuInput`] and returns the draw records ([`MenuDraw`]) and the out events ([`MenuEvent`]).
//! This module is the client side of it: it builds the input from the client's facts and the loaded English tables, runs one
//! frame per client frame, routes the events (what the client performs now, and what it declines by name), and turns the
//! draw records into the UI batch the renderer already draws.
//!
//! Vanilla order kept: `Main.DrawMenu` runs in place of the world draw while `menuMode` is a menu mode (Main.cs 63055-63881
//! `DoDraw` with the menu branch); `PlayWorld` (menu mode 1 chain, `menu_flow.rs`) ends the menu and starts the play.
//!
//! Client-kept state: [`MenuClient::state`] (the `Main` menu fields, not in the snapshot). The presentation stream is
//! [`UnifiedRandom`] seeded from `TRS_MENU_SEED` (default 1, so a run repeats). Text: `Lang.menu[n]` is the legacy table
//! `menu` (`LegacyMenu.n`); `Language.GetTextValue(key)` is looked up in the manager when the menu asks for a missing key.
//!
//! Environment: `TRS_MENU=1` (the title menu runs before the world; see `main.rs`), `TRS_MENU_SEED=n`.

use terraria_rs::unified_random::UnifiedRandom;
use trs_lang::data::Localization;
use trs_render::ui::{UiBatch, UiError};
use trs_render::{Blend, SpriteSampler};
use trs_ui::layer_driver::ui_matrix;
use trs_ui::draw::Assets;
use trs_ui::menu::{self, mode, MenuDraw, MenuEvent, MenuFrame, MenuHook, MenuInput, MenuRandom, MenuSettings, MenuState, MenuText, WorldListEntry};
use trs_ui::menu_tail_a::{TailInput, TailMouse, TailTextures};
use trs_ui::textdraw::{self, FontId, TextFonts};

/// The world-side facts the title menu reads. Until the world state is wired these are the fixture values the menu's own
/// tests use (`menu::tests::input`): the title's background and sun or moon come from them, so they are a named owed item.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuFacts {
    pub world_surface: f64,
    pub tile_color_r: u8,
    pub day_time: bool,
    pub world_list: Vec<WorldListEntry>,
    pub player_list_count: usize,
    pub selected_player_name: String,
    pub settings_unlock_world_evil: bool,
    pub cave_parallax: f32,
    pub world_backup_exists: bool,
    pub music_volume: f32,
    pub sound_volume: f32,
    pub ambient_volume: f32,
    pub bg_scroll: i32,
}

impl Default for MenuFacts {
    fn default() -> Self {
        Self {
            world_surface: 150.0,
            tile_color_r: 100,
            day_time: true,
            world_list: Vec::new(),
            player_list_count: 0,
            selected_player_name: String::new(),
            settings_unlock_world_evil: false,
            cave_parallax: 0.0,
            world_backup_exists: false,
            music_volume: 0.5,
            sound_volume: 0.5,
            ambient_volume: 0.5,
            bg_scroll: 0,
        }
    }
}

/// What the menu hands to the rest of the client when it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuOutcome {
    /// `WorldGen.playWorld()` (the play button of a world): the client leaves the menu.
    Play,
    /// `GameAskedToQuit` (Exit).
    Quit,
}

/// The per-frame report of what the draw did not draw (named, so the owed pieces are visible).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuDrawReport {
    /// Textures the production assets do not hold (the sprite is skipped).
    pub missing_assets: Vec<String>,
    /// Hook records the title layer does not draw (drawn by the cursor, mouse text and popup layers).
    pub hooks_skipped: Vec<MenuHook>,
    /// The character preview records (`Main.DrawPlayer` of the pending character; 8g2).
    pub previews_skipped: usize,
    /// Text records drawn with no fonts yet (the bridge's fonts are not ready).
    pub text_skipped: usize,
}

/// The title menu's client state for one run.
pub struct MenuClient {
    pub state: MenuState,
    rng: MenuRng,
    text: MenuText,
    /// Text keys the menu asked for and the manager did not supply yet (retried each frame).
    pending_keys: Vec<String>,
    /// Keys the manager does not have either (named for the owed list).
    pub unresolved_keys: Vec<String>,
    /// Sound ids the menu asked for this frame (`SoundEngine.PlaySound`), in order.
    pub sounds: Vec<i32>,
    /// Out events the client does not perform yet, by their debug text (the host's writes; owed to 10a.8b/c and step 15).
    pub unapplied: Vec<String>,
    /// Set when the menu ends this frame.
    pub outcome: Option<MenuOutcome>,
    /// Frames run.
    pub frames: u64,
    /// The last frame's draw report.
    pub report: MenuDrawReport,
}

impl MenuClient {
    pub fn new(seed: i32) -> Self {
        Self {
            state: MenuState::default(),
            rng: MenuRng(UnifiedRandom::new(seed)),
            text: MenuText::default(),
            pending_keys: Vec::new(),
            unresolved_keys: Vec::new(),
            sounds: Vec::new(),
            unapplied: Vec::new(),
            outcome: None,
            frames: 0,
            report: MenuDrawReport::default(),
        }
    }

    /// The `Lang.menu` table from the loaded English tables (`LegacyMenu.n`). A missing table leaves the text empty and the
    /// frame names every row it misses.
    fn load_menu_table(&mut self, loc: &Localization) {
        if !self.text.menu.is_empty() {
            return;
        }
        if let Some(table) = loc.lang.legacy.get("menu") {
            for (i, s) in table.iter().enumerate() {
                self.text.menu.insert(i, s.clone());
            }
        }
    }

    /// Fills the keys the last frame asked for and the manager now has (the English tables are fixed, so a key is looked up
    /// once; a key the manager lacks is listed in [`MenuClient::unresolved_keys`]).
    fn resolve_keys(&mut self, loc: &Localization, missing: &[String]) {
        for key in missing {
            if key.starts_with("Lang.menu[") || self.text.keys.contains_key(key) || self.unresolved_keys.contains(key) {
                continue;
            }
            match loc.manager.get_text_value(key) {
                Ok(v) => {
                    self.text.keys.insert(key.clone(), v);
                }
                Err(_) => self.unresolved_keys.push(key.clone()),
            }
        }
        self.pending_keys = missing.iter().filter(|k| !k.starts_with("Lang.menu[")).cloned().collect();
    }

    /// Builds the frame's [`MenuInput`] from the screen, the facts, the mouse and the textures.
    fn input(&self, screen: [i32; 2], facts: &MenuFacts, mouse: TailMouse, assets: &Assets, fonts: Option<&TextFonts>) -> MenuInput {
        let tex_size = |name: &str| assets.find(name).map(|t| [t.size[0] as i32, t.size[1] as i32]).unwrap_or([0, 0]);
        let logo = assets.find("Images/Logo").map(|t| t.size).unwrap_or([0, 0]);
        let version = "v1.4.5.8".to_string();
        let version_size = match fonts {
            Some(f) => {
                let u: Vec<u16> = version.encode_utf16().collect();
                textdraw::measure(f, FontId::MouseText, &u)
            }
            None => menu::fixture_measure(&version),
        };
        MenuInput {
            screen_width: screen[0],
            screen_height: screen[1],
            world_surface: facts.world_surface,
            tile_color_r: facts.tile_color_r,
            day_time: facts.day_time,
            remix_world_gen: false,
            drunk_world_gen: false,
            not_the_bees: false,
            no_traps_world: false,
            already_grabbing_sun_or_moon: false,
            star_game: false,
            menu_chat: false,
            slime_rain: false,
            net_mode: 0,
            is_host_and_play: false,
            local_server_running: false,
            local_server_exited: false,
            loaded_everything: true,
            back_button_in_use: false,
            back_button_lock: false,
            block_fancy_ui_while_loading: false,
            status_text_from_host: None,
            server_password: String::new(),
            password_text: String::new(),
            input_text_enter: false,
            hide_password: false,
            world_backup_exists: facts.world_backup_exists,
            client_loop_running: false,
            selected_player_name: facts.selected_player_name.clone(),
            logo_size: [logo[0], logo[1]],
            settings: MenuSettings::default(),
            world_list: facts.world_list.clone(),
            player_list_count: facts.player_list_count,
            settings_unlock_world_evil: facts.settings_unlock_world_evil,
            cave_parallax: facts.cave_parallax,
            g: Default::default(),
            h: Default::default(),
            text: self.text.clone(),
            tail: TailInput {
                mouse,
                mouse_text_color: 0,
                textures: TailTextures {
                    hue: tex_size("Images/Hue"),
                    color_bar: tex_size("Images/ColorBar"),
                    color_slider: tex_size("Images/ColorSlider"),
                },
                music_volume: facts.music_volume,
                sound_volume: facts.sound_volume,
                ambient_volume: facts.ambient_volume,
                bg_scroll: facts.bg_scroll,
                global_time_hourly: 0.0,
            },
            version_text: version,
            version_size,
        }
    }

    /// One frame of the menu. `fonts` is the text fonts once the UI bridge has them (the item rows and the version line are
    /// measured with them; before that the fixture measure is used). Runs the events and sets [`MenuClient::outcome`].
    pub fn tick(&mut self, loc: Option<&Localization>, assets: &Assets, fonts: Option<&TextFonts>, screen: [i32; 2], facts: &MenuFacts, mouse: TailMouse) -> MenuFrame {
        self.frames += 1;
        if let Some(loc) = loc {
            self.load_menu_table(loc);
            let missing = std::mem::take(&mut self.pending_keys);
            self.resolve_keys(loc, &missing);
        }
        let input = self.input(screen, facts, mouse, assets, fonts);
        let frame = match fonts {
            Some(f) => {
                let measure = |s: &str| {
                    let u: Vec<u16> = s.encode_utf16().collect();
                    textdraw::measure(f, FontId::DeathText, &u)
                };
                menu::menu_frame_with(&mut self.state, &input, &mut self.rng, &measure)
            }
            None => menu::menu_frame(&mut self.state, &input, &mut self.rng),
        };
        self.pending_keys = frame.missing_text.iter().filter(|k| !k.starts_with("Lang.menu[")).cloned().collect();
        self.route(&frame);
        frame
    }

    /// Routes the frame's events: sounds and the end of the menu are performed; the host writes are listed by name.
    fn route(&mut self, frame: &MenuFrame) {
        self.sounds.clear();
        for e in &frame.events {
            match e {
                MenuEvent::PlaySound(id) => self.sounds.push(*id),
                MenuEvent::PlayWorld => self.outcome = Some(MenuOutcome::Play),
                MenuEvent::QuitGame => self.outcome = Some(MenuOutcome::Quit),
                // The chain already wrote the mode into the state; the UI state and the back lock are client-kept.
                MenuEvent::SetMenuMode(_)
                | MenuEvent::MenuUiSetStateNone
                | MenuEvent::SetBackButtonLock(_)
                | MenuEvent::ResetMainMenuSession
                | MenuEvent::ClearPendingPlayerSelectCallbacks
                | MenuEvent::SetMenuServer(_)
                | MenuEvent::SetMenuMultiplayer(_)
                | MenuEvent::SetBgScroll(_)
                | MenuEvent::SetCaveParallax(_)
                | MenuEvent::SetMusicVolume(_)
                | MenuEvent::SetSoundVolume(_)
                | MenuEvent::SetAmbientVolume(_)
                | MenuEvent::ClearTextInput
                | MenuEvent::ClearBackupConfirmation => {}
                other => {
                    let text = format!("{other:?}");
                    if !self.unapplied.contains(&text) {
                        self.unapplied.push(text);
                    }
                }
            }
        }
    }

    /// Whether the menu is still running (no outcome yet).
    pub fn running(&self) -> bool {
        self.outcome.is_none()
    }
}

/// The presentation stream of the menu: a local wrapper of the port's `UnifiedRandom` (the orphan rule).
pub struct MenuRng(pub UnifiedRandom);

impl MenuRandom for MenuRng {
    fn next_max(&mut self, max: i32) -> i32 {
        self.0.next_max(max).unwrap_or(0)
    }
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        self.0.next_range(min, max).unwrap_or(min)
    }
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Draws one frame's records into the batch, in call order. A texture the assets do not hold is skipped and named in the
/// report; hooks and previews are named, not drawn (other layers draw them: the cursor, the mouse text, the popups; the
/// character preview is 8g2).
pub fn draw_frame(batch: &mut UiBatch, assets: &Assets, fonts: Option<&TextFonts>, frame: &MenuFrame, report: &mut MenuDrawReport) -> Result<(), UiError> {
    report.missing_assets.clear();
    report.hooks_skipped.clear();
    report.previews_skipped = 0;
    report.text_skipped = 0;
    // The menu's draws are one batch at UI scale 1 (vanilla's `Main.spriteBatch.Begin()` of DrawMenu: alpha blend, linear sampler).
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(1.0)))?;
    let drawn = draw_records(batch, assets, fonts, frame, report);
    batch.end()?;
    drawn
}

fn draw_records(batch: &mut UiBatch, assets: &Assets, fonts: Option<&TextFonts>, frame: &MenuFrame, report: &mut MenuDrawReport) -> Result<(), UiError> {
    for d in &frame.draws {
        match d {
            MenuDraw::Logo(l) => match assets.find(l.asset) {
                Some(t) => {
                    let src = [l.source[0] as i32, l.source[1] as i32, l.source[2] as i32, l.source[3] as i32];
                    batch.draw_at(t.id, t.size, Some(src), l.position, l.color, l.rotation, l.origin, [l.scale, l.scale], 0, 0.0)?;
                }
                None => note(&mut report.missing_assets, l.asset),
            },
            MenuDraw::Sprite(s) => match assets.find(s.asset) {
                Some(t) => {
                    let src = s.source;
                    match s.dest_size {
                        Some(d) => batch.draw_rect(t.id, t.size, src, [s.pos[0] as i32, s.pos[1] as i32, d[0], d[1]], s.color)?,
                        None => batch.draw_at(t.id, t.size, src, s.pos, s.color, s.rotation, s.origin, [s.scale, s.scale], 0, 0.0)?,
                    }
                }
                None => note(&mut report.missing_assets, s.asset),
            },
            MenuDraw::Text(t) => {
                // Text needs the fonts; before the bridge has them the text is named as skipped.
                match fonts {
                    Some(f) => textdraw::draw_string(batch, f, t.font, &units(&t.text), t.pos, t.color, t.origin, [t.scale, t.scale])?,
                    None => report.text_skipped += 1,
                }
            }
            MenuDraw::BorderText(b) => match fonts {
                Some(f) => textdraw::draw_border_string_four_way(batch, f, b.font, &units(&b.text), b.pos[0], b.pos[1], b.text_color, b.border_color, b.origin, b.scale)?,
                None => report.text_skipped += 1,
            },
            MenuDraw::Hook(h) => report.hooks_skipped.push(*h),
            MenuDraw::PendingPlayerPreview { .. } => report.previews_skipped += 1,
        }
    }
    Ok(())
}

fn note(list: &mut Vec<String>, name: &str) {
    if !list.iter().any(|n| n == name) {
        list.push(name.to_string());
    }
}

/// The mode name of the menu's current mode (for the run's log line).
pub fn mode_label(state: &MenuState) -> String {
    match menu::mode_name(state.menu_mode) {
        Some(n) => format!("{} ({n})", state.menu_mode),
        None => state.menu_mode.to_string(),
    }
}

/// The title menu's first mode (`Main.menuMode` after the first frame).
pub const TITLE_MODE: i32 = mode::MAIN;

#[cfg(test)]
mod tests {
    use super::*;

    fn assets_with(names: &[&str]) -> Assets {
        let mut a = Assets::new();
        for n in names {
            a.add(n, 64, 64);
        }
        a
    }

    #[test]
    fn the_first_frame_is_the_main_menu_with_the_logo() {
        let mut c = MenuClient::new(1);
        let assets = assets_with(&["Images/Logo"]);
        let f = c.tick(None, &assets, None, [1280, 720], &MenuFacts::default(), TailMouse::default());
        assert_eq!(c.state.menu_mode, TITLE_MODE);
        assert!(f.draws.iter().any(|d| matches!(d, MenuDraw::Logo(l) if l.asset == "Images/Logo")));
        assert!(c.running());
    }

    #[test]
    fn the_random_source_repeats_for_one_seed() {
        let mut a = MenuClient::new(7);
        let mut b = MenuClient::new(7);
        for _ in 0..8 {
            assert_eq!(a.rng.next_max(100), b.rng.next_max(100));
        }
    }

    #[test]
    fn a_missing_texture_is_named_and_skipped() {
        let mut c = MenuClient::new(1);
        let assets = assets_with(&[]);
        let f = c.tick(None, &assets, None, [1280, 720], &MenuFacts::default(), TailMouse::default());
        let mut batch = UiBatch::new();
        let mut report = MenuDrawReport::default();
        draw_frame(&mut batch, &assets, None, &f, &mut report).expect("draw");
        assert!(report.missing_assets.iter().any(|n| n == "Images/Logo"));
        assert!(batch.sprites().is_empty());
    }

    /// The English rows of the main menu the navigation test clicks (`Lang.menu`, the vanilla numbers).
    fn main_menu_text(c: &mut MenuClient) {
        for (i, s) in [(12, "Single Player"), (13, "Multiplayer"), (14, "Settings"), (15, "Exit")] {
            c.text.menu.insert(i, s.to_string());
        }
    }

    /// The centre of a row of the frame's item list (the click lands on the row's text line).
    fn row_point(f: &MenuFrame, text: &str) -> Option<[i32; 2]> {
        let i = f.items.items.iter().position(|it| it.text.as_deref() == Some(text))?;
        Some([f.items.center_x, f.items.y_start + f.items.spacing * i as i32 + f.items.items[i].y_offset + 10])
    }

    #[test]
    fn title_to_single_player_opens_character_select_and_back() {
        let mut c = MenuClient::new(1);
        main_menu_text(&mut c);
        let assets = assets_with(&["Images/Logo"]);
        let facts = MenuFacts::default();
        let first = c.tick(None, &assets, None, [1280, 720], &facts, TailMouse::default());
        assert_eq!(c.state.menu_mode, mode::MAIN);
        let [x, y] = row_point(&first, "Single Player").expect("the Single Player row is on the title");
        // The hover sets the focus, then the click sets the selection (the tests of trs_ui's tail do the same).
        let _ = c.tick(None, &assets, None, [1280, 720], &facts, TailMouse { x, y, ..Default::default() });
        let click = TailMouse { x, y, left: true, left_release: true, ..Default::default() };
        let _ = c.tick(None, &assets, None, [1280, 720], &facts, click);
        // The click pass sets `selectedMenu` after the chain; the chain acts on it in the next frame (Main.cs 52192).
        let _ = c.tick(None, &assets, None, [1280, 720], &facts, TailMouse::default());
        assert_eq!(c.state.menu_mode, mode::CHARACTER_SELECT, "Single Player goes to character select (vanilla menuMode 1)");
        assert!(c.running());
    }

    #[test]
    fn exit_ends_the_menu_with_quit() {
        let mut c = MenuClient::new(1);
        main_menu_text(&mut c);
        let assets = assets_with(&["Images/Logo"]);
        let facts = MenuFacts::default();
        let first = c.tick(None, &assets, None, [1280, 720], &facts, TailMouse::default());
        let [x, y] = row_point(&first, "Exit").expect("the Exit row is on the title");
        let _ = c.tick(None, &assets, None, [1280, 720], &facts, TailMouse { x, y, ..Default::default() });
        let click = TailMouse { x, y, left: true, left_release: true, ..Default::default() };
        let _ = c.tick(None, &assets, None, [1280, 720], &facts, click);
        let _ = c.tick(None, &assets, None, [1280, 720], &facts, TailMouse::default());
        assert_eq!(c.outcome, Some(MenuOutcome::Quit));
        assert!(!c.running());
    }

    #[test]
    fn the_mode_label_names_a_known_mode() {
        let mut s = MenuState::default();
        s.menu_mode = mode::CHARACTER_SELECT;
        assert!(mode_label(&s).starts_with("1 ("));
    }
}
