//! The world creation screen `UIWorldCreation` (GameContent/UI/States/UIWorldCreation.cs, plan 70, 8g3d: lines 1-497, the
//! fields, the constructor 149-162, `BuildPage` 163-200, `MakeInfoMenu` 206-302 with the name, seed and preview row, the
//! separators, `SetDefaultOptions`, the description panel and the size, difficulty and evil option groups 303-497).
//!
//! Pattern A: an element tree owned by its [`UserInterface`]; modelled on `character_creation.rs` and `world_select.rs`. The
//! option buttons are [`crate::group_option_widget`] elements, the preview is [`crate::world_creation_preview`] (8g3c), the name
//! and seed rows are `UICharacterNameButton`s ([`crate::creation_buttons`]).
//!
//! Caller inputs (decision 128, no C# side): [`WorldCreationInput`]: the localized texts by vanilla key ([`CreationTexts`], as
//! the character creation screen), the mode colours, the texture table, `ActivePlayerFileData.Player.difficulty == 3`, the
//! current `Main.GameMode`, and the random world name `AssignRandomWorldName` gives (`Main.rand` and the language lists are
//! the host's). The name and the seed are plain caller text (decision 127: no on-screen keyboard): [`WorldCreationScreen::
//! set_name_text`] and [`WorldCreationScreen::set_seed_text`] store the text and refresh the two rows
//! (`UpdateInputFields`).
//!
//! Out events ([`WorldCreationOut`], never performed): the writes of `SetDefaultOptions` (a fresh `WorldFileData`, the seed
//! state reset of `ClearSeed`, and the three option setters that vanilla applies to `WorldGen` and `Main.GameMode`). They are
//! returned by [`WorldCreationScreen::open`] in vanilla's order.
//!
//! Client-kept state ([`WorldCreationState`], UI only): the name, the seed text, `_isSpecialSeedText`, the two lists of entered
//! secret seed texts, and the three chosen options (vanilla keeps them in `WorldGen` and `Main.GameMode`; the screen also
//! reports each write as an out event).
//!
//! 8g3e (C# 498-1026, here and in `world_creation_events.rs`): the clicks, the option descriptions, the naming, the seed
//! handling and the create (an out event). 8g3f (1027-1194, `world_creation_ring.rs`): `Draw` and the special seed ring.
//! Gamepad: no snap points (decision 127: step 9).

use crate::bestiary_options::lerp_color;
use crate::character_creation::{element, listen, CreationRandom, CreationTexts};
use crate::character_list_item::DifficultyColors;
use crate::creation_buttons;
use crate::draw::{color_mul, Assets};
use crate::group_option_widget::{self, new_group_option};
use crate::input::MouseKind;
use crate::style::StyleDimension as SD;
use crate::tree::{ElementTree, NodeId};
use crate::user_interface::{FrameInput, UserInterface};
use crate::widgets::{self, Widget};
use crate::world_creation_preview;

type Rgba = [u8; 4];

const WHITE: Rgba = [255, 255, 255, 255];
/// `MAX_NAME_LENGTH` (27): the padding `UpdateInputFields` gives the name row's trim.
pub const MAX_NAME_LENGTH: i32 = 27;
/// `WorldFileData.MAX_USER_SEED_TEXT_LENGTH`.
pub const MAX_USER_SEED_TEXT_LENGTH: i32 = 40;

/// `WorldSizeId`.
pub mod size_id {
    pub const SMALL: i32 = 0;
    pub const MEDIUM: i32 = 1;
    pub const LARGE: i32 = 2;
}

/// `WorldDifficultyId` (the value is `Main.GameMode`).
pub mod difficulty_id {
    pub const NORMAL: i32 = 0;
    pub const EXPERT: i32 = 1;
    pub const MASTER: i32 = 2;
    pub const CREATIVE: i32 = 3;
}

/// `WorldEvilId` (`WorldGen.WorldGenParam_Evil` is the value less one).
pub mod evil_id {
    pub const RANDOM: i32 = 0;
    pub const CORRUPTION: i32 = 1;
    pub const CRIMSON: i32 = 2;
}

/// Everything the screen is built from (the host's values, decision 128).
pub struct WorldCreationInput {
    /// `PlayerInput.OriginalScreenSize` and `Main.UIScale`.
    pub screen: [f32; 2],
    pub ui_scale: f32,
    /// The localized texts by vanilla key (`UI.WorldCreationName`, `LegacyMenu.92`, ...).
    pub texts: CreationTexts,
    /// `Main.mcColor`, `Main.hcColor`, `Main.creativeModeColor` (resolved by the caller).
    pub colors: DifficultyColors,
    /// `Main.ActivePlayerFileData.Player.difficulty == 3`.
    pub active_player_creative: bool,
    /// `Main.GameMode` when the screen is made (the difficulty option is its value until the creative default overwrites it).
    pub game_mode: i32,
    /// What `AssignRandomWorldName` gives (at most 27 characters).
    pub initial_name: String,
    /// The texture table of the screen.
    pub assets: Assets,
}

/// The writes of `SetDefaultOptions` (the host performs them).
#[derive(Clone, Debug, PartialEq)]
pub enum WorldCreationOut {
    /// `Main.ActiveWorldFileData = new WorldFileData()`.
    ResetActiveWorldFileData,
    /// The seed reset of `ClearSeed`: `WorldGenerationOptions.Reset()`, `WorldGen.SecretSeed.ClearAllSeeds()` and
    /// `SecretSeedsTracker.PrepareInterface()`.
    ClearSeed,
    /// `WorldGen.SetWorldSize(size)` (a [`size_id`]).
    SetWorldSize(i32),
    /// `Main.GameMode = mode` (a [`difficulty_id`]).
    SetGameMode(i32),
    /// `WorldGen.WorldGenParam_Evil = value` (-1 random, 0 corruption, 1 crimson).
    SetEvil(i32),
    /// `GoBack` (sound 11 is in the tree's sounds): `Main.OpenWorldSelectUI()`.
    OpenWorldSelect,
    /// `Click_SetName` (`creating == false`) or the empty-name branch of `Click_NamingAndCreating` (`creating == true`, the
    /// name may not be empty): the caller's text box opens; its result comes back as
    /// [`WorldCreationScreen::finish_setting_name`] or [`WorldCreationScreen::finish_naming_and_creating`].
    OpenNameInput { creating: bool },
    /// `OpenSeedInputMenu`: the caller's text box; the result comes back as [`WorldCreationScreen::finish_setting_seed`].
    OpenSeedInput,
    /// `ClickAdvancedSeedMenu`: `new UIWorldCreationAdvanced(this)` becomes the go-back target and the menu state.
    OpenAdvancedSeedMenu,
    /// `GoBackHere`: `Main.MenuUI.SetState(_goBackTarget)`.
    GoBackHere { advanced: bool },
    /// `WorldGenerationOptions.SelectOption(GetOptionFromSeedText(text))`.
    SelectSeedOption(String),
    /// `WorldGen.SecretSeed.Enable(seed, playSound)` for the secret seed `CheckInputForSecretSeed` found in the text.
    EnableSecretSeed { text: String, play_sound: bool },
    /// `WorldGen.SecretSeed.ClearAllSeeds()` (`EnableSecretSeedOptions(false)`).
    ClearAllSecretSeeds,
    /// `WorldGenerationOptions.Reset()` then `EnableSeedOptions(mask)` (a copied seed's option flags). The host applies it.
    CopySeedOptions(i32),
    /// `seedOption.Enabled = !seedOption.Enabled` (`ToggleSeedOption`), the option by the caller's id.
    ToggleSeedOption(String),
    /// The effect of a newly entered secret seed (`Spawn_RainbowRodHit` x2-4 and `Spawn_BestReforge` x3 at `center`, the dust
    /// and particle systems of the screen); `mirrored` is `_goBackTarget != this`. The particle draws are the host's.
    SecretSeedUnlockedEffect { center: [f32; 2], button_width: f32, mirrored: bool },
    /// `uIWorldCreationAdvanced.RefreshSecretSeedButton()` and `GetSecretSeedButton().SetCurrentOption(HasEnteredSpecialSeed)`.
    RefreshAdvancedSecretSeedButton { current: bool },
    /// `SubmitSeed()` (the screen's `SubmitSeedEvent`).
    SeedSubmitted,
    /// `FinishCreatingWorld`: the host performs `WorldGen.CreateNewWorld` (decision 128).
    CreateWorld(CreateWorldRecord),
}

