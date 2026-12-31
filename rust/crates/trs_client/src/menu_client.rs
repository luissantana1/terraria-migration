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

pub mod mods;

use crate::online::{JoinEnd, NetOrder};
use terraria_rs::unified_random::UnifiedRandom;
use trs_lang::data::Localization;
use trs_render::ui::{UiBatch, UiError};
use trs_render::{Blend, SpriteSampler};
use trs_ui::layer_driver::ui_matrix;
use trs_ui::draw::Assets;
use trs_ui::menu::{self, mode, MenuDraw, MenuEvent, MenuFrame, MenuHook, MenuInput, MenuRandom, MenuSettings, MenuState, MenuText, WorldListEntry};
use trs_ui::character_creation::{CharCreationScreen, CreationCaller, CreationInput, CreationOut, CreationRandom, CreationTexts, PendingCharacter, StartingKit};
use trs_ui::character_list_item::{DifficultyColors, ItemTexts};
use trs_ui::secret_seed::TableSeedHost;
use trs_ui::world_creation::{RandomWorldNames, WorldCreationCaller, WorldCreationInput, WorldCreationOut, WorldCreationScreen};
use trs_ui::world_creation_advanced::{AdvancedCaller, AdvancedInput, AdvancedOut, AdvancedScreen, AdvancedSeedHost};
use trs_ui::popup_text::measure_mouse_text;
use crate::seed_options;
use trs_ui::world_list_item::{WorldColors, WorldItemContext, WorldItemOut, WorldItemTexts};
use trs_ui::world_select::{WorldSelectInput, WorldSelectOut, WorldSelectScreen, WorldSelectTexts};
use trs_ui::achievements_menu::AchievementsOut;
use crate::achievements_client::{self, AchievementsClient};
use crate::controls_client::{self, ControlsClient, ControlsEffect};
use trs_ui::character_select::{CharSelectInput, CharSelectOut, CharSelectScreen, CharSelectTexts};
use trs_ui::draw::DrawInput;
use trs_ui::game_tips::TipWorldMode;
use trs_ui::menu_tail_a::{TailInput, TailMouse, TailTextures};
use trs_ui::textdraw::{self, FontId, TextFonts, TextInput};
use trs_ui::user_interface::FrameInput;

use crate::menu_lists::HostMenuLists;
use crate::new_world::{Made, Making, Moment, SeedOptions, Tips};
use crate::text_entry::{feed, EntryKey, EntryTarget, TextEntry, CHARACTER_NAME_MAX, SEED_BOX_NO_LIMIT, WORLD_NAME_MAX};
use trs_ui::text_box_panel::{NamingOut, NamingWords, TextBoxPanel};

/// The localized keys the select screens read (`Language.GetText`/`GetTextValue`, the vanilla keys of UICharacterSelect and
/// UICharacterListItem). They are resolved once with the menu's own keys.
const SCREEN_KEYS: &[&str] = &[
    "LegacyMisc.101",
    "LegacyMisc.102",
    "LegacyMisc.103",
    "UI.Apply",
    "UI.Submit",
    "UI.Cancel",
    "UI.WorldCreationRandomizeSeedDescription",
    "UI.WorldDescriptionDefault_Title",
    "UI.WorldDescriptionSecretSeeds_Title",
    "UI.WorldDescriptionSeed_Title",
    "UI.Achievements",
    "Achievements.SlayerCategory",
    "Achievements.CollectorCategory",
    "Achievements.ExplorerCategory",
    "Achievements.ChallengerCategory",
    "Achievements.NoCategory",
    "UI.SelectPlayer",
    "UI.Back",
    "UI.New",
    "UI.Play",
    "UI.Favorite",
    "UI.Unfavorite",
    "UI.Rename",
    "UI.Delete",
    "UI.CannotDeleteFavorited",
    "UI.Softcore",
    "UI.Mediumcore",
    "UI.Hardcore",
    "UI.Creative",
    "GameUI.PlayerLifeMax",
    "GameUI.PlayerManaMax",
    "UI.Create",
    "UI.PlayerEmptyName",
    "UI.PlayerNameSlot",
    "UI.WorldCreationName",
    "UI.SelectWorld",
    "UI.Legendary",
    "UI.Normal",
    "UI.Expert",
    "UI.Master",
    "UI.CopySeed",
    "UI.SeedCopied",
    "UI.WorldNewlyGenerated",
    "UI.WorldHasBeenPlayed",
    "UI.WorldSizeFormat",
    "UI.WorldCreatedFormat",
    "UI.WorldCannotBeLoadedBecauseItHasAnInvalidGameMode",
    "UI.PlayerIsCreativeAndWorldIsNotCreative",
    "UI.PlayerIsNotCreativeAndWorldIsCreative",
    "UI.WorldCreationNameEmpty",
    "UI.WorldCreationRandomizeNameDescription",
    "UI.WorldCreationSeed",
    "UI.WorldCreationSeedEmpty",
    "UI.WorldCreationSeedMenuDescription",
    "UI.EnterSeed",
    "UI.WorldDescriptionCreative",
    "UI.WorldDescriptionDefault",
    "UI.WorldDescriptionEvilCorrupt",
    "UI.WorldDescriptionEvilCrimson",
    "UI.WorldDescriptionEvilRandom",
    "UI.WorldDescriptionExpert",
    "UI.WorldDescriptionMaster",
    "UI.WorldDescriptionName",
    "UI.WorldDescriptionNormal",
    "UI.WorldDescriptionSeed",
    "UI.WorldDescriptionSizeLarge",
    "UI.WorldDescriptionSizeMedium",
    "UI.WorldDescriptionSizeSmall",
    "SpecialWorldName.TheConstant",
    "UI.CopyColorToClipboard",
    "UI.CopyPlayerToClipboard",
    "UI.CreativeDescriptionPlayer",
    "UI.PasteColorFromClipboard",
    "UI.PastePlayerFromClipboard",
    "UI.PlayerCreateCategoryBodyStyle",
    "UI.PlayerCreateCategoryEyeColor",
    "UI.PlayerCreateCategoryHairColor",
    "UI.PlayerCreateCategoryHairStyle",
    "UI.PlayerCreateCategoryInfo",
    "UI.PlayerCreateCategoryPantsColor",
    "UI.PlayerCreateCategoryShirtColor",
    "UI.PlayerCreateCategoryShoesColor",
    "UI.PlayerCreateCategorySkinColor",
    "UI.PlayerCreateCategoryUndershirtColor",
    "UI.PlayerCreateVoiceNext",
    "UI.PlayerCreateVoicePitch",
    "UI.PlayerCreateVoicePlay",
    "UI.PlayerCreateVoicePrev",
    "UI.PreviewArmorFormal",
    "UI.PreviewArmorHallowed",
    "UI.PreviewArmorNone",
    "UI.PreviewArmorSilver",
    "UI.PreviewArmorSwimming",
    "UI.RandomizeColor",
    "UI.RandomizePlayer",
];

/// `HairstyleUnlocksHelper.RebuildList` at the character creation: what a stylist asks bosses for is not among them.
pub(crate) fn creation_hairstyles() -> Vec<i32> {
    let ends = [134, 135, 146, 152, 153, 156, 159, 165, 160];
    (0..51).chain(136..=144).chain(147..=151).chain([154, 155, 157, 158, 161]).chain(51..123).chain(ends).chain(166..228).collect()
}

/// The world screens' records (client-kept): the world the player picked, and what world creation set. The new world itself is made and
/// written by `new_world`.
#[derive(Debug, Default)]
pub struct WorldRecord {
    pub selected_world: Option<String>,
    pub size: Option<i32>,
    pub game_mode: Option<i32>,
    pub evil: Option<i32>,
    pub created: Option<trs_ui::world_creation::CreateWorldRecord>,
}

/// The character creation's record (client-kept): the appearance the screen last reported, and the created character with its
/// starting kit (`new_character` writes the file).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreationRecord {
    pub appearance: Option<PendingCharacter>,
    pub created: Option<(PendingCharacter, StartingKit)>,
}

/// The presentation stream of the creation screens (`CreationRandom`): a local wrapper of the port's `UnifiedRandom`.
pub struct CreationRng(pub UnifiedRandom);

impl CreationRandom for CreationRng {
    fn next_max(&mut self, max: i32) -> i32 {
        self.0.next_max(max).unwrap_or(0)
    }
    fn next_range(&mut self, min: i32, max: i32) -> i32 {
        self.0.next_range(min, max).unwrap_or(min)
    }
    fn next_float(&mut self) -> f32 {
        self.0.next_double() as f32
    }
}

/// A screen of `Main.MenuUI` the menu draws at its hand-off hook (the character select, the character creation).
pub trait MenuScreen {
    /// Draws the screen; returns the number of body draws it asked for (the previews are not drawn yet, owed to 8b-preview).
    fn draw_screen(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<usize, UiError>;
}

impl MenuScreen for CharSelectScreen {
    fn draw_screen(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<usize, UiError> {
        Ok(self.draw(input, batch)?.len())
    }
}

impl MenuScreen for trs_ui::cards::CardsScreen {
    fn draw_screen(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<usize, UiError> {
        self.draw(*input, batch)?;
        Ok(0)
    }
}

impl MenuScreen for WorldSelectScreen {
    fn draw_screen(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<usize, UiError> {
        self.draw(input, batch)?;
        Ok(0)
    }
}

/// `UIWorldLoad` at the menu's hand-off hook.
struct MakingScreen<'a> {
    making: &'a mut Making,
    rng: &'a mut MenuRng,
    fonts: Option<&'a TextFonts>,
    screen: [i32; 2],
}

impl MenuScreen for MakingScreen<'_> {
    fn draw_screen(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<usize, UiError> {
        self.making.draw(self.screen, self.fonts, self.rng, input, batch)?;
        Ok(0)
    }
}

/// The advanced screen's host values over the client's memory: the enabled options and the secret seed count
/// (`SecretSeedsTracker.SeedsForInterface.Count`).
pub struct AdvancedHostView<'a> {
    pub options_on: &'a [String],
    pub secret_count: usize,
}

impl AdvancedSeedHost for AdvancedHostView<'_> {
    fn option_enabled(&mut self, id: &str) -> bool {
        self.options_on.iter().any(|x| x == id)
    }
    fn secret_seed_interface_count(&mut self) -> usize {
        self.secret_count
    }
}

/// The advanced seed screen and the creation screen it works on, drawn as one menu screen (its draw takes the creation screen).
pub struct AdvancedOver<'a> {
    pub adv: &'a mut AdvancedScreen,
    pub creation: &'a mut WorldCreationScreen,
}

impl MenuScreen for AdvancedOver<'_> {
    fn draw_screen(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<usize, UiError> {
        self.adv.draw(self.creation, input, batch)?;
        Ok(0)
    }
}

