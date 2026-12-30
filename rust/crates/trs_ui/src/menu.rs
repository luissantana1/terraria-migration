//! The main menu, part 1 (plan 70, 8g1a): the setup of `Main.DrawMenu` (`Main.cs` 49311-49558: the menu mode copy, the screen
//! position and the logo animation, the logo draws), the registry of the `menuMode` values (plan 70 section 10: screens by
//! name, not by index), the frame skeleton, and the hand-off to `Main.MenuUI` (52153-52168), plus `PreDrawMenu` and
//! `PostDrawMenu` (53376-53407).
//!
//! The menu is one if-else chain on `menuMode` (`menu_flow.rs` is 8g1b: the flow modes). The buttons and the shared tail of the
//! frame (52169-53375) are 8g1c-8g1j. Gamepad link points (decision 127) are not ported here.
//!
//! State: [`MenuState`] is client-kept UI state (as vanilla keeps the menu's fields on `Main`). Nothing in it is in the
//! snapshot and the simulation never reads it. Every write to the host (a mode change that the host must see, a sound,
//! a network action, a world file action, a settings save) is an out event, [`MenuEvent`]; nothing is performed here.
//!
//! Caller inputs ([`MenuInput`], the host-to-UI input of decision 128): the screen size, the world flags (`WorldGen.*`,
//! `Main.dayTime`, `Main.tileColor`, `Main.worldSurface`), the network state (`netMode`, the local server, the social
//! network, which is null in 1.0), the password text and the enter flag, and the localized strings ([`MenuText`]).
//!
//! Each frame's draw list is [`MenuDraw`] records in call order; the menu item arrays the shared tail draws are
//! [`MenuItems`]. Not wired to a sprite batch here: the records are checked in the unit tests.

use std::collections::HashMap;

use crate::menu_flow::run_flow_modes;

/// `Main.maxMenuItems` (`Main.cs` 68180): the item count of the menu arrays.
pub const MAX_MENU_ITEMS: usize = 16;

/// The `menuMode` values of the screens (plan 70 section 10: a registry by name). The value is the vanilla number, the name is
/// the key a mod would use. Only the modes of 8g1a-8g1b and the mode names their targets need are listed here; the other
/// modes are added by their parts (8g1c-8g1j, 8g2, 8g3).
pub mod mode {
    /// `-1`: the first frame; `DrawMenu` maps it to the main menu (0).
    pub const START: i32 = -1;
    /// `0`: the main menu.
    pub const MAIN: i32 = 0;
    /// `1212`: the first-run language list (`_needsLanguageSelect`).
    pub const LANGUAGE_FIRST_RUN: i32 = 1212;
    /// `1213`: the language list from the options.
    pub const LANGUAGE_OPTIONS: i32 = 1213;
    /// `31`: the server password request, asked before the join.
    pub const PASSWORD_REQUEST: i32 = 31;
    /// `14`: the connecting or joining screen (status text, disconnect).
    pub const CONNECTING: i32 = 14;
    /// `888`: a `UIState` screen of `Main.MenuUI` is open (the hand-off).
    pub const MENU_UI_STATE: i32 = 888;
    /// `882`: the join is being cancelled or waited on (status text, cancel).
    pub const JOIN_WAIT: i32 = 882;
    /// `30`: the server password for hosting (host and play).
    pub const PASSWORD_HOST: i32 = 30;
    /// `15`: the connection lost or ended screen.
    pub const CONNECTION_LOST: i32 = 15;
    /// `200`: the world backup prompt (restore the `.bak` world, or cancel).
    pub const WORLD_BACKUP_PROMPT: i32 = 200;
    /// `201`: the world load failed prompt.
    pub const WORLD_LOAD_FAILED: i32 = 201;
    /// `10`: the connect and play state (the host starts the client play).
    pub const CONNECT: i32 = 10;
    /// `11`: the settings screen (`Main.cs` 50816). The language list's back target (from 1213) is this value too.
    pub const SETTINGS: i32 = 11;
    /// `11`: the language list's back target (from 1213): the same value as [`SETTINGS`].
    pub const LANGUAGE_BACK: i32 = SETTINGS;
    /// `6`: the multiplayer or join screen (the target of several back buttons; its body is 8g1e).
    pub const MULTIPLAYER: i32 = 6;
    /// `100`: the connect wait without tips (the host's status line, `Main.cs` 50000-50006).
    pub const CONNECT_WAIT: i32 = 100;
    /// `12`: the Multiplayer hub, the target of the second main button (`Lang.menu[13]`; its body is 8g1h).
    pub const MULTIPLAYER_HUB: i32 = 12;
    /// `3000`: the credits roll (the target of the Credits button; its body is 8g1e).
    pub const CREDITS: i32 = 3000;
    /// `1`: the character select (`OpenCharacterSelectUI` opens the `MenuUI` screen, mode 888).
    pub const CHARACTER_SELECT: i32 = 1;
    /// `2`: the character creation options (hair, eyes, skin, clothes, sex, difficulty, name, random).
    pub const CHARACTER_OPTIONS: i32 = 2;
    /// `3`: the character name box (a text box, decision 127; the naming result is 8g2h).
    pub const CHARACTER_NAME: i32 = 3;
    /// `4`: no branch in the chain (vanilla's `menuMode != 4` guard skips the rest of the chain for it).
    pub const NO_BRANCH: i32 = 4;
    /// `5`: the delete character confirmation (`ErasePlayer` is the host's, decision 128).
    pub const DELETE_CHARACTER: i32 = 5;
    /// `17`: the hair style picker (arrows and the colour of the hair).
    pub const HAIR_STYLE: i32 = 17;
    /// `18`: the eye colour picker.
    pub const EYE_COLOR: i32 = 18;
    /// `19`: the skin colour picker.
    pub const SKIN_COLOR: i32 = 19;
    /// `20`: the clothing colours and the clothing style.
    pub const CLOTHING: i32 = 20;
    /// `21`: the shirt colour picker.
    pub const SHIRT_COLOR: i32 = 21;
    /// `22`: the undershirt colour picker.
    pub const UNDERSHIRT_COLOR: i32 = 22;
    /// `23`: the pants colour picker.
    pub const PANTS_COLOR: i32 = 23;
    /// `24`: the shoe colour picker.
    pub const SHOE_COLOR: i32 = 24;
    /// `222`: the difficulty list (classic, expert, master).
    pub const DIFFICULTY: i32 = 222;
    /// `40`: the discard warning of the character creation (8g1e).
    pub const CHARACTER_DISCARD: i32 = 40;
    /// `-7`: the world difficulty choice (Normal, Expert, Master; 8g1e).
    pub const WORLD_DIFFICULTY: i32 = -7;
    /// `-71`: the world evil choice (8g1e).
    pub const WORLD_EVIL: i32 = -71;
    /// `7`: the world name box (8g1e).
    pub const WORLD_NAME: i32 = 7;
    /// `5000`: the world seed box (8g1e).
    pub const WORLD_SEED: i32 = 5000;
    /// `8`: the world list, seven rows per page (8g1e).
    pub const WORLD_LIST: i32 = 8;
    /// `9`: the delete confirmation of a world (8g1e).
    pub const WORLD_DELETE: i32 = 9;
    /// `112`: the gameplay settings (8g1f).
    pub const SETTINGS_GAMEPLAY: i32 = 112;
    /// `1112`: the interface settings (8g1f).
    pub const SETTINGS_INTERFACE: i32 = 1112;
    /// `1111`: the video settings (8g1f).
    pub const SETTINGS_VIDEO: i32 = 1111;

    /// `2008`: the effects page (8g1g1; reached from the video page's row 9).
    pub const SETTINGS_EFFECTS: i32 = 2008;

    /// `111`: the display page (resolution, borderless, full screen, apply; 8g1g1).
    pub const SETTINGS_DISPLAY: i32 = 111;

    /// `1125`: the smart cursor page (8g1g1; reached from the settings page's row 4).
    pub const SETTINGS_SMART_CURSOR: i32 = 1125;

    /// `25`: the mouse colour picker page (8g1g2; from 1125).
    pub const MOUSE_COLOUR: i32 = 25;

    /// `252`: the mouse border colour picker page (8g1g2; from 1125).
    pub const MOUSE_BORDER_COLOUR: i32 = 252;

    /// `26`: the settings page of `Lang.menu[65]` (8g1g2; from the settings page's row 3).
    pub const SETTINGS_PAGE_26: i32 = 26;

    /// `28`: the background scroll page of `Lang.menu[52]` (8g1g2; from the video page's row 1, `Main.cs` 51116).
    pub const SETTINGS_BACKGROUND_SCROLL: i32 = 28;

    /// `1127`: the controls page of the settings (8g1g2; from the settings page's row 5).
    pub const SETTINGS_CONTROLS: i32 = 1127;

    /// `13`: the join by IP page (8g1h; the keyboard branch, decision 127).
    pub const JOIN_IP: i32 = 13;

    /// `131`: the join by port page (8g1h).
    pub const JOIN_PORT: i32 = 131;

    /// `16`: the world size page (8g1h; from the world screen 6).
    pub const WORLD_SIZE: i32 = 16;

    /// `1000000`: the connecting status page with a back button (8g1h).
    pub const CONNECT_STATUS: i32 = 1000000;

    /// `1000001`: the rejection page of a connection (8g1h).
    pub const CONNECT_REJECTED: i32 = 1000001;
    /// The Mods menu (plan 82, 14e-1). Not one of vanilla's.
    pub const MODS: i32 = 10000;
}

