//! The character creation screen `UICharacterCreation` (GameContent/UI/States/UICharacterCreation.cs, 2,386 lines; plan 70,
//! 8g2c-8g2i). Pattern A: the screen is an element tree owned by its [`UserInterface`], the mouse goes through vanilla's
//! dispatch, and the screen maps the handler events to its own code. The parts:
//!
//! - 8g2c (this file and `creation_buttons.rs`): the constructor, `Update`, `BuildPage`, the preview (`MakeCharPreview`), the
//!   hair styles menu and the hair pick (C# 166-310), `UIHairStyleButton`, `UIClothStyleButton`.
//! - 8g2d (`creation_cloth.rs`): the cloth styles menu and the armour preview equips (311-615).
//! - 8g2e (`creation_voice.rs`): the preview preparation, the pitch slider and the voice, the categories bar (616-847), and
//!   `UICharacterNameButton` (`creation_buttons.rs`).
//! - 8g2f (`creation_info.rs`): the info menu with the difficulty text, the HSL menu and its sliders (848-1180).
//! - 8g2g (`creation_actions.rs`): the back and create buttons, the category clicks, the hex copy and paste, the player
//!   template copy and paste, the voice play and cycle (1181-1545).
//! - 8g2h (`creation_finish.rs`): the randomize, the naming and the create (`FinishCreatingCharacter`), the stats per
//!   difficulty, the hex parse and the random colour (1546-1798).
//! - 8g2i (`creation_draw.rs`): `Draw` and `HandleBackButtonUsage` (1881-2028, 2372-2385; the picker selection and the
//!   colour pickers' update of this range are in the 8g2g and 8g2e files, which call them first).
//! - The gamepad (`SetupGamepadPoints` 2029-2370, the snap points) is NOT ported (decision 127: step 9).
//!
//! The new player is client-kept as a [`PendingCharacter`] (UI-only until the create); vanilla's `Main.PendingPlayer` is a full
//! `Player`, the port keeps only the appearance fields the screen reads and writes. The writes the host must see are out events
//! carrying the full record ([`CreationOut`], decision 128: the host creates the file). The caller supplies the host's
//! values as input structs ([`CreationInput`], [`CreationCaller`]): the hair style list (`Main.Hairstyles.AvailableHairstyles`
//! after `UpdateUnlocks`), the localized texts by vanilla key, the clipboard text, the presentation random stream.

use trs_render::ui::{UiBatch, UiError};

use crate::character_list_item::DifficultyColors;
use crate::character_preview::{BodyIn, CharacterPreview, BACK_TEXTURE};
use crate::creation_buttons::{self, HEAD_OFFSET};
use crate::draw::{self, color_mul, Assets, DrawInput};
use crate::input::{MouseEvent, MouseKind};
use crate::list;
use crate::style::StyleDimension as SD;
use crate::tree::{ElementTree, NodeId, KIND_ELEMENT};
use crate::user_interface::{FrameInput, UserInterface};
use crate::widgets::{self, Widget};

pub type Rgba = [u8; 4];

/// `PlayerVariantID.Sets.Male` (PlayerVariantID.cs 9): the male cloth styles.
pub const VARIANT_MALE: [bool; 12] = [true, true, true, true, false, false, false, false, true, false, true, false];
/// `PlayerVariantID.Sets.AltGenderReference` (PlayerVariantID.cs 11): the other gender's cloth style.
pub const ALT_GENDER_REFERENCE: [i32; 12] = [4, 5, 6, 7, 0, 1, 2, 3, 9, 8, 11, 10];

/// The new character's appearance (vanilla's `Main.PendingPlayer`, the fields this screen reads and writes). The defaults are
/// a fresh `new Player()` (Player.cs field initialisers and constructor: voice 1, the seven colours).
#[derive(Clone, Debug, PartialEq)]
pub struct PendingCharacter {
    pub name: String,
    /// `difficulty`: 0 classic, 1 mediumcore, 2 hardcore, 3 creative (the constructor of the screen sets 0).
    pub difficulty: u8,
    pub hair: i32,
    /// `skinVariant` (the cloth style; the gender is [`PendingCharacter::male`]).
    pub skin_variant: i32,
    pub voice_variant: i32,
    pub voice_pitch_offset: f32,
    pub hair_color: Rgba,
    pub skin_color: Rgba,
    pub eye_color: Rgba,
    pub shirt_color: Rgba,
    pub under_shirt_color: Rgba,
    pub pants_color: Rgba,
    pub shoe_color: Rgba,
}

impl Default for PendingCharacter {
    fn default() -> Self {
        PendingCharacter {
            name: String::new(),
            difficulty: 0,
            hair: 0,
            skin_variant: 0,
            voice_variant: 1,
            voice_pitch_offset: 0.0,
            hair_color: [215, 90, 55, 255],
            skin_color: [255, 125, 90, 255],
            eye_color: [105, 90, 75, 255],
            shirt_color: [175, 165, 140, 255],
            under_shirt_color: [160, 180, 215, 255],
            pants_color: [255, 230, 175, 255],
            shoe_color: [160, 105, 60, 255],
        }
    }
}