/// The options `FinishCreatingWorld` passes on (the vanilla fields it reads), in the order it uses them.
#[derive(Clone, Debug, PartialEq)]
pub struct CreateWorldRecord {
    /// `Main.worldName` = `_optionwWorldName.Trim()`.
    pub name: String,
    /// `_optionSeed`; the seed is random (`SetSeedToRandomWithCurrentEvents`) when `seed_random`, else `SetSeed(seed_text)`.
    pub seed_text: String,
    pub seed_random: bool,
    pub is_special_seed_text: bool,
    /// `_secretSeedTextsEntered`: when not empty the seed becomes `join("|", texts) + "|" + SeedText`.
    pub secret_seed_texts: Vec<String>,
    /// `_optionSize`, `_optionDifficulty` (restored after `CreateMetadata`), `_optionEvil` (the id values; `WorldGenParam_Evil` is
    /// `evil - 1`).
    pub size: i32,
    pub difficulty: i32,
    pub evil: i32,
}

/// `Language.SelectRandom` sources of `AssignRandomWorldName` (already filtered by `Lang.CreateDialogFilter`): the host's lists.
#[derive(Clone, Debug, Default)]
pub struct RandomWorldNames {
    /// `RandomWorldName_Composition.*`: the templates with `{Adjective}`, `{Location}` and `{Noun}`.
    pub compositions: Vec<String>,
    pub adjectives: Vec<String>,
    pub locations: Vec<String>,
    pub nouns: Vec<String>,
    /// `SpecialWorldName.TheConstant`.
    pub the_constant: String,
}

impl RandomWorldNames {
    /// `AssignRandomWorldName` (1004-1026): a composition filled with an adjective, a location and a noun (each `Language.SelectRandom`:
    /// `Next(count)`), a 1 in 10000 chance of the constant, again while longer than 27. The loop stops after 10000 tries (vanilla would not).
    pub fn pick(&self, rng: &mut dyn CreationRandom) -> Option<String> {
        if self.compositions.is_empty() || self.adjectives.is_empty() || self.locations.is_empty() || self.nouns.is_empty() {
            return None;
        }
        let one = |rng: &mut dyn CreationRandom, of: &[String]| of[rng.next_max(of.len() as i32) as usize].clone();
        let mut name = String::new();
        for _ in 0..10000 {
            let (c, a, lo, no) = (one(rng, &self.compositions), one(rng, &self.adjectives), one(rng, &self.locations), one(rng, &self.nouns));
            name = c.replace("{Adjective}", &a).replace("{Location}", &lo).replace("{Noun}", &no);
            if rng.next_max(10000) == 0 {
                name = self.the_constant.clone();
            }
            if crate::world_creation_events::units(&name) <= MAX_NAME_LENGTH as usize {
                break;
            }
        }
        Some(name)
    }
}

/// What the seed handlers ask the host (reads of `WorldFileData`, `WorldGenerationOptions` and `WorldGen.SecretSeed`; the writes
/// are out events).
pub trait WorldSeedHost {
    /// `WorldFileData.TryApplyingCopiedSeed(text, true, ...)`: the processed seed and the secret seed texts, or `None`.
    fn try_apply_copied_seed(&mut self, text: &str) -> Option<CopiedSeed>;
    /// `WorldGenerationOptions.GetOptionFromSeedText(text) != null`.
    fn has_option_for_seed_text(&mut self, text: &str) -> bool;
    /// `WorldGen.SecretSeed.CheckInputForSecretSeed(text, out seed)`: the seed's id and whether it is enabled.
    fn check_secret_seed(&mut self, text: &str) -> Option<SecretSeedInfo>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct CopiedSeed {
    pub processed_seed: String,
    pub secret_seed_texts: Vec<String>,
    /// The copied size id ([`size_id`]), difficulty id ([`difficulty_id`]) and evil id ([`evil_id`]): `TryApplyingCopiedSeed`'s
    /// `SetWorldSize(value-1)`, `GameMode = value2-1` and `WorldGenParam_Evil = value3-1`.
    pub size_id: i32,
    pub difficulty_id: i32,
    pub evil_id: i32,
    /// `EnableSeedOptions(value4)`: the option flags as the seed's bit mask (`WorldGenerationOptions` order).
    pub option_mask: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecretSeedInfo {
    pub id: i32,
    pub enabled: bool,
}

/// The caller's values of one update (the presentation random stream, the name lists and the seed host).
pub struct WorldCreationCaller<'a> {
    pub rng: &'a mut dyn CreationRandom,
    pub names: &'a RandomWorldNames,
    pub seeds: &'a mut dyn WorldSeedHost,
}

/// `_goBackTarget`: this screen, or the advanced seed screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoBackTarget {
    This,
    Advanced,
}

/// The client-kept state of the screen (UI only; none enters the snapshot).
#[derive(Clone, Debug, PartialEq)]
pub struct WorldCreationState {
    /// `_optionwWorldName` and `_optionSeed`.
    pub name: String,
    pub seed: String,
    /// `_isSpecialSeedText`.
    pub is_special_seed_text: bool,
    /// `_secretSeedTextsEntered` and `_disabledSecretSeedTextsEntered`.
    pub secret_seed_texts_entered: Vec<String>,
    pub disabled_secret_seed_texts_entered: Vec<String>,
    /// `_optionSize`, `_optionDifficulty`, `_optionEvil` (the id values above).
    pub size: i32,
    pub difficulty: i32,
    pub evil: i32,
}