/// The registry: the mode value and its name. Used by the routing tests and by a mod that refers to a screen by name.
pub const MODE_NAMES: &[(i32, &str)] = &[
    (mode::START, "start"),
    (mode::MAIN, "main"),
    (mode::LANGUAGE_FIRST_RUN, "language_first_run"),
    (mode::LANGUAGE_OPTIONS, "language_options"),
    (mode::PASSWORD_REQUEST, "password_request"),
    (mode::CONNECTING, "connecting"),
    (mode::MENU_UI_STATE, "menu_ui_state"),
    (mode::JOIN_WAIT, "join_wait"),
    (mode::PASSWORD_HOST, "password_host"),
    (mode::CONNECTION_LOST, "connection_lost"),
    (mode::WORLD_BACKUP_PROMPT, "world_backup_prompt"),
    (mode::WORLD_LOAD_FAILED, "world_load_failed"),
    (mode::CONNECT, "connect"),
    (mode::SETTINGS, "settings"),
    (mode::MULTIPLAYER, "multiplayer"),
    (mode::CONNECT_WAIT, "connect_wait"),
    (mode::MULTIPLAYER_HUB, "multiplayer_hub"),
    (mode::CREDITS, "credits"),
    (mode::CHARACTER_SELECT, "character_select"),
    (mode::CHARACTER_OPTIONS, "character_options"),
    (mode::CHARACTER_NAME, "character_name"),
    (mode::NO_BRANCH, "no_branch"),
    (mode::DELETE_CHARACTER, "delete_character"),
    (mode::HAIR_STYLE, "hair_style"),
    (mode::EYE_COLOR, "eye_color"),
    (mode::SKIN_COLOR, "skin_color"),
    (mode::CLOTHING, "clothing"),
    (mode::SHIRT_COLOR, "shirt_color"),
    (mode::UNDERSHIRT_COLOR, "undershirt_color"),
    (mode::PANTS_COLOR, "pants_color"),
    (mode::SHOE_COLOR, "shoe_color"),
    (mode::DIFFICULTY, "difficulty"),
    (mode::CHARACTER_DISCARD, "character_discard"),
    (mode::WORLD_DIFFICULTY, "world_difficulty"),
    (mode::WORLD_EVIL, "world_evil"),
    (mode::WORLD_NAME, "world_name"),
    (mode::WORLD_SEED, "world_seed"),
    (mode::WORLD_LIST, "world_list"),
    (mode::WORLD_DELETE, "world_delete"),
    (mode::SETTINGS_GAMEPLAY, "settings_gameplay"),
    (mode::SETTINGS_INTERFACE, "settings_interface"),
    (mode::SETTINGS_VIDEO, "settings_video"),
    (mode::SETTINGS_EFFECTS, "settings_effects"),
    (mode::SETTINGS_DISPLAY, "settings_display"),
    (mode::SETTINGS_SMART_CURSOR, "settings_smart_cursor"),
    (mode::MOUSE_COLOUR, "mouse_colour"),
    (mode::MOUSE_BORDER_COLOUR, "mouse_border_colour"),
    (mode::SETTINGS_PAGE_26, "settings_page_26"),
    (mode::SETTINGS_BACKGROUND_SCROLL, "settings_background_scroll"),
    (mode::SETTINGS_CONTROLS, "settings_controls"),
    (mode::JOIN_IP, "join_ip"),
    (mode::JOIN_PORT, "join_port"),
    (mode::WORLD_SIZE, "world_size"),
    (mode::CONNECT_STATUS, "connect_status"),
    (mode::CONNECT_REJECTED, "connect_rejected"),
    (mode::MODS, "mods"),
];

/// A colour as vanilla's `Color` (R, G, B, A bytes).
pub type Rgba = [u8; 4];

/// The character being created (`Main.PendingPlayer`, the appearance fields the menu edits). Client-kept UI state (8g1c-8g1d):
/// the host seeds it when a character is created and reads it on create (8g2h). Fields are the vanilla `Player` fields.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PendingAppearance {
    /// `PendingPlayer.Male`.
    pub male: bool,
    /// `PendingPlayer.difficulty`: 0 classic, 1 expert, 2 master.
    pub difficulty: i32,
    /// `PendingPlayer.hair` (0..50).
    pub hair: i32,
    /// `PendingPlayer.skinVariant` (0..11).
    pub skin_variant: i32,
    /// `PendingPlayer.name`.
    pub name: String,
    pub hair_color: Rgba,
    pub eye_color: Rgba,
    pub skin_color: Rgba,
    pub shirt_color: Rgba,
    pub under_shirt_color: Rgba,
    pub pants_color: Rgba,
    pub shoe_color: Rgba,
}

/// The per-frame layout values the shared tail (8g1i) reads from the chain: vanilla's `flag4`, `flag`, `num7`, `num8` and
/// `num9` (`Main.cs` 49534-49548 declarations). `show_character_preview` (`flag4`) is set by the character screens,
/// `show_colour_picker` (`flag`) by the colour pickers; the `aux_*` values place the picker and the preview.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuLayout {
    pub show_character_preview: bool,
    pub show_colour_picker: bool,
    /// `num7`: the x of the preview or picker (`screenWidth / 2 - 16`).
    pub aux_x: i32,
    /// `num8`: the y of the preview or picker.
    pub aux_y: i32,
    /// `num9`: the picker's bar y (390 for the hair picker, 370 for the others, 320 for the mouse colour pages).
    pub aux_y2: i32,
    /// `flag2` (set by the settings page 26, 8g1g2): the tail draws its slider (8g1i).
    pub flag2: bool,
    /// `flag3` (set by the background scroll page 28, 8g1g2): the tail draws its slider (8g1i).
    pub flag3: bool,
}

/// The random draws the character screens make (`Main.rand`, the presentation stream per the 2026-12-09 rule; the caller
/// picks the stream). Mirrors `UnifiedRandom.Next(max)` and `Next(min, max)` (max exclusive).
pub trait MenuRandom {
    fn next_max(&mut self, max: i32) -> i32;
    fn next_range(&mut self, min: i32, max: i32) -> i32;
}

/// The name of a `menuMode` value, or `None` when no part has registered it yet.
pub fn mode_name(value: i32) -> Option<&'static str> {
    MODE_NAMES.iter().find(|(v, _)| *v == value).map(|(_, n)| *n)
}

/// The logo animation state (`Main`'s `logoRotation`, `logoRotationDirection`, `logoRotationSpeed`, `logoScale`,
/// `logoScaleDirection`, `logoScaleSpeed`, `LogoA`, `LogoB`, `LogoT`). The initial values are the field initialisers of
/// `Main.cs` 2325-2335 and 1226-1230.
#[derive(Clone, Debug, PartialEq)]
pub struct LogoState {
    pub rotation: f32,
    pub rotation_direction: f32,
    pub rotation_speed: f32,
    pub scale: f32,
    pub scale_direction: f32,
    pub scale_speed: f32,
    /// `LogoA`: the alpha of the first logo layer (255 at start).
    pub a: i32,
    /// `LogoB`: the alpha of the second logo layer.
    pub b: i32,
    /// `LogoT`: set when `LogoA` falls below 0 at night (read elsewhere by the menu's tail).
    pub t: bool,
}

impl Default for LogoState {
    fn default() -> Self {
        Self {
            rotation: 0.0,
            rotation_direction: -1.0,
            rotation_speed: 1.0,
            scale: 1.0,
            scale_direction: 1.0,
            scale_speed: 1.0,
            a: 255,
            b: 0,
            t: false,
        }
    }
}

/// The menu's own state (client-kept, UI-only). See the module docs.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuState {
    /// `Main.menuMode`.
    pub menu_mode: i32,
    /// `selectedMenu`: the item clicked in the previous frame's click pass (`-1` for none). Read by the chain, then cleared
    /// (`Main.cs` 52192).
    pub selected_menu: i32,
    /// `focusMenu`: carried for the shared tail (8g1i), which owns its use.
    pub focus_menu: i32,
    /// `Main.screenPosition` for the menu's background (x and y, in pixels).
    pub screen_position: [f32; 2],
    pub logo: LogoState,
    /// `Main.boulderLogo`: sticky once the world has no traps (`Main.cs` 49407-style set in the draw).
    pub boulder_logo: bool,
    /// `Main.playOldTile`: set each frame from the sun-or-moon grab and the star game flag.
    pub play_old_tile: bool,
    /// `textBlinkerCount` and `textBlinkerState`: the caret blink of the password boxes (`Main.cs` 49661, 49781).
    pub text_blinker_count: i32,
    pub text_blinker_state: i32,
    /// `changeTheTitle`: set after a language change so the title is re-made.
    pub change_the_title: bool,
    /// `Main.autoPass`: the host-and-play auto submit (set by HostAndPlay, cleared by the port submit).
    pub auto_pass: bool,
    /// `Main.statusText`: the status line of the connecting and wait screens. The host may replace it (see
    /// [`MenuInput::status_text_from_host`]).
    pub status_text: String,
    /// `selectedMenu2`: the second click pass (the hair arrows, set by the tail's click pass, 8g1i). Cleared with `selectedMenu`.
    pub selected_menu2: i32,
    /// `selColor`: the colour the pickers edit (copied from the pending appearance when a picker opens).
    pub sel_color: Rgba,
    /// `PendingPlayer`: the character being created (8g1c-8g1d edit it; see [`PendingAppearance`]).
    pub pending: PendingAppearance,
    /// `selectedPlayer`: the index of the selected character in the host's list (the delete confirmation names it).
    pub selected_player: usize,
    /// `menuSkip`: the first world of the world list's page (`Main.cs` 2353). Client-kept, paged by the list's rows.
    pub menu_skip: i32,
    /// `selectedWorld`: the world the list picked (the delete confirmation names it; `Main.cs` 2349).
    pub selected_world: i32,
    /// `PendingResolutionWidth`, `PendingResolutionHeight` and `PendingBorderlessState` (the display page's pending values;
    /// client-kept UI state, 8g1g1). The host seeds them as vanilla does (800 x 600 at Init, then the screen size; the
    /// borderless flag from the config).
    pub pending_display: PendingDisplay,
    /// `menuServer` and `menuMultiplayer` (the multiplayer hub's session flags; 8g1h). Client-kept, written by the hub.
    pub menu_server: bool,
    pub menu_multiplayer: bool,
    /// The shared tail's client-kept state (8g1i): `menuItemScale`, `blockMouse`, the picker's bars and grab, and the
    /// `IngameOptions` slider hover and lock. See [`crate::menu_tail_a::TailState`].
    pub tail: crate::menu_tail_a::TailState,
    /// `Main.fadeCounter` (Main.cs 1362): the boot splash's fade-out counter, set by the splash when it ends (the splash is not
    /// ported; the caller sets it). The footer decrements it once per frame (Main.cs 52990-52994). Client-kept, UI-only.
    pub fade_counter: i32,
    /// `Main.quickSplash` (Main.cs 2545): the short splash, which halves the fade (`/ 75` instead of `/ 120`). Client-kept, UI-only.
    pub quick_splash: bool,
}