impl MenuScreen for WorldCreationScreen {
    fn draw_screen(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<usize, UiError> {
        self.draw(input, batch)?;
        Ok(0)
    }
}

impl MenuScreen for TextBoxPanel {
    fn draw_screen(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<usize, UiError> {
        self.draw(*input, batch)?;
        Ok(0)
    }
}

impl MenuScreen for CharCreationScreen {
    fn draw_screen(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<usize, UiError> {
        self.draw(input, batch)?;
        Ok(0)
    }
}

/// The `FrameInput` of a select screen from the client's mouse (the timers are the client's; the screens read them only for
/// their animations).
fn frame_input(m: TailMouse, t: FrameTime) -> FrameInput {
    FrameInput { mouse: [m.x as f32, m.y as f32], left: m.left, right: m.right, scroll: crate::wheel::delta(), total_ms: t.total_ms, elapsed_ms: t.elapsed_ms, game_menu: false, ignore_mouse_interface: false }
}

/// One game tick in milliseconds (the game runs at 60 ticks a second).
pub const MENU_TICK_MS: f64 = 1000.0 / 60.0;

/// A sprite of the menu at the menu's scale (`Main.UpdateMenuScale`).
pub fn scaled(mut s: trs_render::Sprite, by: f32) -> trs_render::Sprite {
    s.dst = s.dst.map(|v| v * by);
    s.clip = s.clip.map(|c| c.map(|v| v * by));
    s
}

/// The menu's clock for the screens' `FrameInput`s: the total and the elapsed time of this tick. The `UserInterface` click guard
/// (200 ms after a state change) counts down with the elapsed time, so a zero elapsed time keeps the clicks off for good
/// (plan 72, 10a.9d follow-up finding; fixed in 10a.9e).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameTime {
    pub total_ms: f64,
    pub elapsed_ms: f64,
}

/// The world-side facts the title menu reads. Until the world state is wired these are the fixture values the menu's own
/// tests use (`menu::tests::input`): the title's background and sun or moon come from them, so they are a named owed item.
/// The character and world lists come from the host each tick ([`MenuClient::tick`]), not from here.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuFacts {
    pub world_surface: f64,
    pub tile_color_r: u8,
    pub day_time: bool,
    /// `alreadyGrabbingSunOrMoon`.
    pub grabbing_sun_or_moon: bool,
    pub settings_unlock_world_evil: bool,
    pub world_backup_exists: bool,
    /// `displayWidth`, `displayHeight`.
    pub display_modes: Vec<(i32, i32)>,
    /// `graphics.IsFullScreen`.
    pub full_screen: bool,
    /// `graphics.PreferredBackBufferWidth` and `Height`: the window in pixels.
    pub window: [i32; 2],
}

impl Default for MenuFacts {
    fn default() -> Self {
        Self {
            world_surface: 150.0,
            tile_color_r: 100,
            day_time: true,
            grabbing_sun_or_moon: false,
            settings_unlock_world_evil: false,
            world_backup_exists: false,
            display_modes: Vec::new(),
            window: [1920, 1080],
            full_screen: false,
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

/// The multiplayer pages' texts (`Main.getIP`, `getPort`, `Netplay.ServerPassword`) and what the player wants of the network.
pub struct NetMenu {
    pub ip: String,
    pub port: String,
    pub password: String,
    /// The text of the open page's box after this frame's typing (none: as it was), and Enter.
    typed: Option<String>,
    enter: bool,
    /// The server last asked for (a password is an answer to it).
    address: String,
    /// `Main.statusText` while joining.
    pub status: Option<String>,
    pub order: Option<NetOrder>,
    /// The servers of late (`servers.dat`).
    pub recent: Vec<trs_ui::menu_modes_h::RecentServer>,
}

impl Default for NetMenu {
    fn default() -> Self {
        NetMenu { ip: String::new(), port: "7777".into(), password: String::new(), typed: None, enter: false, address: String::new(), status: None, order: None, recent: vec![] }
    }
}

impl NetMenu {
    /// The box of a page.
    fn text(&self, mode: i32) -> Option<&String> {
        match mode {
            mode::JOIN_IP => Some(&self.ip),
            mode::JOIN_PORT => Some(&self.port),
            mode::PASSWORD_REQUEST | mode::PASSWORD_HOST => Some(&self.password),
            _ => None,
        }
    }
    fn feed(&mut self, mode: i32, typed: &str, keys: &[u32]) {
        let Some(mut t) = self.text(mode).cloned() else { return };
        t.extend(typed.chars().filter(|c| !c.is_control()));
        for _ in keys.iter().filter(|k| **k == 8) {
            t.pop();
        }
        self.enter = keys.contains(&13);
        self.typed = Some(t);
    }
    /// The box text of `mode`: with this frame's typing if it is the open page.
    fn now(&self, open: i32, modes: &[i32]) -> String {
        self.typed.clone().filter(|_| modes.contains(&open)).or_else(|| self.text(modes[0]).cloned()).unwrap_or_default()
    }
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

/// `Main.creativeModeColor` = `Color.Lerp(Color.HotPink, Color.White, 0.1f)` (Main.cs 982): HotPink (255,105,180) lerped with XNA's
/// truncating lerp, [255,120,187]. Checked by `difficulty_colours_are_vanilla`.
pub const CREATIVE_COLOUR: [u8; 4] = [255, 120, 187, 255];
/// `Main.legendaryModeColor` = `Color.LimeGreen` (Main.cs 984).
pub const LEGENDARY_COLOUR: [u8; 4] = [50, 205, 50, 255];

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
    /// Plan 72, 10a.12: the file actions the host performs (character select, favourite, rename, delete; world favourite and delete),
    /// drained by the caller each frame and sent as profile frames.
    pub host_actions: Vec<crate::profile_actions::ProfileAction>,
    /// Set when the menu ends this frame.
    pub outcome: Option<MenuOutcome>,
    /// Frames run.
    pub frames: u64,
    /// The last frame's draw report.
    pub report: MenuDrawReport,
    /// The character select screen while `Main.MenuUI` shows it (mode 888, `OpenMenuUiScreen("character_select")`).
    pub char_select: Option<CharSelectScreen>,
    /// The host's saved characters and worlds, as the last frame had them (`menu_lists`).
    pub lists: HostMenuLists,
    /// Plan 82, 14e-1.
    pub mods: mods::ModsMenu,
    /// The mouse of the last tick (the screens' draw reads it).
    pub last_mouse: TailMouse,
    /// Characters and worlds deleted here that the host's lists may still have.
    erased: Vec<String>,
    /// A screen the chain asked for (`OpenMenuUiScreen`), opened once the text fonts are ready (the screens build their text).
    pub want_screen: Option<&'static str>,
    /// The character creation screen while `Main.MenuUI` shows it (from the select screen's New button).
    pub creation: Option<CharCreationScreen>,
    /// `UICharacterCreation.BackupConfirmationState`: the creation, while the menu asks whether to throw it away.
    creation_kept: Option<CharCreationScreen>,
    /// The world select screen (`UIWorldSelect`, mode 6).
    pub world_select: Option<WorldSelectScreen>,
    /// The achievements page (`Main.MenuUI` state, `OpenMenuUiScreen("achievements")`; plan 72, 10a.9d).
    pub achievements: AchievementsClient,
    /// The Controls screen of the title (`OpenMenuUiScreen("manage_controls")`, the Settings page's Controls row; plan 72, 10a.9 item 4).
    /// The in-game one is the window's (`main.rs`); the two are never open together.
    pub controls: ControlsClient,
    /// Plan 72, 10a.9 decision 2: the achievement list of the page, from the progress feed (set by the frame loop; empty until it comes).
    pub achievements_list: Vec<trs_ui::achievement_data::AchievementIn>,
    /// The menu's clock (advanced one tick per [`MenuClient::tick`]; read by every screen's `FrameInput`).
    pub frame_time: FrameTime,
    /// `Main.mouseTextColor`.
    pulse: trs_present::npc_draw_boss::MouseTextPulse,
    /// The world creation screen (`UIWorldCreation`, from the world select's New button).
    pub world_creation: Option<WorldCreationScreen>,
    /// The advanced seed screen (`UIWorldCreationAdvanced`) over the creation screen (plan 72, 10a.9 item 5).
    pub advanced: Option<AdvancedScreen>,
    /// `WorldGenerationOptions` as the creation screens set them, and the keys of those that are on (what the advanced screen reads).
    pub seed_options: SeedOptions,
    pub seed_options_on: Vec<String>,
    /// Plan 74, 15-9b: the Worlds folder of the host's save folder; without it no world can be made.
    pub worlds_folder: Option<std::path::PathBuf>,
    /// The Create button was pressed: the generation starts at this tick (it needs the assets).
    want_make: Option<trs_ui::world_creation::CreateWorldRecord>,
    /// The generation that runs, with its screen (`UIWorldLoad`).
    pub making: Option<Making>,
    /// The worlds made in this run: the host reads its list only now and then.
    made: Vec<trs_ui::world_list_item::WorldIn>,
    /// The characters made in this run, for the same reason.
    made_characters: Vec<trs_ui::character_list_item::PlayerIn>,
    /// The character that is being written; the creation screen stays until then.
    new_character: Option<crate::new_character::Writing>,
    /// The game that shows the figures, while the creation screen is open.
    figure_game: Option<std::sync::mpsc::Sender<trs_game::figures::Asked>>,
    /// `UIWorldSelect.NewlyGeneratedWorld`.
    newly_generated: Option<String>,
    /// `Main.statusText` while the host opens another world (mode 10); the menu waits.
    pub opening: Option<String>,
    /// Plan 76, 13-5.
    pub net: NetMenu,
    escape: bool,
    /// The Escape of this frame goes to the chain's page (`Shortcuts.BackButtonInUse`), as its Back row.
    back: bool,
    /// The names that roll up on the credits page.
    pub credits: trs_ui::credits_roll::CreditsRoll,
    /// The blocks of names that were drawn already, behind what is on the credits' stage.
    names_behind: usize,
    /// `TRS_PLAY`: the files of the character and of the world the menu starts by itself, once, when it has the lists.
    pub start_with: Option<[String; 2]>,
    /// The file of the character that was last chosen (`Main.LocalPlayer`).
    pub last_character: Option<String>,
    want_credits: bool,
    /// The creation screen asked for the advanced menu; the tick opens it (it needs the assets and the screen size).
    want_advanced: bool,
    /// The world screens' records (see [`WorldRecord`]).
    pub world_record: WorldRecord,
    /// `Main.newWorldName`: the name the new world starts with.
    pending_world_name: String,
    /// `Lang.gen[57]`: the prefix of a new world's default name ("World N").
    new_world_prefix: String,
    /// `Lang.gen[51]`: the status text of a world that loads.
    load_text: String,
    /// `Lang.gen[49]`.
    save_text: String,
    /// The tips of the pages that wait (`Main.gameTips`), and whether this frame's page shows them.
    tips: Option<Tips>,
    tips_shown: bool,
    /// The tips of the character creation (`UICharacterCreation._tips`), as long as it is open.
    creation_tips: Option<Tips>,
    /// The creation screens' presentation stream.
    pub creation_rng: CreationRng,
    /// The creation record (see [`CreationRecord`]).
    pub record: CreationRecord,
    /// The open text box (decision 127; see `text_entry`), if any.
    pub entry: Option<TextEntry>,
    /// The clipboard text the frame reads (`Platform.Get<IClipboard>().Value`), set by the window before a tick.
    pub clipboard: String,
    /// A text the menu copied this frame (`IClipboard.Value = ...`), for the window to write.
    clipboard_write: Option<String>,
    /// The sounds the menu plays through the effect queue this frame (the voice preview); taken by the window after a tick.
    fx: Vec<crate::sound_effects::FxSound>,
    /// The three volume settings the menu writes (`Main.musicVolume` and the others; memory only until the config writer, 10a.12).
    /// The window copies them to the audio driver when `volumes_changed` is set (plan 72, 10a.10).
    pub volumes: trs_audio::env::Volumes,
    pub volumes_changed: bool,
    /// Plan 72, 10a.12: the settings the title menu's pages read and write (the caller keeps them equal to the options client's).
    pub settings: MenuSettings,
    /// `SetResolution`: the window's new size.
    pub resolution_requested: Option<[i32; 2]>,
    /// `SaveSettings()` was asked this frame (the caller writes `config.json`).
    pub save_settings_requested: bool,
    /// `ToggleFullScreen()` of the display page.
    pub fullscreen_requested: bool,
    /// Plan 72, 10a.12 close-out 2e: `LanguageManager.SetLanguage(n)` was asked (the legacy id 1-12; the caller persists the culture name
    /// as `Language`; the client has the English tables only, so the text stays English until the language data is ported).
    pub language_requested: Option<i32>,
    /// The frame of the last voice preview (`_playedVoicePreviewThisFrame`).
    voice_preview_frame: Option<u64>,
    /// `AssignRandomWorldName`'s `Language.SelectRandom` sources, from the English table (see [`MenuClient::load_random_names`]).
    random_names: RandomWorldNames,
    random_names_loaded: bool,
    /// The secret seeds enabled (`WorldGen.SecretSeed.Enabled`), as `SECRET_SEEDS` indices (client-kept; the creation screen's
    /// `EnableSecretSeed` and `ClearAllSecretSeeds` outs change it).
    secret_enabled: Vec<usize>,
    /// The box panel of the open text box (plan 72, 10a.9 item 3; `trs_ui::text_box_panel`): built when a box opens or its label,
    /// hint or limit changes, dropped when no box is open. Drawn over the menu by [`MenuClient::draw`].
    box_panel: Option<TextBoxPanel>,
    /// The button that opened or closed that page is still down: it is not for what lies there now.
    held_over: bool,
    /// `Main.tileColor.R`.
    tile_red: u8,
    /// The screen size of the last tick (the box panel is centred on it).
    box_screen: [i32; 2],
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
            host_actions: Vec::new(),
            outcome: None,
            frames: 0,
            report: MenuDrawReport::default(),
            char_select: None,
            lists: HostMenuLists::default(),
            last_mouse: TailMouse::default(),
            erased: Vec::new(),
            want_screen: None,
            creation: None,
            creation_kept: None,
            world_select: None,
            achievements: AchievementsClient::default(),
            controls: ControlsClient::new(),
            achievements_list: Vec::new(),
            frame_time: FrameTime::default(),
            pulse: trs_present::npc_draw_boss::MouseTextPulse { color: 190, change: 1 },
            world_creation: None,
            advanced: None,
            seed_options: SeedOptions::default(),
            seed_options_on: SeedOptions::default().keys(),
            worlds_folder: None,
            mods: Default::default(),
            want_make: None,
            making: None,
            made: Vec::new(),
            made_characters: Vec::new(),
            new_character: None,
            figure_game: None,
            newly_generated: None,
            opening: None,
            net: NetMenu::default(),
            escape: false,
            back: false,
            credits: Default::default(),
            names_behind: 0,
            start_with: None,
            last_character: None,
            want_credits: false,
            want_advanced: false,
            world_record: WorldRecord::default(),
            pending_world_name: String::new(),
            new_world_prefix: String::new(),
            load_text: String::new(),
            save_text: String::new(),
            tips: None,
            tips_shown: false,
            creation_tips: None,
            creation_rng: CreationRng(UnifiedRandom::new(seed)),
            record: CreationRecord::default(),
            random_names: RandomWorldNames::default(),
            random_names_loaded: false,
            secret_enabled: Vec::new(),
            box_panel: None,
            held_over: false,
            tile_red: 255,
            box_screen: [1280, 720],
            entry: None,
            clipboard: String::new(),
            clipboard_write: None,
            fx: Vec::new(),
            volumes: trs_audio::env::Volumes::default(),
            volumes_changed: false,
            settings: MenuSettings::default(),
            resolution_requested: None,
            save_settings_requested: false,
            fullscreen_requested: false,
            language_requested: None,
            voice_preview_frame: None,
        }
    }

    /// The effect sounds the menu asked for this frame, taken (the window queues them on the audio driver).
    pub fn take_fx(&mut self) -> Vec<crate::sound_effects::FxSound> {
        self.fx.extend(self.sounds.drain(..).map(|id| crate::sound_effects::FxSound::Legacy(crate::audio_adapt::ui_sound(id))));
        std::mem::take(&mut self.fx)
    }

    /// True while a text box is open (the window starts the OS text input then).
    pub fn text_input_wanted(&self) -> bool {
        self.entry.is_some() || self.mods.writes() || self.controls.writes() || self.running() && self.net.text(self.state.menu_mode).is_some()
    }

    /// The Controls page or one of the mods' lies over the world.
    pub fn page_over_world(&self) -> bool {
        self.controls.is_open() || self.mods.is_open()
    }

    /// The text to copy to the clipboard this frame, if the menu copied one (taken: once).
    pub fn take_clipboard_write(&mut self) -> Option<String> {
        self.clipboard_write.take()
    }

    /// Feeds one frame's committed text and key presses to the open box: Enter submits to the screen that opened it, Escape
    /// cancels it (the screen's cancel), and the box closes. A frame without a box does nothing.
    pub fn feed_text(&mut self, typed: &str, keys: &[u32]) {
        // `PlayerInput.Triggers.Current.Inventory` of the menus: Escape.
        self.escape = self.entry.is_none() && keys.contains(&27);
        self.net.enter = false;
        if self.entry.is_none() && self.mods.writes() {
            return self.search_mods(typed, keys);
        }
        if self.entry.is_none() && self.controls.is_open() {
            return self.controls.write(typed, keys);
        }
        if self.entry.is_none() {
            self.net.feed(self.state.menu_mode, typed, keys);
        }
        let Some(mut e) = self.entry.take() else { return };
        match feed(&mut e, typed, keys) {
            None => self.entry = Some(e),
            Some(EntryKey::Cancel) => self.cancel_entry(e.target),
            Some(EntryKey::Submit) if !TextBoxPanel::can_submit(&e.text, e.target.allows_empty()) => self.entry = Some(e),
            Some(EntryKey::Submit) => self.submit_entry(e),
        }
    }

    /// The mouse on the page that asks for a name.
    fn update_naming(&mut self, assets: &Assets, mouse: TailMouse) {
        self.sync_box(assets);
        let Some(p) = self.box_panel.as_mut() else { return };
        let end = p.update(&frame_input(mouse, self.frame_time));
        self.sounds.append(&mut p.ui.tree.sounds);
        match (end, self.entry.take()) {
            (None, e) => self.entry = e,
            (Some(NamingOut::Cancel), Some(e)) => self.cancel_entry(e.target),
            (Some(NamingOut::Submit), Some(e)) => self.submit_entry(e),
            (Some(_), None) => {}
        }
        self.held_over |= end.is_some();
    }

    /// The characters on the open screen, for the draw that follows.
    pub fn show_figures(&mut self, figures: &mut crate::menu_figures::Figures) {
        let seconds = (self.frame_time.total_ms / 1000.0 % 3600.0) as f32;
        // The name is typed over the creation screen.
        self.figure_game = self.creation.is_some().then(|| figures.game()).flatten();
        if self.entry.is_some() || self.world_select.is_some() || self.world_creation.is_some() {
        } else if let Some(c) = self.creation.as_mut() {
            figures.creation(c, seconds);
        } else if let Some(s) = self.char_select.as_mut() {
            figures.list(s, &self.lists.players, seconds);
        } else if self.opening.is_none() {
            figures.ahead(&self.lists.players, self.frames as usize);
        }
    }

    /// The Escape of a box: the creation's naming ends with the name kept (`OnCanceledNaming`); the world boxes keep their
    /// texts (vanilla's `GoBackHere` returns to the screen).
    fn cancel_entry(&mut self, target: EntryTarget) {
        if let EntryTarget::CharacterName { .. } = target {
            if let Some(c) = self.creation.as_mut() {
                c.cancel_naming();
            }
        }
    }

    /// The Enter of a box: the screen's submit with the text (`OnFinishedNaming`, `OnFinishedSettingName`, `OnFinishedSettingSeed`).
    fn submit_entry(&mut self, e: TextEntry) {
        match e.target {
            EntryTarget::CharacterName { .. } => {
                let outs = match self.creation.as_mut() {
                    Some(c) => c.finish_naming(&e.text),
                    None => Vec::new(),
                };
                for o in outs {
                    self.apply_creation_out(o);
                }
            }
            EntryTarget::WorldName { creating } => {
                let outs = match self.world_creation.as_mut() {
                    Some(w) if creating => w.finish_naming_and_creating(&e.text),
                    Some(w) => w.finish_setting_name(&e.text),
                    None => Vec::new(),
                };
                for o in outs {
                    self.apply_world_creation_out(o);
                }
            }
            EntryTarget::WorldSeed => {
                let mut host = TableSeedHost { enabled: &self.secret_enabled };
                let outs = match self.world_creation.as_mut() {
                    Some(w) => w.finish_setting_seed(&e.text, &mut host),
                    None => Vec::new(),
                };
                for o in outs {
                    self.apply_world_creation_out(o);
                }
            }
            EntryTarget::Rename { world, id } => {
                if world {
                    // `WorldFileData.Rename` loads and saves the world it renames; the host serves a world and cannot (step 15).
                    self.note(&format!("world rename {id} -> {:?}: the served host cannot reload a world (owed, step 15)", e.text));
                } else {
                    self.host_actions.push(crate::profile_actions::ProfileAction::RenameCharacter(id, e.text.trim().to_string()));
                }
            }
            // The bestiary's search box is the bestiary client's (`bestiary_client`); the menu never opens it.
            EntryTarget::BestiarySearch => {}
        }
    }

    /// The page of the open text box: made when the box, its label or its limit is another, with this frame's text. Dropped with the box.
    fn sync_box(&mut self, assets: &Assets) {
        let Some(e) = self.entry.clone() else {
            self.box_panel = None;
            return;
        };
        let stale = self.box_panel.as_ref().is_none_or(|p| p.title() != e.title || p.max_length() != e.max_units);
        if stale {
            let screen = [self.box_screen[0] as f32, self.box_screen[1] as f32];
            let words = NamingWords { title: &e.title, submit: &self.key("UI.Submit"), cancel: &self.key("UI.Cancel") };
            self.box_panel = Some(TextBoxPanel::new(screen, 1.0, assets, words, e.max_units, e.target.allows_empty()));
            self.held_over = true;
        }
        if let Some(p) = self.box_panel.as_mut() {
            p.set_contents(&e.text, self.tile_red);
        }
    }

    /// Opens a box (`UIVirtualKeyboard`); renaming starts from the name there is.
    fn open_entry(&mut self, target: EntryTarget, title: String, max_units: usize) {
        let text = match &target {
            EntryTarget::Rename { world: true, id } => self.lists.worlds.iter().find(|w| w.id == *id).map(|w| w.name.clone()),
            EntryTarget::Rename { world: false, id } => self.lists.players.iter().find(|p| p.id == *id).map(|p| p.name.clone()),
            _ => None,
        };
        self.entry = Some(TextEntry { text: text.unwrap_or_default(), ..TextEntry::new(target, title, max_units) });
    }

    /// The `RandomWorldName_*` lists of `UIWorldCreation.AssignRandomWorldName`, in table order (`Language.SelectRandom` draws
    /// `Next(count)` over the filtered entries, the same as indexing this list). The composition ignores the conditions
    /// (`checkConditions: false`); the others and the constant need them met (`Lang.CreateDialogFilter`, `ConditionsMet`).
    fn load_random_names(&mut self, loc: &Localization) {
        if self.random_names_loaded {
            return;
        }
        self.random_names_loaded = true;
        let no_globals = |_: &str| None::<trs_lang::Arg>;
        let collect = |prefix: &str, check: bool| -> Vec<String> {
            loc.manager
                .entries()
                .iter()
                .filter(|t| t.key().starts_with(prefix) && (!check || t.conditions_met_with(&no_globals)))
                .map(|t| t.unformatted().to_string())
                .collect()
        };
        self.random_names = RandomWorldNames {
            compositions: collect("RandomWorldName_Composition.", false),
            adjectives: collect("RandomWorldName_Adjective.", true),
            locations: collect("RandomWorldName_Location.", true),
            nouns: collect("RandomWorldName_Noun.", true),
            the_constant: loc.manager.get_text_value("SpecialWorldName.TheConstant").unwrap_or_default(),
        };
    }

    /// The text of a key the screens read (empty while the manager has not supplied it).
    fn key(&self, k: &str) -> String {
        self.text.keys.get(k).cloned().unwrap_or_default()
    }

    /// `Lang.menu[n]` (the legacy `menu` table, `LegacyMenu.n`).
    fn key_menu(&self, n: usize) -> String {
        self.text.menu.get(&n).cloned().unwrap_or_default()
    }

    /// The `Lang.menu` table from the loaded English tables (`LegacyMenu.n`). A missing table leaves the text empty and the
    /// frame names every row it misses.
    fn load_menu_table(&mut self, loc: &Localization) {
        if let Some(gen) = loc.legacy_values("gen") {
            if let Some(prefix) = gen.get(57) {
                self.new_world_prefix = prefix.clone();
            }
            if let Some(t) = gen.get(51) {
                self.load_text = t.clone();
            }
            if let Some(t) = gen.get(49) {
                self.save_text = t.clone();
            }
        }
        if !self.text.menu.is_empty() {
            return;
        }
        if let Some(table) = loc.legacy_values("menu") {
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
            // `Lang.inter[n]` and `Lang.misc[n]` are the legacy tables' rows.
            let row = |head: &str, table: &str| key.strip_prefix(head).and_then(|k| k.strip_suffix(']')).map(|n| format!("{table}.{n}"));
            let name = row("Lang.inter[", "LegacyInterface").or_else(|| row("Lang.misc[", "LegacyMisc")).unwrap_or_else(|| key.clone());
            match loc.manager.get_text_value(&name) {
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
        let world_list: Vec<WorldListEntry> = self.lists.worlds.iter().map(|w| WorldListEntry { name: w.name.clone(), game_mode: w.game_mode }).collect();
        let selected_player_name = self.lists.players.get(self.state.selected_player).map(|p| p.name.clone()).unwrap_or_default();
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
        let mut g = trs_ui::menu_modes_g::GInput::default();
        let s = &self.settings;
        g.display.is_full_screen = facts.full_screen;
        g.display.modes = facts.display_modes.clone();
        g.display.preferred_back_buffer = (facts.window[0], facts.window[1]);
        (g.mouse_colour, g.mouse_border_colour) = (s.mouse_colour, s.mouse_border_colour);
        g.smart_cursor = crate::options_client::smart_cursor(s);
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
            already_grabbing_sun_or_moon: facts.grabbing_sun_or_moon,
            star_game: false,
            menu_chat: false,
            slime_rain: false,
            net_mode: 0,
            is_host_and_play: false,
            local_server_running: false,
            local_server_exited: false,
            loaded_everything: true,
            back_button_in_use: self.back,
            back_button_lock: false,
            block_fancy_ui_while_loading: false,
            status_text_from_host: self.opening.clone().or_else(|| self.net.status.clone()),
            server_password: self.net.password.clone(),
            password_text: self.net.now(self.state.menu_mode, &[mode::PASSWORD_REQUEST, mode::PASSWORD_HOST]),
            input_text_enter: self.net.enter,
            hide_password: false,
            world_backup_exists: facts.world_backup_exists,
            client_loop_running: false,
            selected_player_name,
            logo_size: [logo[0], logo[1]],
            settings: self.settings.clone(),
            world_list,
            player_list_count: self.lists.players.len(),
            settings_unlock_world_evil: facts.settings_unlock_world_evil,
            cave_parallax: self.settings.cave_parallax,
            g,
            h: trs_ui::menu_modes_h::HInput {
                ip: self.net.ip.clone(),
                ip_typed: self.net.now(self.state.menu_mode, &[mode::JOIN_IP]),
                port: self.net.port.clone(),
                port_typed: self.net.now(self.state.menu_mode, &[mode::JOIN_PORT]),
                recent: self.net.recent.clone(),
                rejection: None,
            },
            text: self.text.clone(),
            tail: TailInput {
                mouse,
                mouse_text_color: 0,
                textures: TailTextures {
                    hue: tex_size("Images/Hue"),
                    color_bar: tex_size("Images/ColorBar"),
                    color_slider: tex_size("Images/ColorSlider"),
                },
                music_volume: self.volumes.music,
                sound_volume: self.volumes.sound,
                ambient_volume: self.volumes.ambient,
                bg_scroll: self.settings.bg_scroll,
                global_time_hourly: 0.0,
            },
            version_text: version,
            version_size,
        }
    }

    /// [`Self::tick`] for a frame that is shown. The frame in which the page changes has no rows (`DrawMenu`, `num3 = 0`), so the very first
    /// one is the menu without its rows. The original has it under the black of the splash (`covered`); without that it is not shown.
    pub fn tick_shown(&mut self, covered: bool, loc: Option<&Localization>, assets: &Assets, fonts: Option<&TextFonts>, screen: [i32; 2], facts: &MenuFacts, mouse: TailMouse, lists: Option<&HostMenuLists>) -> MenuFrame {
        let frame = self.tick(loc, assets, fonts, screen, facts, mouse, lists);
        if self.frames > 1 || covered {
            return frame;
        }
        self.tick(loc, assets, fonts, screen, facts, mouse, lists)
    }

    /// One frame of the menu. `fonts` is the text fonts once the UI bridge has them (the item rows and the version line are
    /// measured with them; before that the fixture measure is used). `lists` is the host's list of this tick (`None` when no
    /// host is linked: the lists stay as they were). Runs the open screen's input, the frame, and the events.
    pub fn tick(&mut self, loc: Option<&Localization>, assets: &Assets, fonts: Option<&TextFonts>, screen: [i32; 2], facts: &MenuFacts, mouse: TailMouse, lists: Option<&HostMenuLists>) -> MenuFrame {
        self.leave_mod_settings();
        self.box_screen = screen;
        self.tile_red = facts.tile_color_r;
        self.held_over &= mouse.left;
        let mouse = TailMouse { left: mouse.left && !self.held_over, ..mouse };
        self.frames += 1;
        self.last_mouse = mouse;
        self.frame_time = FrameTime { total_ms: self.frame_time.total_ms + MENU_TICK_MS, elapsed_ms: MENU_TICK_MS };
        self.pulse.update();
        if let Some(l) = lists {
            self.lists = l.clone();
            // What was just deleted is gone at once, also while the host still names it.
            let lists = &mut self.lists;
            self.erased.retain(|id| lists.players.iter().any(|p| p.id == *id) || lists.worlds.iter().any(|w| w.id == *id));
            lists.players.retain(|p| !self.erased.contains(&p.id));
            lists.worlds.retain(|w| !self.erased.contains(&w.id));
            for p in &self.made_characters {
                if !self.lists.players.iter().any(|x| x.file_name == p.file_name) {
                    self.lists.players.push(p.clone());
                }
            }
            for w in &self.made {
                if !self.lists.worlds.iter().any(|x| x.file_name == w.file_name) {
                    self.lists.worlds.push(w.clone());
                }
            }
        }
        if lists.is_some() && loc.is_some() && self.frames > 2 {
            self.step_start_with();
        }
        self.step_new_character();
        self.step_mods(lists.is_some());
        if self.opening.is_some() {
            // Loading the mods has a page of its own, with a bar.
            self.state.menu_mode = if self.loads_mods() { mode::MENU_UI_STATE } else { mode::CONNECT };
        }
        // `InnerClientLoop`: the connecting screen, which can be left.
        if self.net.status.is_some() && self.state.menu_mode == mode::CONNECT {
            self.state.menu_mode = mode::CONNECTING;
        }
        self.step_new_world(loc, assets, screen, mouse);
        if let Some(loc) = loc {
            self.load_menu_table(loc);
            self.load_random_names(loc);
            let mut missing = std::mem::take(&mut self.pending_keys);
            missing.extend(SCREEN_KEYS.iter().map(|k| k.to_string()));
            missing.extend(controls_client::TEXT_KEYS.iter().map(|k| k.to_string()));
            missing.extend(seed_options::SEED_OPTIONS.iter().flat_map(|o| [format!("UI.{}", o.key), format!("UI.{}_Title", o.key)]));
            self.resolve_keys(loc, &missing);
        }
        let page_before = self.state.menu_mode;
        // The open screen reads this frame's mouse before the chain (vanilla's UIState update runs before the draw).
        // The page that asks for a name is the state while it is open: the others wait.
        let naming = self.entry.is_some();
        if naming {
            self.update_naming(assets, mouse);
        }
        // So do they while a page of the Mods menu is open.
        let naming = naming || self.mods.is_open();
        self.update_mods_page(mouse);
        let mut outs = Vec::new();
        if let Some(s) = self.char_select.as_mut().filter(|_| !naming) {
            outs = s.update(&frame_input(mouse, self.frame_time));
            self.sounds.append(&mut s.ui.tree.sounds);
        }
        for o in outs {
            self.apply_select_out(o);
        }
        let caller_clipboard = self.clipboard.clone();
        let creation_outs = match self.creation.as_mut().filter(|_| !naming) {
            Some(c) => {
                let outs = c.update(&frame_input(mouse, self.frame_time), &mut CreationCaller { clipboard: &caller_clipboard, rng: &mut self.creation_rng });
                self.sounds.append(&mut c.ui.tree.sounds);
                outs
            }
            None => Vec::new(),
        };
        for o in creation_outs {
            self.apply_creation_out(o);
        }
        let world_outs = match self.world_select.as_mut().filter(|_| !naming) {
            Some(w) => {
                let outs = w.update(&frame_input(mouse, self.frame_time), &mut self.rng);
                self.sounds.append(&mut w.ui.tree.sounds);
                outs
            }
            None => Vec::new(),
        };
        for o in world_outs {
            self.apply_world_select_out(o);
        }
        let names = self.random_names.clone();
        let mut seeds = TableSeedHost { enabled: &self.secret_enabled };
        // While the advanced seed screen is the menu's state, the creation screen does not update (vanilla `Main.MenuUI`).
        let world_creation_outs = match self.world_creation.as_mut() {
            Some(c) if self.advanced.is_none() && !naming => {
                let outs = c.update(&frame_input(mouse, self.frame_time), &mut WorldCreationCaller { rng: &mut self.creation_rng, names: &names, seeds: &mut seeds });
                self.sounds.append(&mut c.ui.tree.sounds);
                outs
            }
            _ => Vec::new(),
        };
        for o in world_creation_outs {
            self.apply_world_creation_out(o);
        }
        if std::mem::take(&mut self.want_advanced) && self.world_creation.is_some() && self.advanced.is_none() {
            self.open_advanced(assets, screen);
        }
        if self.advanced.is_some() && !naming {
            for o in self.update_advanced(mouse, fonts) {
                match o {
                    AdvancedOut::Creation(w) => self.apply_world_creation_out(w),
                    // The secret seeds list is not routed yet (owed: `UIWorldCreationAdvancedSecretSeedsList`).
                    AdvancedOut::OpenSecretSeedsList => self.note("secret seeds list (not routed yet: owed)"),
                    // `Main.MenuUI.SetState(_creationState)`: the creation screen is the state again.
                    AdvancedOut::GoBack => self.advanced = None,
                }
            }
        }
        // The achievements page (10a.9d): its `Back` is `Main.menuMode = 0` (its `IngameFancyUI.Close()` plays sound 11 itself).
        for o in self.achievements.update([mouse.x as f32, mouse.y as f32], mouse.left) {
            if o == AchievementsOut::Back {
                self.state.menu_mode = mode::MAIN;
            }
        }
        // The Controls screen of the title (10a.9 item 4): its Back sets `Main.menuMode = 1127` (`GoBackClick`, UIManageControls.cs
        // 949-952). While it is open the title's chain gets no click: the screen is over the page.
        let mut mouse = mouse;
        if self.controls.is_open() {
            // Its sounds of the last draw, and of this update unless it closes.
            let end = self.controls.update_at([mouse.x as f32, mouse.y as f32], mouse.left, false);
            self.keyboard_only();
            if let Some(s) = self.controls.screen.as_mut() {
                self.sounds.append(&mut s.ui.tree.sounds);
            }
            if matches!(end, ControlsEffect::Closed) {
                self.controls_closed(mode::SETTINGS_CONTROLS);
            }
            mouse.left = false;
        }
        // After the screens: an Escape that ends a page must not end the one that comes after it too.
        self.back = std::mem::take(&mut self.escape) && !self.screen_back();
        // A page over the lists: the chain's page is not under it.
        self.back &= !naming;
        self.credits.tick(self.state.menu_mode == mode::CREDITS);
        let input = self.input(screen, facts, mouse, assets, fonts);
        (self.net.typed, self.net.enter) = (None, false);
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
        self.tips_shown = frame.draws.contains(&MenuDraw::Hook(MenuHook::GameTipsDraw));
        if frame.events.contains(&MenuEvent::GameTipsClear) {
            self.tips.iter_mut().for_each(Tips::clear);
        }
        if self.tips_shown && loc.is_some() {
            self.tips.get_or_insert_with(|| Tips::new(loc)).update(self.frame_time.total_ms / 1000.0, loc, &mut self.rng);
        }
        // The page of the name takes the creation's place, and its tips' too.
        let over = trs_ui::creation_draw::tips_offset(screen[1]).filter(|_| self.creation.is_some() && !naming);
        match (over, loc) {
            (Some(y), Some(_)) => {
                let t = self.creation_tips.get_or_insert_with(|| Tips::of_creation(loc));
                t.set_offset(y);
                t.update(self.frame_time.total_ms / 1000.0, loc, &mut self.rng);
            }
            _ if self.creation.is_none() => self.creation_tips = None,
            _ => {}
        }
        if let (true, Some(loc)) = (std::mem::take(&mut self.want_credits), loc) {
            self.credits.start(&|name| {
                let start = format!("CreditsRollCategory_{name}.");
                loc.manager.find_all(&|k, _| k.starts_with(&start)).iter().filter_map(|k| loc.manager.get_text_value(k).ok()).collect()
            });
        }
        self.fx.extend(self.achievements.take_fx());
        self.leave_mods_at_title(page_before);
        if fonts.is_some() {
            self.build_mods_page(assets, screen, 1.0);
        }
        if let (Some(name), Some(_)) = (self.want_screen, fonts) {
            self.want_screen = None;
            self.close_lists_for(name);
            match name {
                "character_select" => self.open_char_select(assets, screen),
                "character_creation" => self.open_creation(assets, screen),
                "world_select" => self.open_world_select(assets, screen),
                "world_creation" => self.open_world_creation(assets, screen),
                "achievements" => self.open_achievements(assets, screen),
                "manage_controls" => self.open_controls(assets, screen, false),
                "mods_controls" => {
                    if self.mods_ready("mods_controls") {
                        self.open_controls(assets, screen, true)
                    }
                }
                "mods_play" => self.play_with_mods(false),
                "mods_multiplayer" => self.play_with_mods(true),
                "mods_settings" => self.mods_settings(),
                "quality_of_life" => self.quality_page(),
                "mods_manage" => self.manage_mods(),
                _ => {}
            }
        }
        frame
    }

    /// `Main.MenuUI` has one state: a screen of characters or worlds takes the place of the one before it. One left open under it would go on
    /// reading the mouse, and a click on a world would choose the character behind it again.
    fn close_lists_for(&mut self, name: &str) {
        if matches!(name, "character_select" | "character_creation" | "world_select" | "world_creation") {
            self.char_select = None;
            self.creation = None;
            self.world_select = None;
            self.world_creation = None;
        }
    }

    /// Escape on an open screen: `UILinksInitializer.FancyExit` with the screen's `BackButtonCommand`. False when none is open.
    fn screen_back(&mut self) -> bool {
        let mut sound = true;
        if self.making.is_some() {
            return true;
        } else if self.mods.is_open() {
            if !self.no_key() && !self.no_search() {
                self.close_mods_page();
            }
            return true;
        } else if self.controls.is_open() && (self.controls.no_mod_key() || self.controls.no_search()) {
            return true;
        } else if self.controls.is_open() {
            self.controls.close();
            self.controls_closed(mode::SETTINGS);
        } else if self.achievements.is_open() {
            // Its close has the sound.
            self.achievements.escape_close();
            (self.state.menu_mode, sound) = (mode::MAIN, false);
        } else if let (Some(a), Some(c)) = (self.advanced.as_mut(), self.world_creation.as_mut()) {
            sound = false;
            for o in a.handle_back_button(c) {
                match o {
                    AdvancedOut::Creation(w) => self.apply_world_creation_out(w),
                    AdvancedOut::GoBack => self.advanced = None,
                    AdvancedOut::OpenSecretSeedsList => {}
                }
            }
        } else if self.world_creation.is_some() {
            self.apply_world_creation_out(WorldCreationOut::OpenWorldSelect);
        } else if self.world_select.is_some() {
            let to = if self.state.menu_multiplayer { mode::MULTIPLAYER_HUB } else { mode::CHARACTER_SELECT };
            self.apply_world_select_out(WorldSelectOut::Back { menu_mode: to });
        } else if let Some(c) = self.creation.as_mut() {
            sound = false;
            for o in c.handle_back_button_usage() {
                self.apply_creation_out(o);
            }
        } else if self.char_select.is_some() {
            self.apply_select_out(CharSelectOut::Back);
        } else {
            return false;
        }
        if sound {
            self.fx.push(crate::sound_effects::FxSound::Legacy(crate::audio_adapt::ui_sound(11)));
        }
        true
    }

    /// The character select screen: vanilla's `UICharacterSelect` built with the host's list (`LoadPlayers` is answered by the
    /// list the host sent, before the screen opens: `set_players` then `open`).
    fn open_char_select(&mut self, assets: &Assets, screen: [i32; 2]) {
        let modded = if self.mods.modded { " (Modded)" } else { "" };
        let input = CharSelectInput {
            screen: [screen[0] as f32, screen[1] as f32],
            ui_scale: 1.0,
            texts: CharSelectTexts { select_player: self.key("UI.SelectPlayer") + modded, back: self.key("UI.Back"), new: self.key("UI.New") },
            item_texts: ItemTexts {
                play: self.key("UI.Play"),
                favorite: self.key("UI.Favorite"),
                unfavorite: self.key("UI.Unfavorite"),
                rename: self.key("UI.Rename"),
                delete: self.key("UI.Delete"),
                cannot_delete_favorited: self.key("UI.CannotDeleteFavorited"),
                softcore: self.key("UI.Softcore"),
                mediumcore: self.key("UI.Mediumcore"),
                hardcore: self.key("UI.Hardcore"),
                creative: self.key("UI.Creative"),
                life_max_suffix: self.key("GameUI.PlayerLifeMax"),
                mana_max_suffix: self.key("GameUI.PlayerManaMax"),
            },
            // `Main.mcColor` (1, 0.6, 0), `Main.hcColor` (1, 0.15, 0.1), white for creative (Main.cs 978-980).
            colors: DifficultyColors { medium: [255, 153, 0, 255], hard: [255, 38, 25, 255], creative: CREATIVE_COLOUR },
            // The Russian culture's wider difficulty panel is not read yet (the culture is English here).
            wide_difficulty: false,
            players: Vec::new(),
            assets: assets.clone(),
        };
        let mut s = CharSelectScreen::new(input);
        if self.mods.modded {
            s.add_button("Copy a character from the game without mods");
        }
        s.set_players(self.lists.players.clone());
        let _ = s.open(&frame_input(self.last_mouse, self.frame_time));
        self.char_select = Some(s);
    }

    /// The creation screen: vanilla's `UICharacterCreation` for a new player (`Main.PendingPlayer`). The texts are the
    /// resolved keys (the literal keys, and the legacy `LegacyMenu.n` table); the collectors' edition is off (owed: the host's flag).
    fn creation_texts(&self) -> std::collections::HashMap<String, String> {
        let mut texts = std::collections::HashMap::new();
        for (k, v) in &self.text.keys {
            texts.insert(k.clone(), v.clone());
        }
        for (n, v) in &self.text.menu {
            texts.insert(format!("LegacyMenu.{n}"), v.clone());
        }
        texts
    }

    fn open_creation(&mut self, assets: &Assets, screen: [i32; 2]) {
        let texts = self.creation_texts();
        let input = CreationInput {
            screen: [screen[0] as f32, screen[1] as f32],
            ui_scale: 1.0,
            texts: CreationTexts(texts),
            colors: DifficultyColors { medium: [255, 153, 0, 255], hard: [255, 38, 25, 255], creative: CREATIVE_COLOUR },
            hairstyles: creation_hairstyles(),
            // `Main.runningCollectorsEdition` (UICharacterCreation 1758): the registry key or the Steam DLC (`CheckBunny`). This
            // port has neither (no Steam), so it is false; the host would report it if that ever changed.
            collectors_edition: false,
            assets: assets.clone(),
        };
        let mut c = CharCreationScreen::new(input, PendingCharacter::default());
        c.open(&frame_input(self.last_mouse, self.frame_time));
        self.char_select = None;
        self.creation = Some(c);
    }

    /// The outs of the creation screen. Back returns to the character select (vanilla `OpenCharacterSelectUI`); Create writes
    /// the character (the `.plr` write is owed) and returns to the character list (`menuMode = 1`).
    fn apply_creation_out(&mut self, o: CreationOut) {
        // Create was pressed: nothing on the screen counts any more.
        if self.new_character.is_some() {
            return;
        }
        match o {
            CreationOut::Back => {
                self.creation = None;
                self.want_screen = Some("character_select");
            }
            // The discard warning (mode 40): the screen waits; the chain runs the warning.
            CreationOut::BackConfirm => {
                self.creation_kept = self.creation.take();
                self.state.pending.name = self.creation_kept.as_ref().map(|c| c.player.name.clone()).unwrap_or_default();
                self.state.menu_mode = mode::CHARACTER_DISCARD;
            }
            // The name box (decision 127): `Lang.menu[45]` is its label, the limit is `MAX_NAME_LENGTH` (20).
            CreationOut::EditName { and_create } => {
                let title = self.key_menu(45);
                self.open_entry(EntryTarget::CharacterName { and_create }, title, CHARACTER_NAME_MAX);
            }
            CreationOut::Appearance { player, .. } => self.record.appearance = Some(player),
            CreationOut::CopyToClipboard(t) => self.clipboard_write = Some(t),
            // `PlayVoicePreview` plays once per frame (`_playedVoicePreviewThisFrame`): the hurt sound of the voice facts.
            CreationOut::VoicePreview { voice_variant, voice_pitch_offset, male } => {
                if self.voice_preview_frame != Some(self.frames) {
                    self.voice_preview_frame = Some(self.frames);
                    crate::sound_effects::voice_preview_sounds(voice_variant, voice_pitch_offset, male, &mut self.fx);
                }
            }
            CreationOut::Create { player, kit } => {
                match self.worlds_folder.as_ref().and_then(|w| w.parent()) {
                    Some(folder) => self.new_character = Some(crate::new_character::Writing::start(folder, &player, &kit, self.figure_game.as_ref())),
                    None => {
                        self.note("a new character needs a host with -savedirectory");
                        self.character_made();
                    }
                }
                self.record.created = Some((player, kit));
            }
        }
    }

    fn character_made(&mut self) {
        self.creation = None;
        self.state.menu_mode = mode::CHARACTER_SELECT;
    }

    /// Both picked as by the clicks on their Play buttons. One that is not there leaves the menu as it is.
    fn step_start_with(&mut self) {
        let Some([who, place]) = self.start_with.take() else { return };
        let is = |id: &str, name: &str| std::path::Path::new(id).file_name().is_some_and(|f| f == name);
        let character = self.lists.players.iter().find(|p| is(&p.id, &who)).map(|p| p.id.clone());
        let world = self.lists.worlds.iter().find(|w| is(&w.id, &place)).map(|w| w.id.clone());
        let (Some(character), Some(world)) = (character, world) else {
            eprintln!("[client] TRS_PLAY: {who} or {place} is not among the saves");
            return;
        };
        self.apply_select_out(CharSelectOut::Play { id: character });
        self.apply_world_item(WorldItemOut::Play { id: world, menu_mode: 10, play_world: true });
    }

    /// At each tick: when the new character's file is there, the list is shown with it.
    fn step_new_character(&mut self) {
        let Some(w) = self.new_character.take_if(|w| w.is_done()) else { return };
        match w.result() {
            Ok(row) => {
                self.lists.players.push(row.clone());
                self.made_characters.push(row);
            }
            Err(why) => {
                eprintln!("[client] no new character: {why}");
                self.note("the character was not saved (see the log)");
            }
        }
        self.character_made();
    }

    /// The world select screen (`UIWorldSelect`, mode 6). The list is the host's saved worlds; the texts and the item colours
    /// are vanilla's (`Main.mcColor`, `Main.hcColor`, `Main.creativeModeColor` = HotPink lerped 10% to white, rounded down;
    /// the legendary colour is `Main.legendaryModeColor`, LimeGreen).
    fn open_world_select(&mut self, assets: &Assets, screen: [i32; 2]) {
        let player_creative = self.lists.players.get(self.state.selected_player).map(|p| p.difficulty == 3).unwrap_or(false);
        let modded = if self.mods.modded { " (Modded)" } else { "" };
        let input = WorldSelectInput {
            screen: [screen[0] as f32, screen[1] as f32],
            ui_scale: 1.0,
            texts: WorldSelectTexts {
                select_world: self.key("UI.SelectWorld") + modded,
                back: self.key("UI.Back"),
                new: self.key("UI.New"),
                new_world_name: self.new_world_prefix.clone(),
            },
            item_ctx: WorldItemContext {
                texts: WorldItemTexts {
                    play: self.key("UI.Play"),
                    favorite: self.key("UI.Favorite"),
                    unfavorite: self.key("UI.Unfavorite"),
                    rename: self.key("UI.Rename"),
                    delete: self.key("UI.Delete"),
                    cannot_delete_favorited: self.key("UI.CannotDeleteFavorited"),
                    copy_seed: self.key("UI.CopySeed"),
                    seed_copied: self.key("UI.SeedCopied"),
                    newly_generated: self.key("UI.WorldNewlyGenerated"),
                    has_been_played: self.key("UI.WorldHasBeenPlayed"),
                    normal: self.key("UI.Normal"),
                    expert: self.key("UI.Expert"),
                    master: self.key("UI.Master"),
                    legendary: self.key("UI.Legendary"),
                    creative: self.key("UI.Creative"),
                    size_format: self.key("UI.WorldSizeFormat"),
                    created_format: self.key("UI.WorldCreatedFormat"),
                    invalid_game_mode: self.key("UI.WorldCannotBeLoadedBecauseItHasAnInvalidGameMode"),
                    player_creative_world_not: self.key("UI.PlayerIsCreativeAndWorldIsNotCreative"),
                    player_not_creative_world_is: self.key("UI.PlayerIsNotCreativeAndWorldIsCreative"),
                },
                colors: WorldColors { expert: [255, 153, 0, 255], master: [255, 38, 25, 255], creative: CREATIVE_COLOUR, legendary: LEGENDARY_COLOUR },
                english: true,
                active_player_creative: player_creative,
                menu_multiplayer: self.state.menu_multiplayer,
            },
            worlds: self.lists.worlds.clone(),
            newly_generated: self.newly_generated.clone(),
            assets: assets.clone(),
        };
        let mut w = WorldSelectScreen::new(input);
        if self.mods.modded {
            w.add_button("Copy a world from the game without mods");
        }
        let outs = w.open(&frame_input(self.last_mouse, self.frame_time));
        self.world_select = Some(w);
        for o in outs {
            self.apply_world_select_out(o);
        }
    }

    /// The Controls screen on the title: the client's profile (memory only, `controls_client`) and the menu's texts.
    /// `modded`: those of games with mods, from the Mods menu; the keys of the mods are only there.
    fn open_controls(&mut self, assets: &Assets, screen: [i32; 2], modded: bool) {
        let mut texts = controls_client::texts(&|i: usize| self.key_menu(i), &|k: &str| self.key(k));
        self.mods.controls = modded;
        self.controls.use_side(modded);
        let modded = modded || self.plays_with_mods();
        if modded {
            controls_client::name_modded(&mut texts);
        }
        self.controls.mod_keys = self.mod_keys(true);
        self.keyboard_only();
        self.controls.open(assets, [screen[0] as f32, screen[1] as f32], 1.0, texts, true);
    }

    /// It is saved, and the page it was opened from is there again (`to` for the settings).
    fn controls_closed(&mut self, to: i32) {
        self.save_settings_requested = true;
        self.state.menu_mode = if std::mem::take(&mut self.mods.controls) { mode::MODS } else { to };
    }

    /// The achievements page (`UIAchievementsMenu` on `Main.MenuUI`, `OnActivate` with the title's top 220), with the host's list.
    fn open_achievements(&mut self, assets: &Assets, screen: [i32; 2]) {
        let texts = achievements_client::texts(&|k: &str| self.key(k));
        self.achievements.open_title(screen, 1.0, assets, texts, self.achievements_list.clone());
    }

    /// `OpenAdvancedSeedMenu`: builds the advanced screen over the creation screen (the option list from the generated vanilla
    /// table, the enabled options and the secret seed count from the client). The creation screen is taken out for the
    /// constructor (it takes it as an argument) and put back.
    fn open_advanced(&mut self, assets: &Assets, screen: [i32; 2]) {
        let Some(mut creation) = self.world_creation.take() else { return };
        let texts = self.creation_texts();
        let options = {
            let lookup = |k: &str| self.key(k);
            seed_options::option_list(&lookup)
        };
        let input = AdvancedInput {
            screen: [screen[0] as f32, screen[1] as f32],
            ui_scale: 1.0,
            texts: CreationTexts(texts),
            options,
            allow_scrolling: false,
            assets: assets.clone(),
        };
        let mut host = AdvancedHostView { options_on: &self.seed_options_on, secret_count: self.secret_enabled.len() };
        let mut adv = AdvancedScreen::new(input, &mut creation, &mut host);
        adv.open(&frame_input(self.last_mouse, self.frame_time));
        self.world_creation = Some(creation);
        self.advanced = Some(adv);
    }

    /// One update of the advanced screen (its clicks, its hover and its contents). `measure` is the mouse text font's width; the
    /// line spacing is 0 until the joined secret seed string is measured (owed, see the status).
    fn update_advanced(&mut self, mouse: TailMouse, fonts: Option<&TextFonts>) -> Vec<AdvancedOut> {
        let (Some(adv), Some(creation)) = (self.advanced.as_mut(), self.world_creation.as_mut()) else { return Vec::new() };
        let mut host = AdvancedHostView { options_on: &self.seed_options_on, secret_count: self.secret_enabled.len() };
        let measure = |t: &str| fonts.map_or(0.0, |f| measure_mouse_text(f, t)[0]);
        let mut caller = AdvancedCaller { creation, rng: &mut self.creation_rng, host: &mut host, measure: &measure, line_spacing: 0.0 };
        let outs = adv.update(&frame_input(mouse, self.frame_time), &mut caller);
        self.sounds.append(&mut adv.ui.tree.sounds);
        outs
    }

    /// Plan 74, 15-9b: the Create button starts the generation, its screen runs, and its end goes back to the world list (`worldGenCallback`:
    /// `menuMode = 6`), where the new world stands first.
    fn step_new_world(&mut self, loc: Option<&Localization>, assets: &Assets, screen: [i32; 2], mouse: TailMouse) {
        let input = frame_input(mouse, self.frame_time);
        if let Some(record) = self.want_make.take() {
            match self.worlds_folder.clone() {
                Some(folder) => {
                    let new = crate::new_world::order(&record, &self.seed_options, &self.secret_enabled, &Moment::now(), loc);
                    self.making = Some(Making::start(new, folder, &self.seed_options, screen, assets, loc, &input));
                    self.state.menu_mode = mode::MENU_UI_STATE;
                }
                None => {
                    self.note("a new world needs a host with -savedirectory");
                    self.state.menu_mode = mode::MULTIPLAYER;
                }
            }
        }
        let Some(m) = self.making.as_mut() else { return };
        let Some(end) = m.update(screen, self.escape, loc, &input, &mut self.rng, &mut self.sounds) else { return };
        self.making = None;
        self.state.menu_mode = mode::MULTIPLAYER;
        match end {
            Made::World(w) => {
                self.newly_generated = Some(w.id.clone());
                self.lists.worlds.push((*w).clone());
                self.made.push(*w);
            }
            Made::Stopped => {}
            Made::Failed(why) => {
                eprintln!("[client] no new world: {why}");
                self.note("the world generation failed (see the log)");
            }
        }
    }

    /// The character the player picked, for a host that is started again.
    pub fn selected_character(&self) -> Option<String> {
        self.lists.players.get(self.state.selected_player).map(|p| p.id.clone())
    }

    /// The picked world of a Play: the menu waits in mode 10 until the caller has opened it. It is opened from its file every time, as in
    /// vanilla (the world the host has open behind the menu is nobody's game).
    pub fn wait_for_world(&mut self) -> Option<String> {
        let id = self.world_record.selected_world.clone().filter(|_| self.outcome == Some(MenuOutcome::Play))?;
        self.outcome = None;
        // `Lang.gen[51]`; vanilla also shows how much is loaded.
        self.opening = Some(self.load_text.clone());
        Some(id)
    }

    /// The host has the picked world open, or could not open it.
    pub fn world_opened(&mut self, ok: bool) {
        self.opening = None;
        if ok {
            self.played_with_mods();
            self.newly_generated = None;
            self.outcome = Some(MenuOutcome::Play);
        } else {
            self.world_select = None;
            self.state.menu_mode = mode::MULTIPLAYER;
        }
    }

    /// Joining has ended without a world, or a game with others is over: the password page, or the reason (`menuMode` 15).
    pub fn connection_ended(&mut self, end: JoinEnd) {
        // A page opened from outside the menu's own frame: the sizes its rows get at a change of page.
        self.state.tail.item_scale.fill(0.8);
        self.net.status = None;
        self.opening = None;
        match end {
            JoinEnd::Password => self.state.menu_mode = mode::PASSWORD_REQUEST,
            JoinEnd::Because(why) => {
                self.state.menu_mode = mode::CONNECTION_LOST;
                self.state.status_text = why;
            }
        }
    }

    /// The world creation screen (`UIWorldCreation`, from the world select's New button), with a random name (`SetDefaultOptions`); without the
    /// lists of names it is `Lang.gen[57] + " " + (WorldList.Count + 1)`.
    fn open_world_creation(&mut self, assets: &Assets, screen: [i32; 2]) {
        let player_creative = self.lists.players.get(self.state.selected_player).map(|p| p.difficulty == 3).unwrap_or(false);
        let input = WorldCreationInput {
            screen: [screen[0] as f32, screen[1] as f32],
            ui_scale: 1.0,
            texts: CreationTexts(self.creation_texts()),
            colors: DifficultyColors { medium: [255, 153, 0, 255], hard: [255, 38, 25, 255], creative: CREATIVE_COLOUR },
            active_player_creative: player_creative,
            game_mode: 0,
            initial_name: self.random_names.pick(&mut self.creation_rng).unwrap_or_else(|| self.pending_world_name.clone()),
            assets: assets.clone(),
        };
        let mut c = WorldCreationScreen::new(input);
        let outs = c.open(&frame_input(self.last_mouse, self.frame_time));
        self.world_select = None;
        self.world_creation = Some(c);
        for o in outs {
            self.apply_world_creation_out(o);
        }
    }

    /// The outs of the world select, as vanilla's handlers write them. Back sets the menu mode (12 multiplayer, else 1); New
    /// names the world (`Lang.gen[57]` + count) and opens the creation; Play sets the picked world and the play (single player).
    fn apply_world_select_out(&mut self, o: WorldSelectOut) {
        match o {
            WorldSelectOut::Extra => self.copy_page(true),
            WorldSelectOut::LoadWorlds => self.note("world list (the host reads it once at its start; reload owed to 10a.12)"),
            WorldSelectOut::Back { menu_mode } => {
                self.world_select = None;
                self.newly_generated = None;
                self.state.menu_mode = menu_mode;
            }
            WorldSelectOut::NewWorld { name } => {
                self.world_select = None;
                self.newly_generated = None;
                self.pending_world_name = name;
                self.want_screen = Some("world_creation");
            }
            WorldSelectOut::Item(item) => self.apply_world_item(item),
        }
    }

    /// The item actions. Play picks the world and starts it (single player; the existing play path). The favourite, rename,
    /// seed copy and delete are host writes or OS-level input, named and not done here.
    fn apply_world_item(&mut self, item: WorldItemOut) {
        if !self.other_mods(&item) {
            self.play_world(item);
        }
    }

    fn play_world(&mut self, item: WorldItemOut) {
        match item {
            WorldItemOut::Play { id, menu_mode, play_world } => {
                self.world_record.selected_world = Some(id);
                self.state.menu_mode = menu_mode;
                if play_world {
                    self.outcome = Some(MenuOutcome::Play);
                }
            }
            WorldItemOut::Reject { status_text } => {
                self.state.status_text = status_text;
                self.state.menu_mode = mode::CONNECT_STATUS;
            }
            WorldItemOut::ToggleFavorite { id, .. } => {
                self.host_actions.push(crate::profile_actions::ProfileAction::FavoriteWorld(id));
            }
            WorldItemOut::Rename { id, .. } => {
                let title = self.key_menu(48);
                self.open_entry(EntryTarget::Rename { world: true, id }, title, WORLD_NAME_MAX);
            }
            WorldItemOut::CopySeed { text } => self.clipboard_write = Some(text),
            WorldItemOut::Delete { id } => {
                // `DeleteButtonClick`: the confirmation; `MenuEvent::EraseWorld` is its yes.
                if let Some(i) = self.lists.worlds.iter().position(|w| w.id == id) {
                    self.state.selected_world = i as i32;
                    self.state.menu_mode = mode::WORLD_DELETE;
                }
            }
        }
    }

    /// The outs of the world creation. The size, mode and evil settings are kept in [`WorldRecord`]; the seed and option
    /// writes are host effects (owed); Create is the creation record (`WorldGen.CreateNewWorld` is owed; nothing is written).
    fn apply_world_creation_out(&mut self, o: WorldCreationOut) {
        match o {
            WorldCreationOut::SetWorldSize(n) => self.world_record.size = Some(n),
            WorldCreationOut::SetGameMode(m) => self.world_record.game_mode = Some(m),
            WorldCreationOut::SetEvil(v) => self.world_record.evil = Some(v),
            WorldCreationOut::OpenWorldSelect => {
                self.world_creation = None;
                self.want_screen = Some("world_select");
            }
            WorldCreationOut::CreateWorld(record) => {
                self.world_record.created = Some(record.clone());
                self.world_creation = None;
                self.advanced = None;
                self.want_make = Some(record);
            }
            WorldCreationOut::OpenNameInput { creating } => {
                let title = self.key_menu(48);
                self.open_entry(EntryTarget::WorldName { creating }, title, WORLD_NAME_MAX);
            }
            WorldCreationOut::OpenSeedInput => {
                let title = self.key("UI.EnterSeed");
                self.open_entry(EntryTarget::WorldSeed, title, SEED_BOX_NO_LIMIT);
            }
            WorldCreationOut::OpenAdvancedSeedMenu => self.want_advanced = true,
            WorldCreationOut::GoBackHere { .. } => self.note("go-back target of the creation (owed: the menu's back stack)"),
            WorldCreationOut::ToggleSeedOption(id) => {
                self.seed_options.toggle(&id);
                self.seed_options_on = self.seed_options.keys();
            }
            WorldCreationOut::ClearAllSecretSeeds => self.secret_enabled.clear(),
            WorldCreationOut::EnableSecretSeed { text, .. } => {
                if let Some((index, _)) = trs_ui::secret_seed::check_input_for_secret_seed(&text) {
                    if !self.secret_enabled.contains(&index) {
                        self.secret_enabled.push(index);
                    }
                }
            }
            WorldCreationOut::CopySeedOptions(mask) => {
                self.seed_options.copied(mask);
                self.seed_options_on = self.seed_options.keys();
            }
            WorldCreationOut::SelectSeedOption(text) => {
                self.seed_options.select(trs_ui::secret_seed::option_from_seed_text(&text));
                self.seed_options_on = self.seed_options.keys();
            }
            WorldCreationOut::ClearSeed => {
                self.seed_options.select(None);
                self.seed_options_on = self.seed_options.keys();
                self.secret_enabled.clear();
            }
            // The world file's data exists only once the world is made.
            WorldCreationOut::ResetActiveWorldFileData | WorldCreationOut::SeedSubmitted => {}
            WorldCreationOut::SecretSeedUnlockedEffect { .. } | WorldCreationOut::RefreshAdvancedSecretSeedButton { .. } => {
                self.note("the effect of a newly entered secret seed (particles, owed)")
            }
        }
    }

    /// The outs of the select screen, as vanilla's handlers write them. A write to a file (favourite, rename) is the host's:
    /// it is named and not done here.
    fn apply_select_out(&mut self, o: CharSelectOut) {
        match o {
            // `GoBackClick`: `Main.menuMode = 0` (sound 11 is the screen's, pushed to its tree).
            CharSelectOut::Back => self.state.menu_mode = self.home(),
            CharSelectOut::Extra => self.copy_page(false),
            // `Main.SelectPlayer` (single player, no pending callback): the character is the active one, `menuMode = 6`.
            CharSelectOut::Play { id } => {
                if let Some(i) = self.lists.players.iter().position(|p| p.id == id) {
                    self.state.selected_player = i;
                }
                self.last_character = Some(id.clone());
                self.host_actions.push(crate::profile_actions::ProfileAction::SelectCharacter(id));
                // To join: the address. To host, or alone: the worlds.
                self.state.menu_mode = if self.state.menu_multiplayer && !self.state.menu_server { mode::JOIN_IP } else { mode::MULTIPLAYER };
            }
            // The delete button: `selectedPlayer` is the character and `menuMode = 5` (the confirmation).
            CharSelectOut::Delete { id } => {
                if let Some(i) = self.lists.players.iter().position(|p| p.id == id) {
                    self.state.selected_player = i;
                }
                self.state.menu_mode = mode::DELETE_CHARACTER;
            }
            // `NewCharacterClick`: `Main.PendingPlayer = new Player()`, the creation screen (mode 888).
            CharSelectOut::NewCharacter => {
                self.char_select = None;
                self.want_screen = Some("character_creation");
            }
            CharSelectOut::ToggleFavorite { id, .. } => {
                self.host_actions.push(crate::profile_actions::ProfileAction::FavoriteCharacter(id));
            }
            CharSelectOut::Rename { id } => {
                let title = self.key_menu(45);
                self.open_entry(EntryTarget::Rename { world: false, id }, title, CHARACTER_NAME_MAX);
            }
            CharSelectOut::LoadPlayers => {}
        }
    }

    fn note(&mut self, text: &str) {
        if !self.unapplied.iter().any(|t| t == text) {
            self.unapplied.push(text.to_string());
        }
    }

    /// Routes the frame's events: sounds and the end of the menu are performed, the menu's screens open and close, and the
    /// host writes are listed by name.
    fn route(&mut self, frame: &MenuFrame) {
        self.route_events(&frame.events);
    }

    /// The event routing of [`MenuClient::route`], over the events alone (tests build no frame).
    fn route_events(&mut self, events: &[MenuEvent]) {
        for e in events {
            match e {
                MenuEvent::PlaySound(id) => self.sounds.push(*id),
                MenuEvent::SetMusicVolume(_) | MenuEvent::SetSoundVolume(_) | MenuEvent::SetAmbientVolume(_) => {
                    crate::audio::apply_menu_volume(&mut self.volumes, e);
                    self.volumes_changed = true;
                }
                MenuEvent::ToggleFullScreen => self.fullscreen_requested = true,
                MenuEvent::SaveSettings => self.save_settings_requested = true,
                MenuEvent::SetLanguage(n) => self.language_requested = Some(*n),
                MenuEvent::SetOption(o) => {
                    if !crate::options_client::apply_option(&mut self.settings, o) {
                        let text = format!("{o:?}: no settings field");
                        self.note(&text);
                    }
                }
                MenuEvent::SetBgScroll(v) => self.settings.bg_scroll = *v,
                MenuEvent::SetCaveParallax(v) => self.settings.cave_parallax = *v,
                MenuEvent::CycleMinimapFrame => crate::options_client::cycle_minimap_frame(&mut self.settings),
                MenuEvent::CycleResourceSet => crate::options_client::cycle_resource_set(&mut self.settings),
                MenuEvent::CycleNpcPortraitMode => crate::options_client::cycle_portrait(&mut self.settings),
                MenuEvent::CycleFrameSkipMode => crate::options_client::cycle_frame_skip(&mut self.settings),
                MenuEvent::CycleLockOnMode => self.settings.lock_on = self.settings.lock_on.next(),
                MenuEvent::NextLightMode => crate::look_settings::next_light_mode(&mut self.settings),
                MenuEvent::ToggleBossLifeText => self.settings.boss_life_text = !self.settings.boss_life_text,
                MenuEvent::ApplyDisplayMode { width, height, .. } => self.resolution_requested = Some([*width, *height]),
                MenuEvent::PlayWorld => self.outcome = Some(MenuOutcome::Play),
                MenuEvent::ErasePlayer(i) => {
                    if let Some(p) = self.lists.players.get(*i) {
                        self.made_characters.retain(|m| m.id != p.id);
                        self.erased.push(p.id.clone());
                        self.host_actions.push(crate::profile_actions::ProfileAction::DeleteCharacter(p.id.clone()));
                    }
                }
                MenuEvent::EraseWorld(i) => {
                    if let Some(w) = self.lists.worlds.get(*i) {
                        self.made.retain(|m| m.id != w.id);
                        self.erased.push(w.id.clone());
                        self.host_actions.push(crate::profile_actions::ProfileAction::DeleteWorld(w.id.clone()));
                    }
                }
                MenuEvent::ResetMainMenuSession => (self.state.menu_multiplayer, self.state.menu_server) = (false, false),
                MenuEvent::SetServerPassword(p) => self.net.password = p.clone(),
                MenuEvent::SetJoinIp(ip) => self.net.ip = ip.clone(),
                MenuEvent::SetJoinPort(p) => self.net.port = p.clone(),
                MenuEvent::StartRemoteConnection { ip, listen_port } => {
                    self.net.address = crate::online::address(ip, *listen_port);
                    self.net.password.clear();
                    self.net.order = Some(NetOrder::Join { address: self.net.address.clone(), password: String::new() });
                }
                MenuEvent::SendPasswordToServer => self.net.order = Some(NetOrder::Join { address: self.net.address.clone(), password: self.net.password.clone() }),
                MenuEvent::HostAndPlay => {
                    if let Some(world) = self.world_record.selected_world.clone() {
                        self.net.order = Some(NetOrder::Host { world, password: self.net.password.clone() });
                    }
                }
                MenuEvent::AbortNetplayConnection | MenuEvent::DisconnectNetplay => {
                    self.net.status = None;
                    self.net.order = Some(NetOrder::Cancel);
                }
                MenuEvent::EnableTextEntry | MenuEvent::GameTipsUpdate | MenuEvent::SetNetMode(_) | MenuEvent::LoadPlayers => {}
                MenuEvent::ActivateCreditsRoll => self.want_credits = true,
                MenuEvent::QuitGame => self.outcome = Some(MenuOutcome::Quit),
                MenuEvent::OpenMenuUiScreen(name) => match *name {
                    "character_select" => self.want_screen = Some("character_select"),
                    "character_backup_confirmation" => self.creation = self.creation_kept.take(),
                    "world_select" => self.want_screen = Some("world_select"),
                    "achievements" => self.want_screen = Some("achievements"),
                    "manage_controls" => self.want_screen = Some("manage_controls"),
                    "mods_play" => self.want_screen = Some("mods_play"),
                    "mods_manage" => self.want_screen = Some("mods_manage"),
                    "mods_multiplayer" => self.want_screen = Some("mods_multiplayer"),
                    "quality_of_life" => self.want_screen = Some("quality_of_life"),
                    "mods_settings" => self.want_screen = Some("mods_settings"),
                    "mods_controls" => self.want_screen = Some("mods_controls"),
                    other => {
                        let text = format!("MenuUI screen {other} (not wired yet)");
                        self.note(&text);
                    }
                },
                // `MenuUI.SetState(null)` (mode not 888): the screen closes.
                MenuEvent::MenuUiSetStateNone => {
                    self.char_select = None;
                    self.creation = None;
                    self.world_select = None;
                    self.world_creation = None;
                    self.want_screen = None;
                }
                // The chain already wrote the mode into the state; the back lock and the session resets are client-kept.
                MenuEvent::SetMenuMode(_)
                | MenuEvent::SetBackButtonLock(_)
                | MenuEvent::ClearPendingPlayerSelectCallbacks
                | MenuEvent::SetMenuServer(_)
                | MenuEvent::SetMenuMultiplayer(_)
                | MenuEvent::ClearTextInput
                | MenuEvent::ResetWorldScene
                | MenuEvent::UpdateStarsAndClouds
                | MenuEvent::SetBackground(_)
                => {}
                MenuEvent::ClearBackupConfirmation => self.creation_kept = None,
                other => {
                    let text = format!("{other:?}");
                    self.note(&text);
                }
            }
        }
    }

    /// Draws one frame: the records into the batch, and the open select screen at the menu's `MenuUI` hook.
    pub fn draw(&mut self, batch: &mut UiBatch, assets: &Assets, fonts: Option<&TextFonts>, frame: &MenuFrame, report: &mut MenuDrawReport) -> Result<(), UiError> {
        let m = self.last_mouse;
        let din = DrawInput {
            mouse: [m.x as f32, m.y as f32],
            left: m.left,
            trigger_left: m.left,
            ignore_mouse_interface: false,
            using_gamepad: false,
            text: TextInput { pulse: self.pulse.color, mouse: [m.x as f32, m.y as f32], glyph_time: 0.0 },
        };
        self.sync_box(assets);
        // The page that asks for a name takes the place of the screen that opened it. Else the topmost open screen draws: the world creation, the world select, the character creation, the character select.
        let mut over_storage: Option<AdvancedOver> = None;
        if let (Some(adv), Some(creation)) = (self.advanced.as_mut(), self.world_creation.as_mut()) {
            over_storage = Some(AdvancedOver { adv, creation });
        }
        let mut making = self.making.as_mut().map(|m| MakingScreen { making: m, rng: &mut self.rng, fonts, screen: self.box_screen });
        let mut ui: Option<(&mut dyn MenuScreen, DrawInput)> = if let Some(p) = self.box_panel.as_mut() {
            Some((p as &mut dyn MenuScreen, din))
        } else if let Some(p) = self.mods.screen() {
            Some((p as &mut dyn MenuScreen, din))
        } else if let Some(m) = making.as_mut() {
            Some((m as &mut dyn MenuScreen, din))
        } else if let Some(o) = over_storage.as_mut() {
            Some((o as &mut dyn MenuScreen, din))
        } else if let Some(c) = self.world_creation.as_mut() {
            Some((c as &mut dyn MenuScreen, din))
        } else if let Some(w) = self.world_select.as_mut() {
            Some((w as &mut dyn MenuScreen, din))
        } else if let Some(c) = self.creation.as_mut() {
            Some((c as &mut dyn MenuScreen, din))
        } else if let Some(s) = self.char_select.as_mut() {
            Some((s as &mut dyn MenuScreen, din))
        } else {
            None
        };
        // Behind the menu, in front of the hills (`SkyManager`, depth 1).
        if let Some(f) = fonts {
            let from = std::mem::take(&mut self.names_behind);
            draw_names(batch, f, &self.credits, self.box_screen[0], self.frame_time.total_ms, from..usize::MAX)?;
        }
        draw_frame(batch, assets, fonts, frame, report, &mut ui)?;
        batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(1.0)))?;
        let of_creation = self.creation_tips.as_ref().filter(|_| self.creation.is_some() && self.box_panel.is_none());
        let tips = match (self.tips.as_ref().filter(|_| self.tips_shown).or(of_creation), fonts) {
            (Some(t), Some(f)) => t.draw(self.box_screen, f, false, TipWorldMode::Plain, &mut self.rng, batch),
            _ => Ok(()),
        };
        let drawn = tips.and_then(|_| self.draw_over(batch, fonts));
        batch.end()?;
        drawn
    }