/// The elements of the screen.
#[derive(Clone, Debug)]
pub struct WorldCreationNodes {
    pub outer: NodeId,
    pub panel: NodeId,
    /// `uIElement2`, the panel's content and the info container inside it.
    pub content: NodeId,
    pub info: NodeId,
    pub random_name: NodeId,
    pub name_plate: NodeId,
    pub advanced_seed: NodeId,
    pub seed_plate: NodeId,
    pub preview: NodeId,
    pub separators: [NodeId; 4],
    /// `_sizeButtons` (small, medium, large).
    pub size_buttons: [NodeId; 3],
    /// `_difficultyButtons` in the order vanilla builds them: creative, normal, expert, master.
    pub difficulty_buttons: [NodeId; 4],
    /// `_evilButtons` (random, corruption, crimson).
    pub evil_buttons: [NodeId; 3],
    pub description_panel: NodeId,
    /// `_descriptionText`.
    pub description_text: NodeId,
    pub back: NodeId,
    pub create: NodeId,
}

/// `UIWorldCreation`: the screen, its interface and its client state.
pub struct WorldCreationScreen {
    pub ui: UserInterface,
    pub(crate) root: NodeId,
    pub nodes: WorldCreationNodes,
    pub state: WorldCreationState,
    pub(crate) texts: CreationTexts,
    #[allow(dead_code)]
    pub(crate) assets: Assets,
    /// The writes of the constructor's `SetDefaultOptions`, handed out by [`WorldCreationScreen::open`].
    pub(crate) pending: Vec<WorldCreationOut>,
    /// `_goBackTarget` (client-kept UI state).
    pub go_back_target: GoBackTarget,
    /// The advanced screen's secret seed button rectangle (`GetSecretSeedButton().GetDimensions()`), set by the advanced screen
    /// while it is the go-back target (8g3g).
    pub advanced_secret_seed_rect: Option<[f32; 4]>,
    /// The special seed ring's client timer state (8g3f).
    pub ring: crate::world_creation_ring::SeedRing,
    /// The ring `Draw` produced last (the shader strip; the host draws it).
    pub ring_draw: Option<crate::world_creation_ring::SeedRingDraw>,
}

/// `Color.Cyan`, `Color.LimeGreen`, `Color.MediumPurple`, `Color.IndianRed`, `Color.LightGray`.
const CYAN: Rgba = [0, 255, 255, 255];
const LIME_GREEN: Rgba = [50, 205, 50, 255];
const MEDIUM_PURPLE: Rgba = [147, 112, 219, 255];
const INDIAN_RED: Rgba = [205, 92, 92, 255];
const LIGHT_GRAY: Rgba = [211, 211, 211, 255];

/// The three option groups' buttons: the option value, the title key, the description key, the colour and the icon.
struct OptionSpec {
    option: i32,
    title: &'static str,
    description: &'static str,
    color: Rgba,
    icon: &'static str,
}

fn size_specs() -> Vec<OptionSpec> {
    vec![
        OptionSpec { option: size_id::SMALL, title: "LegacyMenu.92", description: "UI.WorldDescriptionSizeSmall", color: CYAN, icon: "Images/UI/WorldCreation/IconSizeSmall" },
        OptionSpec { option: size_id::MEDIUM, title: "LegacyMenu.93", description: "UI.WorldDescriptionSizeMedium", color: lerp_color(CYAN, LIME_GREEN, 0.5), icon: "Images/UI/WorldCreation/IconSizeMedium" },
        OptionSpec { option: size_id::LARGE, title: "LegacyMenu.94", description: "UI.WorldDescriptionSizeLarge", color: LIME_GREEN, icon: "Images/UI/WorldCreation/IconSizeLarge" },
    ]
}

fn difficulty_specs(c: &DifficultyColors) -> Vec<OptionSpec> {
    vec![
        OptionSpec { option: difficulty_id::CREATIVE, title: "UI.Creative", description: "UI.WorldDescriptionCreative", color: c.creative, icon: "Images/UI/WorldCreation/IconDifficultyCreative" },
        OptionSpec { option: difficulty_id::NORMAL, title: "UI.Normal", description: "UI.WorldDescriptionNormal", color: WHITE, icon: "Images/UI/WorldCreation/IconDifficultyNormal" },
        OptionSpec { option: difficulty_id::EXPERT, title: "UI.Expert", description: "UI.WorldDescriptionExpert", color: c.medium, icon: "Images/UI/WorldCreation/IconDifficultyExpert" },
        OptionSpec { option: difficulty_id::MASTER, title: "UI.Master", description: "UI.WorldDescriptionMaster", color: c.hard, icon: "Images/UI/WorldCreation/IconDifficultyMaster" },
    ]
}

fn evil_specs() -> Vec<OptionSpec> {
    vec![
        OptionSpec { option: evil_id::RANDOM, title: "LegacyMisc.103", description: "UI.WorldDescriptionEvilRandom", color: WHITE, icon: "Images/UI/WorldCreation/IconEvilRandom" },
        OptionSpec { option: evil_id::CORRUPTION, title: "LegacyMisc.101", description: "UI.WorldDescriptionEvilCorrupt", color: MEDIUM_PURPLE, icon: "Images/UI/WorldCreation/IconEvilCorruption" },
        OptionSpec { option: evil_id::CRIMSON, title: "LegacyMisc.102", description: "UI.WorldDescriptionEvilCrimson", color: INDIAN_RED, icon: "Images/UI/WorldCreation/IconEvilCrimson" },
    ]
}

/// `AddWorldSizeOptions`, `AddWorldDifficultyOptions` and `AddWorldEvilOptions`: one button per spec, `n` across the container.
/// The width is `FromPixelsAndPercent(pixels, 1 / n * usable)`, the buttons are spread by `HAlign = i / (n - 1)` and sit at
/// `accumulated_height`. The click and hover handlers are the screen's (8g3e); the buttons listen to the three mouse kinds.
fn add_options(tree: &mut ElementTree, assets: &Assets, texts: &CreationTexts, container: NodeId, accumulated_height: f32, specs: &[OptionSpec], width_pixels_per_gap: i32, usable_width_percent: f32) -> Vec<NodeId> {
    let n = specs.len();
    let mut out = Vec::with_capacity(n);
    for (i, spec) in specs.iter().enumerate() {
        let b = new_group_option(tree, assets, spec.option, Some(&texts.get(spec.title)), Some(&texts.get(spec.description)), spec.color, Some(spec.icon), 1.0, 1.0, 16.0);
        {
            let e = tree.get_mut(b);
            e.width = SD::new((width_pixels_per_gap * (n as i32 - 1)) as f32, 1.0 / n as f32 * usable_width_percent);
            e.left = SD::new(0.0, 1.0 - usable_width_percent);
            e.h_align = i as f32 / (n - 1) as f32;
            e.top = SD::new(accumulated_height, 0.0);
        }
        listen(tree, b, MouseKind::LeftDown);
        listen(tree, b, MouseKind::MouseOver);
        listen(tree, b, MouseKind::MouseOut);
        tree.append(container, b);
        out.push(b);
    }
    out
}