impl PendingCharacter {
    /// `Player.Male`'s getter: `PlayerVariantID.Sets.Male[skinVariant]`.
    pub fn male(&self) -> bool {
        VARIANT_MALE[self.skin_variant as usize]
    }

    /// `Player.Male`'s setter: a change of gender moves the cloth style to the other gender's (`AltGenderReference`).
    pub fn set_male(&mut self, value: bool) {
        if value != self.male() {
            self.skin_variant = ALT_GENDER_REFERENCE[self.skin_variant as usize];
        }
    }
}

/// The localized texts by vanilla key (`Language.GetTextValue(key)`; `Lang.menu[n]` is `LegacyMenu.n`). A missing key gives the
/// key itself, as vanilla's `Language.GetTextValue` does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreationTexts(pub std::collections::HashMap<String, String>);

impl CreationTexts {
    pub fn get(&self, key: &str) -> String {
        self.0.get(key).cloned().unwrap_or_else(|| key.to_string())
    }
}

/// Everything the screen is built from (the host's values, decision 128).
pub struct CreationInput {
    /// `PlayerInput.OriginalScreenSize` and `Main.UIScale`.
    pub screen: [f32; 2],
    pub ui_scale: f32,
    pub texts: CreationTexts,
    /// `Main.mcColor`, `Main.hcColor`, `Main.creativeModeColor` (resolved by the caller).
    pub colors: DifficultyColors,
    /// `Main.Hairstyles.AvailableHairstyles` after `Main.Hairstyles.UpdateUnlocks()` (the host's list, in its order).
    pub hairstyles: Vec<i32>,
    /// `Main.runningCollectorsEdition` (the starting kit's extra item).
    pub collectors_edition: bool,
    /// The texture table of the screen.
    pub assets: Assets,
}

/// The presentation random stream (`Main.rand`, the 2026-12-09 rule) as the caller's: `Next(max)`, `Next(min, max)` and
/// `NextFloat()`.
pub trait CreationRandom {
    fn next_max(&mut self, max: i32) -> i32;
    fn next_range(&mut self, min: i32, max: i32) -> i32;
    fn next_float(&mut self) -> f32;
}

/// The caller's values of one update: the clipboard text (`Platform.Get<IClipboard>().Value`, read by the paste buttons) and the
/// random stream (the randomize buttons).
pub struct CreationCaller<'a> {
    pub clipboard: &'a str,
    pub rng: &'a mut dyn CreationRandom,
}

/// Why an [`CreationOut::Appearance`] record was sent (the writes the host must see; the slider moves, the picks and the
/// difficulty stay UI-only until the create).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteCause {
    /// `OnFinishedNaming` (the name set from the caller's text box).
    NameSet,
    /// `Click_RandomizePlayer`.
    Randomized,
    /// `Click_RandomizeSingleColor`.
    ColorRandomized,
    /// `Click_PastePlayerTemplate` (the template load).
    TemplatePasted,
    /// `Click_PasteHex`.
    HexPasted,
}

/// One item of the starting kit (`SetupPlayerStatsAndInventoryBasedOnDifficulty`): `SetDefaults(item)`, then `Prefix(-1)` when
/// `random_prefix`, or the stack when `stack` is set. The host applies them (the prefix roll is the game's).
#[derive(Clone, Debug, PartialEq)]
pub struct KitItem {
    pub slot: usize,
    pub item: i32,
    pub random_prefix: bool,
    pub stack: Option<i32>,
}

/// The new player's stats and items by difficulty (C# 1714-1765), for the host to apply before `PlayerFileData.CreateAndSave`.
#[derive(Clone, Debug, PartialEq)]
pub struct StartingKit {
    /// `statLife = statLifeMax` and `statMana = statManaMax` (creative only: 100 and 20).
    pub life_and_mana: Option<(i32, i32)>,
    pub inventory: Vec<KitItem>,
    /// `armor[3].SetDefaults(id)` then `Prefix(-1)` (creative).
    pub armor3: Option<i32>,
    /// `miscEquips[3].SetDefaults(id)` (creative, named "wolf pet").
    pub misc3: Option<i32>,
    /// `AddBuff(type, time)` (creative).
    pub buff: Option<(i32, i32)>,
}