    /// The names of the credits' first `n` blocks, which lie behind the scene on stage: before that scene, and so before [`Self::draw`].
    pub fn draw_names_behind(&mut self, batch: &mut UiBatch, fonts: Option<&TextFonts>, n: usize) -> Result<(), UiError> {
        self.names_behind = n;
        fonts.map_or(Ok(()), |f| draw_names(batch, f, &self.credits, self.box_screen[0], self.frame_time.total_ms, 0..n))
    }

    /// The screens that lie over the menu.
    fn draw_over(&mut self, batch: &mut UiBatch, fonts: Option<&TextFonts>) -> Result<(), UiError> {
        let m = self.last_mouse;
        // The achievements page draws over the menu (vanilla's `MenuUI` draw, one screen at a time).
        if let (true, Some(f)) = (self.achievements.is_open(), fonts) {
            self.achievements.draw(batch, f, [m.x as f32, m.y as f32], m.left, 0)?;
        }
        // The title's Controls screen draws over the page (vanilla's fancy UI state).
        if self.controls.is_open() {
            self.controls.draw([m.x as f32, m.y as f32], m.left, batch)?;
        }
        Ok(())
    }

    /// Whether the menu is still running (no outcome yet).
    pub fn running(&self) -> bool {
        self.outcome.is_none()
    }

