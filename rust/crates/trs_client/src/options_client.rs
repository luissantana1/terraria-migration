//! The in-game options window and the settings button (plan 72, 10a.9f).
//!
//! Vanilla: `IngameOptions.cs` `Open` (66-92) and `Close` (99-111); the draw (113-1467, in `trs_ui`); `Main.cs` 46519
//! (`DrawInterface_29_SettingsButton`, the layer "Vanilla: Settings Button", Main.cs 45784); `Player.cs` 17389
//! (`TryOpeningInGameOptionsBasedOnInput`: the Inventory key's release opens the window, or closes it when open).
//!
//! The drawing is in `trs_ui` (`ingame_options*.rs`, `inworld::settings_button`). This module keeps the client-side values
//! (the window flag, the statics of `IngameOptions`, the settings, the button's `mouseExit` and `exitScale`), runs the hooks the
//! panel calls into the rest of the interface, and routes the out events. Writes that belong to the host or to a later sub-step
//! are not applied: they are kept by name in [`OptionsClient::unapplied`] (listed in the plan's 10a.9f status).

use trs_render::ui::{UiBatch, UiError};
use trs_ui::draw::Assets;
use trs_ui::fonts::create_wrapped_text;
use trs_ui::ingame_options::{ColorSliders, Culture, Ctx, IngameOptionsEvent as E, IngameOptionsInput, IngameOptionsOut, IngameOptionsState, OptionsDraw, OptionsEnv, OptionsHook};
use trs_ui::ingame_options_e;
use trs_ui::inworld::{settings_button, SettingsInput, SettingsState};
use trs_ui::item_tooltip::draw_inv_bg;
use trs_ui::menu::{DoorOpeningPreference, MenuOption, MenuSettings, PortraitPreference};
use trs_ui::menu_modes_g::SmartCursorInput;
use trs_ui::menu_tail_b::put_sprite;
use trs_ui::textdraw::{draw_border_string, draw_border_string_big, measure, FontId, TextFonts, TextInput};

use crate::audio_adapt::ui_sound;
use crate::sound_effects::FxSound;

/// `Lang.inter[62]` ("Settings", `DrawInterface_29_SettingsButton`).
pub const SETTINGS_INTER_INDEX: usize = 62;
/// `Main.OurFavoriteColor` (Main.cs 886: 255, 231, 69).
pub const OUR_FAVORITE: [u8; 4] = [255, 231, 69, 255];
/// The colour bar and slider sizes of the recordings (`TextureAssets.ColorBar` 178 x 16, `ColorSlider` 11 x 25).
pub const COLOR_BAR_SIZE: [i32; 2] = [178, 16];
pub const COLOR_SLIDER_SIZE: [i32; 2] = [11, 25];

/// The events the frame loop performs (the platform and the achievements page); everything else is kept in the client.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OptionsOutcome {
    /// `IngameFancyUI.OpenAchievements` from the window: the window closes quietly and the page opens (`OpenUIState`).
    pub open_achievements: bool,
    /// `IngameFancyUI.OpenKeybinds` from the window: the window closes and the Controls screen opens (10a.9 item 4).
    pub open_keybinds: bool,
    /// Plan 82: the settings of the mods.
    pub open_mod_settings: bool,
    pub open_quality: bool,
    /// `Main.ToggleFullScreen()` (`SetFullScreen(!graphics.IsFullScreen)`).
    pub toggle_fullscreen: bool,
    /// The window's "Save and Quit" (IngameOptions.cs 312-316): the frame loop returns to the title menu (decision 10).
    pub save_and_quit: bool,
    /// `Main.SetResolution`: the window's new size.
    pub resolution: Option<[i32; 2]>,
    /// The hover text of a row.
    pub mouse_text: Option<String>,
    /// `Main.SaveSettings()` (plan 72, 10a.12): the caller writes `config.json` from [`OptionsClient::settings`].
    pub save_settings: bool,
}

/// What the window's draw reports back to the frame loop.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowOut {
    /// `DrawCursor` was hooked: the caller draws the cursor (the chain stops at the window, so the Cursor layer does not run).
    pub cursor: bool,
    /// `Player.mouseInterface` was set by the panel (the frame loop may not use the mouse for the world).
    pub mouse_interface: bool,
    pub outcome: OptionsOutcome,
}

/// The frame's values the window and the settings button need.
pub struct OptionsFrame<'a> {
    /// `Main.screenWidth`, `Main.screenHeight` (the layer's `UIScreen` for the button).
    pub screen: [i32; 2],
    /// `Main.mouseX`, `Main.mouseY`, `Main.mouseLeft`, `Main.mouseLeftRelease`.
    pub mouse: [i32; 2],
    pub mouse_left: bool,
    pub mouse_left_release: bool,
    /// `LocalPlayer.dead` (the snapshot).
    pub dead: bool,
    /// `Main.playerInventory`, `GetAmountOfExtraAccessorySlotsToShow()`, `Main.mH` and `LocalPlayer.mouseInterface` for the Settings button.
    pub player_inventory: bool,
    pub extra_accessory_slots: i32,
    pub mh: i32,
    pub mouse_interface: bool,
    /// The window size (`Main.PendingResolutionWidth`, `Height`) and `graphics.IsFullScreen`.
    pub window: [i32; 2],
    pub full_screen: bool,
    /// `Language.GetTextValue(key)` of the loaded tables.
    pub lookup: &'a dyn Fn(&str) -> String,
    pub fonts: &'a TextFonts,
    pub assets: &'a Assets,
}