/// The out events of the screen (the host performs them; never performed here).
#[derive(Clone, Debug, PartialEq)]
pub enum CreationOut {
    /// `Main.OpenCharacterSelectUI()` (the back button with no change).
    Back,
    /// The back button after a change: vanilla keeps the state (`BackupConfirmationState`) and sets `Main.menuMode = 40`.
    BackConfirm,
    /// The naming text box opens (vanilla's `UIVirtualKeyboard`, dropped by decision 127: the OS keyboard types into the caller's
    /// box); the name was cleared. The caller answers with `finish_naming` or `cancel_naming`. `and_create`: the create button
    /// asked for it (the create follows the name).
    EditName { and_create: bool },
    /// A write the host must see, with the full record.
    Appearance { cause: WriteCause, player: PendingCharacter },
    /// `Platform.Get<IClipboard>().Value = text` (the hex copy and the template copy).
    CopyToClipboard(String),
    /// `PlayVoicePreview`: `_player.PlayHurtSound()` at the position (-1, -1) (the hurt sound of the voice, its pitch and gender).
    VoicePreview { voice_variant: i32, voice_pitch_offset: f32, male: bool },
    /// `FinishCreatingCharacter`: `PlayerFileData.CreateAndSave(_player)`, `Main.LoadPlayers()`, `Main.menuMode = 1`, with the
    /// player and its starting kit.
    Create { player: PendingCharacter, kit: StartingKit },
}

/// `CategoryId` (C# 25-38).
pub mod category {
    pub const CHAR_INFO: usize = 0;
    pub const CLOTHING: usize = 1;
    pub const HAIR_STYLE: usize = 2;
    pub const HAIR_COLOR: usize = 3;
    pub const EYE: usize = 4;
    pub const SKIN: usize = 5;
    pub const SHIRT: usize = 6;
    pub const UNDERSHIRT: usize = 7;
    pub const PANTS: usize = 8;
    pub const SHOES: usize = 9;
    pub const COUNT: usize = 10;
}

/// `ArmorAssignments` (C# 47-56): the preview's armour items (0 is none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArmorAssignments {
    pub head: i32,
    pub body: i32,
    pub leg: i32,
    /// `Accessory1Item`: set by the swimming preview but never equipped by vanilla (`UpdatePreviewItems` sets slots 0-2 only).
    pub accessory1: i32,
}

/// The client-kept UI state of the screen (vanilla's private fields; none enters the snapshot).
#[derive(Clone, Debug, PartialEq)]
pub struct CharCreationState {
    /// `_selectedPicker` (a [`category`] value).
    pub selected_picker: usize,
    /// `_currentColorHSL` (the scaled HSL of the picked colour).
    pub current_hsl: [f32; 3],
    /// `_pitchAmount`.
    pub pitch_amount: f32,
    /// `_oldMaleForVoiceAutoSwitch`.
    pub old_male_for_voice: bool,
    /// `_lastSelectedHairstyle`.
    pub last_selected_hairstyle: Option<i32>,
    /// `_playedVoicePreviewThisFrame`.
    pub played_voice_this_frame: bool,
    /// `_maleArmor`, `_femaleArmor`.
    pub male_armor: ArmorAssignments,
    pub female_armor: ArmorAssignments,
    /// `dirty` (a static in vanilla, reset by the constructor) and `initialState` (the template text at the start).
    pub dirty: bool,
    pub initial_state: String,
    /// `_pitchChanged`, `_pitchChangedCooldown`.
    pub pitch_changed: bool,
    pub pitch_changed_cooldown: i32,
    /// `_player.direction` (written by the preview preparations).
    pub direction: i32,
    /// The naming the caller's text box answers (vanilla's keyboard callback): `Some(true)` from the create button
    /// (`OnFinishedNamingAndCreating`), `Some(false)` from the name row (`OnFinishedNaming`), `None` when no box is open.
    pub naming_and_create: Option<bool>,
}

impl Default for CharCreationState {
    fn default() -> Self {
        CharCreationState {
            selected_picker: category::CHAR_INFO,
            current_hsl: [0.0; 3],
            pitch_amount: 0.0,
            old_male_for_voice: true,
            last_selected_hairstyle: None,
            played_voice_this_frame: false,
            male_armor: ArmorAssignments::default(),
            female_armor: ArmorAssignments::default(),
            dirty: false,
            initial_state: String::new(),
            pitch_changed: false,
            pitch_changed_cooldown: 0,
            direction: 1,
            naming_and_create: None,
        }
    }
}

/// A body the caller draws (`UICharacter.DrawSelf`'s player draw, with the player's fields as the preview leaves them).
#[derive(Clone, Debug, PartialEq)]
pub struct CreationBody {
    /// `"preview"` for the main preview, `"cloth:N"` for the cloth style button N.
    pub id: String,
    pub position: [f32; 2],
    pub scale: f32,
    pub animated: bool,
    pub direction: i32,
    pub hair: i32,
    pub skin_variant: i32,
    /// `armor[0..3]` (head, body, legs) item ids, 0 for none.
    pub armor: [i32; 3],
}

/// A head the caller draws (`Main.PlayerRenderer.DrawPlayerHead` of a hair style button: the player with `head = -1` and the
/// button's hair, at `position`).
#[derive(Clone, Debug, PartialEq)]
pub struct HairHeadDraw {
    pub hair: i32,
    pub position: [f32; 2],
}