/// `AddHorizontalSeparator`: a full-width separator at `accumulated_height - 8`, white lerped 0.85 to (63, 65, 151) times 0.9.
fn add_horizontal_separator(tree: &mut ElementTree, assets: &Assets, container: NodeId, accumulated_height: f32) -> NodeId {
    let s = widgets::new_horizontal_separator(tree, assets, true);
    {
        let e = tree.get_mut(s);
        e.width = SD::new(0.0, 1.0);
        e.top = SD::new(accumulated_height - 8.0, 0.0);
    }
    if let Widget::HSeparator(sep) = &mut tree.get_mut(s).widget {
        sep.color = color_mul(lerp_color(WHITE, [63, 65, 151, 255], 0.85), 0.9);
    }
    tree.append(container, s);
    s
}

/// A `GroupOptionButton<bool>` of the name and seed rows: 40 by 40, left, no highlight, listening to the three mouse kinds.
fn side_button(tree: &mut ElementTree, assets: &Assets, description: &str, icon: &str, top: f32) -> NodeId {
    let b = new_group_option(tree, assets, 1, None, Some(description), WHITE, Some(icon), 1.0, 0.5, 10.0);
    {
        let e = tree.get_mut(b);
        e.width = SD::new(40.0, 0.0);
        e.height = SD::new(40.0, 0.0);
        e.h_align = 0.0;
        e.top = SD::new(top, 0.0);
    }
    group_option_widget::set_show_highlight(tree, b, false);
    listen(tree, b, MouseKind::LeftDown);
    listen(tree, b, MouseKind::MouseOver);
    listen(tree, b, MouseKind::MouseOut);
    b
}

/// A `UICharacterNameButton` of the name and seed rows: `FromPixelsAndPercent(-132, 1)` wide, 44 from the left.
fn name_row(tree: &mut ElementTree, assets: &Assets, texts: &CreationTexts, title: &str, empty: &str, description: &str, top: f32) -> NodeId {
    let n = creation_buttons::new_name_button(tree, assets, &texts.get(title), &texts.get(empty), &texts.get("UI.PlayerNameSlot"));
    creation_buttons::name_button_set_description(tree, n, Some(&texts.get(description)));
    {
        let e = tree.get_mut(n);
        e.width = SD::new(-(88.0 + 44.0), 1.0);
        e.h_align = 0.0;
        e.left = SD::new(44.0, 0.0);
        e.top = SD::new(top, 0.0);
    }
    listen(tree, n, MouseKind::LeftDown);
    listen(tree, n, MouseKind::MouseOver);
    listen(tree, n, MouseKind::MouseOut);
    n
}

impl WorldCreationScreen {
    /// The constructor (C# 149-162) and `BuildPage` (163-200), `MakeInfoMenu` (206-302) and `SetDefaultOptions` (314): the page is
    /// built, the defaults are applied and their writes are queued for [`WorldCreationScreen::open`].
    pub fn new(input: WorldCreationInput) -> Self {
        let WorldCreationInput { screen, ui_scale, texts, colors, active_player_creative, game_mode, initial_name, assets } = input;
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("UIWorldCreation");
        // `BuildPage`: `num` is 18.
        let num = 18.0f32;
        let outer = element(&mut tree, SD::new(500.0, 0.0), SD::new(434.0 + num, 0.0));
        {
            let e = tree.get_mut(outer);
            e.top = SD::new(170.0 - num, 0.0);
            e.h_align = 0.5;
            e.v_align = 0.0;
        }
        tree.set_padding(outer, 0.0);
        tree.append(root, outer);
        let panel = widgets::new_panel(&mut tree, &assets, None);
        {
            let e = tree.get_mut(panel);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(280.0 + num, 0.0);
            e.top = SD::new(50.0, 0.0);
        }
        if let Widget::Panel(p) = &mut tree.get_mut(panel).widget {
            p.background_color = color_mul([33, 43, 79, 255], 0.8);
        }
        tree.set_padding(panel, 0.0);
        tree.append(outer, panel);
        let back_create = crate::creation_actions::make_back_and_create_buttons(&mut tree, &assets, &texts.get("UI.Back"), &texts.get("UI.Create"), outer);
        let content = element(&mut tree, SD::new(0.0, 1.0), SD::new(0.0, 1.0));
        {
            let e = tree.get_mut(content);
            e.top = SD::new(0.0, 0.0);
            e.h_align = 1.0;
        }
        tree.set_padding(content, 0.0);
        tree.get_mut(content).padding[1] = 8.0;
        tree.get_mut(content).padding[3] = 12.0;
        tree.append(panel, content);
        let nodes = Self::make_info_menu(&mut tree, &assets, &texts, &colors, content, outer, panel, back_create.back, back_create.create);
        tree.recalculate(root);
        let mut ui = UserInterface::new(tree);
        ui.is_visible = false;
        let state = WorldCreationState {
            name: String::new(),
            seed: String::new(),
            is_special_seed_text: false,
            secret_seed_texts_entered: Vec::new(),
            disabled_secret_seed_texts_entered: Vec::new(),
            size: size_id::MEDIUM,
            difficulty: game_mode,
            evil: evil_id::RANDOM,
        };
        let mut screen = WorldCreationScreen { ui, root, nodes, state, texts, assets, pending: Vec::new(), go_back_target: GoBackTarget::This, advanced_secret_seed_rect: None, ring: Default::default(), ring_draw: None };
        screen.set_default_options(active_player_creative, initial_name);
        screen
    }