/// The client-kept state of the options window and the settings button.
pub struct OptionsClient {
    /// `Main.ingameOptionsWindow`.
    window_open: bool,
    /// The statics of `IngameOptions` (the scales, the hovers, the lock, the category).
    state: IngameOptionsState,
    /// The game that runs has mods: a row for their settings.
    pub mods: bool,
    /// The settings values (`Main.SettingsEnabled_*`, `Main.musicVolume`, `Player.Settings`, the UI scale ...).
    settings: MenuSettings,
    /// `Main.mouseColorSlider` and `mouseBorderColorSlider`: they keep the hue of a grey.
    sliders: [ColorSliders; 2],
    /// `displayWidth`, `displayHeight`: the sizes the screen can have.
    pub display_modes: Vec<[i32; 2]>,
    /// `Main.mouseExit` and `Main.exitScale` (the settings button).
    button: SettingsState,
    /// `Main._settingsButtonIsPushedToSide` (the last draw of the button).
    pushed_to_side: bool,
    /// `Lang.menu` and `Lang.inter` (the English tables, read once).
    menu_table: Vec<String>,
    inter_table: Vec<String>,
    /// The sounds queued since the last [`OptionsClient::take_fx`].
    fx: Vec<FxSound>,
    /// The writes and hooks that are not done here, by name (deduplicated).
    unapplied: Vec<String>,
}

impl Default for OptionsClient {
    /// The vanilla start values (Main.cs statics): the volumes 1 (`musicVolume`, `soundVolume`, `ambientVolume`, 1423-1436), the
    /// zoom and UI scale 1 (`GameZoomTarget` 256), the cursor colours (`mouseColor` 68135, `MouseBorderColor` 276), `caveParallax`
    /// 0.88 (1190) and `bgScroll` 0 (2513). Config values are 10a.12's (no file is read here).
    fn default() -> Self {
        let settings = MenuSettings {
            auto_save: true,
            craft_from_nearby_chests: true,
            map_enabled: true,
            show_item_text: true,
            invasion_progress_mode: 2,
            placement_preview: true,
            highlight_new_items: true,
            minimap_frame_key: "Default".into(),
            resource_set_key: "New".into(),
            boss_life_text: true,
            flashy_effects_interface: true,
            frame_skip_mode: 2,
            light_mode_key: "Color".into(),
            background_enabled: true,
            child_safety_disabled: true,
            miners_wobble: true,
            tiles_sway_in_wind: true,
            use_storm_effects: true,
            foreground_sunlight_effects: true,
            use_heat_distortion: true,
            wave_quality: 3,
            use_screen_shake: true,
            flashy_effects_world: true,
            disable_left_shift_trash_can: true,
            hover_control_hold: true,
            opaque_box_behind_tooltips: true,
            music_volume: 1.0,
            sound_volume: 1.0,
            ambient_volume: 1.0,
            game_zoom_target: 1.0,
            game_view_zoom: 1.0,
            ui_scale_wanted: 1.0,
            ui_scale: 1.0,
            map_scale: 1.0,
            mouse_colour: [255, 50, 95, 255],
            mouse_border_colour: [64, 64, 64, 64],
            cave_parallax: 0.88,
            lock_on: trs_ui::menu_modes_g::LockOnMode::ThreeDS,
            ..MenuSettings::default()
        };
        Self {
            window_open: false,
            state: IngameOptionsState::default(),
            mods: false,
            sliders: [sliders_of(settings.mouse_colour, 1.0), sliders_of(settings.mouse_border_colour, 64.0 / 255.0)],
            display_modes: Vec::new(),
            settings,
            button: SettingsState::default(),
            pushed_to_side: false,
            menu_table: Vec::new(),
            inter_table: Vec::new(),
            fx: Vec::new(),
            unapplied: Vec::new(),
        }
    }
}

/// The call environment of the panel: the tables and the fonts (the vanilla `Lang`, `Language` and `FontAssets` calls).
struct ClientEnv<'a> {
    menu: &'a [String],
    inter: &'a [String],
    lookup: &'a dyn Fn(&str) -> String,
    fonts: &'a TextFonts,
}

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// `Language.GetTextValue(key, args)` on the text of the key: the numbered `{n}` holes are filled with the arguments (the
/// vanilla format rules beyond the plain holes are not ported; the English option strings use plain holes).
pub fn fill_args(mut text: String, args: &[String]) -> String {
    for (i, a) in args.iter().enumerate() {
        text = text.replace(&format!("{{{i}}}"), a);
    }
    text
}