/// What one draw leaves for the caller.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreationDrawOut {
    pub bodies: Vec<CreationBody>,
    pub heads: Vec<HairHeadDraw>,
    /// `_tips.TipOffsetY` when the tips are drawn this frame (`_tips.Update()` runs every frame: the caller's
    /// `GameTipsDisplay` with the character creation tips).
    pub tips_offset_y: Option<f32>,
}

/// The hair styles menu (`MakeHairstylesMenu`).
#[derive(Clone, Debug)]
pub struct HairNodes {
    pub container: NodeId,
    pub list: NodeId,
    pub scrollbar: NodeId,
    pub grid: NodeId,
    pub buttons: Vec<NodeId>,
}

/// `UICharacterCreation`: the screen, its interface, the pending player and the client state.
pub struct CharCreationScreen {
    pub ui: UserInterface,
    pub(crate) root: NodeId,
    /// The page frame (`uIElement`) and its panel (`uIPanel`); read by the layout tests.
    #[allow(dead_code)]
    pub(crate) outer: NodeId,
    #[allow(dead_code)]
    pub(crate) panel: NodeId,
    pub(crate) top: NodeId,
    pub(crate) middle: NodeId,
    pub(crate) preview: NodeId,
    pub(crate) hair: HairNodes,
    pub(crate) cloth: crate::creation_cloth::ClothNodes,
    pub(crate) categories: crate::creation_voice::CategoryNodes,
    pub(crate) info: crate::creation_info::InfoNodes,
    pub(crate) hsl: crate::creation_info::HslNodes,
    pub(crate) back_create: crate::creation_actions::BackCreateNodes,
    /// The new player (`Main.PendingPlayer`).
    pub player: PendingCharacter,
    pub state: CharCreationState,
    pub(crate) texts: CreationTexts,
    pub(crate) hairstyles: Vec<i32>,
    pub(crate) collectors_edition: bool,
    pub(crate) assets: Assets,
    /// The out events the handlers queued this frame.
    pub(crate) out: Vec<CreationOut>,
}

/// The body of a fresh player (`width` 20, `height` 42, no pet).
pub(crate) fn new_body() -> BodyIn {
    BodyIn { width: 20, height: 42, has_pet: false }
}

/// A plain `UIElement` with its size and alignment (the object initialisers of the C#).
pub(crate) fn element(tree: &mut ElementTree, width: SD, height: SD) -> NodeId {
    let id = tree.new_element("UIElement", KIND_ELEMENT);
    let e = tree.get_mut(id);
    e.width = width;
    e.height = height;
    id
}

pub(crate) fn listen(tree: &mut ElementTree, id: NodeId, kind: MouseKind) {
    tree.get_mut(id).listens |= kind.bit();
}

/// `MakeCharPreview` (C# 230-246): one `UICharacter` (animated, no back panel, scale 1.5), 80 by 80, 70 above the panel, centred.
fn make_char_preview(tree: &mut ElementTree, assets: &Assets, container: NodeId) -> NodeId {
    let id = widgets::new_widget(
        tree,
        "UICharacter",
        Widget::CharacterPreview(CharacterPreview {
            back: assets.get(BACK_TEXTURE),
            has_back_panel: false,
            animated: true,
            character_scale: 1.5,
            id: "preview".to_string(),
            body: new_body(),
            figure: Vec::new(),
        }),
    );
    {
        let e = tree.get_mut(id);
        e.width = SD::new(80.0, 0.0);
        e.height = SD::new(80.0, 0.0);
        e.top = SD::new(-70.0, 0.0);
        e.v_align = 0.0;
        e.h_align = 0.5;
    }
    tree.append(container, id);
    id
}