    /// `MakeInfoMenu` (C# 206-302): the info container (padding 10, none above or below), then its children in vanilla's order.
    #[allow(clippy::too_many_arguments)]
    fn make_info_menu(tree: &mut ElementTree, assets: &Assets, texts: &CreationTexts, colors: &DifficultyColors, parent: NodeId, outer: NodeId, panel: NodeId, back: NodeId, create: NodeId) -> WorldCreationNodes {
        let info = element(tree, SD::new(0.0, 1.0), SD::new(0.0, 1.0));
        {
            let e = tree.get_mut(info);
            e.h_align = 0.5;
            e.v_align = 0.0;
        }
        tree.set_padding(info, 10.0);
        tree.get_mut(info).padding[3] = 0.0;
        tree.get_mut(info).padding[1] = 0.0;
        tree.append(parent, info);
        let mut num = 0.0f32;
        let random_name = side_button(tree, assets, &texts.get("UI.WorldCreationRandomizeNameDescription"), "Images/UI/WorldCreation/IconRandomName", num);
        tree.append(info, random_name);
        let name_plate = name_row(tree, assets, texts, "UI.WorldCreationName", "UI.WorldCreationNameEmpty", "UI.WorldDescriptionName", num);
        tree.append(info, name_plate);
        num += tree.dimensions(name_plate).height + 4.0;
        let advanced_seed = side_button(tree, assets, &texts.get("UI.WorldCreationSeedMenuDescription"), "Images/UI/WorldCreation/IconRandomSeed", num);
        tree.append(info, advanced_seed);
        let seed_plate = name_row(tree, assets, texts, "UI.WorldCreationSeed", "UI.WorldCreationSeedEmpty", "UI.WorldDescriptionSeed", num);
        creation_buttons::name_button_set_distance(tree, seed_plate, 29.0);
        tree.append(info, seed_plate);
        let preview = world_creation_preview::new_world_creation_preview(tree, assets);
        {
            let e = tree.get_mut(preview);
            e.width = SD::new(84.0, 0.0);
            e.height = SD::new(84.0, 0.0);
            e.h_align = 1.0;
            e.v_align = 0.0;
        }
        tree.append(info, preview);
        num += tree.dimensions(seed_plate).height + 10.0;
        let sep0 = add_horizontal_separator(tree, assets, info, num + 2.0);
        let size_buttons = add_options(tree, assets, texts, info, num, &size_specs(), -4, 1.0);
        num += 48.0;
        let sep1 = add_horizontal_separator(tree, assets, info, num);
        let difficulty_buttons = add_options(tree, assets, texts, info, num, &difficulty_specs(colors), -1, 1.0);
        num += 48.0;
        let sep2 = add_horizontal_separator(tree, assets, info, num);
        let evil_buttons = add_options(tree, assets, texts, info, num, &evil_specs(), -4, 1.0);
        num += 48.0;
        let sep3 = add_horizontal_separator(tree, assets, info, num);
        let (description_panel, description_text) = Self::add_description_panel(tree, assets, texts, info);
        WorldCreationNodes {
            outer,
            panel,
            content: parent,
            info,
            random_name,
            name_plate,
            advanced_seed,
            seed_plate,
            preview,
            separators: [sep0, sep1, sep2, sep3],
            size_buttons: [size_buttons[0], size_buttons[1], size_buttons[2]],
            difficulty_buttons: [difficulty_buttons[0], difficulty_buttons[1], difficulty_buttons[2], difficulty_buttons[3]],
            evil_buttons: [evil_buttons[0], evil_buttons[1], evil_buttons[2]],
            description_panel,
            description_text,
            back,
            create,
        }
    }

    /// `AddDescriptionPanel` (C# 316-340): the sliced panel at the bottom (40 high, 2 down, light grey times 0.7) holding the
    /// description text (scale 0.82, padding 20, 20 and 6).
    fn add_description_panel(tree: &mut ElementTree, assets: &Assets, texts: &CreationTexts, container: NodeId) -> (NodeId, NodeId) {
        let num = 0.0f32;
        let sliced = widgets::new_sliced_image(tree, assets, "Images/UI/CharCreation/CategoryPanelHighlight");
        {
            let e = tree.get_mut(sliced);
            e.h_align = 0.5;
            e.v_align = 1.0;
            e.width = SD::new((0.0 - num) * 2.0, 1.0);
            e.left = SD::new(0.0 - num, 0.0);
            e.height = SD::new(40.0, 0.0);
            e.top = SD::new(2.0, 0.0);
        }
        if let Widget::Sliced(s) = &mut tree.get_mut(sliced).widget {
            s.set_slice_depths(10, 10, 10, 10);
            s.color = color_mul(LIGHT_GRAY, 0.7);
        }
        tree.append(container, sliced);
        let text = crate::text::new_ui_text(tree, assets, &texts.get("UI.WorldDescriptionDefault"), 0.82, false);
        {
            let e = tree.get_mut(text);
            e.h_align = 0.0;
            e.v_align = 0.0;
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(0.0, 1.0);
            e.top = SD::new(5.0, 0.0);
            e.padding[0] = 20.0;
            e.padding[2] = 20.0;
            e.padding[1] = 6.0;
        }
        tree.append(sliced, text);
        (sliced, text)
    }

    /// `SetDefaultOptions` (C# 307-322): a fresh file data, the random name, `ClearSeed`, the medium size, the creative mode for a
    /// creative player, the random evil, then `UpdateSliders` and `UpdatePreviewPlate`. The writes are queued.
    fn set_default_options(&mut self, active_player_creative: bool, initial_name: String) {
        self.pending.push(WorldCreationOut::ResetActiveWorldFileData);
        // `AssignRandomWorldName`: the caller's name.
        self.state.name = initial_name;
        self.clear_seed();
        self.state.size = size_id::MEDIUM;
        self.pending.push(WorldCreationOut::SetWorldSize(size_id::MEDIUM));
        if active_player_creative {
            self.state.difficulty = difficulty_id::CREATIVE;
            self.pending.push(WorldCreationOut::SetGameMode(difficulty_id::CREATIVE));
        }
        self.state.evil = evil_id::RANDOM;
        self.pending.push(WorldCreationOut::SetEvil(evil_id::RANDOM - 1));
        self.update_sliders();
        self.update_preview_plate();
    }

    /// `ClearSeed` (the body the defaults need): the seed text, the special flag and the two secret seed lists are cleared, the
    /// host resets the seed options, and the two rows are refreshed.
    pub(crate) fn clear_seed(&mut self) {
        self.state.seed.clear();
        self.state.is_special_seed_text = false;
        self.state.secret_seed_texts_entered.clear();
        self.state.disabled_secret_seed_texts_entered.clear();
        self.pending.push(WorldCreationOut::ClearSeed);
        self.update_input_fields();
    }

    /// `UpdateInputFields` (C# 733-745): the name row's contents, a layout pass, the trim to 27, a layout pass, then the seed row
    /// the same way (`FillSeedContent`, the trim to 40).
    pub(crate) fn update_input_fields(&mut self) {
        let tree = &mut self.ui.tree;
        for (plate, text, pad) in [(self.nodes.name_plate, self.state.name.clone(), MAX_NAME_LENGTH), (self.nodes.seed_plate, self.state.seed.clone(), MAX_USER_SEED_TEXT_LENGTH)] {
            creation_buttons::name_button_set_contents(tree, plate, Some(&text));
            tree.recalculate(plate);
            creation_buttons::name_button_trim(tree, plate, pad);
            tree.recalculate(plate);
        }
    }

    /// `UpdateSliders` (C# 583-600): every button of the three groups gets the chosen option as its current one.
    pub(crate) fn update_sliders(&mut self) {
        let tree = &mut self.ui.tree;
        for b in self.nodes.size_buttons {
            group_option_widget::set_current(tree, b, self.state.size);
        }
        for b in self.nodes.difficulty_buttons {
            group_option_widget::set_current(tree, b, self.state.difficulty);
        }
        for b in self.nodes.evil_buttons {
            group_option_widget::set_current(tree, b, self.state.evil);
        }
    }