impl OptionsEnv for ClientEnv<'_> {
    fn menu(&self, i: usize) -> String {
        self.menu.get(i).cloned().unwrap_or_default()
    }
    fn inter(&self, i: usize) -> String {
        self.inter.get(i).cloned().unwrap_or_default()
    }
    fn text(&self, key: &str) -> String {
        (self.lookup)(key)
    }
    fn format(&self, key: &str, args: &[String]) -> String {
        fill_args((self.lookup)(key), args)
    }
    fn measure_mouse_text(&self, text: &str) -> [f32; 2] {
        measure(self.fonts, FontId::MouseText, &u16s(text))
    }
    fn measure_death_text(&self, text: &str) -> [f32; 2] {
        measure(self.fonts, FontId::DeathText, &u16s(text))
    }
    fn wrap_item_stack(&self, text: &str, width: f32) -> String {
        let font = self.fonts.font(FontId::ItemStack);
        String::from_utf16_lossy(&create_wrapped_text(font, &u16s(text), width, 0.0, self.fonts.break_most))
    }
}

/// `MenuSettings` writes of the panel's options (`IngameOptions.cs` and the menu's shared settings). Returns false for an option
/// whose value has no field yet (the cursor colours, the smart cursor flags, the background scroll and the cave parallax are
/// client state that is not built): those stay named by the caller.
pub fn apply_option(s: &mut MenuSettings, o: &MenuOption) -> bool {
    match *o {
        MenuOption::AutoSave(v) => s.auto_save = v,
        MenuOption::AutoPause(v) => s.auto_pause = v,
        MenuOption::MapEnabled(v) => s.map_enabled = v,
        MenuOption::PlayWhenUnfocused(v) => s.play_when_unfocused = v,
        MenuOption::SkipSplash(v) => s.skip_splash = v,
        MenuOption::ShowFps(v) => s.show_fps = v,
        MenuOption::ShowItemText(v) => s.show_item_text = v,
        MenuOption::InvasionProgressMode(v) => s.invasion_progress_mode = v,
        MenuOption::PlacementPreview(v) => s.placement_preview = v,
        MenuOption::HighlightNewItems(v) => s.highlight_new_items = v,
        MenuOption::MouseShowBuildingGrid(v) => s.mouse_show_building_grid = v,
        MenuOption::GamepadDisableInstructionsDisplay(v) => s.gamepad_disable_instructions_display = v,
        MenuOption::FlashyEffectsInterface(v) => s.flashy_effects_interface = v,
        MenuOption::BackgroundEnabled(v) => s.background_enabled = v,
        MenuOption::ChildSafetyDisabled(v) => s.child_safety_disabled = v,
        MenuOption::MinersWobble(v) => s.miners_wobble = v,
        MenuOption::TilesSwayInWind(v) => s.tiles_sway_in_wind = v,
        MenuOption::QaStyle(v) => s.qa_style = v,
        MenuOption::UseStormEffects(v) => s.use_storm_effects = v,
        MenuOption::ForegroundSunlightEffects(v) => s.foreground_sunlight_effects = v,
        MenuOption::UseHeatDistortion(v) => s.use_heat_distortion = v,
        MenuOption::WaveQuality(v) => s.wave_quality = v,
        MenuOption::UseScreenShake(v) => s.use_screen_shake = v,
        MenuOption::FlashyEffectsWorld(v) => s.flashy_effects_world = v,
        MenuOption::ReversedUpDownArmorSetBonuses(v) => s.reversed_up_down_armor_set_bonuses = v,
        MenuOption::QuickTrash { disable_quick_trash, disable_left_shift_trash_can } => {
            s.disable_quick_trash = disable_quick_trash;
            s.disable_left_shift_trash_can = disable_left_shift_trash_can;
        }
        MenuOption::MusicVolume(v) => s.music_volume = v,
        MenuOption::SoundVolume(v) => s.sound_volume = v,
        MenuOption::AmbientVolume(v) => s.ambient_volume = v,
        MenuOption::GameZoomTarget(v) => s.game_zoom_target = v,
        // `Main.UIScale`'s setter: the wanted one is kept, the drawn one is limited by the window (`hud_inputs::ui_scale`).
        MenuOption::UiScale(v) => (s.ui_scale, s.ui_scale_wanted) = (v, v),
        MenuOption::MapScale(v) => s.map_scale = v,
        MenuOption::AutoReuseAllItems(v) => s.auto_reuse_all_items = v,
        MenuOption::BossLifeText(v) => s.boss_life_text = v,
        MenuOption::OpaqueBoxBehindTooltips(v) => s.opaque_box_behind_tooltips = v,
        MenuOption::MouseColour(v) => s.mouse_colour = v,
        MenuOption::MouseBorderColour(v) => s.mouse_border_colour = v,
        MenuOption::SmartCursorToggleMode(v) => s.smart_cursor_toggle_mode = v,
        MenuOption::SmartAxeAfterPickaxe(v) => s.smart_axe_after_pickaxe = v,
        MenuOption::SmartBlocksEnabled(v) => s.smart_blocks_enabled = v,
        MenuOption::BgScroll(v) => s.bg_scroll = v,
        MenuOption::CaveParallax(v) => s.cave_parallax = v,
        MenuOption::HidePassword(_) => return false,
    }
    true
}