/// `MakeHairstylesMenu` (C# 248-298): the list (4 padding) and its scroll bar in a container (10 narrower, 6 down), one grid
/// element of `48 * ceil(count / 10)` pixels, and the buttons in rows of ten (46 apart, 48 down), each skipping its head for
/// `i` frames. The container is not attached (the hair category attaches it).
pub(crate) fn make_hairstyles_menu(tree: &mut ElementTree, assets: &Assets, hairstyles: &[i32], middle: NodeId) -> HairNodes {
    let container = element(tree, SD::new(-10.0, 1.0), SD::new(0.0, 1.0));
    {
        let e = tree.get_mut(container);
        e.h_align = 0.5;
        e.v_align = 0.5;
        e.top = SD::new(6.0, 0.0);
    }
    tree.append(middle, container);
    tree.set_padding(container, 0.0);
    let list = list::new_list(tree, "UIList");
    {
        let e = tree.get_mut(list);
        e.width = SD::new(-18.0, 1.0);
        e.height = SD::new(-6.0, 1.0);
    }
    tree.set_padding(list, 4.0);
    tree.append(container, list);
    let scrollbar = widgets::new_scrollbar(tree, assets, false);
    {
        let e = tree.get_mut(scrollbar);
        e.h_align = 1.0;
        e.height = SD::new(-30.0, 1.0);
        e.top = SD::new(10.0, 0.0);
    }
    if let Widget::Scrollbar(s) = &mut tree.get_mut(scrollbar).widget {
        s.set_view(100.0, 1000.0);
    }
    list::set_scrollbar(tree, list, scrollbar);
    tree.append(container, scrollbar);
    let count = hairstyles.len();
    let rows = count / 10 + if count % 10 != 0 { 1 } else { 0 };
    let grid = element(tree, SD::new(0.0, 1.0), SD::new((48 * rows) as f32, 0.0));
    list::add(tree, list, grid);
    tree.set_padding(grid, 0.0);
    let mut buttons = Vec::with_capacity(count);
    for (i, &h) in hairstyles.iter().enumerate() {
        let b = creation_buttons::new_hair_style_button(tree, assets, h);
        {
            let e = tree.get_mut(b);
            e.left = SD::new((i % 10) as f32 * 46.0 + 6.0, 0.0);
            e.top = SD::new((i / 10) as f32 * 48.0 + 1.0, 0.0);
        }
        // Vanilla shows one head more each frame (`SkipRenderingContent(i)`), while it loads them. Here they are loaded before and come up together
        // (the user's choice, 2026-12-30).
        listen(tree, b, MouseKind::LeftDown);
        tree.append(grid, b);
        buttons.push(b);
    }
    // `_hairstylesContainer` is detached until `Click_HairStyles` appends it (the first `UnselectAllCategories` removes it).
    tree.remove(container);
    HairNodes { container, list, scrollbar, grid, buttons }
}

impl CharCreationScreen {
    /// The constructor (C# 166-174) and `BuildPage` (176-228): the difficulty is set to classic, the page is built, and the
    /// template text of the start is kept (`initialState`), `dirty` false.
    pub fn new(input: CreationInput, player: PendingCharacter) -> Self {
        let CreationInput { screen, ui_scale, texts, colors, hairstyles, collectors_edition, assets } = input;
        let mut player = player;
        player.difficulty = 0;
        let mut tree = ElementTree::new(screen, ui_scale);
        let root = tree.new_state("UICharacterCreation");
        // `uIElement`: 500 by 384 (380 + 4), 220 from the top, centred.
        let num = 4.0f32;
        let outer = element(&mut tree, SD::new(500.0, 0.0), SD::new(380.0 + num, 0.0));
        {
            let e = tree.get_mut(outer);
            e.top = SD::new(220.0, 0.0);
            e.h_align = 0.5;
            e.v_align = 0.0;
        }
        tree.set_padding(outer, 0.0);
        tree.append(root, outer);
        // `uIPanel`: full width, 384 - 150 - 4 = 230 high, 50 down, `new Color(33, 43, 79) * 0.8f`, no padding.
        let panel = widgets::new_panel(&mut tree, &assets, None);
        let panel_h = 380.0 + num - 150.0 - num;
        {
            let e = tree.get_mut(panel);
            e.width = SD::new(0.0, 1.0);
            e.height = SD::new(panel_h, 0.0);
            e.top = SD::new(50.0, 0.0);
        }
        if let Widget::Panel(p) = &mut tree.get_mut(panel).widget {
            p.background_color = color_mul([33, 43, 79, 255], 0.8);
        }
        tree.set_padding(panel, 0.0);
        tree.append(outer, panel);
        let back_create = crate::creation_actions::make_back_and_create_buttons(&mut tree, &assets, &texts.get("UI.Back"), &texts.get("UI.Create"), outer);
        let preview = make_char_preview(&mut tree, &assets, panel);
        // `uIElement2` (the categories bar): full width, 50 high, padding top 4.
        let top = element(&mut tree, SD::new(0.0, 1.0), SD::new(50.0, 0.0));
        tree.set_padding(top, 0.0);
        tree.get_mut(top).padding[1] = 4.0;
        tree.append(panel, top);
        // `uIElement3` (the middle): 56 down, full width, 230 - 70 = 160 high, padding top 3.
        let middle = element(&mut tree, SD::new(0.0, 1.0), SD::new(panel_h - 70.0, 0.0));
        tree.get_mut(middle).top = SD::new(50.0 + 6.0, 0.0);
        tree.set_padding(middle, 0.0);
        tree.get_mut(middle).padding[1] = 3.0;
        tree.append(panel, middle);
        let info = crate::creation_info::make_info_menu(&mut tree, &assets, &texts, &colors, middle);
        let hsl = crate::creation_info::make_hsl_menu(&mut tree, &assets, middle);
        let hair = make_hairstyles_menu(&mut tree, &assets, &hairstyles, middle);
        let cloth = crate::creation_cloth::make_cloth_styles_menu(&mut tree, &assets, &player, middle);
        let categories = crate::creation_voice::make_categories_bar(&mut tree, &assets, top);
        tree.recalculate(root);
        let mut ui = UserInterface::new(tree);
        ui.is_visible = false;
        let mut screen = CharCreationScreen {
            ui,
            root,
            outer,
            panel,
            top,
            middle,
            preview,
            hair,
            cloth,
            categories,
            info,
            hsl,
            back_create,
            player,
            state: CharCreationState::default(),
            texts,
            hairstyles,
            collectors_edition,
            assets,
            out: Vec::new(),
        };
        screen.update_color_pickers();
        screen.update_difficulty_description();
        // `Click_CharInfo(null, null)` (the tick at the build, as vanilla), then `initialState` and `dirty`.
        screen.click_category(category::CHAR_INFO);
        screen.state.initial_state = screen.player_template_values();
        screen.state.dirty = false;
        screen
    }