    /// Plan 72, 10a.9f decision 10 (2026-12-19): the in-game "Save and Quit" returns to the title menu. Vanilla
    /// `IngameOptions` (IngameOptions.cs 312-316) sets `menuMode` 10 and `gameMenu`, then `WorldGen.SaveAndQuit`; in the linked
    /// scope the world save is skipped (no file is written) and the host keeps running. The screens, the text box and the
    /// outcome go back to their start values; the host's lists and hair unlocks stay.
    pub fn return_to_title(&mut self) {
        self.state = MenuState::default();
        if self.mods.modded {
            self.state.menu_mode = mode::MODS;
        }
        self.outcome = None;
        self.char_select = None;
        self.creation = None;
        self.world_select = None;
        self.world_creation = None;
        self.want_screen = None;
        self.achievements = AchievementsClient::default();
        self.pending_keys.clear();
        self.sounds.clear();
        self.text = MenuText::default();
        self.box_panel = None;
    }

    /// `WorldGen.SaveAndQuit`: the page that waits (mode 10) until the world is written.
    pub fn saving(&mut self) {
        self.opening = Some(self.save_text.clone());
        self.tips.iter_mut().for_each(Tips::clear);
    }

    /// The end of `SaveAndQuitCallBack`: sound 10, then the title.
    pub fn saved(&mut self) {
        self.opening = None;
        self.sounds.push(10);
        self.state.menu_mode = self.home();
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
pub fn draw_frame(batch: &mut UiBatch, assets: &Assets, fonts: Option<&TextFonts>, frame: &MenuFrame, report: &mut MenuDrawReport, ui: &mut Option<(&mut dyn MenuScreen, DrawInput)>) -> Result<(), UiError> {
    report.missing_assets.clear();
    report.hooks_skipped.clear();
    report.previews_skipped = 0;
    report.text_skipped = 0;
    // The menu's draws are one batch at UI scale 1 (vanilla's `Main.spriteBatch.Begin()` of DrawMenu: alpha blend, linear sampler).
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(1.0)))?;
    let drawn = draw_records(batch, assets, fonts, frame, report, ui);
    batch.end()?;
    drawn
}

fn draw_records(batch: &mut UiBatch, assets: &Assets, fonts: Option<&TextFonts>, frame: &MenuFrame, report: &mut MenuDrawReport, ui: &mut Option<(&mut dyn MenuScreen, DrawInput)>) -> Result<(), UiError> {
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
            // `MenuUI.Draw` (the hand-off of mode 888): the open select screen draws here, in the frame's order.
            MenuDraw::Hook(MenuHook::MenuUiDraw) => match ui.as_mut() {
                Some((screen, din)) => {
                    let bodies = screen.draw_screen(din, batch)?;
                    report.previews_skipped += bodies;
                }
                None => report.hooks_skipped.push(MenuHook::MenuUiDraw),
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

fn draw_names(batch: &mut UiBatch, fonts: &TextFonts, credits: &trs_ui::credits_roll::CreditsRoll, screen_width: i32, total_ms: f64, blocks: std::ops::Range<usize>) -> Result<(), UiError> {
    batch.begin(Blend::Alpha, SpriteSampler::Linear, Some(ui_matrix(1.0)))?;
    let drawn = credits.draw(batch, fonts, screen_width as f32, (total_ms / 1000.0 % 3600.0) as f32, blocks);
    batch.end()?;
    drawn
}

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
        let f = c.tick(None, &assets, None, [1280, 720], &MenuFacts::default(), TailMouse::default(), None);
        assert_eq!(c.state.menu_mode, TITLE_MODE);
        assert!(f.draws.iter().any(|d| matches!(d, MenuDraw::Logo(l) if l.asset == "Images/Logo")));
        assert!(c.running());
    }

    #[test]
    fn the_first_frame_that_is_seen_has_the_rows() {
        let rows = |covered: bool| {
            let mut c = MenuClient::new(1);
            main_menu_text(&mut c);
            let assets = assets_with(&["Images/Logo"]);
            let f = c.tick_shown(covered, None, &assets, None, [1280, 720], &MenuFacts::default(), TailMouse::default(), None);
            f.draws.iter().any(|d| matches!(d, MenuDraw::Text(t) if t.text == "Single Player"))
        };
        assert!(rows(false), "no splash: the menu comes up whole");
        assert!(!rows(true), "under the splash's black the original's empty frame stays");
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
        let f = c.tick(None, &assets, None, [1280, 720], &MenuFacts::default(), TailMouse::default(), None);
        let mut batch = UiBatch::new();
        let mut report = MenuDrawReport::default();
        draw_frame(&mut batch, &assets, None, &f, &mut report, &mut None).expect("draw");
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
        let first = c.tick(None, &assets, None, [1280, 720], &facts, TailMouse::default(), None);
        assert_eq!(c.state.menu_mode, mode::MAIN);
        let [x, y] = row_point(&first, "Single Player").expect("the Single Player row is on the title");
        // The hover sets the focus, then the click sets the selection (the tests of trs_ui's tail do the same).
        let _ = c.tick(None, &assets, None, [1280, 720], &facts, TailMouse { x, y, ..Default::default() }, None);
        let click = TailMouse { x, y, left: true, left_release: true, ..Default::default() };
        let _ = c.tick(None, &assets, None, [1280, 720], &facts, click, None);
        // The click pass sets `selectedMenu` after the chain; the chain acts on it in the next frame (Main.cs 52192).
        let _ = c.tick(None, &assets, None, [1280, 720], &facts, TailMouse::default(), None);
        assert_eq!(c.state.menu_mode, mode::CHARACTER_SELECT, "Single Player goes to character select (vanilla menuMode 1)");
        assert!(c.running());
    }

    #[test]
    fn the_select_screen_clicks_come_back_after_the_open_guard() {
        // Plan 72, 10a.9d finding: the screens' `FrameInput` had `elapsed_ms` 0, so the 200 ms click guard that a state change sets
        // never counted down. With the menu's clock, the guard clears within thirteen ticks (200 / 16.7 ms).
        let mut c = MenuClient::new(1);
        // The production names with the fixture fonts (the text widgets need them; the achievements tests' set-up).
        let assets = crate::achievements_client::tests::assets();
        c.open_char_select(&assets, [1280, 720]);
        // The screen stays open while the menu mode is the `MenuUI` state (`MenuUiSetStateNone` closes it otherwise).
        c.state.menu_mode = mode::MENU_UI_STATE;
        assert!(c.char_select.as_ref().unwrap().ui.clicks_disabled(), "the open sets the 200 ms guard");
        // Thirteen ticks: 13 x 16.7 ms passes the 200 ms (12 ticks land on 200 ms exactly, and float rounding keeps it on).
        for _ in 0..13 {
            let _ = c.tick(None, &assets, None, [1280, 720], &MenuFacts::default(), TailMouse::default(), None);
        }
        assert!(!c.char_select.as_ref().unwrap().ui.clicks_disabled(), "the guard counts down with the menu's clock");
        assert!((c.frame_time.total_ms - 13.0 * MENU_TICK_MS).abs() < 1e-6);
    }

    #[test]
    fn exit_ends_the_menu_with_quit() {
        let mut c = MenuClient::new(1);
        main_menu_text(&mut c);
        let assets = assets_with(&["Images/Logo"]);
        let facts = MenuFacts::default();
        let first = c.tick(None, &assets, None, [1280, 720], &facts, TailMouse::default(), None);
        let [x, y] = row_point(&first, "Exit").expect("the Exit row is on the title");
        let _ = c.tick(None, &assets, None, [1280, 720], &facts, TailMouse { x, y, ..Default::default() }, None);
        let click = TailMouse { x, y, left: true, left_release: true, ..Default::default() };
        let _ = c.tick(None, &assets, None, [1280, 720], &facts, click, None);
        let _ = c.tick(None, &assets, None, [1280, 720], &facts, TailMouse::default(), None);
        assert_eq!(c.outcome, Some(MenuOutcome::Quit));
        assert!(!c.running());
    }

    /// One saved character, as the host's list sends it.
    fn lists_with_one_player() -> HostMenuLists {
        use trs_ui::character_list_item::{LoadStatus, PlayerIn};
        use trs_ui::character_preview::BodyIn;
        let p = PlayerIn {
            id: "/saves/Players/a2.plr".into(),
            name: "a2".into(),
            file_name: "a2".into(),
            is_favorite: false,
            last_played: 0,
            difficulty: 0,
            play_time_secs: 60,
            life_max: 100,
            mana_max: 20,
            load_status: LoadStatus::Ok,
            body: BodyIn { width: 20, height: 42, has_pet: false },
        };
        HostMenuLists { players: vec![p], worlds: Vec::new() }
    }

    /// Hover, click and route a row of the title (two frames after the hover, as the chain needs).
    fn press_row(c: &mut MenuClient, assets: &Assets, text: &str, lists: &HostMenuLists) {
        let first = c.tick(None, assets, None, [1280, 720], &MenuFacts::default(), TailMouse::default(), Some(lists));
        let [x, y] = row_point(&first, text).expect("the row is on the title");
        let _ = c.tick(None, assets, None, [1280, 720], &MenuFacts::default(), TailMouse { x, y, ..Default::default() }, Some(lists));
        let _ = c.tick(None, assets, None, [1280, 720], &MenuFacts::default(), TailMouse { x, y, left: true, left_release: true, ..Default::default() }, Some(lists));
        let _ = c.tick(None, assets, None, [1280, 720], &MenuFacts::default(), TailMouse::default(), Some(lists));
    }

    #[test]
    fn single_player_opens_the_character_select_with_the_host_list() {
        let mut c = MenuClient::new(1);
        main_menu_text(&mut c);
        // The screen reads its panels by name (a missing one panics, as the production bridge would): the production table.
        let assets = Assets::production();
        let lists = lists_with_one_player();
        press_row(&mut c, &assets, "Single Player", &lists);
        // The chain sets mode 1 on the click; the next frame's branch sets mode 888 and asks for the screen.
        let _ = c.tick(None, &assets, None, [1280, 720], &MenuFacts::default(), TailMouse::default(), Some(&lists));
        assert_eq!(c.state.menu_mode, mode::MENU_UI_STATE);
        // The screen needs the text fonts (the bridge's; none in this headless test), so it waits for them.
        assert_eq!(c.want_screen, Some("character_select"));
        assert!(c.char_select.is_none());
        // The screen's own build and list are checked in trs_ui (character_select tests, with the fixture fonts).
    }

    #[test]
    fn select_outs_route_back_play_and_delete_as_vanilla_does() {
        let mut c = MenuClient::new(1);
        let lists = lists_with_one_player();
        c.lists = lists;
        c.state.menu_mode = mode::MENU_UI_STATE;
        c.apply_select_out(CharSelectOut::Play { id: "/saves/Players/a2.plr".into() });
        assert_eq!(c.state.menu_mode, mode::MULTIPLAYER, "SelectPlayer's single-player branch: menuMode 6");
        assert_eq!(c.state.selected_player, 0);
        c.apply_select_out(CharSelectOut::Delete { id: "/saves/Players/a2.plr".into() });
        assert_eq!(c.state.menu_mode, mode::DELETE_CHARACTER, "the delete button: menuMode 5");
        c.apply_select_out(CharSelectOut::Back);
        assert_eq!(c.state.menu_mode, mode::MAIN, "GoBackClick: menuMode 0");
        c.apply_select_out(CharSelectOut::ToggleFavorite { id: "x".into(), favorite: true });
        use crate::profile_actions::ProfileAction as A;
        // 10a.12: the host performs the file actions (select, favourite, the delete's yes).
        c.route_events(&[MenuEvent::ErasePlayer(0)]);
        assert_eq!(c.last_character.as_deref(), Some("/saves/Players/a2.plr"));
        assert_eq!(c.host_actions, vec![A::SelectCharacter("/saves/Players/a2.plr".into()), A::FavoriteCharacter("x".into()), A::DeleteCharacter("/saves/Players/a2.plr".into())]);
    }

    #[test]
    fn escape_leaves_every_screen_of_the_menu() {
        let mut c = MenuClient::new(1);
        assert!(!c.screen_back(), "a plain page: the chain's Back row takes it");
        c.state.menu_mode = mode::CHARACTER_DISCARD;
        c.route_events(&[MenuEvent::OpenMenuUiScreen("character_backup_confirmation"), MenuEvent::ClearBackupConfirmation]);
        assert!(c.creation_kept.is_none());
        c.route_events(&[MenuEvent::ActivateCreditsRoll]);
        assert!(c.want_credits);
    }

    #[test]
    fn the_creation_outs_route_back_discard_and_create_as_vanilla_does() {
        let mut c = MenuClient::new(1);
        c.state.menu_mode = mode::MENU_UI_STATE;
        // New character: the select screen closes and the creation waits for the fonts (vanilla's `new UICharacterCreation`).
        c.apply_select_out(CharSelectOut::NewCharacter);
        assert_eq!(c.want_screen, Some("character_creation"));
        c.apply_creation_out(CreationOut::Back);
        assert_eq!(c.want_screen, Some("character_select"), "Back: OpenCharacterSelectUI");
        c.apply_creation_out(CreationOut::BackConfirm);
        assert_eq!(c.state.menu_mode, mode::CHARACTER_DISCARD, "a changed character asks first: menuMode 40");
        let kit = StartingKit { life_and_mana: None, inventory: Vec::new(), armor3: None, misc3: None, buff: None };
        let player = PendingCharacter { name: "Ann".into(), ..PendingCharacter::default() };
        c.apply_creation_out(CreationOut::Create { player: player.clone(), kit: kit.clone() });
        assert_eq!(c.state.menu_mode, mode::CHARACTER_SELECT, "Create: the character list (menuMode 1)");
        assert_eq!(c.record.created, Some((player.clone(), kit.clone())));
        assert!(c.unapplied.iter().any(|t| t.contains("-savedirectory")), "without a save folder nothing is written, and it says so");
        // With one: the file is there, and the list has the character before the host reads its own again.
        let folder = std::env::temp_dir().join(format!("trs_client-character-{}", std::process::id()));
        c.worlds_folder = Some(folder.join("Worlds"));
        c.state.menu_mode = mode::MENU_UI_STATE;
        c.apply_creation_out(CreationOut::Create { player: player.clone(), kit: kit.clone() });
        // It is written aside; a second press and Back do nothing meanwhile.
        c.apply_creation_out(CreationOut::Create { player, kit });
        c.apply_creation_out(CreationOut::BackConfirm);
        assert_eq!((c.state.menu_mode, c.lists.players.len()), (mode::MENU_UI_STATE, 0));
        while c.new_character.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(5));
            c.step_new_character();
        }
        assert_eq!((c.state.menu_mode, c.lists.players.len()), (mode::CHARACTER_SELECT, 1));
        let row = c.lists.players.last().expect("a row").clone();
        assert_eq!((row.name.as_str(), row.id.as_str()), ("Ann", folder.join("Players/Ann.plr").to_str().unwrap()));
        assert!(std::path::Path::new(&row.id).is_file());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_world_select_outs_route_back_new_and_play() {
        let mut c = MenuClient::new(1);
        c.state.menu_mode = mode::MENU_UI_STATE;
        c.apply_world_select_out(WorldSelectOut::NewWorld { name: "World 1".into() });
        assert_eq!(c.want_screen, Some("world_creation"), "New: the creation waits for the fonts");
        assert_eq!(c.pending_world_name, "World 1");
        c.apply_world_select_out(WorldSelectOut::Back { menu_mode: 1 });
        assert_eq!(c.state.menu_mode, 1, "Back: menuMode 1 (single player)");
        assert!(c.world_select.is_none());
        c.apply_world_select_out(WorldSelectOut::Item(WorldItemOut::Play { id: "a.wld".into(), menu_mode: 10, play_world: true }));
        assert_eq!(c.world_record.selected_world.as_deref(), Some("a.wld"));
        assert!(matches!(c.outcome, Some(MenuOutcome::Play)), "Play: the world starts");
    }