/// The display page's pending values (`PendingResolutionWidth`, `PendingResolutionHeight`, `PendingBorderlessState`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingDisplay {
    pub width: i32,
    pub height: i32,
    pub borderless: bool,
}

impl Default for PendingDisplay {
    fn default() -> Self {
        Self { width: 800, height: 600, borderless: false }
    }
}

impl Default for MenuState {
    fn default() -> Self {
        Self {
            menu_mode: mode::START,
            selected_menu: -1,
            focus_menu: -1,
            screen_position: [0.0, 0.0],
            logo: LogoState::default(),
            boulder_logo: false,
            play_old_tile: false,
            text_blinker_count: 0,
            text_blinker_state: 0,
            change_the_title: false,
            auto_pass: false,
            status_text: String::new(),
            selected_menu2: -1,
            sel_color: [0, 0, 0, 0],
            pending: PendingAppearance::default(),
            selected_player: 0,
            menu_skip: 0,
            selected_world: 0,
            pending_display: PendingDisplay::default(),
            menu_server: false,
            menu_multiplayer: false,
            tail: crate::menu_tail_a::TailState::default(),
            fade_counter: 0,
            quick_splash: false,
        }
    }
}

/// The localized strings the menu reads (caller input, English or the active language). `Lang.menu[n]` is `menu` keyed by
/// the index; `Language.GetTextValue(key)` is `keys` keyed by the language key. A missing string is an empty string and is
/// listed in [`MenuFrame::missing_text`] so the caller can see it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuText {
    pub menu: HashMap<usize, String>,
    pub keys: HashMap<String, String>,
}

/// The host-to-UI input of one frame (decision 128). Everything here is read from the game by the host, never written by
/// the menu directly.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuInput {
    /// `Main.screenWidth`, `Main.screenHeight` (window size in the UI's pixels).
    pub screen_width: i32,
    pub screen_height: i32,
    /// `Main.worldSurface` (a double, the surface row).
    pub world_surface: f64,
    /// `Main.tileColor.R` (the tint of the menu's background and logo).
    pub tile_color_r: u8,
    /// `Main.dayTime`.
    pub day_time: bool,
    /// `WorldGen.remixWorldGen`, `WorldGen.drunkWorldGen`, `WorldGen.notTheBees`.
    pub remix_world_gen: bool,
    pub drunk_world_gen: bool,
    pub not_the_bees: bool,
    /// `Main.noTrapsWorld`.
    pub no_traps_world: bool,
    /// `Main.alreadyGrabbingSunOrMoon` and `Main.starGame`.
    pub already_grabbing_sun_or_moon: bool,
    pub star_game: bool,
    /// `Main.menuChat` and `Main.slimeRain`.
    pub menu_chat: bool,
    pub slime_rain: bool,
    /// `Main.netMode` (0 none, 1 client, 2 server).
    pub net_mode: i32,
    /// `Netplay.IsHostAndPlay`.
    pub is_host_and_play: bool,
    /// `tServer != null`, and `tServer.HasExited`.
    pub local_server_running: bool,
    pub local_server_exited: bool,
    /// `Program.LoadedEverything`. Read by the gamepad handler only (not ported here); kept for the parts that need it.
    pub loaded_everything: bool,
    /// `Main.BackButtonInUse` and `UILinkPointNavigator.Shortcuts.BackButtonLock` (the gamepad back button; false in 1.0 keyboard).
    pub back_button_in_use: bool,
    pub back_button_lock: bool,
    /// `_blockFancyUIWhileLoading`.
    pub block_fancy_ui_while_loading: bool,
    /// `Main.statusText` written by the host since the last frame (networking sets it); `None` when unchanged.
    pub status_text_from_host: Option<String>,
    /// `Netplay.ServerPassword` as the host holds it, and the password box text after this frame's typing
    /// (`GetInputText(Netplay.ServerPassword)` of the box, which starts from `server_password`), the enter flag
    /// (`inputTextEnter`) and `Main.HidePassword`.
    pub server_password: String,
    pub password_text: String,
    pub input_text_enter: bool,
    pub hide_password: bool,
    /// `WorldGen`'s backup file exists (`FileUtilities.Exists(worldPathName + ".bak")`).
    pub world_backup_exists: bool,
    /// `Netplay.ClientLoopThreadRunning` (mode 0 shows the connect wait while the client loop runs).
    pub client_loop_running: bool,
    /// `PlayerList[selectedPlayer].Player.name`: the name of the character the delete confirmation names (host list, decision 128).
    pub selected_player_name: String,
    /// The texture sizes the logo draws use (`TextureAssets.Logo.Width()` and `.Height()`).
    pub logo_size: [u32; 2],
    /// The settings values of the settings screens (8g1f), read from the host's `config.json` values (decision 130).
    pub settings: MenuSettings,
    /// The world list the host sends (`WorldList`, decision 128): the names and the game modes, in the host's order.
    pub world_list: Vec<WorldListEntry>,
    /// `PlayerList.Count` (the host's list of characters; read by the world list's paging, see the 8g1e status).
    pub player_list_count: usize,
    /// `SettingsUnlock_WorldEvil`: the evil choice is offered (mode -7 goes to -71).
    pub settings_unlock_world_evil: bool,
    /// `caveParallax` (the background parallax; the settings video page writes `bgScroll` from it).
    pub cave_parallax: f32,
    /// The display, colour, smart cursor and key values of the pages 111, 25, 252 and 1125 (8g1g, decision 128).
    pub g: crate::menu_modes_g::GInput,
    /// The join boxes, the recent servers and the rejection of the pages 13, 131, 1000000 and 1000001 (8g1h, decision 128).
    pub h: crate::menu_modes_h::HInput,
    /// The localized strings.
    pub text: MenuText,
    /// The shared tail's caller inputs (8g1i): the mouse, `mouseTextColor`, the bar textures, the volumes and `bgScroll`.
    pub tail: crate::menu_tail_a::TailInput,
    /// `Main.versionNumber` (Main.cs 320, "v1.4.5.8" in pristine): the version line of the footer.
    pub version_text: String,
    /// `FontAssets.MouseText.Value.MeasureString(versionNumber)`: the host measures the version line in the MouseText font
    /// (the frame draws it at half this size, as vanilla's `vector` does).
    pub version_size: [f32; 2],
}

/// A logo draw (`spriteBatch.Draw` of `TextureAssets.Logo`..`Logo6`, with the source rectangle of the whole texture, the
/// origin at its centre and the screen centre x at `screenWidth / 2`, y 100).
#[derive(Clone, Debug, PartialEq)]
pub struct LogoDraw {
    /// The asset path (`Images/Logo`, `Images/Logo2`, ...).
    pub asset: &'static str,
    pub position: [f32; 2],
    pub source: [u32; 4],
    pub origin: [f32; 2],
    pub rotation: f32,
    pub scale: f32,
    /// RGBA (the tint is the truncated product, decision 98).
    pub color: [u8; 4],
}

/// The hooks the frame calls in order and the caller runs (the layers and systems that are other parts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuHook {
    /// `DrawFPS()` (the debug line).
    Fps,
    /// `DrawInterface_13_AchievementCompletePopups()`.
    AchievementCompletePopups,
    /// `gameTips.Draw()` (the tip line of the connecting screen).
    GameTipsDraw,
    /// `MenuUI.Draw(spriteBatch, gameTime)` (the menu's UIState screen, mode 888).
    MenuUiDraw,
    /// `DrawCursor(DrawThickCursor())` (Main.cs 52988): the menu cursor, drawn by the cursor layer (8e1).
    Cursor,
    /// `DrawPendingMouseText()` (Main.cs 52989): the hover text box, drawn by the mouse text layer (8e1).
    PendingMouseText,
}

/// A sprite put (`SpriteBatch.Draw`): the texture asset, the position, the destination size when the texture is stretched to
/// a rectangle (`Draw(texture, rectangle, color)`), the source, the colour, the rotation, the origin and the scale.
#[derive(Clone, Debug, PartialEq)]
pub struct SpritePut {
    pub asset: &'static str,
    pub pos: [f32; 2],
    pub dest_size: Option<[i32; 2]>,
    pub source: Option<[i32; 4]>,
    pub color: Rgba,
    pub rotation: f32,
    pub origin: [f32; 2],
    pub scale: f32,
}

impl SpritePut {
    /// A sprite at its own size, unrotated, scale 1, no origin.
    pub fn at(asset: &'static str, pos: [f32; 2], color: Rgba) -> Self {
        Self { asset, pos, dest_size: None, source: None, color, rotation: 0.0, origin: [0.0; 2], scale: 1.0 }
    }
}

/// A text draw (`DynamicSpriteFontExtensionMethods.DrawString`), one call of vanilla's.
#[derive(Clone, Debug, PartialEq)]
pub struct TextPut {
    pub font: crate::textdraw::FontId,
    pub text: String,
    pub pos: [f32; 2],
    pub color: Rgba,
    pub origin: [f32; 2],
    pub scale: f32,
}

/// A bordered text draw (`Utils.DrawBorderStringFourWay`, one call of vanilla's): the text colour, the border colour.
#[derive(Clone, Debug, PartialEq)]
pub struct BorderTextPut {
    pub font: crate::textdraw::FontId,
    pub text: String,
    pub pos: [f32; 2],
    pub text_color: Rgba,
    pub border_color: Rgba,
    pub origin: [f32; 2],
    pub scale: f32,
}