    /// The screen's tree.
    pub fn tree(&self) -> &ElementTree {
        &self.ui.tree
    }

    /// The state becomes the menu's current state (`Main.MenuUI.SetState(new UICharacterCreation(...))`).
    pub fn open(&mut self, input: &FrameInput) {
        self.ui.set_state(Some(self.root), input);
    }

    /// `Update` (C# 176-180): the voice preview of the frame is cleared, then the interface's update (the mouse and the handlers,
    /// mapped here), then the elements' `OnUpdate` hooks. Returns the out events of the frame.
    pub fn update(&mut self, input: &FrameInput, caller: &mut CreationCaller) -> Vec<CreationOut> {
        self.state.played_voice_this_frame = false;
        self.ui.events.clear();
        self.ui.update(input);
        let events = std::mem::take(&mut self.ui.events);
        for ev in &events {
            self.handle(ev, caller);
        }
        self.on_update();
        std::mem::take(&mut self.out)
    }

    /// The elements' `OnUpdate` hooks, in tree order (filled by the parts that add them).
    pub(crate) fn on_update(&mut self) {
        self.on_update_voice_and_categories();
    }

    /// The handlers of one event (vanilla's `OnLeftMouseDown` and the hover handlers of the screen's elements).
    pub(crate) fn handle(&mut self, ev: &MouseEvent, caller: &mut CreationCaller) {
        if self.handle_actions(ev, caller) || self.handle_finish(ev, &mut *caller.rng) || self.handle_hair(ev) || self.handle_armor(ev) || self.handle_pitch_press(ev) || self.handle_difficulty(ev) || self.handle_hsl_slider_press(ev) {}
    }

    /// `UIHairStyleButton.LeftMouseDown` (`_player.hair = HairStyleId`, the tick, then the base: `RecordThatHairWasSelected`,
    /// C# 300-303, `_lastSelectedHairstyle = _player.hair`).
    fn handle_hair(&mut self, ev: &MouseEvent) -> bool {
        if ev.kind != MouseKind::LeftDown {
            return false;
        }
        let id = match &self.ui.tree.get(ev.listening).widget {
            Widget::HairStyleButton(b) => b.hair_style_id,
            _ => return false,
        };
        self.player.hair = id;
        self.ui.tree.sounds.push(widgets::SOUND_UI_HOVER);
        self.state.last_selected_hairstyle = Some(self.player.hair);
        true
    }

    /// The per-draw flags of the hair buttons (`_player.hair == HairStyleId`) and the head flags cleared.
    fn prepare_hair_buttons(&mut self) {
        let hair = self.player.hair;
        for &b in &self.hair.buttons {
            if let Widget::HairStyleButton(h) = &mut self.ui.tree.get_mut(b).widget {
                h.selected = h.hair_style_id == hair;
                h.head_drawn = false;
            }
        }
    }

    /// The heads the hair buttons drew this frame.
    fn hair_heads(&self) -> Vec<HairHeadDraw> {
        let mut out = Vec::new();
        for &b in &self.hair.buttons {
            if let Widget::HairStyleButton(h) = &self.ui.tree.get(b).widget {
                if h.head_drawn {
                    let d = self.ui.tree.dimensions(b);
                    let c = [d.x + d.width / 2.0, d.y + d.height / 2.0];
                    out.push(HairHeadDraw { hair: h.hair_style_id, position: [c[0] + HEAD_OFFSET[0], c[1] + HEAD_OFFSET[1]] });
                }
            }
        }
        out
    }

    /// The bodies on the page now, to be handed over with [`Self::set_figure`].
    pub fn bodies(&self) -> Vec<CreationBody> {
        let mut out = vec![self.preview_body()];
        out.extend(self.extra_bodies());
        out
    }

    pub fn set_figure(&mut self, id: &str, figure: &[trs_render::Sprite]) {
        let cloth = self.cloth.buttons.iter().filter_map(|&b| if let Widget::ClothStyleButton(c) = &self.ui.tree.get(b).widget { Some(c.preview) } else { None });
        for n in cloth.chain([self.preview]).collect::<Vec<_>>() {
            if let Widget::CharacterPreview(p) = &mut self.ui.tree.get_mut(n).widget {
                if p.id == id {
                    p.figure = figure.to_vec();
                    // The user's choice (2026-12-30): `UICharacter` asks for hard pixels, which are uneven at a menu scale that is not whole, and the
                    // styles are small. They are as smooth as the hair styles beside them; the large one stays as vanilla's.
                    if n != self.preview {
                        p.figure.iter_mut().for_each(|s| s.sampler = trs_render::SpriteSampler::Linear);
                    }
                }
            }
        }
    }