    /// The characters stayed open under the worlds: a click on a world soon after a double click on a character was a double click there too,
    /// so the list of worlds was made anew instead of the world opened.
    #[test]
    fn a_double_click_on_a_world_right_after_one_on_a_character_plays_it() {
        let mut c = MenuClient::new(1);
        let assets = crate::achievements_client::tests::assets();
        let fonts = assets.fonts();
        let player = trs_ui::character_list_item::PlayerIn {
            id: "a.plr".into(),
            name: "Ann".into(),
            file_name: "a".into(),
            is_favorite: false,
            last_played: 0,
            difficulty: 0,
            play_time_secs: 0,
            life_max: 100,
            mana_max: 20,
            load_status: trs_ui::character_list_item::LoadStatus::Ok,
            body: trs_ui::character_preview::BodyIn { width: 20, height: 42, has_pet: false },
        };
        c.lists.players = vec![player];
        c.lists.worlds = vec![trs_ui::world_list_item::WorldIn { id: "w.wld".into(), name: "W".into(), file_name: "w".into(), ..Default::default() }];
        c.state.menu_mode = mode::MENU_UI_STATE;
        c.want_screen = Some("character_select");
        let ticks = |c: &mut MenuClient, buttons: &[bool]| {
            for &left in buttons {
                c.tick(None, &assets, Some(&fonts), [1280, 720], &MenuFacts::default(), TailMouse { x: 700, y: 270, left, ..Default::default() }, None);
            }
        };
        let twice = [true, false, false, true, false];
        ticks(&mut c, &[false; 15]);
        ticks(&mut c, &twice);
        // The 200 ms in which a new list takes no clicks.
        ticks(&mut c, &[false; 14]);
        assert!(c.world_select.is_some() && c.char_select.is_none(), "one list at a time");
        ticks(&mut c, &twice);
        assert_eq!((c.outcome, c.world_record.selected_world.as_deref()), (Some(MenuOutcome::Play), Some("w.wld")));
    }