/// One draw record of the frame, in call order.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuDraw {
    Logo(LogoDraw),
    Hook(MenuHook),
    /// A sprite of the shared tail (the sliders, the picker, the item rows' art).
    Sprite(SpritePut),
    /// A text of the shared tail (the item rows' text, the slider labels).
    Text(TextPut),
    BorderText(BorderTextPut),
    /// `Main.DrawPlayer` of the character preview (`flag4`, 52961-52972): the pending player at `pos`. The player draw is the
    /// character screens' part (8g2); the record marks the call.
    PendingPlayerPreview { pos: [f32; 2] },
}

/// An out event: a write the host performs (never performed here).
#[derive(Clone, Debug, PartialEq)]
pub enum MenuEvent {
    /// `menuMode = n` (every mode change; the new value is also in the state).
    SetMenuMode(i32),
    /// `netMode = n`.
    SetNetMode(i32),
    /// `SoundEngine.PlaySound(id)`.
    PlaySound(i32),
    /// `LanguageManager.Instance.SetLanguage(n)`.
    SetLanguage(i32),
    /// `SaveSettings()`: the host writes the settings (`config.json`, decision 130; the writer is the settings part).
    SaveSettings,
    /// `Netplay.ServerPassword = text`.
    SetServerPassword(String),
    /// `PlayerInput.WritingText = true` and `HandleIME()`: the box takes plain text (decision 127).
    EnableTextEntry,
    /// `NetMessage.SendData(38)`: the password reply to the server.
    SendPasswordToServer,
    /// `HostAndPlay()`: the host starts the local server process (the args, the token and the `tServer` are the host's).
    HostAndPlay,
    /// `Netplay.Disconnect = true`.
    DisconnectNetplay,
    /// `Netplay.InvalidateAllOngoingIPSetAttempts()`, `Netplay.Disconnect = true`, `Netplay.Connection.Socket.Close()`.
    AbortNetplayConnection,
    /// `tServer.Kill(); tServer = null`.
    StopLocalServer,
    /// The world backup restore: `FileUtilities.Move` of `.wld` to `.bad` and `.bak` to `.wld` (host; the files are the host's
    /// until step 15, decision 128).
    RestoreWorldBackup,
    /// `WorldGen.playWorld()`.
    PlayWorld,
    /// `StopSlimeRain()` (the menu's slime rain).
    StopSlimeRain,
    /// `render = false`, `_playerSceneMetrics.Reset()`, `_cameraSceneMetrics.Reset()`, `_usingSeparateCameraSceneMetrics = false`,
    /// `SceneState.Reset()`: the world scene is not drawn behind the menu.
    ResetWorldScene,
    /// `chatMonitor.Clear()` and `drawingPlayerChat = false` (when the menu has no chat).
    ClearChatMonitor,
    /// `Star.UpdateStars()` and `Cloud.UpdateClouds()`.
    UpdateStarsAndClouds,
    /// `background = 0`.
    SetBackground(i32),
    /// `UILinkPointNavigator.Shortcuts.BackButtonLock = v` (the back button lock of 52153-52168).
    SetBackButtonLock(bool),
    /// `gameTips.Update()`.
    GameTipsUpdate,
    /// `MenuUI.SetState(null)`: the menu's UIState screen closes (mode is not 888).
    MenuUiSetStateNone,
    /// `MenuUI.SetState(screen)` for a screen of the menu's UIState set, by registry name (`"character_select"`,
    /// `"achievements"`). The screen's own body is another part.
    OpenMenuUiScreen(&'static str),
    /// The main menu's session resets of mode 0 (`Main.cs` 50027-50035): `_pendingCharacterSelect = null`, `DD2Event.Ongoing`,
    /// `eclipse`, `pumpkinMoon`, `snowMoon`, `ServerSideCharacter`, `menuMultiplayer`, `menuServer`, `_blockFancyUIWhileLoading`
    /// and `ClearVisualPostProcessEffects()`. Sent every frame in mode 0, as vanilla does.
    ResetMainMenuSession,
    /// `ClearPendingPlayerSelectCallbacks()` (Single Player).
    ClearPendingPlayerSelectCallbacks,
    /// `SkyManager.Instance.Activate("CreditsRoll")` (the Credits button).
    ActivateCreditsRoll,
    /// `GameAskedToQuit = true` (Exit).
    QuitGame,
    /// `UIVirtualKeyboard(title, "", OnCharacterNamed, GoTo(cancel_mode))` replaced by a plain text box (decision 127): the
    /// caller types the name; the result is handled by the naming part (8g2h).
    OpenNameEntry { title: String, cancel_mode: i32 },
    /// `clrInput()`: the text input buffer is cleared.
    ClearTextInput,
    /// `ErasePlayer(i)`: the host deletes the character files (decision 128).
    ErasePlayer(usize),
    /// `Main.menuMode` writes of the world difficulty: `GameMode = n` (0 normal, 1 expert, 2 master).
    SetGameMode(i32),
    /// `WorldGen.WorldGenParam_Evil = n` (0 crimson, 1 corruption, -1 random; the host keeps the world generator).
    SetWorldEvil(i32),
    /// `EraseWorld(i)`: the host deletes the world files (decision 128).
    EraseWorld(usize),
    /// `UIVirtualKeyboard(title, "", ...)` replaced by a plain text box (decision 127): `purpose` is `"world_name"` or `"seed"`;
    /// `cancel_mode` is the mode the cancel returns to; `allow_empty` is vanilla's flag (the seed box allows an empty text).
    OpenTextEntry { purpose: &'static str, title: String, cancel_mode: i32, allow_empty: bool },
    /// `UICharacterCreation.BackupConfirmationState = null`.
    ClearBackupConfirmation,
    /// A settings value written by a click (the new value).
    SetOption(MenuOption),
    /// `MinimapFrameManagerInstance.CycleSelection()` (no sound, as vanilla).
    CycleMinimapFrame,
    /// `ResourceSetsManager.CycleResourceSet()` (no sound, as vanilla).
    CycleResourceSet,
    /// `CycleNPCPortraitMode()` (the portrait row's click sound is played by the menu).
    CycleNpcPortraitMode,
    /// `BigProgressBarSystem.ToggleShowText()` (no sound, as vanilla).
    ToggleBossLifeText,
    /// `CycleFrameSkipMode()`.
    CycleFrameSkipMode,
    /// `Lighting.NextLightMode()`.
    NextLightMode,
    /// `bgScroll = n` (the video page's background scroll, `Main.cs` 50816 region, written each frame).
    SetBgScroll(i32),
    /// `Main.caveParallax = v` (the background scroll page 28, when it changes).
    SetCaveParallax(f32),
    /// `ToggleFullScreen()` (the display page's full screen row; no sound, as vanilla).
    ToggleFullScreen,
    /// The display page's apply: `screenBorderless = borderless`, then `SetResolution(width, height)` (the host applies it).
    ApplyDisplayMode { width: i32, height: i32, borderless: bool },
    /// `Netplay.SetRemoteIPAsync(ip, StartClientGameplay)` with `Netplay.ListenPort = listen_port`, `autoPass` is false, and
    /// the status text is set by the port (13 and 131).
    StartRemoteConnection { ip: String, listen_port: i32 },
    /// `getIP = text` (the IP box's text, when it changes or is cleared; 13).
    SetJoinIp(String),
    /// `getPort = text` (the port box's text, when it changes; 131).
    SetJoinPort(String),
    /// `LoadPlayers()` (the host reads the character list; decision 128).
    LoadPlayers,
    /// `menuServer = v` (a write that changes the flag).
    SetMenuServer(bool),
    /// `menuMultiplayer = v` (a write that changes the flag).
    SetMenuMultiplayer(bool),
    /// `maxTilesX = w; maxTilesY = h` (the world size of the world size page 16). The host then runs `WorldGen.setWorldSize()`.
    SetWorldSize { width: i32, height: i32 },
    /// The rejection page's exit action (`RejectionMenuInfo.ExitAction`, run by the host; 1000001).
    RunRejectionExitAction,
    /// `LockOnHelper.CycleUseModes()` (the smart cursor page's lock-on row, 1125; the host cycles it).
    CycleLockOnMode,
    /// `Main.GameTipsClear` (`gameTips.ClearTips()`, the mode change to 10, 14 or a net mode of 1).
    GameTipsClear,
    /// `musicVolume = v`, `soundVolume = v`, `ambientVolume = v` (the volume sliders' drags, 8g1i1).
    SetMusicVolume(f32),
    SetSoundVolume(f32),
    SetAmbientVolume(f32),
}

/// The dialogue portrait option (`DialoguePortraitPreference`, the interface settings row 8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PortraitPreference {
    CloseUp,
    FullBodyRetro,
    Disabled,
    #[default]
    Detailed,
}

/// `DoorOpeningHelper.PreferenceSettings` (the smart doors row of the in-game options, 8g4a2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DoorOpeningPreference {
    #[default]
    EnabledForEverything,
    EnabledForGamepadOnly,
    Disabled,
}