    /// The hair styles on the page, while it shows them; each button takes a head from `head_of`.
    pub fn set_heads(&mut self, head_of: &mut dyn FnMut(i32) -> Vec<trs_render::Sprite>) {
        if self.ui.tree.get(self.hair.container).parent.is_none() {
            return;
        }
        for &b in &self.hair.buttons {
            if let Widget::HairStyleButton(h) = &mut self.ui.tree.get_mut(b).widget {
                h.head = head_of(h.hair_style_id);
            }
        }
    }

    /// The main preview's body (drawn by the caller with the player as `PreparePreview_Main` leaves it).
    pub(crate) fn preview_body(&self) -> CreationBody {
        let d = self.ui.tree.dimensions(self.preview);
        let (position, scale, animated) = match &self.ui.tree.get(self.preview).widget {
            Widget::CharacterPreview(p) => (p.body_position(d), p.character_scale, p.animated),
            _ => unreachable!("the preview"),
        };
        CreationBody {
            id: "preview".into(),
            position,
            scale,
            animated,
            direction: self.state.direction,
            hair: self.player.hair,
            skin_variant: self.player.skin_variant,
            armor: self.preview_armor(self.player.male()),
        }
    }

    /// The tree's draw with the records of the caller's draws (the hooks before and after the tree are the parts').
    pub(crate) fn draw_tree_and_records(&mut self, input: &DrawInput, batch: &mut UiBatch) -> Result<CreationDrawOut, UiError> {
        self.prepare_preview_main();
        self.prepare_hair_buttons();
        self.prepare_cloth_buttons();
        self.prepare_pitch_slider();
        self.prepare_hsl_sliders();
        self.prepare_difficulty_buttons();
        let main = self.preview_body();
        draw::draw_tree(&mut self.ui.tree, self.root, *input, batch)?;
        self.apply_slider_sets();
        let mut out = CreationDrawOut { bodies: vec![main], heads: self.hair_heads(), tips_offset_y: None };
        out.bodies.extend(self.extra_bodies());
        Ok(out)
    }

    /// The sliders' setter calls of the draw (vanilla runs them inside the draw), in order.
    pub(crate) fn apply_slider_sets(&mut self) {
        for (id, v) in crate::sliders::take_sets(&mut self.ui.tree) {
            if id == self.cloth.pitch_slider {
                self.set_pitch_slider_keyboard(v);
            } else if let Some(i) = self.hsl.sliders.iter().position(|&s| s == id) {
                self.update_hsl_value(i, v);
            }
        }
    }

    /// The bodies of the other previews (the cloth style buttons, 8g2d).
    pub(crate) fn extra_bodies(&self) -> Vec<CreationBody> {
        self.cloth_bodies()
    }