    #[test]
    fn a_refused_world_says_why_and_delete_asks_first() {
        let mut c = MenuClient::new(1);
        c.apply_world_select_out(WorldSelectOut::Item(WorldItemOut::Reject { status_text: "Journey only".into() }));
        assert_eq!((c.state.menu_mode, c.state.status_text.as_str()), (mode::CONNECT_STATUS, "Journey only"));
        c.lists.worlds = vec![trs_ui::world_list_item::WorldIn { id: "a.wld".into(), ..Default::default() }, trs_ui::world_list_item::WorldIn { id: "b.wld".into(), ..Default::default() }];
        c.apply_world_select_out(WorldSelectOut::Item(WorldItemOut::Delete { id: "b.wld".into() }));
        assert_eq!((c.state.menu_mode, c.state.selected_world), (mode::WORLD_DELETE, 1));
        c.route_events(&[MenuEvent::EraseWorld(1)]);
        assert_eq!((c.host_actions.last(), &c.erased), (Some(&crate::profile_actions::ProfileAction::DeleteWorld("b.wld".into())), &vec!["b.wld".to_string()]));
    }

    #[test]
    fn the_world_creation_outs_keep_the_settings_and_name_the_host_writes() {
        let mut c = MenuClient::new(1);
        c.apply_world_creation_out(WorldCreationOut::SetWorldSize(2));
        c.apply_world_creation_out(WorldCreationOut::SetGameMode(1));
        c.apply_world_creation_out(WorldCreationOut::SetEvil(-1));
        assert_eq!((c.world_record.size, c.world_record.game_mode, c.world_record.evil), (Some(2), Some(1), Some(-1)));
        c.apply_world_creation_out(WorldCreationOut::OpenWorldSelect);
        assert_eq!(c.want_screen, Some("world_select"), "Back: the world select");
    }