/// The settings values the settings screens read (caller input, decision 128; the host keeps `config.json`, decision 130).
/// Labels come from these values; a click is an out event ([`MenuOption`]) and the next frame reads the new value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuSettings {
    /// `Main.teamNamePlateDistance` (none: the config does not say, 2000).
    pub team_name_plate_distance: Option<i32>,
    /// `autoSave` (gameplay row 0), `autoPause` (row 1), `mapEnabled` (row 2), `SettingPlayWhenUnfocused` (row 4).
    pub auto_save: bool,
    pub auto_pause: bool,
    pub map_enabled: bool,
    pub play_when_unfocused: bool,
    /// Ours, not vanilla's (user, 2026-12-27): no splash at the start, the menu comes as soon as the content is there.
    pub skip_splash: bool,
    /// `Main.showFrameRate`, which vanilla has on F10 only and does not keep; the row in the video settings is ours (user, 2026-12-29).
    pub show_fps: bool,
    /// `Player.Settings.CraftingGridControl` is Classic, `CraftFromNearbyChests`, and `StackToChestsPreferredMode` is the smart one:
    /// changed on their buttons in the inventory.
    pub classic_crafting_grid: bool,
    pub craft_from_nearby_chests: bool,
    pub smart_stack_to_chests: bool,
    /// `showItemText` (interface row 0), `invasionProgressMode` (row 1: 0 to 2), `placementPreview` (row 2),
    /// `ItemSlot.Options.HighlightNewItems` (row 3), `MouseShowBuildingGrid` (row 4), `GamepadDisableInstructionsDisplay` (row 5).
    pub show_item_text: bool,
    pub invasion_progress_mode: i32,
    pub placement_preview: bool,
    pub highlight_new_items: bool,
    pub mouse_show_building_grid: bool,
    pub gamepad_disable_instructions_display: bool,
    /// `MinimapFrameManagerInstance.ActiveSelectionKeyName` (the label key is `UI.MinimapFrame_` + this).
    pub minimap_frame_key: String,
    /// `ResourceSetsManager.ActiveSetKeyName` (the label key is `UI.HealthManaStyle_` + this).
    pub resource_set_key: String,
    /// `DialoguePortraitPreference` (row 8).
    pub portrait_preference: PortraitPreference,
    /// `BigProgressBarSystem.ShowText` (row 9).
    pub boss_life_text: bool,
    /// `FlashyEffectsInterface` (interface row 10).
    pub flashy_effects_interface: bool,
    /// `FrameSkipMode` (video row 2: the label is `Lang.menu[247 + FrameSkipMode]`).
    pub frame_skip_mode: i32,
    /// `Lighting.Mode` as the key suffix (the label key is `UI.LightMode_` + this; video row 3).
    pub light_mode_key: String,
    /// `qaStyle` (video row 4, 0 to 3).
    pub qa_style: i32,
    /// `BackgroundEnabled` (video row 5), `ChildSafety.Disabled` (row 6), `SettingsEnabled_MinersWobble` (row 7),
    /// `SettingsEnabled_TilesSwayInWind` (row 8).
    pub background_enabled: bool,
    pub child_safety_disabled: bool,
    pub miners_wobble: bool,
    pub tiles_sway_in_wind: bool,
    /// The effects page (2008, 8g1g1): `UseStormEffects`, `ForegroundSunlightEffects`, `UseHeatDistortion`, `WaveQuality`
    /// (0 to 3: 1 low, 2 medium, 3 high, else off), `UseScreenShake`, `FlashyEffectsWorld`.
    pub use_storm_effects: bool,
    pub foreground_sunlight_effects: bool,
    pub use_heat_distortion: bool,
    pub wave_quality: i32,
    pub use_screen_shake: bool,
    pub flashy_effects_world: bool,
    /// The controls page (1127, 8g1g2): `ItemSlot.Options.DisableQuickTrash`, `DisableLeftShiftTrashCan`, and
    /// `ReversedUpDownArmorSetBonuses`.
    pub reversed_up_down_armor_set_bonuses: bool,
    pub disable_quick_trash: bool,
    pub disable_left_shift_trash_can: bool,
    /// The in-game options panel (`IngameOptions`, 8g4a1-a2): `Main.musicVolume`, `soundVolume`, `ambientVolume`,
    /// `GameZoomTarget`, `GameViewMatrix.Zoom.X`, `UIScaleWanted`, `UIScale`, `MapScale`.
    pub music_volume: f32,
    pub sound_volume: f32,
    pub ambient_volume: f32,
    pub game_zoom_target: f32,
    pub game_view_zoom: f32,
    pub ui_scale_wanted: f32,
    pub ui_scale: f32,
    pub map_scale: f32,
    /// `DoorOpeningHelper.PreferenceSettings`, `Player.Settings.HoverControl == Hold`, `SettingsEnabled_AutoReuseAllItems`.
    pub door_opening_preference: DoorOpeningPreference,
    pub hover_control_hold: bool,
    pub auto_reuse_all_items: bool,
    /// `Main.SettingsEnabled_OpaqueBoxBehindTooltips` (in-game options, interface category).
    pub opaque_box_behind_tooltips: bool,
    /// Plan 72, 10a.9 decision 6 (2026-12-19): the cursor colour and border (`Main.mouseColor`, `Main.MouseBorderColor`; pages 25
    /// and 252). Vanilla starts are (255, 50, 95) and (64, 64, 64, 64); the client sets them (the zero default is not vanilla).
    pub mouse_colour: Rgba,
    pub mouse_border_colour: Rgba,
    /// The smart cursor page (1125, decision 6): `Player.SmartCursorSettings.SmartBlocksEnabled` (row 4),
    /// `SmartAxeAfterPickaxe` (row 3) and the row 2 toggle, whose vanilla field is `SmartCursorHoldCanReleaseMidUse` (the row's
    /// sense against Main.cs 4245 is owed; the value is kept as the row writes it).
    pub smart_cursor_toggle_mode: bool,
    pub smart_axe_after_pickaxe: bool,
    pub smart_blocks_enabled: bool,
    /// `LockOnHelper.UseMode`: the cursor page's lock-on row (the lock-on itself is the gamepad's).
    pub lock_on: crate::menu_modes_g::LockOnMode,
    /// The background scroll page (28, decision 6): `Main.bgScroll` (int) and `Main.caveParallax` (float, start 0.88).
    pub bg_scroll: i32,
    pub cave_parallax: f32,
}

/// One world of the host's world list (`WorldList[i]`: the name and `GameMode`, 0 normal, 1 expert, 2 master).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldListEntry {
    pub name: String,
    pub game_mode: i32,
}

/// A settings value written by a click: the new value (the port computed the toggle or the next step). The host writes it
/// to `config.json` (decision 130) or to the game's field.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuOption {
    AutoSave(bool),
    AutoPause(bool),
    MapEnabled(bool),
    HidePassword(bool),
    PlayWhenUnfocused(bool),
    /// Ours: [`MenuSettings::skip_splash`].
    SkipSplash(bool),
    /// Ours: [`MenuSettings::show_fps`].
    ShowFps(bool),
    ShowItemText(bool),
    InvasionProgressMode(i32),
    PlacementPreview(bool),
    HighlightNewItems(bool),
    MouseShowBuildingGrid(bool),
    GamepadDisableInstructionsDisplay(bool),
    FlashyEffectsInterface(bool),
    BackgroundEnabled(bool),
    ChildSafetyDisabled(bool),
    MinersWobble(bool),
    TilesSwayInWind(bool),
    QaStyle(i32),
    /// The effects page (2008) and the controls page (1127) values, and the colour and smart cursor values (8g1g).
    UseStormEffects(bool),
    ForegroundSunlightEffects(bool),
    UseHeatDistortion(bool),
    /// `WaveQuality = (WaveQuality + 1) % 4` (the new value).
    WaveQuality(i32),
    UseScreenShake(bool),
    FlashyEffectsWorld(bool),
    ReversedUpDownArmorSetBonuses(bool),
    /// The quick trash and left shift trash can pair after the click (vanilla's three-state cycle).
    QuickTrash { disable_quick_trash: bool, disable_left_shift_trash_can: bool },
    /// `Main.mouseColor` (set from the picker's colour each frame of page 25, when it changes).
    MouseColour(Rgba),
    /// `Main.MouseBorderColor` (page 252).
    MouseBorderColour(Rgba),
    SmartCursorToggleMode(bool),
    SmartAxeAfterPickaxe(bool),
    SmartBlocksEnabled(bool),
    /// The in-game options panel (8g4a1-a2): the new value of a slider or a toggle.
    MusicVolume(f32),
    SoundVolume(f32),
    AmbientVolume(f32),
    GameZoomTarget(f32),
    /// `Main.UIScale = v` (the slider's release).
    UiScale(f32),
    MapScale(f32),
    AutoReuseAllItems(bool),
    /// The in-game options panel (8g4a3-a5): `BigProgressBarSystem.ShowText`, `Main.SettingsEnabled_OpaqueBoxBehindTooltips`,
    /// `Main.bgScroll` and `Main.caveParallax` (`1 - bgScroll / 500`, written with it).
    BossLifeText(bool),
    OpaqueBoxBehindTooltips(bool),
    BgScroll(i32),
    CaveParallax(f32),
}

/// One menu item as the shared tail (8g1i) reads it. The field names give the vanilla array the field came from.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItem {
    /// `array9[i]`: the text (`None` is vanilla's `null`, which the tail skips).
    pub text: Option<String>,
    /// `array[i]`: a button (drawn with the hover and the click).
    pub active: bool,
    /// `array2[i]`: a secondary button (the hover of `array[i] || array2[i]`).
    pub secondary: bool,
    /// `array3[i]`: read by the tail; its meaning is decided there (8g1i).
    pub tail_flag: bool,
    /// `array6[i]`: a byte style read by the tail's `switch`.
    pub style: u8,
    /// `array7[i]`: the scale.
    pub scale: f32,
    /// `array8[i]`: the text is left-aligned from its x (origin `(0, half height)`) and its hover box starts at x (not centred
    /// on the screen). Set by the key rows (8g1g2). Not a no-hover flag: the centred rows are the `false` case.
    pub no_hover: bool,
    /// `menuWide[i]`: the row is drawn wide (the paging arrows of the world list).
    pub wide: bool,
    /// `array5[i]`: the x offset (`num3 + array5`).
    pub x_offset: i32,
    /// `array4[i]`: the y offset (`num2 + num4 * i + array4`).
    pub y_offset: i32,
}

impl Default for MenuItem {
    fn default() -> Self {
        Self {
            text: None,
            active: false,
            secondary: false,
            tail_flag: false,
            style: 0,
            scale: 1.0,
            no_hover: false,
            wide: false,
            x_offset: 0,
            y_offset: 0,
        }
    }
}