/// The pointer page's values.
pub fn smart_cursor(s: &MenuSettings) -> SmartCursorInput {
    SmartCursorInput { toggle_mode: s.smart_cursor_toggle_mode, axe_after_pickaxe: s.smart_axe_after_pickaxe, blocks_enabled: s.smart_blocks_enabled, lock_on: s.lock_on }
}

/// The minimap's frames and the life bars' looks, in the original's order.
pub const MINIMAP_FRAMES: [&str; 9] = ["Default", "Golden", "Remix", "Sticks", "StoneGold", "TwigLeaf", "Leaf", "Retro", "Valkyrie"];
pub const RESOURCE_SETS: [&str; 6] = ["New", "Default", "HorizontalBarsWithFullText", "HorizontalBarsWithText", "HorizontalBars", "NewWithText"];

/// `SelectionHolder.CycleSelection`: the one before, or the last.
fn cycle_back(key: &mut String, all: &[&str]) {
    let at = all.iter().position(|k| k == key).unwrap_or(0);
    *key = all[(at + all.len() - 1) % all.len()].to_string();
}

pub fn cycle_minimap_frame(s: &mut MenuSettings) {
    cycle_back(&mut s.minimap_frame_key, &MINIMAP_FRAMES);
}

pub fn cycle_resource_set(s: &mut MenuSettings) {
    cycle_back(&mut s.resource_set_key, &RESOURCE_SETS);
}

pub fn cycle_portrait(s: &mut MenuSettings) {
    s.portrait_preference = match s.portrait_preference {
        PortraitPreference::Detailed => PortraitPreference::CloseUp,
        PortraitPreference::CloseUp => PortraitPreference::FullBodyRetro,
        PortraitPreference::FullBodyRetro => PortraitPreference::Disabled,
        PortraitPreference::Disabled => PortraitPreference::Detailed,
    };
}

pub fn cycle_frame_skip(s: &mut MenuSettings) {
    s.frame_skip_mode = (s.frame_skip_mode + 1) % 3;
}

/// The sliders at the colour (`ColorSlidersSet.SetHSL`).
fn sliders_of(c: [u8; 4], alpha: f32) -> ColorSliders {
    let [hue, saturation, luminance] = trs_ui::slot::rgb_to_hsl(c);
    ColorSliders { hue, saturation, luminance, alpha }
}

impl OptionsClient {
    /// Whether the window is open (`Main.ingameOptionsWindow`).
    pub fn window_open(&self) -> bool {
        self.window_open
    }

    /// The settings values (`MenuSettings`).
    pub fn settings(&self) -> &MenuSettings {
        &self.settings
    }

    /// The three volumes for the sound driver.
    pub fn volumes(&self) -> trs_audio::env::Volumes {
        let s = &self.settings;
        trs_audio::env::Volumes { sound: s.sound_volume, ambient: s.ambient_volume, music: s.music_volume }
    }

    /// The zoom the world is drawn with, for the row's second number (`GameViewMatrix.Zoom`).
    pub fn set_view_zoom(&mut self, zoom: f32) {
        self.settings.game_view_zoom = zoom;
    }

    /// Replaces the settings (the config load at the start, the title menu's writes).
    pub fn set_settings(&mut self, s: MenuSettings) {
        if s.mouse_colour != self.settings.mouse_colour || s.mouse_border_colour != self.settings.mouse_border_colour {
            self.sliders = [sliders_of(s.mouse_colour, 1.0), sliders_of(s.mouse_border_colour, s.mouse_border_colour[3] as f32 / 255.0)];
        }
        self.settings = s;
    }

    /// The writes and hooks that are not done here, by name.
    pub fn unapplied(&self) -> &[String] {
        &self.unapplied
    }

    /// Whether `pushed_to_side` was set by the last button draw (`_settingsButtonIsPushedToSide`).
    pub fn pushed_to_side(&self) -> bool {
        self.pushed_to_side
    }

    /// The sounds queued since the last call, taken.
    pub fn take_fx(&mut self) -> Vec<FxSound> {
        std::mem::take(&mut self.fx)
    }

    /// One `Lang.menu` string by its vanilla index (empty when the table is not loaded).
    pub fn menu_text(&self, i: usize) -> String {
        self.menu_table.get(i).cloned().unwrap_or_default()
    }

    /// Whether the English tables are loaded.
    pub fn has_tables(&self) -> bool {
        !self.menu_table.is_empty() || !self.inter_table.is_empty()
    }