    /// The hair styles container is attached (the tests' shortcut of the category click).
    #[cfg(test)]
    pub(crate) fn attach_hair_menu(&mut self) {
        self.ui.tree.append(self.middle, self.hair.container);
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use crate::creation_buttons::test_support::creation_assets;

    /// A fixed sequence for the random stream (each call takes the next value).
    pub(crate) struct SeqRandom {
        pub ints: Vec<i32>,
        pub floats: Vec<f32>,
        pub i: usize,
        pub f: usize,
    }

    impl SeqRandom {
        pub(crate) fn new(ints: Vec<i32>, floats: Vec<f32>) -> Self {
            SeqRandom { ints, floats, i: 0, f: 0 }
        }
        fn int(&mut self) -> i32 {
            let v = self.ints[self.i % self.ints.len()];
            self.i += 1;
            v
        }
    }

    impl CreationRandom for SeqRandom {
        fn next_max(&mut self, max: i32) -> i32 {
            self.int().rem_euclid(max)
        }
        fn next_range(&mut self, min: i32, max: i32) -> i32 {
            min + self.int().rem_euclid(max - min)
        }
        fn next_float(&mut self) -> f32 {
            let v = self.floats[self.f % self.floats.len()];
            self.f += 1;
            v
        }
    }

    pub(crate) fn hairstyles(n: i32) -> Vec<i32> {
        (0..n).collect()
    }

    pub(crate) fn screen_with(hair: Vec<i32>) -> CharCreationScreen {
        let colors = crate::character_list_item::test_support::colors();
        CharCreationScreen::new(
            CreationInput { screen: [1280.0, 800.0], ui_scale: 1.0, texts: CreationTexts::default(), colors, hairstyles: hair, collectors_edition: false, assets: creation_assets() },
            PendingCharacter::default(),
        )
    }

    pub(crate) fn screen() -> CharCreationScreen {
        screen_with(hairstyles(165))
    }

    pub(crate) fn frame() -> FrameInput {
        FrameInput { mouse: [0.0, 0.0], left: false, right: false, scroll: 0, total_ms: 0.0, elapsed_ms: 0.0, game_menu: true, ignore_mouse_interface: false }
    }

    pub(crate) fn ev(kind: MouseKind, listening: NodeId, target: NodeId) -> MouseEvent {
        MouseEvent { kind, listening, target, mouse: [0.0, 0.0], scroll: None }
    }

    /// Runs the handlers of one event and returns the queued out events.
    pub(crate) fn fire(s: &mut CharCreationScreen, e: MouseEvent, clipboard: &str, rng: &mut SeqRandom) -> Vec<CreationOut> {
        let mut caller = CreationCaller { clipboard, rng };
        s.handle(&e, &mut caller);
        std::mem::take(&mut s.out)
    }

    pub(crate) fn rng() -> SeqRandom {
        SeqRandom::new(vec![3, 1, 4, 1, 5, 9, 2, 6], vec![0.25, 0.5, 0.75])
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    #[test]
    fn the_page_frame_follows_build_page() {
        let s = screen();
        let t = s.tree();
        let o = t.dimensions(s.outer);
        // 500 by 384, centred on 1280, 220 down.
        assert_eq!((o.x, o.y, o.width, o.height), (390.0, 220.0, 500.0, 384.0));
        let p = t.dimensions(s.panel);
        assert_eq!((p.y, p.height), (270.0, 230.0));
        let top = t.inner_dimensions(s.top);
        assert_eq!((top.y, top.height), (274.0, 46.0));
        let m = t.dimensions(s.middle);
        assert_eq!((m.y, m.height), (326.0, 160.0));
        let pv = t.dimensions(s.preview);
        assert_eq!((pv.x, pv.y, pv.width, pv.height), (390.0 + 210.0, 200.0, 80.0, 80.0));
        assert_eq!(s.player.difficulty, 0);
    }

    #[test]
    fn the_hair_grid_has_rows_of_ten() {
        let mut s = screen();
        s.attach_hair_menu();
        s.ui.tree.recalculate(s.root);
        let t = s.tree();
        assert_eq!(t.get(s.hair.grid).height.pixels, 48.0 * 17.0, "165 styles: 17 rows");
        assert_eq!(s.hair.buttons.len(), 165);
        let b = s.hair.buttons[23];
        assert_eq!((t.get(b).left.pixels, t.get(b).top.pixels), (3.0 * 46.0 + 6.0, 2.0 * 48.0 + 1.0));
        let c = t.dimensions(s.hair.container);
        assert_eq!((c.width, c.y), (490.0, 326.0 + 3.0 + 6.0 + (157.0 - 157.0) / 2.0));
        let sc = t.dimensions(s.hair.scrollbar);
        assert_eq!(sc.height, c.height - 30.0);
        // Exactly 160 styles: 16 rows; 161: 17.
        assert_eq!(screen_with(hairstyles(160)).tree().get(screen_with(hairstyles(160)).hair.grid).height.pixels, 768.0);
        let s2 = screen_with(hairstyles(161));
        assert_eq!(s2.tree().get(s2.hair.grid).height.pixels, 816.0);
    }

    #[test]
    fn a_hair_press_picks_the_style_and_records_it() {
        let mut s = screen_with(vec![0, 4, 9, 12]);
        let b = s.hair.buttons[2];
        let out = fire(&mut s, ev(MouseKind::LeftDown, b, b), "", &mut rng());
        assert!(out.is_empty());
        assert_eq!(s.player.hair, 9);
        assert_eq!(s.state.last_selected_hairstyle, Some(9));
        assert_eq!(s.ui.tree.sounds, vec![12, 12], "the build's Click_CharInfo tick, then the press");
    }

    #[test]
    fn the_heads_are_records_and_come_up_together() {
        let mut s = screen_with(vec![0, 4, 9]);
        s.open(&frame());
        s.attach_hair_menu();
        s.ui.tree.recalculate(s.root);
        let mut heads = Vec::new();
        for _ in 0..3 {
            let mut batch = crate::character_list_item::test_support::open_batch();
            let out = s.draw(&DrawInput::default(), &mut batch).expect("draw");
            heads.push(out.heads.iter().map(|h| h.hair).collect::<Vec<_>>());
            assert_eq!(out.bodies[0].id, "preview");
        }
        assert_eq!(heads, vec![vec![0, 4, 9]; 3]);
        let d = s.tree().dimensions(s.hair.buttons[0]);
        let mut batch = crate::character_list_item::test_support::open_batch();
        let out = s.draw(&DrawInput::default(), &mut batch).expect("draw");
        assert_eq!(out.heads[0].position, [d.x + 22.0 - 5.0, d.y + 22.0 - 5.0]);
    }
}