/// The per-frame item arrays of the chain (`num2`, `num3`, `num4`, `num5` and the `maxMenuItems` items).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuItems {
    /// `num2`: the first row's y.
    pub y_start: i32,
    /// `num3`: the centre x (`screenWidth / 2`, integer division).
    pub center_x: i32,
    /// `num4`: the row spacing.
    pub spacing: i32,
    /// `num5`: the number of rows.
    pub count: i32,
    pub items: Vec<MenuItem>,
}

impl MenuItems {
    /// The arrays at the start of the frame (`Main.cs` 49483-49491 and the `num2`, `num4` initialisers 49450-49470).
    pub fn new(center_x: i32) -> Self {
        Self {
            y_start: 250,
            center_x,
            spacing: 80,
            count: 0,
            items: vec![MenuItem::default(); MAX_MENU_ITEMS],
        }
    }
}

/// The result of one frame: draws, out events, the item arrays for the shared tail, and what the caller must know.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuFrame {
    pub draws: Vec<MenuDraw>,
    pub events: Vec<MenuEvent>,
    pub items: MenuItems,
    /// `UILinkPointNavigator.Shortcuts` writes of the chain (plan 71, 9c6b; mode 17's row 0 focus) and of the tail (9c6c:
    /// the colour picker, volume and background slider `OPTIONS_BUTTON_SPECIALFEATURE` writes), in the order vanilla makes them.
    pub shortcuts: Vec<crate::link_points::ShortcutsOut>,
    /// `GamepadMainMenuHandler.MenuItemPositions` (plan 71, 9c6c): the adds of the tail, in the order vanilla adds them (the
    /// colour picker bars 52261-52373, the slider rows 52635-52735, then the item rows 52879). Empty when nothing is added.
    pub menu_item_positions: Vec<[f32; 2]>,
    /// The `UILinkPointNavigator.SetPosition` calls of the tail (plan 71, 9c6c): point 2000 when `MenuItemPositions` is empty
    /// (Main.cs 52938-52941). Empty otherwise.
    pub link_points: Vec<crate::link_points::LinkPointOut>,
    /// `num6`: the mode at the start of the frame. The tail (8g1i) compares it with the mode after the chain.
    pub previous_mode: i32,
    /// The mode at the end of the chain (the tail reads it).
    pub mode_after_chain: i32,
    /// True when a mode of the chain is not built in this part (8g1c-8g1h, 8g1e and the rest); the chain is not run for it.
    pub unhandled_mode: Option<i32>,
    /// The Lang keys the frame wanted and the input did not supply (empty when the input is complete).
    pub missing_text: Vec<String>,
    /// The layout values of the chain for the tail (8g1i).
    pub layout: MenuLayout,
    /// `num5` as the chain left it, before the tail. The tail zeroes `items.count` on a mode change (Main.cs 52177), so the
    /// rows of a transition frame are not drawn; this keeps the chain's own row count for checks.
    pub chain_count: i32,
}

/// The frame's working state, shared by the setup here and the flow modes in `menu_flow.rs`.
pub(crate) struct FrameCtx<'a> {
    pub input: &'a MenuInput,
    pub state: &'a mut MenuState,
    pub draws: Vec<MenuDraw>,
    pub events: Vec<MenuEvent>,
    pub items: MenuItems,
    /// `UILinkPointNavigator.Shortcuts` writes of the frame (plan 71, 9c6b: mode 17's row 0 focus; 9c6c: the tail's).
    pub shortcuts: Vec<crate::link_points::ShortcutsOut>,
    /// `MenuItemPositions` adds of the frame (plan 71, 9c6c; see [`MenuFrame::menu_item_positions`]).
    pub menu_item_positions: Vec<[f32; 2]>,
    /// `UILinkPointNavigator.SetPosition` calls of the frame (plan 71, 9c6c; see [`MenuFrame::link_points`]).
    pub link_points: Vec<crate::link_points::LinkPointOut>,
    /// `flag5`: the back button this frame (`BackButtonInUse && !BackButtonLock`), cleared when a branch consumes it.
    pub back: bool,
    /// `netMode` as the frame sees it (a branch writes it).
    pub net_mode: i32,
    /// `tServer != null` as the frame sees it.
    pub local_server_running: bool,
    pub missing_text: Vec<String>,
    pub layout: MenuLayout,
    /// The random source of the character screens (see [`MenuRandom`]).
    pub rng: &'a mut dyn MenuRandom,
    /// `FontAssets.DeathText.Value.MeasureString(text)` (the item rows and the slider labels; a caller input).
    pub measure: &'a dyn Fn(&str) -> [f32; 2],
}

impl<'a> FrameCtx<'a> {
    /// Looks up `Lang.menu[n]`, recording a miss.
    pub(crate) fn menu(&mut self, n: usize) -> String {
        match self.input.text.menu.get(&n) {
            Some(s) => s.clone(),
            None => {
                self.missing_text.push(format!("Lang.menu[{n}]"));
                String::new()
            }
        }
    }

    /// Looks up `Language.GetTextValue(key)`, recording a miss.
    pub(crate) fn lang(&mut self, key: &str) -> String {
        match self.input.text.keys.get(key) {
            Some(s) => s.clone(),
            None => {
                self.missing_text.push(key.to_string());
                String::new()
            }
        }
    }

    /// `menuMode = n`: the state changes and the host sees the write.
    pub(crate) fn set_mode(&mut self, n: i32) {
        self.state.menu_mode = n;
        self.events.push(MenuEvent::SetMenuMode(n));
    }

    /// `netMode = n`.
    pub(crate) fn set_net_mode(&mut self, n: i32) {
        self.net_mode = n;
        self.events.push(MenuEvent::SetNetMode(n));
    }

    /// `SoundEngine.PlaySound(id)`.
    pub(crate) fn sound(&mut self, id: i32) {
        self.events.push(MenuEvent::PlaySound(id));
    }

    /// `array9[i] = text`, `array[i] = true` and the other per-row writes go through `self.items`.
    pub(crate) fn item(&mut self, i: usize) -> &mut MenuItem {
        &mut self.items.items[i]
    }
}

/// `Main.cs` 49330-49334 (`MenuXMovement`) and 49377-49379 (the wrap bound, `2.1474835E+09f`).
const MENU_X_MOVEMENT: f32 = 4.0;
const WRAP_BOUND: f32 = 2.1474835e9;

/// The tint of one channel: `(byte)((float)(int)c * ((float)a / 255f))` (decision 98: the truncation).
fn tint(channel: u8, alpha: i32) -> u8 {
    let v = (channel as f32) * ((alpha as f32) / 255.0f32);
    v as u8
}

/// The logo animation of `DrawMenu` (`Main.cs` 49364-49460): the three branches (remix world, drunk world, the default).
/// It runs before the colours and the draws. The day or night fade ([`update_logo_fade`]) runs after the draws (49503-49522).
fn update_logo_animation(logo: &mut LogoState, input: &MenuInput) {
    let speed = &mut logo.rotation_speed;
    if input.remix_world_gen {
        logo.rotation += *speed * 4e-5f32;
        if (logo.rotation as f64) < 3.04 {
            logo.rotation += *speed * 0.0016f32;
            if *speed < 0.0 {
                *speed = 0.0;
            }
        }
        if (logo.rotation as f64) > 3.22 {
            logo.rotation_direction = -1.0;
        } else if (logo.rotation as f64) < 3.06 {
            logo.rotation_direction = 1.0;
        }
        if *speed < 20.0 && logo.rotation_direction == 1.0 {
            *speed += 1.0;
        } else if *speed > -20.0 && logo.rotation_direction == -1.0 {
            *speed -= 1.0;
        }
        logo.scale += logo.scale_speed * 9e-5f32;
        if logo.scale > 1.0 {
            logo.scale_direction = -1.0;
        } else if logo.scale < 0.9f32 {
            logo.scale_direction = 1.0;
        }
        update_scale_speed(logo);
    } else if input.drunk_world_gen && !input.not_the_bees {
        logo.rotation += logo.rotation_speed * 4e-6f32;
        if logo.rotation_speed > 0.0 {
            logo.rotation_speed += 1500.0;
        } else {
            logo.rotation_speed -= 1500.0;
        }
        logo.scale -= 0.05f32;
        if logo.scale < 0.0 {
            logo.scale = 0.0;
        }
    } else {
        if (logo.scale as f64) < 0.1 {
            logo.rotation = 0.0;
            logo.rotation_speed = 0.0;
        }
        if (logo.scale as f64) < 0.98 {
            logo.scale *= 1.05f32;
        }
        if (logo.rotation as f64) > 0.09 {
            logo.rotation += logo.rotation_speed * 0.0016f32;
            if logo.rotation_speed > 0.0 {
                logo.rotation_speed = 0.0;
            }
        }
        logo.rotation += logo.rotation_speed * 4e-6f32;
        if (logo.rotation as f64) > 0.08 {
            logo.rotation_direction = -1.0;
        } else if (logo.rotation as f64) < -0.08 {
            logo.rotation_direction = 1.0;
        }
        let speed = &mut logo.rotation_speed;
        if *speed < 20.0 && logo.rotation_direction == 1.0 {
            *speed += 1.0;
        } else if *speed > -20.0 && logo.rotation_direction == -1.0 {
            *speed -= 1.0;
        }
        logo.scale += logo.scale_speed * 9e-6f32;
        if (logo.scale as f64) > 1.35 {
            logo.scale_direction = -1.0;
        } else if logo.scale < 1.0 {
            logo.scale_direction = 1.0;
        }
        update_scale_speed(logo);
    }
}

/// The day or night alpha fade of the logo (`Main.cs` 49503-49522). LogoA and LogoB are ints in vanilla. It runs after the
/// logo draws, so the draws of this frame use the values the last frame left.
fn update_logo_fade(logo: &mut LogoState, input: &MenuInput) {
    if input.day_time && !input.remix_world_gen {
        logo.a += 2;
        if logo.a > 255 {
            logo.a = 255;
        }
        logo.b -= 1;
        if logo.b < 0 {
            logo.b = 0;
        }
    } else {
        logo.b += 2;
        if logo.b > 255 {
            logo.b = 255;
        }
        logo.a -= 1;
        if logo.a < 0 {
            logo.a = 0;
            logo.t = true;
        }
    }
}