    /// Keeps the `Lang.menu` and `Lang.inter` tables (read once, from the English legacy tables).
    pub fn set_tables(&mut self, menu: Vec<String>, inter: Vec<String>) {
        self.menu_table = menu;
        self.inter_table = inter;
    }

    fn note(&mut self, text: impl Into<String>) {
        let t = text.into();
        if !self.unapplied.contains(&t) {
            self.unapplied.push(t);
        }
    }

    /// The window's input for the panel: the client values and the vanilla constants of the recordings.
    fn base_input(&self) -> IngameOptionsInput {
        IngameOptionsInput {
            set_key: -1,
            mods: self.mods,
            settings: self.settings.clone(),
            color_bar_size: COLOR_BAR_SIZE,
            color_slider_size: COLOR_SLIDER_SIZE,
            our_favorite: OUR_FAVORITE,
            culture: Culture::English,
            mouse_color_slider: self.sliders[0],
            mouse_border_color_slider: self.sliders[1],
            bg_scroll: self.settings.bg_scroll,
            smart_cursor: smart_cursor(&self.settings),
            ..IngameOptionsInput::default()
        }
    }

    /// `IngameOptions.Open()` (IngameOptions.cs 66-92): the writes come back as events and are applied here.
    pub fn open(&mut self, out: &mut OptionsOutcome) {
        let mut o = IngameOptionsOut::default();
        self.state.open(&mut o);
        self.apply(o.events, out);
    }

    /// `IngameOptions.Close(quiet)` (IngameOptions.cs 99-111). Nothing happens while a key rebind waits (`Main.setKey`).
    pub fn close(&mut self, quiet: bool, out: &mut OptionsOutcome) {
        let inp = self.base_input();
        let mut o = IngameOptionsOut::default();
        self.state.close(&inp, quiet, &mut o);
        self.apply(o.events, out);
    }

    /// The Inventory key's release (`Player.TryOpeningInGameOptionsBasedOnInput`, Player.cs 17389-17411): closes the window when
    /// it is open, otherwise opens it. The caller gates it as vanilla does (no chat, sign or chest open, no `blockInput`, in game).
    pub fn toggle_from_key(&mut self) -> OptionsOutcome {
        let mut out = OptionsOutcome::default();
        if self.window_open {
            self.close(false, &mut out);
        } else {
            self.open(&mut out);
        }
        out
    }

    /// Applies the out events of the panel: the sounds, the window flag, the settings writes; the rest is named or returned.
    fn apply(&mut self, events: Vec<E>, out: &mut OptionsOutcome) {
        for e in &events {
            match e {
                E::PlaySound(id) => self.fx.push(FxSound::Legacy(ui_sound(*id as i32))),
                E::SetOption(o) => {
                    if !apply_option(&mut self.settings, o) {
                        self.note(format!("{o:?}: no settings field yet (cursor, smart cursor, background scroll and cave parallax are client state, owed)"));
                    }
                }
                E::SetWindowOpen(v) => self.window_open = *v,
                // `Main.playerInventory`: the inventory gate is a known blocker (`player_inventory` is false in main.rs).
                E::SetPlayerInventory(_) => {}
                E::SaveSettings => out.save_settings = true,
                E::ClosePlayerChat | E::ClearEditChest | E::ClearNpcChatText => {
                    self.note("chat and edit state at the window's open and close (owed: the chat frame's close, 10a.7)")
                }
                E::OpenKeybinds => out.open_keybinds = true,
                E::OpenModSettings => out.open_mod_settings = true,
                E::OpenQuality => out.open_quality = true,
                E::OpenAchievements => {
                    // `OpenUIState` -> `IngameUIWindows.CloseAll(quiet: true)`: the window closes without sound 11 first.
                    self.window_open = false;
                    out.open_achievements = true;
                }
                E::OpenInviteInterface => self.note("social invite: not in 1.0 (decision 130)"),
                E::SaveAndQuit => {
                    // Decision 10 (2026-12-19): the linked scope skips the world save (no file is written; the host keeps the
                    // world). The title menu returns (`MenuClient::return_to_title`); the host's invasion and notification
                    // resets (Main.invasionProgress, InGameNotificationsTracker) are host state and are not sent.
                    out.save_and_quit = true;
                    self.note("Save and Quit: the world save is skipped in the linked scope; the host's invasion and notification resets are not sent");
                }
                E::CycleMinimapFrame => cycle_minimap_frame(&mut self.settings),
                E::CycleResourceSet => cycle_resource_set(&mut self.settings),
                E::CycleNpcPortraitMode => cycle_portrait(&mut self.settings),
                E::CycleDoorOpening => {
                    self.settings.door_opening_preference = match self.settings.door_opening_preference {
                        DoorOpeningPreference::Disabled => DoorOpeningPreference::EnabledForEverything,
                        DoorOpeningPreference::EnabledForEverything => DoorOpeningPreference::EnabledForGamepadOnly,
                        DoorOpeningPreference::EnabledForGamepadOnly => DoorOpeningPreference::Disabled,
                    }
                }
                E::CycleHoverControl => self.settings.hover_control_hold = !self.settings.hover_control_hold,
                // The colour bars say which of the menu's pages would have them; nothing here reads it.
                E::SetMenuMode(_) | E::SetLegacyBars { .. } => {}
                E::CycleFrameSkipMode => cycle_frame_skip(&mut self.settings),
                E::ToggleFullScreen => out.toggle_fullscreen = true,
                E::NextLightMode => crate::look_settings::next_light_mode(&mut self.settings),
                E::CycleLockOnMode => self.settings.lock_on = self.settings.lock_on.next(),
                E::SetResolution { width, height } => out.resolution = Some([*width, *height]),
                E::SetColorSlider { border, hsl, alpha } => {
                    let s = &mut self.sliders[usize::from(*border)];
                    *s = ColorSliders { hue: hsl[0], saturation: hsl[1], luminance: hsl[2], alpha: alpha.unwrap_or(s.alpha) };
                }
                E::SetMouseTextFlag(_) => {}
                E::MouseText(t) => out.mouse_text = Some(t.clone()),
            }
        }
    }