    /// `UpdatePreviewPlate` (C# 578-581): `UpdateOption((byte)difficulty, (byte)evil, (byte)size)`.
    pub(crate) fn update_preview_plate(&mut self) {
        let s = &self.state;
        world_creation_preview::update_option(&mut self.ui.tree, self.nodes.preview, s.difficulty as u8, s.evil as u8, s.size as u8);
    }

    /// The caller's name text (`_optionwWorldName`, as the host's text field gave it; the trim of `OnFinishedSettingName` is the
    /// naming's, 8g3e): stored, and the rows are refreshed.
    pub fn set_name_text(&mut self, name: &str) {
        self.state.name = name.to_string();
        self.update_input_fields();
    }

    /// The caller's seed text (`_optionSeed`): stored, and the rows are refreshed. The special seed logic is 8g3e's.
    pub fn set_seed_text(&mut self, seed: &str) {
        self.state.seed = seed.to_string();
        self.update_input_fields();
    }

    pub fn tree(&self) -> &ElementTree {
        &self.ui.tree
    }

    /// The state becomes the menu's current state (`Main.MenuUI.SetState(new UIWorldCreation())`); the writes of the defaults
    /// are handed out once, in vanilla's order.
    pub fn open(&mut self, input: &FrameInput) -> Vec<WorldCreationOut> {
        self.ui.set_state(Some(self.root), input);
        std::mem::take(&mut self.pending)
    }