/// The scale speed step shared by the remix and the default branches (`logoScaleSpeed` is stepped toward the direction).
fn update_scale_speed(logo: &mut LogoState) {
    if logo.scale_speed < 50.0 && logo.scale_direction == 1.0 {
        logo.scale_speed += 1.0;
    } else if logo.scale_speed > -50.0 && logo.scale_direction == -1.0 {
        logo.scale_speed -= 1.0;
    }
}

/// The setup of `DrawMenu` (`Main.cs` 49311-49558, the parts that are not gamepad): the state copy, the slime rain stop,
/// the world scene reset, the screen position and the logo. Returns the mode at the start (`num6`).
fn setup(ctx: &mut FrameCtx) {
    let input = ctx.input;
    ctx.draws.push(MenuDraw::Hook(MenuHook::Fps));
    if ctx.state.menu_mode <= 1 && input.slime_rain {
        ctx.events.push(MenuEvent::StopSlimeRain);
    }
    ctx.events.push(MenuEvent::ResetWorldScene);
    if !input.menu_chat {
        ctx.events.push(MenuEvent::ClearChatMonitor);
    }

    // screenPosition.Y is set from the surface (`worldSurface * 16.0 - screenHeight`, a double, cast to float).
    let sp = &mut ctx.state.screen_position;
    sp[1] = (input.world_surface * 16.0 - input.screen_height as f64) as f32;
    // MenuXMovement = 4f and the sun-or-moon branch (Main.cs 49333-49343).
    if input.already_grabbing_sun_or_moon {
        ctx.state.play_old_tile = true;
        if input.star_game {
            ctx.state.play_old_tile = false;
        }
    }
    let sp = &mut ctx.state.screen_position;
    sp[0] += MENU_X_MOVEMENT;
    if sp[0] > WRAP_BOUND {
        sp[0] = 0.0;
    }
    if sp[0] < -WRAP_BOUND {
        sp[0] = 0.0;
    }
    ctx.events.push(MenuEvent::UpdateStarsAndClouds);
    ctx.events.push(MenuEvent::SetBackground(0));
}

/// The logo draws (`Main.cs` 49465-49531 region): the tint from `LogoA` and `LogoB`, the `noTrapsWorld` boulder flag, and the
/// texture pair picked by `playOldTile`, `boulderLogo` or the default.
fn logo_draws(ctx: &mut FrameCtx) {
    let input = ctx.input;
    // byte b = (255 + tileColor.R * 2) / 3 (int arithmetic), then the grey base colour.
    let b = ((255 + input.tile_color_r as i32 * 2) / 3) as u8;
    let base = [b, b, b, 255];
    let a = ctx.state.logo.a;
    let bb = ctx.state.logo.b;
    let color2 = [tint(base[0], a), tint(base[1], a), tint(base[2], a), tint(base[3], a)];
    let color3 = [tint(base[0], bb), tint(base[1], bb), tint(base[2], bb), tint(base[3], bb)];

    if input.no_traps_world {
        ctx.state.boulder_logo = true;
    }
    let [w, h] = input.logo_size;
    let position = [(input.screen_width / 2) as f32, 100.0];
    let origin = [(w / 2) as f32, (h / 2) as f32];
    let rotation = ctx.state.logo.rotation;
    let scale = ctx.state.logo.scale;
    let (first, second) = if ctx.state.play_old_tile {
        ("Images/Logo3", "Images/Logo4")
    } else if ctx.state.boulder_logo {
        ("Images/Logo5", "Images/Logo6")
    } else {
        ("Images/Logo", "Images/Logo2")
    };
    for (asset, color) in [(first, color2), (second, color3)] {
        ctx.draws.push(MenuDraw::Logo(LogoDraw {
            asset,
            position,
            source: [0, 0, w, h],
            origin,
            rotation,
            scale,
            color,
        }));
    }
}

/// The frame's start: the setup and the logo, then the logo state update (order as `Main.cs`: the logo update comes before
/// its draw, 49364-49531). The rest of the frame is in [`menu_frame`].
fn start_of_frame(ctx: &mut FrameCtx) {
    setup(ctx);
    update_logo_animation(&mut ctx.state.logo, ctx.input);
    logo_draws(ctx);
    update_logo_fade(&mut ctx.state.logo, ctx.input);
}

/// One frame of the main menu (part 1). Runs the setup, the logo, the flow chain (`menu_flow::run_flow_modes`) and the
/// hand-off to `Main.MenuUI`. The state is mutated in place, as the vanilla fields are.
pub fn menu_frame(state: &mut MenuState, input: &MenuInput, rng: &mut dyn MenuRandom) -> MenuFrame {
    menu_frame_with(state, input, rng, &fixture_measure)
}

/// The fixture font measure used by [`menu_frame`]: 8 px per character and 20 px high. It is NOT the DeathText font; the
/// production caller passes the real measure to [`menu_frame_with`].
pub fn fixture_measure(text: &str) -> [f32; 2] {
    [text.chars().count() as f32 * 8.0, 20.0]
}

/// One frame of the main menu with the font measure of the item rows (the production entry).
pub fn menu_frame_with(state: &mut MenuState, input: &MenuInput, rng: &mut dyn MenuRandom, measure: &dyn Fn(&str) -> [f32; 2]) -> MenuFrame {
    let previous_mode = state.menu_mode;

    let mut ctx = FrameCtx {
        input,
        state,
        draws: Vec::new(),
        events: Vec::new(),
        items: MenuItems::new(input.screen_width / 2),
        shortcuts: Vec::new(),
        menu_item_positions: Vec::new(),
        link_points: Vec::new(),
        back: input.back_button_in_use && !input.back_button_lock,
        net_mode: input.net_mode,
        local_server_running: input.local_server_running,
        missing_text: Vec::new(),
        layout: MenuLayout::default(),
        rng,
        measure,
    };

    start_of_frame(&mut ctx);

    // `if (menuMode == -1) menuMode = 0;` (Main.cs 49559-49560).
    if ctx.state.menu_mode == mode::START {
        ctx.set_mode(mode::MAIN);
    }
    if let Some(status) = &input.status_text_from_host {
        ctx.state.status_text = status.clone();
    }
    ctx.draws.push(MenuDraw::Hook(MenuHook::AchievementCompletePopups));

    let handled = run_flow_modes(&mut ctx);
    // 888 is the hand-off to Main.MenuUI (below): the chain has no branch for it, so it is not an unhandled mode.
    let unhandled_mode = if handled || ctx.state.menu_mode == mode::MENU_UI_STATE { None } else { Some(ctx.state.menu_mode) };

    // The hand-off to Main.MenuUI (Main.cs 52153-52168).
    if ctx.state.menu_mode == mode::MENU_UI_STATE {
        if !input.block_fancy_ui_while_loading {
            ctx.draws.push(MenuDraw::Hook(MenuHook::MenuUiDraw));
        }
    } else {
        ctx.events.push(MenuEvent::MenuUiSetStateNone);
    }
    if input.back_button_in_use && !ctx.back {
        ctx.events.push(MenuEvent::SetBackButtonLock(true));
    }
    // The shared tail (Main.cs 52169-52973): the mode-change reset, the selection clear (52192), the pickers and sliders
    // (part 1), then the item rows, the click pass and the preview (part 2).
    // `int num49 = focusMenu;` (Main.cs 52168), read before the tail's reset.
    let focus_at_start = ctx.state.focus_menu;
    let chain_count = ctx.items.count;
    crate::menu_tail_a::run_tail_a(&mut ctx, previous_mode);
    crate::menu_tail_b::run_tail_b(&mut ctx, focus_at_start);

    // The footer (Main.cs 52974-53011 kept parts): the version line, the cursor and mouse text hooks, the boot fade.
    crate::menu_tail_b::run_footer(&mut ctx);

    let mode_after_chain = ctx.state.menu_mode;
    MenuFrame {
        draws: ctx.draws,
        events: ctx.events,
        items: ctx.items,
        shortcuts: ctx.shortcuts,
        menu_item_positions: ctx.menu_item_positions,
        link_points: ctx.link_points,
        previous_mode,
        mode_after_chain,
        unhandled_mode,
        missing_text: ctx.missing_text,
        layout: ctx.layout,
        chain_count,
    }
}

/// `PreDrawMenu` (Main.cs 53384-53407): the menu's UI scale and the recalculation flag. Returns the scale the UI is set to
/// (`UIScale`) and whether the menu's UI is recalculated this frame. `_uiScaleWanted` is kept by the caller (vanilla restores it).
#[derive(Clone, Debug, PartialEq)]
pub struct PreDrawMenuResult {
    pub ui_scale: f32,
    pub recalculate_menu_ui: bool,
}

/// The menu's UI scale: the window height over 900, never below 1, or 1 when the scale setting is off.
pub fn pre_draw_menu(screen_height: i32, dont_scale_main_menu_up: bool, needs_menu_ui_recalculation: bool) -> PreDrawMenuResult {
    let mut num = screen_height as f32 / 900.0f32;
    if num < 1.0 {
        num = 1.0;
    }
    if dont_scale_main_menu_up {
        num = 1.0;
    }
    PreDrawMenuResult { ui_scale: num, recalculate_menu_ui: needs_menu_ui_recalculation }
}