    /// The difficulty colours (Main.cs 978-984; XNA's `Color.Lerp` truncates `a + (b - a) * t` per channel: HotPink (255,105,180) to
    /// white at 0.1 is (255, 120.0, 187.5), so (255,120,187)); mc is `Color(1f, 0.6f, 0f)` and hc `Color(1f, 0.15f, 0.1f)`, each
    /// channel `(byte)(f * 255)`: (255,153,0) and (255,38,25). LimeGreen is (50,205,50).
    #[test]
    fn difficulty_colours_are_vanilla() {
        let lerp = |a: f32, b: f32, t: f32| (a + (b - a) * t) as i32;
        assert_eq!([lerp(255.0, 255.0, 0.1), lerp(105.0, 255.0, 0.1), lerp(180.0, 255.0, 0.1)], [255, 120, 187]);
        assert_eq!(CREATIVE_COLOUR, [255, 120, 187, 255]);
        assert_eq!([(1.0f32 * 255.0) as u8, (0.6f32 * 255.0) as u8, 0], [255, 153, 0]);
        assert_eq!([(1.0f32 * 255.0) as u8, (0.15f32 * 255.0) as u8, (0.1f32 * 255.0) as u8], [255, 38, 25]);
        assert_eq!(LEGENDARY_COLOUR, [50, 205, 50, 255]);
    }