    /// `DrawInterface_29_SettingsButton` (Main.cs 46519) with its click: the button opens the window (`IngameOptions.Open`) or,
    /// when the window is open, closes it (`IngameOptions.Close`, sound 11).
    fn run_settings_button(&mut self, batch: &mut UiBatch, f: &OptionsFrame, out: &mut OptionsOutcome) -> Result<bool, UiError> {
        let text = self.inter_table.get(SETTINGS_INTER_INDEX).cloned().unwrap_or_default();
        let input = SettingsInput {
            ui_screen_width: f.screen[0],
            ui_screen_height: f.screen[1],
            player_inventory: f.player_inventory,
            ingame_options_window: self.window_open,
            dead: f.dead,
            // `PlayerInput.SettingsForUI.PushEquipmentAreaUp`: true only with a gamepad (the keyboard path is false here).
            push_equipment_area_up: false,
            extra_accessory_slots: f.extra_accessory_slots,
            mh: f.mh,
            mouse: f.mouse,
            mouse_interface: f.mouse_interface,
            ignore_mouse_interface: false,
            mouse_left: f.mouse_left,
            mouse_left_release: f.mouse_left_release,
            using_gamepad: false,
            text: &text,
            size_matcher: "Settings",
        };
        let so = settings_button(batch, f.fonts, &input, &mut self.button)?;
        self.pushed_to_side = so.pushed_to_side;
        if so.sound12 {
            self.fx.push(FxSound::Legacy(ui_sound(12)));
        }
        if let Some(open) = so.click {
            if open {
                self.open(out);
            } else {
                self.close(false, out);
            }
        }
        Ok(so.drawn)
    }

    /// `DrawInterface_29_SettingsButton` as layer 28 (the window closed): the button draws with the inventory open or for a
    /// dead player. Returns the outcome of a click.
    pub fn draw_settings_button(&mut self, batch: &mut UiBatch, f: &OptionsFrame) -> Result<OptionsOutcome, UiError> {
        let mut out = OptionsOutcome::default();
        self.run_settings_button(batch, f, &mut out)?;
        Ok(out)
    }