/// `PostDrawMenu` (Main.cs 53376-53383): when the screen size did not change during the scale, the background moves by the
/// difference of the screen height. `screen_size_cache` is the size before the scale, `after_scaling` the size the scale
/// left, `screen_size_now` the live size. Returns the new `screenPosition.Y`.
pub fn post_draw_menu(
    state: &mut MenuState,
    screen_size_cache: [i32; 2],
    after_scaling: [i32; 2],
    screen_size_now: [i32; 2],
    screen_height: i32,
) {
    if screen_size_now == after_scaling {
        state.screen_position[1] -= (screen_size_cache[1] - screen_height) as f32;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn text() -> MenuText {
        let mut menu = HashMap::new();
        for (i, s) in [(3, "Server Password:"), (4, "Confirm"), (5, "Back"), (6, "Cancel"), (7, "Host Password"), (8, "Starting server"), (9, "Warning"), (10, "Restore"), (11, "Load"), (102, "Language"), (12, "Single Player"), (13, "Multiplayer"), (14, "Settings"), (15, "Exit"), (18, "Shirt"), (19, "Undershirt"), (20, "Pants"), (21, "Shoes"), (22, "Male"), (23, "Female"), (24, "Master"), (25, "Expert"), (26, "Classic"), (27, "Random"), (28, "Name"), (29, "Difficulty"), (30, "Expert info"), (31, "Classic info"), (32, "Master info"), (33, "Shirt colour"), (34, "Undershirt colour"), (35, "Pants colour"), (36, "Shoe colour"), (37, "Hair"), (38, "Hair colour"), (39, "Eye colour"), (40, "Skin colour"), (41, "Shirt colour"), (42, "Undershirt colour"), (43, "Pants colour"), (44, "Shoe colour"), (45, "Name your character"), (46, "Delete"), (104, "Yes"), (105, "No"), (127, "Clothing"), (131, "Achievements")] {
            menu.insert(i, s.to_string());
        }
        let mut keys = HashMap::new();
        for (k, v) in [
            ("Language.English", "English"),
            ("Language.German", "German"),
            ("Language.Italian", "Italian"),
            ("Language.French", "French"),
            ("Language.Spanish", "Spanish"),
            ("Language.Russian", "Russian"),
            ("Language.Chinese", "Chinese"),
            ("Language.Portuguese", "Portuguese"),
            ("Language.Polish", "Polish"),
            ("Language.Japanese", "Japanese"),
            ("Language.Korean", "Korean"),
            ("Language.ChineseTraditional", "Chinese (Traditional)"),
            ("Error.ServerStartFailed", "The server failed to start."),
            ("UI.Credits", "Credits"),
        ] {
            keys.insert(k.to_string(), v.to_string());
        }
        MenuText { menu, keys }
    }

    pub(crate) fn input() -> MenuInput {
        MenuInput {
            screen_width: 1920,
            screen_height: 1080,
            world_surface: 150.0,
            tile_color_r: 100,
            day_time: true,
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
            world_backup_exists: false,
            client_loop_running: false,
            selected_player_name: String::new(),
            logo_size: [600, 300],
            settings: MenuSettings::default(),
            world_list: Vec::new(),
            player_list_count: 0,
            settings_unlock_world_evil: false,
            cave_parallax: 0.0,
            g: Default::default(),
            h: Default::default(),
            text: text(),
            version_text: "v1.4.5.8".to_string(),
            version_size: [72.0, 14.0],
            tail: crate::menu_tail_a::TailInput {
                // The recorded sizes: ColorBar 178 x 16 and ColorSlider 11 x 25 (widgets_textures.txt); Hue taken as ColorBar's.
                textures: crate::menu_tail_a::TailTextures { hue: [178, 16], color_bar: [178, 16], color_slider: [11, 25] },
                music_volume: 0.5,
                sound_volume: 0.5,
                ambient_volume: 0.5,
                ..Default::default()
            },
        }
    }

    /// A counting stand-in for the presentation stream: `next_max(m)` is `k % m` for the k-th call, `next_range` is
    /// `min + k % (max - min)`. Deterministic, enough for the routing and layout tests.
    #[derive(Default)]
    pub(crate) struct TestRng {
        k: i32,
    }

    impl MenuRandom for TestRng {
        fn next_max(&mut self, max: i32) -> i32 {
            self.k += 1;
            self.k % max
        }
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            self.k += 1;
            min + self.k % (max - min)
        }
    }

    #[test]
    fn default_state_matches_vanilla_fields() {
        let s = MenuState::default();
        assert_eq!(s.menu_mode, -1);
        assert_eq!(s.selected_menu, -1);
        assert_eq!(s.logo.rotation_direction, -1.0);
        assert_eq!(s.logo.rotation_speed, 1.0);
        assert_eq!(s.logo.scale, 1.0);
        assert_eq!(s.logo.a, 255);
        assert_eq!(s.logo.b, 0);
    }

    #[test]
    fn registry_names_are_unique_and_resolve() {
        let mut values: Vec<i32> = MODE_NAMES.iter().map(|(v, _)| *v).collect();
        values.sort();
        values.dedup();
        assert_eq!(values.len(), MODE_NAMES.len());
        assert_eq!(mode_name(1212), Some("language_first_run"));
        assert_eq!(mode_name(-5), None);
    }

    #[test]
    fn tint_truncates_like_the_c_cast() {
        // (byte)((float)(int)100 * (255f / 255f)) = 100; half alpha truncates 100 * 0.5 = 50.
        assert_eq!(tint(100, 255), 100);
        assert_eq!(tint(100, 128), 50);
        assert_eq!(tint(255, 0), 0);
    }

    #[test]
    fn base_grey_is_int_arithmetic() {
        // tileColor.R = 100: (255 + 200) / 3 = 151 (integer division).
        let mut s = MenuState::default();
        let i = input();
        let f = menu_frame(&mut s, &i, &mut TestRng::default());
        let logo: Vec<&LogoDraw> = f.draws.iter().filter_map(|d| if let MenuDraw::Logo(l) = d { Some(l) } else { None }).collect();
        assert_eq!(logo.len(), 2);
        // LogoA was 255 then lowered by the day-time fade? Day: A += 2 (clamped to 255), so the tint is the full grey.
        assert_eq!(logo[0].color, [151, 151, 151, 255]);
        assert_eq!(logo[0].asset, "Images/Logo");
        assert_eq!(logo[1].asset, "Images/Logo2");
    }

    #[test]
    fn logo_position_and_origin_use_integer_halves() {
        let mut s = MenuState::default();
        let i = input();
        let f = menu_frame(&mut s, &i, &mut TestRng::default());
        let logo = f.draws.iter().find_map(|d| if let MenuDraw::Logo(l) = d { Some(l.clone()) } else { None }).unwrap();
        assert_eq!(logo.position, [960.0, 100.0]);
        assert_eq!(logo.origin, [300.0, 150.0]);
        assert_eq!(logo.source, [0, 0, 600, 300]);
    }

    #[test]
    fn old_tile_and_boulder_pick_the_other_pairs() {
        let mut s = MenuState::default();
        s.play_old_tile = true;
        let f = menu_frame(&mut s, &input(), &mut TestRng::default());
        let assets: Vec<&str> = f.draws.iter().filter_map(|d| if let MenuDraw::Logo(l) = d { Some(l.asset) } else { None }).collect();
        assert_eq!(assets, ["Images/Logo3", "Images/Logo4"]);

        let mut s = MenuState::default();
        let mut i = input();
        i.no_traps_world = true;
        let f = menu_frame(&mut s, &i, &mut TestRng::default());
        let assets: Vec<&str> = f.draws.iter().filter_map(|d| if let MenuDraw::Logo(l) = d { Some(l.asset) } else { None }).collect();
        assert_eq!(assets, ["Images/Logo5", "Images/Logo6"]);
        assert!(s.boulder_logo, "noTrapsWorld makes the boulder logo sticky");
    }

    #[test]
    fn start_mode_maps_to_main_and_emits_the_write() {
        let mut s = MenuState::default();
        let f = menu_frame(&mut s, &input(), &mut TestRng::default());
        assert_eq!(s.menu_mode, mode::MAIN);
        assert!(f.events.contains(&MenuEvent::SetMenuMode(0)));
        assert_eq!(f.previous_mode, -1);
        assert_eq!(f.mode_after_chain, 0);
    }

    #[test]
    fn night_fade_sets_t_when_a_reaches_zero() {
        // LogoA-- then `if (LogoA < 0)`: LogoT is set only once LogoA was already 0.
        let mut logo = LogoState { a: 1, b: 254, ..LogoState::default() };
        let mut i = input();
        i.day_time = false;
        update_logo_fade(&mut logo, &i);
        assert_eq!(logo.a, 0);
        assert!(!logo.t);
        assert_eq!(logo.b, 255);
        update_logo_fade(&mut logo, &i);
        assert_eq!(logo.a, 0);
        assert!(logo.t, "a second night step takes LogoA below 0");
    }

    #[test]
    fn pre_draw_scale_floor_and_dont_scale() {
        assert_eq!(pre_draw_menu(900, false, false).ui_scale, 1.0);
        assert_eq!(pre_draw_menu(1800, false, true).ui_scale, 2.0);
        assert_eq!(pre_draw_menu(1800, true, false).ui_scale, 1.0);
        assert!(pre_draw_menu(720, false, true).recalculate_menu_ui);
    }

    #[test]
    fn post_draw_moves_background_only_when_size_is_stable() {
        let mut s = MenuState { screen_position: [0.0, 500.0], ..MenuState::default() };
        post_draw_menu(&mut s, [1920, 1100], [1920, 1080], [1920, 1080], 1080);
        assert_eq!(s.screen_position[1], 500.0 - 20.0);
        let mut s = MenuState { screen_position: [0.0, 500.0], ..MenuState::default() };
        post_draw_menu(&mut s, [1920, 1100], [1920, 1080], [1920, 1000], 1080);
        assert_eq!(s.screen_position[1], 500.0);
    }

    #[test]
    fn menu_x_wraps_at_the_float_bound() {
        // 4 is below the f32 spacing at this size, so the test starts past the bound.
        let mut s = MenuState { screen_position: [2.2e9, 0.0], ..MenuState::default() };
        let _ = menu_frame(&mut s, &input(), &mut TestRng::default());
        assert_eq!(s.screen_position[0], 0.0);
        let mut s = MenuState { screen_position: [-2.2e9, 0.0], ..MenuState::default() };
        let _ = menu_frame(&mut s, &input(), &mut TestRng::default());
        assert_eq!(s.screen_position[0], 0.0);
    }
}