    /// The text boxes (decision 127): the seed box opens from the world creation's out, takes committed text and Backspace, and
    /// Enter ends it (the screen is not open here, so the submit does nothing). Escape ends a box too. The copy writes the
    /// clipboard once.
    #[test]
    fn the_name_box_opens_with_its_limit() {
        let mut c = MenuClient::new(1);
        c.apply_creation_out(CreationOut::EditName { and_create: false });
        let e = c.entry.clone().expect("the name box opens");
        assert_eq!((e.target.clone(), e.max_units), (EntryTarget::CharacterName { and_create: false }, CHARACTER_NAME_MAX));
        assert!(c.box_panel.is_none(), "the panel is built on the first draw, which needs the assets");
    }

    #[test]
    fn text_boxes_open_feed_and_close_and_copies_are_taken_once() {
        let mut c = MenuClient::new(1);
        c.apply_world_creation_out(WorldCreationOut::OpenSeedInput);
        assert!(c.text_input_wanted());
        let e = c.entry.clone().unwrap();
        assert_eq!((e.target.clone(), e.max_units), (EntryTarget::WorldSeed, usize::MAX));
        c.feed_text("12x", &[]);
        c.feed_text("", &[trs_client_key_backspace()]);
        assert_eq!(c.entry.as_ref().unwrap().text, "12");
        c.feed_text("", &[crate::text_entry::KEY_RETURN]);
        assert!(!c.text_input_wanted());
        c.apply_world_creation_out(WorldCreationOut::OpenNameInput { creating: false });
        assert_eq!(c.entry.as_ref().unwrap().max_units, WORLD_NAME_MAX);
        c.feed_text("", &[crate::text_entry::KEY_ESCAPE]);
        assert!(!c.text_input_wanted());
        c.apply_creation_out(CreationOut::CopyToClipboard("seed 7".into()));
        assert_eq!(c.take_clipboard_write().as_deref(), Some("seed 7"));
        assert_eq!(c.take_clipboard_write(), None);
    }

    fn trs_client_key_backspace() -> u32 {
        crate::text_entry::KEY_BACKSPACE
    }

    /// `AssignRandomWorldName` lists (`Lang.CreateDialogFilter`, UIWorldCreation.cs 1004-1026): the counts of the English table
    /// (the JSON's entries per section: composition 8, adjective 724, location 492, noun 883) and the constant. Skipped when the
    /// English tables are not installed on this machine.
    #[test]
    fn the_random_world_name_lists_are_the_english_table() {
        let Some(home) = std::env::var_os("HOME") else { return };
        let dir = std::path::Path::new(&home).join(".local/share/terraria-rs/lang/en-US");
        let Ok(loc) = trs_lang::data::load_english(&dir) else { return };
        let mut c = MenuClient::new(1);
        c.load_random_names(&loc);
        let n = &c.random_names;
        assert_eq!(n.compositions.len(), 8);
        assert_eq!(n.adjectives.len(), 724);
        assert_eq!(n.locations.len(), 492);
        assert_eq!(n.nouns.len(), 883);
        assert_eq!(n.the_constant, "The Constant");
        assert_eq!(n.compositions[0], "The {Adjective} {Location} of {Noun}");
        assert_eq!(n.adjectives[0], "Abandoned");
        assert_eq!(n.locations[1], "Abyss");
        assert_eq!(n.nouns[0], "Ability");
    }

    /// 10a.9d: the title's achievements screen opens its page and the page is not the fancy UI.
    #[test]
    fn the_achievements_screen_opens_the_page_with_the_title_texts() {
        let mut c = MenuClient::new(1);
        c.state.menu_mode = mode::MENU_UI_STATE;
        c.open_achievements(&crate::achievements_client::tests::assets(), [1280, 720]);
        assert!(c.achievements.is_open());
    }

    #[test]
    fn the_mode_label_names_a_known_mode() {
        let mut s = MenuState::default();
        s.menu_mode = mode::CHARACTER_SELECT;
        assert!(mode_label(&s).starts_with("1 ("));
    }

    #[test]
    fn save_and_quit_returns_the_menu_to_the_title() {
        // Decision 10 (2026-12-19): after the Play outcome the menu is not running; `return_to_title` runs it again at the title.
        let mut m = MenuClient::new(1);
        m.outcome = Some(MenuOutcome::Play);
        assert!(!m.running());
        m.want_screen = Some("achievements");
        m.return_to_title();
        assert!(m.running(), "the title runs again");
        assert_eq!(m.state.menu_mode, mode::START, "the title's start mode (vanilla menuMode 0)");
        assert!(m.want_screen.is_none() && m.world_select.is_none());
    }

    /// Plan 72, 10a.9 item 5: `OpenAdvancedSeedMenu` is a request the tick serves (the assets and the screen are its inputs), and
    /// the seed option toggles are the client's memory. The screen's own build needs the fonts (`Assets::set_fonts`), so the
    /// construction is covered by the `trs_ui` advanced screen tests and by the live run, not here.
    #[test]
    fn the_advanced_seed_request_and_the_option_toggles_are_the_clients_memory() {
        let mut c = MenuClient::new(1);
        c.apply_world_creation_out(WorldCreationOut::OpenAdvancedSeedMenu);
        assert!(c.want_advanced, "the tick opens it");
        assert!(c.advanced.is_none(), "nothing is built before the tick has the assets");
        c.apply_world_creation_out(WorldCreationOut::ToggleSeedOption("Seed_Celebration".into()));
        assert_eq!(c.seed_options_on, vec!["Seed_Celebration".to_string()]);
        c.apply_world_creation_out(WorldCreationOut::ToggleSeedOption("Seed_Celebration".into()));
        assert_eq!(c.seed_options_on, vec!["Seed_Normal".to_string()], "a second toggle turns it off: a normal world again");
    }

    /// The host values the advanced screen reads: `option.Enabled` (the toggled ids) and the secret seed count.
    #[test]
    fn the_advanced_host_reads_the_enabled_options_and_the_secret_count() {
        let on = vec!["celebration".to_string()];
        let mut h = AdvancedHostView { options_on: &on, secret_count: 2 };
        assert!(h.option_enabled("celebration"));
        assert!(!h.option_enabled("drunk"));
        assert_eq!(h.secret_seed_interface_count(), 2);
    }

    /// Plan 72, 10a.9 item 8: the advanced seed menu over the game's real fonts (the five `FontAssets` fonts decoded from the
    /// extracted content, not the fixture's empty ones). `#[ignore]`: it needs the content (`TRS_CONTENT`, the port's Content copy
    /// or a Steam install). Run: `cargo test -p trs_client --release -- --ignored real_fonts`.
    #[test]
    #[ignore = "needs the extracted game content (TRS_CONTENT, the port's Content copy or a Steam install)"]
    fn the_advanced_seed_menu_builds_and_measures_with_the_real_fonts() {
        use trs_ui::draw::Assets;
        use trs_ui::popup_text::measure_mouse_text;
        use trs_ui::textdraw::FontEntry;
        let root = trs_assets::AssetRoot::find().expect("the extracted content (TRS_CONTENT or the port's Content copy)");
        let mut a = Assets::production();
        let mut entries = Vec::new();
        for (key, _) in crate::ui_bridge::FONT_BY_ID.iter() {
            let path = root.resolve(key).expect("font path");
            let bytes = std::fs::read(&path).expect("font file");
            let font = trs_assets::Font::from_xnb(&bytes).expect("font decodes");
            let pages = font
                .pages
                .iter()
                .enumerate()
                .map(|(p, page)| {
                    let t = a.add(&format!("Font:{key}:{p}"), page.width, page.height);
                    (t.id, [page.width, page.height])
                })
                .collect();
            entries.push(FontEntry { font, pages });
        }
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        let fonts = trs_ui::textdraw::TextFonts::new(entries, glyph, false);
        a.set_fonts(fonts.clone());

        let mut c = MenuClient::new(1);
        c.pending_world_name = "World 3".into();
        c.open_world_creation(&a, [1280, 720]);
        assert_eq!(c.world_creation.as_ref().unwrap().state.name, "World 3", "without the lists");
        let one = |s: &str| vec![s.to_string()];
        c.random_names = RandomWorldNames {
            compositions: one("{Adjective} {Location} of {Noun}"),
            adjectives: one("Dry"),
            locations: one("Lake"),
            nouns: one("Rust"),
            the_constant: "The Constant".into(),
        };
        c.open_world_creation(&a, [1280, 720]);
        assert_eq!(c.world_creation.as_ref().unwrap().state.name, "Dry Lake of Rust");
        c.open_advanced(&a, [1280, 720]);
        assert!(c.advanced.is_some(), "the advanced screen is built over the creation screen");
        // The real Mouse_Text font measures the text: a longer string is wider, and both are positive.
        let short = measure_mouse_text(&fonts, "Seed")[0];
        let long = measure_mouse_text(&fonts, "Seed options and secret seeds")[0];
        assert!(short > 0.0, "the real font measures a word");
        assert!(long > short, "a longer string is wider than a shorter one");
    }

    /// Plan 72, 10a.10: the menu's volume writes go to the client's settings (`Main.musicVolume` and the two others), and the
    /// window copies them to the audio driver when `volumes_changed` is set. Starting values are the harness's (default here).
    #[test]
    fn the_menu_volume_writes_set_the_settings_and_flag_the_driver() {
        let mut c = MenuClient::new(1);
        assert!(!c.volumes_changed);
        c.route_events(&[MenuEvent::SetMusicVolume(0.25), MenuEvent::SetSoundVolume(0.5), MenuEvent::SetAmbientVolume(0.75)]);
        assert_eq!(c.volumes, trs_audio::env::Volumes { sound: 0.5, ambient: 0.75, music: 0.25 });
        assert!(c.volumes_changed);
    }
}