    /// `DrawInterface_11_IngameOptionsMenu` with the window open (IngameOptions.cs 113-1467 through `ingame_options_e::layer`).
    /// The records are drawn in order; the panel's hooks into the rest of the interface run here where the client has them, and
    /// the rest are named. The layer returns false (the caller stops the chain).
    pub fn draw_window(&mut self, batch: &mut UiBatch, f: &OptionsFrame) -> Result<WindowOut, UiError> {
        let mut inp = self.base_input();
        inp.mouse = f.mouse;
        inp.mouse_left = f.mouse_left;
        inp.mouse_left_release = f.mouse_left_release;
        inp.screen = f.screen;
        inp.is_full_screen = f.full_screen;
        inp.pending_resolution = f.window;
        inp.display_modes = self.display_modes.clone();
        let mut out = IngameOptionsOut::default();
        {
            // Disjoint field borrows: the state is written, the tables and the fonts are read.
            let env = ClientEnv { menu: &self.menu_table, inter: &self.inter_table, lookup: f.lookup, fonts: f.fonts };
            let mut ctx = Ctx { st: &mut self.state, inp: &inp, env: &env, out: &mut out };
            ingame_options_e::layer(&mut ctx, true);
        }
        let draws = std::mem::take(&mut out.draws);
        let events = std::mem::take(&mut out.events);
        let mut wd = WindowOut { mouse_interface: out.mouse_interface, ..WindowOut::default() };
        for d in draws {
            match d {
                OptionsDraw::InvBg { rect, color } => draw_inv_bg(batch, f.assets, rect, color)?,
                OptionsDraw::BorderString { text, pos, color, scale, anchor } => {
                    let _ = draw_border_string(batch, f.fonts, &text, pos, color, scale, anchor[0], anchor[1], -1, &TextInput::default())?;
                }
                OptionsDraw::BorderStringBig { text, pos, color, scale, anchor } => {
                    draw_border_string_big(batch, f.fonts, &text, pos, color, scale, anchor[0], anchor[1])?;
                }
                OptionsDraw::Sprite(s) => put_sprite(batch, f.assets, &s)?,
                OptionsDraw::Hook(h) => match h {
                    // `DrawInterface_29_SettingsButton()` at the tail of `Draw` (IngameOptions.cs 1458): its click closes the window.
                    OptionsHook::SettingsButton => {
                        self.run_settings_button(batch, f, &mut wd.outcome)?;
                    }
                    // `Main.DrawCursor(Main.DrawThickCursor())`: the caller draws the cursor after the window.
                    OptionsHook::DrawCursor => wd.cursor = true,
                    OptionsHook::SetZoomUi | OptionsHook::RestartBatchUiMatrix | OptionsHook::RestartBatchForCursor => {}
                    OptionsHook::ClearMouseText => {}
                    OptionsHook::MapOrMinimap => self.note("the minimap under the window (DrawInterface_16_MapOrMinimap): not drawn while the window is open"),
                    OptionsHook::InteractItemIcon => self.note("the interact item icon under the window (DrawInterface_40_InteractItemIcon): owed"),
                    OptionsHook::GuiBarsDraw => self.note("GUIBarsDraw and DrawMouseOver under the window (Main.cs; IngameOptions.cs 1461-1462): owed"),
                    OptionsHook::DrawMouseOver => self.note("GUIBarsDraw and DrawMouseOver under the window (Main.cs; IngameOptions.cs 1461-1462): owed"),
                },
            }
        }
        // The window's events (the hover and the clicks of the draw) and the button's click, in call order.
        let mut outcome = std::mem::take(&mut wd.outcome);
        self.apply(events, &mut outcome);
        wd.outcome = outcome;
        Ok(wd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_ui::ingame_options::IngameOptionsEvent as Ev;

    fn sound(id: i32) -> FxSound {
        FxSound::Legacy(ui_sound(id))
    }

    #[test]
    fn the_windows_sliders_reach_the_volumes_of_the_sound() {
        let mut c = OptionsClient::default();
        let set = [MenuOption::MusicVolume(0.25), MenuOption::SoundVolume(0.5), MenuOption::AmbientVolume(0.75)];
        c.apply(set.map(E::SetOption).to_vec(), &mut OptionsOutcome::default());
        assert_eq!(c.volumes(), trs_audio::env::Volumes { music: 0.25, sound: 0.5, ambient: 0.75 });
    }

    #[test]
    fn settings_open_plays_sound_10_and_shows_the_window() {
        // IngameOptions.cs 66-92: `Main.ingameOptionsWindow = true` and `PlaySound(10)`.
        let mut c = OptionsClient::default();
        let mut out = OptionsOutcome::default();
        c.open(&mut out);
        assert!(c.window_open());
        assert_eq!(c.take_fx(), vec![sound(10)]);
        assert_eq!(out, OptionsOutcome::default());
    }

    #[test]
    fn settings_close_plays_sound_11_and_names_the_save() {
        // IngameOptions.cs 99-111: sound 11 unless quiet, then `SaveSettings` (the caller writes the file, 10a.12).
        let mut c = OptionsClient::default();
        let mut out = OptionsOutcome::default();
        c.open(&mut out);
        c.take_fx();
        c.close(false, &mut out);
        assert!(!c.window_open());
        assert_eq!(c.take_fx(), vec![sound(11)]);
        assert!(out.save_settings, "the close asks the caller to write config.json");
    }

    #[test]
    fn quiet_close_plays_no_sound() {
        let mut c = OptionsClient::default();
        let mut out = OptionsOutcome::default();
        c.open(&mut out);
        c.take_fx();
        c.close(true, &mut out);
        assert!(!c.window_open());
        assert!(c.take_fx().is_empty());
    }

    #[test]
    fn close_does_nothing_while_a_key_rebind_waits() {
        // IngameOptions.cs 101: `if (Main.setKey == -1)` guards the whole close.
        let mut st = IngameOptionsState::default();
        let mut o = IngameOptionsOut::default();
        let inp = IngameOptionsInput { set_key: 5, ..IngameOptionsInput::default() };
        st.close(&inp, false, &mut o);
        assert!(o.events.is_empty());
    }

    #[test]
    fn the_inventory_key_release_toggles_the_window() {
        // Player.cs 17398-17402: open when closed, close when open (`TryOpeningInGameOptionsBasedOnInput`).
        let mut c = OptionsClient::default();
        c.toggle_from_key();
        assert!(c.window_open());
        c.toggle_from_key();
        assert!(!c.window_open());
    }

    #[test]
    fn achievements_from_the_window_close_it_quietly_and_open_the_page() {
        // IngameFancyUI.OpenUIState -> IngameUIWindows.CloseAll(quiet: true): no sound 11 from the close.
        let mut c = OptionsClient::default();
        let mut out = OptionsOutcome::default();
        c.open(&mut out);
        c.take_fx();
        c.apply(vec![Ev::OpenAchievements], &mut out);
        assert!(!c.window_open());
        assert!(out.open_achievements);
        assert!(c.take_fx().is_empty());
    }

    #[test]
    fn fullscreen_is_an_outcome_for_the_platform() {
        let mut c = OptionsClient::default();
        let mut out = OptionsOutcome::default();
        c.apply(vec![Ev::ToggleFullScreen], &mut out);
        assert!(out.toggle_fullscreen);
        assert!(!out.open_achievements);
    }

    /// Plan 72, 10a.9 item 3: the start volumes are vanilla's statics (Main.cs 1432-1436: `musicVolume`, `ambientVolume`,
    /// `soundVolume` all `1f`), in the settings, in the audio volumes and in the config reader's fallback (absent keys,
    /// Main.cs 4447-4449 keep the static).
    #[test]
    fn the_volumes_start_at_the_vanilla_statics() {
        let c = OptionsClient::default();
        let s = c.settings();
        assert_eq!((s.music_volume, s.sound_volume, s.ambient_volume), (1.0, 1.0, 1.0));
        let v = crate::audio::volumes_from_config("{}");
        assert_eq!((v.sound, v.ambient, v.music), (1.0, 1.0, 1.0));
        let partial = crate::audio::volumes_from_config("{\"VolumeSound\": 0.25}");
        assert_eq!((partial.sound, partial.ambient, partial.music), (0.25, 1.0, 1.0));
    }

    #[test]
    fn settings_options_write_the_vanilla_fields() {
        let mut s = MenuSettings::default();
        assert!(apply_option(&mut s, &MenuOption::MusicVolume(0.5)));
        assert_eq!(s.music_volume, 0.5);
        assert!(apply_option(&mut s, &MenuOption::QuickTrash { disable_quick_trash: true, disable_left_shift_trash_can: false }));
        assert!(s.disable_quick_trash && !s.disable_left_shift_trash_can);
        assert!(apply_option(&mut s, &MenuOption::WaveQuality(2)));
        assert_eq!(s.wave_quality, 2);
        assert!(apply_option(&mut s, &MenuOption::UiScale(1.25)));
        assert_eq!(s.ui_scale, 1.25);
        // Plan 72, 10a.9 decision 6: the background scroll and the cursor fields are written.
        assert!(apply_option(&mut s, &MenuOption::BgScroll(3)));
        assert_eq!(s.bg_scroll, 3);
        assert!(apply_option(&mut s, &MenuOption::CaveParallax(0.5)));
        assert_eq!(s.cave_parallax, 0.5);
        assert!(apply_option(&mut s, &MenuOption::SmartBlocksEnabled(true)));
        assert!(s.smart_blocks_enabled);
    }

    #[test]
    fn the_window_applies_a_setting_click_to_the_settings() {
        let mut c = OptionsClient::default();
        let mut out = OptionsOutcome::default();
        c.apply(vec![Ev::SetOption(MenuOption::AutoSave(true))], &mut out);
        assert!(c.settings().auto_save);
    }

    #[test]
    fn the_window_input_has_the_vanilla_constants() {
        // Main.cs 886 (OurFavoriteColor 255, 231, 69); the colour bar 178 x 16 and slider 11 x 25 of the recordings.
        let c = OptionsClient::default();
        let inp = c.base_input();
        assert_eq!(inp.our_favorite, [255, 231, 69, 255]);
        assert_eq!(inp.color_bar_size, [178, 16]);
        assert_eq!(inp.color_slider_size, [11, 25]);
        assert_eq!(inp.set_key, -1);
        assert_eq!(inp.culture, Culture::English);
    }

    #[test]
    fn fill_args_replaces_the_numbered_holes() {
        assert_eq!(fill_args("Volume {0} of {1}".into(), &["5".into(), "10".into()]), "Volume 5 of 10");
        assert_eq!(fill_args("none".into(), &[]), "none");
    }

    #[test]
    fn the_button_position_is_vanilla_for_a_1280_by_720_screen() {
        // Main.cs 46486-46497: posX = width - 110, posY = height - 20, no push when the window is closed and the slots are few.
        let i = SettingsInput {
            ui_screen_width: 1280,
            ui_screen_height: 720,
            player_inventory: false,
            ingame_options_window: false,
            dead: false,
            push_equipment_area_up: false,
            extra_accessory_slots: 0,
            mh: 0,
            mouse: [0, 0],
            mouse_interface: false,
            ignore_mouse_interface: false,
            mouse_left: false,
            mouse_left_release: false,
            using_gamepad: false,
            text: "Settings",
            size_matcher: "Settings",
        };
        assert_eq!(trs_ui::inworld::settings_button_position(&i), ([1170, 700], false));
        let dead = SettingsInput { dead: true, ..i };
        assert_eq!(trs_ui::inworld::settings_button_position(&dead), ([1210, 700], false));
    }
}