    /// `Update`: the interface's mouse, then the screen's mapping of the events.
    pub fn update(&mut self, input: &FrameInput, caller: &mut WorldCreationCaller) -> Vec<WorldCreationOut> {
        self.ui.events.clear();
        self.ui.update(input);
        let events = std::mem::take(&mut self.ui.events);
        let mut out = Vec::new();
        for ev in &events {
            self.handle(ev, caller, &mut out);
        }
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::draw::DrawInput;
    use crate::group_option_widget::get;
    use crate::input::MouseEvent;
    use trs_render::ui::UiBatch;

    pub(crate) fn assets() -> Assets {
        let mut a = crate::world_creation_preview::test_support::preview_assets(crate::creation_buttons::test_support::creation_assets());
        for n in [
            "IconRandomName", "IconRandomSeed", "IconSizeSmall", "IconSizeMedium", "IconSizeLarge", "IconDifficultyCreative", "IconDifficultyNormal",
            "IconDifficultyExpert", "IconDifficultyMaster", "IconEvilRandom", "IconEvilCorruption", "IconEvilCrimson",
        ] {
            a.add(&format!("Images/UI/WorldCreation/{n}"), 30, 30);
        }
        a
    }

    fn colors() -> DifficultyColors {
        DifficultyColors { medium: [1, 2, 3, 255], hard: [4, 5, 6, 255], creative: [7, 8, 9, 255] }
    }

    pub(crate) fn input(creative: bool, game_mode: i32) -> WorldCreationInput {
        WorldCreationInput {
            screen: [800.0, 600.0],
            ui_scale: 1.0,
            texts: CreationTexts::default(),
            colors: colors(),
            active_player_creative: creative,
            game_mode,
            initial_name: "Terra".into(),
            assets: assets(),
        }
    }

    pub(crate) struct Seq(pub Vec<i32>);
    impl CreationRandom for Seq {
        fn next_max(&mut self, max: i32) -> i32 {
            if self.0.is_empty() { 0 } else { self.0.remove(0) % max.max(1) }
        }
        fn next_range(&mut self, min: i32, _max: i32) -> i32 {
            min
        }
        fn next_float(&mut self) -> f32 {
            0.0
        }
    }
    #[derive(Default)]
    pub(crate) struct Host {
        pub copied: Option<CopiedSeed>,
        pub option_texts: Vec<String>,
        pub secrets: Vec<(String, SecretSeedInfo)>,
    }
    impl WorldSeedHost for Host {
        fn try_apply_copied_seed(&mut self, _t: &str) -> Option<CopiedSeed> {
            self.copied.clone()
        }
        fn has_option_for_seed_text(&mut self, t: &str) -> bool {
            self.option_texts.iter().any(|o| o == t)
        }
        fn check_secret_seed(&mut self, t: &str) -> Option<SecretSeedInfo> {
            self.secrets.iter().find(|(x, _)| x == t).map(|(_, i)| *i)
        }
    }
    pub(crate) fn caller_of<'a>(rng: &'a mut Seq, names: &'a RandomWorldNames, host: &'a mut Host) -> WorldCreationCaller<'a> {
        WorldCreationCaller { rng, names, seeds: host }
    }

    pub(crate) fn frame() -> FrameInput {
        FrameInput { mouse: [0.0, 0.0], left: false, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 0.0, game_menu: true, ignore_mouse_interface: false }
    }

    pub(crate) fn rect(s: &WorldCreationScreen, n: NodeId) -> [f32; 4] {
        let d = s.ui.tree.dimensions(n);
        [d.x, d.y, d.width, d.height]
    }

    fn close(a: [f32; 4], b: [f32; 4]) {
        for i in 0..4 {
            assert!((a[i] - b[i]).abs() < 0.01, "{a:?} vs {b:?}");
        }
    }

    pub(crate) fn contents(s: &WorldCreationScreen, plate: NodeId) -> (String, Rgba) {
        let t = match &s.ui.tree.get(plate).widget {
            Widget::NameButton(b) => b.text,
            _ => panic!(),
        };
        match &s.ui.tree.get(t).widget {
            Widget::Text(u) => (u.text.clone(), u.color),
            _ => panic!(),
        }
    }

    #[test]
    fn the_page_is_laid_out_as_vanilla_builds_it() {
        let s = WorldCreationScreen::new(input(false, 0));
        let n = &s.nodes;
        // 500 wide, centred on 800; 170 - 18 from the top; the panel 50 down; the content padded 8 above and 12 below.
        close(rect(&s, n.outer), [150.0, 152.0, 500.0, 452.0]);
        close(rect(&s, n.panel), [150.0, 202.0, 500.0, 298.0]);
        close(rect(&s, n.info), [150.0, 210.0, 500.0, 278.0]);
        // The info container's padding 10 leaves 480; the rows start at its inner left.
        close(rect(&s, n.random_name), [160.0, 210.0, 40.0, 40.0]);
        close(rect(&s, n.name_plate), [204.0, 210.0, 348.0, 40.0]);
        close(rect(&s, n.advanced_seed), [160.0, 254.0, 40.0, 40.0]);
        close(rect(&s, n.seed_plate), [204.0, 254.0, 348.0, 40.0]);
        close(rect(&s, n.preview), [556.0, 210.0, 84.0, 84.0]);
        // `num` is 94 after the two rows: the separators sit 8 above their heights (96, 142, 190, 238).
        for (sep, y) in n.separators.iter().zip([298.0, 344.0, 392.0, 440.0]) {
            assert_eq!(s.ui.tree.dimensions(*sep).y, y);
            assert_eq!(s.ui.tree.dimensions(*sep).width, 480.0);
        }
        for (b, x) in n.size_buttons.iter().zip([160.0, 324.0, 488.0]) {
            close(rect(&s, *b), [x, 304.0, 152.0, 34.0]);
        }
        for (b, x) in n.difficulty_buttons.iter().zip([160.0, 281.0, 402.0, 523.0]) {
            close(rect(&s, *b), [x, 352.0, 117.0, 34.0]);
        }
        for (b, x) in n.evil_buttons.iter().zip([160.0, 324.0, 488.0]) {
            close(rect(&s, *b), [x, 400.0, 152.0, 34.0]);
        }
        close(rect(&s, n.description_panel), [160.0, 450.0, 480.0, 40.0]);
        // The back and create buttons: half the outer width less 10, 45 above its bottom.
        close(rect(&s, n.back), [150.0, 604.0 - 45.0 - 50.0, 240.0, 50.0]);
        close(rect(&s, n.create), [410.0, 604.0 - 45.0 - 50.0, 240.0, 50.0]);
    }

    #[test]
    fn the_children_are_appended_in_vanilla_order() {
        let s = WorldCreationScreen::new(input(false, 0));
        let n = &s.nodes;
        let kids = s.ui.tree.get(n.info).children().to_vec();
        let mut want = vec![n.random_name, n.name_plate, n.advanced_seed, n.seed_plate, n.preview, n.separators[0]];
        want.extend(n.size_buttons);
        want.push(n.separators[1]);
        want.extend(n.difficulty_buttons);
        want.push(n.separators[2]);
        want.extend(n.evil_buttons);
        want.push(n.separators[3]);
        want.push(n.description_panel);
        assert_eq!(kids, want);
        // The outer element holds the panel, then the back and create buttons.
        assert_eq!(s.ui.tree.get(n.outer).children().to_vec(), vec![n.panel, n.back, n.create]);
    }

    #[test]
    fn the_option_buttons_carry_vanillas_values_colours_titles_and_icons() {
        let s = WorldCreationScreen::new(input(false, 0));
        let n = &s.nodes;
        let col = |b: NodeId| get(&s.ui.tree, b).unwrap().button.color;
        let opt = |b: NodeId| get(&s.ui.tree, b).unwrap().button.option;
        let title = |b: NodeId| match &s.ui.tree.get(get(&s.ui.tree, b).unwrap().title.unwrap()).widget {
            Widget::Text(t) => (t.text.clone(), t.color),
            _ => panic!(),
        };
        // The size colours (the title's text colour): cyan, cyan lerped half way to lime green (truncated), lime green.
        assert_eq!(n.size_buttons.map(|b| title(b).1), [[0, 255, 255, 255], [25, 230, 152, 255], [50, 205, 50, 255]]);
        assert_eq!(n.size_buttons.map(opt), [0, 1, 2]);
        assert_eq!(title(n.size_buttons[1]).0, "LegacyMenu.93");
        // The difficulty order is creative, normal, expert, master, the colours come from the caller.
        assert_eq!(n.difficulty_buttons.map(opt), [3, 0, 1, 2]);
        // The panels keep the inventory default colour.
        assert_eq!(n.difficulty_buttons.map(col), [[63, 65, 151, 255]; 4]);
        assert_eq!(n.difficulty_buttons.map(|b| title(b).1), [[7, 8, 9, 255], WHITE, [1, 2, 3, 255], [4, 5, 6, 255]]);
        assert_eq!(title(n.difficulty_buttons[0]).0, "UI.Creative");
        assert_eq!(n.evil_buttons.map(|b| title(b).1), [WHITE, [147, 112, 219, 255], [205, 92, 92, 255]]);
        assert_eq!(title(n.evil_buttons[0]).0, "LegacyMisc.103");
        assert_eq!(title(n.evil_buttons[2]).0, "LegacyMisc.102");
        let d = |b: NodeId| get(&s.ui.tree, b).unwrap().button.description.clone().unwrap();
        assert_eq!(d(n.evil_buttons[1]), "UI.WorldDescriptionEvilCorrupt");
        assert_eq!(d(n.size_buttons[0]), "UI.WorldDescriptionSizeSmall");
        assert_eq!(d(n.random_name), "UI.WorldCreationRandomizeNameDescription");
        assert_eq!(d(n.advanced_seed), "UI.WorldCreationSeedMenuDescription");
        // The two side buttons have no title and no highlight; the group buttons have the 16 reduction on a right-aligned title.
        let g = get(&s.ui.tree, n.random_name).unwrap();
        assert!(g.title.is_none() && !g.button.show_highlight_when_selected);
        let t = s.ui.tree.get(get(&s.ui.tree, n.size_buttons[0]).unwrap().title.unwrap());
        assert_eq!((t.h_align, t.width.pixels), (1.0, -16.0));
        // The name and seed rows carry their descriptions; the seed row's title distance is 29.
        let desc = |p: NodeId| match &s.ui.tree.get(p).widget {
            Widget::NameButton(b) => (b.description.clone(), b.distance_from_title),
            _ => panic!(),
        };
        assert_eq!(desc(n.name_plate), (Some("UI.WorldDescriptionName".to_string()), 20.0));
        assert_eq!(desc(n.seed_plate), (Some("UI.WorldDescriptionSeed".to_string()), 29.0));
    }

    #[test]
    fn the_separators_and_the_description_panel_have_vanillas_colours() {
        let s = WorldCreationScreen::new(input(false, 0));
        // Lerp(White, (63, 65, 151), 0.85) = (91, 93, 166) times 0.9.
        for sep in s.nodes.separators {
            assert!(matches!(&s.ui.tree.get(sep).widget, Widget::HSeparator(x) if x.color == [81, 83, 149, 229]));
        }
        assert!(matches!(&s.ui.tree.get(s.nodes.description_panel).widget, Widget::Sliced(x) if x.color == [147, 147, 147, 178]));
        let t = s.ui.tree.get(s.nodes.description_text);
        assert_eq!((t.padding[0], t.padding[1], t.padding[2]), (20.0, 6.0, 20.0));
        assert!(matches!(&t.widget, Widget::Text(u) if u.text == "UI.WorldDescriptionDefault" && u.text_scale == 0.82));
        assert!(matches!(&s.ui.tree.get(s.nodes.panel).widget, Widget::Panel(p) if p.background_color == [26, 34, 63, 204]));
    }

    #[test]
    fn the_defaults_are_the_medium_world_random_evil_and_the_callers_name() {
        let mut s = WorldCreationScreen::new(input(false, 2));
        assert_eq!(s.state.size, 1);
        assert_eq!((s.state.difficulty, s.state.evil), (2, 0));
        assert_eq!(s.state.name, "Terra");
        let outs = s.open(&frame());
        assert_eq!(outs, vec![WorldCreationOut::ResetActiveWorldFileData, WorldCreationOut::ClearSeed, WorldCreationOut::SetWorldSize(1), WorldCreationOut::SetEvil(-1)]);
        // The writes are handed out once.
        assert!(s.open(&frame()).is_empty());
        let cur = |b: NodeId| get(&s.ui.tree, b).unwrap().button.current;
        assert_eq!(s.nodes.size_buttons.map(cur), [1, 1, 1]);
        assert_eq!(s.nodes.difficulty_buttons.map(cur), [2, 2, 2, 2]);
        assert_eq!(s.nodes.evil_buttons.map(cur), [0, 0, 0]);
        assert!(matches!(&s.ui.tree.get(s.nodes.preview).widget, Widget::WorldCreationPreview(p) if (p.difficulty, p.evil, p.size) == (2, 0, 1)));
        assert_eq!(contents(&s, s.nodes.name_plate), ("Terra".to_string(), WHITE));
        assert_eq!(contents(&s, s.nodes.seed_plate), ("UI.WorldCreationSeedEmpty".to_string(), [128, 128, 128, 255]));
        // A creative player starts in creative mode: the write comes before the evil's.
        let mut c = WorldCreationScreen::new(input(true, 0));
        let outs = c.open(&frame());
        assert_eq!(outs[2..], [WorldCreationOut::SetWorldSize(1), WorldCreationOut::SetGameMode(3), WorldCreationOut::SetEvil(-1)]);
        assert_eq!(c.state.difficulty, 3);
        assert!(matches!(&c.ui.tree.get(c.nodes.preview).widget, Widget::WorldCreationPreview(p) if p.difficulty == 3));
    }

    #[test]
    fn the_name_and_seed_are_the_callers_text() {
        let mut s = WorldCreationScreen::new(input(false, 0));
        s.set_seed_text("123456");
        assert_eq!(contents(&s, s.nodes.seed_plate), ("123456".to_string(), WHITE));
        s.set_name_text("");
        assert_eq!(contents(&s, s.nodes.name_plate).0, "UI.WorldCreationNameEmpty");
        s.set_name_text("Mars");
        assert_eq!(contents(&s, s.nodes.name_plate).0, "Mars");
        assert_eq!((s.state.name.as_str(), s.state.seed.as_str()), ("Mars", "123456"));
    }

    #[test]
    fn clear_seed_resets_the_seed_state_and_asks_the_host() {
        let mut s = WorldCreationScreen::new(input(false, 0));
        s.open(&frame());
        s.state.seed = "x".into();
        s.state.is_special_seed_text = true;
        s.state.secret_seed_texts_entered.push("a".into());
        s.state.disabled_secret_seed_texts_entered.push("b".into());
        s.clear_seed();
        assert_eq!(s.state.seed, "");
        assert!(!s.state.is_special_seed_text && s.state.secret_seed_texts_entered.is_empty() && s.state.disabled_secret_seed_texts_entered.is_empty());
        assert_eq!(s.pending, vec![WorldCreationOut::ClearSeed]);
        assert_eq!(contents(&s, s.nodes.seed_plate).0, "UI.WorldCreationSeedEmpty");
    }

    #[test]
    fn the_back_and_create_buttons_have_the_faded_hover() {
        let mut s = WorldCreationScreen::new(input(false, 0));
        let b = s.nodes.back;
        let ev = |kind| MouseEvent { kind, listening: b, target: b, mouse: [0.0, 0.0], scroll: None };
        let (mut rng, names, mut host) = (Seq(vec![]), RandomWorldNames::default(), Host::default());
        let mut out = Vec::new();
        s.handle(&ev(MouseKind::MouseOver), &mut caller_of(&mut rng, &names, &mut host), &mut out);
        assert_eq!(s.ui.tree.sounds, vec![12]);
        assert!(matches!(&s.ui.tree.get(b).widget, Widget::TextPanel(t) if t.panel.background_color == [73, 94, 171, 255] && t.panel.border_color == crate::bestiary_info::FANCY_MOUSE_OVER));
        s.handle(&ev(MouseKind::MouseOut), &mut caller_of(&mut rng, &names, &mut host), &mut out);
        assert!(matches!(&s.ui.tree.get(b).widget, Widget::TextPanel(t) if t.panel.background_color == [50, 65, 120, 204] && t.panel.border_color == [0, 0, 0, 255]));
        assert!(out.is_empty());
    }

    #[test]
    fn the_screen_draws_and_the_preview_follows_the_options() {
        let mut s = WorldCreationScreen::new(input(false, 1));
        s.open(&frame());
        let mut batch = crate::character_list_item::test_support::open_batch();
        s.draw(&DrawInput::default(), &mut batch).expect("draw");
        let textures = |batch: &UiBatch| batch.calls().iter().filter(|c| matches!(c, trs_render::ui::UiCall::Texture { .. })).count();
        let before = textures(&batch);
        assert!(before > 50);
        // The preview draws its five layers.
        let preview = s.ui.tree.dimensions(s.nodes.preview);
        let at_preview = batch
            .calls()
            .iter()
            .filter(|c| matches!(c, trs_render::ui::UiCall::Texture { dst: trs_render::ui::Dst::Pos(p), .. } if p[0] == preview.x + 4.0 && p[1] == preview.y + 4.0))
            .count();
        assert_eq!(at_preview, 4);
    }

    #[test]
    fn a_long_name_is_trimmed_to_the_row_with_an_ellipsis() {
        use crate::textdraw::FontEntry;
        use std::collections::HashMap;
        let mut a = assets();
        let glyph = a.add("Images/UI/Glyphs_0", 700, 84);
        let entries = (0..5)
            .map(|_| {
                let mut glyphs = HashMap::new();
                for c in [' ', 'a', '\u{2026}'] {
                    glyphs.insert(c, trs_assets::font::Glyph { page: 0, src: [0; 4], padding: [0; 4], kerning: [0.0, 10.0, 0.0] });
                }
                FontEntry { font: trs_assets::font::Font { pages: Vec::new(), glyphs, spacing: 0.0, line_spacing: 0, default_char: ' ' }, pages: Vec::new() }
            })
            .collect();
        a.set_fonts(crate::textdraw::TextFonts::new(entries, glyph, false));
        let mut inp = input(false, 0);
        inp.assets = a;
        inp.initial_name = "a".repeat(27);
        let s = WorldCreationScreen::new(inp);
        let shown = contents(&s, s.nodes.name_plate).0;
        let plate = s.ui.tree.dimensions(s.nodes.name_plate);
        let text = match &s.ui.tree.get(s.nodes.name_plate).widget {
            Widget::NameButton(b) => s.ui.tree.dimensions(b.text),
            _ => panic!(),
        };
        // Too wide for a 348 pixel row less the 27 padding: trimmed, ending in the ellipsis, and inside the limit.
        assert!(shown.ends_with('\u{2026}') && shown.len() < 27 + 3, "{shown}");
        assert!((text.x as i32) + (text.width as i32) <= (plate.x as i32) + (plate.width as i32) - 27 + 10, "{shown}");
    }
}
